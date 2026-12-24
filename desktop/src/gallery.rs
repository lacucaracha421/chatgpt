use super::{
    captions::{self, Captions},
    details, find, inspect,
    layout::{self, Images},
    library::{self, Query},
    loader, places, related, Folder, Trial,
};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, VecModel};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    hash::{BuildHasher, RandomState},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

fn model<T: 'static + Clone>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

// A random order must survive paging and changing the view options.
fn bind_shuffle(app: &Trial) -> Rc<Cell<u64>> {
    let seed = Rc::new(Cell::new(RandomState::new().hash_one(0u64)));
    let update = seed.clone();
    app.on_reshuffle(move || update.set(RandomState::new().hash_one(0u64)));
    seed
}

pub(crate) fn current_query(
    app: &Trial,
    text: &str,
    favorite: bool,
    oldest: bool,
    shuffle_seed: u64,
) -> Query {
    let sort_mode = match (oldest, app.get_sort_mode()) {
        (true, _) => 1,
        (false, 1) => 0,
        (false, mode) => mode,
    };
    Query {
        area: app.get_area(),
        group_id: app.get_group_id().to_string(),
        search: text.trim().into(),
        together: app.global::<crate::SeriesHub>().get_together().to_string(),
        rated: inspect::minimum(text).map(|threshold| {
            let book = app.global::<crate::InspectorData>().get_ratings();
            inspect::scores(&book)
                .into_iter()
                .filter_map(|(id, n)| (n >= threshold).then_some(id))
                .collect()
        }),
        tags: app
            .get_tag_filters()
            .iter()
            .map(|t| (t.key.into(), t.excluded))
            .collect(),
        favorite,
        folder_id: app.get_folder_id().to_string(),
        series_filter: if app.get_area() == 0
            && !app.get_series_id().is_empty()
            && app.get_series_id() == app.get_folder_id()
        {
            app.global::<crate::SeriesHub>().get_filter().to_string()
        } else {
            String::new()
        },
        series_snapshot: Default::default(),
        direct_only: app.get_direct_only(),
        media_filter: app.get_media_filter(),
        aspect: app.get_aspect(),
        duration_filter: app.get_duration_filter(),
        safe_only: app.get_safe_only(),
        sort_mode,
        after: None,
        shuffle_seed,
    }
}

// When a query changes, rows can move between dates or disappear. Reuse
// decoded thumbnails only for the same content in the new eligible page.
fn remap<K: std::hash::Hash + Eq>(
    app: &Trial,
    old: impl Iterator<Item = K>,
    new: impl Iterator<Item = K>,
) -> ModelRc<slint::Image> {
    let ready: HashMap<_, _> = old
        .zip(app.get_previews().iter())
        .filter(|(_, img)| img.size().width > 0)
        .collect();
    model(
        new.map(|key| ready.get(&key).cloned().unwrap_or_default())
            .collect(),
    )
}

// Session-local data shared by the series shelf, gallery and reference viewer.
#[derive(Clone, Default)]
pub(crate) struct References {
    pub items: Arc<Mutex<Vec<library::Item>>>,
    pub snapshot: Arc<Mutex<library::SeriesSnapshot>>,
    pub overview: Arc<Mutex<Option<library::Series>>>,
}

type FirstPaint = Vec<(usize, slint::SharedPixelBuffer<slint::Rgb8Pixel>)>;

// Use the query worker for a short head start on the first two rows. Keep
// the old grid on screen, never wait for all of a folder's thumbnails.
fn first_paint(page: &library::Page, limit: usize, ready: &HashSet<PathBuf>) -> FirstPaint {
    if limit == 0 {
        return Vec::new();
    }
    let started = std::time::Instant::now();
    let source = Images::catalog(page.items.iter().take(limit).cloned().collect());
    let missing: Vec<_> = page
        .items
        .iter()
        .take(limit)
        .enumerate()
        .filter(|(_, item)| item.preparation == 0 && !ready.contains(&item.thumbnail))
        .map(|(i, _)| i)
        .collect();
    loader::decode_batch(&source, &missing, || {
        started.elapsed() >= Duration::from_millis(7)
    })
}

