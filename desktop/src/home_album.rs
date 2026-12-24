//! The origin probe is local only. Opening the album or the Home card pack is
//! the request to read that exact origin; closing it forgets the whole session.
use super::Trial;
pub(crate) mod cover;
#[cfg(feature = "home-account")]
mod face;
#[cfg(feature = "home-account")]
pub(crate) mod packs;
#[cfg(not(feature = "home-account"))]
use slint::ComponentHandle;
use std::path::PathBuf;

fn clear(app: &Trial) {
    app.set_album_origin(Default::default());
    app.set_album_rows(Default::default());
    app.set_album_page(0);
    app.set_album_more(false);
    app.set_album_loading(false);
    app.set_album_error(Default::default());
    app.set_album_connected(false);
}

#[cfg(not(feature = "home-account"))]
pub fn attach(app: &Trial, _root: Option<PathBuf>) {
    let weak = app.as_weak();
    app.on_album_request(move |_| {
        if let Some(app) = weak.upgrade() {
            clear(&app);
        }
    });
}

#[cfg(feature = "home-account")]
pub use account::attach;

#[cfg(feature = "home-account")]
mod account {
    use super::{clear, face, PathBuf, Trial};
    use std::collections::{BTreeMap, HashSet};
    use crate::{library, works, AlbumCard, CardIndex, CardSeries};
    use app_lib::library::home;
    use serde_json::Value;
    use rayon::prelude::*;
    use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
    use std::{
        cell::RefCell,
        rc::Rc,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
    };

    /// Where card pictures come from. No root means the check fixture.
    #[derive(Clone, Default)]
    pub(super) struct Source {
        pub root: Option<PathBuf>,
        pub origin: String,
        pub masked: bool,
    }

    impl Source {
        /// The library's own copy first, then the signed copy of this server.
        fn picture(&self, id: &str, sharp: bool) -> (Option<face::Pixels>, String) {
            let limit = if sharp { 1400 } else { 768 };
            let Some(root) = &self.root else {
                return (works::decode(None, id, 384), String::new());
            };
            let item = library::refresh(root, id).ok().flatten();
            let local = item.as_ref().and_then(|item| {
                let read = |original| {
                    let bytes = item.bytes(original).ok()?;
                    works::decode_image(&bytes, limit, false)
                };
                sharp.then(|| read(true)).flatten().or_else(|| read(false))
            });
            let art = local.or_else(|| {
                let (db, _guards) = library::account_connection(root)?;
                works::decode_image(&home::album_art(&db, &self.origin, id)?, limit, false)
            });
            (art, item.map(|item| item.day.clone()).unwrap_or_default())
        }

        /// SSR and above lift the subject out. This PC's copy needs no network.
        fn cutout(&self, value: &Value, art: Option<&face::Pixels>) -> Option<face::Pixels> {
            if face::rank(value["tier"].as_str()?) < 3 {
                return None;
            }
            let listed = value["cutout"]["assetId"].as_str();
            let Some(root) = &self.root else {
                return listed.and(art).map(face::sample_cutout);
            };
            let bytes = home::local_cutout(listed.or(value["artAssetId"].as_str())?).or_else(|| {
                let (db, _guards) = library::account_connection(root)?;
                home::album_cutout(&db, &self.origin, listed?)
            })?;
            works::decode_image(&bytes, 1100, false)
        }

        fn face(&self, value: &Value, sharp: bool) -> Option<(face::Face, bool, String)> {
            let id = value["artAssetId"].as_str()?;
            let tier = value["tier"].as_str()?;
            let seed = format!("{}:{tier}", value["characterId"].as_str()?);
            if self.masked {
                return Some((face::compose(tier, None, None, &seed), false, String::new()));
            }
            let (art, day) = self.picture(id, sharp);
            let cutout = self.cutout(value, art.as_ref());
            let shown = art.is_some() || cutout.is_some();
            let face = face::compose(tier, art.as_ref(), cutout.as_ref(), &seed);
            Some((face, shown, day))
        }
    }

    pub(super) struct Card {
        character: String,
        asset: String,
        day: String,
        first: String,
        tiers: Vec<String>,
        name: String,
        series: String,
        tier: String,
        level: i32,
        count: i32,
        serial: String,
        fresh: bool,
        blank: &'static str,
        face: face::Face,
        sharp: bool,
    }

