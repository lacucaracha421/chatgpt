//! Keep recovery material out of ordinary board rows and search results.
//! Only a user action can create a key, open the OS store or read a key.
use super::{State, Trial};
mod secrets;
use crate::{Board, Vault};
use app_lib::library::MemoEditor;
use qrcodegen::{QrCode, QrCodeEcc};
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer, Timer};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

type Shared = Rc<RefCell<State>>;
enum Reply {
    Connected,
    Key(String),
    AskPin,
    Backup(String, Option<Box<app_lib::library::home::Snapshot>>),
}
type Answer = Result<Reply, String>;
type Check = Arc<dyn Fn(&str, &str, &str) -> Answer + Send + Sync>;
struct Session {
    epoch: Cell<u64>,
    expiry: Timer,
    owner: std::rc::Weak<RefCell<State>>,
    check: Option<Check>,
}
fn image(key: &str) -> Image {
    let Ok(qr) = QrCode::encode_text(key, QrCodeEcc::Medium) else {
        return Image::default();
    };
    let side = (qr.size() + 8) as u32;
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(side, side);
    for (i, px) in buffer.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % side, i as u32 / side);
        let value = if qr.get_module(x as i32 - 4, y as i32 - 4) {
            0
        } else {
            255
        };
        *px = Rgb8Pixel::new(value, value, value);
    }
    Image::from_rgb8(buffer)
}

