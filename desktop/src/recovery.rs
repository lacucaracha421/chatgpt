//! Collection trash uses the desktop authority, including the original revision.
//! Video scans are opt-in. Keep the controller alive while a scan has work left.
use crate::{home_notes::Editor, AssetActions, Recovery, RecoveryRow, Similarity, TrashHub, Trial};
use serde_json::Value;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

#[cfg(windows)]
#[path = "comparison.rs"]
mod comparison;

type Pixels = SharedPixelBuffer<Rgb8Pixel>;
type Result<T> = std::result::Result<T, &'static str>;
#[derive(Default)]
struct Row {
    key: String,
    title: String,
    detail: String,
    pending: bool,
    cover: Option<Pixels>,
}
#[derive(Default)]
struct Data {
    items: Vec<Row>,
    status: String,
    active: bool,
    resume: bool,
    scan: String,
    review: String,
    page: Value,
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

#[cfg(feature = "home-account")]
fn works(editor: &Editor, previous: Option<(Value, usize)>) -> Result<Data> {
    let mut page = if let Some((mut snapshot, i)) = previous {
        let v = &snapshot["items"][i];
        let stale = "목록이 바뀌었어요. 다시 불러와 주세요.";
        if v["restorePending"] == true {
            return Err(stale);
        }
        editor.inner.queue_restore_work(
            text(v, "workId"),
            v["entityRevision"].as_i64().ok_or(stale)?,
            text(&snapshot, "libraryId"),
            snapshot["epoch"].as_i64().ok_or(stale)?,
        )?;
        snapshot["items"][i]["restorePending"] = Value::Bool(true);
        snapshot
    } else {
        editor.inner.trashed_works()?
    };
    let mut items = Vec::new();
    for v in page["items"]
        .as_array()
        .ok_or("컬렉션 목록을 읽을 수 없어요.")?
    {
        let key = text(v, "workId");
        let kind = match text(v, "type") {
            "game" => "게임",
            "movie" => "영화",
            "manga" => "만화",
            _ => "영상",
        };
        let date = |k: &str| text(v, k).get(..10).unwrap_or("—").replace('-', ".");
        let cover = editor.inner.trashed_cover(key).and_then(|b| {
            let rgb = image::load_from_memory(&b)
                .ok()?
                .thumbnail(108, 144)
                .into_rgb8();
            Some(SharedPixelBuffer::clone_from_slice(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
            ))
        });
        items.push(Row {
            key: key.into(),
            title: text(v, "name").into(),
            detail: format!(
                "{kind}   ·   {} 삭제   ·   {} 영구 삭제 예정",
                date("trashedAt"),
                date("purgeAt")
            ),
            pending: v["restorePending"] == true,
            cover,
        });
    }
    let status = if items.iter().any(|v| v.pending) {
        "복원 요청은 컬렉션 동기화 후 반영돼요."
    } else {
        ""
    };
    Ok(Data {
        items,
        page: page.take(),
        status: status.into(),
        ..Default::default()
    })
}

#[cfg(feature = "home-account")]
fn videos(
    root: &Path,
    editor: &Editor,
    op: &str,
    id: &str,
    selection: Vec<String>,
) -> Result<Data> {
    let page = editor.inner.video_comparison(op, id, selection)?;
    let scan = &page["scan"];
    let pair = &page["pair"];
    let state = text(scan, "state");
    let mut status = if scan.is_null() {
        String::new()
    } else {
        let label = match state {
            "completed" => "분석 완료",
            "running" | "queued" => "분석 중",
            "paused" => "일시 중지",
            "failed" => "분석 실패",
            _ => "분석 중지",
        };
        format!(
            "{label}   {}/{}개   ·   실패 {}   건너뜀 {}",
            scan["completed"], scan["total"], scan["failed"], scan["skipped"]
        )
    };
    let mut items = Vec::new();
    if !pair.is_null() {
        let evidence = &pair["evidence"];
        status.push_str(&format!(
            "    ·    검토 {}쌍    ·    일치 {}/{}프레임    ·    구간 {:.0}%    ·    유효 {}프레임",
            page["count"],
            evidence["matchedFrames"],
            evidence["attemptedFrames"],
            evidence["matchingSpanPermille"]
                .as_f64()
                .unwrap_or_default()
                / 10.,
            evidence["validFrames"]
        ));
        for k in ["left", "right"] {
            let key = text(pair, k);
            let item = crate::library::refresh_gallery(root, key, false)
                .ok()
                .flatten()
                .filter(|it| it.duration_ms.is_some())
                .ok_or("비교할 영상을 확인할 수 없어요.")?;
            let detail = format!(
                "{} × {}   ·   {}   ·   {}",
                item.width,
                item.height,
                crate::details::duration(item.duration_ms.unwrap_or_default()),
                crate::details::size(item.byte_size)
            );
            let title = item.title.clone();
            let cover =
                crate::loader::decode(None, &crate::layout::Images::catalog(vec![item]), 0, false)
                    .ok();
            items.push(Row {
                key: key.into(),
                title,
                detail,
                pending: false,
                cover,
            });
        }
    }
    Ok(Data {
        items,
        status,
        active: matches!(state, "queued" | "running"),
        resume: matches!(state, "failed" | "cancelled" | "paused"),
        scan: text(scan, "id").into(),
        review: text(pair, "id").into(),
        ..Default::default()
    })
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
    held: Rc<RefCell<Option<Arc<Editor>>>>,
) {
    let weak = app.as_weak();
    app.global::<Similarity>()
        .on_updated(move || weak.unwrap().invoke_cleanup_changed());
    let weak = app.as_weak();
    app.global::<TrashHub>()
        .on_updated(move || weak.unwrap().invoke_cleanup_changed());
    let ui = app.global::<Recovery>();
    #[cfg(windows)]
    comparison::attach(app, root.clone());
    ui.on_videos(|indices, durations| {
        indices
            .iter()
            .filter(|i| {
                durations
                    .row_data(*i as usize)
                    .is_some_and(|s| !s.is_empty())
            })
            .count() as i32
    });
    let (weak, dir) = (app.as_weak(), root.clone());
    ui.on_play(move |id| {
        let app = weak.unwrap();
        if app.get_cleanup_page() != 2
            || app.get_private_mode()
            || app.get_safe_only()
            || app.get_drop_open()
            || !app
                .global::<Recovery>()
                .get_rows()
                .iter()
                .any(|r| r.key == id)
        {
            return;
        }
        let Some(path) = dir.clone() else { return };
        let weak = app.as_weak();
        let id = id.to_string();
        std::thread::spawn(move || {
            let Some((path, guard)) = crate::library::refresh_gallery(&path, &id, false)
                .ok()
                .flatten()
                .and_then(|r| r.video_file())
            else {
                return;
            };
            let _ = weak.upgrade_in_event_loop(move |app| {
                let _guard = guard;
                if app.get_cleanup_page() == 2
                    && !app.get_private_mode()
                    && !app.get_safe_only()
                    && !app.get_drop_open()
                    && app
                        .global::<Recovery>()
                        .get_rows()
                        .iter()
                        .any(|r| r.key.as_str() == id)
                {
                    app.global::<Recovery>().invoke_stop_pair();
                    crate::drop_preview::show(&app, path);
                }
            });
        });
    });
    let generation = Rc::new(Cell::new(0usize));
    let snapshot = Rc::new(RefCell::new(Data::default()));

    let (weak, version, old) = (app.as_weak(), generation.clone(), snapshot.clone());
    ui.on_leave(move || {
        version.set(version.get() + 1);
        old.take();
        weak.unwrap().global::<Recovery>().invoke_stop_pair();
        let app = weak.unwrap();
        let ui = app.global::<Recovery>();
        ui.set_rows(Default::default());
        ui.set_status(Default::default());
        ui.set_error(Default::default());
        ui.set_loading(false);
        ui.set_running(false);
        ui.set_resumable(false);
        ui.set_confirm(Default::default());
    });
    let weak = app.as_weak();
    ui.on_run(move |op, index| {
        let app = weak.unwrap();
        let ui = app.global::<Recovery>();
        let page = app.get_cleanup_page();
        let Some(root) = root.clone() else {
            return;
        };
        if !matches!(page, 2 | 4)
            || app.get_private_mode()
            || app.get_safe_only()
            || ui.get_busy()
            || ui.get_loading()
        {
            return;
        }
        if !app.get_allow_asset_edit() {
            ui.set_error("편집 가능한 라이브러리에서 열어 주세요.".into());
            return;
        }
        let mut selected = Vec::new();
        let state = snapshot.borrow();
        let mut prior = None;
        let action = op.to_string();
        let mut id = String::new();
        let decision = matches!(
            op.as_str(),
            "keep_left" | "keep_right" | "not_similar" | "keep_both"
        );
        if page == 4 && op == "restore" {
            if !state.items.get(index as usize).is_some_and(|r| !r.pending) {
                return;
            }
            prior = Some((state.page.clone(), index as usize));
        } else if page == 2 {
            if op == "start" {
                let lengths = app.get_video_lengths();
                let actions = app.global::<AssetActions>();
                selected = app
                    .get_marked_indices()
                    .iter()
                    .filter(|i| lengths.row_data(*i as usize).is_some_and(|s| !s.is_empty()))
                    .map(|i| actions.invoke_asset_id(i).to_string())
                    .collect();
                if selected.len() != app.get_marked_indices().row_count()
                    || !(2..=100).contains(&selected.len())
                {
                    return;
                }
            } else if decision {
                if state.review.is_empty()
                    || (matches!(op.as_str(), "keep_left" | "keep_right") && ui.get_confirm() != op)
                {
                    return;
                }
                id = state.review.clone();
            } else if op == "resume" || op == "cancel" {
                id = state.scan.clone();
            } else if op != "load" {
                return;
            }
        } else if op != "load" {
            return;
        }
        drop(state);
        ui.invoke_stop_pair();
        let current = writer();
        let keep_scan = held.borrow().is_some() || matches!(action.as_str(), "start" | "resume");
        let ticket = generation.get() + 1;
        generation.set(ticket);
        ui.set_loading(true);
        ui.set_busy(op != "load");
        ui.set_error(Default::default());
        let (send, recv) =
            futures_channel::oneshot::channel::<(Result<Data>, Option<Arc<Editor>>)>();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let reply = match crate::asset_actions::editing::editor(Some(root.clone()), current) {
                Ok(editor) => {
                    let result = if page == 4 {
                        works(&editor, prior)
                    } else {
                        videos(&root, &editor, &action, &id, selected)
                    };
                    let active =
                        page == 2 && result.as_ref().map(|r| r.active).unwrap_or(keep_scan);
                    (result, active.then_some(editor))
                }
                Err(message) => (Err(message), None),
            };
            #[cfg(not(feature = "home-account"))]
            let reply = {
                let _ = (root, action, id, prior, selected, current);
                (Err("읽기 전용이에요."), None)
            };
            let _ = send.send(reply);
        });
        let (weak, generation, snapshot, held) = (
            app.as_weak(),
            generation.clone(),
            snapshot.clone(),
            held.clone(),
        );
        slint::spawn_local(async move {
            let (result, editor) = recv
                .await
                .unwrap_or((Err("작업을 완료하지 못했어요."), None));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Recovery>();
            if page == 2 && (generation.get() == ticket || op == "start" || op == "resume") {
                held.replace(editor);
            }
            if op != "load" {
                ui.set_busy(false);
            }
            if decision && result.is_ok() {
                app.invoke_cleanup_changed();
            }
            if generation.get() != ticket
                || page != app.get_cleanup_page()
                || app.get_private_mode()
                || app.get_safe_only()
            {
                return;
            }
            ui.set_loading(false);
            ui.set_confirm(Default::default());
            match result {
                Ok(mut data) => {
                    ui.set_running(data.active);
                    ui.set_resumable(data.resume);
                    ui.set_status(data.status.as_str().into());
                    ui.set_rows(ModelRc::new(VecModel::from(
                        data.items
                            .iter_mut()
                            .map(|item| RecoveryRow {
                                key: item.key.as_str().into(),
                                title: item.title.as_str().into(),
                                detail: item.detail.as_str().into(),
                                pending: item.pending,
                                cover: item.cover.take().map(Image::from_rgb8).unwrap_or_default(),
                            })
                            .collect::<Vec<_>>(),
                    )));
                    snapshot.replace(data);
                }
                Err(message) => {
                    ui.set_running(false);
                    ui.set_error(message.into());
                }
            }
        })
        .unwrap();
    });
}
