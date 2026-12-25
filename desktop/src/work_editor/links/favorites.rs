//! The standalone list and the work editor share one revisioned Favorites document.
use super::*;
use crate::FavoriteHub;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Index {
    pub scope: String,
    pub series: String,
    pub chosen: String,
}

/// Pictures the profile panel still has to read for one character.
pub(in crate::work_editor) struct View {
    pub key: String,
    pub cover: String,
    pub folder: String,
    pub focus: f32,
    pub series: String,
    pub works: Vec<String>,
}

struct Card<'a> {
    id: &'a str,
    entry: &'a Value,
    target: &'a Value,
    scope: &'a str,
    series: String,
    label: &'a str,
    name: &'a str,
}

fn root_folder<'a>(mut id: &'a str, folders: &HashMap<&str, &'a Value>) -> Option<&'a str> {
    for _ in 0..folders.len() {
        let row = folders.get(id)?;
        let parent = text(&row["parent"]);
        if parent.is_empty() {
            return (row["container"] == true).then_some(id);
        }
        id = parent;
    }
    None
}
fn option(key: &str, name: &str, count: usize, marked: bool) -> WorkEntry {
    WorkEntry {
        marked,
        ..row(key, name, &count.to_string())
    }
}

impl Index {
    pub(super) fn draw(&self, app: &Trial, ui: &WorkEdit, data: &Value) {
        let folders = list(&data["folders"])
            .iter()
            .map(|v| (text(&v["id"]), v))
            .collect::<HashMap<_, _>>();
        let targets = list(&data["targets"])
            .iter()
            .map(|v| (text(&v["id"]), v))
            .collect::<HashMap<_, _>>();
        let labels = &data["series"];
        let mut cards = list(&data["doc"]["entries"])
            .iter()
            .filter_map(|entry| {
                let id = text(&entry["characterId"]);
                let manual = id.starts_with("manual-");
                let target = if manual {
                    &Value::Null
                } else {
                    *targets.get(id)?
                };
                let name = if manual {
                    text(&entry["name"])
                } else {
                    text(&target["name"])
                };
                let series = text(&target["series"]);
                let label = if manual {
                    text(&entry["seriesName"])
                } else {
                    text(&labels[series])
                }
                .trim();
                let scope = root_folder(series, &folders).unwrap_or_default();
                Some(Card {
                    id,
                    entry,
                    target,
                    name,
                    scope,
                    label,
                    series: if manual {
                        format!("manual:{label}")
                    } else {
                        series.into()
                    },
                })
            })
            .collect::<Vec<_>>();
        let all = self.scope.is_empty() || !cards.iter().any(|c| c.scope == self.scope);
        let mut scopes = vec![option("scope:", "전체", cards.len(), all)];
        for folder in list(&data["folders"]) {
            if folder["container"] != true || folder["parent"].is_string() {
                continue;
            }
            let id = text(&folder["id"]);
            let n = cards.iter().filter(|c| c.scope == id).count();
            if n > 0 {
                scopes.push(option(
                    &format!("scope:{id}"),
                    text(&labels[id]),
                    n,
                    self.scope == id,
                ));
            }
        }
        cards.retain(|c| all || c.scope == self.scope);
        let selected = (!all || self.scope.is_empty())
            && !self.series.is_empty()
            && cards
                .iter()
                .any(|c| c.series == self.series && !c.label.is_empty());
        let mut series = vec![option("series:", "모든 시리즈", cards.len(), !selected)];
        for (i, c) in cards.iter().enumerate() {
            if c.label.is_empty() || cards[..i].iter().any(|v| v.series == c.series) {
                continue;
            }
            series.push(option(
                &format!("series:{}", c.series),
                c.label,
                cards.iter().filter(|v| v.series == c.series).count(),
                selected && self.series == c.series,
            ));
        }
        cards.retain(|c| !selected || c.series == self.series);
        let hub = app.global::<FavoriteHub>();
        // Pictures already on screen stay there while the list is redrawn.
        let shown = hub
            .get_cards()
            .iter()
            .filter(|r| r.art.size().width > 0)
            .map(|r| (r.key.clone(), r))
            .collect::<HashMap<_, _>>();
        let items = cards
            .into_iter()
            .map(|c| {
                let cover = c.entry["coverAssetId"]
                    .as_str()
                    .unwrap_or_else(|| text(&c.target["thumbnail"]));
                let mut card = WorkEntry {
                    focus_y: c.entry["coverY"].as_f64().unwrap_or(50.) as f32,
                    hint: cover.into(),
                    original: text(&c.target["folder"]).into(),
                    marked: c.target["series"].is_string(),
                    ..row(&format!("favorite:{}", c.id), c.name, c.label)
                };
                if let Some(old) = shown.get(&card.key).filter(|old| {
                    old.hint == card.hint
                        && old.original == card.original
                        && old.focus_y == card.focus_y
                }) {
                    card.art = old.art.clone();
                }
                card
            })
            .collect::<Vec<_>>();
        let label = |rows: &[WorkEntry]| {
            rows.iter()
                .find(|r| r.marked)
                .map(|r| r.label.clone())
                .unwrap_or_default()
        };
        hub.set_scope_name(label(&scopes));
        hub.set_series_name(label(&series));
        hub.set_scopes(model(scopes));
        hub.set_series(model(series));
        ui.set_tabs(Default::default());
        show(ui, "favorite-grid", "최애 캐릭터", "", items);
        hub.set_cards(ui.get_items());
        hub.set_ready(true);
    }
}

