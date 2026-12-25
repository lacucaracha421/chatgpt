//! Native work editor. Snapshot a stable work ID and run blocking operations off the UI thread.
mod av_art;
mod av_inbox;
mod books;
mod credits;
mod kakao;
pub(crate) use kakao::check_kakao_selection;
mod links;
pub(crate) use links::{check_favorite_folder, check_favorites};
mod media;
mod providers;
pub(crate) use providers::setup::check_suggestions;
mod scans;

use crate::{asset_actions::Library, Trial, WorkEdit, WorkEntry};
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};

type Request = (&'static str, Value);
type Next = Result<Option<Request>, &'static str>;
fn call(op: &'static str, v: Value) -> Next {
    Ok(Some((op, v)))
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
fn display(v: &Value) -> String {
    if v.is_number() {
        v.to_string()
    } else {
        text(v).to_owned()
    }
}
fn row(key: &str, label: &str, value: &str) -> WorkEntry {
    WorkEntry {
        key: key.into(),
        label: label.into(),
        value: value.into(),
        original: value.into(),
        ..Default::default()
    }
}
fn field(key: &str, label: &str, value: &Value, hint: &str) -> WorkEntry {
    WorkEntry {
        edit: true,
        hint: hint.into(),
        multi: matches!(key, "description" | "memo" | "extraWorks"),
        secret: key == "secret",
        ..row(key, label, &display(value))
    }
}
fn model(v: Vec<WorkEntry>) -> ModelRc<WorkEntry> {
    ModelRc::new(VecModel::from(v))
}
fn value(ui: &WorkEdit, key: &str) -> String {
    ui.get_items()
        .iter()
        .find(|r| r.key == key)
        .map(|r| r.value.trim().to_owned())
        .unwrap_or_default()
}
fn show(ui: &WorkEdit, page: &str, section: &str, submit: &str, items: Vec<WorkEntry>) {
    ui.set_page(page.into());
    ui.set_section(section.into());
    ui.set_items(model(items));
    ui.set_primary(submit.into());
    ui.set_notice("".into());
    ui.set_discard(false);
}
#[derive(Default)]
struct State {
    work: Value,
    saved: bool,
    safe: bool,
    settings: bool,
    asset_changed: bool,
    tab: String,
    pending: (String, String),
    save_and_leave: bool,
    setup: providers::setup::Setup,
    retry: Value,
    providers: providers::Providers,
    links: links::Links,
    books: books::Books,
    review: Option<kakao::Review>,
    inbox: Option<av_inbox::Inbox>,
    artwork: av_art::Artwork,
    credits: credits::Credits,
    landing: String,
    trash_only: bool,
}
impl State {
    fn id(&self) -> &str {
        text(&self.work["id"])
    }
    fn kind(&self) -> &str {
        text(&self.work["type"])
    }
    fn nav(&mut self, ui: &WorkEdit, tab: &str) {
        self.tab = tab.into();
        ui.set_active_tab(tab.into());
        if self.settings {
            ui.set_title("컬렉션 외부 서비스".into());
            ui.set_tabs(model(vec![WorkEntry {
                marked: true,
                ..row("keys", "API 설정", "")
            }]));
            return;
        }
        if ui.get_registering() {
            ui.set_tabs(model(vec![
                row("new", "등록 화면", ""),
                WorkEntry {
                    marked: tab == "keys",
                    ..row("keys", "API 설정", "")
                },
            ]));
            return;
        }
        let mut tabs = vec![("info", "작품 정보")];
        if !self.id().is_empty() {
            tabs.push(("record", "내 기록"));
        }
        if self.kind() == "manga" && !self.id().is_empty() {
            tabs.push(("books", "소장·발매"));
        }
        if !self.safe && !self.id().is_empty() {
            tabs.push(("assets", "에셋"));
            if self.kind() != "av" {
                tabs.push(("favorites", "캐릭터"));
            }
        }
        if !ui.get_docked() {
            if !self.id().is_empty() {
                tabs.push(("presentation", "표지·전시"));
                if self.kind() != "av" {
                    tabs.push(("provider", "외부 연동"));
                }
            }
            tabs.push(("more", "관리"));
        }
        ui.set_tabs(model(
            tabs.into_iter()
                .map(|(k, n)| WorkEntry {
                    marked: k == tab,
                    ..row(k, n, "")
                })
                .collect(),
        ));
        ui.set_title(if self.id().is_empty() {
            "새 작품".into()
        } else {
            text(&self.work["name"]).into()
        });
    }
    fn record(&self, ui: &WorkEdit, record: &Value) {
        let (label, choices): (&str, &[(&str, &str)]) = match self.kind() {
            "game" => (
                "플레이",
                &[
                    ("done", "다 함"),
                    ("playing", "하는 중"),
                    ("unplayed", "안 함"),
                ],
            ),
            "manga" => (
                "수집",
                &[("collecting", "모으는 중"), ("complete", "다 모음")],
            ),
            "av" => ("시청", &[("watched", "다 봄"), ("unwatched", "안 봄")]),
            _ => (
                "시청",
                &[
                    ("watched", "다 봄"),
                    ("watching", "보는 중"),
                    ("unwatched", "안 봄"),
                ],
            ),
        };
        let mut rows = vec![row("section", label, "")];
        let mut add = |field: &str, key: &str, label: &str| {
            rows.push(WorkEntry {
                marked: text(&record[field]) == key,
                ..row(&format!("{field}:{key}"), label, "")
            });
        };
        add("status", "", "미입력");
        for &(key, title) in choices {
            add("status", key, title);
        }
        if self.kind() == "game" {
            let current = text(&record["ownedPlatform"]);
            let platforms = ["Switch", "Switch 2", "PS4", "PS5", "PC"];
            let title = if current.is_empty() || platforms.contains(&current) {
                "소유 기기".to_owned()
            } else {
                format!("소유 기기 · {current}")
            };
            rows.push(row("section", &title, ""));
            for key in std::iter::once("").chain(platforms) {
                rows.push(WorkEntry {
                    marked: current == key,
                    ..row(
                        &format!("ownedPlatform:{key}"),
                        if key.is_empty() { "미입력" } else { key },
                        "",
                    )
                });
            }
        }
        show(ui, "record", "내 기록", "", rows);
    }
    fn info(&mut self, ui: &WorkEdit) {
        self.nav(ui, "info");
        let mut fields = vec![field("name", "작품명", &self.work["name"], "필수")];
        if self.kind() == "av" && !self.safe && !self.id().is_empty() {
            fields.insert(
                0,
                row(
                    "av-details",
                    "품번·출연자 편집",
                    "레이블, 시리즈, 출연 순서, 작품 내 표기",
                ),
            );
        }
        if self.retry.is_object() {
            fields.insert(
                0,
                row(
                    "retry-kakao",
                    "카카오 도서 다시 연결",
                    "선택한 시리즈로 재시도",
                ),
            );
        }
        {
            let mut add = |k: &str, l: &str, h: &str| fields.push(field(k, l, &self.work[k], h));
            add("originalTitle", "원제", "");
            add("year", "연도", "YYYY");
            add("releaseDate", "발매일", "YYYY-MM-DD");
            match self.kind() {
                "manga" => {
                    add("author", "작가", "");
                    add("publisher", "출판사", "");
                }
                "game" => {
                    add("developer", "개발사", "");
                    add("publisher", "유통사", "");
                    add("platforms", "플랫폼", "");
                }
                _ => {
                    add("director", "감독", "");
                    add("productionCompany", "제작사", "");
                    add("runtimeMinutes", "상영 시간", "분");
                }
            }
            add("myScore", "내 별점", "0~5점 · 0.5점 단위");
        }
        fields.push(field(
            "description",
            "메모",
            &self.work["description"],
            "개인 메모",
        ));
        let kind = match self.kind() {
            "manga" => "만화",
            "movie" => "영화·시리즈",
            "game" => "게임",
            _ => "AV",
        };
        show(
            ui,
            "info",
            &format!("{kind}   /   기본 정보"),
            "변경 저장",
            fields,
        );
    }
    fn presentation(&self, ui: &WorkEdit) {
        let mut fields = vec![];
        if self.kind() == "av" {
            fields.push(row(
                "av-art",
                "재킷 이미지",
                "앞표지, 책등, 뒤표지 파일 선택",
            ));
        } else {
            fields.push(row("cover-file", "표지 변경", "이미지 파일에서 선택"));
            if self.kind() != "manga" {
                fields.push(row("background-file", "배경 변경", "이미지 파일에서 선택"));
            }
        }
        fields.push(row(
            "showcase",
            if self.work["showcase"] == true {
                "전시에서 제외"
            } else {
                "전시에 추가"
            },
            "",
        ));
        if matches!(self.kind(), "movie" | "game") && self.work["sourcePath"].is_string() {
            fields.push(row(
                "import-art",
                "폴더에서 아트워크 가져오기",
                "연결된 작품 폴더",
            ));
        }
        show(ui, "presentation", "작품 이미지와 전시", "", fields);
    }
    fn save(&self, ui: &WorkEdit) -> Next {
        let name = value(ui, "name");
        if name.is_empty() {
            return Err("작품명 입력 필요");
        }
        let mut changes = json!({});
        for f in ui
            .get_items()
            .iter()
            .filter(|f| f.edit && f.value != f.original)
        {
            let t = f.value.trim();
            changes[f.key.as_str()] = if t.is_empty() {
                Value::Null
            } else {
                match f.key.as_str() {
                    "year" | "runtimeMinutes" => json!(t
                        .parse::<i64>()
                        .map_err(|_| "연도와 상영 시간은 정수로 입력하십시오.")?),
                    "myScore" => json!(t
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or("별점 입력 확인 필요")?),
                    _ => json!(t),
                }
            };
        }
        if changes == json!({}) {
            return Err("변경 사항 없음");
        }
        call("save", json!({"base":self.work,"changes":changes}))
    }
    fn action(&mut self, app: &Trial, op: &str, arg: &str) -> Next {
        let ui = app.global::<WorkEdit>();
        let page = ui.get_page();
        if op == "av-inbox" {
            if app.get_safe_only() || app.get_work_category() != 4 || !app.get_works_open() {
                return Err("AV 목록에서 열기");
            }
            *self = Self::default();
            self.inbox = Some(Default::default());
            ui.set_opened(true);
            ui.set_docked(false);
            ui.set_title("받은 품번".into());
            ui.set_tabs(Default::default());
            show(&ui, "av-inbox", "받은 품번", "새로고침", vec![]);
            return call("av-inbox", Value::Null);
        }
        if op == "review" {
            *self = Self::default();
            self.review = Some(kakao::Review::default());
            ui.set_opened(true);
            ui.set_docked(false);
            ui.set_title("카카오 연결 점검".into());
            show(&ui, "review-list", "목록 불러오는 중", "", vec![]);
            return call("review-list", Value::Null);
        }
        if self.review.is_some() && !matches!(op, "close" | "privacy") {
            if op != "back" || page != "review-list" {
                return self.review_action(&ui, op, arg);
            }
            return self.action(app, "close", "");
        }
        if op == "save-leave" && page == "info" && ui.get_discard() {
            let next = self.save(&ui)?;
            self.save_and_leave = true;
            return Ok(next);
        }
        self.save_and_leave = false;
        if op == "discard" && self.pending.0 == "close" && ui.get_registering() {
            ui.set_registering(false);
        }
        if op == "discard" {
            let (op, arg) = std::mem::take(&mut self.pending);
            ui.set_discard(false);
            for (i, mut f) in ui.get_items().iter().enumerate() {
                if f.edit || f.key.starts_with("work:") || page == "range" || page == "av-art" {
                    f.value = f.original.clone();
                    f.marked = page != "av-art" && f.initial;
                    ui.get_items().set_row_data(i, f);
                }
            }
            return self.action(app, &op, &arg);
        }
        if ui.get_registering()
            && (op == "close" || (op == "back" && page == "new"))
            && (!ui.get_draft_name().is_empty() || !ui.get_draft_note().is_empty())
        {
            self.pending = ("close".into(), String::new());
            ui.set_discard(true);
            return Ok(None);
        }
        if (matches!(op, "close" | "back" | "tab")
            || op == "pick"
                && (page == "books"
                    || page == "info"
                    || matches!(arg, "link" | "remove" | "portrait" | "favorite-folder")))
            && ui.get_items().iter().any(|f| {
                f.edit && f.key != "query" && f.original != f.value
                    || (f.key.starts_with("work:") || page == "range") && f.marked != f.initial
                    || page == "av-art" && f.marked
            })
        {
            self.pending = (op.into(), arg.into());
            ui.set_notice(Default::default());
            ui.set_discard(true);
            return Ok(None);
        }
        if self.inbox.is_some() && !matches!(op, "close" | "privacy") {
            if op == "back" && page == "av-inbox" {
                return self.action(app, "close", "");
            }
            return self.inbox_action(app, &ui, op, arg);
        }
        if op == "pick" && page == "profile" && arg == "favorite-folder" {
            return self.favorite_folder(app, "");
        }
        if op == "pick" && page == "favorite-grid" {
            if let Some(id) = arg.strip_prefix("folder:favorite:") {
                return self.favorite_folder(app, id);
            }
        }
        if op == "close"
            || op == "privacy"
            || op == "back" && (self.trash_only || page == "favorite-grid")
            || op == "back"
                && ui.get_docked()
                && matches!(
                    page.as_str(),
                    "books"
                        | "assets"
                        | "favorites"
                        | "presentation"
                        | "connections"
                        | "more"
                        | "record"
                )
            || op == "back" && self.settings && page == "keys"
            || op == "back" && matches!(page.as_str(), "new" | "info" | "asset-picker" | "loading")
        {
            let id = if self.saved {
                self.id().to_owned()
            } else {
                String::new()
            };
            let assets = self.asset_changed;
            *self = Self::default();
            let hub = app.global::<crate::FavoriteHub>();
            if hub.get_browsing() {
                hub.set_browsing(false);
                hub.set_cards(Default::default());
                hub.set_works(Default::default());
                hub.set_shots(Default::default());
                hub.set_portrait(Default::default());
            }
            ui.set_items(Default::default());
            ui.set_tabs(Default::default());
            ui.set_title("".into());
            ui.set_opened(false);
            self.clear_jacket(app);
            ui.set_registering(false);
            ui.set_suggesting(false);
            ui.set_draft_name("".into());
            ui.set_draft_note("".into());
            ui.set_docked(false);
            ui.set_discard(false);
            self.clear_inbox_modal(app);
            if op != "privacy" {
                app.invoke_work_edit_finished(id.into(), assets);
            }
            return Ok(None);
        }
        if matches!(
            op,
            "new" | "open" | "asset" | "settings" | "inspect" | "trash"
        ) {
            *self = Self::default();
            self.safe = app.get_safe_only();
            ui.set_docked(op == "inspect");
            ui.set_active_tab(if op == "inspect" {
                arg.into()
            } else {
                "".into()
            });
            ui.set_opened(true);
            show(&ui, "loading", "작품 정보", "", vec![]);
            if op == "settings" {
                self.settings = true;
                self.nav(&ui, "keys");
                return self.provider_open(&ui);
            }
            if op == "asset" {
                return self.asset_picker(&ui, arg);
            }
            if matches!(op, "open" | "inspect" | "trash") {
                if op == "trash" {
                    ui.set_page("trash-loading".into());
                    self.trash_only = true;
                    self.landing = "trash".into();
                }
                let id = if op == "inspect" {
                    let info = app.get_work_info();
                    if let Some(t) = app
                        .get_book_strip()
                        .row_data(info.volume_index.max(0) as usize)
                    {
                        self.books.edition = t.edition as usize;
                    }
                    self.books.volume = info.volume_number.to_string();
                    self.landing = arg.into();
                    info.id.to_string()
                } else {
                    arg.into()
                };
                self.work = json!({"id":id});
                return call("open", Value::Null);
            }
            self.work = json!({"type":arg});
            ui.set_registering(true);
            ui.set_manual(arg == "av");
            ui.set_draft_name("".into());
            ui.set_draft_note("".into());
            self.setup.reset(arg, "", ui.get_manual());
            self.draft(&ui);
            return Ok(None);
        }
        if op == "favorite-index" {
            *self = Self::default();
            ui.set_opened(true);
            ui.set_docked(false);
            return self.favorite_index(app, &ui);
        }
        if page == "av-art" && self.kind() == "av" && !self.safe && op != "tab" {
            if op == "back" {
                self.artwork = Default::default();
                self.presentation(&ui);
                return Ok(None);
            }
            return self.artwork.action(&ui, op, arg);
        }
        if matches!(page.as_str(), "av-credits" | "av-person")
            && self.kind() == "av"
            && !self.safe
            && op != "tab"
        {
            if page == "av-credits" && op == "back" {
                self.credits = Default::default();
                self.info(&ui);
                return Ok(None);
            }
            return self.credits.action(&ui, op, arg);
        }
        if op == "back" && page == "favorite-cover" {
            return self.favorite_profile(app, &ui);
        }
        if self.browsing_favorites() && (op == "back" || op == "tab") {
            return self.link_back(app, &ui);
        }
        if op == "back" && page == "art" {
            self.providers.preview(&ui, self.id().is_empty());
            return Ok(None);
        }
        if op == "back" && page == "preview" && !self.providers.replace {
            self.providers.search(&ui);
            return Ok(None);
        }
        if op == "back"
            && matches!(
                page.as_str(),
                "asset-detail" | "confirm-link" | "related" | "character-picker"
            )
        {
            return self.link_back(app, &ui);
        }
        if ui.get_registering()
            && ((op == "back" && matches!(page.as_str(), "search" | "keys" | "connections"))
                || op == "tab" && arg == "new")
        {
            self.draft(&ui);
            return Ok(None);
        }
        if page == "trash" && op == "submit" {
            return call("trash", json!({"name":self.work["name"]}));
        }
        if op == "tab" || op == "back" {
            let target = if op == "back" {
                match page.as_str() {
                    "search" | "preview" | "key" | "remove-key" | "profile"
                    | "character-picker" | "art" => self.tab.clone(),
                    "trash" | "keys" => "more".into(),
                    "range" | "volume-list" | "book-detail" => "books".into(),
                    _ => "info".into(),
                }
            } else {
                arg.into()
            };
            return self.navigate(&ui, &target);
        }
        if page == "new" {
            return self.draft_action(&ui, op, arg);
        }
        if page == "record" && op == "pick" {
            if !ui.get_items().iter().any(|f| f.key == arg && !f.marked) {
                return Ok(None);
            }
            if let Some((field, value)) = arg.split_once(':') {
                return call(
                    "set-record",
                    json!({"field":field, "value":(!value.is_empty()).then_some(value)}),
                );
            }
            return Ok(None);
        }
        if page == "info" && op == "pick" && arg == "retry-kakao" && self.retry.is_object() {
            self.nav(&ui, "provider");
            return call("apply", self.retry.clone());
        }
        if page == "more" && op == "pick" {
            if arg == "book-import" {
                self.nav(&ui, "books");
                return call("book-import", Value::Null);
            }
            return self.navigate(&ui, arg);
        }
        if self.tab == "books" {
            return self.book_action(&ui, op, arg);
        }
        if page == "info" || page == "presentation" {
            return match (op, arg) {
                ("pick", "av-art") if self.kind() == "av" && !self.safe => {
                    call("av-art", Value::Null)
                }
                ("pick", "av-details") if self.kind() == "av" && !self.safe => {
                    call("av-details", Value::Null)
                }
                ("pick", "cover-file" | "background-file") => {
                    let Some(path) = rfd::FileDialog::new()
                        .add_filter("이미지", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                    else {
                        return Ok(None);
                    };
                    call(
                        "local-image",
                        json!({"role":if arg=="cover-file"{"cover"}else{"background"},"path":path}),
                    )
                }
                ("pick", "showcase") => call("showcase", json!(self.work["showcase"] != true)),
                ("pick", "import-art") => call("import-art", Value::Null),
                ("submit", _) => self.save(&ui),
                _ => Ok(None),
            };
        }
        if matches!(self.tab.as_str(), "keys" | "provider") {
            self.provider_action(&ui, op, arg)
        } else {
            self.link_action(app, &ui, op, arg)
        }
    }
    fn navigate(&mut self, ui: &WorkEdit, target: &str) -> Next {
        self.nav(ui, target);
        match target {
            "info" => self.info(ui),
            "record" if !self.id().is_empty() => return call("record", Value::Null),
            "presentation" => self.presentation(ui),
            "trash" => show(ui, "trash", "휴지통", "", vec![]),
            "more" => {
                let mut rows = Vec::new();
                if self.kind() == "manga" && !self.id().is_empty() {
                    rows.push(row("section", "권 관리", ""));
                    rows.push(row(
                        "range",
                        "권 범위와 번호",
                        "수록 범위 · 부별 번호 · 연결 안내",
                    ));
                    rows.push(row("scan", "책등·뒤표지 수집", "알라딘 · YES24"));
                    rows.push(row(
                        "book-import",
                        "로컬 권별 표지 가져오기",
                        "작품 폴더와 MangaDex 권 목록 확인",
                    ));
                }
                rows.push(row("section", "외부 서비스", ""));
                rows.push(row("keys", "API 설정", "서비스별 인증 정보"));
                if !self.id().is_empty() {
                    rows.push(row("section", "작품 관리", ""));
                    rows.push(row("trash", "휴지통으로", "원본 이미지와 영상 유지"));
                }
                show(ui, "more", "관리", "", rows);
            }
            "books" | "range" => {
                self.nav(ui, "books");
                self.books.range = target == "range";
                return call("books", Value::Null);
            }
            "book-import" => {
                self.nav(ui, "books");
                return call("book-import", Value::Null);
            }
            "provider" | "keys" => return self.provider_open(ui),
            "favorites" | "assets" if !self.safe => return self.links_open(ui),
            _ => self.info(ui),
        }
        Ok(None)
    }
    fn result(&mut self, app: &Trial, ui: &WorkEdit, op: &str, v: Value) -> Next {
        if self.inbox.is_some() {
            return self.inbox_result(app, ui, op, v);
        }
        if self.review.is_some() && matches!(op, "review-list" | "review-change" | "apply") {
            if op == "apply" {
                self.saved = true;
                return call("review-list", Value::Null);
            }
            self.saved |= op == "review-change";
            self.review.as_mut().unwrap().items = v;
            self.review_list(ui);
            if op == "review-change" {
                ui.set_notice("점검 상태 저장 완료".into());
            }
            return Ok(None);
        }
        match op {
            "register" => {
                self.work = v["work"].clone();
                self.retry = v["retry"].clone();
                self.saved = true;
                self.setup = Default::default();
                self.providers = Default::default();
                ui.set_registering(false);
                ui.set_draft_name("".into());
                let memo = ui.get_draft_note();
                ui.set_draft_note("".into());
                self.info(ui);
                if v["memoFailed"] == true {
                    if let Some((i, mut f)) = ui
                        .get_items()
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.key == "description")
                    {
                        f.value = memo;
                        ui.get_items().set_row_data(i, f);
                    }
                }
                ui.set_notice(text(&v["notice"]).into());
                Ok(None)
            }
            "record" | "set-record" => {
                self.record(ui, &v);
                if op == "set-record" {
                    self.saved = true;
                    ui.set_notice("저장 완료".into());
                }
                Ok(None)
            }
            "open" | "save" | "showcase" => {
                self.work = v;
                if op == "open" && !self.landing.is_empty() {
                    let target = std::mem::take(&mut self.landing);
                    self.info(ui);
                    return self.navigate(ui, &target);
                }
                if op == "showcase" {
                    self.presentation(ui);
                } else {
                    self.info(ui);
                }
                if op == "save" && std::mem::take(&mut self.save_and_leave) {
                    self.saved = true;
                    let (next, arg) = std::mem::take(&mut self.pending);
                    return self.action(app, &next, &arg);
                }
                if op != "open" {
                    self.saved = true;
                    ui.set_notice("저장 완료".into());
                }
                Ok(None)
            }
            "books" | "book-count" | "book-watch" | "book-range" | "book-review"
            | "book-import" => {
                self.saved |= op != "books";
                self.books.loaded(ui, op, v);
                Ok(None)
            }
            "av-art-save" => {
                self.saved = true;
                self.artwork = Default::default();
                self.presentation(ui);
                ui.set_notice("재킷 저장 완료".into());
                Ok(None)
            }
            "av-details" => {
                self.credits.open(ui, v);
                Ok(None)
            }
            "av-people" => {
                self.credits.search(ui, v);
                Ok(None)
            }
            "av-details-save" => {
                self.saved = true;
                self.credits = Default::default();
                self.info(ui);
                ui.set_notice("품번·출연자 저장 완료".into());
                Ok(None)
            }
            "local-image" => {
                self.saved = true;
                ui.set_notice("이미지 변경 완료".into());
                Ok(None)
            }
            "import-art" => {
                self.saved = true;
                ui.set_notice(format!("아트워크 {}개 가져옴", v).into());
                Ok(None)
            }
            _ if matches!(self.tab.as_str(), "keys" | "provider") => {
                self.provider_result(ui, op, v)
            }
            _ => self.link_result(app, ui, op, v),
        }
    }
}
struct Session {
    state: RefCell<State>,
    library: Rc<Library>,
    preview: media::Preview,
    delay: slint::Timer,
}
impl Session {
    fn profile(&self, app: &Trial) {
        let view = self.state.borrow_mut().links.view.take();
        self.preview.profile(app, self.library.root.clone(), view);
    }
    fn run(self: &Rc<Self>, app: &Trial, next: Next) {
        let ui = app.global::<WorkEdit>();
        let (op, data) = match next {
            Err(e) => {
                ui.set_notice(e.into());
                return;
            }
            Ok(None) => return,
            Ok(Some(req)) => req,
        };
        ui.set_busy(true);
        if op == "av-art" || op == "av-file" {
            self.av_artwork(app, op, data);
            return;
        }
        if op == "av-jacket" {
            self.load_jacket(app, data);
            return;
        }
        let id = self.state.borrow().id().to_owned();
        let session = self.clone();
        let root = self.library.root.clone();
        // A catalog refresh can still hold the editor lease after the previous
        // action. Wait for that lease without replaying the edit.
        self.library.catalog_write(
            app,
            move |db| {
                if op == "register" {
                    return providers::setup::register(&db.inner, root.as_deref(), data);
                }
                if op == "portrait-paste" {
                    let bytes = links::clipboard_png()?;
                    return db.inner.pc_paste_portrait(&bytes);
                }
                if op == "portrait-file" {
                    return db
                        .inner
                        .pc_import_portrait(std::path::Path::new(text(&data)));
                }
                if op == "local-image" {
                    use std::io::Read;
                    let file =
                        std::fs::File::open(text(&data["path"])).map_err(|_| "이미지 열기 실패")?;
                    let mut bytes = Vec::new();
                    file.take(16 * 1024 * 1024 + 1)
                        .read_to_end(&mut bytes)
                        .map_err(|_| "이미지 읽기 실패")?;
                    if bytes.len() > 16 * 1024 * 1024 {
                        return Err("이미지는 16MB까지 사용할 수 있습니다.");
                    }
                    return db.inner.pc_work_image(&id, text(&data["role"]), &bytes);
                }
                db.inner.pc_work(op, &id, data)
            },
            move |app, res| {
                let ui = app.global::<WorkEdit>();
                ui.set_busy(false);
                if !ui.get_opened() || app.get_private_mode() {
                    return;
                }
                if op == "trash" && res.is_ok() {
                    // Clear editor state without reopening the removed work.
                    let _ = session.state.borrow_mut().action(&app, "privacy", "");
                    app.invoke_work_trashed();
                    return;
                }
                let next = res.and_then(|v| session.state.borrow_mut().result(&app, &ui, op, v));
                if op == "favorite-change" && next.is_err() {
                    session.state.borrow_mut().links.undo_order(&app, &ui);
                }
                if matches!(
                    op,
                    "links"
                        | "favorites"
                        | "favorite-change"
                        | "favorite-files"
                        | "portrait-paste"
                        | "portrait-file"
                ) && next.is_ok()
                {
                    session.preview.thumbs(&app, session.library.root.clone());
                    session.profile(&app);
                }
                session.run(&app, next);
            },
        );
    }
}
pub(crate) fn attach(app: &Trial, library: Rc<Library>) {
    let ui = app.global::<WorkEdit>();
    ui.set_available(true);
    let session = Rc::new(Session {
        state: RefCell::default(),
        library,
        preview: Default::default(),
        delay: Default::default(),
    });
    let scans = scans::Scans::attach(app, session.library.clone());
    {
        let weak = app.as_weak();
        let inbox_session = session.clone();
        app.global::<crate::AvInbox>().on_act(move |op, arg| {
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<WorkEdit>();
            if ui.get_busy()
                || app.get_private_mode()
                || app.get_safe_only()
                || !app.get_allow_asset_edit()
            {
                return;
            }
            let next = inbox_session
                .state
                .borrow_mut()
                .inbox_modal_act(&app, &ui, &op, &arg);
            inbox_session.run(&app, next);
        });
    }
    let weak = app.as_weak();
    ui.on_act(move |op, arg| {
        let app = weak.unwrap();
        let ui = app.global::<WorkEdit>();
        if op == "quick-record" {
            let info = app.get_work_info();
            let id = info.id.to_string();
            if id.is_empty() {
                return;
            }
            let Some((field, raw)) = arg.split_once(':') else {
                return;
            };
            let field = field.to_owned();
            let raw = raw.to_owned();
            let session_ref = session.clone();
            session.library.write(
                &app,
                move |db| {
                    if matches!(field.as_str(), "status" | "ownedPlatform") {
                        let val = (!raw.is_empty()).then_some(raw.clone());
                        db.inner
                            .pc_work("set-record", &id, json!({"field": field, "value": val}))
                    } else if matches!(field.as_str(), "myScore" | "memo") {
                        let base = db.inner.pc_work("open", &id, Value::Null)?;
                        let mut changes = serde_json::Map::new();
                        if field == "myScore" {
                            let parsed = if raw.is_empty() {
                                Value::Null
                            } else {
                                let n: f64 = raw.parse().map_err(|_| "별점 형식 확인 필요")?;
                                json!(n)
                            };
                            changes.insert("myScore".into(), parsed);
                        } else {
                            let desc = if raw.is_empty() {
                                Value::Null
                            } else {
                                json!(raw)
                            };
                            changes.insert("description".into(), desc);
                        }
                        db.inner.pc_work(
                            "save",
                            &id,
                            json!({"base": base, "changes": Value::Object(changes)}),
                        )
                    } else {
                        Err("기록 항목 확인 필요")
                    }
                },
                move |app, res| {
                    let _ = &session_ref;
                    if app.get_private_mode() {
                        return;
                    }
                    if let Ok(v) = res {
                        let mut info = app.get_work_info();
                        if v.get("status").is_some() || v.get("ownedPlatform").is_some() {
                            info.status = text(&v["status"]).into();
                            info.owned_platform = text(&v["ownedPlatform"]).into();
                        } else {
                            info.score = v["myScore"].as_f64().map(|n| n as f32).unwrap_or(-1.0);
                            info.memo = text(&v["description"]).into();
                        }
                        app.set_work_info(info);
                        app.invoke_record_saved();
                    }
                },
            );
            return;
        }
        if op == "quick-showcase" {
            let info = app.get_work_info();
            let id = info.id.to_string();
            if id.is_empty() {
                return;
            }
            let next_val = !info.showcase;
            session.library.write(
                &app,
                move |db| db.inner.pc_work("showcase", &id, json!(next_val)),
                move |app, res| {
                    if app.get_private_mode() {
                        return;
                    }
                    if let Ok(v) = res {
                        let mut info = app.get_work_info();
                        info.showcase = v["showcase"] == true;
                        app.set_work_info(info);
                        app.invoke_record_saved();
                    }
                },
            );
            return;
        }
        if op == "quick-scan" {
            let id = app.get_work_info().id.to_string();
            if !id.is_empty() {
                scans.manual(&app, id);
            }
            return;
        }
        if op != "privacy"
            // Looking at another character changes nothing, so it need not wait for a save.
            && (ui.get_busy() && !arg.starts_with("show:")
                || app.get_private_mode()
                || !app.get_allow_asset_edit()
                || app.get_safe_only()
                    && (op == "asset"
                        || op == "favorite-index"
                        || matches!(op.as_str(), "tab" | "inspect")
                            && matches!(arg.as_str(), "assets" | "favorites")))
        {
            return;
        }
        if op == "pick" && ui.get_page() == "av-art" {
            if let Some(face) = arg.strip_prefix("file:") {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("이미지", &["jpg", "jpeg", "png", "webp"])
                    .pick_file()
                {
                    ui.invoke_act(
                        "av-file".into(),
                        format!("{face}:{}", path.display()).into(),
                    );
                }
                return;
            }
        }
        if ui.get_page() == "new" && matches!(op.as_str(), "typed" | "suggest" | "manual") {
            if op == "manual" {
                ui.set_manual(!ui.get_manual());
            }
            session.suggest(&app, ui.get_manual(), op == "suggest");
            return;
        }
        if ui.get_suggesting() && matches!(op.as_str(), "tab" | "pick" | "submit") {
            return;
        }
        if op == "privacy" || ui.get_page() == "asset-detail" {
            session.preview.clear(&app);
        }
        if op == "pick" && arg == "scan" {
            let state = session.state.borrow();
            if state.kind() == "manga" && !state.id().is_empty() {
                scans.manual(&app, state.id().to_owned());
            }
            return;
        }
        if op == "inspect" && arg == "scan" {
            let id = app.get_work_info().id.to_string();
            if !id.is_empty() {
                scans.manual(&app, id);
            }
            return;
        }
        let next = session.state.borrow_mut().action(&app, &op, &arg);
        if next.is_ok()
            && op == "pick"
            && ui.get_docked()
            && ui.get_page() == "asset-detail"
            && !app.get_safe_only()
        {
            if let Some(id) = arg.strip_prefix("asset:") {
                session.preview.open(&app, &session.library, id.to_owned());
            }
        }
        if op == "back" && ui.get_page() == "assets"
            || (ui.get_page() == "favorite-grid"
                || (arg.starts_with("portrait") && ui.get_page() == "favorite-cover"))
                && ui.get_opened()
                && !arg.starts_with("show:")
                && matches!(&next, Ok(None))
        {
            session.preview.thumbs(&app, session.library.root.clone());
        }
        session.profile(&app);
        session.run(&app, next);
    });
}
