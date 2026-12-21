//! Candidates are drafts until the last confirmation. A destination change
//! rebuilds the diff against that work's current revision.
use super::*;
mod jacket;

const INFO: [(&str, &str); 5] = [
    ("title_ja", "원제"),
    ("release_date", "발매일"),
    ("maker", "제작사"),
    ("label", "레이블"),
    ("series", "시리즈"),
];

fn canonical(code: &str) -> String {
    let mut key = code
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_uppercase();
    let start = key.bytes().take_while(u8::is_ascii_alphabetic).count();
    if start > 0 {
        let zeroes = key[start..].bytes().take_while(|&c| c == b'0').count();
        if zeroes > 0 {
            let end = start + zeroes;
            let trim = if key.as_bytes().get(end).is_some_and(u8::is_ascii_digit) {
                end
            } else {
                end - 1
            };
            key.replace_range(start..trim, "");
        }
    }
    key
}

fn checked(key: &str, label: &str, value: &str, initial: bool) -> WorkEntry {
    WorkEntry {
        initial,
        marked: initial,
        ..row(&format!("work:{key}"), label, value)
    }
}

#[derive(Default)]
pub(super) struct Selection {
    pub(super) new: bool,
    pub(super) form: Vec<WorkEntry>,
    pub(super) actors: Vec<Actor>,
    pub(super) editing: usize,
    pub(super) hits: Value,
    pub(super) request: Value,
    pub(super) jacket: Option<jacket::Draft>,
}

pub(super) struct Actor {
    pub(super) original: String,
    pub(super) name: String,
    pub(super) person: Option<String>,
}

impl Actor {
    pub(super) fn summary(&self) -> String {
        let kind = if self.person.is_some() {
            "인물 연결"
        } else {
            "새 인물"
        };
        format!("{kind}  ·  {}", self.name)
    }
    pub(super) fn request(&self) -> Value {
        if let Some(id) = &self.person {
            json!({"action":"link","name_ja":self.original,"personId":id})
        } else {
            json!({"action":"new","name_ja":self.original,"displayName":self.name})
        }
    }
}

impl Inbox {
    pub(super) fn destinations(&self, ui: &WorkEdit) -> Next {
        let incoming = code(self.current()?);
        let key = canonical(incoming);
        let needle = self.query.to_lowercase();
        let mut matches = list(&self.destinations)
            .iter()
            .filter(|r| {
                text(&r["name"]).to_lowercase().contains(&needle)
                    || text(&r["productCode"]).to_lowercase().contains(&needle)
            })
            .collect::<Vec<_>>();
        matches.sort_by_key(|r| {
            let existing = text(&r["productCode"]).trim();
            if existing.is_empty() {
                1
            } else if canonical(existing) == key {
                0
            } else {
                2
            }
        });
        let mut rows = vec![
            row("new", "새 작품으로 등록", incoming),
            field("query", "기존 작품", &json!(self.query), "작품명 또는 품번"),
        ];
        for r in matches.iter().take(80) {
            let existing = text(&r["productCode"]).trim();
            let (action, info) = if !existing.is_empty() && canonical(existing) != key {
                (String::new(), format!("품번 불일치  ·  {existing}"))
            } else {
                (
                    format!("target:{}", text(&r["id"])),
                    if existing.is_empty() {
                        "등록된 품번 없음".into()
                    } else {
                        format!("품번 일치  ·  {existing}")
                    },
                )
            };
            rows.push(row(&action, text(&r["name"]), &info));
        }
        if matches.is_empty() {
            rows.push(row("", "검색 결과 없음", ""));
        }
        if matches.len() > 80 {
            rows.push(row(
                "",
                &format!("{}개 중 80개 표시", matches.len()),
                "작품명 또는 품번으로 검색",
            ));
        }
        show(
            ui,
            "av-destination",
            &format!("작품 선택  ·  {incoming}"),
            "검색",
            rows,
        );
        Ok(None)
    }