    impl Card {
        /// `sharp` also keeps the full-size layers of the opened card.
        pub(super) fn read(source: &Source, value: &Value, sharp: bool) -> Option<Self> {
            let tier = value["tier"].as_str()?;
            if !matches!(tier, "n" | "r" | "sr" | "ssr" | "ur" | "lr") {
                return None;
            }
            let (face, shown, day) = source.face(value, sharp)?;
            Some(Self {
                character: value["characterId"].as_str()?.to_owned(),
                asset: value["artAssetId"].as_str()?.to_owned(),
                first: value["firstDrawnAt"]
                    .as_str()
                    .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                    .map(|d| {
                        d.with_timezone(&chrono::Local)
                            .format("%Y.%m.%d")
                            .to_string()
                    })
                    .unwrap_or_default(),
                day,
                tiers: vec![],
                name: value["characterName"].as_str()?.to_owned(),
                series: value["seriesName"].as_str()?.to_owned(),
                tier: tier.to_ascii_uppercase(),
                level: value["level"].as_u64()?.try_into().ok()?,
                count: value["count"].as_u64()?.try_into().ok()?,
                serial: value["serial"].as_str().unwrap_or_default().to_owned(),
                fresh: value["isNew"] == true,
                blank: match (shown, source.masked) {
                    (true, _) => "",
                    (_, true) => "이미지 숨김",
                    _ => "이미지 없음",
                },
                face,
                sharp,
            })
        }

        pub(super) fn into_row(self) -> AlbumCard {
            let image = Image::from_rgba8_premultiplied;
            let (mut plate, mut subject, mut front) = Default::default();
            if self.sharp {
                plate = image(self.face.plate);
                if let Some((figure, print)) = self.face.layers {
                    (subject, front) = (image(figure), image(print));
                }
            }
            AlbumCard {
                plate,
                subject,
                front,
                fresh: self.fresh,
                blank: self.blank.into(),
                character: self.character.into(),
                asset: self.asset.into(),
                day: self.day.into(),
                first: self.first.into(),
                tiers: ModelRc::new(VecModel::from(
                    self.tiers.into_iter().map(Into::into).collect::<Vec<_>>(),
                )),
                name: self.name.into(),
                series: self.series.into(),
                tier: self.tier.into(),
                level: self.level,
                count: self.count,
                serial: self.serial.into(),
                art: image(self.face.flat),
            }
        }
    }

