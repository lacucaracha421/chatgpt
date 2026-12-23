//! Native asset picker actions share the PC character decision and promotion paths.
use super::MemoEditor;
use crate::library::{
    character_containers::{RegistrationMode, RegistrationPreviewRequest},
    character_extras::{HomeExtrasSuggestion, LinkExtrasSuggestionRequest, PromoteExtrasRequest},
    character_groups::{groups_in, Group},
    character_hub::Series,
    character_workflow::ManualCharacterRequest,
    characters::{CharacterMoveTarget, DecisionKind, DecisionRequest, Error, Result, Target},
    Library,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

mod creation;
mod editing;
mod merging;
mod undo;
pub use undo::AssignmentUndo;

fn optional<'a>(data: &'a Value, key: &str) -> Option<&'a str> {
    data[key].as_str().filter(|s| !s.is_empty())
}

fn required<'a>(data: &'a Value, key: &str) -> Result<&'a str> {
    optional(data, key).ok_or(Error::Stale)
}

fn has_reference(target: &Target, ids: &[String]) -> bool {
    target
        .references
        .iter()
        .chain(&target.learned_references)
        .filter_map(|r| r.asset_id.as_ref())
        .any(|id| ids.contains(id))
}

fn choices(lib: &Library, data: &Value) -> Result<Value> {
    let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
    let suggestions: HashMap<_, _> = lib
        .character_assign_suggestions(ids.clone())?
        .into_iter()
        .map(|v| (v.target_id, v.matched))
        .collect();
    let folders = lib.list_classifications()?;
    let registered: HashSet<_> = lib
        .character_series()?
        .into_iter()
        .map(|s| s.classification_id)
        .collect();
    let series: Vec<_> = folders
        .iter()
        .filter(|f| !f.is_container && registered.contains(&f.id))
        .collect();
    let names: Vec<_> = series.iter().map(|s| (&s.id, &s.name)).collect();
    let mut result = choice_rows(
        data,
        &ids,
        &names,
        lib.all_character_groups()?,
        lib.list_character_targets()?,
        suggestions,
    );
    result["series"] = json!(series);
    result["folders"] = json!(folders);
    Ok(result)
}

