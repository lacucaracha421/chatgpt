//! Collection metadata, a bounded set of shelf covers and one large detail cover.
mod bookcase;
mod case_sound;
mod game_case;
mod grouping;
pub(crate) mod previews;
mod related;
const CASE_RESOLUTION: u32 = 1056;
use game_case::Shell;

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
        mpsc, Arc, Mutex,
    },
};

pub fn catalog(root: Option<&Path>) -> Result<Vec<Work>, String> {
    read_catalog(root, false)
}

// AV is reachable only from its dedicated shelf, never from Home or general search.
fn read_catalog(root: Option<&Path>, include_av: bool) -> Result<Vec<Work>, String> {
    if let Some(path) = root {
        let mut items = works::read(path, include_av)?;
        if include_av {
            works::load_volumes(path, &mut items)?;
        }
        return Ok(items);
    }
    let mut rows = Vec::<Work>::new();
    let mut games = ["Nintendo Switch 2", "PlayStation 5"].into_iter();
    for entry in Schedule::load(None)?.into_entries() {
        if rows.iter().any(|w| w.id == entry.work_id) {
            continue;
        }
        let (role, author, category) = match entry.kind.as_str() {
            "만화" => ("작가", "윤여름", "일상 · 판타지"),
            "영화" => ("감독", "박하늘", "드라마"),
            _ => ("개발사", "푸른섬 스튜디오", "어드벤처"),
        };
        let mut facts = vec![(role.into(), author.into())];
        if entry.kind == "게임" {
            facts.push(("플랫폼".into(), games.next().unwrap_or("PC").into()));
        }
        facts.push(("장르".into(), category.into()));
        let volumes = if entry.kind == "만화" {
            let count = rows.iter().filter(|w| w.kind == "만화").count();
            let mut books: Vec<_> = (1..=match count {
                0 => 3,
                1 => 12,
                _ => 8,
            })
                .map(works::Volume::sample)
                .collect();
            if count == 1 {
                books.extend((1..=3).map(|n| {
                    let mut book = works::Volume::sample(n);
                    book.edition = 1;
                    book
                }));
            }
            books
        } else {
            Vec::new()
        };
        let sample_index = rows.len();
        rows.push(Work {
            volumes,
            cast: Vec::new(),
            score: (sample_index%2==1).then_some(4.5),
            showcase: (entry.kind=="게임" || sample_index%3==0).then_some(100 - sample_index as i64),
            release_key: works::date_key(&entry.date.to_string()),
            created:format!("{:04}",1000-sample_index),
            updated:format!("{:04}",1000-sample_index),
            prints: Default::default(),
            status: if entry.kind == "게임" { "playing".into() } else if entry.kind == "만화" { "collecting".into() } else { String::new() },
            memo: String::new(),
            owned_platform: String::new(),
            has_spine: false,
            id:entry.work_id,
            title:entry.title,
            kind:entry.kind,
            subtitle:format!("2026 · {author}"),
            facts,
            description:"섬과 도시를 오가는 작은 열차. 어느 날 도착한 편지 한 통이 오래된 여행의 기억을 불러온다.".into(),
        });
    }
    if include_av {
        for i in 1..=3 {
            rows.push(Work {
                kind: "AV".into(),
                cast: [("alpha", "가람", i != 3), ("beta", "유진", i != 1)]
                    .into_iter()
                    .filter(|(_, _, credited)| *credited)
                    .map(|(id, name, _)| works::Credit {
                        id: id.into(),
                        name: name.into(),
                        order: 0,
                    })
                    .collect(),
                score: None,
                showcase: (i == 1).then_some(0),
                release_key: None,
                created: String::new(),
                updated: String::new(),
                id: format!("sample-film-{i}"),
                title: format!("테스트 작품 {i}"),
                facts: vec![("품번".into(), format!("TEST-00{i}"))],
                subtitle: String::new(),
                volumes: Vec::new(),
                prints: Default::default(),
                status: String::new(),
                memo: String::new(),
                owned_platform: String::new(),
                has_spine: false,
                description: String::new(),
            });
        }
    }
    Ok(rows)
}

// Mirror CollectionList's device shelves using the same public platform field.
fn nintendo(work: &Work) -> bool {
    work.kind == "게임" && matches!(shell(work), Shell::Switch)
}

const CATEGORIES: [&str; 5] = ["", "만화", "게임", "영화", "AV"];

fn in_category(work: &Work, kind: &str) -> bool {
    if kind.is_empty() {
        work.kind != "AV"
    } else {
        work.kind == kind
    }
}

fn shell(work: &Work) -> Shell {
    if work.kind == "AV" {
        return Shell::PlayStation;
    }
    Shell::for_device(device(work))
}

fn device(work: &Work) -> &str {
    if work.owned_platform.trim().is_empty() {
        work.facts
            .iter()
            .find(|(key, _)| key == "플랫폼")
            .map_or("", |(_, value)| value.as_str())
    } else {
        work.owned_platform.as_str()
    }
}

type Pixels = SharedPixelBuffer<Rgba8Pixel>;
pub(super) fn decode(root: Option<&Path>, id: &str, max: u32) -> Option<Pixels> {
    let data;
    let bytes = if let Some(root) = root {
        data = works::cover(root, id)?;
        data.as_slice()
    } else {
        let idx = id.bytes().map(usize::from).sum::<usize>() % media::PAIRS.len();
        media::PAIRS[idx].0
    };
    decode_image(bytes, max, root.is_none())
}