    pub(super) fn compare(&mut self, ui: &WorkEdit, new: bool) -> Next {
        let c = &self.candidate;
        let old = if new { &Value::Null } else { &c["current"] };
        let incoming = code(&c["inbox"]);
        let existing = text(&old["productCode"]).trim();
        if !new
            && (!old["collectionId"].is_string()
                || !existing.is_empty() && canonical(existing) != canonical(incoming))
        {
            return Err("품번이 다른 작품은 선택할 수 없습니다.");
        }
        let mut selection = Selection {
            new,
            ..Default::default()
        };
        let form = &mut selection.form;
        if new {
            form.push(field("name", "새 작품명", &json!(incoming), "필수"));
        } else {
            form.push(row("", text(&old["name"]), incoming));
        }
        form.push(row(
            "jacket",
            "재킷 분할",
            "선택 안 함  ·  앞표지, 책등, 뒤표지",
        ));
        form.push(row("section", "작품 정보  ·  선택한 항목만 반영", ""));
        for (k, label) in INFO {
            let before = text(&old["fields"][k]).trim();
            let after = text(&c["fields"][k]).trim();
            if after.is_empty() {
                continue;
            }
            if before == after {
                form.push(row("", &format!("{label}  ·  동일"), after));
            } else {
                let from = if before.is_empty() {
                    "빈 항목"
                } else {
                    before
                };
                let detail = format!("{from}  →  {after}");
                form.push(checked(k, label, &detail, before.is_empty()));
                if detail.chars().count() > 45 {
                    form.push(row("story", "", &detail));
                }
            }
        }
        let genres = list(&old["fields"]["genres"]);
        if !list(&c["visibleGenres"]).is_empty() {
            form.push(row("section", "장르 추가  ·  기존 장르 유지", ""));
            for (i, g) in list(&c["visibleGenres"]).iter().enumerate() {
                let name = text(&g["name"]);
                form.push(if genres.contains(&g["original"]) {
                    row("", name, "등록됨")
                } else {
                    checked(
                        &format!("genre:{i}"),
                        name,
                        text(&g["original"]),
                        genres.is_empty(),
                    )
                });
            }
        }
        if !list(&c["performers"]).is_empty() {
            form.push(row("section", "출연자 추가  ·  기존 출연자 유지", ""));
            for p in list(&c["performers"]) {
                let original = text(&p["name_ja"]);
                if !new && p["alreadyLinked"] == true {
                    form.push(row("", original, "연결됨"));
                    continue;
                }
                if original.is_empty() || selection.actors.iter().any(|a| a.original == original) {
                    continue;
                }
                let person = p["personId"].as_str().map(str::to_owned);
                let name = p["displayName"]
                    .as_str()
                    .or_else(|| p["name_ko"].as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(original);
                let selected = person.is_none() || p["matchBy"] == "name_ja";
                let actor = Actor {
                    original: original.into(),
                    name: name.into(),
                    person,
                };
                let i = selection.actors.len();
                form.push(checked(
                    &format!("actor:{i}"),
                    original,
                    &actor.summary(),
                    selected,
                ));
                form.push(row(&format!("person:{i}"), "연결 대상 변경", original));
                selection.actors.push(actor);
            }
        }
        self.choice = selection;
        self.choice.show(ui);
        Ok(None)
    }

    pub(super) fn choose(&mut self, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        let page = ui.get_page();
        match (page.as_str(), op) {
            ("av-destination", "back") => self.review(ui),
            ("av-destination", "submit") => {
                self.query = value(ui, "query");
                self.destinations(ui)
            }
            ("av-destination", "pick") if arg == "new" => self.compare(ui, true),
            ("av-destination", "pick") => {
                let id = arg.strip_prefix("target:").ok_or("작품 선택 필요")?;
                call("av-target", json!({"id":self.selected,"work":id}))
            }
            ("av-compare", "back") => self.destinations(ui),
            ("av-compare", "pick") if arg.starts_with("work:") => {
                for (i, mut r) in ui.get_items().iter().enumerate() {
                    if r.key == arg {
                        r.marked = !r.marked;
                        ui.get_items().set_row_data(i, r);
                        break;
                    }
                }
                Ok(None)
            }
            ("av-compare", "pick") if arg == "jacket" => {
                self.choice.form = ui.get_items().iter().collect();
                self.load_choice(None)
            }
            ("av-compare", "pick") => {
                let draft = &mut self.choice;
                draft.form = ui.get_items().iter().collect();
                draft.editing = arg
                    .strip_prefix("person:")
                    .and_then(|v| v.parse().ok())
                    .ok_or("출연자 선택 필요")?;
                let actor = draft.actors.get(draft.editing).ok_or("출연자 확인 필요")?;
                call("av-people", json!(actor.name))
            }
            ("av-performer", "submit") => {
                let name = value(ui, "query");
                if name.is_empty() {
                    return Err("인물 이름 입력 필요");
                }
                call("av-people", json!(name))
            }
            ("av-performer", "pick") => self.choice.link(ui, arg),
            ("av-confirm" | "av-performer", "back") => {
                self.choice.show(ui);
                Ok(None)
            }
            ("av-compare", "submit") => self.choice.confirm(ui, &self.candidate),
            ("av-confirm", "submit") => call(
                "av-apply",
                json!({"id":self.selected,"request":self.choice.request}),
            ),
            _ => Ok(None),
        }
    }
}

impl Selection {
    pub(super) fn canonical_code(code: &str) -> String {
        canonical(code)
    }
    pub(super) fn info_pairs() -> &'static [(&'static str, &'static str)] {
        &INFO
    }
    pub(super) fn show(&self, ui: &WorkEdit) {
        show(
            ui,
            "av-compare",
            "받은 정보 비교",
            "변경 내용 확인",
            self.form.clone(),
        );
    }

