//! Secondary settings pages. Run file scans and library work off the UI thread.
use crate::{home_notes::Editor, PcTools, ToolRow, Trial};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Duration,
};

mod metadata;
mod activity;
pub(crate) mod pet;
pub(crate) mod exchange;
mod uploads;
mod jobs;
mod sync_issues;
mod backups;
pub(crate) mod switch;
pub(crate) mod system;
type Writer = Rc<dyn Fn() -> Option<Arc<Editor>>>;
type JobResult<T> = Result<T, String>;

struct Session {
    root: PathBuf,
    writer: Writer,
    metadata: RefCell<metadata::Folder>,
    chosen: RefCell<Option<PathBuf>>,
    backups: RefCell<serde_json::Value>,
    jobs: jobs::Manager,
    activity: activity::Center,
    uploads: uploads::Manager,
    exchange: exchange::Manager,
    pet: Rc<pet::Controller>,
}

fn row(
    label: impl Into<slint::SharedString>,
    detail: impl Into<slint::SharedString>,
    action: &str,
    verb: &str,
) -> ToolRow {
    ToolRow {
        label: label.into(),
        detail: detail.into(),
        action: action.into(),
        verb: verb.into(),
        ..Default::default()
    }
}
fn present(app: &Trial, title: &str, status: &str, rows: Vec<ToolRow>) {
    let ui = app.global::<PcTools>();
    ui.set_heading(title.into());
    ui.set_status(status.into());
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
}
fn ask(app: &Trial, op: &str, question: &str, approve: &str) {
    let ui = app.global::<PcTools>();
    ui.set_inline_review(
        matches!(op, "import" | "recover" | "confirm:characterEvidenceRetention" | "confirm:cloudBackfill")
            || op.starts_with("confirm:clear:")
            || (op == "create" && !app.get_server_enabled())
            || (op == "open" && !app.get_allow_asset_edit() && !app.get_server_enabled()),
    );
    ui.set_question(question.into());
    ui.set_approve(approve.into());
    ui.set_pending(op.into());
}

#[derive(Clone, Default)]
struct Progress(Arc<Mutex<Option<String>>>);
impl Progress {
    fn set(&self, value: String) {
        *self.0.lock().unwrap() = Some(value);
    }
}

fn run<T: Send + 'static>(
    app: &Trial,
    label: &str,
    job: impl FnOnce(Progress) -> JobResult<T> + Send + 'static,
    finish: impl FnOnce(&Trial, T) + 'static,
) {
    let ui = app.global::<PcTools>();
    if ui.get_busy() {
        return;
    }
    ui.set_busy(true);
    ui.set_status(label.into());
    let (tx, rx) = futures_channel::oneshot::channel();
    let progress = Progress::default();
    let updates = progress.clone();
    let weak = app.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(150), move || {
        if let Some(app) = weak.upgrade() {
            if let Some(message) = updates.0.lock().unwrap().take() {
                app.global::<PcTools>().set_status(message.into());
            }
        }
    });
    std::thread::spawn(move || {
        let _ = tx.send(job(progress));
    });
    let weak = app.as_weak();
    slint::spawn_local(async move {
        let result = rx.await.unwrap_or_else(|_| Err("작업 중단".into()));
        timer.stop();
        if let Some(app) = weak.upgrade() {
            let ui = app.global::<PcTools>();
            ui.set_busy(false);
            match result {
                Ok(output) => finish(&app, output),
                Err(message) => ui.set_status(message.into()),
            }
        }
    })
    .unwrap();
}

pub(crate) fn attach(app: &Trial, root: PathBuf, writer: Writer) {
    let state = Rc::new(Session {
        root,
        writer,
        metadata: Default::default(),
        chosen: Default::default(),
        backups: Default::default(),
        jobs: Default::default(),
        activity: Default::default(),
        uploads: Default::default(),
        exchange: Default::default(),
        pet: Default::default(),
    });
    system::bind(&state);
    jobs::attach(app, &state);
    activity::attach(app, &state);
    uploads::attach(app, &state);
    exchange::attach(app, &state);
    let ui = app.global::<PcTools>();
    ui.set_available(true);
    ui.set_writable(app.get_allow_asset_edit());
    let weak = app.as_weak();
    ui.on_act(move |action| {
        let Some(app) = weak.upgrade() else { return };
        let ui = app.global::<PcTools>();
        if !app.get_settings_open() || app.get_private_mode() || ui.get_busy() {
            return;
        }
        match ui.get_page().as_str() {
            "pet" => pet::handle(&app, &state.pet, &action),
            "system" => system::handle(&app, &action),
            "issues" if app.get_allow_asset_edit() => sync_issues::handle(&app, &state, &action),
            "jobs" if app.get_allow_asset_edit() => jobs::handle(&app, &state, &action),
            "uploads" if app.get_allow_asset_edit() => uploads::handle(&app, &state, &action),
            "exchange" => exchange::handle(&app, &state, &action),
            "exchange-settings" => exchange::settings(&app, &action),
            "activity" => activity::handle(&app, &state, &action),
            "library" => switch::handle(&app, &state, &action),
            "backups" if app.get_allow_asset_edit() => backups::handle(&app, &state, &action),
            "metadata" if app.get_allow_asset_edit() && !app.get_safe_only() => {
                metadata::handle(&app, &state, &action)
            }
            _ => {}
        }
    });
}

pub(crate) fn jobs_running(app: &Trial) -> bool {
    let ui = app.global::<PcTools>();
    let running = ui.get_active_jobs() > 0;
    if running {
        ui.set_status("진행 중인 자동 작업을 마치거나 중지한 뒤 종료 가능".into());
    }
    running
}
