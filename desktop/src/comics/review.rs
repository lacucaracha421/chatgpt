//! Publish one snapshot of catalog evidence. The shared decision ledger owns
//! validation, group membership and separation conflicts.
use crate::{asset_actions::Library, Comics, Trial, ReviewPair, ReviewTitle};
use app_lib::library::native_manga::{ReviewDecision, ReviewWork};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

fn title(work: ReviewWork) -> ReviewTitle {
    let category = super::detail::CATEGORIES
        .get(work.category as usize)
        .filter(|v| !v.is_empty())
        .copied()
        .unwrap_or("분류 없음");
    let languages = if work.languages.is_empty() {
        "언어 미상".to_owned()
    } else {
        work.languages.join(", ")
    };
    ReviewTitle {
        name: work.title.into(),
        original: work.title_jpn.unwrap_or_default().into(),
        details: format!("{}쪽 · {} · {}", work.pages, languages, category).into(),
        creators: if work.creators.is_empty() {
            "작가·그룹 없음".into()
        } else {
            work.creators.join(", ").into()
        },
        ids: format!("작품 {} · 그룹 {}", work.work_id, work.group_id).into(),
    }
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let weak = app.as_weak();
    app.global::<Comics>().on_review(move |action, index| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if app.get_private_mode()
            || app.get_catalog_error()
            || !app.get_comics_open()
            || !ui.get_catalog()
            || !ui.get_editable()
            || ui.get_review_busy()
            || ui.get_saving()
            || ui.get_selected() >= 0
            || ui.get_tools_busy()
            || ui.get_update_busy()
        {
            return;
        }
        let decision = match action.as_str() {
            "list" | "generate" => None,
            "confirm" | "split" | "falsePositive" if ui.get_review_open() => {
                let Some(row) = ui.get_review_rows().row_data(index as usize) else {
                    return;
                };
                if !row.allowed
                    || !matches!(
                        (row.state.as_str(), action.as_str()),
                        ("pending", "confirm" | "falsePositive") | ("confirm", "split")
                    )
                {
                    return;
                }
                Some(ReviewDecision {
                    left_anchor: row.left.to_string(),
                    right_anchor: row.right.to_string(),
                    review_token: row.ticket.to_string(),
                    decision: action.to_string(),
                })
            }
            _ => return,
        };
        let anchors = decision
            .as_ref()
            .map(|d| (d.left_anchor.clone(), d.right_anchor.clone()));
        let changed = anchors.is_some();
        let generate = action == "generate";
        if !ui.get_review_open() {
            ui.set_review_rows(Default::default());
            ui.set_review_summary(Default::default());
            ui.set_review_open(true);
        }
        ui.set_review_message(Default::default());
        ui.set_review_busy(true);
        library.catalog_write(
            &app,
            move |editor| {
                if let Some(input) = decision {
                    editor.inner.pc_review_decide(input)?;
                }
                Ok(editor.inner.pc_review_pairs(generate))
            },
            move |app, result| {
                let ui = app.global::<Comics>();
                ui.set_review_busy(false);
                let saved = changed && result.is_ok();
                if saved {
                    ui.set_catalog_revision(ui.get_catalog_revision().wrapping_add(1));
                    super::updates::reload_grid(&app);
                }
                if !ui.get_review_open() || app.get_private_mode() || !app.get_comics_open() {
                    if changed && !saved && app.get_comics_open() && !app.get_private_mode() {
                        ui.set_notice("결정 저장 실패 · 후보 확인 필요".into());
                    }
                    return;
                }
                let page = match result {
                    Ok(Ok(page)) => page,
                    Ok(Err(_)) if saved => {
                        ui.set_review_rows(Default::default());
                        ui.set_review_message("결정 저장 완료 · 목록 새로고침 필요".into());
                        return;
                    }
                    Ok(Err(error)) | Err(error) => {
                        ui.set_review_message(error.into());
                        return;
                    }
                };
                let mut rows = Vec::with_capacity(page.rows.len());
                for row in page.rows {
                    let conflict = row.state == "confirm"
                        && row.evidence.left.group_id != row.evidence.right.group_id;
                    let state = match row.state.as_str() {
                        "confirm" if conflict => "분리 결정과 충돌 · 묶음 제외",
                        "confirm" => "같은 작품으로 확인",
                        "falsePositive" => "다른 작품으로 제외",
                        "split" => "분리됨",
                        _ => "검토 대기",
                    };
                    rows.push(ReviewPair {
                        a: title(row.evidence.left),
                        b: title(row.evidence.right),
                        left: row.left_anchor.into(),
                        right: row.right_anchor.into(),
                        ticket: row.review_token.into(),
                        state: row.state.into(),
                        status: state.into(),
                        reason: row.evidence.reason.into(),
                        allowed: row.actionable,
                    });
                }
                // Keep the decision and its evidence under the pointer. The
                // service places newly decided pairs after the pending queue.
                if let Some((left, right)) = anchors {
                    if let Some(saved) = rows
                        .iter()
                        .position(|row| row.left.as_str() == left && row.right.as_str() == right)
                    {
                        let pair = rows.remove(saved);
                        rows.insert(rows.len().min(index as usize), pair);
                    }
                }
                let pending = rows.iter().filter(|row| row.state == "pending").count();
                ui.set_review_summary(
                    format!("검토 대기 {}쌍 · 결정 {}쌍", pending, rows.len() - pending).into(),
                );
                ui.set_review_rows(ModelRc::new(VecModel::from(rows)));
                if saved {
                    ui.set_review_message("결정 저장 완료".into());
                }
            },
        );
    });
}
