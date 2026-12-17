//! Idle work shares the same desktop writer as Home, the organizer and the
//! gallery. Never start it for a read-only window or on a catalog read thread.
use crate::{
    asset_actions::editing::editor, home_notes::Editor, AssetActions, SeriesHub, Transfer, Trial,
};
use slint::ComponentHandle;
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

fn idle(app: &Trial) -> bool {
    (app.get_can_drop() || app.get_home_open())
        && app.get_idle_work()
        && !app.get_private_mode()
        && !app.get_safe_only()
        && !app.get_loading()
        && !app.get_extending()
        && !app.get_notes_loading()
        && !app.get_memo_pending()
        && !app.get_drop_open()
        && app.get_current() < 0
        && app.get_hover_video() < 0
        && app.get_peek_id() < 0
        && app.get_pick_mode() < 0
        && !app.get_folder_saving()
        && !app.get_series_loading()
        && app.global::<crate::Organizer>().get_mode().is_empty()
        && !app.global::<SeriesHub>().get_saving()
        && !app.global::<AssetActions>().get_busy()
        && app.global::<Transfer>().get_preparing().is_empty()
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
    held: Rc<RefCell<Option<Arc<Editor>>>>,
) {
    let Some(root) = root else { return };
    // A shared session can start the first read while the gallery loads.
    // Without one, leave acquiring the writer to the existing idle loop.
    let mut prepared_reviews = false;
    if app.get_idle_work() && !app.get_private_mode() && !app.get_safe_only() {
        if let Some(editor) = writer() {
            prepared_reviews = true;
            std::thread::spawn(move || {
                let _ = editor.reviews.read(&editor, false);
            });
        }
    }
    let weak = app.as_weak();
    slint::spawn_local(async move {
        let mut last = None;
        let mut checked = None;
        let mut automatic = false;
        let mut more = false;
        loop {
            crate::bench::delay(750).await;
            let Some(app) = weak.upgrade() else { break };
            if !app.get_auto_assets() || !app.get_allow_asset_edit() {
                break;
            }

            let session = app.get_session();
            let cursor = (session, app.get_scroll_position());
            let moved = last.replace(cursor) != Some(cursor);
            if !idle(&app) {
                last = None;
                // Stopping the worker must never toggle the user's persistent
                // pause flag. It can resume after the next idle transition.
                if automatic
                    && (!app.get_idle_work()
                        || app.get_private_mode()
                        || app.get_safe_only()
                        || app.get_current() >= 0
                        || app.get_drop_video()
                        || app.get_pick_mode() > 0)
                {
                    if let Some(owner) = writer() {
                        std::thread::spawn(move || owner.inner.stop_organizer());
                    }
                    automatic = false;
                    checked = None;
                }
                continue;
            }
            if moved {
                continue;
            }
            // The gallery replaces the session after imports, restores and
            // manual refreshes. A drained queue never polls the database.
            if !more && checked == Some(session) {
                continue;
            }
            checked = Some(session);
            let current = writer();
            drop(app);
            let owner = if let Some(owner) = current {
                owner
            } else {
                let directory = root.clone();
                let (send, recv) = futures_channel::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = send.send(editor(Some(directory), None));
                });
                let Ok(Ok(owner)) = recv.await else {
                    more = false;
                    continue;
                };
                owner
            };
            let Some(app) = weak.upgrade() else { break };
            if !app.get_auto_assets() || !app.get_allow_asset_edit() {
                break;
            }
            if !idle(&app) || session != app.get_session() {
                checked = None;
                continue;
            }
            let first = held.replace(Some(owner.clone())).is_none();
            if first && app.get_home_open() {
                app.global::<crate::Organizer>().invoke_prepare_reviews();
            }
            // One idle read per interactive session. Home and the organizer
            // join this same read and validate its revision before reuse.
            if !prepared_reviews {
                prepared_reviews = true;
                if !app.get_home_open() {
                    let editor = owner.clone();
                    std::thread::spawn(move || {
                        let _ = editor.reviews.read(&editor, false);
                    });
                }
            }
            let (send, recv) = futures_channel::oneshot::channel();
            let videos = owner.clone();
            let base = root.clone();
            std::thread::spawn(move || {
                let result = videos.inner.prepare_idle_video().map(|(id, more)| {
                    let item = id.and_then(|id| crate::library::video_update(&base, &id));
                    (item, more)
                });
                let _ = send.send(result);
            });
            drop(app);
            let Some((item, pending)) = recv.await.ok().and_then(Result::ok) else {
                more = false;
                continue;
            };
            more = pending;
            let Some(app) = weak.upgrade() else { break };
            if !app.get_auto_assets() || !app.get_allow_asset_edit() {
                break;
            }
            if let Some(item) = item {
                app.invoke_video_prepared(
                    item.id.into(),
                    item.preparation,
                    item.thumbnail.to_string_lossy().as_ref().into(),
                );
            }
            if !more && !automatic {
                if !idle(&app) {
                    checked = None;
                    continue;
                }
                let (send, recv) = futures_channel::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = send.send(owner.inner.start_idle_organizer());
                });
                drop(app);
                automatic = recv.await.unwrap_or(false);
            }
        }
    })
    .unwrap();
}
