//! Time what a person waits for on a real library: the grid until every visible
//! tile has its picture, and the reads behind the slower panels. Read-only.
use super::{bench::delay, library, loader, Trial};
use slint::{ComponentHandle, Model};
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn visible(app: &Trial) -> Vec<usize> {
    let (top, height) = (app.get_offset(), app.get_layout_height());
    let first = app.get_day() as usize;
    let end = app.invoke_day_end_at(top + height) as usize;
    let days = app.get_days();
    (first..end.max(first + 1))
        .filter_map(|i| days.row_data(i))
        .flat_map(|day| {
            let y = day.top - top;
            let first = day.first as usize;
            day.tiles
                .iter()
                .enumerate()
                .filter(|(_, t)| y + t.top < height && y + t.top + t.h > 0.)
                .map(|(i, _)| first + i)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn missing(app: &Trial) -> (usize, usize) {
    let previews = app.get_previews();
    let ids = visible(app);
    let empty = ids
        .iter()
        .filter(|&&i| previews.row_data(i).is_none_or(|p| p.size().width == 0))
        .count();
    (empty, ids.len())
}

/// Report how many tiles were blank on the first frame and when none were.
async fn filled(app: &Trial, label: &str, start: Instant) {
    let shown = start.elapsed();
    let (blank, count) = missing(app);
    while missing(app).0 > 0 && start.elapsed() < Duration::from_secs(10) {
        delay(1).await;
    }
    println!(
        "{label}: shown {:.0} ms, {blank}/{count} blank, filled {:.0} ms",
        shown.as_secs_f64() * 1e3,
        start.elapsed().as_secs_f64() * 1e3
    );
}

async fn listed(app: &Trial) {
    while app.get_loading() {
        delay(1).await;
    }
}

fn timed<T>(label: &str, mut run: impl FnMut() -> T) {
    let times: Vec<_> = (0..4)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(run());
            format!("{:.0}", start.elapsed().as_secs_f64() * 1e3)
        })
        .collect();
    println!("read {label}: {} ms", times.join(" "));
}

pub async fn run(app: &Trial, start: Instant, root: &Path) {
    app.window().set_size(slint::LogicalSize::new(1920., 1200.));
    delay(50).await;
    filled(app, "start", start).await;
    for pass in ["first", "return"] {
        for step in [1., 2., 3., 0.] {
            let start = Instant::now();
            app.invoke_scroll_to(step * 2.5 * app.get_layout_height());
            delay(1).await;
            filled(app, &format!("scroll {pass} {step}"), start).await;
            delay(400).await;
        }
    }
    while !app.get_folders_ready() {
        delay(5).await;
    }
    let folders: Vec<_> = app
        .get_folders()
        .iter()
        .filter(|f| !f.series && f.count > 60)
        .take(3)
        .map(|f| f.id)
        .collect();
    for pass in ["first", "return"] {
        for (i, id) in folders.iter().enumerate() {
            let start = Instant::now();
            app.set_folder_id(id.clone());
            app.invoke_browse(Default::default(), false, false, 0);
            listed(app).await;
            filled(app, &format!("folder {pass} {i}"), start).await;
            delay(400).await;
        }
    }
    app.set_folder_id(Default::default());
    app.invoke_browse(Default::default(), false, false, 0);
    listed(app).await;

    let page = library::page(root, &Default::default()).unwrap();
    let ids: Vec<_> = page.items.iter().step_by(40).map(|i| i.id.clone()).collect();
    timed("page", || library::page(root, &Default::default()).is_ok());
    for id in &ids {
        timed("facts", || library::facts(root, id, false, "", "all").is_ok());
        timed("post", || library::siblings(root, id, false).is_ok());
        timed("tags", || library::tags(root, id, false).is_ok());
    }
    timed("folders", || library::folders(root, false).is_ok());
    timed("counts", || library::sidebar_counts(root, false).is_ok());
    timed("artist groups", || library::artist_groups(root).is_ok());
    timed("artist hub", || super::artist_data::load(root, 0, &[]).is_ok());
    if let Some(series) = app.get_folders().iter().filter(|f| f.series).max_by_key(|f| f.count) {
        timed("series", || {
            library::series(root, &series.id, false, Default::default(), |_| {}).is_ok()
        });
        timed("series people", || library::overview_people(root, &series.id, false).is_ok());
    }
    let bytes = Instant::now();
    let data: Vec<_> = page.items.iter().filter_map(|i| i.bytes(false).ok()).collect();
    let read = bytes.elapsed();
    let source = super::layout::Images::catalog(page.items);
    let all: Vec<_> = (0..data.len()).collect();
    let one = Instant::now();
    for &id in &all {
        let _ = loader::decode(None, &source, id, false);
    }
    println!(
        "thumbnails {}: read {:.1} ms each, read and decode {:.1} ms each",
        data.len(),
        read.as_secs_f64() * 1e3 / data.len() as f64,
        one.elapsed().as_secs_f64() * 1e3 / data.len() as f64
    );
    slint::quit_event_loop().unwrap();
}
