//! Query only the visible inspector. A page switch or a newer selection
//! invalidates pending reads before they can reach the UI.
use super::{
    layout::Images,
    library, places,
    related::{self, Group, Related},
    Facts, Trial,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

fn sample(id: usize) -> library::Facts {
    let name = places::artist(id);
    let folders = if id % 9 == 0 {
        Vec::new()
    } else {
        let (key, name, path) = [
            ("landscape", "풍경", "풍경"),
            ("mountains", "산", "풍경 › 산"),
            ("water", "호수", "풍경 › 호수"),
            ("sky", "하늘", "하늘"),
        ][id % 4];
        vec![(key.into(), name.into(), path.into())]
    };
    library::Facts {
        source: format!("https://example.org/art/{}", related::sample_post(id) + 1),
        folders,
        artist_id: name.into(),
        artist_name: name.into(),
        handle: ["sandlight", "dawn", "lune", "glass", "mina", "wave", "rin"][id % 7].into(),
        artist_count: 144,
        creator: Default::default(),
    }
}

fn present(data: library::Facts) -> Facts {
    let label = data
        .source
        .split_once("://")
        .map_or("", |(_, s)| s)
        .split(['?', '#'])
        .next()
        .unwrap_or_default();
    let raw = data.handle.trim().trim_end_matches('/');
    let key = if raw.contains("://") {
        raw.split(['?', '#'])
            .next()
            .unwrap_or_default()
            .rsplit('/')
            .next()
            .unwrap_or_default()
    } else {
        raw
    };
    let handle =
        if key.is_empty() || key.starts_with('@') || key.bytes().all(|c| c.is_ascii_digit()) {
            key.to_owned()
        } else {
            format!("@{key}")
        };
    let name = if data.artist_name.trim().is_empty() {
        handle.as_str()
    } else {
        data.artist_name.as_str()
    };
    let folder_column = |field: fn(&(String, String, String)) -> &String| {
        let values = data
            .folders
            .iter()
            .map(|f| SharedString::from(field(f).as_str()))
            .collect::<Vec<_>>();
        ModelRc::from(Rc::new(VecModel::from(values)))
    };
    Facts {
        source_label: label.into(),
        source: data.source.as_str().into(),
        folders: data
            .folders
            .iter()
            .map(|f| f.2.as_str())
            .collect::<Vec<_>>()
            .join(" · ")
            .into(),
        folder_ids: folder_column(|f| &f.0),
        folder_names: folder_column(|f| &f.1),
        folder_paths: folder_column(|f| &f.2),
        artist_id: data.artist_id.into(),
        artist_name: name.into(),
        handle: if name == handle {
            Default::default()
        } else {
            handle.into()
        },
        artist_count: data.artist_count,
    }
}

// Summarize the resident page only, without loading details for every selection.
fn selection_summary(items: &Images, marked: ModelRc<i32>, masked: i32) -> SharedString {
    let (mut images, mut videos, mut hidden, mut bytes) = (0, 0, 0, 0u64);
    for index in marked.iter() {
        if index == masked {
            hidden += 1;
            continue;
        }
        let video = match items {
            Images::Sample(ids) => {
                let Some(id) = ids.get(index as usize) else {
                    continue;
                };
                *id == 4
            }
            Images::Catalog(rows) => {
                let rows = rows.read().unwrap();
                let Some(row) = rows.get(index as usize) else {
                    continue;
                };
                bytes = bytes.saturating_add(row.byte_size);
                row.duration_ms.is_some()
            }
        };
        if video {
            videos += 1;
        } else {
            images += 1;
        }
    }
    let mut parts = Vec::new();
    if images > 0 {
        parts.push(format!("이미지 {images}개"));
    }
    if videos > 0 {
        parts.push(format!("영상 {videos}개"));
    }
    if hidden > 0 {
        parts.push(format!("비공개 {hidden}개"));
    }
    if bytes > 0 {
        parts.push(super::details::size(bytes));
    }
    parts.join(" · ").into()
}

pub fn bind(
    app: &Trial,
    root: Option<PathBuf>,
    items: Images,
    group: Group,
    fixture: Option<PathBuf>,
) {
    related::clear(app, &group);
    let weak = app.as_weak();
    let revision = Arc::new(AtomicU64::new(0));
    app.set_facts(Default::default());
    app.set_facts_owner(-1);
    app.set_facts_failed(false);
    app.set_copied(false);
    let page = items.clone();
    app.global::<crate::InspectorData>()
        .on_summary(move |marked, masked| selection_summary(&page, marked, masked));
    let version = revision;
    app.on_read_facts(move |index| {
        let app = weak.unwrap();
        let ticket = version.fetch_add(1, Ordering::Relaxed) + 1;
        related::clear(&app, &group);
        app.set_copied(false);
        app.set_creator_fields(Default::default());
        app.set_facts_owner(-1);
        app.set_facts(Default::default());
        app.set_facts_failed(false);
        if index < 0 || app.get_facts_index() != index {
            return;
        }
        let id = match &items {
            Images::Sample(ids) => {
                let id = ids[index as usize];
                app.set_facts(present(sample(id)));
                Related::sample(id).install(
                    &app,
                    &group,
                    (&items, index as usize),
                    fixture.clone(),
                    version.clone(),
                );
                app.set_facts_owner(index);
                return;
            }
            Images::Catalog(rows) => rows.read().unwrap()[index as usize].id.clone(),
        };
        let Some(root) = root.clone() else {
            return;
        };
        let weak = app.as_weak();
        let session = app.get_session();
        let safe_only = app.get_safe_only();
        let version = version.clone();
        let pending = version.clone();
        let group = group.clone();
        let items = items.clone();
        let active = move |app: &Trial| {
            version.load(Ordering::Relaxed) == ticket
                && app.get_safe_only() == safe_only
                && app.get_session() == session
                && app.get_facts_index() == index
        };
        // Coalesce repeated navigation while holding an arrow key.
        Timer::single_shot(Duration::from_millis(65), move || {
            if !weak.upgrade().is_some_and(|app| active(&app)) {
                return;
            }
            let (tx, rx) = futures_channel::oneshot::channel();
            let task = pending.clone();
            std::thread::spawn(move || {
                let result = library::facts(&root, &id, safe_only);
                if task.load(Ordering::Relaxed) != ticket {
                    return;
                }
                let related = result
                    .as_ref()
                    .ok()
                    .map(|_| Related::catalog(&root, &id, safe_only));
                let _ = tx.send((result, related));
            });
            slint::spawn_local(async move {
                let Ok((result, related)) = rx.await else {
                    return;
                };
                let Some(app) = weak.upgrade() else {
                    return;
                };
                if !active(&app) {
                    return;
                }
                match result {
                    Ok(data) => {
                        app.set_creator_fields(ModelRc::new(VecModel::from(
                            data.creator
                                .iter()
                                .map(|value| SharedString::from(value.as_str()))
                                .collect::<Vec<_>>(),
                        )));
                        app.set_facts(present(data));
                        if let Some(data) = related {
                            data.install(&app, &group, (&items, index as usize), None, pending);
                        }
                    }
                    Err(_) => app.set_facts_failed(true),
                }
                app.set_facts_owner(index);
            })
            .unwrap();
        });
    });
}

// The desktop check supplies a private clipboard so it never overwrites the
// user's clipboard when exercising the copy button.
pub fn bind_clipboard(app: &Trial, write: impl Fn(&str) -> bool + 'static) {
    let weak = app.as_weak();
    let write = Rc::new(write);
    let clipboard = write.clone();
    app.global::<crate::AssetActions>()
        .on_copy(move |text| clipboard(&text));
    let timeout = Timer::default();
    app.on_copy_source(move || {
        let app = weak.unwrap();
        let source = app.get_facts().source;
        if app.get_facts_index() < 0
            || app.get_facts_owner() != app.get_facts_index()
            || source.is_empty()
        {
            return;
        }
        app.set_copied(write(&source));
        let weak = app.as_weak();
        timeout.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(1400),
            move || {
                if let Some(view) = weak.upgrade() {
                    view.set_copied(false);
                }
            },
        );
    });
}

pub fn system_copy(source: &str) -> bool {
    i_slint_core::context::with_existing_context(|ctx| {
        use i_slint_core::platform::Clipboard;
        let platform = ctx.platform();
        platform.set_clipboard_text(source, Clipboard::DefaultClipboard);
        platform
            .clipboard_text(Clipboard::DefaultClipboard)
            .as_deref()
            == Some(source)
    })
    .unwrap_or(false)
}
