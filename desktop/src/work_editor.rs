//! Native work editor. Snapshot a stable work ID and run blocking operations off the UI thread.
mod links;
mod providers;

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
    providers: providers::Providers,
    links: links::Links,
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
        if self.settings {
            ui.set_title("컬렉션 외부 서비스".into());
            ui.set_tabs(model(vec![WorkEntry {
                marked: true,
                ..row("keys", "API 설정", "")
            }]));
            return;
        }
        let mut tabs = vec![("info", "작품 정보")];
        if self.kind() != "av" {
            tabs.push(("provider", "외부 연동"));
        }
        if !self.id().is_empty() {
            tabs.push((
                "presentation",
                if self.kind() == "av" {
                    "전시"
                } else {
                    "표지·전시"
                },
            ));
        }
        if !self.safe && !self.id().is_empty() {
            tabs.push(("assets", "연결 에셋"));
            if self.kind() != "av" {
                tabs.push(("favorites", "최애 캐릭터"));
            }
        }
        tabs.push(("keys", "API 설정"));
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
    fn info(&mut self, ui: &WorkEdit) {
        self.nav(ui, "info");
        let new = self.id().is_empty();
        let mut fields = vec![field("name", "작품명", &self.work["name"], "필수")];
        if !new {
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
            if new {
                "작품 추가"
            } else {
                "변경 저장"
            },
            fields,
        );
        if new {
            ui.set_notice("외부 연동에서 검색한 작품을 바로 추가할 수 있습니다.".into());
        }
    }
    fn presentation(&self, ui: &WorkEdit) {
        let mut fields = vec![];
        if self.kind() != "av" {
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
        show(
            ui,
            "presentation",
            if self.kind() == "av" {
                "전시"
            } else {
                "작품 이미지와 전시"
            },
            "",
            fields,
        );
    }
    fn save(&self, ui: &WorkEdit) -> Next {
        let name = value(ui, "name");
        if name.is_empty() {
            return Err("작품명 입력 필요");
        }
        if self.id().is_empty() {
            return call(
                "create",
                json!({"name":name,"type":self.kind(),"description":value(ui,"description")}),
            );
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
        if op == "discard" {
            let (op, arg) = std::mem::take(&mut self.pending);
            ui.set_discard(false);
            for (i, mut f) in ui.get_items().iter().enumerate() {
                if f.edit || f.key.starts_with("work:") {
                    f.value = f.original.clone();
                    f.marked = f.initial;
                    ui.get_items().set_row_data(i, f);
                }
            }
            return self.action(app, &op, &arg);
        }
        if (matches!(op, "close" | "back" | "tab")
            || op == "pick" && (page == "info" || matches!(arg, "link" | "remove")))
            && ui.get_items().iter().any(|f| {
                f.edit && f.key != "query" && f.original != f.value
                    || f.key.starts_with("work:") && f.marked != f.initial
            })
        {
            self.pending = (op.into(), arg.into());
            ui.set_discard(true);
            return Ok(None);
        }
        if op == "close"
            || op == "privacy"
            || op == "back" && self.settings && page == "keys"
            || op == "back" && matches!(page.as_str(), "info" | "asset-picker" | "loading")
        {
            let id = if self.saved {
                self.id().to_owned()
            } else {
                String::new()
            };
            let assets = self.asset_changed;
            *self = Self::default();
            ui.set_items(Default::default());
            ui.set_tabs(Default::default());
            ui.set_title("".into());
            ui.set_opened(false);
            ui.set_discard(false);
            if op != "privacy" {
                app.invoke_work_edit_finished(id.into(), assets);
            }
            return Ok(None);
        }
        if matches!(op, "new" | "open" | "asset" | "settings") {
            *self = Self::default();
            self.safe = app.get_safe_only();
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
            if op == "open" {
                self.work = json!({"id":arg});
                return call("open", Value::Null);
            }
            self.work = json!({"type":arg});
            self.info(&ui);
            return Ok(None);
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
            return self.link_back(&ui);
        }
        if op == "tab" || op == "back" {
            let target = if op == "back" {
                match page.as_str() {
                    "search" | "preview" | "key" | "remove-key" | "profile"
                    | "character-picker" | "art" => self.tab.clone(),
                    _ => "info".into(),
                }
            } else {
                arg.into()
            };
            self.nav(&ui, &target);
            match target.as_str() {
                "info" => self.info(&ui),
                "presentation" => self.presentation(&ui),
                "provider" | "keys" => return self.provider_open(&ui),
                _ => return self.links_open(&ui),
            }
            return Ok(None);
        }
        if page == "info" || page == "presentation" {
            return match (op, arg) {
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
            self.link_action(&ui, op, arg)
        }
    }
    fn result(&mut self, ui: &WorkEdit, op: &str, v: Value) -> Next {
        match op {
            "open" | "save" | "create" | "showcase" => {
                self.work = v;
                if op == "showcase" {
                    self.presentation(ui);
                } else {
                    self.info(ui);
                }
                if op != "open" {
                    self.saved = true;
                    ui.set_notice("저장 완료".into());
                }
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
            _ => self.link_result(ui, op, v),
        }
    }
}
struct Session {
    state: RefCell<State>,
    library: Rc<Library>,
}
impl Session {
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
        let id = self.state.borrow().id().to_owned();
        let session = self.clone();
        self.library.write(
            app,
            move |db| {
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
                let next = res.and_then(|v| session.state.borrow_mut().result(&ui, op, v));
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
    });
    let weak = app.as_weak();
    ui.on_act(move |op, arg| {
        let app = weak.unwrap();
        let ui = app.global::<WorkEdit>();
        if op != "privacy"
            && (ui.get_busy()
                || app.get_private_mode()
                || !app.get_allow_asset_edit()
                || app.get_safe_only()
                    && (op == "asset"
                        || op == "tab" && matches!(arg.as_str(), "assets" | "favorites")))
        {
            return;
        }
        let next = session.state.borrow_mut().action(&app, &op, &arg);
        session.run(&app, next);
    });
}
