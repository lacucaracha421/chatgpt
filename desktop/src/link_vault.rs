//! The Home link collection is a regular encrypted text note. Only a
//! confirmed import may pass a public URL to the shared asset ingester.
use crate::{home_notes::Editor, AssetActions, Board, LinkVault, Trial, WebLink};
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};
use url::Url;

#[cfg(all(feature = "home-account", windows))]
mod drop_url;

pub type Shared = Rc<RefCell<Session>>;
const TITLE: &str = "링크 보관";

fn valid(value: &str) -> Option<String> {
    let link = Url::parse(value.trim()).ok()?;
    if !matches!(link.scheme(), "http" | "https")
        || !link.has_host()
        || !link.username().is_empty()
        || link.password().is_some()
    {
        return None;
    }
    Some(link.to_string())
}

fn host(url: &str) -> String {
    let name = Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default();
    name.strip_prefix("www.").unwrap_or(&name).to_string()
}

fn str_at<'a>(row: &'a Value, field: &str) -> &'a str {
    row[field].as_str().unwrap_or_default()
}

fn needs_title(row: &Value) -> bool {
    let title = str_at(row, "title").trim();
    title.is_empty() || title.strip_prefix("www.").unwrap_or(title) == host(str_at(row, "url"))
}

// Corresponds to parseLinks in the web client. Keep unknown object fields,
// and never overwrite surrounding text, a broken fence or malformed rows.
fn parse(raw: &str) -> Option<Vec<Value>> {
    let body = raw.trim();
    if body.is_empty() {
        return Some(vec![]);
    }
    let mut rows: Vec<Value> = if let Some((before, tail)) = body.split_once("```json") {
        if !matches!(before.trim(), "" | TITLE) {
            return None;
        }
        let (json, after) = tail.rsplit_once("```")?;
        if !after.trim().is_empty() {
            return None;
        }
        serde_json::from_str(json).ok()?
    } else if body.starts_with('[') {
        serde_json::from_str(body).ok()?
    } else {
        body.lines()
            .filter(|v| !v.is_empty())
            .map(|v| {
                let url = valid(v)?;
                Some(json!({"url":url,"title":host(&url),"savedAt":"1970-01-01T00:00:00.000Z"}))
            })
            .collect::<Option<Vec<_>>>()?
    };
    for row in &mut rows {
        let url = valid(row["url"].as_str()?)?;
        row["title"].as_str()?;
        DateTime::parse_from_rfc3339(row["savedAt"].as_str()?).ok()?;
        if !row["siteName"].is_null() {
            row["siteName"].as_str()?;
        }
        if !row["imported"].is_null() {
            row["imported"].as_u64()?;
        }
        if !row["imageUrl"].is_null() {
            valid(row["imageUrl"].as_str()?)?;
        }
        row["url"] = Value::String(url);
    }
    let mut seen = HashSet::new();
    rows.retain(|r| seen.insert(r["url"].clone()));
    Some(rows)
}
fn elapsed(row: &Value) -> String {
    let Ok(saved) = DateTime::parse_from_rfc3339(str_at(row, "savedAt")) else {
        return String::new();
    };
    let n = Utc::now().signed_duration_since(saved).num_minutes();
    match n {
        ..=0 => "방금".into(),
        1..=59 => format!("{n}분 전"),
        60..=1439 => format!("{}시간 전", n / 60),
        _ => format!("{}일 전", n / 1440),
    }
}

#[derive(Default)]
pub struct Session {
    id: String,
    revision: i64,
    items: Vec<Value>,
    removed: Option<(String, usize, Value)>,
    removal: u64,
    writer: Option<Arc<Editor>>,
    epoch: u64,
    worker: bool,
    tried: HashSet<String>,
    cache: HashMap<String, Image>,
    clear_field: bool,
    message: String,
}

