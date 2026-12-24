//! One selection of stable asset IDs drives all three PC classification views.
//! Opened from a series page it covers that series and searches the others on
//! demand. Opened from anywhere else, or the viewer, it covers every series.
use super::{notice, notify, Library};
use crate::{AssetActions, ClassPerson, Classification, Promotion, SeriesHub, Trial};
use app_lib::library::{characters::Error, AssignmentUndo};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}
fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}
fn target(v: &Value) -> Value {
    json!({"targetId":v["id"],"expectedFingerprint":v["fingerprint"]})
}
/// Empty extras buckets have no ID until something is assigned to them.
fn key(row: &Value) -> String {
    match text(row, "id") {
        "" => format!("extras:{}:{}", text(row, "seriesId"), text(row, "groupId")),
        id => id.to_owned(),
    }
}
fn assignment_label(row: &Value) -> String {
    let group = text(row, "groupName");
    let name = if row["kind"] == "extras" {
        if group.is_empty() {
            return "시리즈 기타".into();
        }
        "기타"
    } else {
        text(row, "name")
    };
    if group.is_empty() {
        name.to_owned()
    } else {
        format!("{group} › {name}")
    }
}

fn particle(s: &str) -> &'static str {
    let last = s.trim().chars().last().unwrap_or(' ') as u32;
    if (0xac00..=0xd7a3).contains(&last) && !matches!((last - 0xac00) % 28, 0 | 8) {
        "으로"
    } else {
        "로"
    }
}
enum Receipt {
    Assignment(AssignmentUndo),
    Group(String, String),
}

#[derive(Default)]
struct Panel {
    // The open series page, or empty.
    home: String,
    // The series listed first. Changing to another one also moves the folder
    // when the images are known to be in this one.
    series: String,
    located: bool,
    // Where a new character goes when no series is known yet.
    fallback: String,
    all: bool,
    widening: bool,
    entered: bool,
    ids: Vec<String>,
    source: String,
    group: String,
    destination: String,
    choices: Value,
    selected: HashSet<String>,
    recent: Vec<String>,
    pending: Value,
    edit: String,
    other: String,
    preview: Value,
    portraits: HashMap<String, Image>,
    requested: HashSet<String>,
    ticket: usize,
    session: i32,
    dirty: bool,
    undo: Option<Receipt>,
}
struct Controller {
    db: Rc<Library>,
    state: RefCell<Panel>,
}

