//! Character identity is separate from the asset's single direct folder.
use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::Library;

pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Library(#[from] super::error::LibraryError),
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Worker(String),
    #[error("캐릭터 분석 응답이 너무 큽니다.")]
    WorkerResponseTooLarge,
    #[error("캐릭터를 찾을 수 없습니다.")]
    NotFound,
    #[error("캐릭터 설정이 바뀌었습니다. 새로고침 후 다시 시도해 주세요.")]
    Stale,
    #[error("{0}")]
    Invalid(&'static str),
    #[error("{0}")]
    InvalidMessage(String),
    /// The inbound mobile rejection does not apply to this library any more.
    ///
    /// These are deliberately *typed* rather than `Invalid(&str)`: the receive pass must
    /// tell them apart to report a useful reason, and matching on message text would break
    /// silently the first time ordinary copy changed.
    #[error("제외할 자산을 찾을 수 없습니다.")]
    InboundTargetNotFound,
    #[error("자산 내용이 바뀌어 제외를 적용할 수 없습니다.")]
    InboundAssetChanged,
    #[error("기준 이미지는 제외할 수 없습니다.")]
    InboundProtectedReference,
}

pub(super) const REFERENCE_COUNT: usize = 5;
pub(super) const MAX_REFERENCES: usize = 25;
/// 기타 is never a recognition target: its name, folder link, references and settings are fixed.
pub(super) const EXTRAS_FIXED: &str =
    "기타는 이름이나 레퍼런스, 자동 인식 설정을 바꿀 수 없습니다.";
const CHARACTER_ASSIGN_SCORE: f64 = 0.85;
const SCOPED_IMAGE: &str = "WITH RECURSIVE scope(id) AS (
    SELECT id FROM classification_entries WHERE id = ?1
    UNION SELECT child.id FROM classification_entries child JOIN scope ON child.parent_id = scope.id
)
SELECT content_hash, relative_path FROM assets a
WHERE a.id = ?2 AND a.status = 'normal' AND a.media_kind = 'image'
AND EXISTS (SELECT 1 FROM asset_classifications ac
            WHERE ac.asset_id = a.id AND ac.classification_id IN (SELECT id FROM scope))";

/// [`SCOPED_IMAGE`] for many (series, Asset) pairs in one statement: the content hash and
/// relative path of each pair whose Asset is a normal image inside that series' folder tree.
fn scoped_images(
    connection: &Connection,
    pairs: &BTreeSet<(&str, &str)>,
) -> Result<BTreeMap<(String, String), (String, String)>> {
    if pairs.is_empty() {
        return Ok(BTreeMap::new());
    }
    // One recursive walk per distinct series and one read of the wanted Assets' folders,
    // matched here. A single statement joining every (series, Asset) pair against the
    // recursive scope re-walked the folder tree per pair (~4.9 s for 198 targets).
    let series = pairs
        .iter()
        .map(|(series, _)| *series)
        .collect::<BTreeSet<_>>();
    let assets = pairs
        .iter()
        .map(|(_, asset)| *asset)
        .collect::<BTreeSet<_>>();
    let mut scope = BTreeMap::<String, BTreeSet<String>>::new();
    let mut statement = connection.prepare_cached(
        "WITH RECURSIVE scope(series, id) AS (
            SELECT id, id FROM classification_entries WHERE id IN (SELECT value FROM json_each(?1))
            UNION SELECT scope.series, child.id FROM classification_entries child
            JOIN scope ON child.parent_id = scope.id
        )
        SELECT series, id FROM scope",
    )?;
    for row in statement.query_map([serde_json::to_string(&series)?], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (series, id) = row?;
        scope.entry(series).or_default().insert(id);
    }
    let mut found = BTreeMap::<String, (String, String, Vec<String>)>::new();
    let mut statement = connection.prepare_cached(
        "SELECT a.id, a.content_hash, a.relative_path, ac.classification_id
         FROM assets a JOIN asset_classifications ac ON ac.asset_id = a.id
         WHERE a.id IN (SELECT value FROM json_each(?1))
         AND a.status = 'normal' AND a.media_kind = 'image'",
    )?;
    for row in statement.query_map([serde_json::to_string(&assets)?], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })? {
        let (id, hash, path, folder) = row?;
        found
            .entry(id)
            .or_insert_with(|| (hash, path, Vec::new()))
            .2
            .push(folder);
    }
    let mut scoped = BTreeMap::new();
    for (series, asset) in pairs {
        let (Some(folders), Some((hash, path, classified))) =
            (scope.get(*series), found.get(*asset))
        else {
            continue;
        };
        if classified.iter().any(|folder| folders.contains(folder)) {
            scoped.insert(
                ((*series).to_owned(), (*asset).to_owned()),
                (hash.clone(), path.clone()),
            );
        }
    }
    Ok(scoped)
}

/// The database rows behind [`Library::read_character_targets`]; turned into targets by
/// [`Library::assemble_character_targets`], which needs no database lock.
#[derive(Debug, Default)]
pub(super) struct TargetRows {
    ids: Vec<String>,
    rows: BTreeMap<String, Target>,
    regions: BTreeMap<String, super::character_reference_regions::RegionBindings>,
    references: BTreeMap<String, Vec<(u32, Option<String>, String)>>,
    learned: BTreeMap<String, Vec<LearnedRow>>,
    scoped: BTreeMap<(String, String), (String, String)>,
}

/// (asset id, stored hash, current hash, relative path, Asset status, media kind)
type LearnedRow = (String, String, String, String, String, String);

impl TargetRows {
    /// Every Asset a listed card may show (thumbnail, references, learned references).
    pub(super) fn shown_asset_ids(&self) -> impl Iterator<Item = &str> {
        self.rows
            .values()
            .filter_map(|target| target.thumbnail_asset_id.as_deref())
            .chain(
                self.references
                    .values()
                    .flatten()
                    .filter_map(|(_, asset_id, _)| asset_id.as_deref()),
            )
            .chain(self.learned.values().flatten().map(|row| row.0.as_str()))
    }
}

