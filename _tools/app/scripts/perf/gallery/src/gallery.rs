use super::{
    captions::{self, Captions},
    layout::{self, Images},
    library::{self, Query},
    loader, Trial,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{path::PathBuf, rc::Rc, sync::Arc, time::Duration};

fn model<T: 'static + Clone>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn display(app: &Trial, source: Images, query: Query, more: bool, fixture: Option<PathBuf>) {
    app.set_session(app.get_session() + 1);
    app.set_selected(-1);
    app.set_current(-1);
    app.set_loaded(-1);
    app.set_original(Default::default());
    app.set_failed(false);
    app.set_offset(0.);
    app.set_menu_index(-1);
    app.set_query(query.search.into());
    app.set_favorite(query.favorite);
    app.set_oldest(query.oldest);
    app.set_page(query.page as i32);
    app.set_more(more);
    app.set_loading(false);
    let windows = layout::attach(app, &source);
    loader::attach(app, fixture, source, windows);
}

pub fn sample(app: &Trial, fixture: Option<PathBuf>, bench: bool) {
    let captions = Captions::new();
    let weak = app.as_weak();
    app.on_browse(move |text, favorite, oldest, _| {
        let app = weak.unwrap();
        let query = Query {
            search: text.trim().into(),
            favorite,
            oldest,
            page: 0,
        };
        let ids = captions.search(&query.search, favorite, oldest);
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
        display(&app, Images::Sample(ids), query, false, fixture.clone());
    });
    app.invoke_browse(Default::default(), false, false, 0);
}

pub fn library(app: &Trial, root: PathBuf) {
    app.set_library(true);
    app.set_private_mode(true);
    let weak = app.as_weak();
    app.on_browse(move |text, favorite, oldest, page| {
        let app = weak.unwrap();
        if app.get_loading() || app.get_current() >= 0 || page < 0 {
            return;
        }
        app.set_loading(true);
        let root = root.clone();
        let weak = app.as_weak();
        let query = Query {
            search: text.trim().into(),
            favorite,
            oldest,
            page: page as usize,
        };
        std::thread::spawn(move || {
            let result = library::page(&root, &query);
            let _ = weak.upgrade_in_event_loop(move |app| {
                let page = match result {
                    Ok(p) => p,
                    Err(reason) => {
                        app.set_loading(false);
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
