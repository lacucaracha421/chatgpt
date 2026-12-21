//! Only explicit pack actions call the existing card service. Persist the
//! operation ID before a mutation. On a lost response, read the server's
//! decision before allowing another attempt, even after a process restart.
use super::{account::Card, cover};
use crate::{library, works, PackChoice, Packs, Trial};
use app_lib::library::home::{self, PackRequest};
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

type Service = Arc<dyn Fn(PackRequest<'_>) -> Option<Value> + Send + Sync>;
type Error = &'static str;
const CONNECTION: Error = "카드팩 조회 실패 · 서버 연결 확인 필요";
const STORAGE: Error = "재시도 정보 저장 실패 · 요청 중단";
const UNKNOWN: Error = "결과 미확인 · 팩 목록에서 다시 확인 필요";

fn key_file(root: &Path, origin: &str) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher, DefaultHasher};
    let mut h = DefaultHasher::new();
    (root, origin).hash(&mut h);
    let config = PathBuf::from(std::env::var_os("APPDATA")?);
    config.is_absolute().then(|| {
        config
            .join("com.lakomics.desktop")
            .join(format!("card-pack-{:016x}.json", h.finish()))
    })
}
fn store(path: &Path, data: &Value) -> Result<(), Error> {
    fs::create_dir_all(path.parent().ok_or(STORAGE)?).map_err(|_| STORAGE)?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, data.to_string())
        .and_then(|_| fs::rename(tmp, path))
        .map_err(|_| STORAGE)
}

fn service(root: PathBuf, origin: String) -> Service {
    Arc::new(move |request| {
        let (db, _guards) = library::account_connection(&root)?;
        home::pack(&db, &origin, request)
    })
}

struct Draw {
    raw: Value,
    cards: Vec<Card>,
    notice: &'static str,
}
enum Reply {
    List(Value, String),
    Result(Draw),
}

