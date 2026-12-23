use super::*;
use std::collections::{HashMap, HashSet};

pub(super) const RECOMMENDED: usize = 8;
pub(super) const MINIMUM: i32 = 5;
pub(super) const MAXIMUM: i32 = 25;

pub(super) fn text<'a>(row: &'a Value, key: &str) -> &'a str {
    row[key].as_str().unwrap_or_default()
}
pub(super) fn list<'a>(row: &'a Value, key: &str) -> &'a [Value] {
    row[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

#[derive(Default)]
pub(super) struct Draft {
    pub replacement: Value,
    pub series: String,
    pub source: String,
    pub edit_id: String,
    pub child: String,
    pub tag: String,
    pub group: String,
    pub ids: Vec<String>,
    pub pool: Vec<String>,
    pub groups: Vec<String>,
    pub info: Value,
    pub(super) parents: HashMap<String, Option<String>>,
    pub media: HashMap<String, Value>,
    pub regions: HashMap<String, Value>,
    pub inspection: Value,
    pub fingerprint: String,
    pub target: Value,
    pub session: i32,
    pub requested: HashSet<String>,
}

impl Draft {
    pub fn series_row(&self) -> &Value {
        list(&self.info, "series")
            .iter()
            .find(|s| s["id"] == self.series)
            .unwrap_or(&Value::Null)
    }
    pub fn context(&self) -> Value {
        json!({"seriesId":self.series,"targetId":self.source,"editId":self.edit_id,"assetIds":self.ids,"replaceFrom":self.replacement})
    }
    pub fn options(&mut self, ui: &Promotion, value: Value) -> Result<(), &'static str> {
        let initial = self.info.is_null();
        let editing = !self.edit_id.is_empty();
        let before = &value["before"];
        if initial && editing {
            ui.set_name(text(before, "displayName").into());
            ui.set_description(text(before, "description").into());
            ui.set_recognize(before["enabled"] == true);
            self.group = text(before, "groupId").to_owned();
            self.regions = serde_json::from_value(before["regions"].clone())
                .map_err(|_| "인물 영역 확인 필요")?;
        }
        if initial && !self.source.is_empty() {
            let t = &value["target"];
            self.fingerprint = text(t, "fingerprint").to_owned();
            self.group = text(t, "extrasGroupId").to_owned();
        }
        let mut tiles: Vec<_> = ui.get_tiles().iter().collect();
        let empty = tiles.is_empty();
        for m in list(&value, "media") {
            let id = text(m, "id").to_owned();
            if !initial && self.media.contains_key(&id) {
                continue;
            }
            if !initial || editing {
                self.ids.push(id.clone());
            }
            tiles.push(PromotionTile {
                still: m["image"] == true,
                shared: m["shared"] == true,
                checked: initial
                    && (if editing {
                        list(before, "references")
                    } else {
                        list(&self.replacement, "referenceIds")
                    })
                    .iter()
                    .any(|r| r == &id),
                cover: initial && editing && before["thumbnailAssetId"] == id,
                bound: self.regions.contains_key(&id),
                ..Default::default()
            });
            self.media.insert(id, m.clone());
        }
        if initial {
            self.info = value;
            self.parents = serde_json::from_value::<Vec<(String, Option<String>)>>(
                self.info["folders"].take(),
            )
            .map_err(|_| "폴더 목록 확인 필요")?
            .into_iter()
            .collect();
            let choices = list(&self.info, "series");
            let index = choices
                .iter()
                .position(|s| s["id"] == self.series)
                .ok_or("시리즈 다시 선택 필요")?;
            ui.set_series(model(
                choices.iter().map(|s| text(s, "name").into()).collect(),
            ));
            ui.set_series_index(index as i32);
            self.pick_series(ui)?;
        }
        if !editing && !tiles.iter().any(|t| t.cover) {
            if let Some(t) = tiles.iter_mut().find(|t| t.still) {
                t.cover = true;
            }
        }
        ui.set_tiles(model(tiles));
        ui.set_count(self.ids.len() as i32);
        if empty && !editing && list(&self.replacement, "referenceIds").is_empty() {
            self.suggest(ui);
        }
        self.sync(ui);
        ui.set_ready(true);
        Ok(())
    }
    pub fn pick_series(&mut self, ui: &Promotion) -> Result<(), &'static str> {
        let row = self.series_row();
        let name = if self.child.is_empty() {
            text(row, "name")
        } else {
            &self.child
        };
        ui.set_series_name(name.into());
        ui.set_automatic(row["automatic"] == true);
        ui.set_register(row["registered"] != true);
        ui.set_fixed(
            ui.get_embedded()
                || !self.edit_id.is_empty()
                || !self.source.is_empty()
                || !self.child.is_empty(),
        );
        self.groups = vec![String::new()];
        let mut names = vec!["그룹 없음".into()];
        for g in list(&self.info, "groups")
            .iter()
            .filter(|g| g["seriesId"] == self.series)
        {
            self.groups.push(text(g, "id").to_owned());
            names.push(text(g, "name").into());
        }
        let idx = self
            .groups
            .iter()
            .position(|id| id == &self.group)
            .ok_or("그룹 목록 다시 확인 필요")?;
        ui.set_groups(model(names));
        ui.set_group_index(idx as i32);
        ui.set_new_group(Default::default());
        ui.set_existing(model(
            list(&self.info, "names")
                .iter()
                .filter(|p| p[0] == self.series)
                .filter_map(|p| p[1].as_str().map(Into::into))
                .collect(),
        ));
        Ok(())
    }
    fn eligible(&self) -> impl Iterator<Item = (usize, &Value)> {
        let mut seen = HashSet::new();
        self.ids.iter().enumerate().filter_map(move |(i, id)| {
            let m = &self.media[id];
            (m["image"] == true
                && (m["shared"] != true || self.regions.contains_key(id))
                && seen.insert(text(m, "hash")))
            .then_some((i, m))
        })
    }
    pub fn suggest(&self, ui: &Promotion) {
        // Prefer different compositions by maximizing the minimum perceptual hash distance.
        // With no usable fingerprint keep the user's selection order.
        let mut pool: Vec<_> = self
            .eligible()
            .map(|(i, m)| {
                let hash: Option<[u8; 32]> = serde_json::from_value(m["pdq"].clone()).ok();
                (i, hash)
            })
            .collect();
        let mut picked = HashSet::new();
        let mut hashes: Vec<[u8; 32]> = vec![];
        while !pool.is_empty() && picked.len() < RECOMMENDED {
            let index = pool
                .iter()
                .enumerate()
                .max_by_key(|(i, (_, hash))| {
                    let distance = hash.as_ref().map_or(0, |a| {
                        hashes
                            .iter()
                            .map(|b| {
                                a.iter()
                                    .zip(b)
                                    .map(|(x, y)| (x ^ y).count_ones())
                                    .sum::<u32>()
                            })
                            .min()
                            .unwrap_or(256)
                    });
                    (distance, std::cmp::Reverse(*i))
                })
                .unwrap()
                .0;
            let (i, hash) = pool.remove(index);
            picked.insert(i);
            hashes.extend(hash);
        }
        let tiles = ui.get_tiles();
        for (i, mut t) in tiles.iter().enumerate() {
            t.checked = picked.contains(&i);
            tiles.set_row_data(i, t);
        }
    }
    pub fn sync(&self, ui: &Promotion) {
        // Only the original selection retained in the draft loses its old link.
        let replacing = list(&self.replacement, "assetIds")
            .iter()
            .filter(|r| self.ids.iter().any(|id| **r == *id))
            .count();
        ui.set_replacing_count(replacing as i32);
        let removed = list(&self.replacement, "referenceIds")
            .iter()
            .filter(|r| self.ids.iter().any(|id| **r == *id))
            .count();
        let n = self.replacement["beforeCount"].as_u64().unwrap_or_default() as usize;
        let remaining = n.saturating_sub(removed);
        ui.set_correction(if removed > 0 {
            format!(
                "{} 레퍼런스  {}장 → {}장   ·   {}",
                text(&self.replacement, "name"),
                n,
                remaining,
                if self.replacement["wasReady"] == true && remaining < 5 {
                    "자동 인식 중지"
                } else if self.replacement["wasReady"] == true {
                    "자동 인식 유지"
                } else {
                    "수동 분류"
                }
            )
            .into()
        } else {
            Default::default()
        });
        let tiles = ui.get_tiles();
        let count = tiles.iter().filter(|t| t.checked).count() as i32;
        let was_ready = ui.get_enough();
        ui.set_reference_count(count);
        ui.set_recommended(self.eligible().take(RECOMMENDED).count() as i32);
        if count < MINIMUM || !ui.get_automatic() || !ui.get_recognize() {
            ui.set_auto_refresh(false);
        } else if !was_ready && removed == 0 {
            ui.set_auto_refresh(true);
        }
        ui.set_cover(tiles.iter().position(|t| t.cover).map_or(-1, |i| i as i32));
        ui.set_count(self.ids.len() as i32);
        if !self.edit_id.is_empty() {
            ui.set_moving(0);
            let previous = list(&self.info["before"], "assetIds");
            let ids: HashSet<_> = self.ids.iter().map(String::as_str).collect();
            let removed = previous
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| !ids.contains(id))
                .count();
            ui.set_removed(removed as i32);
            ui.set_added((ids.len() + removed - previous.len()) as i32);
            return;
        }
        let moving = self
            .ids
            .iter()
            .filter(|id| {
                let m = &self.media[*id];
                !self.child.is_empty() || !self.in_series(text(m, "folder"))
            })
            .count();
        ui.set_moving(if self.source.is_empty() {
            moving as i32
        } else {
            0
        });
    }
    fn in_series(&self, folder: &str) -> bool {
        let mut at = folder;
        for _ in 0..=self.parents.len() {
            if at == self.series {
                return true;
            }
            let Some(Some(parent)) = self.parents.get(at) else {
                break;
            };
            at = parent;
        }
        false
    }
    pub fn modified(&self, ui: &Promotion) -> bool {
        let before = &self.info["before"];
        let group = self
            .groups
            .get(ui.get_group_index() as usize)
            .map(String::as_str);
        let cover = self
            .ids
            .get(ui.get_cover() as usize)
            .map_or("", String::as_str);
        ui.get_added() != 0
            || ui.get_removed() != 0
            || ui.get_name().as_str() != text(before, "displayName")
            || ui.get_description().as_str() != text(before, "description")
            || ui.get_recognize() != (before["enabled"] == true)
            || !ui.get_new_group().is_empty()
            || group != Some(text(before, "groupId"))
            || cover != text(before, "thumbnailAssetId")
            || ui.get_tiles().iter().enumerate().any(|(i, t)| {
                let id = &self.ids[i];
                t.checked != list(before, "references").iter().any(|r| r == id)
                    || self.regions.get(id) != before["regions"].get(id)
            })
    }
    pub fn payload(&self, ui: &Promotion) -> Result<Value, &'static str> {
        let name = ui.get_name();
        if name.trim().is_empty() || name.chars().count() > 100 {
            return Err("이름은 1~100자까지 입력 가능");
        }
        let tiles = ui.get_tiles();
        let mut refs = vec![];
        let mut regions = json!({});
        let mut cleared = vec![];
        let before = &self.info["before"];
        let mut expected = json!({});
        for (i, id) in self.ids.iter().enumerate() {
            let media = &self.media[id];
            expected[id] = json!([media["hash"], media["folder"]]);
            if tiles.row_data(i).is_some_and(|t| t.checked) {
                let prior = &before["regions"][id];
                if let Some(region) = self.regions.get(id) {
                    if prior != region {
                        regions[id] = region.clone();
                    }
                } else if !prior.is_null() {
                    cleared.push(id);
                } else if media["shared"] == true
                    && !list(before, "references").iter().any(|r| r == id)
                {
                    return Err(
                        "공유 이미지는 확대 후 인물을 지정하거나 레퍼런스 선택을 해제하십시오.",
                    );
                }
                refs.push(id);
            }
        }
        let group = self
            .groups
            .get(ui.get_group_index() as usize)
            .ok_or("그룹 다시 선택 필요")?;
        let new_group = ui.get_new_group();
        Ok(
            json!({"seriesId":self.series,"targetId":self.source,"expectedFingerprint":self.fingerprint,"replaceFrom":self.replacement,
            "before":before,"editId":self.edit_id,"clearedRegions":cleared,"enabled":ui.get_recognize(),"description":ui.get_description().as_str(),
            "displayName":name.trim(),"assetIds":self.ids,"thumbnailAssetId":self.ids.get(ui.get_cover() as usize),
            "referenceAssetIds":refs,"regions":regions,"tag":(!self.tag.is_empty()).then_some(&self.tag),
            "groupId":(!group.is_empty() && new_group.is_empty()).then_some(group),"newGroup":new_group.as_str(),
            "expected":expected,"register":ui.get_register(),"allowMove":ui.get_moving()>0,
            "child":self.child,"parentName":text(self.series_row(),"name")}),
        )
    }
}
