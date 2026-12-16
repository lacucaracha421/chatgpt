//! The candidate sheet holds a single page of thumbnails. A separate count
//! describes just the active source filter, matching its gallery query.
use crate::{artist_data, home_notes::Editor, library, ArtistHub, Group, StyleImage, Trial};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
type Pixels = SharedPixelBuffer<Rgb8Pixel>;
type Writer = Rc<dyn Fn() -> Option<Arc<Editor>>>;
const PAGE: usize = 8;

struct State {
    root: PathBuf,
    writer: Writer,
    groups: RefCell<Vec<artist_data::StyleGroup>>,
    version: Cell<usize>,
    counts: Cell<usize>,
    preview: Cell<usize>,
}

fn active(app: &Trial) -> bool {
    app.get_area() == 1
        && !app.get_private_mode()
        && !app.get_safe_only()
        && artist_data::unknown(&app.get_group_id()).is_some()
        && app.get_current() < 0
}

fn image(root: &Path, id: &str, full: bool) -> Option<Pixels> {
    let item = library::refresh_gallery(root, id, false).ok().flatten()?;
    if item.duration_ms.is_some() {
        return None;
    }
    crate::loader::decode(None, &crate::layout::Images::catalog(vec![item]), 0, full).ok()
}

fn page_model(items: Vec<(String, String, Option<Pixels>)>, checked: bool) -> ModelRc<StyleImage> {
    ModelRc::new(VecModel::from(
        items
            .into_iter()
            .map(|(id, label, cover)| StyleImage {
                id: id.into(),
                score: label.into(),
                checked,
                cover: cover.map(Image::from_rgb8).unwrap_or_default(),
            })
            .collect::<Vec<_>>(),
    ))
}

fn advance(cell: &Cell<usize>) -> usize {
    let next = cell.get().wrapping_add(1);
    cell.set(next);
    next
}

