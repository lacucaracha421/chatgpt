//! Keep the preview and the chosen destinations bound to one open menu.
use super::{clear, Library, Management, Trial};
use crate::SeriesHub;
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{cell::RefCell, rc::Rc, time::Duration};

type Shared = Rc<RefCell<Draft>>;
#[derive(Default)]
struct Draft {
    data: Value,
    series: Value,
    target: Value,
    moves: Vec<Value>,
    summary: Value,
    row: usize,
    pending: Option<Value>,
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn model<T: 'static + Clone>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}
pub(super) fn reset(m: &Management) {
    m.set_convert_version(m.get_convert_version() + 1);
    m.set_converting(false);
    m.set_convert_ready(false);
    m.set_convert_rows(Default::default());
    m.set_photos(Default::default());
    m.set_picking(Default::default());
    m.set_summary(Default::default());
    m.set_cover(-1);
    m.set_photo_page(0);
    m.set_photo_count(0);
    m.set_recursive(false);
    m.set_cleanup(true);
    m.set_child_name(Default::default());
    m.set_destination(Default::default());
    m.set_link(Default::default());
    m.set_allow_child(false);
}

pub(super) fn menu(app: &Trial, id: &str, skip: bool) {
    let m = app.global::<Management>();
    let mut path = vec![];
    if !skip && !app.get_safe_only() {
        for f in app.get_folders().iter() {
            path.truncate(f.depth as usize);
            if f.id == id {
                if !f.originals {
                    path.push(f);
                } else {
                    path.clear();
                }
                break;
            }
            path.push(f);
        }
    }
    let plain = path
        .last()
        .is_some_and(|f| f.id == id && !f.series && f.depth > 0 && !f.container)
        && !path.iter().any(|f| f.originals);
    m.set_can_character(plain);
    m.set_can_group(plain && path.iter().any(|f| f.series));
    m.set_can_container(path.last().is_some_and(|f| f.id == id && f.depth == 0));
}

impl Draft {
    fn present(&self, m: &Management) {
        m.set_picking(Default::default());
        m.set_convert_rows(Default::default());
        m.set_allow_child(!self.data["parent"].is_null());
        match m.get_op().as_str() {
            "organize-group" => {
                let p = &self.data;
                let text=format!("{}   ›   {}  {}\n\n캐릭터 유지  {}개   ·   그룹의 미등록으로  {}개\n{}\n정리 후 기존 폴더를 삭제해요. 원본 파일은 유지해요.",
     field(p,"seriesName"),field(p,"groupName"),if p["groupId"].is_string(){"그룹 사용"}else{"그룹 만들기"},
     p["characterAssetCount"],p["unassignedAssetCount"],if p["otherAssetCount"]!=0{format!("나머지 {}개는 {} 폴더로 옮겨요.",p["otherAssetCount"],field(p,"parentName"))}else{String::new()});
                m.set_summary(text.into());
                m.set_problem(field(p, "refusal").into());
                m.set_convert_ready(p["refusal"].is_null() && p["token"].is_string());
            }
            "make-character" => {
                let count = self.data["snapshot"]["count"].as_u64().unwrap_or_default();
                m.set_destination(field(&self.series, "name").into());
                m.set_link(field(&self.target, "name").into());
                m.set_summary(
                    format!(
                        "연결 예정 {count}개  ·  원본 파일과 다른 캐릭터 연결 유지{}",
                        if self.series["child"] == true {
                            "  ·  선택 시리즈로 이동"
                        } else {
                            ""
                        }
                    )
                    .into(),
                );
                m.set_convert_ready(count > 0 && self.series["id"].is_string());
            }
            "container" => {
                let mut lines = vec![];
                for (i, t) in items(&self.data["targets"]).iter().enumerate() {
                    let dest = field(&self.moves[i], "name");
                    let loss = items(&self.summary["referenceLosses"])
                        .iter()
                        .find(|l| l["targetId"] == t["id"]);
                    let warning = loss
                        .map(|l| {
                            format!(
                                "   ·   레퍼런스 {}장 {}",
                                l["ineligibleCount"],
                                if l["losesReady"] == true {
                                    "제외로 자동 인식 중단"
                                } else {
                                    "미사용"
                                }
                            )
                        })
                        .unwrap_or_default();
                    lines.push(
                        format!(
                            "{}    →    {}{}",
                            field(t, "name"),
                            if dest.is_empty() {
                                "시리즈 고르기"
                            } else {
                                dest
                            },
                            warning
                        )
                        .into(),
                    );
                }
                m.set_convert_rows(model(lines));
                let summary = if self.summary.is_null() {
                    if self.moves.is_empty() {
                        "시리즈 등록을 해제하고 분류함으로 바꿔요. 원본 파일은 유지해요.".to_owned()
                    } else {
                        "분류함으로 전환하려면 각 캐릭터를 옮길 하위 시리즈를 골라 주세요.".into()
                    }
                } else {
                    let losses = items(&self.summary["referenceLosses"]);
                    format!(
                        "공유 이미지 {}장 중 기존 폴더에 {}장 유지\n{}",
                        self.summary["sharedCount"],
                        self.summary["keptInFolderCount"],
                        if losses.is_empty() {
                            "레퍼런스 전부 유지".to_string()
                        } else {
                            format!("{}명 레퍼런스 일부 제외 · 공유 캐릭터는 같은 하위 시리즈로 옮기는 게 좋아요.",losses.len())
                        }
                    )
                };
                m.set_summary(summary.into());
                m.set_convert_ready(self.moves.is_empty() || !self.summary.is_null());
            }
            _ => {}
        }
    }
    fn targets(&self) -> impl Iterator<Item = &Value> {
        items(&self.data["targets"])
            .iter()
            .filter(move |t| t["series"] == self.series["id"])
    }
    fn pick(&mut self, m: &Management, kind: &str, index: usize) {
        let rows: Vec<SharedString> = if kind == "link" {
            std::iter::once("새 캐릭터".into())
                .chain(self.targets().map(|v| field(v, "name").into()))
                .collect()
        } else {
            self.row = index;
            items(&self.data["destinations"])
                .iter()
                .map(|v| field(v, "name").into())
                .collect()
        };
        m.set_picking(kind.into());
        m.set_child_name(Default::default());
        m.set_convert_rows(model(rows));
    }
}

fn photos(root: Option<std::path::PathBuf>, m: &Management, d: &Draft, page: i32) {
    let all = items(&d.data["photos"]);
    let start = page.max(0) as usize * 12;
    if start > all.len() {
        return;
    }
    m.set_photo_count(all.len() as i32);
    m.set_photo_page(page.max(0));
    let keys = all
        .iter()
        .skip(start)
        .take(12)
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect::<Vec<_>>();
    let model = model(vec![slint::Image::default(); keys.len()]);
    m.set_photos(model.clone());
    let Some(path) = root else {
        return;
    };
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let photos = keys
            .into_iter()
            .enumerate()
            .filter_map(|(i, id)| {
                let item = crate::library::refresh(&path, &id).ok()??;
                let source = crate::layout::Images::catalog(vec![item]);
                Some((i, crate::loader::decode(None, &source, 0, false).ok()?))
            })
            .collect::<Vec<_>>();
        let _ = tx.send(photos);
    });
    slint::spawn_local(async move {
        if let Ok(photos) = rx.await {
            for (i, image) in photos {
                model.set_row_data(i, slint::Image::from_rgb8(image));
            }
        }
    })
    .unwrap();
}

