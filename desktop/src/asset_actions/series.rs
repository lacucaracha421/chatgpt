//! Route the folder shelf, gallery filter and editor through the same series id.
//! The gallery owns paging. Here we only decode visible covers and open references.
use super::{notify, AssetActions, Library, Trial};
use crate::{
    layout::Images,
    library::{self, Item, Series, SeriesEntry},
    loader, SeriesCard, SeriesHub, SeriesOption,
};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

#[path = "directory.rs"]
mod directory;
#[path = "../extras.rs"]
mod extras;
#[path = "../reference.rs"]
mod reference;
#[path = "../series_tags.rs"]
mod tags;

fn rows<T: Clone + 'static>(items: impl Iterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items.collect::<Vec<_>>()))
}

fn card(entry: &SeriesEntry) -> SeriesCard {
    SeriesCard {
        id: entry.id.as_str().into(),
        owner_id: entry.owner_id.as_str().into(),
        owner_name: entry.owner_name.as_str().into(),
        name: entry.name.as_str().into(),
        kind: if entry.is_group {
            "group"
        } else if entry.extras {
            "extras"
        } else {
            "character"
        }
        .into(),
        group_id: entry.group_id.as_str().into(),
        count: entry.count,
        manual: entry.manual,
        enabled: entry.enabled,
        description: entry.description.as_str().into(),
        appearance: entry.appearance.as_str().into(),
        thumbnail_id: entry.thumbnail_id.as_str().into(),
        references: entry.references.len() as i32,
        ..Default::default()
    }
}

#[derive(Default)]
struct State {
    data: Series,
    overview: Option<String>,
    owner: String,
    safe: bool,
    generation: usize,
    covers: Arc<AtomicUsize>,
    window: Arc<AtomicUsize>,
    register: String,
    token: String,
    selection: Vec<String>,
    preview: serde_json::Value,
    request: usize,
    proposals: Vec<tags::Proposal>,
    proposals_open: bool,
    postponed: std::collections::HashSet<String>,
    group_edit: Option<GroupEdit>,
}

struct GroupEdit {
    owner: String,
    id: String,
    revision: Option<i64>,
    original: Vec<bool>,
}

type Shared = Rc<RefCell<State>>;

fn group_editor(app: &Trial, shared: &Shared) {
    let state = shared.clone();
    let weak = app.as_weak();
    app.global::<SeriesHub>().on_choose_members(move |id| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        let mut st = state.borrow_mut();
        let revision = st
            .data
            .entries
            .iter()
            .find(|e| e.is_group && e.id == id.as_str())
            .map(|e| e.group_revision);
        let choices = st
            .data
            .entries
            .iter()
            .filter(|e| {
                !e.is_group && !e.extras && (e.group_id.is_empty() || e.group_id == id.as_str())
            })
            .map(|e| SeriesOption {
                name: e.name.as_str().into(),
                id: e.id.as_str().into(),
                checked: !e.group_id.is_empty(),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        let original: Vec<_> = choices.iter().map(|v| v.checked).collect();
        ui.set_group_count(original.iter().filter(|&&v| v).count() as i32);
        ui.set_group_changed(false);
        ui.set_group_choices(ModelRc::new(VecModel::from(choices)));
        st.group_edit = Some(GroupEdit {
            owner: st.owner.clone(),
            id: id.to_string(),
            revision,
            original,
        });
    });
    let state = shared.clone();
    let weak = app.as_weak();
    app.global::<SeriesHub>().on_toggle_member(move |i| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        if ui.get_saving()
            || !ui.get_editable()
            || app.get_private_mode()
            || app.get_safe_only()
            || !matches!(ui.get_dialog().as_str(), "group" | "group-create")
        {
            return;
        }
        let st = state.borrow();
        let Some(draft) = &st.group_edit else {
            return;
        };
        let choices = ui.get_group_choices();
        let Some(mut row) = choices.row_data(i as usize) else {
            return;
        };
        row.checked = !row.checked;
        ui.set_group_count(ui.get_group_count() + if row.checked { 1 } else { -1 });
        choices.set_row_data(i as usize, row);
        ui.set_group_changed(
            choices
                .iter()
                .map(|r| r.checked)
                .ne(draft.original.iter().copied()),
        );
    });
}

fn options(app: &Trial) {
    let ui = app.global::<SeriesHub>();
    let mut path = Vec::<String>::new();
    ui.set_destinations(rows(app.get_folders().iter().filter_map(|f| {
        path.truncate(f.depth as usize);
        path.push(f.name.to_string());
        (f.series && f.id != app.get_series_id()).then(|| SeriesOption {
            id: f.id,
            name: path.join("  ›  ").into(),
            ..Default::default()
        })
    })));
}

fn card_with_art<'a>(
    cards: ModelRc<SeriesCard>,
    prior: &'a Series,
) -> impl FnMut(&SeriesEntry) -> SeriesCard + 'a {
    // Retain only visible artwork. A new filter can reorder the same cards
    // and a later count snapshot can replace a preliminary mosaic.
    let mut ready = cards
        .iter()
        .filter(|r| r.kind != "proposal" && r.cover.size().width > 0)
        .map(|r| (r.id.clone(), r))
        .collect::<std::collections::HashMap<_, _>>();
    move |entry| {
        let mut row = card(entry);
        if let Some(old) = ready.remove(&row.id) {
            if old.kind == row.kind
                && old.owner_id == row.owner_id
                && prior
                    .entries
                    .iter()
                    .find(|e| e.id == entry.id && e.is_group == entry.is_group)
                    .is_some_and(|e| {
                        e.covers
                            .iter()
                            .map(|c| (&c.id, &c.thumbnail))
                            .eq(entry.covers.iter().map(|c| (&c.id, &c.thumbnail)))
                    })
            {
                row.cover = old.cover;
                row.mosaic = old.mosaic;
            }
        }
        row
    }
}

