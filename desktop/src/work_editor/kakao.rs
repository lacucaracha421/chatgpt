//! Review Kakao coverage across works, keeping the existing provider
//! search, manual series selection and authority-aware apply path.
use super::*;

#[derive(Default)]
pub(super) struct Review {
    pub(super) items: Value,
    segment: usize,
    page: usize,
    selected: usize,
}

impl Review {
    pub(super) fn previously_linked(&self, key: &Value) -> bool {
        list(&self.items[self.selected]["review"]["groupFingerprints"]).contains(key)
    }
}

const TYPES: [(&str, &str); 3] = [
    ("unlinked", "미연결"),
    ("partial", "일부 권 누락"),
    ("excluded", "제외"),
];
const PAGE: usize = 24;

fn description(item: &Value) -> String {
    let r = &item["review"];
    if r["bound"] != true {
        return format!("미연결 · {}", text(&r["query"]));
    }
    let missing = list(&item["missing"])
        .iter()
        .map(|pair| {
            if pair[0] == pair[1] {
                pair[0].to_string()
            } else {
                format!("{}–{}", pair[0], pair[1])
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{}권 누락 · {}권 소장", missing, r["ownedCount"])
}

impl State {
    pub(super) fn review_list(&self, ui: &WorkEdit) {
        let Some(review) = self.review.as_ref() else {
            return;
        };
        let items = list(&review.items);
        let (kind, title) = TYPES[review.segment];
        let mut tabs = vec![];
        for (key, label) in TYPES {
            let count = items.iter().filter(|item| item["category"] == key).count();
            tabs.push(WorkEntry {
                marked: key == kind,
                ..row(key, &format!("{label}  {count}"), "")
            });
        }
        ui.set_tabs(model(tabs));
        ui.set_title("카카오 연결 점검".into());
        let visible = items
            .iter()
            .enumerate()
            .filter(|(_, item)| item["category"] == kind)
            .collect::<Vec<_>>();
        let pages = visible.len().div_ceil(PAGE).max(1);
        let page = review.page.min(pages - 1);
        let mut rows = vec![];
        if page > 0 {
            rows.push(row("prev", "이전 페이지", ""));
        }
        for (i, item) in visible.iter().skip(page * PAGE).take(PAGE) {
            rows.push(row(
                &format!("item:{i}"),
                text(&item["name"]),
                &description(item),
            ));
        }
        if page + 1 < pages {
            rows.push(row("next", "다음 페이지", ""));
        }
        if visible.is_empty() {
            rows.push(row("", "해당 작품 없음", ""));
        }
        show(
            ui,
            "review-list",
            &format!("{title}   ·   {} / {pages}", page + 1),
            "새로고침",
            rows,
        );
    }

    fn review_detail(&mut self, ui: &WorkEdit) -> Next {
        let review = self.review.as_ref().ok_or("점검 목록 확인 필요")?;
        let item = &review.items[review.selected];
        let r = &item["review"];
        if !r.is_object() {
            return Err("작품 확인 필요");
        }
        self.work = json!({"id":r["collectionId"],"type":"manga","name":item["name"]});
        let bound = r["bound"] == true;
        let excluded = item["category"] == "excluded";
        let mut rows = vec![row("", text(&item["name"]), &description(item))];
        if !excluded {
            rows.push(row(
                "find",
                if bound { "다시 연결" } else { "찾기" },
                text(&r["query"]),
            ));
        }
        if !bound || r["dismissalSupported"] == true {
            rows.push(row(
                "change",
                if excluded {
                    "다시 점검"
                } else if bound {
                    "이대로 두기"
                } else {
                    "연결 안 함"
                },
                if excluded {
                    "점검 목록으로 이동"
                } else if bound {
                    "권 목록이 변경되면 다시 표시"
                } else {
                    "미연결 목록에서 제외"
                },
            ));
        } else {
            rows.push(row("", "서버에서 제외 설정 미지원", ""));
        }
        rows.push(row("list", "목록으로", ""));
        show(ui, "review-detail", "카카오 연결 상태", "", rows);
        Ok(None)
    }

    pub(super) fn review_action(&mut self, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        let page = ui.get_page();
        let review = self.review.as_mut().ok_or("점검 목록 확인 필요")?;
        if op == "tab" {
            if let Some(index) = TYPES.iter().position(|&(key, _)| key == arg) {
                review.segment = index;
                review.page = 0;
            }
        } else if page == "search" {
            if op == "back" {
                return self.review_detail(ui);
            }
            return self.provider_action(ui, op, arg);
        } else if page == "review-list" {
            if op == "submit" {
                return call("review-list", Value::Null);
            }
            if let Some(key) = arg.strip_prefix("item:") {
                review.selected = key.parse().map_err(|_| "작품 선택 필요")?;
                return self.review_detail(ui);
            }
            if arg == "next" {
                review.page += 1;
            }
            if arg == "prev" {
                review.page = review.page.saturating_sub(1);
            }
        } else if page == "review-detail" && op == "pick" {
            let item = &review.items[review.selected];
            if arg == "change" {
                return call(
                    "review-change",
                    json!({"review":item["review"],"exclude":item["category"]!="excluded"}),
                );
            }
            if arg == "find" {
                let query = text(&item["review"]["query"]).to_owned();
                self.review_search(ui, &query);
                return Ok(None);
            }
        }
        self.review_list(ui);
        Ok(None)
    }
}

// Exercise result routing without provider credentials or a live binding.
pub(crate) fn check_kakao_selection(app: &Trial) {
    let ui = app.global::<WorkEdit>();
    let mut state = State::default();
    let (op, _) = state.action(app, "review", "").unwrap().unwrap();
    state.result(app, &ui,op,json!([{"name":"별빛 도서관","category":"partial",
       "review":{"bound":true,"collectionId":"book","query":"별빛","groupFingerprints":["a"]},"missing":[[2,2]]}])).unwrap();
    state.action(app, "tab", "partial").unwrap();
    state.action(app, "pick", "item:0").unwrap();
    state.action(app, "pick", "find").unwrap();
    let (op, _) = state.action(app, "submit", "").unwrap().unwrap();
    assert_eq!(op, "search");
    state
        .result(
            app,
            &ui,
            op,
            json!([
                {"title":"별빛 도서관","groupFingerprint":"a","anchorItemId":"one"},
                {"title":"별빛 도서관 외전","groupFingerprint":"b","anchorItemId":"two"}
            ]),
        )
        .unwrap();
    assert!(ui.get_items().iter().any(|r| r.key == "hit:0" && r.marked));
    state.action(app, "pick", "hit:1").unwrap();
    let (op, data) = state.action(app, "submit", "").unwrap().unwrap();
    assert_eq!(op, "apply");
    assert_eq!(data["request"]["collectionId"], "book");
    assert_eq!(list(&data["request"]["groups"]).len(), 2);
    state.action(app, "privacy", "").unwrap();
}
