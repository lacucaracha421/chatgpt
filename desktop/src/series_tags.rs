//! Reuse the original desktop suggestion list and tag exclusion transaction.
use super::{
    notify, present, rows, select, Library, SeriesCard, SeriesHub, SeriesOption, Shared, State,
    Trial,
};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, Model};
use std::{cell::Cell, path::PathBuf, rc::Rc, sync::atomic::Ordering};

pub(super) struct Proposal {
    pub tag: String,
    pub samples: Vec<String>,
    count: i32,
    inside: i32,
}
impl Proposal {
    pub(super) fn card(&self) -> SeriesCard {
        SeriesCard {
            kind: "proposal".into(),
            id: self.tag.as_str().into(),
            name: crate::promotion::tag_name(&self.tag).0.into(),
            count: self.count,
            description: format!(
                "PixAI   ·   전체 {}장   ·   이 시리즈 {}장",
                self.count, self.inside
            )
            .into(),
            ..Default::default()
        }
    }
}

// Keep decoded art across refreshes, even if a newly registered character
// shifts the proposal rows. The caller clears cards when changing series.
pub(super) fn cards(
    current: slint::ModelRc<SeriesCard>,
    state: &State,
) -> impl Iterator<Item = SeriesCard> + '_ {
    let mut art = current
        .iter()
        .filter(|row| row.kind == "proposal" && row.cover.size().width > 0)
        .map(|row| (row.id, (row.cover, row.mosaic)))
        .collect::<std::collections::HashMap<_, _>>();
    state
        .proposals
        .iter()
        .filter(|p| !state.postponed.contains(&p.tag))
        .map(move |p| {
            let mut row = p.card();
            if let Some((cover, mosaic)) = art.remove(&row.id) {
                row.cover = cover;
                row.mosaic = mosaic;
            }
            row
        })
}

fn request(
    db: &Library,
    app: &Trial,
    op: &'static str,
    data: Value,
    done: impl FnOnce(Trial, Result<Value, &'static str>) + 'static,
) {
    db.write(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            {
                editor.inner.discovery(op, &data)
            }
            #[cfg(not(feature = "home-account"))]
            {
                let _ = (editor, op, data);
                Err("읽기 전용")
            }
        },
        done,
    );
}

pub(super) fn load(app: &Trial, db: &Library, state: Shared, generation: usize) {
    let Some(root) = db.root.clone() else {
        return;
    };
    let writer = (db.writer)();
    let series = app.get_series_id().to_string();
    #[cfg(feature = "home-account")]
    if let Some(owner) = writer.clone() {
        // Confirm counts use the same recognition, tag and recheck queue as the PC.
        // Do not hold up the gallery or suggestion cards while it is computed.
        let (tx, rx) = futures_channel::oneshot::channel();
        let id = series.clone();
        std::thread::spawn(move || {
            let _ = tx.send(owner.inner.series_confirm_count(&id));
        });
        let weak = app.as_weak();
        let pending = state.clone();
        slint::spawn_local(async move {
            let Ok(count) = rx.await else { return };
            let Some(app) = weak.upgrade() else { return };
            if pending.borrow().generation == generation
                && !app.get_private_mode()
                && !app.get_safe_only()
            {
                app.global::<SeriesHub>()
                    .set_confirm_count(count.map_or(-1, |n| n as i32));
            }
        })
        .unwrap();
    }
    let (send, recv) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        #[cfg(feature = "home-account")]
        let result = crate::library::account_connection(&root)
            .ok_or("라이브러리 열기 실패")
            .and_then(|(reader, _guards)| {
                app_lib::library::MemoEditor::series_cards(
                    writer.as_ref().map(|e| &e.inner),
                    &reader,
                    &series,
                )
            })
            .map(|rows| {
                rows.into_iter()
                    .map(|(tag, count, inside, samples)| Proposal {
                        tag,
                        samples,
                        count: count as i32,
                        inside: inside as i32,
                    })
                    .collect::<Vec<_>>()
            });
        #[cfg(not(feature = "home-account"))]
        let result = {
            let _ = (root, writer, series);
            Err::<Vec<Proposal>, _>("읽기 전용")
        };
        let _ = send.send(result);
    });
    let weak = app.as_weak();
    slint::spawn_local(async move {
        let Ok(result) = recv.await else {
            return;
        };
        let Some(app) = weak.upgrade() else {
            return;
        };
        let mut st = state.borrow_mut();
        if st.generation != generation || app.get_private_mode() || app.get_safe_only() {
            return;
        }
        let result = match result {
            Ok(v) => v,
            Err(message) => {
                notify(&app, message, vec![]);
                return;
            }
        };
        st.proposals = result;
        if !app.get_series_loading() {
            let ui = app.global::<SeriesHub>();
            if ui.get_filter() == "unclassified" && !st.hidden {
                // An unchanged count does not trigger another visible-range request.
                // Keep the loaded covers when no proposals have changed.
                let cards = ui.get_cards();
                let mut previous = cards.iter().filter(|r| r.kind == "proposal");
                let changed = st
                    .proposals
                    .iter()
                    .filter(|p| !st.postponed.contains(&p.tag))
                    .any(|p| {
                        previous
                            .next()
                            .is_none_or(|r| r.id.as_str() != p.tag || r.count != p.count)
                    })
                    || previous.next().is_some();
                if changed {
                    let loaded = cards.iter().take_while(|r| r.kind != "proposal").count();
                    let mut next = cards.iter().take(loaded).collect::<Vec<_>>();
                    next.extend(self::cards(cards.clone(), &st));
                    ui.set_proposal_count((next.len() - loaded) as i32);
                    ui.set_cards(rows(next.into_iter()));
                    ui.set_art_revision(ui.get_art_revision().wrapping_add(1));
                }
            } else {
                ui.set_proposal_count(
                    st.proposals
                        .iter()
                        .filter(|p| !st.postponed.contains(&p.tag))
                        .count() as i32,
                );
            }
        }
    })
    .unwrap();
}

