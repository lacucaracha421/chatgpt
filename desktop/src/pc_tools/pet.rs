//! Native pet editor and independent transparent window. They share a decoded
//! sheet, but each has its own playhead so previews never replace task feedback.
use super::*;
use app_lib::pc_pet::{self as api, Change, Playback, Settings};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::{cell::Cell, time::Instant};
mod overlay;
mod motion;
use motion::{Player, NAMES};

struct Pet {
    settings: Settings,
    sheet: Image,
    pets: Vec<api::PetInfo>,
    fallback: bool,
}
impl Pet {
    fn name(&self) -> &str {
        self.pets
            .iter()
            .find(|p| p.id == self.settings.pet_id)
            .map(|p| p.name.as_str())
            .unwrap_or("킴 파인")
    }
}
#[derive(Default)]
pub(crate) struct Controller {
    pet: RefCell<Option<Pet>>,
    busy: Cell<bool>,
    preview: Cell<u8>,
    player: RefCell<Player>,
    timer: Timer,
    overlay: RefCell<Option<overlay::Overlay>>,
}
fn prefs() -> Option<PathBuf> {
    crate::library::comics::machine_file().map(PathBuf::from)
}

impl Controller {
    pub(crate) fn stop(&self) {
        self.timer.stop();
        self.overlay.borrow_mut().take();
    }
    fn start(self: &Rc<Self>, app: &Trial) {
        let weak = app.as_weak();
        let ctrl = Rc::downgrade(self);
        let tick = move || {
            let (Some(app), Some(ctrl)) = (weak.upgrade(), ctrl.upgrade()) else {
                return;
            };
            let ui = app.global::<PcTools>();
            let pet = ctrl.pet.borrow();
            let Some(pet) = pet.as_ref() else {
                return;
            };
            let editor =
                ui.get_page() == "pet" && app.get_settings_open() && !app.get_private_mode();
            if !editor && !pet.settings.enabled {
                ctrl.timer.stop();
                return;
            }
            let reduce = match app.get_motion_choice() {
                0 => app.get_system_reduced_motion(),
                2 => true,
                _ => false,
            };
            let now = Instant::now();
            if editor {
                let row = ctrl.preview.get();
                let frame = ctrl
                    .player
                    .borrow_mut()
                    .frame(&pet.settings, row, now, reduce);
                if frame != ui.get_pet_frame() {
                    ui.set_pet_frame(frame);
                }
            }
            let mut overlay = ctrl.overlay.borrow_mut();
            if let Some(window) = overlay.as_mut() {
                window.tick(&pet.settings, now, reduce, app.get_private_mode());
            }
        };
        tick();
        self.timer
            .start(TimerMode::Repeated, Duration::from_millis(40), tick);
    }
    fn sync(self: &Rc<Self>, app: &Trial, reset: bool) -> JobResult<()> {
        let pet = self.pet.borrow();
        let Some(pet) = pet.as_ref() else {
            return Ok(());
        };
        let mut slot = self.overlay.borrow_mut();
        if !pet.settings.enabled {
            slot.take();
        } else {
            if slot.is_none() {
                *slot = Some(overlay::Overlay::new(app, self)?);
            }
            slot.as_mut().unwrap().apply(pet, reset)?;
        }
        Ok(())
    }
    pub(crate) fn live(&self) -> bool {
        self.overlay.borrow().is_some()
    }
    pub(crate) fn motion(&self) -> Option<u8> {
        self.overlay.borrow().as_ref().map(|w| w.row())
    }
    pub(crate) fn size(&self) -> Option<slint::PhysicalSize> {
        self.overlay.borrow().as_ref().map(|w| w.size())
    }
}