pub(super) fn decode_image(bytes: &[u8], max: u32, sample: bool) -> Option<Pixels> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    if sample {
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

fn hero(work: &Work) -> Option<Pixels> {
    decode_image(&works::hero(work)?, 1440, false)
}

// Only the detailed work needs a soft backdrop. Keep a small blurred texture.
fn backdrop(cover: &Pixels) -> Option<Pixels> {
    let rgba =
        image::RgbaImage::from_raw(cover.width(), cover.height(), cover.as_bytes().to_vec())?;
    let small = image::imageops::thumbnail(&rgba, 64, 96);
    let blur = image::imageops::blur(&small, 6.5);
    Some(SharedPixelBuffer::clone_from_slice(
        blur.as_raw(),
        blur.width(),
        blur.height(),
    ))
}

// An imported copy can have a different artwork ID and decode size. Compare
// a small grid of samples so duplicate prints do not crowd out distinct art.
fn same_print(a: &Pixels, b: &Pixels) -> bool {
    let ratio = |p: &Pixels| p.width() as f32 / p.height() as f32;
    if (ratio(a) / ratio(b) - 1.).abs() > 0.01 {
        return false;
    }
    let rgb = |image: &Pixels, x: u32, y: u32| {
        let px = ((2 * x + 1) * image.width() / 32).min(image.width() - 1);
        let py = ((2 * y + 1) * image.height() / 32).min(image.height() - 1);
        let offset = ((py * image.width() + px) * 4) as usize;
        let bytes = image.as_bytes();
        [bytes[offset], bytes[offset + 1], bytes[offset + 2]]
    };
    let mut diff = 0u32;
    for y in 0..16 {
        for x in 0..16 {
            let (l, r) = (rgb(a, x, y), rgb(b, x, y));
            for c in 0..3 {
                diff += l[c].abs_diff(r[c]) as u32;
            }
        }
    }
    diff < 4 * 16 * 16 * 3
}

type Cancel = Arc<AtomicBool>;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Surface {
    Flat,
    Spine,
    FullSpine,
    Model,
}

struct Job {
    surface: Surface,
    volume: usize,
    detail: Option<Arc<std::sync::OnceLock<game_case::Inserts>>>,
    index: usize,
    work: Arc<Work>,
    cancel: Cancel,
}
#[derive(Default)]
struct Frame {
    pixels: Option<Pixels>,
    spine: Option<Pixels>,
    projected: Option<Pixels>,
    straight: Option<Pixels>,
    book_back: Option<Pixels>,
    spread: Option<Pixels>,
}

fn spine_print(root: Option<&Path>, work: &Work, cover: &Pixels, large: bool) -> Pixels {
    let shell = shell(work);
    let id = work.id.as_str();
    let scan = root
        .filter(|_| work.has_spine)
        .and_then(|path| works::case_art(path, id, "spine"))
        .and_then(|bytes| decode_image(&bytes, if large { 1024 } else { 384 }, false));
    scan.unwrap_or_else(|| game_case::print_spine(work, device(work), shell, cover, large))
}

// The shelf needs only two planes. Do not render two full projections per spine.
fn spine_frame(
    full: bool,
    root: Option<&Path>,
    work: &Work,
    entry: Option<&previews::Entry>,
    cancel: &AtomicBool,
) -> Frame {
    if let Some([cover, side]) = entry.filter(|_| !full).and_then(previews::Entry::read) {
        return Frame {
            pixels: Some(cover),
            spine: Some(side),
            ..Default::default()
        };
    }
    let pixels = bookcase::cover(root, work, 0, 384);
    if cancel.load(Ordering::Relaxed) {
        return Frame::default();
    }
    let spine = pixels
        .as_ref()
        .map(|cover| spine_print(root, work, cover, full));
    Frame {
        pixels,
        spine,
        ..Default::default()
    }
}

// The rasterizer writes opaque surfaces against transparent black. Resolve
// coverage separately from color so diagonal edges have no dark fringe.
fn grid_projection(large: bool, render: impl FnOnce(u32) -> Pixels) -> Pixels {
    if large {
        return render(CASE_RESOLUTION);
    }
    let samples = render(352 * 2);
    let stride = samples.width() as usize;
    let mut out = Pixels::new(samples.width() / 2, samples.height() / 2);
    let src = samples.as_bytes();
    let width = out.width() as usize;
    for (i, dst) in out.make_mut_bytes().chunks_exact_mut(4).enumerate() {
        let p = 8 * ((i / width) * stride + i % width);
        let below = p + 4 * stride;
        let sum = |c: usize| {
            src[p + c] as u16
                + src[p + 4 + c] as u16
                + src[below + c] as u16
                + src[below + 4 + c] as u16
        };
        let covered = sum(3) / 255;
        if covered != 0 {
            for c in 0..3 {
                dst[c] = (sum(c) / covered) as u8;
            }
            dst[3] = ((covered * 255 + 2) / 4) as u8;
        }
    }
    out
}

fn render_frame(
    root: Option<&Path>,
    work: &Work,
    volume: usize,
    model: bool,
    large: bool,
    cancel: &AtomicBool,
    entry: Option<&previews::Entry>,
) -> Frame {
    // Flat mode needs only the first plane. Leave the other three on disk.
    if !model {
        if let Some([cover]) = entry.and_then(previews::Entry::read) {
            return Frame {
                pixels: Some(cover),
                ..Default::default()
            };
        }
    } else if let Some([cover, spine, projected, straight]) = entry.and_then(previews::Entry::read)
    {
        return Frame {
            pixels: Some(cover),
            spine: Some(spine),
            projected: Some(projected),
            straight: Some(straight),
            ..Default::default()
        };
    }
    let kind = work.kind.as_str();
    let edge = if large { 1600 } else { 384 };
    let book = work.volumes.get(volume);
    let pixels = bookcase::cover(root, work, volume, edge);
    let mut book_back = None;
    let mut spread = None;
    let number = book.as_ref().map_or("", |v| v.number.as_str());
    if cancel.load(Ordering::Relaxed) {
        return Frame::default();
    }
    let mut spine = None;
    let (projected, straight) = match (&pixels, kind) {
        _ if !model => (None, None),
        (Some(cover), "게임" | "AV") => {
            let shell = shell(work);
            let print = spine_print(root, work, cover, large);
            let render = |angle| {
                grid_projection(large, |size| {
                    game_case::render(cover, &print, shell, angle, size)
                })
            };
            let view = render(32.);
            if cancel.load(Ordering::Relaxed) {
                return Frame::default();
            }
            let front = render(0.);
            spine = Some(print);
            (Some(view), Some(front))
        }
        (Some(cover), "만화") => {
            let size = if large { CASE_RESOLUTION } else { 352 };
            let side = book
                .and_then(works::Volume::side)
                .and_then(|bytes| decode_image(&bytes, size, false))
                .unwrap_or_else(|| game_case::book_spine(work, number, cover, large));
            if large {
                book_back = Some(
                    book.and_then(works::Volume::back)
                        .and_then(|bytes| decode_image(&bytes, 1440, false))
                        .unwrap_or_else(|| game_case::book_back(work, number, cover)),
                );
                spread = Some(game_case::title_spread(work, number, cover));
            }
            let render = |rotation| {
                grid_projection(large, |resolution| {
                    game_case::book(
                        cover,
                        &side,
                        book_back.as_ref(),
                        None,
                        rotation,
                        resolution,
                        0.,
                    )
                })
            };
            let projected = render(game_case::Rotation::model(-30., 0., true, false));
            let straight = render(game_case::Rotation::view(0., 0.));
            spine = Some(side);
            (Some(projected), Some(straight))
        }
        _ => (None, None),
    };

    if let (Some(entry), Some(cover), Some(side), Some(view), Some(front)) =
        (entry, &pixels, &spine, &projected, &straight)
    {
        if !cancel.load(Ordering::Relaxed) {
            let _ = entry.write(&[cover, side, view, front]);
        }
    }
    Frame {
        pixels,
        spine,
        projected,
        straight,
        book_back,
        spread,
    }
}

// Put the backdrop up before rendering the model, unless the page opened with
// one. A shelf cover already stands in for the model meanwhile.
fn early_art(
    weak: &slint::Weak<Trial>,
    root: Option<&Path>,
    work: &Work,
    volume: usize,
    hero: Option<&Pixels>,
    cancel: &Cancel,
) {
    let ticket = cancel.clone();
    let (tx, rx) = mpsc::channel();
    let _ = weak.upgrade_in_event_loop(move |app| {
        let info = app.get_work_info();
        let _ = tx.send(
            !ticket.load(Ordering::Relaxed)
                && info.hero.size().width == 0
                && info.backdrop.size().width == 0,
        );
    });
    if rx.recv() != Ok(true) {
        return;
    }
    let sharp = hero.is_some();
    let Some(image) = hero.cloned().or_else(|| {
        let cover = bookcase::cover(root, work, volume, 384)?;
        backdrop(&cover)
    }) else {
        return;
    };
    let ticket = cancel.clone();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if ticket.load(Ordering::Relaxed) || !app.get_work_dialog() || app.get_private_mode() {
            return;
        }
        let mut info = app.get_work_info();
        let image = Image::from_rgba8(image);
        if sharp {
            info.hero = image;
        } else {
            info.backdrop = image;
        }
        app.set_work_info(info);
    });
}

