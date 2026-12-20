//! Manga-specific controls reuse the same authority-aware operations as the collection overlay.
use super::*;

#[derive(Default)]
pub(super) struct Books {
    pub edition: usize,
    pub volume: String,
    pub range: bool,
    data: Value,
    restart: bool,
    hide: bool,
}

fn edition_label(e: usize) -> String {
    if e == 0 {
        "기본판".into()
    } else {
        format!("대체판 {e}")
    }
}

fn missing(r: &Value) -> Vec<i64> {
    let known = list(&r["volumes"])
        .iter()
        .filter_map(Value::as_i64)
        .collect::<std::collections::BTreeSet<_>>();
    let min = r["minVolume"].as_i64().unwrap_or(1);
    let max = r["maxVolume"].as_i64();
    let owned = r["highestOwnedVolume"].as_i64().unwrap_or(0);
    let observed = owned.max(known.last().copied().unwrap_or(0));
    let (first, last) = if r["restartNumbering"] == true {
        (1, max.map(|n| n - min + 1).unwrap_or(owned))
    } else {
        (min.max(1), observed.min(max.unwrap_or(observed)))
    };
    (first..=last.min(9999))
        .filter(|n| !known.contains(n))
        .collect()
}

fn detail(v: &Value) -> String {
    let mut s = Vec::new();
    if let Some(date) = v["localReleaseDate"].as_str() {
        s.push(format!(
            "{} {date}",
            if v["releaseStatus"] == "upcoming" {
                "예정"
            } else {
                "발매"
            }
        ));
    }
    if let Some(name) = v["publisher"].as_str() {
        s.push(name.into());
    }
    if let Some(price) = v["price"].as_i64() {
        s.push(format!("{price}원"));
    }
    if s.is_empty() {
        return "국내 발매 정보 없음".into();
    }
    s.join(" · ")
}
impl Books {
    fn volumes(&self) -> impl Iterator<Item = &Value> {
        list(&self.data["volumes"])
            .iter()
            .filter(|v| v["editionIndex"] == self.edition)
    }
    pub fn loaded(&mut self, ui: &WorkEdit, op: &str, v: Value) {
        self.data = v;
        if self.range {
            self.range = false;
            self.range_page(ui);
            return;
        }
        self.overview(ui);
        let notice = if self.data["blocked"] == true {
            "동기화 충돌 · 서버 상태 확인 필요"
        } else if self.data["pending"] == true {
            "서버 반영 대기 중"
        } else {
            match op {
                "book-count" => "소장 권수 저장 완료",
                "book-watch" => "신간 알림 설정 완료",
                "book-import" => "로컬 권별 표지 확인 완료",
                "book-range" => "권 범위 저장 완료 · 연결 정보는 새로고침 후 반영",
                "book-review" => "검토 상태 저장 완료",
                _ => "소장 권수는 1권부터 입력한 권수까지 적용됩니다.",
            }
        };
        ui.set_notice(notice.into());
    }
    fn overview(&self, ui: &WorkEdit) {
        let r = &self.data["review"];
        let owned = &self.data["counts"][self.edition];
        let latest = self
            .volumes()
            .filter(|v| v["releaseStatus"] == "released")
            .filter_map(|v| v["volumeNumber"].as_i64())
            .max();
        let next = self
            .volumes()
            .filter(|v| v["releaseStatus"] == "upcoming")
            .min_by_key(|v| text(&v["localReleaseDate"]));
        let mut facts = Vec::new();
        facts.push(match latest {
            Some(n) => format!("국내 출간 {n}권"),
            None => "국내 출간 정보 없음".into(),
        });
        if let (Some(n), Some(count)) = (latest, owned.as_i64()) {
            facts.push(format!("미소장 {}권", (n - count).max(0)));
        }
        if let Some(v) = next {
            facts.push(format!(
                "{}권 발매 예정 {}",
                v["volumeNumber"],
                text(&v["localReleaseDate"])
            ));
        }
        let mut rows = Vec::new();
        for i in 0..4usize {
            if i != self.edition
                && (i == 0
                    || self.data["counts"][i].is_number()
                    || list(&self.data["volumes"])
                        .iter()
                        .any(|v| v["editionIndex"] == i))
            {
                rows.push(row(&format!("edition:{i}"), &edition_label(i), "판본 전환"));
            }
        }
        rows.push(row(
            "volumes",
            &format!("{} · 권별 정보", edition_label(self.edition)),
            &facts.join("  ·  "),
        ));
        rows.push(field("count", "소장 권수", owned, "미입력 · 0~2000권"));
        let enabled = self.data["watch"] == true;
        let bound = r["bound"] == true;
        rows.push(if bound || enabled {
            WorkEntry {
                marked: enabled,
                ..row(
                    "watch",
                    "신간 알림",
                    if enabled {
                        "사용 중 · 클릭하여 끄기"
                    } else if owned.is_null() {
                        "알림을 받으려면 소장 권수를 입력하십시오."
                    } else {
                        "클릭하여 켜기"
                    },
                )
            }
        } else {
            row("provider", "신간 알림", "카카오 도서 연결 필요")
        });
        if let Some(v) = self
            .volumes()
            .find(|v| display(&v["volumeNumber"]) == self.volume)
        {
            rows.push(row(
                &format!("volume:{}", v["volumeNumber"]),
                &format!("현재 {}권", self.volume),
                &detail(v),
            ));
        }
        if bound {
            let gaps = missing(r);
            if !gaps.is_empty() {
                let mut label = gaps
                    .iter()
                    .take(10)
                    .map(|n| format!("{n}권"))
                    .collect::<Vec<_>>()
                    .join(", ");
                if gaps.len() > 10 {
                    label.push_str(&format!(" 외 {}권", gaps.len() - 10));
                }
                rows.push(row("provider", "카카오 누락 권 확인", &label));
                if r["dismissalSupported"] == true {
                    rows.push(row(
                        "review",
                        if r["partialDismissed"] == true {
                            "누락 검토에 다시 포함"
                        } else {
                            "현재 누락 목록 검토에서 제외"
                        },
                        "카카오 연결 유지",
                    ));
                }
            }
        }
        let (mut isbn, mut side, mut back) = (0, 0, 0);
        for v in self.volumes() {
            isbn += usize::from(v["isbn13"].is_string());
            side += usize::from(v["spineScan"]["side"].is_string());
            back += usize::from(v["spineScan"]["back"].is_string());
        }
        rows.push(row(
            "manage",
            &format!("책등 {side}권 · 뒤표지 {back}권"),
            &format!("ISBN {isbn}권 · 수집 관리"),
        ));
        show(ui, "books", "소장·발매", "소장 권수 저장", rows);
    }
    fn range_page(&mut self, ui: &WorkEdit) {
        let r = &self.data["review"];
        self.restart = r["restartNumbering"] == true;
        self.hide = r["hideConnectionPrompt"] == true;
        show(
            ui,
            "range",
            "권 범위와 번호",
            "범위 저장",
            vec![
                field("min", "시작 권", &r["minVolume"], "제한 없음"),
                field("max", "마지막 권", &r["maxVolume"], "제한 없음"),
                WorkEntry {
                    marked: self.restart,
                    initial: self.restart,
                    ..row(
                        "restart",
                        "선택 범위를 1권부터 표시",
                        "카카오 부별 번호 · 새로고침 후 반영",
                    )
                },
                WorkEntry {
                    marked: self.hide,
                    initial: self.hide,
                    ..row(
                        "hide",
                        "카카오 연결 안내 숨기기",
                        "미연결 검토 목록에서 제외",
                    )
                },
            ],
        );
    }
    fn list(&self, ui: &WorkEdit) {
        let rows: Vec<_> = self
            .volumes()
            .map(|v| {
                row(
                    &format!("volume:{}", v["volumeNumber"]),
                    &format!("{}권", v["volumeNumber"]),
                    &detail(v),
                )
            })
            .collect();
        let n = rows.len();
        show(
            ui,
            "volume-list",
            &format!("{} · {n}권", edition_label(self.edition)),
            "",
            rows,
        );
        if n == 0 {
            ui.set_notice("권 정보 없음 · 더보기에서 외부 연동 또는 로컬 표지 가져오기".into());
        }
    }
}
impl State {
    pub(super) fn book_action(&mut self, ui: &WorkEdit, op: &str, arg: &str) -> Next {
        let b = &mut self.books;
        if op == "submit" && ui.get_page() == "range" {
            let bound = |key: &str| {
                let s = value(ui, key);
                if s.is_empty() {
                    Ok(None)
                } else {
                    s.parse::<i64>()
                        .ok()
                        .filter(|n| (0..=9999).contains(n))
                        .map(Some)
                        .ok_or("권 범위는 0~9999 사이의 정수로 입력하십시오.")
                }
            };
            let (min, max) = (bound("min")?, bound("max")?);
            if matches!((min,max),(Some(x),Some(y)) if x>y) {
                return Err("마지막 권은 시작 권 이상이어야 합니다.");
            }
            return call(
                "book-range",
                json!({"min":min,"max":max,"restart":b.restart,"hide":b.hide}),
            );
        }
        if op == "submit" && ui.get_page() == "books" {
            let n = value(ui, "count")
                .parse::<u32>()
                .ok()
                .filter(|n| *n <= 2000)
                .ok_or("소장 권수는 0~2000권까지 입력하십시오.")?;
            if b.data["counts"][b.edition] == n {
                return Err("소장 권수 변경 없음");
            }
            return call("book-count", json!({"edition":b.edition,"count":n}));
        }
        if op != "pick" {
            return Ok(None);
        }
        match arg {
            "watch" => return call("book-watch", json!({"enabled":b.data["watch"]!=true})),
            "review" => {
                return call(
                    "book-review",
                    json!({"dismissed":b.data["review"]["partialDismissed"]!=true}),
                )
            }
            "provider" => return self.navigate(ui, "provider"),
            "manage" => return self.navigate(ui, "more"),
            "volumes" => b.list(ui),
            "restart" | "hide" => {
                let flag = if arg == "restart" {
                    &mut b.restart
                } else {
                    &mut b.hide
                };
                *flag = !*flag;
                for (i, mut f) in ui.get_items().iter().enumerate() {
                    if f.key == arg {
                        f.marked = *flag;
                        ui.get_items().set_row_data(i, f);
                        break;
                    }
                }
            }
            _ if arg.starts_with("edition:") => {
                b.edition = arg[8..]
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < 4)
                    .ok_or("판본 확인 필요")?;
                b.overview(ui);
            }
            _ if arg.starts_with("volume:") => {
                let v = b
                    .volumes()
                    .find(|v| display(&v["volumeNumber"]) == arg[7..])
                    .ok_or("권 정보 확인 필요")?;
                let mut rows = vec![row("volumes", "권 목록으로", &detail(v))];
                for (key, label) in [
                    ("isbn13", "ISBN"),
                    ("publisher", "출판사"),
                    ("price", "정가"),
                    ("localReleaseDate", "발매일"),
                ] {
                    if !v[key].is_null() {
                        rows.push(row("", label, &display(&v[key])));
                    }
                }
                let scan = &v["spineScan"];
                let availability = |key: &str| {
                    if scan[key].is_string() {
                        "있음"
                    } else {
                        "없음"
                    }
                };
                rows.push(row(
                    "manage",
                    "실물 이미지",
                    &format!(
                        "책등 {} · 뒤표지 {}",
                        availability("side"),
                        availability("back")
                    ),
                ));
                let story = text(&v["contents"]);
                if !story.is_empty() {
                    rows.push(row("story", "권 소개", story));
                }
                show(
                    ui,
                    "book-detail",
                    &format!("{} · {}권", edition_label(b.edition), v["volumeNumber"]),
                    "",
                    rows,
                );
            }
            _ => (),
        }
        Ok(None)
    }
}
