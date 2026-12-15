//! Project the depth-first folder index without changing the source used by search.
use super::{Folder, IndexTree, TreeRow, Trial};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{collections::HashSet, rc::Rc};

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

pub fn attach(app: &Trial) {
    let tree = app.global::<IndexTree>();
    tree.on_project(|folders, closed| {
        let hidden: HashSet<_> = closed.iter().collect();
        let mut rows = Vec::new();
        let mut ancestors = Vec::new();
        let mut skip = None;
        let mut entries = folders.iter().enumerate().peekable();
        while let Some((index, folder)) = entries.next() {
            if skip.is_some_and(|depth| folder.depth > depth) {
                continue;
            }
            skip = None;
            ancestors.truncate(folder.depth as usize);
            let branch = entries
                .peek()
                .is_some_and(|(_, next)| next.depth > folder.depth);
            let folded = branch && hidden.contains(&folder.id);
            if folded {
                skip = Some(folder.depth);
            }
            let ancestor = ancestors.last().copied().unwrap_or(-1);
            ancestors.push(rows.len() as i32);
            rows.push(TreeRow {
                source: index as i32,
                ancestor,
                branch,
                folded,
            });
        }
        model(rows)
    });
    tree.on_toggle(|closed, id| {
        let mut ids: Vec<_> = closed.iter().collect();
        if let Some(index) = ids.iter().position(|value| value == &id) {
            ids.swap_remove(index);
        } else {
            ids.push(id);
        }
        model(ids)
    });
    tree.on_reveal(|folders: ModelRc<Folder>, closed, selected| {
        // An external navigation (e.g. Ctrl+Q) can target a hidden descendant.
        let mut path: Vec<SharedString> = Vec::new();
        for folder in folders.iter() {
            path.truncate(folder.depth as usize);
            if folder.id == selected {
                return model(closed.iter().filter(|id| !path.contains(id)).collect());
            }
            path.push(folder.id);
        }
        closed
    });
    tree.on_locate(|folders, rows, selected| {
        rows.iter()
            .position(|row| {
                folders
                    .row_data(row.source as usize)
                    .is_some_and(|folder| folder.id == selected)
            })
            .map_or(-1, |index| index as i32)
    });
}
