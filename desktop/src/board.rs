//! The notes workspace shares Home's account, writer lease and sync policy.
//! Generated media has a separate disposable vault and no network access.
use super::{editor, present, State};
use crate::{finance, home_notes::Notes, note_board, Board, Finance, NoteUI, Trial};
use serde_json::Value;
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc, sync::Arc};

type Shared = Rc<RefCell<State>>;

#[derive(Default)]
pub(super) struct Session {
    pub waiting: bool,
    #[cfg(feature = "home-account")]
    demo: Option<Arc<app_lib::library::DemoNotes>>,
    links: crate::link_vault::Shared,
    saving: bool,
    after_save: Option<i32>,
}

pub(crate) fn submit(app: &Trial, command: Value) {
    app.global::<Board>()
        .invoke_submit(command.to_string().into());
}

pub(super) fn syncing(app: &Trial) {
    if app.get_board_open() {
        app.global::<Board>().set_busy(true);
    }
}

pub(super) fn publish(app: &Trial, data: &State) {
    if !app.get_board_open() {
        return;
    }
    let b = app.global::<Board>();
    if app.get_private_mode() {
        b.set_busy(false);
        return;
    }
    let demo = data.root.is_none();
    b.set_busy(false);
    b.set_ready(if demo {
        !data.notes.board.is_empty() || !data.notes.concealed.is_empty()
    } else {
        app.get_notes_connected()
    });
    b.set_writable(b.get_ready() && (demo || app.get_notes_writable()));
    b.set_can_review(b.get_writable());
    b.set_sync_available(app.get_notes_writable() && !app.get_notes_origin().is_empty());
    b.set_hidden(app.get_amounts_hidden());
    b.set_error(app.get_notes_status());
    if !b.get_ready() {
        return;
    }
    if app.global::<crate::LinkVault>().get_opened() {
        crate::link_vault::present(
            app,
            &data.board.links,
            &data.notes.board,
            data.edit.writer.clone(),
        );
        return;
    }
    note_board::present(app, &data.notes.board, &data.notes.concealed);
    note_board::open_requested(app);
    note_board::ledger_review(app, &data.notes.board);
    let id = b.get_ledger_id();
    if !id.is_empty() {
        if let Some(ledger) = data
            .notes
            .board
            .iter()
            .find(|n| n["id"] == id.as_str() && n["type"] == "ledger" && n["deleted"] != true)
        {
            if ledger["readOnly"] == true {
                b.set_writable(false);
            }
            finance::present(app, &data.notes.board, &id, data.today);
        } else {
            finance::clear(app);
            b.set_ledger_id(Default::default());
        }
    }
}

pub(super) fn load(app: &Trial, state: &Shared) {
    if !app.get_board_open() || app.get_private_mode() {
        return;
    }
    let b = app.global::<Board>();
    b.set_busy(true);
    b.set_error(Default::default());
    if app.get_memo_pending() {
        state.borrow_mut().board.waiting = true;
        editor::finish(app, state);
        return;
    }
    if app.get_notes_loading() {
        return;
    }
    if state.borrow().root.is_some() && !app.get_notes_connected() {
        app.invoke_account_notes();
        return;
    }
    #[cfg(feature = "home-account")]
    {
        let data = state.borrow();
        let demo = data.board.demo.clone();
        let writer = data.edit.writer.clone();
        let real = data.root.is_some();
        if real && writer.is_none() {
            publish(app, &data);
            return;
        }
        drop(data);
        let state = state.clone();
        let weak = app.as_weak();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let demo = if real {
                None
            } else {
                demo.or_else(|| app_lib::library::DemoNotes::new().map(Arc::new))
            };
            let view = match &writer {
                Some(editor) => editor.inner.snapshot(),
                None => demo.as_ref().and_then(|temp| temp.snapshot()),
            };
            let _ = tx.send((demo, view));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else { return };
            if !app.get_board_open() || app.get_private_mode() {
                app.global::<Board>().set_busy(false);
                return;
            }
            let mut data = state.borrow_mut();
            if let Ok((demo, Some(view))) = result {
                data.board.demo = demo;
                data.notes.board = view.board;
                data.notes.concealed = view.concealed;
                publish(&app, &data);
            } else {
                let b = app.global::<Board>();
                b.set_busy(false);
                b.set_ready(false);
                b.set_error("메모 열기 실패".into());
            }
        })
        .unwrap();
    }
    #[cfg(not(feature = "home-account"))]
    {
        publish(app, &state.borrow());
    }
}