fn open_result(app: &Trial, out: Value, n: u8) {
    let series = field(&out, "seriesId");
    let hub = app.global::<SeriesHub>();
    if app.get_private_mode()
        || app.get_folder_id() != series
        || app.get_current() >= 0
        || app.get_home_open()
        || !hub.get_dialog().is_empty()
    {
        return;
    }
    if app.get_loading() || app.get_series_loading() {
        if n < 100 {
            let weak = app.as_weak();
            Timer::single_shot(Duration::from_millis(45), move || {
                if let Some(app) = weak.upgrade() {
                    open_result(&app, out, n + 1)
                }
            });
        }
        return;
    }
    if let Some(id) = out["id"].as_str() {
        if hub.get_current().id != id {
            hub.invoke_select("character".into(), id.into());
            if out["recommend"] == true && n < 100 && hub.get_current().id == id {
                open_result(app, out, n + 1);
            }
        } else if out["recommend"] == true {
            hub.invoke_edit(hub.get_current());
            hub.invoke_submit("recommend-preview".into(), id.into(), "".into());
        }
    } else if let Some(id) = out["groupId"].as_str() {
        hub.invoke_select("group".into(), id.into());
    }
}

fn done(app: &Trial, state: Shared, out: Value) {
    let m = app.global::<Management>();
    let folder = m.get_subject();
    clear(app);
    app.set_folders_ready(false);
    app.invoke_request_counts();
    if app.get_private_mode() || app.get_loading() {
        app.set_pending_refresh(true);
        return;
    }
    let rows = app.get_folders();
    if let Some(series) = out["seriesId"].as_str() {
        let name = rows
            .iter()
            .find(|r| r.id == series)
            .map(|r| r.name)
            .unwrap_or_else(|| field(&out, "destination").into());
        let same =
            app.get_area() == 0 && app.get_folder_id() == series && app.get_series_id() == series;
        app.set_series_id(series.into());
        state.borrow_mut().pending = Some(out);
        if same {
            app.invoke_reload_assets();
        } else {
            app.invoke_request_folders();
            app.invoke_visit(2, app.get_series_id(), name);
        }
    } else {
        if let Some((i, mut row)) = rows.iter().enumerate().find(|(_, f)| f.id == folder) {
            row.series = false;
            row.container = true;
            rows.set_row_data(i, row);
        }
        if app.get_series_id() == folder {
            app.set_series_id(Default::default());
        }
        app.invoke_reload_assets();
    }
}

