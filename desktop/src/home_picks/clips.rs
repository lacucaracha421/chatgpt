//! The application owns one playback route. Keep file guards only for the
//! visible suggestions; resolve history by ID against the current library.
use super::{Session, SLOTS};
use crate::{library, drop_preview, works, Trial, Clips, ClipTile};
use slint::{ComponentHandle, Model, Image, ModelRc, VecModel, Rgba8Pixel, SharedPixelBuffer};
use std::{
    cell::RefCell,
    fs::File,
    path::{Path, PathBuf},
    rc::Rc,
};

type Shared = Rc<RefCell<Session>>;
struct Clip {
    id: String,
    path: String,
    _guard: File,
    title: String,
    liked: bool,
    ms: i32,
    poster: Option<SharedPixelBuffer<Rgba8Pixel>>,
}
#[derive(Default)]
pub(super) struct Strip {
    mode: i32,
    threshold: i32,
    folders: Vec<String>,
    visible: Vec<Clip>,
    history: Vec<String>,
    position: usize,
    pub(super) excluded: Vec<String>,
    filter: i32,
}

impl Strip {
    pub(super) fn clear(&mut self, app: &Trial) {
        if !self.visible.is_empty() {
            app.invoke_play_drop_video(Default::default());
        }
        let excluded = std::mem::take(&mut self.excluded);
        *self = Self {
            excluded,
            ..Self::default()
        };
        let ui = app.global::<Clips>();
        ui.set_rows(Default::default());
        ui.set_before(false);
        ui.set_index(-1);
        ui.set_notice(Default::default());
        ui.set_removed(0);
        ui.set_viewing(false);
        ui.set_opening(false);
    }
    fn render(&self, app: &Trial) {
        let ui = app.global::<Clips>();
        let rows = self
            .visible
            .iter()
            .map(|v| ClipTile {
                id: v.id.as_str().into(),
                title: v.title.as_str().into(),
                duration: v.ms,
                liked: v.liked,
                preview: v.poster.clone().map(Image::from_rgba8).unwrap_or_default(),
            })
            .collect::<Vec<_>>();
        ui.set_rows(ModelRc::new(VecModel::from(rows)));
        ui.set_before(self.position > 0);
        ui.set_removed(self.excluded.len() as i32);
    }
    fn play(&self, app: &Trial, index: usize) {
        let Some(clip) = self.visible.get(index) else {
            return;
        };
        let ui = app.global::<Clips>();
        let sound = app.get_sound_on();
        ui.set_index(index as i32);
        app.set_pick_id(clip.id.as_str().into());
        app.invoke_play_drop_video(clip.path.as_str().into());
        if sound {
            app.set_sound_on(true);
        }
    }
}
pub(super) enum Request {
    Next,
    Previous,
    Replace(usize, bool),
    Reset,
}

fn read_clip(
    root: Option<&Path>,
    id: String,
    path: PathBuf,
    guard: File,
    safe: bool,
    writable: bool,
) -> Option<Clip> {
    let path = drop_preview::video_path(&path)?;
    #[cfg(feature = "home-account")]
    if let (Some(root), Some(key)) = (root, id.strip_prefix("archive:")) {
        if safe {
            return None;
        }
        let (title, liked, ms) = super::archive::info(root, key)?;
        let poster = writable
            .then(|| {
                app_lib::archive::load_or_generate_thumbnail(root, key)
                    .ok()
                    .and_then(|data| works::decode_image(&data, 640, false))
            })
            .flatten();
        return Some(Clip {
            id,
            path,
            _guard: guard,
            title,
            liked,
            ms,
            poster,
        });
    }
    let (title, liked, ms, poster) = if let Some(root) = root {
        let item = library::refresh_gallery(root, &id, safe).ok()??;
        let poster = item
            .bytes(false)
            .ok()
            .and_then(|data| works::decode_image(&data, 640, false));
        (
            item.title,
            item.favorite,
            item.duration_ms?.min(i32::MAX as u64) as i32,
            poster,
        )
    } else {
        (
            format!("예시 영상 {}", id.trim_start_matches("sample")),
            false,
            0,
            works::decode(None, &id, 320),
        )
    };
    Some(Clip {
        id,
        path,
        _guard: guard,
        liked,
        title,
        ms,
        poster,
    })
}