/// Every database read for the listed targets, a fixed number of statements.
pub(super) fn read_character_target_rows(
    connection: &Connection,
    ids: &[String],
) -> Result<TargetRows> {
    if ids.is_empty() {
        return Ok(TargetRows::default());
    }
    let ids_json = serde_json::to_string(ids)?;
    let rows = connection
            .prepare_cached("SELECT id,series_classification_id,linked_classification_id,display_name,enabled,revision,description,
            (SELECT a.id FROM assets a WHERE a.id=thumbnail_asset_id AND a.status='normal'),manual_only,
            (SELECT position FROM character_folder_order WHERE target_id=character_targets.id AND legacy_sidebar=0),
            role,extras_group_id
            FROM character_targets WHERE id IN (SELECT value FROM json_each(?1))")?
            .query_map([&ids_json], |r| Ok(Target {
                id:r.get(0)?,folder_order:r.get(9)?,series_classification_id:r.get(1)?,linked_classification_id:r.get(2)?,display_name:r.get(3)?,
                role:r.get(10)?,extras_group_id:r.get(11)?,
                enabled:r.get(4)?,revision:r.get(5)?,description:r.get(6)?,thumbnail_asset_id:r.get(7)?,manual_only:r.get(8)?,references:Vec::new(),learned_references:Vec::new(),ready:false,fingerprint:String::new(),thumbnail_revisions:BTreeMap::new()
            }))?
            .map(|row| row.map(|target| (target.id.clone(), target)))
            .collect::<std::result::Result<BTreeMap<_, _>, _>>()?;
    let regions = super::character_reference_regions::read_regions_of(connection, &ids_json)?;
    let mut references = BTreeMap::<String, Vec<(u32, Option<String>, String)>>::new();
    for row in connection
            .prepare_cached("SELECT target_id,slot,asset_id,asset_hash FROM character_references WHERE target_id IN (SELECT value FROM json_each(?1)) ORDER BY target_id,slot")?
            .query_map([&ids_json], |r| {
                Ok((r.get::<_, String>(0)?, (r.get::<_, u32>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))
            })?
        {
            let (target, reference) = row?;
            references.entry(target).or_default().push(reference);
        }
    let mut learned = BTreeMap::<String, Vec<LearnedRow>>::new();
    for row in connection
            .prepare_cached("SELECT l.target_id,l.asset_id,l.asset_hash,a.content_hash,a.relative_path,a.status,a.media_kind FROM character_learned_references l JOIN assets a ON a.id=l.asset_id WHERE l.target_id IN (SELECT value FROM json_each(?1)) ORDER BY l.target_id,l.created_at,l.asset_id")?
            .query_map([&ids_json], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    (
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                    ),
                ))
            })?
        {
            let (target, reference) = row?;
            learned.entry(target).or_default().push(reference);
        }
    // Every (series, Asset) pair any reference may check, resolved in one statement.
    let mut pairs = BTreeSet::<(&str, &str)>::new();
    for (id, target) in &rows {
        let Some(series) = target.series_classification_id.as_deref() else {
            continue;
        };
        for (_, asset_id, _) in references.get(id).into_iter().flatten() {
            if let Some(asset_id) = asset_id {
                pairs.insert((series, asset_id));
            }
        }
        for (asset_id, ..) in learned.get(id).into_iter().flatten() {
            pairs.insert((series, asset_id));
        }
    }
    let scoped = scoped_images(connection, &pairs)?;
    Ok(TargetRows {
        ids: ids.to_vec(),
        rows,
        regions,
        references,
        learned,
        scoped,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetDraft {
    pub id: Option<String>,
    pub expected_revision: Option<i64>,
    pub series_classification_id: Option<String>,
    pub linked_classification_id: Option<String>,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    pub thumbnail_asset_id: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterSettingsDraft {
    #[serde(flatten)]
    pub target: TargetDraft,
    pub reference_ids: Vec<String>,
    #[serde(default)]
    pub reference_regions: super::character_reference_regions::RegionBindings,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRegistration {
    pub folder_id: String,
    pub series_id: String,
    pub recursive: bool,
    #[serde(default)]
    pub cleanup_folder: bool,
    pub expected_count: usize,
    pub expected_asset_fingerprint: String,
    pub target_id: Option<String>,
    pub expected_fingerprint: Option<String>,
    pub display_name: String,
    pub reference_ids: Vec<String>,
    pub thumbnail_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderAssetSnapshot {
    pub count: usize,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderRegistrationResult {
    pub target: Target,
    pub linked_asset_count: usize,
    pub reference_candidate_count: usize,
    pub source_folder_removed: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterMoveTarget {
    pub target_id: String,
    pub expected_fingerprint: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterAssignSuggestion {
    pub target_id: String,
    pub matched: u64,
    pub total: u64,
}

impl std::ops::Deref for FolderRegistrationResult {
    type Target = Target;
    fn deref(&self) -> &Self::Target {
        &self.target
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub slot: u32,
    pub asset_id: Option<String>,
    pub asset_hash: String,
    // ready / missing_asset / ineligible / changed_content / missing_file
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<super::character_reference_regions::RegionBinding>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    pub id: String,
    /// PC-only sidebar rank; null preserves the pre-migration locale ordering.
    pub folder_order: Option<i64>,
    pub series_classification_id: Option<String>,
    pub linked_classification_id: Option<String>,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    pub thumbnail_asset_id: Option<String>,
    pub enabled: bool,
    pub manual_only: bool,
    /// `"character"`, or `"extras"` for a 기타 bucket (never a recognition target; the screens
    /// show just "기타" and keep it last).
    pub role: String,
    /// The group a group's 기타 belongs to; null for characters and for a series' 기타.
    pub extras_group_id: Option<String>,
    pub revision: i64,
    pub references: Vec<Reference>,
    pub learned_references: Vec<Reference>,
    pub ready: bool,
    pub fingerprint: String,
    /// Current thumbnail revisions of the thumbnail and reference Assets, by Asset id (an
    /// Asset without a thumbnail is absent), so shelf cards can use cacheable thumbnail URLs.
    /// Filled only by [`Library::list_character_targets`] (the shelf's source, in one read for
    /// all targets); empty elsewhere. Not part of the fingerprint.
    pub thumbnail_revisions: BTreeMap<String, String>,
}

/// The listed Assets' current [`super::models::thumbnail_revision`]s in one statement, read
/// like the media protocol's thumbnail route; Assets without a served thumbnail are omitted.
pub(super) fn thumbnail_revisions<'a>(
    connection: &Connection,
    asset_ids: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, String>> {
    let ids = asset_ids.into_iter().collect::<BTreeSet<_>>();
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut statement = connection.prepare_cached(
        "SELECT id,thumbnail_relative_path FROM assets
         WHERE id IN (SELECT value FROM json_each(?1)) AND status IN ('normal','review')
         AND thumbnail_relative_path IS NOT NULL",
    )?;
    let rows = statement.query_map([serde_json::to_string(&ids)?], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut revisions = BTreeMap::new();
    for row in rows {
        let (id, path) = row?;
        revisions.insert(id, super::models::thumbnail_revision(&path));
    }
    Ok(revisions)
}

impl Target {
    /// Assets a card or editor may show: the chosen thumbnail and every linked reference.
    fn shown_asset_ids(&self) -> impl Iterator<Item = &str> {
        self.thumbnail_asset_id
            .iter()
            .chain(
                self.references
                    .iter()
                    .chain(&self.learned_references)
                    .filter_map(|reference| reference.asset_id.as_ref()),
            )
            .map(String::as_str)
    }

    /// A 기타 bucket: manual membership only, never recognized, never learned from.
    pub fn is_extras(&self) -> bool {
        self.role == "extras"
    }

    /// The two tables are legacy storage only; every valid reference has equal weight.
    pub(super) fn usable_references(&self) -> impl Iterator<Item = &Reference> {
        self.references
            .iter()
            .chain(&self.learned_references)
            .filter(|reference| reference.status == "ready")
    }

    pub(super) fn usable_learned_references(&self) -> impl Iterator<Item = &Reference> {
        self.learned_references
            .iter()
            .filter(|reference| reference.status == "ready")
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DecisionKind {
    Accepted,
    /// 맞음 · 영역 틀림: the image belongs to the character (stored as `accepted`), but the
    /// person box shown for it was another person. The row is membership only: no learning
    /// path (S36 witnesses, training labels, reference suggestions) reads it as evidence.
    AcceptedWrongRegion,
    #[serde(skip)]
    AcceptedMembershipOnly,
    /// The identity is correct but the image does not belong in this character's
    /// collection. Block the pair like a rejection without teaching a negative.
    ClassificationExcluded,
    Rejected,
    Cleared,
}
impl DecisionKind {
    fn stored(self) -> &'static str {
        match self {
            Self::Accepted | Self::AcceptedWrongRegion | Self::AcceptedMembershipOnly => "accepted",
            Self::Rejected | Self::ClassificationExcluded => "rejected",
            Self::Cleared => "cleared",
        }
    }
}

/// Membership-only decisions never supply positive or negative learning evidence.
pub(super) fn learning_disabled_sql(alias: &str) -> String {
    format!("COALESCE(json_extract({alias}.reference_snapshot,'$.learningDisabled'),0)=1")
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionRequest {
    pub target_id: String,
    pub expected_fingerprint: String,
    pub asset_ids: Vec<String>,
    pub decision: DecisionKind,
    // None means a manual decision. Predictions are not implemented in Batch 2.
    pub baseline_fingerprint: Option<String>,
    pub scan_id: Option<String>,
}

#[cfg(test)]
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub sequence: i64,
    pub asset_id: Option<String>,
    pub source_asset_id: String,
    pub asset_hash: String,
    pub decision: String,
    pub target_fingerprint: String,
    pub baseline_fingerprint: Option<String>,
    pub reference_snapshot: String,
    pub origin: String,
    pub created_at: String,
}

impl Library {
    pub fn list_character_targets(&self) -> Result<Vec<Target>> {
        // Rows and thumbnail revisions under the database lock; the reference file checks
        // (one per reference, a disk access each when not cached) after releasing it.
        let (rows, revisions) = {
            let connection = self.connection()?;
            let ids = connection
                .prepare("SELECT t.id FROM character_targets t JOIN character_folder_order o ON o.target_id=t.id ORDER BY o.position, t.id")?
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let rows = read_character_target_rows(&connection, &ids)?;
            let revisions = thumbnail_revisions(&connection, rows.shown_asset_ids())?;
            (rows, revisions)
        };
        let mut targets = self.assemble_character_targets(rows)?;
        for target in &mut targets {
            target.thumbnail_revisions = target
                .shown_asset_ids()
                .filter_map(|id| Some((id.to_owned(), revisions.get(id)?.clone())))
                .collect();
        }
        Ok(targets)
    }

    pub fn get_character_target(&self, id: &str) -> Result<Target> {
        self.character_targets_unlocked(&[id.to_owned()])?
            .pop()
            .ok_or(Error::NotFound)
    }

    /// The listed targets (missing ids skipped), holding the database lock only while their
    /// rows are read: the reference file checks run after it is released. For reads that
    /// need no transaction around the targets.
    pub(super) fn character_targets_unlocked(&self, ids: &[String]) -> Result<Vec<Target>> {
        let rows = read_character_target_rows(&*self.connection()?, ids)?;
        self.assemble_character_targets(rows)
    }

    #[cfg(test)]
    pub fn character_folder_image_count(
        &self,
        folder_id: String,
        recursive: bool,
    ) -> Result<usize> {
        let connection = self.connection()?;
        let ids = connection.prepare("WITH RECURSIVE scope(id) AS (SELECT ?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id WHERE ?2) SELECT a.id FROM assets a WHERE a.status='normal' AND a.media_kind='image' AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope)) ORDER BY a.id")?
            .query_map(params![folder_id,recursive], |r| r.get::<_,String>(0))?
            .collect::<std::result::Result<Vec<_>,_>>()?;
        Ok(ids.len())
    }

    #[cfg(test)]
    pub fn character_folder_asset_count(
        &self,
        folder_id: String,
        recursive: bool,
    ) -> Result<usize> {
        Ok(self
            .character_folder_asset_snapshot(folder_id, recursive)?
            .count)
    }

    pub fn character_folder_asset_snapshot(
        &self,
        folder_id: String,
        recursive: bool,
    ) -> Result<FolderAssetSnapshot> {
        let connection = self.connection()?;
        let ids = connection.prepare("WITH RECURSIVE scope(id) AS (SELECT ?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id WHERE ?2) SELECT a.id FROM assets a WHERE a.status='normal' AND a.media_kind IN ('image','gif','video') AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope)) ORDER BY a.id")?
            .query_map(params![folder_id,recursive], |r| r.get::<_,String>(0))?
            .collect::<std::result::Result<Vec<_>,_>>()?;
        Ok(FolderAssetSnapshot {
            count: ids.len(),
            fingerprint: asset_set_fingerprint(&connection, &ids)?,
        })
    }

    /// Register existing image, GIF and video memberships; references remain still images.
    pub fn register_character_folder(
        &self,
        request: FolderRegistration,
    ) -> Result<FolderRegistrationResult> {
        if request.reference_ids.len() > MAX_REFERENCES {
            return Err(Error::Invalid("레퍼런스는 최대 25장입니다."));
        }
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        super::character_containers::reject_container(&tx, &request.series_id)?;
        if super::classification::classification_in_role_scope(
            &tx,
            &request.series_id,
            "originals",
        )? {
            return Err(Error::Invalid(
                "오리지널 보관 영역은 캐릭터로 정리할 수 없습니다.",
            ));
        }
        let inside: bool = tx.query_row("WITH RECURSIVE scope(id) AS (SELECT id FROM classification_entries WHERE id=?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id) SELECT EXISTS(SELECT 1 FROM scope WHERE id=?2)", params![request.series_id,request.folder_id], |r| r.get(0))?;
        let same_container: bool = tx.query_row("WITH RECURSIVE tree(root,id) AS (SELECT classification_id,classification_id FROM classification_containers UNION ALL SELECT tree.root,e.id FROM tree JOIN classification_entries e ON e.parent_id=tree.id) SELECT EXISTS(SELECT 1 FROM tree a JOIN tree b ON a.root=b.root WHERE a.id=?1 AND b.id=?2)", params![request.series_id,request.folder_id], |r|r.get(0))?;
        if !inside && !same_container {
            return Err(Error::Invalid(
                "원본 폴더를 포함하는 시리즈를 선택해 주세요.",
            ));
        }
        let ids = tx.prepare("WITH RECURSIVE scope(id) AS (SELECT ?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id WHERE ?2) SELECT a.id FROM assets a WHERE a.status='normal' AND a.media_kind IN ('image','gif','video') AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope)) ORDER BY a.id")?
            .query_map(params![request.folder_id,request.recursive], |r| r.get::<_,String>(0))?
            .collect::<std::result::Result<Vec<_>,_>>()?;
        if ids.is_empty()
            || ids.len() != request.expected_count
            || asset_set_fingerprint(&tx, &ids)? != request.expected_asset_fingerprint
        {
            return Err(Error::Invalid(
                "폴더의 자산 구성이 바뀌었습니다. 목록을 다시 확인해 주세요.",
            ));
        }
        if !inside {
            Self::set_asset_classification_cause_in(&tx, &super::models::SetAssetClassification {
                asset_ids: ids.clone(), classification_id: Some(request.series_id.clone()),
            }, super::character_autotag::Cause::AutomaticFinalization)?;
        }
        let target = if let Some(id) = request.target_id {
            let target = self.read_character_target(&tx, &id)?;
            if target.is_extras() {
                return Err(Error::Invalid(EXTRAS_FIXED));
            }
            if target.series_classification_id.as_deref() != Some(&request.series_id)
                || request.expected_fingerprint.as_deref() != Some(&target.fingerprint)
            {
                return Err(Error::Stale);
            }
            target
        } else {
            let name = request.display_name.trim();
            if name.is_empty() {
                return Err(Error::Invalid("캐릭터 이름을 입력해 주세요."));
            }
            let duplicate: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM character_targets WHERE series_classification_id=?1 AND (display_name=?2 OR linked_classification_id=?3))", params![request.series_id,name,request.folder_id], |r| r.get(0))?;
            if duplicate {
                return Err(Error::Invalid(
                    "이미 등록된 캐릭터를 연결 대상으로 선택해 주세요.",
                ));
            }
            let id = uuid::Uuid::new_v4().to_string();
            let now = chrono::Utc::now().to_rfc3339();
            tx.execute(
                "INSERT OR IGNORE INTO character_series(classification_id) VALUES(?1)",
                [&request.series_id],
            )?;
            if let Some(image) = &request.thumbnail_id {
                if !ids.contains(image) {
                    return Err(Error::Invalid("대표 이미지는 대상 폴더에서 선택해 주세요."));
                }
                super::character_hub::validate_art(&tx, image)?;
            }
            let manual_only = request.reference_ids.len() < REFERENCE_COUNT;
            tx.execute("INSERT INTO character_targets(id,series_classification_id,linked_classification_id,display_name,enabled,manual_only,thumbnail_asset_id,created_at,updated_at) VALUES(?1,?2,?3,?4,1,?5,?6,?7,?7)", params![id,request.series_id,inside.then_some(&request.folder_id),name,manual_only,request.thumbnail_id,now])?;
            if manual_only {
                tx.execute(
                    "INSERT INTO character_manual_targets(target_id,created_at) VALUES(?1,?2)",
                    params![id, now],
                )?;
            }
            let mut hashes = BTreeSet::new();
            for (slot, image) in request.reference_ids.iter().enumerate() {
                if !ids.contains(image) {
                    return Err(Error::Invalid("기준 이미지는 대상 폴더에서 선택해 주세요."));
                }
                super::character_hub::validate_character_selection(
                    &tx,
                    &request.series_id,
                    Some(&id),
                    image,
                )?;
                let (hash, path) = scoped_image(&tx, &request.series_id, image)?;
                self.open_library_media(&path)?;
                if !hashes.insert(hash.clone()) {
                    return Err(Error::Invalid("기준 이미지가 중복되었습니다."));
                }
                if slot < REFERENCE_COUNT {
                    tx.execute("INSERT INTO character_references(target_id,slot,asset_id,asset_hash) VALUES(?1,?2,?3,?4)", params![id,slot as i64,image,hash])?;
                } else {
                    tx.execute("INSERT INTO character_learned_references(target_id,asset_id,asset_hash,created_at) VALUES(?1,?2,?3,?4)", params![id,image,hash,now])?;
                }
            }
            self.read_character_target(&tx, &id)?
        };
        for chunk in ids.chunks(200) {
            self.write_character_decisions(
                &tx,
                DecisionRequest {
                    target_id: target.id.clone(),
                    expected_fingerprint: target.fingerprint.clone(),
                    asset_ids: chunk.to_vec(),
                    decision: DecisionKind::Accepted,
                    baseline_fingerprint: None,
                    scan_id: None,
                },
            )?;
        }
        let reference_candidate_count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM character_relations r
             JOIN assets a ON a.id=r.asset_id AND a.status='normal' AND a.media_kind='image'
             WHERE r.target_id=?1
               AND NOT EXISTS(SELECT 1 FROM character_relations other JOIN character_targets ot ON ot.id=other.target_id AND ot.role='character' WHERE other.asset_id=r.asset_id AND other.target_id<>r.target_id)
               AND NOT EXISTS(SELECT 1 FROM character_references base WHERE base.target_id=r.target_id AND base.asset_id=r.asset_id)
               AND NOT EXISTS(SELECT 1 FROM character_learned_references learned WHERE learned.target_id=r.target_id AND learned.asset_id=r.asset_id)
               AND NOT EXISTS(SELECT 1 FROM character_reference_exclusions excluded WHERE excluded.target_id=r.target_id AND excluded.asset_id=r.asset_id)",
            [&target.id],
            |row| row.get(0),
        )?;
        let mut source_folder_removed = false;
        if request.cleanup_folder && request.folder_id != request.series_id {
            // Descendant folders and assets not included in registration keep their structure.
            let direct = tx.prepare("SELECT asset_id FROM asset_classifications WHERE classification_id=?1 ORDER BY asset_id")?.query_map([&request.folder_id],|r|r.get::<_,String>(0))?.collect::<std::result::Result<Vec<_>,_>>()?;
            let moving = direct
                .into_iter()
                .filter(|id| ids.contains(id))
                .collect::<Vec<_>>();
            if !moving.is_empty() {
                Self::set_asset_classification_cause_in(
                    &tx,
                    &super::models::SetAssetClassification {
                        asset_ids: moving,
                        classification_id: Some(request.series_id.clone()),
                    },
                    super::character_autotag::Cause::AutomaticFinalization,
                )?;
            }
            let retained: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM classification_entries WHERE parent_id=?1) OR EXISTS(SELECT 1 FROM asset_classifications WHERE classification_id=?1) OR EXISTS(SELECT 1 FROM character_series WHERE classification_id=?1) OR EXISTS(SELECT 1 FROM character_targets WHERE linked_classification_id=?1 AND id<>?2)",params![request.folder_id,target.id],|r|r.get(0))?;
            if !retained {
                tx.execute(
                    "DELETE FROM classification_entries WHERE id=?1",
                    [&request.folder_id],
                )?;
                source_folder_removed = true;
            }
        }
        let result = self.read_character_target(&tx, &target.id)?;
        let linked_asset_count = ids.len();
        tx.commit()?;
        Ok(FolderRegistrationResult {
            target: result,
            linked_asset_count,
            reference_candidate_count: reference_candidate_count.max(0) as usize,
            source_folder_removed,
        })
    }

    #[cfg(test)]
    pub fn save_character_target(&self, draft: TargetDraft) -> Result<Target> {
        self.save_character_target_selection(draft, false)
    }

    pub fn save_character_target_selection(
        &self,
        draft: TargetDraft,
        strict: bool,
    ) -> Result<Target> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let result = self.save_character_target_selection_in(&transaction, draft, strict, false)?;
        transaction.commit()?;
        Ok(result)
    }

    pub fn save_character_settings(
        &self,
        request: CharacterSettingsDraft,
        strict: bool,
    ) -> Result<Target> {
        self.save_character_settings_in_group(request, strict, None)
    }

    pub fn save_character_settings_in_group(
        &self,
        request: CharacterSettingsDraft,
        strict: bool,
        group_id: Option<&str>,
    ) -> Result<Target> {
        if group_id.is_some() && request.target.id.is_some() {
            return Err(Error::Stale);
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let manual_on_create =
            request.target.id.is_none() && request.reference_ids.len() < REFERENCE_COUNT;
        super::character_reference_regions::validate_region_ids(
            &request.reference_ids,
            &request.reference_regions,
        )?;
        let saved = self.save_character_target_with_regions_in(
            &transaction,
            request.target,
            strict,
            manual_on_create,
            Some(&request.reference_regions),
        )?;
        let regions_changed = super::character_reference_regions::apply_regions(
            &transaction,
            &saved,
            &request.reference_ids,
            &request.reference_regions,
        )?;
        let result = self.replace_character_references_selection_in(
            &transaction,
            &saved.id,
            saved.revision,
            &request.reference_ids,
            strict,
        )?;
        if regions_changed {
            transaction.execute(
                "UPDATE character_targets SET revision=revision+1 WHERE id=?1",
                [&saved.id],
            )?;
        }
        let result = self.read_character_target(&transaction, &result.id)?;
        if let Some(group_id) = group_id {
            super::character_groups::add_new_member(
                &transaction,
                group_id,
                result.series_classification_id.as_deref().ok_or(Error::Stale)?,
                &result.id,
            )?;
        }
        transaction.commit()?;
        Ok(result)
    }

    pub(super) fn save_character_target_selection_in(
        &self,
        transaction: &Connection,
        draft: TargetDraft,
        strict: bool,
        manual_on_create: bool,
    ) -> Result<Target> {
        self.save_character_target_with_regions_in(
            transaction,
            draft,
            strict,
            manual_on_create,
            None,
        )
    }

    fn save_character_target_with_regions_in(
        &self,
        transaction: &Connection,
        draft: TargetDraft,
        strict: bool,
        manual_on_create: bool,
        regions: Option<&super::character_reference_regions::RegionBindings>,
    ) -> Result<Target> {
        let name = draft.display_name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("캐릭터 이름을 입력해 주세요."));
        }
        if draft.id.is_none() && draft.series_classification_id.is_none() {
            return Err(Error::Invalid("시리즈 폴더를 선택해 주세요."));
        }
        if let Some(series) = draft.series_classification_id.as_deref() {
            super::character_containers::reject_container(transaction, series)?;
            if super::classification::classification_in_role_scope(
                transaction,
                series,
                "originals",
            )? {
                return Err(Error::Invalid(
                    "오리지널 보관 영역에서는 캐릭터를 등록할 수 없습니다.",
                ));
            }
        }
        for id in draft
            .series_classification_id
            .iter()
            .chain(draft.linked_classification_id.iter())
        {
            if !transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM classification_entries WHERE id=?1)",
                [id],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(Error::Invalid("연결할 폴더를 찾을 수 없습니다."));
            }
        }
        if let Some(image) = &draft.thumbnail_asset_id {
            super::character_hub::validate_art(transaction, image)?;
            let unchanged = draft
                .id
                .as_deref()
                .map(|id| self.read_character_target(transaction, id))
                .transpose()?
                .is_some_and(|t| t.thumbnail_asset_id.as_ref() == Some(image));
            if strict && !unchanged {
                super::character_hub::validate_character_selection_with_region(
                    transaction,
                    draft
                        .series_classification_id
                        .as_deref()
                        .ok_or(Error::Stale)?,
                    draft.id.as_deref(),
                    image,
                    regions.and_then(|regions| regions.get(image)),
                )?;
            }
        }
        if let Some(series) = &draft.series_classification_id {
            transaction.execute(
                "INSERT OR IGNORE INTO character_series(classification_id) VALUES(?1)",
                [series],
            )?;
        }
        // The (series, name) unique index would otherwise surface as a raw SQLite error.
        if transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_targets
                WHERE series_classification_id IS ?1 AND display_name=?2 AND id IS NOT ?3)",
            params![draft.series_classification_id, name, draft.id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::Invalid(
                "이 시리즈에 같은 이름의 캐릭터가 이미 있습니다. 다른 이름을 입력해 주세요.",
            ));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let id = if let Some(id) = draft.id {
            let previous = self.read_character_target(transaction, &id)?;
            if previous.is_extras() {
                return Err(Error::Invalid(EXTRAS_FIXED));
            }
            if draft.expected_revision != Some(previous.revision) {
                return Err(Error::Stale);
            }
            if previous.display_name != name
                || previous.series_classification_id != draft.series_classification_id
                || previous.linked_classification_id != draft.linked_classification_id
                || previous.enabled != draft.enabled
            {
                transaction.execute("UPDATE character_targets SET series_classification_id=?2, linked_classification_id=?3,
                    display_name=?4, enabled=?5, revision=revision+1, updated_at=?6 WHERE id=?1",
                    params![id, draft.series_classification_id, draft.linked_classification_id, name, draft.enabled, now])?;
            }
            id
        } else {
            if draft.expected_revision.is_some() {
                return Err(Error::Stale);
            }
            let id = uuid::Uuid::new_v4().to_string();
            transaction.execute("INSERT INTO character_targets
                (id,series_classification_id,linked_classification_id,display_name,enabled,manual_only,created_at,updated_at)
                VALUES(?1,?2,?3,?4,?5,?6,?7,?7)", params![id,draft.series_classification_id,draft.linked_classification_id,name,draft.enabled,manual_on_create,now])?;
            if manual_on_create {
                transaction.execute(
                    "INSERT INTO character_manual_targets(target_id,created_at) VALUES(?1,?2)",
                    params![id, now],
                )?;
            }
            id
        };
        transaction.execute(
            "UPDATE character_targets SET description=?2, thumbnail_asset_id=?3 WHERE id=?1",
            params![id, draft.description, draft.thumbnail_asset_id],
        )?;
        self.read_character_target(transaction, &id)
    }

    #[cfg(test)]
    pub fn add_character_learned_references(
        &self,
        id: &str,
        expected_revision: i64,
        asset_ids: &[String],
    ) -> Result<Target> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let result = self.add_character_learned_references_in(
            &transaction,
            id,
            expected_revision,
            asset_ids,
        )?;
        transaction.commit()?;
        Ok(result)
    }

    pub(super) fn add_character_learned_references_in(
        &self,
        transaction: &Connection,
        id: &str,
        expected_revision: i64,
        asset_ids: &[String],
    ) -> Result<Target> {
        let ids = asset_ids.iter().collect::<BTreeSet<_>>();
        if ids.is_empty() || ids.len() > 20 {
            return Err(Error::Invalid(
                "학습 이미지는 한 번에 1~20장까지 선택해 주세요.",
            ));
        }
        let target = self.read_character_target(transaction, id)?;
        if target.is_extras() {
            return Err(Error::Invalid(EXTRAS_FIXED));
        }
        if target.revision != expected_revision {
            return Err(Error::Stale);
        }
        let series = target
            .series_classification_id
            .as_deref()
            .ok_or(Error::Invalid("시리즈 폴더를 다시 연결해 주세요."))?;
        let mut hashes = transaction
            .prepare("SELECT asset_hash FROM character_learned_references WHERE target_id=?1")?
            .query_map([id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<BTreeSet<_>, _>>()?;
        for reference in &target.references {
            hashes.insert(reference.asset_hash.clone());
        }
        let existing: i64 = transaction.query_row(
            "SELECT COUNT(*) FROM character_learned_references WHERE target_id=?1",
            [id],
            |row| row.get(0),
        )?;
        let mut additions = Vec::new();
        let mut protected = 0;
        for asset_id in ids {
            let assigned: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM character_relations WHERE target_id=?1 AND asset_id=?2)", params![id,asset_id], |row| row.get(0))?;
            if !assigned {
                return Err(Error::Invalid(
                    "먼저 이 캐릭터로 승인한 이미지만 학습에 추가할 수 있습니다.",
                ));
            }
            super::character_hub::validate_character_selection(
                transaction,
                series,
                Some(id),
                asset_id,
            )?;
            let (hash, path) = scoped_image(transaction, series, asset_id)?;
            self.open_library_media(&path)?;
            let current: Option<String> = transaction.query_row("SELECT asset_hash FROM character_learned_references WHERE target_id=?1 AND asset_id=?2", params![id,asset_id], |row| row.get(0)).optional()?;
            if current.as_deref() == Some(&hash) {
                protected += transaction.execute("UPDATE character_learned_references SET provenance='user' WHERE target_id=?1 AND asset_id=?2 AND provenance<>'user'", params![id,asset_id])?;
                continue;
            }
            if !hashes.insert(hash.clone()) {
                return Err(Error::Invalid(
                    "내용이 같은 학습 이미지는 중복해서 추가할 수 없습니다.",
                ));
            }
            additions.push((asset_id.clone(), hash));
        }
        if target.references.len() + existing as usize + additions.len() > MAX_REFERENCES {
            return Err(Error::Invalid(
                "레퍼런스는 휴지통 보관분을 포함해 최대 25장입니다.",
            ));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let changed = !additions.is_empty() || protected > 0;
        for (asset_id, hash) in additions {
            transaction.execute(
                "DELETE FROM character_reference_exclusions WHERE target_id=?1 AND asset_id=?2",
                params![id, asset_id],
            )?;
            transaction.execute("INSERT INTO character_learned_references(target_id,asset_id,asset_hash,created_at,provenance) VALUES(?1,?2,?3,?4,'user') ON CONFLICT(target_id,asset_id) DO UPDATE SET asset_hash=excluded.asset_hash,created_at=excluded.created_at,provenance='user'", params![id,asset_id,hash,now])?;
        }
        if changed {
            transaction.execute(
                "UPDATE character_targets SET revision=revision+1,updated_at=?2 WHERE id=?1",
                params![id, now],
            )?;
            if target.manual_only
                && self
                    .read_character_target(transaction, id)?
                    .usable_references()
                    .count()
                    >= REFERENCE_COUNT
            {
                transaction.execute(
                    "UPDATE character_targets SET manual_only=0 WHERE id=?1",
                    [id],
                )?;
                transaction.execute(
                    "DELETE FROM character_manual_targets WHERE target_id=?1",
                    [id],
                )?;
            }
        }
        self.read_character_target(transaction, id)
    }

    #[cfg(test)]
    pub fn exclude_character_reference(
        &self,
        id: &str,
        expected_revision: i64,
        asset_id: &str,
    ) -> Result<Target> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let result =
            self.exclude_character_reference_in(&transaction, id, expected_revision, asset_id)?;
        transaction.commit()?;
        Ok(result)
    }

    pub(super) fn exclude_character_reference_in(
        &self,
        transaction: &Connection,
        id: &str,
        expected_revision: i64,
        asset_id: &str,
    ) -> Result<Target> {
        let target = self.read_character_target(&transaction, id)?;
        if target.is_extras() {
            return Err(Error::Invalid(EXTRAS_FIXED));
        }
        if target.revision != expected_revision {
            return Err(Error::Stale);
        }
        let removed = transaction.execute(
            "DELETE FROM character_learned_references WHERE target_id=?1 AND asset_id=?2",
            params![id, asset_id],
        )? + transaction.execute(
            "DELETE FROM character_references WHERE target_id=?1 AND asset_id=?2",
            params![id, asset_id],
        )?;
        if removed > 0 {
            transaction.execute("INSERT OR IGNORE INTO character_reference_exclusions(target_id,asset_id,created_at) VALUES(?1,?2,?3)", params![id,asset_id,chrono::Utc::now().to_rfc3339()])?;
            transaction.execute(
                "UPDATE character_targets SET revision=revision+1,updated_at=?2 WHERE id=?1",
                params![id, chrono::Utc::now().to_rfc3339()],
            )?;
        } else {
            let known: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM character_reference_exclusions WHERE target_id=?1 AND asset_id=?2)", params![id,asset_id], |row| row.get(0))?;
            if !known {
                return Err(Error::Invalid(
                    "현재 레퍼런스가 아닙니다. 새로고침 후 확인해 주세요.",
                ));
            }
        }
        self.read_character_target(transaction, id)
    }

    #[cfg(test)]
    pub fn replace_character_references(
        &self,
        id: &str,
        expected_revision: i64,
        asset_ids: &[String],
    ) -> Result<Target> {
        self.replace_character_references_selection(id, expected_revision, asset_ids, false)
    }

    pub fn replace_character_references_selection(
        &self,
        id: &str,
        expected_revision: i64,
        asset_ids: &[String],
        strict: bool,
    ) -> Result<Target> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let result = self.replace_character_references_selection_in(
            &transaction,
            id,
            expected_revision,
            asset_ids,
            strict,
        )?;
        transaction.commit()?;
        Ok(result)
    }

    pub(super) fn replace_character_references_selection_in(
        &self,
        transaction: &Connection,
        id: &str,
        expected_revision: i64,
        asset_ids: &[String],
        strict: bool,
    ) -> Result<Target> {
        if asset_ids.len() > MAX_REFERENCES
            || asset_ids.iter().collect::<BTreeSet<_>>().len() != asset_ids.len()
        {
            return Err(Error::Invalid(
                "레퍼런스는 중복 없이 최대 25장까지 지정할 수 있습니다.",
            ));
        }
        let previous = self.read_character_target(transaction, id)?;
        if previous.is_extras() {
            return Err(Error::Invalid(EXTRAS_FIXED));
        }
        if previous.revision != expected_revision {
            return Err(Error::Stale);
        }
        let series = previous
            .series_classification_id
            .as_deref()
            .ok_or(Error::Invalid("시리즈 폴더를 다시 연결해 주세요."))?;
        let mut hashes = BTreeSet::new();
        let mut values = Vec::new();
        for (index, asset_id) in asset_ids.iter().enumerate() {
            if strict {
                super::character_hub::validate_character_selection_at_slot(
                    transaction,
                    series,
                    Some(id),
                    asset_id,
                    None,
                    Some(index + 1),
                )?;
            }
            let (hash, path) = scoped_image(transaction, series, asset_id)?;
            self.open_library_media(&path)?;
            if !hashes.insert(hash.clone()) {
                return Err(Error::Invalid(
                    "내용이 같은 기준 이미지를 중복 지정할 수 없습니다.",
                ));
            }
            values.push((asset_id.clone(), hash));
        }
        let promote_manual = previous.manual_only && values.len() >= REFERENCE_COUNT;
        // Hidden trash references retain their link for restore. Other unavailable
        // rows can be removed explicitly, but an ordinary settings save preserves them.
        for reference in previous
            .references
            .iter()
            .chain(&previous.learned_references)
        {
            if reference.status != "ready" {
                if let Some(asset_id) = &reference.asset_id {
                    if !values.iter().any(|(id, _)| id == asset_id)
                        && hashes.insert(reference.asset_hash.clone())
                    {
                        values.push((asset_id.clone(), reference.asset_hash.clone()));
                    }
                }
            }
        }
        if values.len() > MAX_REFERENCES {
            return Err(Error::Invalid(
                "레퍼런스는 휴지통 보관분을 포함해 최대 25장입니다.",
            ));
        }
        let previous_values = previous
            .references
            .iter()
            .chain(&previous.learned_references)
            .filter_map(|r| r.asset_id.clone().map(|id| (id, r.asset_hash.clone())))
            .collect::<BTreeSet<_>>();
        let unchanged = previous_values == values.iter().cloned().collect::<BTreeSet<_>>();
        // Saving an existing selection is still an explicit user choice, even
        // when the reference list itself has not changed.
        let protected = transaction.execute(
            "UPDATE character_learned_references SET provenance='user'
             WHERE target_id=?1 AND provenance<>'user'
             AND asset_id IN (SELECT value FROM json_each(?2))",
            params![id, serde_json::to_string(asset_ids)?],
        )?;
        if !unchanged {
            transaction.execute("DELETE FROM character_references WHERE target_id=?1", [id])?;
            transaction.execute(
                "DELETE FROM character_learned_references WHERE target_id=?1",
                [id],
            )?;
            let reference_time = chrono::Utc::now();
            let now = reference_time.to_rfc3339();
            for (slot, (asset_id, hash)) in values.iter().enumerate() {
                if slot < REFERENCE_COUNT {
                    transaction.execute("INSERT INTO character_references(target_id,slot,asset_id,asset_hash) VALUES(?1,?2,?3,?4)", params![id,slot as i64,asset_id,hash])?;
                } else {
                    let created_at =
                        (reference_time + chrono::Duration::microseconds(slot as i64)).to_rfc3339();
                    transaction.execute("INSERT INTO character_learned_references(target_id,asset_id,asset_hash,created_at) VALUES(?1,?2,?3,?4)", params![id,asset_id,hash,created_at])?;
                }
                transaction.execute(
                    "DELETE FROM character_reference_exclusions WHERE target_id=?1 AND asset_id=?2",
                    params![id, asset_id],
                )?;
            }
            for (removed_id, _) in previous_values.difference(&values.iter().cloned().collect()) {
                if !values.iter().any(|(asset_id, _)| asset_id == removed_id) {
                    transaction.execute("INSERT OR IGNORE INTO character_reference_exclusions(target_id,asset_id,created_at) VALUES(?1,?2,?3)", params![id,removed_id,now])?;
                }
            }
            transaction.execute(
                "UPDATE character_targets SET manual_only=CASE WHEN ?3 THEN 0 ELSE manual_only END,revision=revision+1,updated_at=?2 WHERE id=?1",
                params![id, chrono::Utc::now().to_rfc3339(), promote_manual],
            )?;
        } else if promote_manual || protected > 0 {
            transaction.execute(
                "UPDATE character_targets SET manual_only=CASE WHEN ?3 THEN 0 ELSE manual_only END,revision=revision+1,updated_at=?2 WHERE id=?1",
                params![id, chrono::Utc::now().to_rfc3339(), promote_manual],
            )?;
        }
        if promote_manual {
            transaction.execute(
                "DELETE FROM character_manual_targets WHERE target_id=?1",
                [id],
            )?;
        }
        super::character_reference_regions::prune_regions(transaction, id)?;
        self.read_character_target(transaction, id)
    }

    #[cfg(test)]
    /// Move into a character's series and accept the selection atomically.
    pub fn move_assets_to_character(
        &self,
        target_id: String,
        expected_fingerprint: String,
        asset_ids: Vec<String>,
    ) -> Result<u64> {
        self.move_assets_to_characters(
            vec![CharacterMoveTarget {
                target_id,
                expected_fingerprint,
            }],
            asset_ids,
        )
    }

    /// Assign one selection to one or more characters. The first character owns the
    /// final folder even when later characters belong to other series.
    pub fn move_assets_to_characters(
        &self,
        targets: Vec<CharacterMoveTarget>,
        asset_ids: Vec<String>,
    ) -> Result<u64> {
        self.move_assets_to_characters_with_decision(
            targets,
            asset_ids,
            DecisionKind::Accepted,
            false,
        )
    }

    #[cfg(test)]
    /// Correct one mistaken membership. Same-series edits keep the original folder;
    /// cross-series corrections use the normal move checks in the same transaction.
    pub fn correct_character_assignment(
        &self,
        source: CharacterMoveTarget,
        destination: CharacterMoveTarget,
        asset_ids: Vec<String>,
    ) -> Result<u64> {
        self.correct_character_placement(source, destination, asset_ids, false)
    }

    #[cfg(test)]
    /// The Assets inspector can display pending estimates beside confirmed links.
    /// Revalidate those estimates inside the same transaction as the correction.
    pub(super) fn correct_character_placement(
        &self,
        source: CharacterMoveTarget,
        destination: CharacterMoveTarget,
        asset_ids: Vec<String>,
        include_estimates: bool,
    ) -> Result<u64> {
        let mut connection = self.connection()?;
        let tx = connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let count = self.correct_character_placement_in(
            &tx,
            source,
            destination,
            asset_ids,
            include_estimates,
            None,
        )?;
        tx.commit()?;
        Ok(count)
    }

    /// Share the same protected-reference and estimate checks with character creation.
    pub(super) fn correct_character_placement_in(
        &self,
        tx: &Connection,
        mut source: CharacterMoveTarget,
        destination: CharacterMoveTarget,
        asset_ids: Vec<String>,
        include_estimates: bool,
        reference_revision: Option<i64>,
    ) -> Result<u64> {
        if source.target_id == destination.target_id {
            return Err(Error::Invalid("다른 캐릭터를 선택해 주세요."));
        }
        let from = self.read_character_target(tx, &source.target_id)?;
        let to = self.read_character_target(tx, &destination.target_id)?;
        if from.fingerprint != source.expected_fingerprint
            || to.fingerprint != destination.expected_fingerprint
            || reference_revision.is_some_and(|revision| revision != from.revision)
        {
            return Err(Error::Stale);
        }
        let ids: Vec<_> = asset_ids.into_iter().collect::<BTreeSet<_>>().into_iter().collect();
        if ids.is_empty() || ids.len() > 200 {
            return Err(Error::Invalid("한 번에 1~200개 자산을 선택해 주세요."));
        }
        let mut pending = Vec::new();
        let mut references = Vec::new();
        for id in &ids {
            let (linked, protected): (bool, bool) = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_relations WHERE target_id=?1 AND asset_id=?2),
                 EXISTS(SELECT 1 FROM character_references WHERE target_id=?1 AND asset_id=?2)
                 OR EXISTS(SELECT 1 FROM character_learned_references WHERE target_id=?1 AND asset_id=?2)",
                params![from.id, id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            if protected
                && reference_revision == Some(from.revision)
                && from.series_classification_id == to.series_classification_id
                && from
                    .usable_references()
                    .any(|r| r.asset_id.as_ref() == Some(id))
            {
                references.push(id);
                continue;
            }
            if protected || (!linked && (!include_estimates || from.is_extras())) {
                return Err(Error::Invalid("연결이 변경됐거나 레퍼런스가 포함되어 있습니다."));
            }
            if !linked {
                pending.push(id);
            }
        }
        if !pending.is_empty() {
            let series = from.series_classification_id.as_deref().ok_or(Error::Stale)?;
            let one = (pending.len() == 1).then(|| pending[0].as_str());
            let current = super::character_triage::placements(tx, self.root(), series, one)?;
            for id in pending {
                if !current.iter().any(|p| {
                    p.asset == *id && ((p.state == "estimated" && p.target == from.id)
                        || p.estimates.iter().any(|(k, _)| *k == from.id))
                }) {
                    return Err(Error::Stale);
                }
            }
        }
        if !references.is_empty() {
            // Only detach the explicitly previewed source selection. Rebuilding
            // the whole list would also change learned provenance and hidden slots.
            let now = chrono::Utc::now().to_rfc3339();
            for id in references {
                tx.execute(
                    "DELETE FROM character_references WHERE target_id=?1 AND asset_id=?2",
                    params![from.id, id],
                )?;
                tx.execute(
                    "DELETE FROM character_learned_references WHERE target_id=?1 AND asset_id=?2",
                    params![from.id, id],
                )?;
                tx.execute("INSERT OR IGNORE INTO character_reference_exclusions(target_id,asset_id,created_at) VALUES(?1,?2,?3)", params![from.id, id, now])?;
            }
            super::character_reference_regions::prune_regions(tx, &from.id)?;
            tx.execute(
                "UPDATE character_targets SET revision=revision+1,updated_at=?2,
                    thumbnail_asset_id=CASE WHEN thumbnail_asset_id IN (SELECT value FROM json_each(?3))
                    THEN NULL ELSE thumbnail_asset_id END WHERE id=?1",
                params![from.id, now, serde_json::to_string(&ids)?],
            )?;
            source.expected_fingerprint = self.read_character_target(tx, &from.id)?.fingerprint;
        }
        let count = ids.len() as u64;
        let request = |target: CharacterMoveTarget, decision| DecisionRequest {
            target_id: target.target_id,
            expected_fingerprint: target.expected_fingerprint,
            asset_ids: ids.clone(),
            decision,
            baseline_fingerprint: None,
            scan_id: None,
        };
        let removal = if from.is_extras() {
            DecisionKind::Cleared
        } else {
            DecisionKind::Rejected
        };
        self.write_character_decisions(tx, request(source, removal))?;
        if from.series_classification_id == to.series_classification_id {
            self.write_character_decisions(tx, request(destination, DecisionKind::Accepted))?;
        } else {
            self.move_assets_to_characters_in(
                tx,
                vec![destination],
                ids,
                DecisionKind::Accepted,
                false,
            )?;
        }
        Ok(count)
    }

    #[cfg(test)]
    pub fn move_assets_to_character_without_learning(
        &self,
        target_id: String,
        expected_fingerprint: String,
        asset_ids: Vec<String>,
    ) -> Result<u64> {
        self.move_assets_to_characters_with_decision(
            vec![CharacterMoveTarget {
                target_id,
                expected_fingerprint,
            }],
            asset_ids,
            DecisionKind::AcceptedWrongRegion,
            false,
        )
    }

    /// 태거 검토의 맞음 / 맞음 · 영역 틀림 (`learning: false`). Unlike every other move,
    /// a reviewed image may leave the 오리지널 folder: the user judged this exact image
    /// as the character (decision 2026-10-05). Same transaction, assignment and outbox
    /// path as any other character move.
    pub fn move_tagger_review_assets_to_character(
        &self,
        target_id: String,
        expected_fingerprint: String,
        asset_ids: Vec<String>,
        learning: bool,
    ) -> Result<u64> {
        self.move_assets_to_characters_with_decision(
            vec![CharacterMoveTarget {
                target_id,
                expected_fingerprint,
            }],
            asset_ids,
            if learning {
                DecisionKind::Accepted
            } else {
                DecisionKind::AcceptedWrongRegion
            },
            true,
        )
    }

    fn move_assets_to_characters_with_decision(
        &self,
        targets: Vec<CharacterMoveTarget>,
        asset_ids: Vec<String>,
        decision: DecisionKind,
        allow_originals_source: bool,
    ) -> Result<u64> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let moved = self.move_assets_to_characters_in(
            &transaction,
            targets,
            asset_ids,
            decision,
            allow_originals_source,
        )?;
        transaction.commit()?;
        Ok(moved)
    }

    /// The move inside a caller's transaction (the mobile review receive pass applies a
    /// 태그 추천 맞음 for an image outside the series this way). Commits nothing.
    pub(super) fn move_assets_to_characters_in(
        &self,
        transaction: &Connection,
        targets: Vec<CharacterMoveTarget>,
        asset_ids: Vec<String>,
        decision: DecisionKind,
        allow_originals_source: bool,
    ) -> Result<u64> {
        let asset_ids = asset_ids.into_iter().collect::<BTreeSet<_>>();
        let target_ids = targets
            .iter()
            .map(|target| target.target_id.as_str())
            .collect::<BTreeSet<_>>();
        if asset_ids.is_empty()
            || targets.is_empty()
            || target_ids.len() != targets.len()
            || asset_ids.len().saturating_mul(targets.len()) > 200
        {
            return Err(Error::Invalid(
                "이미지 수 × 캐릭터 수는 한 번에 200개까지 지정할 수 있습니다.",
            ));
        }
        let asset_ids = asset_ids.into_iter().collect::<Vec<_>>();
        let mut resolved = Vec::with_capacity(targets.len());
        for request in &targets {
            let target = self.read_character_target(transaction, &request.target_id)?;
            if target.fingerprint != request.expected_fingerprint {
                return Err(Error::Stale);
            }
            let series_id = target.series_classification_id.clone().ok_or_else(|| {
                Error::InvalidMessage(format!(
                    "{}: 시리즈 폴더를 다시 연결해 주세요.",
                    target.display_name
                ))
            })?;
            resolved.push((request, target, series_id));
        }
        let destination_series_id = resolved[0].2.clone();
        let destination_target = &resolved[0].1;
        for asset_id in &asset_ids {
            let classifications = transaction
                .prepare("SELECT classification_id FROM asset_classifications WHERE asset_id=?1 ORDER BY classification_id")?
                .query_map([asset_id], |row| row.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if classifications.len() > 1 {
                return Err(Error::Invalid("자산의 폴더 정보를 다시 확인해 주세요."));
            }
            let supported: bool = transaction.query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM assets
                    WHERE id=?1 AND status='normal' AND media_kind IN ('image','video','gif')
                 )",
                [asset_id],
                |row| row.get(0),
            )?;
            if !supported {
                return Err(Error::InvalidMessage(format!(
                    "{}: 이동할 수 없는 자산입니다. 정상 상태의 이미지나 영상을 선택해 주세요.",
                    destination_target.display_name
                )));
            }
            if let Some(classification_id) = classifications.first() {
                if !allow_originals_source
                    && super::classification::classification_in_role_scope(
                        transaction,
                        classification_id,
                        "originals",
                    )?
                {
                    return Err(Error::InvalidMessage(format!(
                        "{}: 오리지널 보관 영역의 자산은 이동할 수 없습니다.",
                        destination_target.display_name
                    )));
                }
                let folder_excluded: bool = transaction.query_row(
                    "SELECT EXISTS(SELECT 1 FROM character_excluded_folders WHERE id=?1)",
                    [classification_id],
                    |row| row.get(0),
                )?;
                if folder_excluded {
                    return Err(Error::InvalidMessage(format!(
                        "{}: 캐릭터 분류에서 제외된 폴더의 자산입니다.",
                        destination_target.display_name
                    )));
                }
            }
        }
        for (_, target, series_id) in &resolved {
            if super::classification::classification_in_role_scope(
                transaction,
                series_id,
                "originals",
            )? {
                return Err(Error::InvalidMessage(format!(
                    "{}: 오리지널 보관 영역에서는 캐릭터 분류를 사용할 수 없습니다.",
                    target.display_name
                )));
            }
            for asset_id in &asset_ids {
                if super::character_hub::series_asset_excluded(transaction, series_id, asset_id)? {
                    return Err(Error::InvalidMessage(format!(
                        "{}: 캐릭터 분류에서 제외된 자산입니다. 먼저 제외를 해제해 주세요.",
                        target.display_name
                    )));
                }
            }
        }
        Self::set_asset_classification_in(
            transaction,
            &super::models::SetAssetClassification {
                asset_ids: asset_ids.clone(),
                classification_id: Some(destination_series_id.clone()),
            },
        )?;
        for (request, target, _) in &resolved {
            self.write_character_decisions_in(
                transaction,
                DecisionRequest {
                    target_id: target.id.clone(),
                    expected_fingerprint: request.expected_fingerprint.clone(),
                    asset_ids: asset_ids.clone(),
                    decision,
                    baseline_fingerprint: None,
                    scan_id: None,
                },
                Some(&destination_series_id),
                &mut None,
            )?;
        }
        Ok(asset_ids.len() as u64)
    }

    pub fn character_assign_suggestions(
        &self,
        asset_ids: Vec<String>,
    ) -> Result<Vec<CharacterAssignSuggestion>> {
        let asset_ids = asset_ids.into_iter().collect::<BTreeSet<_>>();
        if asset_ids.is_empty() {
            return Ok(Vec::new());
        }
        if asset_ids.len() > 200 {
            return Err(Error::Invalid("한 번에 1~200개 자산을 선택해 주세요."));
        }
        let total = asset_ids.len() as u64;
        let selected_rows = std::iter::repeat_n("(?)", asset_ids.len())
            .collect::<Vec<_>>()
            .join(",");
        let query = format!(
            "WITH selected(asset_id) AS (VALUES {selected_rows})
             SELECT t.id,COUNT(DISTINCT selected.asset_id)
             FROM selected
             JOIN assets asset ON asset.id=selected.asset_id AND asset.status='normal'
             JOIN asset_tagger_character_scores score ON score.asset_id=selected.asset_id
             JOIN character_target_tagger_tags mapping ON mapping.tag=score.tag
             JOIN character_targets t ON t.id=mapping.target_id
             WHERE t.enabled=1 AND t.role='character' AND t.series_classification_id IS NOT NULL
               AND score.source='pixai' AND score.score>={CHARACTER_ASSIGN_SCORE}
               AND NOT EXISTS(
                   SELECT 1 FROM asset_classifications ac
                   JOIN character_excluded_folders excluded ON excluded.id=ac.classification_id
                   WHERE ac.asset_id=selected.asset_id
               )
               AND NOT EXISTS(
                   SELECT 1 FROM character_series_asset_exclusions excluded
                   WHERE excluded.series_id=t.series_classification_id
                     AND excluded.asset_id=selected.asset_id
               )
               AND COALESCE((
                   SELECT decision FROM character_decisions decision
                   WHERE decision.target_id=t.id
                     AND decision.source_asset_id=selected.asset_id
                   ORDER BY decision.sequence DESC LIMIT 1
               ),'') NOT IN ('accepted','rejected')
             GROUP BY t.id ORDER BY COUNT(DISTINCT selected.asset_id) DESC,t.id"
        );
        let values = asset_ids.into_iter().collect::<Vec<_>>();
        let connection = self.connection()?;
        let suggestions = connection
            .prepare(&query)?
            .query_map(params_from_iter(values), |row| {
                Ok(CharacterAssignSuggestion {
                    target_id: row.get(0)?,
                    matched: u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
                    total,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(suggestions)
    }

    pub fn record_character_decisions(&self, request: DecisionRequest) -> Result<u64> {
        self.record_character_decision_batch(vec![request])
    }

    pub fn record_character_decision_batch(&self, requests: Vec<DecisionRequest>) -> Result<u64> {
        let mut pairs = BTreeSet::new();
        for request in &requests {
            for id in request.asset_ids.iter().collect::<BTreeSet<_>>() {
                if !pairs.insert((&request.target_id, id)) {
                    return Err(Error::Invalid(
                        "같은 캐릭터와 이미지의 판단이 중복되었습니다.",
                    ));
                }
            }
        }
        if requests.is_empty() || pairs.len() > 200 {
            return Err(Error::Invalid(
                "한 번에 최대 200개 캐릭터 판단을 저장할 수 있습니다.",
            ));
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let mut changed = 0;
        // A decision changes membership, not the target's reference definition.
        // Share it only within this transaction, keeping request order and every
        // fingerprint, media and eligibility check.
        let mut last_target = None;
        for request in requests {
            changed += self.write_character_decisions_in(
                &transaction, request, None, &mut last_target,
            )?;
        }
        transaction.commit()?;
        Ok(changed)
    }

    pub(super) fn write_character_decisions(
        &self,
        transaction: &Connection,
        request: DecisionRequest,
    ) -> Result<u64> {
        self.write_character_decisions_in(transaction, request, None, &mut None)
    }

    fn write_character_decisions_in(
        &self,
        transaction: &Connection,
        request: DecisionRequest,
        manual_move_destination: Option<&str>,
        last_target: &mut Option<Target>,
    ) -> Result<u64> {
        let ids: BTreeSet<_> = request.asset_ids.iter().collect();
        if ids.is_empty() || ids.len() > 200 {
            return Err(Error::Invalid("한 번에 1~200개 자산을 선택해 주세요."));
        }
        if request
            .baseline_fingerprint
            .as_ref()
            .is_some_and(|s| s.trim().is_empty())
        {
            return Err(Error::Invalid("분석 식별자가 비어 있습니다."));
        }
        if request.decision == DecisionKind::AcceptedWrongRegion && request.scan_id.is_some() {
            return Err(Error::Invalid(
                "영역이 틀린 이미지는 직접 확인으로 저장해 주세요.",
            ));
        }
        if request.decision == DecisionKind::ClassificationExcluded && request.scan_id.is_some() {
            return Err(Error::Invalid("분류 제외는 직접 확인으로 저장해 주세요."));
        }
        let target = match last_target {
            Some(target) if target.id == request.target_id => &*target,
            _ => &*last_target.insert(self.read_character_target(transaction, &request.target_id)?),
        };
        if target.fingerprint != request.expected_fingerprint {
            return Err(Error::Stale);
        }
        if target.is_extras() {
            // 기타 only holds images by a person's hand: put in (맞음) and take out (빼기).
            // "아님" would block nothing useful and could be counted as a wrong placement.
            if !matches!(
                request.decision,
                DecisionKind::Accepted | DecisionKind::Cleared
            ) || request.scan_id.is_some()
            {
                return Err(Error::Invalid(
                    "기타에는 넣기와 빼기만 할 수 있습니다.",
                ));
            }
            if request.decision == DecisionKind::Accepted {
                if let Some(series) = target.series_classification_id.as_deref() {
                    for asset_id in &ids {
                        let blocked = match target.extras_group_id.as_deref() {
                            Some(group_id) => {
                                has_real_character_in_group(transaction, series, group_id, asset_id)?
                            }
                            None => has_real_character(transaction, series, asset_id)?,
                        };
                        if blocked {
                            return Err(Error::Invalid(
                                "이미 같은 범위의 캐릭터가 있는 이미지는 미등록에 넣을 수 없습니다. 먼저 그 캐릭터에서 빼 주세요.",
                            ));
                        }
                    }
                }
            }
        }
        if request.baseline_fingerprint.is_some() && !target.ready {
            return Err(Error::Invalid("기준 이미지 설정을 확인해 주세요."));
        }
        if request.scan_id.is_some() != request.baseline_fingerprint.is_some() {
            return Err(Error::Stale);
        }
        let evidence = if request.scan_id.is_some() {
            self.checked_character_evidence(transaction, target, &request)?
        } else {
            std::collections::BTreeMap::new()
        };
        let references = serde_json::to_string(&target.references)?;
        let now = chrono::Utc::now().to_rfc3339();
        let mut changed = 0;
        for asset_id in ids {
            let tagger_rejection = request.decision.stored() == "rejected" && transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_tagger_pending WHERE target_id=?1 AND asset_id=?2)",
                params![target.id,asset_id], |r| r.get::<_,bool>(0),
            )?;
            // A person's "아님" only says who is not in the picture. It must hold even
            // when the image has left the series folder since it was listed.
            let direct_rejection =
                request.decision == DecisionKind::Rejected && request.scan_id.is_none();
            let hash = if request.decision == DecisionKind::Cleared
                || tagger_rejection
                || direct_rejection
            {
                transaction.query_row(
                    "SELECT content_hash FROM assets WHERE id=?1 AND status='normal'",
                    [asset_id],
                    |r| r.get::<_, String>(0),
                )?
            } else if let Some(destination) = manual_move_destination {
                manual_move_asset_hash(transaction, destination, target, asset_id)?
            } else {
                let series = target
                    .series_classification_id
                    .as_deref()
                    .ok_or(Error::Invalid("시리즈 폴더를 다시 연결해 주세요."))?;
                super::character_hub::candidate_decision_media_mode(
                    &transaction,
                    series,
                    &target.id,
                    asset_id,
                    transaction.query_row("SELECT EXISTS(SELECT 1 FROM character_tagger_pending WHERE target_id=?1 AND asset_id=?2 AND reason='veto')", params![target.id,asset_id], |r| r.get::<_,bool>(0))?
                        || evidence
                        .get(asset_id)
                        .is_some_and(|e| e["prediction"]["automaticScope"] == true)
                        // A direct judgment may confirm or correct what the automatic
                        // pass may classify, including parent-folder images it reaches.
                        || (request.scan_id.is_none()
                            && self.character_autotag_target_eligible(
                                transaction,
                                asset_id,
                                target,
                            )?),
                    request.scan_id.is_none(),
                )?
                .0
            };
            let previous: Option<(String, String, String)> = transaction
                .query_row(
                    "SELECT decision,origin,reference_snapshot FROM character_decisions
                WHERE target_id=?1 AND source_asset_id=?2 ORDER BY sequence DESC LIMIT 1",
                    params![target.id, asset_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            // Repeating a person's own decision changes nothing. Confirming an automatic
            // or legacy unknown acceptance is new evidence: it becomes a manual decision.
            let reason = match request.decision {
                DecisionKind::AcceptedWrongRegion => Some("wrong_region"),
                DecisionKind::AcceptedMembershipOnly => Some("membership_only"),
                DecisionKind::ClassificationExcluded => Some("classification_excluded"),
                _ => None,
            };
            if previous
                .as_ref()
                .is_some_and(|(decision, origin, snapshot)| {
                    let prior_disabled = serde_json::from_str::<serde_json::Value>(snapshot)
                        .is_ok_and(|value| value["learningDisabled"] == true);
                    decision == request.decision.stored()
                        && origin == "manual"
                        && prior_disabled == reason.is_some()
                })
            {
                super::character_autotag::refresh_character_review_state(transaction, asset_id)?;
                continue;
            }
            let snapshot = if let Some(reason) = reason {
                serde_json::json!({"reason": reason, "learningDisabled": true,
                    "references": target.references})
                .to_string()
            } else {
                evidence
                    .get(asset_id)
                    .map(serde_json::to_string)
                    .transpose()?
                    .unwrap_or_else(|| references.clone())
            };
            transaction.execute("INSERT INTO character_decisions
                (target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,baseline_fingerprint,reference_snapshot,created_at)
                VALUES(?1,?2,?2,?3,?4,?5,?6,?7,?8)", params![target.id,asset_id,hash,request.decision.stored(),target.fingerprint,request.baseline_fingerprint,snapshot,now])?;
            super::character_scope::mark_user_corrected(transaction, asset_id)?;
            super::character_autotag::reopen_character_review(transaction, asset_id)?;
            changed += 1;
        }
        if changed > 0 && request.decision == DecisionKind::Accepted && !target.is_extras() {
            transaction.execute(
                "INSERT INTO character_reference_reinforcement_queue(target_id) VALUES(?1)
                 ON CONFLICT(target_id) DO UPDATE SET requested=requested+1,retry_at=0",
                [&target.id],
            )?;
        }
        Ok(changed)
    }

    /// Record one inbound manual exclusion from the mobile server log.
    ///
    /// This is the shared, safety-checked write path for a server-accepted manual
    /// rejection. It deliberately does **not** reuse `write_character_decisions`:
    /// that function composes its own decision from `candidate_decision_media_mode`,
    /// which refuses an asset the original series no longer contains. A mobile
    /// exclusion must still hold for an asset that has since been *moved out* of the
    /// series, which is exactly the case the folder-eligibility check rejects, so the
    /// pair is validated here and the eligibility rule is then bypassed on purpose.
    ///
    /// Everything else keeps the existing semantics: the same `character_decisions`
    /// row shape, the same `origin='manual'` trigger effects, the same
    /// `refresh_character_review_state` call and the same `character_review_completions`
    /// invalidation. Nothing here consults the target's published fingerprint, because a
    /// correction accepted while the PC was off is composed against a projection that is
    /// legitimately stale; the *current* target is re-read under this transaction instead.
    ///
    /// Fails closed on everything it cannot prove: a missing target or asset, a hash that
    /// no longer matches the stored bytes, or an asset that is one of the target's own
    /// base or learned references. In every one of those cases no row is written, so the
    /// caller must not advance its cursor.
    pub(super) fn write_inbound_character_rejection(
        &self,
        transaction: &Connection,
        target_id: &str,
        asset_id: &str,
        asset_sha256: &str,
    ) -> Result<bool> {
        let target = self.read_character_target(transaction, target_id)?;
        let hash: Option<String> = transaction
            .query_row(
                "SELECT content_hash FROM assets WHERE id=?1 AND status='normal'",
                [asset_id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(hash) = hash else {
            return Err(Error::InboundTargetNotFound);
        };
        // Same-byte identity is the only thing that makes the server's correction
        // applicable: an asset id can be re-ingested with different bytes, and rejecting
        // those bytes would be a different decision than the user made.
        if !hash.eq_ignore_ascii_case(asset_sha256) {
            return Err(Error::InboundAssetChanged);
        }
        // A reference is what *defines* the character. Rejecting one would contradict the
        // target's own evidence, so it is refused rather than silently applied.
        let protected: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_references WHERE target_id=?1 AND asset_id=?2)
                 OR EXISTS(SELECT 1 FROM character_learned_references WHERE target_id=?1 AND asset_id=?2)",
            params![target_id, asset_id],
            |row| row.get(0),
        )?;
        if protected {
            return Err(Error::InboundProtectedReference);
        }
        // Idempotent by latest-decision, exactly like the manual path: a replay of an
        // already-recorded rejection reports no change instead of appending a second row.
        let previous: Option<String> = transaction
            .query_row(
                "SELECT decision FROM character_decisions
                 WHERE target_id=?1 AND source_asset_id=?2 ORDER BY sequence DESC LIMIT 1",
                params![target_id, asset_id],
                |row| row.get(0),
            )
            .optional()?;
        // A tablet that does not know 기타 lists it as a character; its "제외" there means
        // taking the image out of that bucket (빼기), never a wrong placement.
        let stored = if target.is_extras() {
            DecisionKind::Cleared.stored()
        } else {
            DecisionKind::Rejected.stored()
        };
        if previous.as_deref() == Some(stored) {
            super::character_autotag::refresh_character_review_state(transaction, asset_id)?;
            return Ok(false);
        }
        let now = chrono::Utc::now().to_rfc3339();
        let references = serde_json::to_string(&target.references)?;
        transaction.execute(
            "INSERT INTO character_decisions
                (target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,baseline_fingerprint,reference_snapshot,created_at)
                VALUES(?1,?2,?2,?3,?7,?4,NULL,?5,?6)",
            params![target.id, asset_id, hash, target.fingerprint, references, now, stored],
        )?;
        super::character_scope::mark_user_corrected(transaction, asset_id)?;
        super::character_autotag::reopen_character_review(transaction, asset_id)?;
        Ok(true)
    }

    #[cfg(test)]
    pub fn list_character_decisions(
        &self,
        target_id: &str,
        before: Option<i64>,
        limit: u32,
    ) -> Result<Vec<Decision>> {
        if !(1..=200).contains(&limit) {
            return Err(Error::Invalid("조회 개수가 올바르지 않습니다."));
        }
        let connection = self.connection()?;
        self.read_character_target(&connection, target_id)?;
        let mut statement = connection.prepare("SELECT sequence,asset_id,source_asset_id,asset_hash,decision,
            target_fingerprint,baseline_fingerprint,reference_snapshot,created_at,origin FROM character_decisions
            WHERE target_id=?1 AND (?2 IS NULL OR sequence<?2) ORDER BY sequence DESC LIMIT ?3")?;
        let rows = statement
            .query_map(params![target_id, before, limit], |r| {
                Ok(Decision {
                    sequence: r.get(0)?,
                    asset_id: r.get(1)?,
                    source_asset_id: r.get(2)?,
                    asset_hash: r.get(3)?,
                    decision: r.get(4)?,
                    target_fingerprint: r.get(5)?,
                    baseline_fingerprint: r.get(6)?,
                    reference_snapshot: r.get(7)?,
                    created_at: r.get(8)?,
                    origin: r.get(9)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn character_relations_for_asset(&self, asset_id: &str) -> Result<Vec<String>> {
        let connection = self.connection()?;
        let ids = connection
            .prepare(
                "SELECT r.target_id FROM character_relations r JOIN assets a ON a.id=r.asset_id
            WHERE r.asset_id=?1 AND a.status='normal' ORDER BY r.target_id",
            )?
            .query_map([asset_id], |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(ids)
    }

    pub(super) fn read_character_target(
        &self,
        connection: &Connection,
        id: &str,
    ) -> Result<Target> {
        self.read_character_targets(connection, &[id.to_owned()])?
            .pop()
            .ok_or(Error::NotFound)
    }

    /// The listed targets (missing ids are skipped) in the given order. Each table is read
    /// once for all of them, so the statement count does not grow with the target count.
    /// Callers that can release the database lock first use [`read_character_target_rows`]
    /// and [`Self::assemble_character_targets`] instead, so the reference file checks run
    /// without the lock.
    pub(super) fn read_character_targets(
        &self,
        connection: &Connection,
        ids: &[String],
    ) -> Result<Vec<Target>> {
        self.assemble_character_targets(read_character_target_rows(connection, ids)?)
    }

    /// Reference statuses, readiness and fingerprints from rows read by
    /// [`read_character_target_rows`]. Checks reference files; reads no database row.
    pub(super) fn assemble_character_targets(&self, rows: TargetRows) -> Result<Vec<Target>> {
        let TargetRows {
            ids,
            mut rows,
            mut regions,
            mut references,
            mut learned,
            scoped,
        } = rows;
        let mut targets = Vec::with_capacity(ids.len());
        for id in &ids {
            let Some(mut target) = rows.remove(id) else {
                continue;
            };
            let regions = regions.remove(id).unwrap_or_default();
            let series = target.series_classification_id.clone();
            let eligible = |asset_id: &str| {
                series
                    .as_deref()
                    .and_then(|series| scoped.get(&(series.to_owned(), asset_id.to_owned())))
            };
            for (slot, asset_id, asset_hash) in references.remove(id).unwrap_or_default() {
                let status = match (asset_id.as_deref(), series.as_deref()) {
                    (None, _) => "missing_asset",
                    (Some(id), Some(_)) => match eligible(id) {
                        None => "ineligible",
                        Some((hash, _)) if hash != &asset_hash => "changed_content",
                        Some((_, path))
                            if !self.character_reference_available(path, &asset_hash) =>
                        {
                            "missing_file"
                        }
                        Some(_) => "ready",
                    },
                    _ => "ineligible",
                };
                target.references.push(Reference {
                    slot,
                    region: asset_id.as_ref().and_then(|id| regions.get(id)).cloned(),
                    asset_id,
                    asset_hash,
                    status,
                });
            }
            // Keep unavailable links for restore; consumers compare only usable_references().
            let mut seen = target
                .references
                .iter()
                .filter(|r| r.status == "ready")
                .map(|r| r.asset_hash.clone())
                .collect::<BTreeSet<_>>();
            for (asset_id, asset_hash, current_hash, path, asset_status, media_kind) in
                learned.remove(id).unwrap_or_default()
            {
                let duplicate = seen.contains(&asset_hash);
                let status = if duplicate {
                    "duplicate_content"
                } else if asset_status != "normal" || media_kind != "image" {
                    "ineligible"
                } else if asset_hash != current_hash {
                    "changed_content"
                } else if series.is_none() {
                    "ineligible"
                } else {
                    match eligible(&asset_id) {
                        None => "ineligible",
                        Some((hash, _)) if hash != &asset_hash => "changed_content",
                        Some((_, scoped_path))
                            if !self.character_reference_available(scoped_path, &asset_hash) =>
                        {
                            "missing_file"
                        }
                        Some(_) if !self.character_reference_available(&path, &asset_hash) => {
                            "missing_file"
                        }
                        Some(_) => "ready",
                    }
                };
                if status == "ready" {
                    seen.insert(asset_hash.clone());
                }
                target.learned_references.push(Reference {
                    slot: target.learned_references.len() as u32,
                    region: regions.get(&asset_id).cloned(),
                    asset_id: Some(asset_id),
                    asset_hash,
                    status,
                });
            }
            target.ready = target.enabled
                && !target.manual_only
                && target.series_classification_id.is_some()
                && (REFERENCE_COUNT..=MAX_REFERENCES).contains(&target.usable_references().count());
            target.fingerprint = target_fingerprint(
                &target.id,
                target.series_classification_id.as_deref(),
                target.enabled,
                target.manual_only,
                &target.references,
            )?;
            targets.push(target);
        }
        Ok(targets)
    }
}

/// Manual decisions and the batched review list must bind the same anchor references.
pub(super) fn target_fingerprint(
    id: &str,
    series: Option<&str>,
    enabled: bool,
    manual_only: bool,
    references: &[Reference],
) -> Result<String> {
    Ok(Sha256::digest(serde_json::to_vec(&(
        id, series, enabled, manual_only, references,
    ))?)
    .iter()
    .map(|byte| format!("{byte:02x}"))
    .collect())
}

/// The image already belongs to a real character of this series (an accepted placement, a
/// reference or a learned reference). Series-level 미등록 is only for people who have no
/// character in this series yet.
pub(super) fn has_real_character(
    connection: &Connection,
    series: &str,
    asset_id: &str,
) -> Result<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM character_targets t
            WHERE t.series_classification_id=?1 AND t.role='character' AND (
                EXISTS(SELECT 1 FROM character_relations r WHERE r.target_id=t.id AND r.asset_id=?2)
                OR EXISTS(SELECT 1 FROM character_references r WHERE r.target_id=t.id AND r.asset_id=?2)
                OR EXISTS(SELECT 1 FROM character_learned_references r WHERE r.target_id=t.id AND r.asset_id=?2)))",
        params![series, asset_id],
        |row| row.get(0),
    )?)
}

/// The image already belongs to a real character inside `group_id` of this series.
/// Allows crossover art with a character from another group to still join this group's 미등록.
pub(super) fn has_real_character_in_group(
    connection: &Connection,
    series: &str,
    group_id: &str,
    asset_id: &str,
) -> Result<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM character_targets t
            JOIN character_group_members m ON m.target_id=t.id AND m.group_id=?2
            WHERE t.series_classification_id=?1 AND t.role='character' AND (
                EXISTS(SELECT 1 FROM character_relations r WHERE r.target_id=t.id AND r.asset_id=?3)
                OR EXISTS(SELECT 1 FROM character_references r WHERE r.target_id=t.id AND r.asset_id=?3)
                OR EXISTS(SELECT 1 FROM character_learned_references r WHERE r.target_id=t.id AND r.asset_id=?3)))",
        params![series, group_id, asset_id],
        |row| row.get(0),
    )?)
}

fn manual_move_asset_hash(
    connection: &Connection,
    destination_series_id: &str,
    target: &Target,
    asset_id: &str,
) -> Result<String> {
    connection
        .query_row(
            "WITH RECURSIVE destination(id) AS (
                SELECT id FROM classification_entries WHERE id=?1
                UNION ALL
                SELECT child.id FROM classification_entries child
                JOIN destination parent ON child.parent_id=parent.id
             )
             SELECT asset.content_hash FROM assets asset
             WHERE asset.id=?2 AND asset.status='normal'
               AND asset.media_kind IN ('image','video','gif')
               AND EXISTS(
                   SELECT 1 FROM asset_classifications classification
                   WHERE classification.asset_id=asset.id
                     AND classification.classification_id IN (SELECT id FROM destination)
               )",
            params![destination_series_id, asset_id],
            |row| row.get(0),
        )
        .optional()?
        .ok_or_else(|| {
            Error::InvalidMessage(format!(
                "{}: 이동할 수 없는 자산입니다. 정상 상태의 이미지나 영상을 선택해 주세요.",
                target.display_name
            ))
        })
}

pub(super) fn asset_set_fingerprint(connection: &Connection, ids: &[String]) -> Result<String> {
    let mut sorted = ids.to_vec();
    sorted.sort();
    sorted.dedup();
    let mut rows = Vec::with_capacity(sorted.len());
    for id in sorted {
        let hash: String = connection.query_row(
            "SELECT content_hash FROM assets WHERE id=?1 AND status='normal'",
            [&id],
            |row| row.get(0),
        )?;
        let classifications = connection
            .prepare("SELECT classification_id FROM asset_classifications WHERE asset_id=?1 ORDER BY classification_id")?
            .query_map([&id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        rows.push((id, hash, classifications));
    }
    Ok(Sha256::digest(serde_json::to_vec(&rows)?)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub(super) fn scoped_image(
    connection: &Connection,
    series: &str,
    id: &str,
) -> Result<(String, String)> {
    connection
        .query_row(SCOPED_IMAGE, params![series, id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?
        .ok_or(Error::Invalid(
            "시리즈 범위 안의 정상 이미지를 선택해 주세요.",
        ))
}

#[cfg(test)]
#[path = "characters_tests.rs"]
pub(super) mod tests;
