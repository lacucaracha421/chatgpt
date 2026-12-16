//! Artist rediscovery uses the same local dates, view history and scoped
//! assets as desktop. Reuse the temporary viewer without moving the gallery.
use crate::{
    home_notes::Editor,
    layout::Images,
    library::{self, Item},
    ArtistHub, Group, PostImage, StyleImage, Trial,
};
use slint::{
    ComponentHandle, Image, Model, ModelRc, ModelTracker, Rgb8Pixel, SharedPixelBuffer, VecModel,
};
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

type Writer = Rc<dyn Fn() -> Option<Arc<Editor>>>;
type Photos = Vec<(Item, Option<SharedPixelBuffer<Rgb8Pixel>>)>;

struct Strip {
    rows: Vec<StyleImage>,
    items: Vec<Item>,
    session: Cell<i32>,
}
impl Model for Strip {
    type Data = StyleImage;
    fn row_count(&self) -> usize {
        self.rows.len()
    }
    fn row_data(&self, i: usize) -> Option<Self::Data> {
        self.rows.get(i).cloned()
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
fn model(photos: Photos) -> ModelRc<StyleImage> {
    let (items, rows) = photos
        .into_iter()
        .map(|(item, cover)| {
            let row = StyleImage {
                id: item.id.as_str().into(),
                cover: cover.map(Image::from_rgb8).unwrap_or_default(),
                ..Default::default()
            };
            (item, row)
        })
        .unzip();
    ModelRc::new(Strip {
        items,
        rows,
        session: Cell::new(-1),
    })
}

fn active(app: &Trial) -> bool {
    app.get_area() == 1 && !app.get_private_mode() && !app.get_safe_only()
}

pub fn bind(app: &Trial) -> crate::related::Group {
    let queue = crate::related::Group::default();
    let pending = queue.clone();
    let weak = app.as_weak();
    app.global::<ArtistHub>().on_revisit(move |anniversary, i| {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        if !active(&app)
            || app.get_current() >= 0
            || app.get_loading()
            || app.get_overview_open()
            || app.get_post_mode()
            || ui.get_saving()
            || !ui.get_dialog().is_empty()
            || ui.get_selected().id != app.get_group_id()
        {
            return;
        }
        let rows = if anniversary {
            ui.get_anniversary()
        } else {
            ui.get_unseen()
        };
        let Some(strip) = rows.as_any().downcast_ref::<Strip>() else {
            return;
        };
        if i as usize >= strip.items.len() {
            return;
        }
        app.invoke_cancel_peek();
        app.set_siblings(ModelRc::new(VecModel::from(
            strip
                .rows
                .iter()
                .zip(&strip.items)
                .map(|(row, item)| PostImage {
                    title: item.title.as_str().into(),
                    cover: row.cover.clone(),
                    active: false,
                })
                .collect::<Vec<_>>(),
        )));
        pending.replace(Some(Images::catalog(strip.items.clone())));
        // Each temporary viewer source increments the gallery session once.
        strip.session.set(app.get_session() + 1);
        app.invoke_open_reference(i);
    });
    queue
}

#[cfg(feature = "home-account")]
fn read(root: &Path, id: &str, valid: impl Fn() -> bool) -> Option<[(String, Photos); 2]> {
    let now = chrono::Local::now();
    let detail = {
        let (db, _guards) = library::account_connection(root)?;
        app_lib::library::artist_native::profile(
            &db,
            id,
            &now.date_naive().to_string(),
            now.offset().local_minus_utc() / 60,
        )
        .ok()?
    };
    let mut groups: [(String, Photos); 2] = Default::default();
    for (dest, source) in std::iter::zip(&mut groups, [detail.on_this_day, detail.long_unseen]) {
        let Some(data) = source else {
            continue;
        };
        let label = if let Some(years) = data.years_ago {
            format!(
                "{years}년 전 오늘   ·   {}   ·   {}장 저장",
                data.local_date.unwrap_or_default().replace('-', "."),
                data.total
            )
        } else {
            format!("오래 안 본 작품   ·   1년 넘게 열지 않은 {}장", data.total)
        };
        let mut photos = Vec::new();
        for id in data.asset_ids {
            if !valid() {
                return None;
            }
            let Ok(Some(item)) = library::refresh_gallery(root, &id, false) else {
                continue;
            };
            let cover =
                crate::loader::decode(None, &Images::catalog(vec![item.clone()]), 0, false).ok();
            photos.push((item, cover));
        }
        if !photos.is_empty() {
            *dest = (label, photos);
        }
    }
    Some(groups)
}

#[derive(Default)]
struct Folders {
    query: String,
    rows: Option<Vec<Group>>,
    changed: bool,
    request: usize,
}

impl Folders {
    fn filter(&self, ui: &ArtistHub) {
        let Some(rows) = self.rows.as_ref() else {
            return;
        };
        let matches = rows
            .iter()
            .filter(|r| r.hidden || r.name.to_lowercase().contains(self.query.as_str()))
            .take(100 + rows.iter().take_while(|r| r.hidden).count())
            .cloned()
            .collect::<Vec<_>>();
        ui.set_exclusions(ModelRc::new(VecModel::from(matches)));
    }
}

#[cfg(feature = "home-account")]
fn load_folders(
    app: &Trial,
    root: PathBuf,
    writer: Option<Arc<Editor>>,
    state: Rc<RefCell<Folders>>,
    toggle: Option<(String, bool)>,
) {
    let ui = app.global::<ArtistHub>();
    let edit = toggle.is_some();
    let request = {
        let mut st = state.borrow_mut();
        st.request += 1;
        st.request
    };
    ui.set_problem(Default::default());
    ui.set_exclusion_busy(true);
    if edit {
        ui.set_saving(true);
    }
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let mut changed = false;
        let result = crate::asset_actions::editing::editor(Some(root), writer).and_then(|editor| {
            if let Some((id, exclude)) = toggle {
                editor.inner.set_artist_folder_excluded(&id, exclude)?;
                changed = true;
            }
            editor.inner.artist_folders().map(|rows| {
                rows.into_iter()
                    .map(|r| (r.id, r.path, r.count, r.excluded, r.inherited))
                    .collect::<Vec<_>>()
            })
        });
        let _ = tx.send((result, changed));
    });
    let weak = app.as_weak();
    slint::spawn_local(async move {
        let (result, changed) = rx
            .await
            .unwrap_or((Err("폴더를 불러오지 못했어요."), false));
        let Some(app) = weak.upgrade() else {
            return;
        };
        let ui = app.global::<ArtistHub>();
        if edit {
            ui.set_saving(false);
        }
        let mut st = state.borrow_mut();
        if request != st.request || !active(&app) || ui.get_dialog() != "exclusions" {
            if changed {
                app.set_pending_refresh(true);
            }
            return;
        }
        st.changed |= changed;
        ui.set_exclusion_busy(false);
        match result {
            Ok(rows) => {
                st.rows = Some(
                    rows.into_iter()
                        .map(|(id, name, count, excluded, inherited)| Group {
                            id: id.into(),
                            name: name.into(),
                            count: count as i32,
                            hidden: excluded,
                            pinned: excluded || inherited,
                            subtitle: if inherited && !excluded {
                                "상위 폴더에서 제외".into()
                            } else {
                                Default::default()
                            },
                            ..Default::default()
                        })
                        .collect(),
                );
                st.filter(&ui);
            }
            Err(e) => {
                ui.set_problem(e.into());
                if changed {
                    st.rows = None;
                    ui.set_exclusions(Default::default());
                }
            }
        }
    })
    .unwrap();
}

