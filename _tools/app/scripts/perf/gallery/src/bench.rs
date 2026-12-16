//! Drive the disk fixture with the same scroll, hold and reset phases as journey.js.
use super::{scenario::press, Trial};
use futures_channel::oneshot;
use slint::{
    platform::{Key, PointerEventButton, WindowEvent},
    ComponentHandle, LogicalPosition, Model, RenderingState, Timer,
};
use std::{
    cell::Cell,
    fs::File,
    io::Write,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(super) async fn delay(ms: u64) {
    let (tx, rx) = oneshot::channel();
    Timer::single_shot(Duration::from_millis(ms), move || {
        let _ = tx.send(());
    });
    rx.await.unwrap();
}

async fn ready(app: &Trial, predicate: impl Fn() -> bool) {
    let start = Instant::now();
    while !predicate() {
        assert!(
            !app.get_failed() && start.elapsed() < Duration::from_secs(7),
            "Image did not load"
        );
        delay(8).await;
    }
}

fn anchor() -> LogicalPosition {
    LogicalPosition::new(830., 210.)
}

async fn zoom(app: &Trial, index: i32) {
    assert_eq!(app.get_current(), index);
    press_control_wheel(app);
    assert!((app.get_zoom() - 0.48_f32.exp()).abs() < 0.001);
    ready(app, || app.get_loaded() == index).await;
    let size = app.get_original().size();
    let expected = if index == 320 {
        (2800, 2100)
    } else {
        (2160, 2880)
    };
    assert_eq!((size.width, size.height), expected);
}

fn press_control_wheel(app: &Trial) {
    let dispatch = |e| app.window().dispatch_event(e);
    dispatch(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    dispatch(WindowEvent::PointerScrolled {
        position: anchor(),
        delta_x: 0.,
        delta_y: 240.,
    });
    dispatch(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
}

pub fn run(app: &Trial, folder: PathBuf) {
    let probe = std::env::var("LAKOMICS_GALLERY_PROBE").as_deref() == Ok("1");
    let deadline = app.as_weak();
    Timer::single_shot(Duration::from_secs(150), move || {
        if let Some(window) = deadline.upgrade() {
            let _ = window.hide();
        }
    });
    let mut phases = File::create_new(folder.join("phase.log")).unwrap();
    let mut result = File::create_new(folder.join("journey.csv")).unwrap();
    writeln!(
        result,
        "pass,scrollMs,uniqueThumbs,thumbDecodes,firstOpenMs,nextOpenMs,returnOffset"
    )
    .unwrap();
    let mut phase = move |name: &str| {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        writeln!(phases, "{now} {name}").unwrap();
    };
    let pending = Rc::new(Cell::new(None::<oneshot::Sender<()>>));
    let signal = pending.clone();
    app.window()
        .set_rendering_notifier(move |state, _| {
            if matches!(state, RenderingState::AfterRendering) {
                if let Some(tx) = signal.take() {
                    let _ = tx.send(());
                }
            }
        })
        .unwrap();
    let view = app.clone_strong();
    slint::spawn_local(async move {
        let app = &view;
        let dispatch = |e| app.window().dispatch_event(e);
        let thumb = |i| {
            app.get_previews()
                .row_data(i)
                .is_some_and(|image| image.size().width > 0)
        };
        ready(app, || thumb(0)).await;
        phase("idle");
        delay(2500).await;
        for pass in 1..=3 {
            phase(&format!("scroll-{pass}"));
            let start = Instant::now();
            let mut step = 0;
            for (count, delta) in [(500, -72.), (340, 72.)] {
                for _ in 0..count {
                    if probe {
                        step += 1;
                        app.set_probe_step(step);
                    }
                    let (tx, rx) = oneshot::channel();
                    pending.set(Some(tx));
                    dispatch(WindowEvent::PointerScrolled {
                        position: anchor(),
                        delta_y: delta,
                        delta_x: 0.,
                    });
                    app.window().request_redraw();
                    rx.await.unwrap();
                }
                if delta < 0. {
                    assert_eq!(app.get_offset(), 36000.);
                    ready(app, || thumb(1007)).await;
                }
            }
            let elapsed = start.elapsed().as_millis();
            delay(400).await;
            app.set_probe_step(0);
            assert_eq!(app.get_offset(), 11520.);
            assert!(thumb(320) && thumb(321));
            assert_eq!(app.get_unique_thumbs(), 1008);
            assert!(!app.get_failed());
            phase(&format!("viewer-{pass}"));
            let position = anchor();
            let button = PointerEventButton::Left;
            dispatch(WindowEvent::PointerMoved { position });
            dispatch(WindowEvent::PointerPressed { position, button });
            dispatch(WindowEvent::PointerReleased { position, button });
            assert_eq!(app.get_selected(), 320);
            let open = Instant::now();
            press(app, Key::Return);
            zoom(app, 320).await;
            let first = open.elapsed().as_millis();
            delay(1200).await;
            let open = Instant::now();
            press(app, Key::RightArrow);
            zoom(app, 321).await;
            let second = open.elapsed().as_millis();
            delay(1200).await;
            // First open requests four originals, then one more on Right.
            assert_eq!(app.get_full_decodes(), pass * 5);
            press(app, Key::Escape);
            phase(&format!("return-{pass}"));
            delay(2500).await;
            assert_eq!(app.get_current(), -1);
            assert_eq!(app.get_original().size().width, 0);
            assert!((0..app.get_total()).all(|i| !app.invoke_cached_original(i)));
            assert_eq!(app.get_offset(), 11520.);
            writeln!(
                result,
                "{pass},{elapsed},{},{},{first},{second},{}",
                app.get_unique_thumbs(),
                app.get_thumb_decodes(),
                app.get_offset()
            )
            .unwrap();
            phase(&format!("reset-{pass}"));
            app.invoke_scroll_to(0.);
            delay(650).await;
            assert!(thumb(0));
        }
        phase("idle-end");
        delay(6000).await;
        phase("done");
        app.hide().unwrap();
    })
    .unwrap();
}

thread_local! {
    pub(super) static ARRANGED: Cell<usize> = const { Cell::new(0) };
    pub(super) static APPEND_TIME: Cell<Duration> = const {Cell::new(Duration::ZERO)};
}

// Reuse generated pictures across dates to exercise the native query, layout
// and cache paths without opening a real catalog or exporting its contents.
pub fn continuous(app: &Trial, folder: PathBuf) {
    use super::{gallery, library::PAGE_SIZE, media};
    use std::fs;
    fs::create_dir(&folder).unwrap();
    let folder = folder.canonicalize().unwrap();
    let root = folder.join("catalog");
    fs::create_dir(&root).unwrap();
    let mut db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE assets(id TEXT PRIMARY KEY,title,original_name,content_hash,relative_path,
        thumbnail_relative_path,media_kind,width,height,status,collected_at,import_source,byte_size,
        creator_name,creator_handle,source_published_at,source_url);
        CREATE INDEX sequence ON assets(collected_at,id);
        CREATE TABLE asset_likes(asset_id);
        CREATE TABLE video_assets(asset_id,duration_ms,preparation_state);
        CREATE TABLE classification_entries(id,parent_id);
        CREATE TABLE asset_classifications(asset_id,classification_id);",
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let mut pictures = Vec::new();
    for (i, (_, bytes)) in media::PAIRS.iter().enumerate() {
        let key = format!("{i:064x}");
        let thumb = format!("thumbnails/00/{key}.webp");
        let path = root.join(&thumb);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
        let (w, h) =
            image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Jpeg)
                .into_dimensions()
                .unwrap();
        pictures.push((key, thumb, w, h));
    }
    for i in 0..PAGE_SIZE * 40 {
        let (key, thumb, w, h) = &pictures[i % pictures.len()];
        tx.execute("INSERT INTO assets VALUES(?1,?1,?1,?2,'assets/00/'||?2||'.jpg',?3,'image',?4,?5,'normal',
          datetime('2026-12-15',?6),'direct',1,NULL,NULL,NULL,NULL)",
          rusqlite::params![format!("asset{i:05}"),key,thumb,w,h,format!("-{} days",i/19)]).unwrap();
    }
    tx.commit().unwrap();
    drop(db);
    let mut out = File::create_new(folder.join("scroll.csv")).unwrap();
    writeln!(out, "pass,before,appendUs,waitMs,shift,arranged").unwrap();
    let mut frames = File::create_new(folder.join("wheel.csv")).unwrap();
    writeln!(frames, "pass,timeUs,offset").unwrap();
    let recording = Rc::new(Cell::new(None::<(usize, Instant)>));
    let watch = recording.clone();
    let weak = app.as_weak();
    app.window()
        .set_rendering_notifier(move |state, _| {
            if matches!(state, RenderingState::AfterRendering) {
                if let Some((pass, start)) = watch.get() {
                    writeln!(
                        frames,
                        "{pass},{},{}",
                        start.elapsed().as_micros(),
                        weak.unwrap().get_offset()
                    )
                    .unwrap();
                }
            }
        })
        .unwrap();
    gallery::library(app, root);
    let view = app.clone_strong();
    slint::spawn_local(async move {
        let app = &view;
        for pass in 1..=3 {
            if pass > 1 {
                app.invoke_browse(Default::default(), false, false, 0);
            }
            ready(app, || {
                !app.get_loading() && app.get_total() == PAGE_SIZE as i32
            })
            .await;
            delay(180).await;
            recording.set(Some((pass, Instant::now())));
            for _ in 0..10 {
                app.window().dispatch_event(WindowEvent::PointerScrolled {
                    position: anchor(),
                    delta_y: -60.,
                    delta_x: 0.,
                });
                delay(65).await;
            }
            delay(180).await;
            recording.set(None);
            assert_eq!(app.get_offset(), 600.);
            while app.get_more() {
                let before = app.get_total();
                app.invoke_scroll_to(app.get_total_height() - app.get_grid_height() - 180.);
                let y = app.get_offset();
                let now = Instant::now();
                ready(app, || app.get_total() > before).await;
                let shift = (app.get_offset() - y).abs();
                writeln!(
                    out,
                    "{pass},{before},{},{},{shift},{}",
                    APPEND_TIME.get().as_micros(),
                    now.elapsed().as_millis(),
                    ARRANGED.get()
                )
                .unwrap();
                assert_eq!(app.get_total(), before + PAGE_SIZE as i32);
                assert_eq!(shift, 0.);
            }
            assert_eq!(app.get_total(), (40 * PAGE_SIZE) as i32);
            // Appending a split date must produce the same groups as a resize.
            let groups = || {
                app.get_days()
                    .iter()
                    .map(|d| (d.first, d.top, d.date_count, d.tiles.row_count()))
                    .collect::<Vec<_>>()
            };
            let incremental = groups();
            // Identical geometry now keeps the existing tiles. Change the
            // width and restore it to exercise a real full layout.
            app.invoke_reflow(app.get_grid_width() - 1., app.get_grid_height());
            app.invoke_reflow(app.get_grid_width(), app.get_grid_height());
            assert_eq!(incremental, groups());
        }
        app.hide().unwrap();
    })
    .unwrap();
}
