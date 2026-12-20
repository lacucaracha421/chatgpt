//! Native artist management. Cover loading stays with the shared places worker.
use super::{
    artist_data::{self, Hub},
    home_notes::Editor,
    ArtistHub, Group, Trial,
};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

pub fn model(rows: Vec<Group>) -> ModelRc<Group> {
    ModelRc::new(VecModel::from(rows))
}

pub fn present(app: &Trial, rows: Vec<Group>, data: Option<&Hub>) {
    let ui = app.global::<ArtistHub>();
    let mut left = Vec::new();
    let mut right = Vec::new();
    if let Some(h) = data {
        let index: HashMap<_, _> = rows.iter().map(|row| (row.id.as_str(), row)).collect();
        for (a, b, kind, uncertain) in &h.merges {
            if let (Some(&l), Some(&r)) = (index.get(a.as_str()), index.get(b.as_str())) {
                let mut row = l.clone();
                row.reason = if *uncertain {
                    "uncertain"
                } else {
                    kind.as_str()
                }
                .into();
                left.push(row);
                right.push(r.clone());
            }
        }
        ui.set_unknown_none(h.unknown_none as i32);
        ui.set_unknown_source(h.unknown_source as i32);
        ui.set_fillable(h.source_fillable as i32);
        ui.set_rule_count(h.main_min_count.to_string().into());
        ui.set_rule_days(h.recent_days.to_string().into());
        ui.set_rule_recent(h.recent_min_count.to_string().into());
    } else {
        ui.set_unknown_none(0);
        ui.set_unknown_source(0);
        ui.set_fillable(0);
        ui.set_section(0);
    }
    source::present(app, data);
    ui.set_date(chrono::Local::now().format("%-m.%-d").to_string().into());
    ui.set_details(data.is_some());
    ui.set_editable(data.is_some() && app.get_allow_asset_edit());
    ui.set_pairs_left(model(left));
    ui.set_pairs_right(model(right));
    ui.invoke_pair_filter(0);
    ui.set_artists(model(rows));
    ui.invoke_select(app.get_group_id());
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let ui = app.global::<ArtistHub>();
    let writer = std::rc::Rc::new(writer);
    crate::rediscover::attach(app, root.clone(), writer.clone());
    style::attach(app, root.clone(), writer.clone());
    source::attach(app, root.clone());
    let weak = app.as_weak();
    ui.on_pair_filter(move |filter| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        let mut counts = vec![0; 4];
        let mut indices = Vec::new();
        for (index, row) in ui.get_pairs_left().iter().enumerate() {
            let kind = match row.reason.as_str() {
                "handle" => 1,
                "name" => 2,
                _ => 3,
            };
            counts[0] += 1;
            counts[kind] += 1;
            if filter == 0 || kind as i32 == filter {
                indices.push(index as i32);
            }
        }
        ui.set_pair_kind(filter);
        ui.set_pair_counts(ModelRc::new(VecModel::from(counts)));
        ui.set_pair_indices(ModelRc::new(VecModel::from(indices)));
    });
    let weak = app.as_weak();
    ui.on_sort_by(move |order| {
        let app = weak.unwrap();
        if app.get_area() == 1 && !app.get_private_mode() && !app.get_places_loading() {
            app.global::<ArtistHub>().set_order(order);
            app.invoke_filter_places(app.get_place_filter());
        }
    });
    let weak = app.as_weak();
    ui.on_select(move |id| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        let scope = artist_data::unknown(&id).unwrap_or_default();
        if ui.get_unknown_scope() != scope {
            ui.set_style_count(0);
        }
        ui.set_unknown_scope(scope.into());
        ui.set_styles_only(!scope.is_empty() && id.starts_with("style:"));
        ui.invoke_style_count_refresh();
        if !scope.is_empty() {
            ui.invoke_refresh_ranking();
        }
        let row = ui.get_artists().iter().find(|a| a.id == id);
        if let Some(group) = &row {
            if app.get_area() == 1 && !app.get_private_mode() {
                app.set_group_name(group.name.clone());
            }
        }
        ui.set_selected(row.unwrap_or_default());
        ui.invoke_rediscover(ui.get_selected().id);
    });
    let weak = app.as_weak();
    ui.on_visit(move |id, name| {
        let app = weak.unwrap();
        let position = app.get_places().iter().position(|a| a.id == id);
        if let Some(i) = position {
            app.invoke_pick_group(i as i32);
        } else {
            app.invoke_visit(3, id, name);
        }
    });
    let weak = app.as_weak();
    ui.on_change(move |section| {
        let app = weak.unwrap();
        if app.get_area() != 1 || app.get_private_mode() || app.get_places_loading() {
            return;
        }
        let ui = app.global::<ArtistHub>();
        ui.set_section(section);
        ui.set_order(if section == 1 || section == 3 { 0 } else { 1 });
        app.set_place_filter(Default::default());
        app.invoke_filter_places(Default::default());
    });
    let weak = app.as_weak();
    ui.on_search(move |text| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        let id = ui.get_target().id;
        let query = text.trim().to_lowercase();
        let choices = ui
            .get_artists()
            .iter()
            .filter(|r| {
                r.id != id
                    && (query.is_empty()
                        || r.name.to_lowercase().contains(&query)
                        || r.subtitle.to_lowercase().contains(&query))
            })
            .collect();
        ui.set_candidates(model(choices));
    });
    let weak = app.as_weak();
    let directory = root.clone();
    ui.on_read_profile(move |id| {
        let Some(path) = directory.clone() else {
            return;
        };
        let app = weak.unwrap();
        if app.get_area() != 1 || app.get_private_mode() || app.get_safe_only() {
            return;
        }
        let ui = app.global::<ArtistHub>();
        let row = ui.get_target();
        ui.set_links(Default::default());
        ui.set_profile(
            format!(
                "저장 {}장   {} – {}",
                row.count, row.first_saved, row.last_saved
            )
            .into(),
        );
        let weak = app.as_weak();
        let id = id.to_string();
        std::thread::spawn(move || {
            let result = artist_data::profile(&path, &id);
            let _ = weak.upgrade_in_event_loop(move |app| {
                let ui = app.global::<ArtistHub>();
                if !app.get_private_mode()
                    && !app.get_safe_only()
                    && ui.get_dialog() == "edit"
                    && ui.get_target().id.as_str() == id
                {
                    match result {
                        Ok((text, links)) => {
                            ui.set_profile(text.into());
                            ui.set_links(ModelRc::new(VecModel::from(
                                links
                                    .into_iter()
                                    .map(|link| crate::ArtistLink {
                                        op: link.op.into(),
                                        key: link.key.into(),
                                        title: link.title.into(),
                                        detail: link.detail.into(),
                                        count: link.count as i32,
                                    })
                                    .collect::<Vec<_>>(),
                            )));
                        }
                        Err(reason) => ui.set_problem(reason.into()),
                    }
                }
            });
        });
    });
    let weak = app.as_weak();
    ui.on_submit(move |op, id, value| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        let Some(path) = root.clone() else { return };
        if !app.get_allow_asset_edit()
            || !ui.get_editable()
            || ui.get_saving()
            || app.get_area() != 1
            || app.get_safe_only()
            || app.get_private_mode()
            || app.get_current() >= 0
            || app.get_loading()
        {
            return;
        }
        ui.set_saving(true);
        ui.set_problem(Default::default());
        let writer = writer();
        let (op, id, value) = (op.to_string(), id.to_string(), value.to_string());
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let result = artist_data::apply(&path, writer, &op, &id, &value);
            let _ = weak.upgrade_in_event_loop(move |app| {
                let ui = app.global::<ArtistHub>();
                ui.set_saving(false);
                match result {
                    Ok(canonical) => {
                        ui.invoke_close();
                        app.invoke_request_counts();
                        if app.get_area() != 1 {
                            return;
                        }
                        if app.get_private_mode() || app.get_current() >= 0 || app.get_loading() {
                            app.set_pending_refresh(true);
                            return;
                        }
                        if op == "detach-assignments"
                            && canonical.is_empty()
                            && app.get_group_id().as_str() == id
                        {
                            app.invoke_navigate(1);
                            return;
                        }
                        if !canonical.is_empty() && app.get_group_id().as_str() == id {
                            app.set_group_id(canonical.into());
                        }
                        if app.get_overview_open() {
                            app.invoke_request_places();
                        } else {
                            app.invoke_reload_assets();
                        }
                    }
                    Err(reason) if !app.get_private_mode() && app.get_area() == 1 => {
                        if ui.get_dialog().is_empty() {
                            if let Some(row) = ui.get_artists().iter().find(|a| a.id.as_str() == id)
                            {
                                ui.invoke_edit(row);
                            }
                        }
                        ui.set_problem(reason.into());
                    }
                    Err(_) => {}
                }
            });
        });
    });
}

#[path = "artist_sources.rs"]
mod source;
#[path = "artist_styles.rs"]
mod style;