fn paint(app: &Trial, state: &Session) {
    let ui = app.global::<LinkVault>();
    let images = state
        .items
        .iter()
        .filter(|r| r["imageUrl"].is_string())
        .count();
    ui.set_total(state.items.len() as i32);
    ui.set_images(images as i32);
    let rows: Vec<_> = state
        .items
        .iter()
        .filter(|row| !ui.get_only_images() || row["imageUrl"].is_string())
        .map(|r| {
            let url = str_at(r, "url");
            let source = str_at(r, "imageUrl");
            let site = str_at(r, "siteName");
            let title = str_at(r, "title");
            let meta = if site.is_empty() {
                host(url)
            } else {
                site.to_string()
            };
            let mut detail = format!("{meta}  ·  {}", elapsed(r));
            let imported = r["imported"].as_u64().unwrap_or_default();
            if imported > 0 {
                detail.push_str(&format!("  ·  기타에 {imported}장 보관"));
            } else if source.is_empty() {
                detail.push_str(if needs_title(r) {
                    "  ·  미리보기 미확인"
                } else {
                    "  ·  이미지 없음"
                });
            }
            WebLink {
                url: url.into(),
                title: if title.is_empty() {
                    host(url).into()
                } else {
                    title.into()
                },
                detail: detail.into(),
                picture: state.cache.get(source).cloned().unwrap_or_default(),
                importable: !source.is_empty() && imported == 0,
            }
        })
        .collect();
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
}

pub fn present(app: &Trial, shared: &Shared, notes: &[Value], writer: Option<Arc<Editor>>) {
    let ui = app.global::<LinkVault>();
    let mut state = shared.borrow_mut();
    let usable = |r: &&Value| r["type"] == "text" && r["deleted"] != true;
    let note = notes
        .iter()
        .filter(usable)
        .find(|r| r["id"] == state.id)
        .or_else(|| {
            notes
                .iter()
                .filter(usable)
                .filter(|r| str_at(r, "title").trim() == TITLE)
                .min_by_key(|r| (str_at(r, "createdAt"), str_at(r, "id")))
        })
        .unwrap_or(&Value::Null);
    state.id = str_at(note, "id").to_string();
    state.revision = note["localRevision"].as_i64().unwrap_or(0);
    state.writer = writer;
    let records = parse(str_at(note, "body"));
    let conflict = note["readOnly"] == true;
    let b = app.global::<Board>();
    ui.set_editable(b.get_writable() && records.is_some() && !conflict);
    if records.is_none() {
        b.set_error("‘링크 보관’ 메모의 형식 확인 필요 · 원래 내용 유지".into());
    } else if conflict {
        b.set_error("메모에서 충돌 해결 필요".into());
    } else if !b.get_writable() {
        b.set_error("읽기 전용".into());
    }
    state.items = records.unwrap_or_default();
    ui.set_can_import(app.get_allow_asset_edit() && !app.get_safe_only() && state.writer.is_some());
    paint(app, &state);
    drop(state);
    schedule(app, shared);
}
pub fn saved(app: &Trial, shared: &Shared, id: &str) {
    if !app.global::<LinkVault>().get_opened() {
        return;
    }
    let mut session = shared.borrow_mut();
    session.id = id.to_owned();
    let ui = app.global::<LinkVault>();
    if session.clear_field {
        ui.set_draft(Default::default());
    }
    if session.message == "링크 삭제됨" {
        ui.set_can_undo(true);
        let weak = app.as_weak();
        let pending = shared.clone();
        let ticket = (session.epoch, session.removal);
        slint::Timer::single_shot(std::time::Duration::from_secs(8), move || {
            if let Some(app) = weak.upgrade() {
                let mut s = pending.borrow_mut();
                if ticket == (s.epoch, s.removal) {
                    s.removed = None;
                    app.global::<LinkVault>().set_can_undo(false);
                }
            }
        });
    }
    ui.set_status(std::mem::take(&mut session.message).into());
}

fn save(app: &Trial, shared: &Shared, rows: Vec<Value>, clear: bool, message: &str) {
    let mut s = shared.borrow_mut();
    let body = format!(
        "{TITLE}\n\n```json\n{}\n```",
        serde_json::to_string_pretty(&rows).unwrap()
    );
    let mut command =
        json!({"op":"note","type":"text","id":s.id,"revision":s.revision,"body":body});
    if s.id.is_empty() {
        command["title"] = TITLE.into();
    }
    s.clear_field = clear;
    s.message = message.to_string();
    drop(s);
    crate::board::submit(app, command);
}