fn display(
    app: &Trial,
    source: Images,
    query: Query,
    more: bool,
    media: Media,
    previous: &Mutex<Option<Images>>,
    references: References,
    initial: FirstPaint,
) {
    app.invoke_cancel_peek();
    let previous = previous.lock().unwrap().replace(source.clone());
    // A post has its own preview indices, unrelated to the previous page.
    let cached = if !app.get_private_mode() && !app.get_post_mode() {
        match (&previous, &source) {
            (Some(Images::Sample(old)), Images::Sample(new)) => {
                Some(remap(app, old.iter(), new.iter()))
            }
            (Some(Images::Catalog(old)), Images::Catalog(new)) => Some(remap(
                app,
                old.read().unwrap().iter().map(|r| &r.thumbnail),
                new.read().unwrap().iter().map(|r| &r.thumbnail),
            )),
            _ => None,
        }
    } else {
        None
    };
    if let Some(model) = &cached {
        for (i, pixels) in initial {
            if model
                .row_data(i)
                .is_some_and(|image| image.size().width == 0)
            {
                model.set_row_data(i, slint::Image::from_rgb8(pixels));
            }
        }
    }
    app.set_current(-1);
    app.set_loaded(-1);
    app.set_original(Default::default());
    app.set_failed(false);
    let restore_offset = app.get_keep_position().then(|| app.get_scroll_position());
    app.set_keep_position(false);
    app.invoke_scroll_to(0.);
    app.set_menu_index(-1);
    let snapshot = query.clone();
    app.set_query(query.search.into());
    app.set_favorite(query.favorite);
    app.set_folder_id(query.folder_id.into());
    app.set_direct_only(query.direct_only);
    app.set_media_filter(query.media_filter);
    app.set_aspect(query.aspect);
    app.set_displayed_safe(query.safe_only);
    app.set_sort_mode(query.sort_mode);
    app.set_oldest(query.sort_mode == 1);

    app.set_more(more);
    app.set_extending(false);
    app.set_tail_error(false);
    app.set_displayed_tags(app.get_tag_filters());
    app.set_displayed_area(query.area);
    app.set_displayed_group(query.group_id.into());
    app.set_loading(false);
    let windows = layout::attach(app, &source);
    app.invoke_clear_selection();
    if let (Media::Catalog(root, _), Images::Catalog(items)) = (&media, &source) {
        bind_tail(app, root.clone(), items.clone(), snapshot);
    }
    if let Some(y) = restore_offset {
        app.invoke_scroll_to(y);
    }
    let preview = app.get_open_preview();
    let open_index = if query.area == 4 && !preview.is_empty() && !app.get_private_mode() {
        match &source {
            Images::Sample(ids) => ids.iter().position(|id| id.to_string() == preview.as_str()),
            Images::Catalog(items) => items
                .read()
                .unwrap()
                .iter()
                .position(|item| item.id == preview.as_str()),
        }
    } else {
        None
    };
    app.set_open_preview(Default::default());
    let group = related::Group::default();
    let revisit = crate::rediscover::bind(app);
    if let Media::Catalog(root, _) = &media {
        crate::asset_actions::transfer::bind_viewer(app, root.clone(), revisit.clone());
        crate::home_picks::bind_viewer(app, root.clone(), revisit.clone());
    }
    media.bind(app, source.clone(), windows.clone(), group.clone(), cached);
    if let Some(index) = open_index {
        app.invoke_open_at(index as i32);
    }
    let weak = app.as_weak();
    let return_to_settings = Cell::new(false);
    app.on_post_image(move |index| {
        let app = weak.unwrap();
        if index < 0 {
            if app.get_post_mode() {
                let cached = app.get_page_previews();
                app.set_page_previews(Default::default());
                app.set_post_mode(false);
                media.bind(
                    &app,
                    source.clone(),
                    windows.clone(),
                    group.clone(),
                    Some(cached),
                );
                app.set_selected(app.get_page_selection());
                let report = app.global::<crate::Transfer>();
                if !report.get_result().is_empty() && !app.get_private_mode() {
                    report.set_open(true);
                }
                app.invoke_read_facts(app.get_facts_index());
                if return_to_settings.replace(false)
                    && !app.get_pending_refresh()
                    && !app.get_private_mode()
                {
                    let ui = app.global::<crate::SeriesHub>();
                    ui.invoke_manage(ui.get_target());
                }
            }
            return;
        }
        let ui = app.global::<crate::SeriesHub>();
        let post = if let Some(post) = revisit.take() {
            post
        } else if ui.get_dialog() == "character" && !app.get_post_mode() {
            let items = references.items.lock().unwrap();
            if app.get_private_mode()
                || app.get_loading()
                || ui.get_saving()
                || index as usize >= items.len()
                || items.len() != ui.get_refs().row_count()
            {
                return;
            }
            app.set_siblings(model(
                ui.get_refs()
                    .iter()
                    .map(|r| crate::PostImage {
                        title: r.name,
                        cover: r.cover,
                        active: false,
                    })
                    .collect(),
            ));
            ui.invoke_close();
            return_to_settings.set(true);
            Images::catalog(items.clone())
        } else {
            if app.get_facts_index() < 0
                || app.get_facts_index() != app.get_facts_owner()
                || index as usize >= app.get_siblings().row_count()
            {
                return;
            }
            let Some(post) = group.borrow().clone() else {
                return;
            };
            post
        };
        if !app.get_post_mode() {
            app.set_page_selection(app.get_selected());
            app.set_page_previews(app.get_previews());
            app.set_post_mode(true);
        }
        let thumbs = model(app.get_siblings().iter().map(|r| r.cover).collect());
        media.bind(&app, post, Default::default(), group.clone(), Some(thumbs));
        app.invoke_open_at(index);
        app.invoke_read_facts(app.get_facts_index());
    });
}