fn load(
    root: Option<&Path>,
    short: bool,
    threshold: i32,
    folders: &[String],
    recent: &[String],
    excluded: &[String],
    count: usize,
    history: Option<&str>,
    safe: bool,
    filter: i32,
    writable: bool,
) -> Result<Vec<Clip>, String> {
    if let Some(root) = root {
        let mut items = if filter == 2 || history.is_some_and(|id| id.starts_with("archive:")) {
            Vec::new()
        } else if let Some(id) = history {
            let Some((path, file)) =
                library::refresh_gallery(root, id, safe)?.and_then(|item| item.video_file())
            else {
                return Ok(vec![]);
            };
            vec![(id.to_owned(), path, file)]
        } else {
            library::picks::choices(root, short, threshold, recent, folders, excluded, count)?
        };
        #[cfg(feature = "home-account")]
        if filter != 1 && !safe && history.is_none_or(|id| id.starts_with("archive:")) {
            let archive = super::archive::choices(
                root, short, threshold, recent, folders, excluded, count, history, writable,
            )?;
            // Rotate preferred sources, and place recent results after fresh items.
            let archive_first = recent.last().is_none_or(|id| !id.starts_with("archive:"));
            for (i, item) in archive.into_iter().enumerate() {
                items.insert((2 * i + usize::from(!archive_first)).min(items.len()), item);
            }
            items.sort_by_key(|(id, _, _)| (recent.last() == Some(id), recent.contains(id)));
        }
        return Ok(items
            .into_iter()
            .take(count)
            .filter_map(|(id, path, file)| read_clip(Some(root), id, path, file, safe, writable))
            .collect());
    }
    let path = std::env::current_exe()
        .and_then(|exe| exe.with_file_name("gallery-clip.mp4").canonicalize())
        .map_err(|_| String::new())?;
    let options = if let Some(id) = history {
        vec![id.to_owned()]
    } else {
        let mut all: Vec<_> = (1..=6)
            .map(|i| format!("sample{i}"))
            .filter(|id| !excluded.contains(id))
            .collect();
        all.sort_by_key(|id| (recent.last() == Some(id), recent.contains(id)));
        all
    };
    Ok(options
        .into_iter()
        .take(count)
        .filter_map(|id| {
            read_clip(
                None,
                id,
                path.clone(),
                File::open(&path).ok()?,
                false,
                false,
            )
        })
        .collect())
}

