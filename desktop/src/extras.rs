//! Series extras use the existing name suggestions. Indices belong to the
//! displayed page only, so preserve IDs until the chosen bucket has loaded.
use super::{notify, rows, AssetActions, Library, SeriesHub, SeriesOption, Trial};
use crate::Promotion;
use slint::{ComponentHandle, Model, SharedString};
use std::{cell::RefCell, collections::HashSet, rc::Rc};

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
    pending: Option<Suggestion>,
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

fn select(app: &Trial, source: &str, choice: Suggestion) {
    let ui = app.global::<SeriesHub>();
    if !editable(app) || app.get_loading() || ui.get_current().id != source {
        return;
    }
    let actions = app.global::<AssetActions>();
    let ids: HashSet<_> = choice.ids.iter().map(String::as_str).collect();
    let indices: Vec<_> = (0..app.get_total())
        .filter(|&i| ids.contains(actions.invoke_asset_id(i).as_str()))
        .collect();
    if indices.len() == ids.len() && ids.len() <= 200 {
        app.invoke_mark_extras(rows(indices.into_iter()));
        ui.set_suggested_tag(choice.tag.into());
    } else {
        // Some matches are outside the loaded batch or the current filters.
        // Show the complete proposed selection before the user can save it.
        app.global::<Promotion>().invoke_show(
            app.get_series_id(),
            source.into(),
            rows(choice.ids.into_iter().map(SharedString::from)),
            choice.tag.into(),
        );
    }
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
        ui.set_suggested_tag(Default::default());
        st.source = source.to_string();
        st.generation += 1;
        st.names.clear();
        st.pending = None;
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
        let ui = app.global::<SeriesHub>();
        let mut st = shared.borrow_mut();
        let Some(choice) = st.names.get(i as usize).cloned() else {
            return;
        };
        let source = st.source.clone();
        if ui.get_current().id.as_str() == source {
            drop(st);
            select(&app, &source, choice);
        } else {
            st.pending = Some(choice);
            drop(st);
            ui.invoke_select("extras".into(), source.into());
        }
    });
    let weak = app.as_weak();
    let shared = state.clone();
    ui.on_arrived(move || {
        let mut st = shared.borrow_mut();
        let Some(choice) = st.pending.take() else {
            return;
        };
        let source = st.source.clone();
        drop(st);
        select(&weak.unwrap(), &source, choice);
    });
    let weak = app.as_weak();
    ui.on_promote(move |indices| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        let source = ui.get_current();
        if !editable(&app)
            || app.get_loading()
            || app.get_series_loading()
            || source.kind != "extras"
        {
            return;
        }
        if !(1..=200).contains(&indices.row_count()) {
            notify(&app, "같은 캐릭터의 이미지 1~200장 선택", vec![]);
            return;
        }
        let actions = app.global::<AssetActions>();
        let mut ids: Vec<_> = indices.iter().map(|i| actions.invoke_asset_id(i)).collect();
        if ids.iter().any(|id| id.is_empty()) {
            return;
        }
        let mut tag = ui.get_suggested_tag();
        let st = state.borrow();
        if let Some(choice) = st.names.iter().find(|v| v.tag == tag.as_str()) {
            let set: HashSet<_> = choice.ids.iter().map(String::as_str).collect();
            if ids.len() != set.len() || ids.iter().any(|id| !set.contains(id.as_str())) {
                tag = Default::default();
            } else {
                ids.sort_by_key(|id| choice.ids.iter().position(|v| v == id.as_str()));
            }
        } else {
            tag = Default::default();
        }
        app.invoke_cancel_peek();
        app.global::<Promotion>().invoke_show(
            app.get_series_id(),
            source.id,
            rows(ids.into_iter()),
            tag,
        );
    });
    let weak = app.as_weak();
    ui.on_show_character(move |id| refresh(&weak.unwrap(), Some(id)));
    let weak = app.as_weak();
    app.global::<Promotion>()
        .on_updated(move || refresh(&weak.unwrap(), None));
    let weak = app.as_weak();
    app.global::<Promotion>()
        .on_visit(move |id| refresh(&weak.unwrap(), Some(id)));
}
