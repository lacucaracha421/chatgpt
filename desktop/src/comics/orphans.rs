//! Recheck the selected folders against the same root and series before backup.
use crate::{asset_actions::Library, ComicLink, Comics, Trial};
use app_lib::library::native_manga::Orphans;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};

fn reviewing(app: &Trial) -> bool {
    let ui = app.global::<Comics>();
    app.get_comics_open()
        && !app.get_private_mode()
        && !app.get_catalog_error()
        && ui.get_editable()
        && ui.get_source() == 2
        && ui.get_selected() < 0
        && ui.get_cleanup_open()
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let ui = app.global::<Comics>();
    let weak = app.as_weak();
    ui.on_pick_missing(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !reviewing(&app) || ui.get_local_busy() {
            return;
        }
        let rows = ui.get_missing();
        let Some(mut item) = rows.row_data(index as usize) else {
            return;
        };
        item.chosen = !item.chosen;
        rows.set_row_data(index as usize, item);
        ui.set_missing_count(rows.iter().filter(|r| r.chosen).count() as i32);
    });
    let snapshot = Rc::new(RefCell::new(None::<Orphans>));
    let weak = app.as_weak();
    ui.on_check_missing(move |apply| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !reviewing(&app) || ui.get_local_busy() || ui.get_saving() {
            return;
        }
        let Some(config) = super::comics::machine_file() else {
            ui.set_cleanup_error("이 PC의 설정 경로 확인 필요".into());
            return;
        };
        let data = snapshot.clone();
        ui.set_cleanup_error(Default::default());
        if apply {
            let rows = ui.get_missing();
            if !rows.iter().any(|r| r.chosen) {
                return;
            }
            let Some(mut selected) = data.borrow_mut().take() else {
                return;
            };
            selected.folders.retain(|folder| {
                rows.iter()
                    .any(|row| row.chosen && row.raw == folder.relative_path.as_str())
            });
            ui.set_local_busy(true);
            library.catalog_write(
                &app,
                move |editor| editor.inner.pc_purge_missing(config, selected),
                |app, result| {
                    let ui = app.global::<Comics>();
                    ui.set_local_busy(false);
                    ui.set_missing(Default::default());
                    ui.set_missing_count(0);
                    match result {
                        Ok(receipt) => {
                            ui.set_cleanup_open(false);
                            ui.set_local_retry(false);
                            ui.set_local_message(
                                format!(
                                    "백업 완료 · 폴더 {}개, 작품 {}개 목록에서 제거",
                                    receipt.removed_folders.len(),
                                    receipt.removed_series_count
                                )
                                .into(),
                            );
                            if ui.get_source() == 2
                                && receipt
                                    .removed_folders
                                    .iter()
                                    .any(|f| f.relative_path == ui.get_filter().as_str())
                            {
                                ui.set_filter(Default::default());
                                ui.set_list_page(1);
                                if app.get_comics_open() && !app.get_private_mode() {
                                    ui.invoke_load(0);
                                }
                            } else {
                                ui.invoke_local_changed();
                            }
                        }
                        Err(note) => ui.set_cleanup_error(note.into()),
                    }
                },
            );
        } else {
            *data.borrow_mut() = None;
            ui.set_local_busy(true);
            ui.set_missing(Default::default());
            ui.set_missing_count(0);
            library.catalog_write(
                &app,
                move |editor| editor.inner.pc_missing_folders(config),
                move |app, result| {
                    let ui = app.global::<Comics>();
                    ui.set_local_busy(false);
                    if !reviewing(&app) {
                        return;
                    }
                    match result {
                        Ok(index) => {
                            ui.set_local_root(index.root.as_str().into());
                            let rows = index
                                .folders
                                .iter()
                                .map(|folder| ComicLink {
                                    label: folder.name.as_str().into(),
                                    raw: folder.relative_path.as_str().into(),
                                    count: folder.series_count as i32,
                                    ..Default::default()
                                })
                                .collect::<Vec<_>>();
                            ui.set_missing(ModelRc::new(VecModel::from(rows)));
                            *data.borrow_mut() = Some(index);
                        }
                        Err(note) => ui.set_cleanup_error(note.into()),
                    }
                },
            );
        }
    });
}
