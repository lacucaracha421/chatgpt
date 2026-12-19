//! Character assignments use the original target fingerprints captured at open.
//! A virtual extras bucket is only created once the user submits the choice.
use super::{dismiss, notify, AssetActions, Editor, Library, Picker, Shared, Trial};
use crate::SeriesHub;
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{collections::HashSet, rc::Rc};

const STALE: &str = "목록이 바뀌었어요. 다시 선택해 주세요.";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Default)]
pub(super) struct Characters {
    source: Value,
    series: String,
    group: String,
    scope: String,
    rows: Vec<Value>,
    children: Vec<(String, String)>,
    create_id: String,
    create_name: String,
    container: bool,
    child: Option<usize>,
    open_groups: HashSet<String>,
}

fn text<'a>(row: &'a Value, k: &str) -> &'a str {
    row[k].as_str().unwrap_or_default()
}
fn model<T: 'static + Clone>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}
fn display(v: &Value) -> String {
    let mut parts = vec![text(v, "seriesName"), text(v, "groupName")];
    if v["kind"] == "extras" {
        parts.push("미등록");
    } else {
        parts.push(text(v, "name"));
    }
    parts.retain(|s| !s.is_empty());
    parts.join("  ›  ")
}
pub(super) fn handles(op: &str) -> bool {
    matches!(
        op,
        "character" | "character-correct" | "character-remove" | "character-extras"
    )
}

pub(super) fn reset(ui: &AssetActions) {
    ui.set_safe_blocked(false);
    ui.set_character_stage(Default::default());
    ui.set_scope(Default::default());
    ui.set_can_create(false);
    ui.set_container(false);
    ui.set_child_name(Default::default());
    ui.set_context(Default::default());
    ui.set_confirming(false);
    ui.set_character_rows(Default::default());
    ui.set_portraits(Default::default());
}