pub(super) fn draw(
    app: &Trial,
    session: &Shared,
    root: Option<PathBuf>,
    mode: i32,
    seconds: i32,
    request: Request,
) {
    if app.get_private_mode()
        || !app.get_home_open()
        || app.get_pick_mode() != mode
        || !(1..=2).contains(&mode)
    {
        return;
    }
    let mut s = session.borrow_mut();
    let ui = app.global::<Clips>();
    if !app.get_can_play_drop() {
        app.set_pick_title("이 환경에서는 동영상 재생 미지원".into());
        app.set_pick_loading(false);
        return;
    }
    let folders = s.folders.clone();
    let filter = s.filters[(mode - 1) as usize];
    let writable = app.get_allow_asset_edit();
    let recent = s.recent.clone();
    s.epoch += 1;
    let epoch = s.epoch;
    let strip = &mut s.clips;
    if strip.mode != mode
        || strip.threshold != seconds
        || strip.filter != filter
        || folders != strip.folders
        || matches!(request, Request::Reset)
    {
        if matches!(request, Request::Reset) {
            strip.excluded.clear();
        }
        strip.clear(app);
        strip.filter = filter;
        strip.mode = mode;
        strip.threshold = seconds;
        strip.folders = folders.clone();
    }
    let mut excluded = strip.excluded.clone();
    let short = mode == 2;
    let mut target = None;
    let mut cursor = None;
    match request {
        Request::Previous if short && strip.position > 0 => cursor = Some(strip.position - 1),
        Request::Previous => return,
        Request::Next if short && strip.position + 1 < strip.history.len() => {
            cursor = Some(strip.position + 1)
        }
        Request::Replace(i, hide) => {
            let Some(item) = strip.visible.get(i) else {
                return;
            };
            if hide && !strip.excluded.contains(&item.id) {
                strip.excluded.push(item.id.clone());
                excluded.push(item.id.clone());
                strip.history.retain(|id| id != &item.id);
                strip.position = strip.history.len().saturating_sub(1);
            }
            excluded.extend(strip.visible.iter().map(|v| v.id.clone()));
            if !short {
                target = Some((i, hide));
            }
        }
        _ => {}
    }
    let history = cursor.and_then(|i| strip.history.get(i).cloned());
    if matches!(request, Request::Reset | Request::Replace(_, true)) {
        s.save(app);
    }
    let count = if short || target.is_some() { 1 } else { SLOTS };
    let safe = app.get_safe_only();
    app.set_pick_loading(true);
    app.set_pick_title(Default::default());
    ui.set_notice(Default::default());
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(load(
            root.as_deref(),
            short,
            seconds,
            &folders,
            &recent,
            &excluded,
            count,
            history.as_deref(),
            safe,
            filter,
            writable,
        ));
    });
    let (weak, session) = (app.as_weak(), session.clone());
    slint::spawn_local(async move {
        let result = rx.await;
        let Some(app) = weak.upgrade() else { return };
        let mut s = session.borrow_mut();
        if epoch != s.epoch
            || !app.get_home_open()
            || app.get_private_mode()
            || app.get_pick_mode() != mode
        {
            return;
        }
        let ui = app.global::<Clips>();
        app.set_pick_loading(false);
        if safe != app.get_safe_only() {
            s.clips.clear(&app);
            return;
        }
        let Ok(Ok(mut items)) = result else {
            ui.set_notice("영상 불러오기 실패".into());
            app.set_pick_title("영상 불러오기 실패".into());
            return;
        };
        for item in &items {
            s.remember(item.id.clone());
        }
        let strip = &mut s.clips;
        if let Some(missing) = cursor.filter(|_| items.is_empty()) {
            strip.history.remove(missing);
            if missing < strip.position {
                strip.position -= 1;
            }
            ui.set_before(strip.position > 0);
            ui.set_notice("이 영상은 더 이상 열 수 없습니다.".into());
            return;
        }
        if !strip.visible.is_empty() {
            app.invoke_play_drop_video(Default::default());
        }
        ui.set_index(-1);
        app.set_pick_id(Default::default());
        if let Some((i, hide)) = target {
            if let Some(new) = items.pop() {
                strip.visible[i] = new;
            } else if hide {
                strip.visible.remove(i);
            } else {
                ui.set_notice("교체할 다른 영상 없음".into());
            }
        } else {
            strip.visible = items;
        }
        if short {
            if let Some(i) = cursor {
                strip.position = i;
            } else if let Some(item) = strip.visible.first() {
                if strip.history.last() != Some(&item.id) {
                    strip.history.push(item.id.clone());
                }
                if strip.history.len() > 80 {
                    strip.history.remove(0);
                }
                strip.position = strip.history.len().saturating_sub(1);
            }
        }
        strip.render(&app);
        if strip.visible.is_empty() {
            app.set_pick_title("선택한 폴더와 길이에 맞는 영상 없음".into());
        } else if short {
            strip.play(&app, 0);
        }
    })
    .unwrap();
}

pub(super) fn attach(app: &Trial, root: Option<PathBuf>, session: Shared) {
    let (weak, s) = (app.as_weak(), session.clone());
    app.global::<Clips>().on_liked(move |id, liked| {
        let app = weak.unwrap();
        let mut state = s.borrow_mut();
        if let Some(row) = state.clips.visible.iter_mut().find(|v| v.id == id.as_str()) {
            row.liked = liked;
            state.clips.render(&app);
        }
    });
    let weak = app.as_weak();
    app.global::<Clips>().on_act(move |op, number| {
        let app = weak.unwrap();
        let ui = app.global::<Clips>();
        if app.get_private_mode()
            || !app.get_home_open()
            || app.get_pick_loading()
            || app.get_pick_mode() < 1
            || app.get_sources_open()
        {
            return;
        }
        let i = number as usize;
        let mut state = session.borrow_mut();
        let strip = &mut state.clips;
        match op.as_str() {
            "previous" | "replace" | "exclude" | "reset" => {
                let req = match op.as_str() {
                    "previous" => Request::Previous,
                    "reset" => Request::Reset,
                    _ => Request::Replace(i, op == "exclude"),
                };
                let (mode, seconds) = (strip.mode, strip.threshold);
                drop(state);
                draw(&app, &session, root.clone(), mode, seconds, req);
            }
            "preview" | "return" => {
                if strip.visible.get(i).is_none() {
                    return;
                }
                if op == "preview" && ui.get_index() == number {
                    app.set_paused(false);
                    return;
                }
                strip.play(&app, i);
            }
            "pause" if ui.get_index() == number && strip.mode == 1 => app.set_paused(true),
            "viewer" => {
                let Some(row) = strip.visible.get(i) else {
                    return;
                };
                if !app.get_library() || row.id.starts_with("archive:") {
                    strip.play(&app, i);
                    app.global::<crate::VideoControls>().invoke_expand(true);
                    return;
                }
                ui.set_index(number);
                ui.invoke_view_asset(row.id.as_str().into());
            }
            "like" => {
                let Some(row) = ui.get_rows().row_data(i) else {
                    return;
                };
                if ui.get_saving() {
                    return;
                }
                #[cfg(feature = "home-account")]
                if let (Some(base), Some(id)) = (root.clone(), row.id.strip_prefix("archive:")) {
                    if !app.get_allow_asset_edit() || app.get_safe_only() {
                        return;
                    }
                    let id = id.to_owned();
                    let weak = app.as_weak();
                    ui.set_saving(true);
                    let (tx, rx) = futures_channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(super::archive::like(&base, &id, !row.liked));
                    });
                    slint::spawn_local(async move {
                        let ok = matches!(rx.await, Ok(Ok(())));
                        if let Some(app) = weak.upgrade() {
                            let ui = app.global::<Clips>();
                            ui.set_saving(false);
                            if ok {
                                ui.invoke_liked(row.id, !row.liked);
                            } else {
                                ui.set_notice("서고 즐겨찾기 저장 실패".into());
                            }
                        }
                    })
                    .unwrap();
                    return;
                }
                if app.get_library() {
                    if app.get_allow_asset_edit() {
                        ui.invoke_like(row.id, !row.liked);
                    }
                } else {
                    strip.visible[i].liked = !row.liked;
                    strip.render(&app);
                }
            }
            _ => {}
        }
    });
}

