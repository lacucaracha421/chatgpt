//! The pilot never requests a video until the user chooses a Pick mode.
use super::{drop_preview, library, works, Trial};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::{
    cell::RefCell,
    fs::File,
    path::{Path, PathBuf},
    rc::Rc,
};

enum Choice {
    Catalog(
        library::manga_picks::Pick,
        Option<SharedPixelBuffer<Rgba8Pixel>>,
    ),
    Manga(
        String,
        String,
        String,
        Option<SharedPixelBuffer<Rgba8Pixel>>,
    ),
    Clip(String, String, File),
    Empty,
}

fn draw(
    root: Option<&Path>,
    mode: i32,
    seconds: i32,
    source: i32,
    recent: &[String],
) -> Result<Choice, String> {
    if mode == 0 {
        if let Some(root) = root {
            if let Some(mut pick) = library::manga_picks::draw(root, source, recent)? {
                let image = pick
                    .cover
                    .take()
                    .and_then(|bytes| works::decode_image(&bytes, 540, false));
                return Ok(Choice::Catalog(pick, image));
            }
        }
        if source != 0 {
            return Ok(Choice::Empty);
        }
        let books: Vec<_> = works::catalog(root)?
            .into_iter()
            .filter(|w| w.kind == "만화")
            .collect();
        let fresh: Vec<_> = books.iter().filter(|w| !recent.contains(&w.id)).collect();
        let seed = chrono::Local::now().timestamp_subsec_nanos() as usize;
        let book = if !fresh.is_empty() {
            fresh[seed % fresh.len()]
        } else if !books.is_empty() {
            &books[seed % books.len()]
        } else {
            return Ok(Choice::Empty);
        };
        return Ok(Choice::Manga(
            book.id.clone(),
            book.title.clone(),
            if book.subtitle.is_empty() {
                "만화".to_owned()
            } else {
                book.subtitle.clone()
            },
            works::decode(root, &book.id, 540),
        ));
    }
    let (id, path, file) = if let Some(root) = root {
        let Some(row) = library::picks::video(root, mode == 2, seconds, recent)? else {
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
}

pub fn attach(app: &Trial, root: Option<PathBuf>) {
    let session = Rc::new(RefCell::new(Session::default()));
    let weak = app.as_weak();
    app.on_choose_manga_source(move |source| {
        let app = weak.unwrap();
        if app.get_pick_mode() == 0 && !app.get_private_mode() && (0..=2).contains(&source) {
            app.set_manga_source(source);
            app.invoke_pick_next(0, 0);
        }
    });
    let weak = app.as_weak();
    app.on_pick_next(move |mode, seconds| {
        let app = weak.unwrap();
        let mut data = session.borrow_mut();
        data.epoch += 1;
        if let Some(_guard) = data.guard.take() {
            app.invoke_play_drop_video(Default::default());
        }
        app.set_pick_cover(Default::default());
        app.set_pick_id(Default::default());
        app.set_pick_title(Default::default());
        app.set_pick_detail(Default::default());
        app.set_pick_origin(Default::default());
        app.set_pick_info(Default::default());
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
        let recent = data.recent.clone();
        let root = root.clone();
        let weak = app.as_weak();
        let session = session.clone();
        app.set_pick_loading(true);
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(draw(root.as_deref(), mode, seconds, source, &recent));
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
            let id = match result {
                Ok(Ok(Choice::Catalog(pick, cover))) => {
                    app.set_pick_origin(pick.origin.into());
                    app.set_pick_title(pick.title.into());
                    app.set_pick_detail(pick.detail.into());
                    app.set_pick_info(pick.info.into());
                    if let Some(pixels) = cover {
                        app.set_pick_cover(Image::from_rgba8(pixels));
                    }
                    pick.key
                }
                Ok(Ok(Choice::Manga(id, title, detail, cover))) => {
                    app.set_pick_title(title.into());
                    app.set_pick_detail(detail.into());
                    if let Some(pixels) = cover {
                        app.set_pick_cover(Image::from_rgba8(pixels));
                    }
                    id
                }
                Ok(Ok(Choice::Clip(id, path, file))) => {
                    data.guard = Some(file);
                    app.invoke_play_drop_video(path.into());
                    id
                }
                Ok(Ok(Choice::Empty)) => {
                    app.set_pick_title(
                        if mode == 0 && source != 0 {
                            "이 목록에 저장된 망가가 없어요"
                        } else if mode == 0 {
                            "컬렉션에 만화가 없어요"
                        } else {
                            "선택한 길이에 맞는 영상이 없어요"
                        }
                        .into(),
                    );
                    return;
                }
                _ => {
                    app.set_pick_title("목록을 불러오지 못했어요".into());
                    return;
                }
            };
            app.set_pick_id(id.as_str().into());
            data.recent.retain(|previous| previous != &id);
            data.recent.push(id);
            if data.recent.len() > 40 {
                data.recent.remove(0);
            }
        })
        .unwrap();
    });
}