fn present(app: &Trial, state: &State) {
    present_with_art(app, state, &state.data);
}

fn present_with_art(app: &Trial, state: &State, prior: &Series) {
    let ui = app.global::<SeriesHub>();
    let filter = ui.get_filter();
    let active = filter.split_once(':').and_then(|(mode, id)| {
        state
            .data
            .entries
            .iter()
            .find(|e| e.id == id && e.is_group == (mode == "group"))
    });
    ui.set_current(active.map(card).unwrap_or_default());
    let group = active
        .map(|e| {
            if e.is_group {
                e.id.as_str()
            } else {
                &e.group_id
            }
        })
        .unwrap_or("");
    let shelf_group = group;
    let entries = &state.data.entries;
    ui.set_group_name(
        entries
            .iter()
            .find(|e| e.is_group && e.id == group)
            .map(|e| e.name.as_str().into())
            .unwrap_or_default(),
    );
    ui.set_member_count(
        entries
            .iter()
            .filter(|e| {
                !e.extras && !e.is_group && (shelf_group.is_empty() || e.group_id == shelf_group)
            })
            .count() as i32,
    );
    ui.set_has_extras(
        entries
            .iter()
            .any(|e| e.extras && e.group_id == shelf_group),
    );
    let source = if ui.get_editable() && active.is_none_or(|e| e.extras || e.is_group) {
        state
            .data
            .entries
            .iter()
            .find(|e| e.extras && e.group_id == group && e.count > 0)
    } else {
        None
    };
    ui.invoke_extras_scope(source.map(|e| e.id.as_str()).unwrap_or_default().into());
    let show = state.proposals_open;
    ui.set_show_proposals(show);
    ui.set_proposal_count(
        state
            .proposals
            .iter()
            .filter(|p| !state.postponed.contains(&p.tag))
            .count() as i32,
    );
    ui.set_postponed(state.postponed.len() as i32);
    let proposals = tags::cards(ui.get_cards(), state).filter(|_| show);
    ui.set_cards(rows(
        state
            .data
            .entries
            .iter()
            .filter(|e| shelf_group.is_empty() || e.group_id == shelf_group)
            .map(card_with_art(ui.get_cards(), prior))
            .chain(proposals),
    ));
}

#[derive(Clone, Copy)]
enum Art {
    Peek(usize),
    Cover(usize, usize, usize),
    Reference(usize),
    Hero,
}
fn decode(app: &Trial, state: &State, work: Vec<(Art, Item)>) {
    if work.is_empty() {
        return;
    }
    let weak = app.as_weak();
    let owner = state.owner.clone();
    let safe = state.safe;
    let shelf = matches!(work.first(), Some((Art::Cover(..) | Art::Peek(_), _)));
    let version = if shelf {
        state.window.clone()
    } else {
        state.covers.clone()
    };
    let generation = version.load(Ordering::Relaxed);
    let ui = app.global::<SeriesHub>();
    let target = ui.get_target().id.to_string();
    let scope = ui.get_filter().to_string();
    std::thread::spawn(move || {
        let (kinds, items): (Vec<_>, Vec<_>) = work.into_iter().unzip();
        let source = Images::catalog(items);
        let ids: Vec<_> = (0..kinds.len()).collect();
        let stale = || version.load(Ordering::Relaxed) != generation;
        for batch in ids.chunks(if shelf { 8 } else { 1 }) {
            if stale() {
                return;
            }
            let decoded: Vec<_> = loader::decode_batch(&source, batch, stale)
                .into_iter()
                .map(|(i, pixels)| (kinds[i], pixels))
                .collect();
            if decoded.is_empty() {
                continue;
            }
            let (owner, version, target, scope) = (
                owner.clone(),
                version.clone(),
                target.clone(),
                scope.clone(),
            );
            if weak
                .upgrade_in_event_loop(move |app| {
                    if version.load(Ordering::Relaxed) != generation
                        || app.get_series_id().as_str() != owner
                        || app.get_private_mode()
                        || app.get_safe_only() != safe
                    {
                        return;
                    }
                    let ui = app.global::<SeriesHub>();
                    for (kind, pixels) in decoded {
                        let image = Image::from_rgb8(pixels);
                        match kind {
                            Art::Cover(i, slot, count) if ui.get_filter().as_str() == scope => {
                                let cards = ui.get_cards();
                                if let Some(mut row) = cards.row_data(i) {
                                    if slot == 0 {
                                        row.cover = image.clone();
                                    }
                                    if count > 1 {
                                        if row.mosaic.row_count() != count {
                                            row.mosaic = rows((0..count).map(|_| Image::default()));
                                        }
                                        row.mosaic.set_row_data(slot, image);
                                    }
                                    cards.set_row_data(i, row);
                                }
                            }
                            Art::Peek(i) if ui.get_filter().as_str() == scope => {
                                let cards = ui.get_peek_people();
                                if let Some(mut row) = cards.row_data(i) {
                                    row.cover = image;
                                    cards.set_row_data(i, row);
                                }
                            }
                            Art::Reference(i)
                                if ui.get_target().id.as_str() == target
                                    && !ui.get_dialog().is_empty() =>
                            {
                                let refs = ui.get_refs();
                                if let Some(mut row) = refs.row_data(i) {
                                    row.cover = image;
                                    refs.set_row_data(i, row);
                                }
                            }
                            Art::Hero => ui.set_hero(image),
                            _ => {}
                        }
                    }
                })
                .is_err()
            {
                break;
            }
        }
    });
}

