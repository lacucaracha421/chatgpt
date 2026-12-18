//! Read only the calendar data needed before a memo editing session is connected.
use super::{State, Trial};
use crate::library::releases::Release;
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
pub(super) struct Plan {
    epoch: usize,
    pub wishes: Vec<Release>,
    pub ledger: Vec<serde_json::Value>,
}

impl Plan {
    pub fn clear(&mut self) {
        self.epoch += 1;
        self.wishes.clear();
        self.ledger.clear();
    }
}

#[cfg(not(feature = "home-account"))]
pub(super) fn read(_: &Trial, _: &Rc<RefCell<State>>) {}

#[cfg(feature = "home-account")]
pub(super) fn read(app: &Trial, state: &Rc<RefCell<State>>) {
    use slint::ComponentHandle;
    if !super::visible(app) {
        return;
    }
    let mut data = state.borrow_mut();
    let Some(root) = data.root.clone() else {
        return;
    };
    let wishes = app.get_allow_asset_edit();
    let ledger = app.get_allow_memo_edit();
    if !wishes && !ledger {
        return;
    }
    let writer = data
        .edit
        .writer
        .clone()
        .or_else(|| data.asset_writer.borrow().clone());
    let today = data.today;
    data.plan.epoch += 1;
    let epoch = data.plan.epoch;
    let state = state.clone();
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        // The same snapshot as the release page resolves the signed-in account
        // and pending changes. Never query the legacy watch table directly.
        let titles = wishes
            .then(|| {
                let editor =
                    crate::asset_actions::editing::editor(Some(root.clone()), writer).ok()?;
                let raw = editor.inner.pc_release_snapshot(false).ok()?;
                Some(crate::release_hub::home_wishes(&raw, today))
            })
            .flatten();
        let rows = ledger
            .then(|| {
                let (db, _guards) = crate::library::account_connection(&root)?;
                Some(app_lib::library::home::snapshot(&root, &db)?.ledger)
            })
            .flatten()
            .unwrap_or_default();
        let _ = tx.send((titles, rows));
    });
    slint::spawn_local(async move {
        let (Some(app), Ok((titles, rows))) = (weak.upgrade(), rx.await) else {
            return;
        };
        let mut data = state.borrow_mut();
        if !super::visible(&app) || data.plan.epoch != epoch {
            return;
        }
        if wishes && titles.is_none() {
            app.set_releases_failed(true);
        }
        data.plan.wishes = titles.unwrap_or_default();
        data.plan.ledger = rows;
        super::present(&app, &mut data);
    })
    .unwrap();
}