fn execute(
    root: Option<&Path>,
    file: &Path,
    call: &Service,
    op: &str,
    id: &str,
    slots: &[u8],
) -> Result<Reply, Error> {
    let mut saved: Value = match fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| STORAGE)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(_) => return Err(STORAGE),
    };
    if !saved.is_object() {
        return Err(STORAGE);
    }
    if op == "list" {
        let list = call(PackRequest::State).ok_or(CONNECTION)?;
        return Ok(Reply::List(
            list,
            saved["last"].as_str().unwrap_or_default().to_owned(),
        ));
    }
    let mut notice = "";
    let mut response = if op == "read" {
        call(PackRequest::Read(id)).ok_or(CONNECTION)?
    } else {
        let name = format!("{op}:{id}");
        let key = saved[&name]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(home::card_operation_id);
        saved[&name] = json!(key);
        store(file, &saved)?;
        let response = match op {
            "open" => call(PackRequest::Open(id, &key)),
            "keep" => call(PackRequest::Keep(id, &key, slots)),
            _ => return Err(CONNECTION),
        }
        .or_else(|| call(PackRequest::Read(id)))
        .ok_or(UNKNOWN)?;
        if op == "keep" {
            if response["expired"] == true && response["keptAt"].is_null() {
                notice = "정리 기간 만료";
            } else if response["keptAt"].is_null() {
                return Err(UNKNOWN);
            } else {
                let kept: Vec<_> = response["cards"]
                    .as_array()
                    .ok_or(UNKNOWN)?
                    .iter()
                    .enumerate()
                    .filter(|(_, card)| card["kept"] == true)
                    .map(|(i, card)| slot(card, i))
                    .collect::<Option<Vec<u8>>>()
                    .ok_or(UNKNOWN)?;
                if kept.len() != slots.len() || kept.iter().any(|s| !slots.contains(s)) {
                    notice = "이미 정리된 팩 · 서버 결과 표시";
                }
            }
        }
        response
    };
    if response["packId"] != id {
        return Err(UNKNOWN);
    }
    let items = response["cards"]
        .as_array()
        .filter(|items| items.len() == 5)
        .ok_or(UNKNOWN)?;
    let mut seen = [false; 5];
    let cards = items
        .iter()
        .enumerate()
        .map(|(i, r)| {
            if std::mem::replace(&mut seen[slot(r, i)? as usize], true) {
                return None;
            }
            Card::read(root, r)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(UNKNOWN)?;
    let complete = response["keptAt"].as_str().is_some() || response["expired"] == true;
    saved.as_object_mut().unwrap().remove(&format!("open:{id}"));
    if complete {
        saved.as_object_mut().unwrap().remove(&format!("keep:{id}"));
    }
    saved["last"] = json!(id);
    if store(file, &saved).is_err() {
        notice = "서버 결과 확인 · 이 PC의 최근 팩 기록 저장 실패";
    }
    response["canChoose"] = json!(!complete);
    Ok(Reply::Result(Draw {
        raw: response,
        cards,
        notice,
    }))
}

fn slot(card: &Value, index: usize) -> Option<u8> {
    let n = if card["slot"].is_null() {
        index as u64
    } else {
        card["slot"].as_u64()?
    };
    (n < 5).then_some(n as u8)
}

#[derive(Default)]
struct Session {
    ticket: usize,
    result: Value,
    shown: [bool; 5],
    choices: [bool; 5],
}

fn publish(ui: &Packs, s: &Session) {
    let count = s.shown.iter().filter(|v| **v).count();
    ui.set_revealed(count as i32);
    ui.set_selected(s.choices.iter().filter(|v| **v).count() as i32);
    ui.set_shown(ModelRc::new(VecModel::from(s.shown.to_vec())));
    ui.set_chosen(ModelRc::new(VecModel::from(s.choices.to_vec())));
    ui.set_can_choose(count == 5 && s.result["canChoose"] == true);
}

fn reveal(ui: &Packs, s: &mut Session, op: &str, index: Option<usize>) {
    let Some(rows) = s.result["cards"].as_array() else {
        return;
    };
    ui.set_confirm(false);
    if op == "flip" {
        let Some(i) = index.filter(|i| *i < 5) else {
            return;
        };
        if s.shown.iter().all(|v| *v) && s.result["canChoose"] == true {
            s.choices[i] = !s.choices[i];
        } else {
            s.shown[i] = true;
        }
    } else if op == "best" {
        let best = (0..5).filter(|i| !s.shown[*i]).max_by_key(|i| {
            ["n", "r", "sr", "ssr", "ur", "lr"]
                .iter()
                .position(|tier| rows[*i]["tier"] == *tier)
        });
        for i in 0..5 {
            s.shown[i] = Some(i) != best;
        }
    } else if op == "skip" {
        s.shown = [true; 5];
    } else if op == "all" && ui.get_can_choose() {
        s.choices = [!s.choices.iter().all(|x| *x); 5];
    }
    publish(ui, s);
}

fn label(id: &str) -> String {
    let pack = if id.starts_with("b-") {
        "보너스 팩"
    } else {
        "일일 팩"
    };
    format!("{}  ·  {pack}", id.get(2..).unwrap_or_default())
}
fn list(ui: &Packs, value: &Value, last: &str) {
    let mut rows = vec![];
    for (field, key, op, verb) in [
        ("pendingKeep", "packId", "read", "정리하기"),
        ("unopened", "id", "open", "개봉"),
    ] {
        for pack in value[field].as_array().into_iter().flatten() {
            let Some(id) = pack[key].as_str() else {
                continue;
            };
            let expiry = pack["expiresAt"]
                .as_str()
                .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                .map(|d| {
                    d.with_timezone(&chrono::Local)
                        .format("%m/%d %H:%M까지")
                        .to_string()
                })
                .unwrap_or_default();
            rows.push(PackChoice {
                id: id.into(),
                title: label(id).into(),
                caption: verb.into(),
                op: op.into(),
                expiry: expiry.into(),
            });
        }
    }
    if !last.is_empty() && !rows.iter().any(|r| r.id == last) {
        rows.push(PackChoice {
            id: last.into(),
            title: label(last).into(),
            caption: "최근 결과".into(),
            op: "read".into(),
            expiry: Default::default(),
        });
    }
    ui.set_choices(ModelRc::new(VecModel::from(rows)));
    ui.set_cards(Default::default());
    let n = value["savedToday"].as_u64().unwrap_or_default();
    let total = value["bonusThreshold"].as_u64().unwrap_or_default();
    ui.set_note(if value["bonusGranted"] == true {
        "오늘 보너스 지급 완료".into()
    } else if total > 0 {
        format!("오늘 저장 {n} / {total}장  ·  달성 시 보너스 팩").into()
    } else {
        Default::default()
    });
}

// The cover can use signed media, but only after a state request for this
// origin. Never hold the mutation lock or delay the draw on an image fetch.
fn load_cover(app: &Trial, root: Option<PathBuf>, value: &Value, generation: Arc<AtomicUsize>) {
    let ticket = generation.fetch_add(1, Ordering::Relaxed) + 1;
    let ui = app.global::<Packs>();
    ui.set_cover(Default::default());
    if app.get_safe_only() || !value["unopened"].as_array().is_some_and(|v| !v.is_empty()) {
        return;
    }
    // Reuse the visible Home print until the daily images arrive.
    ui.set_cover(app.get_home_pack_art());
    let ids: Vec<String> = value["cover"]["assetIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|id| !id.is_empty())
        .take(7)
        .map(str::to_owned)
        .collect();
    let origin = app.get_album_origin();
    let approved = origin.to_string();
    let (tx, rx) = futures_channel::oneshot::channel();
    let current = generation.clone();
    std::thread::spawn(move || {
        let mut pictures = Vec::new();
        for id in ids {
            if current.load(Ordering::Relaxed) != ticket {
                return;
            }
            let photo = if let Some(root) = &root {
                library::refresh(root, &id)
                    .ok()
                    .flatten()
                    .and_then(|item| item.bytes(false).ok())
                    .and_then(|bytes| works::decode_image(&bytes, 768, false))
                    .or_else(|| {
                        if current.load(Ordering::Relaxed) != ticket {
                            return None;
                        }
                        let (db, _guards) = library::account_connection(root)?;
                        let bytes = home::album_art(&db, &approved, &id)?;
                        works::decode_image(&bytes, 768, false)
                    })
            } else {
                works::decode(None, &id, 640)
            };
            pictures.push(photo);
        }
        let photos = pictures
            .iter()
            .map(|p| p.as_ref().map(cover::Art::Card))
            .collect::<Vec<_>>();
        let _ = tx.send(cover::compose(&photos, 640));
    });
    let weak = app.as_weak();
    slint::spawn_local(async move {
        let Ok(pixels) = rx.await else { return };
        let Some(app) = weak.upgrade() else { return };
        let ui = app.global::<Packs>();
        if generation.load(Ordering::Relaxed) == ticket
            && ui.get_opened()
            && !ui.get_opening()
            && app.get_album_open()
            && !app.get_safe_only()
            && !app.get_private_mode()
            && app.get_album_origin() == origin
        {
            ui.set_cover(slint::Image::from_rgba8(pixels));
        }
    })
    .unwrap();
}

pub fn attach(app: &Trial, root: Option<PathBuf>) {
    bind(app, root, None);
}

fn bind(app: &Trial, root: Option<PathBuf>, fixture: Option<(PathBuf, Service)>) {
    let session = Rc::new(RefCell::new(Session::default()));
    let in_flight = Arc::new(Mutex::new(()));
    let covers = Arc::new(AtomicUsize::new(0));
    let reset_cover = covers.clone();
    let ui = app.global::<Packs>();
    let (s, weak) = (session.clone(), app.as_weak());
    ui.on_reset(move || {
        let ticket = s.borrow().ticket + 1;
        *s.borrow_mut() = Session {
            ticket,
            ..Default::default()
        };
        let app = weak.unwrap();
        let ui = app.global::<Packs>();
        reset_cover.fetch_add(1, Ordering::Relaxed);
        ui.set_cover(Default::default());
        ui.set_preview(Default::default());
        ui.set_opening(false);
        ui.set_opened(false);
        ui.set_busy(false);
        ui.set_confirm(false);
        ui.set_choices(Default::default());
        ui.set_cards(Default::default());
        ui.set_note(Default::default());
        ui.set_wanted(false);
        publish(&ui, &s.borrow());
    });
    let weak = app.as_weak();
    ui.on_act(move |op, arg| {
        let app = weak.unwrap();
        let ui = app.global::<Packs>();
        let origin = app.get_album_origin().to_string();
        if !app.get_album_open()
            || app.get_private_mode()
            || app.get_album_loading()
            || origin.is_empty()
            || ui.get_busy()
            || ui.get_opening()
        {
            return;
        }
        if matches!(op.as_str(), "open" | "keep") && !app.get_allow_asset_edit() {
            ui.set_note("읽기 전용".into());
            return;
        }
        let Some(root) = root.clone() else { return };
        let mut state = session.borrow_mut();
        let mut id = arg.to_string();
        let mut slots = vec![];
        match op.as_str() {
            "list" => {}
            "open" | "read" => {
                use slint::Model;
                if ui.get_cards().row_count() != 0
                    || !ui.get_opened()
                    || !ui
                        .get_choices()
                        .iter()
                        .any(|choice| choice.id == arg && choice.op == op)
                {
                    return;
                }
            }
            "keep" => {
                if !ui.get_can_choose() || (ui.get_selected() == 0 && !ui.get_confirm()) {
                    return;
                }
                let Some(pack) = state.result["packId"].as_str() else {
                    return;
                };
                id = pack.to_string();
                for (i, selected) in state.choices.iter().enumerate() {
                    if *selected {
                        slots.push(slot(&state.result["cards"][i], i).unwrap());
                    }
                }
            }
            _ => {
                reveal(&ui, &mut state, &op, arg.parse().ok());
                return;
            }
        }
        let target = fixture
            .clone()
            .or_else(|| Some((key_file(&root, &origin)?, service(root.clone(), origin))));
        ui.set_opened(true);
        ui.set_confirm(false);
        let Some((file, call)) = target else {
            ui.set_note(STORAGE.into());
            return;
        };
        ui.set_opening(op == "open" && !app.get_reduced_motion());
        ui.set_preview(if op == "open" {
            arg.clone()
        } else {
            Default::default()
        });
        state.ticket += 1;
        let ticket = state.ticket;
        let (tx, rx) = futures_channel::oneshot::channel();
        ui.set_busy(true);
        ui.set_note(
            match op.as_str() {
                "open" => "개봉 중",
                "keep" => "보관 결과 확인 중",
                _ => "카드팩 확인 중",
            }
            .into(),
        );
        let is_fixture = fixture.is_some();
        let cover_root = (!is_fixture).then(|| root.clone());
        let covers = covers.clone();
        let action = op.to_string();
        let lock = in_flight.clone();
        std::thread::spawn(move || {
            let Ok(_guard) = lock.lock() else { return };
            let _ = tx.send(execute(
                (!is_fixture).then_some(root.as_path()),
                &file,
                &call,
                &action,
                &id,
                &slots,
            ));
        });
        let (session, weak) = (session.clone(), weak.clone());
        slint::spawn_local(async move {
            let answer = rx.await.unwrap_or(Err(CONNECTION));
            let Some(app) = weak.upgrade() else { return };
            let mut s = session.borrow_mut();
            if ticket != s.ticket || !app.get_album_open() || app.get_private_mode() {
                return;
            }
            let ui = app.global::<Packs>();
            ui.set_busy(false);
            match answer {
                Ok(Reply::List(value, last)) => {
                    *s = Session {
                        ticket,
                        ..Default::default()
                    };
                    list(&ui, &value, &last);
                    load_cover(&app, cover_root, &value, covers);
                }
                Ok(Reply::Result(draw)) => {
                    ui.set_cards(ModelRc::new(VecModel::from(
                        draw.cards
                            .into_iter()
                            .map(|mut card| {
                                if app.get_safe_only() {
                                    card.art = None;
                                }
                                card.into_row()
                            })
                            .collect::<Vec<_>>(),
                    )));
                    let reveal_all = op != "open"
                        || draw.raw["alreadyOpened"] == true
                        || app.get_reduced_motion();
                    if reveal_all {
                        ui.set_opening(false);
                        ui.set_preview(Default::default());
                    }
                    s.shown = [reveal_all; 5];
                    s.choices = std::array::from_fn(|i| draw.raw["cards"][i]["kept"] == true);
                    s.result = draw.raw;
                    publish(&ui, &s);
                    ui.set_note(if !draw.notice.is_empty() {
                        draw.notice.into()
                    } else if s.result["expired"] == true && s.result["keptAt"].is_null() {
                        "정리 기간 만료".into()
                    } else if s.result["canChoose"] != true {
                        format!("정리 완료  ·  앨범에 {}장 보관", ui.get_selected()).into()
                    } else {
                        Default::default()
                    });
                }
                Err(reason) => {
                    ui.set_opening(false);
                    ui.set_note(reason.into());
                }
            }
        })
        .unwrap();
    });
}

pub(crate) fn check_session(app: &Trial, root: &Path) {
    let file = root.join("check-pack.json");
    let path = file.clone();
    let result = Arc::new(Mutex::new(Value::Null));
    let source: Service = Arc::new(move |request| {
        let mut saved = result.lock().unwrap();
        let id = "d-20261031";
        match request {
            PackRequest::State => {
                let mut list =
                    json!({"unopened":[],"pendingKeep":[],"savedToday":6,"bonusThreshold":10});
                if saved.is_null() {
                    list["unopened"] = json!([{"id":id}]);
                    list["cover"] = json!({"assetIds":["art0","art1","art2","art3","art4"]});
                } else if saved["keptAt"].is_null() {
                    list["pendingKeep"] = json!([{"packId":id,"expiresAt":"2026-11-01T15:00:00Z"}]);
                }
                Some(list)
            }
            PackRequest::Open(pack, key) => {
                assert_eq!(pack, id);
                assert_eq!(
                    serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()
                        ["open:d-20261031"],
                    key
                );
                let cards:Vec<_>=["n","r","ur","sr","ssr"].iter().enumerate().map(|(i,tier)|
                    json!({"tier":tier,"characterId":format!("person{i}"),"characterName":format!("인물 {}",i+1),
                        "seriesName":"달빛 도서관","artAssetId":format!("art{i}"),"slot":i,"count":1,"level":1})).collect();
                *saved = json!({"packId":id,"alreadyOpened":false,"cards":cards});
                Some(saved.clone())
            }
            PackRequest::Read(pack) => {
                assert_eq!(pack, id);
                Some(saved.clone())
            }
            PackRequest::Keep(pack, key, slots) => {
                assert_eq!(pack, id);
                assert_eq!(
                    serde_json::from_slice::<Value>(&fs::read(&path).unwrap()).unwrap()
                        ["keep:d-20261031"],
                    key
                );
                assert_eq!(slots, &[2]);
                assert!(saved["keptAt"].is_null());
                saved["keptAt"] = json!("2026-10-31T10:30:00Z");
                saved["cards"][2]["kept"] = json!(true);
                None
            }
        }
    });
    bind(app, Some(root.to_owned()), Some((file, source)));
}
