//! AV-only projection. Slint objects stay on the UI thread, database and image work do not.
use crate::{asset_actions::editing::editor, home_notes::Editor, works, Av, AvField, AvRow, Trial};
use app_lib::library::PcPerformerSession;
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{Datelike, Local};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, sync::Arc};

type Pixels = SharedPixelBuffer<Rgba8Pixel>;
type Result<T> = std::result::Result<T, &'static str>;
fn rows<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default().trim()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn image(p: Option<Pixels>) -> Image {
    p.map(Image::from_rgba8).unwrap_or_default()
}
fn photo(v: &Value, max: u32) -> Option<Pixels> {
    let (_, encoded) = text(&v["dataUrl"]).split_once(',')?;
    works::decode_image(&STANDARD.decode(encoded).ok()?, max, false)
}
fn cropped(p: &Pixels, rect: &Value) -> Option<Pixels> {
    let coord =
        |key: &str, len: u32| (rect[key].as_f64().unwrap_or_default() * len as f64).round() as u32;
    let (w, h) = (p.width(), p.height());
    let (x, y) = (coord("x", w), coord("y", h));
    let (cw, ch) = (
        coord("w", w).min(w.saturating_sub(x)),
        coord("h", h).min(h.saturating_sub(y)),
    );
    if cw == 0 || ch == 0 {
        return None;
    }
    let mut out = Pixels::new(cw, ch);
    for (i, row) in out.make_mut_slice().chunks_mut(cw as usize).enumerate() {
        let start = ((y + i as u32) * w + x) as usize;
        row.copy_from_slice(&p.as_slice()[start..start + cw as usize]);
    }
    Some(out)
}

pub(crate) fn display(p: &Value) -> (&str, &str) {
    let name = text(&p["displayName"]);
    let roman = [
        text(&p["stashdbProfile"]["name"]),
        text(&p["profile"]["name"]),
    ]
    .into_iter()
    .find(|v| {
        v.chars().any(|c| c.is_ascii_alphabetic())
            && v.chars()
                .filter(|c| c.is_alphabetic())
                .all(|c| c.is_ascii_alphabetic())
    });
    let name = if name.chars().any(|c| ('가'..='힣').contains(&c)) {
        name
    } else {
        roman.unwrap_or(name)
    };
    let ja = text(&p["nameJa"]);
    (name, if ja == name { "" } else { ja })
}
fn age(p: &Value) -> (String, String) {
    let birth = text(&p["birthDate"]);
    let mut parts = birth.split('-');
    let Some(year) = parts.next().and_then(|v| v.parse::<i32>().ok()) else {
        return Default::default();
    };
    let now = Local::now();
    let mut age = now.year() - year;
    let label = if let (Some(m), Some(d)) = (parts.next(), parts.next()) {
        if (now.month(), now.day()) < (m.parse().unwrap_or(0), d.parse().unwrap_or(0)) {
            age -= 1
        }
        format!("만 {age}세")
    } else {
        format!("{year}년생")
    };
    (format!("{age:04}"), label)
}
fn fact(label: &str, value: String) -> AvField {
    AvField {
        label: label.into(),
        value: value.into(),
        ..Default::default()
    }
}

fn profile_facts(profile: &Value, row: &AvRow) -> Vec<AvField> {
    let mut facts = Vec::new();
    let birth = text(&profile["birthDate"]);
    if !birth.is_empty() {
        let age = age(profile).1;
        let value = if age.starts_with("만 ") {
            format!("{birth}   {age}")
        } else {
            birth.to_owned()
        };
        facts.push(fact(
            if birth.len() == 4 {
                "출생 연도"
            } else {
                "생년월일"
            },
            value,
        ));
    }
    if let Some(h) = profile["heightCm"].as_i64() {
        facts.push(fact("키", format!("{h} cm")));
    }
    let sizes = [("bandIn", "B"), ("waistIn", "W"), ("hipIn", "H")]
        .into_iter()
        .filter_map(|(k, s)| profile[k].as_f64().map(|n| format!("{s}{:.0}", n * 2.54)))
        .collect::<Vec<_>>();
    if !sizes.is_empty() {
        facts.push(fact("신체 치수", sizes.join("   ")));
    }
    let mut bust = Vec::new();
    let cup = text(&profile["cup"]);
    if !cup.is_empty() {
        bust.push(format!("{cup}컵"));
    }
    match text(&profile["breastType"]) {
        "NATURAL" => bust.push("자연".into()),
        "FAKE" => bust.push("수술".into()),
        _ => {}
    }
    if !bust.is_empty() {
        facts.push(fact("가슴", bust.join(" · ")));
    }
    match (
        profile["careerStart"].as_i64(),
        profile["careerEnd"].as_i64(),
    ) {
        (Some(a), Some(b)) => facts.push(fact("활동 기간", format!("{a} – {b}년"))),
        (Some(a), None) => facts.push(fact("활동 시작", format!("{a}년"))),
        (None, Some(b)) => facts.push(fact("활동 종료", format!("{b}년"))),
        _ => {}
    }
    let mut aliases = Vec::new();
    for name in
        std::iter::once(text(&profile["name"])).chain(list(&profile["aliases"]).iter().map(text))
    {
        if !name.is_empty()
            && !name.eq_ignore_ascii_case(&row.title)
            && !name.eq_ignore_ascii_case(&row.sub)
            && !aliases
                .iter()
                .any(|other: &&str| other.eq_ignore_ascii_case(name))
        {
            aliases.push(name);
        }
    }
    if !aliases.is_empty() {
        facts.push(fact("다른 이름", aliases.join(" · ")));
    }
    facts
}

