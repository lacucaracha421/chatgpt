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
    pub series: String,
    pub source: String,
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
        json!({"seriesId":self.series,"targetId":self.source,"assetIds":self.ids})
    }
    pub fn options(&mut self, ui: &Promotion, value: Value) -> Result<(), &'static str> {
        let initial = self.info.is_null();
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
            if !initial {
                self.ids.push(id.clone());
            }
            tiles.push(PromotionTile {
                still: m["image"] == true,
                shared: m["shared"] == true,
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
        if !tiles.iter().any(|t| t.cover) {
            if let Some(t) = tiles.iter_mut().find(|t| t.still) {
                t.cover = true;
            }
        }
        ui.set_tiles(model(tiles));
        ui.set_count(self.ids.len() as i32);
        if empty {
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
        ui.set_fixed(!self.source.is_empty() || !self.child.is_empty());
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
        let tiles = ui.get_tiles();
        let count = tiles.iter().filter(|t| t.checked).count() as i32;
        ui.set_reference_count(count);
        ui.set_recommended(self.eligible().take(RECOMMENDED).count() as i32);
        if count < MINIMUM || !ui.get_automatic() {
            ui.set_auto_refresh(false);
        }
        ui.set_cover(tiles.iter().position(|t| t.cover).map_or(-1, |i| i as i32));
        ui.set_count(self.ids.len() as i32);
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
    pub fn payload(&self, ui: &Promotion) -> Result<Value, &'static str> {
        let name = ui.get_name();
        if name.trim().is_empty() || name.chars().count() > 100 {
            return Err("이름은 1~100자까지 입력 가능");
        }
        let tiles = ui.get_tiles();
        let mut refs = vec![];
        let mut regions = json!({});
        let mut expected = json!({});
        for (i, id) in self.ids.iter().enumerate() {
            let media = &self.media[id];
            expected[id] = json!([media["hash"], media["folder"]]);
            if tiles.row_data(i).is_some_and(|t| t.checked) {
                if let Some(region) = self.regions.get(id) {
                    regions[id] = region.clone();
                } else if media["shared"] == true {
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
            json!({"seriesId":self.series,"targetId":self.source,"expectedFingerprint":self.fingerprint,
            "displayName":name.trim(),"assetIds":self.ids,"thumbnailAssetId":self.ids.get(ui.get_cover() as usize),
            "referenceAssetIds":refs,"regions":regions,"tag":(!self.tag.is_empty()).then_some(&self.tag),
            "groupId":(!group.is_empty() && new_group.is_empty()).then_some(group),"newGroup":new_group.as_str(),
            "expected":expected,"register":ui.get_register(),"allowMove":ui.get_moving()>0,
            "child":self.child,"parentName":text(self.series_row(),"name")}),
        )
    }
}