fn worker(
    app: &Trial,
    root: Option<PathBuf>,
    large: bool,
    disk: Option<previews::Cache>,
) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    // Small shelf frames render on independent workers. Detail rendering
    // already uses parallel bands and has a separate, high-priority queue.
    let rx = Arc::new(Mutex::new(rx));
    for _ in 0..if large { 1 } else { 3 } {
        let weak = app.as_weak();
        let rx = rx.clone();
        let disk = disk.clone();
        let root = root.clone();
        std::thread::spawn(move || {
            loop {
                let Ok(Job {
                    surface,
                    volume,
                    detail,
                    index,
                    work,
                    cancel,
                }) = rx.lock().unwrap().recv()
                else {
                    break;
                };
                if cancel.load(Ordering::Relaxed) {
                    continue;
                }
                let id = work.id.as_str();
                let kind = work.kind.as_str();
                let number = work.volumes.get(volume).map_or("", |v| v.number.as_str());
                let entry = disk
                    .as_ref()
                    .filter(|_| !large && kind != "영화")
                    .and_then(|cache| cache.entry(&work, None));
                let hero = if large && kind != "만화" {
                    match &disk {
                        Some(cache) => cache.hero(&work),
                        None => self::hero(&work),
                    }
                } else {
                    None
                };
                if large {
                    early_art(
                        &weak,
                        root.as_deref(),
                        &work,
                        volume,
                        hero.as_ref(),
                        &cancel,
                    );
                }
                let Frame {
                    pixels,
                    spine,
                    projected,
                    straight,
                    book_back,
                    spread,
                } = if matches!(surface, Surface::Spine | Surface::FullSpine) {
                    spine_frame(
                        surface == Surface::FullSpine,
                        root.as_deref(),
                        &work,
                        entry.as_ref(),
                        &cancel,
                    )
                } else {
                    render_frame(
                        root.as_deref(),
                        &work,
                        volume,
                        surface == Surface::Model,
                        large,
                        &cancel,
                        entry.as_ref(),
                    )
                };
                if cancel.load(Ordering::Relaxed) {
                    continue;
                }
                // Show a complete high-resolution shell while the liner,
                // disc and back print are still being decoded. Clones share pixels.
                if large && detail.is_some() {
                    if let (Some(cover), Some(side), Some(front), Some(view)) =
                        (&pixels, &spine, &straight, &projected)
                    {
                        let (cover, side, front, view) =
                            (cover.clone(), side.clone(), front.clone(), view.clone());
                        let ticket = cancel.clone();
                        let _ = weak.upgrade_in_event_loop(move |app| {
                            if ticket.load(Ordering::Relaxed)
                                || !app.get_work_dialog()
                                || app.get_private_mode()
                            {
                                return;
                            }
                            let mut info = app.get_work_info();
                            info.cover = Image::from_rgba8(cover);
                            info.spine = Image::from_rgba8(side);
                            info.straight = Image::from_rgba8(front);
                            info.projected = Image::from_rgba8(view);
                            app.set_work_info(info);
                        });
                    }
                }
                if cancel.load(Ordering::Relaxed) {
                    continue;
                }
                if let (Some(inserts), Some(cover)) = (detail, pixels.as_ref()) {
                    let back = root
                        .as_deref()
                        .and_then(|path| works::case_art(path, id, "back"))
                        .and_then(|bytes| decode_image(&bytes, 1056, false));
                    let stage = hero.as_ref().unwrap_or(cover);
                    let mut other = None;
                    let mut shots = Vec::new();
                    let candidates = root
                        .as_deref()
                        .and_then(|path| works::case_extras(path, id));
                    for (is_shot, bytes) in candidates.into_iter().flatten() {
                        if cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        // Only the first image also needs to fill the unfolded liner.
                        if !is_shot && other.is_some() {
                            continue;
                        }
                        let edge = if other.is_none() { 1440 } else { 640 };
                        let Some(image) = decode_image(&bytes, edge, false) else {
                            continue;
                        };
                        if same_print(&image, stage)
                            || same_print(&image, cover)
                            || shots.iter().any(|other| same_print(&image, other))
                        {
                            continue;
                        }
                        if other.is_none() {
                            other = Some(image.clone());
                        }
                        if is_shot {
                            shots.push(image);
                        }
                        if back.is_some() || shots.len() == 3 {
                            break;
                        }
                    }
                    if cancel.load(Ordering::Relaxed) {
                        continue;
                    }
                    let liner = other
                        .as_ref()
                        .or_else(|| back.as_ref().filter(|image| !same_print(image, stage)))
                        .unwrap_or(cover);
                    let _ = inserts.set(game_case::Inserts::new(
                        &work,
                        shell(&work),
                        cover,
                        liner,
                        back.as_ref(),
                        stage,
                        &shots,
                    ));
                }
                let bg = if large && hero.is_none() {
                    pixels.as_ref().and_then(backdrop)
                } else {
                    None
                };
                let book_count = work.volumes.len() as i32;
                let book_number = number.to_owned();

                let _ = weak.upgrade_in_event_loop(move |app| {
                    if cancel.load(Ordering::Relaxed) || app.get_private_mode() {
                        return;
                    }
                    if large && app.get_work_dialog() {
                        let mut info = app.get_work_info();
                        info.hero = hero.map(Image::from_rgba8).unwrap_or_default();
                        info.volume_error = book_count > 0 && pixels.is_none();
                        if let Some(rgb) = pixels {
                            info.volume_number = book_number.into();
                            info.book_back = book_back.map(Image::from_rgba8).unwrap_or_default();
                            info.spread = spread.map(Image::from_rgba8).unwrap_or_default();
                            if !matches!(info.kind.as_str(), "게임" | "AV") {
                                info.cover = Image::from_rgba8(rgb);
                                info.spine = spine.map(Image::from_rgba8).unwrap_or_default();
                                info.straight = straight.map(Image::from_rgba8).unwrap_or_default();
                                info.projected =
                                    projected.map(Image::from_rgba8).unwrap_or_default();
                            }
                            // The first volume already shows this blur.
                            if volume != 0 || info.backdrop.size().width == 0 {
                                info.backdrop = bg.map(Image::from_rgba8).unwrap_or_default();
                            }
                        }

                        info.volume_index = volume as i32;
                        info.edition_index = info
                            .editions
                            .iter()
                            .take_while(|start| *start <= volume as i32)
                            .count()
                            .saturating_sub(1) as i32;
                        if info.volume_error {
                            info.cover = Image::default();
                            info.straight = Image::default();
                            info.projected = Image::default();
                            info.spine = Image::default();
                            info.book_back = Image::default();
                            info.spread = Image::default();
                            info.backdrop = Image::default();
                        }
                        app.set_work_info(info);
                        app.set_work_cover_loading(false);
                    } else if !large && app.get_works_open() {
                        let rows = app.get_work_rows();
                        if let (Some(mut item), Some(rgb)) = (rows.row_data(index), pixels) {
                            item.projected = projected.map(Image::from_rgba8).unwrap_or_default();
                            item.cover = Image::from_rgba8(rgb);
                            item.spine = spine.map(Image::from_rgba8).unwrap_or_default();
                            item.straight = straight.map(Image::from_rgba8).unwrap_or_default();
                            rows.set_row_data(index, item);
                        }
                    }
                });
            }
        });
    }
    tx
}

