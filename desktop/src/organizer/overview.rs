//! A single revision-bound snapshot shared by Home, the overview and review.
use super::*;
use slint::Model;
use std::collections::HashMap;

#[cfg(feature = "home-account")]
type Snapshot = (Arc<Vec<Value>>, String);

#[cfg(feature = "home-account")]
#[derive(Default)]
pub(crate) struct ReviewCache(std::sync::Mutex<Option<(String, Arc<Vec<Value>>)>>);

#[cfg(feature = "home-account")]
impl ReviewCache {
    pub(crate) fn read(&self, editor: &Editor, fresh: bool) -> Result<Snapshot> {
        self.for_series(editor, "", fresh)
    }

    pub(super) fn for_series(
        &self,
        editor: &Editor,
        series: &str,
        fresh: bool,
    ) -> Result<Snapshot> {
        let mut cached = self.0.lock().map_err(|_| STALE)?;
        let marker = editor.inner.confirmation_marker();
        if !fresh {
            if let Some((key, rows)) = &*cached {
                if marker.as_ref() == Some(key) {
                    return Ok((rows.clone(), String::new()));
                }
            }
        }
        *cached = None;
        let (rows, warning) = editor.inner.confirmation_snapshot(series)?;
        let rows = Arc::new(rows);
        if series.is_empty() && warning.is_empty() && marker == editor.inner.confirmation_marker() {
            *cached = marker.map(|key| (key, rows.clone()));
        }
        Ok((rows, warning))
    }
}

// The source thumbnail can be substantially larger than the portrait. Keep
// only a cropped preview while the overview is mounted.
fn portrait(asset: &crate::library::Item) -> Option<Pixels> {
    let image = image::load_from_memory(&asset.bytes(false).ok()?).ok()?;
    let (w, h) = (image.width(), image.height());
    let width = w.min(h * 4 / 5).max(1);
    let height = (width * 5 / 4).min(h);
    let image = image.crop_imm((w - width) / 2, (h - height) * 3 / 10, width, height);
    let rgb = image.thumbnail(216, 270).into_rgb8();
    Some(Pixels::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
}

#[derive(PartialEq)]
pub(super) struct Tile {
    pub series: String,
    pub target: String,
    pub folded: bool,
    name: String,
    count: i32,
    cover: String,
}

#[derive(PartialEq)]
pub(super) struct Index {
    pub tiles: Vec<Tile>,
    sections: Vec<(String, i32, usize, usize, bool)>,
    pub(super) total: i32,
}

impl Index {
    pub(super) fn new<'a>(rows: impl IntoIterator<Item = &'a Value>) -> Self {
        let mut groups = HashMap::new();
        for row in rows {
            let series = text(row, "series");
            let folded = row["rank"] == 3;
            let name = text(row, "seriesName");
            let (count, chars) = groups
                .entry((folded, series, name))
                .or_insert((0i32, HashMap::new()));
            *count += 1;
            let target = text(row, "target");
            let tile = chars.entry(target).or_insert_with(|| Tile {
                target: target.into(),
                series: series.into(),
                folded,
                name: text(row, "name").to_owned(),
                count: 0,
                cover: row["cover"]
                    .as_str()
                    .or_else(|| row["refs"][0].as_str())
                    .unwrap_or("")
                    .into(),
            });
            tile.count += 1;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|((folded, id, name), (count, _))| (*folded, -*count, *name, *id));
        let mut index = Self {
            tiles: vec![],
            sections: vec![],
            total: 0,
        };
        for ((folded, _, name), (count, chars)) in groups {
            let first = index.tiles.len();
            index.tiles.extend(chars.into_values());
            index.tiles[first..].sort_by(|a, b| {
                b.count
                    .cmp(&a.count)
                    .then(a.name.cmp(&b.name))
                    .then(a.target.cmp(&b.target))
            });
            if !folded {
                index.total += count;
            }
            let label = if name.is_empty() {
                "시리즈 없음"
            } else {
                name
            };
            index.sections.push((
                label.into(),
                count,
                first,
                index.tiles.len() - first,
                folded,
            ));
        }
        index
    }

    pub(super) fn present(&self, app: &Trial, owner: &Rc<Controller>, version: usize) {
        let ui = app.global::<Organizer>();
        ui.set_total(self.total);
        ui.set_sections(ModelRc::new(VecModel::from(
            self.sections
                .iter()
                .map(|(name, count, first, size, folded)| ReviewSection {
                    name: name.as_str().into(),
                    count: *count,
                    first: *first as i32,
                    size: *size as i32,
                    folded: *folded,
                    scoped: !self.tiles[*first].series.is_empty(),
                })
                .collect::<Vec<_>>(),
        )));
        ui.set_tiles(ModelRc::new(VecModel::from(
            self.tiles
                .iter()
                .map(|tile| OrganizeOption {
                    name: tile.name.as_str().into(),
                    detail: tile.count.to_string().into(),
                })
                .collect::<Vec<_>>(),
        )));
        // Sorting by the remaining counts can move every tile. Reuse only
        // portraits with the same asset id, never the previous tile index.
        let ids = self.tiles.iter().map(|t| t.cover.clone()).collect();
        let previous: HashMap<_, _> = owner
            .cover_ids
            .replace(ids)
            .into_iter()
            .zip(ui.get_covers().iter())
            .filter(|(_, image)| image.size().width > 0)
            .collect();
        let covers = Rc::new(VecModel::from(
            self.tiles
                .iter()
                .map(|tile| previous.get(&tile.cover).cloned().unwrap_or_default())
                .collect::<Vec<_>>(),
        ));
        ui.set_covers(covers.clone().into());
        let Some(root) = owner.root.clone() else {
            return;
        };
        let (jobs, results): (Vec<_>, Vec<_>) = self
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.cover.is_empty() && !previous.contains_key(&t.cover))
            .map(|(i, t)| {
                let (tx, rx) = futures_channel::oneshot::channel();
                ((t.cover.clone(), tx), (i, rx))
            })
            .unzip();
        if jobs.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            use rayon::prelude::*;
            let ids = jobs.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>();
            let Ok(images) = crate::library::review_images(&root, &ids) else {
                return;
            };
            // Keep the first visible rows ahead of folded or off-screen tiles.
            let mut jobs = jobs.into_iter();
            while jobs.len() > 0 {
                let batch = jobs.by_ref().take(4).collect::<Vec<_>>();
                if batch[0].1.is_canceled() {
                    break;
                }
                batch.into_par_iter().for_each(|(id, tx)| {
                    let _ = tx.send(images.get(&id).and_then(portrait));
                });
            }
        });
        let owner = Rc::downgrade(owner);
        slint::spawn_local(async move {
            for (i, rx) in results {
                let Ok(photo) = rx.await else { break };
                if !owner.upgrade().is_some_and(|c| c.version.get() == version) {
                    break;
                }
                if let Some(pixels) = photo {
                    covers.set_row_data(i, Image::from_rgb8(pixels));
                }
            }
        })
        .unwrap();
    }
}

