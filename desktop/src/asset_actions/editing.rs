//! Operations that keep the gallery and its current selection mounted.
use super::{notify, AssetActions, Editor, Library, Trial};
use crate::{Folder, IndexTree, Metadata};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

type Result<T> = std::result::Result<T, &'static str>;

#[cfg(feature = "home-account")]
pub(crate) fn editor(root: Option<PathBuf>, writer: Option<Arc<Editor>>) -> Result<Arc<Editor>> {
    writer
        .or_else(|| Editor::for_assets(root.as_deref()?).map(Arc::new))
        .ok_or("편집 시작 실패 · 잠시 후 다시 시도")
}

impl Library {
    pub(crate) fn write<T: Send + 'static>(
        &self,
        app: &Trial,
        action: impl FnOnce(&Editor) -> Result<T> + Send + 'static,
        done: impl FnOnce(Trial, Result<T>) + 'static,
    ) {
        self.write_inner(app, action, done, false);
    }

    // A visibility change schedules a background recount. Without a persistent
    // sync editor the recount briefly keeps the previous exclusive lease alive.
    #[cfg(feature = "home-account")]
    pub(crate) fn catalog_write<T: Send + 'static>(
        &self,
        app: &Trial,
        action: impl FnOnce(&Editor) -> Result<T> + Send + 'static,
        done: impl FnOnce(Trial, Result<T>) + 'static,
    ) {
        self.write_inner(app, action, done, true);
    }

    fn write_inner<T: Send + 'static>(
        &self,
        app: &Trial,
        action: impl FnOnce(&Editor) -> Result<T> + Send + 'static,
        done: impl FnOnce(Trial, Result<T>) + 'static,
        wait_for_catalog: bool,
    ) {
        let weak = app.as_weak();
        let root = self.root.clone();
        let writer = (self.writer)();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            #[cfg(feature = "home-account")]
            let result = {
                let mut lease = editor(root.clone(), writer);
                if wait_for_catalog {
                    for _ in 0..20 {
                        if lease.is_ok() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        lease = editor(root.clone(), None);
                    }
                }
                // Never replay a write, even if the operation itself failed.
                lease.and_then(|editor| action(&editor))
            };
            #[cfg(not(feature = "home-account"))]
            let result = {
                let _ = (root, writer, action, wait_for_catalog);
                Err("읽기 전용")
            };
            let _ = send.send(result);
        });
        slint::spawn_local(async move {
            let result = receive.await.unwrap_or(Err("저장 실패"));
            if let Some(app) = weak.upgrade() {
                done(app, result);
            }
        })
        .unwrap();
    }
}

// The flat projection is depth-first. Move a folder with all of its
// descendants, never a single row orphaned from its subtree.
fn move_branch(
    rows: &mut Vec<Folder>,
    source: &str,
    target: &str,
    after: bool,
) -> Option<Vec<String>> {
    let from = rows.iter().position(|f| f.id == source)?;
    let depth = rows[from].depth;
    let first = rows[..from]
        .iter()
        .rposition(|f| f.depth < depth)
        .map_or(0, |i| i + 1);
    let end = from + rows[from..].iter().take_while(|f| f.depth >= depth).count();
    let siblings = rows[first..end]
        .iter()
        .filter(|f| f.depth == depth)
        .map(|f| f.id.to_string())
        .collect::<Vec<_>>();
    let to = first
        + rows[first..end]
            .iter()
            .position(|f| f.id == target && f.depth == depth)?;
    let tail = |i: usize| i + 1 + rows[i + 1..].iter().take_while(|f| f.depth > depth).count();
    let insert = if after { tail(to) } else { to };
    let last = tail(from);
    if (from..=last).contains(&insert) {
        return None;
    }
    let branch = rows.drain(from..last).collect::<Vec<_>>();
    let dest = if insert > last {
        insert - branch.len()
    } else {
        insert
    };
    rows.splice(dest..dest, branch);
    Some(siblings)
}

fn bind_order(app: &Trial, library: Rc<Library>) {
    let tree = app.global::<IndexTree>();
    tree.set_sortable(library.root.is_none() || app.get_allow_asset_edit());
    let weak = app.as_weak();
    let store = library.clone();
    let group_app = app.as_weak();
    tree.on_reorder_group(move |owner, from, to, after| {
        let app = group_app.unwrap();
        if app.get_private_mode()
            || app.get_safe_only()
            || !app.get_allow_asset_edit()
            || app.get_loading()
            || app.get_folder_saving()
            || app.get_series_loading()
            || app.global::<crate::SeriesHub>().get_saving()
            || from == to
        {
            return;
        }
        let mut order: Vec<_> = app
            .global::<IndexTree>()
            .get_groups()
            .iter()
            .filter(|g| g.owner == owner)
            .map(|g| g.group_key.to_string())
            .collect();
        let Some(i) = order.iter().position(|key| key == from.as_str()) else {
            return;
        };
        let key = order.remove(i);
        let Some(j) = order.iter().position(|key| key == to.as_str()) else {
            return;
        };
        order.insert(j + usize::from(after), key);
        let series = owner.to_string();
        app.set_folder_saving(true);
        store.write::<String>(
            &app,
            move |editor| {
                #[cfg(feature = "home-account")]
                return editor.inner.edit_series(
                    "group-order",
                    &series,
                    "",
                    &serde_json::json!(order).to_string(),
                );
                #[cfg(not(feature = "home-account"))]
                {
                    let _ = (editor, series, order);
                    Err("읽기 전용")
                }
            },
            move |app, result| {
                app.set_folder_saving(false);
                if let Err(reason) = result {
                    notify(&app, reason, Vec::new());
                    return;
                }
                app.set_folders_ready(false);
                if app.get_private_mode() || app.get_loading() || app.get_current() >= 0 {
                    app.set_pending_refresh(true);
                } else if app.get_series_id() == owner {
                    app.invoke_reload_assets();
                } else {
                    app.invoke_request_folders();
                }
            },
        );
    });
    tree.on_reorder(move |from, to, after| {
        let app = weak.unwrap();
        if app.get_private_mode()
            || app.get_loading()
            || app.get_folder_saving()
            || app.global::<Metadata>().get_editing()
            || app.global::<Metadata>().get_saving()
            || app.global::<AssetActions>().get_busy()
        {
            return;
        }
        let mut rows = app.get_folders().iter().collect();
        let Some(siblings) = move_branch(&mut rows, &from, &to, after) else {
            return;
        };
        let updated = ModelRc::new(VecModel::from(rows));
        if library.root.is_none() {
            app.set_folders(updated);
            return;
        }
        if !app.get_allow_asset_edit() {
            return;
        }
        let from = from.to_string();
        let to = to.to_string();
        let safe = app.get_safe_only();
        app.set_folder_saving(true);
        library.write::<()>(
            &app,
            move |editor| {
                #[cfg(feature = "home-account")]
                return editor
                    .inner
                    .reorder_asset_folders(&from, &to, after, &siblings);
                #[cfg(not(feature = "home-account"))]
                {
                    let _ = (editor, from, to, siblings);
                    Err("읽기 전용")
                }
            },
            move |app, result| {
                app.set_folder_saving(false);
                if result.is_ok() && !app.get_private_mode() && safe == app.get_safe_only() {
                    app.set_folders(updated);
                } else {
                    app.set_folders_ready(false);
                    app.invoke_request_folders();
                    if let Err(reason) = result {
                        notify(&app, reason, Vec::new());
                    }
                }
            },
        );
    });
}