#[derive(Default)]
struct State {
    linked_from: Vec<String>,
    current_book: Option<Arc<Work>>,
    shelves: bookcase::Shelves,
    inserts: Arc<std::sync::OnceLock<game_case::Inserts>>,
    works: Vec<Arc<Work>>,
    filtered: Vec<usize>,
    dates: Schedule,
    active: HashMap<usize, (Cancel, Surface)>,
    ticket: Cancel,
    detail: Cancel,
    shell: Shell,
}
impl State {
    fn select_work(&mut self, app: &Trial, work: &Arc<Work>) {
        self.shell = shell(work);
        if work.kind == "만화" {
            self.shelves.detail(app, Some(work));
            self.current_book = Some(work.clone());
        }
    }
    fn clear_rows(&mut self) {
        for (_, (flag, _)) in self.active.drain() {
            flag.store(true, Ordering::Relaxed);
        }
        self.filtered.clear();
    }
    fn filter(&mut self, app: &Trial) {
        self.shelves.clear(app);
        // Only carry the current viewport's ready covers across a reordering.
        let rows = app.get_work_rows();
        let mut ready = HashMap::new();
        for &index in self.active.keys() {
            if let Some(tile) = rows.row_data(index).filter(|t| t.cover.size().width > 0) {
                ready.insert(self.filtered[index], tile);
            }
        }
        self.clear_rows();
        let kind = CATEGORIES[app.get_work_category() as usize];
        let show = app.get_work_showcase();
        let counts = CATEGORIES.map(|kind| {
            self.works
                .iter()
                .filter(|w| in_category(w, kind) && (!show || w.showcase.is_some()))
                .count() as i32
        });
        app.set_work_counts(ModelRc::new(VecModel::from(counts.to_vec())));
        let rating = app.get_work_rating();
        let status = app.get_work_status();
        let query = app.get_work_query().trim().to_lowercase();
        self.filtered.extend(
            self.works
                .iter()
                .enumerate()
                .filter(|(_, w)| {
                    if !in_category(w, kind) {
                        return false;
                    }
                    if show {
                        return w.showcase.is_some();
                    }
                    if !status.is_empty()
                        && w.status
                            != (if status == "none" {
                                ""
                            } else {
                                status.as_str()
                            })
                    {
                        return false;
                    }
                    if !query.is_empty()
                        && !w.title.to_lowercase().contains(&query)
                        && !w.subtitle.to_lowercase().contains(&query)
                        && !w
                            .facts
                            .iter()
                            .any(|(_, v)| v.to_lowercase().contains(&query))
                        && !w
                            .cast
                            .iter()
                            .any(|c| c.name.to_lowercase().contains(&query))
                    {
                        return false;
                    }
                    match rating {
                        0 => true,
                        -1 => w.score.is_none(),
                        _ => w.score == Some(rating as f64 / 2.),
                    }
                })
                .map(|(i, _)| i),
        );
        let sort = app.get_work_sort();
        let reverse = app.get_work_reversed();
        let names: HashMap<_, _> = self
            .filtered
            .iter()
            .map(|&i| (i, self.works[i].title.encode_utf16().collect::<Vec<_>>()))
            .collect();
        self.filtered.sort_by(|i, j| {
            let (a, b) = (&self.works[*i], &self.works[*j]);
            let title = || super::library::name_order(&names[i], &names[j]);
            if show {
                return a
                    .showcase
                    .cmp(&b.showcase)
                    .then_with(title)
                    .then_with(|| a.id.cmp(&b.id));
            }
            let primary = match sort {
                1 => match (a.release_key, b.release_key) {
                    (Some(x), Some(y)) => y.cmp(&x),
                    // Missing dates stay at the end in both directions.
                    (x, y) if x != y => return y.cmp(&x),
                    _ => std::cmp::Ordering::Equal,
                },
                2 => b.created.cmp(&a.created),
                3 => title(),
                4 => match (a.score, b.score) {
                    (Some(x), Some(y)) => y.total_cmp(&x),
                    (None, None) => std::cmp::Ordering::Equal,
                    (None, _) => return std::cmp::Ordering::Greater,
                    (_, None) => return std::cmp::Ordering::Less,
                },
                _ => b.updated.cmp(&a.updated),
            };
            let order = if reverse { primary.reverse() } else { primary };
            order.then_with(title).then_with(|| a.id.cmp(&b.id))
        });
        app.set_work_total(self.filtered.len() as i32);
        let groups = grouping::collect(&self.works, &mut self.filtered, app.get_work_group());
        app.set_work_sections(ModelRc::new(VecModel::from(groups)));
        let active = self
            .filtered
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                !show
                    && matches!(
                        self.works[**i].status.as_str(),
                        "playing" | "watching" | "collecting"
                    )
            })
            .take(7)
            .map(|(i, _)| i as i32)
            .collect::<Vec<_>>();
        app.set_active_works(ModelRc::new(VecModel::from(active)));
        let tiles = self
            .filtered
            .iter()
            .enumerate()
            .map(|(index, i)| {
                if let Some(tile) = ready.remove(i) {
                    self.active.insert(
                        index,
                        (
                            Cancel::default(),
                            if tile.projected.size().width > 0 {
                                Surface::Model
                            } else if tile.spine.size().height > 384 {
                                Surface::FullSpine
                            } else if tile.spine.size().width > 0 {
                                Surface::Spine
                            } else {
                                Surface::Flat
                            },
                        ),
                    );
                    return tile;
                }
                let w = &self.works[*i];
                WorkTile {
                    score: w.score.map_or(-1., |v| v as f32),
                    id: w.id.as_str().into(),
                    title: w.title.as_str().into(),
                    kind: w.kind.as_str().into(),
                    subtitle: w.subtitle.as_str().into(),
                    spine: Default::default(),
                    projected: Default::default(),
                    straight: Default::default(),
                    cover: Default::default(),
                }
            })
            .collect::<Vec<_>>();
        app.set_work_rows(ModelRc::from(Rc::new(VecModel::from(tiles))));
    }
    fn range(&mut self, app: &Trial, start: i32, end: i32, tx: &mpsc::Sender<Job>) {
        let visible = start.max(0) as usize..(end.max(0) as usize).min(self.filtered.len());
        let rows = app.get_work_rows();
        let surface = if app.get_work_spines() {
            if app.get_work_spine_height() * app.window().scale_factor() > 384. {
                Surface::FullSpine
            } else {
                Surface::Spine
            }
        } else if app.get_work_physical() && app.get_work_category() != 3 {
            Surface::Model
        } else {
            Surface::Flat
        };
        let pinned = app
            .get_active_works()
            .iter()
            .map(|i| i as usize)
            .collect::<Vec<_>>();
        self.active.retain(|i, (flag, loaded)| {
            if visible.contains(i) || pinned.contains(i) {
                if surface > *loaded || surface == Surface::FullSpine && *loaded == Surface::Model {
                    flag.store(true, Ordering::Relaxed);
                    return false;
                }
                return true;
            }
            flag.store(true, Ordering::Relaxed);
            if let Some(mut tile) = rows.row_data(*i) {
                tile.cover = Default::default();
                tile.spine = Default::default();
                tile.projected = Default::default();
                tile.straight = Default::default();
                rows.set_row_data(*i, tile);
            }
            false
        });
        for index in visible.chain(pinned) {
            if self.active.contains_key(&index) {
                continue;
            }
            let cancel = Cancel::default();
            self.active.insert(index, (cancel.clone(), surface));
            let work = &self.works[self.filtered[index]];
            let _ = tx.send(Job {
                surface,
                volume: 0,
                detail: None,
                index,
                work: work.clone(),
                cancel,
            });
        }
    }
}
// English provider synopses are hidden only in the information panel.
fn visible_summary(text: &str) -> &str {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let latin = text.chars().filter(|c| c.is_ascii_alphabetic()).count();
    if latin * 2 > letters {
        ""
    } else {
        text
    }
}
fn present(
    app: &Trial,
    w: &Arc<Work>,
    state: &State,
    dates: &Schedule,
    tx: &mpsc::Sender<Job>,
    cache: Option<&previews::Cache>,
    cancel: Cancel,
) {
    let facts = w
        .facts
        .iter()
        .map(|(key, value)| WorkFact {
            label: key.as_str().into(),
            value: value.as_str().into(),
        })
        .collect::<Vec<_>>();
    let added_at = if w.created.len() >= 10
        && w.created.as_bytes()[4] == b'-'
        && w.created.as_bytes()[7] == b'-'
    {
        w.created[..10].replace('-', ".")
    } else {
        w.created.clone()
    };
    let mut info = WorkInfo {
        id: w.id.as_str().into(),
        title: w.title.as_str().into(),
        subtitle: w.subtitle.as_str().into(),
        kind: w.kind.as_str().into(),
        description: visible_summary(&w.description).into(),
        facts: ModelRc::from(Rc::new(VecModel::from(facts))),
        dates: dates.work(&w.id),
        status: w.status.as_str().into(),
        score: w.score.map(|s| s as f32).unwrap_or(-1.0),
        owned_platform: w.owned_platform.as_str().into(),
        memo: w.memo.as_str().into(),
        showcase: w.showcase.is_some(),
        added_at: added_at.into(),
        ..Default::default()
    };
    let volume = if w.kind == "만화" {
        (app.get_chosen_volume().max(0) as usize).min(w.volumes.len().saturating_sub(1))
    } else {
        0
    };
    let editions = w
        .volumes
        .iter()
        .enumerate()
        .filter(|(i, v)| *i == 0 || w.volumes[*i - 1].edition != v.edition)
        .map(|(i, _)| i as i32)
        .collect::<Vec<_>>();
    info.edition_index = editions
        .partition_point(|&start| start <= volume as i32)
        .saturating_sub(1) as i32;
    info.editions = ModelRc::from(Rc::new(VecModel::from(editions)));
    info.volume_count = w.volumes.len() as i32;
    info.volume_index = volume as i32;
    if let Some(index) = usize::try_from(app.get_work_index())
        .ok()
        .filter(|_| volume == 0)
    {
        if let Some(tile) = app.get_work_rows().row_data(index) {
            info.cover = tile.cover;
            info.spine = tile.spine;
            info.projected = tile.projected;
            info.straight = tile.straight;
        }
    }
    if let Some(image) = cache.and_then(|c| c.ready_hero(w)) {
        info.hero = Image::from_rgba8(image);
    } else if w.prints.hero.is_none() {
        info.backdrop = info
            .cover
            .to_rgba8()
            .and_then(|cover| backdrop(&cover))
            .map(Image::from_rgba8)
            .unwrap_or_default();
    }
    app.set_work_info(info);
    app.set_work_cover_loading(true);
    let _ = tx.send(Job {
        surface: Surface::Model,
        volume,
        detail: matches!(w.kind.as_str(), "게임" | "AV").then(|| state.inserts.clone()),
        index: 0,
        work: w.clone(),
        cancel,
    });
}

