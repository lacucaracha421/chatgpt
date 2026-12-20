//! Always show validated local lines first. Revalidate once per visible image
//! and per viewer visit, without queuing jobs while the user flips pages.
use super::{Trial, ViewerActions};
use crate::{library, AssetActions, ViewerLine};
use app_lib::library::{AssetImageText, MemoEditor};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    path::PathBuf,
    rc::Rc,
};

type Refresh = Box<dyn FnOnce(&str) -> Result<Option<AssetImageText>, &'static str> + Send>;

#[derive(Default)]
struct Visit {
    session: i32,
    seen: Cell<bool>,
    refreshed: RefCell<HashSet<String>>,
    revision: Cell<u64>,
}

fn present(app: &Trial, text: Option<AssetImageText>) {
    let ui = app.global::<ViewerActions>();
    let rows = text
        .into_iter()
        .flat_map(|text| text.lines)
        .map(|line| {
            let mut row = ViewerLine {
                original: line.original.into(),
                korean: line.korean.into(),
                ..Default::default()
            };
            if let Some(b) = line.r#box {
                row.left = b.x0 as f32 / 1000.;
                row.top = b.y0 as f32 / 1000.;
                row.right = b.x1 as f32 / 1000.;
                row.bottom = b.y1 as f32 / 1000.;
            }
            row
        })
        .collect::<Vec<_>>();
    ui.set_selected(-1);
    ui.set_copied(false);
    ui.set_lines(ModelRc::new(VecModel::from(rows)));
}

pub(crate) fn bind(
    app: &Trial,
    root: PathBuf,
    refresh: impl Fn(&Trial) -> Option<Refresh> + 'static,
) {
    let weak = app.as_weak();
    let visit = RefCell::new(Rc::new(Visit::default()));
    let refresh = Rc::new(refresh);
    app.global::<ViewerActions>().on_read(move |id| {
        let app = weak.unwrap();
        if app.get_current() < 0
            || app.get_private_mode()
            || visit.borrow().session != app.get_session()
        {
            visit.replace(Rc::new(Visit {
                session: app.get_session(),
                ..Default::default()
            }));
        }
        let visit = visit.borrow();
        let revision = visit.revision.get().wrapping_add(1);
        visit.revision.set(revision);
        if id.is_empty() || app.get_private_mode() {
            return;
        }
        let step = visit.seen.replace(true);
        let active = Rc::downgrade(&visit);
        let (weak, root, refresh, id) =
            (weak.clone(), root.clone(), refresh.clone(), id.to_string());
        slint::spawn_local(async move {
            let current = || {
                let visit = active.upgrade()?;
                let app = weak.upgrade()?;
                let i = app.get_current();
                (visit.revision.get() == revision
                    && app.get_session() == visit.session
                    && i >= 0
                    && app.get_loaded() == i
                    && !app.get_private_mode()
                    && !app.get_hidden_item()
                    && app.global::<ViewerActions>().get_owner().as_str() == id
                    && app.global::<AssetActions>().invoke_asset_id(i).as_str() == id)
                    .then_some(app)
            };
            // A short local debounce keeps thumbnail navigation responsive.
            crate::bench::delay(60).await;
            if current().is_none() {
                return;
            }
            let (tx, rx) = futures_channel::oneshot::channel();
            let asset = id.clone();
            std::thread::spawn(move || {
                let text = library::account_connection(&root)
                    .and_then(|(db, _guards)| MemoEditor::viewer_text(&db, &asset));
                let _ = tx.send(text);
            });
            let cached = rx.await.ok().flatten();
            let Some(app) = current() else { return };
            let digest = cached.as_ref().map(|text| text.digest.clone());
            if cached.is_some() {
                present(&app, cached);
            }
            drop(app);
            if step {
                crate::bench::delay(300).await;
            }
            let Some(app) = current() else { return };
            let Some(fetch) = refresh(&app) else { return };
            drop(app);
            let Some(visit) = active.upgrade() else {
                return;
            };
            if !visit.refreshed.borrow_mut().insert(id.clone()) {
                return;
            }
            drop(visit);
            let (tx, rx) = futures_channel::oneshot::channel();
            let asset = id.clone();
            std::thread::spawn(move || {
                let _ = tx.send(fetch(&asset));
            });
            match rx.await {
                Ok(Ok(updated)) => {
                    if updated.as_ref().map(|text| &text.digest) != digest.as_ref() {
                        if let Some(app) = current() {
                            present(&app, updated);
                        }
                    }
                }
                _ => {
                    // A transient error leaves the local copy visible and permits a retry on return.
                    if let Some(visit) = active.upgrade() {
                        visit.refreshed.borrow_mut().remove(&id);
                    }
                }
            }
        })
        .unwrap();
    });
}