#[cfg(feature = "home-account")]
fn commit(app: &Trial, state: &Shared, command: Value) {
    let b = app.global::<Board>();
    let review = matches!(command["op"].as_str(), Some("resolve" | "dismiss"));
    if !app.get_board_open()
        || app.get_private_mode()
        || (!b.get_writable() && !(review && b.get_can_review()))
        || b.get_busy()
        || app.get_memo_pending()
        || app.get_notes_loading()
    {
        return;
    }
    let mut data = state.borrow_mut();
    let demo = data.board.demo.clone();
    let writer = data.edit.writer.clone();
    if data.root.is_some() && writer.is_none() {
        return;
    }
    data.board.saving = true;
    b.set_busy(true);
    b.set_error(Default::default());
    let links = app.global::<crate::LinkVault>().get_opened();
    let is_note = command["op"] == "note";
    let new_ledger = is_note && command["id"] == "" && command["type"] == "ledger";
    let state = state.clone();
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = if let Some(writer) = writer {
            writer
                .inner
                .apply(command)
                .map(|id| (id, writer.inner.snapshot()))
        } else if let Some(temp) = demo {
            temp.apply(command).map(|id| (id, temp.snapshot()))
        } else {
            return;
        };
        let _ = tx.send(result);
    });
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else { return };
        let b = app.global::<Board>();
        let mut data = state.borrow_mut();
        data.board.saving = false;
        let next = data.board.after_save.take();
        b.set_busy(false);
        let (id, view) = match result {
            Ok(Ok(pair)) => pair,
            result => {
                use app_lib::library::home::MemoError;
                let message = match result {
                    Ok(Err(MemoError::Changed)) => {
                        "다른 변경 사항이 있습니다. 메모를 다시 열어 확인하십시오."
                    }
                    Ok(Err(MemoError::TooLong)) => "입력 길이 초과",
                    _ => "저장 실패 · 입력 내용 확인 필요",
                };
                b.set_error(message.into());
                return;
            }
        };
        b.set_dirty(false);
        if links {
            crate::link_vault::saved(&app, &data.board.links, &id);
        } else if is_note || review {
            note_board::saved(&app, &id);
        } else {
            finance::saved(&app);
        }
        if new_ledger {
            b.set_ledger_id(id.into());
        }
        let Some(view) = view else {
            b.set_ready(false);
            b.set_error("저장 완료 · 목록 불러오기 실패 · 다시 열기 필요".into());
            return;
        };
        if data.root.is_some() {
            data.notes = Notes::from(view);
            data.edit.changed = true;
        } else {
            data.notes.board = view.board;
            data.notes.concealed = view.concealed;
            data.notes.ledger = view.ledger;
        }
        if !app.get_private_mode() {
            app.set_notes_status(Default::default());
            present(&app, &mut data);
            publish(&app, &data);
        }
        drop(data);
        editor::finish(&app, &state);
        if let Some(target) = next {
            if target != -1 {
                leave(&app, target);
            }
        }
    })
    .unwrap();
}

fn leave(app: &Trial, target: i32) {
    let b = app.global::<Board>();
    b.set_confirm(false);
    b.set_error(Default::default());
    if target == -1 {
        if !b.get_ledger_id().is_empty() {
            if !app.global::<Finance>().invoke_back() {
                finance::clear(app);
                b.set_ledger_id(Default::default());
                b.set_writable(!app.get_library() || app.get_notes_writable());
            }
            return;
        }
        if app.global::<crate::LinkVault>().get_opened() {
            let links = app.global::<crate::LinkVault>();
            if !links.get_deleting().is_empty() {
                links.set_deleting(Default::default());
                return;
            }
        } else if note_board::back(app) {
            return;
        }
    }
    clear(app);
    app.invoke_leave_board(target);
}

pub(super) fn clear(app: &Trial) {
    app.global::<crate::Vault>().invoke_reset();
    app.global::<crate::LinkVault>().invoke_reset();
    app.global::<Board>().set_requested_note(Default::default());
    note_board::clear(app);
    finance::clear(app);
    let b = app.global::<Board>();
    b.set_ledger_id(Default::default());
    b.set_writable(false);
    b.set_ready(false);
    b.set_busy(false);
    b.set_dirty(false);
    b.set_confirm(false);
    b.set_can_review(false);
    b.set_sync_available(false);
    b.set_error(Default::default());
}

