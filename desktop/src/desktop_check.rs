//! Drive the desktop controls with generated pictures only.
use super::{
    bench::delay,
    drop_preview, media,
    scenario::{capture, press},
    window_state, Trial,
};
use slint::{
    platform::{Key, PointerEventButton, WindowEvent},
    winit_030::winit::event::WindowEvent as Native,
    ComponentHandle, LogicalPosition, LogicalSize, Model,
};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

// The tile itself already includes its date group's horizontal offset.
pub(super) fn first_day_tile(app: &Trial, index: usize) -> (f32, f32, f32, f32) {
    let day = app.get_days().row_data(0).unwrap();
    let tile = day.tiles.row_data(index).unwrap();
    let rail = if app.get_collapsed() {
        52.
    } else {
        app.get_sidebar_width()
    };
    let top = app.get_view_height() - 35. - app.get_grid_height();
    (
        rail + 16. + tile.left,
        top + 4. + day.top + tile.top - app.get_offset(),
        tile.w,
        tile.h,
    )
}

pub(super) fn click(app: &Trial, x: f32, y: f32, button: PointerEventButton) {
    let position = LogicalPosition::new(x, y);
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        app.window().dispatch_event(event);
    }
}

pub(super) async fn drag_folder(app: &Trial, start: (f32, f32), end: (f32, f32), shelf: bool) {
    let window = app.window();
    let button = PointerEventButton::Left;
    let position = LogicalPosition::new(start.0, start.1);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    if shelf {
        delay(300).await;
    }
    for position in [
        LogicalPosition::new(start.0 + 9., start.1),
        LogicalPosition::new(end.0, end.1),
    ] {
        window.dispatch_event(WindowEvent::PointerMoved { position });
        delay(35).await;
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(end.0, end.1),
        button,
    });
    delay(80).await;
}

async fn wait(label: &str, ok: impl Fn() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "Waiting for {label}"
        );
        delay(20).await;
    }
}

// Replay Windows side-button messages on this generated trial window only.
// Passing the event to the Rust handler directly would skip Winit registration.
#[cfg(windows)]
async fn back(app: &Trial) {
    use slint::winit_030::{
        winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
        WinitWindowAccessor,
    };
    #[link(name = "user32")]
    extern "system" {
        fn PostMessageW(window: isize, msg: u32, w_param: usize, l_param: isize) -> i32;
    }
    let owner = app.window().winit_window().await.unwrap();
    let RawWindowHandle::Win32(handle) = owner.window_handle().unwrap().as_raw() else {
        unreachable!()
    };
    let hwnd = handle.hwnd.get();
    // SAFETY: owner keeps this window alive. Both messages carry values only.
    unsafe {
        assert_ne!(PostMessageW(hwnd, 0x020B, 0x10020, 0), 0); // WM_XBUTTONDOWN, XBUTTON1
        assert_ne!(PostMessageW(hwnd, 0x020C, 0x10000, 0), 0); // WM_XBUTTONUP, XBUTTON1
    }
}

#[cfg(not(windows))]
async fn back(app: &Trial) {
    use slint::winit_030::winit::event::{DeviceId, ElementState, MouseButton};
    for state in [ElementState::Pressed, ElementState::Released] {
        drop_preview::event(
            app,
            &Native::MouseInput {
                device_id: DeviceId::dummy(),
                state,
                button: MouseButton::Back,
            },
        );
    }
}

// Opt-in synthetic comparison with the shipping Graphite preview. Capture
// at logical size so the two renderers can be compared on scaled desktops.
async fn compare(app: &Trial, folder: &std::path::Path) {
    let window = app.window();
    for (width, height) in [(1120, 705), (1360, 820)] {
        window.set_size(LogicalSize::new(width as f32, height as f32));
        wait("reference viewport", || {
            (app.get_view_width() - width as f32).abs() < 1.
                && (app.get_view_height() - height as f32).abs() < 1.
        })
        .await;
        let shot = |name: &str| {
            let snap = window.take_snapshot().unwrap();
            let pixels =
                image::RgbaImage::from_raw(snap.width(), snap.height(), snap.as_bytes().to_vec())
                    .unwrap();
            image::imageops::resize(
                &pixels,
                width,
                height,
                image::imageops::FilterType::Triangle,
            )
            .save(folder.join(format!("{name}-{width}x{height}.png")))
            .unwrap();
        };
        delay(210).await;
        shot("assets");
        click(app, 268., 155., PointerEventButton::Left);
        click(app, width as f32 - 130., 26., PointerEventButton::Left);
        wait("reference inspector", || {
            app.get_info_open() && app.get_facts_owner() == 0
        })
        .await;
        delay(240).await;
        shot("info");
        press(app, Key::Escape);
        app.invoke_clear_selection();
        app.invoke_show_home("2026-11-03".into());
        wait("blank day", || {
            !app.get_home_loading() && app.get_month_view().count == 0
        })
        .await;
        delay(260).await;
        shot("home-empty-day");
        app.invoke_show_home("2026-10-31".into());
        wait("reference month", || {
            app.get_home_previews().row_count() == 9
        })
        .await;
        wait("reference cover", || {
            app.get_month_view()
                .days
                .iter()
                .any(|d| d.covers.iter().any(|c| c.size().width > 0))
        })
        .await;
        shot("home");
        app.invoke_navigate_back();
        app.invoke_show_works();
        wait("reference shelf", || {
            !app.get_works_loading() && app.get_work_rows().row_count() > 0
        })
        .await;
        click(
            app,
            96.,
            app.get_sidebar_content_top() + 44.,
            PointerEventButton::Left,
        );
        wait("reference games", || {
            app.get_work_category() == 2
                && app.get_work_rows().iter().all(|r| r.cover.size().width > 0)
        })
        .await;
        shot("collections");
        app.invoke_show_work(0, Default::default());
        wait("reference work", || !app.get_work_cover_loading()).await;
        delay(150).await;
        shot("collection-detail");
        click(
            app,
            width as f32 - 140.,
            height as f32 - 30.,
            PointerEventButton::Left,
        );
        click(app, 164., height as f32 - 64., PointerEventButton::Left);
        assert_eq!(app.get_work_index(), 1);
        app.invoke_navigate_back();
        app.invoke_navigate_back();
    }
    window.set_size(LogicalSize::new(1280., 800.));
    wait("default viewport", || {
        (app.get_view_width() - 1280.).abs() < 1.
    })
    .await;
    delay(200).await;
}

