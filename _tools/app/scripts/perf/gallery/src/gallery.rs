use super::{
    captions::{self, Captions},
    details, find, inspect,
    layout::{self, Images},
    library::{self, Query},
    loader, places, Folder, Trial,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{
    hash::{BuildHasher, RandomState},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

fn model<T: 'static + Clone>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn current_query(
    app: &Trial,
    text: &str,
    favorite: bool,
    oldest: bool,
    page: usize,
    shuffle_seed: u64,
) -> Query {
    let sort_mode = match (oldest, app.get_sort_mode()) {
        (true, _) => 1,
        (false, 1) => 0,
        (false, mode) => mode,
    };
    Query {
        area: app.get_area(),
        group_id: app.get_group_id().to_string(),
        search: text.trim().into(),
        favorite,
        folder_id: app.get_folder_id().to_string(),
        direct_only: app.get_direct_only(),
        media_filter: app.get_media_filter(),
        aspect: app.get_aspect(),
        sort_mode,
        page,
        shuffle_seed,
    }
}

fn display(app: &Trial, source: Images, query: Query, more: bool, fixture: Option<PathBuf>) {
    app.set_session(app.get_session() + 1);
    app.set_current(-1);
    app.set_loaded(-1);
    app.set_original(Default::default());
    app.set_failed(false);
    app.set_offset(0.);
    app.set_menu_index(-1);
    app.set_query(query.search.into());
    app.set_favorite(query.favorite);
    app.set_folder_id(query.folder_id.into());
    app.set_direct_only(query.direct_only);
    app.set_media_filter(query.media_filter);
    app.set_aspect(query.aspect);
    app.set_sort_mode(query.sort_mode);
    app.set_oldest(query.sort_mode == 1);
    app.set_page(query.page as i32);
    app.set_more(more);
    app.set_displayed_area(query.area);
    app.set_displayed_group(query.group_id.into());
    app.set_loading(false);
    let windows = layout::attach(app, &source);
    app.invoke_clear_selection();
    loader::attach(app, fixture, source, windows);
}

fn sample_in_folder(id: usize, folder: &str, direct: bool) -> bool {
    match folder {
        "landscape" => id % 4 == 0 || (!direct && id % 4 != 3),
        "mountains" => id % 4 == 1,
        "water" => id % 4 == 2,
        "sky" => id % 4 == 3,
        _ => false,
    }
}

pub fn sample(app: &Trial, fixture: Option<PathBuf>, bench: bool) {
    find::attach(app, None, fixture.clone());
    places::attach(app, None, fixture.clone());
    let captions = Captions::new();
    let weak = app.as_weak();
    app.on_request_folders(move || {
        let app = weak.unwrap();
        if app.get_private_mode() || app.get_folders_ready() {
            return;
        }
        let entries = [
            ("landscape", "풍경", 0),
            ("mountains", "산", 1),
            ("water", "호수", 1),
            ("sky", "하늘", 0),
        ];
        let rows = entries
            .into_iter()
            .map(|(id, name, depth)| Folder {
                id: id.into(),
                name: name.into(),
                depth,
                count: (0..app.get_total() as usize)
                    .filter(|i| sample_in_folder(*i, id, false))
                    .count() as i32,
            })
            .collect();
        app.set_folders(model(rows));
        app.set_folders_ready(true);
    });
    let weak = app.as_weak();
    let shuffle_seed = RandomState::new().hash_one(0u64);
    app.on_browse(move |text, favorite, oldest, _| {
        let app = weak.unwrap();
        let query = current_query(&app, &text, favorite, oldest, 0, shuffle_seed);
        let mut ids = captions.search(&query, bench);
        if !query.folder_id.is_empty() {
            Arc::make_mut(&mut ids)
                .retain(|id| sample_in_folder(*id, &query.folder_id, query.direct_only));
        }
        if query.area != 0 {
            Arc::make_mut(&mut ids).retain(|id| places::matches(*id, &query));
        }
        let position = |id: usize| {
            if bench {
                -1
            } else {
                ids.iter().position(|i| *i == id).map_or(-1, |p| p as i32)
            }
        };
        app.set_masked_index(position(2));
        app.set_video_index(position(4));
        app.set_likes(model(ids.iter().copied().map(captions::liked).collect()));
        captions.bind(&app, ids.clone());
        app.set_details(details::samples(
            &ids,
            fixture.clone(),
            bench,
            app.get_has_sound(),
        ));
        inspect::bind(&app, None, Images::Sample(ids.clone()));
        display(&app, Images::Sample(ids), query, false, fixture.clone());
    });
    app.invoke_browse(Default::default(), false, false, 0);
    app.invoke_request_folders();
}

fn bind_folders(app: &Trial, root: PathBuf) {
    let pending = Arc::new(AtomicBool::new(false));
    let weak = app.as_weak();
    app.on_request_folders(move || {
        let app = weak.unwrap();
        if app.get_private_mode()
            || app.get_folders_ready()
            || pending.swap(true, Ordering::Relaxed)
        {
            return;
        }
        app.set_folders_error(false);
        let root = root.clone();
        let pending = pending.clone();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let result = library::folders(&root);
            let _ = weak.upgrade_in_event_loop(move |app| {
                pending.store(false, Ordering::Relaxed);
                if app.get_private_mode() {
                    return;
                }
                match result {
                    Ok(rows) => {
                        app.set_folders(model(
                            rows.into_iter()
                                .map(|entry| Folder {
                                    id: entry.id.into(),
                                    name: entry.name.into(),
                                    depth: entry.depth,
                                    count: entry.count,
                                })
                                .collect(),
                        ));
                        app.set_folders_ready(true);
                    }
                    Err(_) => app.set_folders_error(true),
                }
            });
        });
    });
}

