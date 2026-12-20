//! Suggestions are transient. Only an explicit submission creates a work.
use super::*;
use app_lib::library::MemoEditor;

#[derive(Default)]
pub(in crate::work_editor) struct Setup {
    slots: Vec<Slot>,
    ticket: Rc<()>,
    manual: bool,
}
struct Slot {
    choice: Providers,
    selected: bool,
    note: String,
}
fn sources(kind: &str) -> &'static [&'static str] {
    match kind {
        "av" => &[],
        "game" => &["igdb"],
        "movie" => &["tmdb"],
        _ => &["mangadex", "kakao"],
    }
}
fn hint(key: &str) -> &'static str {
    match key {
        "igdb" => "게임 정보 · 표지 · 배경 · 스크린샷",
        "tmdb" => "영화·시리즈 정보 · 포스터 · 배경",
        "mangadex" => "작품 정보 · 권별 표지",
        _ => "국내 발매 정보 · ISBN · 알라딘·YES24 책등 및 뒤표지 자동 수집",
    }
}
fn normalized(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}
fn matches_title(hit: &Value, query: &str) -> bool {
    std::iter::once(&hit["title"])
        .chain(std::iter::once(&hit["originalTitle"]))
        .chain(list(&hit["alternateTitles"]))
        .any(|n| normalized(text(n)) == query)
}
fn unique_hit(results: &mut Value, query: &str) -> Option<usize> {
    let query = normalized(query);
    let hits = results.as_array_mut()?;
    hits.sort_by_key(|v| !matches_title(v, &query));
    (hits
        .iter()
        .take(2)
        .filter(|v| matches_title(v, &query))
        .count()
        == 1)
        .then_some(0)
}
// A completed run can disambiguate a print series from specials and partial editions.
fn match_edition(rows: &mut [Slot]) {
    let [dex, books] = rows else {
        return;
    };
    if !dex.selected || books.selected || dex.choice.preview["status"] != "completed" {
        return;
    }
    let numbers = list(&dex.choice.preview["covers"])
        .iter()
        .filter_map(|v| text(&v["volume"]).parse::<u64>().ok())
        .filter(|n| *n > 0)
        .collect::<BTreeSet<_>>();
    let n = numbers.len();
    if n < 2 || numbers.last() != Some(&(n as u64)) {
        return;
    }
    let p = &mut books.choice;
    let query = normalized(&p.query);
    let mut matching = list(&p.results).iter().enumerate().filter(|(_, series)| {
        let vols = list(&series["volumes"]);
        matches_title(series, &query)
            && vols.len() == n
            && vols.iter().all(|v| {
                let isbn = text(&v["isbn13"]);
                isbn.len() == 13 && isbn.bytes().all(|b| b.is_ascii_digit())
            })
            && vols
                .iter()
                .filter_map(|v| v["volumeNumber"].as_u64())
                .collect::<BTreeSet<_>>()
                == numbers
    });
    if let Some((i, _)) = matching.next() {
        if matching.next().is_none() {
            p.groups.insert(i);
            books.selected = true;
        }
    }
}

