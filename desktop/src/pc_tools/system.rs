use super::*;
use app_lib::pc_workload::{self as mode, Change};
use slint::winit_030::WinitWindowAccessor;
use std::{cell::Cell, rc::Weak};
use tray_icon::{
    menu::{Menu, MenuItem, MenuEvent},
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

thread_local! {
    static EDITOR: RefCell<Weak<Session>> = RefCell::default();
    static QUIT: Cell<bool> = const{Cell::new(false)};
    static HIDDEN: Cell<bool> = const{Cell::new(false)};
}
pub(super) fn bind(state: &Rc<Session>) {
    EDITOR.with(|editor| editor.replace(Rc::downgrade(state)));
}
pub(crate) fn pet() -> Option<Rc<super::pet::Controller>> {
    EDITOR.with(|e| e.borrow().upgrade().map(|s| s.pet.clone()))
}
pub(crate) fn finish_pet() {
    if let Some(controller) = pet() {
        controller.stop();
    }
}
fn trim() {
    if let Some(owner) = EDITOR
        .with_borrow(|s| s.upgrade())
        .and_then(|s| (s.writer)())
    {
        std::thread::spawn(move || owner.inner.pc_trim_caches());
    }
}

fn display(app: &Trial) {
    let info = mode::status();
    let ui = app.global::<PcTools>();
    if !info.configured {
        present(
            app,
            "성능과 트레이",
            "이 PC의 설정 파일 확인 필요",
            Vec::new(),
        );
        return;
    }
    let machine = if info.selected {
        "메인 PC"
    } else {
        "노트북"
    };
    let details = if info.selected != info.main {
        if info.main {
            "재시작 후 적용 · 현재 메인 PC"
        } else {
            "재시작 후 적용 · 현재 노트북"
        }
    } else if info.main {
        "CPU·메모리 추가 사용 · 절약 모드 우선"
    } else {
        "기본 CPU·메모리 사용량"
    };
    let light = if info.automatic {
        "절약 모드 · 자동 전환"
    } else if info.light {
        "절약 모드"
    } else if info.restricted {
        "절약 모드 해제 중 · 3분 내 일반 속도 복귀"
    } else {
        "일반 모드"
    };
    let mut rows = vec![
        row(
            format!("이 컴퓨터의 성능 · {machine}"),
            details,
            "machine",
            if info.selected {
                "노트북으로 변경"
            } else {
                "메인 PC로 변경"
            },
        ),
        row(
            light,
            "백그라운드 분석·준비 작업 제한",
            "light",
            if info.light {
                "절약 모드 해제"
            } else {
                "절약 모드 켜기"
            },
        ),
        row(
            "자동 전환",
            info.minutes.map_or("꺼짐".to_owned(), |m| {
                format!("창이 비활성 상태로 {m}분 지나면 절약 모드 적용")
            }),
            "auto",
            if info.minutes.is_some() {
                "자동 전환 끄기"
            } else {
                "자동 전환 켜기"
            },
        ),
    ];
    if info.available {
        rows.push(row(
            "닫기 버튼 동작",
            if info.tray {
                "트레이에 숨김 · 아이콘 클릭으로 복귀"
            } else {
                "완전 종료"
            },
            "tray",
            if info.tray {
                "완전 종료로 변경"
            } else {
                "트레이로 숨기기"
            },
        ));
    } else {
        rows.push(row(
            "시스템 트레이 사용 불가",
            "닫기 버튼으로 완전 종료",
            "",
            "",
        ));
    }
    rows.push(row(
        "Lakomics 종료",
        "진행 중인 저장을 확인한 뒤 종료",
        "quit",
        "완전 종료",
    ));
    if let Some(minutes) = info.minutes {
        ui.set_input_label("자동 전환 대기(분)".into());
        ui.set_value(minutes.to_string().into());
        ui.set_input_action("minutes".into());
        ui.set_input_button("대기 시간 적용".into());
    } else {
        ui.invoke_reset_input();
    }
    present(
        app,
        "성능과 트레이",
        "성능 변경은 다음 실행부터 적용됩니다. 자동 전환 시간은 1~1440분까지 설정할 수 있습니다.",
        rows,
    );
}

pub(super) fn handle(app: &Trial, action: &str) {
    let ui = app.global::<PcTools>();
    let info = mode::status();
    let change = match action {
        "load" => return display(app),
        "machine" => Change::Machine(!info.selected),
        "light" => Change::Light,
        "tray" if info.available => Change::ToggleTray,
        "auto" => Change::Auto(info.minutes.is_none().then_some(30)),
        "minutes" if info.minutes.is_some() => {
            Change::Auto(Some(ui.get_value().trim().parse().unwrap_or(0)))
        }
        "quit" => return quit(app),
        _ => return,
    };
    match mode::update(change) {
        Ok(should_trim) => {
            if should_trim {
                trim();
            }
            if ui.get_page() == "system" {
                display(app);
            }
        }
        Err(e) => {
            restore(app);
            ui.set_status(e.into());
        }
    }
}

fn quit(app: &Trial) {
    if HIDDEN.get() {
        restore(app);
    }
    QUIT.set(true);
    app.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    QUIT.set(false);
}

pub(crate) fn hide_on_close(app: &Trial) -> bool {
    if QUIT.get() || super::switch::switching() || !mode::close_to_tray() {
        return false;
    }
    let hidden = app
        .window()
        .with_winit_window(|w| w.set_visible(false))
        .is_some();
    if hidden {
        HIDDEN.set(true);
        if mode::activity(true, false) {
            trim();
        }
    }
    hidden
}
pub(crate) fn restore(app: &Trial) {
    HIDDEN.set(false);
    app.window().with_winit_window(|w| {
        w.set_visible(true);
        w.set_minimized(false);
        w.focus_window();
    });
    mode::activity(false, true);
    app.window().request_redraw();
}

fn tray() -> Option<TrayIcon> {
    let image = image::load_from_memory(include_bytes!(
        "../../../_tools/app/src-tauri/icons/32x32.png"
    ))
    .ok()?
    .to_rgba8();
    let icon = tray_icon::Icon::from_rgba(image.into_raw(), 32, 32).ok()?;
    let menu = Menu::with_items(&[
        &MenuItem::with_id("open", "Lakomics 열기", true, None),
        &MenuItem::with_id("light", "절약 모드 전환", true, None),
        &MenuItem::with_id("pet", "바탕화면 펫 표시 전환", true, None),
        &MenuItem::with_id("quit", "완전 종료", true, None),
    ])
    .ok()?;
    TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("Lakomics · 클릭하여 열기")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()
}

pub(crate) struct System {
    _timer: Timer,
    _tray: Option<TrayIcon>,
}
pub(crate) fn start(app: &Trial) -> System {
    let tray = tray();
    if let Some(path) = crate::library::comics::machine_file() {
        if let Err(e) = mode::setup(path, tray.is_some()) {
            eprintln!("{e}");
        }
    }
    let weak = app.as_weak();
    let timer = Timer::default();
    let mut last = None;
    let mut restoring_pet = true;
    timer.start(TimerMode::Repeated, Duration::from_millis(220), move || {
        let Some(app) = weak.upgrade() else { return };
        if restoring_pet {
            if let Some(controller) = pet() {
                restoring_pet = false;
                super::pet::restore(&app, &controller);
            }
        }
        for event in TrayIconEvent::receiver().try_iter() {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                restore(&app);
            }
        }
        for event in MenuEvent::receiver().try_iter() {
            match event.id.as_ref() {
                "open" => restore(&app),
                "light" => handle(&app, "light"),
                "pet" => {
                    if let Some(controller) = pet() {
                        super::pet::handle(&app, &controller, "toggle");
                    }
                }
                "quit" => {
                    quit(&app);
                    return;
                }
                _ => {}
            }
        }
        let hidden = HIDDEN.get() || app.window().is_minimized();
        app_lib::pc_exchange::set_background(hidden);
        let focused = app
            .window()
            .with_winit_window(|w| w.has_focus())
            .unwrap_or(false);
        if mode::activity(hidden, focused) {
            trim();
        }
        let restricted = mode::restricted();
        let ui = app.global::<PcTools>();
        if last.replace(restricted) != Some(restricted)
            && ui.get_page() == "system"
            && !ui.get_busy()
        {
            let input = ui.get_value();
            display(&app);
            ui.set_value(input);
        }
    });
    System {
        _timer: timer,
        _tray: tray,
    }
}
