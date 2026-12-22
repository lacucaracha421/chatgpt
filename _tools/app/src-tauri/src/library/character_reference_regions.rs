//! Explicit reference regions and bounded, source-validated inspection.
use super::{character_sources::Source, character_worker::{RuntimeConfig, BASELINE},
    characters::{Error, Result, Target}, Library};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, BTreeSet}, sync::{Arc, atomic::AtomicBool}};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegionBinding {
    pub content_hash: String,
    pub baseline_fingerprint: String,
    pub bounds: [u32; 4],
}
pub type RegionBindings = BTreeMap<String, RegionBinding>;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceInspection {
    pub asset_id: String,
    pub content_hash: String,
    pub baseline_fingerprint: String,
    pub width: u32,
    pub height: u32,
    pub boxes: Vec<[u32; 4]>,
    /// An explicit stored choice, or the single unambiguous detection.
    pub selected_index: Option<usize>,
    pub suggested_index: Option<usize>,
    pub state: String,
    /// The common person the worker inferred on its own. Workers predating common-reference
    /// identity selection omit this key and mean `None`.
    #[serde(default)]
    pub automatic_index: Option<usize>,
    /// Other characters this image already belongs to. Filled natively, never by the worker.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_characters: Vec<String>,
    /// Boxes (indexes into `boxes`) that are known to be another character's person on this
    /// image. Filled natively, never by the worker; such a box cannot be chosen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken_boxes: Vec<TakenBox>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TakenBox {
    pub index: usize,
    pub character: String,
    pub target_id: String,
    pub source: String,
}

/// A person of an image that another character is already registered on.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct KnownPerson {
    pub character: String,
    pub target_id: String,
    pub source: String,
    pub bounds: [f64; 4],
}

/// Two boxes are the same person when their intersection over union reaches this share.
/// The inspection and the save rule both decide through [`known_owner`], so they agree.
const SAME_PERSON_IOU: f64 = 0.5;

