//! Edit an existing character without recreating its identity or rewriting unchanged references.
use super::{creation, optional, required};
use crate::library::{
    character_extras,
    character_groups::{self, GroupDraft},
    character_reference_regions,
    characters::{DecisionKind, DecisionRequest, Error, Result, Target, TargetDraft},
    Library,
};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashSet;

pub(super) fn snapshot(db: &Connection, t: &Target, series: &str) -> Result<Value> {
    if t.is_extras() || t.series_classification_id.as_deref() != Some(series) {
        return Err(Error::Stale);
    }
    let group: Option<String> = db
        .query_row(
            "SELECT group_id FROM character_group_members WHERE target_id=?1",
            [&t.id],
            |r| r.get(0),
        )
        .optional()?;
    let linked=db.prepare("SELECT a.id FROM character_relations r JOIN assets a ON a.id=r.asset_id WHERE r.target_id=?1 AND a.status='normal' ORDER BY a.collected_at DESC,a.id")?
        .query_map([&t.id],|r|r.get::<_,String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let refs = t
        .usable_references()
        .filter_map(|r| r.asset_id.as_ref())
        .collect::<Vec<_>>();
    let mut seen = HashSet::new();
    let ids = refs
        .iter()
        .copied()
        .chain(t.thumbnail_asset_id.iter())
        .chain(&linked)
        .filter(|id| seen.insert(*id))
        .collect::<Vec<_>>();
    Ok(
        json!({"id":t.id,"revision":t.revision,"fingerprint":t.fingerprint,"displayName":t.display_name,
        "description":t.description,"thumbnailAssetId":t.thumbnail_asset_id,"enabled":t.enabled,
        "groupId":group,"assetIds":ids,"linked":linked,"references":refs,
        "regions":character_reference_regions::read_regions(db,&t.id)?}),
    )
}

pub(super) fn open(lib: &Library, data: &Value) -> Result<Value> {
    let id = required(data, "editId")?;
    let series = required(data, "seriesId")?;
    let before = {
        let db = lib.connection()?;
        snapshot(&db, &lib.read_character_target(&db, id)?, series)?
    };
    let mut args = data.clone();
    args["assetIds"] = before["assetIds"].clone();
    let mut options = creation::options(lib, &args)?;
    options["before"] = before;
    Ok(options)
}

pub(super) fn regroup(
    db: &Connection,
    series: &str,
    id: &str,
    old: Option<&str>,
    data: &Value,
) -> Result<()> {
    let created = optional(data, "newGroup")
        .map(|name| character_extras::create_extras_group_in(db, series, name))
        .transpose()?;
    let next = created
        .as_ref()
        .map(|g| g.0.as_str())
        .or_else(|| optional(data, "groupId"));
    if next == old {
        return Ok(());
    }
    if let Some(previous) = old {
        let mut g = character_groups::groups_in(db, Some(series))?
            .into_iter()
            .find(|g| g.id == previous)
            .ok_or(Error::Stale)?;
        g.target_ids.retain(|t| t != id);
        character_groups::save_character_group_in(
            db,
            GroupDraft {
                id: Some(g.id),
                series_id: g.series_id,
                expected_revision: Some(g.revision),
                name: g.name,
                target_ids: g.target_ids,
                delete: false,
            },
        )?;
    }
    if let Some(next) = next {
        character_groups::add_new_member(db, next, series, id)?;
    }
    Ok(())
}

pub(super) fn save(lib: &Library, data: &Value) -> Result<Value> {
    let id = required(data, "editId")?;
    let series = required(data, "seriesId")?;
    let name = required(data, "displayName")?.trim();
    let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
    let refs: Vec<String> = serde_json::from_value(data["referenceAssetIds"].clone())?;
    let cover = optional(data, "thumbnailAssetId");
    let selected = ids.iter().map(String::as_str).collect::<HashSet<_>>();
    if name.is_empty()
        || name.chars().count() > 100
        || selected.len() != ids.len()
        || cover.is_some_and(|v| !selected.contains(v))
        || refs.iter().any(|v| !selected.contains(v.as_str()))
    {
        return Err(Error::Invalid("이름, 대표 이미지 및 레퍼런스 확인 필요"));
    }
    let regions = creation::bindings(lib, series, data)?;
    let mut db = lib.connection()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let t = lib.read_character_target(&tx, id)?;
    let before = snapshot(&tx, &t, series)?;
    if before != data["before"] {
        return Err(Error::Stale);
    }
    let old: HashSet<String> = serde_json::from_value(before["assetIds"].clone())?;
    let linked: HashSet<String> = serde_json::from_value(before["linked"].clone())?;
    let previous: HashSet<String> = serde_json::from_value(before["references"].clone())?;
    let added = ids
        .iter()
        .filter(|v| {
            !old.contains(*v)
                || (previous.contains(*v) && !refs.contains(v) && !linked.contains(*v))
        })
        .cloned()
        .collect::<Vec<_>>();
    let removed = linked
        .iter()
        .filter(|v| !selected.contains(v.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    if added.len() > 200 || removed.len() > 200 {
        return Err(Error::Invalid(
            "이미지 연결 및 해제는 한 번에 각각 최대 200장까지 가능합니다.",
        ));
    }
    creation::check_assets(&tx, &ids, data)?;
    let saved = lib.save_character_target_selection_in(
        &tx,
        TargetDraft {
            id: Some(t.id.clone()),
            expected_revision: Some(t.revision),
            series_classification_id: t.series_classification_id,
            linked_classification_id: t.linked_classification_id,
            display_name: name.into(),
            description: data["description"].as_str().ok_or(Error::Stale)?.to_owned(),
            thumbnail_asset_id: cover.map(str::to_owned),
            enabled: data["enabled"].as_bool().ok_or(Error::Stale)?,
        },
        false,
        false,
    )?;
    regroup(&tx, series, id, optional(&before, "groupId"), data)?;
    let mut changed = character_reference_regions::apply_regions(&tx, &saved, &refs, &regions)?;
    let cleared: Vec<String> = serde_json::from_value(data["clearedRegions"].clone())?;
    for asset in cleared {
        if !refs.contains(&asset) || regions.contains_key(&asset) {
            return Err(Error::Stale);
        }
        changed |= tx.execute(
            "DELETE FROM character_reference_regions WHERE target_id=?1 AND asset_id=?2",
            rusqlite::params![id, asset],
        )? > 0;
    }
    if changed || previous.len() != refs.len() || refs.iter().any(|v| !previous.contains(v)) {
        lib.replace_character_references_selection_in(&tx, id, saved.revision, &refs, true)?;
        character_reference_regions::prune_regions(&tx, id)?;
    }
    if changed {
        tx.execute(
            "UPDATE character_targets SET revision=revision+1 WHERE id=?1",
            [id],
        )?;
    }
    // Only touch explicit changes. Preserve existing provenance on every other link.
    for (asset_ids, decision) in [
        (added, DecisionKind::Accepted),
        (removed, DecisionKind::ClassificationExcluded),
    ] {
        if asset_ids.is_empty() {
            continue;
        }
        let target = lib.read_character_target(&tx, id)?;
        lib.write_character_decisions(
            &tx,
            DecisionRequest {
                target_id: id.into(),
                expected_fingerprint: target.fingerprint,
                asset_ids,
                decision,
                baseline_fingerprint: None,
                scan_id: None,
            },
        )?;
    }
    let target = lib.read_character_target(&tx, id)?;
    let response = json!({"target":target,"movedCount":ids.len(),"referenceCount":target.usable_references().count(),"recognition":target.ready && !target.manual_only && target.enabled});
    tx.commit()?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{characters::tests::Fixture, MemoEditor};

    #[test]
    fn editing_keeps_identity_and_rejects_a_stale_draft() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        let mut data = json!({"seriesId":f.series,"register":true,"displayName":"One","newGroup":"A",
            "assetIds":f.refs,"referenceAssetIds":f.refs,"thumbnailAssetId":"asset-0"});
        let preview = editor.character_action("creation", &data).unwrap();
        for m in preview["media"].as_array().unwrap() {
            data["expected"][m["id"].as_str().unwrap()] = json!([m["hash"], m["folder"]]);
        }
        let original = editor.character_action("compose", &data).unwrap();
        data["editId"] = original["target"]["id"].clone();
        let opened = editor.character_action("edit-draft", &data).unwrap();
        assert!(opened["media"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["shared"] == false));
        data["before"] = opened["before"].clone();
        data["newGroup"] = json!("B");
        data["displayName"] = json!("Two");
        data["description"] = json!("Updated");
        data["enabled"] = json!(true);
        data["clearedRegions"] = json!([]);
        data["thumbnailAssetId"] = json!("asset-1");
        data["referenceAssetIds"].as_array_mut().unwrap().pop();
        data["assetIds"].as_array_mut().unwrap().pop();
        let saved = editor.character_action("edit-character", &data).unwrap();
        assert_eq!(saved["target"]["id"], data["editId"]);
        assert_eq!(saved["target"]["displayName"], "Two");
        assert_eq!(saved["target"]["thumbnailAssetId"], "asset-1");
        assert_eq!(saved["referenceCount"], 4);
        assert_eq!(saved["recognition"], false);
        assert!(f
            .library
            .character_relations_for_asset("asset-4")
            .unwrap()
            .is_empty());
        assert!(editor.character_action("edit-character", &data).is_err());
        let groups = f.library.character_groups(&f.series).unwrap();
        assert_eq!(
            groups.iter().find(|g| g.name == "B").unwrap().target_ids,
            vec![data["editId"].as_str().unwrap()]
        );
        assert!(groups
            .iter()
            .find(|g| g.name == "A")
            .unwrap()
            .target_ids
            .is_empty());
    }
}
