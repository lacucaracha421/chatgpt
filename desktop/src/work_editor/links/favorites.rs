//! The standalone list and the work editor share one revisioned Favorites document.
use super::*;
use chrono::{Datelike, NaiveDate};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Index {
    pub scope: String,
    pub series: String,
}

fn birthday(p: &Value, today: NaiveDate) -> Option<i64> {
    let m = p["birthMonth"].as_u64()? as u32;
    let d = p["birthDay"].as_u64()? as u32;
    (today.year()..=today.year() + 1)
        .filter_map(|year| NaiveDate::from_ymd_opt(year, m, d))
        .map(|day| (day - today).num_days())
        .find(|n| (0..=30).contains(n))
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
    pub(super) fn draw(&self, ui: &WorkEdit, data: &Value) {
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
        let mut tabs = vec![
            row("section", "분류함", ""),
            option("scope:", "전체", cards.len(), all),
        ];
        for folder in list(&data["folders"]) {
            if folder["container"] != true || folder["parent"].is_string() {
                continue;
            }
            let id = text(&folder["id"]);
            let n = cards.iter().filter(|c| c.scope == id).count();
            if n > 0 {
                tabs.push(option(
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
        let after_scopes = tabs.len();
        let mut series = Vec::new();
        for c in &cards {
            if c.label.is_empty() || series.contains(&c.series.as_str()) {
                continue;
            }
            series.push(c.series.as_str());
        }
        if !series.is_empty() {
            tabs.push(row("section", "시리즈", ""));
            tabs.push(option("series:", "전체", cards.len(), !selected));
            for id in series {
                let mut group = cards.iter().filter(|c| c.series == id);
                let first = group.next().unwrap();
                tabs.push(option(
                    &format!("series:{id}"),
                    first.label,
                    1 + group.count(),
                    selected && self.series == id,
                ));
            }
        }
        cards.retain(|c| !selected || c.series == self.series);
        let today = chrono::Local::now().date_naive();
        let mut birthdays = cards
            .iter()
            .filter_map(|c| Some((birthday(&c.entry["profile"], today)?, c)))
            .collect::<Vec<_>>();
        birthdays.sort_by_key(|(days, _)| *days);
        if !birthdays.is_empty() {
            let mut upcoming = vec![row("section", "다가오는 생일", "")];
            for (n, c) in birthdays {
                let when = if n == 0 {
                    "오늘".into()
                } else {
                    format!("D-{n}")
                };
                upcoming.push(row(&format!("favorite:{}", c.id), c.name, &when));
            }
            tabs.splice(after_scopes..after_scopes, upcoming);
        }
        let items = cards
            .into_iter()
            .map(|c| {
                let cover = c.entry["coverAssetId"]
                    .as_str()
                    .unwrap_or_else(|| text(&c.target["thumbnail"]));
                WorkEntry {
                    focus_y: c.entry["coverY"].as_f64().unwrap_or(50.) as f32,
                    hint: cover.into(),
                    original: text(&c.target["folder"]).into(),
                    ..row(&format!("favorite:{}", c.id), c.name, c.label)
                }
            })
            .collect::<Vec<_>>();
        ui.set_tabs(model(tabs));
        show(ui, "favorite-grid", "최애 캐릭터", "", items);
    }
}

impl Links {
    pub(super) fn reorder(&self, ui: &WorkEdit, action: &str, id: &str) -> Next {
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
        let last = visible.len() - 1;
        let to = match action {
            "first" => 0,
            "prev" => i.saturating_sub(1),
            "next" => (i + 1).min(last),
            "last" => last,
            _ => return Err("이동 방향 확인 필요"),
        };
        if i == to {
            return Ok(None);
        }
        let item = visible.remove(i);
        visible.insert(to, item);
        let entries = list(&self.data["doc"]["entries"]);
        let mut order = visible.iter();
        let mut ids = Vec::with_capacity(entries.len());
        for e in entries {
            let key = text(&e["characterId"]);
            ids.push(if visible.iter().any(|v| v == key) {
                order.next().ok_or("최애 목록 새로고침 필요")?.as_str()
            } else {
                key
            });
        }
        if order.next().is_some() {
            return Err("최애 목록 새로고침 필요");
        }
        self.change(json!([{"op":"order","ids":ids}]))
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
    let today = chrono::Local::now().date_naive();
    let doc = json!({
    "revision":17,"entries":[
        {"characterId":"a","profile":{"birthMonth":today.month(),"birthDay":today.day()},"coverAssetId":cover},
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
    let mut state = State::default();
    let (op, _) = state.action(app, "favorite-index", "").unwrap().unwrap();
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
    crate::scenario::capture(app, &folder.join("favorite-grid.jpg"));
    state.action(app, "pick", "scope:r").unwrap();
    assert_eq!(ui.get_items().row_count(), 3);
    state.action(app, "pick", "series:s").unwrap();
    assert_eq!(ui.get_items().row_count(), 2);
    assert!(ui.get_tabs().iter().any(|f| f.key == "series:t"));
    let birthday = ui.get_tabs().iter().find(|f| f.value == "오늘").unwrap();
    state.action(app, "pick", &birthday.key).unwrap();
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
        .action(app, "pick", "first:favorite:b")
        .unwrap()
        .unwrap();
    assert_eq!(op, "favorite-change");
    assert_eq!(payload["revision"], 17);
    assert_eq!(
        payload["commands"],
        json!([{"op":"order","ids":["b","manual-1","gone","a","c"]}])
    );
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
    println!("Scoped Favorites, birthday profile, thumbnail loading and filtered order passed");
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