fn request(app: &Trial, db: Rc<Library>, state: Shared, op: &'static str, data: Value) {
    let m = app.global::<Management>();
    let write = op.starts_with("apply-") || op == "child";
    let version = m.get_convert_version() + 1;
    m.set_convert_version(version);
    m.set_converting(true);
    m.set_saving(write);
    m.set_problem(Default::default());
    let id = m.get_subject().to_string();
    let name = m.get_name().to_string();
    let root = db.root.clone();
    db.write::<Value>(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            {
                if op == "apply-moves" && items(&data["moves"]).is_empty() {
                    editor
                        .inner
                        .manage_asset_tree(false, "container", &id, &name, "", "")?;
                    return Ok(json!({}));
                }
                if op == "child" {
                    let parent = &data["parent"];
                    let child = editor.inner.create_child_series(
                        field(parent, "id"),
                        field(parent, "name"),
                        field(&data, "name"),
                    )?;
                    Ok(json!({"id":child,"name":data["name"],"child":true}))
                } else {
                    editor.inner.folder_conversion(&id, &name, op, data)
                }
            }
            #[cfg(not(feature = "home-account"))]
            {
                let _ = (editor, id, name, data);
                Err("읽기 전용이에요.")
            }
        },
        move |app, response| {
            let m = app.global::<Management>();
            if write {
                m.set_saving(false);
            }
            if m.get_convert_version() != version || app.get_private_mode() {
                if write && response.is_ok() {
                    app.set_folders_ready(false);
                    app.set_pending_refresh(true);
                }
                return;
            }
            m.set_converting(false);
            let mut value = match response {
                Ok(v) => v,
                Err(e) => {
                    m.set_problem(e.into());
                    return;
                }
            };
            if op.starts_with("apply-") {
                value["destination"] = m.get_destination().to_string().into();
                done(&app, state, value);
                return;
            }
            let mut d = state.borrow_mut();
            match op {
                "child" => {
                    let Some(list) = d.data["destinations"].as_array_mut() else {
                        return;
                    };
                    list.push(value);
                    let i = list.len() - 1;
                    drop(d);
                    app.set_folders_ready(false);
                    app.invoke_request_counts();
                    app.invoke_request_folders();
                    m.invoke_convert("choose".into(), i as i32);
                    return;
                }
                "preview-moves" => d.summary = value,
                "container" => {
                    d.moves = items(&value["targets"])
                        .iter()
                        .map(|t| json!({"targetId":t["id"]}))
                        .collect();
                    d.data = value;
                }
                "make-character" => {
                    let choices = items(&value["destinations"]);
                    d.series = choices
                        .iter()
                        .find(|v| v["id"] == d.series["id"])
                        .or_else(|| choices.get(1))
                        .or_else(|| choices.first())
                        .cloned()
                        .unwrap_or_default();
                    d.target = items(&value["targets"])
                        .iter()
                        .find(|t| t["id"] == d.target["id"] && t["series"] == d.series["id"])
                        .cloned()
                        .unwrap_or_default();
                    d.data = value;
                    photos(root, &m, &d, 0);
                }
                _ => d.data = value,
            }
            d.present(&m);
        },
    );
}