// Only extend native models owned by this session. Replacing them would
// discard pointer capture, selected rows, active video and the original cache.
fn append<T: Clone + 'static>(model: ModelRc<T>, values: impl Iterator<Item = T>) {
    model
        .as_any()
        .downcast_ref::<VecModel<T>>()
        .expect("gallery vector")
        .extend(values);
}

fn bind_tail(app: &Trial, root: PathBuf, items: layout::Catalog, query: Query) {
    let weak = app.as_weak();
    app.on_load_more(move || {
        let app = weak.unwrap();
        if !app.get_can_extend() || app.get_extending() {
            return;
        }
        let mut next = query.clone();
        next.after = items.read().unwrap().last().map(|item| item.id.clone());
        if next.after.is_none() {
            return;
        }
        let root = root.clone();
        let session = app.get_session();
        app.set_tail_error(false);
        app.set_extending(true);
        let weak = app.as_weak();
        let items = items.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(library::page(&root, &next));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            if session != app.get_session() {
                return;
            }
            app.set_extending(false);
            if !app.get_can_extend() {
                return;
            }
            let Ok(Ok(page)) = result else {
                app.set_tail_error(true);
                app.set_pending_next(false);
                return;
            };
            let started = std::time::Instant::now();
            let start = app.get_total();
            let rows = page.items;
            app.set_more(page.more);
            if !rows.is_empty() {
                append(
                    app.get_video_lengths(),
                    rows.iter().map(|r| {
                        r.duration_ms
                            .map(details::duration)
                            .unwrap_or_default()
                            .into()
                    }),
                );
                append(app.get_video_states(), rows.iter().map(|r| r.preparation));
                append(app.get_likes(), rows.iter().map(|r| r.favorite));
                append(
                    app.global::<crate::SeriesHub>().get_marks(),
                    rows.iter().map(|r| r.class_mark.as_str().into()),
                );
                append(
                    app.get_titles(),
                    rows.iter().map(|r| r.title.as_str().into()),
                );
                append(app.get_details(), rows.iter().map(details::catalog));
                append(app.get_marks(), rows.iter().map(|_| false));
                append(app.get_previews(), rows.iter().map(|_| Default::default()));
                items.write().unwrap().extend(rows);
                app.invoke_reflow(app.get_grid_width(), app.get_layout_height());
                app.invoke_preload(app.get_day());
                super::bench::APPEND_TIME.set(started.elapsed());
            }
            if !page.more {
                app.set_matching_count(app.get_total());
            }
            // The viewer may wait on an earlier item when the ones after it went to Trash.
            if app.get_pending_next() && app.get_current() >= 0 && app.get_total() > start {
                app.invoke_open_at(start);
            }
            app.set_pending_next(false);
        })
        .unwrap();
    });
}

type Updates = Arc<Mutex<HashMap<String, library::Item>>>;

enum Media {
    Sample {
        fixture: Option<PathBuf>,
        captions: Rc<Captions>,
        bench: bool,
    },
    Catalog(PathBuf, Updates),
}