impl Picker {
    fn load_characters(&mut self, app: &Trial, data: Value, source: &str) -> Result<()> {
        let hub = app.global::<SeriesHub>();
        let ui = app.global::<AssetActions>();
        let op = ui.get_op();
        let c = &mut self.characters;
        let current = hub.get_current();
        let folder = if app.get_area() == 0 {
            app.get_folder_id().to_string()
        } else {
            String::new()
        };
        let in_series = !folder.is_empty() && app.get_series_id().as_str() == folder;
        if in_series {
            c.series = folder.clone();
            if current.kind == "group" {
                c.group = current.id.to_string();
            }
        }
        let folders = data["folders"].as_array().ok_or(STALE)?;
        let series = data["series"].as_array().ok_or(STALE)?;
        let mut ancestor = folder.as_str();
        for _ in 0..folders.len() {
            let Some(row) = folders.iter().find(|r| r["id"] == ancestor) else {
                break;
            };
            if row["isContainer"] == true || series.iter().any(|r| r["id"] == ancestor) {
                c.scope = ancestor.into();
                break;
            }
            ancestor = text(row, "parentId");
            if ancestor.is_empty() {
                break;
            }
        }
        if in_series {
            c.scope = folder.clone();
        }
        if let Some(row) = folders.iter().find(|r| {
            r["id"]
                == if c.scope.is_empty() {
                    &folder[..]
                } else {
                    &c.scope[..]
                }
        }) {
            if !c.scope.is_empty() {
                ui.set_scope(text(row, "name").into());
            }
            if op == "character"
                && (!in_series
                    || (!matches!(current.kind.as_str(), "character" | "extras")
                        && hub.get_filter() != "excluded"))
            {
                c.create_id = text(row, "id").into();
                c.create_name = text(row, "name").into();
                c.container = row["isContainer"] == true;
                if c.container {
                    c.children = series
                        .iter()
                        .filter(|v| v["parentId"] == c.create_id)
                        .map(|v| (text(v, "id").into(), text(v, "name").into()))
                        .collect();
                    c.children.sort_by(|a, b| a.1.cmp(&b.1));
                }
                ui.set_can_create(true);
                ui.set_container(c.container);
            }
        }
        let mut rows = data["targets"].as_array().ok_or(STALE)?.clone();
        if !source.is_empty() {
            c.source = rows
                .iter()
                .find(|r| r["id"] == source)
                .ok_or(STALE)?
                .clone();
            if data["blocked"] == true || c.source["blocked"] == true {
                return Err(
                    "레퍼런스가 포함돼 있어요. 캐릭터 정보에서 먼저 해제하거나 교체해 주세요.",
                );
            }
            rows.retain(|r| r["id"] != source);
        }
        let source_label = display(&c.source);
        if op == "character-remove" {
            ui.set_context(format!("{source_label}에서만 빼요. 오답으로 학습하지 않아요.").into());
            ui.set_choice("연결 해제".into());
            return Ok(());
        }
        if op == "character-extras" {
            let group = if source.is_empty() {
                c.group.as_str()
            } else {
                text(&c.source, "groupId")
            };
            let series = if source.is_empty() {
                c.series.as_str()
            } else {
                text(&c.source, "seriesId")
            };
            let dest = rows
                .into_iter()
                .find(|r| {
                    r["kind"] == "extras" && r["seriesId"] == series && text(r, "groupId") == group
                })
                .ok_or(STALE)?;
            ui.set_context(if source.is_empty() {
                "미등록에 추가해요.".into()
            } else {
                format!("{source_label}에서 빼고 옮겨요.").into()
            });
            ui.set_choice(display(&dest).into());
            c.rows = vec![dest];
            self.chosen = vec![0];
            return Ok(());
        }
        ui.set_context(if op == "character-correct" {
            format!("{source_label}에서 빼고 옮길 곳을 선택해 주세요.").into()
        } else if in_series {
            "클릭으로 지정 · Ctrl+클릭 여러 명 · 다른 시리즈는 폴더 이동".into()
        } else {
            "클릭으로 지정 · Ctrl+클릭 여러 명 · 시리즈 폴더로 이동".into()
        });
        let recent = ui.get_recent().iter().collect::<Vec<_>>();
        let mut groups = std::collections::HashMap::<String, usize>::new();
        for row in &rows {
            *groups.entry(text(row, "groupId").into()).or_default() +=
                usize::from(row["kind"] != "extras");
        }
        rows.sort_by_cached_key(|row| {
            let matched = row["matched"].as_u64().unwrap_or_default();
            let last = recent
                .iter()
                .position(|v| row["id"] == v.as_str())
                .unwrap_or(usize::MAX);
            (
                std::cmp::Reverse(matched),
                last,
                text(row, "seriesName").to_lowercase(),
                text(row, "groupName").is_empty(),
                text(row, "groupName").to_lowercase(),
                row["kind"] == "extras",
                text(row, "name").to_lowercase(),
            )
        });
        let mut added = HashSet::new();
        for mut row in rows {
            let group = text(&row, "groupId").to_owned();
            let mut label = display(&row);
            if row["matched"].as_u64().unwrap_or_default() > 0 {
                label = format!("추천   {label}   ·   {}장", row["matched"]);
            } else if recent.iter().any(|v| row["id"] == v.as_str()) {
                label = format!("최근   {label}");
            } else if !group.is_empty() && groups[&group] > 3 {
                if added.insert(group.clone()) {
                    if current.group_id.as_str() == group || c.group == group {
                        c.open_groups.insert(group.clone());
                    }
                    let title = format!(
                        "{}  ›  {}   ·   {}명",
                        text(&row, "seriesName"),
                        text(&row, "groupName"),
                        groups[&group]
                    );
                    c.rows.push(json!({"kind":"header","groupId":group,"seriesId":row["seriesId"],"title":title}));
                }
                row["foldable"] = true.into();
            }
            if in_series && !current.id.is_empty() && row["id"] == current.id.as_str() {
                label.push_str("   ·   현재");
            }
            row["title"] = label.into();
            c.rows.push(row);
        }
        self.filter_characters(&ui, &ui.get_query());
        Ok(())
    }
    pub(super) fn filter_characters(&mut self, ui: &AssetActions, q: &str) {
        if ui.get_character_stage() == "create" {
            return;
        }
        ui.set_confirming(false);
        let c = &self.characters;
        let q = q.trim().to_lowercase();
        let mut fallback = false;
        let mut visible = Vec::new();
        for all in [false, true] {
            for (i, r) in c.rows.iter().enumerate() {
                if !all && !c.scope.is_empty() && r["seriesId"] != c.scope {
                    continue;
                }
                if !q.is_empty() {
                    if r["kind"] == "header" || !text(r, "title").to_lowercase().contains(&q) {
                        continue;
                    }
                } else if r["foldable"] == true && !c.open_groups.contains(text(r, "groupId")) {
                    continue;
                }
                visible.push(i);
            }
            if !visible.is_empty() || q.is_empty() || c.scope.is_empty() {
                fallback = all;
                break;
            }
        }
        self.visible = visible;
        ui.set_names(model(
            self.visible
                .iter()
                .map(|&i| {
                    let v = &c.rows[i];
                    let title = text(v, "title");
                    if v["kind"] == "header" {
                        format!(
                            "{}  {title}",
                            if c.open_groups.contains(text(v, "groupId")) {
                                "⌄"
                            } else {
                                "›"
                            }
                        )
                        .into()
                    } else if fallback {
                        format!("{title}   ·   폴더 이동").into()
                    } else {
                        title.into()
                    }
                })
                .collect(),
        ));
        ui.set_character_rows(model(
            self.visible
                .iter()
                .map(|&i| SharedString::from(text(&c.rows[i], "thumbnailAssetId")))
                .collect(),
        ));
        ui.set_portraits(model(vec![slint::Image::default(); self.visible.len()]));
        self.present_character(ui);
    }
    fn present_character(&self, ui: &AssetActions) {
        ui.set_checked(model(
            self.visible
                .iter()
                .map(|i| self.chosen.contains(i))
                .collect(),
        ));
        let titles = self
            .chosen
            .iter()
            .map(|&i| display(&self.characters.rows[i]))
            .collect::<Vec<_>>();
        ui.set_choice(titles.join(", ").into());
    }
    pub(super) fn toggle_character(&mut self, ui: &AssetActions, i: usize) {
        ui.set_confirming(false);
        if ui.get_character_stage() == "create" {
            self.characters.child = Some(i);
            ui.set_child_name(Default::default());
            ui.set_checked(model(
                (0..self.characters.children.len())
                    .map(|n| n == i)
                    .collect(),
            ));
            return;
        }
        let row = &self.characters.rows[i];
        if row["kind"] == "header" {
            let id = text(row, "groupId").to_owned();
            let groups = &mut self.characters.open_groups;
            if !groups.remove(&id) {
                groups.insert(id);
            }
            self.filter_characters(ui, &ui.get_query());
            return;
        }
        if ui.get_op() == "character-correct" {
            self.chosen = vec![i];
        } else if let Some(j) = self.chosen.iter().position(|&n| n == i) {
            self.chosen.remove(j);
        } else if (self.chosen.len() + 1) * self.ids.len() > 200 {
            ui.set_problem("이미지 수 × 캐릭터 수는 한 번에 200개까지 지정할 수 있어요.".into());
            return;
        } else {
            self.chosen.push(i);
        }
        self.present_character(ui);
    }
}
fn action(editor: &Editor, op: &str, data: &Value) -> Result<Value> {
    #[cfg(feature = "home-account")]
    {
        editor.inner.character_action(op, data)
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (editor, op, data);
        Err("읽기 전용이에요.")
    }
}
fn target(row: &Value) -> Value {
    json!({"targetId":row["id"],"expectedFingerprint":row["fingerprint"]})
}