pub fn attach(app: &Trial, root: Option<PathBuf>, writer: Writer) {
    #[cfg(not(feature = "home-account"))]
    let _ = (app, root, writer);
    #[cfg(feature = "home-account")]
    {
        let Some(root) = root else {
            return;
        };
        let ui = app.global::<ArtistHub>();
        let generation = Arc::new(AtomicUsize::new(0));
        let (weak, path) = (app.as_weak(), root.clone());
        ui.on_rediscover(move |id| {
            let app = weak.unwrap();
            let ui = app.global::<ArtistHub>();
            let ticket = generation.fetch_add(1, Ordering::Relaxed) + 1;
            ui.set_anniversary(Default::default());
            ui.set_unseen(Default::default());
            ui.set_anniversary_label(Default::default());
            ui.set_unseen_label(Default::default());
            if id.is_empty() || !active(&app) || !ui.get_details() || id != app.get_group_id() {
                return;
            }
            let (path, weak, id, stamp) = (
                path.clone(),
                app.as_weak(),
                id.to_string(),
                generation.clone(),
            );
            std::thread::spawn(move || {
                let Some([(a, first), (b, second)]) =
                    read(&path, &id, || stamp.load(Ordering::Relaxed) == ticket)
                else {
                    return;
                };
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if !active(&app)
                        || stamp.load(Ordering::Relaxed) != ticket
                        || app.get_group_id().as_str() != id
                    {
                        return;
                    }
                    let ui = app.global::<ArtistHub>();
                    ui.set_anniversary_label(a.into());
                    ui.set_unseen_label(b.into());
                    ui.set_anniversary(model(first));
                    ui.set_unseen(model(second));
                });
            });
        });
        let (weak, path, editor) = (app.as_weak(), root.clone(), writer.clone());
        ui.on_revisit_loaded(move |index| {
            let app = weak.unwrap();
            if !active(&app)
                || !app.get_post_mode()
                || !app.get_allow_asset_edit()
                || index != app.get_current()
            {
                return;
            }
            let ui = app.global::<ArtistHub>();
            for rows in [ui.get_anniversary(), ui.get_unseen()] {
                let Some(strip) = rows.as_any().downcast_ref::<Strip>() else {
                    continue;
                };
                if strip.session.get() != app.get_session() {
                    continue;
                }
                let Some(item) = strip.items.get(index as usize) else {
                    continue;
                };
                let (id, path, writer) = (item.id.clone(), path.clone(), editor());
                std::thread::spawn(move || {
                    if let Ok(e) = crate::asset_actions::editing::editor(Some(path), writer) {
                        let _ = e.inner.record_rediscovery_opened(&id);
                    }
                });
                break;
            }
        });
        let state = Rc::new(RefCell::new(Folders::default()));
        let (weak, path, editor, folders) =
            (app.as_weak(), root.clone(), writer.clone(), state.clone());
        ui.on_exclusion_list(move |query| {
            let app = weak.unwrap();
            let ui = app.global::<ArtistHub>();
            if !active(&app) || !ui.get_editable() || ui.get_dialog() != "exclusions" {
                return;
            }
            let mut st = folders.borrow_mut();
            st.query = query.trim().to_lowercase();
            if st.rows.is_some() {
                st.filter(&ui);
                return;
            }
            drop(st);
            if !ui.get_exclusion_busy() {
                load_folders(&app, path.clone(), editor(), folders.clone(), None);
            }
        });
        let (weak, folders) = (app.as_weak(), state.clone());
        ui.on_exclusion_toggle(move |id| {
            let app = weak.unwrap();
            let ui = app.global::<ArtistHub>();
            if !active(&app)
                || !app.get_allow_asset_edit()
                || !ui.get_editable()
                || ui.get_dialog() != "exclusions"
                || ui.get_saving()
                || ui.get_exclusion_busy()
            {
                return;
            }
            let Some(row) = ui.get_exclusions().iter().find(|r| r.id == id) else {
                return;
            };
            load_folders(
                &app,
                root.clone(),
                writer(),
                folders.clone(),
                Some((id.to_string(), !row.hidden)),
            );
        });
        let weak = app.as_weak();
        ui.on_exclusion_close(move || {
            let app = weak.unwrap();
            let ui = app.global::<ArtistHub>();
            let mut st = state.borrow_mut();
            st.request += 1;
            st.rows = None;
            ui.set_exclusion_busy(false);
            ui.set_exclusions(Default::default());
            if !std::mem::take(&mut st.changed) {
                return;
            }
            let weak = app.as_weak();
            slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                let Some(app) = weak.upgrade() else {
                    return;
                };
                app.invoke_request_counts();
                if active(&app) && !app.get_places_loading() {
                    if app.get_overview_open() {
                        app.invoke_request_places();
                    } else {
                        app.invoke_reload_assets();
                    }
                }
            });
        });
    }
}
