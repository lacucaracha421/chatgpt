//! Read-only creation drafts. Only the final submit may create a series, group or membership.
use super::{optional, required, MemoEditor};
use crate::library::{
    character_extras, character_groups, character_hub,
    character_reference_regions::{self, RegionBindings},
    characters::{CharacterMoveTarget, DecisionKind, DecisionRequest, Error, Result, TargetDraft},
    Library,
};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashSet;

pub(super) fn options(lib: &Library, data: &Value) -> Result<Value> {
    let series = required(data, "seriesId")?;
    let source = optional(data, "targetId");
    let editing = optional(data, "editId");
    let replacing = optional(&data["replaceFrom"]["source"], "targetId");
    let original = data["replaceFrom"]["assetIds"].as_array();
    let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
    let folders = lib.list_classifications()?;
    let registered = lib.character_series()?;
    let choices = folders
        .iter()
        .filter(|f| {
            f.id == series
                || (source.is_none()
                    && !f.is_container
                    && registered.iter().any(|s| s.classification_id == f.id))
        })
        .map(|f| {
            let entry = registered.iter().find(|s| s.classification_id == f.id);
            json!({"id":f.id,"name":f.name,"parent":f.parent_id,"registered":entry.is_some(),
                "automatic":entry.is_none_or(|s|s.auto_classify)})
        })
        .collect::<Vec<_>>();
    let groups = lib.all_character_groups()?;
    let target = source.map(|id| lib.get_character_target(id)).transpose()?;
    let db = lib.connection()?;
    let names = db
        .prepare("SELECT series_classification_id,display_name FROM character_targets WHERE id IS NOT ?1")?
        .query_map([editing], |row| {
            Ok((row.get::<_, Option<String>>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if let Some(t) = &target {
        if !t.is_extras() || t.series_classification_id.as_deref() != Some(series) {
            return Err(Error::Stale);
        }
    }
    let mut media = Vec::new();
    let mut query = db.prepare(
        "SELECT a.media_kind, a.content_hash, ac.classification_id,
        EXISTS(SELECT 1 FROM character_relations r JOIN character_targets t ON t.id=r.target_id
               WHERE r.asset_id=a.id AND t.role='character' AND t.id IS NOT ?2)
        OR EXISTS(SELECT 1 FROM character_references WHERE asset_id=a.id AND target_id IS NOT ?2)
        OR EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=a.id AND target_id IS NOT ?2)
        FROM assets a LEFT JOIN asset_classifications ac ON ac.asset_id=a.id
        WHERE a.id=?1 AND a.status='normal'",
    )?;
    for id in ids {
        // The original character will no longer share these images after a move.
        // Additional images picked in the form keep all their existing owners.
        let ignored = editing.or_else(|| {
            replacing.filter(|_| original.is_some_and(|ids| ids.iter().any(|v| v == &id)))
        });
        let (kind, hash, folder, shared): (String, String, Option<String>, bool) = query
            .query_row(rusqlite::params![&id, ignored], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?
            .ok_or(Error::Stale)?;
        let fingerprint =
            crate::library::character_reference_candidates::reference_image_hash(&db, &id)?;
        media.push(
            json!({"id":id,"image":kind=="image","hash":hash,"folder":folder,
            "shared":shared,"pdq":fingerprint}),
        );
    }
    let parents = folders
        .iter()
        .map(|f| (&f.id, &f.parent_id))
        .collect::<Vec<_>>();
    Ok(
        json!({"series":choices,"folders":parents,"groups":groups,"names":names,"target":target,"media":media}),
    )
}

pub(super) fn images(lib: &Library, data: &Value) -> Result<Value> {
    let db = lib.connection()?;
    let series = required(data, "seriesId")?;
    let target = optional(data, "targetId");
    let mut stmt=db.prepare("WITH RECURSIVE tree(id) AS (
        SELECT id FROM classification_entries WHERE id=?1
        UNION SELECT e.id FROM classification_entries e JOIN tree t ON e.parent_id=t.id)
        SELECT a.id FROM assets a WHERE a.status='normal' AND a.media_kind='image'
        AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.asset_id=a.id AND x.series_id=?1)
        AND ((?2 IS NULL AND EXISTS(SELECT 1 FROM asset_classifications c JOIN tree ON tree.id=c.classification_id WHERE c.asset_id=a.id))
        OR (?2 IS NOT NULL AND EXISTS(SELECT 1 FROM character_relations r JOIN character_targets t ON t.id=r.target_id
            WHERE r.asset_id=a.id AND t.id=?2 AND t.role='extras' AND t.series_classification_id=?1)))
        ORDER BY a.collected_at DESC,a.id DESC")?;
    let ids = stmt
        .query_map(rusqlite::params![series, target], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!(ids))
}

pub(super) fn inspect(lib: &Library, data: &Value) -> Result<Value> {
    let id = required(data, "assetId")?;
    let row = lib
        .inspect_character_reference_regions(
            required(data, "seriesId")?,
            optional(data, "editId"),
            &[id.to_owned()],
            &super::super::series::runtime()?,
        )?
        .pop()
        .ok_or(Error::Stale)?;
    Ok(json!(row))
}

pub(super) fn bindings(lib: &Library, series: &str, data: &Value) -> Result<RegionBindings> {
    let Some(value) = data.get("regions") else {
        return Ok(Default::default());
    };
    let regions: RegionBindings = serde_json::from_value(value.clone())?;
    if !regions.is_empty() {
        let ids: Vec<String> = serde_json::from_value(data["referenceAssetIds"].clone())?;
        character_reference_regions::validate_region_ids(&ids, &regions)?;
        // Before a confirmed move the detector must read from the original folder.
        let mut by_folder = std::collections::BTreeMap::<&str, RegionBindings>::new();
        for (id, region) in &regions {
            let folder = data["expected"][id][1].as_str().unwrap_or(series);
            by_folder
                .entry(folder)
                .or_default()
                .insert(id.clone(), region.clone());
        }
        let runtime = super::super::series::runtime()?;
        for (folder, selections) in by_folder {
            lib.verify_reference_region_selections(folder, &selections, &runtime)?;
        }
    }
    Ok(regions)
}

pub(super) fn check_assets(db: &Connection, ids: &[String], data: &Value) -> Result<()> {
    let mut read = db.prepare(
        "SELECT a.content_hash,ac.classification_id FROM assets a
        LEFT JOIN asset_classifications ac ON ac.asset_id=a.id WHERE a.status='normal' AND a.id=?1",
    )?;
    for id in ids {
        let (hash, folder): (String, Option<String>) = read
            .query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?
            .ok_or(Error::Stale)?;
        if data["expected"][id] != json!([hash, folder]) {
            return Err(Error::Stale);
        }
    }
    Ok(())
}

pub(super) fn save(lib: &Library, data: &Value) -> Result<Value> {
    let original = required(data, "seriesId")?;
    let name = required(data, "displayName")?.trim();
    let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
    let refs: Vec<String> = serde_json::from_value(data["referenceAssetIds"].clone())?;
    let cover = optional(data, "thumbnailAssetId");
    let selected = ids.iter().collect::<HashSet<_>>();
    if name.is_empty()
        || name.chars().count() > 100
        || ids.len() > 200
        || selected.len() != ids.len()
        || cover.is_some_and(|id| !ids.iter().any(|v| v == id))
        || refs.len() > 25
        || refs.iter().any(|id| !selected.contains(id))
    {
        return Err(Error::Invalid("이름, 대표 이미지 및 레퍼런스 확인 필요"));
    }
    let regions = bindings(lib, original, data)?;
    let mut db = lib.connection()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    check_assets(&tx, &ids, data)?;
    let series = if let Some(child) = optional(data, "child") {
        MemoEditor::create_child_series_on(&tx, original, required(data, "parentName")?, child)
            .map_err(Error::Invalid)?
    } else {
        if data["register"] != true
            && !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_series WHERE classification_id=?1)",
                [original],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::Stale);
        }
        original.to_owned()
    };
    if tx.query_row("SELECT EXISTS(SELECT 1 FROM character_targets WHERE series_classification_id=?1 AND display_name=?2 COLLATE NOCASE)",[&series,name],|r|r.get::<_,bool>(0))? {
        return Err(Error::Invalid("이 시리즈에 같은 이름의 캐릭터가 있습니다."));
    }
    // The domain save validates series permissions and the portrait. A portrait need
    // not be a reference. Only references require an unambiguous person binding.
    let created = lib.save_character_target_selection_in(
        &tx,
        TargetDraft {
            id: None,
            expected_revision: None,
            series_classification_id: Some(series.clone()),
            linked_classification_id: None,
            display_name: name.into(),
            description: String::new(),
            thumbnail_asset_id: cover.map(str::to_owned),
            enabled: true,
        },
        false,
        true,
    )?;
    let (mut inside, mut outside): (Vec<_>, Vec<_>) = ids
        .iter()
        .cloned()
        .partition(|id| character_hub::candidate_media_mode(&tx, &series, id, false, true).is_ok());
    if !outside.is_empty() && data["allowMove"] != true {
        return Err(Error::Invalid(
            "다른 폴더의 이미지를 시리즈로 이동하려면 확인이 필요합니다.",
        ));
    }
    if !data["replaceFrom"].is_null() {
        // Only replace original pictures retained in the dialog. Newly added
        // pictures are ordinary links and must not lose other people.
        let original: HashSet<String> =
            serde_json::from_value(data["replaceFrom"]["assetIds"].clone())?;
        let retained: Vec<_> = ids
            .iter()
            .filter(|id| original.contains(*id))
            .cloned()
            .collect();
        if !retained.is_empty() {
            lib.correct_character_placement_in(
                &tx,
                serde_json::from_value(data["replaceFrom"]["source"].clone())?,
                CharacterMoveTarget {
                    target_id: created.id.clone(),
                    expected_fingerprint: created.fingerprint.clone(),
                },
                retained,
                true,
                data["replaceFrom"]["source"]["referenceRevision"].as_i64(),
            )?;
            inside.retain(|id| !original.contains(id));
            outside.retain(|id| !original.contains(id));
        }
    }
    if !outside.is_empty() {
        let current = lib.read_character_target(&tx, &created.id)?;
        lib.move_assets_to_characters_in(
            &tx,
            vec![CharacterMoveTarget {
                target_id: created.id.clone(),
                expected_fingerprint: current.fingerprint,
            }],
            outside,
            DecisionKind::Accepted,
            false,
        )?;
    }
    if !inside.is_empty() {
        let target = lib.read_character_target(&tx, &created.id)?;
        lib.write_character_decisions(
            &tx,
            DecisionRequest {
                target_id: target.id,
                expected_fingerprint: target.fingerprint,
                asset_ids: inside,
                decision: DecisionKind::Accepted,
                baseline_fingerprint: None,
                scan_id: None,
            },
        )?;
    }
    let group = optional(data, "newGroup")
        .map(|name| character_extras::create_extras_group_in(&tx, &series, name))
        .transpose()?;
    if let Some(id) = group
        .as_ref()
        .map(|g| g.0.as_str())
        .or_else(|| optional(data, "groupId"))
    {
        character_groups::add_new_member(&tx, id, &series, &created.id)?;
    }
    let target = lib.read_character_target(&tx, &created.id)?;
    character_reference_regions::apply_regions(&tx, &target, &refs, &regions)?;
    if !refs.is_empty() {
        lib.replace_character_references_selection_in(
            &tx,
            &target.id,
            target.revision,
            &refs,
            true,
        )?;
    }
    let result = lib.read_character_target(&tx, &target.id)?;
    let response = json!({"target":result,"movedCount":ids.len(),"referenceCount":result.usable_references().count(),
        "recognition":result.ready && !result.manual_only});
    tx.commit()?;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::tests::Fixture;

    #[test]
    fn moving_references_to_new_character_is_atomic_and_keeps_other_assignments() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        let ids = json!(["asset-0", "asset-1", "asset-2", "asset-3", "asset-4", "asset-5"]);
        let mut request = json!({"seriesId":f.series,"register":true,"displayName":"Source",
            "assetIds":ids,"referenceAssetIds":ids});
        for item in editor.character_action("creation", &request).unwrap()["media"]
            .as_array()
            .unwrap()
        {
            request["expected"][item["id"].as_str().unwrap()] =
                json!([item["hash"], item["folder"]]);
        }
        let original = editor.character_action("compose", &request).unwrap();
        let id = original["target"]["id"].as_str().unwrap();
        let selected = json!(["asset-0", "asset-5"]);
        let choices = editor
            .character_action("choices", &json!({"assetIds":selected,"targetId":id}))
            .unwrap();
        let preview = &choices["referenceCorrection"];
        assert_eq!(preview["count"], 6);
        assert_eq!(preview["assetIds"], selected);
        request["displayName"] = json!("Destination");
        request["assetIds"] = selected.clone();
        request["referenceAssetIds"] = selected.clone();
        request["replaceFrom"] = json!({"source":{"targetId":id,
            "expectedFingerprint":original["target"]["fingerprint"],
            "referenceRevision":preview["revision"]},"assetIds":selected});
        let draft = editor.character_action("creation", &request).unwrap();
        assert_eq!(draft["media"][0]["shared"], false);
        request["groupId"] = json!("removed-group");
        assert!(editor.character_action("compose", &request).is_err());
        assert_eq!(
            f.library
                .get_character_target(id)
                .unwrap()
                .usable_references()
                .count(),
            6
        );
        request["groupId"] = Value::Null;
        let saved = editor.character_action("compose", &request).unwrap();
        let source = f.library.get_character_target(id).unwrap();
        assert_eq!(source.usable_references().count(), 4);
        assert!(!source.ready);
        assert_eq!(saved["referenceCount"], 2);
        assert_eq!(saved["recognition"], false);
        for asset in ["asset-0", "asset-5"] {
            assert_eq!(
                f.library.character_relations_for_asset(asset).unwrap(),
                vec![saved["target"]["id"].as_str().unwrap()]
            );
        }
        assert_eq!(
            f.library.character_relations_for_asset("asset-1").unwrap(),
            vec![id]
        );
    }

    #[test]
    fn composition_replaces_selected_links_atomically() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        let mut request = json!({"seriesId":f.series,"register":true,"displayName":"A",
            "assetIds":["asset-0","asset-1"],"referenceAssetIds":["asset-0"]});
        let preview = editor.character_action("creation", &request).unwrap();
        for item in preview["media"].as_array().unwrap() {
            request["expected"][item["id"].as_str().unwrap()] =
                json!([item["hash"], item["folder"]]);
        }
        let first = editor.character_action("compose", &request).unwrap();
        let id = first["target"]["id"].as_str().unwrap();
        let source = f.library.get_character_target(id).unwrap();
        request["displayName"] = json!("B");
        request["referenceAssetIds"] = json!([]);
        request["replaceFrom"] = json!({"source":{"targetId":id,"expectedFingerprint":source.fingerprint},"assetIds":["asset-0","asset-1"]});
        assert!(editor.character_action("compose", &request).is_err());
        assert_eq!(
            f.library.character_relations_for_asset("asset-1").unwrap(),
            vec![id]
        );
        request["assetIds"] = json!(["asset-1"]);
        let saved = editor.character_action("compose", &request).unwrap();
        assert_eq!(
            f.library.character_relations_for_asset("asset-1").unwrap(),
            vec![saved["target"]["id"].as_str().unwrap()]
        );
        assert_eq!(
            f.library.character_relations_for_asset("asset-0").unwrap(),
            vec![id]
        );
    }

    #[test]
    fn composition_keeps_membership_portrait_and_references_independent() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        let mut request = json!({"seriesId":f.series,"register":true,"displayName":"A",
            "assetIds":(0..6).map(|i| format!("asset-{i}")).collect::<Vec<_>>(),
            "thumbnailAssetId":"asset-5","newGroup":"First","referenceAssetIds":f.refs});
        let preview = editor.character_action("creation", &request).unwrap();
        for item in preview["media"].as_array().unwrap() {
            request["expected"][item["id"].as_str().unwrap()] =
                json!([item["hash"], item["folder"]]);
        }
        // A bad last reference must roll back the series, group and accepted images too.
        let mut invalid = request.clone();
        invalid["referenceAssetIds"][4] = json!("asset-0");
        assert!(editor.character_action("compose", &invalid).is_err());
        assert!(f.library.character_series().unwrap().is_empty());
        assert!(f.library.character_groups(&f.series).unwrap().is_empty());
        assert!(f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .is_empty());
        let saved = editor.character_action("compose", &request).unwrap();
        assert_eq!(saved["recognition"], true);
        assert_eq!(saved["referenceCount"], 5);
        assert_eq!(saved["target"]["thumbnailAssetId"], "asset-5");
        let id = saved["target"]["id"].as_str().unwrap();
        assert_eq!(
            f.library.character_groups(&f.series).unwrap()[0].target_ids,
            vec![id]
        );
        for i in 0..6 {
            assert_eq!(
                f.library
                    .character_relations_for_asset(&format!("asset-{i}"))
                    .unwrap(),
                vec![id]
            );
        }
    }
}
