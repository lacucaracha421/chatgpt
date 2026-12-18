use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Default, Clone)]
pub(super) struct Item {
    pub id: String,
    pub title: String,
    pub original: String,
    pub provider: String,
    pub art: String,
    pub tab: usize,
    pub wished: bool,
    pub outside: bool,
    pub events: Vec<String>,
    pub group: String,
    pub heading: String,
    pub date: String,
    pub countdown: String,
    pub subtitle: String,
    pub info: String,
    pub note: String,
    pub detail: String,
    pub available: Vec<i32>,
    pub announced: Vec<i32>,
    pub undated: Vec<i32>,
    pub rank: u8,
    pub sort_date: Option<NaiveDate>,
}
#[derive(Default)]
pub(super) struct Data {
    pub items: Vec<Item>,
    pub checked: [String; 2],
    pub warning: String,
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn rows(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn day(v: &Value) -> Option<NaiveDate> {
    v.as_str()?.get(..10)?.parse().ok()
}
fn countdown(d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => "오늘".into(),
        n if n > 0 => format!("D-{n}"),
        _ => String::new(),
    }
}
fn stamp(d: NaiveDate, today: NaiveDate) -> String {
    let year = if d.year() == today.year() {
        String::new()
    } else {
        format!("{}.", d.year())
    };
    format!("{year}{}.{}", d.month(), d.day())
}
fn date_label(v: &Value, today: NaiveDate) -> String {
    let Some(d) = day(&v["date"]) else {
        return "미정".into();
    };
    match v["precision"].as_str() {
        Some("exact") => stamp(d, today),
        Some("month") => format!("{}월 중", d.month()),
        Some("quarter") => format!("{} Q{}", d.year(), d.month0() / 3 + 1),
        Some("year") => format!("{}년 중", d.year()),
        _ => "미정".into(),
    }
}
fn event_line(e: &Value) -> String {
    let token = |v: &Value| match v.as_str() {
        None | Some("tbd") => "미정".to_owned(),
        Some(s) => s.to_owned(),
    };
    let now = token(&e["currentValue"]);
    match e["kind"].as_str() {
        Some("date_changed") => format!("발매일 변경  {} → {now}", token(&e["previousValue"])),
        Some("released") => format!("발매됨  {now}"),
        _ => format!("발매일 공개  {now}"),
    }
}

fn category(v: &Value) -> Option<(usize, &'static str)> {
    match v["kind"].as_str() {
        Some("game") => Some((1, "게임")),
        Some("movie") => Some((2, "영화")),
        Some("anime") => Some((3, "애니")),
        _ => None,
    }
}

pub(crate) fn home_wishes(raw: &Value, today: NaiveDate) -> Vec<crate::library::releases::Release> {
    rows(&raw["wishlist"])
        .iter()
        .filter_map(|v| {
            let date = day(&v["date"])?;
            if v["precision"] != "exact"
                || (date <= today && v["muted"] == true)
                || (date > today && v["released"] == true)
            {
                return None;
            }
            Some(crate::library::releases::Release {
                work_id: text(&v["id"]),
                title: text(&v["title"]),
                date,
                kind: category(v)?.1.into(),
                source: "발매 캘린더".into(),
                detail: "관심 목록".into(),
                interest: Some((text(&v["provider"]), text(&v["cover"]))),
            })
        })
        .collect()
}

pub(super) fn calendar(raw: &Value, today: NaiveDate, focus: &str) -> Data {
    let mut data = Data::default();
    let mut problems = vec![];
    for s in rows(&raw["calendar"]["sources"]) {
        data.checked[0] = data.checked[0].clone().max(text(&s["fetchedAt"]));
        if s["errorCode"].is_string() {
            problems.push(match s["provider"].as_str() {
                Some("igdb") => "게임",
                Some("tmdb_tv") => "애니",
                _ => "영화",
            });
        }
    }
    if !problems.is_empty() {
        data.warning = format!("{} 일정을 갱신하지 못했어요.", problems.join(" · "));
    }
    let wishes: BTreeMap<_, _> = rows(&raw["wishlist"])
        .iter()
        .map(|r| (text(&r["id"]), r))
        .collect();
    let entries = rows(&raw["calendar"]["entries"]);
    let known: BTreeSet<_> = entries.iter().map(|e| text(&e["id"])).collect();
    for (v, outside) in entries.iter().map(|v| (v, false)).chain(
        wishes
            .iter()
            .filter(|(id, _)| !known.contains(*id))
            .map(|(_, v)| (*v, true)),
    ) {
        let id = text(&v["id"]);
        let wish = wishes.get(&id).copied();
        let focused = !focus.is_empty() && id == focus && wish.is_some();
        let v = if focused { wish.unwrap() } else { v };
        let Some((tab, kind)) = category(v) else {
            continue;
        };
        let mut item = Item {
            id,
            title: text(&v["title"]),
            original: text(&v["originalTitle"]),
            art: text(&v["cover"]),
            provider: text(&v["provider"]),
            tab,
            outside,
            wished: wish.is_some(),
            date: date_label(v, today),
            ..Default::default()
        };
        let start = today - Duration::days(7);
        if let Some(d) = day(&v["date"]).filter(|_| v["precision"] != "tbd") {
            let (yr, m, q) = (d.year(), d.month(), d.month0() / 3 + 1);
            let end = match v["precision"].as_str() {
                Some("quarter") => q * 3,
                Some("year") => 12,
                _ => m,
            };
            if !focused && (yr, end) < (start.year(), start.month()) {
                continue;
            }
            item.sort_date = Some(d);
            if v["precision"] == "exact" && d < today {
                if d < start && !focused {
                    continue;
                }
                if d < start {
                    item.group = "-1".into();
                    item.heading = "지난 발매".into();
                    item.outside = true;
                } else {
                    item.group = "0".into();
                    item.heading = "지난 7일".into();
                }
            } else if v["precision"] == "quarter" {
                item.group = format!("{yr}-{end:02}-b");
                item.heading = format!("{yr}년 {q}분기 · 월 미정");
            } else if v["precision"] == "year" {
                item.group = format!("9999-{yr}");
                item.heading = format!("{yr}년 · 시기 미정");
            } else {
                item.group = format!("{yr}-{m:02}-a");
                item.heading = if today.year() == yr {
                    format!("{m}월")
                } else {
                    format!("{yr}년 {m}월")
                };
                if v["precision"] == "exact" {
                    item.countdown = countdown(d, today);
                }
            }
        } else {
            item.group = "z".into();
            item.heading = "발매일 미정".into();
        }
        let platforms = rows(&v["platforms"])
            .iter()
            .map(text)
            .collect::<Vec<_>>()
            .join(" · ");
        item.subtitle = if platforms.is_empty() {
            kind.to_owned()
        } else if v["port"] == true {
            format!("이식 · {platforms}")
        } else {
            platforms
        };
        let mut lines = vec![];
        if let Some(w) = wish {
            for e in rows(&w["unread"]) {
                item.events.push(text(&e["id"]));
                lines.push(event_line(e));
            }
        }
        item.note = lines.first().cloned().unwrap_or_default();
        for r in rows(&v["dates"]) {
            let label = format!(
                "{}  {}  {}",
                date_label(r, today),
                text(&r["platform"]),
                text(&r["region"])
            );
            if !lines.contains(&label) {
                lines.push(label);
            }
        }
        item.detail = lines.join("\n");
        data.items.push(item);
    }
    data.items
        .sort_by(|a, b| a.group.cmp(&b.group).then(a.sort_date.cmp(&b.sort_date)));
    data
}

fn ranges(volumes: &BTreeSet<i64>) -> String {
    let mut iter = volumes.iter().copied().peekable();
    let mut result = vec![];
    while let Some(first) = iter.next() {
        let mut end = first;
        while iter.peek() == Some(&(end + 1)) {
            end = iter.next().unwrap();
        }
        result.push(if first == end {
            format!("{first}권")
        } else {
            format!("{first}–{end}권")
        });
    }
    result.join(", ")
}
pub(super) fn books(raw: &Value, today: NaiveDate) -> Data {
    let mut data = Data::default();
    let mut inbox = HashMap::<String, Vec<&Value>>::new();
    for e in rows(&raw["inbox"]) {
        inbox.entry(text(&e["collectionId"])).or_default().push(e);
    }
    for b in rows(&raw["board"]) {
        if b["releaseWatch"]["enabled"] != true {
            continue;
        }
        let id = text(&b["collectionId"]);
        let Some(title) = raw["names"][&id].as_str() else {
            continue;
        };
        let events = inbox.remove(&id).unwrap_or_default();
        let note = events
            .iter()
            .map(|e| {
                format!(
                    "{} {}권",
                    if e["provider"] == "mangadex" {
                        "일본"
                    } else {
                        "정발"
                    },
                    e["event"]["volumeNumber"]
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let base = Item {
            id: id.clone(),
            title: title.into(),
            note,
            events: events.iter().map(|e| text(&e["event"]["id"])).collect(),
            ..Default::default()
        };
        let owned = |edition: Option<i64>| {
            rows(&b["ownedVolumes"])
                .iter()
                .find(|o| edition.is_some() && o["editionIndex"].as_i64() == edition)
                .and_then(|o| o["count"].as_i64())
        };
        let schedule = &b["releaseSchedule"];
        let kr = &schedule["kakao"];
        let jp = &schedule["mangadex"];
        let start = data.items.len();
        for (i, v) in [kr, jp].iter().enumerate() {
            data.checked[i] = data.checked[i].clone().max(text(&v["checkedAt"]));
        }
        let mut released = BTreeSet::new();
        let mut pending = vec![];
        let mut latest = None;
        let count = owned(kr["editionIndex"].as_i64());
        let mut last_kr = None;
        for volume in rows(&kr["volumes"]) {
            let Some(n) = volume["volumeNumber"].as_i64() else {
                continue;
            };
            last_kr = last_kr.max(Some(n));
            if n <= count.unwrap_or(0) {
                continue;
            }
            let date = day(&volume["date"]);
            if date.map_or(volume["status"] == "released", |d| d <= today) {
                released.insert(n);
                latest = latest.max(date);
            } else {
                pending.push((date, n, volume["status"] == "upcoming"));
            }
        }
        pending.sort_by_key(|(d, n, _)| (d.is_none(), *d, *n));
        if !released.is_empty() || !pending.is_empty() {
            let mut row = base.clone();
            row.subtitle = count
                .map(|n| format!("{n}권 소장"))
                .unwrap_or_else(|| "소장 기록 없음".into());
            row.info = ranges(&released);
            row.available = released.iter().map(|&v| v as i32).collect();
            for (date, number, upcoming) in &pending {
                if date.is_some() || *upcoming {
                    row.announced.push(*number as i32);
                } else {
                    row.undated.push(*number as i32);
                }
            }
            if !pending.is_empty() {
                let details = pending
                    .iter()
                    .map(|(date, n, _)| {
                        let when = date
                            .map(|d| format!("{} 예정", stamp(d, today)))
                            .unwrap_or_else(|| "발매일 미정".into());
                        format!("{n}권   {when}")
                    })
                    .collect::<Vec<_>>();
                row.detail = details.join("\n");
            }
            row.sort_date = pending.first().and_then(|p| p.0).or(latest);
            if let Some((date, n, _)) = pending.first() {
                if let Some(d) = date {
                    row.date = format!("{n}권  {} 예정", stamp(*d, today));
                    row.countdown = countdown(*d, today);
                } else {
                    row.date = format!("{n}권  발매일 미정");
                }
                if pending.len() > 1 {
                    row.date.push_str(&format!(" 외 {}권", pending.len() - 1));
                }
            } else if let Some(d) = latest {
                row.date = format!("{} 발매", stamp(d, today));
            } else {
                row.date = "발매일 미정".into();
            }
            data.items.push(row);
        }
        let mut listed = BTreeMap::new();
        let mut edition = None;
        let mut highest = None;
        for volume in rows(&jp["volumes"]) {
            let Some(n) = volume["volumeNumber"].as_i64() else {
                continue;
            };
            let ix = volume["editionIndex"].as_i64();
            listed.entry(n).or_insert(ix);
            if ix.is_some() && Some(n) > highest {
                highest = Some(n);
                edition = ix;
            }
        }
        if let Some(n) = jp["latestVolume"]
            .as_i64()
            .or_else(|| listed.keys().next_back().copied())
        {
            let mut nums: BTreeSet<_> = listed.keys().copied().collect();
            nums.insert(n);
            if let Some(k) = last_kr {
                nums.extend(k + 1..=n);
            }
            for event in &events {
                if event["provider"] == "mangadex" {
                    if let Some(i) = event["event"]["volumeNumber"].as_i64().filter(|i| *i <= n) {
                        nums.insert(i);
                    }
                }
            }
            nums.retain(|i| *i > owned(listed.get(i).copied().flatten().or(edition)).unwrap_or(0));
            let mut row = base.clone();
            row.tab = 1;
            row.info = ranges(&nums);
            row.available = nums.iter().map(|&v| v as i32).collect();
            row.subtitle = owned(edition)
                .map(|k| format!("{k}권 소장"))
                .unwrap_or_else(|| "소장 기록 없음".into());
            row.date = format!("일본 최신 {n}권");
            if let Some(k) = last_kr.filter(|k| *k < n) {
                row.countdown = format!("한국보다 {}권 앞섬", n - k);
            }
            data.items.push(row);
        }
        if start == data.items.len() && !events.is_empty() {
            let mut row = base;
            row.tab = 2;
            row.date = "그 밖의 새 알림".into();
            row.info = row.note.clone();
            row.note.clear();
            data.items.push(row);
        }
    }
    for item in &mut data.items {
        item.rank = if item.tab == 2 {
            3
        } else if !item.events.is_empty() {
            0
        } else if !item.available.is_empty() {
            1
        } else {
            2
        };
    }
    data.items.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then_with(|| match (a.sort_date, b.sort_date) {
                (Some(x), Some(y)) if a.rank == 2 => x.cmp(&y),
                _ => b.sort_date.cmp(&a.sort_date),
            })
            .then(a.title.cmp(&b.title))
    });
    data
}

pub(super) fn sample(books_mode: bool) -> Data {
    let today = NaiveDate::from_ymd_opt(2026, 10, 31).unwrap();
    if books_mode {
        let mut names = BTreeMap::new();
        let mut board = vec![];
        for (title, n, j) in [
            ("여름의 편지", 2, 5),
            ("하루의 끝", 4, 7),
            ("작은 우체국", 8, 12),
            ("바다 건너 숲", 3, 3),
        ] {
            names.insert(title, title);
            let jp = (1..=j)
                .map(|k| json!({"volumeNumber":k,"editionIndex":1}))
                .collect::<Vec<_>>();
            let owned = match n {
                8 => 3,
                3 => 2,
                _ => n - 2,
            };
            let mut korean = (1..=n)
                .map(|k| json!({"volumeNumber":k,"date":"2026-10-29"}))
                .collect::<Vec<_>>();
            if n != 4 {
                korean.push(json!({"volumeNumber":n+1,"date":format!("2026-11-{n:02}")}));
            }
            board.push(json!({
                "collectionId":title,"releaseWatch":{"enabled":true},
                "ownedVolumes":[{"editionIndex":0,"count":owned},{"editionIndex":1,"count":n}],
                "releaseSchedule":{
                    "kakao":{"editionIndex":0,"volumes":korean},
                    "mangadex":{"latestVolume":j,"volumes":jp}
                }
            }));
        }
        names.insert("muted", "달빛 정원");
        board.push(json!({"collectionId":"muted","releaseWatch":{"enabled":false}}));
        return books(
            &json!({"names":names,"board":board,"inbox":[
                {"collectionId":"여름의 편지","provider":"kakao","event":{"volumeNumber":2,"id":"notice"}},
                {"collectionId":"muted","provider":"kakao","event":{"volumeNumber":1,"id":"previous","detectedAt":"2026-10-30"}}
            ]}),
            today,
        );
    }
    calendar(&sample_calendar(), today, "")
}

pub(super) fn sample_calendar() -> Value {
    let entries=[("하늘 정원","game","10-27"),("새벽 열차","movie","10-31"),("열두 번째 역","game","10-31"),("바람의 소리","anime","11-02"),("산책자의 지도","movie","11-03"),("숲의 경계","game","11-03"),("은하의 조각","anime","11-06"),("한낮의 별","movie","11-08"),("안개 항구","game","11-12"),("파도의 노래","movie","12-01")].map(|(name,kind,date)|json!({"id":name,"title":name,"kind":kind,"date":format!("2026-{date}"),"precision":"exact","platforms":if kind=="game"{vec!["PC","Switch"]}else{vec![]}}));
    let mut wish = entries[1].clone();
    wish["unread"] = json!([{"id":"event","kind":"released","currentValue":"2026-10-31"}]);
    json!({"calendar":{"entries":entries},"wishlist":[wish]})
}
