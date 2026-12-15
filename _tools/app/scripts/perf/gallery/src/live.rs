//! Opt-in, read-only catalog session. No bridge, exports or screenshot mode.
use super::{bench::delay, layout, library, loader, Trial};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

pub fn run(app: &Trial, root: PathBuf, check: bool) -> Result<(), slint::PlatformError> {
    app.set_library(true);
    app.set_private_mode(true);
    let items = match library::read(&root) {
        Ok(rows) if !rows.is_empty() => Arc::new(rows),
        result => {
            let reason = result
                .err()
                .unwrap_or_else(|| "No eligible images".to_owned());
            if check {
                panic!("{reason}");
            }
            eprintln!("{reason}");
            app.set_catalog_error(true);
            return app.run();
        }
    };
    let windows = layout::attach(app, Some(&items));
    let titles: Vec<SharedString> = items
        .iter()
        .map(|item| item.title.as_str().into())
        .collect();
    app.set_titles(ModelRc::from(Rc::new(VecModel::from(titles))));
    loader::attach(app, None, Some(items.clone()), windows);
    let weak = app.as_weak();
    app.on_refresh_item(move |index| {
        let view = weak.unwrap();
        if view.get_current() != index || view.get_hidden_item() || view.get_refreshing() {
            return;
        }
        let Some(item) = items.get(index as usize) else {
            return;
        };
        view.set_refreshing(true);
        view.set_refreshed(false);
        let id = item.id.clone();
        let root = root.clone();
        let handle = view.as_weak();
        std::thread::spawn(move || {
            let fresh = library::refresh(&root, &id);
            let _ = handle.upgrade_in_event_loop(move |app| {
                app.set_refreshing(false);
                match fresh {
                    Ok(Some(row)) => {
                        app.get_titles()
                            .set_row_data(index as usize, row.title.into());
                        if app.get_current() == index && !app.get_private_mode() {
                            app.set_refreshed(true);
                            let weak = app.as_weak();
                            Timer::single_shot(Duration::from_secs(1), move || {
                                if let Some(view) = weak.upgrade() {
                                    view.set_refreshed(false);
                                }
                            });
                        }
                    }
                    _ => {
                        // A stale snapshot must not reveal a newly ineligible item.
                        if !app.get_private_mode() {
                            app.invoke_toggle_privacy();
                        }
                        app.set_catalog_error(true);
                    }
                }
            });
        });
    });
    if check {
        check_hidden(app);
        slint::run_event_loop_until_quit()
    } else {
        app.run()
    }
}

async fn ready(app: &Trial, test: impl Fn() -> bool) {
    let start = Instant::now();
    while !test() {
        assert!(
            !app.window().is_visible()
                && !app.get_failed()
                && !app.get_catalog_error()
                && start.elapsed() < Duration::from_secs(15),
            "Library check did not complete"
        );
        delay(16).await;
    }
}

fn check_hidden(app: &Trial) {
    let view = app.clone_strong();
    slint::spawn_local(async move { inspect(&view).await }).unwrap();
}

async fn inspect(app: &Trial) {
    assert!(!app.window().is_visible());
    assert!(app.get_private_mode() && app.get_previews().iter().all(|i| i.size().width == 0));
    let days = app.get_days();
    let middle = days.row_count() / 2;
    let mut opened = 0;
    app.invoke_toggle_privacy();
    for ix in 0..days.row_count() {
        let day = days.row_data(ix).unwrap();
        app.invoke_scroll_to(day.top);
        let offset = app.get_offset();
        let index = day.first;
        let range = index as usize..index as usize + day.tiles.row_count();
        ready(app, || {
            let previews = app.get_previews();
            range
                .clone()
                .all(|id| previews.row_data(id).unwrap().size().width > 0)
        })
        .await;
        if ![0, middle, days.row_count() - 1].contains(&ix) {
            continue;
        }
        app.invoke_open_at(index);
        ready(app, || app.get_loaded() == index).await;
        app.invoke_refresh_item(index);
        ready(app, || app.get_refreshed()).await;
        assert_eq!(app.get_current(), index);
        assert!(app.get_original().size().width > 0);
        app.invoke_close_viewer();
        assert_eq!(app.get_offset(), offset);
        opened += 1;
    }
    assert_eq!(app.get_unique_thumbs(), app.get_total());
    app.invoke_toggle_privacy();
    assert!(app
        .get_previews()
        .iter()
        .chain(app.get_full_images().iter())
        .all(|i| i.size().width == 0));
    assert!(!app.window().is_visible());
    println!("Read-only library check passed. {} items, {} days, {} unique thumbnails decoded, {} originals opened and refreshed, privacy restored.", app.get_total(),days.row_count(),app.get_unique_thumbs(),opened);
    slint::quit_event_loop().unwrap();
}