// The series panel never displays other destinations, assignment hints or
// folder totals. Still use the full reference checks and save fingerprints.
fn series_choices(lib: &Library, data: &Value) -> Result<Value> {
    let series = required(data, "seriesId")?.to_owned();
    let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
    let (name, groups, rows) = {
        let mut db = lib.connection()?;
        let tx = db.transaction()?;
        let name: String = tx.query_row(
            "SELECT c.name FROM classification_entries c
             JOIN character_series s ON s.classification_id=c.id WHERE c.id=?1
             AND NOT EXISTS(SELECT 1 FROM classification_containers WHERE classification_id=c.id)",
            [&series],
            |r| r.get(0),
        )?;
        let targets = tx
            .prepare(
                "SELECT t.id FROM character_targets t JOIN character_folder_order o ON o.target_id=t.id
                 WHERE t.series_classification_id=?1 ORDER BY o.position,t.id",
            )?
            .query_map([&series], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        let groups = groups_in(&tx, Some(&series))?;
        let rows = crate::library::characters::read_character_target_rows(&tx, &targets)?;
        tx.commit()?;
        (name, groups, rows)
    };
    Ok(choice_rows(
        data,
        &ids,
        &[(&series, &name)],
        groups,
        lib.assemble_character_targets(rows)?,
        HashMap::new(),
    ))
}

fn choice_rows(
    data: &Value,
    ids: &[String],
    series: &[(&String, &String)],
    groups: Vec<Group>,
    targets: Vec<Target>,
    suggestions: HashMap<String, u64>,
) -> Value {
    let names: HashMap<_, _> = series.iter().copied().collect();
    let mut membership = HashMap::new();
    for group in &groups {
        for id in group.target_ids.iter().chain(&group.extras_target_id) {
            membership.insert(id, group);
        }
    }
    let mut blocked = false;
    let mut correction = Value::Null;
    let mut rows = Vec::new();
    let mut extras = HashSet::new();
    for t in targets {
        let Some(s) = t.series_classification_id.as_ref() else {
            continue;
        };
        let Some(title) = names.get(s) else { continue };
        let group = membership.get(&t.id);
        if t.is_extras() {
            extras.insert((s.clone(), t.extras_group_id.clone()));
        }
        let protected = has_reference(&t, ids);
        if optional(data, "targetId") == Some(t.id.as_str()) {
            blocked = protected;
            if protected {
                let selected: Vec<_> = t
                    .usable_references()
                    .filter_map(|r| r.asset_id.as_ref())
                    .filter(|id| ids.contains(id))
                    .collect();
                correction = json!({"revision":t.revision,"assetIds":selected,
                    "count":t.usable_references().count(),"ready":t.ready});
            }
        }
        rows.push(json!({"id":t.id,"name":if t.is_extras(){"미등록"}else{t.display_name.as_str()},
            "seriesId":s,"seriesName":title,"groupId":group.map(|g|&g.id),"groupName":group.map(|g|&g.name),
            "kind":t.role,"fingerprint":t.fingerprint,"blocked":protected,
            "matched":suggestions.get(&t.id).copied().unwrap_or(0),
            "thumbnailAssetId":t.thumbnail_asset_id}));
    }
    // Empty destinations stay virtual until the user commits an assignment.
    for &(key, name) in series {
        let grouped = groups.iter().filter(|g| g.series_id == *key).map(Some);
        for group in grouped.chain(std::iter::once(None)) {
            let id = group.map(|g| g.id.clone());
            if !extras.contains(&(key.clone(), id.clone())) {
                rows.push(json!({"id":"","name":"미등록","seriesId":key,"seriesName":name,"groupId":id,
                    "groupName":group.map(|g|&g.name),"kind":"extras","fingerprint":"","matched":0,"blocked":false}));
            }
        }
    }
    json!({"targets":rows,"groups":groups,"blocked":blocked,"referenceCorrection":correction})
}

fn decision(
    target: CharacterMoveTarget,
    asset_ids: Vec<String>,
    decision: DecisionKind,
) -> DecisionRequest {
    DecisionRequest {
        target_id: target.target_id,
        expected_fingerprint: target.expected_fingerprint,
        asset_ids,
        decision,
        baseline_fingerprint: None,
        scan_id: None,
    }
}

fn assign(lib: &Library, data: &Value) -> Result<u64> {
    let mut targets: Vec<CharacterMoveTarget> = serde_json::from_value(data["targets"].clone())?;
    let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
    if !data["source"].is_null() {
        if targets.len() != 1 {
            return Err(Error::Invalid("이동할 위치는 한 곳만 선택할 수 있습니다."));
        }
        let mut db = lib.connection()?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let count = lib.correct_character_placement_in(
            &tx,
            serde_json::from_value(data["source"].clone())?,
            targets.remove(0),
            ids,
            data["includeEstimates"] == true,
            data["source"]["referenceRevision"].as_i64(),
        )?;
        tx.commit()?;
        return Ok(count);
    }
    let Some(series) = optional(data, "seriesId") else {
        return lib.move_assets_to_characters(targets, ids);
    };
    let count = ids.len();
    let unique: HashSet<_> = targets.iter().map(|t| &t.target_id).collect();
    if unique.len() != targets.len() || !(1..=200).contains(&count.saturating_mul(targets.len())) {
        return Err(Error::Invalid(
            "이미지 수 × 캐릭터 수는 한 번에 200개까지 지정할 수 있습니다.",
        ));
    }
    // Within the current series, retain the direct folder. Keep cross-series
    // moves in the same transaction so a stale destination cannot partially apply.
    let mut db = lib.connection()?;
    let tx = db.transaction()?;
    let mut other = Vec::new();
    for t in targets {
        let same:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM character_targets WHERE id=?1 AND series_classification_id=?2)",[t.target_id.as_str(),series],|r|r.get(0))?;
        if same {
            lib.write_character_decisions(&tx, decision(t, ids.clone(), DecisionKind::Accepted))?;
        } else {
            other.push(t);
        }
    }
    if !other.is_empty() {
        lib.move_assets_to_characters_in(&tx, other, ids, DecisionKind::Accepted, false)?;
    }
    tx.commit()?;
    Ok(count as u64)
}

fn remove(lib: &Library, data: &Value) -> Result<u64> {
    let source: CharacterMoveTarget = serde_json::from_value(data.clone())?;
    let ids: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
    let mut db = lib.connection()?;
    let tx = db.transaction()?;
    let target = lib.read_character_target(&tx, &source.target_id)?;
    if has_reference(&target, &ids) {
        return Err(Error::Invalid(
            "참조 설정에서 먼저 레퍼런스를 제거하거나 교체하십시오.",
        ));
    }
    for id in &ids {
        if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_relations WHERE target_id=?1 AND asset_id=?2)",
            [&source.target_id, id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::Stale);
        }
    }
    let kind = if target.is_extras() {
        DecisionKind::Cleared
    } else {
        DecisionKind::ClassificationExcluded
    };
    let count = lib.write_character_decisions(&tx, decision(source, ids, kind))?;
    tx.commit()?;
    Ok(count)
}

