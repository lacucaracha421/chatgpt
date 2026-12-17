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

struct Request {
    work: Arc<Work>,
    index: usize,
    spine: bool,
    cancel: Cancel,
    response: futures_channel::oneshot::Sender<Pixels>,
}

fn loader(root: Option<PathBuf>) -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    std::thread::spawn(move || {
        for job in rx {
            if job.cancel.load(Ordering::Relaxed) {
                continue;
            }
            let book = job.work.volumes.get(job.index);
            let scan = if job.spine {
                book.and_then(works::Volume::side)
                    .and_then(|data| decode_image(&data, 480, false))
            } else {
                None
            };
            let pixels = scan.or_else(|| {
                let image = cover(
                    root.as_deref(),
                    &job.work,
                    job.index,
                    if job.spine { 144 } else { 320 },
                )?;
                Some(if job.spine {
                    game_case::book_spine(&job.work, book.map_or("", |v| &v.number), &image, false)
                } else {
                    image
                })
            });
            if let Some(pixels) = pixels {
                let _ = job.response.send(pixels);
            }
        }
    });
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
        spine: bool,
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
                spine,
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
    runs: HashMap<(usize, usize, usize), Window>,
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
        self.runs.clear();
        self.preview = Window::default();
        app.set_book_preview(Default::default());
        app.set_book_runs(Default::default());
        app.set_book_positions(Default::default());
        app.set_book_lines(0);
    }
}

// Match mangaShelfLayout.ts. Keep the paper label at least 104 px wide
// and avoid orphaning one or two books at either end of a split series.
fn pack(
    state: &mut State,
    app: &Trial,
    width: f32,
    scale: f32,
    first: i32,
    last: i32,
    tx: &mpsc::Sender<Request>,
) {
    let pitch = 15.4 * scale + 1.;
    let width = width.max(pitch);
    let capacity = ((width + 1.) / pitch).floor() as usize;
    let mut row = 0;
    let mut x = 0.;
    let mut visible = Vec::new();
    let mut positions = Vec::new();
    let mut next = HashMap::new();
    for (i, &idx) in state.filtered.iter().enumerate() {
        let work = &state.works[idx];
        // One run per title on the wall. Alternate editions have their own
        // cover strip and remain available from the work viewer.
        let edition = work.volumes.first().map_or(0, |v| v.edition);
        let total = work
            .volumes
            .partition_point(|v| v.edition == edition)
            .max(1);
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
            if (first..last).contains(&row) {
                let key = (idx, start, count);
                let window = state.shelves.runs.remove(&key).unwrap_or_else(|| {
                    let mut window = Window::new(work, start, count);
                    window.load(work, 0..count, start, true, tx);
                    window
                });
                let owned = work.volumes.iter().take(total).filter(|v| v.owned).count();
                let caption = if owned == 0 {
                    work.title.clone()
                } else {
                    format!("{} · {} / {}권", work.title, owned, total)
                };
                visible.push(BookRun {
                    row,
                    work: i as i32,
                    first: start as i32,
                    left: x,
                    span,
                    caption: caption.into(),
                    tiles: window.tiles.clone(),
                });
                next.insert(key, window);
            }
            x += span + 12.;
            start += count;
            if start < total {
                row += 1;
                x = 0.;
            }
        }
    }
    state.shelves.runs = next;
    app.set_book_lines(row + 1);
    app.set_book_positions(ModelRc::from(Rc::new(VecModel::from(positions))));
    app.set_book_runs(ModelRc::from(Rc::new(VecModel::from(visible))));
}

pub(super) fn attach(app: &Trial, path: Option<PathBuf>, state: Rc<RefCell<State>>) {
    let spines = loader(path.clone());
    let covers = loader(path);
    let weak = app.as_weak();
    let list = state.clone();
    app.on_book_layout(move |width, scale, first, last| {
        let app = weak.unwrap();
        let mut data = list.borrow_mut();
        if !app.get_works_open()
            || app.get_private_mode()
            || app.get_work_category() != 1
            || width <= 0.
        {
            data.shelves.clear(&app);
            return;
        }
        pack(&mut data, &app, width, scale, first, last, &spines);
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
                item.load(&work, 0..1, volume as usize, false, &preview);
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
                .load(&work, first.max(0) as usize..end, 0, false, &covers);
        }
    });
}