pub(super) fn submit(app: &Trial, db: &Library, state: Shared) {
    let ui = app.global::<AssetActions>();
    let p = state.borrow();
    let c = &p.characters;
    if ui.get_safe_blocked() || app.get_safe_only() {
        return;
    }
    let create = ui.get_character_stage() == "create";
    let mut data = json!({"assetIds":p.ids});
    let mut new_child = None;
    let op = if create {
        let name = ui.get_query().trim().to_string();
        if name.is_empty() || c.create_id.is_empty() {
            return;
        }
        let mut id = c.create_id.clone();
        if c.container {
            let child = ui.get_child_name().trim().to_owned();
            if !child.is_empty() {
                new_child = Some((id.clone(), c.create_name.clone(), child));
            } else if let Some(i) = c.child {
                id = c.children[i].0.clone();
            } else {
                ui.set_problem("하위 시리즈를 선택하거나 새 이름을 입력해 주세요.".into());
                return;
            }
        }
        data["seriesId"] = id.into();
        data["displayName"] = name.into();
        if !c.group.is_empty() {
            data["groupId"] = c.group.clone().into();
        }
        "create"
    } else if ui.get_op() == "character-remove" {
        if c.source.is_null() {
            return;
        }
        data["targetId"] = c.source["id"].clone();
        data["expectedFingerprint"] = c.source["fingerprint"].clone();
        "remove"
    } else {
        if p.chosen.is_empty() {
            return;
        }
        let rows = p.chosen.iter().map(|&i| &c.rows[i]).collect::<Vec<_>>();
        if !ui.get_confirming()
            && (ui.get_op() == "character-correct"
                || rows.iter().any(|v| v["seriesId"] != rows[0]["seriesId"]))
        {
            ui.set_confirming(true);
            return;
        }
        if !c.source.is_null() {
            data["source"] = target(&c.source);
        }
        if !c.series.is_empty() {
            data["seriesId"] = c.series.clone().into();
        }
        data["targets"] = json!(rows);
        "assign"
    };
    let count = p.ids.len();
    let generation = p.generation;
    let same = !c.series.is_empty();
    let recent = p
        .chosen
        .iter()
        .filter_map(|&i| {
            let row = &c.rows[i];
            (row["kind"] == "character").then(|| SharedString::from(text(row, "id")))
        })
        .collect::<Vec<_>>();
    drop(p);
    ui.set_saving(true);
    ui.set_busy(true);
    ui.set_problem(Default::default());
    db.write(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            if let Some((parent, expected, child)) = new_child {
                data["seriesId"] = editor
                    .inner
                    .create_child_series(&parent, &expected, &child)?
                    .into();
            }
            #[cfg(not(feature = "home-account"))]
            let _ = new_child;
            if op == "assign" {
                let targets = data["targets"].as_array_mut().ok_or(STALE)?;
                for row in targets {
                    let resolved = if row["kind"] == "extras" && text(row, "id").is_empty() {
                        action(
                            editor,
                            "ensure",
                            &json!({"seriesId":row["seriesId"],"groupId":row["groupId"]}),
                        )?
                    } else {
                        row.take()
                    };
                    *row = target(&resolved);
                }
            }
            action(editor, op, &data)
        },
        move |app, result| {
            let ui = app.global::<AssetActions>();
            if state.borrow().generation != generation {
                return;
            }
            ui.set_saving(false);
            ui.set_busy(false);
            let result = match result {
                Ok(v) => v,
                Err(msg) => {
                    ui.set_confirming(false);
                    if app.get_private_mode() {
                        dismiss(&app, &state);
                    } else {
                        ui.set_problem(msg.into());
                    }
                    return;
                }
            };
            if !recent.is_empty() && !create {
                let mut ids = recent;
                for id in ui.get_recent().iter() {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                ids.truncate(6);
                ui.set_recent(model(ids));
            }
            let stale = app.get_session() != state.borrow().session;
            dismiss(&app, &state);
            app.set_folders_ready(false);
            app.invoke_request_counts();
            if app.get_private_mode() || app.get_loading() || stale {
                app.set_pending_refresh(true);
                return;
            }
            if app.get_current() >= 0 {
                app.invoke_close_viewer();
            }
            if create && same {
                app.global::<SeriesHub>()
                    .invoke_show_character(text(&result, "id").into());
            } else {
                app.invoke_reload_assets();
            }
            let msg = match op {
                "create" => "선택한 이미지로 캐릭터를 만들었어요.".into(),
                "remove" => format!("이미지 {count}장의 연결을 해제했어요."),
                _ => format!("이미지 {count}장에 캐릭터를 지정했어요."),
            };
            notify(&app, &msg, vec![]);
        },
    );
}

