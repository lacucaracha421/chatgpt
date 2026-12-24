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

pub fn inactive_for(time: Duration) -> bool {
    INACTIVE_SINCE.get().is_some_and(|at| at.elapsed() >= time)
}

#[derive(Default)]
struct Updates {
    inbox: Option<app_lib::library::IdleInbox>,
    home_revision: u64,
    series_revision: Option<(String, u64)>,
    last_refresh: Option<Instant>,
    last_av_poll: Option<Instant>,
    imported: bool,
    notice: Option<String>,
}

impl Updates {
    fn poll(&mut self, app: &Trial, editor: &Editor) -> bool {
        let now = Instant::now();
        let inactive = inactive_for(Duration::from_secs(120));
        if app.get_server_enabled()
            && self
                .last_av_poll
                .is_none_or(|then| now.duration_since(then) >= Duration::from_secs(5))
        {
            self.last_av_poll = Some(now);
            editor.inner.pc_poll_av_inbox(inactive);
        }
        let mut imported = false;
        if let Some(report) = self
            .inbox
            .as_mut()
            .and_then(|i| i.poll(&editor.inner, inactive, now))
        {
            imported = report.imported;
            self.imported |= imported;
            if report.failed {
                self.notice = Some("자동 가져오기 일부 항목 반영 실패".into());
            } else if report.recommended > 0 {
                self.notice = Some(format!(
                    "자동 태그 반영 · 새 확인 요청 {}건",
                    report.recommended
                ));
            } else if imported {
                self.notice = Some("자동 태그 반영 완료".into());
            }
        }
        // Keep results pending while another library surface is visible.
        if (!app.get_home_open() && !app.get_can_drop())
            || app.get_task_index() >= 0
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
        let home = app.get_home_open();
        let series = if home {
            String::new()
        } else {
            app.get_series_id().to_string()
        };
        let revision = editor.inner.analysis_revision(&series);
        let changed = if home {
            self.home_revision != revision
        } else {
            self.series_revision.as_ref().is_some_and(|(previous, n)| {
                !series.is_empty() && previous == &series && *n != revision
            })
        };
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
            } else if self.imported || !app.get_series_id().is_empty() {
                app.invoke_reload_assets();
            }
            self.last_refresh = Some(now);
            self.imported = false;
        }
        if home {
            self.home_revision = revision;
        } else {
            self.series_revision = Some((series, revision));
        }
        imported
    }
}

fn suspended(app: &Trial) -> bool {
    app_lib::pc_workload::restricted()
        || !app.get_idle_work()
        || app.get_private_mode()
        || app.get_safe_only()
        || app.get_current() >= 0
        || app.get_drop_video()
        || app.get_pick_mode() > 0
        || app.get_work_enlarged()
        || app.global::<crate::Comics>().get_page() >= 0
}

fn idle(app: &Trial) -> bool {
    (app.get_can_drop() || app.get_home_open() || app.get_comics_open() || app.get_works_open())
        && !suspended(app)
        && !app.get_loading()
        && !app.get_extending()
        && !app.get_notes_loading()
        && !app.get_memo_pending()
        && !app.get_drop_open()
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
        let mut retry = Instant::now();
        let mut more = false;
        let mut updates = Updates::default();
        let mut overview_revision = 0;
        let mut refreshed = None::<Instant>;
        let mut restart = 0;
        let mut revision = 0;
        loop {
            crate::bench::delay(750).await;
            let Some(app) = weak.upgrade() else { break };
            if !app.get_auto_assets() || !app.get_allow_asset_edit() {
                break;
            }

            let settings = app.global::<crate::Automation>();
            if restart != settings.get_restart() {
                restart = settings.get_restart();
                retry = Instant::now();
                checked = None;
                automatic = false;
            }
            if revision != settings.get_revision()
                && !app.get_settings_open()
                && !app.get_private_mode()
                && !app.get_safe_only()
                && !app.get_loading()
                && app.global::<crate::Organizer>().get_mode().is_empty()
            {
                revision = settings.get_revision();
                app.global::<crate::Organizer>().invoke_updated();
            }
            let session = app.get_session();
            let cursor = (session, app.get_scroll_position());
            let moved = last.replace(cursor) != Some(cursor);
            if let Some(owner) = writer() {
                let hold = suspended(&app);
                owner.inner.suspend_organizer(hold);
                let remaining = if hold { 0 } else { owner.inner.pending_character_images() as i32 };
                if app.get_analysis_count() != remaining {
                    app.set_analysis_count(remaining);
                }
                let ui = app.global::<crate::Organizer>();
                if !hold && ui.get_mode() == "overview" && !ui.get_busy() {
                    let current = owner.inner.analysis_revision("");
                    if current != overview_revision
                        && refreshed.is_none_or(|t| t.elapsed() >= Duration::from_secs(5))
                    {
                        overview_revision = current;
                        refreshed = Some(Instant::now());
                        ui.invoke_refresh_pending();
                    }
                }
            }
            if !idle(&app) {
                last = None;
                continue;
            }
            if moved {
                continue;
            }
            if let Some(owner) = writer() {
                if updates.poll(&app, &owner) && !automatic {
                    retry = Instant::now();
                }
            }
            // Video preparation belongs to Home and Assets only. A long
            // video queue must not starve the inbox or character worker.
            let videos_allowed = app.get_can_drop() || app.get_home_open();
            let prepare = videos_allowed && (more || checked != Some(session));
            if !prepare && (Instant::now() < retry || (updates.inbox.is_some() && automatic)) {
                continue;
            }
            retry = Instant::now() + Duration::from_secs(60);
            if prepare {
                checked = Some(session);
            }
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
                retry = Instant::now();
                checked = None;
                continue;
            }
            owner.inner.suspend_organizer(false);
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
            if !automatic {
                let (send, recv) = futures_channel::oneshot::channel();
                let starter = owner.clone();
                std::thread::spawn(move || {
                    let _ = send.send(starter.inner.start_idle_organizer());
                });
                drop(app);
                automatic = recv.await.unwrap_or(false);
            } else {
                drop(app);
            }
            let Some(app) = weak.upgrade() else { break };
            if !idle(&app) || session != app.get_session() {
                retry = Instant::now();
                checked = None;
                continue;
            }
            let (send, recv) = futures_channel::oneshot::channel();
            let videos = owner.clone();
            let base = root.clone();
            let setup = updates.inbox.is_none();
            std::thread::spawn(move || {
                let inbox = setup.then(|| videos.inner.idle_inbox());
                let result = if prepare {
                    videos.inner.prepare_idle_video()
                } else {
                    Ok((None, false))
                }
                .map(|(id, more)| {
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
        }
    })
    .unwrap();
}