pub(super) fn photos(
    app: &Trial,
    st: &State,
    path: Option<PathBuf>,
    samples: Vec<(usize, Vec<String>)>,
) {
    let Some(path) = path else {
        return;
    };
    if samples.is_empty() {
        return;
    }
    let weak = app.as_weak();
    let window = st.window.clone();
    let generation = window.load(Ordering::Relaxed);
    let cards = app.global::<SeriesHub>().get_cards();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let mut result = Vec::new();
        for (slot, ids) in samples {
            let mut pics = Vec::new();
            for id in ids {
                if window.load(Ordering::Relaxed) != generation {
                    return;
                }
                if let Ok(Some(item)) = crate::library::refresh(&path, &id) {
                    if let Ok(pic) = crate::loader::decode(
                        None,
                        &crate::layout::Images::catalog(vec![item]),
                        0,
                        false,
                    ) {
                        pics.push(pic);
                    }
                }
            }
            result.push((slot, pics));
        }
        let _ = tx.send(result);
    });
    slint::spawn_local(async move {
        let Ok(data) = rx.await else {
            return;
        };
        let Some(app) = weak.upgrade() else {
            return;
        };
        if app.get_private_mode() || app.get_safe_only() {
            return;
        }
        for (i, pics) in data {
            let Some(mut card) = cards.row_data(i) else {
                continue;
            };
            if pics.is_empty() {
                continue;
            }
            card.mosaic = rows(pics.into_iter().map(Image::from_rgb8));
            card.cover = card.mosaic.row_data(0).unwrap_or_default();
            cards.set_row_data(i, card);
        }
    })
    .unwrap();
}

fn valid(app: &Trial) -> bool {
    app.get_allow_asset_edit()
        && !app.get_private_mode()
        && !app.get_safe_only()
        && !app.get_series_id().is_empty()
        && app.get_folder_id() == app.get_series_id()
}

