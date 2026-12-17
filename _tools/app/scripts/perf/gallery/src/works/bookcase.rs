//! Variable-width manga runs and bounded thumbnail windows.
use super::super::{BookRun, VolumeTile};
use super::*;

pub(super) fn cover(root: Option<&Path>, work: &Work, index: usize, edge: u32) -> Option<Pixels> {
    if let Some(volume) = work.volumes.get(index) {
        if root.is_none() {
            let seed = work.id.bytes().map(usize::from).sum::<usize>();
            return decode_image(
                media::PAIRS[(seed + index) % media::PAIRS.len()].0,
                edge,
                true,
            );
        }
        return volume
            .cover()
            .and_then(|bytes| decode_image(&bytes, edge, false));
    }
    (index == 0).then(|| decode(root, &work.id, edge)).flatten()
}

// Keep decoded spines local to the current shelf. The same series can
// split across different boards after a resize, so cache by volume.
#[derive(Default)]
struct SpineCache {
    recent: std::collections::VecDeque<(String, usize, Pixels)>,
    bytes: usize,
}

impl SpineCache {
    fn get(&self, id: &str, index: usize) -> Option<Pixels> {
        self.recent
            .iter()
            .rev()
            .find(|(key, i, _)| *i == index && key == id)
            .map(|(_, _, image)| image.clone())
    }

    fn store(&mut self, id: &str, index: usize, image: &Pixels) {
        self.bytes += image.as_bytes().len();
        self.recent.push_back((id.to_owned(), index, image.clone()));
        while self.bytes > 32 * 1024 * 1024 {
            let (_, _, oldest) = self.recent.pop_front().unwrap();
            self.bytes -= oldest.as_bytes().len();
        }
    }
}
type Spines = Arc<Mutex<SpineCache>>;

struct Request {
    work: Arc<Work>,
    index: usize,
    spines: Option<Spines>,
    cancel: Cancel,
    response: futures_channel::oneshot::Sender<Pixels>,
}

pub(super) fn spine(
    root: Option<&Path>,
    work: &Work,
    index: usize,
    entry: Option<&previews::Entry>,
    cancel: &AtomicBool,
) -> Option<Pixels> {
    if let Some([image]) = entry.and_then(previews::Entry::read) {
        return Some(image);
    }
    let book = work.volumes.get(index);
    let image = book
        .and_then(works::Volume::side)
        .and_then(|data| decode_image(&data, 480, false))
        .or_else(|| {
            let cover = cover(root, work, index, 144)?;
            Some(game_case::book_spine(
                work,
                book.map_or("", |v| &v.number),
                &cover,
                false,
            ))
        })?;
    if let Some(entry) = entry.filter(|_| !cancel.load(Ordering::Relaxed)) {
        let _ = entry.write(&[&image]);
    }
    Some(image)
}

fn loader(
    root: Option<PathBuf>,
    workers: usize,
    disk: Option<previews::Cache>,
) -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    let rx = Arc::new(Mutex::new(rx));
    for _ in 0..workers {
        let rx = rx.clone();
        let disk = disk.clone();
        let root = root.clone();
        std::thread::spawn(move || loop {
            let Ok(job) = rx.lock().unwrap().recv() else {
                break;
            };
            if job.cancel.load(Ordering::Relaxed) {
                continue;
            }
            if let Some(cache) = &job.spines {
                let hit = cache.lock().unwrap().get(&job.work.id, job.index);
                if let Some(image) = hit {
                    let _ = job.response.send(image);
                    continue;
                }
            }
            let pixels = if job.spines.is_some() {
                let entry = disk
                    .as_ref()
                    .and_then(|cache| cache.entry(&job.work, Some(job.index)));
                spine(
                    root.as_deref(),
                    &job.work,
                    job.index,
                    entry.as_ref(),
                    &job.cancel,
                )
            } else {
                cover(root.as_deref(), &job.work, job.index, 320)
            };
            if let Some(pixels) = pixels {
                if job.cancel.load(Ordering::Relaxed) {
                    continue;
                }
                if let Some(cache) = &job.spines {
                    cache
                        .lock()
                        .unwrap()
                        .store(&job.work.id, job.index, &pixels);
                }
                let _ = job.response.send(pixels);
            }
        });
    }
    tx
}