impl Media {
    // Reuse the standard viewer, privacy and refresh paths for a post. The
    // page layout, scroll anchor and checked items remain owned by the gallery.
    fn bind(
        &self,
        app: &Trial,
        source: Images,
        windows: layout::Windows,
        group: related::Group,
        cached: Option<ModelRc<slint::Image>>,
    ) {
        app.set_extending(false);
        app.set_pending_next(false);
        app.set_session(app.get_session() + 1);
        app.set_failed(false);
        let (root, fixture) = match (self, &source) {
            (
                Self::Sample {
                    fixture,
                    captions,
                    bench,
                },
                Images::Sample(ids),
            ) => {
                app.set_total(ids.len() as i32);
                let position = |id: usize| {
                    if *bench {
                        -1
                    } else {
                        ids.iter().position(|i| *i == id).map_or(-1, |p| p as i32)
                    }
                };
                app.set_masked_index(position(2));
                let mut lengths = vec![SharedString::default(); ids.len()];
                if let Some(label) = lengths.get_mut(position(4) as usize) {
                    *label = details::duration(4000).into();
                }
                app.set_video_states(model(vec![0; ids.len()]));
                app.set_video_lengths(model(lengths));
                app.global::<crate::SeriesHub>().set_marks(model(vec![]));
                app.set_likes(model(ids.iter().copied().map(captions::liked).collect()));
                captions.bind(app, ids.clone());
                app.set_details(details::samples(
                    ids,
                    fixture.clone(),
                    *bench,
                    app.get_has_sound(),
                ));
                (None, fixture.clone())
            }
            (Self::Catalog(root, updates), Images::Catalog(items)) => {
                // Keep F5 metadata across temporary changes of viewer source.
                let refreshed = updates.lock().unwrap();
                let data = items.read().unwrap();
                let rows: Vec<_> = data
                    .iter()
                    .map(|item| refreshed.get(&item.id).unwrap_or(item))
                    .collect();
                app.set_total(data.len() as i32);
                app.set_video_states(model(rows.iter().map(|row| row.preparation).collect()));
                app.set_video_lengths(model(
                    rows.iter()
                        .map(|row| {
                            row.duration_ms
                                .map(details::duration)
                                .unwrap_or_default()
                                .into()
                        })
                        .collect(),
                ));
                bind_catalog_video(app, items.clone());
                app.global::<crate::SeriesHub>().set_marks(model(rows.iter().map(|r|r.class_mark.as_str().into()).collect()));
                app.set_likes(model(rows.iter().map(|i| i.favorite).collect()));
                app.set_titles(model(
                    rows.iter()
                        .map(|item| SharedString::from(item.title.as_str()))
                        .collect(),
                ));
                app.set_details(model(rows.into_iter().map(details::catalog).collect()));
                bind_refresh(app, root.clone(), items.clone(), updates.clone());
                (Some(root.clone()), None)
            }
            _ => unreachable!("media and image source must match"),
        };
        crate::asset_actions::bind(app, source.clone());
        inspect::bind(app, root, source.clone(), group, fixture.clone());
        loader::attach(app, fixture, source, windows, cached);
    }
}

// The same player owns hover, viewer, drops and Home playback. Resolve the
// selected asset off the UI thread and hold its validated file until release.
fn bind_catalog_video(app: &Trial, items: layout::Catalog) {
    let weak = app.as_weak();
    let session = app.get_session();
    let generation = Rc::new(Cell::new(0u64));
    let guard = Rc::new(Cell::new(None));
    app.on_play_video(move |play| {
        let app = weak.unwrap();
        let serial = generation.get() + 1;
        generation.set(serial);
        if !play {
            app.invoke_play_drop_video(Default::default());
            guard.set(None);
            return;
        }
        let index = app.get_current().max(app.get_hover_video());
        let Some(item) = items.read().unwrap().get(index as usize).cloned() else {
            return;
        };
        if !app.get_can_play_drop() {
            app.set_video_error(true);
            return;
        }
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let file = item.video_file().and_then(|(path, file)| {
                crate::drop_preview::video_path(&path).map(|path| (path, file))
            });
            let _ = tx.send(file);
        });
        let weak = app.as_weak();
        let generation = generation.clone();
        let guard = guard.clone();
        slint::spawn_local(async move {
            let result = rx.await.ok().flatten();
            let Some(app) = weak.upgrade() else { return };
            if app.get_session() != session
                || generation.get() != serial
                || app.get_private_mode()
                || app.get_safe_only()
                || app.get_current().max(app.get_hover_video()) != index
            {
                return;
            }
            if let Some((path, file)) = result {
                guard.set(Some(file));
                app.invoke_play_drop_video(path.into());
            } else {
                app.set_video_error(true);
            }
        })
        .unwrap();
    });
}

