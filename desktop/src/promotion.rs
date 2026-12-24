//! Native creation dialog for selections, empty characters and Extras promotion.
use crate::{home_notes::Editor, Promotion, PromotionTile, Trial};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, OnceLock},
};

pub fn tag_name(tag: &str) -> (String, bool) {
    if tag.is_empty() {
        return (String::new(), true);
    }
    static NAMES: OnceLock<Value> = OnceLock::new();
    let entry = &NAMES.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../_tools/app/src/characters/taggerNamesKo.json"
        ))
        .unwrap_or_default()
    })[tag];
    if let Some(name) = entry["ko"].as_str().filter(|s| !s.is_empty()) {
        return (name.to_owned(), entry["sure"] == true);
    }
    static MODELS: OnceLock<Value> = OnceLock::new();
    let index = MODELS.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../_tools/app/src/characters/modelNamesKo.json"
        ))
        .unwrap_or_default()
    });
    if let Some(name) = index["names"][tag].as_str() {
        return (name.to_owned(), false);
    }
    let bare = tag
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once("_("))
        .filter(|(_, suffix)| !suffix.contains(')'))
        .map_or(tag, |(name, _)| name);
    let name = bare.replace('_', " ");
    (
        if name.trim().is_empty() {
            tag
        } else {
            name.trim()
        }
        .to_owned(),
        false,
    )
}

mod draft;
use draft::{list, text, Draft, MAXIMUM, MINIMUM};

pub fn create(
    app: &Trial,
    series: String,
    group: String,
    ids: Vec<String>,
    name: String,
    child: String,
    replacement: Value,
) {
    app.global::<Promotion>().invoke_begin(
        series.into(),
        group.into(),
        model(ids.into_iter().map(Into::into).collect()),
        name.into(),
        child.into(),
        replacement.to_string().into(),
    );
}

struct Dialog {
    writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
    root: Option<PathBuf>,
    draft: RefCell<Draft>,
    version: Cell<u64>,
}

fn allowed(app: &Trial) -> bool {
    app.get_allow_asset_edit() && !app.get_private_mode() && !app.get_safe_only()
}