impl Panel {
    fn row(&self, id: &str) -> Option<&Value> {
        list(&self.choices, "targets")
            .iter()
            .find(|r| !id.is_empty() && key(r) == id)
    }
    /// The series of an image selection made outside a series page.
    fn locate(&mut self, folder: &str) {
        let folders = list(&self.choices, "folders");
        let registered = list(&self.choices, "series");
        let known = |id: &str| registered.iter().any(|s| s["id"] == id);
        let source = self
            .row(&self.source)
            .map(|r| text(r, "seriesId").to_owned());
        let mut at = folder;
        let mut path = vec![];
        while let Some(row) = folders.iter().find(|r| !at.is_empty() && r["id"] == at) {
            if path.len() > folders.len() {
                break;
            }
            path.push(row);
            at = text(row, "parentId");
        }
        let inside = path
            .iter()
            .map(|r| text(r, "id"))
            .find(|id| known(id))
            .map(str::to_owned);
        let suggested = list(&self.choices, "targets")
            .iter()
            .max_by_key(|r| r["matched"].as_u64())
            .filter(|r| r["matched"].as_u64() > Some(0))
            .map(|r| text(r, "seriesId").to_owned());
        let place = source.or(inside);
        self.located = place.is_some();
        self.series = place.or(suggested).unwrap_or_default();
        self.fallback = if !self.series.is_empty() {
            self.series.clone()
        } else if let Some(row) = path.first() {
            if row["isContainer"] == true {
                registered
                    .iter()
                    .find(|s| s["parentId"] == folder)
                    .or(registered.first())
                    .map(|s| text(s, "id").to_owned())
                    .unwrap_or_default()
            } else {
                folder.to_owned()
            }
        } else {
            registered
                .first()
                .map(|s| text(s, "id").to_owned())
                .unwrap_or_default()
        };
    }
    fn series_name(&self) -> String {
        list(&self.choices, "series")
            .iter()
            .find(|s| s["id"] == self.series)
            .map(|s| text(s, "name").to_owned())
            .unwrap_or_default()
    }
    fn group_name(&self, id: &str) -> String {
        list(&self.choices, "groups")
            .iter()
            .find(|r| r["seriesId"] == self.series && r["id"] == id)
            .map(|r| text(r, "name").to_owned())
            .unwrap_or_default()
    }
    fn source_payload(&self) -> Value {
        let Some(row) = self.row(&self.source) else {
            return Value::Null;
        };
        let mut payload = target(row);
        payload["referenceRevision"] = self.choices["referenceCorrection"]["revision"].clone();
        payload
    }
    fn show_groups(&mut self, app: &Trial) {
        let ui = app.global::<Classification>();
        let mut groups = vec![];
        for g in list(&self.choices, "groups")
            .iter()
            .filter(|g| g["seriesId"] == self.series)
        {
            groups.push(ClassPerson {
                id: text(g, "id").into(),
                name: text(g, "name").into(),
                count: list(g, "targetIds").len() as i32,
                chosen: g["id"] == self.group,
                ..Default::default()
            });
        }
        groups.push(ClassPerson {
            name: "그룹 없음".into(),
            count: list(&self.choices, "targets")
                .iter()
                .filter(|r| {
                    r["seriesId"] == self.series
                        && r["kind"] == "character"
                        && text(r, "groupId").is_empty()
                })
                .count() as i32,
            chosen: self.group.is_empty(),
            ..Default::default()
        });
        if ui.get_overlay() != "merge"
            && ui.get_overlay() != "merge-group"
            && (self.destination == self.group
                || !groups.iter().any(|g| g.id.as_str() == self.destination))
        {
            self.destination = groups
                .iter()
                .find(|g| !g.chosen)
                .map(|g| g.id.to_string())
                .unwrap_or_default();
        }
        let name = groups
            .iter()
            .find(|g| g.id.as_str() == self.destination)
            .map(|g| g.name.to_string())
            .unwrap_or_default();
        ui.set_destination(
            if self.group == self.destination && ui.get_mode() == "groups" {
                Default::default()
            } else {
                name.as_str().into()
            },
        );
        ui.set_suffix(particle(&name).into());
        ui.set_groups(model(groups));
        let name = self.group_name(&self.group);
        ui.set_origin(name.as_str().into());
        ui.set_rename(name.into());
    }
    fn render(&self, app: &Trial) {
        let ui = app.global::<Classification>();
        let hub = app.global::<SeriesHub>();
        let q = ui.get_query().trim().to_lowercase();
        let checking = ui.get_mode() == "groups";
        let counts: HashMap<_, _> = hub
            .get_members()
            .iter()
            .map(|m| (m.id.to_string(), m.count))
            .collect();
        let moving = ui.get_mode() == "move";
        let mut people = Vec::new();
        let mut matched = HashMap::new();
        for row in list(&self.choices, "targets") {
            let id = key(row);
            let local = self.series.is_empty() || row["seriesId"] == self.series;
            let extras = row["kind"] != "character";
            if !local && !moving || extras && (!moving || q.is_empty()) {
                continue;
            }
            let hint = row["matched"].as_u64().unwrap_or_default();
            if checking {
                if text(row, "groupId") != self.group {
                    continue;
                }
            } else {
                if (moving && id == self.source) || (!local && q.is_empty() && hint == 0) {
                    continue;
                }
                let place = format!(
                    "{} {}",
                    if local && !self.series.is_empty() {
                        ""
                    } else {
                        text(row, "seriesName")
                    },
                    text(row, "groupName")
                )
                .to_lowercase();
                let name = if extras {
                    String::new()
                } else {
                    text(row, "name").to_lowercase()
                };
                if !q
                    .split_whitespace()
                    .all(|w| name.contains(w) || place.contains(w))
                {
                    continue;
                }
            }
            matched.insert(id.clone(), hint);
            people.push(ClassPerson {
                name: if extras { "기타" } else { text(row, "name") }.into(),
                group: text(row, "groupName").into(),
                place: if local && !self.series.is_empty() {
                    Default::default()
                } else {
                    text(row, "seriesName").into()
                },
                extras,
                count: counts.get(&id).copied().unwrap_or(-1),
                photo: self.portraits.get(&id).cloned().unwrap_or_default(),
                chosen: self.selected.contains(&id),
                id: id.into(),
            });
        }
        people.sort_by_key(|p| {
            (
                p.name.to_lowercase() != q,
                !self.series.is_empty() && !p.place.is_empty(),
                p.extras,
                std::cmp::Reverse(matched.get(p.id.as_str()).copied()),
                self.recent
                    .iter()
                    .position(|id| id == p.id.as_str())
                    .unwrap_or(usize::MAX),
                p.name.to_lowercase(),
            )
        });
        ui.set_selected(self.selected.len() as i32);
        ui.set_people(model(people));
    }
}