pub(super) fn attach(app: &Trial, db: Rc<Library>) {
    let weak = app.as_weak();
    let state = Shared::default();
    app.global::<Management>().on_convert(move |action, index| {
        handle(&weak.unwrap(), db.clone(), state.clone(), &action, index);
    });
}

fn handle(app: &Trial, db: Rc<Library>, state: Shared, action: &str, index: i32) {
    let m = app.global::<Management>();
    let mut d = state.borrow_mut();
    if action == "arrived" {
        if let Some(out) = d.pending.take() {
            let weak = app.as_weak();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(app) = weak.upgrade() {
                    open_result(&app, out, 0)
                }
            });
        }
        return;
    }
    if action == "discard" {
        *d = Draft::default();
        return;
    }
    if app.get_private_mode()
        || app.get_safe_only()
        || m.get_saving()
        || m.get_converting()
        || !app.get_allow_asset_edit()
    {
        return;
    }
    let i = index as usize;
    let op = m.get_op();
    let args = match action {
        "organize-group" | "make-character" | "container" | "retry" => {
            *d = Draft::default();
            reset(&m);
            m.set_value(m.get_name());
            let command = match op.as_str() {
                "organize-group" if m.get_can_group() => "organize-group",
                "make-character" if m.get_can_character() => "make-character",
                "container" if m.get_can_container() => "container",
                _ => return,
            };
            (command, Value::Null)
        }
        "recursive" => {
            m.set_recursive(!m.get_recursive());
            m.set_cover(-1);
            m.set_convert_ready(false);
            m.set_photos(Default::default());
            ("make-character", json!({"recursive":m.get_recursive()}))
        }
        "page" => {
            photos(db.root.clone(), &m, &d, index);
            return;
        }
        "link" | "destination" => {
            d.pick(&m, action, i);
            return;
        }
        "back" => {
            m.set_problem(Default::default());
            d.present(&m);
            return;
        }
        "child" => {
            if m.get_child_name().trim().is_empty() || !m.get_allow_child() {
                return;
            }
            (
                "child",
                json!({"parent":d.data["parent"],"name":m.get_child_name().trim()}),
            )
        }
        "choose" => {
            m.set_problem(Default::default());
            if m.get_picking() == "link" {
                let selected = if i == 0 {
                    Value::Null
                } else {
                    d.targets().nth(i - 1).cloned().unwrap_or_default()
                };
                d.target = selected;
                d.present(&m);
                return;
            }
            let Some(row) = items(&d.data["destinations"]).get(i).cloned() else {
                return;
            };
            if op == "make-character" {
                d.series = row;
                d.target = Value::Null;
                d.present(&m);
                return;
            }
            let slot = d.row;
            let Some(entry) = d.moves.get_mut(slot) else {
                return;
            };
            entry["destinationId"] = row["id"].clone();
            entry["name"] = row["name"].clone();
            d.summary = Value::Null;
            d.present(&m);
            if d.moves.iter().any(|v| !v["destinationId"].is_string()) {
                return;
            }
            ("preview-moves", json!({"moves":d.moves}))
        }
        "save" if m.get_convert_ready() && m.get_picking().is_empty() => match op.as_str() {
            "make-character" => {
                if d.target.is_null() && m.get_value().trim().is_empty() {
                    m.set_problem("캐릭터 이름을 입력해 주세요.".into());
                    return;
                }
                let thumb = if d.target.is_null() {
                    items(&d.data["photos"]).get(m.get_cover() as usize)
                } else {
                    None
                };
                let request = json!({"folderId":m.get_subject().as_str(),"seriesId":d.series["id"],
          "recursive":m.get_recursive(),"cleanupFolder":m.get_cleanup(),
          "expectedCount":d.data["snapshot"]["count"],"expectedAssetFingerprint":d.data["snapshot"]["fingerprint"],
          "targetId":d.target["id"],"expectedFingerprint":d.target["fingerprint"],"displayName":m.get_value().trim(),
          "thumbnailId":thumb,"referenceIds":[]});
                ("apply-character", request)
            }
            "organize-group" => ("apply-group", d.data["token"].clone()),
            "container" => ("apply-moves", json!({"moves":d.moves,"summary":d.summary})),
            _ => return,
        },
        _ => return,
    };
    drop(d);
    request(app, db, state, args.0, args.1);
}