impl State {
    fn clear(&self, app: &Trial) {
        advance(&self.version);
        advance(&self.preview);
        self.groups.take();
        let ui = app.global::<ArtistHub>();
        ui.set_style_images(Default::default());
        ui.set_style_refs(Default::default());
        ui.set_style_groups(Default::default());
        ui.set_style_preview(Default::default());
        ui.set_style_preview_id(Default::default());
        ui.set_style_confirm(false);
        ui.set_style_busy(false);
        ui.set_style_total(0);
        ui.set_style_selected(0);
    }
    fn load(self: &Rc<Self>, app: &Trial) {
        if !active(app) || app.get_loading() {
            return;
        }
        self.clear(app);
        let ui = app.global::<ArtistHub>();
        ui.set_dialog("styles".into());
        ui.set_problem(Default::default());
        ui.set_style_busy(true);
        let ticket = advance(&self.version);
        let path = self.root.clone();
        let (send, recv) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(artist_data::styles(&path, None));
        });
        let (weak, state) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let data = recv.await.unwrap_or(Err("추천을 불러오지 못했어요."));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<ArtistHub>();
            if state.version.get() != ticket || ui.get_dialog() != "styles" || !active(&app) {
                return;
            }
            ui.set_style_busy(false);
            match data {
                Err(msg) => ui.set_problem(msg.into()),
                Ok(groups) => {
                    let rows = groups
                        .iter()
                        .map(|g| Group {
                            id: g.artist.as_str().into(),
                            name: g.name.as_str().into(),
                            count: g.images.len() as i32,
                            ..Default::default()
                        })
                        .collect();
                    ui.set_style_total(groups.iter().map(|g| g.images.len() as i32).sum());
                    state.groups.replace(groups);
                    ui.set_style_groups(super::model(rows));
                    state.page(&app, 0, 0);
                }
            }
        })
        .unwrap();
    }
    fn page(self: &Rc<Self>, app: &Trial, index: i32, page: i32) {
        let ui = app.global::<ArtistHub>();
        if !active(app)
            || ui.get_dialog() != "styles"
            || ui.get_saving()
            || ui.get_style_confirm()
            || page < 0
        {
            return;
        }
        let groups = self.groups.borrow();
        let Some(group) = groups.get(index as usize) else {
            return;
        };
        let start = page as usize * PAGE;
        if start >= group.images.len() {
            return;
        }
        let images = group
            .images
            .iter()
            .skip(start)
            .take(PAGE)
            .cloned()
            .collect::<Vec<_>>();
        let artist = group.artist.clone();
        let ticket = advance(&self.version);
        advance(&self.preview);
        ui.set_style_busy(true);
        ui.set_style_preview_id(Default::default());
        ui.set_style_preview(Default::default());
        ui.set_style_index(index);
        ui.set_style_page(page);
        ui.set_style_images(Default::default());
        ui.set_style_refs(Default::default());
        ui.set_style_selected(0);
        ui.set_problem(Default::default());
        let path = self.root.clone();
        let (send, recv) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let refs = artist_data::style_references(&path, &artist)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| Some((id.clone(), String::new(), Some(image(&path, &id, false)?))))
                .collect::<Vec<_>>();
            let rows = images
                .into_iter()
                .map(|(id, score)| {
                    let cover = image(&path, &id, false);
                    (id, format!("{score:.2}"), cover)
                })
                .collect::<Vec<_>>();
            let _ = send.send((rows, refs));
        });
        let (weak, state) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let data = recv.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<ArtistHub>();
            if state.version.get() != ticket || ui.get_dialog() != "styles" || !active(&app) {
                return;
            }
            ui.set_style_busy(false);
            let Ok((rows, refs)) = data else {
                ui.set_problem("추천 이미지를 불러오지 못했어요.".into());
                return;
            };
            ui.set_style_selected(rows.len() as i32);
            ui.set_style_images(page_model(rows, true));
            ui.set_style_refs(page_model(refs, false));
        })
        .unwrap();
    }

    fn edit(self: &Rc<Self>, app: &Trial, op: &str) {
        let ui = app.global::<ArtistHub>();
        if !active(app)
            || !app.get_allow_asset_edit()
            || !ui.get_editable()
            || ui.get_dialog() != "styles"
            || ui.get_saving()
            || ui.get_style_busy()
            || app.get_loading()
            || !ui.get_style_preview_id().is_empty()
        {
            return;
        }
        if (op == "repost") != ui.get_style_confirm() {
            return;
        }
        let Some(group) = ui
            .get_style_groups()
            .row_data(ui.get_style_index() as usize)
        else {
            return;
        };
        let artist = group.id.to_string();
        let ids = ui
            .get_style_images()
            .iter()
            .filter(|r| r.checked)
            .map(|r| r.id.to_string())
            .collect::<Vec<_>>();
        if ids.is_empty() && op != "repost" {
            return;
        }
        let op = op.to_owned();
        let path = self.root.clone();
        let writer = (self.writer)();
        let ticket = advance(&self.version);
        ui.set_saving(true);
        ui.set_problem(Default::default());
        let (send, recv) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(artist_data::resolve_style(
                &path, writer, &artist, &ids, &op,
            ));
        });
        let (weak, state) = (app.as_weak(), self.clone());
        slint::spawn_local(async move {
            let result = recv.await.unwrap_or(Err("추천을 저장하지 못했어요."));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<ArtistHub>();
            ui.set_saving(false);
            ui.set_style_confirm(false);
            let open = state.version.get() == ticket && ui.get_dialog() == "styles" && active(&app);
            if let Err(msg) = result {
                if open {
                    ui.set_problem(msg.into());
                }
                return;
            }
            if open {
                state.load(&app);
            }
            app.invoke_request_counts();
            if !active(&app) || app.get_loading() {
                app.set_pending_refresh(true);
            } else {
                app.invoke_reload_assets();
            }
        })
        .unwrap();
    }
}