impl Controller {
    // Show only committed removals immediately. The original backend still
    // determines which other pairs move in or out of the queues after learning.
    pub(super) fn return_to_overview(
        self: &Rc<Self>,
        app: &Trial,
        rows: Arc<Vec<Value>>,
        history: &[Value],
        warning: String,
    ) {
        let done: HashSet<_> = history
            .iter()
            .map(|r| (text(r, "target"), text(r, "id")))
            .collect();
        let index = Index::new(
            rows.iter()
                .filter(|r| !done.contains(&(text(r, "target"), text(r, "id")))),
        );
        let version = self.version.get() + 1;
        self.version.set(version);
        let state = State {
            mode: "overview".into(),
            changed: true,
            warning,
            overview: Some(index),
            ..Default::default()
        };
        app.global::<Organizer>().set_problem(Default::default());
        state.present(app, Images::default());
        state.overview.as_ref().unwrap().present(app, self, version);
        self.state.replace(state);
        #[cfg(feature = "home-account")]
        self.refresh_overview(app);
    }

    #[cfg(feature = "home-account")]
    pub(super) fn refresh_overview(self: &Rc<Self>, app: &Trial) {
        let version = self.version.get();
        if let Some(editor) = self.session.borrow().clone() {
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let result = editor
                    .reviews
                    .read(&editor, false)
                    .map(|(rows, warning)| (Index::new(rows.iter()), warning));
                let _ = tx.send(result);
            });
            let owner = Rc::downgrade(self);
            let weak = app.as_weak();
            slint::spawn_local(async move {
                let result = rx.await;
                let (Some(owner), Some(app)) = (owner.upgrade(), weak.upgrade()) else {
                    return;
                };
                if owner.version.get() != version || app.get_private_mode() || app.get_safe_only() {
                    return;
                }
                match result {
                    Ok(Ok((index, warning))) => {
                        app.global::<Organizer>().set_problem(Default::default());
                        app.global::<Organizer>()
                            .set_warning(warning.as_str().into());
                        owner.state.borrow_mut().warning = warning;
                        if owner.state.borrow().overview.as_ref() != Some(&index) {
                            index.present(&app, &owner, version);
                            owner.state.borrow_mut().overview = Some(index);
                        }
                    }
                    Ok(Err(message)) => app.global::<Organizer>().set_problem(message.into()),
                    Err(_) => app.global::<Organizer>().set_problem(STALE.into()),
                }
            })
            .unwrap();
        }
    }
}
