//! A search result opens one series and its filter in a single browse.
use super::{compact, Target};
use crate::{
    library::{PlaceKind, SeriesPlace},
    Trial,
};
use slint::Model;
use std::collections::{HashMap, HashSet};

pub(super) struct Link {
    pub filter: String,
    pub kind: PlaceKind,
    name: String,
    path: String,
}

impl Link {
    pub fn extras(&self) -> bool {
        self.kind == PlaceKind::Extras
    }

    pub fn rank(&self, key: &str, words: &[String]) -> Option<i32> {
        if key.is_empty() {
            return None;
        }
        let keyword = match self.kind {
            PlaceKind::Group => "그룹",
            PlaceKind::Character => "캐릭터",
            PlaceKind::Extras => "기타",
        };
        let name = self.name.as_str();
        if key == name || (self.extras() && key == keyword) {
            return Some(0);
        }
        // A path can qualify a name, but a series name alone should not
        // flood the palette with all its descendants.
        let qualifier = match key.strip_suffix(name) {
            None if self.extras() => key.strip_suffix(keyword),
            rest => rest,
        };
        if qualifier.is_some_and(|prefix| self.path.contains(prefix) || prefix == keyword) {
            return Some(0);
        }
        if name.starts_with(key) {
            return Some(1);
        }
        if name.contains(key) {
            return Some(2);
        }
        let mut named = false;
        for word in words {
            let initials = word.chars().any(|c| ('ㄱ'..='ㅎ').contains(&c));
            let matches = |text: &str| {
                text.contains(word) || (initials && super::initials(text).contains(word))
            };
            if matches(name) || keyword == word {
                named = true;
            } else if !matches(&self.path) {
                return None;
            }
        }
        named.then_some(3)
    }
}

// The visible folder model is already in depth-first order and reflects the
// active rating filter. Only registered, reachable series can own a result.
pub(super) fn paths(app: &Trial) -> HashMap<String, Vec<String>> {
    let mut paths = HashMap::new();
    let mut path = Vec::new();
    for folder in app.get_folders().iter() {
        path.truncate(folder.depth as usize);
        path.push(folder.name.to_string());
        if folder.series {
            paths.insert(folder.id.to_string(), path.clone());
        }
    }
    paths
}

pub(super) fn targets(
    paths: &HashMap<String, Vec<String>>,
    places: &[SeriesPlace],
    current: &str,
) -> Vec<Target> {
    let groups: HashMap<_, _> = places
        .iter()
        .filter(|p| p.kind == PlaceKind::Group)
        .map(|p| (&p.id, p.name.as_str()))
        .collect();
    let named: HashSet<_> = places
        .iter()
        .filter(|p| p.kind == PlaceKind::Character)
        .map(|p| &p.group_id)
        .collect();
    let mut rows = Vec::new();
    for place in places {
        let Some(owners) = paths.get(&place.series_id) else {
            continue;
        };
        let mut path = owners.iter().map(String::as_str).collect::<Vec<_>>();
        if !place.group_id.is_empty() {
            let Some(&group) = groups.get(&place.group_id) else {
                continue;
            };
            path.push(group);
        }
        let (role, filter) = match place.kind {
            PlaceKind::Group => ("그룹", format!("group:{}", place.id)),
            PlaceKind::Character => ("캐릭터", format!("target:{}", place.id)),
            // Tauri opens the group itself when its only destination is Extras.
            PlaceKind::Extras if !place.group_id.is_empty() && !named.contains(&place.group_id) => {
                ("그룹", format!("group:{}", place.group_id))
            }
            PlaceKind::Extras => ("", format!("target:{}", place.id)),
        };
        let mut detail = path.join(" › ");
        if !role.is_empty() {
            detail.push_str(" · ");
            detail.push_str(role);
        }
        rows.push(Target {
            kind: 2,
            id: place.series_id.clone(),
            name: place.name.clone(),
            detail,
            count: -1,
            series: Some(Link {
                filter,
                kind: place.kind,
                name: compact(&place.name),
                path: compact(&path.concat()),
            }),
            ..Default::default()
        });
    }
    // Preserve the catalog order for ties outside the current series.
    if !current.is_empty() {
        rows.sort_by_key(|t| t.id != current);
    }
    rows
}