pub fn run(app: &Trial, folder: PathBuf) {
    fs::create_dir(&folder).unwrap();
    drop_preview::attach(app);
    let clipboard = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let copy = clipboard.clone();
    super::inspect::bind_clipboard(app, move |url| {
        copy.replace(url.to_owned());
        true
    });
    let app = app.clone_strong();
    slint::spawn_local(async move {
        use PointerEventButton::{Left, Right};
        let app = &app;
        let window = app.window();
        let key = |k| press(app, k);
        let type_text = |value: &str| {
            window.dispatch_event(WindowEvent::KeyPressed { text: value.into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: value.into() });
        };
        let held = |modifier: Key, action: &dyn Fn()| {
            window.dispatch_event(WindowEvent::KeyPressed {
                text: modifier.into(),
            });
            action();
            window.dispatch_event(WindowEvent::KeyReleased {
                text: modifier.into(),
            });
        };
        let search = |text: &str| {
            window.dispatch_event(WindowEvent::KeyPressed {
                text: Key::Control.into(),
            });
            window.dispatch_event(WindowEvent::KeyPressed { text: "f".into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: "f".into() });
            window.dispatch_event(WindowEvent::KeyReleased {
                text: Key::Control.into(),
            });
            assert!(app.get_searching());
            window.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        };
        assert!(app.get_home_open());
        wait("startup Home", || app.get_home_previews().row_count() == 9).await;
        capture(app, &folder.join("startup.jpg"));
        click(app, 65., 74., Left);
        assert!(!app.get_home_open());
        wait("tiles", || app.get_thumb_decodes() >= 83).await;
        if std::env::var_os("LAKOMICS_COMPARE_PC").is_some() {
            compare(app, &folder).await;
        }
        capture(app, &folder.join("gallery.jpg"));
        // Open two siblings in turn. The second child must take the place
        // vacated by the first subtree, and still navigate to its own folder.
        let original = app.get_folders();
        let nested = [
            ("nature", "자연", 0),
            ("terrain", "지형", 1),
            ("mountains", "산", 2),
            ("weather", "날씨", 1),
            ("sky", "하늘", 2),
            ("water", "호수", 1),
        ]
        .map(|(id, name, depth)| crate::Folder {
            id: id.into(),
            name: name.into(),
            depth,
            series: depth > 0,
            ..Default::default()
        });
        app.set_folders(std::rc::Rc::new(slint::VecModel::from(nested.to_vec())).into());
        delay(40).await;
        click(app, 20., app.get_sidebar_content_top() + 46., Left);
        click(app, 44., app.get_sidebar_content_top() + 80., Left);
        click(app, 44., app.get_sidebar_content_top() + 148., Left);
        delay(40).await;
        capture(app, &folder.join("folder-branches.jpg"));
        let tree = app.global::<crate::IndexTree>();
        assert!(tree.get_opened_folders().iter().any(|id| id == "weather"));
        window_state::check_branches(app, &folder.join("folder-view.json"));
        click(app, 96., app.get_sidebar_content_top() + 148., Left);
        assert_eq!(app.get_folder_id(), "sky");
        app.set_folders(original);
        app.invoke_navigate(0);
        wait("return from nested folder", || app.get_total() == 1008).await;
        click(app, 102., 74., Left);
        wait("collection covers", || {
            app.get_works_open()
                && !app.get_works_loading()
                && app.get_work_rows().row_count() > 0
                && app.get_work_rows().iter().all(|r| r.cover.size().width > 0)
        })
        .await;
        capture(app, &folder.join("works.jpg"));
        held(Key::Control, &|| type_text("q"));
        assert!(app.get_find_open());
        type_text("정원");
        key(Key::Return);
        wait("filter shelf", || app.get_work_total() == 1).await;
        assert_eq!(app.get_work_rows().row_data(0).unwrap().title, "하늘 정원");
        key(Key::Escape);
        wait("clear shelf search", || app.get_work_total() == 2).await;
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 2.5, 26., Left);
        wait("game models", || app.get_work_rows().iter().all(|r| r.projected.size().width > 0)).await;
        // Turning a game through zero used to drop the plastic case and show
        // the raw cover. Keep that image exclusively for enlargement.
        app.invoke_show_work(0, Default::default());
        // The backdrop belongs to the first frame, not to the finished case.
        assert!(app.get_work_cover_loading() && app.get_work_info().backdrop.size().width > 0);
        wait("game package", || !app.get_work_cover_loading()).await;
        let game = app.get_work_info();
        assert_eq!(game.kind, "게임");
        assert!(!app.get_work_strip_open());
        assert!(game.projected.size().width > 0 && game.straight.size().width > 0);
        capture(app, &folder.join("case-spine.jpg"));
        let start = LogicalPosition::new(560., 310.);
        let end = LogicalPosition::new(296., 310.);
        for event in [
            WindowEvent::PointerMoved { position: start },
            WindowEvent::PointerPressed {
                position: start,
                button: Left,
            },
            WindowEvent::PointerMoved { position: end },
        ] {
            window.dispatch_event(event);
        }
        wait("game opening edge", || {
            app.get_work_turned().size().width > 0
        })
        .await;
        let moving = app.get_work_turned().size();
        // The canvas can grow around a tilted package. Its pixel density
        // must stay at the full front-view resolution throughout the drag.
        let nominal = game.straight.size().height;
        assert!(moving.height >= nominal);
        assert_eq!(
            (moving.height as f32 / app.get_work_turn_scale()).round() as u32,
            nominal
        );
        capture(app, &folder.join("case-drag.jpg"));
        window.dispatch_event(WindowEvent::PointerReleased {
            position: end,
            button: Left,
        });
        delay(80).await;
        assert_eq!(app.get_work_turned().size(), moving);
        assert!(app.get_work_angle() < 0. && !app.get_work_enlarged());
        capture(app, &folder.join("case-edge.jpg"));
        window.dispatch_event(WindowEvent::KeyPressed { text: "0".into() });
        assert_eq!(app.get_work_angle(), 0.);
        capture(app, &folder.join("case-front.jpg"));
        let opened = || {
            let size = app.get_work_turned().size();
            app.get_work_opening() == 1. && size.width > size.height
        };
        click(app, 490., 310., Left);
        wait("open cartridge case", opened).await;
        delay(120).await;
        capture(app, &folder.join("case-card.jpg"));
        // Moving past the back stops there instead of rolling around.
        let start = LogicalPosition::new(320., 310.);
        let beyond = LogicalPosition::new(740., 360.);
        let returned = LogicalPosition::new(440., 360.);
        window.dispatch_event(WindowEvent::PointerMoved { position: start });
        window.dispatch_event(WindowEvent::PointerPressed {
            position: start,
            button: Left,
        });
        window.dispatch_event(WindowEvent::PointerMoved { position: beyond });
        assert_eq!(app.get_work_angle(), 180.);
        assert_eq!(app.get_work_opening(), 1.);
        delay(120).await;
        capture(app, &folder.join("case-outside.jpg"));
        window.dispatch_event(WindowEvent::PointerMoved { position: returned });
        window.dispatch_event(WindowEvent::PointerReleased {
            position: returned,
            button: Left,
        });
        assert!(app.get_work_angle().abs() < 0.01);
        click(app, 80., 150., Left);
        wait("restore closed angle", || {
            app.get_work_opening() == 0. && app.get_work_angle() == 0.
        })
        .await;
        // Leave enough time to distinguish the closing latch from the next
        // opening when checking the process audio output.
        delay(350).await;
        app.invoke_show_work(1, Default::default());
        wait("disc cover", || !app.get_work_cover_loading()).await;
        click(app, 490., 310., Left);
        wait("open disc case", opened).await;
        delay(120).await;
        capture(app, &folder.join("case-disc.jpg"));
        drag_folder(app, (640., 310.), (220., 310.), false).await;
        assert_eq!(app.get_work_angle(), -180.);
        assert_eq!(app.get_work_opening(), 1.);
        capture(app, &folder.join("case-disc-back.jpg"));
        back(app).await;
        wait("back from open disc case", || {
            !app.get_work_dialog() && app.get_works_open()
        })
        .await;
        click(app, 1102., 26., Left);
        assert!(app.get_work_menu());
        click(app, 915., 169., Left);
        assert!(!app.get_work_grouped());
        assert!(app.get_work_rows().iter().all(|t| t.cover.size().width > 0));
        let first_title = || app.get_work_rows().row_data(0).unwrap().title;
        click(app, 1080., 242., Left);
        assert_eq!(app.get_work_rating(), 9);
        assert_eq!(app.get_work_rows().row_count(), 1);
        assert_eq!(first_title(), "하늘 정원");
        capture(app, &folder.join("shelf-rating.jpg"));
        key(Key::Escape);
        click(app, 78., app.get_sidebar_content_top() + 208., Left);
        wait("showcase independent of rating", || app.get_work_showcase() && app.get_work_total()==2 && app.get_work_rows().iter().all(|t| t.cover.size().width>0)).await;
        assert_eq!(first_title(), "열두 번째 역");
        capture(app, &folder.join("showcase.jpg"));
        key(Key::Return);
        wait("showcase work",|| app.get_work_dialog() && app.get_work_info().title=="열두 번째 역").await;
        back(app).await;
        wait("return to showcase", || app.get_work_showcase() && !app.get_work_dialog()).await;
        back(app).await;
        wait("restore shelf filter", || !app.get_work_showcase() && app.get_work_total()==1 && first_title()=="하늘 정원").await;
        click(app,1102.,26.,Left);
        click(app, 1080., 210., Left);
        assert_eq!(app.get_work_rows().row_count(), 1);
        assert_eq!(first_title(), "열두 번째 역");
        click(app, 1020., 210., Left);
        assert_eq!(app.get_work_rows().row_count(), 2);
        key(Key::Escape);
        // Sort sits in the title bar: the list, then its direction.
        let sort = |row: i32| {
            let x = app.get_work_modes_x() + 195.;
            click(app, x, 26., Left);
            click(app, x, 65. + 32. * row as f32, Left);
        };
        let turn = || click(app, app.get_work_modes_x() + 256., 26., Left);
        sort(1);
        assert_eq!(first_title(), "열두 번째 역");
        turn();
        assert_eq!(first_title(), "하늘 정원");
        sort(2);
        assert_eq!(first_title(), "열두 번째 역");
        turn();
        assert_eq!(first_title(), "하늘 정원");
        sort(3);
        assert_eq!(first_title(), "열두 번째 역");
        turn();
        assert_eq!(first_title(), "하늘 정원");
        click(app, 1102., 26., Left);
        click(app, 1060., 169., Left);
        assert_eq!(app.get_work_sort(), 1);
        assert_eq!(app.get_work_sections().row_data(0).unwrap().label, "2026");
        click(app, 978., 169., Left);
        assert!(app.get_work_grouped());
        capture(app, &folder.join("shelf-options.jpg"));
        back(app).await;
        wait("close only shelf options", || {
            !app.get_work_menu() && app.get_works_open()
        })
        .await;
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 0.5, 26., Left);
        wait("game spines", || app.get_work_spines() && app.get_work_rows().iter().all(|r| r.spine.size().width > 0)).await;
        click(app, 1102., 26., Left);
        click(app, 1070., 99., Left);
        delay(100).await;
        capture(app, &folder.join("game-spines.jpg"));
        key(Key::Escape);
        // Spines only: a cover opens over the shelf once its spine is picked.
        app.set_shelf_sparse(true);
        delay(100).await;
        capture(app, &folder.join("game-spines-only.jpg"));
        click(app, app.get_workspace_rail() + 50., 196., Left);
        delay(260).await;
        capture(app, &folder.join("game-spine-cover.jpg"));
        key(Key::Escape);
        app.set_shelf_sparse(false);
        click(app, app.get_workspace_rail() + 50., 196., Left);
        delay(70).await;
        capture(app, &folder.join("game-pulled.jpg"));
        key(Key::Return);
        assert!(app.get_work_dialog());
        key(Key::Escape);
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 2.5, 26., Left);
        app.invoke_choose_works(3);
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 1.5, 26., Left);
        delay(80).await;
        click(app, 1102., 26., Left);
        click(app, 978., 169., Left);
        assert_eq!(app.get_work_sections().row_data(0).unwrap().label, "2020년대");
        click(app, 1060., 169., Left);
        assert_eq!(app.get_work_sections().row_data(0).unwrap().label, "박하늘");
        key(Key::Escape);
        assert!(!app.get_work_physical());
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 0.5, 26., Left);
        wait("poster spines", || app.get_work_spines() && app.get_work_rows().iter().all(|r| r.spine.size().width > 0)).await;
        capture(app, &folder.join("film-spines.jpg"));
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 1.5, 26., Left);
        app.invoke_choose_works(2);
        click(app, 78., app.get_sidebar_content_top() + app.get_schedule_offset() + 16., Left);
        let releases = app.global::<super::ReleaseHub>();
        assert!(app.get_release_open() && releases.get_cards().row_count() > 0);
        key(Key::Escape);
        assert!(!app.get_release_open() && app.get_works_open());
        click(app, 96., app.get_sidebar_content_top() + 76., Left);
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 2.5, 26., Left);
        assert_eq!(app.get_work_sort(), 0);
        wait("modeled manga covers", || {
            app.get_work_physical()
                && app.get_book_lines() == 0
                && app
                    .get_work_rows()
                    .iter()
                    .all(|tile| tile.projected.size().width > 0)
        })
        .await;
        capture(app, &folder.join("manga-models.jpg"));
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 1.5, 26., Left);
        assert!(!app.get_work_physical() && app.get_book_lines() == 0);
        capture(app, &folder.join("manga-flat.jpg"));
        click(app, app.get_work_modes_x() + app.get_work_mode_step() * 0.5, 26., Left);
        wait("manga bookcase", || {
            app.get_book_runs().row_count() > 1
                && app
                    .get_book_runs()
                    .iter()
                    .all(|r| r.tiles.iter().all(|v| v.art.size().width > 0))
        })
        .await;
        let edge = app.get_workspace_rail();
        click(app, edge + 32., 160., Right);
        assert!(app.get_work_menu());
        capture(app, &folder.join("manga-context.jpg"));
        key(Key::Escape);
        assert!(!app.get_work_menu());
        click(app, edge + 32., 160., Left);
        wait("pull volume", || {
            app.get_book_preview()
                .row_data(0)
                .is_some_and(|v| v.art.size().width > 0)
        })
        .await;
        capture(app, &folder.join("manga-preview.jpg"));
        click(app, edge + 65., 165., Left);
        wait("work cover", || {
            app.get_work_dialog()
                && !app.get_work_cover_loading()
                && app.get_work_info().cover.size().width > 0
        })
        .await;
        assert_eq!(app.get_work_info().dates.row_count(), 3);
        wait("sibling covers", || {
            app.get_work_strip_open()
                && app.get_book_strip().row_count() == 3
                && app.get_book_strip().iter().all(|v| v.art.size().width > 0)
        })
        .await;
        capture(app, &folder.join("work-detail.jpg"));
        click(app, 132., 728., Left);
        wait("second volume", || {
            app.get_work_info().volume_number == "2" && !app.get_work_cover_loading()
        })
        .await;
        assert_eq!(app.get_work_index(), 0);
        capture(app, &folder.join("manga-strip.jpg"));
        click(
            app,
            app.get_view_width() - 150.,
            app.get_view_height() - 154.,
            Left,
        );
        let start = LogicalPosition::new(490., 295.);
        let end = LogicalPosition::new(604., 295.);
        for event in [
            WindowEvent::PointerMoved { position: start },
            WindowEvent::PointerPressed {
                position: start,
                button: Left,
            },
            WindowEvent::PointerMoved { position: end },
            WindowEvent::PointerReleased {
                position: end,
                button: Left,
            },
            WindowEvent::PointerScrolled {
                position: end,
                delta_x: 0.,
                delta_y: 100.,
            },
        ] {
            window.dispatch_event(event);
        }
        wait("turned paperback", || {
            app.get_work_turned().size().width > 0
        })
        .await;
        assert!(app.get_work_angle() > 0. && app.get_work_zoom() > 1. && !app.get_work_enlarged());
        capture(app, &folder.join("work-turned.jpg"));
        window.dispatch_event(WindowEvent::KeyPressed { text: "0".into() });
        assert_eq!(app.get_work_angle(), 0.);
        assert_eq!(app.get_work_zoom(), 1.);
        assert!(app.get_work_straight());
        let front = app.get_work_turned();
        let down = LogicalPosition::new(490., 595.);
        for event in [
            WindowEvent::PointerMoved { position: start },
            WindowEvent::PointerPressed {
                position: start,
                button: Left,
            },
            WindowEvent::PointerMoved { position: down },
            WindowEvent::PointerReleased {
                position: down,
                button: Left,
            },
        ] {
            window.dispatch_event(event);
        }
        assert!(app.get_work_straight() && app.get_work_turned() == front);
        assert!(!app.get_work_enlarged());
        key(Key::Space);
        wait("open paperback", || {
            let spread = app.get_work_turned().size();
            app.get_work_opening() == 1. && spread.width > spread.height
        })
        .await;
        delay(100).await;
        capture(app, &folder.join("book-open.jpg"));
        drag_folder(app, (320., 310.), (710., 450.), false).await;
        assert_eq!(app.get_work_angle(), 180.);
        delay(130).await;
        capture(app, &folder.join("book-outside.jpg"));
        key(Key::Escape);
        wait("close paperback", || {
            app.get_work_opening() == 0. && app.get_work_angle() == 0.
        })
        .await;
        assert!(app.get_work_dialog());
        window.dispatch_event(WindowEvent::KeyPressed { text: "f".into() });
        assert!(app.get_work_focus());
        key(Key::Escape);
        assert!(!app.get_work_focus() && app.get_work_dialog());
        click(app, 390., 400., Left);
        assert!(app.get_work_enlarged());
        back(app).await;
        wait("close enlarged cover", || {
            !app.get_work_enlarged() && app.get_work_dialog()
        })
        .await;
        key(Key::RightArrow);
        assert_eq!(
            app.get_work_info().title,
            app.get_work_rows().row_data(1).unwrap().title
        );
        wait("next paperback", || !app.get_work_cover_loading()).await;
        key(Key::Space);
        wait("next paperback spread", || app.get_work_opening() == 1.).await;
        back(app).await;
        wait("back from open paperback", || {
            !app.get_work_dialog() && app.get_works_open()
        })
        .await;
        key(Key::Return);
        assert_eq!(app.get_work_index(), 1);
        wait("alternate printings", || {
            !app.get_work_cover_loading() && app.get_work_info().editions.row_count() == 2
        })
        .await;
        assert!(app.get_work_strip_open());
        wait("first printing", || {
            app.get_book_strip()
                .iter()
                .take(8)
                .all(|v| v.art.size().width > 0)
        })
        .await;
        capture(app, &folder.join("manga-editions.jpg"));
        click(app, 1234., 82., Left);
        wait("second printing", || {
            !app.get_work_cover_loading()
                && app.get_work_info().edition_index == 1
                && app
                    .get_book_strip()
                    .iter()
                    .skip(12)
                    .all(|v| v.art.size().width > 0)
        })
        .await;
        assert!(app.get_book_strip().row_data(0).unwrap().art.size().width == 0);
        capture(app, &folder.join("manga-alternate.jpg"));
        key(Key::F8);
        assert!(
            app.get_work_rows().row_count() == 0
                && app.get_work_info().title.is_empty()
                && !app.get_work_dialog()
        );
        key(Key::F8);
        wait("collection restore", || {
            !app.get_works_loading() && app.get_work_rows().row_count() > 0
        })
        .await;
        #[cfg(feature = "home-account")]
        {
            let av = app.global::<crate::Av>();
            let previous = (
                app.get_work_category(),
                app.get_allow_asset_edit(),
            );
            app.set_allow_asset_edit(true);
            app.invoke_choose_works(4);
            delay(60).await;
            capture(app, &folder.join("av-shelf.jpg"));
            click(app, app.get_work_modes_x() + app.get_work_mode_step() * 0.5, 26., Left);
            wait("AV spines", || app.get_work_spines() && app.get_work_rows().iter().all(|r| r.spine.size().width > 0)).await;
            click(app, 1102., 26., Left);
            click(app, 1074., 99., Left);
            wait("high resolution AV spines", || {
                app.get_work_rows().iter().all(|tile| tile.spine.size().height >= 600)
            }).await;
            capture(app, &folder.join("av-spines.jpg"));
            key(Key::Escape);
            click(app, app.get_work_modes_x() + app.get_work_mode_step() * 2.5, 26., Left);
            click(app, 1102., 26., Left);
            click(app, 1042., 169., Left);
            assert_eq!(app.get_work_total(), 3);
            assert_eq!(app.get_work_rows().row_count(), 4);
            assert_eq!(app.get_work_sections().row_count(), 2);
            assert_eq!(app.get_work_rows().row_data(1).unwrap().id, app.get_work_rows().row_data(2).unwrap().id);
            key(Key::Escape);
            wait("shared work covers on both performer shelves", || {
                app.get_work_rows().iter().all(|t| t.projected.size().width > 0)
            })
            .await;
            capture(app, &folder.join("av-groups.jpg"));
            click(app, 300., 540., Left);
            wait("film from second performer shelf", || {
                app.get_work_dialog() && app.get_work_info().id == "sample-film-2"
            }).await;
            key(Key::Escape);
            click(app, 1102., 26., Left);
            click(app, 915., 169., Left);
            key(Key::Escape);
            click(app, app.get_work_modes_x() - 40., 26., Left);
            wait("AV cast index", || av.get_people().row_count() == 2).await;
            capture(app, &folder.join("av-grid.jpg"));
            click(app, 300., 202., Left);
            wait("performer credits", || av.get_films().row_count() == 2).await;
            capture(app, &folder.join("av-profile.jpg"));
            // A full portrait can push the related cast and labels below the fold.
            window.dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(320., 470.),
                delta_x: 0.,
                delta_y: -560.,
            });
            delay(50).await;
            capture(app, &folder.join("av-profile-scrolled.jpg"));
            assert!(av.get_portrait_source().contains("예시 작가") && av.get_portrait_source().contains("CC BY 4.0"));
            assert_eq!(av.get_portrait_link(),"https://example.org/photo");
            av.invoke_act("url".into(),av.get_portrait_link());
            assert!(av.get_error().is_empty());
            av.invoke_act("photos".into(),"".into());
            assert_eq!(av.get_modal(),"photos");
            capture(app,&folder.join("av-attribution.jpg"));
            av.invoke_back();
            assert!(av.get_modal().is_empty());
            assert_eq!(av.get_films().row_data(0).unwrap().id,"sample-film-1");
            av.set_oldest(true);
            av.invoke_filter();
            assert_eq!(av.get_films().row_data(0).unwrap().id,"sample-film-2");
            av.set_cast_filter(2);
            av.invoke_filter();
            assert_eq!(av.get_films().row_count(),1);
            assert_eq!(av.get_films().row_data(0).unwrap().id,"sample-film-2");
            capture(app,&folder.join("av-joint.jpg"));
            av.set_cast_filter(1);
            av.invoke_filter();
            assert_eq!(av.get_films().row_count(), 1);
            click(app, 670., 285., Left);
            wait("AV package", || {
                !app.get_work_cover_loading() && av.get_cast().row_count() == 1
            })
            .await;
            assert_eq!(av.get_code(), "TEST-001");
            av.invoke_copy_code();
            assert!(av.get_copied());
            assert_eq!(clipboard.borrow().as_str(),"TEST-001");
            let launches = std::rc::Rc::new(std::cell::Cell::new(0));
            let calls = launches.clone();
            av.on_open_disc(move || calls.set(calls.get() + 1));
            click(app, 490., 310., Left);
            wait("projected disc", || {
                app.get_work_opening() == 1. && av.invoke_hit(0.75, 0.5, av.get_frame())
            })
            .await;
            capture(app, &folder.join("av-disc.jpg"));
            click(app, 650., 390., Left);
            assert_eq!(launches.get(), 1);
            let position = LogicalPosition::new(650., 390.);
            window.dispatch_event(WindowEvent::PointerPressed {
                position,
                button: Left,
            });
            delay(650).await;
            assert_eq!(launches.get(), 2);
            window.dispatch_event(WindowEvent::PointerReleased {
                position,
                button: Left,
            });
            window.dispatch_event(WindowEvent::PointerPressed {
                position,
                button: Left,
            });
            let position = LogicalPosition::new(676., 390.);
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerReleased {
                position,
                button: Left,
            });
            assert_eq!(launches.get(), 2);
            app.invoke_navigate_back();
            if app.get_work_dialog() {
                app.invoke_navigate_back();
            }
            assert!(av.get_shown() && av.get_person() == "alpha");
            key(Key::F8);
            assert!(
                !av.get_shown()
                    && av.get_people().row_count() == 0
                    && av.get_profile().id.is_empty()
                    && av.get_portrait_link().is_empty() && av.get_portrait_source().is_empty()
            );
            key(Key::F8);
            app.set_allow_asset_edit(previous.1);
            app.invoke_choose_works(previous.0);
            wait("collection after AV", || {
                !app.get_works_loading() && app.get_work_rows().row_count() > 0
            })
            .await;
            println!(
                "Performer grid, solo credits, AV case, disc activation, return and privacy passed"
            );
        }
        key(Key::Escape);
        assert!(!app.get_works_open());
        println!(
            "Collection grouping, releases, turn, zoom, focus, selection, Back and masking passed"
        );
        click(app, 145., 74., Left);
        let comics = app.global::<super::Comics>();
        wait("manga catalog", || {
            app.get_comics_open()
                && comics.get_rows().row_count() >= 18
                && comics
                    .get_rows()
                    .iter()
                    .take(18)
                    .all(|card| card.cover.size().width > 0)
        })
        .await;
        assert_eq!(comics.get_sort(), 1);
        assert_eq!(comics.get_list_pages(), 2);
        assert_eq!(comics.get_rows().row_count(), 60);
        delay(150).await;
        capture(app, &folder.join("catalog.jpg"));
        // Exercise the editable toolbar on synthetic data, without a network worker.
        let requested = std::rc::Rc::new(std::cell::Cell::new(false));
        let clicked = requested.clone();
        comics.on_update_catalog(move |manual| clicked.set(manual));
        comics.set_editable(true);
        click(app, app.get_view_width() - 260., 26., Left);
        assert!(requested.get());
        assert_eq!(comics.get_list_page(), 1);
        capture(app, &folder.join("catalog-refresh.jpg"));
        comics.set_editable(false);
        key(Key::PageDown);
        wait("last manga page", || {
            comics.get_list_page() == 2
                && comics.get_rows().row_count() == 16
                && !comics.get_more()
                && comics.get_previous().row_count() == 0
        })
        .await;
        capture(app, &folder.join("catalog-last.jpg"));
        click(
            app,
            app.get_view_width() - 8.,
            app.get_view_height() - 95.,
            Left,
        );
        wait("manga scrollbar", || comics.get_offset() < -100.).await;
        click(app, app.get_view_width() - 428., 26., Left);
        wait("daily manga starts at top", || {
            comics.get_sort() == 0
                && comics.get_list_page() == 1
                && comics.get_offset() == 0.
                && comics.get_previous().row_count() == 0
                && !comics.get_loading()
                && comics
                    .get_rows()
                    .row_data(0)
                    .is_some_and(|v| v.cover.size().width > 0)
        })
        .await;
        click(app, app.get_workspace_rail() + 68., 170., Left);
        assert_eq!(comics.get_selected(), 0);
        wait("inline edition covers", || {
            comics.get_choices().row_count() == 2
                && comics
                    .get_choices()
                    .iter()
                    .all(|row| row.cover.size().width > 0)
        })
        .await;
        capture(app, &folder.join("catalog-detail.jpg"));
        click(
            app,
            app.get_view_width() / 2. + 19.,
            app.get_view_height() / 2. + 145.,
            Left,
        );
        wait("chosen edition cover", || {
            comics
                .get_rows()
                .row_data(0)
                .is_some_and(|v| v.original.ends_with("2판") && v.cover.size().width > 0)
        })
        .await;
        key(Key::Return);
        wait("catalog reader", || comics.get_image().size().width > 0).await;
        key(Key::Escape);
        assert_eq!(comics.get_selected(), 0);
        back(app).await;
        wait("manga list after Back", || {
            app.get_comics_open() && comics.get_selected() < 0
        })
        .await;
        let offset = comics.get_offset();
        click(app, app.get_workspace_rail() + 68., 170., Left);
        assert_eq!(comics.get_selected(), 0);
        click(app, 30., 170., Left);
        assert!(
            app.get_comics_open() && comics.get_selected() < 0 && comics.get_offset() == offset
        );
        held(Key::Control, &|| type_text("q"));
        assert!(app.get_find_open());
        type_text("별");
        wait("manga suggestions", || {
            comics.get_suggestions().row_count() > 0
        })
        .await;
        capture(app, &folder.join("find-manga.jpg"));
        key(Key::DownArrow);
        key(Key::Return);
        wait("manga search", || {
            !comics.get_loading() && comics.get_rows().row_count() == 19
        })
        .await;
        click(app, 80., app.get_sidebar_content_top() + 146., Left);
        wait("catalog and Somi bookmarks", || {
            let rows = comics.get_rows();
            comics.get_split()
                && !comics.get_loading()
                && comics.get_main_count() == 60
                && rows.row_count() == 120
                && [0, 60].iter().all(|&i| {
                    rows.row_data(i)
                        .is_some_and(|r| r.marked && r.cover.size().width > 0)
                })
        })
        .await;
        let middle = (app.get_view_width() + app.get_workspace_rail()) / 2.;
        delay(150).await;
        capture(app, &folder.join("manga-bookmarks-all.jpg"));
        click(app, app.get_view_width() - 27., 65., Left);
        wait("second Somi bookmark page", || {
            !comics.get_loading()
                && comics.get_other_page() == 2
                && comics.get_rows().row_count() == 106
        })
        .await;
        assert_eq!(comics.get_list_page(), 1);
        click(app, middle + 66., 128., Left);
        wait("saved Somi post", || {
            comics.get_page() == 0 && comics.get_image().size().width > 0
        })
        .await;
        assert!(comics.get_board());
        key(Key::Escape);
        assert!(comics.get_selected() < 0);
        click(app, middle - 27., 65., Left);
        wait("second catalog bookmark page", || {
            !comics.get_loading() && comics.get_list_page() == 2 && comics.get_rows().row_count() == 92
        })
        .await;
        assert_eq!(comics.get_other_page(), 2);
        click(app, app.get_workspace_rail() + 66., 128., Left);
        assert!(comics.get_catalog() && comics.get_selected() == 0 && comics.get_page() < 0);
        key(Key::Escape);
        click(app, 100., app.get_sidebar_content_top() + 184., Left);
        wait("catalog bookmarks", || {
            comics.get_source() == 3
                && !comics.get_loading()
                && comics.get_rows().row_count() > 0
                && comics.get_rows().iter().all(|v| v.marked)
        })
        .await;
        capture(app, &folder.join("manga-bookmarks.jpg"));
        click(app, 163., app.get_sidebar_content_top() + 184., Left);
        wait("Somi bookmarks from the sidebar", || {
            comics.get_source() == 4 && !comics.get_loading()
        })
        .await;
        click(app, 80., app.get_sidebar_content_top() + 78., Left);
        wait("Somi board", || {
            comics.get_source() == 1
                && !comics.get_loading()
                && comics
                    .get_rows()
                    .row_data(0)
                    .is_some_and(|c| c.cover.size().width > 0)
        })
        .await;
        assert_eq!(comics.get_sort(), 0);
        assert_eq!(comics.get_days(), 30);
        delay(180).await;
        capture(app, &folder.join("somi.jpg"));
        click(
            app,
            app.get_view_width() - 126.,
            app.get_view_height() - 24.,
            Left,
        );
        window.dispatch_event(WindowEvent::KeyPressed { text: "6".into() });
        key(Key::Return);
        wait("Somi page number entry", || {
            comics.get_list_page() == 6 && comics.get_rows().row_count() == 16
        })
        .await;
        click(app, app.get_view_width() - 178., 26., Left);
        click(app, app.get_view_width() - 178., 129., Left);
        wait("three months of Somi", || {
            comics.get_days() == 90
                && comics.get_list_page() == 1
                && comics.get_previous().row_count() == 0
                && comics.get_sort() == 0
                && !comics.get_loading()
                && comics
                    .get_rows()
                    .iter()
                    .take(12)
                    .all(|c| c.cover.size().width > 0)
        })
        .await;
        click(app, app.get_workspace_rail() + 70., 170., Left);
        wait("Somi single click reader", || {
            comics.get_page() == 0 && comics.get_image().size().width > 0
        })
        .await;
        back(app).await;
        wait("Somi board after Back", || {
            comics.get_selected() < 0
                && comics.get_page() < 0
                && comics.get_source() == 1
                && app.get_comics_open()
        })
        .await;
        click(app, 80., app.get_sidebar_content_top() + 112., Left);
        wait("local series", || {
            comics.get_source() == 2 && !comics.get_loading() && comics.get_rows().row_count() > 0
        })
        .await;
        click(app, app.get_workspace_rail() + 68., 170., Left);
        key(Key::Return);
        wait("local page", || comics.get_image().size().width > 0).await;
        let previous_page = comics.get_image();
        key(Key::LeftArrow);
        wait("next local page", || {
            comics.get_page() == 1
                && comics.get_image().size().width > 0
                && comics.get_image() != previous_page
        })
        .await;
        window.dispatch_event(WindowEvent::KeyPressed { text: "v".into() });
        wait("spread after solo cover", || {
            comics.get_page() == 1 && comics.get_second_image().size().width > 0
        })
        .await;
        let point_reader = |x, y| {
            window.dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            });
        };
        let mid_x = app.get_view_width() / 2.;
        let mid_y = app.get_view_height() / 2.;
        point_reader(mid_x, mid_y);
        delay(180).await;
        capture(app, &folder.join("reader-move.jpg"));
        delay(1550).await;
        capture(app, &folder.join("reader-center.jpg"));
        point_reader(44., mid_y);
        delay(180).await;
        capture(app, &folder.join("reader-wake.jpg"));
        delay(1550).await;
        capture(app, &folder.join("reader-side.jpg"));
        point_reader(mid_x, 28.);
        delay(180).await;
        capture(app, &folder.join("reader.jpg"));
        click(app, app.get_view_width() - 81., 28., Left);
        point_reader(mid_x, mid_y);
        capture(app, &folder.join("reading-menu.jpg"));
        key(Key::LeftArrow);
        assert_eq!(comics.get_page(), 1, "the open menu owns reader keys");
        click(app, app.get_view_width() - 168., 76., Left);
        assert!(!comics.get_rtl());
        // Close synchronously before the next key. Posting a mouse Back
        // returns before the window receives it, and the page stays the same.
        key(Key::Escape);
        assert_eq!(comics.get_page(), 1, "Escape closes only reading settings");
        key(Key::RightArrow);
        wait("next pair in left to right mode", || {
            comics.get_page() == 3 && !comics.get_reading()
        })
        .await;
        window.dispatch_event(WindowEvent::KeyPressed { text: "t".into() });
        wait("page list", || {
            let previews = comics.get_previews();
            previews.row_count() > 0 && previews.iter().all(|p| p.size().width > 0)
        })
        .await;
        capture(app, &folder.join("page-list.jpg"));
        key(Key::Home);
        key(Key::Return);
        wait("jump to cover", || {
            comics.get_page() == 0
                && !comics.get_reading()
                && comics.get_second_image().size().width == 0
                && comics.get_previews().row_count() == 0
        })
        .await;
        let bar = LogicalPosition::new(app.get_view_width() / 2., app.get_view_height() - 20.);
        window.dispatch_event(WindowEvent::PointerMoved { position: bar });
        delay(180).await;
        window.dispatch_event(WindowEvent::PointerPressed {
            position: bar,
            button: Left,
        });
        let last = LogicalPosition::new(app.get_view_width() - 89., bar.y);
        window.dispatch_event(WindowEvent::PointerMoved { position: last });
        capture(app, &folder.join("reader-scrub.jpg"));
        assert_eq!(comics.get_page(), 0, "drag previews without turning");
        window.dispatch_event(WindowEvent::PointerReleased {
            position: last,
            button: Left,
        });
        wait("jump to final page on release", || {
            comics.get_page() == comics.get_pages() - 1 && !comics.get_reading()
        })
        .await;
        for _ in 0..2 {
            window.dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(400., 300.),
                delta_x: 0.,
                delta_y: 60.,
            });
        }
        wait("one previous spread per wheel gesture", || {
            comics.get_page() == comics.get_pages() - 3
                && comics.get_second_image().size().width > 0
        })
        .await;
        delay(80).await;
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(400., 300.),
            delta_x: 0.,
            delta_y: 60.,
        });
        wait("next distinct wheel notch", || {
            comics.get_page() == comics.get_pages() - 5 && !comics.get_reading()
        })
        .await;
        key(Key::F8);
        assert!(
            comics.get_rows().row_count() == 0
                && comics.get_image().size().width == 0
                && comics.get_second_image().size().width == 0
        );
        key(Key::F8);
        wait("restore manga", || comics.get_rows().row_count() > 0).await;
        key(Key::Escape);
        assert!(!app.get_comics_open());
        println!("Manga grid, detail, bookmarks, local pages and privacy passed");
        click(app, 26., 74., Left);
        wait("Home preview grid", || {
            app.get_home_open() && app.get_home_previews().row_count() == 9
        })
        .await;
        assert_eq!(app.get_month_view().count, 26);
        assert_eq!(app.get_month_view().days.row_count(), 42);
        capture(app, &folder.join("home.jpg"));
        assert_eq!(app.get_month_view().releases.row_count(), 2);
        wait("day panel covers", || {
            let view = app.get_month_view();
            view.days
                .row_data(view.selected_slot as usize)
                .is_some_and(|day| {
                    day.covers.row_count() == 2
                        && day.covers.iter().all(|cover| cover.size().width > 0)
                })
        })
        .await;
        let plan = app.get_month_view();
        let wish = plan.releases.row_data(1).unwrap();
        assert!(wish.wished);
        let charges = plan
            .events
            .iter()
            .find(|day| day.date == "2026-10-05")
            .unwrap()
            .payments;
        assert_eq!(charges.row_count(), 2);
        assert!(charges.iter().any(|row| row.detail == "무료 끝남"));
        click(app, 1035., 246., Left);
        wait("Home wishlist detail", || releases.get_inspecting()).await;
        assert_eq!(
            releases
                .get_cards()
                .row_data(releases.get_detail() as usize)
                .unwrap()
                .id,
            wish.work_id
        );
        capture(app, &folder.join("home-wish.jpg"));
        key(Key::Escape);
        key(Key::Escape);
        assert!(app.get_home_open() && !app.get_release_open());
        // Switch to Assets and back without giving a new Home read time to complete.
        click(app, 65., 74., Left);
        assert!(!app.get_home_open());
        click(app, 26., 74., Left);
        assert!(app.get_home_open() && !app.get_home_loading());
        assert_eq!(app.get_month_view().releases.row_count(), 2);
        assert_eq!(app.get_home_previews().row_count(), 9);
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(1230., 772.),
        });
        capture(app, &folder.join("home-return.jpg"));
        click(app, 72., app.get_sidebar_content_top() + 235., Left);
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "읽을 책".into(),
        });
        assert_eq!(app.get_quick_memo(), "읽을 책");
        key(Key::Escape);
        click(app, 1120., 356., Left);
        wait("memo editor", || app.get_memo_open()).await;
        delay(55).await;
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "발매일 확인".into(),
        });
        assert_eq!(app.get_day_memo(), "발매일 확인");
        capture(app, &folder.join("memo.jpg"));
        let date = app.get_month_view().date;
        let tail = format!("{}발매일 확인", "가".repeat(491));
        app.invoke_edit_memo(date.clone(), tail.as_str().into());
        app.invoke_edit_memo(date.clone(), format!("📖 추가할 글{tail}").into());
        assert_eq!(app.get_day_memo(), format!("📖 {tail}").as_str());
        app.invoke_edit_memo(date, "발매일 확인".into());
        key(Key::Escape);
        delay(50).await;
        assert!(app
            .get_month_view()
            .events
            .iter()
            .any(|d| d.has_memo && d.memo_title == "발매일 확인"));
        click(app, 1100., 443., Left);
        wait("review rows", || {
            app.get_task_index() >= 0 && app.global::<super::ReviewState>().get_total() > 0
        })
        .await;
        capture(app, &folder.join("home-review.jpg"));
        key(Key::Escape);
        assert_eq!(app.get_task_index(), -1);
        assert_eq!(app.get_entries().row_count(), 2);
        assert_eq!(app.get_subscriptions().row_count(), 1);
        assert_eq!(app.get_income(), "₩1,245,000");
        assert_eq!(app.get_expense(), "₩20,700");
        click(app, 1090., 588., Left);
        delay(200).await;
        capture(app, &folder.join("ledger.jpg"));
        click(app, 1090., 693., Left);
        delay(200).await;
        capture(app, &folder.join("subscriptions.jpg"));
        assert!(app.get_entries().iter().any(|row| row.count.contains('₩')));
        // Show only the confirmation surface. This fixture never opens a vault.
        app.set_library(true);
        let queue = app.get_attention().iter().position(|row|row.label=="처리 대기").unwrap();
        app.invoke_open_home_task(queue as i32);
        assert!(app.get_settings_open() && app.get_settings_start()==4);
        delay(80).await;
        capture(app,&folder.join("capture-queue.jpg"));
        key(Key::Escape);
        assert!(app.get_home_open() && !app.get_settings_open());
        app.set_notes_connected(true);
        app.set_notes_writable(true);
        app.set_notes_origin("https://sync.example.invalid".into());
        delay(50).await;
        capture(app, &folder.join("memo-tools.jpg"));
        click(app, 96., app.get_sidebar_content_top() + 191., Left);
        assert!(app.get_confirm_sync());
        delay(50).await;
        capture(app, &folder.join("memo-sync.jpg"));
        key(Key::Escape);
        assert!(!app.get_confirm_sync() && app.get_home_open());
        app.set_notes_origin(Default::default());
        app.set_notes_connected(false);
        app.set_notes_writable(false);
        app.set_library(false);
        #[cfg(feature = "home-account")]
        check_links(app, &folder, &clipboard).await;
        #[cfg(feature="home-account")]
        check_vault(app,&folder,&clipboard).await;
        #[cfg(feature = "home-account")]
        check_packs(app, &folder).await;
        #[cfg(feature="home-account")]
        check_album(app, &folder).await;
        click(app, 72., app.get_sidebar_content_top() + 108., Left);
        wait("album", || app.get_cards_open()).await;
        delay(45).await;
        capture(app, &folder.join("album.jpg"));
        key(Key::Escape);
        assert!(!app.get_cards_open());
        click(app, 72., app.get_sidebar_content_top() + 76., Left);
        assert!(app.get_release_open() && releases.get_books());
        // Turning off new-volume alerts hides the work even with a recent unread notice.
        assert!(releases.get_cards().iter().all(|r| r.id != "muted"));
        wait("new volume covers", || {
            releases.get_cards().row_count() > 0
                && releases
                    .get_cards()
                    .iter()
                    .all(|r| r.cover.size().width > 0)
        })
        .await;
        capture(app, &folder.join("new-books.jpg"));
        let first_book = releases.get_cards().row_data(0).unwrap();
        assert_eq!(first_book.available.iter().collect::<Vec<_>>(), [1, 2]);
        assert_eq!(first_book.announced.row_data(0), Some(3));
        click(app, 440., 205., Left);
        wait("volume schedule", || releases.get_inspecting()).await;
        capture(app, &folder.join("new-book-schedule.jpg"));
        key(Key::Escape);
        assert!(releases.get_opened() && releases.get_unread() == 1);
        click(app, 404., 81., Left);
        assert_eq!(releases.get_tab(), 1);
        assert!(releases
            .get_cards()
            .iter()
            .any(|r| r.available.row_data(0) == Some(3) && r.announced.row_count() == 0));
        capture(app, &folder.join("new-books-japan.jpg"));
        click(app, 350., 160., Left);
        wait("open manga from new books", || {
            app.get_work_dialog() && !app.get_work_info().title.is_empty()
        })
        .await;
        key(Key::Escape);
        assert!(releases.get_opened() && releases.get_tab() == 1);
        key(Key::Escape);
        click(app, 1035., 772., Left);
        wait("manga pick", || {
            app.get_pick_mode() == 0 && !app.get_pick_id().is_empty()
        })
        .await;
        let original = app.get_manga_rows();
        assert_eq!(original.row_count(), 3);
        capture(app, &folder.join("manga-pick.jpg"));
        click(app, 104., 695., Left);
        wait("one replacement", || {
            !app.get_pick_loading()
                && app.get_manga_rows().row_data(0).unwrap().id != original.row_data(0).unwrap().id
        })
        .await;
        let replaced = app.get_manga_rows();
        assert_eq!(
            replaced.row_data(1).unwrap().id,
            original.row_data(1).unwrap().id
        );
        let excluded = replaced.row_data(0).unwrap().id;
        click(app, 300., 695., Left);
        wait("exclude recommendation", || {
            !app.get_pick_loading() && app.get_excluded_count() == 1
        })
        .await;
        assert!(!app.get_manga_rows().iter().any(|r| r.id == excluded));
        key(Key::Return);
        wait("picked work", || {
            app.get_work_dialog() && !app.get_work_info().title.is_empty()
        })
        .await;
        key(Key::Escape);
        key(Key::Escape);
        assert_eq!(app.get_pick_mode(), -1);
        #[cfg(windows)]
        {
            click(app, 1230., 772., Left);
            wait("short pick", || {
                app.get_pick_mode() == 2 && app.get_frame_number() > 0
            })
            .await;
            let clips=app.global::<crate::Clips>();
            let first=app.get_pick_id();
            let clock=app.global::<crate::VideoControls>();
            wait("pick duration",||clock.get_duration_ms()>1800).await;
            app.set_paused(true);
            delay(100).await;
            clock.invoke_seek(1500);
            wait("short paused seek",||(clock.get_position_ms()-1500).abs()<240).await;
            clock.invoke_set_volume(43);
            assert!(app.get_paused() && clock.get_volume()==43);
            capture(app, &folder.join("short-pick.jpg"));
            key(Key::DownArrow);
            wait("second short",||!app.get_pick_loading() && clips.get_before()).await;
            let second=app.get_pick_id();
            assert_ne!(first,second);
            key(Key::UpArrow);
            wait("previous short",||!app.get_pick_loading() && app.get_pick_id()==first).await;
            key(Key::DownArrow);
            wait("short forward",||!app.get_pick_loading() && app.get_pick_id()==second).await;
            click(app,216.,26.,Left);
            wait("video recommendations",||app.get_pick_mode()==1 && clips.get_rows().row_count()==3).await;
            let cards:Vec<_>=clips.get_rows().iter().map(|r|r.id).collect();
            clips.invoke_act("replace".into(),1);
            wait("one replacement",||!app.get_pick_loading()).await;
            for (i,row) in clips.get_rows().iter().enumerate(){
                assert_eq!(row.id==cards[i],i!=1);
            }
            clips.invoke_act("preview".into(),1);
            wait("video preview",||app.get_frame_number()>0).await;
            delay(90).await;
            capture(app,&folder.join("video-picks.jpg"));
            clips.invoke_act("exclude".into(),1);
            wait("video exclusion",||!app.get_pick_loading() && clips.get_removed()==1).await;
            click(app,290.,26.,Left);
            wait("return to shorts",||app.get_pick_mode()==2 && !app.get_pick_loading() && app.get_frame_number()>0).await;
            println!("Short seek, volume, back and forward, one video replacement and exclusion passed");
            click(app, 1120., 26., Left);
            wait("video source folders", || {
                app.get_sources_open() && app.get_source_folders().row_count() > 0
            })
            .await;
            click(app, 404., 228., Left);
            assert_eq!(app.get_source_chosen().row_count(), 1);
            capture(app, &folder.join("pick-sources.jpg"));
            click(app, 845., 648., Left);
            wait("apply video sources", || {
                !app.get_sources_open() && app.get_frame_number() > 0 && !app.get_pick_loading()
            })
            .await;
            click(app, 1120., 26., Left);
            wait("reopen video sources", || {
                app.get_sources_open() && app.get_source_chosen().row_count() == 1
            })
            .await;
            key(Key::Escape);
            assert!(!app.get_sources_open() && app.get_pick_mode() == 2);
            key(Key::Escape);
            assert!(app.get_pick_mode() == -1 && app.get_frame_number() == 0);
        }
        println!("Calendar covers, drafts, album, new books and picks passed");
        click(app, 72., app.get_sidebar_content_top() + 44., Left);
        assert!(app.get_release_open());
        wait("calendar covers", || {
            releases.get_cards().row_count() > 0
                && releases
                    .get_cards()
                    .iter()
                    .take(8)
                    .all(|r| r.cover.size().width > 0)
        })
        .await;
        capture(app, &folder.join("release-calendar.jpg"));
        click(app, 650., 80., Left);
        assert!(releases.get_wishlist() && releases.get_cards().iter().all(|r| r.wished));
        click(app, 407., 26., Left);
        capture(app, &folder.join("release-browser.jpg"));
        click(app, 834., 174., Left);
        click(app, 500., 174., Left);
        let past = app.get_release_rows();
        assert!(
            past.row_count() > 0
                && past
                    .iter()
                    .all(|r| r.kind == "만화" && r.date.as_str() < "2026-10-31")
        );
        key(Key::Return);
        assert_eq!(app.get_month_view().date, "2026-10-29");
        click(app, 1035., 173., Left);
        wait("direct release detail", || {
            app.get_work_dialog() && app.get_work_info().title == "여름의 편지"
        })
        .await;
        key(Key::Escape);
        assert!(app.get_home_open() && !app.get_work_dialog());
        click(app, 1254., 173., Left);
        assert_eq!(app.get_release_rows().row_count(), 3);
        assert_eq!(app.get_release_cursor(), 1);
        capture(app, &folder.join("release-work.jpg"));
        click(app, 916., 174., Left);
        wait("release work", || {
            app.get_work_info().title == "여름의 편지" && !app.get_work_cover_loading()
        })
        .await;
        key(Key::Escape);
        assert!(app.get_release_open() && !app.get_work_dialog());
        key(Key::DownArrow);
        key(Key::Return);
        assert_eq!(app.get_month_view().date, "2026-11-02");
        assert_eq!(app.get_month_view().count, 0);
        assert_eq!(
            app.get_month_view().releases.row_data(0).unwrap().detail,
            "3권"
        );
        click(app, 1254., 173., Left);
        back(app).await;
        wait("return to release day", || {
            !app.get_release_open() && app.get_home_open()
        })
        .await;
        key(Key::Home);
        click(app, 242., 26., Left);
        assert!(app.get_month_picker());
        capture(app, &folder.join("month-picker.jpg"));
        key(Key::Escape);
        assert!(!app.get_month_picker() && app.get_home_open());
        // September 30 is in the first row of the October 2026 grid.
        click(app, 609., 144., Left);
        let adjacent = app.get_month_view();
        assert_eq!(adjacent.date, "2026-09-30");
        assert_eq!(adjacent.month, 10);
        assert_eq!(
            adjacent
                .days
                .row_data(adjacent.selected_slot as usize)
                .unwrap()
                .date,
            adjacent.date
        );
        capture(app, &folder.join("home-adjacent.jpg"));
        let pack_print = app.get_home_pack_art();
        assert!(pack_print.size().width > 0);
        key(Key::PageUp);
        assert_eq!(app.get_month_view().month, 9);
        assert_eq!(app.get_month_view().date, "2026-09-30");
        key(Key::Home);
        key(Key::LeftArrow);
        wait("previous date previews", || {
            app.get_month_view().date == "2026-10-30" && app.get_home_previews().row_count() == 9
        })
        .await;
        assert_eq!(app.get_home_pack_art(), pack_print);
        click(app, 1074., 26., Left);
        delay(90).await;
        assert!(app.get_home_agenda());
        capture(app, &folder.join("agenda.jpg"));
        click(app, 1044., 26., Left);
        let preview = app.get_home_previews().row_data(0).unwrap().title;
        click(app, 1258., 123., Left);
        click(app, 1035., 224., Left);
        wait("saved image in viewer", || {
            app.get_current() == 0 && app.get_loaded() == 0
        })
        .await;
        assert_eq!(app.get_titles().row_data(0).unwrap(), preview);
        key(Key::Escape);
        assert_eq!(app.get_group_id(), "2026-10-30");
        assert_eq!(app.get_total(), 28);
        delay(160).await;
        capture(app, &folder.join("saved-day.jpg"));
        back(app).await;
        wait("back to selected date", || {
            app.get_home_open() && app.get_month_view().date == "2026-10-30"
        })
        .await;
        click(app, 72., app.get_sidebar_content_top() + 44., Left);
        assert!(releases.get_cards().row_count() > 0);
        key(Key::F8);
        delay(125).await;
        assert!(!app.get_release_open() && releases.get_cards().row_count() == 0);
        assert!(
            app.get_quick_memo().is_empty()
                && app.get_day_memo().is_empty()
                && app.get_attention().row_count() == 0
        );
        assert!(
            app.get_home_previews().row_count() == 0 && app.get_month_view().days.row_count() == 0
        );
        key(Key::F8);
        wait("Home restored", || app.get_home_previews().row_count() == 9).await;
        assert_eq!(app.get_quick_memo(), "읽을 책");
        assert!(app.get_day_memo().is_empty());
        key(Key::Escape);
        assert!(!app.get_home_open() && app.get_area() == 0 && app.get_total() == 1008);
        println!("Home, saved date viewer, calendar return and privacy passed");
        #[cfg(feature = "home-account")]
        archive_check(app, &folder).await;
        #[cfg(feature = "home-account")]
        {
            use crate::{Board, Finance, NoteUI};
            let b = app.global::<Board>();
            let n = app.global::<NoteUI>();
            let f = app.global::<Finance>();
            click(app, 32., 778., Left);
            wait("temporary encrypted notebook", || {
                app.get_board_open() && !b.get_busy()
            })
            .await;
            assert!(b.get_ready() && b.get_writable());
            delay(160).await;
            capture(app, &folder.join("notes.jpg"));
            n.invoke_create("text".into());
            n.set_title("독서 기록".into());
            n.set_body("1권 읽음".into());
            b.set_dirty(true);
            delay(70).await;
            capture(app, &folder.join("note-edit.jpg"));
            key(Key::F8);
            assert!(app.get_private_mode());
            key(Key::F8);
            assert!(b.get_dirty() && n.get_body() == "1권 읽음");
            b.invoke_back();
            wait("save note", || !b.get_busy()).await;
            assert!(n
                .get_all_notes()
                .iter()
                .any(|row| row.title == "독서 기록" && row.body == "1권 읽음"));
            crate::board::submit(
                app,
                serde_json::json!({
                    "op":"note", "id":"", "revision":0, "type":"checklist",
                    "title":"준비물", "items":[{"text":"수첩","checked":true}]
                }),
            );
            wait("open existing checklist", || !b.get_busy()).await;
            let list = n.get_all_notes().iter().find(|r| r.checklist).unwrap();
            n.invoke_select(list.id.clone());
            n.set_pinned(true);
            b.set_dirty(true);
            n.invoke_save();
            wait("pin checklist", || !b.get_busy()).await;
            assert!(n
                .get_all_notes()
                .iter()
                .any(|r| r.id == list.id && r.pinned && r.checklist && r.body == list.body));
            n.invoke_select(list.id.clone());
            n.set_concealed(true);
            b.set_dirty(true);
            n.invoke_save();
            wait("conceal checklist",||!b.get_busy()).await;
            n.invoke_scope(4);
            let masked=n.get_tiles().iter().find(|row|row.id==list.id).unwrap();
            assert!(masked.body.is_empty() && masked.labels.is_empty() && masked.preview=="내용 숨김");
            assert!(!b.invoke_find_titles().iter().any(|row|row.id==list.id));
            delay(55).await;
            capture(app,&folder.join("note-hidden.jpg"));
            n.invoke_select(list.id.clone());
            assert_eq!(n.get_body(),list.body);
            n.set_concealed(false);
            b.set_dirty(true);
            n.invoke_save();
            wait("restore checklist previews",||!b.get_busy()).await;
            n.invoke_scope(0);
            assert!(n.get_tiles().iter().any(|r| r.id==list.id && r.body==list.body && r.checklist));
            n.invoke_create("text".into());
            n.set_title("확인 사항".into());
            n.set_body("## 준비\n- [ ] 자료\n## 작업\n- [x] 정리".into());
            let section=|op:&str,i|n.invoke_section(op.into(),i);
            section("open",0);
            section("add",0);
            n.set_section_name("보관".into());
            section("rename",0);
            section("up",0);
            assert_eq!(n.get_section_names().row_data(2).unwrap(),"보관");
            section("choose",1);
            n.set_move_line(0);
            section("choose",2);
            let path=folder.join("note-edit.jpg");
            crate::drop_preview::event(app,&slint::winit_030::winit::event::WindowEvent::DroppedFile(path.clone()));
            assert!(n.get_body().contains(path.to_str().unwrap()));
            section("copy",0);
            assert!(clipboard.borrow().contains("자료"));
            clipboard.borrow_mut().clear();
            delay(60).await;
            capture(app,&folder.join("note-sections.jpg"));
            section("choose",1);
            let before_deletion=n.get_body();
            section("delete",0);
            assert!(n.get_section_undo() && !n.get_body().contains("## 준비"));
            section("undo",0);
            assert_eq!(n.get_body(),before_deletion);
            section("delete",0);
            section("close",0);
            let edited=n.get_body();
            assert!(!edited.contains("## 준비") && edited.contains("## 보관") && edited.contains("- [x] 정리"));
            n.invoke_save();
            wait("save grouped tasks",||!b.get_busy()).await;
            assert!(n.get_tiles().iter().any(|r|r.body==edited));
            n.invoke_create("ledger".into());
            wait("subscriptions", || f.get_active().row_count() == 1).await;
            delay(100).await;
            capture(app, &folder.join("subscriptions-screen.jpg"));
            f.set_records(true);
            f.invoke_show(1, "".into(), "".into());
            f.set_name("서점".into());
            f.set_date("2026-10-23".into());
            f.set_amount("16000".into());
            b.set_dirty(true);
            delay(70).await;
            capture(app, &folder.join("entry-add.jpg"));
            f.invoke_save();
            wait("add expense", || !b.get_busy()).await;
            let entry = f
                .get_entries()
                .iter()
                .find(|e| e.title == "서점")
                .expect("new expense");
            f.invoke_show(1, entry.id, "".into());
            f.set_amount("17000".into());
            b.set_dirty(true);
            f.invoke_save();
            wait("edit expense", || !b.get_busy()).await;
            assert!(f
                .get_entries()
                .iter()
                .any(|e| e.title == "서점" && e.amount.contains("17,000")));
            delay(80).await;
            capture(app, &folder.join("finance-records.jpg"));
            f.set_records(false);
            f.invoke_show(2, "".into(), "".into());
            f.set_name("음악".into());
            f.set_amount("6900".into());
            f.set_date("2026-10-10".into());
            b.set_dirty(true);
            delay(70).await;
            capture(app, &folder.join("subscription-add.jpg"));
            f.invoke_save();
            wait("add subscription", || !b.get_busy()).await;
            let sub = f
                .get_active()
                .iter()
                .find(|e| e.title == "음악")
                .expect("new subscription");
            f.invoke_show(2, sub.id, "".into());
            f.set_name("음악 스트리밍".into());
            f.set_change_price(true);
            f.set_amount("7900".into());
            f.set_effective("2026-10-15".into());
            b.set_dirty(true);
            b.invoke_back();
            assert!(b.get_confirm());
            app.invoke_resolve_board(true);
            wait("edit subscription", || !b.get_busy()).await;
            let renamed = f
                .get_active()
                .iter()
                .find(|e| e.title == "음악 스트리밍")
                .unwrap();
            f.invoke_show(2, renamed.id, "".into());
            assert!(f.get_history().contains("6,900"));
            f.set_until(f.get_today());
            b.set_dirty(true);
            f.invoke_save();
            wait("end subscription", || !b.get_busy()).await;
            assert!(f.get_ended().iter().any(|e| e.title == "음악 스트리밍"));
            b.invoke_back();
            assert!(b.get_ledger_id().is_empty());
            b.invoke_back();
            assert!(!app.get_board_open() && !app.get_home_open());
            held(Key::Control, &|| type_text("q"));
            type_text("ㄷㅅㄱㄹ");
            wait("note title search", || !app.get_find_loading()).await;
            let result = app.get_find_rows().row_data(0).unwrap();
            assert_eq!(result.kind, 10);
            assert_eq!(result.name, "독서 기록");
            capture(app, &folder.join("find-note.jpg"));
            key(Key::Return);
            wait("note from search", || n.get_editing()).await;
            assert_eq!(n.get_body(), "1권 읽음");
            b.invoke_back();
            b.invoke_back();
            held(Key::Control, &|| type_text("q"));
            wait("asset search after note", || !app.get_find_loading()).await;
            assert!(!app.get_find_rows().iter().any(|row| {
                row.kind == 10 || row.detail.starts_with("최근")
            }));
            type_text("1권 읽음");
            assert!(!app.get_find_rows().iter().any(|r| r.kind == 10));
            key(Key::Escape);
            assert!(!app.get_home_open() && !app.get_find_open());
            println!("Encrypted notes, title-only search, hidden recent destinations, entry and subscription editing passed");
        }
        // Hover the lens of a different tile without opening or selecting it.
        wait("asset grid layout", || app.get_grid_settled()).await;
        let tile_rect = |idx| first_day_tile(app, idx);
        let (x0, y0, w0, h0) = tile_rect(0);
        let (cx0, cy0) = (x0 + w0 / 2., y0 + h0 / 2.);
        let (lx0, ly0) = (x0 + w0 - 16., y0 + h0 - 16.);
        let (x1, y1, w1, h1) = tile_rect(1);
        let (cx1, cy1) = (x1 + w1 / 2., y1 + h1 / 2.);
        let (x4, y4, w4, h4) = tile_rect(4);
        let (cx4, cy4) = (x4 + w4 / 2., y4 + h4 / 2.);
        click(app, cx1, cy1, Left);
        let selected = app.get_selected();
        let offset = app.get_offset();
        let point = |x, y| {
            window.dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            })
        };
        point(cx0, cy0);
        point(lx0, ly0);
        wait("magnifier preview", || app.get_peeking()).await;
        assert!(
            app.get_peek_image().size().width
                > app.get_previews().row_data(0).unwrap().size().width
        );
        capture(app, &folder.join("magnifier.jpg"));
        click(app, lx0, ly0, Left);
        point(cx0, cy0);
        wait("preview dismissed", || app.get_peek_id() < 0).await;
        assert_eq!(
            (app.get_current(), app.get_selected(), app.get_offset()),
            (-1, selected, offset)
        );
        point(lx0, ly0);
        wait("pending magnifier", || app.get_peek_id() == 0).await;
        key(Key::F8);
        delay(230).await;
        assert!(app.get_peek_image().size().width == 0 && app.get_peek_id() < 0);
        key(Key::F8);
        wait("asset grid after privacy", || app.get_grid_settled()).await;
        point(cx0, cy0);
        println!("Original on hover, pointer leave and privacy cancellation passed");
        // A plain click only anchors the next range. Exercise real modifier
        // events, then open a sparse sequence whose second image is not #1.
        click(app, cx0, cy0, Left);
        assert_eq!(app.get_marked_count(), 0);
        held(Key::Shift, &|| click(app, cx4, cy4, Left));
        assert_eq!(app.get_marked_count(), 5);
        point(180., 540.);
        wait("unmasked selection thumbnails", || {
            app.get_previews().row_data(27).unwrap().size().width > 0
        })
        .await;
        capture(app, &folder.join("selection.jpg"));
        held(Key::Control, &|| click(app, cx1, cy1, Left));
        assert_eq!(
            app.get_marked_indices().iter().collect::<Vec<_>>(),
            [0, 2, 3, 4]
        );
        click(app, cx1, cy1, Right);
        assert_eq!(app.get_menu_index(), 1);
        delay(35).await;
        type_text("i");
        delay(230).await;
        assert_eq!(app.get_facts_index(), 1);
        assert_eq!(app.get_marked_count(), 4);
        key(Key::Escape);
        delay(230).await;
        click(app, cx0, cy0, Right);
        delay(35).await;
        click(app, cx0 + 45., cy0 + 51., Left);
        assert_eq!(clipboard.borrow().as_str(), "https://example.org/art/1");
        type_text("i");
        delay(230).await;
        assert!(app.get_info_open() && app.get_facts_index() == -1);
        capture(app, &folder.join("multi-info.jpg"));
        key(Key::Escape);
        delay(230).await;
        let bar_x = app.get_sidebar_width() + (app.get_grid_width() - 690.) / 2.;
        click(app, bar_x + 457., 736., Left);
        assert_eq!((app.get_current(), app.get_viewer_total()), (0, 4));
        key(Key::RightArrow);
        assert_eq!(app.get_current(), 2);
        assert!(app.get_hidden_item());
        key(Key::RightArrow);
        wait("selection original", || app.get_loaded() == 3).await;
        point(700., 752.);
        delay(240).await;
        assert!(app.get_strip_visible());
        capture(app, &folder.join("selection-viewer.jpg"));
        back(app).await;
        wait("selection return", || app.get_grid_settled()).await;
        assert_eq!((app.get_marked_count(), app.get_offset()), (4, 0.));
        key(Key::Escape);
        assert_eq!((app.get_selected(), app.get_marked_count()), (-1, 0));
        click(app, cx0, cy0, Left);
        held(Key::Shift, &|| key(Key::RightArrow));
        assert_eq!(app.get_marked_count(), 2);
        type_text("p");
        wait("keyboard preview", || app.get_peeking()).await;
        assert_eq!(app.get_peek_id(), 1);
        key(Key::Escape);
        assert!(!app.get_peeking() && app.get_marked_count() == 2);
        key(Key::Space);
        assert_eq!(app.get_marked_indices().iter().collect::<Vec<_>>(), [0]);
        key(Key::DownArrow);
        assert!(app.get_selected() > 1 && app.get_marked_count() == 1);
        held(Key::Control, &|| {
            window.dispatch_event(WindowEvent::KeyPressed { text: "a".into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: "a".into() });
        });
        assert_eq!(app.get_marked_count(), 1008);
        key(Key::End);
        assert!(app.get_offset() + app.get_unobscured_height() >= app.get_total_height() - 1.);
        delay(60).await;
        capture(app, &folder.join("last-row-selected.jpg"));
        click(app, 80., app.get_sidebar_content_top() + 46., Left);
        assert_eq!(app.get_marked_count(), 0);
        println!(
            "Multi-select, focused navigation, selected viewer, masking and folder reset passed"
        );
        assert!(app.get_direct_only() && app.get_total() == 252);
        click(app, 254., 263., Left);
        assert!(!app.get_direct_only() && app.get_total() == 756);
        delay(160).await;
        capture(app, &folder.join("folders.jpg"));
        let expanded = app.get_grid_height();
        let wheel = |delta_y| {
            window.dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(640., 420.),
                delta_x: 0.,
                delta_y,
            });
        };
        wheel(-60.);
        delay(160).await;
        assert!((app.get_grid_height() - expanded - 60.).abs() < 1.);
        assert_eq!(app.get_offset(), 0.);
        wheel(-300.);
        delay(160).await;
        let compact = app.get_grid_height();
        wheel(60.);
        delay(160).await;
        assert_eq!(app.get_grid_height(), compact);
        let anchor = app.get_offset();
        assert!(anchor > 0. && (compact - expanded + anchor - 300.).abs() < 1.);
        capture(app, &folder.join("folders-scrolled.jpg"));
        click(app, 1200., 76., Left);
        delay(220).await;
        assert_eq!(
            (app.get_grid_height(), app.get_offset()),
            (expanded, anchor)
        );
        wheel(-60.);
        delay(220).await;
        assert_eq!(app.get_grid_height(), compact);
        assert!((app.get_offset() - anchor - 60.).abs() < 1.);
        app.invoke_scroll_to(0.);
        assert_eq!(app.get_grid_height(), expanded);
        let top = app.get_sidebar_content_top();
        drag_folder(app, (80., top + 114.), (80., top + 71.), false).await;
        assert_eq!(app.get_folders().row_data(1).unwrap().id, "water");
        capture(app, &folder.join("folder-order.jpg"));
        drag_folder(app, (290., 155.), (474., 155.), true).await;
        assert_eq!(app.get_folders().row_data(1).unwrap().id, "mountains");
        assert_eq!(app.get_folder_id(), "landscape");
        click(app, 308., 155., Left);
        assert_eq!(app.get_folder_id(), "mountains");
        delay(70).await;
        capture(app, &folder.join("subfolder.jpg"));
        // A media filter with no matches must reset inside this leaf folder.
        click(app, 1050., 26., Left);
        assert_eq!((app.get_media_filter(), app.get_total()), (2, 0));
        click(
            app,
            app.get_sidebar_width() + app.get_grid_width() / 2.,
            445.,
            Left,
        );
        assert_eq!(app.get_folder_id(), "mountains");
        assert_eq!((app.get_media_filter(), app.get_total()), (0, 252));
        click(app, 251., 72., Left);
        assert_eq!(app.get_folder_id(), "landscape");
        delay(60).await;
        click(app, 20., app.get_sidebar_content_top() + 46., Left);
        assert_eq!(app.get_folder_id(), "landscape");
        click(app, 80., app.get_sidebar_content_top() + 80., Left);
        assert_eq!(app.get_folder_id(), "sky");
        click(app, 20., app.get_sidebar_content_top() + 46., Left);
        click(app, 38., app.get_sidebar_content_top() - 65., Left);
        assert_eq!(app.get_total(), 1008);
        click(app, 146., app.get_sidebar_content_top() - 65., Left);
        let covers_ready = || app.get_places().iter().all(|g| g.covers.row_count() == 3);
        assert!(app.get_overview_open() && app.get_places_count() == 7);
        assert_eq!(
            app.get_sidebar_counts().iter().collect::<Vec<_>>(),
            [1008, 7, 3, 112]
        );
        wait("artist covers", || {
            covers_ready()
                && app
                    .global::<crate::ArtistHub>()
                    .get_today()
                    .iter()
                    .all(|row| row.covers.row_count() > 0)
        })
        .await;
        capture(app, &folder.join("artists.jpg"));
        let hub = app.global::<crate::ArtistHub>();
        let prev = hub.get_today().row_data(0).unwrap().id;
        hub.invoke_reroll();
        assert_ne!(hub.get_today().row_data(0).unwrap().id, prev);
        hub.invoke_change(5);
        assert_eq!(app.get_places().row_count(), 7);
        hub.invoke_change(0);
        click(app, 445., 235., Left);
        assert_eq!(app.get_total(), 144);
        assert!(!app.get_overview_open());
        back(app).await;
        wait("return to artists", || app.get_overview_open()).await;
        search("lune");
        wait("artist in unified search",|| !app.get_find_loading() && app.get_find_rows().row_data(0).is_some_and(|r|r.kind==3)).await;
        key(Key::Return);
        assert_eq!(app.get_group_id(), "Lune");
        key(Key::Escape);
        assert!(app.get_overview_open() && app.get_places().row_count()==7);
        key(Key::F8);
        assert!(app.get_private_mode() && app.get_places().row_count() == 0);
        key(Key::F8);
        assert_eq!(app.get_places().row_count(), 7);
        click(app, 48., app.get_sidebar_content_top() - 32., Left);
        assert_eq!(app.get_places_count(), 3);
        wait("album covers", covers_ready).await;
        capture(app, &folder.join("albums.jpg"));
        click(app, 20., app.get_sidebar_content_top() + 52., Left);
        assert_eq!(tree.get_closed_albums().row_count(), 1);
        window_state::check_branches(app, &folder.join("album-view.json"));
        delay(50).await;
        capture(app, &folder.join("albums-folded.jpg"));
        click(app, 100., app.get_sidebar_content_top() + 86., Left);
        assert_eq!(app.get_group_name(), "푸른 색감");
        key(Key::Escape);
        assert!(app.get_overview_open());
        click(app, 305., 130., Left);
        assert_eq!(app.get_total(), 672);
        click(app, 502., 26., Left);
        assert!(app.get_direct_only() && app.get_total() == 336);
        click(app, 228., 26., Left);
        assert!(app.get_overview_open());
        click(app, 143., app.get_sidebar_content_top() - 35., Left);
        assert_eq!(app.get_total(), 112);
        wait("unfiled thumbnails", || {
            app.get_previews().row_data(0).unwrap().size().width > 0
        })
        .await;
        delay(180).await;
        app.set_columns(8);
        wait("compact dates", || app.invoke_day_end_at(0.) >= 2).await;
        for justified in [false, true] {
            app.set_justified(justified);
            delay(100).await;
            let days = app.get_days();
            let second = days.row_data(1).unwrap();
            let first = days.row_data(0).unwrap();
            assert_eq!(first.top, second.top);
            assert!(first.left + first.width <= second.left);
            let tile = second.tiles.row_data(0).unwrap();
            click(
                app,
                224. + tile.left + tile.w / 2.,
                94. + tile.top + tile.h / 2.,
                Left,
            );
            assert_eq!(app.get_selected(), second.first);
            capture(
                app,
                &folder.join(if justified {
                    "compact-equal.jpg"
                } else {
                    "unsorted.jpg"
                }),
            );
        }
        app.set_columns(6);
        app.set_justified(false);
        delay(50).await;
        click(app, 38., app.get_sidebar_content_top() - 65., Left);
        assert_eq!(app.get_total(), 1008);
        println!(
            "Artist selection, filtered return, masking, album scopes and unfiled gallery passed"
        );
        wait("asset scroll rail", || app.get_grid_settled()).await;
        click(
            app,
            app.get_sidebar_width() + app.get_grid_width() - 8.,
            360.,
            Left,
        );
        assert!(app.get_offset() > 0.);
        key(Key::Home);
        wait("visible after scrub", || {
            app.get_previews().row_data(0).unwrap().size().width > 0
        })
        .await;
        // Clicking a tile without info open must NOT auto-open Inspector.
        click(app, 275., 180., Left);
        assert!(!app.get_info_open());
        click(app, 1150., 26., Left);
        assert!(app.get_info_open() && app.get_reveal_info());
        delay(250).await;
        assert_eq!(app.get_facts_owner(), 0);
        assert!(!app.get_facts().source.is_empty());
        key(Key::RightArrow);
        wait("inspector selection", || app.get_facts_owner() == 1).await;
        assert!(!app.get_facts().folders.is_empty());
        wait("post thumbnails", || {
            app.get_siblings().row_count() == 4
                && app
                    .get_siblings()
                    .iter()
                    .all(|row| row.cover.size().width > 0)
        })
        .await;
        assert!(app.get_siblings().row_data(1).unwrap().active);
        capture(app, &folder.join("info.jpg"));
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(1080., 612.), delta_x:0., delta_y:-323.,
        });
        delay(80).await;
        capture(app, &folder.join("info-scrolled.jpg"));
        click(app, 1080., 689., Left);
        delay(80).await;
        capture(app, &folder.join("tags.jpg"));
        click(app, 1010., 761., Left);
        assert_eq!(app.get_tag_filters().row_data(0).unwrap().key, "lake");
        assert_eq!(app.get_total(), 252);
        delay(250).await;
        capture(app, &folder.join("tag-results.jpg"));
        app.invoke_open_find();
        click(app, 701., 176., Left); // 태그, after the wider 폴더·캐릭터 scope
        window.dispatch_event(WindowEvent::KeyPressed {
            text: "sunset".into(),
        });
        wait("tag search", || {
            !app.get_find_loading() && app.get_find_rows().row_data(0).is_some_and(|r| r.kind == 6)
        })
        .await;
        capture(app, &folder.join("tag-search.jpg"));
        held(Key::Shift, &|| key(Key::Return));
        assert!(app.get_tag_filters().row_data(1).unwrap().excluded);
        assert_eq!(app.get_total(), 252);
        // Excluding a non-overlapping tag keeps the displayed first image.
        assert!(app.get_previews().row_data(0).unwrap().size().width > 0);
        capture(app, &folder.join("tag-combined.jpg"));
        click(app, 340., 72., Left);
        assert_eq!(app.get_total(), 0);
        click(app, 409., 72., Left);
        assert_eq!(app.get_total(), 252);
        app.invoke_browse("장면 0002".into(), false, false, 0);
        assert_eq!(app.get_total(), 1);
        app.invoke_choose(0, true, false);
        if !app.get_info_open() { window.dispatch_event(WindowEvent::KeyPressed { text: "i".into() }); }
        wait("filtered post", || {
            app.get_siblings().row_count() == 4
                && app.get_siblings().iter().all(|r| r.cover.size().width > 0)
        })
        .await;
        delay(240).await;
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(1080., 540.), delta_x:0., delta_y:-323.,
        });
        delay(80).await;
        capture(app, &folder.join("filtered-post.jpg"));
        click(app, 1010., 543., Left);
        assert!(app.get_original().size().width > 0);
        wait("post viewer", || {
            app.get_post_mode() && app.get_loaded() == 0
        })
        .await;
        assert_eq!(app.get_viewer_total(), 4);
        assert_eq!(app.get_titles().row_data(0).unwrap(), "장면 0001");
        key(Key::RightArrow);
        wait("next post image", || app.get_loaded() == 1).await;
        key(Key::F8);
        wait("masked post", || {
            app.get_siblings().row_count() == 0 && app.get_tags().row_count() == 0
        })
        .await;
        assert_eq!(app.get_page_previews().row_count(), 0);
        key(Key::F8);
        wait("reveal post", || {
            app.get_loaded() == 1 && app.get_siblings().row_count() == 4
        })
        .await;
        app.invoke_close_viewer();
        assert!(!app.get_post_mode() && app.get_selected() == 0 && app.get_marked_count() == 1);
        assert_eq!(app.get_total(), 1);
        assert_eq!(app.get_query(), "장면 0002");
        click(app, 299., 72., Left);
        assert!(app.get_tag_filters().row_count() == 0 && app.get_query() == "장면 0002");
        app.invoke_browse(Default::default(), false, false, 0);
        app.invoke_choose(1, false, false);
        wait("inspector after post", || app.get_facts_owner() == 1).await;
        println!("Same-post viewer, tag search, privacy and filtered return passed");
        wait("post inspector layout", || app.get_grid_settled()).await;
        click(app, 1252., 641., Left);
        assert!(app.get_copied() && clipboard.borrow().as_str() == app.get_facts().source.as_str());
        key(Key::F8);
        assert!(!app.get_reveal_info());
        wait("inspector masked", || app.get_facts().source.is_empty()).await;
        key(Key::F8);
        wait("inspector restored", || app.get_facts_owner() == 1).await;
        wait("restored inspector layout", || app.get_grid_settled()).await;
        let artist = app.get_facts().artist_id;
        click(app, 1010., 547., Left);
        assert!(!app.get_info_open());
        assert_eq!(app.get_group_id(), artist);
        assert_eq!(app.get_area(), 1);
        delay(240).await;
        held(Key::Control, &|| type_text("q"));
        assert!(app.get_find_open());
        type_text("여름의편지");
        wait("search collection", || {
            !app.get_find_loading() && app.get_find_rows().row_data(0).is_some_and(|r| r.kind == 9)
        })
        .await;
        key(Key::Return);
        wait("search to work", || {
            app.get_work_info().dates.row_count() == 3 && !app.get_work_cover_loading()
        })
        .await;
        // The first release is below the volume selector, also in direct search results.
        let has_orig = app
            .get_work_info()
            .facts
            .row_data(0)
            .is_some_and(|f| f.label == "원제");
        click(app, 1100., if has_orig { 275. } else { 253. }, Left);
        assert!(app.get_home_open() && app.get_month_view().date == "2026-09-25");
        key(Key::Escape);
        held(Key::Control, &|| type_text("q"));
        type_text("여름의편지 3권");
        wait("find release", || {
            !app.get_find_loading() && app.get_find_rows().row_data(0).is_some_and(|r| r.kind == 8)
        })
        .await;
        key(Key::Return);
        assert!(app.get_home_open() && app.get_month_view().date == "2026-11-02");
        key(Key::Escape);
        held(Key::Control, &|| type_text("q"));
        // The explicit date category still opens the calendar.
        click(app, 750., 176., Left);
        type_text("2026-10-29");
        wait("find saved date", || {
            !app.get_find_loading() && app.get_find_rows().row_data(0).is_some_and(|r| r.kind == 7)
        })
        .await;
        key(Key::Return);
        assert!(app.get_home_open() && app.get_month_view().date == "2026-10-29");
        key(Key::Escape);
        assert!(app.get_group_id() == artist && !app.get_home_open());
        held(Key::Control, &|| type_text("q"));
        type_text("Lune");
        wait("artist search", || {
            !app.get_find_loading()
                && app
                    .get_find_rows()
                    .row_data(0)
                    .is_some_and(|r| r.kind == 3 && r.cover.size().width > 0)
        })
        .await;
        capture(app, &folder.join("find.jpg"));
        key(Key::Return);
        assert_eq!(app.get_group_id(), "Lune");
        held(Key::Control, &|| type_text("q"));
        assert!(app.get_find_open());
        type_text("ㅎㅅ");
        key(Key::Return);
        wait("quick folder search", || !app.get_find_open()).await;
        assert_eq!(app.get_folder_id(), "water");
        held(Key::Control, &|| type_text("q"));
        key(Key::Tab);
        key(Key::Tab);
        type_text("장면 000");
        key(Key::Return);
        wait("global asset search", || !app.get_find_open()).await;
        assert_eq!(app.get_total(), 9);
        assert!(app.get_folder_id().is_empty());
        held(Key::Control, &|| type_text("q"));
        key(Key::F8);
        assert!(app.get_private_mode() && !app.get_find_open());
        key(Key::F8);
        wait("asset grid after search", || app.get_grid_settled()).await;
        assert_eq!(app.get_find_rows().row_count(), 0);
        click(app, 38., app.get_sidebar_content_top() - 65., Left);
        println!("Inspector jump, palette results, early Enter, scope and privacy passed");
        click(app, 180., 26., Left);
        assert!(app.get_collapsed());
        delay(220).await;
        capture(app, &folder.join("collapsed.jpg"));
        click(app, 26., 26., Left);
        assert!(!app.get_collapsed());
        search("장면 000");
        key(Key::Return);
        wait("local search", || !app.get_find_open()).await;
        assert_eq!(app.get_total(), 9);
        wait("filtered thumbnails", || {
            app.get_previews().row_data(8).unwrap().size().width > 0
        })
        .await;
        click(app, 275., 180., Right);
        assert_eq!(app.get_menu_index(), 0);
        delay(50).await;
        capture(app, &folder.join("menu.jpg"));
        key(Key::Return);
        assert_eq!(app.get_current(), 0);
        wait("image", || app.get_loaded() == 0).await;
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(724., 755.),
        });
        delay(220).await;
        assert!(app.get_strip_visible());
        click(app, 724., 755., Left);
        assert_eq!(app.get_current(), 1);
        wait("next image", || app.get_loaded() == 1).await;
        capture(app, &folder.join("strip.jpg"));
        window.dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(640., 755.),
            button: Left,
        });
        point(820., 755.);
        window.dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(820., 755.),
            button: Left,
        });
        wait("drag to previous thumbnail", || app.get_loaded() == 0).await;
        key(Key::RightArrow);
        wait("return after strip drag", || app.get_loaded() == 1).await;
        key(Key::Tab);
        assert!(!app.get_strip_visible());
        window.dispatch_event(WindowEvent::KeyPressed { text: "i".into() });
        assert!(app.get_info_open());
        back(app).await;
        wait("Back closes inspector", || !app.get_info_open()).await;
        assert_eq!(app.get_current(), 1);
        back(app).await;
        wait("Back closes viewer", || app.get_current() == -1).await;
        assert_eq!(app.get_selected(), 1);
        println!("Back release closed the dock and viewer one at a time");
        delay(240).await;
        search("장면 0000");
        key(Key::Return);
        wait("local search", || !app.get_find_open()).await;
        assert_eq!(app.get_total(), 0);
        delay(80).await;
        capture(app, &folder.join("empty.jpg"));
        click(
            app,
            app.get_sidebar_width() + app.get_grid_width() / 2.,
            425.,
            Left,
        );
        assert_eq!(app.get_total(), 1008);
        click(
            app,
            app.get_sidebar_width() + app.get_grid_width() - 24.,
            784.,
            Left,
        );
        assert_eq!(app.get_columns(), 5);
        click(app, 1105., 26., Left);
        assert!(app.get_options_open());
        delay(180).await;
        capture(app, &folder.join("options.jpg"));
        app.set_justified(true);
        delay(80).await;
        assert!(app.get_justified());
        click(app, 861., 276., Left);
        assert_eq!((app.get_duration_filter(), app.get_total()), (1, 1));
        assert_eq!(app.get_video_lengths().row_data(0).unwrap(), "0:04");
        click(app, 1092., 372., Left);
        assert!(app.get_safe_only() && app.get_total() == 0);
        click(app, 790., 276., Left);
        assert_eq!(app.get_total(), 1006);
        click(app, 1092., 372., Left);
        assert_eq!(app.get_total(), 1008);
        app.set_groups(false);
        delay(100).await;
        assert!(!app.get_show_dates());
        app.set_groups(true);
        click(app, 896., 192., Left);
        assert_eq!(app.get_aspect(), 1);
        click(app, 1062., 108., Left);
        assert_eq!(app.get_sort_mode(), 3);
        let titles = || app.get_titles().iter().take(8).collect::<Vec<_>>();
        let first_order = titles();
        click(app, 1058., 74., Left);
        assert_ne!(titles(), first_order);
        key(Key::Escape);
        capture(app, &folder.join("filters.jpg"));
        click(app, 317., 26., Left);
        assert_eq!((app.get_aspect(), app.get_sort_mode()), (0, 3));
        click(app, 1105., 26., Left);
        click(app, 884., 108., Left);
        click(app, 1092., 332., Left);
        key(Key::Escape);
        delay(220).await;
        capture(app, &folder.join("justified.jpg"));
        assert!(app.get_favorite() && app.get_oldest());
        assert!(app.get_likes().iter().all(|f| f) && app.get_total() > 0);
        println!(
            "Search, context menu, filmstrip, empty results, reset and combined filters passed"
        );
        search("장면");
        key(Key::F8);
        assert!(app.get_private_mode() && !app.get_searching());
        let sample = folder.canonicalize().unwrap().join("sample.jpg");
        fs::write(&sample, media::PAIRS[0].0).unwrap();
        let drop = Native::DroppedFile(sample);
        drop_preview::event(app, &drop);
        assert!(!app.get_drop_open());
        key(Key::F8);
        drop_preview::event(app, &drop);
        wait("drop preview", || app.get_dropped().size().width > 0).await;
        capture(app, &folder.join("preview.jpg"));
        key(Key::F8);
        assert!(!app.get_drop_open() && app.get_dropped().size().width == 0);
        key(Key::F8);
        app.invoke_scroll_to(app.get_days().row_data(7).unwrap().top + 16.);
        wait("asset grid before resize", || app.get_grid_settled()).await;
        let day = app.get_day();
        window.set_size(LogicalSize::new(960., 600.));
        wait("resize", || app.get_view_width() < 962.).await;
        delay(150).await;
        assert!(app.get_day() <= day && day < app.invoke_day_end_at(app.get_offset()));
        app.invoke_show_home("2026-10-09".into());
        wait("narrow Home", || app.get_home_previews().row_count() == 9).await;
        capture(app, &folder.join("home-narrow.jpg"));
        key(Key::Escape);
        app.invoke_show_works();
        wait("small manga bookcase", || {
            app.get_book_runs().row_count() > 1
                && app
                    .get_book_runs()
                    .iter()
                    .all(|r| r.tiles.iter().all(|v| v.art.size().width > 0))
        })
        .await;
        capture(app, &folder.join("works-narrow.jpg"));
        app.invoke_show_work(0, Default::default());
        wait("small work", || !app.get_work_cover_loading()).await;
        capture(app, &folder.join("detail-narrow.jpg"));
        key(Key::Escape);
        key(Key::Escape);
        // Show the library chrome against generated media only.
        app.set_library(true);
        app.set_more(true);
        delay(50).await;
        capture(app, &folder.join("narrow.jpg"));
        #[cfg(feature = "home-account")]
        {
            // Exercise both actions without issuing a real link or writing the system clipboard.
            let address = format!("https://laku.example/extension-pair#{}", "A".repeat(43));
            let sample = address.clone();
            crate::server::pairing::attach(app, move || {
                let expiry = chrono::Utc::now() + chrono::Duration::minutes(10);
                Ok((sample.clone(), expiry.to_rfc3339()))
            });
            app.set_server_enabled(true);
            app.set_server_ready(true);
            crate::server::connection::check_access(app);
            app.invoke_visit(5, "settings".into(), Default::default());
            delay(80).await;
            click(app, 92., 280., Left);
            delay(50).await;
            capture(app, &folder.join("settings-info.jpg"));
            click(app, 92., 76., Left);
            delay(50).await;
            let rail = app.get_sidebar_width().clamp(188., 256.);
            let right = (app.get_view_width() + rail + (app.get_view_width() - rail - 56.).min(800.)) / 2.;
            click(app, right - 42., 129., Left);
            assert!(app.global::<crate::Graphite>().get_light());
            delay(115).await;
            capture(app, &folder.join("settings-light.jpg"));
            click(app, 92., 246., Left);
            delay(80).await;
            click(app, right - 24., 216., Left);
            assert!(app.get_remember_modes());
            delay(120).await;
            capture(app, &folder.join("settings-modes.jpg"));
            click(app, 92., 76., Left);
            delay(50).await;
            let initial_size = app.window().size();
            let zoom_button = |index: i32| {
                let width = app.get_view_width();
                let rail = app.get_sidebar_width().clamp(188.,256.);
                let right = (width + rail + (width - rail - 56.).min(800.)) / 2.;
                click(app, right - 3. - (5.5 - index as f32) * 78., 178., Left);
            };
            zoom_button(4);
            delay(70).await;
            assert_eq!(app.get_app_zoom(), 125);
            assert_eq!(app.get_effective_zoom(), 100);
            capture(app, &folder.join("settings-zoom.jpg"));
            window.set_size(LogicalSize::new(1280., 800.));
            wait("apply requested zoom on resize", || {
                app.get_effective_zoom() == 125 && (app.get_view_width() - 1024.).abs() < 2.
            })
            .await;
            window.set_size(initial_size);
            wait("fit narrow settings", || {
                app.get_effective_zoom() == 100 && (app.get_view_width() - 960.).abs() < 2.
            })
            .await;
            zoom_button(0);
            wait("scale down", || app.get_view_width() > 1198.).await;
            assert_eq!(app.window().size(), initial_size);
            zoom_button(2);
            wait("restore 100 percent", || app.get_view_width() < 962.).await;
            assert_eq!(app.get_app_zoom(), 100);
            click(app, 92., 178., Left);
            delay(60).await;
            check_connection(app,&folder).await;
            click(app, 872., 422., Left);
            wait("tablet pairing", || {
                app.get_pairing_image().size().width > 0
            })
            .await;
            delay(80).await;
            capture(app, &folder.join("tablet-pairing.png"));
            key(Key::Escape);
            assert!(
                app.get_pairing_clock().is_empty() && app.get_pairing_image().size().width == 0
            );
            delay(60).await;
            click(app, 872., 470., Left);
            wait("PC pairing", || !app.get_pairing_clock().is_empty()).await;
            assert_eq!(app.get_pairing_image().size().width, 0);
            click(app, 624., 376., Left);
            assert_eq!(clipboard.borrow().as_str(), address);
            capture(app, &folder.join("pc-pairing.png"));
            key(Key::Escape);
            key(Key::Escape);
            app.set_server_ready(false);
            app.set_server_enabled(false);
            delay(140).await;
            capture(app, &folder.join("gallery-light.jpg"));
        }
        let size = folder.join("test-window.txt");
        window_state::save(app, &size);
        window.set_size(LogicalSize::new(1060., 650.));
        wait("expand", || app.get_view_width() > 1058.).await;
        window_state::restore_from(app, &size);
        wait("restore", || {
            app.get_view_width() < 962. && app.get_view_height() < 602.
        })
        .await;
        window_state::check_view(app, &folder.join("test-asset-view.json"));
        let kept = folder.join("kept-shelves.json");
        window_state::keep_shelves(app, &kept);
        app.global::<super::ShelfMemory>().invoke_keep();
        wait("shelf choice saved", || kept.exists()).await;
        assert!(!app.get_failed());
        fs::write(folder.join("complete.txt"), "Desktop trial completed\n").unwrap();
        app.hide().unwrap();
    })
    .unwrap();
}