struct Person {
    row: AvRow,
    search: String,
    keys: [String; 6],
    labels: [String; 6],
    count: usize,
}
#[derive(Default)]
struct State {
    ready: bool,
    serial: u64,
    session: PcPerformerSession,
    people: HashMap<String, Person>,
    cast: HashMap<String, Vec<String>>,
    page: Value,
    covers: HashMap<String, Image>,
    previous: Vec<String>,
    merge: Value,
}
#[derive(Default)]
struct Data {
    index: Value,
    page: Value,
    photos: HashMap<String, Pixels>,
    covers: HashMap<String, Pixels>,
    result: Value,
    preview: Option<Pixels>,
}
fn sample(id: &str) -> Data {
    let mut data = Data::default();
    let people = json!([{"id":"alpha","displayName":"가람","nameJa":"カラム",
        "profile":{"birthDate":"1991-05-01","heightCm":166,"careerStart":2017,
            "aliases":["Garam","カラム"],"bandIn":33,"waistIn":24,"hipIn":35,"cup":"C",
            "urls":[{"site":"홈페이지","url":"https://example.org/"}]}},
        {"id":"beta","displayName":"유진","nameJa":"ユジン"}]);
    data.index = json!({"people":people,"credits":[{"collectionId":"sample-film-1","personId":"alpha"},{"collectionId":"sample-film-2","personId":"alpha"},{"collectionId":"sample-film-2","personId":"beta"},{"collectionId":"sample-film-3","personId":"beta"}],"favorites":["alpha"]});
    if !id.is_empty() {
        let a = usize::from(id == "beta");
        if a == 0 {
            data.preview = works::decode(None, "sample-film-3", 780);
        }
        data.page = json!({"person":people[a],"state":{"profileFieldsSupported":true,"mergeSupported":true},"coPerformers":[{"id":people[1-a]["id"],"count":1}],
            "works":[{"collectionId":format!("sample-film-{}",1+2*a),"productCode":if a==0{"TEST-001"}else{"TEST-003"},"releaseDate":"2026-01-05","solo":true},{"collectionId":"sample-film-2","productCode":"TEST-002","releaseDate":"2025-08-04","solo":false}],
            "stats":{"workCount":2,"firstRelease":"2025-08-04","lastRelease":"2026-01-05"},"labels":[{"name":"스튜디오","count":2}]});
        if a == 0 {
            data.page["person"]["portrait"] = json!({"kind":"commons","author":"예시 작가","license":"CC BY 4.0","sourceUrl":"https://example.org/photo"});
        }
    }
    data
}
impl Data {
    fn read(
        root: Option<PathBuf>,
        writer: Option<Arc<Editor>>,
        session: PcPerformerSession,
        id: &str,
        op: &str,
        arg: &str,
        payload: Value,
        refresh: bool,
    ) -> Result<Self> {
        let mut d = Self::default();
        if root.is_some() {
            let db = editor(root.clone(), writer)?;
            let db = &db.inner;
            if !op.is_empty() {
                d.result = db.performer_action(&session, id, op, arg, payload)?;
                if matches!(op, "commons" | "photo" | "find" | "detail" | "merge-check") {
                    d.preview = photo(&d.result, 900);
                    return Ok(d);
                }
            }
            if refresh {
                d.index = db.performer_index()?;
            }
            if !id.is_empty() {
                d.page = db.performer_page(id)?;
                // Keep only the open portrait at detail resolution. Cover crops
                // already use a 1024 px source in the credit index.
                d.preview = photo(&d.page["person"]["portrait"], 1024);
            }
        } else {
            d = sample(id);
            if !refresh {
                d.index = Value::Null;
            }
        }
        let path = root.as_deref();
        let artworks = d
            .index
            .get_mut("works")
            .map(Value::take)
            .unwrap_or_default();
        if let Some(people) = d.index.get_mut("people").and_then(Value::as_array_mut) {
            for person in people {
                let id = text(&person["id"]).to_owned();
                let portrait = person["portrait"].take();
                let pic = if portrait["kind"] == "crop" {
                    list(&artworks)
                        .iter()
                        .find(|w| w[2] == portrait["artworkId"])
                        .and_then(|w| works::decode(path, text(&w[0]), 1024))
                        .and_then(|p| cropped(&p, &portrait["rect"]))
                } else {
                    photo(&portrait, 320)
                };
                if let Some(p) = pic {
                    d.photos.insert(id, p);
                }
            }
        }
        if d.index.is_object() {
            d.index["works"] = artworks;
        }
        for w in list(&d.page["works"]) {
            let film = text(&w["collectionId"]);
            if let Some(p) = works::decode(path, film, 360) {
                d.covers.insert(film.to_owned(), p);
            }
        }
        Ok(d)
    }
}
impl State {
    fn index(&mut self, mut data: Data) {
        let dates: HashMap<_, _> = list(&data.index["works"])
            .iter()
            .map(|v| (text(&v[0]), text(&v[1])))
            .collect();
        self.cast.clear();
        self.people.clear();
        let mut totals = HashMap::new();
        for c in list(&data.index["credits"]) {
            let (work, id) = (text(&c["collectionId"]), text(&c["personId"]));
            let cast = self.cast.entry(work.to_owned()).or_default();
            if cast.iter().any(|v| v == id) {
                continue;
            }
            cast.push(id.to_owned());
            let (count, date) = totals.entry(id).or_insert((0usize, ""));
            *count += 1;
            *date = (*date).max(dates.get(work).copied().unwrap_or_default());
        }
        for p in list(&data.index["people"]) {
            let id = text(&p["id"]);
            let (count, date) = totals.get(id).copied().unwrap_or_default();
            let (name, sub) = display(p);
            let profile = &p["profile"];
            let (age, age_label) = age(profile);
            let height = profile["heightCm"].as_i64().unwrap_or_default();
            let cup = text(&profile["cup"]).to_uppercase();
            let keys = [
                format!("{count:08}"),
                name.to_lowercase(),
                age,
                if height > 0 {
                    format!("{height:04}")
                } else {
                    String::new()
                },
                cup.clone(),
                date.into(),
            ];
            let labels = [
                format!("{count}편"),
                format!("{count}편"),
                age_label,
                format!("{height}cm"),
                format!("{cup}컵"),
                date.into(),
            ];
            let row = AvRow {
                id: id.into(),
                title: name.into(),
                sub: sub.into(),
                info: labels[0].as_str().into(),
                art: image(data.photos.remove(id)),
                marked: list(&data.index["favorites"]).iter().any(|v| v == id),
            };
            let search = format!(
                "{} {} {} {} {} {}",
                name,
                sub,
                text(&p["displayName"]),
                profile["name"],
                profile["aliases"],
                p["stashdbProfile"]["aliases"]
            )
            .to_lowercase();
            self.people.insert(
                id.into(),
                Person {
                    row,
                    keys,
                    labels,
                    count,
                    search,
                },
            );
        }
        self.ready = true;
    }
    fn filter(&self, av: &Av) {
        let query = av.get_query().trim().to_lowercase();
        let sort = av.get_sort() as usize;
        let mut people: Vec<_> = self
            .people
            .values()
            .filter(|p| (!av.get_stars() || p.row.marked) && p.search.contains(&query))
            .collect();
        people.sort_by(|a, b| {
            let (x, y) = (&a.keys[sort], &b.keys[sort]);
            x.is_empty()
                .cmp(&y.is_empty())
                .then_with(|| {
                    if av.get_ascending() {
                        x.cmp(y)
                    } else {
                        y.cmp(x)
                    }
                })
                .then(b.count.cmp(&a.count))
                .then(a.keys[1].cmp(&b.keys[1]))
                .then(a.row.id.as_str().cmp(b.row.id.as_str()))
        });
        av.set_people(rows(
            people
                .into_iter()
                .map(|p| {
                    let mut r = p.row.clone();
                    if sort > 1 {
                        r.info = if p.keys[sort].is_empty() {
                            "정보 없음".into()
                        } else {
                            format!("{} · {}", p.labels[sort], p.labels[0]).into()
                        };
                    }
                    r
                })
                .collect(),
        ));
        av.set_cast(rows(
            self.cast
                .get(av.get_work().as_str())
                .into_iter()
                .flatten()
                .filter_map(|id| self.people.get(id).map(|p| p.row.clone()))
                .collect(),
        ));
        let mut works = list(&self.page["works"])
            .iter()
            .filter(|w| match av.get_cast_filter() {
                1 => w["solo"] == true,
                2 => w["solo"] != true,
                _ => true,
            })
            .collect::<Vec<_>>();
        let oldest = av.get_oldest();
        works.sort_by(|a, b| {
            let (a, b) = (text(&a["releaseDate"]), text(&b["releaseDate"]));
            a.is_empty()
                .cmp(&b.is_empty())
                .then_with(|| if oldest { a.cmp(b) } else { b.cmp(a) })
        });
        av.set_films(rows(
            works
                .into_iter()
                .map(|w| {
                    let id = text(&w["collectionId"]);
                    let code = text(&w["productCode"]);
                    AvRow {
                        id: id.into(),
                        title: if code.is_empty() {
                            text(&w["name"])
                        } else {
                            code
                        }
                        .into(),
                        sub: text(&w["releaseDate"]).into(),
                        info: if w["role"] == "director" {
                            "감독"
                        } else if w["solo"] == true {
                            "단독 출연"
                        } else {
                            "공동 출연"
                        }
                        .into(),
                        art: self.covers.get(id).cloned().unwrap_or_default(),
                        ..Default::default()
                    }
                })
                .collect(),
        ));
    }

