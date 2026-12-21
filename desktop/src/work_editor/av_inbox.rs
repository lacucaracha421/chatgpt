//! AV inbox stays within the dedicated shelf. Commands refer to stable inbox IDs.
use super::*;
mod selection;

#[derive(Default)]
pub(super) struct Inbox {
    items: Value,
    selected: String,
    candidate: Value,
    destinations: Value,
    query: String,
    choice: selection::Selection,
}

fn locked(item: &Value) -> bool {
    matches!(text(&item["applyState"]), "applying" | "blocked")
}
fn found(item: &Value) -> bool {
    item["status"] == "found" && !locked(item)
}
fn code(item: &Value) -> &str {
    item["normalizedCode"]
        .as_str()
        .unwrap_or_else(|| text(&item["productCode"]))
}
fn status(item: &Value) -> &'static str {
    match text(&item["applyState"]) {
        "applying" => return "적용 중",
        "blocked" => return "적용 보류 · 동기화 상태 확인 필요",
        _ => {}
    }
    match text(&item["status"]) {
        "queued" => "대기 중",
        "fetching" => "검색 중",
        "found" => "후보 있음",
        "not_found" => "검색 결과 없음",
        _ => "검색 실패",
    }
}

fn source(item: &Value) -> Option<url::Url> {
    let url = url::Url::parse(text(&item["sourceUrl"])).ok()?;
    (url.scheme() == "https"
        && matches!(url.host_str(), Some("libredmm.com" | "www.libredmm.com"))
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path().starts_with("/movies/"))
    .then_some(url)
}
fn status_kind(item: &Value) -> &'static str {
    match text(&item["applyState"]) {
        "applying" => return "pending",
        "blocked" => return "blocked",
        _ => {}
    }
    match text(&item["status"]) {
        "queued" | "fetching" => "pending",
        "found" => "found",
        _ => "issue",
    }
}

fn inbox_row(key: &str, label: &str, value: &str, marked: bool) -> crate::AvInboxRow {
    crate::AvInboxRow {
        key: key.into(),
        label: label.into(),
        value: value.into(),
        marked,
    }
}

fn inbox_row_model(v: Vec<crate::AvInboxRow>) -> ModelRc<crate::AvInboxRow> {
    ModelRc::new(VecModel::from(v))
}

impl Inbox {
    fn sync_queue(&self, app: &Trial) {
        let modal = app.global::<crate::AvInbox>();
        let all = list(&self.items);
        let mut found_cnt = 0i32;
        let mut issue_cnt = 0i32;
        let rows: Vec<crate::AvInboxItem> = all
            .iter()
            .map(|item| {
                let kind = status_kind(item);
                if kind == "found" {
                    found_cnt += 1;
                } else if kind == "issue" || kind == "blocked" {
                    issue_cnt += 1;
                }
                let received = text(&item["receivedAt"])
                    .split('T')
                    .next()
                    .unwrap_or_default()
                    .replace('-', ".");
                crate::AvInboxItem {
                    id: text(&item["id"]).into(),
                    code: code(item).into(),
                    title: text(&item["titleJa"]).into(),
                    status: status(item).into(),
                    status_kind: kind.into(),
                    received: if received.len() >= 5 {
                        received[received.len() - 5..].into()
                    } else {
                        received.into()
                    },
                    matched: text(&item["collectionName"]).into(),
                }
            })
            .collect();
        modal.set_total_count(all.len() as i32);
        modal.set_found_count(found_cnt);
        modal.set_issue_count(issue_cnt);
        modal.set_items(ModelRc::new(VecModel::from(rows)));
        let ready: Vec<&Value> = all.iter().filter(|i| found(i)).collect();
        let pos = ready.iter().position(|i| i["id"] == self.selected);
        modal.set_has_prev(pos.is_some_and(|p| p > 0));
        modal.set_has_next(pos.is_some_and(|p| p + 1 < ready.len()));
    }

