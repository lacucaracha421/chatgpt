//! Project the depth-first folder index without changing the source used by search.
use super::{layout::Images, library::folder_cover, loader, Folder, IndexTree, TreeRow, Trial};
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
};

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

pub fn attach(app: &Trial) {
    let tree = app.global::<IndexTree>();
    // Virtual groups belong only to the sidebar. Real folder indices are used
    // everywhere else, including file drops, pinning, ordering and the shelf.
    tree.on_albums(|groups| {
        model(
            groups
                .iter()
                .map(|group| Folder {
                    id: group.id,
                    depth: group.depth,
                    ..Default::default()
                })
                .collect(),
        )
    });
    tree.on_without(|items, removed| {
        let removed: HashSet<_> = removed.iter().collect();
        model(items.iter().filter(|id| !removed.contains(id)).collect())
    });
    tree.on_sidebar(|folders, groups| {
        let mut by_series = HashMap::<SharedString, Vec<Folder>>::new();
        for group in groups.iter() {
            by_series
                .entry(group.owner.clone())
                .or_default()
                .push(group);
        }
        let mut tree = Vec::with_capacity(folders.row_count() + groups.row_count());
        for (i, mut folder) in folders.iter().enumerate() {
            folder.source = i as i32;
            let children = by_series.remove(&folder.id).filter(|_| folder.series);
            let depth = folder.depth + 1;
            tree.push(folder);
            for mut child in children.into_iter().flatten() {
                child.source = i as i32;
                child.depth = depth;
                tree.push(child);
            }
        }
        model(tree)
    });
    tree.on_has_series_below(|folders, selected| {
        let mut branch = folders.iter().skip_while(|f| f.id != selected);
        let Some(parent) = branch.next() else {
            return false;
        };
        branch
            .take_while(|f| f.depth > parent.depth)
            .any(|f| f.series)
    });
    tree.on_children(|folders, selected| {
        let mut entries = folders.iter().enumerate();
        let Some((_, parent)) = entries.find(|(_, f)| f.id == selected) else {
            return Default::default();
        };
        model(
            entries
                .take_while(|(_, f)| f.depth > parent.depth)
                .filter_map(|(i, f)| (f.depth == parent.depth + 1).then_some(i as i32))
                .collect(),
        )
    });
    tree.on_ancestors(|folders, selected| {
        let mut path = Vec::new();
        for (i, folder) in folders.iter().enumerate() {
            path.truncate(folder.depth as usize);
            if folder.id == selected {
                return model(path);
            }
            path.push(i as i32);
        }
        Default::default()
    });
    tree.on_path(|folders, ancestors| {
        ancestors
            .iter()
            .filter_map(|i| folders.row_data(i as usize))
            .map(|f| f.name.to_string())
            .collect::<Vec<_>>()
            .join("  ›  ")
            .into()
    });
    tree.on_branches(|folders| {
        let mut entries = folders.iter().peekable();
        let mut parents = Vec::new();
        while let Some(folder) = entries.next() {
            if entries.peek().is_some_and(|f| f.depth > folder.depth) {
                parents.push(folder.id);
            }
        }
        model(parents)
    });
    tree.on_project(|folders, opened, query| {
        let needle = query.trim().to_lowercase();
        if !query.is_empty() {
            return model(
                folders
                    .iter()
                    .enumerate()
                    .filter_map(|(index, folder)| {
                        folder
                            .name
                            .to_lowercase()
                            .contains(&needle)
                            .then_some(TreeRow {
                                source: index as i32,
                                ancestor: -1,
                                ..Default::default()
                            })
                    })
                    .collect(),
            );
        }
        let expanded: HashSet<_> = opened.iter().collect();
        let mut rows: Vec<TreeRow> = Vec::new();
        let mut ancestors: Vec<i32> = Vec::new();
        let mut skip = None;
        let mut entries = folders.iter().enumerate().peekable();
        while let Some((index, folder)) = entries.next() {
            if skip.is_some_and(|depth| folder.depth > depth) {
                continue;
            }
            skip = None;
            // Before truncation this slot still holds the preceding sibling.
            if let Some(&previous) = ancestors.get(folder.depth as usize) {
                rows[previous as usize].continues = true;
            }
            ancestors.truncate(folder.depth as usize);
            let branch = entries
                .peek()
                .is_some_and(|(_, next)| next.depth > folder.depth);
            let folded = branch && !expanded.contains(&folder.id);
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
                ..Default::default()
            });
        }
        // Carry a guide through deeper rows only if another sibling follows.
        // The viewport can start halfway through a subtree.
        for i in 0..rows.len() {
            let mut parent = rows[i].ancestor;
            let mut guides = Vec::new();
            let mut distance = 1;
            while parent >= 0 {
                let row = &rows[parent as usize];
                if row.ancestor >= 0 && row.continues {
                    guides.push(distance);
                }
                parent = row.ancestor;
                distance += 1;
            }
            if !guides.is_empty() {
                rows[i].guides = model(guides);
            }
        }
        model(rows)
    });
    tree.on_sibling(|rows, index, step| {
        let Some(item) = rows.row_data(index as usize) else {
            return -1;
        };
        let mut siblings = (0..rows.row_count() as i32).filter(|&i| {
            rows.row_data(i as usize)
                .is_some_and(|row| row.ancestor == item.ancestor)
        });
        match step {
            -2 => siblings.next(),
            -1 => siblings.rev().find(|&i| i < index),
            1 => siblings.find(|&i| i > index),
            2 => siblings.next_back(),
            _ => None,
        }
        .unwrap_or(-1)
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
    tree.on_collapse(|folders, opened, source| {
        let mut entries = folders.iter().skip(source as usize);
        let Some(branch) = entries.next() else {
            return opened;
        };
        let mut removed = HashSet::from([branch.id]);
        for child in entries.take_while(|f| f.depth > branch.depth) {
            removed.insert(child.id);
        }
        model(opened.iter().filter(|id| !removed.contains(id)).collect())
    });
    tree.on_reveal(|folders: ModelRc<Folder>, selected| {
        // Selecting a branch opens its direct children, not their subtrees.
        let mut path: Vec<SharedString> = Vec::new();
        let mut entries = folders.iter().peekable();
        while let Some(folder) = entries.next() {
            path.truncate(folder.depth as usize);
            if folder.id == selected {
                if entries.peek().is_some_and(|f| f.depth > folder.depth) {
                    path.push(folder.id);
                }
                return model(path);
            }
            path.push(folder.id);
        }
        Default::default()
    });
    tree.on_slot_of(|folders, entries, id| {
        entries
            .iter()
            .position(|source| {
                folders
                    .row_data(source as usize)
                    .is_some_and(|f| f.id == id)
            })
            .map_or(-1, |slot| slot as i32)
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

pub fn library(app: &Trial, root: PathBuf) {
    bind_covers(app, move |id, safe| {
        let item = folder_cover(&root, id, safe)?;
        let images = Images::catalog(vec![item]);
        loader::decode(None, &images, 0, false).ok()
    });
}

pub fn sample(app: &Trial, fixture: Option<PathBuf>) {
    bind_covers(app, move |id, _| {
        // Match the sample folder membership and safe filter in gallery.rs.
        let first = match id.as_str() {
            "mountains" => 1,
            "water" => 6, // The first matching fixture (2) is masked.
            _ => return None,
        };
        let images = Images::Sample(Arc::new(vec![first]));
        loader::decode(fixture.as_deref(), &images, 0, false).ok()
    });
}

fn bind_covers(
    app: &Trial,
    decode: impl Fn(String, bool) -> Option<SharedPixelBuffer<Rgb8Pixel>> + Send + 'static,
) {
    let revision = Arc::new(AtomicUsize::new(0));
    let current = revision.clone();
    let weak = app.as_weak();
    let (send, receive) = mpsc::channel::<(usize, usize, String, bool)>();
    std::thread::spawn(move || {
        for (version, source, id, safe) in receive {
            if current.load(Ordering::Relaxed) != version {
                continue;
            }
            let Some(buffer) = decode(id, safe) else {
                continue;
            };
            let pending = current.clone();
            if weak
                .upgrade_in_event_loop(move |app| {
                    if pending.load(Ordering::Relaxed) != version
                        || app.get_private_mode()
                        || app.get_safe_only() != safe
                    {
                        return;
                    }
                    let covers = app.global::<IndexTree>().get_covers();
                    if source < covers.row_count() {
                        covers.set_row_data(source, Image::from_rgb8(buffer));
                    }
                })
                .is_err()
            {
                break;
            }
        }
    });
    // Source indices stay stable when the visible window moves. Release images
    // outside it and retain overlapping covers without a second catalog read.
    let prior = RefCell::new(HashMap::<usize, (SharedString, bool)>::new());
    let weak = app.as_weak();
    app.global::<IndexTree>()
        .on_load_covers(move |folders, indices, first, end, safe| {
            let Some(app) = weak.upgrade() else { return };
            let tree = app.global::<IndexTree>();
            let mut visible = HashMap::new();
            if !app.get_private_mode() {
                for index in first..end {
                    let Some(source) = indices.row_data(index as usize).map(|i| i as usize) else {
                        continue;
                    };
                    if let Some(folder) = folders.row_data(source) {
                        visible.insert(source, (folder.id, safe));
                    }
                }
            }
            let mut prior = prior.borrow_mut();
            if *prior == visible
                && (visible.is_empty() || tree.get_covers().row_count() == folders.row_count())
            {
                return;
            }
            let version = revision.fetch_add(1, Ordering::Relaxed) + 1;
            if visible.is_empty() {
                prior.clear();
                tree.set_covers(Default::default());
                return;
            }
            let covers = tree.get_covers();
            if covers.row_count() != folders.row_count() {
                tree.set_covers(model(vec![Image::default(); folders.row_count()]));
            } else {
                for (&source, key) in prior.iter() {
                    if visible.get(&source) != Some(key) {
                        covers.set_row_data(source, Image::default());
                    }
                }
            }
            let covers = tree.get_covers();
            for (&source, (id, _)) in &visible {
                if covers
                    .row_data(source)
                    .is_none_or(|cover| cover.size().width == 0)
                {
                    let _ = send.send((version, source, id.to_string(), safe));
                }
            }
            *prior = visible;
        });
}