/// Clear only our own clipboard entry. The sequence check and clear happen
/// under a single Windows clipboard lock; a newer copy always wins.
fn copy(app: &Trial, value: &str, fixture: bool) -> bool {
    if fixture {
        return app
            .global::<crate::AssetActions>()
            .invoke_copy(value.into());
    }
    #[cfg(windows)]
    {
        use clipboard_win::{Clipboard, formats::Unicode};
        let Ok(open) = Clipboard::new_attempts(5) else {
            return false;
        };
        if clipboard_win::set(Unicode, value).is_err() {
            return false;
        }
        let seq = clipboard_win::seq_num();
        drop(open);
        if let Some(seq) = seq {
            Timer::single_shot(Duration::from_secs(30), move || {
                if let Ok(_lock) = Clipboard::new_attempts(5) {
                    if clipboard_win::seq_num() == Some(seq) {
                        let _ = clipboard_win::empty();
                    }
                }
            });
        }
        true
    }
    #[cfg(not(windows))]
    false
}
impl Session {
    fn reset(&self, app: &Trial) {
        self.epoch.set(self.epoch.get() + 1);
        self.expiry.stop();
        let ui = app.global::<Vault>();
        if ui.get_page() == "secrets" {
            app.global::<crate::Secrets>().invoke_reset();
        }
        ui.set_busy(false);
        ui.set_page(Default::default());
        ui.set_qr(Default::default());
        ui.set_confirmed(false);
        ui.set_recovery(Default::default());
        ui.set_pin(Default::default());
        ui.set_notice(Default::default());
    }
    fn protect(&self, app: &Trial) {
        let weak = app.as_weak();
        self.expiry.start(
            slint::TimerMode::SingleShot,
            Duration::from_secs(300),
            move || {
                if let Some(app) = weak.upgrade() {
                    app.global::<Vault>().invoke_reset();
                }
            },
        );
    }
    fn run(self: &Rc<Self>, app: &Trial, op: &str) {
        let ui = app.global::<Vault>();
        let b = app.global::<Board>();
        let page = ui.get_page();
        let demo = self.check.is_some();
        if app.global::<crate::Secrets>().get_pending() && page != "secrets" && op != "back" {
            ui.set_notice("암호 메모 잠금 처리 중".into());
            return;
        }
        if page == "secrets" {
            app.global::<crate::Secrets>().invoke_act(op.into(), 0);
            return;
        }
        if page == "manage" && ui.get_busy() {
            return;
        }
        if op == "back" {
            self.reset(app);
            match page.as_str() {
                "generated" => ui.set_page("setup".into()),
                "key" | "reveal-pin" => ui.set_page("manage".into()),
                _ => {}
            }
            return;
        }
        if !ui.get_available()
            || ui.get_busy()
            || app.get_private_mode()
            || !app.get_board_open()
            || b.get_busy()
            || b.get_dirty()
        {
            return;
        }
        let mut key = String::new();
        let mut pin = String::new();
        let action = match (page.as_str(), op) {
            ("", "manage") if b.get_writable() => {
                ui.set_page("manage".into());
                return;
            }
            ("", "setup") if !b.get_ready() || demo => {
                ui.set_page("setup".into());
                self.protect(app);
                return;
            }
            ("setup", "new") => "new",
            ("setup", "device") => "device",
            ("manage", "secrets") if b.get_writable() => {
                app.global::<crate::Secrets>().invoke_act("start".into(), 0);
                return;
            }
            ("manage", "export") if b.get_writable() => "export",
            ("manage", "import") if b.get_writable() => "import",
            ("manage", "reveal") if b.get_writable() => "reveal",
            ("reveal-pin", "submit") if b.get_writable() => {
                pin = ui.get_pin().to_string();
                ui.set_pin(Default::default());
                if !(4..=8).contains(&pin.len()) || !pin.bytes().all(|c| c.is_ascii_digit()) {
                    ui.set_notice("숫자 4~8자리 입력 필요".into());
                    return;
                }
                "reveal"
            }
            ("setup" | "generated", "submit") => {
                if page == "generated" && !ui.get_confirmed() {
                    ui.set_notice("복구키 별도 보관 확인 필요".into());
                    return;
                }
                key = ui.get_recovery().trim().to_owned();
                if key.len() != 64 || !key.bytes().all(|v| v.is_ascii_hexdigit()) {
                    ui.set_notice("64자리 복구키 확인 필요".into());
                    return;
                }
                "open"
            }
            ("key" | "generated", "copy") => {
                let ok = copy(app, &ui.get_recovery(), demo);
                ui.set_notice(
                    if ok {
                        "복사 완료 · 새로 복사한 값이 없으면 30초 후 지우기"
                    } else {
                        "복사 실패"
                    }
                    .into(),
                );
                return;
            }
            _ => return,
        };
        let context = self.owner.upgrade().and_then(|owner| {
            let data = owner.borrow();
            Some((
                data.root.clone()?,
                data.edit
                    .writer
                    .clone()
                    .or_else(|| data.asset_writer.borrow().clone()),
            ))
        });
        if !demo && (!app.get_allow_memo_edit() || context.is_none()) {
            return;
        }
        let check = self.check.clone();
        ui.set_busy(true);
        ui.set_notice(Default::default());
        self.epoch.set(self.epoch.get() + 1);
        let epoch = self.epoch.get();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let reply = (|| -> Answer {
                if let Some(check) = check {
                    return check(action, &key, &pin);
                }
                if action == "new" {
                    return MemoEditor::pc_generate_note_key().map(Reply::Key);
                }
                let (root, writer) = context.ok_or("라이브러리 연결 확인 필요")?;
                let editor = crate::asset_actions::editing::editor(Some(root), writer)
                    .map_err(String::from)?;
                if matches!(action, "export" | "import") {
                    let dialog =
                        rfd::FileDialog::new().add_filter("Lakomics 암호화 메모", &["lakonotes"]);
                    if action == "export" {
                        if let Some(mut path) =
                            dialog.set_file_name("lakomics-notes.lakonotes").save_file()
                        {
                            if path.extension().is_none() {
                                path.set_extension("lakonotes");
                            }
                            let count = editor.inner.pc_export_notes(&path)?;
                            return Ok(Reply::Backup(
                                format!("암호화 백업 저장 완료 · {count}개"),
                                None,
                            ));
                        }
                    } else if let Some(path) = dialog.pick_file() {
                        let count = editor.inner.pc_import_notes(&path)?;
                        let view = editor.inner.snapshot().map(Box::new);
                        let result = if view.is_some() {
                            format!("사본 {count}개 추가 완료 · 기존 메모 유지")
                        } else {
                            "사본 추가 완료 · 목록 다시 열기 필요".into()
                        };
                        return Ok(Reply::Backup(result, view));
                    }
                    return Ok(Reply::Backup("파일 선택 취소".into(), None));
                }
                if action == "reveal" {
                    return editor
                        .inner
                        .pc_reveal_note_key(&pin)
                        .map(|k| k.map(Reply::Key).unwrap_or(Reply::AskPin));
                }
                editor
                    .inner
                    .pc_open_notes((action == "open").then_some(key.as_str()))?;
                Ok(Reply::Connected)
            })();
            let _ = tx.send(reply);
        });
        let (weak, this) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let reply = rx.await.unwrap_or_else(|_| Err("메모 연결 실패".into()));
            let Some(app) = weak.upgrade() else { return };
            if this.epoch.get() != epoch || !app.get_board_open() || app.get_private_mode() {
                return;
            }
            let ui = app.global::<Vault>();
            ui.set_busy(false);
            match reply {
                Ok(Reply::Key(value)) => {
                    ui.set_qr(image(&value));
                    ui.set_recovery(value.into());
                    ui.set_confirmed(false);
                    ui.set_page(if action == "new" { "generated" } else { "key" }.into());
                    this.protect(&app);
                }
                Ok(Reply::Backup(message, view)) => {
                    ui.set_notice(message.into());
                    if let (Some(view), Some(owner)) = (view, this.owner.upgrade()) {
                        let mut data = owner.borrow_mut();
                        data.notes = (*view).into();
                        data.edit.changed = true;
                        super::present(&app, &mut data);
                        super::board::publish(&app, &data);
                        drop(data);
                        super::editor::finish(&app, &owner);
                    }
                }
                Ok(Reply::AskPin) => {
                    ui.set_page("reveal-pin".into());
                    this.protect(&app);
                }
                Ok(Reply::Connected) => {
                    this.reset(&app);
                    if !demo {
                        app.invoke_load_board();
                    }
                }
                Err(e) => ui.set_notice(e.into()),
            }
        })
        .unwrap();
    }
}