    #[allow(dead_code)]
    pub(super) fn people(&mut self, ui: &WorkEdit, hits: Value) -> Next {
        let actor = self.actors.get(self.editing).ok_or("출연자 확인 필요")?;
        let input = if ui.get_page() == "av-performer" {
            value(ui, "query")
        } else {
            actor.name.clone()
        };
        let mut rows = vec![
            field(
                "query",
                "표시 이름",
                &json!(input),
                "이름으로 검색 또는 새 인물 추가",
            ),
            row(
                "create",
                "입력한 이름으로 새 인물 추가",
                "작품에 반영할 때 등록",
            ),
            row("section", "기존 인물 연결", ""),
        ];
        for hit in list(&hits) {
            rows.push(row(
                &format!("link:{}", text(&hit["id"])),
                text(&hit["displayName"]),
                text(&hit["nameJa"]),
            ));
        }
        if list(&hits).is_empty() {
            rows.push(row("", "검색 결과 없음", ""));
        }
        show(
            ui,
            "av-performer",
            &format!("출연자  ·  {}", actor.original),
            "검색",
            rows,
        );
        self.hits = hits;
        Ok(None)
    }

    fn link(&mut self, ui: &WorkEdit, arg: &str) -> Next {
        let actor = self
            .actors
            .get_mut(self.editing)
            .ok_or("출연자 확인 필요")?;
        if arg == "create" {
            let name = value(ui, "query");
            if name.is_empty() || name.chars().count() > 120 {
                return Err("표시 이름 1~120자 입력 필요");
            }
            actor.name = name;
            actor.person = None;
        } else {
            let id = arg.strip_prefix("link:").ok_or("인물 선택 필요")?;
            let hit = list(&self.hits)
                .iter()
                .find(|p| p["id"] == id)
                .ok_or("인물 검색 필요")?;
            actor.name = display(&hit["displayName"]);
            actor.person = Some(id.into());
        }
        let key = format!("work:actor:{}", self.editing);
        if let Some(f) = self.form.iter_mut().find(|f| f.key == key.as_str()) {
            f.value = actor.summary().into();
            f.marked = true;
        }
        self.show(ui);
        Ok(None)
    }

    fn confirm(&mut self, ui: &WorkEdit, c: &Value) -> Next {
        self.form = ui.get_items().iter().collect();
        let selected = |key: &str| {
            let id = format!("work:{key}");
            self.form.iter().any(|f| f.key == id.as_str() && f.marked)
        };
        let mut fields = json!({});
        let mut summary = Vec::new();
        let mut request = if self.new {
            let name = value(ui, "name");
            if name.is_empty() {
                return Err("새 작품명 입력 필요");
            }
            summary.push(format!("새 작품  ·  {name}"));
            json!({"newCollectionName":name})
        } else {
            let current = &c["current"];
            summary.push(format!("기존 작품  ·  {}", text(&current["name"])));
            json!({"collectionId":current["collectionId"],"expectedRevision":current["covers"]["revision"]})
        };
        for (key, label) in INFO {
            if selected(key) {
                fields[key] = c["fields"][key].clone();
                summary.push(format!("{label}  ·  {}", text(&fields[key])));
            }
        }
        let mut genres = if self.new {
            Vec::new()
        } else {
            list(&c["current"]["fields"]["genres"]).to_vec()
        };
        let before = genres.len();
        for (i, g) in list(&c["visibleGenres"]).iter().enumerate() {
            if selected(&format!("genre:{i}")) && !genres.contains(&g["original"]) {
                genres.push(g["original"].clone());
                summary.push(format!("장르 추가  ·  {}", text(&g["name"])));
            }
        }
        if genres.len() != before {
            fields["genres"] = json!(genres);
        }
        let mut actors = Vec::new();
        for (i, a) in self.actors.iter().enumerate() {
            if selected(&format!("actor:{i}")) {
                if let Some(id) = a.person.as_deref() {
                    if actors.iter().any(|p: &Value| p["personId"] == id)
                        || !self.new
                            && list(&c["current"]["people"])
                                .iter()
                                .any(|p| p["role"] == "performer" && p["id"] == id)
                    {
                        return Err("중복된 인물 연결 확인 필요");
                    }
                }
                actors.push(a.request());
                summary.push(format!("{}  ·  {}", a.original, a.summary()));
            }
        }
        request["fields"] = fields;
        request["performers"] = json!(actors);
        request["directors"] = json!([]);
        request["split"] = json!({"x1":c["defaultSplit"]["x1"],"x2":c["defaultSplit"]["x2"]});
        request["surfaces"] = json!({"front":"keep","spine":"keep","back":"keep"});
        if let Some(draft) = &self.jacket {
            draft.append(&mut request, &mut summary);
        }
        if !self.new && summary.len() == 1 {
            return Err("반영할 항목 선택 필요");
        }
        self.request = request;
        show(
            ui,
            "av-confirm",
            "선택 항목 확인",
            "선택 항목만 반영",
            vec![
                row("story", "", &summary.join("\n\n")),
                row(
                    "story",
                    "",
                    "반영 후 받은 품번과 후보가 수신 목록에서 사라집니다.",
                ),
            ],
        );
        Ok(None)
    }
}