fn create(lib: &Library, data: &Value) -> Result<Value> {
    let request: ManualCharacterRequest = serde_json::from_value(data.clone())?;
    let series = &request.series_id;
    if request.display_name.trim().is_empty() || !(1..=200).contains(&request.asset_ids.len()) {
        return Err(Error::Invalid(
            "캐릭터 이름과 선택한 에셋 수(1~200개)를 확인하십시오.",
        ));
    }
    lib.character_registration_preview(RegistrationPreviewRequest {
        series_id: series.clone(),
        mode: RegistrationMode::Manual,
        reference_ids: vec![],
    })?;
    if !lib
        .character_series()?
        .iter()
        .any(|s| &s.classification_id == series)
    {
        lib.save_character_series(Series {
            classification_id: series.clone(),
            hero_asset_id: None,
            auto_classify: true,
        })?;
    }
    let target = match optional(data, "groupId") {
        Some(group) => lib.create_manual_character_in_group(request, group)?,
        None => lib.create_manual_character(request)?,
    };
    Ok(json!(target))
}

fn promote(lib: &Library, data: &Value) -> Result<Value> {
    let request: PromoteExtrasRequest = serde_json::from_value(data.clone())?;
    let series = required(data, "seriesId")?;
    let source = lib.get_character_target(&request.target_id)?;
    if !source.is_extras() || source.series_classification_id.as_deref() != Some(series) {
        return Err(Error::Stale);
    }
    lib.character_registration_preview(RegistrationPreviewRequest {
        series_id: series.into(),
        mode: RegistrationMode::Promotion,
        reference_ids: request.reference_asset_ids.clone().unwrap_or_default(),
    })?;
    let from_suggestion = request.tag.is_some();
    let regions = creation::bindings(lib, series, data)?;
    let result = lib.promote_extras_with_settings(
        request,
        from_suggestion,
        optional(data, "newGroup"),
        &regions,
    )?;
    let mut response = json!(result);
    response["groupNote"] = json!(Option::<&str>::None);
    Ok(response)
}

fn action(lib: &Library, op: &str, data: &Value) -> Result<Value> {
    match op {
        "choices" => choices(lib, data),
        "series-choices" => series_choices(lib, data),
        "creation" => creation::options(lib, data),
        "edit-draft" => editing::open(lib, data),
        "edit-character" => editing::save(lib, data),
        "merge-preview" => merging::run(lib, data, false),
        "merge-characters" => merging::run(lib, data, true),
        "images" => creation::images(lib, data),
        "inspect" => creation::inspect(lib, data),
        "compose" => creation::save(lib, data),
        "assign" => Ok(json!({"count":assign(lib,data)?})),
        "remove" => Ok(json!({"count":remove(lib,data)?})),
        "ensure" => Ok(json!(lib.ensure_character_extras(
            required(data, "seriesId")?,
            optional(data, "groupId")
        )?)),
        "create" => create(lib, data),
        "extras" => {
            let target = lib.get_character_target(required(data, "targetId")?)?;
            let series = target
                .series_classification_id
                .as_deref()
                .ok_or(Error::Stale)?;
            if !target.is_extras() || optional(data, "seriesId").is_some_and(|id| id != series) {
                return Err(Error::Stale);
            }
            let suggestions = lib.character_extras_suggestions(&target.id)?;
            let groups = lib.character_groups(series)?;
            Ok(
                json!({"target":target,"fingerprint":target.fingerprint,"groupId":target.extras_group_id,
                "suggestions":suggestions,"groups":groups}),
            )
        }
        "promote" => promote(lib, data),
        "link-suggestion" => {
            let request: LinkExtrasSuggestionRequest = serde_json::from_value(data.clone())?;
            Ok(json!(lib.link_extras_suggestion_to_character(request)?))
        }
        "ignore-suggestion" => {
            lib.set_character_suggestion_ignored(required(data, "tag")?, true)?;
            Ok(json!({"ignored": true}))
        }
        "refresh" => Ok(json!(lib.request_refresh_in_scope(
            required(data, "targetId")?,
            data["expectedRevision"].as_i64().ok_or(Error::Stale)?,
            data["automatic"] == true
        )?)),
        _ => Err(Error::Stale),
    }
}

