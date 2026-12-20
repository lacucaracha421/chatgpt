//! Only the credit name is work-specific. Never edit the person's profile
//! here. Retain older director credits, but add performers only.
use super::*;

#[derive(Default)]
pub(super) struct Credits {
    revision: Value,
    fields: Vec<WorkEntry>,
    people: Vec<Value>,
    initial: Vec<Value>,
    hits: Value,
}

impl Credits {
    pub(super) fn open(&mut self, ui: &WorkEdit, v: Value) {
        self.revision = v["revision"].clone();
        self.fields = [
            ("productCode", "품번"),
            ("label", "레이블"),
            ("series", "시리즈"),
        ]
        .iter()
        .map(|&(key, label)| field(key, label, &v[key], ""))
        .collect();
        self.people = list(&v["people"])
            .iter()
            .map(|p| {
                let (name, other) = crate::performers::display(p);
                json!({"person":{"kind":"existing","id":p["id"]},"role":p["role"],
                "creditName":p["creditName"],"display":name,"other":other})
            })
            .collect();
        self.initial = self.people.clone();
        self.show(ui);
    }

    fn show(&self, ui: &WorkEdit) {
        let mut rows = self.fields.clone();
        rows.push(WorkEntry {
            marked: self.people != self.initial,
            ..row(
                "work:people",
                "출연자 추가",
                "이름으로 검색 또는 새 인물 등록",
            )
        });
        for (role, title) in [("performer", "출연자"), ("director", "감독")] {
            let members = self
                .people
                .iter()
                .enumerate()
                .filter(|(_, p)| p["role"] == role)
                .collect::<Vec<_>>();
            if members.is_empty() {
                continue;
            }
            rows.push(row("section", title, ""));
            for (pos, (index, p)) in members.iter().enumerate() {
                let name = text(&p["display"]);
                let extra = text(&p["other"]);
                let label = if extra.is_empty() {
                    format!("{}  ·  {name}", pos + 1)
                } else {
                    format!("{}  ·  {name}  ({extra})", pos + 1)
                };
                rows.push(WorkEntry {
                    hint: index.to_string().into(),
                    initial: pos > 0,
                    marked: pos + 1 < members.len(),
                    ..row("credit-order", &label, "")
                });
                rows.push(field(
                    &format!("credit:{index}"),
                    "작품 내 표기",
                    &p["creditName"],
                    name,
                ));
            }
        }
        show(ui, "av-credits", "품번·출연자 편집", "변경 저장", rows);
    }

    fn snapshot(&mut self, ui: &WorkEdit) {
        let model = ui.get_items();
        for (i, item) in self.fields.iter_mut().enumerate() {
            if let Some(f) = model.row_data(i) {
                item.value = f.value;
            }
        }
        for (index, p) in self.people.iter_mut().enumerate() {
            let name = value(ui, &format!("credit:{index}"));
            p["creditName"] = if name.is_empty() {
                Value::Null
            } else {
                json!(name)
            };
        }
    }

    pub(super) fn search(&mut self, ui: &WorkEdit, hits: Value) {
        let name = if ui.get_page() == "av-person" {
            value(ui, "query")
        } else {
            String::new()
        };
        let mut items = vec![
            field("query", "인물 이름", &json!(name), "이름 입력 후 검색"),
            row("add", "새 인물로 추가", "같은 이름의 기존 출연자 확인 필요"),
        ];
        for p in list(&hits) {
            let (display, other) = crate::performers::display(p);
            let id = text(&p["id"]);
            let short = id.chars().take(8).collect::<String>();
            let label = if other.is_empty() {
                short
            } else {
                format!("{other}  ·  {short}")
            };
            items.push(row(&format!("existing:{id}"), display, &label));
        }
        if !name.is_empty() && list(&hits).is_empty() {
            items.push(row("", "검색 결과 없음", ""));
        }
        self.hits = hits;
        show(ui, "av-person", "출연자 추가", "검색", items);
    }

    fn add(&mut self, ui: &WorkEdit, arg: &str) -> Next {
        if self.people.len() >= 64 {
            return Err("작품당 최대 64명까지 등록 가능");
        }
        let person = if arg == "add" {
            let name = value(ui, "query");
            if name.is_empty() {
                return Err("새 인물 이름 입력 필요");
            }
            json!({"person":{"kind":"new","displayName":name},"display":name,"role":"performer"})
        } else {
            let id = arg.strip_prefix("existing:").ok_or("인물 선택 필요")?;
            let p = list(&self.hits)
                .iter()
                .find(|p| p["id"] == id)
                .ok_or("인물 검색 필요")?;
            if self
                .people
                .iter()
                .any(|v| v["role"] == "performer" && v["person"]["id"] == id)
            {
                return Err("이미 연결된 출연자");
            }
            let (name, other) = crate::performers::display(p);
            json!({"person":{"kind":"existing","id":id},"display":name,"other":other,"role":"performer"})
        };
        let pos = self
            .people
            .iter()
            .position(|p| p["role"] == "director")
            .unwrap_or(self.people.len());
        self.people.insert(pos, person);
        self.show(ui);
        Ok(None)
    }

    pub(super) fn action(&mut self, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        if ui.get_page() == "av-person" {
            match op {
                "back" => self.show(ui),
                "submit" => return call("av-people", json!(value(ui, "query"))),
                "pick" => return self.add(ui, arg),
                _ => {}
            }
            return Ok(None);
        }
        self.snapshot(ui);
        if op == "submit" {
            let people = self
                .people
                .iter()
                .map(|p| {
                    json!({
                        "person":p["person"],"role":p["role"],"creditName":p["creditName"]
                    })
                })
                .collect::<Vec<_>>();
            let mut input = json!({"expectedRevision":self.revision,"people":people});
            for f in &self.fields {
                let v = f.value.trim();
                if !v.is_empty() {
                    input[f.key.as_str()] = json!(v);
                }
            }
            return call("av-details-save", input);
        }
        if op != "pick" {
            return Ok(None);
        }
        if arg == "work:people" {
            self.search(ui, Value::Null);
            return Ok(None);
        }
        let (cmd, n) = arg.split_once(':').ok_or("인물 선택 필요")?;
        let index = n
            .parse::<usize>()
            .ok()
            .filter(|&i| i < self.people.len())
            .ok_or("인물 확인 필요")?;
        if cmd == "unlink" {
            self.people.remove(index);
        } else {
            let target = match cmd {
                "up" => index.saturating_sub(1),
                "down" => (index + 1).min(self.people.len() - 1),
                _ => return Ok(None),
            };
            if self.people[target]["role"] == self.people[index]["role"] {
                self.people.swap(index, target);
            }
        }
        self.show(ui);
        Ok(None)
    }
}