pub(super) fn attach(app: &Trial, db: Rc<Library>, state: Shared) {
    let hub = app.global::<SeriesHub>();
    let (weak, shared, writer) = (app.as_weak(), state.clone(), db.clone());
    hub.on_proposal_action(move |op, slot| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        if !valid(&app) || ui.get_saving() || app.get_loading() || app.get_series_loading() {
            return;
        }
        let mut st = shared.borrow_mut();
        if op == "toggle" || op == "resume" {
            if op == "resume" {
                st.postponed.clear();
            }
            st.hidden = op == "toggle" && ui.get_show_proposals();
            if ui.get_filter() != "unclassified" {
                drop(st);
                select(&app, "unclassified", "");
            } else {
                present(&app, &st);
            }
            return;
        }
        if op == "open" || op == "options" {
            if let Some(row) = ui
                .get_cards()
                .row_data(slot as usize)
                .filter(|r| r.kind == "proposal")
            {
                if !st.proposals.iter().any(|p| p.tag == row.id.as_str()) {
                    return;
                }
                if op == "options" {
                    ui.set_target(row);
                    ui.invoke_ask("proposal".into());
                } else {
                    drop(st);
                    app.global::<crate::Organizer>().invoke_proposal(
                        app.get_series_id(),
                        app.get_folder_name(),
                        row.id,
                        false,
                    );
                }
            }
            return;
        }
        let row = ui.get_target();
        if ui.get_dialog() != "proposal" || !st.proposals.iter().any(|p| p.tag == row.id.as_str()) {
            return;
        }
        match op.as_str() {
            "postpone" => {
                st.postponed.insert(row.id.to_string());
                ui.invoke_close();
                present(&app, &st);
            }
            "ignore" => {
                let generation = st.generation;
                let next = shared.clone();
                ui.set_saving(true);
                request(
                    &writer,
                    &app,
                    "ignore",
                    json!({"tag":row.id.as_str()}),
                    move |app, response| {
                        let ui = app.global::<SeriesHub>();
                        ui.set_saving(false);
                        let mut st = next.borrow_mut();
                        if st.generation != generation || !valid(&app) {
                            return;
                        }
                        if let Err(e) = response {
                            ui.set_problem(e.into());
                            return;
                        }
                        st.proposals.retain(|p| p.tag != row.id.as_str());
                        ui.invoke_close();
                        present(&app, &st);
                    },
                );
            }
            "register" | "merge" => {
                drop(st);
                ui.invoke_close();
                app.global::<crate::Organizer>().invoke_proposal(
                    app.get_series_id(),
                    app.get_folder_name(),
                    row.id,
                    op == "merge",
                );
            }
            _ => {}
        }
    });

    let weak = app.as_weak();
    let version = Rc::new(Cell::new(0usize));
    hub.on_tag_action(move |op, i| {
        let app = weak.unwrap();
        let ui = app.global::<SeriesHub>();
        if !valid(&app) || ui.get_saving() {
            return;
        }
        let id = ui.get_target().id;
        if op == "open" && ui.get_dialog() == "character" {
            ui.invoke_ask("tags".into());
            ui.set_linked_tags(Default::default());
            ui.set_excluded_tags(Default::default());
            ui.set_confirm_tag(-1);
        }
        if ui.get_dialog() != "tags" {
            return;
        }
        if op == "close" {
            ui.invoke_ask("character".into());
            return;
        }
        if op == "cancel" {
            ui.set_confirm_tag(-1);
            return;
        }
        if ui.get_tag_loading() && op != "open" {
            return;
        }
        let mut data = json!({"target":id.as_str()});
        let action = match op.as_str() {
            "unlink" | "confirm" => {
                let Some(row) = ui.get_linked_tags().row_data(i as usize) else {
                    return;
                };
                let Ok(count) = row.id.parse::<u64>() else {
                    return;
                };
                if count > 0 && (op != "confirm" || ui.get_confirm_tag() != i) {
                    ui.set_confirm_tag(i);
                    return;
                }
                data["tag"] = row.name.as_str().into();
                data["pending"] = count.into();
                "unlink"
            }
            "relink" => {
                let Some(tag) = ui.get_excluded_tags().row_data(i as usize) else {
                    return;
                };
                data["tag"] = tag.as_str().into();
                "relink"
            }
            "open" | "reload" => "tags",
            _ => return,
        };
        ui.set_saving(action != "tags");
        ui.set_tag_loading(true);
        ui.set_problem(Default::default());
        ui.set_confirm_tag(-1);
        let current = version.get() + 1;
        version.set(current);
        let ticket = version.clone();
        let db2 = db.clone();
        let next = state.clone();
        request(&db, &app, action, data, move |app, result| {
            if ticket.get() != current {
                return;
            }
            let ui = app.global::<SeriesHub>();
            if action != "tags" {
                ui.set_saving(false);
            }
            ui.set_tag_loading(false);
            if !valid(&app) || ui.get_dialog() != "tags" || ui.get_target().id != id {
                return;
            }
            match result {
                Err(msg) => {
                    ui.set_problem(msg.into());
                    ui.set_linked_tags(Default::default());
                    ui.set_excluded_tags(Default::default());
                }
                Ok(value) => {
                    ui.set_linked_tags(rows(
                        value["linked"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| {
                                Some(SeriesOption {
                                    name: v["tag"].as_str()?.into(),
                                    id: v["pendingRecommendations"].as_u64()?.to_string().into(),
                                    ..Default::default()
                                })
                            }),
                    ));
                    ui.set_excluded_tags(rows(
                        value["excluded"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v.as_str().map(Into::into)),
                    ));
                    if action != "tags" {
                        let generation = next.borrow().generation;
                        load(&app, &db2, next, generation);
                    }
                }
            }
        });
    });
}