fn active(app: &Trial) -> bool {
    app.get_board_open()
        && app.global::<LinkVault>().get_opened()
        && !app.get_private_mode()
        && app.global::<Board>().get_ready()
}

#[cfg(feature = "home-account")]
fn schedule(app: &Trial, shared: &Shared) {
    use app_lib::library::MemoEditor;
    use base64::Engine;
    if !active(app) || app.get_safe_only() || !app.get_library() {
        return;
    }
    let mut s = shared.borrow_mut();
    if s.worker {
        return;
    }
    let previews = app.global::<LinkVault>().get_editable();
    let Some((target, thumbnail)) = s.items.iter().find_map(|r| {
        let source = str_at(r, "imageUrl");
        let page = str_at(r, "url");
        if !source.is_empty() && !s.tried.contains(&format!("image:{source}")) {
            Some((source.to_owned(), true))
        } else if previews && needs_title(r) && !s.tried.contains(page) {
            Some((page.to_owned(), false))
        } else {
            None
        }
    }) else {
        return;
    };
    let key = if thumbnail {
        format!("image:{target}")
    } else {
        target.clone()
    };
    s.worker = true;
    let epoch = s.epoch;
    let (tx, rx) = futures_channel::oneshot::channel();
    let url = target.clone();
    std::thread::spawn(move || {
        let mut picture = None;
        let mut preview = None;
        if thumbnail {
            picture = MemoEditor::link_thumbnail(&url).ok().and_then(|data| {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(data.split_once(',')?.1)
                    .ok()?;
                crate::works::decode_image(&bytes, 160, false)
            });
        } else {
            preview = MemoEditor::link_preview(&url).ok();
        }
        let _ = tx.send((picture, preview));
    });
    let weak = app.as_weak();
    let shared = shared.clone();
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else { return };
        let mut s = shared.borrow_mut();
        if s.epoch != epoch {
            return;
        }
        if !active(&app) || app.get_safe_only() {
            s.worker = false;
            return;
        }
        let ui = app.global::<LinkVault>();
        let mut updated = None;
        if !app.global::<Board>().get_busy() {
            s.tried.insert(key);
            if let Ok((picture, preview)) = result {
                if let Some(pixels) = picture {
                    s.cache.insert(target.clone(), Image::from_rgba8(pixels));
                    paint(&app, &s);
                }
                if let Some(data) = preview.filter(|_| ui.get_editable()) {
                    let mut items = s.items.clone();
                    if let Some(r) = items
                        .iter_mut()
                        .find(|r| r["url"] == target && needs_title(r))
                    {
                        if !str_at(&data, "title").trim().is_empty()
                            && !needs_title(&json!({"url":target,"title":data["title"]}))
                        {
                            r["title"] = data["title"].clone();
                        }
                        if str_at(r, "siteName").is_empty() && data["siteName"].is_string() {
                            r["siteName"] = data["siteName"].clone();
                        }
                        if !r["imageUrl"].is_string() {
                            if let Some(img) = valid(str_at(&data, "imageUrl")) {
                                r["imageUrl"] = img.into();
                            }
                        }
                        if items != s.items {
                            updated = Some(items);
                        }
                    }
                }
            }
        }
        drop(s);
        if let Some(items) = updated {
            save(&app, &shared, items, false, ui.get_status().as_str());
        }
        // Bound background reads to one request at a time and stop on exit.
        slint::Timer::single_shot(std::time::Duration::from_millis(750), move || {
            let Some(app) = weak.upgrade() else { return };
            if shared.borrow().epoch == epoch {
                shared.borrow_mut().worker = false;
                schedule(&app, &shared);
            }
        });
    })
    .unwrap();
}
#[cfg(not(feature = "home-account"))]
fn schedule(_: &Trial, _: &Shared) {}