impl Links {
    /// Fill the profile panel. The visible character stays chosen when the filter allows it.
    pub(super) fn choose(&mut self, app: &Trial, id: &str) {
        let hub = app.global::<FavoriteHub>();
        let cards = hub.get_cards();
        let id = id.strip_prefix("favorite:").unwrap_or(id);
        let i = cards
            .iter()
            .position(|r| r.key.strip_prefix("favorite:") == Some(id))
            .unwrap_or(0);
        let Some(card) = cards.row_data(i) else {
            hub.set_chosen(-1);
            self.view = None;
            return;
        };
        let id = card.key.strip_prefix("favorite:").unwrap_or_default();
        if let Some(index) = &mut self.index {
            index.chosen = id.into();
        }
        let none = Value::Null;
        let entry = find(&self.data["doc"]["entries"], "characterId", id).unwrap_or(&none);
        let target = find(&self.data["targets"], "id", id).unwrap_or(&none);
        let p = &entry["profile"];
        let day = match (p["birthMonth"].as_u64(), p["birthDay"].as_u64()) {
            (Some(m), Some(d)) => format!("{m}월 {d}일"),
            _ => String::new(),
        };
        let height = match p["heightCm"].as_f64() {
            Some(n) => format!("{n}cm"),
            None => String::new(),
        };
        let facts = [
            ("생일", day.as_str()),
            ("키", &height),
            ("성우", text(&p["voiceActor"])),
            ("소속", text(&p["affiliation"])),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| row(k, k, v))
        .collect();
        let works = list(&entry["workIds"])
            .iter()
            .filter_map(|w| find(&self.data["works"], "id", text(w)))
            .collect::<Vec<_>>();
        let other = list(&entry["extraWorks"]).iter().map(text);
        hub.set_name(card.label.clone());
        hub.set_subtitle(
            [text(&p["originalName"]), &card.value]
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join("  ·  ")
                .into(),
        );
        hub.set_facts(model(facts));
        hub.set_intro(text(&p["memo"]).into());
        hub.set_other_works(other.collect::<Vec<_>>().join("\n").into());
        hub.set_folder(card.marked);
        let old = hub.get_works();
        hub.set_works(model(
            works
                .iter()
                .map(|w| {
                    let id = text(&w["id"]);
                    let seen = old.iter().find(|r| r.key == id);
                    WorkEntry {
                        art: seen.map(|r| r.art).unwrap_or_default(),
                        ..row(id, text(&w["name"]), "")
                    }
                })
                .collect(),
        ));
        hub.set_chosen(i as i32);
        self.view = Some(View {
            key: id.into(),
            cover: card.hint.to_string(),
            folder: card.original.to_string(),
            focus: card.focus_y,
            series: text(&target["series"]).into(),
            works: works.iter().map(|w| text(&w["id"]).to_owned()).collect(),
        });
    }

    pub(super) fn reorder(&mut self, app: &Trial, ui: &WorkEdit, to: usize, id: &str) -> Next {
        // Replace only visible slots. A filtered or deleted character keeps its position.
        let mut visible = ui
            .get_items()
            .iter()
            .filter_map(|r| r.key.strip_prefix("favorite:").map(str::to_owned))
            .collect::<Vec<_>>();
        let i = visible
            .iter()
            .position(|v| v == id)
            .ok_or("최애 캐릭터 선택 필요")?;
        if i == to || to >= visible.len() {
            return Ok(None);
        }
        let item = visible.remove(i);
        visible.insert(to, item);
        let entries = list(&self.data["doc"]["entries"]);
        let mut order = visible.iter();
        let mut next = Vec::with_capacity(entries.len());
        for e in entries {
            let shown = visible.iter().any(|v| v == text(&e["characterId"]));
            next.push(if shown {
                let id = order.next().ok_or("최애 목록 새로고침 필요")?;
                find(&self.data["doc"]["entries"], "characterId", id)
                    .ok_or("최애 목록 새로고침 필요")?
                    .clone()
            } else {
                e.clone()
            });
        }
        if order.next().is_some() {
            return Err("최애 목록 새로고침 필요");
        }
        let ids = next
            .iter()
            .map(|e| e["characterId"].clone())
            .collect::<Vec<_>>();
        // Show the new order at once and put the old one back if saving fails.
        self.before = std::mem::replace(&mut self.data["doc"]["entries"], json!(next));
        self.favorites(app, ui, "");
        self.change(json!([{"op":"order","ids":ids}]))
    }

