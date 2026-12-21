//! Decrypted fields are kept out of calendar, search, recents and board data.
//! The PIN session and the short single-field reveal have independent timers.
use super::{copy, Session};
use crate::{home_notes::Editor, Board, SecretField, SecretRow, Secrets, Trial, Vault};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, VecModel, Timer};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone)]
enum Backend {
    Device(Arc<Editor>),
    Check(Arc<dyn Fn(&str, Value) -> Result<Value, String> + Send + Sync>),
}
impl Backend {
    fn call(&self, op: &str, input: Value) -> Result<Value, String> {
        match self {
            Self::Device(e) => e.inner.pc_secret_notes(op, input),
            Self::Check(f) => f(op, input),
        }
    }
    fn touch(&self) -> bool {
        match self {
            Self::Device(e) => e.inner.pc_touch_secrets(),
            Self::Check(_) => true,
        }
    }
    fn lock(&self) {
        if let Self::Device(e) = self {
            e.inner.pc_lock_secrets();
        }
    }
}
const TIMEOUT: Duration = Duration::from_secs(300);
#[derive(Default)]
struct Private {
    owner: std::rc::Weak<RefCell<super::State>>,
    backend: RefCell<Option<Backend>>,
    rows: RefCell<Vec<Value>>,
    current: Cell<Option<usize>>,
    undo: Timer,
    restore: RefCell<Option<Value>>,
    idle: Timer,
    hide: Timer,
    last: Cell<Option<Instant>>,
    touch: Cell<Option<Instant>>,
    pending: Cell<bool>,
}
fn text(row: &Value, key: &str) -> slint::SharedString {
    row[key].as_str().unwrap_or_default().into()
}
fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}
fn erase_editor(ui: &Secrets) {
    ui.set_exposed(-1);
    ui.set_pin(Default::default());
    ui.set_again(Default::default());
    ui.set_key(Default::default());
    ui.set_title(Default::default());
    ui.set_memo(Default::default());
    ui.set_fields(Default::default());
    ui.set_dirty(false);
    ui.set_deleted(false);
    ui.set_read_only_note(true);
    ui.set_can_trash(false);
    ui.set_can_undo(false);
    ui.set_conflict(Default::default());
}