fn candidates(db: &MemoEditor, provider: &str, query: &str) -> Result<Value, &'static str> {
    let search = |media: &str| {
        db.pc_work(
            "search",
            "",
            json!({"provider":provider,"query":query,"mediaType":media}),
        )
    };
    let mut hits = search("movie")?;
    if provider == "tmdb" {
        let mut shows = search("tv")?;
        if let (Some(rows), Some(tv)) = (hits.as_array_mut(), shows.as_array_mut()) {
            for item in rows.iter_mut() {
                item["mediaType"] = json!("movie");
            }
            for item in tv.iter_mut() {
                item["mediaType"] = json!("tv");
            }
            rows.append(tv);
        }
    }
    Ok(hits)
}
impl Providers {
    pub(super) fn defaults(&mut self) {
        self.art = Default::default();
        if !matches!(self.name.as_str(), "igdb" | "tmdb") {
            return;
        }
        for slot in 0..2 {
            self.slot = slot;
            let key = if self.name == "igdb" {
                "imageId"
            } else {
                "filePath"
            };
            let first = self
                .candidates()
                .into_iter()
                .map(|v| text(&v[key]))
                .find(|v| !v.is_empty())
                .unwrap_or_default()
                .to_owned();
            self.art[slot] = first;
        }
    }
    fn describe(&self) -> (String, String) {
        if self.name == "kakao" {
            let titles = self
                .groups
                .iter()
                .map(|&i| text(&self.results[i]["title"]))
                .collect::<Vec<_>>()
                .join(", ");
            let n: usize = self
                .groups
                .iter()
                .map(|&i| list(&self.results[i]["volumes"]).len())
                .sum();
            let publisher = self
                .groups
                .first()
                .map(|&i| text(&self.results[i]["publisher"]))
                .unwrap_or_default();
            let isbns = self
                .groups
                .iter()
                .flat_map(|&i| list(&self.results[i]["volumes"]))
                .filter(|v| text(&v["isbn13"]).len() == 13)
                .count();
            let scan = if isbns == 0 {
                "ISBN 미확인".to_string()
            } else {
                format!("ISBN {isbns}권 · 책등·뒤표지 자동 수집")
            };
            return (
                titles,
                format!("{publisher} {n}권 · {scan}").trim().to_owned(),
            );
        }
        let mut facts = vec![summary(&self.preview)];
        if self.name == "mangadex" {
            facts.push(format!(
                "표지 후보 {}개",
                list(&self.preview["covers"]).len()
            ));
        } else {
            if self.name == "tmdb" {
                facts.insert(
                    0,
                    if self.media == "tv" {
                        "시리즈".into()
                    } else {
                        "영화".into()
                    },
                );
            }
            for (i, label) in ["표지", "배경"].iter().enumerate() {
                if !matches!(self.art[i].as_str(), "" | "-") {
                    facts.push(format!("{label} 선택"));
                }
            }
        }
        (
            display(&self.preview["proposedTitle"]),
            facts
                .into_iter()
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
        )
    }
    pub(super) fn kakao_request(&self, id: &str) -> Value {
        let groups=self.groups.iter().map(|&i|json!({"anchorItemId":self.results[i]["anchorItemId"],"groupFingerprint":self.results[i]["groupFingerprint"]})).collect::<Vec<_>>();
        json!({"provider":"kakao","request":{"collectionId":id,"query":self.query,"groups":groups}})
    }
    fn new_request(&self, title: &str) -> Value {
        let ext = external(&self.preview);
        let choice = |i: usize| (!matches!(self.art[i].as_str(), "" | "-")).then_some(&self.art[i]);
        let request = match self.name.as_str() {
            "mangadex" => json!({"target":{"kind":"new","name":title},"mangaId":ext}),
            "igdb" => json!({"gameId":ext,"coverImageId":choice(0),"heroImageId":choice(1)}),
            _ => {
                json!({"target":{"kind":"new"},"movieId":ext,"mediaType":self.media,"posterPath":choice(0),"backdropPath":choice(1)})
            }
        };
        json!({"provider":self.name,"external":ext,"request":request})
    }
}
fn recommend(db: &MemoEditor, key: &str, query: &str) -> Slot {
    decide(key, query, candidates(db, key, query), |v| {
        db.pc_work("preview", "", v)
    })
}
fn decide(
    key: &str,
    query: &str,
    hits: Result<Value, &'static str>,
    preview: impl FnOnce(Value) -> Result<Value, &'static str>,
) -> Slot {
    let mut p = Providers {
        name: key.into(),
        query: query.into(),
        media: "movie".into(),
        ..Default::default()
    };
    let result = (|| {
        p.results = hits?;
        let Some(i) = unique_hit(&mut p.results, query) else {
            return Err(if list(&p.results).is_empty() {
                "검색 결과 없음"
            } else {
                "후보 확인 필요"
            });
        };
        if key == "kakao" {
            p.groups.insert(i);
        } else {
            let hit = &p.results[i];
            if hit["mediaType"] == "tv" {
                p.media = "tv".into();
            }
            p.preview =
                preview(json!({"provider":key,"external":external(hit),"mediaType":p.media}))?;
            p.defaults();
        }
        Ok(())
    })();
    Slot {
        choice: p,
        selected: result.is_ok(),
        note: result.err().unwrap_or_default().into(),
    }
}