#[cfg(feature = "home-account")]
fn mark_imported(rows: &mut [Value], link: &str, count: u64) -> bool {
    let Some(row) = rows.iter_mut().find(|r| r["url"] == link) else {
        return false;
    };
    row["imported"] = count.into();
    true
}

#[cfg(feature = "home-account")]
fn import(app: &Trial, shared: &Shared, link: String) {
    let ui = app.global::<LinkVault>();
    if !ui.get_can_import() || app.get_safe_only() || !app.get_allow_asset_edit() {
        return;
    }
    let s = shared.borrow();
    let Some(writer) = s.writer.clone() else {
        return;
    };
    let Some(r) = s
        .items
        .iter()
        .find(|r| r["url"] == link && r["imported"].as_u64().unwrap_or_default() == 0)
    else {
        return;
    };
    let Some(image) = valid(str_at(r, "imageUrl")) else {
        return;
    };
    let epoch = s.epoch;
    app.global::<Board>().set_busy(true);
    ui.set_status("이미지 가져오는 중".into());
    let (tx, rx) = futures_channel::oneshot::channel();
    let url = link.clone();
    std::thread::spawn(move || {
        let _ = tx.send(writer.inner.import_link_images(&url, Some(&image)));
    });
    let shared = shared.clone();
    let weak = app.as_weak();
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else { return };
        if shared.borrow().epoch != epoch {
            return;
        }
        app.global::<Board>().set_busy(false);
        let ui = app.global::<LinkVault>();
        let Ok(Ok(data)) = result else {
            ui.set_status("이미지 가져오기 실패".into());
            return;
        };
        let count = data["imported"].as_u64().unwrap_or_default();
        let warning = str_at(&data, "message");
        if count == 0 {
            ui.set_status(
                if warning.is_empty() {
                    "가져올 이미지 없음"
                } else {
                    warning
                }
                .into(),
            );
            return;
        }
        let outcome = format!("기타에 {count}장 보관  {warning}");
        ui.set_status(outcome.as_str().into());
        if !active(&app) {
            return;
        }
        let mut rows = shared.borrow().items.clone();
        if mark_imported(&mut rows, &link, count) {
            save(&app, &shared, rows, false, &outcome);
        }
    })
    .unwrap();
}

