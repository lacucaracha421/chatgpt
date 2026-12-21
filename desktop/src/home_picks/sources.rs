use super::{library, PathBuf, Rc, RefCell, Session, Trial};
use crate::Folder;
use slint::{ComponentHandle, Model, SharedString, VecModel};
use std::cell::Cell;

pub(super) fn attach(app: &Trial, root: Option<PathBuf>, session: Rc<RefCell<Session>>) {
    let generation = Rc::new(Cell::new(0u64));
    let weak = app.as_weak();
    app.on_edit_sources(move |open, apply| {
        let app = weak.unwrap();
        let ticket = generation.get().wrapping_add(1);
        generation.set(ticket);
        if !open {
            if apply && !app.get_private_mode() && app.get_pick_mode() > 0 {
                let selection = app.get_source_chosen();
                if selection.row_count() > 0 {
                    let mut data = session.borrow_mut();
                    data.folders = selection.iter().map(|v| v.to_string()).collect();
                    data.filters[(app.get_pick_mode() - 1) as usize] = app.get_source_kind();
                    data.save(&app);
                }
            }
            app.set_source_folders(Default::default());
            app.set_source_defaults(Default::default());
            app.set_source_chosen(Default::default());
            app.set_source_loading(false);
            return;
        }
        if app.get_private_mode() || app.get_pick_mode() <= 0 {
            return;
        }
        let generation = generation.clone();
        let weak = app.as_weak();
        let selected = session.borrow().folders.clone();
        app.set_source_kind(session.borrow().filters[(app.get_pick_mode() - 1) as usize]);
        let safe = app.get_safe_only();
        let root = root.clone();
        app.set_source_loading(true);
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let folders = if let Some(root) = root {
                library::picks::video_folders(&root).map(|mut folders| {
                    #[cfg(feature = "home-account")]
                    if !safe {
                        folders.extend(super::archive::roots(&root));
                    }
                    folders
                })
            } else {
                Ok(vec![
                    ("live".into(), "기타 › 실사".into(), true),
                    ("animation".into(), "기타 › 애니메이션".into(), true),
                    ("travel".into(), "여행 › 풍경".into(), false),
                ])
            };
            let _ = tx.send(folders);
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            if generation.get() != ticket
                || safe != app.get_safe_only()
                || !app.get_sources_open()
                || app.get_private_mode()
            {
                return;
            }
            app.set_source_loading(false);
            let Ok(Ok(rows)) = result else {
                return;
            };
            let mut defaults = Vec::<SharedString>::new();
            let mut chosen = Vec::<SharedString>::new();
            let mut folders = Vec::new();
            for (id, name, default) in rows {
                if default {
                    defaults.push(id.as_str().into());
                }
                if selected.contains(&id) || (selected.is_empty() && default) {
                    chosen.push(id.as_str().into());
                }
                folders.push(Folder {
                    id: id.into(),
                    name: name.into(),
                    ..Default::default()
                });
            }
            app.set_source_defaults(Rc::new(VecModel::from(defaults)).into());
            app.set_source_chosen(Rc::new(VecModel::from(chosen)).into());
            app.set_source_folders(Rc::new(VecModel::from(folders)).into());
        })
        .unwrap();
    });
}
