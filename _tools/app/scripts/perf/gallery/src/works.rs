//! Collection metadata, a bounded set of shelf covers and one large detail cover.
use super::{
    library::works::{self, Work},
    media,
    releases::Schedule,
    Trial, WorkFact, WorkInfo, WorkTile,
};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
};

pub fn catalog(root: Option<&Path>) -> Result<Vec<Work>, String> {
    if let Some(path) = root {
        return works::read(path);
    }
    let mut rows = Vec::<Work>::new();
    for entry in Schedule::load(None)?.into_entries() {
        if rows.iter().any(|w| w.id == entry.work_id) {
            continue;
        }
        let (role, author, category) = match entry.kind.as_str() {
            "만화" => ("작가", "윤여름", "일상 · 판타지"),
            "영화" => ("감독", "박하늘", "드라마"),
            _ => ("개발사", "푸른섬 스튜디오", "어드벤처"),
        };
        rows.push(Work{id:entry.work_id,title:entry.title,kind:entry.kind,
            subtitle:format!("2026 · {author}"),facts:vec![(role.into(),author.into()),("장르".into(),category.into())],
            description:"섬과 도시를 오가는 작은 열차. 어느 날 도착한 편지 한 통이 오래된 여행의 기억을 불러온다.".into()});
    }
    Ok(rows)
}

type Pixels = SharedPixelBuffer<Rgba8Pixel>;
fn decode(root: Option<&Path>, id: &str, max: u32) -> Option<Pixels> {
    let data;
    let bytes = if let Some(root) = root {
        data = works::cover(root, id)?;
        data.as_slice()
    } else {
        let idx = id.bytes().map(usize::from).sum::<usize>() % media::PAIRS.len();
        media::PAIRS[idx].0
    };
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    if root.is_none() {
        picture = picture.resize_to_fill(540, 780, image::imageops::FilterType::Triangle);
    }
    if picture.width() > max || picture.height() > max {
        picture = picture.thumbnail(max, max);
    }
    let rgba = picture.into_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
}

type Cancel = Arc<AtomicBool>;
struct Job {
    index: usize,
    id: String,
    cancel: Cancel,
}
fn worker(app: &Trial, root: Option<PathBuf>, large: bool) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    let weak = app.as_weak();
    std::thread::spawn(move || {
        for Job { index, id, cancel } in rx {
            if cancel.load(Ordering::Relaxed) {
                continue;
            }
            let pixels = decode(root.as_deref(), &id, if large { 1600 } else { 384 });
            if cancel.load(Ordering::Relaxed) {
                continue;
            }
            let _ = weak.upgrade_in_event_loop(move |app| {
                if cancel.load(Ordering::Relaxed) || app.get_private_mode() {
                    return;
                }
                if large && app.get_work_dialog() {
                    let mut info = app.get_work_info();
                    if let Some(rgb) = pixels {
                        info.cover = Image::from_rgba8(rgb);
                    }
                    app.set_work_info(info);
                    app.set_work_cover_loading(false);
                } else if !large && app.get_works_open() {
                    let rows = app.get_work_rows();
                    if let (Some(mut item), Some(rgb)) = (rows.row_data(index), pixels) {
                        item.cover = Image::from_rgba8(rgb);
                        rows.set_row_data(index, item);
                    }
                }
            });
        }
    });
    tx
}

#[derive(Default)]
struct State {
    works: Vec<Work>,
    filtered: Vec<usize>,
    dates: Schedule,
    active: HashMap<usize, Cancel>,
    ticket: Cancel,
    detail: Cancel,
}
impl State {
    fn clear_rows(&mut self) {
        for (_, flag) in self.active.drain() {
            flag.store(true, Ordering::Relaxed);
        }
        self.filtered.clear();
    }
    fn filter(&mut self, app: &Trial) {
        self.clear_rows();
        let kind = ["", "만화", "게임", "영화"][app.get_work_category() as usize];
        self.filtered.extend(
            self.works
                .iter()
                .enumerate()
                .filter(|(_, w)| kind.is_empty() || w.kind == kind)
                .map(|(i, _)| i),
        );
        if app.get_work_alphabetic() {
            self.filtered
                .sort_by_cached_key(|i| self.works[*i].title.to_lowercase());
        }
        let tiles = self
            .filtered
            .iter()
            .map(|i| {
                let w = &self.works[*i];
                WorkTile {
                    title: w.title.as_str().into(),
                    kind: w.kind.as_str().into(),
                    subtitle: w.subtitle.as_str().into(),
                    cover: Default::default(),
                }
            })
            .collect::<Vec<_>>();
        app.set_work_rows(ModelRc::from(Rc::new(VecModel::from(tiles))));
    }
    fn range(&mut self, app: &Trial, start: i32, end: i32, tx: &mpsc::Sender<Job>) {
        let visible = start.max(0) as usize..(end.max(0) as usize).min(self.filtered.len());
        let rows = app.get_work_rows();
        self.active.retain(|i, flag| {
            if visible.contains(i) {
                return true;
            }
            flag.store(true, Ordering::Relaxed);
            if let Some(mut tile) = rows.row_data(*i) {
                tile.cover = Default::default();
                rows.set_row_data(*i, tile);
            }
            false
        });
        for index in visible {
            if self.active.contains_key(&index) {
                continue;
            }
            let cancel = Cancel::default();
            self.active.insert(index, cancel.clone());
            let id = self.works[self.filtered[index]].id.clone();
            let _ = tx.send(Job { index, id, cancel });
        }
    }
}
fn present(app: &Trial, w: &Work, dates: &Schedule, tx: &mpsc::Sender<Job>, cancel: Cancel) {
    let facts = w
        .facts
        .iter()
        .map(|(key, value)| WorkFact {
            label: key.as_str().into(),
            value: value.as_str().into(),
        })
        .collect::<Vec<_>>();
    let mut info = WorkInfo {
        title: w.title.as_str().into(),
        subtitle: w.subtitle.as_str().into(),
        kind: w.kind.as_str().into(),
        description: w.description.as_str().into(),
        facts: ModelRc::from(Rc::new(VecModel::from(facts))),
        dates: dates.work(&w.id),
        cover: Image::default(),
    };
    if let Ok(index) = usize::try_from(app.get_work_index()) {
        if let Some(tile) = app.get_work_rows().row_data(index) {
            info.cover = tile.cover;
        }
    }
    app.set_work_info(info);
    app.set_work_cover_loading(true);
    let _ = tx.send(Job {
        index: 0,
        id: w.id.clone(),
        cancel,
    });
}

