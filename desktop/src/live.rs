//! Hidden checks use the same page controls as the interactive library window.
use super::{bench::delay, gallery, Trial};
use slint::{ComponentHandle, Model};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub fn run(app: &Trial, root: PathBuf, check: bool) -> Result<(), slint::PlatformError> {
    let start = Instant::now();
    gallery::library_session(app, root.clone(), !check);
    if check {
        let view = app.clone_strong();
        slint::spawn_local(async move { inspect(&view, start, root).await }).unwrap();
        slint::run_event_loop_until_quit()
    } else {
        let result = app.run();
        #[cfg(all(windows, feature = "home-account"))]
        super::error_log::note("창 정리 끝");
        result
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

async fn inspect(app: &Trial, start: Instant, root: PathBuf) {
    ready(app, || !app.get_loading()).await;
    assert!(app.get_total() > 0);
    assert!(!app.window().is_visible());
    assert!(!app.get_private_mode());
    if std::env::var_os("LAKOMICS_BENCH_LOAD").is_some() {
        return super::load_bench::run(app, start, &root).await;
    }
    if let Some(path) = std::env::var_os("LAKOMICS_CHECK_SHELF_PREVIEW") {
        // Opt in only on a prepared fixture. Never include covers in routine library checks.
        let folder = PathBuf::from(path);
        std::fs::create_dir(&folder).expect("supply a new snapshot directory");
        app.window().set_size(slint::LogicalSize::new(1280., 800.));
        app.invoke_show_works();
        ready(app, || {
            app.get_work_spines()
                && app.get_work_rows().row_count() > 1
                && app
                    .get_work_rows()
                    .iter()
                    .take(12)
                    .all(|r| r.spine.size().width > 0)
        })
        .await;
        delay(700).await;
        let window = app.window();
        super::scenario::capture(app, &folder.join("shelf.jpg"));
        window.dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(app.get_workspace_rail() + 75., 190.),
        });
        delay(100).await;
        super::scenario::capture(app, &folder.join("hover.jpg"));
        let expected = app.get_work_rows().row_data(1).unwrap().id;
        let groups = if app.get_work_sections().row_count() > 1 {
            40.
        } else {
            0.
        };
        let y = 60. + groups + 42. + app.get_work_spine_height() + 35.;
        super::desktop_check::click(
            app,
            app.get_view_width() - 54.,
            y,
            slint::platform::PointerEventButton::Left,
        );
        ready(app, || {
            app.get_work_dialog() && !app.get_work_cover_loading()
        })
        .await;
        assert_eq!(app.get_work_info().id, expected);
        println!(
            "Shelf hover and featured work passed for {} games",
            app.get_work_total()
        );
        slint::quit_event_loop().unwrap();
        return;
    }
    let first_ms = start.elapsed().as_millis();
    let first_count = app.get_total();
    let had_more = app.get_more();
    if had_more {
        app.invoke_choose(0, true, false);
    }
    let days = app.get_days();
    let middle = days.row_count() / 2;
    let mut opened = 0;

    ready(app, || {
        app.get_previews().row_data(0).unwrap().size().width > 0
    })
    .await;
    let thumb_ms = start.elapsed().as_millis();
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
        // The hidden check has no video surface. Exercise originals on images.
        let Some(index) = range
            .into_iter()
            .find(|&id| app.get_video_lengths().row_data(id).unwrap().is_empty())
        else {
            continue;
        };
        let index = index as i32;
        app.invoke_open_at(index);
        ready(app, || app.get_loaded() == index).await;
        app.invoke_refresh_item(index);
        ready(app, || app.get_refreshed()).await;
        assert_eq!(app.get_current(), index);
        assert!(app.get_original().size().width > 0);
        app.invoke_close_viewer();
        assert!((app.get_offset() - offset).abs() < 1.);
        opened += 1;
    }
    let unique = app.get_unique_thumbs();
    assert!(unique >= first_count);
    let mut second = 0;
    if had_more {
        app.invoke_scroll_to(app.get_total_height());
        ready(app, || app.get_total() > first_count).await;
        second = app.get_total() - first_count;
        assert_eq!(app.get_marked_count(), 1);
        assert!(app.get_offset() > 0.);
        let actions = app.global::<super::AssetActions>();
        let ids = (0..app.get_total())
            .map(|i| actions.invoke_asset_id(i).to_string())
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(ids.len(), app.get_total() as usize);
        app.invoke_open_at(first_count - 1);
        app.invoke_go_to_position(first_count);
        assert_eq!(app.get_current(), first_count);
        app.invoke_close_viewer();
        println!("Hidden model readiness, ms: first {first_ms}, first thumbnail from startup {thumb_ms}. Scroll continuation, selection and viewer passed");
    }
    app.set_media_filter(2);
    app.invoke_browse(Default::default(), false, false, 0);
    ready(app, || !app.get_loading()).await;
    let videos = app.get_total();
    assert!(app.get_video_lengths().iter().all(|s| !s.is_empty()));
    app.set_media_filter(0);
    app.set_safe_only(true);
    app.invoke_browse(Default::default(), false, false, 0);
    ready(app, || !app.get_loading()).await;
    assert!(app.get_video_lengths().iter().all(|s| s.is_empty()));
    println!(
        "Video and general rating filters: {videos} and {} items on first page",
        app.get_total()
    );
    app.set_safe_only(false);
    app.invoke_browse(Default::default(), false, false, 0);
    ready(app, || !app.get_loading()).await;
    assert_eq!(app.get_total(), first_count);
    app.set_info_open(true);
    let facts_start = Instant::now();
    app.invoke_choose(0, false, false);
    ready(app, || app.get_facts_owner() == 0).await;
    assert!(!app.get_facts_failed());
    let facts_ms = facts_start.elapsed().as_millis();
    assert!(!app.get_related_failed());
    let tags = app.get_tags();
    println!(
        "Inspector related rows: {} tags and {} same-post images",
        tags.row_count(),
        app.get_siblings().row_count()
    );
    if let Some(tag) = tags.row_data(0) {
        app.invoke_browse_tag(0);
        ready(app, || !app.get_loading()).await;
        assert!(app.get_total() > 0 && app.get_tag_filters().row_data(0).unwrap().key == tag.key);
        app.set_info_open(true);
        app.invoke_choose(0, false, false);
        ready(app, || app.get_facts_owner() == 0).await;
        assert!(app.get_tags().iter().any(|t| t.key == tag.key));
        app.invoke_clear_tag();
        ready(app, || !app.get_loading()).await;
        assert!(app.get_tag_filters().row_count() == 0);
        println!("Exact tag membership and clearing passed.");
    }
    // Exercise a real multi-image post if one is present on this page.
    for i in 0..app.get_total() {
        app.invoke_choose(i, false, false);
        ready(app, || app.get_facts_owner() == i).await;
        assert!(!app.get_related_failed() && !app.get_facts_failed());
        let rows = app.get_siblings();
        if let Some(target) = rows.iter().position(|row| !row.active) {
            let page_total = app.get_total();
            ready(app, || rows.iter().all(|row| row.cover.size().width > 0)).await;
            let sibling = rows.row_data(target).unwrap();
            app.set_info_open(true);
            app.invoke_post_image(target as i32);
            ready(app, || {
                app.get_post_mode()
                    && (app.get_loaded() == target as i32
                        || app
                            .get_video_lengths()
                            .row_data(target)
                            .is_some_and(|v| !v.is_empty()))
                    && app.get_facts_owner() == target as i32
            })
            .await;
            assert_eq!(app.get_titles().row_data(target).unwrap(), sibling.title);
            assert!(app.get_siblings().row_data(target).unwrap().active);
            app.invoke_close_viewer();
            assert!(
                !app.get_post_mode() && app.get_total() == page_total && app.get_selected() == i
            );
            println!(
                "Same-post thumbnails, original and return passed for {} items.",
                rows.row_count()
            );
            break;
        }
    }
    app.set_info_open(false);
    ready(app, || app.get_facts_owner() < 0).await;
    assert!(app.get_facts().source.is_empty());
    app.invoke_open_find();
    // Local suggestions hide global counts. Compare the global tag and its page.
    app.set_find_range(2);
    app.invoke_find(Default::default(), 6);
    ready(app, || !app.get_find_loading()).await;
    assert!(!app.get_find_failed());
    if let Some(row) = app.get_find_rows().row_data(0) {
        assert_eq!(row.kind, 6);
        app.invoke_accept_find(0, false);
        ready(app, || !app.get_loading()).await;
        assert_eq!(
            app.get_total(),
            row.count.min(super::library::PAGE_SIZE as i32)
        );
        println!("Tag search count matches the first filtered page.");
        app.invoke_clear_tag();
        ready(app, || !app.get_loading()).await;
        app.invoke_open_find();
    }
    app.invoke_find(Default::default(), 3);
    ready(app, || !app.get_find_loading()).await;
    assert!(!app.get_find_failed());
    if let Some(row) = app.get_find_rows().row_data(0) {
        app.invoke_accept_find(0, false);
        ready(app, || !app.get_loading() && !app.get_places_loading()).await;
        assert_eq!(app.get_area(), 1);
        assert_eq!(
            app.get_total(),
            row.count.min(super::library::PAGE_SIZE as i32)
        );
        app.invoke_navigate(0);
        ready(app, || !app.get_loading()).await;
    } else {
        app.invoke_navigate_back();
    }
    println!("Inspector loaded in {facts_ms} ms and cleared, palette lookup passed.");
    let name = app.get_titles().row_data(0).unwrap();
    app.invoke_browse(name.clone(), false, false, 0);
    ready(app, || !app.get_loading()).await;
    assert!(app.get_titles().iter().any(|s| s == name));
    app.invoke_browse(Default::default(), true, false, 0);
    ready(app, || !app.get_loading()).await;
    assert!(app.get_likes().iter().all(|liked| liked));
    let liked = app.get_total();
    app.invoke_browse(Default::default(), false, true, 0);
    ready(app, || !app.get_loading()).await;
    assert!(app.get_oldest() && app.get_total() > 0);
    assert!(app.get_days().iter().map(|day| day.label).is_sorted());
    println!("Page 2 {second}, matching title, {liked} favorites and oldest order passed");
    ready(app, || app.get_folders_ready() || app.get_folders_error()).await;
    assert!(!app.get_folders_error());
    ready(app, || app.get_sidebar_counts().row_count() == 4).await;
    let totals = app.get_sidebar_counts();
    assert!(totals.row_data(0).unwrap() >= first_count);
    let folders = app.get_folders();
    if let Some(folder) = folders.row_data(0) {
        let expected = folder.count.min(super::library::PAGE_SIZE as i32);
        app.set_folder_id(folder.id);
        app.set_direct_only(false);
        app.invoke_browse(Default::default(), false, false, 0);
        ready(app, || !app.get_loading()).await;
        assert_eq!(app.get_total(), expected);
        assert_eq!(app.get_details().row_count(), expected as usize);
        println!(
            "{} eligible folders, first subtree count matches the page.",
            folders.row_count()
        );
    }
    if let Some(folder) = folders.iter().find(|f| f.series && f.count > 0) {
        let started = Instant::now();
        app.invoke_visit(2, folder.id.clone(), folder.name);
        ready(app, || !app.get_loading() && !app.get_series_loading()).await;
        let series = app.global::<super::SeriesHub>();
        assert_eq!(app.get_series_id(), folder.id);
        assert_eq!(series.get_total(), folder.count);
        assert_eq!(app.get_matching_count(), series.get_total());
        println!("Series and counts ready in {:?}", started.elapsed());
        for (filter, count) in [
            ("confirmed", series.get_confirmed()),
            ("estimated", series.get_estimated()),
            ("unclassified", series.get_unclassified()),
        ] {
            let opened = Instant::now();
            series.invoke_select(filter.into(), "".into());
            ready(app, || !app.get_loading()).await;
            assert_eq!(series.get_filter(), filter);
            assert_eq!(app.get_matching_count(), count);
            println!(
                "Series tab {filter}: {count} items in {:?}",
                opened.elapsed()
            );
        }
        if let Some(group) = series.get_cards().iter()
            .filter(|c| c.kind == "group" && c.count > 0)
            .max_by_key(|c| c.count)
        {
            #[cfg(feature = "home-account")]
            {
                let sidebar = app.global::<super::IndexTree>();
                ready(app, || sidebar.get_groups().iter()
                    .any(|g| g.group_key == group.id && g.count >= 0)).await;
                for card in series.get_cards().iter().filter(|c| c.kind == "group") {
                    let row = sidebar.get_groups().iter().find(|g| g.group_key == card.id).unwrap();
                    assert_eq!(row.count, card.count, "sidebar and gallery disagree");
                }
            }
            let opened = Instant::now();
            series.invoke_select(group.kind, group.id.clone());
            ready(app, || !app.get_loading()).await;
            assert_eq!(series.get_current().id, group.id);
            assert_eq!(app.get_matching_count(), group.count);
            println!("Group of {} opened in {:?}", group.count, opened.elapsed());
        }
        if let Some(target) = series.get_members().iter().find(|m| m.count > 0) {
            series.invoke_select(target.kind, target.id);
            ready(app, || !app.get_loading()).await;
            assert_eq!(app.get_matching_count(), target.count);
        }
        println!(
            "Series shelf and character membership checked, {} characters.",
            series.get_members().row_count()
        );
    }
    for area in [1, 2] {
        let opened_index = Instant::now();
        app.invoke_navigate(area);
        ready(app, || !app.get_places_loading()).await;
        assert!(!app.get_places_error());
        let index_ms = opened_index.elapsed().as_millis();
        let count = app.get_places_count();
        #[cfg(feature = "home-account")]
        if area == 1 && !app.get_safe_only() {
            let hub = app.global::<crate::ArtistHub>();
            assert!(hub.get_details(), "Missing artist data");
            if let Some(row) = hub.get_today().row_data(0) {
                assert!(!crate::artist_data::profile(&root, row.id.as_str())
                    .unwrap()
                    .0
                    .is_empty());
            }
        }
        assert_eq!(totals.row_data(area as usize), Some(count));
        if let Some(group) = app.get_places().row_data(0) {
            if group.count > 0 {
                ready(app, || {
                    app.get_places().row_data(0).unwrap().covers.row_count() > 0
                })
                .await;
            }
            app.invoke_pick_group(0);
            ready(app, || !app.get_loading()).await;
            assert_eq!(
                app.get_total(),
                group.count.min(super::library::PAGE_SIZE as i32)
            );
            app.invoke_navigate_back();
            assert!(app.get_overview_open());
        }
        println!("Index {area}: {count} eligible groups, list ready in {index_ms} ms");
    }
    app.invoke_navigate(3);
    ready(app, || !app.get_loading()).await;
    assert_eq!(app.get_area(), 3);
    assert_eq!(totals.row_data(3), Some(app.get_matching_count()));
    println!("Unfiled first page: {} assets", app.get_total());
    app.invoke_show_works();
    ready(app, || !app.get_works_loading()).await;
    assert!(!app.get_works_failed() && app.get_work_rows().row_count() > 0);
    let work_total = app.get_work_rows().row_count();
    app.invoke_work_range(0, 12);
    ready(app, || {
        app.get_work_rows()
            .iter()
            .take(12)
            .any(|r| r.cover.size().width > 0)
    })
    .await;
    let index = app
        .get_work_rows()
        .iter()
        .position(|r| r.cover.size().width > 0)
        .unwrap();
    app.invoke_show_work(index as i32, Default::default());
    ready(app, || !app.get_work_cover_loading()).await;
    assert!(
        !app.get_work_failed()
            && app.get_work_info().title == app.get_work_rows().row_data(index).unwrap().title
    );
    println!("Read-only collection tiles: {work_total}, thumbnail and work detail ready");
    app.invoke_navigate_back();
    if let Ok(ids) = std::env::var("LAKOMICS_CHECK_WORK_COVERS") {
        // Exercise the same read and decode as the new-volume shelf, including
        // covers outside the initially visible collection tiles.
        for (index, id) in ids.split(',').enumerate() {
            let cover = super::works::decode(Some(&root), id.trim(), 180)
                .expect("Requested work cover unavailable");
            println!(
                "Work cover {}: {}x{}",
                index + 1,
                cover.width(),
                cover.height()
            );
        }
    }
    if std::env::var_os("LAKOMICS_CHECK_GAME_COVERS").is_some() {
        // Walk the real shelf in bounded windows. A single successful cover
        // cannot catch artwork replaced under a different file name.
        assert_eq!(app.get_work_category(), 2);
        // Projections are requested only in the model view.
        super::desktop_check::click(
            app,
            app.get_work_modes_x() + app.get_work_mode_step() * 2.5,
            26.,
            slint::platform::PointerEventButton::Left,
        );
        ready(app, || app.get_work_physical() && !app.get_work_spines()).await;
        for start in (0..work_total).step_by(12) {
            let end = (start + 12).min(work_total);
            app.invoke_work_range(start as i32, end as i32);
            ready(app, || {
                let rows = app.get_work_rows();
                (start..end).all(|i| {
                    rows.row_data(i).is_some_and(|tile| {
                        tile.cover.size().width > 0
                            && tile.projected.size().width > 0
                            && tile.spine.size().width > 0
                    })
                })
            })
            .await;
        }
        println!("Game covers, spines and shelf cases ready: {work_total}/{work_total}");
        let (mut first, mut late, mut done) = (0, Vec::new(), Vec::new());
        for i in 0..work_total.min(40) as i32 {
            app.invoke_work_range(i, i + 1);
            ready(app, || {
                app.get_work_rows()
                    .row_data(i as usize)
                    .is_some_and(|r| r.cover.size().width > 0)
            })
            .await;
            let shown = || {
                let info = app.get_work_info();
                info.hero.size().width > 0 || info.backdrop.size().width > 0
            };
            let start = Instant::now();
            app.invoke_show_work(i, Default::default());
            if shown() {
                first += 1;
            } else {
                ready(app, shown).await;
                late.push(start.elapsed().as_millis());
            }
            ready(app, || !app.get_work_cover_loading()).await;
            done.push(start.elapsed().as_millis());
            app.invoke_navigate_back();
        }
        late.sort_unstable();
        done.sort_unstable();
        println!(
            "Backdrops: {first} with the page, {} later {late:?} ms. Full case median {} ms",
            late.len(),
            done[done.len() / 2]
        );
        app.invoke_choose_works(4);
        let av_total = app.get_work_rows().row_count();
        if av_total > 0 {
            app.invoke_work_range(0, 1);
            ready(app, || {
                app.get_work_rows()
                    .row_data(0)
                    .is_some_and(|r| r.kind == "AV" && r.projected.size().width > 0)
            })
            .await;
            app.invoke_show_work(0, Default::default());
            ready(app, || {
                !app.get_work_cover_loading()
                    && app.get_work_info().kind == "AV"
                    && app.get_work_info().projected.size().width > 0
            })
            .await;
            app.invoke_turn_work(18., 1., false);
            ready(app, || app.get_work_turned().size().width > 0).await;
            app.invoke_navigate_back();
            println!("AV shelf and open case ready ({av_total} entries)");
        }
        app.invoke_choose_works(1);
        assert!(app.get_work_rows().iter().all(|row| row.kind != "AV"));
    }
    app.invoke_navigate_back();
    assert!(
        !app.get_work_dialog() && !app.get_works_open() && app.get_work_rows().row_count() == 0
    );
    #[cfg(feature = "home-account")]
    if std::env::var_os("LAKOMICS_CHECK_MANGA").is_some() {
        let bench = std::env::var_os("LAKOMICS_BENCH_MANGA").is_some();
        let initial = Instant::now();
        app.invoke_show_comics();
        let panel = app.global::<super::Comics>();
        for (source, name) in [(0, "catalog"), (3, "bookmarks"), (2, "local")] {
            let entered = if source == 0 { initial } else { Instant::now() };
            if source != 0 {
                panel.invoke_choose(source);
            }
            ready(app, || !panel.get_loading()).await;
            assert!(!panel.get_failed(), "read-only manga {name} failed");
            let rows = panel.get_rows();
            if rows.row_count() > 0 {
                ready(app, || {
                    rows.row_data(0)
                        .is_some_and(|r| r.missing || r.cover.size().width > 0)
                })
                .await;
                if bench {
                    for visit in 0..2 {
                        let started = if visit == 0 {
                            entered
                        } else {
                            let start = Instant::now();
                            panel.invoke_load(panel.get_list_page());
                            ready(app, || !panel.get_loading()).await;
                            start
                        };
                        let visible = panel.get_rows();
                        let count = visible.row_count().min(12);
                        assert!(count > 0 && !panel.get_failed());
                        ready(app, || {
                            visible
                                .iter()
                                .take(count)
                                .all(|r| r.missing || r.cover.size().width > 0)
                        })
                        .await;
                        let found = visible
                            .iter()
                            .take(count)
                            .filter(|r| r.cover.size().width > 0)
                            .count();
                        println!(
                            "Manga tiles {name} {visit} {found}/{count} {}us",
                            started.elapsed().as_micros()
                        );
                    }
                }
                if source == 2 && bench {
                    // Measure the same local title with a brief dwell on details and each page.
                    let row = rows
                        .iter()
                        .position(|r| r.pages >= 9)
                        .expect("nine local pages") as i32;
                    for spread in [false, true] {
                        panel.set_spread(spread);
                        for dwell in [250, 250, 60, 60, 60] {
                            println!("Manga dwell {dwell}");
                            panel.invoke_inspect(row);
                            delay(250).await;
                            let turns: &[i32] = if spread {
                                &[0, 1, 3, 5, 7]
                            } else {
                                &[0, 1, 2, 3, 4]
                            };
                            for &page in turns {
                                panel.invoke_read(page);
                                ready(app, || !panel.get_reading()).await;
                                assert!(!panel.get_page_failed() && !panel.get_second_failed());
                                delay(dwell).await;
                            }
                            panel.invoke_read(-1);
                            panel.invoke_inspect(-1);
                        }
                    }
                    panel.set_spread(false);
                }
                panel.invoke_inspect(0);
                if source == 2 {
                    panel.invoke_read(0);
                    ready(app, || {
                        panel.get_page_failed() || panel.get_image().size().width > 0
                    })
                    .await;
                    println!("Local first page available: {}", !panel.get_page_failed());
                    panel.invoke_read(-1);
                }
                panel.invoke_inspect(-1);
            }
            println!(
                "Manga {name}: {} entries, {} index rows, first cover ready: {}",
                rows.row_count(),
                panel.get_links().row_count(),
                rows.row_data(0).is_some_and(|r| r.cover.size().width > 0)
            );
        }
        app.invoke_navigate_back();
        assert!(!app.get_comics_open());
    }
    app.invoke_show_home(Default::default());
    ready(app, || !app.get_home_loading()).await;
    assert!(!app.get_home_failed() && !app.get_releases_failed());
    app.invoke_browse_releases(-1, 0, Default::default());
    let releases = app.get_release_rows();
    if let Some(entry) = releases.row_data(0) {
        app.invoke_home_action(super::HomeAction::Choose, entry.date.clone(), 0);
        let day = app.get_month_view();
        assert!(day
            .releases
            .iter()
            .any(|r| r.title == entry.title && r.detail == entry.detail));
        assert!(day
            .days
            .iter()
            .any(|d| d.date == entry.date && d.release_count as usize == day.releases.row_count()));
    }
    println!("Read-only Home release entries: {}", releases.row_count());
    if root.join("catalogs/kdata.db").is_file() {
        let picks = super::library::manga_picks::draw_many(&root, 0, &[], &[], 3)
            .expect("Offline pick query failed");
        let distinct: std::collections::HashSet<_> = picks.iter().map(|p| &p.key).collect();
        assert_eq!(distinct.len(), picks.len());
        println!("Distinct local catalog picks: {}", picks.len());
    }
    #[cfg(feature = "home-account")]
    if let Some((db, _guards)) = super::library::account_connection(&root) {
        println!(
            "Album server configured: {}",
            app_lib::library::home::album_origin(&db).is_some()
        );
    }
    let folders = super::library::picks::video_folders(&root).expect("Video folders failed");
    let defaults: Vec<_> = folders
        .iter()
        .filter(|f| f.2)
        .map(|f| f.0.clone())
        .collect();
    println!("Video source folders: {}", folders.len());
    for shorts in [false, true] {
        let video = super::library::picks::video_from(&root, shorts, 60, &[], &defaults)
            .expect("Local video query failed");
        if let Some((_, path, _file)) = video {
            assert!(super::drop_preview::video_path(&path).is_some());
            println!(
                "Local {} pick resolved without playback",
                if shorts { "short" } else { "video" }
            );
        }
    }
    app.invoke_browse_releases(-2, 0, Default::default());
    if let Some(saved) = app.get_month_view().recent.row_data(0) {
        app.invoke_home_action(super::HomeAction::Latest, Default::default(), 0);
        ready(app, || !app.get_day_loading()).await;
        assert!(!app.get_day_failed() && app.get_home_previews().row_count() > 0);
        let title = app.get_home_previews().row_data(0).unwrap().title;
        app.invoke_home_action(super::HomeAction::Open, saved.date.clone(), 0);
        ready(app, || {
            !app.get_loading() && app.get_current() >= 0 && app.get_loaded() == app.get_current()
        })
        .await;
        assert_eq!(
            app.get_total(),
            saved.count.min(super::library::PAGE_SIZE as i32)
        );
        assert_eq!(
            app.get_titles()
                .row_data(app.get_current() as usize)
                .unwrap(),
            title
        );
        app.invoke_close_viewer();
        app.invoke_navigate_back();
        // Check before yielding. Waiting for the refresh would miss the blank frame.
        assert!(app.get_home_open() && !app.get_home_loading() && !app.get_day_loading());
        assert_eq!(app.get_month_view().date, saved.date);
        assert_eq!(app.get_month_view().count, saved.count);
        assert_eq!(app.get_home_previews().row_data(0).unwrap().title, title);
        println!("Home totals, stable preview, day page and return passed.");
    }
    app.invoke_toggle_privacy();
    assert!((0..app.get_total()).all(|i| !app.invoke_cached_original(i)));
    assert!(app.get_previews().iter().all(|i| i.size().width == 0));
    assert!(app.get_home_previews().row_count() == 0 && app.get_month_view().days.row_count() == 0);
    assert!(!app.window().is_visible());
    println!("Read-only library check passed. {} items, {} days, {} unique thumbnails decoded, {} originals opened and refreshed, privacy restored.", first_count,days.row_count(),unique,opened);
    slint::quit_event_loop().unwrap();
}
