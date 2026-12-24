//! Name suggestions for the images in a series' 기타 bucket.
use super::{rows, Library, SeriesHub, SeriesOption, Trial};
use crate::Promotion;
use slint::{ComponentHandle, SharedString};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
struct Suggestion {
    tag: String,
    count: usize,
    ids: Vec<String>,
}

#[derive(Default)]
struct State {
    source: String,
    generation: usize,
    names: Vec<Suggestion>,
}

fn editable(app: &Trial) -> bool {
    app.get_area() == 0
        && !app.get_safe_only()
        && !app.get_private_mode()
        && app.get_allow_asset_edit()
        && app.get_current() < 0
        && !app.get_series_id().is_empty()
        && app.get_folder_id() == app.get_series_id()
        && app.global::<SeriesHub>().get_editable()
}

fn refresh(app: &Trial, target: Option<SharedString>) {
    app.set_folders_ready(false);
    app.invoke_request_counts();
    let viewing = app.get_current() >= 0;
    let page = !app.get_series_id().is_empty();
    if viewing
        || app.get_loading()
        || app.get_private_mode()
        || app.get_home_open()
        || (page && !editable(app))
    {
        // An open viewer stays on its image. Its page reloads on close.
        app.set_pending_refresh(true);
        if viewing && app.get_facts_index() >= 0 {
            app.invoke_read_facts(app.get_facts_index());
        }
        return;
    }
    if let Some(target) = target.filter(|t| page && !t.is_empty()) {
        app.global::<SeriesHub>()
            .set_filter(format!("target:{target}").into());
    }
    app.invoke_finish_asset_command();
    app.invoke_reload_assets();
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let state = Rc::new(RefCell::new(State::default()));
    let ui = app.global::<SeriesHub>();
    let (weak, shared) = (app.as_weak(), state.clone());
    ui.on_extras_scope(move |source| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        let mut st = shared.borrow_mut();
        if source.as_str() == st.source && !source.is_empty() {
            return;
        }
        ui.set_suggestions(Default::default());
        st.source = source.to_string();
        st.generation += 1;
        st.names.clear();
        if source.is_empty() || !editable(&app) {
            return;
        }
        let generation = st.generation;
        let result = shared.clone();
        let Some(path) = library.root.clone() else {
            return;
        };
        let series = app.get_series_id().to_string();
        let target = st.source.clone();
        let weak = app.as_weak();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let items = {
                let Some((reader, _guards)) = crate::library::account_connection(&path) else {
                    return;
                };
                let Some(rows) =
                    app_lib::library::MemoEditor::extras_cards(&reader, &series, &target)
                else {
                    return;
                };
                rows.into_iter()
                    .map(|(tag, ids)| {
                        let count = ids.len();
                        Suggestion { tag, count, ids }
                    })
                    .collect::<Vec<_>>()
            };
            #[cfg(not(feature = "home-account"))]
            let items = {
                let _ = (path, series, target);
                Vec::<Suggestion>::new()
            };
            let _ = send.send(items);
        });
        slint::spawn_local(async move {
            let Ok(items) = receive.await else {
                return;
            };
            let Some(app) = weak.upgrade() else {
                return;
            };
            let mut st = result.borrow_mut();
            if generation != st.generation || !editable(&app) {
                return;
            }
            st.names = items;
            app.global::<SeriesHub>()
                .set_suggestions(rows(st.names.iter().map(|row| {
                    SeriesOption {
                        id: row.tag.as_str().into(),
                        name: format!(
                            "{}  {}장",
                            crate::promotion::tag_name(&row.tag).0,
                            row.count
                        )
                        .into(),
                        ..Default::default()
                    }
                })));
        })
        .unwrap();
    });
    let (weak, shared) = (app.as_weak(), state.clone());
    ui.on_suggest(move |i| {
        let app = weak.unwrap();
        if !editable(&app) || app.get_loading() || app.get_series_loading() {
            return;
        }
        let st = shared.borrow();
        let Some(choice) = st.names.get(i as usize) else {
            return;
        };
        let (source, tag) = (st.source.as_str().into(), choice.tag.as_str().into());
        let ids = rows(choice.ids.iter().map(SharedString::from));
        drop(st);
        app.invoke_cancel_peek();
        app.global::<Promotion>()
            .invoke_show(app.get_series_id(), source, ids, tag);
    });
    let weak = app.as_weak();
    app.global::<Promotion>()
        .on_updated(move || refresh(&weak.unwrap(), None));
    let weak = app.as_weak();
    app.global::<Promotion>()
        .on_visit(move |id| refresh(&weak.unwrap(), Some(id)));
}