pub fn attach(app: &Trial, shared: Shared) {
    let ui = app.global::<LinkVault>();
    #[cfg(all(feature = "home-account", windows))]
    let zone = drop_url::attach(app);
    let (weak, s) = (app.as_weak(), shared.clone());
    ui.on_reset(move || {
        let app = weak.unwrap();
        let ui = app.global::<LinkVault>();
        let epoch = s.borrow().epoch.wrapping_add(1);
        *s.borrow_mut() = Session {
            epoch,
            ..Default::default()
        };
        #[cfg(all(feature = "home-account", windows))]
        zone.borrow_mut().take();
        ui.set_accepts_url(false);
        ui.set_opened(false);
        ui.set_editable(false);
        ui.set_can_import(false);
        ui.set_only_images(false);
        ui.set_can_undo(false);
        ui.set_status(Default::default());
        ui.set_rows(Default::default());
        ui.set_draft(Default::default());
    });
    let weak = app.as_weak();
    ui.on_act(move |op, value| {
        let app = weak.unwrap();
        let ui = app.global::<LinkVault>();
        let b = app.global::<Board>();
        if !active(&app) || b.get_busy() {
            return;
        }
        if op == "filter" {
            ui.set_only_images(value == "images");
            paint(&app, &shared.borrow());
            return;
        }
        if op == "open" || op == "copy" {
            if let Some(url) = valid(&value) {
                if op == "open" {
                    if webbrowser::open(&url).is_err() {
                        ui.set_status("브라우저 열기 실패".into());
                    }
                } else {
                    let copied = app.global::<AssetActions>().invoke_copy(url.into());
                    ui.set_status(
                        if copied {
                            "주소 복사 완료"
                        } else {
                            "주소 복사 실패"
                        }
                        .into(),
                    );
                }
            }
            return;
        }
        if !ui.get_editable() || !b.get_writable() {
            return;
        }
        let mut rows = shared.borrow().items.clone();
        match op.as_str() {
            "add" | "paste" => {
                let mut input = value.to_string();
                #[cfg(all(windows, feature = "home-account"))]
                if op == "paste" {
                    input = clipboard_win::get_clipboard_string().unwrap_or_default();
                }
                let Some(url) = valid(&input) else {
                    ui.set_status("http 또는 https 주소 확인 필요".into());
                    return;
                };
                let mut row = rows
                    .iter()
                    .find(|r| r["url"] == url)
                    .cloned()
                    .unwrap_or_else(|| json!({"url":url,"title":host(&url)}));
                rows.retain(|r| r["url"] != url);
                row["savedAt"] = Utc::now()
                    .to_rfc3339_opts(SecondsFormat::Millis, true)
                    .into();
                rows.insert(0, row);
                ui.set_only_images(false);
                save(
                    &app,
                    &shared,
                    rows,
                    op == "add" && ui.get_draft() == value,
                    "링크 저장 완료",
                );
            }
            "delete" if !value.is_empty() => {
                if let Some(pos) = rows.iter().position(|r| r["url"] == value.as_str()) {
                    let mut s = shared.borrow_mut();
                    s.removal = s.removal.wrapping_add(1);
                    s.removed = Some((s.id.clone(), pos, rows.remove(pos)));
                    drop(s);
                    ui.set_can_undo(false);
                    save(&app, &shared, rows, false, "링크 삭제됨");
                }
            }
            "undo" if ui.get_can_undo() => {
                let mut s = shared.borrow_mut();
                ui.set_can_undo(false);
                let Some((id, pos, row)) = s.removed.take() else {
                    return;
                };
                if id != s.id || rows.iter().any(|r| r["url"] == row["url"]) {
                    return;
                }
                rows.insert(pos.min(rows.len()), row);
                drop(s);
                save(&app, &shared, rows, false, "링크 복원 완료");
            }
            #[cfg(feature = "home-account")]
            "import" => import(&app, &shared, value.to_string()),
            _ => (),
        }
    });
}

pub fn shortcut(app: &Trial, path: &std::path::Path) {
    if !active(app) || !app.global::<LinkVault>().get_editable() {
        return;
    }
    let ui = app.global::<LinkVault>();
    let url = (|| {
        if !path.extension()?.eq_ignore_ascii_case("url") {
            return None;
        }
        let file = std::fs::File::open(path).ok()?;
        if !file.metadata().ok()?.is_file() {
            return None;
        }
        use std::io::Read;
        let mut content = String::new();
        file.take(64 * 1024).read_to_string(&mut content).ok()?;
        content
            .lines()
            .find_map(|line| valid(line.strip_prefix("URL=")?))
    })();
    if let Some(url) = url {
        ui.invoke_act("add".into(), url.into());
    } else {
        ui.set_status("인터넷 바로 가기(.url) 파일 확인 필요".into());
    }
}

#[cfg(feature = "home-account")]
pub fn check_format() {
    let mut canonical = parse("https://example.org\nhttps://example.org/\n").unwrap();
    assert_eq!(canonical.len(), 1);
    canonical[0]["imageUrl"] = json!("https://example.org/test.png");
    canonical[0]["title"] = json!("표지 이미지");
    assert!(mark_imported(&mut canonical, "https://example.org/", 1));
    let saved = parse(&serde_json::to_string(&canonical).unwrap()).unwrap();
    assert_eq!(saved[0]["imported"], 1);
    assert_eq!(saved[0]["title"], "표지 이미지");
    assert_eq!(canonical[0]["url"], "https://example.org/");
    let text = "링크 보관\n\n```json\n[]\n```";
    assert!(parse(text).unwrap().is_empty());
    assert!(parse(&format!("{text}\n개인 메모")).is_none());
    assert!(parse("https://user:secret@example.org/").is_none());
}