#[cfg(feature = "home-account")]
async fn archive_check(app: &Trial, folder: &std::path::Path) {
    use app_lib::archive as db;
    let lib = folder.join("archive-test");
    let media = folder.join("external");
    fs::create_dir_all(media.join("여행/제주")).unwrap();
    for (i, name) in [
        "여행/제주/산책",
        "정원",
        "여름",
        "바다",
        "건축",
        "풍경",
        "낮",
        "풍경 2",
    ]
    .iter()
    .enumerate()
    {
        fs::write(media.join(format!("{name}.jpg")), media::PAIRS[i].1).unwrap();
    }
    #[cfg(windows)]
    fs::copy(
        std::env::current_exe()
            .unwrap()
            .with_file_name("gallery-clip.mp4"),
        media.join("영상.mp4"),
    )
    .unwrap();
    drop(app_lib::library::Library::open(&lib).unwrap());
    let assets = rusqlite::Connection::open(lib.join("library.sqlite")).unwrap();
    assets
        .execute_batch("PRAGMA journal_mode=WAL;SELECT count(*) FROM assets;")
        .unwrap();
    let mut conn = db::open_archive_db(&lib).unwrap();
    let root = db::add_root(&conn, &media, Some("사진과 영상")).unwrap();
    db::scan_root(&mut conn, &root.id).unwrap();
    #[cfg(windows)]
    let video_id = conn
        .query_row(
            "SELECT id FROM archive_items WHERE media_kind='video'",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    #[cfg(windows)]
    db::update_item_playback(&conn, &video_id, Some(3200), false).unwrap();
    crate::archive::attach(app, lib, std::rc::Rc::new(|| None));
    let ui = app.global::<crate::Archive>();
    click(app, 180., 74., PointerEventButton::Left);
    wait("archive folders and covers", || {
        ui.get_opened()
            && ui.get_tiles().row_count() >= 8
            && ui
                .get_tiles()
                .iter()
                .filter(|r| !r.video)
                .all(|r| r.cover.size().width > 0)
    })
    .await;
    wait("new landscape and portrait thumbnail layout", || {
        let slots = ui.get_slots();
        slots
            .row_data(1)
            .zip(slots.row_data(2))
            .is_some_and(|(wide, tall)| wide.width > tall.width * 1.5 && wide.height == tall.height)
    })
    .await;
    capture(app, &folder.join("archive.jpg"));
    let search = |tabs, query: &str| {
        let window = app.window();
        window.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        window.dispatch_event(WindowEvent::KeyPressed { text: "q".into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: "q".into() });
        window.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
        assert!(app.get_find_open());
        for _ in 0..tabs {
            press(app, Key::Tab);
        }
        window.dispatch_event(WindowEvent::KeyPressed { text: query.into() });
        window.dispatch_event(WindowEvent::KeyReleased { text: query.into() });
        if tabs == 0 {
            capture(app, &folder.join("find-archive.jpg"));
        }
        press(app, Key::Return);
        assert!(!app.get_find_open());
    };
    search(1, "제주");
    assert_eq!(ui.get_nav().row_count(), 1);
    assert_eq!(ui.get_nav().row_data(0).unwrap().name, "제주");
    press(app, Key::Escape);
    search(2, "제주");
    wait("archive child folder filter", || {
        ui.get_filtered_folders() == 0
    })
    .await;
    press(app, Key::Escape);
    wait("clear archive child filter", || {
        ui.get_filtered_folders() == 1
    })
    .await;
    search(0, "정원");
    wait("archive file search", || {
        !ui.get_busy() && ui.get_total() == 1
    })
    .await;
    press(app, Key::Escape);
    wait("restore archive listing", || {
        !ui.get_busy() && ui.get_tiles().row_count() >= 8
    })
    .await;
    assert!(ui.get_tiles().row_data(0).unwrap().folder);
    let first_file = ui.get_slots().row_data(1).unwrap().top;
    ui.set_folder_mode(0);
    wait("compact folders leave more room for files", || {
        ui.get_slots().row_data(1).is_some_and(|s| s.top < first_file)
    })
    .await;
    let right = app.get_view_width();
    let option = |x, y| click(app, right - x, y, PointerEventButton::Left);
    option(190., 26.);
    option(172., 76.);
    press(app, Key::Escape);
    wait("archive split preview", || {
        ui.get_split_index() == 0 && !ui.get_split_busy()
    })
    .await;
    delay(80).await;
    capture(app, &folder.join("archive-split.jpg"));
    option(190., 26.);
    option(354., 76.);
    press(app, Key::Escape);
    delay(80).await;
    assert!(!ui.get_split_view());
    assert!(ui.get_crumbs().row_count() >= 1);
    assert!(ui.get_masonry() && !ui.get_captions() && ui.get_columns() == 5);
    option(190., 26.);
    option(286., 76.);
    option(256., 121.);
    option(257., 176.);
    delay(120).await;
    assert_eq!(
        (ui.get_masonry(), ui.get_columns(), ui.get_captions()),
        (false, 4, true)
    );
    let first = ui.get_slots().row_data(1).unwrap();
    assert!(ui
        .get_slots()
        .iter()
        .skip(1)
        .all(|s| s.height == first.height));
    assert!(ui.get_slots().row_data(5).unwrap().top > first.top);
    capture(app, &folder.join("archive-grid.jpg"));
    press(app, Key::Escape);
    ui.set_list_view(true);
    delay(120).await;
    assert_eq!(ui.get_slots().row_data(1).unwrap().height, 44.);
    capture(app, &folder.join("archive-list.jpg"));
    ui.set_inspected(1);
    ui.set_drawer_open(true);
    delay(120).await;
    capture(app, &folder.join("archive-drawer.jpg"));
    press(app, Key::Escape);
    assert!(!ui.get_drawer_open());
    ui.set_list_view(false);
    delay(120).await;
    ui.set_cursor(1);
    press(app, Key::DownArrow);
    assert_eq!(ui.get_cursor(), 5);
    let heading = ui.get_heading();
    let toggle = |x, y| click(app, x, y, PointerEventButton::Left);
    // Folders start folded and open one level at a time.
    assert_eq!(ui.get_nav().row_count(), 3);
    toggle(22., app.get_sidebar_content_top() + 50.);
    assert_eq!(ui.get_nav().row_count(), 4);
    delay(90).await;
    toggle(33., app.get_sidebar_content_top() + 84.);
    assert_eq!(ui.get_nav().row_count(), 5);
    assert_eq!(ui.get_nav().row_data(4).unwrap().name, "제주");
    toggle(22., app.get_sidebar_content_top() + 50.);
    assert_eq!(ui.get_nav().row_count(), 3);
    toggle(22., app.get_sidebar_content_top() + 50.);
    assert_eq!(ui.get_nav().row_count(), 5);
    assert_eq!(ui.get_heading(), heading);
    assert_eq!(ui.get_cursor(), 5);
    delay(90).await;
    capture(app, &folder.join("archive-tree.jpg"));
    toggle(90., app.get_sidebar_content_top() + 118.);
    wait("nested archive", || !ui.get_busy() && ui.get_total() == 1).await;
    assert!(ui.get_crumbs().row_count() >= 3);
    ui.invoke_request("favorite".into(), 0, Default::default());
    wait("archive favorite", || {
        !ui.get_busy() && ui.get_tiles().row_data(0).unwrap().favorite
    })
    .await;
    ui.invoke_request("tags".into(), 0, "산책".into());
    wait("archive tags", || {
        !ui.get_busy() && ui.get_tiles().row_data(0).unwrap().tags == "산책"
    })
    .await;
    ui.invoke_edit_tags("tags".into(), 0);
    delay(80).await;
    assert!(ui.get_tags().iter().any(|t| t.name == "산책" && t.chosen));
    capture(app, &folder.join("archive-tags.jpg"));
    let right = app.get_view_width();
    click(app, right - 266., 187., PointerEventButton::Left);
    assert!(ui.get_tag_changed());
    app.window().dispatch_event(WindowEvent::KeyPressed {
        text: "풍경".into(),
    });
    delay(80).await;
    click(app, right - 50., 266., PointerEventButton::Left);
    wait("archive tag replacement", || {
        !ui.get_busy() && ui.get_tiles().row_data(0).unwrap().tags == "풍경"
    })
    .await;
    ui.invoke_edit_tags("tags".into(), 0);
    delay(70).await;
    assert!(ui.get_tags().iter().any(|t| t.name == "풍경" && t.chosen));
    press(app, Key::Escape);
    assert!(ui.get_tag_mode().is_empty());
    click(
        app,
        app.get_workspace_rail() + 78.,
        215.,
        PointerEventButton::Left,
    );
    wait("archive original", || ui.get_original().size().width > 0).await;
    capture(app, &folder.join("archive-image.jpg"));
    let right = app.get_view_width();
    let viewer = |x, y| click(app, right - x, y, PointerEventButton::Left);
    viewer(418., 25.);
    wait("favorite in viewer", || {
        !ui.get_busy() && !ui.get_tiles().row_data(0).unwrap().favorite
    })
    .await;
    assert_eq!(ui.get_current(), 0);
    viewer(315., 25.);
    delay(80).await;
    assert!(ui.get_tags().iter().any(|t| t.chosen && t.name == "풍경"));
    press(app, Key::Escape);
    viewer(242., 25.);
    delay(70).await;
    capture(app, &folder.join("archive-viewer-actions.jpg"));
    viewer(310., 175.);
    assert_eq!(ui.get_viewer_menu(), "trash");
    press(app, Key::Escape);
    assert!(ui.get_current() == 0 && media.join("여행/제주/산책.jpg").exists());
    viewer(242., 25.);
    viewer(310., 73.);
    assert_eq!(ui.get_viewer_menu(), "import");
    delay(80).await;
    viewer(294., 207.);
    wait("archive copy", || !ui.get_busy()).await;
    assert_eq!(
        assets
            .query_row("SELECT count(*) FROM assets", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        1,
        "{}",
        ui.get_message()
    );
    assert_eq!(ui.get_current(), 0);
    assert!(ui.get_original().size().width > 0);
    press(app, Key::Escape);
    assert_eq!(ui.get_current(), -1);
    press(app, Key::Escape);
    wait("archive back", || !ui.get_busy() && ui.get_total() > 1).await;
    #[cfg(windows)]
    {
        let idx = ui.get_tiles().iter().position(|r| r.video).unwrap();
        ui.invoke_view(idx as i32);
        wait("archive video", || {
            app.get_archive_video() && app.get_frame_number() > 0
        })
        .await;
        let player = app.global::<crate::VideoControls>();
        wait("archive video resume", || {
            ui.get_resumed() == 3200 && player.get_position_ms() >= 3000
        })
        .await;
        capture(app, &folder.join("archive-video.jpg"));
        click(
            app,
            236.,
            app.get_view_height() - 116.,
            PointerEventButton::Left,
        );
        wait("restart from beginning", || {
            ui.get_resumed() == 0
                && player.get_position_ms() < 1600
                && conn
                    .query_row(
                        "SELECT resume_ms FROM archive_items WHERE id=?1",
                        [&video_id],
                        |r| r.get::<_, i64>(0),
                    )
                    .ok()
                    == Some(0)
        })
        .await;
        assert!(app.get_archive_video());
    }
    press(app, Key::F8);
    assert!(app.get_private_mode() && ui.get_tiles().row_count() == 0 && ui.get_current() == -1);
    press(app, Key::F8);
    wait("archive restore", || !ui.get_busy() && ui.get_total() > 1).await;
    click(app, 65., 74., PointerEventButton::Left);
    assert!(!ui.get_opened() && !app.get_comics_open() && !app.get_works_open());
    assert!(media.join("여행/제주/산책.jpg").exists());
    println!("Archive folders, favorites, tags, viewer, back and privacy passed");
}

#[cfg(feature = "home-account")]
async fn check_links(
    app: &Trial,
    folder: &std::path::Path,
    clipboard: &std::cell::RefCell<String>,
) {
    crate::link_vault::check_format();
    let links = app.global::<crate::LinkVault>();
    let board = app.global::<crate::Board>();
    click(
        app,
        72.,
        app.get_sidebar_content_top() + 140.,
        PointerEventButton::Left,
    );
    wait("open links", || {
        links.get_opened() && board.get_ready() && !board.get_busy()
    })
    .await;
    #[cfg(windows)]
    wait("browser URL drop zone", || links.get_accepts_url()).await;
    let shortcut = folder.join("example.url");
    std::fs::write(
        &shortcut,
        "[InternetShortcut]\r\nURL=https://example.org\r\n",
    )
    .unwrap();
    let drop = slint::winit_030::winit::event::WindowEvent::DroppedFile(shortcut);
    crate::drop_preview::event(app, &drop);
    wait("link save", || !board.get_busy()).await;
    assert_eq!(links.get_total(), 1, "{}", board.get_error());
    links.invoke_act("add".into(), "https://example.org/".into());
    wait("link dedup", || !board.get_busy()).await;
    assert_eq!(links.get_total(), 1);
    board.invoke_back();
    assert!(!links.get_opened() && app.get_home_open());
    delay(70).await;
    click(
        app,
        72.,
        app.get_sidebar_content_top() + 140.,
        PointerEventButton::Left,
    );
    wait("restore links", || {
        links.get_opened() && board.get_ready() && !board.get_busy()
    })
    .await;
    let url = links.get_rows().row_data(0).unwrap().url;
    assert_eq!(url, "https://example.org/");
    links.invoke_act("copy".into(), url.clone());
    assert_eq!(clipboard.borrow().as_str(), url.as_str());
    links.invoke_act("filter".into(), "images".into());
    assert_eq!(links.get_rows().row_count(), 0);
    links.invoke_act("filter".into(), "all".into());
    delay(90).await;
    capture(app, &folder.join("links.jpg"));
    links.invoke_act("delete".into(), url);
    wait("delete link", || !board.get_busy()).await;
    assert_eq!(links.get_total(), 0);
    assert!(links.get_can_undo());
    links.invoke_act("undo".into(), "".into());
    wait("undo link deletion", || !board.get_busy()).await;
    assert_eq!(links.get_total(), 1);
    board.invoke_back();
    delay(60).await;
    println!("Link notebook, drop, normalized duplicate, restore, copy, filter and delete passed");
}

#[cfg(feature = "home-account")]
async fn check_packs(app: &Trial, folder: &std::path::Path) {
    use crate::home_album::packs;
    app.set_library(true);
    let before = app.get_allow_asset_edit();
    app.set_allow_asset_edit(true);
    packs::check_session(app, folder, "ur");
    click(
        app,
        72.,
        app.get_sidebar_content_top() + 108.,
        PointerEventButton::Left,
    );
    wait("pack origin", || app.get_album_open()).await;
    app.set_album_origin("https://example.invalid".into());
    let packs = app.global::<crate::Packs>();
    let act = |op: &str, id: &str| packs.invoke_act(op.into(), id.into());
    let idle = || !packs.get_busy();
    act("list", "");
    wait("available pack", idle).await;
    let choice = packs.get_choices().row_data(0).unwrap();
    let motion = app.get_motion_choice();
    app.set_motion_choice(1);
    wait("daily cover", || packs.get_cover().size().width == 640).await;
    let (w, h) = (app.get_view_width(), app.get_view_height());
    let button = PointerEventButton::Left;
    click(app, (w - 760.) / 2. + 36., 52. + 16. + 52. + 54., button);
    wait("preview sealed pack", || packs.get_preview() == choice.id).await;
    delay(100).await;
    capture(app, &folder.join("pack-cover.jpg"));
    let width = 190f32.min((h - 52. - 144.) / 2.);
    let start = LogicalPosition::new(w / 2. - width * 0.4, (h + 52.) / 2. - width * 0.94);
    for distance in [0.4, 0.82] {
        let end = LogicalPosition::new(start.x + distance * width, start.y);
        let window = app.window();
        window.dispatch_event(WindowEvent::PointerMoved { position: start });
        window.dispatch_event(WindowEvent::PointerPressed {
            position: start,
            button,
        });
        window.dispatch_event(WindowEvent::PointerMoved { position: end });
        delay(155).await;
        if distance < 0.5 {
            capture(app, &folder.join("pack-peel.jpg"));
        }
        window.dispatch_event(WindowEvent::PointerReleased {
            position: end,
            button,
        });
        if distance < 0.5 {
            delay(450).await;
            assert!(
                idle()
                    && packs.get_cards().row_count() == 0
                    && !folder.join("check-pack.json").exists()
            );
        }
    }
    wait("open pack", || idle() && packs.get_opening()).await;
    delay(720).await;
    capture(app, &folder.join("pack-rise.jpg"));
    delay(915).await;
    capture(app, &folder.join("pack-deal.jpg"));
    wait("finish deal", || {
        !packs.get_opening() && packs.get_preview().is_empty()
    })
    .await;
    assert_eq!(packs.get_cards().row_count(), 5, "{}", packs.get_note());
    act("flip", "0");
    // The row is centered. Rest the pointer on the hidden UR card.
    let hint = LogicalPosition::new(w / 2., (h + 52.) / 2.);
    app.window().dispatch_event(WindowEvent::PointerMoved { position: hint });
    delay(560).await;
    capture(app, &folder.join("pack-hint.jpg"));
    act("best", "");
    // The lowest tier turns first and the best card waits.
    assert_eq!(packs.get_revealed(), 2);
    assert_eq!(packs.get_shown().row_data(1), Some(true));
    wait("paced reveal", || packs.get_revealed() == 4).await;
    assert_eq!(packs.get_shown().row_data(2), Some(false));
    delay(240).await;
    capture(app, &folder.join("pack-flash.jpg"));
    delay(620).await;
    capture(app, &folder.join("pack-reveal.jpg"));
    act("flip", "2");
    assert!(packs.get_can_choose() && packs.get_selected() == 0);
    assert!(packs.get_summary().starts_with("UR 1") && packs.get_summary().contains("새 카드 3장"));
    delay(360).await;
    capture(app, &folder.join("pack-best.jpg"));
    act("list", "");
    wait("pending keep", idle).await;
    assert_eq!(packs.get_choices().row_data(0).unwrap().caption, "정리하기");
    act("read", &choice.id);
    wait("pending result", idle).await;
    act("flip", "2");
    assert_eq!(packs.get_selected(), 1);
    delay(310).await;
    capture(app, &folder.join("pack-keep.jpg"));
    packs.set_confirm(true);
    act("keep", "");
    wait("recover lost keep reply", idle).await;
    assert!(
        !packs.get_can_choose() && packs.get_chosen().row_data(2) == Some(true),
        "{}",
        packs.get_note()
    );
    act("list", "");
    wait("last pack", idle).await;
    assert_eq!(
        packs.get_choices().row_data(0).unwrap().caption,
        "최근 결과"
    );
    packs.invoke_reset();
    assert_eq!(packs.get_cover().size().width, 0);
    // The list button starts the tear without another click on the seal.
    packs::check_session(app, folder, "ur");
    act("list", "");
    wait("automatic pack", || {
        idle() && packs.get_cover().size().width == 640
    })
    .await;
    click(app, (w + 760.) / 2. - 64., 174., button);
    wait("automatic tear", || idle() && packs.get_opening()).await;
    delay(215).await;
    capture(app, &folder.join("pack-auto.jpg"));
    click(app, w / 2., h - 51., button);
    wait("skip deal", || {
        !packs.get_opening() && packs.get_revealed() == 5
    })
    .await;
    packs.invoke_reset();
    // An LR card plays its own scene and then returns to the row.
    packs::check_session(app, folder, "lr");
    act("list", "");
    wait("LR pack", idle).await;
    act("open", &choice.id);
    wait("LR deal", || {
        idle() && !packs.get_opening() && packs.get_cards().row_count() == 5
    })
    .await;
    act("flip", "2");
    assert_eq!(packs.get_cutin(), 2);
    delay(1240).await;
    capture(app, &folder.join("pack-lr-turn.jpg"));
    delay(900).await;
    capture(app, &folder.join("pack-lr.jpg"));
    wait("LR return", || packs.get_cutin() == -1).await;
    assert_eq!(packs.get_revealed(), 1);
    packs.invoke_reset();
    // A direct open with motion disabled reveals all five immediately.
    packs::check_session(app, folder, "ur");
    app.set_motion_choice(2);
    act("list", "");
    wait("reduced motion pack", idle).await;
    act("open", &choice.id);
    wait("open without motion", idle).await;
    assert!(!packs.get_opening() && packs.get_revealed() == 5 && packs.get_can_choose());
    app.set_motion_choice(motion);
    packs.invoke_reset();
    app.invoke_toggle_privacy();
    assert!(!app.get_album_open());
    app.invoke_toggle_privacy();
    app.set_library(false);
    packs::attach(app, None);
    app.set_allow_asset_edit(before);
    delay(80).await;
    println!("Daily cover, partial tear cancellation, deal, reduced motion, best-last reveal, pending selection, persisted retry and lost reply recovery passed");
}

#[cfg(feature = "home-account")]
async fn check_album(app: &Trial, folder: &std::path::Path) {
    let before = app.get_allow_asset_edit();
    app.set_library(true);
    crate::home_album::check_session(app);
    click(
        app,
        72.,
        app.get_sidebar_content_top() + 108.,
        PointerEventButton::Left,
    );
    wait("album approval", || app.get_album_open()).await;
    app.set_album_origin("https://example.invalid".into());
    app.invoke_album_request(0);
    let ui = app.global::<crate::CardIndex>();
    let act = |op: &str, arg: &str| ui.invoke_act(op.into(), arg.into());
    let idle = || !app.get_album_loading();
    wait("album index", idle).await;
    assert_eq!(
        app.get_album_rows().row_count(),
        36,
        "{}",
        app.get_album_error()
    );
    // Series of 27, 1, 7 and 1 fill whole rows of the visible column count.
    wait("album columns", || {
        let columns = |n: i32| [27, 1, 7, 1].iter().map(|c| (c + n - 1) / n).sum::<i32>();
        (3..9).any(|n| columns(n) == ui.get_tile_rows())
    })
    .await;
    // Only tiles near the screen are painted.
    let painted = || {
        let rows = app.get_album_rows();
        rows.iter().filter(|r| r.art.size().width > 0).count()
    };
    wait("first faces", || painted() >= 12).await;
    delay(700).await;
    assert!(painted() < 36, "{}", painted());
    capture(app, &folder.join("album-list.jpg"));
    app.window().dispatch_event(WindowEvent::KeyPressed { text: Key::End.into() });
    wait("last faces", || {
        let last = app.get_album_rows().row_data(35).unwrap();
        last.art.size().width > 0
    })
    .await;
    delay(300).await;
    capture(app, &folder.join("album-end.jpg"));
    act("tier", "N");
    wait("N filter", idle).await;
    assert_eq!(app.get_album_rows().row_data(0).unwrap().tier, "N");
    act("tier", "");
    wait("all tiers", idle).await;
    act("series", "오후의 도서관");
    wait("series filter", idle).await;
    let best = app.get_album_rows().row_data(0).unwrap();
    assert_eq!(app.get_album_rows().row_count(), 1);
    assert_eq!(best.tier, "UR");
    assert_eq!(best.tiers.row_count(), 2);
    assert_eq!(best.first, "2026.10.21");
    ui.set_index(-1);
    delay(80).await;
    capture(app, &folder.join("card-grid.jpg"));
    ui.set_index(0);
    delay(100).await;
    act("variant", "N");
    wait("variant", idle).await;
    assert_eq!(app.get_album_rows().row_data(0).unwrap().tier, "N");
    act("variant", "UR");
    wait("return to UR", idle).await;
    let layered = || {
        let card = app.get_album_rows().row_data(0).unwrap();
        card.plate.size().width == 630 && card.subject.size().width > 0
    };
    wait("full-size layers", layered).await;
    ui.set_face(1);
    delay(500).await;
    capture(app, &folder.join("card-back.jpg"));
    act("art", "");
    wait("sharp art", || !ui.get_art_loading()).await;
    assert_eq!(ui.get_face(), 2);
    assert!(ui.get_original().size().width > 0);
    ui.set_face(0);
    app.set_allow_asset_edit(true);
    delay(520).await;
    capture(app, &folder.join("card-detail.jpg"));
    act("move", "");
    wait("card trash", idle).await;
    assert_eq!(app.get_album_rows().row_data(0).unwrap().tier, "N");
    act("switch", "");
    wait("card trash listing", idle).await;
    assert!(ui.get_trashed() && app.get_album_rows().row_count() == 1);
    delay(130).await;
    capture(app, &folder.join("card-trash.jpg"));
    ui.set_index(0);
    delay(80).await;
    act("move", "");
    wait("restore card", idle).await;
    assert_eq!(app.get_album_rows().row_count(), 0);
    assert!(ui.get_can_undo());
    act("undo", "");
    wait("undo card restore", idle).await;
    assert_eq!(app.get_album_rows().row_count(), 1);
    ui.set_index(0);
    act("move", "");
    wait("restore after undo", idle).await;
    act("switch", "");
    wait("restored listing", idle).await;
    assert!(app.get_album_rows().iter().any(|r| r.tier == "UR"));
    app.invoke_toggle_privacy();
    assert_eq!(app.get_album_rows().row_count(), 0);
    app.invoke_toggle_privacy();
    app.set_library(false);
    app.set_allow_asset_edit(before);
    crate::home_album::attach(app, None);
    delay(80).await;
    println!("Album tiers, series, first draw, art, trash and restore passed");
}

#[cfg(feature = "home-account")]
async fn check_vault(
    app: &Trial,
    folder: &std::path::Path,
    clipboard: &std::cell::RefCell<String>,
) {
    let ui = app.global::<crate::Vault>();
    let b = app.global::<crate::Board>();
    app.invoke_show_board();
    wait("demo notebook", || b.get_ready() && !b.get_busy()).await;
    crate::home::vault::check_access(app);
    let act = |op: &str| ui.invoke_action(op.into());
    let done = || !ui.get_busy();
    act("setup");
    assert_eq!(ui.get_page(), "setup");
    delay(80).await;
    capture(app, &folder.join("notes-setup.jpg"));
    act("new");
    wait("generate disposable key", done).await;
    assert_eq!(ui.get_recovery().len(), 64);
    assert!(ui.get_qr().size().width > 0 && !ui.get_confirmed());
    act("submit");
    assert_eq!(ui.get_page(), "generated");
    assert!(!ui.get_notice().is_empty());
    ui.set_confirmed(true);
    act("submit");
    wait("confirm key storage", done).await;
    assert!(ui.get_recovery().is_empty() && ui.get_qr().size().width == 0);
    act("manage");
    act("reveal");
    wait("require device PIN", done).await;
    assert_eq!(ui.get_page(), "reveal-pin");
    assert!(ui.get_recovery().is_empty());
    delay(60).await;
    capture(app, &folder.join("notes-pin.jpg"));
    ui.set_pin("6735".into());
    act("submit");
    wait("reveal disposable recovery QR", done).await;
    assert!(ui.get_pin().is_empty() && ui.get_qr().size().width > 0);
    act("copy");
    assert!(clipboard.borrow().as_str() == ui.get_recovery().as_str());
    clipboard.borrow_mut().clear();
    app.invoke_navigate_back();
    assert!(
        ui.get_recovery().is_empty() && ui.get_qr().size().width == 0 && ui.get_page() == "manage"
    );
    delay(50).await;
    capture(app, &folder.join("note-backup.jpg"));
    let secrets = app.global::<crate::Secrets>();
    let select = |op: &str, i| secrets.invoke_act(op.into(), i);
    act("secrets");
    wait("secret gate", done).await;
    assert_eq!(secrets.get_screen(), "unlock");
    select("reset", 0);
    assert_eq!(secrets.get_screen(), "reset");
    app.invoke_navigate_back();
    secrets.set_pin("6735".into());
    act("submit");
    wait("unlock separate session", done).await;
    assert_eq!(secrets.get_screen(), "list");
    assert!(secrets.get_pin().is_empty());
    select("open", 0);
    assert!(secrets.get_exposed() < 0 && secrets.get_fields().row_count() == 1);
    delay(70).await;
    capture(app, &folder.join("secret-masked.jpg"));
    select("reveal", 0);
    assert_eq!(secrets.get_exposed(), 0);
    select("copy", 0);
    assert!(clipboard.borrow().as_str() == "example");
    clipboard.borrow_mut().clear();
    delay(10150).await;
    assert_eq!(secrets.get_exposed(), -1);
    select("add", 0);
    assert!(secrets.get_dirty() && secrets.get_fields().row_count() == 2);
    select("save", 0);
    wait("save private fields", done).await;
    select("open", 0);
    assert_eq!(secrets.get_fields().row_count(), 2);
    select("lock", 0);
    assert!(
        ui.get_page().is_empty()
            && secrets.get_fields().row_count() == 0
            && secrets.get_rows().row_count() == 0
            && secrets.get_title().is_empty()
    );
    assert!(b
        .invoke_find_titles()
        .iter()
        .all(|row| row.name != "시험 항목"));
    b.invoke_back();
    assert!(!app.get_board_open() && app.get_home_open());
    println!("Private list, reveal expiry, private copy, save, relock and search isolation passed");
    println!("Recovery setup, storage confirmation, gated QR and clearing on Back passed");
}

#[cfg(feature = "home-account")]
async fn check_connection(app: &Trial, folder: &std::path::Path) {
    let ui = app.global::<crate::Connection>();
    let done = || !ui.get_busy();
    let action = |name: &str| ui.invoke_execute(name.into());
    let left = app.get_sidebar_width().clamp(188., 256.) + 28.;
    click(
        app,
        left + 56.,
        325.,
        slint::platform::PointerEventButton::Left,
    );
    wait("saved connection", || done() && ui.get_loaded()).await;
    assert!(ui.get_has_api() && !ui.get_has_publisher() && ui.get_secret().is_empty());
    ui.invoke_key_input("publisher".into());
    ui.set_secret("fixture-only".into());
    action("publisher");
    wait("publisher stored", done).await;
    assert!(ui.get_has_publisher() && ui.get_secret().is_empty());
    action("test");
    wait("saved target check", done).await;
    assert!(ui.get_notice().contains("2건"));
    delay(65).await;
    capture(app, &folder.join("server-keys.jpg"));
    ui.invoke_close();
    ui.invoke_open(2);
    wait("cloud directions", done).await;
    action("receive");
    wait("receipt enabled", done).await;
    ui.invoke_open(3);
    wait("manual cloud tools", done).await;
    ui.set_confirm("characters".into());
    ui.invoke_accept();
    wait("manual publication progress", || {
        ui.get_job_note().contains("3 / 5")
    })
    .await;
    capture(app, &folder.join("server-publish.jpg"));
    wait("manual publication result", || !ui.get_running()).await;
    assert!(ui.get_job_note().contains("5개"));
    ui.set_confirm("verify".into());
    ui.invoke_accept();
    wait("authority report result", || !ui.get_running()).await;
    assert!(ui.get_job_note().contains("누락 없음"));
    delay(60).await;
    capture(app, &folder.join("server-verify.jpg"));
    ui.invoke_open(2);
    wait("return to sync directions", done).await;
    action("hold");
    wait("hold applied", done).await;
    action("release");
    wait("hold release scheduled", done).await;
    assert!(ui.get_receive() && ui.get_replicate() && ui.get_held() && ui.get_restart());
    delay(65).await;
    capture(app, &folder.join("server-directions.jpg"));
    ui.invoke_close();
    assert!(ui.get_address().is_empty() && ui.get_secret().is_empty());
    delay(50).await;
}
