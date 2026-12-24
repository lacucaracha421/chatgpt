//! Merge detections only when the series and the identity agree.
use super::{list, text};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::OnceLock,
};

pub fn label(tag: &str) -> String {
    static DICT: OnceLock<(Value, Value)> = OnceLock::new();
    let (model, local) = DICT.get_or_init(|| {
        (
            serde_json::from_str(include_str!(
                "../../../_tools/app/src/characters/modelNamesKo.json"
            ))
            .unwrap_or_default(),
            serde_json::from_str(include_str!(
                "../../../_tools/app/src/characters/suggestions/suggest-ko.json"
            ))
            .unwrap_or_default(),
        )
    });
    model["names"][tag]
        .as_str()
        .or_else(|| local[tag]["ko"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| tag.replace('_', " "))
}

pub fn matched(targets: &[Value], series: &str, tag: &str, name: &str) -> Option<usize> {
    let same = targets
        .iter()
        .enumerate()
        .filter(|(_, v)| v["seriesId"] == series);
    let mut linked = same
        .clone()
        .filter(|(_, v)| !tag.is_empty() && list(v, "tags").iter().any(|t| t == tag));
    if let Some((id, _)) = linked.next() {
        return linked.next().is_none().then_some(id);
    }
    let mut exact = same.filter(|(_, v)| {
        !name.is_empty() && text(v, "name").trim().to_lowercase() == name.trim().to_lowercase()
    });
    let (id, _) = exact.next()?;
    exact.next().is_none().then_some(id)
}

#[derive(Default)]
pub struct Group {
    pub series: String,
    pub title: String,
    pub tag: String,
    pub images: Vec<Value>,
    pub index: Option<usize>,
    pub nearest: Vec<usize>,
    pub strong: usize,
    pub review: HashSet<String>,
    pub extra: HashSet<String>,
    pub held: bool,
    pub postponed: bool,
    pub done: bool,
}

/// An unnamed look-alike group becomes a proposal once it holds this many images.
const PROPOSED: usize = 5;

impl Group {
    /// Smaller unnamed groups stay available as company for a larger one.
    pub fn proposed(&self) -> bool {
        !self.tag.is_empty() || self.images.len() >= PROPOSED
    }
    // A local view preference, never a character decision. A changed image set
    // gets another review, even if the name has stayed the same.
    pub fn key(&self, scope: &str) -> String {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut ids: Vec<_> = self.images.iter().map(|v| text(v, "assetId")).collect();
        ids.sort_unstable();
        let mut digest = DefaultHasher::new();
        (scope, &self.series, &self.tag, ids).hash(&mut digest);
        format!("{:016x}", digest.finish())
    }
}

#[derive(Default)]
pub struct Catalog {
    pub groups: Vec<Group>,
    pub targets: Vec<Value>,
    pub folders: Vec<Value>,
    pub ignored: Vec<String>,
    pub decided: HashMap<String, HashSet<String>>,
}

impl Catalog {
    pub fn merge(inbox: &Value, scan: &Value, scope: &str) -> Self {
        let mut catalog = Self {
            targets: list(
                if scan["targets"].is_array() {
                    scan
                } else {
                    inbox
                },
                "targets",
            )
            .to_vec(),
            folders: list(inbox, "folders").to_vec(),
            ignored: list(inbox, "ignored")
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
            ..Default::default()
        };
        for pair in list(inbox, "decided") {
            if let (Some(id), Some(target)) = (pair[0].as_str(), pair[1].as_str()) {
                catalog
                    .decided
                    .entry(target.into())
                    .or_default()
                    .insert(id.into());
            }
        }
        let mut ids = HashMap::new();
        let mut tags: HashMap<String, HashSet<String>> = HashMap::new();
        let mut add = |series: &str,
                       title: &str,
                       tag: &str,
                       images: Vec<Value>,
                       source: &Value,
                       ready: bool| {
            if images.is_empty() || (!scope.is_empty() && scope != series) {
                return;
            }
            let key = (
                series.to_owned(),
                tag.to_owned(),
                if tag.is_empty() {
                    text(&images[0], "assetId").to_owned()
                } else {
                    String::new()
                },
            );
            let index = *ids.entry(key).or_insert_with(|| {
                let id = catalog.groups.len();
                catalog.groups.push(Group {
                    series: series.into(),
                    title: title.into(),
                    tag: tag.into(),
                    held: true,
                    ..Default::default()
                });
                id
            });
            let g = &mut catalog.groups[index];
            g.held &= !ready;
            for image in images {
                if let Some(existing) = g
                    .images
                    .iter_mut()
                    .find(|v| v["assetId"] == image["assetId"])
                {
                    if image["membershipOnly"] == true {
                        existing["membershipOnly"] = true.into();
                    }
                } else {
                    g.images.push(image);
                }
            }
            if g.index.is_none() {
                g.index = source["seriesIndex"].as_u64().map(|v| v as usize);
                g.nearest = list(source, "nearest")
                    .iter()
                    .filter_map(|v| v.as_u64().map(|n| n as usize))
                    .collect();
                g.strong = source["strong"].as_u64().unwrap_or_default() as usize;
            }
            for (name, set) in [("reviewIds", &mut g.review), ("extraIds", &mut g.extra)] {
                set.extend(
                    list(source, name)
                        .iter()
                        .filter_map(|v| v.as_str().map(str::to_owned)),
                );
            }
        };
        for seed in list(inbox, "seeds") {
            let tag = text(seed, "tag");
            tags.entry(text(seed, "assetId").into())
                .or_default()
                .insert(tag.into());
            add(
                text(seed, "seriesId"),
                text(seed, "seriesName"),
                tag,
                vec![seed.clone()],
                &Value::Null,
                seed["membershipOnly"] != true
                    && seed["score"].as_f64().unwrap_or_default() >= 0.98,
            );
        }
        for row in list(scan, "people") {
            let tag = row[3].as_str().unwrap_or_default();
            tags.entry(text(&row[2], "assetId").into())
                .or_default()
                .insert(tag.into());
            add(
                row[0].as_str().unwrap_or_default(),
                row[1].as_str().unwrap_or_default(),
                tag,
                vec![row[2].clone()],
                &Value::Null,
                true,
            );
        }
        for row in list(scan, "groups") {
            let mut images = list(row, "images").to_vec();
            let mut names = HashSet::new();
            for image in &images {
                if let Some(found) = tags.get(text(image, "assetId")) {
                    names.extend(found.iter().map(String::as_str));
                }
            }
            if let Some(tag) = row["nameTag"].as_str() {
                names.insert(tag);
            }
            let conflict = names.len() > 1;
            if conflict {
                images.retain(|v| !tags.contains_key(text(v, "assetId")));
                if images.len() < 2 {
                    continue;
                }
            }
            let tag = if conflict {
                ""
            } else {
                names.into_iter().next().unwrap_or_default()
            };
            add(
                text(row, "seriesId"),
                text(row, "seriesName"),
                tag,
                images,
                row,
                !conflict,
            );
        }
        catalog.groups.retain_mut(|g| {
            if !g.tag.is_empty() {
                if catalog.ignored.contains(&g.tag) {
                    return false;
                }
                if let Some(t) = matched(&catalog.targets, &g.series, &g.tag, &label(&g.tag)) {
                    if let Some(pairs) = catalog.decided.get(text(&catalog.targets[t], "id")) {
                        g.images.retain(|v| !pairs.contains(text(v, "assetId")));
                    }
                }
                g.held &= g
                    .images
                    .iter()
                    .filter(|v| v["membershipOnly"] != true)
                    .count()
                    < 2;
            }
            !g.images.is_empty()
        });
        catalog
            .groups
            .sort_by_key(|g| (g.tag.is_empty(), std::cmp::Reverse(g.images.len())));
        catalog
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn discovery_conflicting_names_keep_unmatched_images_on_hold() {
        let inbox = json!({"seeds":[{"assetId":"a","seriesId":"s","tag":"first","score":1},{"assetId":"b","seriesId":"s","tag":"second","score":1}]});
        let scan = json!({"groups":[{"seriesId":"s","images":[{"assetId":"a"},{"assetId":"b"},{"assetId":"c"},{"assetId":"d"}]}]});
        let result = Catalog::merge(&inbox, &scan, "s");
        assert_eq!(result.groups.len(), 3);
        assert!(result.groups[2].held);
        assert_eq!(result.groups[2].images.len(), 2);
        assert_eq!(result.groups[0].images.len(), 1);
    }
}
