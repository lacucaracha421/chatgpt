use super::*;
use app_lib::library::metadata_import::{inspect, MetadataImportPlan, MetadataImportSkipReason};
use crate::asset_actions::editing::editor;

#[derive(Default)]
pub(super) struct Folder {
    inspected: Option<(PathBuf, MetadataImportPlan)>,
    result: Option<(String, Vec<ToolRow>)>,
}

fn show(app: &Trial, folder: &Folder) {
    let recent = app.global::<PcTools>().get_recent_folder();
    let mut rows = vec![row(
        "메타데이터 폴더",
        "lakomics-x-metadata 형식의 JSON 파일과 원본 미디어",
        "pick",
        "폴더 선택",
    )];
    if !recent.is_empty() {
        rows.push(row("최근 폴더", recent, "recent", "다시 검사"));
    }
    let mut status = "폴더를 검사한 뒤 가져올 파일과 제외 사유를 확인합니다.".to_owned();
    if let Some((path, plan)) = &folder.inspected {
        status = format!(
            "파일 {}개 · 분류 경로 {}개 · 건너뜀 {}개",
            plan.items.len(),
            plan.classification_paths.len(),
            plan.skipped.len()
        );
        let mut start = row(
            plan.metadata_file.as_str(),
            path.to_string_lossy().as_ref(),
            "ask",
            "가져오기",
        );
        start.disabled = plan.items.is_empty();
        rows.push(start);
        rows.extend(plan.skipped.iter().map(|s| {
            row(
                s.file_name.as_str(),
                match s.reason {
                    MetadataImportSkipReason::MissingFile => "건너뜀 · 원본 파일 없음",
                    MetadataImportSkipReason::InvalidSourceUrl => "건너뜀 · 출처 주소 오류",
                    MetadataImportSkipReason::InvalidCollectedAt => "건너뜀 · 수집 시각 오류",
                },
                "",
                "",
            )
        }));
    } else if let Some((note, items)) = &folder.result {
        status = note.clone();
        rows.extend(items.iter().cloned());
    }
    present(app, "메타데이터 가져오기", &status, rows);
}

pub(super) fn handle(app: &Trial, state: &Rc<Session>, action: &str) {
    let ui = app.global::<PcTools>();
    match action {
        "load" => show(app, &state.metadata.borrow()),
        "pick" | "recent" => {
            let recent = PathBuf::from(ui.get_recent_folder().as_str());
            let state = state.clone();
            state.metadata.borrow_mut().inspected = None;
            show(app, &state.metadata.borrow());
            let choose = action == "pick";
            run(
                app,
                "폴더 검사 중",
                move |_| {
                    let path = if choose {
                        let picker = rfd::FileDialog::new().set_title("메타데이터 폴더 선택");
                        let picker = if recent.is_dir() {
                            picker.set_directory(recent)
                        } else {
                            picker
                        };
                        let Some(path) = picker.pick_folder() else {
                            return Ok(None);
                        };
                        path
                    } else {
                        recent
                    };
                    if !path.is_absolute() {
                        return Err("폴더 위치 확인 필요".into());
                    }
                    let plan = inspect(&path).map_err(|_| {
                        "폴더 검사 실패 · 버전 3 메타데이터 파일과 원본 경로 확인 필요"
                    })?;
                    Ok(Some((path, plan)))
                },
                move |app, item| {
                    if let Some((path, plan)) = item {
                        app.global::<PcTools>()
                            .set_recent_folder(path.to_string_lossy().as_ref().into());
                        *state.metadata.borrow_mut() = Folder {
                            inspected: Some((path, plan)),
                            result: None,
                        };
                    }
                    show(app, &state.metadata.borrow());
                },
            )
        }
        "ask" => {
            if let Some((_, plan)) = &state.metadata.borrow().inspected {
                if !plan.items.is_empty() {
                    ask(app,"import",&format!("파일 {}개를 분류 경로에 가져옵니다. 같은 파일이 이미 있으면 출처와 수집 시각을 메타데이터 내용으로 갱신합니다.",plan.items.len()),"가져오기");
                }
            }
        }
        "import" => {
            let Some((path, plan)) = state.metadata.borrow_mut().inspected.take() else {
                return;
            };
            let total = plan.items.len();
            let root = state.root.clone();
            let active = (state.writer)();
            let state = state.clone();
            present(app, "메타데이터 가져오기", "준비 중", vec![]);
            run(
                app,
                "분류 경로 확인 중",
                move |progress| {
                    let editor = match editor(Some(root), active) {
                        Ok(owner) => owner,
                        Err(e) => return Ok((e.into(), vec![])),
                    };
                    let result = app_lib::pc_activity::Job::run(
                        "pc-metadata",
                        "metadata_import",
                        "메타데이터 폴더 가져오기",
                        None,
                        |task| {
                            editor.inner.import_metadata_folder(&path, &plan, |n| {
                                task.progress(n as u64, Some(total as u64), None);
                                progress.set(format!("가져오는 중 · {n} / {total}"))
                            })
                        },
                    );
                    let mut rows = Vec::new();
                    let status = match result {
                        Ok((summary, created, reused)) => {
                            for (i, why) in summary.failures {
                                rows.push(ToolRow {
                                    warning: true,
                                    ..row(plan.items[i].file_name.as_str(), why, "", "")
                                });
                            }
                            rows.push(row(
                                "분류 경로",
                                format!("새 폴더 {created}개 · 기존 경로 {reused}개"),
                                "",
                                "",
                            ));
                            format!(
                                "추가 {}개 · 중복 {}개 · 검토 {}개 · 건너뜀 {}개 · 실패 {}개",
                                summary.added,
                                summary.duplicates,
                                summary.reviews,
                                plan.skipped.len(),
                                summary.failed
                            )
                        }
                        Err(e) => e.to_owned(),
                    };
                    for s in plan.skipped {
                        rows.push(row(s.file_name, "건너뜀", "", ""));
                    }
                    Ok((status, rows))
                },
                move |app, result| {
                    state.metadata.borrow_mut().result = Some(result);
                    show(app, &state.metadata.borrow());
                    app.global::<crate::Organizer>().invoke_updated();
                },
            );
        }
        _ => {}
    }
}