impl Private {
    fn present(&self, app: &Trial) {
        let ui = app.global::<Secrets>();
        self.current.set(None);
        self.hide.stop();
        erase_editor(&ui);
        ui.set_rows(model(
            self.rows
                .borrow()
                .iter()
                .map(|row| SecretRow {
                    title: if row["title"].as_str().unwrap_or_default().trim().is_empty() {
                        "제목 없는 암호 메모".into()
                    } else {
                        text(row, "title")
                    },
                    status: if row["deleted"] == true {
                        "휴지통"
                    } else if row["conflict"] == true {
                        "변경 충돌"
                    } else if row["conflictCopy"] == true {
                        "충돌 사본"
                    } else if row["archived"] == true {
                        "보관됨"
                    } else {
                        ""
                    }
                    .into(),
                })
                .collect(),
        ));
        ui.set_screen("list".into());
    }
    fn open(&self, app: &Trial, index: Option<usize>) {
        let ui = app.global::<Secrets>();
        let rows = self.rows.borrow();
        let r = if let Some(i) = index {
            let Some(r) = rows.get(i) else { return };
            r
        } else {
            &Value::Null
        };
        self.current.set(index);
        self.hide.stop();
        erase_editor(&ui);
        ui.set_deleted(r["deleted"] == true);
        ui.set_conflict(
            if r["conflict"] == true {
                "resolve"
            } else if r["conflictCopy"] == true {
                "dismiss"
            } else {
                ""
            }
            .into(),
        );
        let locked = r["readOnly"] == true || !ui.get_conflict().is_empty();
        ui.set_can_trash(index.is_some() && !locked);
        ui.set_read_only_note(locked || ui.get_deleted());
        ui.set_title(text(r, "title"));
        ui.set_memo(text(r, "memo"));
        let fields = if index.is_none() {
            vec![SecretField::default()]
        } else {
            r["fields"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|f| SecretField {
                    id: text(f, "id"),
                    rank: text(f, "order"),
                    label: text(f, "label"),
                    value: text(f, "value"),
                })
                .collect()
        };
        ui.set_fields(model(fields));
        ui.set_screen("edit".into());
    }
    fn draft(&self, ui: &Secrets) -> Value {
        let rows = self.rows.borrow();
        let row = self
            .current
            .get()
            .and_then(|i| rows.get(i))
            .unwrap_or(&Value::Null);
        let fields=ui.get_fields().iter().map(|f|json!({"id":f.id.as_str(),"order":f.rank.as_str(),"label":f.label.as_str(),"value":f.value.as_str()})).collect::<Vec<_>>();
        json!({"id":text(row,"id").as_str(),"revision":row["localRevision"],"title":ui.get_title().as_str(),"memo":ui.get_memo().as_str(),"fields":fields})
    }
    fn reset(self: &Rc<Self>, app: &Trial) {
        let ui = app.global::<Secrets>();
        if ui.get_dirty() && !ui.get_read_only_note() && !self.pending.get() {
            self.request(app, "save", self.draft(&ui), true);
        }
        self.last.set(None);
        self.touch.set(None);
        self.rows.borrow_mut().clear();
        self.current.set(None);
        self.undo.stop();
        self.restore.borrow_mut().take();
        self.idle.stop();
        self.hide.stop();
        ui.set_screen(Default::default());
        ui.set_rows(Default::default());
        erase_editor(&ui);
        if let Some(store) = self.backend.borrow_mut().take() {
            // A pending operation will lock immediately after returning.
            if !self.pending.get() {
                store.lock();
            }
        }
    }
    fn activity(&self, app: &Trial) -> bool {
        if app.global::<Vault>().get_page() != "secrets" {
            return false;
        }
        let expired = self.last.get().is_some_and(|i| i.elapsed() >= TIMEOUT);
        let refresh = self
            .touch
            .get()
            .is_some_and(|i| i.elapsed() >= Duration::from_secs(60));
        let unlocked = matches!(
            app.global::<Secrets>().get_screen().as_str(),
            "list" | "edit" | "ask"
        );
        if expired
            || (unlocked && refresh && !self.backend.borrow().as_ref().is_some_and(Backend::touch))
        {
            app.global::<Vault>().invoke_reset();
            return false;
        }
        if refresh || self.touch.get().is_none() {
            self.touch.set(Some(Instant::now()));
        }
        self.last.set(Some(Instant::now()));
        let weak = app.as_weak();
        self.idle
            .start(slint::TimerMode::SingleShot, TIMEOUT, move || {
                if let Some(app) = weak.upgrade() {
                    app.global::<Vault>().invoke_reset();
                }
            });
        true
    }
    fn request(self: &Rc<Self>, app: &Trial, op: &'static str, arg: Value, lock: bool) {
        if self.pending.get() {
            return;
        }
        let Some(store) = self.backend.borrow().clone() else {
            return;
        };
        self.pending.set(true);
        app.global::<Secrets>().set_pending(true);
        let vault = app.global::<Vault>();
        vault.set_busy(true);
        vault.set_notice(Default::default());
        let (tx, rx) = futures_channel::oneshot::channel();
        let deleted = (op == "trash").then(|| arg["id"].clone());
        let worker = store.clone();
        std::thread::spawn(move || {
            let result = worker.call(op, arg);
            if lock {
                worker.lock();
            }
            let _ = tx.send(result);
        });
        let (weak, this) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let response = rx
                .await
                .unwrap_or_else(|_| Err("암호 메모 처리 실패".into()));
            this.pending.set(false);
            let Some(app) = weak.upgrade() else {
                store.lock();
                return;
            };
            app.global::<Secrets>().set_pending(false);
            // Follow the same per-session sync approval as ordinary board saves.
            // An old writer cannot enqueue work for a newly connected vault.
            if response.is_ok() && matches!(op, "save" | "trash" | "restore" | "resolve") {
                if let (Backend::Device(editor), Some(owner)) = (&store, this.owner.upgrade()) {
                    let mut data = owner.borrow_mut();
                    if data
                        .edit
                        .writer
                        .as_ref()
                        .is_some_and(|w| Arc::ptr_eq(w, editor))
                    {
                        data.edit.changed = true;
                        drop(data);
                        super::super::editor::finish(&app, &owner);
                    }
                }
            }
            let vault = app.global::<Vault>();
            if lock
                || this.backend.borrow().is_none()
                || vault.get_page() != "secrets"
                || app.get_private_mode()
                || !app.get_board_open()
            {
                store.lock();
                if response.is_err() && op == "save" {
                    app.set_notes_status("암호 메모 저장 실패".into());
                    app.global::<Board>()
                        .set_error("암호 메모 저장 실패".into());
                }
                return;
            }
            vault.set_busy(false);
            let ui = app.global::<Secrets>();
            match response {
                Err(reason) => {
                    if op == "status" || reason == "암호 메모 잠금 해제 필요" {
                        ui.set_dirty(false);
                        vault.invoke_reset();
                        vault.set_page("manage".into());
                    }
                    vault.set_notice(reason.into());
                }
                Ok(result) if op == "status" => ui.set_screen(text(&result, "gate")),
                Ok(mut result) => {
                    this.rows.replace(
                        result["notes"]
                            .as_array_mut()
                            .map(std::mem::take)
                            .unwrap_or_default(),
                    );
                    this.present(&app);
                    this.touch.set(Some(Instant::now()));
                    this.activity(&app);
                    if result["copied"] == true {
                        vault.set_notice("다른 기기 변경과 충돌 · 사본 저장 완료".into());
                    } else if let Some(id) = deleted {
                        vault.set_notice("암호 메모 휴지통 이동 완료".into());
                        if let Some(row) = this.rows.borrow().iter().find(|r| r["id"] == id && r["deleted"] == true) {
                            this.restore.replace(Some(json!({"id":id, "revision":row["localRevision"]})));
                            ui.set_can_undo(true);
                            let weak = app.as_weak();
                            let state = Rc::downgrade(&this);
                            this.undo.start(slint::TimerMode::SingleShot, std::time::Duration::from_secs(8), move || {
                                if let (Some(app), Some(state)) = (weak.upgrade(), state.upgrade()) {
                                    state.restore.borrow_mut().take();
                                    app.global::<Secrets>().set_can_undo(false);
                                }
                            });
                        }
                    } else if op == "restore" {
                        vault.set_notice("암호 메모 복원 완료".into());
                    } else if op == "save" {
                        vault.set_notice("암호 메모 저장 완료".into());
                    }
                }
            }
        })
        .unwrap();
    }

    fn act(self: &Rc<Self>, app: &Trial, session: &Session, op: &str, index: i32) {
        let v = app.global::<Vault>();
        let ui = app.global::<Secrets>();
        let b = app.global::<Board>();
        if !app.get_board_open() || app.get_private_mode() {
            return;
        }
        if op == "start"
            && v.get_page() == "manage"
            && b.get_writable()
            && !b.get_busy()
            && !b.get_dirty()
            && !v.get_busy()
        {
            if self.pending.get() {
                v.set_notice("이전 작업 마무리 중".into());
                return;
            }
            let store = if session.check.is_some() {
                Some(fixture())
            } else {
                session
                    .owner
                    .upgrade()
                    .and_then(|s| s.borrow().edit.writer.clone())
                    .map(Backend::Device)
            };
            let Some(store) = store else {
                v.set_notice("메모 편집 연결 필요".into());
                return;
            };
            self.backend.replace(Some(store));
            v.set_page("secrets".into());
            self.activity(app);
            self.request(app, "status", Value::Null, false);
            return;
        }
        if !self.activity(app) {
            return;
        }
        if op == "lock" {
            v.invoke_reset();
            return;
        }
        if v.get_busy() {
            return;
        }
        v.set_notice(Default::default());
        let screen = ui.get_screen();
        let at = index as usize;
        let writable = screen == "edit" && !ui.get_read_only_note();
        match (screen.as_str(), op) {
            ("list", "undo") if ui.get_can_undo() => {
                ui.set_can_undo(false);
                if let Some(arg) = self.restore.borrow_mut().take() {
                    self.request(app, "restore", arg, false);
                }
            }
            ("edit", "review") if !ui.get_dirty() && !ui.get_conflict().is_empty() => {
                let op = if ui.get_conflict() == "resolve" {
                    "resolve"
                } else {
                    "dismiss"
                };
                self.request(app, op, self.draft(&ui), false)
            }
            ("edit", "back") if !ui.get_dirty() => self.present(app),
            ("edit", "save" | "submit" | "back") if writable && ui.get_dirty() => {
                self.request(app, "save", self.draft(&ui), false)
            }
            ("reset", "back") => {
                erase_editor(&ui);
                ui.set_screen("unlock".into());
            }
            (_, "back") => {
                v.invoke_reset();
                v.set_page("manage".into());
            }
            ("unlock", "reset") => {
                erase_editor(&ui);
                ui.set_screen("reset".into());
            }
            ("set" | "unlock" | "reset", "submit") => {
                let pin = ui.get_pin();
                if !(4..=8).contains(&pin.len()) || !pin.bytes().all(|ch| ch.is_ascii_digit()) {
                    v.set_notice("PIN은 숫자 4~8자리로 입력".into());
                    return;
                }
                if screen != "unlock" && pin != ui.get_again() {
                    v.set_notice("새 PIN과 확인 값이 다릅니다.".into());
                    return;
                }
                let payload = json!({"pin":pin.as_str(),"key":ui.get_key().trim()});
                erase_editor(&ui);
                self.request(
                    app,
                    match screen.as_str() {
                        "set" => "set",
                        "reset" => "reset",
                        _ => "unlock",
                    },
                    payload,
                    false,
                );
            }
            ("list", "new") => self.open(app, None),
            ("list", "open") => self.open(app, Some(at)),
            ("edit", "trash" | "restore") if ui.get_can_trash() && !ui.get_dirty()
                && ui.get_deleted() == (op == "restore") => {
                ui.set_exposed(-1);
                self.request(
                    app,
                    if op == "trash" { "trash" } else { "restore" },
                    self.draft(&ui),
                    false,
                );
            }
            ("edit", "add" | "remove") if writable => {
                let mut fields: Vec<_> = ui.get_fields().iter().collect();
                if op == "remove" && at < fields.len() {
                    fields.remove(at);
                } else if op == "add" && fields.len() < 200 {
                    fields.push(Default::default());
                } else {
                    return;
                }
                self.hide.stop();
                ui.set_exposed(-1);
                ui.set_fields(model(fields));
                ui.set_dirty(true);
            }
            ("edit", "reveal") if at < ui.get_fields().row_count() => {
                self.hide.stop();
                if ui.get_exposed() == index {
                    ui.set_exposed(-1);
                    return;
                }
                ui.set_exposed(index);
                let weak = app.as_weak();
                self.hide.start(
                    slint::TimerMode::SingleShot,
                    Duration::from_secs(10),
                    move || {
                        if let Some(app) = weak.upgrade() {
                            app.global::<Secrets>().set_exposed(-1);
                        }
                    },
                );
            }
            ("edit", "copy") => {
                if let Some(field) = ui.get_fields().row_data(at).filter(|f| !f.value.is_empty()) {
                    v.set_notice(
                        if copy(app, &field.value, session.check.is_some()) {
                            "복사 완료 · 새로 복사한 값이 없으면 30초 후 지우기"
                        } else {
                            "복사 실패"
                        }
                        .into(),
                    );
                }
            }
            _ => {}
        }
    }
}

pub(super) fn bind(app: &Trial, session: Rc<Session>) {
    let state = Rc::new(Private {
        owner: session.owner.clone(),
        ..Default::default()
    });
    let ui = app.global::<Secrets>();
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_reset(move || s.reset(&weak.unwrap()));
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_activity(move || {
        s.activity(&weak.unwrap());
    });
    let weak = app.as_weak();
    ui.on_act(move |op, i| state.act(&weak.unwrap(), &session, &op, i));
}

fn fixture() -> Backend {
    Backend::Check(Arc::new(|op, arg| match op {
        "status" => Ok(json!({"gate":"unlock"})),
        "unlock" if arg["pin"] == "6735" => Ok(
            json!({"notes":[{"id":"trial","title":"시험 항목","localRevision":1,"fields":[{"id":"a","order":"V","label":"계정","value":"example"}]}]}),
        ),
        "save" => Ok(json!({"notes":[arg]})),
        _ => Err("입력 확인 필요".into()),
    }))
}