    fn sync_non_found(&self, app: &Trial, item: &Value) {
        let modal = app.global::<crate::AvInbox>();
        let c = code(item);
        modal.set_selected_id(text(&item["id"]).into());
        modal.set_detail_code(c.into());
        modal.set_detail_title("".into());
        modal.set_detail_status(status(item).into());
        modal.set_detail_status_kind(status_kind(item).into());
        modal.set_detail_has_source(source(item).is_some());
        modal.set_detail_locked(locked(item));
        modal.set_detail_can_retry(
            matches!(text(&item["status"]), "not_found" | "error")
                && item["normalizedCode"].is_string(),
        );
        modal.set_detail_error_code(c.into());
        modal.set_jacket_ready(false);
        modal.set_fields(Default::default());
        modal.set_genres(Default::default());
        modal.set_actors(Default::default());
        modal.set_destinations(Default::default());
        modal.set_summary_text("".into());
        modal.set_editing_actor(-1);
        modal.set_discard_open(false);
        modal.set_confirm_open(false);
        modal.set_lightbox_open(false);
    }

    fn sync_destinations(&self, app: &Trial) {
        let modal = app.global::<crate::AvInbox>();
        let incoming = self.current().map(code).unwrap_or_default();
        let key = selection::Selection::canonical_code(incoming);
        let needle = self.query.to_lowercase();
        let mut matches = list(&self.destinations)
            .iter()
            .filter(|r| {
                needle.is_empty()
                    || text(&r["name"]).to_lowercase().contains(&needle)
                    || text(&r["productCode"]).to_lowercase().contains(&needle)
            })
            .collect::<Vec<_>>();
        matches.sort_by_key(|r| {
            let existing = text(&r["productCode"]).trim();
            if existing.is_empty() {
                1
            } else if selection::Selection::canonical_code(existing) == key {
                0
            } else {
                2
            }
        });
        let rows: Vec<crate::AvInboxRow> = matches
            .into_iter()
            .take(40)
            .map(|r| {
                let existing = text(&r["productCode"]).trim();
                let (k, info) = if !existing.is_empty()
                    && selection::Selection::canonical_code(existing) != key
                {
                    (String::new(), format!("품번 불일치 · {existing}"))
                } else {
                    (
                        format!("target:{}", text(&r["id"])),
                        if existing.is_empty() {
                            "품번 미등록".into()
                        } else {
                            format!("품번 일치 · {existing}")
                        },
                    )
                };
                inbox_row(&k, text(&r["name"]), &info, false)
            })
            .collect();
        modal.set_destinations(inbox_row_model(rows));
    }

    fn sync_modal_diff(&self, app: &Trial) {
        let modal = app.global::<crate::AvInbox>();
        let mut fields = Vec::new();
        let mut genres = Vec::new();
        let mut actors = Vec::new();
        let mut field_cnt = 0;
        let mut genre_cnt = 0;
        let mut actor_cnt = 0;
        for f in &self.choice.form {
            if let Some(k) = f.key.strip_prefix("work:") {
                if k.starts_with("genre:") {
                    if f.marked {
                        genre_cnt += 1;
                    }
                    genres.push(inbox_row(
                        f.key.as_str(),
                        f.label.as_str(),
                        f.value.as_str(),
                        f.marked,
                    ));
                } else if k.starts_with("actor:") {
                    if f.marked {
                        actor_cnt += 1;
                    }
                    actors.push(inbox_row(
                        f.key.as_str(),
                        f.label.as_str(),
                        f.value.as_str(),
                        f.marked,
                    ));
                } else {
                    if f.marked {
                        field_cnt += 1;
                    }
                    fields.push(inbox_row(
                        f.key.as_str(),
                        f.label.as_str(),
                        f.value.as_str(),
                        f.marked,
                    ));
                }
            } else if f.key.is_empty() {
                if f.label.contains("·  동일") {
                    let lbl = f.label.split("  ·").next().unwrap_or(f.label.as_str());
                    fields.push(inbox_row("", lbl, &format!("{} (동일)", f.value), false));
                } else if f.value == "등록됨" {
                    genres.push(inbox_row("", f.label.as_str(), "등록됨", false));
                } else if f.value == "연결됨" {
                    actors.push(inbox_row("", f.label.as_str(), "연결됨", false));
                }
            }
        }
        modal.set_fields(inbox_row_model(fields));
        modal.set_genres(inbox_row_model(genres));
        modal.set_actors(inbox_row_model(actors));
        let j = app.global::<crate::AvJacket>();
        let faces = i32::from(j.get_front() != 0)
            + i32::from(j.get_spine() != 0 && j.get_spine_ok())
            + i32::from(j.get_back() != 0 && j.get_wrap());
        let dest = if self.choice.new {
            "새 작품"
        } else {
            "기존 작품"
        };
        modal.set_summary_text(
            format!("{dest}  ·  정보 {field_cnt} · 장르 {genre_cnt} · 출연 {actor_cnt} · 재킷 {faces}면")
                .into(),
        );
    }