pub(super) fn attach(app: &Trial, state: Shared, db: Rc<Library>) {
    let ui = app.global::<AssetActions>();
    let (weak, p, library) = (app.as_weak(), state.clone(), db.clone());
    ui.on_character_source(move |op, rows, source| {
        let app = weak.unwrap();
        let ui = app.global::<AssetActions>();
        if !handles(&op)
            || !ui.get_op().is_empty()
            || app.get_loading()
            || app.get_private_mode()
            || !app.get_allow_asset_edit()
            || rows.row_count() == 0
        {
            return;
        }
        if rows.row_count() > 200 || app.get_safe_only() {
            notify(
                &app,
                if app.get_safe_only() {
                    "등급 필터를 해제한 다음 지정해 주세요."
                } else {
                    "한 번에 최대 200장까지 지정할 수 있어요."
                },
                vec![],
            );
            return;
        }
        if source.is_empty() && matches!(op.as_str(), "character-correct" | "character-remove") {
            return;
        }
        let ids = rows
            .iter()
            .map(|i| ui.invoke_asset_id(i).to_string())
            .collect::<Vec<_>>();
        if ids.iter().any(String::is_empty) {
            return;
        }
        let data = json!({"assetIds":ids,"targetId":source.as_str()});
        app.invoke_cancel_peek();
        ui.set_message(Default::default());
        ui.set_undo_ids(Default::default());
        ui.set_count(ids.len() as i32);
        let generation = p.borrow().generation + 1;
        p.replace(Picker {
            generation,
            session: app.get_session(),
            ids,
            ..Default::default()
        });
        ui.set_busy(true);
        ui.set_safe_blocked(true);
        ui.set_op(op);
        let p = p.clone();
        library.write(
            &app,
            move |e| action(e, "choices", &data),
            move |app, response| {
                if p.borrow().generation != generation {
                    return;
                }
                let ui = app.global::<AssetActions>();
                if app.get_private_mode()
                    || app.get_safe_only()
                    || app.get_session() != p.borrow().session
                {
                    dismiss(&app, &p);
                    return;
                }
                ui.set_busy(false);
                match response.and_then(|data| p.borrow_mut().load_characters(&app, data, &source))
                {
                    Err(e) => ui.set_problem(e.into()),
                    Ok(()) => ui.set_safe_blocked(false),
                }
            },
        );
    });
    let (weak, p) = (app.as_weak(), state.clone());
    ui.on_character_command(move |cmd, i| {
        let app = weak.unwrap();
        let ui = app.global::<AssetActions>();
        if !ui.get_characters() || ui.get_busy() || ui.get_safe_blocked() || app.get_private_mode()
        {
            return;
        }
        let mut p = p.borrow_mut();
        ui.set_confirming(false);
        ui.set_problem(Default::default());
        match cmd.as_str() {
            "all" => {
                p.characters.scope.clear();
                ui.set_scope(Default::default());
                p.filter_characters(&ui, &ui.get_query());
            }
            "child" => {
                p.characters.child = None;
                ui.set_checked(Default::default());
            }
            "create" if ui.get_can_create() => {
                p.chosen.clear();
                ui.set_character_stage("create".into());
                ui.set_choice(Default::default());
                ui.set_checked(Default::default());
                ui.set_context(
                    format!(
                        "{}  ·  선택한 이미지로 수동 캐릭터를 만들어요.",
                        p.characters.create_name
                    )
                    .into(),
                );
                p.visible = (0..p.characters.children.len()).collect();
                ui.set_names(model(
                    p.characters
                        .children
                        .iter()
                        .map(|v| SharedString::from(&v.1))
                        .collect(),
                ));
                ui.set_portraits(Default::default());
                ui.set_character_rows(Default::default());
            }
            "back" => {
                ui.set_character_stage(Default::default());
                ui.set_context("클릭으로 지정 · Ctrl+클릭 여러 명".into());
                p.filter_characters(&ui, &ui.get_query());
            }
            "quick" => {
                if let Some(&idx) = p.visible.get(i as usize) {
                    if p.characters.rows[idx]["kind"] == "header" {
                        p.toggle_character(&ui, idx);
                        return;
                    }
                    p.chosen = vec![idx];
                    p.present_character(&ui);
                    drop(p);
                    ui.invoke_submit();
                }
            }
            _ => {}
        }
    });
    let weak = app.as_weak();
    ui.on_portrait_range(move |start, end| {
        let Some(root) = db.root.clone() else { return };
        let app = weak.unwrap();
        let ui = app.global::<AssetActions>();
        let keys = ui.get_character_rows();
        let portraits = ui.get_portraits();
        let work = (start.max(0) as usize..(end.max(0) as usize).min(keys.row_count()))
            .filter_map(|i| {
                let id = keys.row_data(i)?;
                (!id.is_empty() && portraits.row_data(i)?.size().width == 0)
                    .then(|| (i, id.to_string()))
            })
            .collect::<Vec<_>>();
        if work.is_empty() {
            return;
        }
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let images = work
                .into_iter()
                .filter_map(|(i, id)| {
                    let asset = crate::library::refresh(&root, &id).ok()??;
                    let source = crate::layout::Images::catalog(vec![asset]);
                    Some((i, crate::loader::decode(None, &source, 0, false).ok()?))
                })
                .collect::<Vec<_>>();
            let _ = tx.send(images);
        });
        slint::spawn_local(async move {
            if let Ok(images) = rx.await {
                for (i, image) in images {
                    portraits.set_row_data(i, slint::Image::from_rgb8(image));
                }
            }
        })
        .unwrap();
    });
}