fn sample_in_folder(id: usize, folder: &str, direct: bool) -> bool {
    match folder {
        "landscape" => id % 4 == 0 || (!direct && id % 4 != 3),
        "mountains" => id % 4 == 1,
        "water" => id % 4 == 2,
        "sky" => id % 4 == 3,
        _ => false,
    }
}

pub fn sample(app: &Trial, fixture: Option<PathBuf>, bench: bool) {
    crate::index_tree::sample(app, fixture.clone());
    super::comics::attach(app, None, false);
    super::works::attach(app, None, None);
    super::home::attach(app, None, fixture.clone(), Default::default(), None);
    find::attach(app, None, fixture.clone());
    places::attach(app, None, fixture.clone());
    let captions = Captions::new();
    let weak = app.as_weak();
    app.on_request_folders(move || {
        let app = weak.unwrap();
        if app.get_private_mode() {
            return;
        }
        let entries = [
            ("landscape", "풍경", 0),
            ("mountains", "산", 1),
            ("water", "호수", 1),
            ("sky", "하늘", 0),
        ];
        let rows = entries
            .into_iter()
            .map(|(id, name, depth)| Folder {
                id: id.into(),
                name: name.into(),
                series: id == "mountains",
                pinned: false,
                container: false,
                originals: false,
                icon_key: if id == "water" { "photo" } else { "" }.into(),
                color_key: if id == "water" { "cyan" } else { "" }.into(),
                kind: if depth == 0 { "root" } else { "work" }.into(),
                depth,
                count: (0..1008)
                    .filter(|i| !app.get_safe_only() || !matches!(*i, 2 | 4))
                    .filter(|i| sample_in_folder(*i, id, false))
                    .count() as i32,
                ..Default::default()
            })
            .collect();
        app.set_folders(model(rows));
        app.set_folders_ready(true);
    });
    let weak = app.as_weak();
    let previous = Arc::new(Mutex::new(None));
    let shuffle_seed = bind_shuffle(app);
    app.on_browse(move |text, favorite, oldest, _| {
        let app = weak.unwrap();
        let query = current_query(&app, &text, favorite, oldest, shuffle_seed.get());
        let mut ids = captions.search(&query, bench);
        if !query.folder_id.is_empty() {
            Arc::make_mut(&mut ids)
                .retain(|id| sample_in_folder(*id, &query.folder_id, query.direct_only));
        }
        if query.area != 0 {
            Arc::make_mut(&mut ids).retain(|id| places::matches(*id, &query));
        }
        if !query.tags.is_empty() {
            Arc::make_mut(&mut ids).retain(|id| {
                query
                    .tags
                    .iter()
                    .all(|(key, excluded)| related::sample_matches(*id, key) != *excluded)
            });
        }
        display(
            &app,
            Images::Sample(ids),
            query,
            false,
            Media::Sample {
                fixture: fixture.clone(),
                captions: captions.clone(),
                bench,
            },
            &previous,
            Default::default(),
            Vec::new(),
        );
    });
    app.invoke_browse(Default::default(), false, false, 0);
    app.invoke_request_folders();
}

