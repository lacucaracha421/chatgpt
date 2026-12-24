//! The inspector holds only the active image's group. Open a group in the
//! existing viewer without expanding or reordering the underlying gallery.
use super::{layout::Images, library, loader, PostImage, TagChip, Trial};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

// Match the desktop's combined include/exclude limit. Selecting the same
// tag in a different mode changes it in place instead of duplicating it.
pub fn bind_filters(app: &Trial) {
    let weak = app.as_weak();
    app.on_update_tag(move |key, label, excluded| {
        let app = weak.unwrap();
        let mut tags: Vec<_> = app.get_tag_filters().iter().collect();
        if let Some(entry) = tags.iter_mut().find(|entry| entry.key == key) {
            entry.excluded = excluded;
        } else if tags.len() < 8 {
            tags.push(super::TagFilter {
                key,
                label,
                excluded,
            });
        } else {
            return false;
        }
        app.set_tag_filters(ModelRc::from(Rc::new(VecModel::from(tags))));
        true
    });
    let weak = app.as_weak();
    app.on_remove_tag(move |index| {
        let app = weak.unwrap();
        let mut tags: Vec<_> = app.get_tag_filters().iter().collect();
        if (index as usize) < tags.len() {
            tags.remove(index as usize);
            app.set_tag_filters(ModelRc::from(Rc::new(VecModel::from(tags))));
        }
    });
}

pub type Group = Rc<RefCell<Option<Images>>>;

/// End every action on the previous picture while its text stays in view.
pub fn suspend(app: &Trial, group: &Group) {
    app.global::<crate::Metadata>()
        .invoke_tag_action("close".into(), Default::default());
    group.replace(None);
}

pub fn clear(app: &Trial, group: &Group) {
    suspend(app, group);
    app.set_siblings(Default::default());
    app.set_tags(Default::default());
    app.set_related_failed(false);
}

pub(crate) fn install_tags(app: &Trial, tags: Vec<library::Tag>) {
    let tags: Vec<_> = tags
        .into_iter()
        .map(|t| TagChip {
            key: t.key.into(),
            label: t.label.into(),
            category: t.category.into(),
            guessed: t.guessed,
            score: t.score as f32,
        })
        .collect();
    app.set_tags(ModelRc::from(Rc::new(VecModel::from(tags))));
}

pub fn sample_post(id: usize) -> usize {
    // The generated third and fifth tiles are reserved for masking and video.
    if id < 6 {
        0
    } else {
        6 + (id - 6) / 4 * 4
    }
}

pub fn scene(id: usize) -> (&'static str, &'static str) {
    [
        ("sunset", "노을"),
        ("lake", "호수"),
        ("sky", "하늘"),
        ("mountain", "산"),
    ][id % 4]
}

pub fn sample_matches(id: usize, tag: &str) -> bool {
    tag.is_empty() || (id != 2 && id != 4 && (scene(id).0 == tag || tag == "landscape"))
}

pub struct Related {
    pub post: Result<Option<Images>, String>,
    pub tags: Result<Vec<library::Tag>, String>,
}

impl Related {
    pub fn sample(id: usize) -> Self {
        let start = sample_post(id);
        let ids: Vec<_> = if start == 0 {
            vec![0, 1, 3, 5]
        } else {
            (start..(start + 4).min(1008)).collect()
        };
        let tags = if id == 2 || id == 4 {
            Vec::new()
        } else {
            [scene(id), ("landscape", "풍경")]
                .into_iter()
                .map(|(key, label)| library::Tag {
                    key: key.into(),
                    label: label.into(),
                    category: "scene".into(),
                    guessed: false,
                    score: 0.96,
                })
                .collect()
        };
        Self {
            post: Ok(ids.contains(&id).then(|| Images::Sample(Arc::new(ids)))),
            tags: Ok(tags),
        }
    }
    pub fn catalog(root: &std::path::Path, id: &str, safe_only: bool) -> Self {
        Self {
            post: library::siblings(root, id, safe_only)
                .map(|items| (!items.is_empty()).then(|| Images::catalog(items))),
            tags: library::tags(root, id, safe_only),
        }
    }

    pub fn install(
        self,
        app: &Trial,
        group: &Group,
        owner: (&Images, usize),
        fixture: Option<PathBuf>,
        version: Arc<AtomicU64>,
    ) {
        app.set_related_failed(self.post.is_err() || self.tags.is_err());
        install_tags(app, self.tags.unwrap_or_default());
        let Ok(Some(post)) = self.post else { return };
        let (page, index) = owner;
        let rows: Vec<_> = match (&post, page) {
            (Images::Catalog(group), Images::Catalog(items)) => group
                .read()
                .unwrap()
                .iter()
                .map(|row| PostImage {
                    title: row.title.as_str().into(),
                    active: row.id == items.read().unwrap()[index].id,
                    cover: Default::default(),
                })
                .collect(),
            (Images::Sample(group), Images::Sample(ids)) => group
                .iter()
                .map(|&id| PostImage {
                    title: format!("장면 {:04}", id + 1).into(),
                    active: id == ids[index],
                    cover: Default::default(),
                })
                .collect(),
            _ => return,
        };
        let count = rows.len();
        group.replace(Some(post.clone()));
        app.set_siblings(ModelRc::from(Rc::new(VecModel::from(rows))));
        let weak = app.as_weak();
        let session = app.get_session();
        let safe_only = app.get_safe_only();
        let ticket = version.load(Ordering::Relaxed);
        std::thread::spawn(move || {
            for i in 0..count {
                if version.load(Ordering::Relaxed) != ticket {
                    break;
                }
                let Ok(rgb) = loader::decode(fixture.as_deref(), &post, i, false) else {
                    continue;
                };
                let current = version.clone();
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if current.load(Ordering::Relaxed) != ticket
                        || app.get_safe_only() != safe_only
                        || app.get_session() != session
                        || app.get_facts_index() != index as i32
                    {
                        return;
                    }
                    let rows = app.get_siblings();
                    if let Some(mut row) = rows.row_data(i) {
                        row.cover = Image::from_rgb8(rgb);
                        rows.set_row_data(i, row);
                    }
                });
            }
        });
    }
}