fn iou(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let overlap = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let union = (a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - overlap;
    if union > 0.0 { overlap / union } else { 0.0 }
}

/// The character a chosen box belongs to, when it overlaps a known person of another one.
pub(super) fn known_owner(people: &[KnownPerson], bounds: [u32; 4]) -> Option<&KnownPerson> {
    let chosen = bounds.map(f64::from);
    people.iter().find(|person| iou(&chosen, &person.bounds) >= SAME_PERSON_IOU)
}

/// A frame-sized box names nobody, in either orientation (EXIF may swap the axes).
fn whole_frame_f(b: &[f64; 4], width: u32, height: u32) -> bool {
    let (w, h) = (f64::from(width), f64::from(height));
    b[0] == 0.0 && b[1] == 0.0 && ((b[2] == w && b[3] == h) || (b[2] == h && b[3] == w))
}

/// Where a judgment's own record points at one person box.
enum Crop {
    Box([f64; 4]),
    /// An index into the detector's boxes for this image, which S36 records instead of a box.
    Index(usize),
}

/// The person one automatic or recommended judgment was about: `bestQueryCrop` of a B36
/// evidence (a scan, a stored decision snapshot), or the `queryCrop` S36 records. Only a
/// passed result counts, and never a whole-image fallback.
fn crop_of(evidence: &Value) -> Option<Crop> {
    if evidence["wholeFallback"] == true {
        return None;
    }
    if evidence["engine"] == "s36" {
        if let Some(bounds) = super::character_scan::box_region(&evidence["personBounds"]) {
            return Some(Crop::Box(bounds));
        }
        return usize::try_from(evidence["queryCrop"].as_u64()?).ok().map(Crop::Index);
    }
    if evidence["passed"] != true {
        return None;
    }
    let index = usize::try_from(evidence["bestQueryCrop"].as_u64()?).ok()?;
    super::character_scan::box_region(evidence["queryBoxes"].as_array()?.get(index)?).map(Crop::Box)
}

/// Matched person heights for `[target_id, asset_id]` pairs, from each pair's newest
/// recognition evidence for the image's current content. Missing crops stay unknown.
pub(super) fn matched_person_height_ratios(
    connection: &Connection,
    pairs: &str,
) -> Result<BTreeMap<(String, String), f64>> {
    let mut statement = connection.prepare(
        "WITH ranked AS (
            SELECT p.target_id,a.id AS asset_id,a.height,p.result_json,
                   ROW_NUMBER() OVER (PARTITION BY p.target_id,a.id ORDER BY e.generation DESC,e.id DESC) AS rank
            FROM json_each(?1) requested
            JOIN assets a ON a.id=json_extract(requested.value,'$[1]')
            JOIN character_autotag_evidence e ON e.asset_id=a.id AND e.content_hash=a.content_hash
            JOIN character_autotag_predictions p ON p.evidence_id=e.id
                AND p.target_id=json_extract(requested.value,'$[0]'))
         SELECT target_id,asset_id,height,result_json FROM ranked WHERE rank=1",
    )?;
    let rows = statement.query_map([pairs], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<f64>>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut ratios = BTreeMap::new();
    for row in rows {
        let (target, asset, height, result) = row?;
        let Some(height) = height.filter(|height| height.is_finite() && *height > 0.0) else {
            continue;
        };
        let Ok(result) = serde_json::from_str::<Value>(&result) else {
            continue;
        };
        if let Some(Crop::Box(bounds)) = crop_of(&result["evidence"]) {
            ratios.insert((target, asset), (bounds[3] - bounds[1]) / height);
        }
    }
    Ok(ratios)
}

/// The people of `asset` that characters other than `target` are registered on, read from
/// data that is already stored (no migration, no backfill):
///
/// * the character's own reference region on the image;
/// * the person its current acceptance was made on: the crop in the decision snapshot (B36
///   evidence, or the crop index S36 records), else the passed recommendation the review
///   showed for that character and image;
/// * nothing for a membership-only acceptance (맞음 · 위치 틀림) or when no box is known.
///
/// A box that covers the whole frame is never a person. An unknown box is simply absent, so
/// the caller keeps allowing any non-whole-frame person.
pub(super) fn known_people_of_others(
    connection: &Connection,
    target: Option<&str>,
    asset: &str,
) -> Result<Vec<KnownPerson>> {
    use rusqlite::OptionalExtension;
    let Some((Some(hash), width, height)) = connection
        .query_row("SELECT content_hash,width,height FROM assets WHERE id=?1", [asset], |r| {
            Ok((r.get::<_, Option<String>>(0)?, r.get::<_, u32>(1)?, r.get::<_, u32>(2)?))
        })
        .optional()?
    else {
        return Ok(Vec::new());
    };
    let mut people: Vec<KnownPerson> = Vec::new();
    let mut add = |target_id: &str, character: &str, source: &str, bounds: [f64; 4]| {
        let person = KnownPerson {
            character: character.to_string(),
            target_id: target_id.to_string(),
            source: source.to_string(),
            bounds,
        };
        if !whole_frame_f(&bounds, width, height) && !people.contains(&person) {
            people.push(person);
        }
    };
    let regions = connection
        .prepare_cached(
            "SELECT t.id,t.display_name,g.bounds_json FROM character_reference_regions g
             JOIN character_targets t ON t.id=g.target_id
             WHERE g.asset_id=?1 AND g.asset_hash=?3 AND t.role='character' AND (?2 IS NULL OR t.id<>?2)
             ORDER BY t.display_name",
        )?
        .query_map(params![asset, target, hash], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for (id, name, bounds) in regions {
        if let Ok(b) = serde_json::from_str::<[u32; 4]>(&bounds) {
            add(&id, &name, "reference", b.map(f64::from));
        }
    }
    let accepted = connection
        .prepare_cached(&format!(
            "SELECT t.id,t.display_name,d.reference_snapshot FROM character_relations r
             JOIN character_decisions d ON d.sequence=r.sequence
             JOIN character_targets t ON t.id=r.target_id
             WHERE r.asset_id=?1 AND d.asset_hash=?3 AND t.role='character' AND (?2 IS NULL OR t.id<>?2)
               AND NOT {}
             ORDER BY t.display_name",
            super::characters::learning_disabled_sql("d")
        ))?
        .query_map(params![asset, target, hash], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    // Newest scan of this image: its result for one character, or the detector's boxes.
    let latest_result = |character: Option<&str>| -> Option<Value> {
        let json: Option<String> = connection
            .query_row(
                "SELECT p.result_json FROM character_autotag_evidence e
                 JOIN character_autotag_predictions p ON p.evidence_id=e.id AND (?3 IS NULL OR p.target_id=?3)
                 WHERE e.asset_id=?1 AND e.content_hash=?2 ORDER BY e.generation DESC LIMIT 1",
                params![asset, hash, character],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        serde_json::from_str(&json?).ok()
    };
    for (id, name, snapshot) in accepted {
        let snapshot: Value = serde_json::from_str(&snapshot).unwrap_or(Value::Null);
        // The crop the judgment itself recorded; failing that, the recommendation the review
        // showed for this very character and image (the person box the user accepted).
        let crop = crop_of(&snapshot["prediction"])
            .or_else(|| crop_of(&latest_result(Some(&id))?["evidence"]));
        let bounds = match crop {
            Some(Crop::Box(bounds)) => Some(bounds),
            Some(Crop::Index(index)) => latest_result(None)
                .and_then(|result| result["evidence"]["queryBoxes"].as_array()?.get(index).cloned())
                .as_ref()
                .and_then(super::character_scan::box_region),
            None => None,
        };
        if let Some(bounds) = bounds {
            add(&id, &name, "accepted", bounds);
        }
    }
    Ok(people)
}

/// Marks the boxes of an inspected shared image that belong to another character. A taken
/// box is never a suggestion, an automatic pick, or the chosen person any more; an image
/// whose chosen person is taken asks for a choice again.
fn mark_taken_boxes(row: &mut ReferenceInspection, people: &[KnownPerson]) {
    row.taken_boxes = row
        .boxes
        .iter()
        .enumerate()
        .filter_map(|(index, b)| {
            known_owner(people, *b).map(|owner| TakenBox {
                index,
                character: owner.character.clone(),
                target_id: owner.target_id.clone(),
                source: owner.source.clone(),
            })
        })
        .collect();
    if row.taken_boxes.is_empty() {
        return;
    }
    let taken = |index: Option<usize>| index.is_some_and(|i| row.taken_boxes.iter().any(|t| t.index == i));
    let chosen_taken = taken(row.selected_index) || taken(row.automatic_index);
    if taken(row.suggested_index) {
        row.suggested_index = None;
    }
    if chosen_taken {
        row.selected_index = None;
        row.automatic_index = None;
        row.state = "needs_region".into();
    }
}

/// A name followed by 로 or 으로, by its last syllable (no final consonant or ㄹ takes 로).
pub(super) fn with_ro(name: &str) -> String {
    let particle = match name.chars().last() {
        Some(c) if ('\u{ac00}'..='\u{d7a3}').contains(&c) => {
            let final_consonant = (c as u32 - 0xac00) % 28;
            if final_consonant == 0 || final_consonant == 8 { "로" } else { "으로" }
        }
        _ => "로",
    };
    format!("{name}{particle}")
}

/// True when a box covers the entire frame, in either orientation (EXIF may swap the axes of
/// the stored dimensions). It is the one definition of "not a person" the save rule and the
/// inspection share: such a box scopes nothing to a person.
pub(super) fn is_whole_frame(bounds: [u32; 4], width: u32, height: u32) -> bool {
    bounds == [0, 0, width, height] || bounds == [0, 0, height, width]
}

/// An image shared with another character supplies a reference only through a person the
/// user chose. A detected or inferred person stays a suggestion, so the inspection asks for
/// a choice exactly where a save would otherwise be refused. A whole-frame box is never such
/// a person (the save refuses it), so a shared image does not offer it at all.
fn require_choice_for_shared(row: &mut ReferenceInspection, others: Vec<String>) {
    if !others.is_empty() && matches!(row.state.as_str(), "single" | "automatic") {
        row.suggested_index = row.automatic_index.or(row.selected_index);
        row.selected_index = None;
        row.automatic_index = None;
        row.state = "needs_region".into();
    }
    if others.is_empty() {
        // Nobody else owns the image, so a whole-frame use stays legal, but it is never
        // recommended as the person to pick.
        if row.state == "needs_region"
            && row.suggested_index.is_some_and(|i| is_whole_frame(row.boxes[i], row.width, row.height))
        {
            row.suggested_index = None;
        }
    } else {
        drop_whole_frame_boxes(row);
    }
    row.other_characters = others;
}

/// Removes whole-frame boxes and keeps every index pointing at the same box it named before.
/// A choice that named a removed box is no choice any more; an image left with no person box
/// at all reports `no_region`.
fn drop_whole_frame_boxes(row: &mut ReferenceInspection) {
    let keep: Vec<bool> = row.boxes.iter().map(|b| !is_whole_frame(*b, row.width, row.height)).collect();
    if keep.iter().all(|kept| *kept) {
        return;
    }
    let remap = |index: Option<usize>| {
        index.and_then(|i| keep[i].then(|| keep[..i].iter().filter(|kept| **kept).count()))
    };
    row.selected_index = remap(row.selected_index);
    row.suggested_index = remap(row.suggested_index);
    row.automatic_index = remap(row.automatic_index);
    row.boxes = row.boxes.iter().zip(&keep).filter(|(_, kept)| **kept).map(|(b, _)| *b).collect();
    let lost_choice = matches!(row.state.as_str(), "selected" | "single") && row.selected_index.is_none()
        || row.state == "automatic" && row.automatic_index.is_none();
    if lost_choice || row.state == "needs_region" {
        row.state = if row.boxes.is_empty() { "no_region" } else { "needs_region" }.into();
    }
}

/// Every region state the worker may report. `single`, `selected`, and `automatic` supply a
/// usable reference; `needs_region`, `no_region`, and `stale_region` describe an image the
/// detector could not resolve. Which of these counts as usable is a presentation decision
/// owned by the caller, so this validator only rejects states outside the protocol.
const INSPECTION_STATES: [&str; 6] = ["single","selected","automatic","needs_region","no_region","stale_region"];

/// Inspection is read-only and accepts one to twenty-five distinct images.
pub fn validate_inspection_ids(ids: &[String]) -> Result<()> {
    if ids.is_empty() || ids.len() > 25 || ids.iter().collect::<BTreeSet<_>>().len()!=ids.len() {
        return Err(Error::Invalid("인물 확인은 1~25장을 선택해 주세요."));
    }
    Ok(())
}

/// Draft regions may only describe images the caller is actually editing.
pub fn validate_region_ids(allowed: &[String], regions: &RegionBindings) -> Result<()> {
    if regions.len() > 25 || regions.keys().any(|id| !allowed.contains(id)) {
        return Err(Error::Invalid("선택한 레퍼런스의 인물 영역만 저장할 수 있습니다."));
    }
    Ok(())
}

/// Draft overrides replace the stored choice for exactly the requested images; an image
/// outside the request is rejected rather than silently ignored. Nothing is written back.
fn merged_regions(requested: &[String], stored: RegionBindings, overrides: Option<&RegionBindings>) -> Result<RegionBindings> {
    let Some(overrides) = overrides else { return Ok(stored); };
    if overrides.keys().any(|id| !requested.contains(id)) {
        return Err(Error::Invalid("요청한 레퍼런스의 인물 영역만 확인할 수 있습니다."));
    }
    let mut merged = stored;
    for (id, region) in overrides {
        merged.insert(id.clone(), region.clone());
    }
    Ok(merged)
}

/// [`read_regions`] for every target id in the JSON array `targets`, in one statement.
pub(super) fn read_regions_of(
    connection: &Connection,
    targets: &str,
) -> Result<BTreeMap<String, RegionBindings>> {
    let mut statement = connection.prepare_cached("SELECT target_id,asset_id,asset_hash,baseline_fingerprint,bounds_json FROM character_reference_regions WHERE target_id IN (SELECT value FROM json_each(?1))")?;
    let rows = statement.query_map([targets], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    let mut result = BTreeMap::<String, RegionBindings>::new();
    for row in rows {
        let (target, id, content_hash, baseline_fingerprint, bounds) = row?;
        result.entry(target).or_default().insert(
            id,
            RegionBinding {
                content_hash,
                baseline_fingerprint,
                bounds: serde_json::from_str(&bounds)?,
            },
        );
    }
    Ok(result)
}

pub(super) fn read_regions(connection: &Connection, target: &str) -> Result<RegionBindings> {
    let mut statement = connection.prepare("SELECT asset_id,asset_hash,baseline_fingerprint,bounds_json FROM character_reference_regions WHERE target_id=?1")?;
    let rows = statement.query_map([target], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))?;
    let mut result = BTreeMap::new();
    for row in rows {
        let (id, content_hash, baseline_fingerprint, bounds) = row?;
        result.insert(id, RegionBinding {content_hash, baseline_fingerprint, bounds:serde_json::from_str(&bounds)?});
    }
    Ok(result)
}

/// A binding must describe the current content of an in-scope image and stay inside the
/// decoded frame. Returns the hash so a caller never resolves the same image twice.
fn resolve_binding(connection: &Connection, series: &str, id: &str, region: &RegionBinding) -> Result<String> {
    let (hash, _) = super::characters::scoped_image(connection, series, id)?;
    if hash != region.content_hash || region.baseline_fingerprint != BASELINE {
        return Err(Error::Stale);
    }
    let b = region.bounds;
    let (width,height): (u32,u32) = connection.query_row("SELECT width,height FROM assets WHERE id=?1", [id], |r| Ok((r.get(0)?,r.get(1)?)))?;
    // EXIF may swap axes; exact membership is additionally checked by the worker.
    if b[0] >= b[2] || b[1] >= b[3]
        || !((b[2] <= width && b[3] <= height) || (b[2] <= height && b[3] <= width)) {
        return Err(Error::Invalid("인물 영역이 이미지 범위를 벗어났습니다."));
    }
    Ok(hash)
}

/// True when the binding still describes one person of the image's current content. A stale
/// or out-of-frame binding, or one covering the whole frame, scopes nothing to a person.
pub(super) fn is_person_region(
    connection: &Connection,
    series: &str,
    id: &str,
    region: &RegionBinding,
) -> Result<bool> {
    match resolve_binding(connection, series, id, region) {
        Ok(_) => {}
        Err(Error::Stale | Error::Invalid(_)) => return Ok(false),
        Err(error) => return Err(error),
    }
    let (width, height): (u32, u32) =
        connection.query_row("SELECT width,height FROM assets WHERE id=?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    Ok(!is_whole_frame(region.bounds, width, height))
}

pub(super) fn apply_regions(connection: &Connection, target: &Target, allowed: &[String], regions: &RegionBindings) -> Result<bool> {
    validate_region_ids(allowed, regions)?;
    let existing = read_regions(connection, &target.id)?;
    let mut changed = false;
    let series = target.series_classification_id.as_deref().ok_or(Error::Stale)?;
    for (id, region) in regions {
        let hash = resolve_binding(connection, series, id, region)?;
        if existing.get(id) == Some(region) { continue; }
        connection.execute("INSERT INTO character_reference_regions(target_id,asset_id,asset_hash,baseline_fingerprint,bounds_json) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(target_id,asset_id) DO UPDATE SET asset_hash=excluded.asset_hash,baseline_fingerprint=excluded.baseline_fingerprint,bounds_json=excluded.bounds_json",
            params![target.id,id,hash,region.baseline_fingerprint,serde_json::to_string(&region.bounds)?])?;
        changed = true;
    }
    Ok(changed)
}

pub(super) fn prune_regions(connection: &Connection, target: &str) -> Result<()> {
    connection.execute("DELETE FROM character_reference_regions WHERE target_id=?1
        AND NOT EXISTS(SELECT 1 FROM character_references r WHERE r.target_id=?1 AND r.asset_id=character_reference_regions.asset_id AND r.asset_hash=character_reference_regions.asset_hash)
        AND NOT EXISTS(SELECT 1 FROM character_learned_references r WHERE r.target_id=?1 AND r.asset_id=character_reference_regions.asset_id AND r.asset_hash=character_reference_regions.asset_hash)", [target])?;
    Ok(())
}

/// A worker response is only trusted after every field is re-derived from the request.
///
/// Every supported state is accepted, including the unresolved ones, because a partly
/// unresolved reference set is the normal case that manual verification exists to fix.
/// The state fixes the shape of one row:
///
/// * `selected` carries the crop the user bound, so it must name one.
/// * `single` is the one unambiguous detection, so it has exactly one box and index 0.
/// * `automatic` names the common person the worker inferred, and never a user's choice.
/// * `needs_region`, `no_region`, and `stale_region` resolve to no person at all.
///
/// `suggestedIndex` may mirror the automatic choice, because both name a crop of the same
/// detection list. An automatic result can therefore never satisfy a stored manual binding:
/// `verify_reference_region_selections` requires the bound bounds to be a member of `boxes`,
/// and only an explicit `selected` row resolves to the bounds the user bound.
fn validate_inspection_rows(expected: &[(String, String)], rows: &[ReferenceInspection]) -> Result<()> {
    if rows.len() != expected.len() { return Err(Error::Stale); }
    for ((id, hash), row) in expected.iter().zip(rows) {
        if !INSPECTION_STATES.iter().any(|state| *state == row.state) { return Err(Error::Stale); }
        if &row.asset_id != id || &row.content_hash != hash || row.baseline_fingerprint != BASELINE
            || row.width == 0 || row.height == 0 || row.boxes.len() > 8
            || row.boxes.iter().any(|b| b[0] >= b[2] || b[1] >= b[3] || b[2] > row.width || b[3] > row.height)
            || row.selected_index.is_some_and(|i| i >= row.boxes.len())
            || row.suggested_index.is_some_and(|i| i >= row.boxes.len())
            || row.automatic_index.is_some_and(|i| i >= row.boxes.len()) { return Err(Error::Stale); }
        let selected = matches!(row.state.as_str(), "selected" | "single");
        if selected != row.selected_index.is_some()
            || (row.state == "automatic") != row.automatic_index.is_some()
            || (row.state == "single" && (row.boxes.len() != 1 || row.selected_index != Some(0))) { return Err(Error::Stale); }
    }
    Ok(())
}

/// Evidence may use an older subset after strict additions, but not another person.
pub(super) fn selections_match(evidence: &Value, target: &Target) -> bool {
    let Some(hashes) = evidence["referenceHashes"].as_array() else { return false; };
    let selections = evidence["referenceSelections"].as_array();
    if selections.is_some_and(|s| s.len() != hashes.len()) { return false; }
    hashes.iter().enumerate().all(|(index, hash)| {
        let Some(reference) = target.usable_references().find(|r| hash.as_str() == Some(r.asset_hash.as_str())) else { return false; };
        let actual = selections.and_then(|s| s.get(index)).unwrap_or(&Value::Null);
        serde_json::to_value(&reference.region).is_ok_and(|expected| expected == *actual)
    })
}

impl Library {
    pub fn inspect_character_reference_regions(&self, series: &str, target_id: Option<&str>, ids: &[String], config: &RuntimeConfig) -> Result<Vec<ReferenceInspection>> {
        self.inspect_character_reference_regions_with_overrides(series,target_id,ids,None,config)
    }

    /// The same bounded inspection, but draft bindings replace the stored choice for the
    /// requested images only. Inspection never persists a region selection.
    pub fn inspect_character_reference_regions_with_overrides(&self, series: &str, target_id: Option<&str>, ids: &[String], overrides: Option<&RegionBindings>, config: &RuntimeConfig) -> Result<Vec<ReferenceInspection>> {
        self.inspect_rows(series, target_id, ids, overrides, config, true)
    }

    /// `shared_rule` applies the other-character rule to each row. Verifying a binding needs
    /// the detector's raw boxes instead, so it can compare against exactly what was bound.
    fn inspect_rows(&self, series: &str, target_id: Option<&str>, ids: &[String], overrides: Option<&RegionBindings>, config: &RuntimeConfig, shared_rule: bool) -> Result<Vec<ReferenceInspection>> {
        validate_inspection_ids(ids)?;
        let (inputs, regions) = {
            let c = self.connection()?;
            let stored = if let Some(id) = target_id {
                let target = self.read_character_target(&c,id)?;
                if target.series_classification_id.as_deref()!=Some(series) {return Err(Error::Stale);}
                read_regions(&c,id)?
            } else {BTreeMap::new()};
            // Scope is checked here; whether a binding still matches the image is the
            // worker's call. A saved or draft binding whose content hash, baseline, or
            // bounds no longer match is reported as `stale_region` for that row instead of
            // failing the whole inspection, and is never replaced by a guessed person.
            let regions = merged_regions(ids,stored,overrides)?;
            let inputs = ids.iter().map(|id| {
                let (hash,path)=super::characters::scoped_image(&c,series,id)?;
                Ok((id.clone(),hash,path))
            }).collect::<Result<Vec<_>>>()?;
            (inputs,regions)
        };
        let sources = inputs.iter().map(|(_,hash,path)| Source::capture(self,path,hash)).collect::<Result<Vec<_>>>()?;
        let refs = inputs.iter().zip(&sources).map(|((id,hash,_),source)| json!({"assetId":id,"hash":hash,"path":source.path(),"region":regions.get(id)})).collect::<Vec<_>>();
        let value = self.character_worker_pool.with(config,&self.root.join(".cache/characters"),Arc::new(AtomicBool::new(false)),true,|worker,_| {
            worker.send(&json!({"type":"inspect_references","references":refs}))?;
            worker.receive()
        })?;
        if value["type"]!="references_inspected" {return Err(Error::Worker(value["error"].as_str().unwrap_or("인물 영역을 확인하지 못했습니다.").into()));}
        let mut rows: Vec<ReferenceInspection> = serde_json::from_value(value["items"].clone())?;
        let expected = inputs.iter().map(|(id,hash,_)| (id.clone(),hash.clone())).collect::<Vec<_>>();
        validate_inspection_rows(&expected, &rows)?;
        for (((id, hash, path), source), row) in inputs.iter().zip(&sources).zip(&mut rows) {
            source.verify(self)?;
            let c = self.connection()?;
            if super::characters::scoped_image(&c, series, id)? != (hash.clone(), path.clone()) {
                return Err(Error::Stale);
            }
            if shared_rule {
                let others = super::character_hub::other_character_names(&c, target_id, id)?;
                let shared = !others.is_empty();
                require_choice_for_shared(row, others);
                if shared {
                    mark_taken_boxes(row, &known_people_of_others(&c, target_id, id)?);
                }
            }
        }
        Ok(rows)
    }

    pub fn verify_reference_region_selections(&self, series: &str, regions: &RegionBindings, config: &RuntimeConfig) -> Result<()> {
        if regions.is_empty() {return Ok(());}
        let ids=regions.keys().cloned().collect::<Vec<_>>();
        for row in self.inspect_rows(series,None,&ids,None,config,false)? {
            let region=&regions[&row.asset_id];
            if row.content_hash!=region.content_hash || row.baseline_fingerprint!=region.baseline_fingerprint
                || !row.boxes.contains(&region.bounds) {return Err(Error::Stale);}
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "character_reference_regions_tests.rs"]
mod tests;
