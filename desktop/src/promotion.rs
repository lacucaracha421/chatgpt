//! Promote one selection or a full tag suggestion, including group placement, atomically.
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
        serde_json::from_str(include_str!("../../_tools/app/src/characters/modelNamesKo.json"))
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

#[derive(Default)]
struct Draft {
    series: String,
    source: String,
    tag: String,
    ids: Vec<String>,
    groups: Vec<String>,
    fingerprint: String,
    target: Value,
    requested: HashSet<usize>,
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

fn thumb(root: &Path, id: &str) -> Option<slint::SharedPixelBuffer<slint::Rgb8Pixel>> {
    let item = crate::library::refresh(root, id).ok()??;
    let rgb = image::load_from_memory(&item.bytes(false).ok()?)
        .ok()?
        .thumbnail(180, 240)
        .into_rgb8();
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
        ui.set_tiles(Default::default());
        ui.set_groups(Default::default());
        ui.set_name(Default::default());
        ui.set_problem(Default::default());
        ui.set_notice(Default::default());
        ui.set_group_note(Default::default());
        ui.set_busy(false);
        ui.set_done(false);
        ui.set_group_index(0);
        ui.set_recognition(false);
        ui.set_moved(0);
        ui.set_ready(false);
        ui.set_count(0);
        ui.set_reference_count(0);
        ui.set_picking(false);
        ui.set_auto_refresh(true);
    }

    fn show(
        self: &Rc<Self>,
        app: &Trial,
        series: String,
        source: String,
        ids: Vec<String>,
        tag: String,
    ) {
        let ui = app.global::<Promotion>();
        if !allowed(app)
            || ui.get_saving()
            || ui.get_open()
            || series.is_empty()
            || source.is_empty()
            || ids.is_empty()
            || (ids.len() > 200 && tag.is_empty())
            || (!app.get_home_open() && app.get_series_id().as_str() != series)
        {
            return;
        }
        self.clear(app);
        let count = ids.len();
        // Match the original five evenly spaced picks in suggestion or selection order.
        let mut tiles = vec![PromotionTile::default(); count];
        tiles[0].cover = true;
        for n in 0..5 {
            tiles[(n * (count - 1) + 2) / 4].checked = true;
        }
        let (name, sure) = tag_name(&tag);
        let data = json!({"seriesId":series, "targetId":source});
        self.draft.replace(Draft {
            series,
            source,
            ids,
            tag,
            ..Default::default()
        });
        ui.set_name(name.into());
        ui.set_uncertain(!sure);
        ui.set_count(count as i32);
        ui.set_reference_count(count.min(5) as i32);
        ui.set_tiles(model(tiles));
        ui.set_open(true);
        self.query(app, "extras", data);
    }

