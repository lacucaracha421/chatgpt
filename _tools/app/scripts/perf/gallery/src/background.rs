//! Idle work shares the same desktop writer as Home, the organizer and the
//! gallery. Never start it for a read-only window or on a catalog read thread.
use crate::{
    asset_actions::editing::editor, home_notes::Editor, AssetActions, SeriesHub, Transfer, Trial,
};
use slint::ComponentHandle;
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

thread_local! {
    static INACTIVE_SINCE: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub fn focus_changed(focused: bool) {
    if focused {
        INACTIVE_SINCE.set(None);
    } else if INACTIVE_SINCE.get().is_none() {
        INACTIVE_SINCE.set(Some(Instant::now()));
    }
}

#[derive(Default)]
struct Updates {
    inbox: Option<app_lib::library::IdleInbox>,
    revision: Option<(String, u64)>,
    last_refresh: Option<Instant>,
    imported: bool,
    notice: Option<String>,
}

impl Updates {
    fn poll(&mut self, app: &Trial, editor: &Editor) -> bool {
        let now = Instant::now();
        let inactive = INACTIVE_SINCE
            .get()
            .is_some_and(|at| at.elapsed() >= Duration::from_secs(120));
        let mut imported = false;
        if let Some(report) = self
            .inbox
            .as_mut()
            .and_then(|i| i.poll(&editor.inner, inactive, now))
        {
            imported = report.imported;
            self.imported |= imported;
            if report.failed {
                self.notice = Some("자동 가져오기 중 일부 항목을 반영하지 못했어요".into());
            } else if report.recommended > 0 {
                self.notice = Some(format!(
                    "자동 태그 반영 · 새 확인 요청 {}건",
                    report.recommended
                ));
            } else if imported {
                self.notice = Some("자동 태그를 반영했어요".into());
            }
        }
        if app.get_task_index() >= 0
            || app.get_home_loading()
            || app.get_marked_count() > 0
            || !app.global::<AssetActions>().get_message().is_empty()
        {
            return imported;
        }
        if !app.get_home_open() && INACTIVE_SINCE.get().is_none() {
            if let Some(message) = self.notice.take() {
                crate::asset_actions::notify(app, &message, vec![]);
            }
        }
        // Compare only in-memory progress. Reads of the full confirmation list
        // stay off the UI thread and share the same cache as opening Confirm.
        let series = if app.get_home_open() {
            String::new()
        } else {
            app.get_series_id().to_string()
        };
        let revision = editor.inner.analysis_revision(&series);
        let changed = self
            .revision
            .as_ref()
            .is_some_and(|(previous, n)| *previous == series && *n != revision);
        if changed || self.imported {
            if !self.imported
                && self
                    .last_refresh
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(5))
            {
                return imported;
            }
            if app.get_home_open() {
                app.global::<crate::Organizer>().invoke_prepare_reviews();
            } else if self.imported || !series.is_empty() {
                app.invoke_reload_assets();
            }
            self.last_refresh = Some(now);
            self.imported = false;
        }
        self.revision = Some((series, revision));
        imported
    }
}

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
        let mut updates = Updates::default();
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
            if let Some(owner) = writer() {
                if updates.poll(&app, &owner) && !automatic {
                    checked = None;
                }
            }
            // The gallery replaces the session after imports, restores and
            // manual refreshes. Only the scheduled inbox checks continue.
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
            let setup = updates.inbox.is_none();
            std::thread::spawn(move || {
                let inbox = setup.then(|| videos.inner.idle_inbox());
                let result = videos.inner.prepare_idle_video().map(|(id, more)| {
                    let item = id.and_then(|id| crate::library::video_update(&base, &id));
                    (item, more)
                });
                let _ = send.send((inbox, result));
            });
            drop(app);
            let Ok((inbox, result)) = recv.await else {
                continue;
            };
            if inbox.is_some() {
                updates.inbox = inbox;
            }
            let Ok((item, pending)) = result else {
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
