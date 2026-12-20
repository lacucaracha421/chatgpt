//! Image-specific tag overrides. Keep browsing and editing as separate actions.
use super::{related, AssetActions, Library, Trial};
use crate::{library, Metadata, TagChip};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, collections::HashSet, rc::Rc};

#[derive(Default)]
struct Draft {
    revision: u64,
    asset: SharedString,
    entries: Vec<(library::Tag, i32)>,
    undo: Option<(String, bool)>,
}

fn normalize(text: &str) -> String {
    text.chars()
        .filter(|&c| c != '_' && !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

fn search(app: &Trial, entries: &[(library::Tag, i32)]) {
    let ui = app.global::<Metadata>();
    let query = normalize(&ui.get_tag_query());
    ui.set_tag_results(Default::default());
    if query.is_empty() {
        return;
    }
    let present: HashSet<_> = app.get_tags().iter().map(|t| t.key.to_string()).collect();
    let mut hits = vec![];
    for (tag, count) in entries {
        if present.contains(&tag.key) {
            continue;
        }
        let rank = [&tag.label, &tag.key]
            .into_iter()
            .filter_map(|name| {
                let key = normalize(name);
                key.find(&query).map(|at| {
                    if key == query {
                        0
                    } else if at == 0 {
                        1
                    } else {
                        2
                    }
                })
            })
            .min();
        if let Some(rank) = rank {
            hits.push((rank, -count, tag));
        }
    }
    hits.sort_by_key(|(rank, count, tag)| (*rank, *count, &tag.key));
    let results = hits
        .into_iter()
        .take(6)
        .map(|(_, _, tag)| TagChip {
            label: tag.label.as_str().into(),
            key: tag.key.as_str().into(),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    ui.set_tag_results(ModelRc::new(VecModel::from(results)));
}

fn asset(app: &Trial) -> SharedString {
    let index = app.get_facts_index();
    if index < 0
        || index != app.get_facts_owner()
        || app.get_private_mode()
        || !app.get_allow_asset_edit()
    {
        return Default::default();
    }
    app.global::<AssetActions>().invoke_asset_id(index)
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let weak = app.as_weak();
    let draft = Rc::new(RefCell::new(Draft::default()));
    app.global::<Metadata>().on_tag_action(move |action, key| {
        let app = weak.unwrap();
        let ui = app.global::<Metadata>();
        if action == "close" {
            let revision = draft.borrow().revision + 1;
            draft.replace(Draft {
                revision,
                ..Default::default()
            });
            ui.set_tag_open(false);
            ui.set_tag_busy(false);
            ui.set_tag_query(Default::default());
            ui.set_tag_message(Default::default());
            ui.set_tag_results(Default::default());
            ui.set_tag_undo(false);
            return;
        }
        let Some(root) = library.root.clone() else {
            return;
        };
        let id = asset(&app);
        if id.is_empty() || ui.get_tag_busy() || app.get_refreshing() || ui.get_editing() {
            return;
        }
        let safe = app.get_safe_only();
        let state = draft.clone();
        if action == "open" {
            app.invoke_cancel_peek();
            let revision = draft.borrow().revision + 1;
            draft.replace(Draft {
                revision,
                asset: id.clone(),
                ..Default::default()
            });
            ui.set_tag_busy(true);
            ui.set_tag_open(true);
            let (send, receive) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = send.send(library::editing_vocabulary(&root, safe));
            });
            let weak = app.as_weak();
            slint::spawn_local(async move {
                let result = receive.await;
                let Some(app) = weak.upgrade() else { return };
                if state.borrow().revision != revision
                    || asset(&app) != id
                    || app.get_safe_only() != safe
                {
                    return;
                }
                let ui = app.global::<Metadata>();
                ui.set_tag_busy(false);
                match result {
                    Ok(Ok(entries)) => {
                        if entries.is_empty() {
                            ui.set_tag_message("추가할 태그 없음".into());
                        }
                        state.borrow_mut().entries = entries;
                        search(&app, &state.borrow().entries);
                    }
                    _ => ui.set_tag_message("태그 목록 불러오기 실패".into()),
                }
            })
            .unwrap();
            return;
        }
        let current = draft.borrow();
        if !ui.get_tag_open() || current.asset != id {
            return;
        }
        let (op, tag) = match action.as_str() {
            "search" => {
                search(&app, &current.entries);
                return;
            }
            "add"
                if ui.get_tag_results().iter().any(|t| t.key == key)
                    && !app.get_tags().iter().any(|t| t.key == key) =>
            {
                ("add", key.to_string())
            }
            "remove" if app.get_tags().iter().any(|t| t.key == key) => ("remove", key.to_string()),
            "undo" => {
                let Some((tag, manual)) = &current.undo else {
                    return;
                };
                (if *manual { "add" } else { "reset" }, tag.clone())
            }
            _ => return,
        };
        let revision = current.revision;
        drop(current);
        ui.set_tag_busy(true);
        let target = id.clone();
        library.catalog_write(
            &app,
            move |db| {
                let manual = db.inner.pc_edit_auto_tag(&target, &tag, op)?;
                let tags = library::tags(&root, &target, safe);
                Ok((tag, manual, tags))
            },
            move |app, result| {
                if asset(&app) != id || app.get_safe_only() != safe {
                    return;
                }
                if state.borrow().revision != revision {
                    app.invoke_read_facts(app.get_facts_index());
                    return;
                }
                let ui = app.global::<Metadata>();
                ui.set_tag_busy(false);
                match result {
                    Ok((tag, manual, tags)) => {
                        state.borrow_mut().undo = (op == "remove").then_some((tag, manual));
                        ui.set_tag_undo(op == "remove");
                        ui.set_tag_query(Default::default());
                        ui.set_tag_results(Default::default());
                        ui.set_tag_message(
                            match action.as_str() {
                                "remove" => "태그 1개 제외",
                                "undo" => "태그 복원 완료",
                                _ => "태그 추가 완료",
                            }
                            .into(),
                        );
                        match tags {
                            Ok(rows) => related::install_tags(&app, rows),
                            Err(_) => app.invoke_read_facts(app.get_facts_index()),
                        }
                    }
                    Err(reason) => ui.set_tag_message(reason.into()),
                }
            },
        );
    });
}