fn pair(
    title: impl Into<slint::SharedString>,
    detail: impl Into<slint::SharedString>,
    minus: (&str, &str),
    plus: (&str, &str),
) -> ToolRow {
    ToolRow {
        alternate: minus.0.into(),
        secondary: minus.1.into(),
        ..row(title, detail, plus.0, plus.1)
    }
}
fn display(app: &Trial, ctrl: &Controller, note: &str) {
    let ui = app.global::<PcTools>();
    if ui.get_page() != "pet" || app.get_private_mode() {
        return;
    }
    let pet = ctrl.pet.borrow();
    let Some(pet) = pet.as_ref() else {
        return;
    };
    let s = &pet.settings;
    let row_id = ctrl.preview.get();
    let motion = motion::playback(s, row_id);
    let name = NAMES[row_id as usize];
    ui.set_pet_sheet(pet.sheet.clone());
    ui.set_pet_ready(true);
    ui.set_pet_row(i32::from(row_id));
    ui.set_pet_caption(format!("{} · {name} · {}%", pet.name(), motion.speed).into());
    let mut rows = vec![
        pair(
            "바탕화면 펫",
            if s.enabled {
                "표시 중 · 펫을 끌어 위치 변경"
            } else {
                "숨김 · 설정에서 미리보기 가능"
            },
            ("reset", "위치 초기화"),
            ("toggle", if s.enabled { "숨기기" } else { "표시" }),
        ),
        pair(
            format!("표시 크기 · {}%", s.size * 100 / 192),
            "50%에서 150%까지 조절",
            ("smaller", "작게"),
            ("larger", "크게"),
        ),
        row(
            "Lakomics 작업 연동",
            if s.follow_lakomics {
                "실행 · 대기 · 완료 · 실패 동작 사용"
            } else {
                "작업 상태와 무관하게 대기 동작 사용"
            },
            "follow",
            if s.follow_lakomics {
                "연동 끄기"
            } else {
                "연동 켜기"
            },
        ),
        pair(
            format!("{name} · 속도 {}%", motion.speed),
            "동작마다 별도로 저장",
            ("slower", "느리게"),
            ("faster", "빠르게"),
        ),
        row(
            format!("{name} · 반복 재생"),
            if motion.repeat {
                "동작이 바뀔 때까지 반복"
            } else {
                "한 번 재생 후 마지막 자세 유지"
            },
            "repeat",
            if motion.repeat {
                "반복 끄기"
            } else {
                "반복 켜기"
            },
        ),
        row(
            "펫 추가",
            "pet.json과 투명 이미지가 든 ZIP 선택 또는 끌어 놓기",
            "choose",
            "ZIP 가져오기",
        ),
    ];
    let mut choice = |id: &str, name: &str, info: &str| {
        let current = s.pet_id == id;
        rows.push(ToolRow {
            disabled: current,
            ..row(
                name,
                info,
                &format!("select:{id}"),
                if current { "선택됨" } else { "선택" },
            )
        });
    };
    choice(api::BUILTIN, "킴 파인", "기본 펫");
    for p in &pet.pets {
        choice(&p.id, &p.name, &p.description);
    }
    let help = if pet.fallback {
        "선택한 펫을 열 수 없어 기본 펫으로 표시"
    } else {
        "미리보기와 바탕화면 동작은 별도로 재생"
    };
    present(
        app,
        "바탕화면 펫",
        if note.is_empty() { help } else { note },
        rows,
    );
}

fn load(path: PathBuf, loaded: String, op: Change) -> JobResult<api::View> {
    let mut view = api::update(&path, &loaded, op)?;
    if view.settings.pet_id == api::BUILTIN && loaded != api::BUILTIN {
        let sheet = include_bytes!("../../../_tools/app/src/pet/kim-pine.webp");
        view.pixels = Some(
            image::load_from_memory(sheet)
                .map_err(|_| "기본 펫 이미지 읽기 실패")?
                .into_rgba8(),
        );
    }
    Ok(view)
}
fn apply(app: &Trial, ctrl: &Rc<Controller>, mut view: api::View) -> JobResult<()> {
    let image = if let Some(pixels) = view.pixels.take() {
        let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            pixels.as_raw(),
            pixels.width(),
            pixels.height(),
        );
        Image::from_rgba8(buffer)
    } else {
        ctrl.pet
            .borrow()
            .as_ref()
            .ok_or("펫 이미지 다시 열기 필요")?
            .sheet
            .clone()
    };
    if ctrl.preview.get() == 4 && view.settings.pet_id == api::BUILTIN {
        ctrl.preview.set(7);
    }
    ctrl.pet.replace(Some(Pet {
        sheet: image,
        pets: view.pets,
        settings: view.settings,
        fallback: view.fallback,
    }));
    ctrl.player.replace(Default::default());
    ctrl.sync(app, false)?;
    display(app, ctrl, "");
    ctrl.start(app);
    Ok(())
}