fn publish_shelf(app: &Trial, st: &State, prior: &Series) {
    let ui = app.global::<SeriesHub>();
    let data = &st.data;
    // The global folder pass knows durable links only. Once the shelf is
    // ready, publish its deduplicated counts including current estimates.
    if !app.get_series_loading() && !app.get_safe_only() {
        let groups = app.global::<crate::IndexTree>().get_groups();
        for (i, mut group) in groups.iter().enumerate() {
            if group.owner != app.get_series_id() {
                continue;
            }
            if let Some(entry) = data.entries.iter().find(|e| {
                e.is_group && e.id == group.group_key.as_str()
            }) {
                group.count = entry.count;
                groups.set_row_data(i, group);
            }
        }
    }
    ui.set_folder_ids(rows(data.folders.iter().map(|id| id.as_str().into())));
    ui.set_groups(rows(data.entries.iter().filter(|e| e.is_group).map(|e| {
        SeriesOption {
            id: e.id.as_str().into(),
            name: e.name.as_str().into(),
            ..Default::default()
        }
    })));
    ui.set_members(rows(
        data.entries
            .iter()
            .filter(|e| !e.is_group && !e.extras)
            .map(card),
    ));
    st.window.fetch_add(1, Ordering::Relaxed);
    present_with_art(app, st, prior);
    ui.set_art_revision(ui.get_art_revision().wrapping_add(1));
}

fn reset_shelf(app: &Trial, registered: bool) {
    let ui = app.global::<SeriesHub>();
    let id = app.get_folder_id();
    ui.set_cross(false);
    ui.set_together(Default::default());
    ui.set_filter(if registered { "all" } else { "" }.into());
    ui.set_cards(Default::default());
    ui.set_members(Default::default());
    ui.set_folder_ids(Default::default());
    ui.set_member_count(0);
    ui.set_confirm_count(-1);
    ui.set_has_extras(false);
    ui.set_show_proposals(false);
    ui.set_groups(Default::default());
    ui.set_refs(Default::default());
    ui.set_current(Default::default());
    ui.set_group_name(Default::default());
    ui.set_target(Default::default());
    ui.set_hero(Default::default());
    ui.set_total(
        app.get_folders()
            .iter()
            .find(|f| f.id == id)
            .map_or(-1, |f| f.count),
    );
    ui.set_extras(-1);
    ui.set_confirmed(-1);
    ui.set_estimated(-1);
    ui.set_can_undo(false);
    ui.set_unclassified(-1);
    ui.set_needs_review(0);
    ui.set_excluded(0);
    ui.set_editable(false);
}

fn publish_overview(app: &Trial, st: &mut State, data: Series) {
    let ui = app.global::<SeriesHub>();
    let prior = std::mem::replace(&mut st.data, data);
    st.window.fetch_add(1, Ordering::Relaxed);
    if st.data.entries.is_empty() {
        ui.set_directory(false);
    }
    ui.set_name(app.get_folder_name());
    ui.set_member_count(st.data.entries.len() as i32);
    ui.set_cards(rows(
        st.data
            .entries
            .iter()
            .map(card_with_art(ui.get_cards(), &prior)),
    ));
    ui.set_cross(!st.data.entries.is_empty());
    ui.set_art_revision(ui.get_art_revision().wrapping_add(1));
}

