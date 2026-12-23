//! Keep the library order within each shelf. A cast member has one shelf
//! per identity, and a work may appear on more than one of those shelves.
use super::{nintendo, Work};
use crate::{Trial, WorkPosition, WorkSection};
use slint::{Model, ModelRc, VecModel};
use std::{collections::HashMap, sync::Arc};

type Shelf = (String, Vec<usize>);

pub(super) fn collect(
    works: &[Arc<Work>],
    visible: &mut Vec<usize>,
    mode: i32,
) -> Vec<WorkSection> {
    let groups: Vec<Shelf> = match mode {
        1 => {
            let (a, b) = visible.iter().copied().partition(|&i| nintendo(&works[i]));
            vec![("닌텐도".into(), a), ("PS · Xbox · PC".into(), b)]
        }
        2..=4 => {
            let mut indices = HashMap::<String, usize>::new();
            let mut shelves: Vec<Shelf> = Vec::new();
            for &i in visible.iter() {
                let work = &works[i];
                let year = work.release_key.map(|date| date / 10000);
                let label = match mode {
                    2 => year.map_or_else(|| "발매일 없음".into(), |n| n.to_string()),
                    3 => year
                        .map_or_else(|| "개봉일 없음".into(), |n| format!("{}년대", n / 10 * 10)),
                    _ => work
                        .facts
                        .iter()
                        .find(|(role, _)| role == "감독")
                        .map(|(_, name)| name.clone())
                        .unwrap_or_default(),
                };
                let index = *indices.entry(label.clone()).or_insert_with(|| {
                    shelves.push((label, Vec::new()));
                    shelves.len() - 1
                });
                shelves[index].1.push(i);
            }
            if mode == 4 {
                let mut other = std::collections::HashSet::new();
                shelves.retain(|(name, ids)| {
                    if !name.is_empty() && ids.len() >= 2 {
                        true
                    } else {
                        other.extend(ids.iter().copied());
                        false
                    }
                });
                shelves.push((
                    "그 밖의 감독".into(),
                    visible
                        .iter()
                        .copied()
                        .filter(|i| other.contains(i))
                        .collect(),
                ));
            }
            shelves
        }
        5 => {
            let mut people = HashMap::<&str, (i64, &str, Vec<usize>)>::new();
            let mut rest = Vec::new();
            for &index in visible.iter() {
                let w = &works[index];
                if w.cast.is_empty() {
                    rest.push(index);
                }
                for person in &w.cast {
                    let entry = people.entry(&person.id).or_insert((
                        person.order,
                        &person.name,
                        Vec::new(),
                    ));
                    entry.0 = entry.0.min(person.order);
                    entry.2.push(index);
                }
            }
            let mut groups = people.into_iter().collect::<Vec<_>>();
            groups.sort_by(|(a, x), (b, y)| {
                x.0.cmp(&y.0)
                    .then_with(|| {
                        crate::library::name_order(
                            &x.1.encode_utf16().collect::<Vec<_>>(),
                            &y.1.encode_utf16().collect::<Vec<_>>(),
                        )
                    })
                    .then_with(|| a.cmp(b))
            });
            let mut result = groups
                .into_iter()
                .map(|(_, (_, name, ids))| (name.into(), ids))
                .collect::<Vec<Shelf>>();
            result.push(("배우 정보 없음".into(), rest));
            result
        }
        _ => vec![(String::new(), std::mem::take(visible))],
    };
    visible.clear();
    groups
        .into_iter()
        .filter(|(_, ids)| !ids.is_empty())
        .map(|(label, ids)| {
            let count = ids.len() as i32;
            let start = visible.len() as i32;
            visible.extend(ids);
            WorkSection {
                start,
                label: label.into(),
                count,
            }
        })
        .collect()
}

pub(super) fn attach(app: &Trial) {
    // Layout only depends on section lengths, column count and dimensions.
    // Decode covers for the visible rows, even in a long list of small groups.
    app.on_pack_shelves(|sections, columns, stride, spines| {
        let mut slots = Vec::new();
        let columns = columns.max(1);
        let mut top = if spines { 42. } else { 16. };
        for (section, group) in sections.iter().enumerate() {
            if !spines && !group.label.is_empty() {
                top += 52.;
            }
            for n in 0..group.count {
                let col = n % columns;
                if n > 0 && col == 0 {
                    top += stride;
                }
                slots.push(WorkPosition {
                    section: section as i32,
                    top,
                    column: col,
                    first: slots.len() as i32 - col,
                    width: columns.min(group.count - n + col),
                    label: if n == 0 {
                        group.label.clone()
                    } else {
                        Default::default()
                    },
                    count: group.count,
                });
            }
            top += stride;
        }
        ModelRc::new(VecModel::from(slots))
    });
    app.on_shelf_row(|slots, y, stride| {
        let (mut lo, mut hi) = (0, slots.row_count());
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if slots.row_data(mid).is_some_and(|p| p.top + stride <= y) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo as i32
    });
}