fn bind_folders(app: &Trial, root: PathBuf) {
    let pending = Arc::new(AtomicBool::new(false));
    let shown = Cell::new(false);
    let revision = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let weak = app.as_weak();
    app.on_request_folders(move || {
        let app = weak.unwrap();
        let safe_only = app.get_safe_only();
        if shown.replace(safe_only) != safe_only {
            app.global::<crate::IndexTree>()
                .set_groups(Default::default());
            app.set_folders(Default::default());
            app.set_folders_ready(false);
        }
        if app.get_private_mode()
            || app.get_folders_ready()
            || pending.swap(true, Ordering::Relaxed)
        {
            return;
        }
        app.set_folders_error(false);
        let revision = revision.clone();
        let epoch = revision.fetch_add(1, Ordering::Relaxed) + 1;
        let root = root.clone();
        let pending = pending.clone();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let result = library::folders(&root, safe_only);
            let groups = if !safe_only && result.as_ref().is_ok_and(|v| v.iter().any(|f| f.series))
            {
                library::series_groups(&root).unwrap_or_default()
            } else {
                Vec::new()
            };
            let count_weak = weak.clone();
            let needs_counts = !groups.is_empty();
            let _ = weak.upgrade_in_event_loop(move |app| {
                pending.store(false, Ordering::Relaxed);
                if app.get_safe_only() != safe_only {
                    app.invoke_request_folders();
                    return;
                }
                if app.get_private_mode() {
                    return;
                }
                match result {
                    Ok(rows) => {
                        app.global::<crate::IndexTree>().set_groups(model(
                            groups
                                .into_iter()
                                .enumerate()
                                .map(|(i, (owner, key, name))| Folder {
                                    group_index: i as i32,
                                    id: format!("character-group:{key}").into(),
                                    name: name.into(),
                                    group_key: key.into(),
                                    owner: owner.into(),
                                    icon_key: "users".into(),
                                    count: -1,
                                    ..Default::default()
                                })
                                .collect(),
                        ));
                        app.set_folders(model(
                            rows.into_iter()
                                .map(|entry| Folder {
                                    id: entry.id.into(),
                                    name: entry.name.into(),
                                    depth: entry.depth,
                                    count: entry.count,
                                    series: entry.series,
                                    pinned: entry.pinned,
                                    container: entry.container,
                                    originals: entry.originals,
                                    kind: entry.kind.into(),
                                    icon_key: entry.icon_key.into(),
                                    color_key: entry.color_key.into(),
                                    ..Default::default()
                                })
                                .collect(),
                        ));
                        app.set_folders_ready(true);
                    }
                    Err(_) => app.set_folders_error(true),
                }
            });
            #[cfg(feature = "home-account")]
            if needs_counts {
                let Some((mut reader, _guards)) = library::account_connection(&root) else {
                    return;
                };
                if let Ok(counts) = library::series_group_counts(&mut reader) {
                    let _ = count_weak.upgrade_in_event_loop(move |app| {
                        if revision.load(Ordering::Relaxed) != epoch
                            || app.get_private_mode()
                            || app.get_safe_only()
                        {
                            return;
                        }
                        let model = app.global::<crate::IndexTree>().get_groups();
                        for (i, mut group) in model.iter().enumerate() {
                            // The background folder pass can finish after the
                            // active shelf has already published projected counts.
                            if group.owner == app.get_series_id() && !app.get_series_loading() {
                                if group.count >= 0 {
                                    continue;
                                }
                                let hub = app.global::<crate::SeriesHub>();
                                let current = hub.get_current();
                                let active = (current.kind == "group" && current.id == group.group_key)
                                    .then_some(current)
                                    .or_else(|| hub.get_cards().iter().find(|c| {
                                        c.kind == "group" && c.id == group.group_key
                                    }));
                                if let Some(card) = active {
                                    group.count = card.count;
                                    model.set_row_data(i, group);
                                    continue;
                                }
                            }
                            group.count = counts.get(group.group_key.as_str()).copied().unwrap_or(0);
                            model.set_row_data(i, group);
                        }
                    });
                }
            }
        });
    });
}

pub fn library(app: &Trial, root: PathBuf) {
    library_session(app, root, false);
}

#[cfg(all(windows, feature = "home-account"))]
mod lite_clip;

