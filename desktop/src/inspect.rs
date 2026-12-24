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
        ..Default::default()
    }
}

fn links(data: Vec<library::Person>) -> ModelRc<crate::CharacterLink> {
    ModelRc::new(VecModel::from(
        data.into_iter()
            .map(|p| crate::CharacterLink {
                id: p.id.into(),
                name: p.name.into(),
                owner: p.owner.into(),
                place: p.place.into(),
                extras: p.extras,
                reference: p.reference,
                estimates: p.estimates,
                ..Default::default()
            })
            .collect::<Vec<_>>(),
    ))
}

fn bind_common(app: &Trial, root: Option<PathBuf>) {
    let ui = app.global::<crate::InspectorData>();
    ui.set_common(Default::default());
    ui.on_stars(|ratings, id| {
        scores(&ratings)
            .get(id.as_str())
            .copied()
            .unwrap_or_default()
    });
    let weak = app.as_weak();
    ui.on_rate(move |id, n| {
        let app = weak.unwrap();
        if id.is_empty()
            || app.get_private_mode()
            || app.get_facts().class_asset != id
            || !(1..=5).contains(&n)
        {
            return;
        }
        let panel = app.global::<crate::InspectorData>();
        let mut map = scores(&panel.get_ratings());
        if map.get(id.as_str()) == Some(&n) {
            map.remove(id.as_str());
        } else {
            map.insert(id.to_string(), n);
        }
        panel.set_ratings(serde_json::to_string(&map).unwrap().into());
        if minimum(&app.get_query()).is_some() && app.get_current() < 0 {
            app.invoke_reload_assets();
        }
    });
    let weak = app.as_weak();
    ui.on_show_person(move |owner, id, _extras| {
        let app = weak.unwrap();
        if app.get_private_mode() || app.get_safe_only() || app.get_loading() {
            return;
        }
        if let Some(f) = app.get_folders().iter().find(|f| f.id == owner && f.series) {
            app.global::<crate::SeriesHub>()
                .set_requested(format!("target:{id}").into());
            app.invoke_visit(2, f.id, f.name);
        }
    });
    let weak = app.as_weak();
    let serial = Arc::new(AtomicU64::new(0));
    ui.on_collect(move |indices| {
        let app = weak.unwrap();
        let ticket = serial.fetch_add(1, Ordering::Relaxed) + 1;
        app.global::<crate::InspectorData>()
            .set_common(Default::default());
        let Some(root) = root.clone() else { return };
        if !(2..=200).contains(&indices.row_count())
            || app.get_private_mode()
            || app.get_safe_only()
        {
            return;
        }
        let rows = app.global::<crate::AssetActions>();
        let ids = indices
            .iter()
            .map(|i| rows.invoke_asset_id(i).to_string())
            .collect::<Vec<_>>();
        let series = app.get_series_id().to_string();
        let session = app.get_session();
        let token = serial.clone();
        let view = weak.clone();
        Timer::single_shot(Duration::from_millis(85), move || {
            if token.load(Ordering::Relaxed) != ticket {
                return;
            }
            std::thread::spawn(move || {
                let Ok(data) = library::common_people(&root, &ids, &series) else {
                    return;
                };
                let _ = view.upgrade_in_event_loop(move |app| {
                    if token.load(Ordering::Relaxed) != ticket
                        || app.get_session() != session
                        || app.get_private_mode()
                        || app.get_safe_only()
                    {
                        return;
                    }
                    let marked = app.get_marked_indices();
                    let actions = app.global::<crate::AssetActions>();
                    if marked
                        .iter()
                        .map(|i| actions.invoke_asset_id(i).to_string())
                        .eq(ids)
                    {
                        app.global::<crate::InspectorData>().set_common(links(data));
                    }
                });
            });
        });
    });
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
        sole_character: data.characters.iter().filter(|v| !v.extras).count() == 1,
        class_series: data.class_series.into(),
        characters: links(data.characters),
        works: ModelRc::new(VecModel::from(
            data.works
                .into_iter()
                .map(|(id, name, overview, summary)| crate::WorkLink {
                    id: id.into(),
                    name: name.into(),
                    overview: overview.into(),
                    summary: summary.into(),
                })
                .collect::<Vec<_>>(),
        )),
        source_label: label.into(),
        class_state:data.class_state.as_str().into(),
        class_name:data.class_name.as_str().into(),
        class_target:data.class_target.as_str().into(),
        class_hash:data.class_hash.as_str().into(),
        class_asset:data.class_asset.as_str().into(),
        can_clear:data.can_clear,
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
        ..Default::default()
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
    bind_common(app, root.clone());
    let page = items.clone();
    app.global::<crate::InspectorData>()
        .on_summary(move |marked, masked| selection_summary(&page, marked, masked));
    let weak_open = app.as_weak();
    app.global::<crate::InspectorData>()
        .on_open_source(move |i| {
            let app = weak_open.unwrap();
            if app.get_private_mode()
                || app.get_loading()
                || i < 0
                || i == app.get_masked_index()
                || !(i == app.get_current()
                    || (i == app.get_facts_index() && i == app.get_facts_owner()))
            {
                return;
            }
            let links = app
                .global::<crate::AssetActions>()
                .invoke_links(ModelRc::new(VecModel::from(vec![i])));
            let Ok(url) = url::Url::parse(links.as_str()) else {
                return;
            };
            if !matches!(url.scheme(), "https" | "http")
                || !url.has_host()
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return;
            }
            let weak = app.as_weak();
            std::thread::spawn(move || {
                if webbrowser::open(url.as_str()).is_err() {
                    let _ = weak.upgrade_in_event_loop(|app| {
                        crate::asset_actions::notify(&app, "출처 열기 실패", Vec::new())
                    });
                }
            });
        });
    let version = revision;
    app.on_read_facts(move |index| {
        let app = weak.unwrap();
        let ticket = version.fetch_add(1, Ordering::Relaxed) + 1;
        // A new binding resets facts_owner before any catalog replacement.
        // Keep the same item's dock visible during an in-place ranking refresh.
        let same_item = index >= 0
            && index == app.get_facts_owner()
            && index == app.get_facts_index()
            && !app.get_private_mode()
            && !app.get_safe_only();
        // Moving to a neighbor keeps the earlier facts, inert, until the next
        // ones arrive. Clearing them first made the whole dock collapse.
        let hold = index >= 0
            && index == app.get_facts_index()
            && !app.get_facts_failed()
            && (app.get_facts_owner() >= 0 || app.get_facts_held())
            && !app.get_private_mode()
            && !app.get_safe_only();
        if !same_item {
            app.set_copied(false);
            app.set_facts_owner(-1);
            app.set_facts_held(hold);
            if hold {
                related::suspend(&app, &group);
            } else {
                related::clear(&app, &group);
                app.set_creator_fields(Default::default());
                app.set_facts(Default::default());
            }
        }
        app.set_facts_failed(false);
        if index < 0 || app.get_facts_index() != index {
            return;
        }
        let id = match &items {
            Images::Sample(ids) => {
                let id = ids[index as usize];
                related::clear(&app, &group);
                app.set_facts_held(false);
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
        let series = app.get_series_id().to_string();
        let filter = app.global::<crate::SeriesHub>().get_filter().to_string();
        if hold && !same_item {
            // A slow read must not leave another picture's facts on display.
            let (weak, active, group) = (weak.clone(), active.clone(), group.clone());
            Timer::single_shot(Duration::from_millis(400), move || {
                let Some(app) = weak.upgrade() else { return };
                if active(&app) && app.get_facts_owner() != index {
                    related::clear(&app, &group);
                    app.set_facts_held(false);
                    app.set_facts(Default::default());
                }
            });
        }
        // Coalesce repeated navigation while holding an arrow key.
        Timer::single_shot(Duration::from_millis(40), move || {
            if !weak.upgrade().is_some_and(|app| active(&app)) {
                return;
            }
            let (tx, rx) = futures_channel::oneshot::channel();
            let task = pending.clone();
            std::thread::spawn(move || {
                let result = library::facts(&root, &id, safe_only, &series, &filter);
                if task.load(Ordering::Relaxed) != ticket {
                    return;
                }
                let related = result
                    .as_ref()
                    .ok()
                    .map(|_| Related::catalog(&root, &id, safe_only));
                let mut result = result;
                let suggestion = result
                    .as_mut()
                    .ok()
                    .and_then(|r| r.suggestion.take())
                    .map(|s| {
                        let count = s.references.len();
                        let images = Images::catalog(s.references);
                        let covers = (0..count)
                            .map(|i| crate::loader::decode(None, &images, i, false).ok())
                            .collect::<Vec<_>>();
                        (s.artist, s.label, s.score, s.runner, images, covers)
                    });
                let mut art = Vec::new();
                if let Ok(data) = &mut result {
                    for (i, person) in data.characters.iter_mut().enumerate().take(12) {
                        if let Some(item) = person.cover.take() {
                            if let Ok(rgb) =
                                crate::loader::decode(None, &Images::catalog(vec![item]), 0, false)
                            {
                                art.push((i, rgb));
                            }
                        }
                    }
                }
                let _ = tx.send((result, related, suggestion, art));
            });
            slint::spawn_local(async move {
                let Ok((result, related, suggestion, art)) = rx.await else {
                    return;
                };
                let Some(app) = weak.upgrade() else {
                    return;
                };
                if !active(&app) {
                    return;
                }
                if !same_item {
                    related::clear(&app, &group);
                    app.set_facts_held(false);
                }
                match result {
                    Ok(data) => {
                        app.set_creator_fields(ModelRc::new(VecModel::from(
                            data.creator
                                .iter()
                                .map(|value| SharedString::from(value.as_str()))
                                .collect::<Vec<_>>(),
                        )));
                        let mut facts = present(data);
                        for (i, pixels) in art {
                            if let Some(mut person) = facts.characters.row_data(i) {
                                person.cover = slint::Image::from_rgb8(pixels);
                                facts.characters.set_row_data(i, person);
                            }
                        }
                        if let Some((artist, label, score, runner, images, covers)) = suggestion {
                            facts.candidate_id = artist.into();
                            facts.candidate = label.into();
                            facts.similarity = score.into();
                            facts.runner = runner.into();
                            facts.references = ModelRc::new(VecModel::from(
                                covers
                                    .into_iter()
                                    .map(|cover| crate::PostImage {
                                        cover: cover
                                            .map(slint::Image::from_rgb8)
                                            .unwrap_or_default(),
                                        ..Default::default()
                                    })
                                    .collect::<Vec<_>>(),
                            ));
                            let refs = group.clone();
                            let weak = app.as_weak();
                            let epoch = pending.clone();
                            app.global::<crate::InspectorData>()
                                .on_open_reference(move |i| {
                                    let app = weak.unwrap();
                                    if epoch.load(Ordering::Relaxed) != ticket
                                        || app.get_session() != session
                                        || app.get_facts_index() != index
                                        || app.get_facts_owner() != index
                                        || app.get_private_mode()
                                        || app.get_safe_only() != safe_only
                                        || i < 0
                                        || i as usize >= app.get_facts().references.row_count()
                                    {
                                        return;
                                    }
                                    refs.replace(Some(images.clone()));
                                    app.set_siblings(app.get_facts().references);
                                    app.invoke_open_reference(i);
                                });
                        } else {
                            app.global::<crate::InspectorData>()
                                .on_open_reference(|_| {});
                        }
                        app.set_facts(facts);
                        if app.get_facts().artist_id.is_empty() && app.get_allow_asset_edit() {
                            app.global::<crate::ArtistHub>().invoke_refresh_ranking();
                        }
                        if let Some(data) = related {
                            data.install(&app, &group, (&items, index as usize), None, pending);
                        }
                    }
                    Err(_) => {
                        related::clear(&app, &group);
                        app.set_creator_fields(Default::default());
                        app.set_facts(Default::default());
                        app.set_facts_failed(true);
                    }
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

pub fn scores(book: &str) -> std::collections::BTreeMap<String, i32> {
    serde_json::from_str(book).unwrap_or_default()
}

pub fn minimum(term: &str) -> Option<i32> {
    let term = term.replace(' ', "").to_lowercase();
    let n = term.trim_end_matches("이상");
    let input = n
        .strip_prefix("별점")
        .or_else(|| n.strip_prefix("평점"))
        .or_else(|| n.strip_prefix("rating"))
        .or_else(|| n.ends_with('점').then_some(n))?;
    input
        .trim_end_matches('점')
        .parse::<i32>()
        .ok()
        .filter(|k| (1..=5).contains(k))
}
