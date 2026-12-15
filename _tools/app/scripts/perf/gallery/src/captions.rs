//! Session-only title changes for generated media, keyed by original ID.
use super::Trial;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, rc::Rc, sync::Arc};

#[derive(Default)]
pub struct Captions {
    rows: RefCell<Vec<(SharedString, Option<u32>)>>,
}

impl Captions {
    pub fn new() -> Rc<Self> {
        Rc::new(Self {
            rows: RefCell::new(
                (1..=1008)
                    .map(|i| (format!("장면 {i:04}").into(), Some(0)))
                    .collect(),
            ),
        })
    }
    pub fn search(&self, text: &str, favorite: bool, oldest: bool) -> Arc<Vec<usize>> {
        let text = text.to_lowercase();
        let mut ids: Vec<_> = self
            .rows
            .borrow()
            .iter()
            .enumerate()
            .filter(|(id, (title, _))| {
                (!favorite || liked(*id)) && title.to_lowercase().contains(&text)
            })
            .map(|(id, _)| id)
            .collect();
        if oldest {
            ids.reverse();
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
