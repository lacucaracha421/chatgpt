//! The pilot never requests a video until the user chooses a Pick mode.
mod sources;
use super::{drop_preview, library, works, MangaPick, Trial};
use slint::{ComponentHandle, Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::RefCell,
    fs::File,
    path::{Path, PathBuf},
    rc::Rc,
};

const SLOTS: usize = 3;
struct Book {
    id: String,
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
            title: w.title,
            detail: w.subtitle,
            origin: "",
            info: w.description,
        })
        .collect())
}

enum Choice {
    Books(Vec<Book>),
    Clip(String, String, File),
    Empty,
}

fn clip(
    root: Option<&Path>,
    mode: i32,
    seconds: i32,
    recent: &[String],
    folders: &[String],
) -> Result<Choice, String> {
    let (id, path, file) = if let Some(root) = root {
        let Some(row) = library::picks::video_from(root, mode == 2, seconds, recent, folders)?
        else {
            return Ok(Choice::Empty);
        };
        row
    } else {
        let path = std::env::current_exe()
            .and_then(|exe| exe.with_file_name("gallery-clip.mp4").canonicalize())
            .map_err(|_| String::new())?;
        let file = File::open(&path).map_err(|_| String::new())?;
        ("sample".into(), path, file)
    };
    let path = drop_preview::video_path(&path).ok_or_else(String::new)?;
    Ok(Choice::Clip(id, path, file))
}

#[derive(Default)]
struct Session {
    epoch: usize,
    guard: Option<File>,
    recent: Vec<String>,
    excluded: Vec<String>,
    folders: Vec<String>,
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
    let session = Rc::new(RefCell::new(Session::default()));
    sources::attach(app, root.clone(), session.clone());
    let weak = app.as_weak();
    app.on_choose_manga_source(move |source| {
        let app = weak.unwrap();
        if app.get_pick_mode() == 0 && !app.get_private_mode() && (0..=2).contains(&source) {
            app.set_manga_source(source);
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
        let mut rows: Vec<_> = app.get_manga_rows().iter().collect();
        let target = usize::try_from(slot).ok();
        if let Some(i) = target {
            if mode != 0 || app.get_pick_loading() || i >= rows.len() {
                return;
            }
        }
        if slot == -2 {
            data.excluded.clear();
            app.set_excluded_count(0);
        }
        data.epoch += 1;
        if let Some(_guard) = data.guard.take() {
            app.invoke_play_drop_video(Default::default());
        }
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
        if mode > 0 && !app.get_can_play_drop() {
            app.set_pick_title("이 환경에서는 동영상을 재생할 수 없어요".into());
            return;
        }
        let epoch = data.epoch;
        let source = app.get_manga_source();
        let mut recent = data.recent.clone();
        let mut excluded = data.excluded.clone();
        let folders = data.folders.clone();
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
            let result = if mode == 0 {
                books(
                    root.as_deref(),
                    source,
                    &recent,
                    &excluded,
                    if target.is_some() { 1 } else { SLOTS },
                )
                .map(Choice::Books)
            } else {
                clip(root.as_deref(), mode, seconds, &recent, &folders)
            };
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
                Ok(Ok(Choice::Books(books))) => {
                    for book in &books {
                        data.remember(book.id.clone());
                    }
                    let mut fresh = books.into_iter().map(Book::row);
                    if let Some(i) = target {
                        if exclude {
                            data.excluded.push(rows[i].id.to_string());
                            app.set_excluded_count(data.excluded.len() as i32);
                        }
                        if let Some(card) = fresh.next() {
                            rows[i] = card;
                        } else if exclude {
                            rows.remove(i);
                        } else {
                            app.set_pick_title("바꿀 수 있는 다른 작품이 없어요".into());
                        }
                    } else {
                        rows = fresh.collect();
                    }
                    if let Some(first) = rows.first() {
                        app.set_pick_id(first.id.clone());
                    } else {
                        app.set_pick_title("추천할 망가가 없어요".into());
                    }
                    app.set_manga_rows(Rc::new(VecModel::from(rows)).into());
                }
                Ok(Ok(Choice::Clip(id, path, file))) => {
                    data.guard = Some(file);
                    app.invoke_play_drop_video(path.into());
                    app.set_pick_id(id.as_str().into());
                    data.remember(id);
                }
                Ok(Ok(Choice::Empty)) => {
                    app.set_pick_title("선택한 폴더와 길이에 맞는 영상이 없어요".into())
                }
                _ => app.set_pick_title("목록을 불러오지 못했어요".into()),
            }
        })
        .unwrap();
    });
}