#[derive(Default)]
pub(super) struct Window {
    tiles: ModelRc<VolumeTile>,
    active: HashMap<usize, Cancel>,
}
impl Drop for Window {
    fn drop(&mut self) {
        for (_, flag) in self.active.drain() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}
impl Window {
    pub(super) fn new(work: &Work, start: usize, count: usize) -> Self {
        let has_owned = work.volumes.get(start).is_some_and(|current| {
            work.volumes
                .iter()
                .any(|v| v.edition == current.edition && v.owned)
        });
        let tiles = (start..start + count)
            .map(|i| {
                let v = work.volumes.get(i);
                VolumeTile {
                    number: v.map_or("", |v| v.number.as_str()).into(),
                    edition: v.map_or(0, |v| v.edition),
                    dim: has_owned && v.is_some_and(|v| !v.owned),
                    art: Image::default(),
                }
            })
            .collect::<Vec<_>>();
        Self {
            tiles: ModelRc::from(Rc::new(VecModel::from(tiles))),
            active: HashMap::new(),
        }
    }
    fn load(
        &mut self,
        work: &Arc<Work>,
        range: std::ops::Range<usize>,
        offset: usize,
        spines: Option<&Spines>,
        tx: &mpsc::Sender<Request>,
    ) {
        let tiles = &self.tiles;
        self.active.retain(|i, cancel| {
            if range.contains(i) {
                return true;
            }
            cancel.store(true, Ordering::Relaxed);
            if let Some(mut tile) = tiles.row_data(*i) {
                tile.art = Image::default();
                tiles.set_row_data(*i, tile);
            }
            false
        });
        for i in range {
            if self.active.contains_key(&i) {
                continue;
            }
            let cancel = Cancel::default();
            self.active.insert(i, cancel.clone());
            let (response, rx) = futures_channel::oneshot::channel();
            let _ = tx.send(Request {
                work: work.clone(),
                index: i + offset,
                spines: spines.cloned(),
                cancel: cancel.clone(),
                response,
            });
            let tiles = self.tiles.clone();
            slint::spawn_local(async move {
                if let Ok(pixels) = rx.await {
                    if !cancel.load(Ordering::Relaxed) {
                        if let Some(mut tile) = tiles.row_data(i) {
                            tile.art = Image::from_rgba8(pixels);
                            tiles.set_row_data(i, tile);
                        }
                    }
                }
            })
            .unwrap();
        }
    }
}

#[derive(Default)]
pub(super) struct Shelves {
    layout: (f32, f32),
    plan: Vec<(BookRun, usize)>,
    visible: Rc<VecModel<BookRun>>,
    start: usize,
    windows: std::collections::VecDeque<Window>,
    spines: Spines,
    strip: Window,
    preview: Window,
}
impl Shelves {
    pub(super) fn detail(&mut self, app: &Trial, work: Option<&Work>) {
        self.strip = work
            .map(|w| Window::new(w, 0, w.volumes.len().max(1)))
            .unwrap_or_default();
        app.set_book_strip(self.strip.tiles.clone());
    }
    pub(super) fn clear(&mut self, app: &Trial) {
        self.spines = Spines::default();
        self.hide(app);
    }
    fn hide(&mut self, app: &Trial) {
        self.layout = Default::default();
        self.plan.clear();
        self.windows.clear();
        self.start = 0;
        self.visible = Rc::default();
        self.preview = Window::default();
        app.set_book_preview(Default::default());
        app.set_book_runs(Default::default());
        app.set_book_positions(Default::default());
        app.set_book_lines(0);
        app.set_book_anchor(0);
    }
}

// Match mangaShelfLayout.ts. Keep the paper label at least 104 px wide
// and avoid orphaning one or two books at either end of a split series.
fn pack(state: &mut State, app: &Trial, width: f32, scale: f32) {
    let shelves = &mut state.shelves;
    shelves.layout = (width, scale);
    shelves.plan.clear();
    shelves.windows.clear();
    shelves.start = 0;
    shelves.visible = Rc::default();
    let pitch = 15.4 * scale + 1.;
    let width = width.max(pitch);
    let capacity = ((width + 1.) / pitch).floor() as usize;
    let mut row = 0;
    let mut x = 0.;
    let mut positions = Vec::new();
    for (i, &idx) in state.filtered.iter().enumerate() {
        let work = &state.works[idx];
        // One run per title on the wall. Alternate editions have their own
        // cover strip and remain available from the work viewer.
        let edition = work.volumes.first().map_or(0, |v| v.edition);
        let total = work
            .volumes
            .partition_point(|v| v.edition == edition)
            .max(1);
        let owned = work.volumes.iter().take(total).filter(|v| v.owned).count();
        let caption = if owned == 0 {
            work.title.as_str().into()
        } else {
            slint::SharedString::from(format!("{} · {} / {}권", work.title, owned, total))
        };
        let mut start = 0;
        while start < total {
            let remaining = total - start;
            let mut count = remaining.min(((width - x + 1.) / pitch).floor() as usize);
            if count < remaining && capacity >= 3 {
                if remaining <= capacity && (count < 3 || remaining - count < 3) {
                    count = 0;
                } else if remaining >= 6 {
                    count = count.min(remaining - 3);
                    if count < 3 {
                        count = 0;
                    }
                }
            } else if count < remaining && x > 0. {
                count = 0;
            }
            let span = (104. * scale).min(width).max(count as f32 * pitch - 1.);
            if x > 0. && (count == 0 || span > width - x + 0.001) {
                row += 1;
                x = 0.;
                continue;
            }
            count = count.max(1);
            if start == 0 {
                positions.push(row);
            }
            shelves.plan.push((
                BookRun {
                    row,
                    work: i as i32,
                    first: start as i32,
                    left: x,
                    span,
                    caption: caption.clone(),
                    tiles: Default::default(),
                },
                count,
            ));
            x += span + 12.;
            start += count;
            if start < total {
                row += 1;
                x = 0.;
            }
        }
    }
    app.set_book_lines(row + 1);
    app.set_book_positions(ModelRc::from(Rc::new(VecModel::from(positions))));
    app.set_book_runs(ModelRc::from(shelves.visible.clone()));
}

// The layout stays fixed while scrolling. Splice just the runs entering or
// leaving the viewport so Slint can keep the overlapping books and textures.
fn show_rows(state: &mut State, app: &Trial, first: i32, last: i32, tx: &mpsc::Sender<Request>) {
    let shelves = &mut state.shelves;
    let plan = &shelves.plan;
    let start = plan.partition_point(|(r, _)| r.row < first - 1);
    let end = plan.partition_point(|(r, _)| r.row < last);
    let anchor = plan.partition_point(|(r, _)| r.row < first);
    app.set_book_anchor(plan.get(anchor).map_or(0, |(r, _)| r.work));

    let windows = &mut shelves.windows;
    let visible = &shelves.visible;
    while !windows.is_empty() && shelves.start < start {
        windows.pop_front();
        visible.remove(0);
        shelves.start += 1;
    }
    while !windows.is_empty() && shelves.start + windows.len() > end {
        windows.pop_back();
        visible.remove(windows.len());
    }
    if windows.is_empty() {
        shelves.start = start;
    }
    let load = |index: usize, slot: usize| {
        let (mut run, count) = plan[index].clone();
        let work = &state.works[state.filtered[run.work as usize]];
        let mut window = Window::new(work, run.first as usize, count);
        window.load(
            work,
            0..count,
            run.first as usize,
            Some(&shelves.spines),
            tx,
        );
        run.tiles = window.tiles.clone();
        visible.insert(slot, run);
        window
    };
    while shelves.start > start {
        shelves.start -= 1;
        windows.push_front(load(shelves.start, 0));
    }
    while shelves.start + windows.len() < end {
        windows.push_back(load(shelves.start + windows.len(), windows.len()));
    }
}

pub(super) fn attach(
    app: &Trial,
    path: Option<PathBuf>,
    state: Rc<RefCell<State>>,
    cache: Option<previews::Cache>,
) {
    let spines = loader(path.clone(), 4, cache);
    let covers = loader(path, 1, None);
    let weak = app.as_weak();
    let list = state.clone();
    app.on_book_layout(move |width, scale, first, last| {
        let app = weak.unwrap();
        let mut data = list.borrow_mut();
        if !app.get_works_open() || app.get_private_mode() || app.get_work_category() != 1 {
            data.shelves.clear(&app);
            return;
        }
        if width <= 0. {
            data.shelves.hide(&app);
            return;
        }
        if data.shelves.layout != (width, scale) {
            pack(&mut data, &app, width, scale);
        }
        show_rows(&mut data, &app, first, last, &spines);
    });
    let weak = app.as_weak();
    let list = state.clone();
    let preview = covers.clone();
    app.on_preview_book(move |index, volume| {
        let app = weak.unwrap();
        let mut data = list.borrow_mut();
        data.shelves.preview = Window::default();
        if app.get_works_open() && !app.get_private_mode() && app.get_work_category() == 1 {
            if let Some(&idx) = data.filtered.get(index as usize) {
                let work = data.works[idx].clone();
                let mut item = Window::new(&work, volume as usize, 1);
                item.load(&work, 0..1, volume as usize, None, &preview);
                data.shelves.preview = item;
            }
        }
        app.set_book_preview(data.shelves.preview.tiles.clone());
    });
    let weak = app.as_weak();
    app.on_strip_range(move |first, last| {
        let app = weak.unwrap();
        if !app.get_work_dialog() || app.get_private_mode() {
            return;
        }
        let mut data = state.borrow_mut();
        if let Some(work) = data.current_book.clone() {
            let end = work.volumes.len().max(1).min(last as usize);
            data.shelves
                .strip
                .load(&work, first.max(0) as usize..end, 0, None, &covers);
        }
    });
}
