//! Character assignments use the original target fingerprints captured at open.
//! A virtual extras bucket is only created once the user submits the choice.
use super::{dismiss, notify, AssetActions, Editor, Library, Picker, Shared, Trial};
use crate::SeriesHub;
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{collections::HashSet, rc::Rc};

const STALE: &str = "목록 변경 · 다시 선택 필요";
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
        if parts.iter().all(|s| s.is_empty()) {
            parts.push("기타");
        }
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
    ui.set_origin(Default::default());
    ui.set_pending(false);
    ui.set_crossing(false);
    ui.set_remaining(Default::default());
    ui.set_character_stage(Default::default());
    ui.set_correcting(Default::default());
    ui.set_correcting_rows(Default::default());
    ui.set_scope(Default::default());
    ui.set_can_create(false);
    ui.set_container(false);
    ui.set_child_name(Default::default());
    ui.set_context(Default::default());
    ui.set_series_count(0);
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
        if in_series && !current.group_id.is_empty() {
            c.group = current.group_id.to_string();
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
        if c.scope.is_empty() {
            if let Some(link) = data["targets"]
                .as_array()
                .and_then(|a| a.iter().find(|v| !source.is_empty() && v["id"] == source))
            {
                c.scope = text(link, "seriesId").to_owned();
                c.group = text(link, "groupId").to_owned();
                c.series = c.scope.clone();
            }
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
            if matches!(op.as_str(), "character" | "character-correct")
                && (!in_series || hub.get_filter() != "excluded")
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
                if let Some(free) = data["free"].as_array() {
                    let rows = ui.get_correcting_rows();
                    let remaining: Vec<_> = free
                        .iter()
                        .filter_map(|i| rows.row_data(i.as_u64()? as usize))
                        .collect();
                    if !remaining.is_empty() && remaining.len() < rows.row_count() {
                        ui.set_remaining(model(remaining));
                        return Err("레퍼런스가 포함된 선택입니다.");
                    }
                }
                return Err("캐릭터 편집에서 레퍼런스 해제 필요");
            }
            rows.retain(|r| r["id"] != source);
        }
        let source_label = display(&c.source);
        ui.set_origin(source_label.as_str().into());
        if op == "character-remove" {
            ui.set_context(format!("{source_label}에서만 뺍니다. 오답으로 학습하지 않습니다.").into());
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
                "선택한 위치로 지정합니다.".into()
            } else {
                format!("{source_label}에서 빼고 옮깁니다.").into()
            });
            ui.set_choice(display(&dest).into());
            c.rows = vec![dest];
            self.chosen = vec![0];
            return Ok(());
        }
        ui.set_context(if op == "character-correct" {
            format!("{source_label}에서 빼고 옮길 곳 선택").into()
        } else {
            "클릭으로 지정 · Ctrl+클릭 여러 명".into()
        });

        let mut groups = std::collections::HashMap::<String, usize>::new();
        for row in &rows {
            *groups.entry(text(row, "groupId").into()).or_default() +=
                usize::from(row["kind"] != "extras");
        }
        rows.sort_by_cached_key(|row| {
            (
                text(row, "seriesName").to_lowercase(),
                text(row, "groupName").is_empty(),
                text(row, "groupName").to_lowercase(),
                row["kind"] != "extras",
                text(row, "name").to_lowercase(),
            )
        });
        let mut added = HashSet::new();
        for mut row in rows {
            let group = text(&row, "groupId").to_owned();
            let mut label = display(&row);
            if !group.is_empty() {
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
            if row["kind"] == "extras" {
                label = if group.is_empty() {
                    format!("{}  ›  이 시리즈로 지정", text(&row, "seriesName"))
                } else {
                    format!("{}  ›  이 그룹으로 지정", text(&row, "groupName"))
                };
            }
            if in_series && !current.id.is_empty() && row["id"] == current.id.as_str() {
                label.push_str("   ·   현재");
            }
            if let Some(n) = row["matched"].as_u64().filter(|&n| n > 0) {
                label.push_str(&format!("   ·   {n}장 연결됨"));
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
                    let label = format!(
                        "{} {} {} {}",
                        text(r, "seriesName"),
                        text(r, "groupName"),
                        text(r, "title"),
                        text(r, "name")
                    )
                    .to_lowercase();
                    if r["kind"] == "extras"
                        && r["foldable"] == true
                        && !c.open_groups.contains(text(r, "groupId"))
                    {
                        continue;
                    }
                    if !q.split_whitespace().all(|w| label.contains(w)) {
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
                                "−"
                            } else {
                                "+"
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
        let series = self.chosen.iter()
            .map(|&i| text(&self.characters.rows[i], "seriesId"))
            .collect::<std::collections::HashSet<_>>();
        let owner = if self.characters.source.is_null() {
            &self.characters.series
        } else {
            text(&self.characters.source, "seriesId")
        };
        ui.set_crossing(!owner.is_empty() && series.iter().any(|&id| id != owner));
        ui.set_series_count(series.len() as i32);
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
            ui.set_problem("한 번에 지정할 수 있는 이미지와 캐릭터의 조합은 최대 200개입니다.".into());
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
        Err("읽기 전용")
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
    if ui.get_character_stage() == "create" {
        let child = ui.get_child_name().trim().to_owned();
        let series = if !c.container || !child.is_empty() {
            c.create_id.clone()
        } else if let Some(i) = c.child {
            c.children[i].0.clone()
        } else {
            ui.set_problem("하위 시리즈 선택 또는 새 이름 입력".into());
            return;
        };
        let group = c.group.clone();
        let ids = p.ids.clone();
        let name = ui.get_query();
        let replacement = if ui.get_op() == "character-correct" {
            json!({"name":display(&c.source),"source":target(&c.source),"assetIds":ids})
        } else {
            Value::Null
        };
        drop(p);
        dismiss(app, &state);
        crate::promotion::create(
            app,
            series,
            group,
            ids,
            name.to_string(),
            child,
            replacement,
        );
        return;
    }
    let mut data = json!({"assetIds":p.ids});
    let op = if ui.get_op() == "character-remove" {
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
        if !c.source.is_null() {
            data["source"] = target(&c.source);
            data["includeEstimates"] = true.into();
        }
        if !c.series.is_empty() {
            data["seriesId"] = c.series.clone().into();
        }
        data["targets"] = json!(rows);
        "assign"
    };
    let destination = p.chosen.first().filter(|_| p.chosen.len() == 1).map(|&i| {
        let row = &c.rows[i];
        (
            text(row, "seriesId").to_owned(),
            text(row, "seriesName").to_owned(),
        )
    });
    let count = p.ids.len();
    let generation = p.generation;
    drop(p);
    ui.set_saving(true);
    ui.set_busy(true);
    ui.set_problem(Default::default());
    db.write(
        app,
        move |editor| {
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
            action(editor, op, &data)?;
            Ok(destination
                .map(|(id, name)| (id, name, text(&data["targets"][0], "targetId").to_owned())))
        },
        move |app, result| {
            let ui = app.global::<AssetActions>();
            if state.borrow().generation != generation {
                return;
            }
            ui.set_saving(false);
            ui.set_busy(false);
            if let Err(msg) = result {
                ui.set_pending(false);
                ui.set_confirming(false);
                if app.get_private_mode() {
                    dismiss(&app, &state);
                } else {
                    ui.set_problem(msg.into());
                }
                return;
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
            app.invoke_reload_assets();
            let msg = match op {
                "remove" => format!("이미지 {count}장 연결 해제 완료"),
                _ => format!("이미지 {count}장에 캐릭터 지정 완료"),
            };
            notify(&app, &msg, vec![]);
            if let Ok(Some((id, name, person))) = result {
                ui.set_destination(json!([id, name, person]).to_string().into());
            }
        },
    );
}

pub(super) fn attach(app: &Trial, state: Shared, db: Rc<Library>) {
    let ui = app.global::<AssetActions>();
    ui.on_matches(|names, covers, people| {
        model(
            names
                .iter()
                .enumerate()
                .map(|(i, name)| {
                    let (detail, title) = name.rsplit_once("  ›  ").unwrap_or(("", name.as_str()));
                    crate::MatchRow {
                        name: title.into(),
                        detail: detail.into(),
                        count: -1,
                        kind: 2,
                        character: people,
                        cover: covers.row_data(i).unwrap_or_default(),
                    }
                })
                .collect(),
        )
    });
    let weak = app.as_weak();
    ui.on_visit_destination(move || {
        let app = weak.unwrap();
        let ui = app.global::<AssetActions>();
        if let Ok([id, name, person]) = serde_json::from_str::<[String; 3]>(&ui.get_destination()) {
            ui.set_message(Default::default());
            app.global::<SeriesHub>()
                .set_requested(format!("target:{person}").into());
            app.invoke_visit(2, id.into(), name.into());
        }
    });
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
                    "지정 전 등급 필터 해제 필요"
                } else {
                    "한 번에 최대 200장까지 지정 가능"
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
        ui.set_correcting_rows(rows);
        ui.set_correcting(source.clone());
        ui.set_op(op);
        let p = p.clone();
        library.write(
            &app,
            {
                let root = library.root.clone();
                move |e| {
                    let mut result = action(e, "choices", &data)?;
                    if result["blocked"] == true {
                        if let Some(root) = root {
                            let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())
                                .map_err(|_| STALE)?;
                            result["free"] = json!(crate::library::free_positions(
                                &root,
                                text(&data, "targetId"),
                                &ids
                            ));
                        }
                    }
                    Ok(result)
                }
            },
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
                if !p.characters.container {
                    drop(p);
                    ui.invoke_submit();
                    return;
                }
                ui.set_choice(Default::default());
                ui.set_checked(Default::default());
                ui.set_context(
                    format!(
                        "{}  ·  선택한 이미지로 캐릭터를 직접 만듭니다.",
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
                    if ui.get_op() == "character-correct" || ui.get_count() > 1 || ui.get_crossing()
                    {
                        ui.set_confirming(true);
                        return;
                    }
                    drop(p);
                    ui.set_pending(true);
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