fn sync(
    app: &Trial,
    library: &Rc<Library>,
    shared: &Shared,
    snapshot: &std::sync::Mutex<library::SeriesSnapshot>,
) -> SharedString {
    let Some(path) = library.root.clone() else {
        return Default::default();
    };
    let ui = app.global::<SeriesHub>();
    let id = app.get_folder_id();
    let safe = app.get_safe_only();
    let registered = app.get_area() == 0
        && !id.is_empty()
        && (app.get_folders().iter().any(|f| f.id == id && f.series)
            || (!app.get_folders_ready() && app.get_series_id() == id));
    let mut st = shared.borrow_mut();
    // The overview and its thumbnails must describe the same subtree, even
    // when entering a series parent through the search palette.
    let mut parent_series = false;
    if !registered && app.get_area() == 0 && !id.is_empty() {
        let folders = app.get_folders();
        let mut branch = folders.iter().skip_while(|f| f.id != id);
        if let Some(parent) = branch.next() {
            parent_series = branch
                .take_while(|f| f.depth > parent.depth)
                .any(|f| f.series);
            if parent_series {
                app.set_direct_only(false);
            }
        }
    }
    let retained = ui.get_retain_shelf();
    ui.set_overview_pending(false);
    ui.set_retain_shelf(false);
    let same = registered && st.owner == id.as_str() && safe == st.safe;
    let requested = ui.get_requested();
    ui.set_requested(Default::default());
    if same && !app.get_keep_position() && (!app.get_series_loading() || ui.get_staging()) {
        // Keep the displayed shelf and its geometry until the matching
        // gallery page is ready. A later click can supersede this request.
        return requested;
    }
    let overview = (!registered
        && app.get_area() == 0
        && (id.is_empty() || parent_series || !app.get_folders_ready()))
    .then(|| id.to_string());
    let same_scope = !registered
        && !retained
        && st.owner.is_empty()
        && st.overview == overview
        && safe == st.safe;
    if same_scope
        && !app.get_keep_position()
        && (ui.get_cards().row_count() > 0 || overview.is_none())
    {
        return Default::default();
    }
    // Edits reload the current overview. Keep its cards until the replacement
    // arrives, including when the new result really contains no characters.
    let refreshing = same_scope && overview.is_some() && ui.get_cross();
    // A parent may use either shelf. Keep the current strip until the gallery
    // worker can commit the new people and pictures in one event-loop turn.
    let pending = overview.as_ref().is_some_and(|folder| !folder.is_empty());
    let retain = pending
        && !refreshing
        && safe == st.safe
        && (retained || ui.get_cross() || !st.owner.is_empty());
    ui.set_overview_pending(pending);
    ui.set_retain_shelf(retain);
    st.overview.clone_from(&overview);
    if !same && !refreshing {
        ui.set_directory(false);
    }
    let classification = library::SeriesSnapshot::default();
    *snapshot.lock().unwrap() = classification.clone();
    ui.invoke_extras_scope(Default::default());
    if !same {
        st.proposals.clear();
        ui.set_proposal_count(0);
        let actions = app.global::<AssetActions>();
        if !actions.get_group_undo().is_empty() {
            actions.set_group_undo(Default::default());
            actions.set_message(Default::default());
        }
        st.proposals_open = false;
        st.postponed.clear();
        ui.set_postponed(0);
    }
    st.generation += 1;
    let generation = st.generation;
    st.covers.fetch_add(1, Ordering::Relaxed);
    st.window.fetch_add(1, Ordering::Relaxed);
    if !same && !refreshing {
        st.owner = if registered {
            id.to_string()
        } else {
            String::new()
        };
        st.data = Series::default();
        st.safe = safe;
        app.set_series_id(st.owner.as_str().into());
        ui.set_series_key(st.owner.as_str().into());
        st.preview = Default::default();
        if !retain {
            reset_shelf(app, registered);
        }
    }
    if registered && !requested.is_empty() {
        if ui.get_filter() != requested {
            ui.set_together(Default::default());
        }
        ui.set_filter(requested);
    }
    app.set_series_loading(registered);
    ui.set_staging(registered && !same);
    if registered && !same {
        ui.set_editable(app.get_allow_asset_edit() && !safe);
    }
    if pending {
        return Default::default();
    }
    // All Assets has no fallback folder strip. Keep its larger directory
    // independent so the initial application page need not wait for it.
    if let Some(folder) = overview {
        let weak = app.as_weak();
        let state = shared.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(library::overview_people(&path, &folder, safe));
        });
        slint::spawn_local(async move {
            let Ok(Ok(data)) = rx.await else { return };
            let Some(app) = weak.upgrade() else { return };
            let mut st = state.borrow_mut();
            if generation != st.generation || app.get_safe_only() != safe {
                return;
            }
            publish_overview(&app, &mut st, data);
        })
        .unwrap();
        return Default::default();
    }
    if !registered {
        return Default::default();
    }
    ui.set_name(app.get_folder_name());
    if same && !safe && app.get_allow_asset_edit() {
        tags::load(app, library, shared.clone(), generation);
    }
    let id = id.to_string();
    let state = shared.clone();
    let weak = app.as_weak();
    let (send, recv) = futures_channel::oneshot::channel();
    let (early, preview) = futures_channel::oneshot::channel();
    let (ranked, fallback) = futures_channel::oneshot::channel();
    let library = library.clone();
    std::thread::spawn(move || {
        let mut stages = [early, ranked].into_iter();
        let _ = send.send(library::series(
            &path,
            &id,
            safe,
            classification,
            move |data| {
                if let Some(stage) = stages.next() {
                    let _ = stage.send(data);
                }
            },
        ));
    });
    slint::spawn_local(async move {
        if !same && !safe {
            for (stage, rx) in [preview, fallback].into_iter().enumerate() {
                let Ok(data) = rx.await else { break };
                let Some(app) = weak.upgrade() else { return };
                let ui = app.global::<SeriesHub>();
                let mut st = state.borrow_mut();
                if generation != st.generation {
                    return;
                }
                if !ui.get_staging()
                    || app.get_private_mode()
                    || app.get_safe_only()
                    || app.get_folder_id() != app.get_series_id()
                {
                    break;
                }
                let prior = std::mem::replace(&mut st.data, data);
                publish_shelf(&app, &st, &prior);
                drop(st);
                if stage == 0 && app.get_allow_asset_edit() {
                    tags::load(&app, &library, state.clone(), generation);
                }
            }
        }
        let result = recv.await;
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut st = state.borrow_mut();
        if generation != st.generation || safe != app.get_safe_only() {
            return;
        }
        app.set_series_loading(false);
        app.global::<SeriesHub>().set_staging(false);
        if app.get_private_mode() {
            app.set_pending_refresh(true);
            return;
        }
        let ui = app.global::<SeriesHub>();
        let Ok(Ok(data)) = result else {
            ui.set_editable(false);
            notify(&app, "시리즈 불러오기 실패 · 새로고침 필요", vec![]);
            return;
        };
        let preview = std::mem::replace(&mut st.data, data);
        let data = &st.data;
        ui.set_name(app.get_folder_name());

        ui.set_total(data.all);
        ui.set_extras(data.extras);
        ui.set_confirmed(data.confirmed);
        ui.set_estimated(data.estimated);
        ui.set_unclassified(data.unclassified);
        ui.set_needs_review(data.needs_review);
        ui.set_excluded(data.excluded);
        ui.set_auto_classify(data.auto_classify);
        ui.set_editable(app.get_allow_asset_edit() && !safe);
        options(&app);
        publish_shelf(&app, &st, &preview);
        if let Some(hero) = &data.hero {
            decode(&app, &st, vec![(Art::Hero, hero.clone())]);
        } else {
            ui.set_hero(Default::default());
        }
        drop(st);
        app.global::<crate::Management>()
            .invoke_convert("arrived".into(), -1);
    })
    .unwrap();
    Default::default()
}