impl Setup {
    pub(in crate::work_editor) fn reset(&mut self, kind: &str, title: &str, manual: bool) {
        self.manual = manual;
        self.ticket = Rc::new(());
        self.slots = sources(kind)
            .iter()
            .map(|&key| Slot {
                choice: Providers {
                    name: key.into(),
                    query: title.into(),
                    media: "movie".into(),
                    ..Default::default()
                },
                selected: false,
                note: String::new(),
            })
            .collect();
    }
    fn slot_mut(&mut self, key: &str) -> Option<&mut Slot> {
        self.slots.iter_mut().find(|s| s.choice.name == key)
    }
    fn request(&self, ui: &WorkEdit, kind: &str) -> Next {
        let title = ui.get_draft_name().trim().to_owned();
        if title.is_empty() {
            return Err("작품명 입력 필요");
        }
        if ui.get_suggesting() {
            return Err("추천 작품 확인 중");
        }
        let mut data = json!({"name":title,"type":kind,"description":ui.get_draft_note().trim()});
        for slot in self.slots.iter().filter(|s| s.selected && !self.manual) {
            let p = &slot.choice;
            if p.name == "kakao" {
                data["kakao"] = p.kakao_request("");
            } else {
                data["main"] = p.new_request(&title);
            }
        }
        call("register", data)
    }
    fn render(&self, ui: &WorkEdit) {
        let mut rows = vec![];
        let mut selected = 0;
        for slot in &self.slots {
            let p = &slot.choice;
            let key = &p.name;
            let (name, detail) = if slot.selected {
                selected += 1;
                let (name, detail) = p.describe();
                (format!("{}   ·   {name}", label(key)), detail)
            } else {
                let candidates = list(&p.results);
                let detail = if slot.note.is_empty() {
                    hint(key).to_owned()
                } else if candidates.is_empty() {
                    slot.note.clone()
                } else {
                    format!(
                        "{} · {}",
                        slot.note,
                        candidates
                            .iter()
                            .take(3)
                            .map(|v| {
                                let title = text(&v["title"]);
                                if key == "kakao" {
                                    return format!("{title} {}권", list(&v["volumes"]).len());
                                }
                                let date = text(&v["releaseDate"]).get(..4).unwrap_or("");
                                let kind = match text(&v["mediaType"]) {
                                    "movie" => "영화",
                                    "tv" => "시리즈",
                                    _ => "",
                                };
                                format!("{title} {date} {kind}").trim().to_string()
                            })
                            .collect::<Vec<_>>()
                            .join(" / ")
                    )
                };
                (label(key).to_string(), detail)
            };
            let mut item = row(&format!("find:{key}"), &name, &detail);
            item.marked = slot.selected;
            if slot.selected
                && matches!(key.as_str(), "tmdb" | "igdb")
                && !matches!(p.art[0].as_str(), "" | "-")
            {
                item.hint = p.art[0].as_str().into();
            }
            rows.push(item);
        }
        if self.slots.is_empty() {
            show(ui, "new", "직접 등록", "등록", rows);
            ui.set_notice("외부 검색 없이 작품명과 메모만 등록합니다.".into());
            return;
        }
        let primary = if selected > 0 {
            "등록"
        } else if !ui.get_draft_name().trim().is_empty() && !ui.get_suggesting() {
            "연결 없이 등록"
        } else {
            "등록"
        };
        show(ui, "new", "작품 연결", primary, rows);
        if ui.get_suggesting() {
            ui.set_notice("작품 정보와 이미지 검색 중…".into());
        } else if selected > 0 {
            ui.set_notice("선택한 항목만 등록 시 연결됩니다.".into());
        } else if !ui.get_draft_name().trim().is_empty() {
            ui.set_notice("후보를 직접 선택하거나 연결 없이 등록할 수 있습니다.".into());
        } else {
            ui.set_notice("작품명을 입력하면 연결할 작품을 자동으로 찾습니다.".into());
        }
        if let Some(s) = self.slots.first().filter(|s| s.selected) {
            thumbnails(ui, &s.choice.name);
        }
    }
}
impl State {
    pub(in crate::work_editor) fn draft(&mut self, ui: &WorkEdit) {
        self.tab = "new".into();
        ui.set_tabs(Default::default());
        ui.set_title(
            match self.kind() {
                "av" => "새 AV 작품",
                "game" => "새 게임",
                "movie" => "새 영화·시리즈",
                _ => "새 만화",
            }
            .into(),
        );
        self.setup.render(ui);
    }
    pub(in crate::work_editor) fn draft_action(
        &mut self,
        ui: &WorkEdit,
        op: &str,
        arg: &str,
    ) -> Next {
        if op == "submit" {
            return self.setup.request(ui, self.kind());
        }
        if arg == "keys" {
            return self.navigate(ui, "keys");
        }
        let (action, key) = arg.split_once(':').unwrap_or_default();
        let Some(slot) = self.setup.slot_mut(key) else {
            return Ok(None);
        };
        if action == "clear" {
            slot.selected = false;
            slot.choice.groups.clear();
            slot.note = "연결 제외".into();
            self.draft(ui);
            return Ok(None);
        }
        self.providers = slot.choice.clone();
        let selected = slot.selected;
        self.nav(ui, "provider");
        if selected && key != "kakao" {
            self.providers.preview(ui, true);
        } else {
            self.providers.search(ui);
        }
        Ok(None)
    }
    pub(in crate::work_editor) fn choose(&mut self, ui: &WorkEdit) -> Next {
        let p = &self.providers;
        let slot = self.setup.slot_mut(&p.name).ok_or("서비스 선택 필요")?;
        slot.choice = p.clone();
        slot.selected = true;
        slot.note.clear();
        if ui.get_draft_name().trim().is_empty() {
            ui.set_draft_name(if p.name == "kakao" {
                p.query.as_str().into()
            } else {
                text(&p.preview["proposedTitle"]).into()
            });
        }
        self.draft(ui);
        Ok(None)
    }
}
impl Session {
    pub(in crate::work_editor) fn suggest(
        self: &Rc<Self>,
        app: &Trial,
        manual: bool,
        immediate: bool,
    ) {
        let ui = app.global::<WorkEdit>();
        let query = ui.get_draft_name().trim().to_owned();
        let kind = self.state.borrow().kind().to_owned();
        let mut state = self.state.borrow_mut();
        self.delay.stop();
        state.setup.reset(&kind, &query, manual);
        let run = !manual && query.chars().count() >= 2;
        ui.set_suggesting(run);
        state.draft(&ui);
        if manual {
            ui.set_notice("외부 검색 없이 작품명과 메모만 등록합니다.".into());
        }
        if !run {
            return;
        }
        let ticket = state.setup.ticket.clone();
        let weak = app.as_weak();
        let session = Rc::downgrade(self);
        self.delay.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(if immediate { 1 } else { 550 }),
            move || {
                let (Some(app), Some(session)) = (weak.upgrade(), session.upgrade()) else {
                    return;
                };
                if app.get_private_mode()
                    || !Rc::ptr_eq(&session.state.borrow().setup.ticket, &ticket)
                {
                    return;
                }
                let query = query.clone();
                let kind = kind.clone();
                let current = ticket.clone();
                let done = session.clone();
                session.library.write(
                    &app,
                    move |db| {
                        let keys = sources(&kind);
                        let mut rows = Vec::new();
                        std::thread::scope(|scope| {
                            let second = keys
                                .get(1)
                                .map(|key| scope.spawn(|| recommend(&db.inner, key, &query)));
                            rows.push(recommend(&db.inner, keys[0], &query));
                            if let Some(thread) = second {
                                if let Ok(row) = thread.join() {
                                    rows.push(row);
                                }
                            }
                        });
                        match_edition(&mut rows);
                        Ok(rows)
                    },
                    move |app, res| {
                        let ui = app.global::<WorkEdit>();
                        let mut state = done.state.borrow_mut();
                        if !Rc::ptr_eq(&state.setup.ticket, &current)
                            || app.get_private_mode()
                            || ui.get_page() != "new"
                        {
                            return;
                        }
                        ui.set_suggesting(false);
                        let discarding = ui.get_discard();
                        match res {
                            Ok(slots) => {
                                state.setup.slots = slots;
                                state.draft(&ui);
                            }
                            Err(e) => {
                                state.draft(&ui);
                                ui.set_notice(e.into());
                            }
                        }
                        ui.set_discard(discarding);
                    },
                );
            },
        );
    }
}