impl Controller {
    /// `source` is the character the images leave. Without it, use the open page's.
    fn open(self: &Rc<Self>, app: &Trial, rows: ModelRc<i32>, kind: &str, source: Option<&str>) {
        let hub = app.global::<SeriesHub>();
        let ui = app.global::<Classification>();
        let a = app.global::<AssetActions>();
        let home = app.get_series_id();
        if !app.get_allow_asset_edit()
            || app.get_private_mode()
            || app.get_loading()
            || app.get_series_loading()
            || hub.get_saving()
            || !a.get_op().is_empty()
            || if home.is_empty() {
                rows.row_count() == 0
            } else {
                !hub.get_editable()
            }
        {
            return;
        }
        if app.get_safe_only() {
            notify(app, "분류 관리 전 등급 필터 해제 필요", vec![]);
            return;
        }
        if rows.row_count() > 200 {
            notify(app, "한 번에 최대 200장까지 선택 가능", vec![]);
            return;
        }
        let ids: Vec<_> = rows
            .iter()
            .map(|i| a.invoke_asset_id(i).to_string())
            .collect();
        if ids.iter().any(String::is_empty) {
            notify(app, "선택한 이미지 다시 확인 필요", vec![]);
            return;
        }
        let previews = rows
            .iter()
            .filter(|&i| i >= 0 && i != app.get_masked_index())
            .take(3)
            .filter_map(|i| app.get_previews().row_data(i as usize))
            .collect();
        let current = hub.get_current();
        let page = !home.is_empty()
            && matches!(current.kind.as_str(), "character" | "extras")
            && !hub.get_at_root();
        let source = match source {
            Some(id) => id.to_owned(),
            None if page => current.id.to_string(),
            None => String::new(),
        };
        let from = !source.is_empty();
        // Another series can own a link shown on this page.
        let all = home.is_empty()
            || (from
                && source != current.id.as_str()
                && !hub
                    .get_members()
                    .iter()
                    .chain(hub.get_cards().iter())
                    .any(|m| m.id.as_str() == source));
        let name = if page && source == current.id.as_str() {
            if current.kind == "extras" {
                "기타".into()
            } else {
                current.name.clone()
            }
        } else {
            app.get_facts()
                .characters
                .iter()
                .chain(app.global::<crate::InspectorData>().get_common().iter())
                .find(|l| l.id.as_str() == source)
                .map(|l| l.name)
                .unwrap_or_default()
        };
        let facts = app.get_facts();
        let estimate = from
            && rows.row_count() == 1
            && rows.row_data(0) == Some(app.get_facts_owner())
            && facts.class_state == "estimated"
            && facts.class_target.as_str() == source;
        let requested_group = kind.strip_prefix("group:");
        let group = requested_group.map(str::to_owned).unwrap_or_else(|| {
            if home.is_empty() {
                String::new()
            } else {
                hub.get_selected_group().to_string()
            }
        });
        let mut s = self.state.borrow_mut();
        let ticket = s.ticket + 1;
        let recent = std::mem::take(&mut s.recent);
        *s = Panel {
            ticket,
            recent,
            ids,
            home: home.to_string(),
            series: home.to_string(),
            located: !home.is_empty(),
            fallback: home.to_string(),
            all,
            session: app.get_session(),
            group: group.clone(),
            source,
            ..Default::default()
        };
        hub.invoke_fold();
        ui.set_loading(true);
        ui.set_correcting(from && !s.ids.is_empty());
        ui.set_source(name);
        ui.set_wide(home.is_empty());
        ui.set_estimate(estimate);
        ui.set_place(if home.is_empty() {
            Default::default()
        } else {
            hub.get_name()
        });
        ui.set_previews(model(previews));
        ui.set_count(s.ids.len() as i32);
        ui.set_mode(
            if s.ids.is_empty() {
                if requested_group.is_some() || current.kind == "group" {
                    "groups"
                } else {
                    "character"
                }
            } else {
                "move"
            }
            .into(),
        );
        ui.set_query(Default::default());
        ui.set_overlay(Default::default());
        ui.set_create(Default::default());
        ui.set_feedback(Default::default());
        ui.set_impact(Default::default());
        ui.set_undo(false);
        a.set_batch_undo(false);
        a.set_message(Default::default());
        a.set_op("classification".into());
        ui.set_opened(true);
        let form = app.global::<Promotion>();
        form.set_embedded(true);
        form.set_free(home.is_empty());
        drop(s);
        self.load(
            app,
            if kind == "quick-extra" {
                if group.is_empty() {
                    "extra"
                } else {
                    "group-extra"
                }
            } else {
                kind
            },
        );
    }
    fn load(self: &Rc<Self>, app: &Trial, op: &str) {
        let ui = app.global::<Classification>();
        ui.set_loading(true);
        let s = self.state.borrow();
        let data = json!({"assetIds":s.ids,"targetId":s.source,"seriesId":s.series});
        let ticket = s.ticket;
        let owner = self.clone();
        let kind = op.to_owned();
        let scope = if s.all { "choices" } else { "series-choices" };
        self.db.write(
            app,
            move |e| e.inner.character_action(scope, &data),
            move |app, result| {
                let ui = app.global::<Classification>();
                let mut s = owner.state.borrow_mut();
                if s.ticket != ticket || !ui.get_opened() {
                    return;
                }
                ui.set_loading(false);
                if s.session != app.get_session() || app.get_private_mode() {
                    drop(s);
                    owner.close(&app);
                    return;
                }
                let Ok(data) = result else {
                    ui.set_feedback(result.unwrap_err().into());
                    return;
                };
                s.choices = data;
                if s.home.is_empty() {
                    let folder = if app.get_area() == 0 {
                        app.get_folder_id()
                    } else {
                        Default::default()
                    };
                    s.locate(&folder);
                    ui.set_place(s.series_name().into());
                }
                if !s.source.is_empty() && s.row(&s.source).is_none() {
                    drop(s);
                    owner.close(&app);
                    notify(&app, "캐릭터 목록 변경 · 다시 선택 필요", vec![]);
                    return;
                }
                let correction = &s.choices["referenceCorrection"];
                let n = correction["count"].as_u64().unwrap_or_default();
                let k = list(correction, "assetIds").len() as u64;
                if k > 0 {
                    ui.set_impact(
                        format!(
                            "{} 레퍼런스  {}장 → {}장   ·   {}",
                            ui.get_source(),
                            n,
                            n - k,
                            if correction["ready"] == true && n - k < 5 {
                                "자동 인식 중지"
                            } else if correction["ready"] == true {
                                "자동 인식 유지"
                            } else {
                                "수동 분류"
                            }
                        )
                        .into(),
                    );
                }
                if !s.group.is_empty() && s.group_name(&s.group).is_empty() {
                    s.group.clear();
                }
                let form = app.global::<Promotion>();
                if kind == "groups" && form.get_ready() {
                    form.invoke_update_groups(s.choices["groups"].to_string().into());
                }
                s.show_groups(&app);
                s.render(&app);
                let id = s.source.clone();
                drop(s);
                if kind == "extra" || kind == "group-extra" {
                    owner.run(&app, &kind, -1);
                } else if ui.get_mode() == "character" {
                    owner.form(
                        &app,
                        if app.global::<SeriesHub>().get_current().kind == "character" {
                            &id
                        } else {
                            ""
                        },
                        "",
                    );
                }
            },
        );
    }
    /// A search on a series page also reaches the other series.
    fn widen(self: &Rc<Self>, app: &Trial) {
        let mut s = self.state.borrow_mut();
        if s.all || s.widening || app.global::<Classification>().get_mode() != "move" {
            return;
        }
        s.widening = true;
        let data = json!({"assetIds":s.ids,"targetId":s.source});
        let ticket = s.ticket;
        let owner = self.clone();
        self.db.write(
            app,
            move |e| e.inner.character_action("choices", &data),
            move |app, result| {
                let mut s = owner.state.borrow_mut();
                if s.ticket != ticket || app.get_private_mode() {
                    return;
                }
                s.widening = false;
                let Ok(data) = result else {
                    s.entered = false;
                    return;
                };
                s.choices = data;
                s.all = true;
                s.render(&app);
                let entered = std::mem::take(&mut s.entered);
                drop(s);
                if entered {
                    owner.run(&app, "enter", -1);
                }
            },
        );
    }
    fn form(&self, app: &Trial, id: &str, name: &str) {
        let mut s = self.state.borrow_mut();
        let ui = app.global::<Classification>();
        let p = app.global::<Promotion>();
        if p.get_saving() {
            return;
        }
        p.invoke_reset_form();
        ui.set_overlay(Default::default());
        ui.set_mode("character".into());
        s.edit = id.into();
        ui.set_edit_name(
            s.row(id)
                .map(|r| text(r, "name").into())
                .unwrap_or_default(),
        );
        if !id.is_empty() {
            drop(s);
            app.global::<SeriesHub>().invoke_revise(id.into());
            return;
        }
        let correction = &s.choices["referenceCorrection"];
        let replace = if ui.get_correcting() {
            json!({"source":s.source_payload(),"assetIds":s.ids,"name":ui.get_source().as_str(),
            "referenceIds":correction["assetIds"],"beforeCount":correction["count"],"wasReady":correction["ready"]})
        } else {
            Value::Null
        };
        crate::promotion::create(
            app,
            s.fallback.clone(),
            if s.home.is_empty() {
                String::new()
            } else {
                let current = app.global::<SeriesHub>().get_selected_group();
                if s.group_name(&current).is_empty() {
                    String::new()
                } else {
                    current.to_string()
                }
            },
            s.ids.clone(),
            name.into(),
            String::new(),
            replace,
        );
    }
    fn close(&self, app: &Trial) {
        let mut s = self.state.borrow_mut();
        let ui = app.global::<Classification>();
        let p = app.global::<Promotion>();
        let a = app.global::<AssetActions>();
        s.ticket += 1;
        let dirty = std::mem::take(&mut s.dirty);
        s.portraits.clear();
        s.requested.clear();
        s.choices = Value::Null;
        s.preview = Value::Null;
        ui.set_opened(false);
        ui.set_previews(Default::default());
        ui.set_people(Default::default());
        ui.set_groups(Default::default());
        ui.set_overlay(Default::default());
        ui.set_loading(false);
        ui.set_writing(false);
        a.set_op(Default::default());
        p.set_embedded(false);
        if p.get_open() {
            p.invoke_reset_form();
        }
        app.invoke_finish_asset_command();
        drop(s);
        if dirty {
            p.invoke_updated();
        }
    }
    fn done(&self, app: &Trial, msg: &str, receipt: Option<Receipt>) {
        let ui = app.global::<Classification>();
        let mut s = self.state.borrow_mut();
        s.dirty = true;
        s.undo = receipt;
        let undo = s.undo.is_some();
        ui.set_undo(undo);
        let stay =
            ui.get_stay() && ui.get_mode() == "move" && !s.home.is_empty() && app.get_current() < 0;
        drop(s);
        self.close(app);
        notice(app, msg, vec![], String::new());
        app.global::<AssetActions>().set_batch_undo(undo);
        ui.set_docked(stay);
    }

