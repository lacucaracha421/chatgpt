//! Account saves and sync run one at a time. Only the field that was sent
//! can be acknowledged. Subsequent keystrokes and other dates stay pending.
use super::{clear_account, present, visible, State, Trial};
use crate::home_notes::{account, Editor};
use slint::{ComponentHandle, Timer};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc, time::Duration};

type Shared = Rc<RefCell<State>>;

#[derive(Default)]
pub(super) struct Session {
    pub(super) writer: Option<Arc<Editor>>,
    base: BTreeMap<String, String>,
    debounce: Timer,
    running: bool,
    approved: Option<String>,
    pub(super) changed: bool,
    sync: bool,
    closing: bool,
    disconnecting: bool,
}

impl Session {
    pub fn active(&self) -> bool {
        self.writer.is_some()
    }
}

fn connect(app: &Trial, state: &Shared) {
    if !visible(app) || app.get_notes_loading() {
        return;
    }
    let mut data = state.borrow_mut();
    if data.scratch.is_some() {
        if app.get_memo_pending() || data.edit.changed {
            data.edit.disconnecting = true;
            drop(data);
            finish(app, state);
        } else {
            clear_account(app, &mut data);
        }
        return;
    }
    let Some(root) = data.root.clone() else {
        return;
    };
    data.account_epoch += 1;
    let epoch = data.account_epoch;
    let edit = app.get_allow_memo_edit();
    let writer = data.asset_writer.borrow().clone();
    app.set_notes_loading(true);
    app.set_notes_status(Default::default());
    let state = state.clone();
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(account(&root, edit, writer));
    });
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else { return };
        let mut data = state.borrow_mut();
        if data.account_epoch != epoch || !visible(&app) {
            if data.account_epoch == epoch {
                app.set_notes_loading(false);
                super::board::publish(&app, &data);
            }
            return;
        }
        app.set_notes_loading(false);
        let Ok(Some(view)) = result else {
            app.set_notes_status("원본 메모 잠금 확인 필요".into());
            super::board::publish(&app, &data);
            return;
        };
        data.scratch = Some(std::mem::replace(&mut data.notes, view.notes));
        // A background job may have acquired this same library while
        // the snapshot was loading. Reuse its lease only in memo edit mode.
        data.edit.writer = view.editor.or_else(|| {
            if edit {
                data.asset_writer.borrow().clone()
            } else {
                None
            }
        });
        app.set_notes_connected(true);
        app.set_notes_writable(data.edit.active());
        if edit && !data.edit.active() {
            app.set_notes_status("읽기 전용 · 편집 연결 확인 필요".into());
        } else {
            app.set_notes_origin(view.origin.unwrap_or_default().into());
            if view.unreadable > 0 {
                app.set_notes_status(format!("읽지 못한 메모 {}건", view.unreadable).into());
            }
        }
        present(&app, &mut data);
        super::board::publish(&app, &data);
        drop(data);
        #[cfg(feature = "home-account")]
        super::prepare_reviews(&app, &state);
    })
    .unwrap();
}

pub(super) fn finish(app: &Trial, state: &Shared) {
    let mut data = state.borrow_mut();
    if !data.edit.active() {
        return;
    }
    data.edit.debounce.stop();
    if app.get_private_mode() {
        // A second F8 during an outstanding write must not reopen this session.
        data.edit.disconnecting = true;
        app.set_notes_writable(false);
    }
    if data.edit.changed && data.edit.approved.is_some() {
        data.edit.sync = true;
    }
    drop(data);
    flush(app, state);
}