    fn show(&self, av: &Av, portrait: Option<Pixels>) {
        self.filter(av);
        let p = &self.page["person"];
        let id = text(&p["id"]);
        let Some(person) = self.people.get(id) else {
            return;
        };
        let mut row = person.row.clone();
        let state = &self.page["state"];
        let profile = if state["profile"].is_object() {
            &state["profile"]
        } else if self.page["provider"]["status"] == "matched" {
            &self.page["provider"]
        } else {
            &p["profile"]
        };
        if let Some(pixels) = portrait {
            row.art = Image::from_rgba8(pixels);
        }
        let (credit, url) = attribution(&p["portrait"]);
        av.set_portrait_source(credit.into());
        av.set_portrait_link(url.into());
        av.set_facts(rows(profile_facts(profile, &row)));
        av.set_links(!list(&profile["urls"]).is_empty());
        av.set_profile(row);
        av.set_memo(text(&p["memo"]).into());

        let stats = &self.page["stats"];
        av.set_total(list(&self.page["works"]).len() as i32);
        let first = text(&stats["firstRelease"]);
        let last = text(&stats["lastRelease"]);
        let mut summary = Vec::new();
        match (first, last) {
            ("", "") => {}
            ("", date) | (date, "") => summary.push(format!("발매일  {date}")),
            (a, b) if a == b => summary.push(format!("발매일  {a}")),
            (a, b) => summary.push(format!("발매 기간  {a} – {b}")),
        }
        if let Some(score) = stats["averageScore"].as_f64() {
            summary.push(format!("평균 평점  {score:.1}"));
        }
        av.set_stats(summary.join("   ·   ").into());
        av.set_related(rows(
            list(&self.page["coPerformers"])
                .iter()
                .filter_map(|p| {
                    let mut row = self.people.get(text(&p["id"]))?.row.clone();
                    row.info = format!("{}편", p["count"]).into();
                    Some(row)
                })
                .collect(),
        ));
        av.set_labels(rows(
            list(&self.page["labels"])
                .iter()
                .map(|v| fact(text(&v["name"]), format!("{}편", v["count"])))
                .collect(),
        ));
        let conflict = &state["profileConflicts"][0];
        av.set_conflict(text(&conflict["operationId"]).into());
        av.set_overwrite(conflict["code"] == "revisionConflict");
        av.set_failed_merge(text(&state["mergeConflicts"][0]["operationId"]).into());
        av.set_editable(state["profileFieldsSupported"] == true && conflict.is_null());
        av.set_mergeable(state["mergeSupported"] == true && state["mergePending"] != true);
        av.set_status(
            if !conflict.is_null() {
                "프로필 변경 충돌"
            } else if !list(&state["mergeConflicts"]).is_empty() {
                "배우 합치기 실패"
            } else if state["mergePending"] == true {
                "배우 합치기 대기 중"
            } else if state["profilePending"] == true {
                "프로필 동기화 대기 중"
            } else {
                text(&state["profileMessage"])
            }
            .into(),
        );
    }
    fn fields(&self) -> Vec<AvField> {
        let p = &self.page["state"];
        [
            ("displayName", "표시 이름"),
            ("nameJa", "일본어 이름"),
            ("birthDate", "생년월일"),
            ("heightCm", "키 (cm)"),
            ("bandIn", "가슴 (cm)"),
            ("waistIn", "허리 (cm)"),
            ("hipIn", "엉덩이 (cm)"),
            ("cup", "컵"),
            ("breastType", "유형"),
            ("careerStart", "활동 시작 연도"),
            ("careerEnd", "활동 종료 연도"),
            ("urls", "링크"),
        ]
        .into_iter()
        .map(|(k, label)| {
            let v = field_value(p, k);
            let value = if k == "urls" {
                list(v)
                    .iter()
                    .map(|v| format!("{} {}", text(&v["site"]), text(&v["url"])))
                    .collect::<Vec<_>>()
                    .join(" | ")
            } else if k.ends_with("In") {
                v.as_f64()
                    .map(|n| format!("{:.0}", n * 2.54))
                    .unwrap_or_default()
            } else if v.is_number() {
                v.to_string()
            } else {
                text(v).to_owned()
            };
            AvField {
                key: k.into(),
                label: label.into(),
                value: value.into(),
                overridden: p["profileOverrides"].get(k).is_some(),
                reset: false,
            }
        })
        .collect()
    }
    fn changes(&self, av: &Av) -> Result<Value> {
        let mut changes = json!({});
        let mut expected = json!({});
        let p = &self.page["state"];
        for (f, old) in av.get_fields().iter().zip(self.fields()) {
            if !f.reset && f.value == old.value {
                continue;
            }
            let k = old.key.as_str();
            let v = f.value.trim();
            changes[k] = if f.reset {
                json!({"reset":true})
            } else if v.is_empty() {
                if k == "displayName" {
                    return Err("표시 이름 입력 필요");
                }
                Value::Null
            } else if k == "urls" {
                let mut items = Vec::new();
                for link in v.split('|') {
                    let (site, url) = link
                        .trim()
                        .rsplit_once(' ')
                        .ok_or("사이트 이름과 주소는 공백으로 구분")?;
                    items.push(json!({"site":site,"url":url}));
                }
                json!(items)
            } else if k.ends_with("In") || k == "heightCm" || k.starts_with("career") {
                let n = v.parse::<i64>().map_err(|_| "숫자 입력 필요")?;
                if k.ends_with("In") {
                    json!((n as f64 / 2.54).round() as i64)
                } else {
                    json!(n)
                }
            } else {
                json!(v)
            };
            expected[k] = json!({"value":field_value(p,k),"overridden":old.overridden});
        }
        Ok(json!({"changes":changes,"expected":expected}))
    }
}
fn field_value<'a>(p: &'a Value, k: &str) -> &'a Value {
    if matches!(k, "displayName" | "nameJa") {
        &p[k]
    } else {
        &p["profile"][k]
    }
}
fn option(action: &str, id: &str, title: &str, sub: &str) -> AvRow {
    AvRow {
        id: id.into(),
        title: title.into(),
        sub: sub.into(),
        info: action.into(),
        ..Default::default()
    }
}
fn options(av: &Av, modal: &str, items: Vec<AvRow>) {
    av.set_modal(modal.into());
    av.set_options(rows(items));
}
fn profile_actions(av: &Av, v: &Value) {
    let mut items = vec![
        option("find", "", "이름으로 검색", ""),
        option("refresh", "", "프로필 새로고침", text(&v["name"])),
    ];
    for c in list(&v["candidates"]) {
        items.push(option(
            "choose",
            text(&c["stashdbId"]),
            text(&c["name"]),
            &format!(
                "{}   {}",
                text(&c["birthDate"]),
                list(&c["aliases"])
                    .iter()
                    .map(text)
                    .collect::<Vec<_>>()
                    .join(" · ")
            ),
        ));
    }
    if !list(&v["candidates"]).is_empty() {
        items.push(option("dismiss", "", "검색 결과 없음", ""));
    }
    if !text(&v["stashdbId"]).is_empty() {
        items.push(option("confirm-unlink", "", "연결 해제", text(&v["name"])));
    }
    options(av, "provider", items)
}