pub(super) fn attach(app: &Trial, state: &Shared) {
    crate::link_vault::attach(app, state.borrow().board.links.clone());
    #[cfg(feature = "home-account")]
    super::vault::attach(app, state);
    finance::attach(app);
    let s = state.clone();
    note_board::attach(app, move |id| {
        s.borrow()
            .notes
            .concealed
            .iter()
            .find(|n| n["id"] == id)
            .cloned()
    });
    let b = app.global::<Board>();
    let (weak, s) = (app.as_weak(), state.clone());
    app.on_load_board(move || load(&weak.unwrap(), &s));
    let (weak, s) = (app.as_weak(), state.clone());
    let request = app.as_weak();
    b.on_review_quick(move || {
        let app = request.unwrap();
        let board = app.global::<Board>();
        if app.get_notes_connected()
            && !app.get_private_mode()
            && !app.get_board_open()
            && !board.get_quick_conflict().is_empty()
        {
            board.set_requested_note(board.get_quick_conflict());
            app.invoke_show_board();
        }
    });
    b.on_find_titles(move || {
        let app = weak.unwrap();
        if app.get_private_mode() || (app.get_library() && !app.get_notes_connected()) {
            return Default::default();
        }
        note_board::titles(&s.borrow().notes.board)
    });
    let weak = app.as_weak();
    app.on_lock_board(move || clear(&weak.unwrap()));
    let (weak, s) = (app.as_weak(), state.clone());
    b.on_open_ledger(move |id| {
        let app = weak.unwrap();
        let b = app.global::<Board>();
        if b.get_busy() || b.get_dirty() || app.get_private_mode() {
            return;
        }
        b.set_ledger_id(id);
        b.set_error(Default::default());
        publish(&app, &s.borrow());
    });
    let weak = app.as_weak();
    b.on_back(move || weak.unwrap().invoke_board_navigate(-1));
    let weak = app.as_weak();
    b.on_privacy(move || weak.unwrap().invoke_toggle_privacy());
    let weak = app.as_weak();
    b.on_sync(move || {
        let app = weak.unwrap();
        let b = app.global::<Board>();
        if b.get_sync_available() && !b.get_dirty() && !b.get_busy() {
            app.set_confirm_sync(true);
        }
    });
    let (weak, s) = (app.as_weak(), state.clone());
    b.on_toggle_amounts(move || {
        let app = weak.unwrap();
        app.invoke_toggle_amounts();
        publish(&app, &s.borrow());
    });
    #[cfg(feature = "home-account")]
    {
        let (weak, s) = (app.as_weak(), state.clone());
        b.on_submit(move |cmd| {
            if let Ok(value) = serde_json::from_str(&cmd) {
                commit(&weak.unwrap(), &s, value);
            }
        });
    }
    let (weak, s) = (app.as_weak(), state.clone());
    app.on_board_navigate(move |target| {
        let app = weak.unwrap();
        if target == -1 && app.global::<NoteUI>().get_sections_open() {
            app.global::<NoteUI>().invoke_section("close".into(), 0);
            return;
        }
        let vault = app.global::<crate::Vault>();
        if !vault.get_page().is_empty() {
            if target == -1 {
                vault.invoke_action("back".into());
                return;
            }
            vault.invoke_reset();
        }
        let b = app.global::<Board>();
        if b.get_busy() {
            if s.borrow().board.saving {
                s.borrow_mut().board.after_save = Some(target);
            }
            return;
        }
        if b.get_dirty() {
            b.set_destination(target);
            if b.get_ledger_id().is_empty() && b.get_error().is_empty() {
                app.global::<NoteUI>().invoke_save();
                if s.borrow().board.saving {
                    s.borrow_mut().board.after_save = Some(target);
                }
            } else {
                b.set_confirm(true);
            }
        } else {
            leave(&app, target);
        }
    });
    let (weak, s) = (app.as_weak(), state.clone());
    app.on_resolve_board(move |save| {
        let app = weak.unwrap();
        let b = app.global::<Board>();
        b.set_confirm(false);
        let target = b.get_destination();
        if save {
            if b.get_ledger_id().is_empty() {
                app.global::<NoteUI>().invoke_save();
            } else {
                app.global::<Finance>().invoke_save();
            }
            if s.borrow().board.saving {
                s.borrow_mut().board.after_save = Some(target);
            }
        } else {
            b.set_dirty(false);
            leave(&app, target);
        }
    });
}