fn flush(app: &Trial, state: &Shared) {
    let mut data = state.borrow_mut();
    if data.edit.running || app.get_memo_failed() {
        return;
    }
    let Some(writer) = data.edit.writer.clone() else {
        return;
    };
    let state = state.clone();
    let weak = app.as_weak();
    if let Some((key, expected)) = data.edit.base.first_key_value() {
        let (key, expected) = (key.clone(), expected.clone());
        let mut value = data.notes.value(&key).to_owned();
        if !key.is_empty() && value.trim().is_empty() {
            value.clear();
        }
        data.edit.running = true;
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = writer.save(&key, &expected, &value);
            let _ = tx.send((key, value, result));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else { return };
            let mut data = state.borrow_mut();
            data.edit.running = false;
            let (key, saved) = match result {
                Ok((key, saved, Ok(()))) => (key, saved),
                other => {
                    data.edit.closing = false;
                    data.edit.disconnecting = false;
                    app.set_notes_writable(true);
                    data.edit.debounce.stop();
                    app.set_confirm_sync(false);
                    let msg = match other {
                        Ok((key, _, Err(msg))) => format!(
                            "{} · {}",
                            if key.is_empty() {
                                "빠른 메모"
                            } else {
                                &key
                            },
                            msg
                        ),
                        _ => "저장 중단".into(),
                    };
                    app.set_notes_status(msg.into());
                    app.set_memo_failed(true);
                    if std::mem::take(&mut data.board.waiting) && app.get_board_open() {
                        drop(data);
                        super::board::clear(&app);
                        app.invoke_leave_board(0);
                    }
                    return;
                }
            };
            let current = data.notes.value(&key);
            if current == saved
                || (!key.is_empty() && current.trim().is_empty() && saved.is_empty())
            {
                data.edit.base.remove(&key);
            } else {
                data.edit.base.insert(key, saved);
            }
            drop(data);
            flush(&app, &state);
        })
        .unwrap();
        return;
    }
    if data.edit.sync {
        let Some(origin) = data.edit.approved.clone() else {
            return;
        };
        let root = data.root.clone().unwrap();
        data.edit.sync = false;
        data.edit.running = true;
        data.edit.changed = false;
        app.set_memo_pending(true);
        app.set_notes_loading(true);
        super::board::syncing(app);
        app.set_notes_writable(false);
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = writer.sync(&origin);
            // A partial pull may have changed or concealed a note even on error.
            let _ = tx.send((result, account(&root, false, None)));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else { return };
            let mut data = state.borrow_mut();
            data.edit.running = false;
            app.set_notes_loading(false);
            let status = match result {
                Ok((result, Some(view))) => {
                    data.notes = view.notes;
                    app.set_notes_writable(true);
                    if !app.get_private_mode() {
                        present(&app, &mut data);
                    }
                    match result {
                        Some(true) if view.unreadable == 0 => "",
                        Some(_) => "동기화 대기 · 원본 메모 확인 필요",
                        None => "동기화 실패 · PC에 저장됨",
                    }
                }
                _ => {
                    data.edit.disconnecting = true;
                    "원본 메모 다시 열기 필요"
                }
            };
            drop(data);
            flush(&app, &state);
            if !app.get_private_mode() {
                app.set_notes_status(status.into());
            }
            super::board::publish(&app, &state.borrow());
        })
        .unwrap();
        return;
    }
    // A completed debounce can still have a sync due on blur or close.
    app.set_memo_pending(data.edit.changed && data.edit.approved.is_some());
    if data.edit.closing {
        data.edit.closing = false;
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            if let Some(app) = weak.upgrade() {
                app.window()
                    .dispatch_event(slint::platform::WindowEvent::CloseRequested);
            }
        });
    }
    if data.edit.disconnecting || app.get_private_mode() {
        clear_account(app, &mut data);
    } else if data.board.waiting {
        data.board.waiting = false;
        drop(data);
        super::board::load(app, &state);
    }
}