    fn load(self: &Rc<Self>, app: &Trial, first: i32, end: i32) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if !allowed(app) || !app.global::<Promotion>().get_open() {
            return;
        }
        let mut draft = self.draft.borrow_mut();
        let mut items = Vec::new();
        for i in first.max(0) as usize..(end.max(0) as usize).min(draft.ids.len()) {
            if draft.requested.insert(i) {
                items.push((i, draft.ids[i].clone()));
            }
        }
        if items.is_empty() {
            return;
        }
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let rows = items
                .into_iter()
                .map(|(i, id)| (i, thumb(&root, &id)))
                .collect::<Vec<_>>();
            let _ = send.send(rows);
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
            let tiles = ui.get_tiles();
            for (i, image) in rows {
                if let (Some(mut t), Some(photo)) = (tiles.row_data(i), image) {
                    t.photo = Image::from_rgb8(photo);
                    tiles.set_row_data(i, t);
                }
            }
        })
        .unwrap();
    }

    fn query(self: &Rc<Self>, app: &Trial, op: &'static str, data: Value) {
        let ui = app.global::<Promotion>();
        ui.set_problem(Default::default());
        ui.set_busy(true);
        let write = op != "extras";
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
                Err::<Value, _>("읽기 전용이에요.")
            };
            let _ = send.send(result);
        });
        let (weak, owner, version) = (app.as_weak(), self.clone(), self.version.get());
        slint::spawn_local(async move {
            let result = receive.await.unwrap_or(Err("처리를 마치지 못했어요."));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Promotion>();
            if write {
                ui.set_saving(false);
            }
            let changed = op == "promote" && result.is_ok();
            let mut auto_refresh_data = None;
            if version == owner.version.get() {
                ui.set_busy(false);
                if !allowed(&app)
                    || (!app.get_home_open()
                        && owner.draft.borrow().series != app.get_series_id().as_str())
                {
                    owner.clear(&app);
                } else if let Err(problem) = result.and_then(|value| owner.apply(&ui, op, value)) {
                    ui.set_problem(problem.into());
                } else if op == "promote"
                    && ui.get_done()
                    && ui.get_recognition()
                    && ui.get_auto_refresh()
                    && ui.get_notice().is_empty()
                {
                    let draft = owner.draft.borrow();
                    auto_refresh_data = Some(json!({
                        "targetId": draft.target["id"],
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
        const STALE: &str = "미등록 목록을 다시 열어 주세요.";
        match op {
            "extras" => {
                let target = &value["target"];
                if target["id"] != draft.source
                    || target["seriesClassificationId"] != draft.series
                    || target["role"] != "extras"
                {
                    return Err(STALE);
                }
                draft.fingerprint = target["fingerprint"].as_str().ok_or(STALE)?.to_owned();
                draft.groups = vec![String::new()];
                let mut names = vec!["그룹 없음".into()];
                for group in value["groups"].as_array().ok_or(STALE)? {
                    draft
                        .groups
                        .push(group["id"].as_str().ok_or(STALE)?.to_owned());
                    names.push(group["name"].as_str().ok_or(STALE)?.into());
                }
                let current = target["extrasGroupId"].as_str().unwrap_or_default();
                let i = draft
                    .groups
                    .iter()
                    .position(|g| g == current)
                    .ok_or(STALE)?;
                ui.set_groups(model(names));
                ui.set_group_index(i as i32);
                ui.set_ready(true);
            }
            "promote" => {
                draft.target = value["target"].clone();
                ui.set_moved(value["movedCount"].as_i64().unwrap_or_default() as i32);
                ui.set_reference_count(value["referenceCount"].as_i64().unwrap_or_default() as i32);
                ui.set_recognition(value["recognition"] == true);
                ui.set_group_note(value["groupNote"].as_str().unwrap_or_default().into());
                ui.set_name(
                    draft.target["displayName"]
                        .as_str()
                        .unwrap_or_default()
                        .into(),
                );
                ui.set_done(true);
                ui.set_tiles(Default::default());
            }
            "refresh" => {
                let n = value["eligibleCount"].as_u64().unwrap_or_default();
                ui.set_notice(
                    if n > 0 {
                        format!("미분류 이미지 {n}장 갱신을 예약했어요.")
                    } else if value["state"] == "completed" {
                        "갱신할 미분류 이미지가 없어요.".into()
                    } else {
                        "갱신 대상을 확인하고 있어요.".into()
                    }
                    .into(),
                );
            }
            _ => return Err(STALE),
        }
        Ok(())
    }
    fn run(self: &Rc<Self>, app: &Trial, op: &str, i: i32) {
        let ui = app.global::<Promotion>();
        if !allowed(app) || !ui.get_open() || ui.get_busy() || !ui.get_ready() {
            return;
        }
        let draft = self.draft.borrow();
        if !app.get_home_open() && draft.series != app.get_series_id().as_str() {
            return;
        }
        if ui.get_done() {
            match op {
                "visit" => {
                    let id = draft.target["id"].as_str().unwrap_or_default().to_owned();
                    let series = draft.series.clone();
                    drop(draft);
                    self.clear(app);
                    app.global::<crate::HomeDiscovery>().invoke_refresh();
                    if app.get_home_open() {
                        if let Some(f) = app
                            .get_folders()
                            .iter()
                            .find(|f| f.series && f.id.as_str() == series)
                        {
                            app.global::<crate::SeriesHub>()
                                .set_filter(format!("target:{id}").into());
                            app.invoke_visit(2, series.into(), f.name);
                            return;
                        }
                    }
                    ui.invoke_visit(id.into());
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
        match op {
            "reference" | "cover" => {
                let index = i as usize;
                let Some(mut tile) = tiles.row_data(index) else {
                    return;
                };
                ui.set_problem(Default::default());
                if op == "cover" {
                    if let Some((j, mut old)) = tiles.iter().enumerate().find(|(_, t)| t.cover) {
                        old.cover = false;
                        tiles.set_row_data(j, old);
                    }
                    tile.cover = true;
                } else {
                    if !tile.checked && ui.get_reference_count() >= 25 {
                        ui.set_problem(
                            "레퍼런스는 최대 25장이에요. 먼저 한 장을 해제해 주세요.".into(),
                        );
                        return;
                    }
                    tile.checked = !tile.checked;
                    ui.set_reference_count(
                        ui.get_reference_count() + if tile.checked { 1 } else { -1 },
                    );
                }
                tiles.set_row_data(index, tile);
            }
            "group" if draft.groups.get(i as usize).is_some() => {
                ui.set_group_index(i);
                ui.set_picking(false);
            }
            "auto-refresh" => {
                ui.set_auto_refresh(!ui.get_auto_refresh());
            }
            "submit" => {
                let name = ui.get_name();
                if name.trim().is_empty() || name.chars().count() > 100 {
                    ui.set_problem("이름은 1~100자로 입력해 주세요.".into());
                    return;
                }
                let Some(group) = draft.groups.get(ui.get_group_index() as usize) else {
                    return;
                };
                let Some(cover) = tiles.iter().position(|t| t.cover) else {
                    return;
                };
                let ids: Vec<_> = tiles
                    .iter()
                    .zip(&draft.ids)
                    .filter_map(|(t, id)| t.checked.then_some(id))
                    .collect();
                let data = json!({"seriesId":draft.series,"targetId":draft.source,"expectedFingerprint":draft.fingerprint,
                    "displayName":name.trim(),"assetIds":draft.ids,"thumbnailAssetId":draft.ids[cover],
                    "referenceAssetIds":ids,"tag":(!draft.tag.is_empty()).then_some(&draft.tag),
                    "groupId":(!group.is_empty()).then_some(group)});
                drop(draft);
                self.query(app, "promote", data);
            }
            _ => {}
        }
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
    ui.on_show(move |series, source, ids, tag| {
        d.show(
            &weak.unwrap(),
            series.to_string(),
            source.to_string(),
            ids.iter().map(|id| id.to_string()).collect(),
            tag.to_string(),
        )
    });
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_visible_range(move |first, end| d.load(&weak.unwrap(), first, end));
    let (weak, d) = (app.as_weak(), owner.clone());
    ui.on_run(move |op, i| d.run(&weak.unwrap(), &op, i));
    let weak = app.as_weak();
    ui.on_close(move || {
        let app = weak.unwrap();
        let ui = app.global::<Promotion>();
        let saved = ui.get_done();
        owner.clear(&app);
        if saved {
            app.global::<crate::HomeDiscovery>().invoke_refresh();
            ui.invoke_updated();
        }
    });
}
