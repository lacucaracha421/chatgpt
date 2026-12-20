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
impl Inbox {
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
    pub(super) fn inbox_result(&mut self, ui: &WorkEdit, op: &str, v: Value) -> Next {
        let b = self.inbox.as_mut().ok_or("수신함 확인 필요")?;
        match op {
            "av-works" => {
                b.destinations = v;
                b.query.clear();
                return b.destinations(ui);
            }
            "av-people" => return b.choice.people(ui, v),
            "av-target" => {
                if v["inbox"]["id"] != b.selected
                    || !found(&v["inbox"])
                    || code(&v["inbox"]) != code(b.current()?)
                {
                    return Err("수신함 변경됨 · 새로고침 필요");
                }
                b.candidate = v;
                return b.compare(ui, false);
            }
            "av-apply" => {
                self.work = json!({"id":v["collectionId"]});
                self.saved = true;
                let restored = v["restoredFromTrash"] == true;
                let id = std::mem::take(&mut b.selected);
                if let Some(items) = b.items.as_array_mut() {
                    items.retain(|i| i["id"] != id);
                }
                b.candidate = Value::Null;
                b.choice = Default::default();
                b.overview(ui);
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
            let id = text(&v["inbox"]["id"]);
            if !list(&b.items)
                .iter()
                .any(|item| item["id"] == id && found(item) && code(item) == code(&v["inbox"]))
            {
                return Err("수신함 변경됨");
            }
            b.selected = id.into();
            b.candidate = v;
            return b.review(ui);
        }
        if op == "av-inbox" && b.items == v && ui.get_page() == "av-inbox" {
            return Ok(None);
        }
        b.items = v;
        b.candidate = Value::Null;
        b.selected.clear();
        b.overview(ui);
        if op == "av-change" {
            ui.set_notice("수신 목록 갱신 완료".into());
        }
        Ok(None)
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
