//! Catalog file operations share the native updater's busy state.
use crate::{asset_actions::Library, Comics, Trial};
use app_lib::library::native_manga::CatalogMaintenance;
use slint::ComponentHandle;
use std::rc::Rc;

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let weak = app.as_weak();
    app.global::<Comics>()
        .on_maintain_catalog(move |op, source| {
            let app = weak.unwrap();
            let ui = app.global::<Comics>();
            if !ui.get_editable()
                || app.get_catalog_error()
                || app.get_private_mode()
                || ui.get_tools_busy()
                || ui.get_review_busy()
                || ui.get_saving()
                || ui.get_schedule_busy()
                || ui.get_policy_busy()
                || ui.get_update_busy()
                || ui.get_local_busy()
                || ui.get_loading()
                || (app.get_comics_open() && ui.get_selected() >= 0)
                || (!app.get_settings_open()
                    && !(app.get_comics_open() && ui.get_catalog() && op == "install"))
            {
                return;
            }
            let operation = match op.as_str() {
                "install" | "replace" => {
                    let path = if source.is_empty() {
                        let Some(path) = rfd::FileDialog::new()
                            .set_title("VCK 폴더 선택")
                            .pick_folder()
                        else {
                            return;
                        };
                        path
                    } else {
                        std::path::PathBuf::from(source.as_str())
                    };
                    CatalogMaintenance::Import {
                        path,
                        replace: op == "replace",
                    }
                }
                "reset" => CatalogMaintenance::ResetJapanese,
                "clear" => CatalogMaintenance::ClearCache,
                _ => return,
            };
            ui.set_tools_busy(true);
            ui.set_tools_message(Default::default());
            library.catalog_write(
                &app,
                move |editor| editor.inner.pc_catalog_maintenance(operation),
                move |app, result| {
                    let ui = app.global::<Comics>();
                    ui.set_tools_busy(false);
                    let message = match result {
                        Ok(note) => {
                            let imported = op == "install" || op == "replace";
                            if imported || op == "clear" {
                                ui.invoke_catalog_changed(imported);
                            }
                            if imported {
                                ui.set_catalog_missing(false);
                                ui.set_catalog_revision(ui.get_catalog_revision().wrapping_add(1));
                                ui.set_suggestions(Default::default());
                                ui.invoke_reload_index();
                                super::updates::reload_grid(&app);
                            }
                            note
                        }
                        Err(note) => note.to_owned(),
                    };
                    ui.set_tools_message(message.as_str().into());
                    if app.get_comics_open() && !app.get_private_mode() && !app.get_settings_open()
                    {
                        ui.set_notice(message.into());
                    }
                },
            );
        });
}
