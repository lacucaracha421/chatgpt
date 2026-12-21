//! Collect one Explorer batch, retain failures separately and keep the last
//! successful undo token scoped to this library window.
use crate::{asset_actions::Library, Comics, Trial};
use app_lib::library::native_manga::MangaTransfer;
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct Batch {
    paths: Vec<String>,
    failed: Vec<String>,
    token: Option<String>,
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let ui = app.global::<Comics>();
    let pending = Rc::new(RefCell::new(Batch::default()));
    let batch = pending.clone();
    let weak = app.as_weak();
    ui.on_offer_manga(move |path| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !ui.get_local_drop() || app.get_private_mode() || !app.get_comics_open() {
            return;
        }
        let mut batch = batch.borrow_mut();
        if !batch.paths.iter().any(|p| p == path.as_str()) {
            let source = std::path::Path::new(path.as_str());
            let archive = source.is_file() && source.extension().and_then(|s| s.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("cbz"));
            if batch.paths.is_empty() {
                ui.set_import_folders(0);
                ui.set_import_title(Default::default());
            }
            if !archive {
                ui.set_import_folders(ui.get_import_folders() + 1);
            }
            let mut paths = ui.get_import_title().to_string();
            if !paths.is_empty() {
                paths.push('\n');
            }
            paths.push_str(path.as_str());
            ui.set_import_title(paths.into());
            batch.paths.push(path.to_string());
            ui.set_import_count(batch.paths.len() as i32);
        }
    });
    let weak = app.as_weak();
    ui.on_import_action(move |action| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut state = pending.borrow_mut();
        if action == "cancel" {
            state.paths.clear();
            ui.set_import_count(0);
            ui.set_import_title(Default::default());
            return;
        }
        if !app.get_comics_open()
            || app.get_private_mode()
            || app.get_settings_open()
            || app.get_catalog_error()
            || !ui.get_local_drop()
        {
            return;
        }
        let Some(settings) = super::comics::machine_file() else {
            return;
        };
        let previous = state.token.clone();
        let command = match action.as_str() {
            "accept" if !state.paths.is_empty() => {
                MangaTransfer::Import(std::mem::take(&mut state.paths))
            }
            "retry" if !state.failed.is_empty() => MangaTransfer::Import(state.failed.clone()),
            "undo" if previous.is_some() => MangaTransfer::Undo(previous.clone().unwrap()),
            "keep" | "recycle" => {
                let Some(token) = previous.clone() else {
                    state.failed.clear();
                    ui.set_import_message(Default::default());
                    ui.set_import_retry(false);
                    return;
                };
                MangaTransfer::Finish {
                    token,
                    recycle: action == "recycle",
                }
            }
            _ => return,
        };
        let sources = match &command {
            MangaTransfer::Import(items) => Some(items.clone()),
            _ => None,
        };
        ui.set_import_count(0);
        ui.set_import_title(Default::default());
        ui.set_local_retry(false);
        ui.set_local_message(Default::default());
        ui.set_local_busy(true);
        let pending = pending.clone();
        library.catalog_write(
            &app,
            move |editor| Ok(editor.inner.pc_manga_transfer(settings, command, previous)),
            move |app, result| {
                let ui = app.global::<Comics>();
                ui.set_local_busy(false);
                let mut state = pending.borrow_mut();
                let result = result.map_err(String::from).and_then(|r| r);
                let mut refresh = false;
                let message = match result {
                    Err(message) => {
                        if let Some(paths) = sources {
                            state.failed = paths;
                        }
                        message
                    }
                    Ok(value) if value.is_null() => {
                        state.token = None;
                        state.failed.clear();
                        ui.set_import_archives(0);
                        String::new()
                    }
                    Ok(value) => {
                        let count = value["count"].as_u64().unwrap_or(0);
                        let failures = value["failures"]
                            .as_array()
                            .map(Vec::as_slice)
                            .unwrap_or_default();
                        refresh = count > 0;
                        if action == "undo" {
                            if failures.is_empty() {
                                state.token = None;
                                ui.set_import_archives(0);
                            }
                            if failures.is_empty() {
                                format!("{count}개 작품 가져오기 취소 완료")
                            } else {
                                format!(
                                    "{count}개 취소 · {}개 실패 · 원본 위치 확인 필요",
                                    failures.len()
                                )
                            }
                        } else {
                            state.failed = failures
                                .iter()
                                .filter_map(|row| row["path"].as_str().map(str::to_owned))
                                .collect();
                            if let Some(token) = value["undoToken"].as_str() {
                                state.token = Some(token.to_owned());
                                ui.set_import_archives(
                                    value["archivesRetained"].as_i64().unwrap_or(0) as i32,
                                );
                            }
                            if let Some(first) = failures.first() {
                                format!(
                                    "{count}개 가져옴 · {}개 실패 · {}",
                                    failures.len(),
                                    first["message"].as_str().unwrap_or_default()
                                )
                            } else if ui.get_import_archives() > 0 {
                                format!("{count}개 가져옴 · 압축 원본 유지")
                            } else {
                                format!("작품 {count}개 가져오기 완료")
                            }
                        }
                    }
                };
                ui.set_import_message(message.into());
                ui.set_import_retry(!state.failed.is_empty());
                ui.set_import_undo(state.token.is_some());
                drop(state);
                if refresh {
                    ui.invoke_local_changed();
                }
            },
        );
    });
}
