//! Keep entity identities stable from the sidebar menu until confirmation.
use super::{AssetActions, Library, Trial};
use crate::{GroupPick, IndexTree, Management, Metadata, SeriesRow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::rc::Rc;
#[path = "structure.rs"]
mod structure;

fn clear(app: &Trial) {
    let m = app.global::<Management>();
    m.invoke_convert("discard".into(), -1);
    structure::reset(&m);
    m.set_op(Default::default());
    m.set_subject(Default::default());
    m.set_name(Default::default());
    m.set_value(Default::default());
    m.set_problem(Default::default());
    m.set_paths(Default::default());
    m.set_ids(Default::default());
    m.set_members(Default::default());
    m.set_picked(0);
    m.set_members_loading(false);
    app.invoke_finish_asset_command();
}

fn tree_rows(app: &Trial, album: bool) -> Vec<(i32, SharedString, SharedString)> {
    let mut rows = Vec::new();
    if album {
        if !app.get_place_filter().is_empty() {
            app.set_place_filter(Default::default());
            app.invoke_filter_places(Default::default());
        }
        rows.extend(
            app.get_places()
                .iter()
                .map(|row| (row.depth, row.id, row.name)),
        );
    } else {
        rows.extend(
            app.get_folders()
                .iter()
                .map(|row| (row.depth, row.id, row.name)),
        );
    }
    rows
}

fn destinations(app: &Trial, album: bool, subject: &str) {
    let m = app.global::<Management>();
    let rows = tree_rows(app, album);
    let mut ids = vec![SharedString::default()];
    let mut paths = vec![SharedString::from("최상위")];
    let mut stack = Vec::<String>::new();
    let mut skip = None;
    for (depth, id, name) in rows {
        if skip.is_some_and(|d| depth > d) {
            continue;
        }
        skip = None;
        if id == subject {
            skip = Some(depth);
            continue;
        }
        stack.truncate(depth as usize);
        stack.push(name.to_string());
        ids.push(id);
        paths.push(stack.join("  ›  ").into());
    }
    m.set_ids(ModelRc::new(VecModel::from(ids)));
    m.set_paths(ModelRc::new(VecModel::from(paths)));
}

/// The characters of a series that no group holds yet.
fn load_members(app: &Trial, library: &Library, series: SharedString) {
    let m = app.global::<Management>();
    m.set_value(Default::default());
    m.set_members_loading(true);
    let key = series.to_string();
    library.write::<Vec<(String, String)>>(
        app,
        move |editor| {
            #[cfg(feature = "home-account")]
            {
                let data = serde_json::json!({"assetIds":[],"targetId":"","seriesId":key});
                let choices = editor.inner.character_action("series-choices", &data)?;
                let text = |row: &serde_json::Value, k: &str| {
                    row[k].as_str().unwrap_or_default().to_owned()
                };
                let mut people = choices["targets"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| r["kind"] == "character" && text(r, "groupId").is_empty())
                    .map(|r| (text(r, "id"), text(r, "name")))
                    .collect::<Vec<_>>();
                people.sort_by(|a, b| a.1.cmp(&b.1));
                Ok(people)
            }
            #[cfg(not(feature = "home-account"))]
            {
                let _ = (editor, key);
                Err("읽기 전용")
            }
        },
        move |app, result| {
            let m = app.global::<Management>();
            if m.get_op() != "create-group" || m.get_subject() != series {
                return;
            }
            m.set_members_loading(false);
            match result {
                Ok(people) => m.set_members(ModelRc::new(VecModel::from(
                    people
                        .into_iter()
                        .map(|(id, name)| GroupPick {
                            id: id.into(),
                            name: name.into(),
                            chosen: false,
                        })
                        .collect::<Vec<_>>(),
                ))),
                Err(reason) => m.set_problem(reason.into()),
            }
        },
    );
}

/// Every registered series, or every folder whose path has all the words.
fn series_list(folders: ModelRc<crate::Folder>, query: &str) -> ModelRc<SeriesRow> {
    let query = query.trim().to_lowercase();
    let mut path = Vec::<String>::new();
    let mut rows = Vec::new();
    for folder in folders.iter() {
        path.truncate(folder.depth as usize);
        let place = path.join("  ›  ");
        path.push(folder.name.to_string());
        let full = path.join(" ").to_lowercase();
        let shown = if query.is_empty() {
            folder.series
        } else {
            query.split_whitespace().all(|word| full.contains(word))
        };
        if shown && !folder.originals && !folder.container && folder.group_key.is_empty() {
            rows.push(SeriesRow {
                id: folder.id,
                name: folder.name,
                place: place.into(),
                series: folder.series,
            });
        }
    }
    ModelRc::new(VecModel::from(rows))
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    let m = app.global::<Management>();
    structure::attach(app, library.clone());
    m.set_editable(app.get_allow_asset_edit());
    app.global::<IndexTree>().on_series_parent(|folders, id| {
        folders
            .iter()
            .any(|f| f.id == id && f.depth == 0 && !f.originals && !f.series)
    });
    let weak = app.as_weak();
    m.on_new_series(move |id| {
        let app = weak.unwrap();
        let m = app.global::<Management>();
        if app.get_safe_only()
            || app.get_folder_id() != id
            || !m.get_op().is_empty()
            || !app
                .global::<IndexTree>()
                .invoke_series_parent(app.get_folders(), id.clone())
        {
            return;
        }
        m.invoke_open(
            false,
            id,
            app.get_folder_name(),
            "".into(),
            "".into(),
            false,
            false,
            0.,
            0.,
        );
        if m.get_op() == "menu" {
            m.invoke_action("new-series".into());
        }
    });
    app.global::<IndexTree>()
        .on_series_list(|folders, query| series_list(folders, &query));
    let weak = app.as_weak();
    m.on_pick_member(move |index| {
        let app = weak.unwrap();
        let m = app.global::<Management>();
        let members = m.get_members();
        if let Some(mut person) = members.row_data(index as usize) {
            person.chosen = !person.chosen;
            m.set_picked(m.get_picked() + if person.chosen { 1 } else { -1 });
            members.set_row_data(index as usize, person);
        }
    });
    app.global::<IndexTree>().on_pins(|folders| {
        ModelRc::new(VecModel::from(
            folders
                .iter()
                .enumerate()
                .filter_map(|(i, f)| f.pinned.then_some(i as i32))
                .collect::<Vec<_>>(),
        ))
    });
    let weak = app.as_weak();
    m.on_cancel(move || clear(&weak.unwrap()));
    let weak = app.as_weak();
    m.on_open(
        move |album, id, name, icon, color, pinned, container, x, y| {
            let app = weak.unwrap();
            let m = app.global::<Management>();
            if !app.get_allow_asset_edit()
                || app.get_loading()
                || app.get_current() >= 0
                || app.get_folder_saving()
                || app.get_private_mode()
                || app.global::<Metadata>().get_editing()
                || app.global::<AssetActions>().get_busy()
                || m.get_saving()
                || !m.get_op().is_empty()
            {
                return;
            }
            app.invoke_cancel_peek();
            let create = id.is_empty();
            m.set_top(
                !album && !create && app.get_folders().iter().any(|f| f.id == id && f.depth == 0),
            );
            m.set_series(
                !album && !create && app.get_folders().iter().any(|f| f.id == id && f.series),
            );
            structure::menu(&app, &id, album || create);
            m.set_subject(id);
            m.set_name(name);
            m.set_icon(icon);
            m.set_color_key(color);
            m.set_pinned(pinned);
            m.set_container(container);
            m.set_album(album);
            m.set_menu_x(x);
            m.set_menu_y(y);
            m.set_op(if create { "create" } else { "menu" }.into());
        },
    );
    let weak = app.as_weak();
    let source = library.clone();
    m.on_action(move |op| {
        let app = weak.unwrap();
        let m = app.global::<Management>();
        if m.get_op() != "menu" || m.get_saving() {
            return;
        }
        if matches!(
            op.as_str(),
            "organize-group" | "make-character" | "container"
        ) {
            m.set_op(op.clone());
            m.invoke_convert(op, -1);
            return;
        }
        if op == "series" {
            let (id, name) = (m.get_subject(), m.get_name());
            clear(&app);
            app.invoke_visit(2, id, name);
            return;
        }
        if op == "create-group" {
            m.set_op(op);
            load_members(&app, &source, m.get_subject());
            return;
        }
        if op == "rename" {
            m.set_value(m.get_name());
        }
        if op == "move" {
            destinations(&app, m.get_album(), &m.get_subject());
        }
        let direct = matches!(op.as_str(), "pin" | "unpin");
        m.set_op(op);
        if direct {
            m.invoke_submit();
        }
    });
    let weak = app.as_weak();
    m.on_submit(move || {
        let app = weak.unwrap();
        let m = app.global::<Management>();
        if m.get_saving()
            || !app.get_allow_asset_edit()
            || app.get_private_mode()
            || app.get_folder_saving()
        {
            return;
        }
        let op = m.get_op().to_string();
        if matches!(
            op.as_str(),
            "organize-group" | "make-character" | "container"
        ) {
            m.invoke_convert("save".into(), -1);
            return;
        }
        let album = m.get_album();
        let id = m.get_subject().to_string();
        let expected = m.get_name().to_string();
        let value = if op == "appearance" {
            m.get_icon().to_string()
        } else {
            m.get_value().trim().to_owned()
        };
        if value.is_empty()
            && matches!(
                op.as_str(),
                "create" | "rename" | "new-series" | "create-group"
            )
        {
            m.set_problem("이름을 입력하십시오.".into());
            return;
        }
        let color = m.get_color_key().to_string();
        m.set_saving(true);
        m.set_problem(Default::default());
        let command = op.clone();
        let key = id.clone();
        let payload = if op == "create-group" {
            let chosen = m
                .get_members()
                .iter()
                .filter(|p| p.chosen)
                .map(|p| p.id.to_string())
                .collect::<Vec<_>>();
            serde_json::json!({"id":null,"seriesId":id,"expectedRevision":null,
                "name":value,"targetIds":chosen})
            .to_string()
        } else {
            value.clone()
        };
        library.write::<Option<String>>(
            &app,
            move |editor| {
                #[cfg(feature = "home-account")]
                {
                    if command == "new-series" {
                        return editor
                            .inner
                            .create_child_series(&key, &expected, &payload)
                            .map(Some);
                    }
                    if command == "create-group" {
                        return editor
                            .inner
                            .edit_series("group-save", &key, "", &payload)
                            .map(|_| None);
                    }
                    editor
                        .inner
                        .manage_asset_tree(album, &command, &key, &expected, &payload, &color)
                        .map(|_| None)
                }
                #[cfg(not(feature = "home-account"))]
                {
                    let _ = (editor, album, command, key, expected, payload, color);
                    Err("읽기 전용")
                }
            },
            move |app, result| {
                let m = app.global::<Management>();
                m.set_saving(false);
                if let Err(reason) = result {
                    if !m.get_op().is_empty() && !app.get_private_mode() {
                        m.set_problem(reason.into());
                    }
                    return;
                }
                clear(&app);
                let active = !id.is_empty()
                    && (if album {
                        app.get_group_id()
                    } else {
                        app.get_folder_id()
                    }) == id.as_str();
                if active && op == "rename" {
                    if album {
                        app.set_group_name(value.as_str().into());
                    } else {
                        app.set_folder_name(value.as_str().into());
                    }
                }
                app.set_folders_ready(false);
                app.invoke_request_counts();
                if app.get_private_mode() {
                    app.set_pending_refresh(true);
                    return;
                }
                app.invoke_request_folders();
                if op == "create-group" {
                    super::notify(&app, &format!("{value} 그룹 만들기 완료"), vec![]);
                    if app.get_series_id() == id.as_str() {
                        app.invoke_reload_assets();
                    }
                } else if let Ok(Some(child)) = result {
                    // The folder list is still refreshing when the new series opens.
                    app.set_series_id(child.as_str().into());
                    app.invoke_visit(2, child.into(), value.into());
                } else if active && op == "delete" {
                    // The current model is still the old tree until the async refresh arrives.
                    let rows = tree_rows(&app, album);
                    let parent = rows
                        .iter()
                        .position(|(_, key, _)| key.as_str() == id)
                        .and_then(|i| rows[..i].iter().rev().find(|(d, _, _)| *d < rows[i].0));
                    if let Some((_, key, name)) = parent {
                        app.invoke_visit(if album { 4 } else { 2 }, key.clone(), name.clone());
                    } else {
                        app.invoke_navigate(if album { 2 } else { 0 });
                    }
                } else if matches!(op.as_str(), "move" | "delete") && !app.get_overview_open() {
                    app.invoke_reload_assets();
                } else if album {
                    app.invoke_request_places();
                } else if app.get_facts_index() >= 0 {
                    app.invoke_read_facts(app.get_facts_index());
                }
            },
        );
    });
}