// Match textarea maxlength. Limit the inserted span, preserving existing
// text after the caret even when a paste contains supplementary characters.
fn limit_day_insert(old: &str, value: &mut String) {
    let prefix = old
        .chars()
        .zip(value.chars())
        .take_while(|(a, b)| a == b)
        .map(|(ch, _)| ch.len_utf8())
        .sum::<usize>();
    let tail = old[prefix..]
        .chars()
        .rev()
        .zip(value[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(ch, _)| ch.len_utf8())
        .sum::<usize>();
    let end = value.len() - tail;
    let mut remaining = 500usize.saturating_sub(
        value[..prefix].encode_utf16().count() + value[end..].encode_utf16().count(),
    );
    let mut keep = prefix;
    for ch in value[prefix..end].chars() {
        let Some(next) = remaining.checked_sub(ch.len_utf16()) else {
            break;
        };
        remaining = next;
        keep += ch.len_utf8();
    }
    value.replace_range(keep..end, "");
}

pub(super) fn attach(app: &Trial, state: &Shared) {
    let (weak, shared) = (app.as_weak(), state.clone());
    app.on_account_notes(move || connect(&weak.unwrap(), &shared));
    let (weak, shared) = (app.as_weak(), state.clone());
    app.on_edit_memo(move |key, value| {
        let app = weak.unwrap();
        if !visible(&app)
            || app.get_notes_loading()
            || app.get_memo_failed()
            || app.get_confirm_sync()
            || (app.get_notes_connected() && !app.get_notes_writable())
        {
            return;
        }
        let mut data = shared.borrow_mut();
        if !key.is_empty() && key.as_str() != data.selected.to_string() {
            return;
        }
        let mut value = value.to_string();
        if !key.is_empty() && value.encode_utf16().count() > 500 {
            limit_day_insert(data.notes.value(&key), &mut value);
            app.set_day_memo(value.as_str().into());
        }
        if data.notes.value(&key) == value {
            return;
        }
        if data.edit.active() {
            if !data.edit.base.contains_key(key.as_str()) {
                let old = data.notes.value(&key).to_owned();
                data.edit.base.insert(key.to_string(), old);
            }
            data.edit.changed = true;
            data.edit.disconnecting = false;
            app.set_memo_pending(true);
            app.set_notes_status(Default::default());
            let weak = app.as_weak();
            let shared = Rc::downgrade(&shared);
            data.edit.debounce.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(800),
                move || {
                    if let (Some(app), Some(state)) = (weak.upgrade(), shared.upgrade()) {
                        flush(&app, &state);
                    }
                },
            );
        }
        data.notes.edit(&key, value);
    });
    let (weak, shared) = (app.as_weak(), state.clone());
    app.on_finish_memo(move || {
        let app = weak.unwrap();
        if shared.try_borrow_mut().is_err() {
            return;
        }
        finish(&app, &shared);
        if visible(&app) {
            present(&app, &mut shared.borrow_mut());
        }
    });
    let (weak, shared) = (app.as_weak(), state.clone());
    app.on_request_memo_sync(move || {
        let app = weak.unwrap();
        let origin = app.get_notes_origin();
        if !visible(&app) || origin.is_empty() || !app.get_notes_writable() {
            return;
        }
        let already_approved = shared.borrow().edit.approved.as_deref() == Some(origin.as_str());
        if already_approved {
            app.invoke_sync_memos();
        } else {
            app.set_confirm_sync(true);
        }
    });
    let (weak, shared) = (app.as_weak(), state.clone());
    app.on_sync_memos(move || {
        let app = weak.unwrap();
        let origin = app.get_notes_origin();
        if !visible(&app) || origin.is_empty() || !app.get_notes_writable() {
            return;
        }
        let mut data = shared.borrow_mut();
        data.edit.approved = Some(origin.into());
        data.edit.sync = true;
        drop(data);
        finish(&app, &shared);
    });
    let (weak, shared) = (app.as_weak(), state.clone());
    app.on_close_memos(move || {
        let app = weak.unwrap();
        if !app.get_memo_failed() {
            shared.borrow_mut().edit.closing = true;
            finish(&app, &shared);
        }
    });
    let (weak, shared) = (app.as_weak(), state.clone());
    app.on_discard_memos(move || {
        let app = weak.unwrap();
        if !app.get_memo_failed() {
            return;
        }
        app.set_memo_failed(false);
        app.set_memo_pending(false);
        clear_account(&app, &mut shared.borrow_mut());
    });
}
