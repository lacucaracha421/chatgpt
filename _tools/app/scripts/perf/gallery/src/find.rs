//! Search the destinations supported by the read-only Assets workspace.
//! One directory snapshot per open palette, with no saved search history.
use super::{layout::Images, loader, places, MatchRow, Trial};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

struct Target {
    kind: i32,
    id: String,
    name: String,
    detail: String,
    count: i32,
    pictures: Option<Images>,
}

fn directory(root: Option<&std::path::Path>) -> Result<Vec<Target>, String> {
    let mut entries = Vec::new();
    for (area, kind) in [(1, 3), (2, 4)] {
        let groups = match root {
            Some(path) => places::catalog(path, area)?,
            None => places::samples(area),
        };
        for item in groups {
            let g = item.group;
            let label = if area == 1 { "작가" } else { "앨범" };
            entries.push(Target {
                kind,
                id: g.id,
                name: g.name,
                count: g.count,
                detail: if g.subtitle.is_empty() {
                    format!("{label} · 에셋 {}장", g.count)
                } else {
                    format!("{label} · {}", g.subtitle)
                },
                pictures: Some(item.pictures),
            });
        }
    }
    Ok(entries)
}

#[derive(Default)]
struct Search {
    entries: Vec<Target>,
    query: String,
    scope: i32,
    results: Vec<usize>,
    generation: Arc<AtomicUsize>,
}

impl Search {
    fn refresh(&mut self, app: &Trial, fixture: Option<PathBuf>) {
        let version = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let typed = self.query.trim();
        let key = typed.to_lowercase();
        let mut ranks = Vec::new();
        for (index, row) in self.entries.iter().enumerate() {
            if self.scope != 0 && self.scope != row.kind {
                continue;
            }
            if key.is_empty() {
                if self.scope != 0 || row.kind == 5 {
                    ranks.push((0, index));
                }
                continue;
            }
            let name = row.name.to_lowercase();
            let rank = if name == key {
                0
            } else if name.starts_with(&key) {
                1
            } else if name.contains(&key) {
                2
            } else if row.detail.to_lowercase().contains(&key) {
                3
            } else {
                continue;
            };
            ranks.push((rank, index));
        }
        ranks.sort_unstable();
        self.results = ranks.into_iter().take(15).map(|(_, index)| index).collect();
        let mut jobs = Vec::new();
        let mut rows = Vec::new();
        for &index in &self.results {
            let row = &self.entries[index];
            if let Some(source) = row.pictures.clone() {
                jobs.push((rows.len(), source));
            }
            rows.push(MatchRow {
                name: row.name.as_str().into(),
                detail: row.detail.as_str().into(),
                count: row.count,
                kind: row.kind,
                cover: Default::default(),
            });
        }
        if self.scope == 1 || (self.scope == 0 && !typed.is_empty()) {
            rows.push(MatchRow {
                name: if typed.is_empty() {
                    "모든 에셋 보기".into()
                } else {
                    format!("에셋에서 ‘{typed}’ 검색").into()
                },
                detail: "제목 · 파일명 · 작가".into(),
                count: -1,
                kind: 1,
                cover: Default::default(),
            });
        }
        app.set_find_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        if jobs.is_empty() {
            return;
        }
        let weak = app.as_weak();
        let generation = self.generation.clone();
        // Don't start a decoding thread for every composition update.
        slint::Timer::single_shot(std::time::Duration::from_millis(80), move || {
            if generation.load(Ordering::Relaxed) != version {
                return;
            }
            std::thread::spawn(move || {
                for (i, pictures) in jobs {
                    if generation.load(Ordering::Relaxed) != version {
                        break;
                    }
                    let Ok(rgb) = loader::decode(fixture.as_deref(), &pictures, 0, false) else {
                        continue;
                    };
                    let active = generation.clone();
                    let _ = weak.upgrade_in_event_loop(move |app| {
                        if !app.get_find_open()
                            || app.get_private_mode()
                            || active.load(Ordering::Relaxed) != version
                        {
                            return;
                        }
                        let rows = app.get_find_rows();
                        if let Some(mut row) = rows.row_data(i) {
                            row.cover = Image::from_rgb8(rgb);
                            rows.set_row_data(i, row);
                        }
                    });
                }
            });
        });
    }
}

pub fn attach(app: &Trial, root: Option<PathBuf>, fixture: Option<PathBuf>) {
    let state = Rc::new(RefCell::new(Search::default()));
    let weak = app.as_weak();
    let current = state.clone();
    let directory_fixture = fixture.clone();
    app.on_prepare_find(move |open| {
        let app = weak.unwrap();
        let generation = {
            let mut search = current.borrow_mut();
            search.generation.fetch_add(1, Ordering::Relaxed);
            *search = Search::default();
            search.generation.clone()
        };
        app.set_find_rows(Default::default());
        app.set_find_failed(false);
        app.set_find_loading(open);
        if !open {
            return;
        }
        let root = root.clone();
        let weak = app.as_weak();
        let current = current.clone();
        let fixture = directory_fixture.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = directory(root.as_deref());
            let _ = tx.send(result);
        });
        slint::spawn_local(async move {
            let result = rx.await.unwrap_or_else(|_| Err(String::new()));
            let Some(app) = weak.upgrade() else {
                return;
            };
            if !app.get_find_open()
                || app.get_private_mode()
                || !Arc::ptr_eq(&generation, &current.borrow().generation)
            {
                return;
            }
            let mut entries = Vec::new();
            for (id, name) in [
                ("0", "모든 에셋"),
                ("1", "작가"),
                ("2", "앨범"),
                ("3", "정리함"),
                ("likes", "좋아요"),
            ] {
                entries.push(Target {
                    kind: 5,
                    id: id.into(),
                    name: name.into(),
                    detail: "메뉴".into(),
                    count: -1,
                    pictures: None,
                });
            }
            for folder in app.get_folders().iter() {
                entries.push(Target {
                    kind: 2,
                    id: folder.id.to_string(),
                    name: folder.name.to_string(),
                    detail: "폴더".into(),
                    count: folder.count,
                    pictures: None,
                });
            }
            match result {
                Ok(groups) => entries.extend(groups),
                Err(_) => app.set_find_failed(true),
            }
            current.borrow_mut().entries = entries;
            current.borrow_mut().refresh(&app, fixture);
            app.set_find_loading(false);
        })
        .unwrap();
    });
    let weak = app.as_weak();
    let filter = state.clone();
    app.on_find(move |query, scope| {
        let app = weak.unwrap();
        if !app.get_find_open() || app.get_private_mode() {
            return;
        }
        let mut search = filter.borrow_mut();
        search.query = query.into();
        search.scope = scope;
        if !app.get_find_loading() {
            search.refresh(&app, fixture.clone());
        }
    });
    let weak = app.as_weak();
    app.on_accept_find(move |index| {
        let app = weak.unwrap();
        if !app.get_find_open() || app.get_private_mode() || app.get_find_loading() {
            return;
        }
        let Some(row) = app.get_find_rows().row_data(index as usize) else {
            return;
        };
        let id = {
            let search = state.borrow();
            if row.kind == 1 {
                search.query.trim().to_owned()
            } else {
                search.entries[search.results[index as usize]].id.clone()
            }
        };
        app.invoke_visit(row.kind, id.into(), row.name);
    });
}