    fn build_modal_request(
        &mut self,
        app: &Trial,
    ) -> std::result::Result<(Value, String), &'static str> {
        let modal = app.global::<crate::AvInbox>();
        let c = &self.candidate;
        let selected = |key: &str| {
            let id = format!("work:{key}");
            self.choice
                .form
                .iter()
                .any(|f| f.key == id.as_str() && f.marked)
        };
        let mut fields = json!({});
        let mut summary = Vec::new();
        let mut request = if self.choice.new {
            let name = modal.get_dest_new_name().trim().to_owned();
            if name.is_empty() {
                return Err("새 작품명 입력 필요");
            }
            summary.push(format!("새 작품  ·  {name}"));
            json!({"newCollectionName": name})
        } else {
            let current = &c["current"];
            summary.push(format!("기존 작품  ·  {}", text(&current["name"])));
            json!({"collectionId": current["collectionId"], "expectedRevision": current["covers"]["revision"]})
        };
        for &(key, label) in selection::Selection::info_pairs() {
            if selected(key) {
                fields[key] = c["fields"][key].clone();
                summary.push(format!("{label}  ·  {}", text(&fields[key])));
            }
        }
        let mut genres = if self.choice.new {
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
        for (i, a) in self.choice.actors.iter().enumerate() {
            if selected(&format!("actor:{i}")) {
                if let Some(id) = a.person.as_deref() {
                    if actors.iter().any(|p: &Value| p["personId"] == id)
                        || !self.choice.new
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
        let j = app.global::<crate::AvJacket>();
        let mut surfaces = json!({"front":"keep","spine":"keep","back":"keep"});
        if modal.get_jacket_ready() {
            request["split"] = json!({"x1": j.get_x1(), "x2": j.get_x2()});
            let idx = j.get_index() as usize;
            if let Some(entry) = list(&c["jackets"]).get(idx) {
                if entry["key"].is_string() {
                    request["jacketKey"] = entry["key"].clone();
                }
            }
            for (k, lbl, mode, avail) in [
                ("front", "앞표지", j.get_front(), true),
                ("spine", "책등", j.get_spine(), j.get_spine_ok()),
                ("back", "뒤표지", j.get_back(), j.get_wrap()),
            ] {
                let effective = if mode == 1 && !avail { 0 } else { mode };
                if effective == 1 {
                    surfaces[k] = json!("candidate");
                    summary.push(format!("{lbl}  ·  후보 사용"));
                } else if effective == 2 {
                    surfaces[k] = json!("clear");
                    summary.push(format!("{lbl}  ·  기존 이미지 제거"));
                }
            }
        } else {
            request["split"] =
                json!({"x1": c["defaultSplit"]["x1"], "x2": c["defaultSplit"]["x2"]});
        }
        request["surfaces"] = surfaces;
        if !self.choice.new && summary.len() == 1 {
            return Err("반영할 항목 선택 필요");
        }
        Ok((request, summary.join("\n")))
    }

    fn current(&self) -> Result<&Value, &'static str> {
        list(&self.items)
            .iter()
            .find(|r| r["id"] == self.selected)
            .ok_or("수신함 새로고침 필요")
    }
    fn overview(&self, ui: &WorkEdit) {
        let all = list(&self.items);
        let ready = all.iter().filter(|i| found(i)).count();
        let mut rows = Vec::new();
        if ready > 0 {
            rows.push(row(
                "start",
                "찾은 후보 차례로 보기",
                &format!("검토할 품번 {ready}개"),
            ));
        }
        for item in all {
            let matched = text(&item["collectionName"]);
            let received = text(&item["receivedAt"])
                .split('T')
                .next()
                .unwrap_or_default();
            let detail = if matched.is_empty() {
                format!("{} · {received}", status(item))
            } else {
                format!("{} · {matched} · {received}", status(item))
            };
            rows.push(row(
                &format!("inbox:{}", text(&item["id"])),
                code(item),
                &detail,
            ));
        }
        if all.is_empty() {
            rows.push(row("", "받은 품번 없음", ""));
        }
        ui.set_tabs(model(vec![WorkEntry {
            marked: true,
            ..row("inbox", "받은 품번", "")
        }]));
        show(
            ui,
            "av-inbox",
            &format!("받은 품번  ·  {}", all.len()),
            "새로고침",
            rows,
        );
    }

    fn details(&self, ui: &WorkEdit) -> Next {
        let item = self.current()?;
        let mut rows = vec![row("", code(item), status(item))];
        if !locked(item) {
            if matches!(text(&item["status"]), "not_found" | "error") {
                if item["normalizedCode"].is_string() {
                    rows.push(row("retry", "다시 시도", "같은 품번으로 다시 검색"));
                }
                rows.push(row("fix", "품번 수정", "수정한 품번으로 다시 검색"));
            }
            rows.push(row("dismiss", "버리기", "수신 목록에서 제외"));
        }
        if source(item).is_some() {
            rows.push(row("source", "원본 페이지 열기", "LibreDMM"));
        }
        show(ui, "av-entry", "수신 상태", "", rows);
        Ok(None)
    }

    fn select(&mut self, ui: &WorkEdit, id: &str) -> Next {
        let item = list(&self.items)
            .iter()
            .find(|item| item["id"] == id)
            .ok_or("수신함 변경됨")?;
        if !found(item) {
            self.selected = id.into();
            return self.details(ui);
        }
        call("av-candidate", json!({"id":id}))
    }

    fn review(&self, ui: &WorkEdit) -> Next {
        let item = self.current()?;
        let c = &self.candidate;
        let mut rows = vec![row("", text(&c["fields"]["title_ja"]), code(item))];
        let ready = list(&self.items)
            .iter()
            .filter(|v| found(v))
            .collect::<Vec<_>>();
        let i = ready
            .iter()
            .position(|v| v["id"] == self.selected)
            .ok_or("수신함 변경됨")?;
        if i > 0 {
            rows.push(row("prev", "이전 후보", code(ready[i - 1])));
        }
        if i + 1 < ready.len() {
            rows.push(row("next", "다음 후보", code(ready[i + 1])));
        }
        if source(item).is_some() {
            rows.push(row("source", "원본 페이지 열기", "LibreDMM"));
        }
        for (k, label) in [
            ("release_date", "발매일"),
            ("maker", "제작사"),
            ("label", "레이블"),
            ("series", "시리즈"),
        ] {
            let value = text(&c["fields"][k]);
            if !value.is_empty() {
                rows.push(row("", label, value));
            }
        }
        let genres = list(&c["visibleGenres"])
            .iter()
            .map(|g| text(&g["name"]))
            .collect::<Vec<_>>();
        if !genres.is_empty() {
            rows.push(row("", "장르", &genres.join(" · ")));
        }
        rows.push(row("dismiss", "후보 버리기", "수신 목록에서 제외"));
        show(
            ui,
            "av-candidate",
            &format!("후보 검토  ·  {} / {}", i + 1, ready.len()),
            "작품 선택",
            rows,
        );
        Ok(None)
    }

    fn change(&self, action: &str, code: &str) -> Next {
        call(
            "av-change",
            json!({"item":self.current()?,"action":action,"code":code}),
        )
    }
}

impl State {
    pub(super) fn clear_inbox_modal(&self, app: &Trial) {
        let modal = app.global::<crate::AvInbox>();
        modal.set_items(Default::default());
        modal.set_selected_id("".into());
        modal.set_detail_code("".into());
        modal.set_detail_title("".into());
        modal.set_detail_status("".into());
        modal.set_detail_status_kind("".into());
        modal.set_destinations(Default::default());
        modal.set_fields(Default::default());
        modal.set_genres(Default::default());
        modal.set_actors(Default::default());
        modal.set_actor_hits(Default::default());
        modal.set_editing_actor(-1);
        modal.set_discard_open(false);
        modal.set_confirm_open(false);
        modal.set_lightbox_open(false);
        modal.set_jacket_ready(false);
        modal.set_summary_text("".into());
    }

    pub(super) fn inbox_result(&mut self, app: &Trial, ui: &WorkEdit, op: &str, v: Value) -> Next {
        let b = self.inbox.as_mut().ok_or("수신함 확인 필요")?;
        let modal = app.global::<crate::AvInbox>();
        match op {
            "av-works" => {
                b.destinations = v;
                b.sync_destinations(app);
                if modal.get_selected_id() == b.selected && b.candidate.is_object() {
                    return b.load_choice(None);
                }
                return Ok(None);
            }
            "av-people" => {
                let hits: Vec<crate::AvInboxRow> = list(&v)
                    .iter()
                    .map(|p| {
                        inbox_row(
                            &format!("link:{}", text(&p["id"])),
                            text(&p["displayName"]),
                            text(&p["nameJa"]),
                            false,
                        )
                    })
                    .collect();
                b.choice.hits = v;
                modal.set_actor_hits(inbox_row_model(hits));
                return Ok(None);
            }
            "av-target" => {
                if v["inbox"]["id"] != b.selected
                    || !found(&v["inbox"])
                    || code(&v["inbox"]) != code(b.current()?)
                {
                    return Err("수신함 변경됨 · 새로고침 필요");
                }
                b.candidate = v;
                let work_id = text(&b.candidate["current"]["collectionId"]).to_owned();
                let work_name = text(&b.candidate["current"]["name"]).to_owned();
                b.compare(ui, false)?;
                ui.set_page("av-inbox".into());
                modal.set_dest_new(false);
                modal.set_dest_work_id(work_id.into());
                modal.set_dest_work_name(work_name.into());
                b.sync_modal_diff(app);
                return b.load_choice(None);
            }
            "av-apply" => {
                self.work = json!({"id": v["collectionId"]});
                self.saved = true;
                let restored = v["restoredFromTrash"] == true;
                let id = std::mem::take(&mut b.selected);
                if let Some(items) = b.items.as_array_mut() {
                    items.retain(|i| i["id"] != id);
                }
                b.candidate = Value::Null;
                b.choice = Default::default();
                modal.set_selected_id("".into());
                modal.set_jacket_ready(false);
                modal.set_confirm_open(false);
                b.sync_queue(app);
                ui.set_page("av-inbox".into());
                ui.set_notice(
                    if restored {
                        "휴지통에서 복원 후 반영 완료"
                    } else {
                        "선택 항목 반영 완료"
                    }
                    .into(),
                );
                return call("av-inbox", Value::Null);
            }
            _ => {}
        }
        if op == "av-candidate" {
            let id = text(&v["inbox"]["id"]).to_owned();
            if !list(&b.items)
                .iter()
                .any(|item| item["id"] == id && found(item) && code(item) == code(&v["inbox"]))
            {
                return Err("수신함 변경됨");
            }
            b.selected = id.clone();
            b.candidate = v;
            let incoming = code(&b.candidate["inbox"]).to_owned();
            modal.set_selected_id(id.into());
            modal.set_detail_code(incoming.clone().into());
            modal.set_detail_title(text(&b.candidate["fields"]["title_ja"]).into());
            modal.set_detail_status("후보 있음".into());
            modal.set_detail_status_kind("found".into());
            modal.set_detail_has_source(source(b.current()?).is_some());
            modal.set_detail_locked(false);
            modal.set_dest_new(true);
            modal.set_dest_new_name(incoming.into());
            modal.set_dest_work_id("".into());
            modal.set_dest_work_name("".into());
            modal.set_editing_actor(-1);
            modal.set_discard_open(false);
            modal.set_confirm_open(false);
            modal.set_lightbox_open(false);
            modal.set_jacket_ready(false);
            b.compare(ui, true)?;
            ui.set_page("av-inbox".into());
            b.sync_queue(app);
            b.sync_modal_diff(app);
            if list(&b.destinations).is_empty() {
                return call("av-works", Value::Null);
            }
            b.sync_destinations(app);
            return b.load_choice(None);
        }
        if op == "av-inbox"
            && b.items == v
            && ui.get_page() == "av-inbox"
            && !modal.get_selected_id().is_empty()
        {
            return Ok(None);
        }
        b.items = v;
        b.candidate = Value::Null;
        b.sync_queue(app);
        ui.set_tabs(model(vec![WorkEntry {
            marked: true,
            ..row("inbox", "받은 품번", "")
        }]));
        ui.set_page("av-inbox".into());
        ui.set_section(format!("받은 품번  ·  {}", list(&b.items).len()).into());
        if op == "av-change" {
            ui.set_notice("수신 목록 갱신 완료".into());
        }
        // Auto-select first found item (or first item) for immediate master-detail view.
        let keep_selected =
            !b.selected.is_empty() && list(&b.items).iter().any(|i| i["id"] == b.selected);
        let auto_target = if keep_selected {
            list(&b.items).iter().find(|i| i["id"] == b.selected)
        } else {
            b.selected.clear();
            list(&b.items)
                .iter()
                .find(|i| found(i))
                .or_else(|| list(&b.items).first())
        };
        if let Some(target) = auto_target {
            let tid = text(&target["id"]).to_owned();
            if found(target) {
                return call("av-candidate", json!({"id": tid}));
            }
            b.selected = tid;
            b.sync_non_found(app, target);
            b.sync_queue(app);
        } else {
            b.selected.clear();
            modal.set_selected_id("".into());
            modal.set_jacket_ready(false);
        }
        Ok(None)
    }

    pub(super) fn inbox_modal_act(
        &mut self,
        app: &Trial,
        ui: &WorkEdit,
        op: &str,
        arg: &str,
    ) -> Next {
        let b = self.inbox.as_mut().ok_or("수신함 확인 필요")?;
        let modal = app.global::<crate::AvInbox>();
        match op {
            "refresh" => return call("av-inbox", Value::Null),
            "filter" => {
                modal.set_filter(arg.into());
                return Ok(None);
            }
            "select" => {
                let item = list(&b.items)
                    .iter()
                    .find(|i| i["id"] == arg)
                    .ok_or("수신함 변경됨")?;
                if found(item) {
                    return call("av-candidate", json!({"id": arg}));
                }
                b.selected = arg.into();
                b.candidate = Value::Null;
                b.sync_non_found(app, item);
                b.sync_queue(app);
                return Ok(None);
            }
            "prev" | "next" => {
                let ready: Vec<&Value> = list(&b.items).iter().filter(|r| found(r)).collect();
                let pos = ready
                    .iter()
                    .position(|v| v["id"] == b.selected)
                    .unwrap_or(0);
                let next_idx = if op == "prev" {
                    pos.saturating_sub(1)
                } else {
                    pos + 1
                };
                if let Some(item) = ready.get(next_idx) {
                    return call("av-candidate", json!({"id": item["id"]}));
                }
                return Ok(None);
            }
            "prev-jacket" | "next-jacket" => {
                let j = app.global::<crate::AvJacket>();
                let idx = if op == "prev-jacket" {
                    j.get_index() - 1
                } else {
                    j.get_index() + 1
                };
                if idx >= 0 && idx < j.get_count() {
                    return b.load_choice(Some(idx as usize));
                }
                return Ok(None);
            }
            "dest-mode" => {
                // Reselecting the active mode must preserve the current draft
                // and jacket guides, including any edits already made.
                if modal.get_dest_new() == (arg == "new") {
                    return Ok(None);
                }
                if arg == "new" {
                    b.compare(ui, true)?;
                    ui.set_page("av-inbox".into());
                    modal.set_dest_new(true);
                    modal.set_dest_work_id("".into());
                    modal.set_dest_work_name("".into());
                    b.sync_modal_diff(app);
                    return b.load_choice(None);
                } else {
                    modal.set_dest_new(false);
                    if list(&b.destinations).is_empty() {
                        return call("av-works", Value::Null);
                    }
                    b.sync_destinations(app);
                    return Ok(None);
                }
            }
            "search-dest" => {
                b.query = arg.to_owned();
                b.sync_destinations(app);
                return Ok(None);
            }
            "pick-dest" => {
                let id = arg.strip_prefix("target:").ok_or("작품 선택 필요")?;
                return call("av-target", json!({"id": b.selected, "work": id}));
            }
            "toggle-field" | "toggle-genre" | "toggle-actor" => {
                let idx: usize = arg.parse().map_err(|_| "항목 확인 필요")?;
                let model_rc = match op {
                    "toggle-field" => modal.get_fields(),
                    "toggle-genre" => modal.get_genres(),
                    _ => modal.get_actors(),
                };
                if let Some(row_data) = model_rc.row_data(idx) {
                    if let Some(f) = b.choice.form.iter_mut().find(|f| f.key == row_data.key) {
                        f.marked = !f.marked;
                    }
                    b.sync_modal_diff(app);
                }
                return Ok(None);
            }
            "open-actor" => {
                let idx: usize = arg.parse().map_err(|_| "출연자 확인 필요")?;
                let row_data = modal.get_actors().row_data(idx).ok_or("출연자 확인 필요")?;
                let actor_idx: usize = row_data
                    .key
                    .strip_prefix("work:actor:")
                    .and_then(|s| s.parse().ok())
                    .ok_or("출연자 확인 필요")?;
                b.choice.editing = actor_idx;
                let actor = b.choice.actors.get(actor_idx).ok_or("출연자 확인 필요")?;
                modal.set_editing_actor(actor_idx as i32);
                modal.set_actor_original(actor.original.as_str().into());
                modal.set_actor_query(actor.name.as_str().into());
                return call("av-people", json!(actor.name));
            }
            "search-actor" => {
                if arg.trim().is_empty() {
                    return Err("인물 이름 입력 필요");
                }
                return call("av-people", json!(arg.trim()));
            }
            "create-actor" => {
                let name = arg.trim();
                if name.is_empty() || name.chars().count() > 120 {
                    return Err("표시 이름 1~120자 입력 필요");
                }
                let actor = b
                    .choice
                    .actors
                    .get_mut(b.choice.editing)
                    .ok_or("출연자 확인 필요")?;
                actor.name = name.to_owned();
                actor.person = None;
                let key = format!("work:actor:{}", b.choice.editing);
                if let Some(f) = b.choice.form.iter_mut().find(|f| f.key == key.as_str()) {
                    f.value = actor.summary().into();
                    f.marked = true;
                }
                modal.set_editing_actor(-1);
                b.sync_modal_diff(app);
                return Ok(None);
            }
            "link-actor" => {
                let id = arg.strip_prefix("link:").ok_or("인물 선택 필요")?;
                let hit = list(&b.choice.hits)
                    .iter()
                    .find(|p| p["id"] == id)
                    .ok_or("인물 검색 필요")?;
                let actor = b
                    .choice
                    .actors
                    .get_mut(b.choice.editing)
                    .ok_or("출연자 확인 필요")?;
                actor.name = display(&hit["displayName"]);
                actor.person = Some(id.into());
                let key = format!("work:actor:{}", b.choice.editing);
                if let Some(f) = b.choice.form.iter_mut().find(|f| f.key == key.as_str()) {
                    f.value = actor.summary().into();
                    f.marked = true;
                }
                modal.set_editing_actor(-1);
                b.sync_modal_diff(app);
                return Ok(None);
            }
            "fix" => {
                let input = arg.trim();
                if input.is_empty() || input.chars().count() > 40 {
                    return Err("품번 1~40자 입력 필요");
                }
                return b.change("fix", input);
            }
            "retry" => return b.change("retry", ""),
            "dismiss" => return b.change("dismiss", ""),
            "source" => {
                let url = source(b.current()?).ok_or("원본 주소 확인 필요")?;
                webbrowser::open(url.as_str()).map_err(|_| "브라우저 열기 실패")?;
                return Ok(None);
            }
            "prepare-confirm" => {
                let (req, summary) = b.build_modal_request(app)?;
                b.choice.request = req;
                modal.set_confirm_summary(summary.into());
                modal.set_confirm_open(true);
                return Ok(None);
            }
            "apply" => {
                return call(
                    "av-apply",
                    json!({"id": b.selected, "request": b.choice.request}),
                );
            }
            _ => return Ok(None),
        }
    }
    pub(super) fn inbox_action(&mut self, app: &Trial, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        let b = self.inbox.as_mut().ok_or("수신함 확인 필요")?;
        let page = ui.get_page();
        if page == "av-jacket" {
            return b.jacket_action(app, ui, op, arg);
        }
        if op != "tab"
            && matches!(
                page.as_str(),
                "av-destination" | "av-compare" | "av-confirm" | "av-performer"
            )
        {
            return b.choose(ui, op, arg);
        }
        if op == "tab" || op == "back" {
            if op == "back" && matches!(page.as_str(), "av-discard" | "av-code") {
                if found(b.current()?) {
                    return b.review(ui);
                }
                return b.details(ui);
            }
            b.overview(ui);
            return call("av-inbox", Value::Null);
        }
        if op == "refresh-inbox" || (op == "submit" && page == "av-inbox") {
            return call("av-inbox", Value::Null);
        }
        if op == "submit" {
            if page == "av-candidate" {
                return call("av-works", Value::Null);
            }
            if page == "av-discard" {
                return b.change("dismiss", "");
            }
            if page == "av-code" {
                let input = value(ui, "code");
                if input.is_empty() || input.chars().count() > 40 {
                    return Err("품번 1~40자 입력 필요");
                }
                return b.change("fix", &input);
            }
        }
        if op != "pick" {
            return Ok(None);
        }
        if let Some(id) = arg.strip_prefix("inbox:") {
            return b.select(ui, id);
        }
        match arg {
            "start" | "prev" | "next" => {
                let ready = list(&b.items)
                    .iter()
                    .filter(|r| found(r))
                    .collect::<Vec<_>>();
                let pos = ready
                    .iter()
                    .position(|v| v["id"] == b.selected)
                    .unwrap_or(0);
                let i = match arg {
                    "prev" => pos.saturating_sub(1),
                    "next" => pos + 1,
                    _ => 0,
                };
                let id = display(&ready.get(i).ok_or("다음 후보 없음")?["id"]);
                return b.select(ui, &id);
            }
            "fix" => show(
                ui,
                "av-code",
                "품번 수정",
                "수정 후 검색",
                vec![field(
                    "code",
                    "품번",
                    &json!(code(b.current()?)),
                    "최대 40자",
                )],
            ),
            "retry" => return b.change("retry", ""),
            "dismiss" => show(
                ui,
                "av-discard",
                "받은 품번 버리기",
                "버리기",
                vec![row(
                    "",
                    code(b.current()?),
                    "후보를 버리면 되돌릴 수 없습니다.",
                )],
            ),
            "source" => {
                let url = source(b.current()?).ok_or("원본 주소 확인 필요")?;
                webbrowser::open(url.as_str()).map_err(|_| "브라우저 열기 실패")?;
            }
            _ => {}
        }
        Ok(None)
    }
}
