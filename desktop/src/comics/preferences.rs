use crate::{asset_actions::Library, Comics, Trial};
use app_lib::library::manga_index::MangaIndexIdentity;
use slint::{ComponentHandle, Model};
use std::rc::Rc;

fn can_edit(app: &Trial) -> bool {
    let ui = app.global::<Comics>();
    app.get_comics_open()
        && !app.get_private_mode()
        && ui.get_editable()
        && ui.get_catalog()
        && !ui.get_saving()
        && !ui.get_policy_busy()
        && !ui.get_loading()
        && ui.get_page() < 0
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let ui = app.global::<Comics>();
    let (weak, db) = (app.as_weak(), library.clone());
    ui.on_prefer_edition(move |manual| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !can_edit(&app) || ui.get_selected() < 0 || ui.get_fetching() {
            return;
        }
        let Some(edition) = ui.get_choices().row_data(ui.get_edition() as usize) else {
            return;
        };
        if edition.group.is_empty() || edition.work_id.is_empty() {
            return;
        }
        let next = if manual {
            edition.work_id
        } else {
            Default::default()
        };
        if next == ui.get_preferred() {
            return;
        }
        ui.set_saving(true);
        let value = manual.then(|| next.to_string());
        let selected_group = edition.group;
        let group = selected_group.to_string();
        db.catalog_write(
            &app,
            move |editor| editor.inner.pc_prefer_edition(group, value),
            move |app, result| {
                let ui = app.global::<Comics>();
                ui.set_saving(false);
                if !app.get_comics_open() || app.get_private_mode() {
                    return;
                }
                match result {
                    Ok(()) => {
                        // Back can close the popup before the writer finishes.
                        if ui.get_catalog()
                            && ui
                                .get_rows()
                                .row_data(ui.get_selected() as usize)
                                .is_some_and(|card| card.group == selected_group)
                        {
                            ui.set_preferred(next);
                            ui.set_notice(Default::default());
                        }
                        ui.set_catalog_revision(ui.get_catalog_revision().wrapping_add(1));
                        super::updates::reload_grid(&app);
                    }
                    Err(reason) => ui.set_notice(reason.into()),
                }
            },
        );
    });
    let weak = app.as_weak();
    ui.on_pin_link(move |row| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !can_edit(&app) || row.namespace.is_empty() || row.raw.is_empty() {
            return;
        }
        let item = MangaIndexIdentity {
            kind: if row.namespace == "artist" {
                "artist"
            } else {
                "tag"
            }
            .into(),
            namespace: row.namespace.to_string(),
            value: row.raw.to_string(),
            label: row.label.to_string(),
        };
        let pinned = !row.pinned;
        ui.set_saving(true);
        library.catalog_write(
            &app,
            move |editor| editor.inner.pc_pin_manga_index(item, pinned),
            |app, result| {
                let ui = app.global::<Comics>();
                ui.set_saving(false);
                if !app.get_comics_open() || app.get_private_mode() {
                    return;
                }
                match result {
                    Ok(()) => ui.invoke_reload_index(),
                    Err(reason) => ui.set_notice(reason.into()),
                }
            },
        );
    });
}
