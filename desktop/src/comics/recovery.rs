//! Separate a remote ID check from the explicit decision to replace a local
//! listing with a catalog bookmark. Each review row names one destination.
use crate::{asset_actions::Library, Comics, MangaLink, Trial};
use app_lib::library::{
    native_manga::RecoveryAction,
    models::{
        MangaCatalogRecoveryPreview, MangaCatalogRecoveryStatus as Status,
        MangaCatalogRecoverySelection as Selection, MangaRecoveryConfidence,
    },
};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    rc::Rc,
    collections::{BTreeMap, BTreeSet},
};

fn publish(ui: &Comics<'_>, page: MangaCatalogRecoveryPreview) {
    let mut rows = Vec::new();
    let mut remote = BTreeSet::new();
    let mut exact = 0;
    let mut prior = 0;
    for item in page.items {
        let raw = item.gallery_id.as_deref().unwrap_or_default().trim();
        let id = raw
            .parse::<u64>()
            .ok()
            .filter(|&n| n != 0 && n <= i64::MAX as u64);
        let source = format!(
            "{} · {} · {}쪽 · ID {}",
            item.title,
            item.author,
            item.page_count,
            if raw.is_empty() { "없음" } else { raw }
        );
        let mut row = MangaLink {
            source: source.into(),
            local: item.manga_id.into(),
            ..Default::default()
        };
        match item.status {
            Status::ExactActive if id.is_some() && id == item.work_id => {
                exact += 1;
                prior += i32::from(item.bookmarked);
                row.kind = 0;
                row.target = raw.into();
                row.label = if item.bookmarked {
                    "기존 북마크".into()
                } else {
                    "ID 일치".into()
                };
                row.info =
                    format!("{} · ID {}", item.catalog_title.unwrap_or_default(), raw).into();
            }
            Status::Historical if id == item.work_id => {
                row.kind = 1;
                row.label = "과거 판본".into();
                if let Some(work) = item.suggested_work_id {
                    row.target = work.to_string().into();
                    row.info = format!(
                        "{} · {} · ID {}",
                        item.suggestion_reason.unwrap_or_default(),
                        item.suggestion_title.unwrap_or_default(),
                        work
                    )
                    .into();
                } else {
                    row.info = "연결 가능한 현행 작품 없음".into();
                }
            }
            _ => {
                row.kind = 2;
                row.label = "검토 필요".into();
                if item.status == Status::Fallback {
                    if let Some(id) = id {
                        remote.insert(id);
                        row.remote = id.to_string().into();
                    }
                }
                row.info = "연결 후보 없음".into();
                if !item.candidates.is_empty() {
                    for choice in item.candidates {
                        let mut candidate = row.clone();
                        candidate.label = if choice.confidence == MangaRecoveryConfidence::Suggested
                        {
                            "제안".into()
                        } else {
                            "검토 필요".into()
                        };
                        candidate.target = choice.work_id.to_string().into();
                        candidate.info = format!(
                            "{}{}{} · ID {} · {}",
                            choice.title,
                            choice.artist.map(|v| format!(" · {v}")).unwrap_or_default(),
                            choice
                                .file_count
                                .map(|n| format!(" · {n}쪽"))
                                .unwrap_or_default(),
                            choice.work_id,
                            choice.reasons.join(" · ")
                        )
                        .into();
                        rows.push(candidate);
                    }
                    continue;
                }
            }
        }
        rows.push(row);
    }
    rows.sort_by_key(|row| row.kind);
    ui.set_recovery_total(page.total_count as i32);
    ui.set_recovery_prior(prior);
    ui.set_recovery_exact(exact);
    ui.set_recovery_remote(remote.len() as i32);
    ui.set_recovery_rows(ModelRc::new(VecModel::from(rows)));
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let weak = app.as_weak();
    app.global::<Comics>()
        .on_recover_manga(move |action, index| {
            let app = weak.unwrap();
            let ui = app.global::<Comics>();
            if app.get_private_mode()
                || !app.get_comics_open()
                || app.get_catalog_error()
                || ui.get_source() != 2
                || !ui.get_editable()
                || ui.get_selected() >= 0
                || ui.get_local_busy()
                || ui.get_update_busy()
                || ui.get_tools_busy()
                || ui.get_saving()
                || ui.get_loading()
            {
                return;
            }
            let rows = ui.get_recovery_rows();
            let command = match action.as_str() {
                "preview" => RecoveryAction::Preview,
                "remote" if ui.get_recovery_open() && ui.get_recovery_remote() > 0 => {
                    RecoveryAction::Remote(
                        rows.iter()
                            .filter_map(|r| r.remote.parse::<u64>().ok())
                            .collect(),
                    )
                }
                "exact" if ui.get_recovery_open() && ui.get_recovery_exact() > 0 => {
                    let expected = rows
                        .iter()
                        .filter(|r| r.kind == 0)
                        .filter_map(|r| Some((r.local.to_string(), r.target.parse::<u64>().ok()?)))
                        .collect::<BTreeMap<_, _>>();
                    if expected.len() != ui.get_recovery_exact() as usize {
                        return;
                    }
                    RecoveryAction::Exact(expected)
                }
                "select" if ui.get_recovery_open() => {
                    let Some(row) = rows.row_data(index as usize).filter(|r| r.kind != 0) else {
                        return;
                    };
                    let Ok(work_id) = row.target.parse() else {
                        return;
                    };
                    RecoveryAction::Select(Selection {
                        manga_id: row.local.to_string(),
                        work_id,
                    })
                }
                _ => return,
            };
            ui.set_recovery_open(true);
            ui.set_recovery_message(Default::default());
            ui.set_local_busy(true);
            let remote = action == "remote";
            let apply = action == "exact" || action == "select";
            library.catalog_write(
                &app,
                move |editor| {
                    let message = editor.inner.pc_recover_manga(command)?;
                    Ok((message, editor.inner.pc_recovery_preview()))
                },
                move |app, result| {
                    let ui = app.global::<Comics>();
                    ui.set_local_busy(false);
                    if apply && result.is_ok() {
                        ui.invoke_local_changed();
                    }
                    if remote && result.is_ok() {
                        ui.set_catalog_revision(ui.get_catalog_revision().wrapping_add(1));
                        ui.invoke_reload_index();
                    }
                    if !ui.get_recovery_open() || app.get_private_mode() || !app.get_comics_open() {
                        return;
                    }
                    let message = match result {
                        Ok((message, Ok(page))) => {
                            publish(&ui, page);
                            message
                        }
                        Ok((message, Err(problem))) => {
                            ui.set_recovery_rows(Default::default());
                            ui.set_recovery_total(0);
                            ui.set_recovery_exact(0);
                            ui.set_recovery_remote(0);
                            if message.is_empty() {
                                problem.to_owned()
                            } else {
                                format!("{message} · {problem}")
                            }
                        }
                        Err(error) => error.to_owned(),
                    };
                    ui.set_recovery_message(message.into());
                },
            );
        });
}