    fn assign(self: &Rc<Self>, app: &Trial, row: Value, confirmed: bool) {
        let ui = app.global::<Classification>();
        let mut s = self.state.borrow_mut();
        if s.ids.is_empty() {
            return;
        }
        if row["id"] == s.source && !s.source.is_empty() {
            ui.set_feedback("현재 위치와 같은 대상입니다.".into());
            return;
        }
        let crossing = s.located && row["seriesId"] != s.series;
        if (ui.get_correcting() || crossing) && !confirmed {
            let place = |r: &Value| {
                let label = assignment_label(r);
                if crossing {
                    format!("{} › {label}", text(r, "seriesName"))
                } else {
                    label
                }
            };
            ui.set_move_from(if ui.get_correcting() {
                let Some(source) = s.row(&s.source) else {
                    ui.set_feedback("출발 캐릭터 다시 선택 필요".into());
                    return;
                };
                place(source).into()
            } else {
                ui.get_place()
            });
            ui.set_move_to(place(&row).into());
            ui.set_crossing(if crossing {
                text(&row, "seriesName").into()
            } else {
                Default::default()
            });
            s.pending = row;
            ui.set_overlay("confirm".into());
            return;
        }
        let target = if text(&row, "id").is_empty() {
            row.clone()
        } else {
            target(&row)
        };
        let source = if ui.get_correcting() {
            s.source_payload()
        } else {
            Value::Null
        };
        // Images already in the series keep their folder. Others follow the character.
        let data = json!({"seriesId":row["seriesId"],"assetIds":s.ids,"source":source,"targets":[target],
            "includeEstimates":true,"follow":row["seriesId"] != s.home});
        let name = if row["kind"] == "extras" {
            "기타"
        } else {
            text(&row, "name")
        };
        let msg = format!(
            "{}장  ·  {} {}",
            s.ids.len(),
            name,
            if ui.get_correcting() {
                "이동 완료"
            } else {
                "추가 완료"
            }
        );
        let ticket = s.ticket;
        drop(s);
        ui.set_overlay(Default::default());
        ui.set_writing(true);
        let owner = self.clone();
        self.db.write(
            app,
            move |e| {
                e.inner.assign_in_series(&data).map_err(|e| match e {
                    Error::Invalid(msg) => msg,
                    Error::Stale => "분류 변경 감지 · 다시 선택 필요",
                    _ => "분류 저장 실패 · 대상과 이미지 확인 필요",
                })
            },
            move |app, result| {
                let ui = app.global::<Classification>();
                if owner.state.borrow().ticket != ticket {
                    app.set_pending_refresh(true);
                    return;
                }
                ui.set_writing(false);
                match result {
                    Err(msg) => ui.set_feedback(msg.into()),
                    Ok((id, undo)) => {
                        let mut s = owner.state.borrow_mut();
                        s.recent.retain(|k| *k != id);
                        s.recent.insert(0, id);
                        s.recent.truncate(8);
                        drop(s);
                        owner.done(&app, &msg, undo.map(Receipt::Assignment));
                    }
                }
            },
        );
    }
    fn unlink(self: &Rc<Self>, app: &Trial) {
        let ui = app.global::<Classification>();
        let s = self.state.borrow();
        if s.ids.is_empty() || s.source.is_empty() {
            return;
        }
        if ui.get_estimate() {
            drop(s);
            self.close(app);
            app.global::<SeriesHub>().invoke_classify("reject".into());
            return;
        }
        let mut data = s.source_payload();
        data["assetIds"] = json!(s.ids);
        let msg = format!("{}장  ·  {} 연결 해제 완료", s.ids.len(), ui.get_source());
        let ticket = s.ticket;
        drop(s);
        ui.set_writing(true);
        let owner = self.clone();
        self.db.write(
            app,
            move |e| {
                e.inner.unlink_character(&data).map_err(|e| match e {
                    Error::Invalid(msg) => msg,
                    Error::Stale => "연결된 이미지만 해제 가능 · 다시 선택 필요",
                    _ => "연결 해제 실패 · 다시 선택 필요",
                })
            },
            move |app, result| {
                let ui = app.global::<Classification>();
                if owner.state.borrow().ticket != ticket {
                    app.set_pending_refresh(true);
                    return;
                }
                ui.set_writing(false);
                match result {
                    Err(msg) => ui.set_feedback(msg.into()),
                    Ok(undo) => owner.done(&app, &msg, undo.map(Receipt::Assignment)),
                }
            },
        );
    }
    fn group(self: &Rc<Self>, app: &Trial, op: &str) {
        let ui = app.global::<Classification>();
        let mut s = self.state.borrow_mut();
        let series = s.series.clone();
        let mut id = s.group.clone();
        let value = match op {
            "group-create" => {
                id.clear();
                ui.get_create().trim().to_owned()
            }
            "group-rename" => ui.get_rename().trim().to_owned(),
            "group-delete" => String::new(),
            "group-transfer" => {
                json!({"from":s.group,"to":s.destination,"targets":s.selected}).to_string()
            }
            _ => return,
        };
        if (op == "group-rename" || op == "group-create") && value.is_empty() {
            return;
        }
        let op = op.to_owned();
        let ticket = s.ticket;
        s.pending = Value::Null;
        drop(s);
        ui.set_overlay(Default::default());
        ui.set_writing(true);
        let owner = self.clone();
        self.db.write(
            app,
            move |e| {
                let msg = e.inner.edit_series(&op, &series, &id, &value)?;
                Ok((op, msg))
            },
            move |app, result| {
                let ui = app.global::<Classification>();
                let mut s = owner.state.borrow_mut();
                if s.ticket != ticket {
                    app.set_pending_refresh(true);
                    return;
                }
                ui.set_writing(false);
                let Ok((op, msg)) = result else {
                    ui.set_feedback(result.unwrap_err().into());
                    return;
                };
                s.dirty = true;
                s.selected.clear();
                s.undo = if op == "group-transfer" {
                    Some(Receipt::Group(s.series.clone(), msg))
                } else {
                    None
                };
                ui.set_undo(s.undo.is_some());
                ui.set_create(Default::default());
                ui.set_feedback(
                    if op == "group-transfer" {
                        "그룹 이동 완료"
                    } else {
                        "그룹 변경 완료"
                    }
                    .into(),
                );
                drop(s);
                owner.load(&app, "groups");
            },
        );
    }
    fn undo(self: &Rc<Self>, app: &Trial) {
        let ui = app.global::<Classification>();
        let Some(receipt) = self.state.borrow_mut().undo.take() else {
            return;
        };
        ui.set_undo(false);
        ui.set_writing(true);
        let a = app.global::<AssetActions>();
        a.set_batch_undo(false);
        a.set_message(Default::default());
        a.set_saving(true);
        let owner = self.clone();
        self.db.write(
            app,
            move |e| match receipt {
                Receipt::Group(series, token) => e
                    .inner
                    .edit_series("group-transfer", &series, "", &token)
                    .map(|_| ()),
                Receipt::Assignment(token) => e
                    .inner
                    .undo_assignment(token)
                    .map_err(|_| "변경된 항목이 있어 실행 취소 불가"),
            },
            move |app, result| {
                let ui = app.global::<Classification>();
                ui.set_writing(false);
                app.global::<AssetActions>().set_saving(false);
                let msg = result.as_ref().map_or_else(|e| *e, |_| "실행 취소 완료");
                if ui.get_opened() {
                    ui.set_feedback(msg.into());
                    owner.load(&app, "groups");
                } else {
                    notify(&app, msg, vec![]);
                    if result.is_ok() {
                        app.global::<Promotion>().invoke_updated();
                    }
                }
            },
        );
    }
    fn merge(self: &Rc<Self>, app: &Trial, commit: bool) {
        let ui = app.global::<Classification>();
        let p = app.global::<Promotion>();
        let s = self.state.borrow();
        let (keep, other) = if ui.get_survivor() {
            (&s.other, &s.edit)
        } else {
            (&s.edit, &s.other)
        };
        let mut data = json!({"seriesId":s.series,"keepId":keep,"otherId":other,"displayName":p.get_name().trim(),"groupId":s.destination});
        let submit = commit && s.preview["displayName"] == p.get_name().trim();
        if submit {
            data["preview"] = s.preview.clone();
        }
        let ticket = s.ticket;
        drop(s);
        ui.set_merge_summary(Default::default());
        ui.set_overlay("merge".into());
        ui.set_writing(true);
        let owner = self.clone();
        self.db.write(app,move|e|e.inner.character_action(if submit{"merge-characters"}else{"merge-preview"},&data),move|app,result|{
            let ui=app.global::<Classification>();
            let mut s=owner.state.borrow_mut();
            if s.ticket!=ticket {app.set_pending_refresh(true);return;}
            ui.set_writing(false);
            match result {
                Err(msg)=>ui.set_feedback(msg.into()),
                Ok(result) if submit=>{
                    let hub=app.global::<SeriesHub>();
                    if hub.get_current().id.as_str()==text(&s.preview["other"],"id") {
                        hub.set_filter(format!("target:{}",text(&result["target"],"id")).into());
                    }
                    drop(s);owner.done(&app,"캐릭터 통합 완료",None);
                }
                Ok(v)=>{
                    ui.set_merge_summary(format!("{}  {}장   +   {}  {}장    ·    중복 제외 {}장 추가\n{}  ›  {}   ·   총 {}장   ·   레퍼런스 {}장   ·   {}",
                        text(&v["keep"],"displayName"),list(&v["keep"],"linked").len(),text(&v["other"],"displayName"),list(&v["other"],"linked").len(),
                        v["incomingCount"],ui.get_destination(),text(&v,"displayName"),v["total"],v["referenceCount"],
                        if v["recognition"]==true {"자동 인식"}else{"수동 분류"}).into());
                    s.preview=v;
                }
            }
        });
    }
    fn run(self: &Rc<Self>, app: &Trial, op: &str, i: i32) {
        let ui = app.global::<Classification>();
        let p = app.global::<Promotion>();
        if op == "privacy" {
            self.close(app);
            return;
        }
        if app.get_private_mode()
            || !app.get_allow_asset_edit()
            || ui.get_writing()
            || p.get_saving()
        {
            return;
        }
        if op == "close" {
            self.close(app);
            return;
        }
        if op == "undo" {
            self.undo(app);
            return;
        }
        if !ui.get_opened() || ui.get_loading() {
            return;
        }
        if op == "saved" {
            if p.get_register() && !p.get_editing() {
                app.set_folders_ready(false);
                app.invoke_request_folders();
            }
            self.done(
                app,
                if p.get_editing() {
                    "캐릭터 저장 완료"
                } else {
                    "캐릭터 생성 완료"
                },
                None,
            );
            return;
        }
        let mut s = self.state.borrow_mut();
        if app.get_session() != s.session
            || app.get_series_id().as_str() != s.home
            || app.get_safe_only()
        {
            drop(s);
            self.close(app);
            notify(app, "화면 변경 · 다시 선택 필요", vec![]);
            return;
        }
        // A focused search field may still receive Enter behind the review.
        if (ui.get_overlay() == "confirm") != (op == "confirm") {
            return;
        }
        let index = i as usize;
        let person = ui.get_people().row_data(index).unwrap_or_default();
        let group = ui.get_groups().row_data(index).unwrap_or_default();
        ui.set_feedback(Default::default());
        match op {
            "tab" => {
                ui.set_overlay(Default::default());
                ui.set_query(Default::default());
                ui.set_mode(
                    match i {
                        0 => "move",
                        1 => "character",
                        _ => "groups",
                    }
                    .into(),
                );
                if i == 1 && !p.get_open() {
                    let id = if s.ids.is_empty()
                        && app.global::<SeriesHub>().get_current().kind == "character"
                    {
                        s.source.clone()
                    } else {
                        String::new()
                    };
                    drop(s);
                    self.form(app, &id, "");
                    return;
                }
                if i == 2 {
                    s.show_groups(app);
                }
            }
            "move" | "add" => {
                if ui.get_correcting() != (op == "move") && p.get_open() && !p.get_editing() {
                    ui.set_overlay("reset".into());
                    return;
                }
                ui.set_correcting(op == "move");
            }
            "reset" => {
                p.invoke_reset_form();
                ui.set_overlay(Default::default());
                ui.set_correcting(!ui.get_correcting());
            }
            "selector" => {
                ui.set_overlay("selector".into());
                ui.set_query(Default::default());
            }
            "filter" => {
                if !ui.get_query().trim().is_empty() {
                    s.render(app);
                    drop(s);
                    self.widen(app);
                    return;
                }
            }
            "unlink" => {
                drop(s);
                self.unlink(app);
                return;
            }
            "clear-form" => {
                drop(s);
                self.form(app, "", "");
                return;
            }
            "new" | "edit" => {
                let name = ui.get_query().trim().to_owned();
                drop(s);
                self.form(
                    app,
                    if op == "edit" { person.id.as_str() } else { "" },
                    &name,
                );
                return;
            }
            "enter" => {
                let q = ui.get_query().trim().to_owned();
                let people: Vec<_> = ui.get_people().iter().collect();
                // One match, first in this series and then in the others.
                let sole = |here: bool| {
                    let mut found = people
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| !p.extras && (!here || p.place.is_empty()));
                    found.next().filter(|_| found.next().is_none()).map(|p| p.0)
                };
                let hit = people
                    .iter()
                    .position(|m| m.name.eq_ignore_ascii_case(&q))
                    .or_else(|| sole(true))
                    .or_else(|| sole(false));
                if hit.is_none() && !q.is_empty() && !s.all && ui.get_overlay().is_empty() {
                    // The other series are still loading.
                    s.entered = true;
                    drop(s);
                    self.widen(app);
                    return;
                }
                drop(s);
                if let Some(n) = hit {
                    self.run(
                        app,
                        if ui.get_overlay() == "selector" {
                            "edit"
                        } else {
                            "assign"
                        },
                        n as i32,
                    );
                } else if !q.is_empty() {
                    self.form(app, "", &q);
                }
                return;
            }
            "group-extra" | "extra" | "assign" | "confirm" => {
                let row = if op == "confirm" {
                    s.pending.take()
                } else if op == "assign" {
                    s.row(&person.id).cloned().unwrap_or_default()
                } else {
                    let id = if op == "group-extra" {
                        app.global::<SeriesHub>().get_selected_group().to_string()
                    } else {
                        String::new()
                    };
                    list(&s.choices, "targets")
                        .iter()
                        .find(|r| {
                            r["seriesId"] == s.series
                                && r["kind"] == "extras"
                                && text(r, "groupId") == id
                        })
                        .cloned()
                        .unwrap_or_default()
                };
                if row.is_null() {
                    ui.set_feedback("대상 다시 선택 필요".into());
                    return;
                }
                drop(s);
                self.assign(app, row, op == "confirm");
                return;
            }
            "group" => {
                s.group = group.id.to_string();
                s.selected.clear();
                s.show_groups(app);
            }
            "destination" => {
                s.destination = group.id.to_string();
                let merge = ui.get_overlay() == "merge-group";
                ui.set_overlay(if merge { "merge" } else { "" }.into());
                s.show_groups(app);
                if merge {
                    drop(s);
                    self.merge(app, false);
                    return;
                }
            }
            "all" => {
                if s.selected.len() == ui.get_people().row_count() {
                    s.selected.clear();
                } else {
                    s.selected = ui.get_people().iter().map(|m| m.id.to_string()).collect();
                }
            }
            "check" => {
                if !s.selected.remove(person.id.as_str()) {
                    s.selected.insert(person.id.to_string());
                }
            }
            "group-transfer" if ui.get_overlay() != "transfer" => {
                if !s.selected.is_empty() && !ui.get_destination().is_empty() {
                    ui.set_overlay("transfer".into());
                }
                return;
            }
            "group-create" | "group-transfer" | "group-rename" | "group-delete" => {
                drop(s);
                self.group(app, op);
                return;
            }
            "duplicate" => {
                // Outside a series page the form picks the series itself.
                let series = p.get_series_name();
                let Some(row) = list(&s.choices, "targets")
                    .iter()
                    .find(|r| {
                        (if s.home.is_empty() {
                            r["seriesName"] == series.as_str()
                        } else {
                            r["seriesId"] == s.series
                        }) && r["kind"] == "character"
                            && text(r, "name").eq_ignore_ascii_case(p.get_name().trim())
                            && r["id"] != s.edit
                    })
                    .cloned()
                else {
                    ui.set_feedback("기존 캐릭터 목록 새로고침 필요".into());
                    return;
                };
                if !p.get_editing() {
                    if s.ids.is_empty() {
                        drop(s);
                        self.form(app, text(&row, "id"), "");
                    } else {
                        drop(s);
                        self.assign(app, row, false);
                    }
                    return;
                }
                if p.get_added() > 0 || p.get_removed() > 0 || !p.get_new_group().is_empty() {
                    ui.set_feedback("통합 전 이미지와 새 그룹 변경을 먼저 저장하십시오.".into());
                    return;
                }
                s.other = text(&row, "id").into();
                ui.set_merge_other(text(&row, "name").into());
                ui.set_survivor(true);
                // Merging an ungrouped profile into an existing character should
                // not silently remove the surviving character from its group.
                s.destination = if p.get_group_index() == 0
                    && s.row(&s.edit)
                        .is_some_and(|r| text(r, "groupId").is_empty())
                {
                    text(&row, "groupId").into()
                } else {
                    list(&s.choices, "groups")
                        .iter()
                        .find(|g| {
                            g["seriesId"] == s.series && g["name"] == p.get_group_name().as_str()
                        })
                        .map(|g| text(g, "id").into())
                        .unwrap_or_default()
                };
                ui.set_overlay("merge".into());
                s.show_groups(app);
                drop(s);
                self.merge(app, false);
                return;
            }
            "merge-preview" | "merge-characters" => {
                drop(s);
                self.merge(app, op == "merge-characters");
                return;
            }
            _ => return,
        }
        s.render(app);
    }

    fn portraits(self: &Rc<Self>, app: &Trial, start: i32, end: i32) {
        let Some(root) = self.db.root.clone() else {
            return;
        };
        let ui = app.global::<Classification>();
        if !ui.get_opened() || app.get_private_mode() || app.get_safe_only() {
            return;
        }
        let Ok(mut s) = self.state.try_borrow_mut() else {
            return;
        };
        let ticket = s.ticket;
        let mut work = vec![];
        let members = app.global::<SeriesHub>().get_members();
        for person in ui
            .get_people()
            .iter()
            .take(end.max(0) as usize)
            .skip(start.max(0) as usize)
        {
            let id = person.id.to_string();
            if !s.requested.insert(id.clone()) {
                continue;
            }
            let photo = s
                .row(&id)
                .map(|r| text(r, "thumbnailAssetId"))
                .unwrap_or_default()
                .to_owned();
            let photo = if photo.is_empty() {
                members
                    .iter()
                    .find(|m| m.id == person.id)
                    .map(|m| m.thumbnail_id.to_string())
                    .unwrap_or_default()
            } else {
                photo
            };
            if !photo.is_empty() {
                work.push((id, photo));
            }
        }
        if work.is_empty() {
            return;
        }
        drop(s);
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = work
                .into_iter()
                .filter_map(|(id, p)| Some((id, crate::promotion::thumb(&root, &p, false)?)))
                .collect::<Vec<_>>();
            let _ = tx.send(result);
        });
        let weak = app.as_weak();
        let owner = self.clone();
        slint::spawn_local(async move {
            let Ok(loaded) = rx.await else {
                return;
            };
            let Some(app) = weak.upgrade() else {
                return;
            };
            let mut s = owner.state.borrow_mut();
            if ticket != s.ticket || app.get_private_mode() || app.get_safe_only() {
                return;
            }
            for (id, pixels) in loaded {
                s.portraits.insert(id, Image::from_rgb8(pixels));
            }
            let rows = app.global::<Classification>().get_people();
            for (i, mut p) in rows.iter().enumerate() {
                if p.photo.size().width == 0 {
                    if let Some(photo) = s.portraits.get(p.id.as_str()) {
                        p.photo = photo.clone();
                        rows.set_row_data(i, p);
                    }
                }
            }
        })
        .unwrap();
    }
}
pub(super) fn attach(app: &Trial, db: Rc<Library>) {
    let owner = Rc::new(Controller {
        db,
        state: Default::default(),
    });
    let (weak, c) = (app.as_weak(), owner.clone());
    app.global::<SeriesHub>()
        .on_classify_batch(move |rows, kind| c.open(&weak.unwrap(), rows, &kind, None));
    let (weak, c) = (app.as_weak(), owner.clone());
    app.global::<Classification>()
        .on_start(move |rows, source| c.open(&weak.unwrap(), rows, "classify", Some(&source)));
    let (weak, c) = (app.as_weak(), owner.clone());
    app.global::<Classification>()
        .on_run(move |op, i| c.run(&weak.unwrap(), &op, i));
    let (weak, c) = (app.as_weak(), owner.clone());
    app.global::<Classification>()
        .on_range(move |a, b| c.portraits(&weak.unwrap(), a, b));
    let weak = app.as_weak();
    app.global::<Promotion>()
        .on_managed_back(move || weak.unwrap().global::<Classification>().invoke_back());
}