pub fn attach(app: &Trial, root: Option<PathBuf>) {
    let state = Rc::new(RefCell::new(State::default()));
    let weak = app.as_weak();
    let list = state.clone();
    let path = root.clone();
    app.on_read_works(move || {
        let app = weak.unwrap();
        let mut data = list.borrow_mut();
        data.clear_rows();
        data.ticket.store(true, Ordering::Relaxed);
        data.ticket = Cancel::default();
        data.works.clear();
        data.dates = Default::default();
        app.set_work_rows(Default::default());
        app.set_work_counts(Default::default());
        app.set_works_failed(false);
        app.set_works_loading(app.get_works_open() && !app.get_private_mode());
        if !app.get_works_loading() {
            return;
        }
        let ticket = data.ticket.clone();
        let root = path.clone();
        let weak = app.as_weak();
        let list = list.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send((catalog(root.as_deref()), Schedule::load(root.as_deref())));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            if ticket.load(Ordering::Relaxed) || app.get_private_mode() || !app.get_works_open() {
                return;
            }
            if let Ok((Ok(works), dates)) = result {
                let mut data = list.borrow_mut();
                data.works = works;
                data.dates = dates.unwrap_or_default();
                let counts = ["", "만화", "게임", "영화"].map(|kind| {
                    data.works
                        .iter()
                        .filter(|w| kind.is_empty() || w.kind == kind)
                        .count() as i32
                });
                app.set_work_counts(ModelRc::from(Rc::new(VecModel::from(counts.to_vec()))));
                data.filter(&app);
            } else {
                app.set_works_failed(true);
            }
            app.set_works_loading(false);
        })
        .unwrap();
    });
    let weak = app.as_weak();
    let list = state.clone();
    app.on_filter_works(move || {
        let app = weak.unwrap();
        if app.get_works_open() && !app.get_private_mode() {
            list.borrow_mut().filter(&app);
        }
    });
    let weak = app.as_weak();
    let list = state.clone();
    let thumbs = worker(app, root.clone(), false);
    app.on_work_range(move |start, end| {
        let app = weak.unwrap();
        if app.get_works_open() && !app.get_private_mode() {
            list.borrow_mut().range(&app, start, end, &thumbs);
        }
    });
    let weak = app.as_weak();
    let large = worker(app, root.clone(), true);
    app.on_read_work(move |id| {
        let app = weak.unwrap();
        let mut data = state.borrow_mut();
        data.detail.store(true, Ordering::Relaxed);
        app.set_work_info(Default::default());
        app.set_work_cover_loading(false);
        app.set_work_failed(false);
        if !app.get_work_dialog() || app.get_private_mode() {
            return;
        }
        let ticket = Cancel::default();
        data.detail = ticket.clone();
        let index = app.get_work_index();
        if index >= 0 {
            if let Some(i) = data.filtered.get(index as usize) {
                present(&app, &data.works[*i], &data.dates, &large, ticket);
            } else {
                app.set_work_failed(true);
            }
            return;
        }
        let weak = app.as_weak();
        let root = root.clone();
        let tx = large.clone();
        let id = id.to_string();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let item = catalog(root.as_deref())
                .ok()
                .and_then(|all| all.into_iter().find(|w| w.id == id));
            let _ = send.send((item, Schedule::load(root.as_deref())));
        });
        slint::spawn_local(async move {
            let result = receive.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            if ticket.load(Ordering::Relaxed) || app.get_private_mode() || !app.get_work_dialog() {
                return;
            }
            if let Ok((Some(work), dates)) = result {
                present(&app, &work, &dates.unwrap_or_default(), &tx, ticket);
            } else {
                app.set_work_failed(true);
            }
        })
        .unwrap();
    });
}