struct Hub {
    app: slint::Weak<Trial>,
    root: Option<PathBuf>,
    writer: Box<dyn Fn() -> Option<Arc<Editor>>>,
    state: RefCell<State>,
}
impl Hub {
    fn request(self: &Rc<Self>, op: &str, arg: &str, payload: Value) {
        let app = self.app.unwrap();
        let av = app.global::<Av>();
        let mut state = self.state.borrow_mut();
        state.serial += 1;
        let token = state.serial;
        let session = state.session.clone();
        let refresh = !state.ready || !op.is_empty();
        let id = av.get_person().to_string();
        av.set_busy(true);
        av.set_error("".into());
        let (send, receive) = futures_channel::oneshot::channel();
        let writer = (self.writer)();
        let root = self.root.clone();
        let task = op.to_owned();
        let target = arg.to_owned();
        std::thread::spawn(move || {
            let _ = send.send(Data::read(
                root, writer, session, &id, &task, &target, payload, refresh,
            ));
        });
        let hub = self.clone();
        let op = op.to_owned();
        let arg = arg.to_owned();
        slint::spawn_local(async move {
            let result = receive
                .await
                .unwrap_or(Err("배우 정보 불러오기 실패"));
            let Some(app) = hub.app.upgrade() else { return };
            let av = app.global::<Av>();
            let mut s = hub.state.borrow_mut();
            if s.serial != token
                || app.get_private_mode()
                || !app.get_works_open()
                || app.get_work_category() != 4
            {
                return;
            }
            av.set_busy(false);
            let mut d = match result {
                Ok(d) => d,
                Err(e) => {
                    av.set_error(e.into());
                    return;
                }
            };
            let v = &d.result;
            match op.as_str() {
                "find" => {
                    profile_actions(&av, v);
                    av.set_notice(
                        if list(&v["candidates"]).is_empty() {
                            "검색 결과 없음"
                        } else {
                            "연결할 배우 선택"
                        }
                        .into(),
                    );
                }
                "detail" => {
                    let mut items = av
                        .get_options()
                        .iter()
                        .filter(|r| r.info != "photo" && r.info != "detail")
                        .collect::<Vec<_>>();
                    for (i, pic) in list(&v["images"]).iter().enumerate() {
                        items.push(option(
                            "photo",
                            text(&pic["id"]),
                            &format!("StashDB 사진 {}", i + 1),
                            &format!("{} × {}", pic["width"], pic["height"]),
                        ));
                    }
                    if list(&v["images"]).is_empty() {
                        av.set_notice("연결된 사진 없음".into());
                    }
                    options(&av, "photos", items)
                }
                "photo" | "commons" => {
                    if d.preview.is_none() {
                        av.set_error("사진 읽기 실패".into());
                        return;
                    }
                    av.set_preview(image(d.preview));
                    av.set_modal(format!("use-{op}").into());
                    av.set_notice(
                        format!(
                            "{}  {}  {}",
                            text(&v["author"]),
                            text(&v["license"]),
                            text(&v["sourceUrl"])
                        )
                        .into(),
                    );
                }
                "merge-check" => {
                    av.set_target(arg.into());
                    av.set_notice(
                        format!(
                            "‘{}’ 기록을 ‘{}’에 합치고 기존 항목을 제거합니다. 이 작업은 되돌릴 수 없습니다.",
                            display(&v[1]).0,
                            display(&v[0]).0
                        )
                        .into(),
                    );
                    av.set_modal("merge".into());
                    s.merge = d.result;
                }
                _ => {
                    av.set_modal("".into());
                    av.set_notice("".into());
                    s.page = d.page.take();
                    s.covers = std::mem::take(&mut d.covers)
                        .into_iter()
                        .map(|(k, p)| (k, Image::from_rgba8(p)))
                        .collect();
                    let portrait = d.preview.take();
                    if d.index.is_object() {
                        s.index(d);
                    }
                    s.show(&av, portrait);
                }
            }
        })
        .unwrap();
    }