pub fn library_session(app: &Trial, root: PathBuf, interactive: bool) {
    let cache = if interactive {
        super::works::previews::Cache::open(&root)
    } else {
        None
    };
    // Open the shared edit session before any background catalog readers.
    #[cfg(feature = "home-account")]
    let writer = if interactive && app.get_server_enabled() {
        crate::server::attach(app, &root)
    } else {
        None
    };
    #[cfg(not(feature = "home-account"))]
    let writer = None;
    #[cfg(all(windows, feature = "home-account"))]
    if interactive && app.get_allow_asset_edit() {
        if let Err(error) = lite_clip::attach(app, root.clone(), writer.as_ref()) {
            eprintln!("Lite Clip unavailable: {error}");
        }
    }
    crate::index_tree::library(app, root.clone());
    app.set_library(true);
    app.set_library_location(root.to_string_lossy().as_ref().into());
    // The interactive view may already be masked before its first library frame.
    super::comics::attach(app, Some(root.clone()), interactive);
    super::works::attach(app, Some(root.clone()), cache);
    let references = References::default();
    super::home::attach(app, Some(root.clone()), None, references.clone(), writer);
    find::attach(app, Some(root.clone()), None);
    places::attach(app, Some(root.clone()), None);
    bind_folders(app, root.clone());
    app.invoke_request_folders();
    let weak = app.as_weak();
    let previous = Arc::new(Mutex::new(None));
    let shuffle_seed = bind_shuffle(app);
    app.on_browse(move |text, favorite, oldest, page| {
        let app = weak.unwrap();
        if app.get_loading() || app.get_current() >= 0 || page < 0 {
            return;
        }
        app.set_loading(true);
        let root = root.clone();
        let weak = app.as_weak();
        let previous = previous.clone();
        let references = references.clone();
        let mut requested = app.invoke_sync_series();
        if app.get_organize_series() {
            app.set_organize_series(false);
            if !app.get_series_id().is_empty() && app.get_series_id() == app.get_folder_id() {
                requested = "unclassified".into();
            }
        }
        let mut query = current_query(&app, &text, favorite, oldest, shuffle_seed.get());
        if !requested.is_empty() {
            if query.series_filter != requested.as_str() {
                query.together.clear();
            }
            query.series_filter = requested.to_string();
        }
        if !query.series_filter.is_empty() {
            query.series_snapshot = references.snapshot.lock().unwrap().clone();
        }
        let loaded = if app.get_keep_position() {
            app.get_total() as usize
        } else {
            0
        };
        let epoch = app.get_preview_epoch();
        let mut ready = HashSet::new();
        let mut limit = 0;
        if query.area == 0
            && !app.get_keep_position()
            && !app.get_private_mode()
            && !app.get_post_mode()
        {
            if let Some(Images::Catalog(items)) = previous.lock().unwrap().as_ref() {
                limit = app.get_columns().clamp(3, 12) as usize * 2;
                let start = app
                    .get_days()
                    .row_data(app.get_day() as usize)
                    .map_or(0, |day| day.first as usize);
                let previews = app.get_previews();
                for (index, item) in items
                    .read()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(limit)
                {
                    if previews
                        .row_data(index)
                        .is_some_and(|img| img.size().width > 0)
                    {
                        ready.insert(item.thumbnail.clone());
                    }
                }
            }
        }
        let series_total =
            (query.series_filter == "all" && !app.get_keep_position() && app.get_folders_ready())
                .then(|| {
                    app.get_folders()
                        .iter()
                        .find(|f| f.id.as_str() == query.folder_id)
                        .map(|f| f.count)
                })
                .flatten();
        let target = (query.area == 4)
            .then(|| app.get_open_preview().to_string())
            .filter(|s| !s.is_empty());
        let overview = app
            .global::<crate::SeriesHub>()
            .get_overview_pending()
            .then(|| {
                let root = root.clone();
                let folder = query.folder_id.clone();
                let safe = query.safe_only;
                std::thread::spawn(move || library::overview_people(&root, &folder, safe))
            });
        std::thread::spawn(move || {
            let mut result = library::reload(&root, &query, loaded, series_total);
            if let Some(id) = target {
                while let Ok(page) = &result {
                    if !page.more || page.items.iter().any(|item| item.id == id) {
                        break;
                    }
                    let limit = page.items.len().saturating_mul(2);
                    result = library::reload(&root, &query, limit, series_total);
                }
            }
            let mut initial = result
                .as_ref()
                .map(|p| first_paint(p, limit, &ready))
                .unwrap_or_default();
            let overview = overview.map(|handle| {
                // A failed listing must remain retryable even while the catalog is locked.
                if result.is_err() {
                    return library::Series::default();
                }
                handle.join().ok().and_then(Result::ok).unwrap_or_default()
            });
            let _ = weak.upgrade_in_event_loop(move |app| {
                // Folder clicks remain available while SQLite is reading.
                // Discard the superseded page (including a late failure) and
                // start only the last requested folder, never one thread per click.
                if query.area == 0
                    && (app.get_folder_id().as_str() != query.folder_id
                        || !app.global::<crate::SeriesHub>().get_requested().is_empty())
                {
                    app.set_loading(false);
                    app.set_keep_position(false);
                    app.invoke_browse(Default::default(), false, app.get_oldest(), 0);
                    return;
                }
                let page = match result {
                    Ok(page) => {
                        app.set_listing_error(Default::default());
                        page
                    }
                    Err(reason) => {
                        // Install an empty page for this scope. Old rows must not
                        // remain selectable under a different folder or filter.
                        app.set_keep_position(false);
                        let message = match reason.as_str() {
                            library::BUSY_ERROR => {
                                "라이브러리 사용 중 · 잠시 후 다시 시도"
                            }
                            library::WAL_ERROR => {
                                "Lakomics에서 라이브러리를 연 후 다시 시도"
                            }
                            _ => "에셋 목록 불러오기 실패",
                        };
                        app.set_listing_error(message.into());
                        eprintln!("{reason}");
                        library::Page {
                            items: Vec::new(),
                            more: false,
                            matching: None,
                        }
                    }
                };
                if epoch != app.get_preview_epoch() || query.safe_only != app.get_safe_only() {
                    initial.clear();
                }
                if let Some(data) = overview {
                    *references.overview.lock().unwrap() = Some(
                        if query.safe_only == app.get_safe_only() && !app.get_private_mode() {
                            data
                        } else {
                            Default::default()
                        },
                    );
                    app.invoke_display_series(Default::default());
                } else if !requested.is_empty() {
                    app.invoke_display_series(requested);
                }
                app.set_matching_count(page.matching.unwrap_or(-1));
                let items = Images::catalog(page.items);
                display(
                    &app,
                    items,
                    query,
                    page.more,
                    Media::Catalog(root, Default::default()),
                    &previous,
                    references,
                    initial,
                );
                if app.get_listing_error().is_empty() {
                    app.global::<crate::SeriesHub>().invoke_arrived();
                }
            });
        });
    });
    // Enter Home before the asset request sets its busy flag and before the first frame.
    if interactive {
        app.invoke_show_home(Default::default());
    }
    app.invoke_browse(Default::default(), false, app.get_oldest(), 0);
}

