//! Project the existing series cards into grouped rows without duplicating artwork.
use super::{rows, SeriesCard, SeriesHub, Trial};
use crate::RosterRow;
use slint::{ComponentHandle, Model, SharedString};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub(super) type Visits = Rc<RefCell<HashMap<SharedString, usize>>>;

pub(super) fn attach(app: &Trial, visits: Visits) {
    let hub = app.global::<SeriesHub>();
    hub.on_is_loved(|book, id| {
        serde_json::from_str::<Vec<String>>(&book)
            .unwrap_or_default()
            .iter()
            .any(|s| s == id.as_str())
    });
    let weak = app.as_weak();
    hub.on_toggle_love(move |id| {
        let app = weak.unwrap();
        let hub = app.global::<SeriesHub>();
        let mut ids = serde_json::from_str::<Vec<String>>(&hub.get_loved()).unwrap_or_default();
        if ids.iter().any(|s| s == id.as_str()) {
            ids.retain(|s| s != id.as_str());
        } else {
            ids.push(id.to_string());
        }
        hub.set_loved(serde_json::to_string(&ids).unwrap().into());
    });
    let weak = app.as_weak();
    hub.on_filter_pair(move |id| {
        let app = weak.unwrap();
        if app.get_loading() {
            return;
        }
        app.global::<SeriesHub>().set_together(id);
        app.invoke_browse(app.get_query(), app.get_favorite(), app.get_oldest(), 0);
    });
    app.global::<SeriesHub>().on_strip(|cards, group, _| {
        rows(cards.iter().enumerate().filter_map(|(i, c)| {
            (c.kind != "group" && (c.kind != "extras" || (c.count > 0 && c.group_id == group)))
                .then_some(i as i32)
        }))
    });
    app.global::<SeriesHub>().on_sibling(|cards, id, dir| {
        let people = cards
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == "character")
            .map(|(i, c)| (c.name, i as i32, c.id))
            .collect::<Vec<_>>();
        let Some(i) = people.iter().position(|(_, _, k)| *k == id) else {
            return -1;
        };
        if dir == 0 {
            return i as i32;
        }
        people.get((i as i32 + dir) as usize).map_or(-1, |v| v.1)
    });
    app.global::<SeriesHub>()
        .on_window_members(|sections, y, bottom| {
            rows(
                sections
                    .iter()
                    .filter(|r| r.top + r.extent >= y && r.top < bottom)
                    .flat_map(|r| r.members.iter().collect::<Vec<_>>()),
            )
        });
    app.global::<SeriesHub>()
        .on_roster(move |cards, columns, order, hair, feature, _revision| {
            let visits = visits.borrow();
            let mut groups = Vec::new();
            let mut members = HashMap::<SharedString, Vec<(i32, SeriesCard)>>::new();
            for (i, mut card) in cards.iter().enumerate() {
                if !card.owner_id.is_empty() {
                    card.group_id = card.owner_id.clone();
                    if !groups.iter().any(|(key, _)| key == &card.owner_id) {
                        groups.push((card.owner_id.clone(), card.owner_name.clone()));
                    }
                }
                if card.kind == "extras" && card.count <= 0 {
                    continue;
                }
                if card.kind == "group" {
                    groups.push((card.id, card.name));
                    continue;
                }
                if !matches!(card.kind.as_str(), "character" | "extras") {
                    continue;
                }
                if !hair.is_empty() || !feature.is_empty() {
                    let words = format!("{} {} {}", card.name, card.description, card.appearance)
                        .replace(' ', "");
                    if card.kind == "extras"
                        || !words.contains(hair.as_str())
                        || !words.contains(feature.as_str())
                    {
                        continue;
                    }
                }
                members
                    .entry(card.group_id.clone())
                    .or_default()
                    .push((i as i32, card));
            }
            if groups.is_empty() {
                if let Some(id) = members.keys().find(|id| !id.is_empty()) {
                    groups.push((id.clone(), "그룹 인물".into()));
                }
            }
            groups.push((SharedString::default(), "그룹 없음".into()));
            let mut top = 0;
            let columns = columns.max(1) as usize;
            rows(groups.into_iter().filter_map(|(id, name)| {
                let mut group = members.remove(&id)?;
                group.sort_by_cached_key(|(_, c)| {
                    (
                        c.kind == "extras",
                        std::cmp::Reverse(match order {
                            1 => visits.get(&c.id).copied().unwrap_or_default(),
                            2 => c.count.max(0) as usize,
                            _ => 0,
                        }),
                        c.name.to_lowercase(),
                    )
                });
                let n = group.iter().filter(|(_, c)| c.kind == "character").count();
                let extent = 38 + group.len().div_ceil(columns) as i32 * 112;
                let row = RosterRow {
                    title: format!("{name}  {n}명").into(),
                    group_id: id,
                    members: rows(group.into_iter().map(|(i, _)| i)),
                    top,
                    extent,
                };
                top += extent + 8;
                Some(row)
            }))
        });
}