    fn action(self: &Rc<Self>, op: &str, arg: &str) -> Result<()> {
        let app = self.app.unwrap();
        let av = app.global::<Av>();
        if av.get_busy() || !av.get_shown() || av.get_person().is_empty() || app.get_private_mode()
        {
            return Ok(());
        }
        if !app.get_allow_asset_edit() && !matches!(op, "links" | "url") {
            return Err("읽기 전용");
        }
        av.set_error("".into());
        av.set_notice("".into());
        let mut s = self.state.borrow_mut();
        let mut payload = Value::Null;
        let mut arg = arg.to_string();
        match op {
            "links" => {
                let urls = [
                    &s.page["state"]["profile"],
                    &s.page["person"]["profile"],
                    &s.page["provider"],
                ]
                .into_iter()
                .find_map(|p| p["urls"].as_array());
                let items = urls
                    .into_iter()
                    .flatten()
                    .map(|v| {
                        option(
                            "url",
                            text(&v["url"]),
                            v["site"].as_str().unwrap_or(text(&v["site"]["name"])),
                            text(&v["url"]),
                        )
                    })
                    .collect();
                options(&av, "links", items);
                return Ok(());
            }
            "url" => {
                let url = safe_link(&arg).ok_or("열 수 없는 주소")?;
                if self.root.is_some() {
                    let weak = self.app.clone();
                    let person = av.get_person().to_string();
                    std::thread::spawn(move || {
                        if webbrowser::open(url.as_str()).is_err() {
                            let _ = weak.upgrade_in_event_loop(move |app| {
                                let av = app.global::<Av>();
                                if !app.get_private_mode() && av.get_person() == person.as_str() {
                                    av.set_error("원본 링크 열기 실패".into());
                                }
                            });
                        }
                    });
                }
                return Ok(());
            }
            "edit" => {
                av.set_fields(rows(s.fields()));
                av.set_modal("fields".into());
                av.set_notice("생년월일은 YYYY-MM-DD 형식으로 입력합니다. 유형은 NATURAL, FAKE, NA 중 하나를 선택하고 여러 링크는 | 로 구분합니다.".into());
                return Ok(());
            }
            "fields" => {
                payload = s.changes(&av)?;
                if payload["changes"] == json!({}) {
                    av.set_modal("".into());
                    return Ok(());
                }
            }
            "provider" => {
                profile_actions(&av, &s.page["provider"]);
                return Ok(());
            }
            "confirm-unlink" | "confirm-remove-photo" => {
                av.set_modal(op.trim_start_matches("confirm-").into());
                av.set_notice(
                    if op == "confirm-unlink" {
                        "StashDB 프로필 연결을 해제합니다."
                    } else {
                        "지정한 프로필 사진을 삭제합니다."
                    }
                    .into(),
                );
                return Ok(());
            }
            "photos" => {
                let mut items = vec![option("detail", "", "StashDB 사진 불러오기", "")];
                if s.page["person"]["wikidataId"].is_string() {
                    items.push(option("commons", "", "Wikimedia Commons 사진", ""));
                }
                for pic in list(&s.page["sources"]) {
                    let mut item = option(
                        "crop-start",
                        text(&pic["artworkId"]),
                        text(&pic["name"]),
                        text(&pic["productCode"]),
                    );
                    item.art = s
                        .covers
                        .get(text(&pic["collectionId"]))
                        .cloned()
                        .unwrap_or_default();
                    items.push(item);
                }
                if !s.page["person"]["portrait"].is_null() {
                    items.push(option("confirm-remove-photo", "", "사진 삭제", ""));
                }
                options(&av, "photos", items);
                return Ok(());
            }
            "crop-start" => {
                let pic = av
                    .get_options()
                    .iter()
                    .find(|v| {
                        v.id == arg.as_str() && v.info == "crop-start" && v.art.size().width > 0
                    })
                    .ok_or("표지 읽기 실패")?;
                av.set_preview(pic.art);
                av.set_target(arg.into());
                av.set_size(0.65);
                av.set_cx(0.5);
                av.set_cy(0.5);
                av.set_notice("표지에서 위치 선택 · 휠로 크기 조절".into());
                av.set_modal("crop".into());
                return Ok(());
            }
            "crop" => {
                let size = av.get_preview().size();
                let edge = size.width.min(size.height) as f32 * av.get_size();
                let (w, h) = (edge / size.width as f32, edge / size.height as f32);
                payload = json!({"x":(av.get_cx()-w/2.).clamp(0.,1.-w),"y":(av.get_cy()-h/2.).clamp(0.,1.-h),"w":w,"h":h});
            }
            "merge-list" => {
                let mut items = s
                    .people
                    .values()
                    .filter(|p| p.row.id != av.get_person())
                    .map(|p| {
                        let mut r = p.row.clone();
                        r.info = "merge-check".into();
                        r
                    })
                    .collect::<Vec<_>>();
                items.sort_by(|a, b| a.title.as_str().cmp(b.title.as_str()));
                options(&av, "merge-list", items);
                av.set_notice("현재 배우에 합칠 항목 선택".into());
                return Ok(());
            }
            "merge" => payload = s.merge.take(),
            "resolve" => {
                payload = json!(arg == "1");
                arg = av.get_conflict().to_string();
            }
            _ => {}
        }
        drop(s);
        self.request(op, &arg, payload);
        Ok(())
    }
}

