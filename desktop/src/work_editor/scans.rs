//! Serial background scans. A user request can interrupt the due queue between requests.
use super::*;
use std::{
    cell::Cell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

pub(super) struct Scans {
    library: Rc<Library>,
    timer: slint::Timer,
    active: RefCell<Option<Arc<AtomicBool>>>,
    manual: Cell<bool>,
    next: RefCell<Option<String>>,
}

impl Drop for Scans {
    fn drop(&mut self) {
        if let Some(flag) = self.active.get_mut() {
            flag.store(false, Ordering::Release);
        }
    }
}
impl Scans {
    pub fn attach(app: &Trial, library: Rc<Library>) -> Rc<Self> {
        let scans = Rc::new(Self {
            library,
            timer: Default::default(),
            active: Default::default(),
            manual: Cell::new(false),
            next: Default::default(),
        });
        let weak = app.as_weak();
        let queue = Rc::downgrade(&scans);
        scans.timer.start(
            slint::TimerMode::Repeated,
            Duration::from_secs(30),
            move || {
                let (Some(app), Some(scans)) = (weak.upgrade(), queue.upgrade()) else {
                    return;
                };
                if app.get_auto_assets()
                    && app.get_idle_work()
                    && !app_lib::pc_workload::restricted()
                    && app.get_allow_asset_edit()
                    && !app.get_private_mode()
                    && scans.active.borrow().is_none()
                    && scans.library.has_writer()
                {
                    scans.start(&app, None);
                }
            },
        );
        scans
    }
    pub fn manual(self: &Rc<Self>, app: &Trial, id: String) {
        let ui = app.global::<WorkEdit>();
        let current = self.active.borrow().clone();
        if let Some(flag) = current {
            flag.store(false, Ordering::Release);
            if self.manual.get() {
                ui.set_scan_status("수집 중지 중…".into());
            } else {
                *self.next.borrow_mut() = Some(id);
                ui.set_scan_status("수집 대기 중…".into());
            }
        } else {
            self.start(app, Some(id));
        }
    }
    fn start(self: &Rc<Self>, app: &Trial, work: Option<String>) {
        let manual = work.is_some();
        self.manual.set(manual);
        let active = Arc::new(AtomicBool::new(true));
        *self.active.borrow_mut() = Some(active.clone());
        let queue = Rc::downgrade(self);
        let ui = app.global::<WorkEdit>();
        if manual {
            ui.set_scan_status("수집 준비 중…".into());
            ui.set_notice("".into());
        }
        let weak = app.as_weak();
        let changed = Arc::new(AtomicBool::new(false));
        let writes = changed.clone();
        self.library.write(
            app,
            move |db| {
                let report = RefCell::new(String::new());
                let progress = |done: usize, total: usize, found: usize, errors: usize| {
                    if done > 0 {
                        writes.store(true, Ordering::Release);
                    }
                    if !manual {
                        return;
                    }
                    let _ = weak.upgrade_in_event_loop(move |app| {
                        app.global::<WorkEdit>()
                            .set_scan_status(format!("수집 중 {done}/{total} · 중지").into());
                    });
                    *report.borrow_mut() = format!(
                        "총 {total}권 · 이미지 보유 {found}권 · 미발견 {}권 · 실패 {errors}권",
                        done - found - errors
                    );
                };
                db.inner.pc_scan_books(
                    work.as_deref(),
                    || active.load(Ordering::Acquire),
                    progress,
                )?;
                Ok(report.into_inner())
            },
            move |app, result| {
                let Some(queue) = queue.upgrade() else { return };
                queue.active.borrow_mut().take();
                let ui = app.global::<WorkEdit>();
                if manual {
                    ui.set_scan_status("".into());
                    if ui.get_opened() && ui.get_page() == "more" && !app.get_private_mode() {
                        ui.set_notice(result.unwrap_or_else(str::to_owned).into());
                    }
                }
                if changed.load(Ordering::Acquire) && !app.get_private_mode() {
                    if app.get_works_open() && !app.get_works_loading() {
                        app.invoke_read_works();
                    } else if app.get_work_dialog() && !app.get_works_open() {
                        let info = app.get_work_info();
                        app.set_chosen_volume(info.volume_index);
                        app.invoke_show_work(-1, info.id);
                    }
                }
                let next = queue.next.borrow_mut().take();
                if let Some(id) = next {
                    if app.get_allow_asset_edit() && !app.get_private_mode() {
                        queue.start(&app, Some(id));
                    } else {
                        ui.set_scan_status("".into());
                    }
                }
            },
        );
    }
}
