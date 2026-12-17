//! A single revision-bound snapshot shared by Home, the overview and review.
use super::*;
use slint::Model;
use std::collections::HashMap;

#[cfg(feature = "home-account")]
#[derive(Default)]
pub(crate) struct ReviewCache(std::sync::Mutex<Option<(String, Arc<Vec<Value>>)>>);

#[cfg(feature = "home-account")]
impl ReviewCache {
    pub(super) fn for_series(&self, editor: &Editor, series: &str) -> Result<Arc<Vec<Value>>> {
        // A prepared global list can be filtered in State::pending. If there
        // isn't one, limit the cold query to the requested series.
        if let Some((key, rows)) = &*self.0.lock().map_err(|_| STALE)? {
            if editor.inner.confirmation_marker().as_ref() == Some(key) {
                return Ok(rows.clone());
            }
        }
        let Value::Array(rows) = editor
            .inner
            .organizer("confirm", &json!({"series":series}))?
        else {
            return Err(STALE);
        };
        Ok(Arc::new(rows))
    }

    pub(crate) fn read(&self, editor: &Editor, fresh: bool) -> Result<Arc<Vec<Value>>> {
        let mut cached = self.0.lock().map_err(|_| STALE)?;
        let marker = editor.inner.confirmation_marker();
        if !fresh {
            if let Some((key, rows)) = &*cached {
                if marker.as_ref() == Some(key) {
                    return Ok(rows.clone());
                }
            }
        }
        *cached = None;
        let Value::Array(rows) = editor.inner.organizer("confirm", &Value::Null)? else {
            return Err(STALE);
        };
        let rows = Arc::new(rows);
        *cached = marker.map(|key| (key, rows.clone()));
        Ok(rows)
    }
}

// The source thumbnail can be substantially larger than the portrait. Keep
// only a cropped preview while the overview is mounted.
fn portrait(root: &Path, id: &str) -> Option<Pixels> {
    let asset = crate::library::refresh(root, id).ok().flatten()?;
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

pub(super) struct Tile {
    pub series: String,
    pub target: String,
    pub folded: bool,
    name: String,
    count: i32,
    cover: String,
}

pub(super) struct Index {
    pub tiles: Vec<Tile>,
    sections: Vec<(String, i32, usize, usize, bool)>,
    total: i32,
}

impl Index {
    pub(super) fn new(rows: &[Value]) -> Self {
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
        let covers = Rc::new(VecModel::from(vec![Image::default(); self.tiles.len()]));
        ui.set_covers(covers.clone().into());
        let Some(root) = owner.root.clone() else {
            return;
        };
        let (jobs, results): (Vec<_>, Vec<_>) = self
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.cover.is_empty())
            .map(|(i, t)| {
                let (tx, rx) = futures_channel::oneshot::channel();
                ((t.cover.clone(), tx), (i, rx))
            })
            .unzip();
        if jobs.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            for (id, tx) in jobs {
                if tx.is_canceled() || tx.send(portrait(&root, &id)).is_err() {
                    break;
                }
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
