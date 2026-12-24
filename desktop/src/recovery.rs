//! Collection trash uses the desktop authority, including the original revision.
use crate::{home_notes::Editor, Recovery, RecoveryRow, Similarity, TrashHub, Trial};
use serde_json::Value;
use slint::{ComponentHandle, Image, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
};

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
    page: Value,
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}

#[cfg(feature = "home-account")]
fn works(editor: &Editor, previous: Option<(Value, usize)>) -> Result<Data> {
    let mut page = if let Some((mut snapshot, i)) = previous {
        let v = &snapshot["items"][i];
        let stale = "목록 변경 · 새로고침 필요";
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
        .ok_or("컬렉션 목록 불러오기 실패")?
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
        "복원 요청은 컬렉션 동기화 후 반영됩니다."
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

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let weak = app.as_weak();
    app.global::<Similarity>()
        .on_updated(move || weak.unwrap().invoke_cleanup_changed());
    let weak = app.as_weak();
    app.global::<TrashHub>()
        .on_updated(move || weak.unwrap().invoke_cleanup_changed());
    let ui = app.global::<Recovery>();
    let generation = Rc::new(Cell::new(0usize));
    let snapshot = Rc::new(RefCell::new(Data::default()));

    let (weak, version, old) = (app.as_weak(), generation.clone(), snapshot.clone());
    ui.on_leave(move || {
        version.set(version.get() + 1);
        old.take();
        let app = weak.unwrap();
        let ui = app.global::<Recovery>();
        ui.set_rows(Default::default());
        ui.set_status(Default::default());
        ui.set_error(Default::default());
        ui.set_loading(false);
    });
    let weak = app.as_weak();
    ui.on_run(move |op, index| {
        let app = weak.unwrap();
        let ui = app.global::<Recovery>();
        let Some(root) = root.clone() else {
            return;
        };
        if app.get_cleanup_page() != 4
            || app.get_private_mode()
            || app.get_safe_only()
            || ui.get_busy()
            || ui.get_loading()
        {
            return;
        }
        if !app.get_allow_asset_edit() {
            ui.set_error("편집 가능한 라이브러리에서 열기 필요".into());
            return;
        }
        let state = snapshot.borrow();
        let mut prior = None;
        if op == "restore" {
            if !state.items.get(index as usize).is_some_and(|r| !r.pending) {
                return;
            }
            prior = Some((state.page.clone(), index as usize));
        } else if op != "load" {
            return;
        }
        drop(state);
        let current = writer();
        let ticket = generation.get() + 1;
        generation.set(ticket);
        ui.set_loading(true);
        ui.set_busy(op != "load");
        ui.set_error(Default::default());
        let (send, recv) = futures_channel::oneshot::channel::<Result<Data>>();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let reply = match crate::asset_actions::editing::editor(Some(root.clone()), current) {
                Ok(editor) => works(&editor, prior),
                Err(message) => Err(message),
            };
            #[cfg(not(feature = "home-account"))]
            let reply = {
                let _ = (root, prior, current);
                Err("읽기 전용")
            };
            let _ = send.send(reply);
        });
        let (weak, generation, snapshot) =
            (app.as_weak(), generation.clone(), snapshot.clone());
        slint::spawn_local(async move {
            let result = recv.await.unwrap_or(Err("작업 실패"));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Recovery>();
            if op != "load" {
                ui.set_busy(false);
            }
            if generation.get() != ticket
                || app.get_cleanup_page() != 4
                || app.get_private_mode()
                || app.get_safe_only()
            {
                return;
            }
            ui.set_loading(false);
            match result {
                Ok(mut data) => {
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
                    ui.set_error(message.into());
                }
            }
        })
        .unwrap();
    });
}