struct Draft {
    id: String,
    session: i32,
    original: [String; 3],
}

fn reset(app: &Trial) {
    let ui = app.global::<Metadata>();
    ui.set_editing(false);
    ui.set_error(Default::default());
    ui.set_creator_name(Default::default());
    ui.set_creator_handle(Default::default());
    ui.set_creator_url(Default::default());
    app.invoke_finish_asset_command();
}

pub(super) fn attach(app: &Trial, library: Rc<Library>) {
    bind_order(app, library.clone());
    let ui = app.global::<Metadata>();
    ui.set_editable(app.get_allow_asset_edit());
    let draft = Rc::new(RefCell::new(None::<Draft>));
    let weak = app.as_weak();
    let active = draft.clone();
    ui.on_begin(move || {
        let app = weak.unwrap();
        let ui = app.global::<Metadata>();
        let i = app.get_facts_index();
        if !app.get_allow_asset_edit()
            || app.get_private_mode()
            || app.get_refreshing()
            || app.get_folder_saving()
            || ui.get_saving()
            || ui.get_editing()
            || i < 0
            || app.get_facts_owner() != i
        {
            return;
        }
        let id = app.global::<AssetActions>().invoke_asset_id(i).to_string();
        let Ok(original): std::result::Result<[String; 3], _> = app
            .get_creator_fields()
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .try_into()
        else {
            return;
        };
        if id.is_empty() {
            return;
        }
        app.invoke_cancel_peek();
        ui.set_creator_name(original[0].as_str().into());
        ui.set_creator_handle(original[1].as_str().into());
        ui.set_creator_url(original[2].as_str().into());
        active.replace(Some(Draft {
            id,
            session: app.get_session(),
            original,
        }));
        ui.set_editing(true);
    });
    let weak = app.as_weak();
    let active = draft.clone();
    ui.on_cancel(move || {
        active.replace(None);
        reset(&weak.unwrap());
    });
    let weak = app.as_weak();
    ui.on_save(move || {
        let app = weak.unwrap();
        let ui = app.global::<Metadata>();
        if app.get_private_mode()
            || !app.get_allow_asset_edit()
            || !ui.get_editing()
            || ui.get_saving()
        {
            return;
        }
        let i = app.get_facts_index();
        let guard = draft.borrow();
        let Some(base) = guard.as_ref() else {
            return;
        };
        if i < 0
            || app.get_facts_owner() != i
            || base.session != app.get_session()
            || app.global::<AssetActions>().invoke_asset_id(i) != base.id.as_str()
        {
            return;
        }
        let id = base.id.clone();
        let session = base.session;
        let original = base.original.clone();
        drop(guard);
        let values = [
            ui.get_creator_name(),
            ui.get_creator_handle(),
            ui.get_creator_url(),
        ]
        .map(|s| s.trim().to_owned());
        if original == values {
            ui.invoke_cancel();
            return;
        }
        ui.set_error(Default::default());
        ui.set_saving(true);
        let active = draft.clone();
        library.write::<()>(
            &app,
            move |editor| {
                #[cfg(feature = "home-account")]
                return editor.inner.edit_creator(&id, &original, values);
                #[cfg(not(feature = "home-account"))]
                {
                    let _ = (editor, id, original, values);
                    Err("읽기 전용")
                }
            },
            move |app, result| {
                let ui = app.global::<Metadata>();
                ui.set_saving(false);
                let visible = ui.get_editing()
                    && !app.get_private_mode()
                    && app.get_session() == session
                    && app.get_facts_index() == i;
                if let Err(reason) = result {
                    if visible {
                        ui.set_error(reason.into());
                    }
                    return;
                }
                active.replace(None);
                if visible {
                    reset(&app);
                    app.invoke_refresh_item(i);
                    notify(&app, "출처 정보 저장 완료", Vec::new());
                }
                app.invoke_request_counts();
                if app.get_area() == 1 && !app.get_private_mode() {
                    app.invoke_request_places();
                }
            },
        );
    });
}