pub(super) fn restore(app: &Trial, ctrl: &Rc<Controller>) {
    let Some(path) = prefs() else { return };
    if ctrl.pet.borrow().is_some() || ctrl.busy.replace(true) {
        return;
    }
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(if api::enabled(&path) {
            Some(load(path, String::new(), Change::Read))
        } else {
            None
        });
    });
    let weak = app.as_weak();
    let ctrl = ctrl.clone();
    slint::spawn_local(async move {
        let result = rx.await;
        ctrl.busy.set(false);
        if let Some(app) = weak.upgrade() {
            if let Ok(Some(Ok(view))) = result {
                if let Err(err) = apply(&app, &ctrl, view) {
                    app.global::<PcTools>().set_status(err.into());
                }
            } else if app.global::<PcTools>().get_page() == "pet" {
                handle(&app, &ctrl, "load");
            }
        }
    })
    .unwrap();
}

pub(super) fn handle(app: &Trial, ctrl: &Rc<Controller>, op: &str) {
    let ui = app.global::<PcTools>();
    if ctrl.busy.get() || ui.get_busy() {
        return;
    }
    let Some(path) = prefs() else {
        ui.set_status("PC 설정 경로 확인 필요".into());
        return;
    };
    let mut index = ctrl.preview.get();
    let pet = ctrl.pet.borrow();
    let s = pet.as_ref().map(|p| &p.settings);
    let loaded = s.map(|s| s.pet_id.clone()).unwrap_or_default();
    let mut playback = s.map(|s| motion::playback(s, index)).unwrap_or(Playback {
        speed: 100,
        repeat: true,
    });
    let change = match op {
        "load" => {
            if s.is_none() {
                ctrl.preview.set(7);
                present(app, "바탕화면 펫", "펫 목록 확인 중", vec![]);
            }
            Change::Read
        }
        "prev" | "next" | "replay" => {
            if op != "replay" {
                let step = if op == "prev" { 8 } else { 1 };
                index = (index + step) % 9;
                if index == 4 && loaded == api::BUILTIN {
                    index = (index + step) % 9;
                }
            }
            ctrl.preview.set(index);
            ctrl.player.replace(Default::default());
            display(app, ctrl, "");
            return;
        }
        "reset" => {
            let note = if ctrl.live() {
                match ctrl.sync(app, true) {
                    Ok(()) => "위치 초기화 완료".to_owned(),
                    Err(e) => e,
                }
            } else {
                overlay::reset_position().map_or_else(|e| e, |_| "다음 표시 시 위치 초기화".into())
            };
            display(app, ctrl, &note);
            return;
        }
        "toggle" => Change::Toggle,
        "follow" => Change::Follow,
        "larger" | "smaller" => {
            let width = s.map_or(192, |s| s.size);
            let sizes = [96, 144, 192, 240, 288];
            Change::Size(if op == "larger" {
                sizes.into_iter().find(|v| *v > width).unwrap_or(288)
            } else {
                sizes.into_iter().rev().find(|v| *v < width).unwrap_or(96)
            })
        }
        "slower" | "faster" | "repeat" => {
            let speeds = [50, 75, 100, 125, 150, 200];
            match op {
                "slower" => {
                    playback.speed = speeds
                        .into_iter()
                        .rev()
                        .find(|v| *v < playback.speed)
                        .unwrap_or(50)
                }
                "faster" => {
                    playback.speed = speeds
                        .into_iter()
                        .find(|v| *v > playback.speed)
                        .unwrap_or(200)
                }
                _ => playback.repeat = !playback.repeat,
            }
            Change::Motion(index, playback)
        }
        "choose" => Change::Read,
        _ if op.starts_with("import:") => Change::Import(PathBuf::from(&op[7..])),
        _ if op.starts_with("select:") => Change::Select(op[7..].into()),
        _ => return,
    };
    let picker = op == "choose";
    drop(pet);
    let ctrl = ctrl.clone();
    run(
        app,
        "펫 설정 확인 중",
        move |_| {
            let change = if picker {
                rfd::FileDialog::new()
                    .add_filter("펫 ZIP", &["zip"])
                    .pick_file()
                    .map(Change::Import)
                    .unwrap_or(Change::Read)
            } else {
                change
            };
            load(path, loaded, change)
        },
        move |app, view| {
            if let Err(err) = apply(app, &ctrl, view) {
                app.global::<PcTools>().set_status(err.into());
            }
        },
    );
}
