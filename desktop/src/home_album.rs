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
    use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
    use crate::{library, works, AlbumCard, AlbumLine, CardIndex, CardSeries};
    use app_lib::library::home;
    use serde_json::Value;
    use rayon::prelude::*;
    use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
    use std::{
        cell::{Cell, RefCell},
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

    /// The text of a card. Its pictures are made off the UI thread.
    fn describe(value: &Value) -> Option<AlbumCard> {
        let tier = value["tier"].as_str()?;
        if !matches!(tier, "n" | "r" | "sr" | "ssr" | "ur" | "lr") {
            return None;
        }
        Some(AlbumCard {
            character: value["characterId"].as_str()?.into(),
            asset: value["artAssetId"].as_str()?.into(),
            first: value["firstDrawnAt"]
                .as_str()
                .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                .map(|d| d.with_timezone(&chrono::Local).format("%Y.%m.%d").to_string())
                .unwrap_or_default()
                .into(),
            name: value["characterName"].as_str()?.into(),
            series: value["seriesName"].as_str()?.into(),
            tier: tier.to_ascii_uppercase().into(),
            level: value["level"].as_u64()?.try_into().ok()?,
            count: value["count"].as_u64()?.try_into().ok()?,
            serial: value["serial"].as_str().unwrap_or_default().into(),
            fresh: value["isNew"] == true,
            ..Default::default()
        })
    }

    pub(super) struct Card {
        value: Value,
        day: String,
        blank: &'static str,
        face: face::Face,
        sharp: bool,
    }

    impl Card {
        /// `sharp` also keeps the full-size layers of the opened card.
        pub(super) fn read(source: &Source, value: &Value, sharp: bool) -> Option<Self> {
            describe(value)?;
            let (face, shown, day) = source.face(value, sharp)?;
            Some(Self {
                value: value.clone(),
                day,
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
            let mut row = describe(&self.value).unwrap_or_default();
            if self.sharp {
                row.plate = image(self.face.plate);
                if let Some((figure, print)) = self.face.layers {
                    (row.subject, row.front) = (image(figure), image(print));
                }
            }
            row.art = image(self.face.flat);
            row.blank = self.blank.into();
            row.day = self.day.into();
            row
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

    /// Identifies one picture across filters and refreshes.
    fn key(row: &AlbumCard) -> String {
        format!("{}:{}:{}", row.character, row.tier, row.asset)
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
        /// Read every page of one album revision.
        fn load(&mut self, call: &Service) -> Result<(), &'static str> {
            let mut result = Err(MOVED);
            for _ in 0..2 {
                self.revision = None;
                self.cursor = None;
                self.rows.clear();
                result = self.read(call);
                if result != Err(MOVED) {
                    break;
                }
            }
            result
        }
        fn read(&mut self, call: &Service) -> Result<(), &'static str> {
            loop {
                let next = call(AlbumRequest::Page {
                    cursor: self.cursor.as_deref(),
                    trashed: self.trash,
                })
                .ok_or(CONNECTION)?;
                self.append(&next)?;
                if self.cursor.is_none() {
                    return Ok(());
                }
            }
        }
        /// Every character once, at the best matching tier, grouped by series.
        fn view(&mut self) -> Result<View, &'static str> {
            if self.rows.iter().any(|r| describe(r).is_none()) {
                return Err(CONNECTION);
            }
            let fits = |r: &Value, tier: &str| tier.is_empty() || text(r, "tier") == tier;
            // A tier or refresh can empty the chosen series.
            if !self.rows.iter().any(|r| series(r) == self.series && fits(r, &self.tier)) {
                self.series.clear();
            }
            let mut groups: BTreeMap<(&str, &str), Vec<&Value>> = BTreeMap::new();
            for row in &self.rows {
                groups
                    .entry((series(row), text(row, "characterId")))
                    .or_default()
                    .push(row);
            }
            let mut view = View::default();
            for ((name, id), mut group) in groups {
                group.sort_by_key(|r| rank(r));
                let Some(best) = group.iter().find(|r| fits(r, &self.tier)) else {
                    continue;
                };
                match view.series.last_mut() {
                    Some((last, count)) if last == name => *count += 1,
                    _ => view.series.push((name.to_owned(), 1)),
                }
                if !self.series.is_empty() && self.series != name {
                    continue;
                }
                let selected = self
                    .choice
                    .as_ref()
                    .filter(|(c, _)| c == id)
                    .and_then(|(_, tier)| group.iter().find(|r| text(r, "tier") == tier))
                    .unwrap_or(best);
                match view.groups.last_mut() {
                    Some((last, count)) if last == name => *count += 1,
                    _ => view.groups.push((name.to_owned(), 1)),
                }
                let tiers = group.iter().map(|r| text(r, "tier").to_ascii_uppercase());
                view.rows.push(((*selected).clone(), tiers.collect()));
            }
            let people: HashSet<_> = self.rows.iter().map(|r| text(r, "characterId")).collect();
            let cards: u64 = self.rows.iter().filter_map(|r| r["count"].as_u64()).sum();
            view.summary = format!("캐릭터 {}명  ·  카드 {cards}장", people.len());
            Ok(view)
        }
    }
    #[derive(Default)]
    struct View {
        rows: Vec<(Value, Vec<String>)>,
        groups: Vec<(String, i32)>,
        series: Vec<(String, i32)>,
        summary: String,
    }
    #[derive(Default)]
    struct Session {
        root: Option<PathBuf>,
        fixture: Option<Service>,
        current: Arc<AtomicUsize>,
        art: Arc<AtomicUsize>,
        state: RefCell<Catalog>,
        // The listed cards and their series runs.
        shown: RefCell<Vec<Value>>,
        groups: RefCell<Vec<(String, i32)>>,
        // Faces are painted when their tile first comes near the screen.
        faces: RefCell<HashMap<String, AlbumCard>>,
        wanted: RefCell<BTreeSet<usize>>,
        pending: RefCell<HashSet<String>>,
        opened: Cell<usize>,
    }
    /// About 0.6 MB each. Far tiles are painted again when they return.
    const FACES: usize = 240;
    impl Session {
        fn reset(&self, app: &Trial) {
            self.current.fetch_add(1, Ordering::Relaxed);
            self.art.fetch_add(1, Ordering::Relaxed);
            *self.state.borrow_mut() = Catalog::default();
            self.opened.set(self.opened.get() + 1);
            self.shown.take();
            self.groups.take();
            self.faces.take();
            self.wanted.take();
            self.pending.take();
            clear(app);
            let ui = app.global::<CardIndex>();
            ui.set_index(-1);
            ui.set_trashed(false);
            ui.set_summary(Default::default());
            self.layout(app);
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
        /// Series headings with the number of tile rows above each.
        fn layout(&self, app: &Trial) {
            let ui = app.global::<CardIndex>();
            let columns = ui.get_columns().max(1);
            let (mut first, mut above) = (0, 0);
            let mut lines = vec![];
            for (title, count) in self.groups.borrow().iter() {
                lines.push(AlbumLine {
                    title: title.as_str().into(),
                    count: *count,
                    first,
                    above,
                });
                first += count;
                above += (count + columns - 1) / columns;
            }
            ui.set_lines(ModelRc::new(VecModel::from(lines)));
            ui.set_tile_rows(above);
        }

        /// Collect the tiles that appear in one frame, then paint them together.
        fn want(self: &Rc<Self>, app: &Trial, index: usize) {
            let mut wanted = self.wanted.borrow_mut();
            wanted.insert(index);
            if wanted.len() == 1 {
                let (weak, s) = (app.as_weak(), self.clone());
                slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                    let wanted = s.wanted.take();
                    if let Some(app) = weak.upgrade().filter(|app| app.get_album_open()) {
                        s.paint(&app, wanted);
                    }
                });
            }
        }

        fn paint(self: &Rc<Self>, app: &Trial, wanted: BTreeSet<usize>) {
            let Some(center) = wanted.iter().nth(wanted.len() / 2).copied() else {
                return;
            };
            let opened = self.opened.get();
            let mut jobs = vec![];
            for value in wanted.iter().filter_map(|i| self.shown.borrow().get(*i).cloned()) {
                let Some(id) = describe(&value).as_ref().map(key) else {
                    continue;
                };
                if !self.pending.borrow_mut().insert(id.clone()) {
                    continue;
                }
                let (tx, rx) = futures_channel::oneshot::channel();
                jobs.push((value, tx));
                let (weak, s) = (app.as_weak(), self.clone());
                slint::spawn_local(async move {
                    let card: Option<Card> = rx.await.ok().flatten();
                    let Some(app) = weak.upgrade().filter(|_| s.opened.get() == opened) else {
                        return;
                    };
                    s.pending.borrow_mut().remove(&id);
                    if let Some(card) = card {
                        s.place(&app, id, card.into_row(), center);
                    }
                })
                .unwrap();
            }
            let source = self.source(app);
            std::thread::spawn(move || {
                jobs.into_par_iter().for_each(|(value, tx)| {
                    let _ = tx.send(Card::read(&source, &value, false));
                });
            });
        }

        fn place(&self, app: &Trial, id: String, card: AlbumCard, center: usize) {
            let rows = app.get_album_rows();
            let mut faces = self.faces.borrow_mut();
            if let Some((i, mut row)) = rows.iter().enumerate().find(|(_, r)| key(r) == id) {
                (row.art, row.blank, row.day) =
                    (card.art.clone(), card.blank.clone(), card.day.clone());
                rows.set_row_data(i, row);
            }
            faces.insert(id, card);
            if faces.len() <= FACES {
                return;
            }
            let near: HashSet<_> = rows
                .iter()
                .enumerate()
                .filter(|(i, _)| i.abs_diff(center) < FACES / 3)
                .map(|(_, r)| key(&r))
                .collect();
            faces.retain(|id, _| near.contains(id));
            for (i, mut row) in rows.iter().enumerate() {
                if row.art.size().width > 0 && !near.contains(&key(&row)) {
                    row.art = Default::default();
                    rows.set_row_data(i, row);
                }
            }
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
                        s.run(&app, "page", "");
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
        fn run(self: &Rc<Self>, app: &Trial, op: &str, arg: &str) {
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
                "tier" => data.tier = arg.to_ascii_lowercase(),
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
                        if let Err(err) = data.load(&call) {
                            return Err(if notice.is_empty() {
                                err
                            } else {
                                "카드 이동 완료 · 목록 새로고침 필요"
                            });
                        }
                    }
                    let view = data.view()?;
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
                        ui.set_summary(view.summary.into());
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
                        let faces = s.faces.borrow();
                        let (mut listed, mut rows) = (vec![], vec![]);
                        for (value, tiers) in view.rows {
                            let mut row = describe(&value).unwrap_or_default();
                            // Known faces stay, so a filter never blanks the cards.
                            if let Some(face) = faces.get(&key(&row)) {
                                (row.art, row.blank, row.day) =
                                    (face.art.clone(), face.blank.clone(), face.day.clone());
                            }
                            let tiers: Vec<_> = tiers.into_iter().map(Into::into).collect();
                            row.tiers = ModelRc::new(VecModel::from(tiers));
                            rows.push(row);
                            listed.push(value);
                        }
                        drop(faces);
                        *s.shown.borrow_mut() = listed;
                        *s.groups.borrow_mut() = view.groups;
                        app.set_album_rows(ModelRc::new(VecModel::from(rows)));
                        s.layout(&app);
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
                let open = app.global::<CardIndex>().get_index();
                for (i, old) in rows.iter().enumerate() {
                    let this = old.character == character && old.tier == tier;
                    // Only the open card keeps its large layers.
                    if !this && old.plate.size().width > 0 {
                        let (plate, subject, front) = Default::default();
                        rows.set_row_data(i, AlbumCard { plate, subject, front, ..old });
                    }
                }
                let old = rows.row_data(open as usize);
                if let Some(old) = old.filter(|r| r.character == character && r.tier == tier) {
                    let mut row = card.into_row();
                    row.tiers = old.tiers;
                    rows.set_row_data(open as usize, row);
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
                s.run(&app, "page", "");
            }
        });
        let weak = app.as_weak();
        app.global::<CardIndex>().on_act(move |op, arg| {
            let Some(app) = weak.upgrade() else { return };
            match op.as_str() {
                "columns" => state.layout(&app),
                "face" => {
                    if let Ok(index) = arg.parse() {
                        state.want(&app, index);
                    }
                }
                _ => state.run(&app, &op, &arg),
            }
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
                        // Enough people to scroll, split over two pages.
                        for i in 0..34 {
                            let tier = ["n", "r", "ssr", "sr", "lr", "r", "ur"][i % 7];
                            let name = if i < 27 { "달빛 항해" } else { "아주 긴 이름의 여름 정원 이야기와 밤의 기록 모음" };
                            cards.push(card(&format!("p{i:02}"), tier, name));
                        }
                    }
                    if trashed == *deleted {
                        cards.push(card("m", "ur", "오후의 도서관"));
                    }
                    let half = cards.len() / 2;
                    let (cards, next) = match cursor {
                        None => (&cards[..half], Some("half")),
                        Some(_) => (&cards[half..], None),
                    };
                    Some(serde_json::json!({"cards":cards,"revision":1,"nextCursor":next}))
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