fn bind(app: &Trial, session: Session, available: bool) {
    let state = Rc::new(session);
    secrets::bind(app, state.clone());
    let ui = app.global::<Vault>();
    ui.set_available(available);
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_reset(move || s.reset(&weak.unwrap()));
    let weak = app.as_weak();
    ui.on_action(move |op| state.run(&weak.unwrap(), &op));
}
pub(super) fn attach(app: &Trial, state: &Shared) {
    bind(
        app,
        Session {
            epoch: Cell::default(),
            expiry: Default::default(),
            owner: Rc::downgrade(state),
            check: None,
        },
        state.borrow().root.is_some() && app.get_allow_memo_edit(),
    );
}

// This check is installed only on the disposable desktop gallery. It never
// invokes the OS credential store, a real device PIN or the system clipboard.
pub(crate) fn check_access(app: &Trial) {
    let fixture: Check = Arc::new(|op, key, pin| match op {
        "new" => MemoEditor::pc_generate_note_key().map(Reply::Key),
        "open" if key.len() == 64 => Ok(Reply::Connected),
        "reveal" if pin.is_empty() => Ok(Reply::AskPin),
        "reveal" if pin == "6735" => Ok(Reply::Key("5a".repeat(32))),
        _ => Err("입력 확인 필요".into()),
    });
    bind(
        app,
        Session {
            epoch: Cell::default(),
            expiry: Default::default(),
            owner: Default::default(),
            check: Some(fixture),
        },
        true,
    );
}
