//! Use the same detector, source checks and atomic writes as the desktop commands.
use super::{runtime, CharacterSettingsDraft, Error, Library, Result, Target, TargetDraft};
use crate::library::{
    character_reference_candidates::{reference_set_hash, ConfirmReferenceBatch},
    character_reference_regions::{validate_inspection_ids, validate_region_ids, RegionBindings},
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Binding {
    revision: Option<i64>,
    set_hash: Option<String>,
    asset_ids: Vec<String>,
    #[serde(default)]
    display_name: String,
    regions: RegionBindings,
}

#[derive(Deserialize)]
struct Selection {
    request: ConfirmReferenceBatch,
    regions: RegionBindings,
}

fn inspect(
    lib: &Library,
    series: &str,
    target: Option<&Target>,
    ids: Vec<String>,
) -> Result<String> {
    validate_inspection_ids(&ids)?;
    let rows = lib.inspect_character_reference_regions(
        series,
        target.map(|t| t.id.as_str()),
        &ids,
        &runtime()?,
    )?;
    Ok(json!({
        "revision":target.map(|t| t.revision),
        "setHash":target.map(reference_set_hash).transpose()?,
        "assetIds":ids,"rows":rows,"regions":{}
    })
    .to_string())
}

fn verify(lib: &Library, series: &str, draft: &Binding) -> Result<()> {
    validate_inspection_ids(&draft.asset_ids)?;
    validate_region_ids(&draft.asset_ids, &draft.regions)?;
    if !draft.regions.is_empty() {
        lib.verify_reference_region_selections(series, &draft.regions, &runtime()?)?;
    }
    Ok(())
}

pub(super) fn register(
    lib: &Library,
    series: &str,
    group: &str,
    op: &str,
    value: &str,
) -> Result<String> {
    if op == "reference-new-preview" {
        return inspect(lib, series, None, super::selection(value)?);
    }
    let draft: Binding = serde_json::from_str(value)?;
    if draft.revision.is_some() || draft.set_hash.is_some() {
        return Err(Error::Stale);
    }
    verify(lib, series, &draft)?;
    lib.save_character_settings_in_group(
        CharacterSettingsDraft {
            target: TargetDraft {
                id: None,
                expected_revision: None,
                series_classification_id: Some(series.into()),
                linked_classification_id: None,
                display_name: draft.display_name,
                description: String::new(),
                thumbnail_asset_id: None,
                enabled: true,
            },
            reference_ids: draft.asset_ids,
            reference_regions: draft.regions,
        },
        true,
        super::optional(group),
    )?;
    Ok("레퍼런스와 함께 캐릭터를 등록했어요.".into())
}

pub(super) fn perform(lib: &Library, op: &str, target: Target, value: &str) -> Result<String> {
    let series = target
        .series_classification_id
        .as_deref()
        .ok_or(Error::Stale)?;
    let ids = target
        .usable_references()
        .filter_map(|r| r.asset_id.clone())
        .collect::<Vec<_>>();
    match op {
        "reference-preview" | "reference-add-preview" | "reference-bind"
            if target.manual_only || !target.enabled =>
        {
            Err(Error::Stale)
        }
        "reference-preview" => {
            if !ids.iter().any(|id| id == value) {
                return Err(Error::Stale);
            }
            inspect(lib, series, Some(&target), ids)
        }
        "reference-add-preview" => {
            let mut combined = ids.clone();
            for id in super::selection(value)? {
                if !combined.contains(&id) {
                    combined.push(id);
                }
            }
            if combined.len() == ids.len() {
                return Err(Error::Invalid("이미 등록된 레퍼런스예요."));
            }
            inspect(lib, series, Some(&target), combined)
        }
        "reference-bind" => {
            let change: Binding = serde_json::from_str(value)?;
            if change.revision != Some(target.revision)
                || change.set_hash != Some(reference_set_hash(&target)?)
                || !change.asset_ids.starts_with(&ids)
                || (change.asset_ids.len() == ids.len() && change.regions.is_empty())
            {
                return Err(Error::Stale);
            }
            verify(lib, series, &change)?;
            lib.save_character_settings(
                CharacterSettingsDraft {
                    target: TargetDraft {
                        id: Some(target.id),
                        expected_revision: Some(target.revision),
                        series_classification_id: target.series_classification_id,
                        linked_classification_id: target.linked_classification_id,
                        display_name: target.display_name,
                        description: target.description,
                        thumbnail_asset_id: target.thumbnail_asset_id,
                        enabled: target.enabled,
                    },
                    reference_ids: change.asset_ids,
                    reference_regions: change.regions,
                },
                true,
            )?;
            Ok("레퍼런스를 저장했어요.".into())
        }
        "recommend-preview" => {
            if !target.manual_only
                && target
                    .references
                    .iter()
                    .filter(|r| r.status == "ready" && r.asset_id.is_some())
                    .count()
                    >= 5
            {
                let reinforcement = lib.character_reference_reinforcement(&target.id)?;
                let mut regions = RegionBindings::new();
                let mut suggestions = Vec::new();
                let remaining = 25usize.saturating_sub(ids.len()).min(20);
                for ghost in reinforcement
                    .ghosts
                    .into_iter()
                    .filter(|g| !g.safe && !ids.contains(&g.asset_id))
                    .take(remaining)
                {
                    if let Some(region) = ghost.region {
                        regions.insert(ghost.asset_id.clone(), region);
                    }
                    suggestions.push(ghost.asset_id);
                }
                return Ok(json!({"ids":suggestions,"minimum":1,"regions":regions,
                    "run":reinforcement.pending_run,
                    "request":{"targetId":target.id,"expectedRevision":target.revision,
                    "expectedReferenceSetHash":reference_set_hash(&target)?,"confirmationMode":"add_learned"}
                }).to_string());
            }
            let page = lib.semantic_reference_candidates(&target.id, 20, &runtime()?)?;
            Ok(json!({"ids":page.suggested_asset_ids,"minimum":page.minimum_selection,
                "regions":page.regions,
                "request":{"targetId":target.id,"expectedRevision":page.target_revision,
                    "expectedReferenceSetHash":page.reference_set_hash,"confirmationMode":page.confirmation_mode}
            }).to_string())
        }
        "reinforce-undo" => {
            lib.undo_reference_reinforcement(&target.id, value)?;
            Ok("자동 보강을 되돌렸어요.".into())
        }
        "reinforce-ack" => {
            lib.acknowledge_reference_reinforcement(&target.id, value)?;
            Ok("자동 보강을 확인했어요.".into())
        }
        "recommend" => {
            let selection: Selection = serde_json::from_str(value)?;
            if selection.request.target_id != target.id
                || selection.request.asset_ids.is_empty()
                || selection
                    .regions
                    .keys()
                    .any(|id| !selection.request.asset_ids.contains(id))
            {
                return Err(Error::Stale);
            }
            if !selection.regions.is_empty() {
                lib.verify_reference_region_selections(series, &selection.regions, &runtime()?)?;
            }
            lib.confirm_reference_batch_with_regions(selection.request, selection.regions)?;
            Ok("추천 레퍼런스를 적용했어요.".into())
        }
        _ => Err(Error::Stale),
    }
}