    use home::AlbumRequest;
    const CONNECTION: &str = "앨범 불러오기 실패 · 서버 연결과 로그인 상태 확인 필요";
    const MOVED: &str = "앨범이 변경되었습니다. 새로고침 후 다시 확인하십시오.";
    type Service = Arc<dyn Fn(AlbumRequest<'_>) -> Option<Value> + Send + Sync>;

    #[derive(Clone, Default)]
    struct Catalog {
        rows: Vec<Value>,
        revision: Option<u64>,
        cursor: Option<String>,
        trash: bool,
        series: String,
        tier: String,
        choice: Option<(String, String)>,
        undo: Option<(String, String)>,
    }
    fn text<'a>(r: &'a Value, key: &str) -> &'a str {
        r[key].as_str().unwrap_or_default()
    }
    fn series(r: &Value) -> &str {
        let s = text(r, "seriesName");
        if s.is_empty() {
            "시리즈 없음"
        } else {
            s
        }
    }
    fn rank(r: &Value) -> usize {
        ["lr", "ur", "ssr", "sr", "r", "n"]
            .iter()
            .position(|s| *s == text(r, "tier"))
            .unwrap_or(6)
    }

    impl Catalog {
        fn append(&mut self, value: &Value) -> Result<(), &'static str> {
            let revision = value["revision"].as_u64().ok_or(CONNECTION)?;
            if self.revision.is_some_and(|n| n != revision) {
                return Err(MOVED);
            }
            let mut seen: HashSet<_> = self
                .rows
                .iter()
                .map(|r| {
                    (
                        text(r, "characterId").to_owned(),
                        text(r, "tier").to_owned(),
                    )
                })
                .collect();
            self.revision = Some(revision);
            for r in value["cards"].as_array().ok_or(CONNECTION)? {
                if seen.insert((
                    text(r, "characterId").to_owned(),
                    text(r, "tier").to_owned(),
                )) {
                    self.rows.push(r.clone());
                }
            }
            let cursor = value["nextCursor"]
                .as_str()
                .filter(|c| !c.is_empty())
                .map(str::to_owned);
            if cursor.is_some() && cursor == self.cursor {
                return Err(CONNECTION);
            }
            self.cursor = cursor;
            Ok(())
        }
        fn load(&mut self, call: &Service, more: bool) -> Result<(), &'static str> {
            if !more {
                self.revision = None;
                self.cursor = None;
                self.rows.clear();
            }
            let next = call(AlbumRequest::Page {
                cursor: self.cursor.as_deref(),
                trashed: self.trash,
            })
            .ok_or(CONNECTION)?;
            self.append(&next)
        }
        fn page(
            &self,
            source: &Source,
            page: usize,
        ) -> Result<Page, &'static str> {
            let mut groups: BTreeMap<(&str, &str), Vec<&Value>> = BTreeMap::new();
            let mut counts: BTreeMap<&str, i32> = BTreeMap::new();
            for row in &self.rows {
                groups
                    .entry((series(row), text(row, "characterId")))
                    .or_default()
                    .push(row);
            }
            let mut visible = vec![];
            for ((name, id), mut group) in groups {
                group.sort_by_key(|r| rank(r));
                let Some(best) = group
                    .iter()
                    .find(|r| self.tier.is_empty() || text(r, "tier") == self.tier)
                else {
                    continue;
                };
                *counts.entry(name).or_default() += 1;
                if !self.series.is_empty() && self.series != name {
                    continue;
                }
                let selected = self
                    .choice
                    .as_ref()
                    .filter(|(c, _)| c == id)
                    .and_then(|(_, tier)| group.iter().find(|r| text(r, "tier") == tier))
                    .unwrap_or(best);
                visible.push((
                    *selected,
                    group
                        .iter()
                        .map(|r| text(r, "tier").to_ascii_uppercase())
                        .collect::<Vec<_>>(),
                ));
            }
            let page = page.min(visible.len().saturating_sub(1) / 12);
            let start = (page * 12).min(visible.len());
            let rows = visible[start..visible.len().min(start + 12)]
                .par_iter()
                .map(|(r, tiers)| {
                    let mut card = Card::read(source, r, false).ok_or(CONNECTION)?;
                    card.tiers = tiers.clone();
                    Ok(card)
                })
                .collect::<Result<Vec<_>, &'static str>>()?;
            Ok(Page {
                rows,
                page,
                more: visible.len() > page * 12 + 12,
                series: counts.into_iter().map(|(s, n)| (s.to_owned(), n)).collect(),
            })
        }
    }
    struct Page {
        rows: Vec<Card>,
        page: usize,
        more: bool,
        series: Vec<(String, i32)>,
    }
    #[derive(Default)]
    struct Session {
        root: Option<PathBuf>,
        fixture: Option<Service>,
        current: Arc<AtomicUsize>,
        art: Arc<AtomicUsize>,
        state: RefCell<Catalog>,
    }
    impl Session {
        fn reset(&self, app: &Trial) {
            self.current.fetch_add(1, Ordering::Relaxed);
            self.art.fetch_add(1, Ordering::Relaxed);
            *self.state.borrow_mut() = Catalog::default();
            clear(app);
            let ui = app.global::<CardIndex>();
            ui.set_index(-1);
            ui.set_trashed(false);
            ui.set_extra(false);
            ui.set_tier(Default::default());
            ui.set_series(Default::default());
            ui.set_names(Default::default());
            ui.set_status(Default::default());
            ui.set_original(Default::default());
            ui.set_art_loading(false);
            ui.set_can_undo(false);
            ui.set_face(0);
            app.global::<crate::Packs>().invoke_reset();
        }
        fn origin(self: &Rc<Self>, app: &Trial) {
            let Some(root) = self.root.clone() else {
                return;
            };
            let ticket = self.current.load(Ordering::Relaxed);
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let value = library::account_connection(&root)
                    .and_then(|(db, _guards)| home::album_origin(&db));
                let _ = tx.send(value);
            });
            let (weak, s) = (app.as_weak(), self.clone());
            slint::spawn_local(async move {
                let value = rx.await.ok().flatten().unwrap_or_default();
                if let Some(app) = weak.upgrade().filter(|app| s.active(app, ticket)) {
                    if value.is_empty() {
                        return;
                    }
                    // Opening the album or the Home pack is the request to read it.
                    app.set_album_origin(value.into());
                    let packs = app.global::<crate::Packs>();
                    if packs.get_wanted() {
                        packs.invoke_act("list".into(), "".into());
                    } else {
                        s.run(&app, "page", "", 0);
                    }
                }
            })
            .unwrap();
        }
        fn active(&self, app: &Trial, ticket: usize) -> bool {
            self.current.load(Ordering::Relaxed) == ticket
                && app.get_album_open()
                && !app.get_private_mode()
        }
        fn run(self: &Rc<Self>, app: &Trial, op: &str, arg: &str, page: i32) {
            if app.get_private_mode() || !app.get_album_open() || app.get_album_loading() {
                return;
            }
            let ui = app.global::<CardIndex>();
            let origin = app.get_album_origin().to_string();
            if origin.is_empty() {
                return;
            }
            let mut data = self.state.borrow().clone();
            let mut change = None;
            let mut fetch = false;
            let mut more = false;
            let mut index = -1;
            match op {
                "page" => {
                    fetch = data.revision.is_none() || !app.get_album_error().is_empty();
                }
                "refresh" => fetch = true,
                "undo" if ui.get_can_undo() && app.get_allow_asset_edit() => {
                    change = data.undo.take();
                    fetch = true;
                }
                "switch" => {
                    data = Catalog {
                        trash: !data.trash,
                        ..Default::default()
                    };
                    fetch = true;
                }
                "more" if data.cursor.is_some() => {
                    fetch = true;
                    more = true;
                }
                "tier" => {
                    data.tier = arg.to_ascii_lowercase();
                    data.series.clear();
                }
                "series" => data.series = arg.to_owned(),
                "variant" | "move" | "art" | "asset" | "folder" | "sharp" => {
                    let Some(row) = app.get_album_rows().row_data(ui.get_index() as usize) else {
                        return;
                    };
                    match op {
                        "asset" if !row.day.is_empty() && !app.get_safe_only() => {
                            app.invoke_open_saved(row.day.clone(), row.day, row.asset);
                            return;
                        }
                        "folder" => {
                            let target = app.get_folders().iter().find(|f| f.id == row.character);
                            if let Some(folder) = target {
                                app.invoke_visit(2, folder.id, folder.name);
                            } else {
                                ui.set_status("이 PC에 캐릭터 폴더 없음".into());
                            }
                            return;
                        }
                        "art" => {
                            self.load_art(app, &row);
                            return;
                        }
                        "sharp" => {
                            self.sharpen(app, &row);
                            return;
                        }
                        "variant" => {
                            index = ui.get_index();
                            data.choice =
                                Some((row.character.to_string(), arg.to_ascii_lowercase()));
                        }
                        "move" if app.get_allow_asset_edit() => {
                            change =
                                Some((row.character.to_string(), row.tier.to_ascii_lowercase()));
                            fetch = true;
                        }
                        _ => return,
                    }
                }
                _ => return,
            }
            let undoing = op == "undo";
            data.undo = if undoing { None } else { change.clone() };
            if op != "variant" {
                data.choice = None;
            }
            let ticket = self.current.fetch_add(1, Ordering::Relaxed) + 1;
            self.art.fetch_add(1, Ordering::Relaxed);
            ui.set_can_undo(false);
            ui.set_face(0);
            ui.set_original(Default::default());
            ui.set_art_loading(false);
            ui.set_status(Default::default());
            app.set_album_loading(true);
            app.set_album_error(Default::default());
            let root = self.root.clone();
            let source = self.source(app);
            let Some(call) = self.fixture.clone().or_else(|| {
                let root = root.clone()?;
                Some(Arc::new(move |req: AlbumRequest<'_>| {
                    let (db, _guards) = library::account_connection(&root)?;
                    home::album(&db, &origin, req)
                }) as Service)
            }) else {
                app.set_album_loading(false);
                return;
            };
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let result = (|| {
                    let mut notice = "";
                    if let Some((id, tier)) = change {
                        if call(AlbumRequest::Move {
                            character: &id,
                            tier: &tier,
                            trashed: if undoing { data.trash } else { !data.trash },
                        })
                        .is_none()
                        {
                            return Err("이동 결과 미확인 · 새로고침 후 확인 필요");
                        }
                        notice = if undoing {
                            "되돌리기 완료"
                        } else if data.trash {
                            "앨범 복원 완료"
                        } else {
                            "휴지통 이동 완료"
                        };
                    }
                    if fetch {
                        if let Err(err) = data.load(&call, more) {
                            if err == MOVED {
                                data.load(&call, false)?;
                                notice = "앨범 변경 · 첫 페이지부터 다시 표시";
                            } else if !notice.is_empty() {
                                return Err("카드 이동 완료 · 목록 새로고침 필요");
                            } else {
                                return Err(err);
                            }
                        }
                    }
                    let view = data.page(&source, page.max(0) as usize)?;
                    Ok((view, data, notice))
                })();
                let _ = tx.send(result);
            });
            let (weak, s) = (app.as_weak(), self.clone());
            slint::spawn_local(async move {
                let answer = rx.await.unwrap_or(Err(CONNECTION));
                let Some(app) = weak.upgrade().filter(|app| s.active(app, ticket)) else {
                    return;
                };
                let ui = app.global::<CardIndex>();
                app.set_album_loading(false);
                match answer {
                    Err(err) => {
                        app.set_album_error(err.into());
                        ui.set_index(-1);
                    }
                    Ok((view, data, notice)) => {
                        ui.set_status(notice.into());
                        if data.undo.is_some() {
                            ui.set_can_undo(true);
                            let weak = app.as_weak();
                            let session = s.clone();
                            slint::Timer::single_shot(std::time::Duration::from_secs(8), move || {
                                if let Some(app) = weak.upgrade() {
                                    if session.active(&app, ticket) {
                                        app.global::<CardIndex>().set_can_undo(false);
                                        session.state.borrow_mut().undo = None;
                                    }
                                }
                            });
                        }
                        ui.set_trashed(data.trash);
                        ui.set_extra(data.cursor.is_some());
                        ui.set_tier(data.tier.to_ascii_uppercase().into());
                        ui.set_series(data.series.as_str().into());
                        ui.set_names(ModelRc::new(VecModel::from(
                            view.series
                                .into_iter()
                                .map(|(name, count)| CardSeries {
                                    name: name.into(),
                                    count,
                                })
                                .collect::<Vec<_>>(),
                        )));
                        *s.state.borrow_mut() = data;
                        app.set_album_rows(ModelRc::new(VecModel::from(
                            view.rows
                                .into_iter()
                                .map(Card::into_row)
                                .collect::<Vec<_>>(),
                        )));
                        app.set_album_page(view.page as i32);
                        app.set_album_more(view.more);
                        app.set_album_connected(true);
                        ui.set_index(index);
                        // Another tier of the open card keeps the same index.
                        let row = app.get_album_rows().row_data(index as usize);
                        if let Some(row) = row.filter(|_| index >= 0) {
                            s.sharpen(&app, &row);
                        }
                    }
                }
            })
            .unwrap();
        }

        fn source(&self, app: &Trial) -> Source {
            Source {
                root: self.root.clone(),
                origin: app.get_album_origin().to_string(),
                masked: app.get_safe_only(),
            }
        }

        /// Replace the small picture of the open card with its full-size layers.
        fn sharpen(self: &Rc<Self>, app: &Trial, row: &AlbumCard) {
            if app.get_safe_only() || row.plate.size().width > 0 {
                return;
            }
            let tier = row.tier.to_ascii_lowercase();
            let state = self.state.borrow();
            let Some(value) = state
                .rows
                .iter()
                .find(|r| row.character == text(r, "characterId") && text(r, "tier") == tier)
                .cloned()
            else {
                return;
            };
            drop(state);
            let source = self.source(app);
            let ticket = self.current.load(Ordering::Relaxed);
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = tx.send(Card::read(&source, &value, true));
            });
            let (weak, s) = (app.as_weak(), self.clone());
            let (character, tier) = (row.character.clone(), row.tier.clone());
            slint::spawn_local(async move {
                let Some(card) = rx.await.ok().flatten().filter(|c| c.blank.is_empty()) else {
                    return;
                };
                let Some(app) = weak.upgrade().filter(|app| s.active(app, ticket)) else {
                    return;
                };
                if app.get_safe_only() {
                    return;
                }
                let rows = app.get_album_rows();
                let mut current = rows.iter().enumerate();
                if let Some((i, old)) =
                    current.find(|(_, r)| r.character == character && r.tier == tier)
                {
                    let mut row = card.into_row();
                    (row.tiers, row.day) = (old.tiers, old.day);
                    rows.set_row_data(i, row);
                }
            })
            .unwrap();
        }

        fn load_art(self: &Rc<Self>, app: &Trial, row: &AlbumCard) {
            let ui = app.global::<CardIndex>();
            if app.get_safe_only() {
                ui.set_status("안전 모드에서는 원화 비공개".into());
                return;
            }
            let id = row.asset.to_string();
            let approved = app.get_album_origin().to_string();
            let root = self.root.clone();
            let ticket = self.art.fetch_add(1, Ordering::Relaxed) + 1;
            let generation = self.current.load(Ordering::Relaxed);
            ui.set_original(Default::default());
            ui.set_art_loading(true);
            ui.set_status("원화 불러오는 중".into());
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let art = if let Some(root) = root {
                    let bytes = library::refresh(&root, &id)
                        .ok()
                        .flatten()
                        .and_then(|item| item.bytes(true).ok())
                        .or_else(|| {
                            let (db, _guards) = library::account_connection(&root)?;
                            home::album_art(&db, &approved, &id)
                        });
                    bytes.and_then(|b| works::decode_image(&b, 4096, false))
                } else {
                    works::decode(None, &id, 1024)
                };
                let _ = tx.send(art);
            });
            let (weak, s) = (app.as_weak(), self.clone());
            let id = row.asset.clone();
            slint::spawn_local(async move {
                let art = rx.await.ok().flatten();
                let Some(app) = weak.upgrade().filter(|app| s.active(app, generation)) else {
                    return;
                };
                if s.art.load(Ordering::Relaxed) != ticket {
                    return;
                }
                let ui = app.global::<CardIndex>();
                ui.set_art_loading(false);
                ui.set_status(Default::default());
                let rows = app.get_album_rows();
                let Some(current) = rows.row_data(ui.get_index() as usize) else {
                    return;
                };
                if current.asset != id || app.get_safe_only() {
                    return;
                }
                if let Some(art) = art {
                    ui.set_original(Image::from_rgba8(art));
                    ui.set_face(2);
                } else {
                    ui.set_status("원화 불러오기 실패".into());
                }
            })
            .unwrap();
        }
    }

    pub fn attach(app: &Trial, root: Option<PathBuf>) {
        super::packs::attach(app, root.clone());
        bind(
            app,
            Session {
                root,
                ..Session::default()
            },
        );
    }

    fn bind(app: &Trial, state: Session) {
        let state = Rc::new(state);
        let (weak, s) = (app.as_weak(), state.clone());
        app.on_album_request(move |page| {
            let Some(app) = weak.upgrade() else { return };
            if page < 0 || app.get_private_mode() || !app.get_album_open() {
                s.reset(&app);
                if page == -2 && !app.get_private_mode() && app.get_album_open() {
                    s.origin(&app);
                }
            } else {
                s.run(&app, "page", "", page);
            }
        });
        let weak = app.as_weak();
        app.global::<CardIndex>().on_act(move |op, arg| {
            let Some(app) = weak.upgrade() else { return };
            let page = if matches!(op.as_str(), "tier" | "series" | "refresh" | "switch") {
                0
            } else {
                app.get_album_page()
            };
            state.run(&app, &op, &arg, page);
        });
    }

    pub(crate) fn check_session(app: &Trial) {
        let set = std::sync::Mutex::new(false);
        let source: Service = Arc::new(move |req| {
            let mut deleted = set.lock().unwrap();
            let card = |id: &str, tier: &str, series: &str| {
                serde_json::json!({
                    "characterId":id,"characterName":if id=="m"{"미루"}else{"하루"},"tier":tier,
                    "seriesName":series,"firstDrawnAt":"2026-10-21T04:13:00Z",
                    "artAssetId":format!("art{id}{tier}"),"level":2,"count":3,"serial":"17",
                    "cutout":{"assetId":format!("art{id}{tier}")}
                })
            };
            match req {
                AlbumRequest::Page { cursor, trashed } => {
                    let mut cards = vec![];
                    if !trashed {
                        cards.push(card("h", "sr", "밤의 기록"));
                        cards.push(card("m", "n", "오후의 도서관"));
                    }
                    if trashed == *deleted {
                        cards.push(card("m", "ur", "오후의 도서관"));
                    }
                    assert!(cursor.is_none());
                    Some(serde_json::json!({"cards":cards,"revision":1,"nextCursor":null}))
                }
                AlbumRequest::Move {
                    character,
                    tier,
                    trashed,
                } => {
                    assert_eq!((character, tier), ("m", "ur"));
                    *deleted = trashed;
                    Some(serde_json::json!({}))
                }
            }
        });
        bind(
            app,
            Session {
                fixture: Some(source),
                ..Session::default()
            },
        );
    }
}
#[cfg(feature = "home-account")]
pub(crate) use account::check_session;