pub fn library(app: &Trial, root: PathBuf) {
    app.set_library(true);
    app.set_private_mode(true);
    find::attach(app, Some(root.clone()), None);
    places::attach(app, Some(root.clone()), None);
    bind_folders(app, root.clone());
    let weak = app.as_weak();
    let shuffle_seed = RandomState::new().hash_one(0u64);
    app.on_browse(move |text, favorite, oldest, page| {
        let app = weak.unwrap();
        if app.get_loading() || app.get_current() >= 0 || page < 0 {
            return;
        }
        app.set_loading(true);
        let root = root.clone();
        let weak = app.as_weak();
        let query = current_query(&app, &text, favorite, oldest, page as usize, shuffle_seed);
        std::thread::spawn(move || {
            let result = library::page(&root, &query);
            let _ = weak.upgrade_in_event_loop(move |app| {
                let page = match result {
                    Ok(p) => p,
                    Err(reason) => {
                        app.set_loading(false);
                        if !app.get_private_mode() {
                            app.invoke_toggle_privacy();
                        }
                        app.set_catalog_error(true);
                        eprintln!("{reason}");
                        return;
                    }
                };
                let items = Arc::new(page.items);
                app.set_likes(model(items.iter().map(|i| i.favorite).collect()));
                let titles: Vec<SharedString> = items
                    .iter()
                    .map(|item| item.title.as_str().into())
                    .collect();
                app.set_titles(model(titles));
                app.set_details(model(items.iter().map(details::catalog).collect()));
                inspect::bind(&app, Some(root.clone()), Images::Catalog(items.clone()));
                display(&app, Images::Catalog(items.clone()), query, page.more, None);
                bind_refresh(&app, root, items);
            });
        });
    });
    app.invoke_browse(Default::default(), false, false, 0);
}

fn bind_refresh(app: &Trial, root: PathBuf, items: Arc<Vec<library::Item>>) {
    let weak = app.as_weak();
    let session = app.get_session();
    app.set_refreshing(false);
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
                if app.get_session() != session {
                    return;
                }
                app.set_refreshing(false);
                match fresh {
                    Ok(Some(row)) => {
                        app.invoke_read_facts(app.get_facts_index());
                        app.get_details()
                            .set_row_data(index as usize, details::catalog(&row));
                        app.get_titles()
                            .set_row_data(index as usize, row.title.into());
                        app.get_likes().set_row_data(index as usize, row.favorite);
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
                        if !app.get_private_mode() {
                            app.invoke_toggle_privacy();
                        }
                        app.set_catalog_error(true);
                    }
                }
            });
        });
    });
}
