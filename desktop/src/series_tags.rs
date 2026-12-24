//! Tag names linked to one character.
use super::{rows, Library, SeriesHub, SeriesOption, Trial};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use std::{cell::Cell, rc::Rc};

fn request(
    db: &Library,
    app: &Trial,
    op: &'static str,
    data: Value,
    done: impl FnOnce(Trial, Result<Value, &'static str>) + 'static,
) {
    db.write(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            {
                editor.inner.discovery(op, &data)
            }
            #[cfg(not(feature = "home-account"))]
            {
                let _ = (editor, op, data);
                Err("읽기 전용")
            }
        },
        done,
    );
}

fn valid(app: &Trial) -> bool {
    app.get_allow_asset_edit()
        && !app.get_private_mode()
        && !app.get_safe_only()
        && !app.get_series_id().is_empty()
        && app.get_folder_id() == app.get_series_id()
}

pub(super) fn attach(app: &Trial, db: Rc<Library>) {
    let hub = app.global::<SeriesHub>();
    let weak = app.as_weak();
    let version = Rc::new(Cell::new(0usize));
    hub.on_tag_action(move |op, i| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        if !valid(&app) || ui.get_saving() {
            return;
        }
        let id = ui.get_target().id;
        if op == "open" {
            ui.invoke_ask("tags".into());
            ui.set_linked_tags(Default::default());
            ui.set_excluded_tags(Default::default());
            ui.set_confirm_tag(-1);
        }
        if ui.get_dialog() != "tags" {
            return;
        }
        if op == "cancel" {
            ui.set_confirm_tag(-1);
            return;
        }
        if ui.get_tag_loading() && op != "open" {
            return;
        }
        let mut data = json!({"target":id.as_str()});
        let action = match op.as_str() {
            "unlink" | "confirm" => {
                let Some(row) = ui.get_linked_tags().row_data(i as usize) else {
                    return;
                };
                let Ok(count) = row.id.parse::<u64>() else {
                    return;
                };
                if count > 0 && (op != "confirm" || ui.get_confirm_tag() != i) {
                    ui.set_confirm_tag(i);
                    return;
                }
                data["tag"] = row.name.as_str().into();
                data["pending"] = count.into();
                "unlink"
            }
            "relink" => {
                let Some(tag) = ui.get_excluded_tags().row_data(i as usize) else {
                    return;
                };
                data["tag"] = tag.as_str().into();
                "relink"
            }
            "open" | "reload" => "tags",
            _ => return,
        };
        ui.set_saving(action != "tags");
        ui.set_tag_loading(true);
        ui.set_problem(Default::default());
        ui.set_confirm_tag(-1);
        let current = version.get() + 1;
        version.set(current);
        let ticket = version.clone();
        request(&db, &app, action, data, move |app, result| {
            if ticket.get() != current {
                return;
            }
            let ui = app.global::<SeriesHub>();
            if action != "tags" {
                ui.set_saving(false);
            }
            ui.set_tag_loading(false);
            if !valid(&app) || ui.get_dialog() != "tags" || ui.get_target().id != id {
                return;
            }
            match result {
                Err(msg) => {
                    ui.set_problem(msg.into());
                    ui.set_linked_tags(Default::default());
                    ui.set_excluded_tags(Default::default());
                }
                Ok(value) => {
                    ui.set_linked_tags(rows(
                        value["linked"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| {
                                Some(SeriesOption {
                                    name: v["tag"].as_str()?.into(),
                                    id: v["pendingRecommendations"].as_u64()?.to_string().into(),
                                    ..Default::default()
                                })
                            }),
                    ));
                    ui.set_excluded_tags(rows(
                        value["excluded"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v.as_str().map(Into::into)),
                    ));
                }
            }
        });
    });
}