fn bind_refresh(app: &Trial, root: PathBuf, items: layout::Catalog, updates: Updates) {
    let weak = app.as_weak();
    let session = app.get_session();
    app.set_refreshing(false);
    app.on_refresh_item(move |index| {
        let view = weak.unwrap();
        let visible = if view.get_current() >= 0 {
            view.get_current() == index && !view.get_hidden_item()
        } else {
            view.get_facts_index() == index && index >= 0 && !view.get_private_mode()
        };
        if !visible || view.get_refreshing() {
            return;
        }
        let Some(id) = items
            .read()
            .unwrap()
            .get(index as usize)
            .map(|item| item.id.clone())
        else {
            return;
        };
        view.set_refreshing(true);
        view.set_refreshed(false);
        let root = root.clone();
        let handle = view.as_weak();
        let safe_only = view.get_safe_only();
        let updates = updates.clone();
        std::thread::spawn(move || {
            let fresh = library::refresh_gallery(&root, &id, safe_only);
            let _ = handle.upgrade_in_event_loop(move |app| {
                if app.get_session() != session {
                    return;
                }
                app.set_refreshing(false);
                match fresh {
                    Ok(Some(row)) => {
                        updates.lock().unwrap().insert(id, row.clone());
                        app.invoke_read_facts(app.get_facts_index());
                        app.get_details()
                            .set_row_data(index as usize, details::catalog(&row));
                        app.get_titles()
                            .set_row_data(index as usize, row.title.into());
                        app.get_likes().set_row_data(index as usize, row.favorite);
                        if app.get_current() == index && !app.get_private_mode() {
                            app.set_refreshed(true);
                            let weak = app.as_weak();
                            Timer::single_shot(Duration::from_secs(1), move || {
                                if let Some(view) = weak.upgrade() {
                                    view.set_refreshed(false);
                                }
                            });
                        }
                    }
                    _ => {
                        if !app.get_private_mode() {
                            app.invoke_toggle_privacy();
                        }
                        app.set_catalog_error(true);
                    }
                }
            });
        });
    });
}