type Pixels = slint::SharedPixelBuffer<slint::Rgb8Pixel>;
pub(crate) fn thumb(root: &Path, id: &str, full: bool) -> Option<Pixels> {
    let item = crate::library::refresh(root, id).ok()??;
    let decode = |original| image::load_from_memory(&item.bytes(original).ok()?).ok();
    let picture = if full {
        decode(true).or_else(|| decode(false))?
    } else {
        decode(false)?
    };
    let size = if full { 1280 } else { 360 };
    let rgb = picture.thumbnail(size, size).into_rgb8();
    Some(slint::SharedPixelBuffer::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

impl Dialog {
    fn clear(&self, app: &Trial) {
        self.version.set(self.version.get() + 1);
        self.draft.take();
        let ui = app.global::<Promotion>();
        ui.set_open(false);
        ui.set_correction(Default::default());
        ui.set_tiles(Default::default());
        ui.set_pool(Default::default());
        ui.set_groups(Default::default());
        ui.set_series(Default::default());
        ui.set_existing(Default::default());
        ui.set_layer(Default::default());
        ui.set_new_group(Default::default());
        ui.set_group_input(Default::default());
        ui.set_name(Default::default());
        ui.set_description(Default::default());
        ui.set_description_input(Default::default());
        ui.set_recognize(true);
        ui.set_editing(false);
        ui.set_leaving(false);
        ui.set_added(0);
        ui.set_removed(0);
        ui.set_problem(Default::default());
        ui.set_notice(Default::default());
        ui.set_busy(false);
        ui.set_done(false);
        ui.set_group_index(0);
        ui.set_recognition(false);
        ui.set_moved(0);
        ui.set_ready(false);
        ui.set_count(0);
        ui.set_replacing_count(0);
        ui.set_cover(-1);
        ui.set_reference_count(0);
        ui.set_auto_refresh(false);
        ui.set_zoom_image(Default::default());
        ui.set_boxes(Default::default());
        ui.set_zoom(-1);
        ui.set_series_name(Default::default());
    }

    fn begin(self: &Rc<Self>, app: &Trial, mut draft: Draft, name: String, uncertain: bool) {
        let ui = app.global::<Promotion>();
        if !allowed(app)
            || ui.get_saving()
            || ui.get_open()
            || draft.series.is_empty()
            || (draft.ids.len() > 200 && draft.tag.is_empty())
        {
            return;
        }
        self.clear(app);
        draft.session = app.get_session();
        let data = draft.context();
        ui.set_replacing(text(&draft.replacement, "name").into());
        ui.set_extras(!draft.source.is_empty());
        ui.set_editing(!draft.edit_id.is_empty());
        ui.set_suggestion(!draft.tag.is_empty());
        self.draft.replace(draft);
        ui.set_name(name.into());
        ui.set_uncertain(uncertain);
        ui.set_open(true);
        self.query(
            app,
            if ui.get_editing() {
                "edit-draft"
            } else {
                "creation"
            },
            data,
        );
    }

    fn load(self: &Rc<Self>, app: &Trial, first: i32, end: i32, pool: bool) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let ui = app.global::<Promotion>();
        if !allowed(app) || !ui.get_open() || ui.get_done() {
            return;
        }
        let mut draft = self.draft.borrow_mut();
        let mut items = vec![];
        let tiles = if pool { ui.get_pool() } else { ui.get_tiles() };
        for i in first.max(0) as usize..(end.max(0) as usize).min(tiles.row_count()) {
            if tiles.row_data(i).is_some_and(|t| t.photo.size().width > 0) {
                continue;
            }
            let id = if pool {
                draft.pool.get(i)
            } else {
                draft.ids.get(i)
            };
            if let Some(id) = id.cloned() {
                let key = format!("{pool}:{id}");
                if draft.requested.insert(key.clone()) {
                    items.push((i, id, key));
                }
            }
        }
        drop(draft);
        if items.is_empty() {
            return;
        }
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(
                items
                    .into_iter()
                    .map(|(i, id, key)| {
                        let photo = thumb(&root, &id, false);
                        (i, id, key, photo)
                    })
                    .collect::<Vec<_>>(),
            );
        });
        let (weak, owner, version) = (app.as_weak(), self.clone(), self.version.get());
        slint::spawn_local(async move {
            let Ok(rows) = receive.await else {
                return;
            };
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Promotion>();
            if owner.version.get() != version || !allowed(&app) || !ui.get_open() || ui.get_done() {
                return;
            }
            let tiles = if pool { ui.get_pool() } else { ui.get_tiles() };
            for (index, id, key, photo) in rows {
                let mut draft = owner.draft.borrow_mut();
                draft.requested.remove(&key);
                let ids = if pool { &draft.pool } else { &draft.ids };
                let Some(i) = ids
                    .get(index)
                    .filter(|s| **s == id)
                    .map(|_| index)
                    .or_else(|| ids.iter().position(|s| *s == id))
                else {
                    continue;
                };
                drop(draft);
                if let (Some(mut t), Some(photo)) = (tiles.row_data(i), photo) {
                    t.photo = Image::from_rgb8(photo);
                    tiles.set_row_data(i, t);
                }
            }
        })
        .unwrap();
    }

    fn zoom(self: &Rc<Self>, app: &Trial, index: usize) {
        let ui = app.global::<Promotion>();
        let mut draft = self.draft.borrow_mut();
        let Some(id) = draft.ids.get(index).cloned() else {
            return;
        };
        let Some(tile) = ui.get_tiles().row_data(index) else {
            return;
        };
        draft.inspection = Value::Null;
        ui.set_problem(Default::default());
        ui.set_boxes(Default::default());
        ui.set_zoom(index as i32);
        ui.set_zoom_image(tile.photo);
        ui.set_layer("zoom".into());
        drop(draft);
        let Some(root) = self.root.clone() else {
            return;
        };
        let (weak, owner, version) = (app.as_weak(), self.clone(), self.version.get());
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(thumb(&root, &id, true));
        });
        slint::spawn_local(async move {
            let Ok(Some(photo)) = receive.await else {
                return;
            };
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<Promotion>();
            if owner.version.get() == version
                && ui.get_layer() == "zoom"
                && ui.get_zoom() == index as i32
                && allowed(&app)
            {
                ui.set_zoom_image(Image::from_rgb8(photo));
            }
        })
        .unwrap();
    }
    fn query(self: &Rc<Self>, app: &Trial, op: &'static str, data: Value) {
        let ui = app.global::<Promotion>();
        ui.set_problem(Default::default());
        ui.set_busy(true);
        let write = matches!(op, "compose" | "promote" | "edit-character" | "refresh");
        ui.set_saving(write);
        let (root, writer) = (self.root.clone(), (self.writer)());
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let result = crate::asset_actions::editing::editor(root, writer)
                .and_then(|editor| editor.inner.character_action(op, &data));
            #[cfg(not(feature = "home-account"))]
            let result = {
                let _ = (root, writer, data);
                Err::<Value, _>("읽기 전용")
            };
            let _ = send.send(result);
        });
        let (weak, owner, version) = (app.as_weak(), self.clone(), self.version.get());
        slint::spawn_local(async move {
            let result = receive.await.unwrap_or(Err("처리 실패"));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Promotion>();
            if write {
                ui.set_saving(false);
            }
            let changed = matches!(op, "promote" | "compose" | "edit-character") && result.is_ok();
            let mut auto_refresh_data = None;
            if version == owner.version.get() {
                ui.set_busy(false);
                if !allowed(&app)
                    || (!app.get_home_open() && owner.draft.borrow().session != app.get_session())
                {
                    owner.clear(&app);
                } else if let Err(problem) = result.and_then(|value| owner.apply(&ui, op, value)) {
                    ui.set_problem(problem.into());
                } else if matches!(op, "creation" | "edit-draft" | "images") {
                    owner.load(&app, 0, 18, op == "images");
                } else if matches!(op, "promote" | "compose" | "edit-character")
                    && ui.get_done()
                    && ui.get_recognition()
                    && ui.get_auto_refresh()
                    && ui.get_notice().is_empty()
                {
                    let draft = owner.draft.borrow();
                    auto_refresh_data = Some(json!({
                        "targetId": draft.target["id"],
                        "automatic": true,
                        "expectedRevision": draft.target["revision"]
                    }));
                }
            }
            if let Some(data) = auto_refresh_data {
                owner.query(&app, "refresh", data);
            }
            // Defer refreshing the gallery until "닫기". "캐릭터 열기" navigates
            // directly instead, so the previous scope never competes with it.
            if changed && !ui.get_done() {
                app.global::<crate::HomeDiscovery>().invoke_refresh();
                ui.invoke_updated();
            }
        })
        .unwrap();
    }
    fn apply(&self, ui: &Promotion, op: &str, value: Value) -> Result<(), &'static str> {
        let mut draft = self.draft.borrow_mut();
        match op {
            "creation" | "edit-draft" => {
                draft.options(ui, value)?;
                ui.set_layer(Default::default());
                draft.pool.clear();
                ui.set_pool(Default::default());
            }
            "images" => {
                let existing: HashSet<_> = draft.ids.iter().cloned().collect();
                draft.pool = value
                    .as_array()
                    .ok_or("이미지 목록 확인 필요")?
                    .iter()
                    .filter_map(|id| id.as_str())
                    .filter(|id| !existing.contains(*id))
                    .map(str::to_owned)
                    .collect();
                if draft.pool.is_empty() {
                    return Err("추가할 이미지 없음");
                }
                ui.set_pool(model(vec![
                    PromotionTile {
                        still: true,
                        ..Default::default()
                    };
                    draft.pool.len()
                ]));
                ui.set_adding(0);
                ui.set_layer("images".into());
            }
            "inspect" => {
                let id = text(&value, "assetId");
                let width = value["width"].as_f64().unwrap_or(1.).max(1.);
                let height = value["height"].as_f64().unwrap_or(1.).max(1.);
                let boxes = list(&value, "boxes")
                    .iter()
                    .enumerate()
                    .map(|(i, b)| {
                        let coord = |n: usize| b[n].as_f64().unwrap_or_default();
                        crate::SeriesOption {
                            left: (coord(0) / width) as f32,
                            top: (coord(1) / height) as f32,
                            span_x: ((coord(2) - coord(0)) / width) as f32,
                            span_y: ((coord(3) - coord(1)) / height) as f32,
                            blocked: list(&value, "takenBoxes").iter().any(|t| t["index"] == i),
                            checked: draft.regions.get(id).is_some_and(|r| r["bounds"] == *b),
                            ..Default::default()
                        }
                    })
                    .collect::<Vec<_>>();
                if boxes.is_empty() {
                    return Err("감지된 인물 없음");
                }
                ui.set_boxes(model(boxes));
                draft.inspection = value;
            }
            "compose" | "promote" | "edit-character" => {
                draft.target = value["target"].clone();
                draft.series = text(&draft.target, "seriesClassificationId").to_owned();
                ui.set_moved(value["movedCount"].as_i64().unwrap_or_default() as i32);
                ui.set_reference_count(value["referenceCount"].as_i64().unwrap_or_default() as i32);
                ui.set_recognition(value["recognition"] == true && ui.get_automatic());
                ui.set_name(text(&draft.target, "displayName").into());
                ui.set_layer(Default::default());
                ui.set_done(true);
            }
            "refresh" => {
                let n = value["eligibleCount"].as_u64().unwrap_or_default();
                ui.set_notice(
                    if n > 0 {
                        format!("기존 이미지 {n}장 갱신 예약 완료")
                    } else if value["state"] == "completed" {
                        "갱신할 이미지 없음".into()
                    } else {
                        "갱신 대상 확인 중".into()
                    }
                    .into(),
                );
            }
            _ => return Err("화면 다시 열기 필요"),
        }
        Ok(())
    }

    fn finish(&self, app: &Trial, visit: bool) {
        let ui = app.global::<Promotion>();
        let saved = ui.get_done();
        let draft = self.draft.borrow();
        let id = text(&draft.target, "id").to_owned();
        let series = draft.series.clone();
        let title = ui.get_series_name();
        let register = ui.get_register();
        drop(draft);
        self.clear(app);
        app.invoke_finish_asset_command();
        if !saved {
            return;
        }
        app.global::<crate::HomeDiscovery>().invoke_refresh();
        if app.get_private_mode() || app.get_loading() {
            app.set_pending_refresh(true);
            return;
        }
        if app.get_current() >= 0 {
            app.invoke_close_viewer();
        }
        if register {
            let folders = app.get_folders();
            if let Some((i, mut f)) = folders
                .iter()
                .enumerate()
                .find(|(_, f)| f.id.as_str() == series)
            {
                f.series = true;
                folders.set_row_data(i, f);
            }
            app.set_folders_ready(false);
            app.invoke_request_folders();
        }
        if visit && (app.get_home_open() || app.get_series_id().as_str() != series) {
            app.global::<crate::SeriesHub>()
                .set_requested(format!("target:{id}").into());
            app.invoke_visit(2, series.into(), title);
        } else if visit {
            ui.invoke_visit(id.into());
        } else if app.get_series_id().is_empty() && !app.get_home_open() {
            app.set_folders_ready(false);
            app.invoke_request_counts();
            app.invoke_reload_assets();
        } else {
            ui.invoke_updated();
        }
    }

    fn run(self: &Rc<Self>, app: &Trial, op: &str, i: i32) {
        let ui = app.global::<Promotion>();
        if !allowed(app) || !ui.get_open() || ui.get_busy() || !ui.get_ready() {
            return;
        }
        ui.set_problem(Default::default());
        let mut draft = self.draft.borrow_mut();
        if ui.get_done() {
            match op {
                "visit" => {
                    drop(draft);
                    self.finish(app, true);
                }
                "refresh" if ui.get_recognition() && ui.get_notice().is_empty() => {
                    let data = json!({"targetId":draft.target["id"],"expectedRevision":draft.target["revision"]});
                    drop(draft);
                    self.query(app, "refresh", data);
                }
                _ => {}
            }
            return;
        }
        let tiles = ui.get_tiles();
        let idx = i as usize;
        match op {
            "manage" if ui.get_editing() => {
                if draft.unsaved(&ui) {
                    ui.set_problem("변경 사항을 저장하거나 취소한 후 고급 관리를 여십시오.".into());
                    return;
                }
                let hub = app.global::<crate::SeriesHub>();
                let item = hub.get_target();
                drop(draft);
                self.clear(app);
                hub.invoke_manage(item);
                return;
            }
            "zoom" => {
                drop(draft);
                self.zoom(app, idx);
                return;
            }
            "inspect" => {
                let Some(id) = draft.ids.get(idx) else { return };
                let folder = text(&draft.media[id], "folder");
                let data = json!({"seriesId":if ui.get_editing(){draft.series.as_str()}else{folder},"assetId":id,"editId":draft.edit_id});
                drop(draft);
                self.query(app, "inspect", data);
                return;
            }
            "person" | "unmark" => {
                let j = ui.get_zoom() as usize;
                let Some(id) = draft.ids.get(j).cloned() else {
                    return;
                };
                let Some(mut tile) = tiles.row_data(j) else {
                    return;
                };
                let boxes = ui.get_boxes();
                if op == "unmark" {
                    draft.regions.remove(&id);
                    tile.bound = false;
                } else {
                    if !boxes.row_data(idx).is_some_and(|b| !b.blocked)
                        || draft.inspection["assetId"] != id
                    {
                        return;
                    }
                    let v = &draft.inspection;
                    let region = json!({"contentHash":v["contentHash"],"baselineFingerprint":v["baselineFingerprint"],"bounds":v["boxes"][idx]});
                    draft.regions.insert(id, region);
                    tile.bound = true;
                }
                tiles.set_row_data(j, tile);
                for (k, mut b) in boxes.iter().enumerate() {
                    b.checked = op == "person" && k == idx;
                    boxes.set_row_data(k, b);
                }
            }
            "remove"
                if draft.tag.is_empty()
                    && (draft.source.is_empty() || draft.ids.len() > 1)
                    && idx < draft.ids.len() =>
            {
                let id = draft.ids.remove(idx);
                draft.media.remove(&id);
                draft.regions.remove(&id);
                let mut left: Vec<_> = tiles.iter().collect();
                if left.remove(idx).cover && !ui.get_editing() {
                    if let Some(t) = left.iter_mut().find(|t| t.still) {
                        t.cover = true;
                    }
                }
                ui.set_tiles(model(left));
                ui.set_layer(Default::default());
                ui.set_zoom(-1);
                ui.set_zoom_image(Default::default());
                ui.set_boxes(Default::default());
            }
            "reference" | "cover" => {
                let Some(mut tile) = tiles.row_data(idx) else {
                    return;
                };
                if !tile.still {
                    return;
                }
                if op == "cover" {
                    if let Some((j, mut old)) = tiles.iter().enumerate().find(|(_, t)| t.cover) {
                        old.cover = false;
                        tiles.set_row_data(j, old);
                    }
                    tile.cover = !ui.get_editing() || !tile.cover;
                } else {
                    if !tile.checked && ui.get_reference_count() >= MAXIMUM {
                        ui.set_problem("레퍼런스 최대 25장 · 먼저 한 장을 해제하십시오.".into());
                        return;
                    }
                    tile.checked = !tile.checked;
                }
                tiles.set_row_data(idx, tile);
            }
            "suggest" => draft.suggest(&ui),
            "clear" => {
                for (j, mut tile) in tiles.iter().enumerate() {
                    tile.checked = false;
                    tiles.set_row_data(j, tile);
                }
            }
            "series" if !ui.get_fixed() => {
                let Some(row) = list(&draft.info, "series").get(idx) else {
                    return;
                };
                if row["id"] != draft.series {
                    draft.series = text(row, "id").to_owned();
                    draft.group.clear();
                    ui.set_series_index(i);
                    if let Err(e) = draft.pick_series(&ui) {
                        ui.set_problem(e.into());
                    }
                }
                ui.set_layer(Default::default());
            }
            "group" if idx < draft.groups.len() => {
                ui.set_group_index(i);
                ui.set_new_group(Default::default());
                ui.set_layer(Default::default());
            }
            "new-group" => {
                let input = ui.get_group_input();
                let name = input.trim();
                if name.is_empty()
                    || name.chars().count() > 100
                    || ui.get_groups().iter().any(|g| g.eq_ignore_ascii_case(name))
                {
                    ui.set_problem("새 그룹 이름 확인 필요 · 중복 없이 1~100자".into());
                    return;
                }
                ui.set_new_group(name.into());
                ui.set_group_index(0);
                ui.set_layer(Default::default());
            }
            "images" if draft.tag.is_empty() => {
                let data = draft.context();
                drop(draft);
                self.query(app, "images", data);
                return;
            }
            "choose" => {
                let pool = ui.get_pool();
                let Some(mut t) = pool.row_data(idx) else {
                    return;
                };
                let count = if ui.get_editing() {
                    ui.get_added()
                } else {
                    ui.get_count()
                };
                if !t.checked && count + ui.get_adding() >= 200 {
                    ui.set_problem("한 번에 최대 200장까지 연결할 수 있습니다.".into());
                    return;
                }
                t.checked = !t.checked;
                ui.set_adding(ui.get_adding() + if t.checked { 1 } else { -1 });
                pool.set_row_data(idx, t);
                return;
            }
            "append" => {
                let mut data = draft.context();
                data["assetIds"] = json!(draft
                    .pool
                    .iter()
                    .zip(ui.get_pool().iter())
                    .filter_map(|(id, t)| t.checked.then_some(id))
                    .collect::<Vec<_>>());
                drop(draft);
                self.query(app, "creation", data);
                return;
            }
            "toggle" if ui.get_editing() => ui.set_recognize(!ui.get_recognize()),
            "auto-refresh"
                if ui.get_reference_count() >= MINIMUM
                    && ui.get_automatic()
                    && ui.get_recognize() =>
            {
                ui.set_auto_refresh(!ui.get_auto_refresh())
            }
            "submit" => {
                if (ui.get_moving() > 0 || ui.get_replacing_count() > 0) && ui.get_layer() != "move"
                {
                    ui.set_layer("move".into());
                    return;
                }
                ui.set_layer(Default::default());
                let command = if ui.get_editing() {
                    "edit-character"
                } else if draft.source.is_empty() {
                    "compose"
                } else {
                    "promote"
                };
                match draft.payload(&ui) {
                    Err(e) => ui.set_problem(e.into()),
                    Ok(data) => {
                        drop(draft);
                        self.query(app, command, data);
                    }
                }
                return;
            }
            _ => return,
        }
        draft.sync(&ui);
    }
}
pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let owner = Rc::new(Dialog {
        root,
        writer: Box::new(writer),
        draft: Default::default(),
        version: Default::default(),
    });
    let ui = app.global::<Promotion>();
    let (weak, d) = (app.as_weak(), owner.clone());
    app.global::<crate::SeriesHub>().on_revise(move |id| {
        let app = weak.unwrap();
        let hub = app.global::<crate::SeriesHub>();
        if !hub.get_editable()
            || hub.get_saving()
            || app.get_loading()
            || app.get_series_loading()
            || id.is_empty()
        {
            return;
        }
        let Some(item) = hub
            .get_members()
            .iter()
            .find(|c| c.id == id && c.kind == "character")
        else {
            return;
        };
        hub.invoke_close();
        hub.set_target(item.clone());
        d.begin(
            &app,
            Draft {
                series: app.get_series_id().to_string(),
                edit_id: id.to_string(),
                ..Default::default()
            },
            item.name.to_string(),
            false,
        );
    });
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_show(move |series, source, ids, tag| {
        let app = weak.unwrap();
        if source.is_empty()
            || ids.row_count() == 0
            || (!app.get_home_open() && app.get_series_id() != series)
        {
            return;
        }
        let (name, sure) = tag_name(&tag);
        d.begin(
            &app,
            Draft {
                series: series.to_string(),
                source: source.to_string(),
                tag: tag.to_string(),
                ids: ids.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            },
            name,
            !sure && !tag.is_empty(),
        );
    });
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_begin(move |series, group, ids, name, child, replacement| {
        d.begin(
            &weak.unwrap(),
            Draft {
                series: series.to_string(),
                group: group.to_string(),
                child: child.to_string(),
                replacement: serde_json::from_str(&replacement).unwrap_or_default(),
                ids: ids.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            },
            name.to_string(),
            false,
        );
    });
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_unsaved(move || {
        let app = weak.unwrap();
        let ui = app.global::<Promotion>();
        ui.get_ready() && d.draft.borrow().unsaved(&ui)
    });
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_reset_form(move || d.clear(&weak.unwrap()));
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_update_groups(move |groups| {
        let app = weak.unwrap();
        let ui = app.global::<Promotion>();
        let mut draft = d.draft.borrow_mut();
        let Some(group) = draft.groups.get(ui.get_group_index() as usize).cloned() else {
            return;
        };
        let Ok(groups) = serde_json::from_str::<Value>(&groups) else {
            return;
        };
        let new_group = ui.get_new_group();
        draft.group = group;
        draft.info["groups"] = groups;
        if !list(&draft.info, "groups").iter().any(|g| g["id"] == draft.group) {
            draft.group.clear();
        }
        if let Err(problem) = draft.pick_series(&ui) {
            ui.set_problem(problem.into());
        }
        ui.set_new_group(new_group);
    });
    ui.on_duplicate(|name, existing| existing.iter().any(|n| n.eq_ignore_ascii_case(name.trim())));
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_area(move |x, y, u, v| {
        let app = weak.unwrap();
        let ui = app.global::<Promotion>();
        let best = ui
            .get_boxes()
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.blocked)
            .filter_map(|(i, b)| {
                let w = (x.max(u).min(b.left + b.span_x) - x.min(u).max(b.left)).max(0.);
                let h = (y.max(v).min(b.top + b.span_y) - y.min(v).max(b.top)).max(0.);
                let hit =
                    x >= b.left && x <= b.left + b.span_x && y >= b.top && y <= b.top + b.span_y;
                if w * h > 0. {
                    Some((
                        i,
                        w * h / (b.span_x * b.span_y + (u - x).abs() * (v - y).abs() - w * h),
                    ))
                } else if hit && (x - u).abs() + (y - v).abs() < 0.02 {
                    Some((i, 1. / (b.span_x * b.span_y)))
                } else {
                    None
                }
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = best {
            d.run(&app, "person", i as i32);
        } else {
            ui.set_problem("선택 가능한 인물 영역을 지정하십시오.".into());
        }
    });
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_visible_range(move |first, end, pool| d.load(&weak.unwrap(), first, end, pool));
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_run(move |op, i| d.run(&weak.unwrap(), &op, i));
    let weak = app.as_weak();
    ui.on_close(move || owner.finish(&weak.unwrap(), false));
}
