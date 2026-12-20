//! Only the interactive window starts the isolated desktop login and reader.
use super::*;
use app_lib::library::native_manga::{SomiClient, SomiCommand as Command};
use std::{thread, time::Duration};

pub(super) fn reset(ui: &Comics<'_>, s: &mut State) {
    ui.set_board_busy(false);
    ui.set_board_menu(false);
    let old = std::mem::take(&mut s.somi);
    thread::spawn(move || drop(old));
}

pub(super) fn fail(ui: &Comics<'_>, reason: &str) {
    match reason {
        "SOMI_LOGIN_REQUIRED" => ui.invoke_load(ui.get_list_page()),
        "SOMI_POST_GONE" => {
            ui.invoke_load(ui.get_list_page());
            ui.set_notice("삭제되었거나 이미지가 없는 게시글".into());
        }
        _ => ui.set_notice("소미 연결 실패".into()),
    }
}

pub(super) fn bind(app: &Trial, state: Rc<RefCell<State>>) {
    let ui = app.global::<Comics>();
    ui.set_connected(true);
    let weak = app.as_weak();
    ui.on_board_action(move |op| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        ui.set_board_menu(false);
        if !ui.get_board()
            || ui.get_board_busy()
            || app.get_private_mode()
            || !app.get_comics_open()
        {
            return;
        }
        let command = match op.as_str() {
            "login" => Command::Login,
            "logout" => Command::Logout,
            "refresh" => Command::Refresh(false),
            "full" => Command::Refresh(true),
            _ => return,
        };
        ui.set_board_busy(true);
        ui.set_notice(Default::default());
        let client = state.borrow().somi.clone();
        let active = Arc::downgrade(&client);
        let data = state.clone();
        let weak = app.as_weak();
        let (tx, rx) = futures_channel::oneshot::channel();
        thread::spawn(move || {
            let mut result = client.request(command);
            while result.as_ref().is_ok_and(|r| r.syncing) && Arc::strong_count(&client) > 1 {
                thread::sleep(Duration::from_millis(650));
                result = client.request(Command::Status);
            }
            let _ = tx.send(result);
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            let Some(client) = active.upgrade() else {
                return;
            };
            if !Arc::ptr_eq(&data.borrow().somi, &client) {
                return;
            }
            let ui = app.global::<Comics>();
            ui.set_board_busy(false);
            if !ui.get_board() || app.get_private_mode() || !app.get_comics_open() {
                return;
            }
            match result {
                Ok(Ok(_)) if ui.get_selected() < 0 => ui.invoke_load(ui.get_list_page()),
                Ok(Ok(_)) => ui.set_dirty(true),
                Ok(Err(e)) => fail(&ui, &e),
                Err(_) => fail(&ui, ""),
            }
        })
        .unwrap();
    });
}

pub(super) fn bookmark(app: &Trial, data: &Rc<RefCell<State>>, index: i32) {
    let ui = app.global::<Comics>();
    if !ui.get_editable()
        || ui.get_saving()
        || ui.get_loading()
        || app.get_private_mode()
        || !app.get_comics_open()
    {
        return;
    }
    let i = index as usize;
    let s = data.borrow();
    let Some(Media::Somi { id, .. }) = s.cards.get(i).map(|c| &c.media) else {
        return;
    };
    let id = id.clone();
    let client = s.somi.clone();
    let model = s.tiles.clone();
    ui.set_saving(true);
    ui.set_notice(Default::default());
    let data = data.clone();
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    thread::spawn(move || {
        let _ = tx.send(client.request(Command::Bookmark(id)));
    });
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else {
            return;
        };
        let ui = app.global::<Comics>();
        ui.set_saving(false);
        if !Rc::ptr_eq(&model, &data.borrow().tiles) {
            return;
        }
        match result {
            Ok(Ok(reply)) => {
                data.borrow_mut().cards[i].marked = reply.marked;
                if let Some(mut tile) = model.row_data(i) {
                    tile.marked = reply.marked;
                    model.set_row_data(i, tile);
                }
                if matches!(ui.get_source(), 4 | 5) {
                    if ui.get_selected() >= 0 {
                        ui.set_dirty(true);
                    } else {
                        ui.invoke_load(ui.get_list_page());
                    }
                }
            }
            Ok(Err(e)) => fail(&ui, &e),
            Err(_) => fail(&ui, ""),
        }
    })
    .unwrap();
}

type PendingCover = (
    String,
    PathBuf,
    Ticket,
    futures_channel::oneshot::Sender<slint::SharedPixelBuffer<slint::Rgba8Pixel>>,
);
pub(super) fn covers(
    client: Arc<SomiClient>,
    tx: mpsc::Sender<Request>,
    mut pending: Vec<PendingCover>,
    refresh: Option<(slint::Weak<Trial>, Ticket)>,
) {
    thread::spawn(move || {
        for step in 0..=100 {
            let mut rest = Vec::new();
            for (id, path, ticket, reply) in pending {
                if ticket.load(Ordering::Relaxed) {
                    continue;
                }
                if path.is_file() {
                    let _ = tx.send((
                        Media::Somi {
                            id,
                            path: Some(path),
                            gone: false,
                        },
                        ticket,
                        reply,
                    ));
                } else {
                    rest.push((id, path, ticket, reply));
                }
            }
            if rest.is_empty() {
                break;
            }
            pending = rest;
            if step == 0 {
                thread::sleep(Duration::from_millis(35));
                let ids: Vec<_> = pending
                    .iter()
                    .filter(|v| !v.2.load(Ordering::Relaxed))
                    .map(|v| v.0.clone())
                    .take(60)
                    .collect();
                if ids.is_empty() {
                    break;
                }
                let Ok(reply) = client.request(Command::Covers(ids)) else {
                    break;
                };
                // A refresh of rank zero can discover a completely different first page.
                // Don't wait for files belonging to the old page or move a scrolled grid.
                if reply.head_changed {
                    if let Some((app, ticket)) = refresh.as_ref() {
                        let ticket = ticket.clone();
                        let _ = app.upgrade_in_event_loop(move |app| {
                            let ui = app.global::<Comics>();
                            if !ticket.load(Ordering::Relaxed)
                                && ui.get_selected() < 0
                                && ui.get_offset() == 0.
                                && !ui.get_loading()
                                && ui.get_source() == 1
                                && ui.get_text().is_empty()
                            {
                                ui.invoke_load(ui.get_list_page());
                            }
                        });
                    }
                }
            } else {
                thread::sleep(Duration::from_millis(if step < 40 { 25 } else { 75 }));
            }
        }
    });
}