    pub(in crate::work_editor) fn undo_order(&mut self, app: &Trial, ui: &WorkEdit) {
        let before = std::mem::take(&mut self.before);
        if before.is_array() {
            self.data["doc"]["entries"] = before;
            self.favorites(app, ui, "");
        }
    }
}

// Drive the editor state with a generated response. Never resolve account credentials in a check.
pub(crate) async fn check_favorites(app: &Trial, folder: &std::path::Path) {
    let root = folder.join("asset-edits");
    let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    let cover: String = db
        .query_row(
            "SELECT id FROM assets WHERE media_kind='image' AND status='normal' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let doc = json!({
    "revision":17,"entries":[
        {"characterId":"a","profile":{"originalName":"Narae","birthMonth":4,"birthDay":2,"heightCm":162,"memo":"늘 창가 자리에 앉는 사서."},"coverAssetId":cover},
        {"characterId":"manual-1","name":"유리","seriesName":"소나기","workIds":[]},
        {"characterId":"gone"},{"characterId":"b","workIds":["w"]},{"characterId":"c"}
    ]});
    let data = json!({
        "doc":doc,
        "targets":[{"id":"a","name":"나래","series":"s"},{"id":"b","name":"다온","series":"s","thumbnail":cover},{"id":"c","name":"소하","series":"t"},
            {"id":"d","name":"가을","series":"s"},{"id":"e","name":"여름","series":"t"}],
        "series":{"s":"별빛 도서관","t":"열두 번째 역","r":"우리 만화"},
        "folders":[{"id":"s","parent":"r"},{"id":"t","parent":"r"},{"id":"r","container":true}],
        "works":[{"id":"w","name":"별빛 도서관"}]
    });
    let ui = app.global::<WorkEdit>();
    let hub = app.global::<FavoriteHub>();
    let mut state = State::default();
    let (op, _) = state.action(app, "favorite-index", "").unwrap().unwrap();
    assert!(!hub.get_ready());
    state.result(app, &ui, op, data).unwrap();
    assert_eq!(ui.get_items().row_count(), 4);
    let preview = media::Preview::default();
    preview.thumbs(app, Some(root.clone()));
    for _ in 0..100 {
        if ui
            .get_items()
            .iter()
            .filter(|f| f.art.size().width > 0)
            .count()
            == 2
        {
            break;
        }
        crate::bench::delay(20).await;
    }
    assert_eq!(
        ui.get_items()
            .iter()
            .filter(|f| f.art.size().width > 0)
            .count(),
        2
    );
    preview.profile(app, Some(root.clone()), state.links.view.take());
    for _ in 0..100 {
        if hub.get_portrait().size().width > 0 {
            break;
        }
        crate::bench::delay(20).await;
    }
    assert_eq!((hub.get_chosen(), hub.get_name().as_str()), (0, "나래"));
    assert_eq!(hub.get_facts().row_count(), 2);
    assert!(hub.get_portrait().size().width > 0);
    crate::bench::delay(260).await;
    crate::scenario::capture(app, &folder.join("favorite-grid.jpg"));
    // The menu, then a drag that Escape abandons before the drop.
    {
        use slint::platform::{Key, PointerEventButton, WindowEvent};
        let at = |x: f32| slint::LogicalPosition::new(app.get_sidebar_width() + x, 170.);
        let card = at(90.);
        crate::desktop_check::click(app, card.x, card.y, PointerEventButton::Right);
        crate::bench::delay(40).await;
        crate::scenario::capture(app, &folder.join("favorite-menu.jpg"));
        crate::scenario::press(app, Key::Escape);
        let button = PointerEventButton::Left;
        let window = app.window();
        window.dispatch_event(WindowEvent::PointerMoved { position: card });
        window.dispatch_event(WindowEvent::PointerPressed {
            position: card,
            button,
        });
        for position in [at(110.), at(460.)] {
            window.dispatch_event(WindowEvent::PointerMoved { position });
            crate::bench::delay(30).await;
        }
        crate::scenario::capture(app, &folder.join("favorite-drag.jpg"));
        crate::scenario::press(app, Key::Escape);
        window.dispatch_event(WindowEvent::PointerReleased {
            position: at(460.),
            button,
        });
        assert!(ui.get_opened());
        assert_eq!(ui.get_items().row_data(0).unwrap().label, "나래");
    }
    state.action(app, "pick", "scope:r").unwrap();
    assert_eq!(ui.get_items().row_count(), 3);
    state.action(app, "pick", "series:s").unwrap();
    assert_eq!(ui.get_items().row_count(), 2);
    assert!(hub.get_series().iter().any(|f| f.key == "series:t"));
    // Choosing keeps the loaded pictures, and the panel follows.
    state.action(app, "pick", "show:favorite:b").unwrap();
    assert_eq!((hub.get_chosen(), hub.get_name().as_str()), (1, "다온"));
    assert_eq!(hub.get_works().row_count(), 1);
    assert!(ui.get_items().iter().all(|f| f.art.size().width > 0));
    state.action(app, "pick", "favorite:b").unwrap();
    assert_eq!(ui.get_section(), "다온");
    state.action(app, "back", "").unwrap();
    assert_eq!((hub.get_chosen(), ui.get_items().row_count()), (1, 2));
    state.action(app, "pick", "favorite:a").unwrap();
    assert_eq!(ui.get_section(), "나래");
    assert!(ui
        .get_items()
        .iter()
        .any(|r| r.key == "work:w" && r.value.contains("연결 제안") && !r.marked));
    state.action(app, "pick", "work:w").unwrap();
    let (_, profile) = state.action(app, "submit", "").unwrap().unwrap();
    assert_eq!(profile["commands"][0]["set"]["workIds"], json!(["w"]));
    state.action(app, "pick", "work:w").unwrap();
    state.action(app, "back", "").unwrap();
    assert_eq!(ui.get_items().row_count(), 2);
    let (op, payload) = state
        .action(app, "pick", "move:0:favorite:b")
        .unwrap()
        .unwrap();
    assert_eq!(op, "favorite-change");
    assert_eq!(payload["revision"], 17);
    assert_eq!(
        payload["commands"],
        json!([{"op":"order","ids":["b","manual-1","gone","a","c"]}])
    );
    // The new order shows before the answer, and a failed save puts the old one back.
    assert_eq!(ui.get_items().row_data(0).unwrap().label, "다온");
    state.links.undo_order(app, &ui);
    assert_eq!(ui.get_items().row_data(0).unwrap().label, "나래");
    let mut updated = doc;
    updated["entries"].as_array_mut().unwrap().swap(0, 3);
    state.result(app, &ui, op, updated).unwrap();
    assert_eq!(ui.get_items().row_data(0).unwrap().label, "다온");
    state.action(app, "pick", "choose").unwrap();
    state.action(app, "pick", "target:d").unwrap();
    let mut query = ui.get_items().row_data(0).unwrap();
    query.value = "ㅇㄹ".into();
    ui.get_items().set_row_data(0, query);
    state.action(app, "submit", "").unwrap();
    assert!(ui.get_items().iter().any(|r| r.key == "target:e"));
    assert!(!ui.get_items().iter().any(|r| r.key == "target:d"));
    state.action(app, "pick", "target:e").unwrap();
    crate::scenario::capture(app, &folder.join("favorite-add.jpg"));
    let (_, batch) = state.action(app, "pick", "add-picked").unwrap().unwrap();
    assert_eq!(batch["commands"], json!([{"op":"add","ids":["d","e"]}]));
    state.action(app, "back", "").unwrap();
    super::portrait::check_portraits(app, folder, &mut state, &cover).await;
    state.action(app, "back", "").unwrap();
    assert!(!ui.get_opened());
    println!("Scoped Favorites, profile panel, thumbnail loading and filtered order passed");
}

// Use the PC check's real character gallery with a synthetic Favorites reply.
pub(crate) fn check_favorite_folder(app: &Trial, series: &str, id: &str) {
    let ui = app.global::<WorkEdit>();
    let mut state = State::default();
    let (op, _) = state.action(app, "favorite-index", "").unwrap().unwrap();
    state
        .result(
            app,
            &ui,
            op,
            json!({"doc":{"entries":[{"characterId":id}]},
        "targets":[{"id":id,"series":series,"name":"푸른하늘"}],"series":{(series):"이야기"}}),
        )
        .unwrap();
    state
        .action(app, "pick", &format!("favorite:{id}"))
        .unwrap();
    assert!(ui
        .get_items()
        .iter()
        .any(|item| item.key == "favorite-folder"));
    state.action(app, "pick", "favorite-folder").unwrap();
    assert!(!ui.get_opened());
}