// Keep one frame in flight and only the newest pointer position waiting.
// A work change invalidates both, even when the next cover has the same size.
fn bind_turn(app: &Trial, state: Rc<RefCell<State>>) {
    struct Turn {
        rotation: game_case::Rotation,
        cover: Pixels,
        opening: f32,
        inserts: Arc<std::sync::OnceLock<game_case::Inserts>>,
        manga: bool,
        book_back: Option<Pixels>,
        spread: Option<Pixels>,
        shell: Shell,
        spine: Option<Pixels>,
        cancel: Cancel,
    }
    let disc = Arc::new(Mutex::new(Vec::<[f32; 2]>::new()));
    let region = disc.clone();
    app.global::<crate::Av>().on_hit(move |x, y, _| {
        // A projected circle is convex. Test the actual on-screen rim, including perspective.
        let points = region.lock().unwrap();
        if points.is_empty() {
            return false;
        }
        let mut sign = 0.;
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            let side = (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
            if sign * side < 0. {
                return false;
            }
            if side != 0. {
                sign = side.signum();
            }
        }
        sign != 0.
    });
    let latest = Arc::new(Mutex::new(None::<Turn>));
    let queue = latest.clone();
    let (wake, rx) = mpsc::sync_channel::<()>(1);
    let weak = app.as_weak();
    std::thread::spawn(move || {
        for () in rx {
            let Some(frame) = queue.lock().unwrap().take() else {
                continue;
            };
            if frame.cancel.load(Ordering::Relaxed) {
                continue;
            }
            let Some(spine) = frame.spine.as_ref() else {
                continue;
            };
            let mut rim = Vec::new();
            let view = if frame.manga {
                game_case::book(
                    &frame.cover,
                    spine,
                    frame.book_back.as_ref(),
                    frame.spread.as_ref(),
                    frame.rotation,
                    CASE_RESOLUTION,
                    frame.opening,
                )
            } else {
                game_case::pose(
                    &frame.cover,
                    spine,
                    frame.shell,
                    frame.rotation,
                    CASE_RESOLUTION,
                    frame.opening,
                    frame.inserts.get(),
                    Some(&mut rim),
                )
            };
            // A drag can start while only a small shelf preview is ready.
            // Measure the extra canvas against this frame's own resolution.
            let ratio = frame.cover.width() as f32 / frame.cover.height() as f32;
            let ratio = if frame.manga {
                ratio.clamp(0.18, 2.5)
            } else {
                ratio
            };
            let nominal = (CASE_RESOLUTION as f32 / ratio.max(1.)).max(8.) as u32;
            let scale = view.height() as f32 / nominal as f32;
            let region = disc.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if !frame.cancel.load(Ordering::Relaxed)
                    && app.get_work_dialog()
                    && !app.get_private_mode()
                    && !app.get_work_straight()
                {
                    *region.lock().unwrap() = rim;
                    let av = app.global::<crate::Av>();
                    av.set_frame(av.get_frame().wrapping_add(1));
                    app.set_work_turn_scale(scale);
                    app.set_work_turned(Image::from_rgba8(view));
                }
            });
        }
    });
    let weak = app.as_weak();
    app.on_turn_work(move |angle, opening, level| {
        let app = weak.unwrap();
        if !app.get_work_dialog() || app.get_private_mode() {
            latest.lock().unwrap().take();
            app.set_work_turned(Image::default());
            return;
        }
        let info = app.get_work_info();
        if app.get_work_straight() {
            // Keep the straight frame while the next angle is rendering. Clearing
            // it here flashed the initial three-quarter view when crossing zero.
            latest.lock().unwrap().take();
            app.set_work_turn_scale(1.);
            app.set_work_turned(info.straight);
            return;
        }
        if !matches!(info.kind.as_str(), "게임" | "AV" | "만화") {
            return;
        }
        let Some(cover) = info.cover.to_rgba8() else {
            return;
        };
        let data = state.borrow();
        *latest.lock().unwrap() = Some(Turn {
            rotation: game_case::Rotation::model(angle, opening, info.kind == "만화", level),
            cover,
            opening,
            inserts: data.inserts.clone(),
            manga: info.kind == "만화",
            book_back: info.book_back.to_rgba8().filter(|p| p.width() > 0),
            spread: info.spread.to_rgba8().filter(|p| p.width() > 0),
            shell: data.shell,
            spine: info
                .spine
                .to_rgba8()
                .filter(|p| p.width() > 0 && p.height() > 0),
            cancel: data.detail.clone(),
        });
        let _ = wake.try_send(());
    });
}