fn safe_link(raw: &str) -> Option<url::Url> {
    let value = url::Url::parse(raw).ok()?;
    (matches!(value.scheme(), "http" | "https")
        && value.host_str().is_some()
        && value.username().is_empty()
        && value.password().is_none())
    .then_some(value)
}

fn attribution(photo: &Value) -> (String, String) {
    let source = match text(&photo["kind"]) {
        "crop" => return ("표지에서 자름".into(), String::new()),
        "commons" => {
            let value = |key: &str, fallback: &str| {
                let s = text(&photo[key]);
                if s.is_empty() {
                    fallback.to_owned()
                } else {
                    s.to_owned()
                }
            };
            format!(
                "Wikimedia Commons  ·  {}  ·  {}",
                value("author", "저작자 미상"),
                value("license", "라이선스 미상")
            )
        }
        "stashdb" => "StashDB".to_owned(),
        _ => return Default::default(),
    };
    let link = safe_link(text(&photo["sourceUrl"]))
        .map(|url| url.to_string())
        .unwrap_or_default();
    (source, link)
}

fn close_page(av: &Av) {
    av.set_person(Default::default());
    av.set_profile(Default::default());
    av.set_memo(Default::default());
    av.set_draft(Default::default());
    av.set_labels(Default::default());
    av.set_facts(Default::default());
    av.set_total(0);
    av.set_stats(Default::default());
    av.set_status(Default::default());
    av.set_conflict(Default::default());
    av.set_failed_merge(Default::default());
    av.set_fields(Default::default());
    av.set_options(Default::default());
    av.set_related(Default::default());
    av.set_films(Default::default());
    av.set_modal(Default::default());
    av.set_target(Default::default());
    av.set_notice(Default::default());
    av.set_error(Default::default());
    av.set_preview(Default::default());
    av.set_cast_filter(0);
    av.set_oldest(false);
    av.set_portrait_source(Default::default());
    av.set_portrait_link(Default::default());
}
pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    let hub = Rc::new(Hub {
        app: app.as_weak(),
        root,
        writer: Box::new(writer),
        state: RefCell::new(State::default()),
    });
    let av = app.global::<Av>();
    av.set_available(true);
    let h = hub.clone();
    av.on_load(move || {
        let app = h.app.unwrap();
        if app.get_private_mode() || !app.get_works_open() || app.get_work_category() != 4 {
            return;
        }
        let av = app.global::<Av>();
        if h.state.borrow().ready {
            h.state.borrow().filter(&av);
        } else if !av.get_busy() {
            h.request("", "", Value::Null);
        }
    });
    let h = hub.clone();
    av.on_filter(move || h.state.borrow().filter(&h.app.unwrap().global::<Av>()));
    let h = hub.clone();
    av.on_pick(move |id| {
        let app = h.app.unwrap();
        let av = app.global::<Av>();
        if av.get_busy()
            || app.get_private_mode()
            || !h.state.borrow().people.contains_key(id.as_str())
        {
            return;
        }
        let mut s = h.state.borrow_mut();
        if av.get_behind() {
            s.previous.clear();
        } else if !av.get_person().is_empty() {
            s.previous.push(av.get_person().to_string());
        }
        drop(s);
        close_page(&av);
        av.set_behind(false);
        av.set_person(id);
        h.request("", "", Value::Null);
    });
    let h = hub.clone();
    av.on_back(move || {
        let app = h.app.unwrap();
        let av = app.global::<Av>();
        let mut s = h.state.borrow_mut();
        if av.get_busy() && !av.get_modal().is_empty() {
            return;
        }
        av.set_error(Default::default());
        if !av.get_modal().is_empty() {
            av.set_modal(Default::default());
            av.set_preview(Default::default());
            av.set_notice(Default::default());
            av.set_options(Default::default());
            s.merge = Value::Null;
            return;
        }
        s.serial += 1;
        av.set_busy(false);
        if av.get_person().is_empty() {
            av.set_grid(false);
            return;
        }
        close_page(&av);
        s.page = Value::Null;
        s.covers.clear();
        if let Some(id) = s.previous.pop() {
            drop(s);
            av.set_person(id.into());
            h.request("", "", Value::Null);
        } else if app.get_work_dialog() {
            av.set_behind(true);
        }
    });
    let h = hub.clone();
    av.on_clear(move || {
        let app = h.app.unwrap();
        let av = app.global::<Av>();
        let serial = h.state.borrow().serial + 1;
        *h.state.borrow_mut() = State {
            serial,
            ..Default::default()
        };
        close_page(&av);
        av.set_grid(false);
        av.set_behind(false);
        av.set_busy(false);
        av.set_query(Default::default());
        av.set_people(Default::default());
        av.set_cast(Default::default());
        av.set_stars(false);
        av.set_work(Default::default());
        av.set_code(Default::default());
    });
    let h = hub.clone();
    av.on_act(move |op, arg| {
        if let Err(e) = h.action(&op, &arg) {
            h.app.unwrap().global::<Av>().set_error(e.into())
        }
    });
    av.on_open_disc(move || {
        let app = hub.app.unwrap();
        let av = app.global::<Av>();
        if !app.get_work_dialog()
            || app.get_private_mode()
            || app.get_work_category() != 4
            || av.get_shown()
            || av.get_code().is_empty()
            || hub.root.is_none()
        {
            return;
        }
        let code = av.get_code().to_string();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let success = app_lib::open_av_disc(&code, |url| webbrowser::open(url).is_ok());
            let _ = weak.upgrade_in_event_loop(move |app| {
                let av = app.global::<Av>();
                if av.get_code() == code.as_str() {
                    av.set_link_error(!success);
                }
            });
        });
    });
}
