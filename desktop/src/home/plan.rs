//! Read only the calendar data needed before a memo editing session is connected.
use super::{State, Trial};
use crate::library::releases::Release;
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
pub(super) struct Plan {
    epoch: usize,
    pub queues: Vec<crate::library::attention::Task>,
    pub wishes: Vec<Release>,
    pub ledger: Vec<serde_json::Value>,
}

impl Plan {
    pub fn clear(&mut self) {
        self.epoch += 1;
        self.wishes.clear();
        self.queues.clear();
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
    let show_codes = wishes && !app.get_safe_only();
    let online = app.get_server_enabled();
    data.plan.queues.clear();
    super::show_queues(app, &data.plan);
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
    let (queue_tx, queue_rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        // The same snapshot as the release page resolves the signed-in account
        // and pending changes. Never query the legacy watch table directly.
        let editor = wishes
            .then(|| crate::asset_actions::editing::editor(Some(root.clone()), writer).ok())
            .flatten();
        let titles = editor.as_ref().and_then(|editor| {
            let raw = editor.inner.pc_release_snapshot(false).ok()?;
            Some(crate::release_hub::home_wishes(&raw, today))
        });
        let rows = ledger
            .then(|| {
                let (db, _guards) = crate::library::account_connection(&root)?;
                Some(app_lib::library::home::snapshot(&root, &db)?.ledger)
            })
            .flatten()
            .unwrap_or_default();
        let _ = tx.send((titles, rows));
        // The routed AV count may need a server read. Never block calendar
        // display, memo rendering or the initial gallery snapshot on it.
        let mut tasks = vec![];
        let mut add = |label: &str, count: Option<i64>, action: &str| {
            if count != Some(0) {
                let value = count
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "–".to_owned());
                let detail = if count.is_none() {
                    "건수 미확인"
                } else {
                    action
                };
                tasks.push((
                    label.to_owned(),
                    detail.to_owned(),
                    value,
                    action.to_owned(),
                ));
            }
        };
        if online {
            add(
                "처리 대기",
                editor.as_ref().and_then(|e| e.inner.pc_pending_captures()),
                "연결 설정",
            );
        }
        if show_codes {
            add(
                "AV 품번",
                editor
                    .as_ref()
                    .and_then(|e| e.inner.pc_pending_codes(online)),
                "받은 품번",
            );
        }
        let _ = queue_tx.send(tasks);
    });
    let queue_state = state.clone();
    let window = weak.clone();
    slint::spawn_local(async move {
        let Ok(tasks) = queue_rx.await else { return };
        let Some(app) = window.upgrade() else { return };
        let mut data = queue_state.borrow_mut();
        if !super::visible(&app) || data.plan.epoch != epoch {
            return;
        }
        data.plan.queues = tasks;
        super::show_queues(&app, &data.plan);
    })
    .unwrap();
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