fn select(app: &Trial, kind: &str, id: &str) {
    let ui = app.global::<SeriesHub>();
    if app.get_loading()
        || app.get_private_mode()
        || (app.get_series_loading() && !ui.get_staging())
        || ui.get_saving()
        || app.get_current() >= 0
        || app.get_series_id() != app.get_folder_id()
    {
        return;
    }
    let next = match kind {
        "group" => format!("group:{id}"),
        "character" | "extras" if !id.is_empty() => format!("target:{id}"),
        "all" | "confirmed" | "estimated" | "unclassified" | "needs_review" | "excluded"
        | "extras" => kind.to_owned(),
        _ => return,
    };
    if ui.get_filter().as_str() == next {
        return;
    }
    ui.set_requested(next.into());
    app.invoke_cancel_peek();
    app.invoke_finish_asset_command();
    app.invoke_browse(app.get_query(), app.get_favorite(), app.get_oldest(), 0);
}
fn reorder(app: &Trial, a: i32, b: i32, after: bool) {
    let ui = app.global::<SeriesHub>();
    let cards = ui.get_cards();
    let (Some(from), Some(to)) = (cards.row_data(a as usize), cards.row_data(b as usize)) else {
        return;
    };
    if from.kind != to.kind
        || from.id == to.id
        || from.group_id != to.group_id
        || from.kind == "extras"
        || from.kind == "proposal"
    {
        return;
    }
    let mut ids = cards
        .iter()
        .filter(|e| e.kind == from.kind && e.group_id == from.group_id && e.id != from.id)
        .map(|e| e.id.to_string())
        .collect::<Vec<_>>();
    let Some(i) = ids.iter().position(|id| id == to.id.as_str()) else {
        return;
    };
    ids.insert(i + usize::from(after), from.id.to_string());
    ui.invoke_submit(
        if from.kind == "group" {
            "group-order"
        } else {
            "character-order"
        }
        .into(),
        from.group_id,
        serde_json::json!(ids).to_string().into(),
    );
}

fn apply(app: &Trial, library: &Library, state: Shared, op: String, id: String, value: String) {
    let ui = app.global::<SeriesHub>();
    if !app.get_allow_asset_edit()
        || app.get_private_mode()
        || app.get_safe_only()
        || app.get_current() >= 0
        || app.get_loading()
        || app.get_folder_saving()
        || ui.get_saving()
        || (app.get_series_loading() && op != "register")
    {
        return;
    }
    let st = state.borrow();
    let series = if op == "register" {
        st.register.clone()
    } else {
        if !ui.get_editable() || st.owner != app.get_folder_id().as_str() || app.get_area() != 0 {
            return;
        }
        st.owner.clone()
    };
    if series.is_empty() {
        return;
    }
    // A manual entry may have fewer than five references. Reuse the
    // person picker before binding any selected group photos to it.
    if op == "reference-add"
        && ui.get_dialog() == "reference-add"
        && ui.get_target().manual
        && ui.get_target().enabled
    {
        drop(st);
        reference::preview(
            app,
            library,
            state,
            "reference-add-preview",
            series,
            id,
            &value,
        );
        return;
    }
    if matches!(
        op.as_str(),
        "reference-preview"
            | "reference-new-preview"
            | "reference-add-preview"
            | "recommend-preview"
    ) {
        drop(st);
        reference::preview(app, library, state, &op, series, id, &value);
        return;
    }
    let last_excluded = op == "include"
        && ui.get_filter() == "excluded"
        && st.selection.len() as i32 == ui.get_excluded();
    let payload = match op.as_str() {
        "group-save" => {
            let Some(draft) = &st.group_edit else {
                return;
            };
            if series != draft.owner
                || id != draft.id
                || (!id.is_empty() && draft.revision.is_none())
                || !matches!(ui.get_dialog().as_str(), "group" | "group-create")
            {
                ui.set_problem("그룹 정보 변경됨 · 다시 열기".into());
                return;
            }
            let selected = ui
                .get_group_choices()
                .iter()
                .filter(|r| r.checked)
                .map(|r| r.id.to_string())
                .collect::<Vec<_>>();
            serde_json::json!({
                "id":(!id.is_empty()).then_some(&id),
                "seriesId":series,
                "expectedRevision":draft.revision,
                "name":value.trim(),
                "targetIds":selected,
            })
            .to_string()
        }
        "reinforce-undo" | "reinforce-ack" => {
            if ui.get_dialog() != "recommend"
                || ui.get_target().id.as_str() != id
                || ui.get_reviewing()
            {
                return;
            }
            let Some(run) = st.preview["run"]["runId"].as_str() else {
                return;
            };
            run.to_owned()
        }
        "reference-bind" | "reference-new" | "recommend" => {
            let Some(data) = reference::selection(&ui, &st.preview, &op, &id) else {
                return;
            };
            data
        }
        "manual" => {
            serde_json::json!({"displayName":value.trim(),"assetIds":st.selection}).to_string()
        }
        "include" | "exclude" | "reference-add" => serde_json::json!(st.selection).to_string(),
        "reference-remove" => serde_json::json!([value]).to_string(),
        "thumbnail" | "hero" if value == "selected" => {
            let [one] = st.selection.as_slice() else {
                ui.set_problem("이미지 한 장 선택".into());
                return;
            };
            one.clone()
        }
        "convert" => serde_json::json!({"token":st.token,"confirmation":value}).to_string(),
        "move" => serde_json::json!({"token":st.token,"destinationId":value}).to_string(),
        "unregister" => ui.get_summary().to_string(),
        _ => value.trim().to_owned(),
    };
    drop(st);
    let command = op.clone();
    let key = series.clone();
    ui.set_saving(true);
    ui.set_problem(Default::default());
    library.write::<String>(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            return editor.inner.edit_series(&command, &key, &id, &payload);
            #[cfg(not(feature = "home-account"))]
            {
                let _ = (editor, command, key, id, payload);
                Err("읽기 전용")
            }
        },
        move |app, result| {
            let ui = app.global::<SeriesHub>();
            ui.set_saving(false);
            let result = match result {
                Ok(message) => message,
                Err(message) => {
                    if !app.get_private_mode() {
                        if ui.get_dialog().is_empty() {
                            notify(&app, message, vec![]);
                        } else {
                            ui.set_problem(message.into());
                        }
                    }
                    return;
                }
            };
            if let Some(dialog) = op.strip_suffix("-preview") {
                if app.get_private_mode() || ui.get_dialog().is_empty() {
                    return;
                }
                let summary = if dialog == "unregister" {
                    result
                } else {
                    let Ok(preview) = serde_json::from_str::<serde_json::Value>(&result) else {
                        ui.set_problem("변경 내용 확인 불가".into());
                        return;
                    };
                    state.borrow_mut().token =
                        preview["token"].as_str().unwrap_or_default().to_owned();
                    preview["summary"].as_str().unwrap_or_default().to_owned()
                };
                ui.set_summary(summary.into());
                ui.set_dialog(dialog.into());
                return;
            }
            ui.invoke_close();
            ui.set_selection_count(0);
            state.borrow_mut().selection.clear();
            let folders = app.get_folders();
            if matches!(op.as_str(), "register" | "unregister") {
                if let Some((i, mut f)) = folders
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.id.as_str() == series)
                {
                    f.series = op == "register";
                    folders.set_row_data(i, f);
                }
                if op == "unregister" {
                    app.set_series_id(Default::default());
                }
            }
            app.set_folders_ready(false);
            app.invoke_request_counts();
            if app.get_private_mode() || app.get_loading() || app.get_current() >= 0 {
                app.set_pending_refresh(true);
                return;
            }
            app.invoke_finish_asset_command();
            if op == "register" {
                app.invoke_request_folders();
                app.invoke_visit(2, series.as_str().into(), ui.get_register_name());
            } else {
                if last_excluded {
                    ui.set_filter("unclassified".into());
                } else if matches!(
                    op.as_str(),
                    "move" | "convert" | "group-delete" | "group-remove"
                ) {
                    ui.set_filter("all".into());
                }
                app.invoke_reload_assets();
            }
            if matches!(op.as_str(), "group-add" | "group-remove") {
                if series == app.get_series_id().as_str() {
                    let message = if op == "group-add" {
                        "그룹에 넣음"
                    } else {
                        "그룹에서 뺌"
                    };
                    super::notice(&app, message, Vec::new(), result);
                }
            } else {
                notify(&app, &result, vec![]);
            }
        },
    );
}