pub fn attach(app: &Trial, root: Option<PathBuf>, cache: Option<previews::Cache>) {
    let state = Rc::new(RefCell::new(State::default()));
    grouping::attach(app);
    bind_turn(app, state.clone());
    related::attach(app, state.clone(), root.clone());
    let weak = app.as_weak();
    let list = state.clone();
    app.global::<crate::Av>().on_film(move |id| {
        let app = weak.unwrap();
        if app.get_private_mode() || !app.get_works_open() || app.get_work_category() != 4 {
            return;
        }
        let data = list.borrow();
        let index = data
            .filtered
            .iter()
            .position(|&i| data.works[i].id == id.as_str());
        drop(data);
        // A cast member's filmography is independent of the shelf filter.
        app.global::<crate::Av>().set_behind(true);
        app.invoke_show_work(index.map_or(-1, |i| i as i32), id);
    });
    bookcase::attach(app, root.clone(), state.clone(), cache.clone());
    case_sound::attach(app, state.clone());
    let schedule = state.clone();
    let weak = app.as_weak();
    let live = root.is_some();
    app.on_collection_releases(move |index, period, kind| {
        let app = weak.unwrap();
        if index == -1 && app.get_works_open() && !app.get_private_mode() {
            let today = if live {
                chrono::Local::now().date_naive()
            } else {
                super::calendar::sample_date(0)
            };
            app.set_collection_today(today.to_string().into());
            app.set_release_rows(
                schedule
                    .borrow()
                    .dates
                    .list(today, today, index, period, &kind),
            );
        } else {
            app.set_release_rows(Default::default());
        }
    });
    let weak = app.as_weak();
    let list = state.clone();
    let path = root.clone();
    let background = cache
        .clone()
        .map(|cache| (cache, Arc::new(AtomicBool::new(false))));
    app.on_read_works(move || {
        let app = weak.unwrap();
        let mut data = list.borrow_mut();
        data.clear_rows();
        data.ticket.store(true, Ordering::Relaxed);
        data.ticket = Cancel::default();
        data.shelves.clear(&app);
        data.works.clear();
        data.dates = Default::default();
        app.set_work_rows(Default::default());
        app.set_active_works(Default::default());
        app.set_work_counts(Default::default());
        app.set_work_total(0);
        app.set_work_sections(Default::default());
        app.set_works_failed(false);
        app.set_works_loading(app.get_works_open() && !app.get_private_mode());
        if !app.get_works_loading() {
            return;
        }
        let ticket = data.ticket.clone();
        let background = background.clone();
        let root = path.clone();
        let weak = app.as_weak();
        let list = list.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send((
                read_catalog(root.as_deref(), true),
                Schedule::load(root.as_deref()),
            ));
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
                data.works = works.into_iter().map(Arc::new).collect();
                if let Some((cache, finished)) =
                    background.filter(|(_, done)| !done.load(Ordering::Relaxed))
                {
                    let items = data.works.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(750));
                        for work in items {
                            if ticket.load(Ordering::Relaxed) {
                                return;
                            }
                            cache.prepare(&work, &ticket, false);
                        }
                        if !ticket.load(Ordering::Relaxed) {
                            finished.store(true, Ordering::Relaxed);
                        }
                    });
                }
                app.set_collection_dates_failed(dates.is_err());
                data.dates = dates.unwrap_or_default();
                data.filter(&app);
                if app.get_work_dialog() {
                    let id = app.get_work_info().id;
                    let index = data
                        .filtered
                        .iter()
                        .position(|&i| data.works[i].id == id.as_str());
                    drop(data);
                    if !id.is_empty() {
                        app.set_chosen_volume(app.get_work_info().volume_index);
                        app.invoke_show_work(index.map_or(-1, |i| i as i32), id);
                    }
                }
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
    let thumbs = worker(app, root.clone(), false, cache.clone());
    app.on_work_range(move |start, end| {
        let app = weak.unwrap();
        if app.get_works_open() && !app.get_private_mode() {
            list.borrow_mut().range(&app, start, end, &thumbs);
        }
    });
    let weak = app.as_weak();
    let large = worker(app, root.clone(), true, cache.clone());
    let books = state.clone();
    let book_tx = large.clone();
    let book_app = app.as_weak();
    app.on_book_volume(move |index| {
        let app = book_app.unwrap();
        if !app.get_work_dialog()
            || app.get_private_mode()
            || app.get_work_cover_loading()
            || index < 0
            || index >= app.get_work_info().volume_count
        {
            return;
        }
        let mut data = books.borrow_mut();
        let Some(work) = data.current_book.clone() else {
            return;
        };
        data.detail.store(true, Ordering::Relaxed);
        data.detail = Cancel::default();
        app.set_work_cover_loading(true);
        app.set_work_turned(Image::default());
        let _ = book_tx.send(Job {
            surface: Surface::Model,
            work,
            volume: index as usize,
            index: 0,
            detail: None,
            cancel: data.detail.clone(),
        });
    });
    app.on_read_work(move |id| {
        let app = weak.unwrap();
        let mut data = state.borrow_mut();
        data.detail.store(true, Ordering::Relaxed);
        let av = app.global::<crate::Av>();
        related::clear(&av);
        if !app.get_work_dialog() || app.get_private_mode() || app.get_work_category() != 4 {
            data.linked_from.clear();
        }
        av.set_code(Default::default());
        av.set_work(Default::default());
        av.set_cast(Default::default());
        av.set_link_error(false);
        data.current_book = None;
        data.shelves.detail(&app, None);
        data.inserts = Default::default();
        app.set_work_turned(Image::default());
        app.set_work_info(Default::default());
        app.set_work_cover_loading(false);
        app.set_work_failed(false);
        if !app.get_work_dialog() || app.get_private_mode() {
            return;
        }
        let ticket = Cancel::default();
        data.detail = ticket.clone();
        let index = app.get_work_index();
        let av_target = if index < 0 && app.get_works_open() && app.get_work_category() == 4 {
            data.works
                .iter()
                .position(|w| w.kind == "AV" && w.id == id.as_str())
        } else {
            None
        };
        if index >= 0 || av_target.is_some() {
            let selected_index = av_target.or_else(|| data.filtered.get(index as usize).copied());
            if let Some(i) = selected_index {
                let work = data.works[i].clone();
                if work.kind == "AV" && app.get_work_category() == 4 {
                    av.set_work(work.id.as_str().into());
                    av.invoke_load();
                    #[cfg(feature = "home-account")]
                    if let Some((_, code)) = work.facts.iter().find(|(key, _)| key == "품번") {
                        if app_lib::av_disc_url(code).is_some() {
                            av.set_code(code.as_str().into());
                        }
                    }
                }
                data.select_work(&app, &work);
                present(
                    &app,
                    &work,
                    &data,
                    &data.dates,
                    &large,
                    cache.as_ref(),
                    ticket,
                );
            } else {
                app.set_work_failed(true);
            }
            return;
        }
        let weak = app.as_weak();
        let root = root.clone();
        let tx = large.clone();
        let cache = cache.clone();
        let selected = state.clone();
        let id = id.to_string();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let mut item = catalog(root.as_deref())
                .ok()
                .and_then(|all| all.into_iter().find(|w| w.id == id));
            if let (Some(path), Some(book)) = (root.as_deref(), item.as_mut()) {
                if book.kind == "만화" {
                    let _ = works::load_volumes(path, std::slice::from_mut(book));
                }
            }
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
                let work = Arc::new(work);
                selected.borrow_mut().select_work(&app, &work);
                present(
                    &app,
                    &work,
                    &selected.borrow(),
                    &dates.unwrap_or_default(),
                    &tx,
                    cache.as_ref(),
                    ticket,
                );
            } else {
                app.set_work_failed(true);
            }
        })
        .unwrap();
    });
}
