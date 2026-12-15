use super::Trial;
use slint::{Model, ModelRc, SharedString, VecModel};
use std::{cell::Cell, rc::Rc};

// The synthetic sequence never reorders. Its zero-based index is the stable item ID.
pub fn attach(app: &Trial) {
    let count = app.get_days().row_count() * app.get_tiles().row_count();
    let titles: Vec<SharedString> = (1..=count)
        .map(|id| format!("장면 {id:04}").into())
        .collect();
    let titles = Rc::new(VecModel::from(titles));
    app.set_titles(ModelRc::from(titles.clone()));

    // None marks an explicit user title, which source refreshes must preserve.
    let revisions = Rc::new(vec![Cell::new(Some(0_u32)); count]);
    let edited = titles.clone();
    let state = revisions.clone();
    app.on_rename_item(move |index, value| {
        let index = index as usize;
        let Some(revision) = state.get(index) else {
            return;
        };
        let value = value.trim();
        if !value.is_empty() {
            revision.set(None);
            edited.set_row_data(index, value.into());
        }
    });
    app.on_refresh_item(move |index| {
        let index = index as usize;
        let Some(revision) = revisions.get(index) else {
            return;
        };
        if let Some(previous) = revision.get() {
            let next = previous + 1;
            revision.set(Some(next));
            let title = format!("장면 {:04} · 갱신 {next}", index + 1);
            titles.set_row_data(index, title.into());
        }
    });
}