#[cfg(feature = "home-account")]
fn attach_classification(app: &Trial, library: Rc<Library>) {
    use app_lib::library::character_triage::Undo;
    let last = Rc::new(RefCell::new(None::<Undo>));
    let weak = app.as_weak();
    app.global::<SeriesHub>().on_classify(move |op| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        let undo_reject = op == "undo"
            && app.global::<AssetActions>().get_reject_undo()
            && last.borrow().is_some();
        let external = app.get_series_id().is_empty()
            && ((!app.get_facts().class_series.is_empty() && op == "reject") || undo_reject);
        if (!ui.get_editable() && !external)
            || !app.get_allow_asset_edit()
            || app.get_safe_only()
            || ui.get_saving()
            || app.get_private_mode()
            || app.get_loading()
            || app.get_series_loading()
            || (app.get_series_id().is_empty() && !external)
        {
            return;
        }
        let series = if external {
            app.get_facts().class_series.to_string()
        } else {
            app.get_series_id().to_string()
        };
        if op == "scan" {
            app.global::<crate::Discovery>().invoke_show(series.into());
            return;
        }
        let index = app.get_facts_index();
        let facts = app.get_facts();
        if op != "undo" {
            if index < 0 || index != app.get_facts_owner() || !app.get_reveal_info() {
                return;
            }
            let actions = app.global::<AssetActions>();
            if actions.invoke_asset_id(index) != facts.class_asset || facts.class_asset.is_empty() {
                return;
            }
            if op == "pick" {
                let replace = facts.class_state == "confirmed" && facts.can_clear;
                actions.invoke_character_source(
                    if replace {
                        "character-correct"
                    } else {
                        "character"
                    }
                    .into(),
                    ModelRc::new(VecModel::from(vec![index])),
                    if replace {
                        facts.class_target
                    } else {
                        Default::default()
                    },
                );
                return;
            }
        } else if !ui.get_can_undo() && !undo_reject {
            return;
        }
        let args = (
            facts.class_asset.to_string(),
            facts.class_state.to_string(),
            facts.class_target.to_string(),
            facts.class_hash.to_string(),
            op.to_string(),
        );
        let rejection = op == "reject";
        if undo_reject {
            app.global::<AssetActions>().set_message(Default::default());
        }
        let token = if op == "undo" { last.take() } else { None };
        let last = last.clone();
        let owner = series.clone();
        ui.set_saving(true);
        ui.set_can_undo(false);
        library.write(
            &app,
            move |editor| {
                let (id, state, target, hash, op) = args;
                let result = if let Some(token) = token {
                    editor.inner.undo_classification(token).map(|_| None)
                } else {
                    editor
                        .inner
                        .classify_photo(&series, &id, &state, &target, &hash, &op)
                        .map(Some)
                };
                result.map_err(|e| {
                    eprintln!("classification: {e}");
                    "분류 저장 실패 · 최신 상태 확인 필요"
                })
            },
            move |app, result| {
                let ui = app.global::<SeriesHub>();
                ui.set_saving(false);
                if !external && app.get_series_id().as_str() != owner {
                    return;
                }
                match result {
                    Ok(token) => {
                        ui.set_can_undo(token.is_some());
                        if rejection && token.is_some() {
                            notify(&app, "추정 연결 해제", vec![]);
                            app.global::<AssetActions>().set_reject_undo(true);
                        }
                        last.replace(token);
                    }
                    Err(message) => notify(&app, message, vec![]),
                }
                if app.get_current() >= 0 {
                    app.set_pending_refresh(true);
                    if app.get_facts_index() >= 0 {
                        app.invoke_read_facts(app.get_facts_index());
                    }
                } else {
                    app.invoke_reload_assets();
                }
            },
        );
    });
}