pub(super) fn attach(app: &Trial, root: Option<PathBuf>, writer: Writer) {
    let Some(root) = root else {
        return;
    };
    let state = Rc::new(State {
        root,
        writer,
        groups: Default::default(),
        version: Cell::new(0),
        counts: Cell::new(0),
        preview: Cell::new(0),
    });
    let ui = app.global::<ArtistHub>();
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_style_count_refresh(move || {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        let ticket = advance(&s.counts);
        ui.set_style_count(0);
        if !active(&app) || !ui.get_details() {
            return;
        }
        let Some(scope) = artist_data::unknown(&app.get_group_id()).map(str::to_owned) else {
            return;
        };
        let path = s.root.clone();
        let (send, recv) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let count = artist_data::styles(&path, Some(&scope))
                .map(|v| v.iter().map(|g| g.images.len() as i32).sum::<i32>());
            let _ = send.send(count);
        });
        let (weak, state) = (app.as_weak(), s.clone());
        slint::spawn_local(async move {
            let Ok(Ok(count)) = recv.await else {
                return;
            };
            let Some(app) = weak.upgrade() else {
                return;
            };
            if state.counts.get() == ticket && active(&app) {
                app.global::<ArtistHub>().set_style_count(count);
            }
        })
        .unwrap();
    });
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_open_styles(move || {
        let app = weak.unwrap();
        if !app.global::<ArtistHub>().get_saving() {
            s.load(&app);
        }
    });
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_clear_styles(move || s.clear(&weak.unwrap()));
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_style_move(move |i, page| s.page(&weak.unwrap(), i, page));
    let (weak, s) = (app.as_weak(), state.clone());
    ui.on_style_resolve(move |op| s.edit(&weak.unwrap(), &op));
    let weak = app.as_weak();
    ui.on_style_toggle(move |i| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        if !active(&app) || ui.get_saving() || ui.get_style_busy() || ui.get_style_confirm() {
            return;
        }
        let model = ui.get_style_images();
        let all = ui.get_style_selected() as usize != model.row_count();
        let mut selected = 0;
        for (n, mut row) in model.iter().enumerate() {
            if i < 0 || n == i as usize {
                row.checked = if i < 0 { all } else { !row.checked };
                model.set_row_data(n, row.clone());
            }
            selected += i32::from(row.checked);
        }
        ui.set_style_selected(selected);
    });
    let weak = app.as_weak();
    ui.on_style_step(move |step| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        let current = ui.get_style_preview_id();
        if current.is_empty() || !active(&app) {
            return;
        }
        for model in [ui.get_style_images(), ui.get_style_refs()] {
            if let Some(index) = model.iter().position(|row| row.id == current) {
                if let Some(next) = model.row_data((index as i32 + step) as usize) {
                    ui.invoke_style_view(next.id);
                }
                return;
            }
        }
    });
    let weak = app.as_weak();
    ui.on_style_view(move |id| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        let ticket = advance(&state.preview);
        ui.set_style_preview_id(Default::default());
        ui.set_style_preview(Default::default());
        if !active(&app)
            || id.is_empty()
            || ui.get_dialog() != "styles"
            || ui.get_style_confirm()
            || ui.get_saving()
        {
            return;
        }
        if !ui
            .get_style_images()
            .iter()
            .chain(ui.get_style_refs().iter())
            .any(|r| r.id == id)
        {
            return;
        }
        ui.set_style_preview_id(id.clone());
        ui.set_problem(Default::default());
        let path = state.root.clone();
        let (send, recv) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = send.send(image(&path, &id, true));
        });
        let (weak, s) = (app.as_weak(), state.clone());
        slint::spawn_local(async move {
            let data = recv.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<ArtistHub>();
            if !active(&app) || ui.get_dialog() != "styles" || s.preview.get() != ticket {
                return;
            }
            if let Ok(Some(rgb)) = data {
                ui.set_style_preview(Image::from_rgb8(rgb));
            } else {
                ui.set_style_preview_id(Default::default());
                ui.set_problem("원본을 열지 못했어요.".into());
            }
        })
        .unwrap();
    });
}
