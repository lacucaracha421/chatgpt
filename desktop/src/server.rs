//! One library lease for the UI, the collector and all server work.
pub(crate) mod pairing;
pub(crate) mod connection;
use crate::{home_notes::Editor, Comics, Trial};
use app_lib::library::native_sync::{Event, Health, PickerState};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    path::Path,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};

fn picker(weak: slint::Weak<Trial>, folders: bool) -> Option<PickerState> {
    let (tx, rx) = mpsc::sync_channel(1);
    weak.upgrade_in_event_loop(move |app| {
        let mut state = PickerState {
            privacy_mode: app.get_private_mode() || app.get_catalog_error(),
            nsfw_filter: app.get_safe_only(),
            order_ids: Vec::new(),
            pinned_ids: Vec::new(),
        };
        if folders && !state.privacy_mode {
            for folder in app.get_folders().iter() {
                if folder.pinned {
                    state.pinned_ids.push(folder.id.to_string());
                }
                state.order_ids.push(folder.id.to_string());
            }
        }
        let _ = tx.send(state);
    })
    .ok()?;
    rx.recv_timeout(Duration::from_millis(1500)).ok()
}

fn label(health: Health, ready: &'static str) -> &'static str {
    match health {
        Health::Ready => ready,
        Health::Off => "꺼짐",
        Health::Held => "일시 정지",
        Health::Retry => "재시도 예정",
        Health::Review => "확인 필요",
    }
}

#[derive(Default)]
struct Refresh {
    assets: bool,
    home: bool,
    works: bool,
    bookmarks: bool,
}

impl Refresh {
    fn apply(&mut self, app: &Trial) {
        if !(self.assets || self.home || self.works || self.bookmarks) {
            return;
        }
        if app.get_private_mode()
            || app.get_loading()
            || app.get_current() >= 0
            || app.get_drop_open()
            || app.get_work_dialog()
            || app.get_board_open()
        {
            return;
        }
        // Acknowledgements can trigger a collection sync. Keep these refreshes
        // queued until the underlying page is visible again.
        let releases = app.global::<crate::ReleaseHub>();
        let reading_books = releases.get_opened() && releases.get_books();
        if self.home
            && !reading_books
            && !app.get_home_loading()
            && !app.get_memo_pending()
            && !app.get_notes_loading()
        {
            self.home = false;
            if app.get_home_open() {
                app.invoke_home_action(crate::HomeAction::Refresh, Default::default(), 0);
            }
        }
        if self.works && !reading_books && !app.get_works_loading() {
            self.works = false;
            if app.get_works_open() {
                app.invoke_read_works();
            }
        }
        if self.bookmarks {
            let comics = app.global::<Comics>();
            if !app.get_comics_open() {
                self.bookmarks = false;
            } else if comics.get_selected() < 0
                && !comics.get_loading()
                && !comics.get_saving()
                && !comics.get_board_busy()
                && !comics.get_fetching()
            {
                self.bookmarks = false;
                if matches!(comics.get_source(), 3 | 4) {
                    comics.invoke_load(comics.get_list_page());
                }
            }
        }
        if self.assets
            && !app.get_extending()
            && !app.get_folder_saving()
            && !app.get_series_loading()
            && !app.global::<crate::AssetActions>().get_busy()
            && (app.get_home_open() || (app.get_can_drop() && app.get_marked_count() == 0))
        {
            self.assets = false;
            app.set_folders_ready(false);
            app.invoke_request_counts();
            app.invoke_reload_assets();
        }
    }
}

pub fn attach(app: &Trial, root: &Path) -> Option<Arc<Editor>> {
    let rows = std::rc::Rc::new(VecModel::from(vec![SharedString::from("확인 중"); 5]));
    app.set_server_status(ModelRc::from(rows.clone()));
    let unavailable = |msg: &str| {
        for i in 0..5 {
            rows.set_row_data(i, msg.into());
        }
    };
    let Some(editor) = Editor::for_assets(root).map(Arc::new) else {
        unavailable("라이브러리 잠김");
        return None;
    };
    let (tx, rx) = mpsc::channel();
    let weak = Mutex::new(app.as_weak());
    let Some(sync) = editor.inner.start_pc_sync(tx, move |folders| {
        let window = weak.lock().ok()?.clone();
        picker(window, folders)
    }) else {
        unavailable("PC 설정 확인 필요");
        return Some(editor);
    };
    let account = editor.clone();
    pairing::attach(app, move || account.inner.extension_pairing_link());
    connection::attach(app, editor.clone());
    app.set_server_ready(true);
    crate::pc_tools::exchange::start(editor.clone());
    // A newly received video should not wait for two idle gallery turns.
    // The ordinary idle worker still owns any deferred or excess work.
    let (videos, incoming) = mpsc::sync_channel::<String>(4);
    let (prepared, posters) = mpsc::channel();
    let owner = editor.clone();
    let directory = root.to_owned();
    std::thread::spawn(move || {
        while let Ok(id) = incoming.recv() {
            let _ = owner.inner.prepare_one_video(&id, false);
            if let Some(item) = crate::library::video_update(&directory, &id) {
                if prepared.send(item).is_err() {
                    break;
                }
            }
        }
    });
    let weak = app.as_weak();
    let timer = slint::Timer::default();
    let mut dirty = Refresh::default();
    let mut media = Health::Ready;
    let mut upload = Health::Ready;
    let status = rows.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            let Some(app) = weak.upgrade() else { return };
            for event in rx.try_iter() {
                let (row, text) = match event {
                    Event::Video(id) => {
                        if !app.get_private_mode() && !app.get_safe_only() && app.get_auto_assets()
                        {
                            let _ = videos.try_send(id);
                        }
                        dirty.home = true;
                        dirty.assets = true;
                        continue;
                    }
                    Event::Assets => {
                        dirty.home = true;
                        dirty.assets = true;
                        continue;
                    }
                    Event::Collections => {
                        dirty.home = true;
                        dirty.works = true;
                        continue;
                    }
                    Event::Bookmarks => {
                        dirty.home = true;
                        dirty.bookmarks = true;
                        continue;
                    }
                    Event::Extension(ok) => (
                        3,
                        if ok {
                            "수신 대기 중"
                        } else {
                            "연결 확인 필요"
                        },
                    ),
                    Event::Authority(h, live) => (
                        0,
                        label(
                            h,
                            if live {
                                "실시간 연결됨"
                            } else {
                                "연결됨"
                            },
                        ),
                    ),
                    Event::Upload(h) => {
                        upload = h;
                        (1, label(if h == Health::Ready { media } else { h }, "자동"))
                    }
                    Event::Media(h) => {
                        media = h;
                        (
                            1,
                            label(if upload == Health::Ready { h } else { upload }, "자동"),
                        )
                    }
                    Event::Capture(h) => (2, label(h, "연결됨")),
                    Event::Somi(h) => (4, label(h, "연결됨")),
                };
                status.set_row_data(row, text.into());
            }
            dirty.apply(&app);
            if !app.get_loading() && !app.get_private_mode() {
                for item in posters.try_iter() {
                    app.invoke_video_prepared(
                        item.id.into(),
                        item.preparation,
                        item.thumbnail.to_string_lossy().as_ref().into(),
                    );
                }
            }
        },
    );
    app.on_sync_now(move || {
        let _keep_alive = &timer;
        rows.set_row_data(0, "확인 중".into());
        sync.refresh();
    });
    Some(editor)
}
