//! The pilot never requests a video until the user chooses a Pick mode.
mod sources;
mod preferences;
#[cfg(feature = "home-account")]
mod archive;
mod clips;
pub(crate) use clips::bind_viewer;
#[cfg(feature = "home-account")]
pub(crate) use clips::bind_likes;
use super::{library, works, MangaPick, Trial};
use slint::{ComponentHandle, Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

const SLOTS: usize = 3;
struct Book {
    id: String,
    pages: i32,
    last_page: i32,
    marked: bool,
    title: String,
    origin: &'static str,
    detail: String,
    info: String,
    cover: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

impl Book {
    fn row(self) -> MangaPick {
        MangaPick {
            id: self.id.into(),
            pages: self.pages,
            last_page: self.last_page,
            marked: self.marked,
            title: self.title.into(),
            origin: self.origin.into(),
            detail: self.detail.into(),
            info: self.info.into(),
            cover: self.cover.map(Image::from_rgba8).unwrap_or_default(),
        }
    }
}

fn books(
    root: Option<&Path>,
    source: i32,
    recent: &[String],
    excluded: &[String],
    limit: usize,
) -> Result<Vec<Book>, String> {
    if let Some(path) = root {
        let cards = library::manga_picks::draw_many(path, source, recent, excluded, limit)?;
        if !cards.is_empty()
            || source != 0
            || excluded.iter().any(|id| id.starts_with("manga:kHentai:"))
        {
            return Ok(cards
                .into_iter()
                .map(|pick| Book {
                    id: pick.key,
                    pages: pick.pages,
                    last_page: pick.last_page,
                    marked: pick.marked,
                    title: pick.title,
                    detail: pick.detail,
                    origin: pick.origin,
                    info: pick.info,
                    cover: pick
                        .cover
                        .and_then(|bytes| works::decode_image(&bytes, 540, false)),
                })
                .collect());
        }
    }
    if source != 0 {
        return Ok(Vec::new());
    }
    let mut books: Vec<_> = works::catalog(root)?
        .into_iter()
        .filter(|w| w.kind == "만화" && !excluded.contains(&w.id))
        .collect();
    if !books.is_empty() {
        let offset = chrono::Local::now().timestamp_subsec_nanos() as usize % books.len();
        books.rotate_left(offset);
        books.sort_by_key(|w| recent.contains(&w.id));
    }
    Ok(books
        .into_iter()
        .take(limit)
        .map(|w| Book {
            cover: works::decode(root, &w.id, 540),
            id: w.id,
            pages: 0,
            last_page: 0,
            marked: false,
            title: w.title,
            detail: w.subtitle,
            origin: "",
            info: w.description,
        })
        .collect())
}

#[derive(Default)]
struct Session {
    epoch: usize,
    clips: clips::Strip,
    recent: Vec<String>,
    excluded: Vec<String>,
    folders: Vec<String>,
    settings: Option<PathBuf>,
    filters: [i32; 2],
}
impl Session {
    fn remember(&mut self, id: String) {
        self.recent.retain(|old| old != &id);
        self.recent.push(id);
        if self.recent.len() > 40 {
            self.recent.remove(0);
        }
    }
}

pub fn attach(app: &Trial, root: Option<PathBuf>) {
    let session = Rc::new(RefCell::new(Session::load(app)));
    sources::attach(app, root.clone(), session.clone());
    clips::attach(app, root.clone(), session.clone());
    let weak = app.as_weak();
    let prefs = session.clone();
    app.on_choose_manga_source(move |source| {
        let app = weak.unwrap();
        if app.get_pick_mode() == 0 && !app.get_private_mode() && (0..=2).contains(&source) {
            app.set_manga_source(source);
            prefs.borrow().save(&app);
            app.set_manga_rows(Default::default());
            app.invoke_pick_next(0, 0);
        }
    });
    let weak = app.as_weak();
    app.on_pick_next(move |mode, seconds| {
        let app = weak.unwrap();
        app.invoke_draw_pick(mode, seconds, -1, false);
    });
    let weak = app.as_weak();
    app.on_draw_pick(move |mode, seconds, slot, exclude| {
        let app = weak.unwrap();
        let mut data = session.borrow_mut();
        if mode > 0 {
            app.set_manga_rows(Default::default());
            data.epoch += 1;
            drop(data);
            clips::draw(
                &app,
                &session,
                root.clone(),
                mode,
                seconds,
                clips::Request::Next,
            );
            return;
        }
        data.clips.clear(&app);
        let mut rows: Vec<_> = app.get_manga_rows().iter().collect();
        let target = usize::try_from(slot).ok();
        if let Some(i) = target {
            if mode != 0 || app.get_pick_loading() || i >= rows.len() {
                return;
            }
        }
        if slot == -2 {
            data.excluded.clear();
            data.save(&app);
            app.set_excluded_count(0);
        }
        data.epoch += 1;
        if mode != 0 {
            app.set_manga_rows(Default::default());
            rows.clear();
        }
        app.set_pick_id(Default::default());
        app.set_pick_title(Default::default());
        app.set_pick_loading(false);
        if !app.get_home_open() || app.get_private_mode() || !(0..=2).contains(&mode) {
            return;
        }
        let epoch = data.epoch;
        let source = app.get_manga_source();
        let mut recent = data.recent.clone();
        let mut excluded = data.excluded.clone();
        // Replacing a single card must never repeat one of its neighbours.
        if target.is_some() {
            excluded.extend(rows.iter().map(|r| r.id.to_string()));
        } else if mode == 0 {
            recent.extend(rows.iter().map(|r| r.id.to_string()));
        }
        let root = root.clone();
        let weak = app.as_weak();
        let session = session.clone();
        app.set_pick_loading(true);
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = books(
                root.as_deref(),
                source,
                &recent,
                &excluded,
                if target.is_some() { 1 } else { SLOTS },
            );
            let _ = tx.send(result);
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else { return };
            let mut data = session.borrow_mut();
            if data.epoch != epoch
                || !app.get_home_open()
                || app.get_private_mode()
                || app.get_pick_mode() != mode
            {
                return;
            }
            app.set_pick_loading(false);
            match result {
                Ok(Ok(books)) => {
                    for book in &books {
                        data.remember(book.id.clone());
                    }
                    let mut fresh = books.into_iter().map(Book::row);
                    if let Some(i) = target {
                        if exclude {
                            data.excluded.push(rows[i].id.to_string());
                            data.save(&app);
                            app.set_excluded_count(data.excluded.len() as i32);
                        }
                        if let Some(card) = fresh.next() {
                            rows[i] = card;
                        } else if exclude {
                            rows.remove(i);
                        } else {
                            app.set_pick_title("교체할 다른 작품 없음".into());
                        }
                    } else {
                        rows = fresh.collect();
                    }
                    if let Some(first) = rows.first() {
                        app.set_pick_id(first.id.clone());
                    } else {
                        app.set_pick_title("추천할 망가 없음".into());
                    }
                    app.set_manga_rows(Rc::new(VecModel::from(rows)).into());
                }
                _ => app.set_pick_title("목록 불러오기 실패".into()),
            }
        })
        .unwrap();
    });
}
