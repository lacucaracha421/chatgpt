//! Session-only title changes for generated media, keyed by original ID.
use super::{library::Query, media, Trial};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::Arc,
};

#[derive(Default)]
pub struct Captions {
    aspects: Vec<i32>,
    rows: RefCell<Vec<(SharedString, Option<u32>)>>,
}

impl Captions {
    pub fn new() -> Rc<Self> {
        // Each fixture repeats the same aspect pattern as the embedded pairs.
        let aspects = media::PAIRS
            .iter()
            .map(|(_, thumb)| {
                let (width, height) = image::ImageReader::with_format(
                    std::io::Cursor::new(thumb),
                    image::ImageFormat::Jpeg,
                )
                .into_dimensions()
                .unwrap();
                if width * 4 > height * 5 {
                    2
                } else if width * 5 < height * 4 {
                    3
                } else {
                    1
                }
            })
            .collect();
        Rc::new(Self {
            aspects,
            rows: RefCell::new(
                (1..=1008)
                    .map(|i| (format!("장면 {i:04}").into(), Some(0)))
                    .collect(),
            ),
        })
    }
    pub fn search(&self, query: &Query, bench: bool) -> Arc<Vec<usize>> {
        let text = query.search.to_lowercase();
        let saved = text
            .strip_prefix("저장일 ")
            .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
        let duration = query.duration_range();
        let mut ids: Vec<_> = self
            .rows
            .borrow()
            .iter()
            .enumerate()
            .filter(|(id, (title, _))| {
                let video = !bench && *id == 4;
                (query.media_filter == 0
                    || (query.media_filter == 1 && !video)
                    || (query.media_filter == 2 && video))
                    && (!query.safe_only || (!video && *id != 2))
                    && duration
                        .as_ref()
                        .is_none_or(|range| video && range.contains(&4_000))
                    && (query.aspect == 0 || self.aspects[*id % self.aspects.len()] == query.aspect)
                    && (!query.favorite || liked(*id))
                    && (saved.is_some_and(|day| super::calendar::sample_date(*id) == day)
                        || title.to_lowercase().contains(&text)
                        || super::places::artist(*id).to_lowercase().contains(&text)
                        || (!video && format!("asset-{id}.jpg").contains(&text)))
            })
            .map(|(id, _)| id)
            .collect();
        match query.sort_mode {
            1 => ids.reverse(),
            2 => ids.sort_by_key(|id| !liked(*id)),
            3 => ids.sort_by_cached_key(|id| {
                let mut h = DefaultHasher::new();
                (query.shuffle_seed, *id).hash(&mut h);
                h.finish()
            }),
            _ => {}
        }
        Arc::new(ids)
    }
    pub fn bind(self: &Rc<Self>, app: &Trial, ids: Arc<Vec<usize>>) {
        let rows = self.rows.borrow();
        let titles: Vec<_> = ids.iter().map(|i| rows[*i].0.clone()).collect();
        app.set_titles(ModelRc::from(Rc::new(VecModel::from(titles))));
        let state = self.clone();
        let edited = ids.clone();
        let weak = app.as_weak();
        app.on_rename_item(move |index, title| {
            if let Some(&id) = edited.get(index as usize) {
                let name = title.trim();
                if !name.is_empty() {
                    state.rows.borrow_mut()[id] = (name.into(), None);
                    weak.unwrap()
                        .get_titles()
                        .set_row_data(index as usize, name.into());
                }
            }
        });
        let state = self.clone();
        let weak = app.as_weak();
        app.on_refresh_item(move |index| {
            let Some(&id) = ids.get(index as usize) else {
                return;
            };
            let mut rows = state.rows.borrow_mut();
            if let Some(n) = rows[id].1 {
                let name: SharedString = format!("장면 {:04} · 갱신 {}", id + 1, n + 1).into();
                rows[id] = (name.clone(), Some(n + 1));
                weak.unwrap()
                    .get_titles()
                    .set_row_data(index as usize, name);
            }
        });
    }
}

pub fn liked(id: usize) -> bool {
    id % 13 == 1
}