pub(super) fn attach(app: &Trial, library: Rc<Library>, references: crate::gallery::References) {
    #[cfg(feature = "home-account")]
    attach_classification(app, library.clone());
    extras::attach(app, library.clone());
    let shared = Shared::default();
    tags::attach(app, library.clone(), shared.clone());
    group_editor(app, &shared);
    let ui = app.global::<SeriesHub>();
    ui.on_number(|n| {
        let mut digits = n.to_string();
        for pos in (1..digits.len()).rev().skip(2).step_by(3) {
            digits.insert(pos, ',');
        }
        digits.into()
    });
    ui.on_caption(|members, groups, extras, proposals, folders| {
        let mut parts = Vec::new();
        for (label, n) in [
            ("캐릭터", members),
            ("그룹", groups),
            ("기타", i32::from(extras)),
            ("제안", proposals),
            ("폴더", folders),
        ] {
            if n > 0 {
                parts.push(if label == "기타" {
                    label.to_owned()
                } else {
                    format!("{label} {n}")
                });
            }
        }
        parts.join(" · ").into()
    });
    ui.on_folder_indices(|folders, ids| {
        let ids = ids.iter().collect::<std::collections::HashSet<_>>();
        rows(
            folders
                .iter()
                .enumerate()
                .filter_map(|(i, folder)| ids.contains(&folder.id).then_some(i as i32)),
        )
    });
    ui.invoke_close();
    app.set_series_id(Default::default());
    app.set_series_loading(false);
    let (weak, state, source) = (app.as_weak(), shared.clone(), library.clone());
    let view = app.as_weak();
    let preview = shared.clone();
    ui.on_mark(move |index| reference::mark(&view.unwrap(), &preview, index));
    let (view, preview, root) = (app.as_weak(), shared.clone(), library.root.clone());
    ui.on_page(move |i| reference::page(&view.unwrap(), preview.clone(), root.clone(), i));
    let snapshot = references.snapshot.clone();
    app.on_sync_series(move || sync(&weak.unwrap(), &source, &state, &snapshot));
    let (weak, state) = (app.as_weak(), shared.clone());
    app.on_register_series(move |id, name| {
        let app = weak.unwrap();
        if app.get_safe_only() {
            notify(&app, "등록 전 등급 필터 해제 필요", vec![]);
            return;
        }
        let ui = app.global::<SeriesHub>();
        state.borrow_mut().register = id.to_string();
        ui.set_register_name(name);
        ui.invoke_ask("register".into());
    });
    let (weak, state) = (app.as_weak(), shared.clone());
    let (view, draft) = (app.as_weak(), shared.clone());
    ui.on_compose(move |selected| {
        let app = view.unwrap();
        let hub = app.global::<SeriesHub>();
        if !hub.get_editable()
            || hub.get_saving()
            || app.get_loading()
            || app.get_series_loading()
            || app.get_private_mode()
        {
            return;
        }
        let ids = if selected {
            if hub.get_dialog() != "selection" || draft.borrow().selection.is_empty() {
                return;
            }
            draft.borrow().selection.clone()
        } else {
            vec![]
        };
        hub.invoke_close();
        crate::promotion::create(
            &app,
            app.get_series_id().to_string(),
            hub.get_selected_group().to_string(),
            ids,
            String::new(),
            String::new(),
            Default::default(),
        );
    });
    app.on_series_selection(move |indices| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        if !ui.get_editable()
            || app.get_loading()
            || app.get_private_mode()
            || app.get_series_loading()
        {
            return;
        }
        let actions = app.global::<AssetActions>();
        let ids = indices
            .iter()
            .map(|i| actions.invoke_asset_id(i).to_string())
            .collect::<Vec<_>>();
        if ids.is_empty() || ids.iter().any(String::is_empty) {
            return;
        }
        ui.set_selection_count(ids.len() as i32);
        state.borrow_mut().selection = ids;
        ui.set_name(app.get_folder_name());
        ui.invoke_ask("selection".into());
    });
    let (weak, state) = (app.as_weak(), shared.clone());
    let overview = references.overview.clone();
    app.on_display_series(move |filter| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        if let Some(data) = overview.lock().unwrap().take() {
            if ui.get_retain_shelf() {
                reset_shelf(&app, false);
            }
            ui.set_retain_shelf(false);
            ui.set_overview_pending(false);
            publish_overview(&app, &mut state.borrow_mut(), data);
        } else if !filter.is_empty() && ui.get_filter() != filter {
            ui.set_together(Default::default());
            ui.set_filter(filter);
            present(&app, &state.borrow());
        }
    });
    let weak = app.as_weak();
    let visits = directory::Visits::default();
    directory::attach(app, visits.clone(), library.clone(), references.clone());
    ui.on_select(move |kind, id| {
        let app = weak.unwrap();
        let hub = app.global::<SeriesHub>();
        if app.get_loading() || app.get_private_mode() {
            return;
        }
        let leaving = hub
            .get_directory()
            .then(|| (hub.get_cards(), hub.get_member_count()));
        if kind == "character" {
            *visits.borrow_mut().entry(id.clone()).or_default() += 1;
        }
        if hub.get_cross() {
            let owner = if kind == "group" {
                id.clone()
            } else {
                let Some(card) = hub.get_cards().iter().find(|c| c.id == id) else {
                    return;
                };
                card.owner_id
            };
            if let Some(folder) = app.get_folders().iter().find(|f| f.id == owner && f.series) {
                let requested = if kind == "group" {
                    "all".to_string()
                } else {
                    format!("target:{id}")
                };
                hub.set_requested(requested.into());
                app.invoke_visit(2, folder.id, folder.name);
            }
        } else {
            select(&app, &kind, &id);
        }
        if let Some((cards, count)) = leaving {
            if app.get_loading() {
                hub.set_departing_count(count);
                hub.set_departing(cards);
            }
            hub.set_directory(false);
        }
    });
    let weak = app.as_weak();
    ui.on_back(move || {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        let group = ui.get_current().group_id;
        ui.invoke_select(if group.is_empty() { "all" } else { "group" }.into(), group);
    });
    let weak = app.as_weak();
    ui.on_reorder(move |a, b, after| reorder(&weak.unwrap(), a, b, after));
    ui.on_search(|op, q, options, members| {
        let q = q.trim().to_lowercase();
        let matches =
            |i: usize, name: SharedString| name.to_lowercase().contains(&q).then_some(i as i32);
        if op == "thumbnail" || op == "reference-add" {
            rows(
                members
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| matches(i, r.name)),
            )
        } else {
            rows(
                options
                    .iter()
                    .enumerate()
                    .filter_map(|(i, r)| matches(i, r.name)),
            )
        }
    });
    let (weak, state) = (app.as_weak(), shared.clone());
    let path = library.root.clone();
    let peek_app = app.as_weak();
    app.global::<SeriesHub>().on_preview_group(move |id| {
        let app = peek_app.unwrap();
        let hub = app.global::<SeriesHub>();
        hub.set_peek_people(rows(hub.get_members().iter().filter(|m| m.group_id == id)));
    });
    let peek_app = app.as_weak();
    let peek = shared.clone();
    ui.on_preview_art(move |first, end| {
        let app = peek_app.unwrap();
        if app.get_private_mode() {
            return;
        }
        let st = peek.borrow();
        let hub = app.global::<SeriesHub>();
        st.window.fetch_add(1, Ordering::Relaxed);
        let work = hub
            .get_peek_people()
            .iter()
            .enumerate()
            .take(end.max(0) as usize)
            .skip(first.max(0) as usize)
            .filter(|(_, c)| c.cover.size().width == 0)
            .filter_map(|(i, c)| {
                let entry = st.data.entries.iter().find(|e| e.id == c.id.as_str())?;
                Some((Art::Peek(i), entry.covers.first()?.clone()))
            })
            .collect();
        decode(&app, &st, work);
    });
    ui.on_visible_range(move |first, end| {
        let app = weak.unwrap();
        if app.get_private_mode() {
            return;
        }
        let ui = app.global::<SeriesHub>();
        let st = state.borrow();
        let cards = ui.get_cards();
        st.window.fetch_add(1, Ordering::Relaxed);
        let mut work = Vec::new();
        let mut samples = Vec::new();
        let directory = ui.get_directory();
        let visible: std::collections::HashSet<_> = if directory {
            ui.get_visible_members().iter().collect()
        } else {
            ui.get_deck()
                .iter()
                .skip(first.max(0) as usize)
                .take((end - first).max(0) as usize)
                .collect()
        };
        for (i, mut c) in cards.iter().enumerate() {
            let show = visible.contains(&(i as i32)) || (!directory && c.kind == "group");
            if !show {
                if c.cover.size().width > 0 {
                    c.cover = Image::default();
                    c.mosaic = Default::default();
                    cards.set_row_data(i, c);
                }
            } else if c.kind == "proposal" {
                if c.cover.size().width == 0 {
                    if let Some(p) = st.proposals.iter().find(|p| p.tag == c.id.as_str()) {
                        samples.push((i, p.samples.clone()));
                    }
                }
            } else if let Some(entry) = st.data.entries.iter().find(|r| r.id == c.id.as_str()) {
                for (slot, item) in entry.covers.iter().enumerate() {
                    if (slot == 0 && c.cover.size().width > 0)
                        || c.mosaic
                            .row_data(slot)
                            .is_some_and(|img| img.size().width > 0)
                    {
                        continue;
                    }
                    work.push((Art::Cover(i, slot, entry.covers.len()), item.clone()));
                }
            }
        }
        decode(&app, &st, work);
        tags::photos(&app, &st, path.clone(), samples);
    });
    let (weak, state) = (app.as_weak(), shared.clone());
    ui.on_view_reference(move |i| weak.unwrap().invoke_open_reference(i));
    let weak = app.as_weak();
    ui.on_inspect(move |_, id| {
        let app = weak.unwrap();
        if app.get_private_mode() {
            return;
        }
        let ui = app.global::<SeriesHub>();
        let st = state.borrow();
        let Some(entry) = st.data.entries.iter().find(|r| r.id == id.as_str()) else {
            return;
        };
        references
            .items
            .lock()
            .unwrap()
            .clone_from(&entry.references);
        ui.set_refs(rows(entry.references.iter().map(|r| SeriesOption {
            id: r.id.as_str().into(),
            name: r.title.as_str().into(),
            ..Default::default()
        })));
        options(&app);
        decode(
            &app,
            &st,
            entry
                .references
                .iter()
                .enumerate()
                .map(|(i, r)| (Art::Reference(i), r.clone()))
                .collect(),
        );
    });
    let weak = app.as_weak();
    ui.on_submit(move |op, id, value| {
        apply(
            &weak.unwrap(),
            &library,
            shared.clone(),
            op.to_string(),
            id.to_string(),
            value.to_string(),
        )
    });
}