#[cfg(feature = "home-account")]
pub(crate) fn bind_likes(app: &Trial, library: Rc<crate::asset_actions::Library>) {
    let weak = app.as_weak();
    app.global::<Clips>().on_like(move |id, liked| {
        let app = weak.unwrap();
        let ui = app.global::<Clips>();
        if !app.get_allow_asset_edit()
            || !app.get_home_open()
            || app.get_private_mode()
            || app.get_pick_mode() < 1
            || ui.get_saving()
            || !ui.get_rows().iter().any(|r| r.id == id && r.liked != liked)
        {
            return;
        }
        ui.set_saving(true);
        let target = id.to_string();
        library.write(
            &app,
            move |editor| {
                editor
                    .inner
                    .manage_assets(if liked { "like" } else { "unlike" }, &[target], "")
            },
            move |app, result| {
                let ui = app.global::<Clips>();
                ui.set_saving(false);
                if result.is_ok() {
                    ui.invoke_liked(id, liked);
                    app.invoke_request_counts();
                    app.set_pending_refresh(true);
                } else if app.get_home_open() && app.get_pick_mode() > 0 && !app.get_private_mode()
                {
                    ui.set_notice("좋아요 저장 실패".into());
                }
            },
        );
    });
}

pub(crate) fn bind_viewer(app: &Trial, root: PathBuf, queue: crate::related::Group) {
    let weak = app.as_weak();
    app.global::<Clips>().on_view_asset(move |id| {
        let app = weak.unwrap();
        let ui = app.global::<Clips>();
        if !app.get_home_open()
            || app.get_pick_mode() < 1
            || app.get_private_mode()
            || app.get_loading()
            || ui.get_opening()
            || app.get_post_mode()
        {
            return;
        }
        ui.set_opening(true);
        let safe = app.get_safe_only();
        let (tx, rx) = futures_channel::oneshot::channel();
        let (root, weak, queue) = (root.clone(), weak.clone(), queue.clone());
        let key = id.to_string();
        std::thread::spawn(move || {
            let _ = tx.send(library::refresh_gallery(&root, &key, safe).ok().flatten());
        });
        slint::spawn_local(async move {
            let result = rx.await.ok().flatten();
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<Clips>();
            ui.set_opening(false);
            if !app.get_home_open()
                || app.get_private_mode()
                || app.get_pick_mode() < 1
                || app.get_loading()
                || app.get_post_mode()
                || app.get_safe_only() != safe
                || app.get_sources_open()
                || !ui
                    .get_rows()
                    .row_data(ui.get_index() as usize)
                    .is_some_and(|r| r.id == id)
            {
                return;
            }
            let Some(item) = result.filter(|item| item.video_file().is_some()) else {
                ui.set_notice("원본 영상을 열 수 없습니다.".into());
                return;
            };
            app.set_siblings(ModelRc::new(VecModel::from(vec![crate::PostImage {
                title: item.title.as_str().into(),
                active: true,
                ..Default::default()
            }])));
            queue.replace(Some(crate::layout::Images::catalog(vec![item])));
            app.invoke_view_clip();
        })
        .unwrap();
    });
}