// The normal sync worker is already awake. A server-side binding cannot reference
// a new work until its create command has been acknowledged.
fn wait_for_create(root: Option<&std::path::Path>, id: &str) {
    let Some(root) = root else {
        return;
    };
    let Ok((db, _guards)) = crate::library::open_database(&root.join("library.sqlite")) else {
        return;
    };
    let Ok(mut pending) = db.prepare(
        "SELECT EXISTS(SELECT 1 FROM collection_authority_outbox
        WHERE entity_key=?1 AND command_type='createWork' AND state='pending')",
    ) else {
        return;
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while std::time::Instant::now() < deadline
        && pending
            .query_row([id], |row| row.get::<_, bool>(0))
            .unwrap_or(false)
    {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

// A secondary failure must never send the user back through work creation.
pub(in crate::work_editor) fn register(
    db: &MemoEditor,
    root: Option<&std::path::Path>,
    mut data: Value,
) -> Result<Value, &'static str> {
    let main = data["main"].take();
    let mut kakao = data["kakao"].take();
    let mut work = if main.is_object() {
        db.pc_work("apply", "", main.clone())?
    } else {
        db.pc_work(
            "create",
            "",
            json!({"name":data["name"],"type":data["type"],"description":data["description"]}),
        )?
    };
    let id = text(&work["id"]).to_string();
    if id.is_empty() {
        return Err("등록 결과 확인 필요 · 작품 목록 확인 필요");
    }
    let mut memo_failed = false;
    let mut messages = vec!["등록 완료".to_string()];
    if !list(&work["skippedProviderArtwork"]).is_empty() {
        messages.push("일부 이미지 가져오기 실패".into());
    }
    if main.is_object() && !text(&data["description"]).is_empty() {
        match db.pc_work(
            "save",
            &id,
            json!({"base":work,"changes":{"description":data["description"]}}),
        ) {
            Ok(saved) => work = saved,
            Err(_) => {
                memo_failed = true;
                messages.push("메모 저장 실패".into());
            }
        }
    }
    let mut retry = false;
    if kakao.is_object() {
        wait_for_create(root, &id);
        kakao["request"]["collectionId"] = json!(id);
        match db.pc_work("apply", &id, kakao.clone()) {
            Ok(v) if v["outcome"] == "pending" => messages.push("카카오 서버 처리 대기 중".into()),
            Ok(v) if v["outcome"] != "failed" && v["outcome"] != "superseded" => {
                messages.push("카카오 도서 연결 완료".into());
                if let Ok(books) = db.pc_work("books", &id, Value::Null) {
                    let vols = list(&books["volumes"]);
                    let n = vols
                        .iter()
                        .filter(|v| text(&v["isbn13"]).len() == 13)
                        .count();
                    let scans = vols
                        .iter()
                        .filter(|v| v["spineScan"]["side"].is_string())
                        .count();
                    messages.push(if n > 0 {
                        format!("ISBN {n}권 · 책등 {scans}권 · 자동 수집 대상")
                    } else {
                        "ISBN 미확인".into()
                    });
                }
            }
            _ => {
                retry = true;
                messages.push("카카오 도서 연결 실패 · 다시 시도 가능".into());
            }
        }
    }
    Ok(
        json!({"work":work,"memoFailed":memo_failed,"notice":messages.join(" · "),"retry":if retry{kakao}else{Value::Null}}),
    )
}

// Offline checks use the same choice and request builders as an online registration.
pub(crate) fn check_suggestions(ui: &WorkEdit) {
    let title = "별빛 도서관";
    ui.set_draft_name(title.into());
    let md = decide(
        "mangadex",
        title,
        Ok(json!([{"mangaId":"book","title":"Starlight","alternateTitles":["별빛도서관"]}])),
        |r| {
            assert_eq!(r["external"], "book");
            Ok(
                json!({"mangaId":"book","proposedTitle":title,"author":"서하","year":2022,"status":"completed","covers":[{"volume":"1"},{"volume":"2"}]}),
            )
        },
    );
    let kr = decide(
        "kakao",
        title,
        Ok(
            json!([{"title":title,"volumes":[{"volumeNumber":2}]},{"title":title,"publisher":"은하출판","volumes":[{"volumeNumber":1,"isbn13":"9780000000002"},{"volumeNumber":2,"isbn13":"9780000000019"}],"anchorItemId":"anchor","groupFingerprint":"edition"}]),
        ),
        |_| unreachable!(),
    );
    assert!(!kr.selected);
    let mut draft = Setup {
        slots: vec![md, kr],
        ..Default::default()
    };
    match_edition(&mut draft.slots);
    draft.render(ui);
    let (_, data) = draft.request(ui, "manga").unwrap().unwrap();
    assert_eq!(data["main"]["request"]["target"]["name"], title);
    assert_eq!(
        data["kakao"]["request"]["groups"][0]["groupFingerprint"],
        "edition"
    );
    let movie = decide(
        "tmdb",
        "Orbit",
        Ok(json!([{"title":"Orbit","mediaType":"movie"},{"title":"Orbit","mediaType":"tv"}])),
        |_| unreachable!(),
    );
    assert!(!movie.selected);
    let tv = decide(
        "tmdb",
        "Orbit",
        Ok(json!([{"title":"Orbit","mediaType":"tv","movieId":1}])),
        |request| {
            assert_eq!(request["mediaType"], "tv");
            Ok(
                json!({"movieId":1,"posters":[{"filePath":"/p.jpg"}],"backdrops":[{"filePath":"/b.jpg"}]}),
            )
        },
    );
    let request = tv.choice.new_request("Orbit");
    assert_eq!(request["request"]["mediaType"], "tv");
    assert_eq!(request["request"]["posterPath"], "/p.jpg");
    let game = decide(
        "igdb",
        "Space",
        Ok(json!([{"title":"Space","gameId":9}])),
        |_| {
            Ok(json!({"gameId":9,"covers":[{"imageId":"box"}],"screenshots":[{"imageId":"scene"}]}))
        },
    );
    let request = game.choice.new_request("Space");
    assert_eq!(request["request"]["coverImageId"], "box");
    assert_eq!(request["request"]["heroImageId"], "scene");
}