impl MemoEditor {
    /// Shelf suggestions must not compete with a promotion for the edit lease.
    pub fn extras_cards(
        reader: &rusqlite::Connection,
        series: &str,
        target: &str,
    ) -> Option<Vec<(String, Vec<String>)>> {
        let tx = reader.unchecked_transaction().ok()?;
        let matches = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM character_targets
             WHERE id=?1 AND series_classification_id=?2 AND role='extras')",
                [target, series],
                |r| r.get::<_, bool>(0),
            )
            .ok()?;
        if !matches {
            return None;
        }
        let items = Library::extras_suggestions_in(&tx, target).ok()?;
        Some(items.into_iter().map(|v| (v.tag, v.asset_ids)).collect())
    }

    /// Read-only list of 5+ image suggestions across all 미등록 buckets for Home.
    pub fn home_extras_suggestions(reader: &rusqlite::Connection) -> Vec<HomeExtrasSuggestion> {
        Library::all_extras_suggestions_in(reader).unwrap_or_default()
    }

    /// Existing named characters in a series for linking a Home suggestion.
    pub fn series_characters(reader: &rusqlite::Connection, series_id: &str) -> Vec<(String, String)> {
        let Ok(mut stmt) = reader.prepare(
            "SELECT id,display_name FROM character_targets
             WHERE series_classification_id=?1 AND role='character'
             ORDER BY display_name COLLATE NOCASE,id",
        ) else {
            return Vec::new();
        };
        stmt.query_map([series_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .ok()
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    pub fn character_action(
        &self,
        op: &str,
        data: &Value,
    ) -> std::result::Result<Value, &'static str> {
        action(&self.0, op, data).map_err(|error| match error {
            Error::Invalid(reason) => reason,
            Error::Stale | Error::NotFound => "목록이 변경됐습니다. 새로고침 후 다시 선택하십시오.",
            Error::Json(_) => "입력값과 선택 항목 확인 필요",
            Error::InvalidMessage(_) if matches!(op, "compose" | "promote" | "edit-character") => {
                "다른 캐릭터와 공유하는 레퍼런스는 확대 후 인물을 지정하거나 선택을 해제하십시오."
            }
            Error::Worker(_) => "인물 분석 실패 · 인식 환경 및 원본 이미지 확인 필요",
            Error::InvalidMessage(_) => "이미지 폴더와 분류 제외 상태를 확인하십시오.",
            _ => "캐릭터 작업 실패 · 다시 시도하십시오.",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::tests::Fixture;

    #[test]
    fn assigning_to_local_and_stale_external_targets_rolls_back_the_local_decision() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        let local = editor
            .character_action(
                "create",
                &json!({"seriesId":f.series,"displayName":"Local","assetIds":["asset-0"]}),
            )
            .unwrap();
        let other = editor
            .character_action(
                "create",
                &json!({"seriesId":f.outside,"displayName":"Other","assetIds":["asset-6"]}),
            )
            .unwrap();
        let request = json!({"seriesId":f.series,"assetIds":["asset-5"],"targets":[
            {"targetId":local["id"],"expectedFingerprint":local["fingerprint"]},
            {"targetId":other["id"],"expectedFingerprint":"stale"}
        ]});
        assert!(editor.character_action("assign", &request).is_err());
        let count: i64 = f
            .library
            .connection()
            .unwrap()
            .query_row(
                "SELECT count(*) FROM character_relations WHERE asset_id='asset-5'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn extras_promotion_keeps_the_source_when_the_chosen_group_disappears() {
        let f = Fixture::new();
        let editor = MemoEditor(f.library.clone());
        f.library
            .save_character_series(Series {
                classification_id: f.series.clone(),
                hero_asset_id: None,
                auto_classify: true,
            })
            .unwrap();
        let initial = f
            .library
            .create_character_extras_group(&f.series, "Source")
            .unwrap();
        let extras = initial.extras;
        editor
            .character_action(
                "assign",
                &json!({"seriesId":f.series,"assetIds":["asset-5"],"targets":[
                    {"targetId":extras.id,"expectedFingerprint":extras.fingerprint}
                ]}),
            )
            .unwrap();
        let view = editor
            .character_action("extras", &json!({"targetId":extras.id}))
            .unwrap();
        let promoted=editor.character_action("promote",&json!({"seriesId":f.series,"groupId":"deleted",
            "targetId":extras.id,"expectedFingerprint":view["fingerprint"],"displayName":"New",
            "assetIds":["asset-5"],"thumbnailAssetId":"asset-5","referenceAssetIds":[]
        }));
        assert!(promoted.is_err());
        let after = f.library.character_groups(&f.series).unwrap();
        assert_eq!(after[0].id, initial.group.id);
        assert!(after[0].target_ids.is_empty());
        assert_eq!(f.library.character_relations_for_asset("asset-5").unwrap(), vec![extras.id]);
    }
}
