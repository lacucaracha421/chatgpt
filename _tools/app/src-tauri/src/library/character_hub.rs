//! Presentation and date-ordered navigation for registered series and characters.
use super::{
    characters::{Error, Result},
    models::{AspectRatioFilter, AssetSort, AssetSummary, MediaKindFilter},
    query::asset_summaries_by_ids,
    Library,
};
use rusqlite::{params, types::Value, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    pub classification_id: String,
    pub hero_asset_id: Option<String>,
    pub auto_classify: bool,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseQuery {
    pub series_id: String,
    pub target_id: Option<String>,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub reference_target_id: Option<String>,
    pub after: Option<String>,
    pub limit: usize,
    #[serde(default)]
    pub all: bool,
    #[serde(default)]
    pub series_filter: Option<SeriesGalleryFilter>,
}
/// The 보기 menu's sort and filters for a series, group or character gallery, as in a plain
/// folder. Reference pickers ignore it; the default (newest, no filters) keeps the paths of
/// [`Library::browse_character_assets`] unchanged.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BrowseView {
    pub sort: AssetSort,
    pub random_pivot: Option<String>,
    pub media_kind: Option<MediaKindFilter>,
    pub aspect_ratio: Option<AspectRatioFilter>,
}
impl BrowseView {
    fn is_default(&self) -> bool {
        self.sort == AssetSort::Newest && self.media_kind.is_none() && self.aspect_ratio.is_none()
    }
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeriesGalleryFilter {
    Unclassified,
    NeedsReview,
    Extras,
    All,
}
impl SeriesGalleryFilter {
    fn stored(self) -> &'static str {
        match self {
            Self::Unclassified => "unclassified",
            Self::Extras => "extras",
            Self::NeedsReview => "needs_review",
            Self::All => "all",
        }
    }
}
/// Per-character and per-group Asset counts for the folder tree, using the same
/// membership rules as opening that character or group without filters.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarCounts {
    pub targets: std::collections::HashMap<String, u64>,
    pub groups: std::collections::HashMap<String, u64>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowsePage {
    pub items: Vec<AssetSummary>,
    pub next_cursor: Option<String>,
    pub total_count: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unavailable_reference_ids: Vec<String>,
}

/// Scope-driven series "all" gallery rows (`id, collected_at`), avoiding a full `assets` scan.
const SERIES_ALL_SCOPE_SQL: &str = r#"WITH RECURSIVE
scope(id) AS (
    SELECT id FROM classification_entries WHERE id=?1
    UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), scoped_assets(asset_id) AS MATERIALIZED (
    SELECT DISTINCT ac.asset_id FROM scope s CROSS JOIN asset_classifications ac ON ac.classification_id=s.id
)
SELECT a.id,a.collected_at
FROM scoped_assets sa CROSS JOIN assets a ON a.id=sa.asset_id
WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'"#;

/// Scope-driven series "unclassified" gallery rows (`id, collected_at`): drives from the series'
/// folder subtree and materializes the series' assigned asset set once per query instead of
/// probing every normal asset in the library.
const SERIES_UNCLASSIFIED_SCOPE_SQL: &str = r#"WITH RECURSIVE
scope(id) AS (
    SELECT id FROM classification_entries WHERE id=?1
    UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), nested_series_scope(id) AS (
    SELECT s.classification_id FROM character_series s JOIN scope p ON p.id=s.classification_id WHERE s.classification_id<>?1
    UNION SELECT c.id FROM classification_entries c JOIN nested_series_scope s ON c.parent_id=s.id
), series_targets(id) AS MATERIALIZED (
    SELECT id FROM character_targets WHERE series_classification_id=?1
), series_assigned(asset_id) AS MATERIALIZED (
    SELECT d.asset_id FROM series_targets t CROSS JOIN character_decisions d ON d.target_id=t.id
    WHERE d.asset_id IS NOT NULL AND d.decision='accepted'
      AND NOT EXISTS(
        SELECT 1 FROM character_decisions newer
        WHERE newer.target_id=d.target_id AND newer.source_asset_id=d.source_asset_id
          AND newer.sequence>d.sequence
      )
    UNION SELECT r.asset_id FROM series_targets t CROSS JOIN character_references r ON r.target_id=t.id WHERE r.asset_id IS NOT NULL
    UNION SELECT r.asset_id FROM series_targets t CROSS JOIN character_learned_references r ON r.target_id=t.id
), excluded_folders(id) AS MATERIALIZED (
    SELECT id FROM character_excluded_folders
), scoped_assets(asset_id) AS MATERIALIZED (
    SELECT DISTINCT ac.asset_id FROM scope s CROSS JOIN asset_classifications ac ON ac.classification_id=s.id
)
SELECT a.id,a.collected_at
FROM scoped_assets sa CROSS JOIN assets a ON a.id=sa.asset_id
WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'
  AND a.id NOT IN (SELECT asset_id FROM series_assigned)
  AND NOT EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM excluded_folders))
  AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=?1 AND x.asset_id=a.id)
  AND NOT EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM nested_series_scope))"#;

const SERIES_ALL_GALLERY_SQL: &str = r#"WITH RECURSIVE
scope(id) AS (
    SELECT id FROM classification_entries WHERE id=?1
    UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), scoped_assets(asset_id) AS MATERIALIZED (
    SELECT DISTINCT ac.asset_id FROM scope s CROSS JOIN asset_classifications ac ON ac.classification_id=s.id
), eligible(id,collected_at) AS (
    SELECT a.id,a.collected_at
    FROM scoped_assets sa CROSS JOIN assets a ON a.id=sa.asset_id
    WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'
), ranked(id,collected_at,total_count) AS (
    SELECT id,collected_at,COUNT(*) OVER() FROM eligible
)
SELECT id,collected_at,total_count FROM ranked
WHERE (?2 IS NULL OR (collected_at,id)<(?2,?3))
ORDER BY collected_at DESC,id DESC LIMIT ?4"#;

const SERIES_UNCLASSIFIED_GALLERY_SQL: &str = r#"WITH RECURSIVE
scope(id) AS (
    SELECT id FROM classification_entries WHERE id=?1
    UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), nested_series_scope(id) AS (
    SELECT s.classification_id FROM character_series s JOIN scope p ON p.id=s.classification_id WHERE s.classification_id<>?1
    UNION SELECT c.id FROM classification_entries c JOIN nested_series_scope s ON c.parent_id=s.id
), series_targets(id) AS MATERIALIZED (
    SELECT id FROM character_targets WHERE series_classification_id=?1
), series_assigned(asset_id) AS MATERIALIZED (
    SELECT d.asset_id FROM series_targets t CROSS JOIN character_decisions d ON d.target_id=t.id
    WHERE d.asset_id IS NOT NULL AND d.decision='accepted'
      AND NOT EXISTS(
        SELECT 1 FROM character_decisions newer
        WHERE newer.target_id=d.target_id AND newer.source_asset_id=d.source_asset_id
          AND newer.sequence>d.sequence
      )
    UNION SELECT r.asset_id FROM series_targets t CROSS JOIN character_references r ON r.target_id=t.id WHERE r.asset_id IS NOT NULL
    UNION SELECT r.asset_id FROM series_targets t CROSS JOIN character_learned_references r ON r.target_id=t.id
), excluded_folders(id) AS MATERIALIZED (
    SELECT id FROM character_excluded_folders
), scoped_assets(asset_id) AS MATERIALIZED (
    SELECT DISTINCT ac.asset_id FROM scope s CROSS JOIN asset_classifications ac ON ac.classification_id=s.id
), eligible(id,collected_at) AS (
    SELECT a.id,a.collected_at
    FROM scoped_assets sa CROSS JOIN assets a ON a.id=sa.asset_id
    WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'
      AND a.id NOT IN (SELECT asset_id FROM series_assigned)
      AND NOT EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM excluded_folders))
      AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=?1 AND x.asset_id=a.id)
      AND NOT EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM nested_series_scope))
), ranked(id,collected_at,total_count) AS (
    SELECT id,collected_at,COUNT(*) OVER() FROM eligible
)
SELECT id,collected_at,total_count FROM ranked
WHERE (?2 IS NULL OR (collected_at,id)<(?2,?3))
ORDER BY collected_at DESC,id DESC LIMIT ?4"#;

pub(crate) const SERIES_GALLERY_SCOPE: &str = "WITH RECURSIVE scope(id) AS (SELECT id FROM classification_entries WHERE id=?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id),
              nested_series_scope(id) AS (SELECT s.classification_id FROM character_series s JOIN scope p ON p.id=s.classification_id WHERE s.classification_id<>?1 UNION SELECT c.id FROM classification_entries c JOIN nested_series_scope s ON c.parent_id=s.id),
              ancestors(id,parent_id) AS (SELECT id,parent_id FROM classification_entries WHERE id=?1 UNION ALL SELECT c.id,c.parent_id FROM classification_entries c JOIN ancestors p ON c.id=p.parent_id)
              SELECT a.id,a.collected_at FROM assets a WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'
              AND (?2 IS NOT NULL OR ?3 OR ?4='all' OR NOT EXISTS(SELECT 1 FROM asset_classifications ac JOIN character_excluded_folders e ON e.id=ac.classification_id WHERE ac.asset_id=a.id))
              AND (?2 IS NOT NULL OR ?3 OR ?4='all' OR NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=?1 AND x.asset_id=a.id))
              AND ((?2 IS NULL AND (?4 IS NULL OR ?4='needs_review') AND EXISTS(SELECT 1 FROM character_tagger_pending q WHERE q.asset_id=a.id AND q.series_id=?1)) OR EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope)) OR (?2 IS NOT NULL AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM ancestors)) AND EXISTS(SELECT 1 FROM character_relations r WHERE r.asset_id=a.id AND r.target_id=?2)))
              AND ((?2 IS NOT NULL AND (EXISTS(SELECT 1 FROM character_relations r WHERE r.asset_id=a.id AND r.target_id=?2)
                OR EXISTS(SELECT 1 FROM character_references r WHERE r.asset_id=a.id AND r.target_id=?2)
                OR EXISTS(SELECT 1 FROM character_learned_references r WHERE r.asset_id=a.id AND r.target_id=?2)))
                OR (?2 IS NULL AND (
                  ?3 OR ?4='all'
                  OR (?4='extras' AND EXISTS(
                    SELECT 1 FROM character_relations r JOIN character_targets t ON t.id=r.target_id
                    WHERE r.asset_id=a.id AND t.series_classification_id=?1 AND t.role='extras'))
                  OR ((?4 IS NULL OR ?4='needs_review') AND EXISTS(SELECT 1 FROM character_tagger_pending q WHERE q.asset_id=a.id AND q.series_id=?1))
                  OR ((?4 IS NULL OR ?4='needs_review') AND EXISTS(
                    SELECT 1 FROM character_autotag_jobs j WHERE j.asset_id=a.id AND j.state='completed' AND j.review_state='partially_resolved'
                    AND NOT EXISTS(SELECT 1 FROM character_review_completions c WHERE c.asset_id=j.asset_id AND c.generation=j.generation AND c.source_generation=j.source_generation)
                  ))
                  OR ((?4 IS NULL OR ?4='unclassified') AND NOT EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM nested_series_scope))
                    AND NOT EXISTS(SELECT 1 FROM character_relations r JOIN character_targets t ON t.id=r.target_id WHERE r.asset_id=a.id AND t.series_classification_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM character_references r JOIN character_targets t ON t.id=r.target_id WHERE r.asset_id=a.id AND t.series_classification_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM character_learned_references r JOIN character_targets t ON t.id=r.target_id WHERE r.asset_id=a.id AND t.series_classification_id=?1)))))";

/// Normal assets of one character group (?2) inside its series (?1). The group's member
/// assets (relations, references and learned references of its targets, deduplicated by
/// `UNION`) drive the join through `CROSS JOIN`, which SQLite keeps in the written order;
/// without `sqlite_stat1` the planner otherwise walks every normal asset and probes the
/// membership per asset (PERF-ALL-001: ~420 k VM steps per group on the real library).
/// Gate: `sidebar_count_vm_steps_stay_proportional_to_memberships`.
pub(crate) const GROUP_GALLERY_SCOPE: &str = "WITH RECURSIVE scope(id) AS (SELECT id FROM classification_entries WHERE id=?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id),
              ancestors(id,parent_id) AS (SELECT id,parent_id FROM classification_entries WHERE id=?1 UNION ALL SELECT c.id,c.parent_id FROM classification_entries c JOIN ancestors p ON c.id=p.parent_id)
              SELECT a.id,a.collected_at FROM (
                SELECT r.asset_id FROM character_group_members gm CROSS JOIN character_relations r ON r.target_id=gm.target_id WHERE gm.group_id=?2
                UNION SELECT r.asset_id FROM character_group_members gm CROSS JOIN character_references r ON r.target_id=gm.target_id WHERE gm.group_id=?2
                UNION SELECT r.asset_id FROM character_group_members gm CROSS JOIN character_learned_references r ON r.target_id=gm.target_id WHERE gm.group_id=?2
              ) AS member CROSS JOIN assets a ON a.id=member.asset_id WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'
              AND (EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope))
                OR (EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM ancestors))
                  AND EXISTS(SELECT 1 FROM character_relations r JOIN character_group_members gm ON gm.target_id=r.target_id WHERE r.asset_id=a.id AND gm.group_id=?2)))";

/// One character's gallery page. `dedup CROSS JOIN assets` keeps the character's own
/// assets as the driver (see [`GROUP_GALLERY_SCOPE`]); a plain `JOIN` walks every normal
/// asset per character without `sqlite_stat1`.
pub(crate) const TARGET_GALLERY_SQL: &str = r#"
WITH RECURSIVE scope(id) AS (
    SELECT id FROM classification_entries WHERE id=?1
    UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), ancestors(id,parent_id) AS (
    SELECT id,parent_id FROM classification_entries WHERE id=?1
    UNION ALL SELECT c.id,c.parent_id FROM classification_entries c JOIN ancestors p ON c.id=p.parent_id
), accepted(asset_id) AS (
    SELECT d.asset_id FROM character_decisions d
    WHERE d.target_id=?2 AND d.asset_id IS NOT NULL AND d.decision='accepted'
      AND NOT EXISTS(
        SELECT 1 FROM character_decisions newer
        WHERE newer.target_id=d.target_id AND newer.source_asset_id=d.source_asset_id
          AND newer.sequence>d.sequence
      )
), target_assets(asset_id,accepted) AS (
    SELECT asset_id,1 FROM accepted
    UNION ALL
    SELECT asset_id,0 FROM character_references WHERE target_id=?2 AND asset_id IS NOT NULL
    UNION ALL SELECT asset_id,0 FROM character_learned_references WHERE target_id=?2
), dedup(asset_id,accepted) AS (
    SELECT asset_id,MAX(accepted) FROM target_assets GROUP BY asset_id
), eligible(id,collected_at) AS (
    SELECT a.id,a.collected_at
    FROM dedup d CROSS JOIN assets a ON a.id=d.asset_id
    WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' AND (
        EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope))
        OR (d.accepted=1 AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM ancestors)))
    )
), ranked(id,collected_at,total_count) AS (
    SELECT id,collected_at,COUNT(*) OVER() FROM eligible
)
SELECT id,collected_at,total_count FROM ranked
WHERE (?3 IS NULL OR (collected_at,id)<(?3,?4))
ORDER BY collected_at DESC,id DESC LIMIT ?5
"#;

/// [`TARGET_GALLERY_SQL`]'s total alone, with the same `CROSS JOIN` driver.
const TARGET_GALLERY_COUNT_SQL: &str = r#"
WITH RECURSIVE scope(id) AS (
    SELECT id FROM classification_entries WHERE id=?1
    UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), ancestors(id,parent_id) AS (
    SELECT id,parent_id FROM classification_entries WHERE id=?1
    UNION ALL SELECT c.id,c.parent_id FROM classification_entries c JOIN ancestors p ON c.id=p.parent_id
), accepted(asset_id) AS (
    SELECT d.asset_id FROM character_decisions d
    WHERE d.target_id=?2 AND d.asset_id IS NOT NULL AND d.decision='accepted'
      AND NOT EXISTS(SELECT 1 FROM character_decisions newer WHERE newer.target_id=d.target_id AND newer.source_asset_id=d.source_asset_id AND newer.sequence>d.sequence)
), target_assets(asset_id,accepted) AS (
    SELECT asset_id,1 FROM accepted
    UNION ALL SELECT asset_id,0 FROM character_references WHERE target_id=?2 AND asset_id IS NOT NULL
    UNION ALL SELECT asset_id,0 FROM character_learned_references WHERE target_id=?2
), dedup(asset_id,accepted) AS (
    SELECT asset_id,MAX(accepted) FROM target_assets GROUP BY asset_id
)
SELECT COUNT(*) FROM dedup d CROSS JOIN assets a ON a.id=d.asset_id
WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' AND (
    EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope))
    OR (d.accepted=1 AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM ancestors)))
)
"#;

/// [`TARGET_GALLERY_COUNT_SQL`]'s rows (`id,collected_at`) for [`BrowseView`] paging.
static TARGET_SCOPE_SQL: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let sql = TARGET_GALLERY_COUNT_SQL.replacen(
        "SELECT COUNT(*) FROM dedup d",
        "SELECT a.id,a.collected_at FROM dedup d",
        1,
    );
    assert_ne!(sql, TARGET_GALLERY_COUNT_SQL);
    sql
});

pub(super) fn validate_art(connection: &Connection, id: &str) -> Result<()> {
    if !connection.query_row("SELECT EXISTS(SELECT 1 FROM assets WHERE id=?1 AND status='normal' AND import_source IS NOT 'favorite_cover' AND media_kind='image')", [id], |r| r.get::<_, bool>(0))? {
        return Err(Error::Invalid("정상 이미지에서 대표 이미지를 선택해 주세요."));
    }
    Ok(())
}
// Share folder scopes and deduplicated memberships across every target and group.
const SIDEBAR_COUNTS_SQL: &str = r#"
WITH RECURSIVE roots(id) AS (
 SELECT series_classification_id FROM character_targets WHERE series_classification_id IS NOT NULL
 UNION SELECT series_id FROM character_groups
), scope(series_id,id) AS (
 SELECT id,id FROM roots
 UNION SELECT s.series_id,c.id FROM scope s JOIN classification_entries c ON c.parent_id=s.id
), ancestors(series_id,id,parent_id) AS (
 SELECT r.id,c.id,c.parent_id FROM roots r JOIN classification_entries c ON c.id=r.id
 UNION ALL SELECT p.series_id,c.id,c.parent_id FROM ancestors p JOIN classification_entries c ON c.id=p.parent_id
), members(target_id,asset_id,accepted) AS (
 SELECT target_id,asset_id,1 FROM character_relations
 UNION ALL SELECT target_id,asset_id,0 FROM character_references WHERE asset_id IS NOT NULL
 UNION ALL SELECT target_id,asset_id,0 FROM character_learned_references
), dedup AS (
 SELECT target_id,asset_id,MAX(accepted) AS accepted FROM members GROUP BY target_id,asset_id
), target_counts AS (
 SELECT d.target_id,COUNT(*) AS n FROM dedup d
 CROSS JOIN character_targets t ON t.id=d.target_id
 CROSS JOIN assets a ON a.id=d.asset_id
 WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' AND (
 EXISTS(SELECT 1 FROM asset_classifications ac JOIN scope s ON s.id=ac.classification_id
   WHERE ac.asset_id=a.id AND s.series_id=t.series_classification_id)
 OR (d.accepted=1 AND EXISTS(SELECT 1 FROM asset_classifications ac JOIN ancestors s ON s.id=ac.classification_id
   WHERE ac.asset_id=a.id AND s.series_id=t.series_classification_id)))
 GROUP BY d.target_id
), group_assets AS (
 SELECT gm.group_id,d.asset_id,MAX(d.accepted) AS accepted
 FROM character_group_members gm JOIN dedup d ON d.target_id=gm.target_id
 GROUP BY gm.group_id,d.asset_id
), group_counts AS (
 SELECT m.group_id,COUNT(*) AS n FROM group_assets m
 CROSS JOIN character_groups g ON g.id=m.group_id
 CROSS JOIN assets a ON a.id=m.asset_id
 WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' AND (
 EXISTS(SELECT 1 FROM asset_classifications ac JOIN scope s ON s.id=ac.classification_id
   WHERE ac.asset_id=a.id AND s.series_id=g.series_id)
 OR (m.accepted=1 AND EXISTS(SELECT 1 FROM asset_classifications ac JOIN ancestors s ON s.id=ac.classification_id
   WHERE ac.asset_id=a.id AND s.series_id=g.series_id)))
 GROUP BY m.group_id
)
SELECT 'target',t.id,COALESCE(c.n,0) FROM character_targets t
 LEFT JOIN target_counts c ON c.target_id=t.id WHERE t.series_classification_id IS NOT NULL
UNION ALL
SELECT 'group',g.id,COALESCE(c.n,0) FROM character_groups g LEFT JOIN group_counts c ON c.group_id=g.id
"#;

pub fn sidebar_counts_in(connection: &Connection) -> Result<SidebarCounts> {
    let mut counts = SidebarCounts::default();
    let mut statement = connection.prepare(SIDEBAR_COUNTS_SQL)?;
    let rows = statement.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            u64::try_from(r.get::<_, i64>(2)?).unwrap_or(0),
        ))
    })?;
    for row in rows {
        let (kind, id, total) = row?;
        if kind == "target" {
            counts.targets.insert(id, total);
        } else {
            counts.groups.insert(id, total);
        }
    }
    Ok(counts)
}

impl Library {
    /// Computed once per change of its inputs (see `character_changes`); concurrent calls
    /// share the cached result without re-acquiring the library lock.
    pub fn character_sidebar_counts(&self) -> Result<SidebarCounts> {
        let mut cached = self
            .character_changes
            .sidebar_counts
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let generation = self.character_changes.sidebar_counts_generation();
        if let Some((key, counts)) = cached.as_ref() {
            if *key == generation {
                return Ok(counts.clone());
            }
        }
        let counts = {
            let connection = self.connection()?;
            sidebar_counts_in(&connection)?
        };
        *cached = Some((generation, counts.clone()));
        Ok(counts)
    }
    pub fn character_series(&self) -> Result<Vec<Series>> {
        let connection = self.connection()?;
        let mut query = connection.prepare("SELECT classification_id,(SELECT a.id FROM assets a WHERE a.id=hero_asset_id AND a.status='normal' AND a.import_source IS NOT 'favorite_cover'),auto_classify FROM character_series ORDER BY classification_id")?;
        let result = query
            .query_map([], |r| {
                Ok(Series {
                    classification_id: r.get(0)?,
                    hero_asset_id: r.get(1)?,
                    auto_classify: r.get(2)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(result)
    }
    pub fn save_character_series(&self, request: Series) -> Result<Series> {
        let connection = self.connection()?;
        Self::save_character_series_on(&connection, request)
    }

    pub(super) fn save_character_series_on(
        connection: &Connection,
        request: Series,
    ) -> Result<Series> {
        super::character_containers::reject_container(connection, &request.classification_id)?;
        if super::classification::classification_in_role_scope(
            connection,
            &request.classification_id,
            "originals",
        )? {
            return Err(Error::Invalid(
                "오리지널 보관 영역은 캐릭터 시리즈로 등록할 수 없습니다.",
            ));
        }
        if let Some(id) = &request.hero_asset_id {
            validate_art(connection, id)?;
        }
        connection.execute("INSERT INTO character_series(classification_id,hero_asset_id,auto_classify) VALUES(?1,?2,?3)
          ON CONFLICT(classification_id) DO UPDATE SET hero_asset_id=excluded.hero_asset_id,auto_classify=excluded.auto_classify",
          params![request.classification_id,request.hero_asset_id,request.auto_classify])?;
        Ok(request)
    }
    #[cfg(test)]
    pub fn series_header_counts(&self, series_id: &str) -> Result<[i64; 3]> {
        let connection = self.connection()?;
        // Reuse the gallery predicates. Count distinct images, including group extras.
        let sql = format!(
            "SELECT (SELECT COUNT(*) FROM ({SERIES_ALL_SCOPE_SQL})),
                    (SELECT COUNT(*) FROM ({SERIES_UNCLASSIFIED_SCOPE_SQL})),
                    (SELECT COUNT(*) FROM ({SERIES_GALLERY_SCOPE} AND a.id IN (
                        SELECT r.asset_id FROM character_targets t
                        CROSS JOIN character_relations r ON r.target_id=t.id
                        WHERE t.series_classification_id=?1 AND t.role='extras'
                    )))"
        );
        Ok(connection.query_row(&sql, params![series_id, Value::Null, false, "extras"], |row| {
            Ok([row.get(0)?, row.get(1)?, row.get(2)?])
        })?)
    }

    pub fn browse_character_assets(&self, query: BrowseQuery) -> Result<BrowsePage> {
        self.validate_browse_query(&query)?;
        let cursor: Option<(String, String)> = query
            .after
            .as_deref()
            .map(serde_json::from_str)
            .transpose()?;
        if query.group_id.is_none() && query.reference_target_id.is_none() {
            if let Some(target_id) = query.target_id.as_deref() {
                return self.browse_character_target_assets(
                    &query.series_id,
                    target_id,
                    cursor.as_ref(),
                    query.limit,
                );
            }
        }
        self.browse_character_scope_assets(query, cursor)
    }
    fn validate_browse_query(&self, query: &BrowseQuery) -> Result<()> {
        if !(1..=200).contains(&query.limit) {
            return Err(Error::Invalid("조회 개수가 올바르지 않습니다."));
        }
        if query.group_id.is_some()
            && (query.target_id.is_some() || query.reference_target_id.is_some())
        {
            return Err(Error::Stale);
        }
        if let Some(group_id) = query.group_id.as_ref() {
            let valid: bool = self.connection()?.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_groups WHERE id=?1 AND series_id=?2)",
                params![group_id, query.series_id],
                |r| r.get(0),
            )?;
            if !valid {
                return Err(Error::Stale);
            }
        }
        if let Some(id) = query
            .reference_target_id
            .as_ref()
            .or(query.target_id.as_ref())
            .filter(|id| !id.is_empty())
        {
            if self
                .get_character_target(id)?
                .series_classification_id
                .as_deref()
                != Some(query.series_id.as_str())
            {
                return Err(Error::Stale);
            }
        }
        if query.reference_target_id.is_some()
            && query.target_id.is_some()
            && query.reference_target_id != query.target_id
        {
            return Err(Error::Stale);
        }
        Ok(())
    }
    fn browse_character_scope_assets(
        &self,
        query: BrowseQuery,
        cursor: Option<(String, String)>,
    ) -> Result<BrowsePage> {
        let (ids, total) = {
            let connection = self.connection()?;
            let gallery_scope = SERIES_GALLERY_SCOPE;
            let group_scope = GROUP_GALLERY_SCOPE;
            let reference_scope = "WITH RECURSIVE scope(id) AS (SELECT id FROM classification_entries WHERE id=?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id)
              SELECT a.id,a.collected_at FROM assets a WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' AND a.media_kind='image'
              AND NOT EXISTS(SELECT 1 FROM asset_classifications ac JOIN character_excluded_folders e ON e.id=ac.classification_id WHERE ac.asset_id=a.id)
              AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=?1 AND x.asset_id=a.id)
              AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope))
              AND (?3 OR (NOT EXISTS(SELECT 1 FROM character_relations r WHERE r.asset_id=a.id)
              AND NOT EXISTS(SELECT 1 FROM character_references r WHERE r.asset_id=a.id)
              AND NOT EXISTS(SELECT 1 FROM character_learned_references r WHERE r.asset_id=a.id)))";
            let scoped_references = format!("{reference_scope} AND (EXISTS(SELECT 1 FROM character_relations r WHERE r.asset_id=a.id AND r.target_id=?2) OR EXISTS(SELECT 1 FROM character_references r WHERE r.asset_id=a.id AND r.target_id=?2) OR EXISTS(SELECT 1 FROM character_learned_references r WHERE r.asset_id=a.id AND r.target_id=?2))");
            let target_id = query
                .reference_target_id
                .as_ref()
                .or(query.target_id.as_ref());
            let all = query.all;
            let series_filter = query.series_filter.map(SeriesGalleryFilter::stored);
            if let Some(group_id) = query.group_id.as_ref() {
                let total: i64 = connection.query_row(
                    &format!("SELECT COUNT(*) FROM ({group_scope})"),
                    params![query.series_id, group_id],
                    |r| r.get(0),
                )?;
                let sql = format!("{group_scope} AND (?3 IS NULL OR (a.collected_at,a.id)<(?3,?4)) ORDER BY a.collected_at DESC,a.id DESC LIMIT ?5");
                let ids = connection
                    .prepare(&sql)?
                    .query_map(
                        params![
                            query.series_id,
                            group_id,
                            cursor.as_ref().map(|c| &c.0),
                            cursor.as_ref().map(|c| &c.1),
                            (query.limit + 1) as i64
                        ],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                    )?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                (ids, total)
            } else if query.reference_target_id.is_some() {
                let scope = if query.target_id.is_some() {
                    scoped_references.as_str()
                } else {
                    reference_scope
                };
                let total: i64 = connection.query_row(
                    &format!("SELECT COUNT(*) FROM ({scope})"),
                    params![query.series_id, target_id, all],
                    |r| r.get(0),
                )?;
                let sql = format!("{scope} AND (?4 IS NULL OR (a.collected_at,a.id)<(?4,?5)) ORDER BY a.collected_at DESC,a.id DESC LIMIT ?6");
                let mut statement = connection.prepare(&sql)?;
                let ids = statement
                    .query_map(
                        params![
                            query.series_id,
                            target_id,
                            all,
                            cursor.as_ref().map(|c| &c.0),
                            cursor.as_ref().map(|c| &c.1),
                            (query.limit + 1) as i64
                        ],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                    )?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                (ids, total)
            } else if target_id.is_none()
                && (all
                    || matches!(
                        query.series_filter,
                        Some(SeriesGalleryFilter::All | SeriesGalleryFilter::Unclassified)
                    ))
            {
                let is_all = all || matches!(query.series_filter, Some(SeriesGalleryFilter::All));
                let (gallery_sql, scope_sql) = if is_all {
                    (SERIES_ALL_GALLERY_SQL, SERIES_ALL_SCOPE_SQL)
                } else {
                    (SERIES_UNCLASSIFIED_GALLERY_SQL, SERIES_UNCLASSIFIED_SCOPE_SQL)
                };
                let rows = connection
                    .prepare(gallery_sql)?
                    .query_map(
                        params![
                            query.series_id,
                            cursor.as_ref().map(|c| &c.0),
                            cursor.as_ref().map(|c| &c.1),
                            (query.limit + 1) as i64
                        ],
                        |r| {
                            Ok((
                                r.get::<_, String>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, i64>(2)?,
                            ))
                        },
                    )?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                let total = match rows.first() {
                    Some((_, _, total)) => *total,
                    None if cursor.is_none() => 0,
                    None => connection.query_row(
                        &format!("SELECT COUNT(*) FROM ({scope_sql})"),
                        params![query.series_id],
                        |r| r.get(0),
                    )?,
                };
                (
                    rows.into_iter()
                        .map(|(id, collected_at, _)| (id, collected_at))
                        .collect::<Vec<_>>(),
                    total,
                )
            } else {
                let total: i64 = connection.query_row(
                    &format!("SELECT COUNT(*) FROM ({gallery_scope})"),
                    params![query.series_id, target_id, all, series_filter],
                    |r| r.get(0),
                )?;
                let sql = format!("{gallery_scope} AND (?5 IS NULL OR (a.collected_at,a.id)<(?5,?6)) ORDER BY a.collected_at DESC,a.id DESC LIMIT ?7");
                let ids = connection
                    .prepare(&sql)?
                    .query_map(
                        params![
                            query.series_id,
                            target_id,
                            all,
                            series_filter,
                            cursor.as_ref().map(|c| &c.0),
                            cursor.as_ref().map(|c| &c.1),
                            (query.limit + 1) as i64
                        ],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                    )?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                (ids, total)
            }
        };
        let next_cursor = if ids.len() > query.limit {
            let last = &ids[query.limit - 1];
            Some(serde_json::to_string(&(&last.1, &last.0))?)
        } else {
            None
        };
        let page_ids = ids
            .iter()
            .take(query.limit)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        let items = {
            let connection = self.connection()?;
            asset_summaries_by_ids(&connection, &page_ids)?
        };
        // Check only this picker page, outside the database lock. Keep unavailable
        // thumbnails in place so counts/cursors stay stable and the UI can explain them.
        let mut unavailable_reference_ids = Vec::new();
        if query.reference_target_id.is_some() {
            for item in &items {
                match self.open_library_media(&item.relative_path) {
                    Ok(_) => {}
                    Err(super::error::LibraryError::MediaNotFound) => {
                        unavailable_reference_ids.push(item.id.clone());
                    }
                    Err(error) => return Err(error.into()),
                }
            }
        }
        Ok(BrowsePage {
            items,
            next_cursor,
            total_count: total as u64,
            unavailable_reference_ids,
        })
    }

    fn browse_character_target_assets(
        &self,
        series_id: &str,
        target_id: &str,
        cursor: Option<&(String, String)>,
        limit: usize,
    ) -> Result<BrowsePage> {
        let (ids, total) = {
            let connection = self.connection()?;
            let rows = connection
                .prepare(TARGET_GALLERY_SQL)?
                .query_map(
                    params![
                        series_id,
                        target_id,
                        cursor.map(|value| value.0.as_str()),
                        cursor.map(|value| value.1.as_str()),
                        (limit + 1) as i64
                    ],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    },
                )?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let total = match rows.first() {
                Some((_, _, total)) => *total,
                None => connection.query_row(
                    TARGET_GALLERY_COUNT_SQL,
                    params![series_id, target_id],
                    |row| row.get(0),
                )?,
            };
            (
                rows.into_iter()
                    .map(|(id, collected_at, _)| (id, collected_at))
                    .collect::<Vec<_>>(),
                total,
            )
        };
        let next_cursor = if ids.len() > limit {
            let last = &ids[limit - 1];
            Some(serde_json::to_string(&(&last.1, &last.0))?)
        } else {
            None
        };
        let page_ids = ids
            .iter()
            .take(limit)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        let items = {
            let connection = self.connection()?;
            asset_summaries_by_ids(&connection, &page_ids)?
        };
        Ok(BrowsePage {
            items,
            next_cursor,
            total_count: total as u64,
            unavailable_reference_ids: Vec::new(),
        })
    }
    /// A series, group or character gallery under the 보기 menu's sort and filters. The
    /// membership rules are the default paths' scopes; only the order and the media/aspect
    /// filters (the same rules as a plain folder) are added on top.
    pub fn browse_character_assets_with_view(
        &self,
        query: BrowseQuery,
        view: &BrowseView,
    ) -> Result<BrowsePage> {
        if view.is_default() || query.reference_target_id.is_some() {
            return self.browse_character_assets(query);
        }
        self.validate_browse_query(&query)?;
        let text = |value: &str| Value::Text(value.to_owned());
        let (scope, mut values) = if let Some(group_id) = query.group_id.as_deref() {
            (
                GROUP_GALLERY_SCOPE,
                vec![text(&query.series_id), text(group_id)],
            )
        } else if let Some(target_id) = query.target_id.as_deref() {
            (
                TARGET_SCOPE_SQL.as_str(),
                vec![text(&query.series_id), text(target_id)],
            )
        } else if query.all || matches!(query.series_filter, Some(SeriesGalleryFilter::All)) {
            (SERIES_ALL_SCOPE_SQL, vec![text(&query.series_id)])
        } else if matches!(query.series_filter, Some(SeriesGalleryFilter::Unclassified)) {
            (SERIES_UNCLASSIFIED_SCOPE_SQL, vec![text(&query.series_id)])
        } else {
            (
                SERIES_GALLERY_SCOPE,
                vec![
                    text(&query.series_id),
                    Value::Null,
                    Value::Integer(i64::from(query.all)),
                    query
                        .series_filter
                        .map_or(Value::Null, |filter| text(filter.stored())),
                ],
            )
        };
        let n = values.len();
        let (media, aspect, c1, c2, c3, pivot, limit) =
            (n + 1, n + 2, n + 3, n + 4, n + 5, n + 6, n + 7);
        let filter = format!(
            "(?{media} IS NULL OR (?{media}='images' AND x.media_kind IN ('image','gif')) OR (?{media}='videos' AND x.media_kind='video'))
            AND (?{aspect} IS NULL OR (?{aspect}='square' AND x.width*5>=x.height*4 AND x.width*4<=x.height*5)
              OR (?{aspect}='landscape' AND x.width*4>x.height*5) OR (?{aspect}='portrait' AND x.width*5<x.height*4))"
        );
        values.push(view.media_kind.map_or(Value::Null, |kind| {
            text(match kind {
                MediaKindFilter::Images => "images",
                MediaKindFilter::Videos => "videos",
            })
        }));
        values.push(view.aspect_ratio.map_or(Value::Null, |ratio| {
            text(match ratio {
                AspectRatioFilter::Square => "square",
                AspectRatioFilter::Landscape => "landscape",
                AspectRatioFilter::Portrait => "portrait",
            })
        }));
        let (after, order) = match view.sort {
            AssetSort::Newest => (
                format!("(collected_at,id)<(?{c1},?{c2})"),
                "collected_at DESC,id DESC",
            ),
            AssetSort::Oldest => (
                format!("(collected_at,id)>(?{c1},?{c2})"),
                "collected_at ASC,id ASC",
            ),
            AssetSort::Favorites => (
                format!("(liked,collected_at,id)<(?{c1},?{c2},?{c3})"),
                "liked DESC,collected_at DESC,id DESC",
            ),
            AssetSort::Random => (
                format!("(bucket,hash,id)>(?{c1},?{c2},?{c3})"),
                "bucket ASC,hash ASC,id ASC",
            ),
        };
        // Cursor keys follow the order: [collected_at, id], [liked, collected_at, id] or
        // [bucket, content_hash, id].
        let keys: Vec<Value> = match query.after.as_deref() {
            None => vec![Value::Null; 3],
            Some(token) => match view.sort {
                AssetSort::Newest | AssetSort::Oldest => {
                    let (at, id): (String, String) = serde_json::from_str(token)?;
                    vec![Value::Text(at), Value::Text(id), Value::Null]
                }
                AssetSort::Favorites | AssetSort::Random => {
                    let (key, second, id): (i64, String, String) = serde_json::from_str(token)?;
                    vec![Value::Integer(key), Value::Text(second), Value::Text(id)]
                }
            },
        };
        let connection = self.connection()?;
        let total: i64 = connection.query_row(
            &format!(
                "SELECT COUNT(*) FROM ({scope}) s CROSS JOIN assets x ON x.id=s.id WHERE {filter}"
            ),
            rusqlite::params_from_iter(values.iter()),
            |r| r.get(0),
        )?;
        values.extend(keys);
        values.push(text(view.random_pivot.as_deref().unwrap_or("")));
        values.push(Value::Integer(query.limit as i64 + 1));
        let sql = format!(
            "SELECT id,collected_at,liked,hash,bucket FROM (
              SELECT x.id AS id,x.collected_at AS collected_at,EXISTS(SELECT 1 FROM asset_likes l WHERE l.asset_id=x.id) AS liked,
                x.content_hash AS hash,CASE WHEN x.content_hash>=?{pivot} THEN 0 ELSE 1 END AS bucket
              FROM ({scope}) s CROSS JOIN assets x ON x.id=s.id WHERE {filter}
            ) WHERE (?{c1} IS NULL OR {after}) ORDER BY {order} LIMIT ?{limit}"
        );
        let rows = connection
            .prepare(&sql)?
            .query_map(rusqlite::params_from_iter(values.iter()), |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let next_cursor = if rows.len() > query.limit {
            let (id, at, liked, hash, bucket) = &rows[query.limit - 1];
            Some(match view.sort {
                AssetSort::Newest | AssetSort::Oldest => serde_json::to_string(&(at, id))?,
                AssetSort::Favorites => serde_json::to_string(&(liked, at, id))?,
                AssetSort::Random => serde_json::to_string(&(bucket, hash, id))?,
            })
        } else {
            None
        };
        let page_ids = rows
            .into_iter()
            .take(query.limit)
            .map(|(id, ..)| id)
            .collect::<Vec<_>>();
        let items = asset_summaries_by_ids(&connection, &page_ids)?;
        Ok(BrowsePage {
            items,
            next_cursor,
            total_count: u64::try_from(total).unwrap_or(0),
            unavailable_reference_ids: Vec::new(),
        })
    }
}

// Manual scans stay in-series; automatic evidence may also come from its ancestors.
#[cfg(test)]
pub(super) fn candidate_image(
    connection: &Connection,
    series: &str,
    id: &str,
) -> Result<(String, String)> {
    candidate_image_mode(connection, series, id, false)
}

pub(super) fn candidate_image_mode(
    connection: &Connection,
    series: &str,
    id: &str,
    automatic: bool,
) -> Result<(String, String)> {
    candidate_media_mode(connection, series, id, automatic, false)
}

// Direct human assignment accepts videos and GIFs; recognition and references stay image-only.
pub(super) fn candidate_media_mode(
    connection: &Connection,
    series: &str,
    id: &str,
    automatic: bool,
    allow_video: bool,
) -> Result<(String, String)> {
    candidate_media_mode_with_exclusions(
        connection,
        series,
        id,
        automatic,
        allow_video,
        false,
        None,
    )
}

#[cfg(test)]
pub(super) fn candidate_media_mode_including_excluded(
    connection: &Connection,
    series: &str,
    id: &str,
    automatic: bool,
    allow_video: bool,
) -> Result<(String, String)> {
    candidate_media_mode_with_exclusions(connection, series, id, automatic, allow_video, true, None)
}

// A recorded decision must stay possible for every asset the character folder lists.
// Automatic parent-folder acceptance is a legitimate membership source, so rejecting an
// accepted asset cannot be gated on the series subtree alone.
pub(super) fn candidate_decision_media_mode(
    connection: &Connection,
    series: &str,
    target_id: &str,
    id: &str,
    automatic: bool,
    allow_video: bool,
) -> Result<(String, String)> {
    candidate_media_mode_with_exclusions(
        connection,
        series,
        id,
        automatic,
        allow_video,
        false,
        Some(target_id),
    )
}

pub(super) fn series_asset_excluded(
    connection: &Connection,
    series: &str,
    id: &str,
) -> Result<bool> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_series_asset_exclusions WHERE series_id=?1 AND asset_id=?2)",
        params![series, id],
        |row| row.get(0),
    )?)
}

fn candidate_media_mode_with_exclusions(
    connection: &Connection,
    series: &str,
    id: &str,
    automatic: bool,
    allow_video: bool,
    include_excluded: bool,
    existing_relation: Option<&str>,
) -> Result<(String, String)> {
    if super::classification::classification_in_role_scope(connection, series, "originals")? {
        return Err(Error::Invalid(
            "오리지널 보관 영역에서는 캐릭터 분류를 사용할 수 없습니다.",
        ));
    }
    if automatic && super::character_folders::asset_excluded(connection, id)? {
        return Err(Error::Invalid("캐릭터 분류에서 제외된 폴더의 자산입니다."));
    }
    if !include_excluded && series_asset_excluded(connection, series, id)? {
        return Err(Error::Invalid(
            "캐릭터 분류에서 제외된 자산입니다. 먼저 제외를 해제해 주세요.",
        ));
    }
    connection.query_row("WITH RECURSIVE scope(id) AS (SELECT id FROM classification_entries WHERE id=?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id),
      ancestors(id,parent_id) AS (SELECT id,parent_id FROM classification_entries WHERE id=?1 UNION ALL
      SELECT c.id,c.parent_id FROM classification_entries c JOIN ancestors p ON c.id=p.parent_id)
      SELECT a.content_hash,a.relative_path FROM assets a WHERE a.id=?2 AND a.status='normal' AND (a.media_kind='image' OR (?4 AND a.media_kind IN ('video','gif')))
      AND (EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND (ac.classification_id IN (SELECT id FROM scope) OR (?3 AND ac.classification_id IN (SELECT id FROM ancestors))))
        OR (?5 IS NOT NULL AND EXISTS(SELECT 1 FROM character_relations r WHERE r.asset_id=a.id AND r.target_id=?5)))",
      params![series,id,automatic,allow_video,existing_relation], |r| Ok((r.get(0)?,r.get(1)?))).optional()?.ok_or(Error::Invalid("시리즈 폴더 안의 지원되는 자산을 선택해 주세요."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::{tests::Fixture, CharacterSettingsDraft, DecisionKind, DecisionRequest, TargetDraft};
    #[test]
    fn reference_picker_reports_missing_originals_without_losing_pages_or_saved_links() {
        let f = Fixture::new();
        let target = f.ready("A");
        std::fs::remove_file(f.temp.path().join("assets/asset-3.png")).unwrap();
        assert!(f.temp.path().join("thumbnails/asset-3.webp").is_file());
        let current = f.library.get_character_target(&target.id).unwrap();
        assert_eq!(current.references[3].status, "missing_file");
        assert!(matches!(
            f.library
                .replace_character_references(&target.id, current.revision, &f.refs),
            Err(Error::Library(
                super::super::error::LibraryError::MediaNotFound
            ))
        ));

        let mut after = None;
        let mut ids = Vec::new();
        let mut unavailable = Vec::new();
        loop {
            let page = f
                .library
                .browse_character_assets(BrowseQuery {
                    series_id: f.series.clone(),
                    target_id: Some(target.id.clone()),
                    group_id: None,
                    reference_target_id: Some(target.id.clone()),
                    after,
                    limit: 2,
                    all: true,
                    series_filter: None,
                })
                .unwrap();
            assert_eq!(page.total_count, 5);
            assert!(!page.items.is_empty());
            let json = serde_json::to_value(&page).unwrap();
            if let Some(missing) = json["unavailableReferenceIds"].as_array() {
                unavailable.extend(missing.iter().map(|id| id.as_str().unwrap().to_owned()));
            }
            ids.extend(page.items.iter().map(|item| item.id.clone()));
            after = page.next_cursor;
            if after.is_none() {
                break;
            }
        }
        assert_eq!(
            ids,
            vec!["asset-4", "asset-3", "asset-2", "asset-1", "asset-0"]
        );
        assert_eq!(unavailable, vec!["asset-3"]);

        let mut selected = current
            .usable_references()
            .filter_map(|reference| reference.asset_id.clone())
            .collect::<Vec<_>>();
        selected.push("asset-5".into());
        let saved = f
            .library
            .save_character_settings(
                CharacterSettingsDraft {
                    target: TargetDraft {
                        id: Some(current.id.clone()),
                        expected_revision: Some(current.revision),
                        series_classification_id: current.series_classification_id.clone(),
                        linked_classification_id: current.linked_classification_id.clone(),
                        display_name: current.display_name.clone(),
                        description: current.description.clone(),
                        thumbnail_asset_id: current.thumbnail_asset_id.clone(),
                        enabled: current.enabled,
                    },
                    reference_ids: selected,
                    reference_regions: Default::default(),
                },
                true,
            )
            .unwrap();
        assert_eq!(saved.usable_references().count(), 5);
        assert!(saved
            .references
            .iter()
            .chain(&saved.learned_references)
            .any(|reference| reference.asset_id.as_deref() == Some("asset-3")
                && reference.status == "missing_file"));
    }

    #[test]
    fn presentation_preserves_recognition_and_gallery_pages_real_relations() {
        let f = Fixture::new();
        let target = f.ready("A");
        let saved = f
            .library
            .save_character_target(TargetDraft {
                id: Some(target.id.clone()),
                expected_revision: Some(target.revision),
                series_classification_id: target.series_classification_id.clone(),
                linked_classification_id: target.linked_classification_id.clone(),
                display_name: target.display_name.clone(),
                enabled: true,
                description: "설명".into(),
                thumbnail_asset_id: Some("asset-5".into()),
            })
            .unwrap();
        assert_eq!(saved.fingerprint, target.fingerprint);
        assert_eq!(saved.description, "설명");
        assert_eq!(saved.thumbnail_asset_id.as_deref(), Some("asset-5"));
        let query = |target_id, after| BrowseQuery {
            reference_target_id: None,
            series_id: f.series.clone(),
            target_id,
            group_id: None,
            after,
            limit: 2,
            all: false,
            series_filter: None,
        };
        let unassigned = f
            .library
            .browse_character_assets(query(None, None))
            .unwrap();
        assert_eq!(unassigned.total_count, 1);
        assert_eq!(unassigned.items[0].id, "asset-5");
        let first = f
            .library
            .browse_character_assets(query(Some(target.id.clone()), None))
            .unwrap();
        assert_eq!(first.total_count, 5);
        assert_eq!(first.items.len(), 2);
        let second = f
            .library
            .browse_character_assets(query(Some(target.id.clone()), first.next_cursor))
            .unwrap();
        assert!(first
            .items
            .iter()
            .all(|a| second.items.iter().all(|b| a.id != b.id)));
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: target.id.clone(),
                expected_fingerprint: target.fingerprint,
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Accepted,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        assert_eq!(
            f.library
                .browse_character_assets(query(None, None))
                .unwrap()
                .total_count,
            0
        );
        assert_eq!(
            f.library
                .browse_character_assets(query(Some(target.id), None))
                .unwrap()
                .total_count,
            6
        );
        f.library
            .save_character_series(Series {
                classification_id: f.series.clone(),
                hero_asset_id: Some("asset-5".into()),
                auto_classify: true,
            })
            .unwrap();
        f.library
            .connection()
            .unwrap()
            .execute("UPDATE assets SET status='trash' WHERE id='asset-5'", [])
            .unwrap();
        assert!(f.library.character_series().unwrap()[0]
            .hero_asset_id
            .is_none());
        assert!(f
            .library
            .get_character_target(&saved.id)
            .unwrap()
            .thumbnail_asset_id
            .is_none());
    }
    #[test]
    fn series_gallery_separates_unclassified_from_partially_resolved_assets() {
        let f = Fixture::new();
        let target = f.ready("A");
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: target.id,
                expected_fingerprint: target.fingerprint,
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Accepted,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        f.library.connection().unwrap().execute(
            "INSERT INTO character_autotag_jobs(asset_id,generation,source_generation,content_hash,relative_path,classification_ids,state,review_state,updated_at)
             SELECT id,1,1,content_hash,relative_path,'[]','completed','partially_resolved','2026-09-11' FROM assets WHERE id='asset-5'",
            [],
        ).unwrap();
        let query = |series_filter, all| BrowseQuery {
            series_id: f.series.clone(),
            target_id: None,
            group_id: None,
            reference_target_id: None,
            after: None,
            limit: 100,
            all,
            series_filter: Some(series_filter),
        };

        let unclassified = f
            .library
            .browse_character_assets(query(SeriesGalleryFilter::Unclassified, false))
            .unwrap();
        assert!(unclassified.items.is_empty());
        assert_eq!(f.library.series_header_counts(&f.series).unwrap(), [6, 0, 0]);
        let needs_review = f
            .library
            .browse_character_assets(query(SeriesGalleryFilter::NeedsReview, false))
            .unwrap();
        assert_eq!(
            needs_review
                .items
                .iter()
                .map(|asset| asset.id.as_str())
                .collect::<Vec<_>>(),
            vec!["asset-5"]
        );
        let all = f
            .library
            .browse_character_assets(query(SeriesGalleryFilter::All, true))
            .unwrap();
        assert_eq!(all.total_count, 6);
    }
    #[test]
    fn browse_view_sorts_and_filters_series_and_character_galleries() {
        let f = Fixture::new();
        let target = f.ready("A");
        f.library
            .connection()
            .unwrap()
            .execute_batch(
                "UPDATE assets SET collected_at='2026-09-0'||substr(id,7,1);
                 UPDATE assets SET media_kind='video' WHERE id='asset-1';
                 INSERT INTO video_assets(asset_id,duration_ms,container,video_codec,preparation_state) VALUES('asset-1',1000,'mp4','h264','pending');
                 INSERT INTO albums(id,name,created_at) VALUES('likes','마음에 들어요','2026-09-08');
                 INSERT INTO asset_albums(asset_id,album_id) VALUES('asset-3','likes');
                 UPDATE assets SET width=200,height=100 WHERE id IN ('asset-2','asset-5');",
            )
            .unwrap();
        // Every page of one gallery under a view, two at a time through the cursor.
        let pages = |target_id: Option<String>, view: BrowseView| {
            let (mut ids, mut after, mut totals) = (Vec::new(), None, Vec::new());
            loop {
                let page = f
                    .library
                    .browse_character_assets_with_view(
                        BrowseQuery {
                            series_id: f.series.clone(),
                            target_id: target_id.clone(),
                            group_id: None,
                            reference_target_id: None,
                            after,
                            limit: 2,
                            all: target_id.is_none(),
                            series_filter: target_id.is_none().then_some(SeriesGalleryFilter::All),
                        },
                        &view,
                    )
                    .unwrap();
                totals.push(page.total_count);
                ids.extend(page.items.into_iter().map(|asset| asset.id));
                after = page.next_cursor;
                if after.is_none() {
                    break;
                }
            }
            assert!(totals.windows(2).all(|pair| pair[0] == pair[1]));
            (ids, totals[0])
        };
        let ids = |names: &[&str]| {
            names
                .iter()
                .map(|name| format!("asset-{name}"))
                .collect::<Vec<_>>()
        };
        let view = |sort, media_kind, aspect_ratio| BrowseView {
            sort,
            random_pivot: Some("8".into()),
            media_kind,
            aspect_ratio,
        };

        assert_eq!(
            pages(None, view(AssetSort::Oldest, None, None)),
            (ids(&["0", "1", "2", "3", "4", "5"]), 6)
        );
        assert_eq!(
            pages(None, view(AssetSort::Favorites, None, None)),
            (ids(&["3", "5", "4", "2", "1", "0"]), 6)
        );
        assert_eq!(
            pages(
                None,
                view(AssetSort::Newest, Some(MediaKindFilter::Images), None)
            ),
            (ids(&["5", "4", "3", "2", "0"]), 5)
        );
        assert_eq!(
            pages(
                None,
                view(AssetSort::Newest, Some(MediaKindFilter::Videos), None)
            ),
            (ids(&["1"]), 1)
        );
        assert_eq!(
            pages(
                None,
                view(AssetSort::Newest, None, Some(AspectRatioFilter::Landscape))
            ),
            (ids(&["5", "2"]), 2)
        );
        let (shuffled, total) = pages(None, view(AssetSort::Random, None, None));
        assert_eq!(total, 6);
        let mut sorted = shuffled.clone();
        sorted.sort();
        assert_eq!(sorted, ids(&["0", "1", "2", "3", "4", "5"]));
        assert_eq!(pages(None, view(AssetSort::Random, None, None)).0, shuffled);

        let character = Some(target.id.clone());
        assert_eq!(
            pages(character.clone(), view(AssetSort::Oldest, None, None)),
            (ids(&["0", "1", "2", "3", "4"]), 5)
        );
        assert_eq!(
            pages(
                character.clone(),
                view(AssetSort::Newest, None, Some(AspectRatioFilter::Square))
            ),
            (ids(&["4", "3", "1", "0"]), 4)
        );
        assert_eq!(
            pages(
                character,
                view(AssetSort::Favorites, Some(MediaKindFilter::Images), None)
            ),
            (ids(&["3", "4", "2", "0"]), 4)
        );
    }
    #[test]
    fn target_gallery_keeps_root_moved_relations_and_drops_stale_membership() {
        let f = Fixture::new();
        let target = f.ready("A");
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: target.id.clone(),
                expected_fingerprint: target.fingerprint.clone(),
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Accepted,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        let root: String = f
            .library
            .connection()
            .unwrap()
            .query_row(
                "SELECT parent_id FROM classification_entries WHERE id=?1",
                [&f.series],
                |row| row.get(0),
            )
            .unwrap();
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
                [&root],
            )
            .unwrap();
        let query = || BrowseQuery {
            series_id: f.series.clone(),
            target_id: Some(target.id.clone()),
            group_id: None,
            reference_target_id: None,
            after: None,
            limit: 100,
            all: false,
            series_filter: None,
        };
        let page = f.library.browse_character_assets(query()).unwrap();
        assert!(page.items.iter().any(|asset| asset.id == "asset-5"));
        assert_eq!(page.total_count, 6);

        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
                [&f.series],
            )
            .unwrap();
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: target.id.clone(),
                expected_fingerprint: target.fingerprint.clone(),
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Rejected,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
                [&root],
            )
            .unwrap();
        let page = f.library.browse_character_assets(query()).unwrap();
        assert!(page.items.iter().all(|asset| asset.id != "asset-5"));
        assert_eq!(page.total_count, 5);

        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-0'",
                [&root],
            )
            .unwrap();
        let page = f.library.browse_character_assets(query()).unwrap();
        assert!(page.items.iter().all(|asset| asset.id != "asset-0"));
        assert_eq!(page.total_count, 4);
    }

    #[test]
    fn group_gallery_unions_member_assets_without_duplicates() {
        let f = Fixture::new();
        let a = f.ready("A");
        let b = f.ready("B");
        for target in [&a, &b] {
            f.library
                .record_character_decisions(DecisionRequest {
                    target_id: target.id.clone(),
                    expected_fingerprint: target.fingerprint.clone(),
                    asset_ids: vec!["asset-5".into()],
                    decision: DecisionKind::Accepted,
                    baseline_fingerprint: None,
                    scan_id: None,
                })
                .unwrap();
        }
        let group_id = super::super::character_groups::save_character_group_in(
            &f.library.connection().unwrap(),
            super::super::character_groups::GroupDraft {
                id: None,
                series_id: f.series.clone(),
                expected_revision: None,
                name: "Duo".into(),
                target_ids: vec![a.id.clone(), b.id.clone()],
                delete: false,
            },
        )
        .unwrap();
        let page = f
            .library
            .browse_character_assets(BrowseQuery {
                series_id: f.series.clone(),
                target_id: None,
                group_id: Some(group_id.clone()),
                reference_target_id: None,
                after: None,
                limit: 100,
                all: false,
                series_filter: None,
            })
            .unwrap();
        let ids = page
            .items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), page.items.len());
        assert!(ids.contains("asset-5"));
        assert_eq!(page.total_count as usize, ids.len());
        assert!(f
            .library
            .browse_character_assets(BrowseQuery {
                series_id: f.outside.clone(),
                target_id: None,
                group_id: Some(group_id),
                reference_target_id: None,
                after: None,
                limit: 100,
                all: false,
                series_filter: None
            })
            .is_err());
    }
    #[test]
    fn root_category_automatic_acceptance_stays_rejectable_from_the_character_folder() {
        let f = Fixture::new();
        let target = f.ready("A");
        // Automatic root-category acceptance: the asset lives under the series root, so
        // the folder lists it, but the series subtree alone would refuse a decision.
        let root: String = f
            .library
            .connection()
            .unwrap()
            .query_row(
                "SELECT parent_id FROM classification_entries WHERE id=?1",
                [&f.series],
                |row| row.get(0),
            )
            .unwrap();
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
                [&root],
            )
            .unwrap();
        f.library.connection().unwrap().execute(
            "INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
             SELECT ?1,id,id,content_hash,'accepted',?2,'[]','automatic','2026-09-11' FROM assets WHERE id='asset-5'",
            params![target.id, target.fingerprint],
        ).unwrap();

        let query = || BrowseQuery {
            series_id: f.series.clone(),
            target_id: Some(target.id.clone()),
            group_id: None,
            reference_target_id: None,
            after: None,
            limit: 100,
            all: false,
            series_filter: None,
        };
        // The folder must list it before a user can even attempt the rejection.
        let page = f.library.browse_character_assets(query()).unwrap();
        assert!(page.items.iter().any(|asset| asset.id == "asset-5"));

        let reject = |decision| DecisionRequest {
            target_id: target.id.clone(),
            expected_fingerprint: target.fingerprint.clone(),
            asset_ids: vec!["asset-5".into()],
            decision,
            baseline_fingerprint: None,
            scan_id: None,
        };
        // Rejecting an automatically accepted asset is the reported flow; it must succeed.
        f.library
            .record_character_decisions(reject(DecisionKind::Rejected))
            .unwrap();
        assert!(f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .is_empty());
        assert!(f
            .library
            .browse_character_assets(query())
            .unwrap()
            .items
            .iter()
            .all(|a| a.id != "asset-5"));
        // The folder hides it, so reversal happens through history ("판단 해제"), which
        // clears the decision and returns the asset to the unclassified pool.
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: target.id.clone(),
                expected_fingerprint: target.fingerprint.clone(),
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Cleared,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        assert!(f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .is_empty());
        assert!(!f
            .library
            .list_character_decisions(&target.id, None, 10)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn ancestor_and_other_series_images_are_not_eligible() {
        let f = Fixture::new();
        let root: String = f
            .library
            .connection()
            .unwrap()
            .query_row(
                "SELECT parent_id FROM classification_entries WHERE id=?1",
                [&f.series],
                |r| r.get(0),
            )
            .unwrap();
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
                [root],
            )
            .unwrap();
        assert!(candidate_image(&f.library.connection().unwrap(), &f.series, "asset-6").is_err());
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
                [&f.outside],
            )
            .unwrap();
        assert!(candidate_image(&f.library.connection().unwrap(), &f.series, "asset-6").is_err());
    }
    #[test]
    fn learned_references_are_full_character_membership_everywhere() {
        let f = Fixture::new();
        let a = f.ready("A");
        let b = f.ready("B");
        let connection = f.library.connection().unwrap();
        connection.execute(
            "INSERT INTO character_learned_references(target_id,asset_id,asset_hash,created_at) SELECT ?1,id,content_hash,'2026-09-13' FROM assets WHERE id='asset-5'",
            [&a.id],
        ).unwrap();
        drop(connection);

        let target_page = f.library.browse_character_assets(BrowseQuery { series_id:f.series.clone(), target_id:Some(a.id.clone()), group_id:None, reference_target_id:None, after:None, limit:100, all:false, series_filter:None }).unwrap();
        assert_eq!(target_page.total_count, 6);
        assert!(target_page.items.iter().any(|asset| asset.id == "asset-5"));

        let unclassified = f.library.browse_character_assets(BrowseQuery { series_id:f.series.clone(), target_id:None, group_id:None, reference_target_id:None, after:None, limit:100, all:false, series_filter:Some(SeriesGalleryFilter::Unclassified) }).unwrap();
        assert!(unclassified.items.iter().all(|asset| asset.id != "asset-5"));

        let group_id = super::super::character_groups::save_character_group_in(&f.library.connection().unwrap(), super::super::character_groups::GroupDraft { id:None, series_id:f.series.clone(), expected_revision:None, name:"A only".into(), target_ids:vec![a.id.clone()], delete:false }).unwrap();
        let group_page = f.library.browse_character_assets(BrowseQuery { series_id:f.series.clone(), target_id:None, group_id:Some(group_id.clone()), reference_target_id:None, after:None, limit:100, all:false, series_filter:None }).unwrap();
        assert!(group_page.items.iter().any(|asset| asset.id == "asset-5"));
        // Sidebar counts use the same membership as opening the character or group.
        let counts = f.library.character_sidebar_counts().unwrap();
        assert_eq!(counts.targets[&a.id], target_page.total_count);
        assert_eq!(counts.groups[&group_id], group_page.total_count);

        // Another character's image stays pickable: it may become B's reference only through
        // a person region, so the whole image is refused with that hint.
        let picker = f.library.browse_character_assets(BrowseQuery { series_id:f.series.clone(), target_id:None, group_id:None, reference_target_id:Some(b.id.clone()), after:None, limit:100, all:true, series_filter:None }).unwrap();
        assert!(picker.items.iter().any(|asset| asset.id == "asset-5"));
        let refused = validate_character_selection(
            &f.library.connection().unwrap(),
            &f.series,
            Some(&b.id),
            "asset-5",
        )
        .unwrap_err();
        assert!(
            refused
                .to_string()
                .starts_with("다른 캐릭터(A)에 등록된 이미지입니다."),
            "{refused}"
        );
    }

    #[test]
    fn initial_character_creation_shows_references_beyond_the_first_five() {
        let f = Fixture::new();
        let reference_ids = (0..6).map(|i| format!("asset-{i}")).collect::<Vec<_>>();
        let target = f.library.save_character_settings(CharacterSettingsDraft {
            reference_regions: Default::default(),
            target: TargetDraft { id:None, expected_revision:None, series_classification_id:Some(f.series.clone()), linked_classification_id:Some(f.child.clone()), display_name:"Six refs".into(), description:String::new(), thumbnail_asset_id:None, enabled:true },
            reference_ids,
        }, true).unwrap();
        assert_eq!(target.references.len(), 5);
        assert_eq!(target.learned_references.len(), 1);
        let page = f.library.browse_character_assets(BrowseQuery { series_id:f.series.clone(), target_id:Some(target.id), group_id:None, reference_target_id:None, after:None, limit:100, all:false, series_filter:None }).unwrap();
        assert_eq!(page.total_count, 6);
        assert!(page.items.iter().any(|asset| asset.id == "asset-5"));
    }

    #[test]
    fn reference_picker_offers_other_characters_images_only_through_regions() {
        let f = Fixture::new();
        let a = f.ready("Towa");
        let b = f.ready("New character");
        let b = f
            .library
            .replace_character_references(&b.id, b.revision, &[])
            .unwrap();
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: a.id.clone(),
                expected_fingerprint: a.fingerprint.clone(),
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Accepted,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
                [&f.series],
            )
            .unwrap();
        let query = |id: &str, after| BrowseQuery {
            series_id: f.series.clone(),
            target_id: None,
            group_id: None,
            reference_target_id: Some(id.into()),
            after,
            limit: 2,
            all: true,
            series_filter: None,
        };
        // The whole-series picker lists other characters' images too; saving one still
        // needs a person region (checked below).
        let new = f
            .library
            .browse_character_assets(query(&b.id, None))
            .unwrap();
        assert_eq!(new.total_count, 7);
        assert!(new.next_cursor.is_some());
        let own = f
            .library
            .browse_character_assets(query(&a.id, None))
            .unwrap();
        assert_eq!(own.total_count, 7);
        let scoped = f
            .library
            .browse_character_assets(BrowseQuery {
                target_id: Some(a.id.clone()),
                ..query(&a.id, None)
            })
            .unwrap();
        assert_eq!(scoped.total_count, 6);
        assert!(scoped.items.iter().all(|item| item.id != "asset-6"));
        assert!(scoped.next_cursor.is_some());
        let scoped_next = f
            .library
            .browse_character_assets(BrowseQuery {
                target_id: Some(a.id.clone()),
                ..query(&a.id, scoped.next_cursor)
            })
            .unwrap();
        assert!(scoped_next.items.iter().all(|item| item.id != "asset-6"
            && scoped.items.iter().all(|previous| previous.id != item.id)));

        let unclassified = f
            .library
            .browse_character_assets(BrowseQuery {
                all: false,
                ..query(&a.id, None)
            })
            .unwrap();
        assert_eq!(unclassified.total_count, 1);
        let unsaved = f.library.browse_character_assets(query("", None)).unwrap();
        assert_eq!(unsaved.total_count, 7);
        let connection = f.library.connection().unwrap();
        let refused = validate_character_selection(&connection, &f.series, Some(&b.id), "asset-5")
            .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "다른 캐릭터(Towa)에 등록된 이미지입니다. 인물 영역을 지정하면 레퍼런스로 쓸 수 있습니다."
        );
        assert!(validate_character_selection(&connection, &f.series, None, "asset-0").is_err());
        assert!(
            validate_character_selection(&connection, &f.series, Some(&a.id), "asset-5").is_ok()
        );
        assert!(validate_character_selection(&connection, &f.series, None, "asset-6").is_ok());
        drop(connection);
        assert!(f
            .library
            .replace_character_references_selection(&b.id, b.revision, &["asset-5".into()], true)
            .is_err());
        assert!(f
            .library
            .get_character_target(&b.id)
            .unwrap()
            .references
            .is_empty());
        assert!(f
            .library
            .save_character_target_selection(
                super::super::characters::TargetDraft {
                    id: None,
                    expected_revision: None,
                    series_classification_id: Some(f.series.clone()),
                    linked_classification_id: None,
                    display_name: "Unsaved".into(),
                    description: String::new(),
                    thumbnail_asset_id: Some("asset-5".into()),
                    enabled: true,
                },
                true
            )
            .is_err());

        assert_eq!(own.items.len(), 2);
        assert!(own.next_cursor.is_some());
        let next = f
            .library
            .browse_character_assets(query(&a.id, own.next_cursor))
            .unwrap();
        assert!(next
            .items
            .iter()
            .all(|i| own.items.iter().all(|o| o.id != i.id)));
    }

    /// PERF-ALL-001 tighten-only gate. Character and group sidebar counts (and the galleries
    /// sharing their SQL) must cost VM steps in proportion to the character's or group's own
    /// assets, not to every normal asset. The pre-fix statements run on the same fixture to
    /// prove identical rows and that the thresholds catch the regression. Lower a `MAX_*`
    /// after a verified improvement; raise it only with a justified, measured reason.
    #[test]
    fn sidebar_count_vm_steps_stay_proportional_to_memberships() {
        const FILLER: usize = 2_000;
        // Measured on this fixture (bundled SQLite of rusqlite 0.40): target count fixed
        // 514, plain-`JOIN` plan 9,132; group count fixed 624, pre-fix scope 111,065.
        const MAX_TARGET_VM_STEPS: i32 = 650;
        const MAX_GROUP_VM_STEPS: i32 = 780;

        let f = Fixture::new();
        let a = f.ready("A");
        let b = f.ready("B");
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: a.id.clone(),
                expected_fingerprint: a.fingerprint.clone(),
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Accepted,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        let group_id = super::super::character_groups::save_character_group_in(
            &f.library.connection().unwrap(),
            super::super::character_groups::GroupDraft {
                id: None,
                series_id: f.series.clone(),
                expected_revision: None,
                name: "Duo".into(),
                target_ids: vec![a.id.clone(), b.id.clone()],
                delete: false,
            },
        )
        .unwrap();
        {
            let mut connection = f.library.connection().unwrap();
            let transaction = connection.transaction().unwrap();
            {
                let mut asset = transaction
                    .prepare(
                        "INSERT INTO assets (
                            id, content_hash, media_kind, original_name, relative_path,
                            thumbnail_relative_path, byte_size, width, height, collected_at,
                            status
                         ) VALUES (?1, 'hash-' || ?1, 'image', ?1 || '.png',
                            'assets/' || ?1 || '.png', 'thumbnails/' || ?1 || '.webp',
                            1, 1, 1, '2026-08-16T00:00:00Z', ?2)",
                    )
                    .unwrap();
                let mut link = transaction
                    .prepare("INSERT INTO asset_classifications VALUES (?1, ?2)")
                    .unwrap();
                for index in 0..FILLER {
                    let id = format!("filler-{index:05}");
                    let status = if index % 7 == 3 { "trash" } else { "normal" };
                    asset.execute(params![id, status]).unwrap();
                    let folder = if index % 2 == 0 { &f.child } else { &f.outside };
                    link.execute(params![id, folder]).unwrap();
                }
            }
            transaction.commit().unwrap();
        }

        let connection = f.library.connection().unwrap();
        let no_cursor: Option<String> = None;
        let mut target_counts = std::collections::HashMap::new();
        let (mut target_fixed, mut target_plain) = (0, 0);
        for target in [&a, &b] {
            let count = compare(
                &connection,
                TARGET_GALLERY_COUNT_SQL,
                &TARGET_GALLERY_COUNT_SQL.replace("CROSS JOIN", "JOIN"),
                params![f.series, target.id],
            );
            assert_eq!(count.fixed_rows, count.plain_rows);
            target_fixed = target_fixed.max(count.fixed_steps);
            target_plain = target_plain.max(count.plain_steps);
            let page = compare(
                &connection,
                TARGET_GALLERY_SQL,
                &TARGET_GALLERY_SQL.replace("CROSS JOIN", "JOIN"),
                params![f.series, target.id, no_cursor, no_cursor, 100],
            );
            assert_eq!(page.fixed_rows, page.plain_rows);
            let total = match &count.fixed_rows[0][0] {
                rusqlite::types::Value::Integer(total) => *total,
                other => panic!("unexpected count {other:?}"),
            };
            assert_eq!(page.fixed_rows.len() as i64, total);
            target_counts.insert(target.id.clone(), total as u64);
        }
        let group_count_sql = format!("SELECT COUNT(*) FROM ({GROUP_GALLERY_SCOPE})");
        let group = compare(
            &connection,
            &group_count_sql,
            &format!("SELECT COUNT(*) FROM ({PRE_FIX_GROUP_GALLERY_SCOPE})"),
            params![f.series, group_id],
        );
        assert_eq!(group.fixed_rows, group.plain_rows);
        let group_rows = compare(
            &connection,
            &format!("{GROUP_GALLERY_SCOPE} ORDER BY a.collected_at DESC,a.id DESC"),
            &format!("{PRE_FIX_GROUP_GALLERY_SCOPE} ORDER BY a.collected_at DESC,a.id DESC"),
            params![f.series, group_id],
        );
        assert_eq!(group_rows.fixed_rows, group_rows.plain_rows);
        drop(connection);
        eprintln!(
            "target count VM steps: fixed {target_fixed}, plain JOIN {target_plain}; group count VM steps: fixed {}, pre-fix {}",
            group.fixed_steps, group.plain_steps
        );
        // Five references plus the accepted asset-5 for A; five references for B.
        assert_eq!(target_counts[&a.id], 6);
        assert_eq!(target_counts[&b.id], 5);
        assert_eq!(group_rows.fixed_rows.len(), 6);
        let counts = f.library.character_sidebar_counts().unwrap();
        assert_eq!(counts.targets, target_counts);
        assert_eq!(counts.groups[&group_id], 6);

        assert!(
            target_fixed <= MAX_TARGET_VM_STEPS,
            "target count VM steps {target_fixed} exceed the gate {MAX_TARGET_VM_STEPS}"
        );
        assert!(
            target_plain > MAX_TARGET_VM_STEPS,
            "the pre-fix target count plan ({target_plain} VM steps) no longer exceeds the gate"
        );
        assert!(
            group.fixed_steps <= MAX_GROUP_VM_STEPS,
            "group count VM steps {} exceed the gate {MAX_GROUP_VM_STEPS}",
            group.fixed_steps
        );
        assert!(
            group.plain_steps > MAX_GROUP_VM_STEPS,
            "the pre-fix group count plan ({} VM steps) no longer exceeds the gate",
            group.plain_steps
        );
    }

    #[test]
    fn char_folder_perf_sidebar_golden_and_one_statement() {
        let f = Fixture::new();
        let mut targets = Vec::new();
        for n in 0..12 {
            targets.push(
                f.ready_in_series(&format!("T{n}"), if n < 6 { &f.series } else { &f.child }),
            );
        }
        for target in &targets {
            f.library
                .record_character_decisions(DecisionRequest {
                    target_id: target.id.clone(),
                    expected_fingerprint: target.fingerprint.clone(),
                    asset_ids: vec!["asset-4".into()],
                    decision: DecisionKind::Accepted,
                    baseline_fingerprint: None,
                    scan_id: None,
                })
                .unwrap();
        }
        let c = f.library.connection().unwrap();
        for (n, series) in [&f.series, &f.child].iter().enumerate() {
            super::super::character_groups::save_character_group_in(
                &c,
                super::super::character_groups::GroupDraft {
                    id: None,
                    series_id: (*series).clone(),
                    expected_revision: None,
                    name: format!("Group{n}"),
                    target_ids: targets[n * 6..n * 6 + 6]
                        .iter()
                        .map(|t| t.id.clone())
                        .collect(),
                    delete: false,
                },
            )
            .unwrap();
        }
        // References in an ancestor do not count without acceptance; duplicate references/members count once.
        c.execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-0'",
            [&f.series],
        )
        .unwrap();
        c.execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-4'",
            [&f.series],
        )
        .unwrap();
        let mut golden = SidebarCounts::default();
        for t in &targets {
            let total = c
                .query_row(
                    TARGET_GALLERY_COUNT_SQL,
                    params![t.series_classification_id, t.id],
                    |r| r.get::<_, i64>(0).map(|n| n as u64),
                )
                .unwrap();
            golden.targets.insert(t.id.clone(), total);
        }
        let groups = c
            .prepare("SELECT id,series_id FROM character_groups")
            .unwrap()
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        for (id, series) in &groups {
            let total = c
                .query_row(
                    &format!("SELECT COUNT(*) FROM ({GROUP_GALLERY_SCOPE})"),
                    params![series, id],
                    |r| r.get::<_, i64>(0).map(|n| n as u64),
                )
                .unwrap();
            golden.groups.insert(id.clone(), total);
        }
        unsafe extern "C" fn count_statement(
            event: std::ffi::c_uint,
            context: *mut std::ffi::c_void,
            _: *mut std::ffi::c_void,
            _: *mut std::ffi::c_void,
        ) -> std::ffi::c_int {
            if event == rusqlite::ffi::SQLITE_TRACE_STMT as u32 {
                *(context as *mut usize) += 1;
            }
            0
        }
        let mut statements = 0usize;
        unsafe {
            rusqlite::ffi::sqlite3_trace_v2(
                c.handle(),
                rusqlite::ffi::SQLITE_TRACE_STMT as u32,
                Some(count_statement),
                (&mut statements as *mut usize).cast(),
            );
        }
        let result = sidebar_counts_in(&c);
        unsafe {
            rusqlite::ffi::sqlite3_trace_v2(c.handle(), 0, None, std::ptr::null_mut());
        }
        let counts = result.unwrap();
        assert_eq!(counts.targets, golden.targets);
        assert_eq!(counts.groups, golden.groups);
        assert_eq!(
            statements, 1,
            "sidebar statement count must remain constant"
        );
        eprintln!(
            "sidebar golden: {} targets, {} groups; old statements {}, new {statements}",
            targets.len(),
            groups.len(),
            targets.len() + groups.len() + 2
        );
        let plan = c
            .prepare(&format!("EXPLAIN QUERY PLAN {SIDEBAR_COUNTS_SQL}"))
            .unwrap()
            .query_map([], |r| r.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap();
        assert!(
            !plan
                .iter()
                .any(|line| line.starts_with("SCAN a ") || line == "SCAN a"),
            "{plan:?}"
        );
    }

    /// Real-data equality check for the character count rewrites: every target's count and
    /// gallery rows and every group's rows, old statements against new. Point
    /// `LAKOMICS_CHARACTERS_SNAPSHOT_DB` at the `library.sqlite` of a snapshot copy, never at
    /// the live library; it is opened read-only.
    #[test]
    #[ignore = "needs LAKOMICS_CHARACTERS_SNAPSHOT_DB"]
    fn sidebar_counts_match_pre_fix_plan_on_snapshot() {
        let path = std::env::var_os("LAKOMICS_CHARACTERS_SNAPSHOT_DB")
            .expect("LAKOMICS_CHARACTERS_SNAPSHOT_DB");
        let connection =
            rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        let pairs = |sql: &str| {
            connection
                .prepare(sql)
                .unwrap()
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        let no_cursor: Option<String> = None;
        let (mut fixed, mut plain, mut rows) = (0_i64, 0_i64, 0_usize);
        let targets = pairs("SELECT id,series_classification_id FROM character_targets WHERE series_classification_id IS NOT NULL ORDER BY id");
        for (target_id, series_id) in &targets {
            let count = compare(
                &connection,
                TARGET_GALLERY_COUNT_SQL,
                &TARGET_GALLERY_COUNT_SQL.replace("CROSS JOIN", "JOIN"),
                params![series_id, target_id],
            );
            assert_eq!(count.fixed_rows, count.plain_rows, "target {target_id}");
            let page = compare(
                &connection,
                TARGET_GALLERY_SQL,
                &TARGET_GALLERY_SQL.replace("CROSS JOIN", "JOIN"),
                params![series_id, target_id, no_cursor, no_cursor, 100_000],
            );
            assert_eq!(page.fixed_rows, page.plain_rows, "target {target_id}");
            rows += page.fixed_rows.len();
            fixed += i64::from(count.fixed_steps);
            plain += i64::from(count.plain_steps);
        }
        eprintln!(
            "{} targets, {rows} gallery rows; count VM steps: fixed {fixed}, plain JOIN {plain}",
            targets.len()
        );
        let (mut fixed, mut plain, mut rows) = (0_i64, 0_i64, 0_usize);
        let groups = pairs("SELECT id,series_id FROM character_groups ORDER BY id");
        for (group_id, series_id) in &groups {
            let count = compare(
                &connection,
                &format!("SELECT COUNT(*) FROM ({GROUP_GALLERY_SCOPE})"),
                &format!("SELECT COUNT(*) FROM ({PRE_FIX_GROUP_GALLERY_SCOPE})"),
                params![series_id, group_id],
            );
            assert_eq!(count.fixed_rows, count.plain_rows, "group {group_id}");
            let page = compare(
                &connection,
                &format!("{GROUP_GALLERY_SCOPE} ORDER BY a.collected_at DESC,a.id DESC"),
                &format!("{PRE_FIX_GROUP_GALLERY_SCOPE} ORDER BY a.collected_at DESC,a.id DESC"),
                params![series_id, group_id],
            );
            assert_eq!(page.fixed_rows, page.plain_rows, "group {group_id}");
            rows += page.fixed_rows.len();
            fixed += i64::from(count.fixed_steps);
            plain += i64::from(count.plain_steps);
        }
        eprintln!(
            "{} groups, {rows} gallery rows; count VM steps: fixed {fixed}, pre-fix {plain}",
            groups.len()
        );
    }

    /// [`GROUP_GALLERY_SCOPE`] before PERF-ALL-001 (every normal asset drives the join).
    const PRE_FIX_GROUP_GALLERY_SCOPE: &str = "WITH RECURSIVE scope(id) AS (SELECT id FROM classification_entries WHERE id=?1 UNION SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id),
              ancestors(id,parent_id) AS (SELECT id,parent_id FROM classification_entries WHERE id=?1 UNION ALL SELECT c.id,c.parent_id FROM classification_entries c JOIN ancestors p ON c.id=p.parent_id)
              SELECT a.id,a.collected_at FROM assets a WHERE a.status='normal'
              AND (EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope))
                OR (EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM ancestors))
                  AND EXISTS(SELECT 1 FROM character_relations r JOIN character_group_members gm ON gm.target_id=r.target_id WHERE r.asset_id=a.id AND gm.group_id=?2)))
              AND (EXISTS(SELECT 1 FROM character_relations r JOIN character_group_members gm ON gm.target_id=r.target_id WHERE r.asset_id=a.id AND gm.group_id=?2)
                OR EXISTS(SELECT 1 FROM character_references r JOIN character_group_members gm ON gm.target_id=r.target_id WHERE r.asset_id=a.id AND gm.group_id=?2)
                OR EXISTS(SELECT 1 FROM character_learned_references r JOIN character_group_members gm ON gm.target_id=r.target_id WHERE r.asset_id=a.id AND gm.group_id=?2))";

    struct Compared {
        fixed_rows: Vec<Vec<rusqlite::types::Value>>,
        fixed_steps: i32,
        plain_rows: Vec<Vec<rusqlite::types::Value>>,
        plain_steps: i32,
    }

    /// Runs a product statement and its pre-fix form with the same parameters; returns every
    /// column of every row (in statement order) with each statement's VM steps.
    fn compare(
        connection: &Connection,
        fixed_sql: &str,
        plain_sql: &str,
        values: &[&dyn rusqlite::ToSql],
    ) -> Compared {
        let run = |sql: &str| {
            let mut statement = connection.prepare(sql).unwrap();
            let columns = statement.column_count();
            let rows = statement
                .query_map(values, |row| {
                    (0..columns)
                        .map(|index| row.get::<_, rusqlite::types::Value>(index))
                        .collect::<rusqlite::Result<Vec<_>>>()
                })
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            (
                rows,
                statement.get_status(rusqlite::StatementStatus::VmStep),
            )
        };
        let (fixed_rows, fixed_steps) = run(fixed_sql);
        let (plain_rows, plain_steps) = run(plain_sql);
        Compared {
            fixed_rows,
            fixed_steps,
            plain_rows,
            plain_steps,
        }
    }
}

// The same eligibility rule protects thumbnail/reference saves if a concurrent decision changes ownership.
pub(super) fn validate_character_selection(
    connection: &Connection,
    series: &str,
    target: Option<&str>,
    asset: &str,
) -> Result<()> {
    validate_character_selection_with_region(connection, series, target, asset, None)
}

/// Display names of the other characters an image already belongs to: their accepted
/// decisions, base references, or learned references. `target` is the character being edited.
pub(super) fn other_character_names(
    connection: &Connection,
    target: Option<&str>,
    asset: &str,
) -> Result<Vec<String>> {
    Ok(connection
        .prepare_cached(
            "SELECT DISTINCT t.display_name FROM character_targets t
             WHERE t.role='character' AND (?2 IS NULL OR t.id<>?2) AND (
                 EXISTS(SELECT 1 FROM character_relations r WHERE r.target_id=t.id AND r.asset_id=?1)
                 OR EXISTS(SELECT 1 FROM character_references r WHERE r.target_id=t.id AND r.asset_id=?1)
                 OR EXISTS(SELECT 1 FROM character_learned_references r WHERE r.target_id=t.id AND r.asset_id=?1))
             ORDER BY t.display_name",
        )?
        .query_map(params![asset, target], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?)
}

/// An image another character already owns may become this character's reference only
/// through one person region: the region crop, never the whole image, is the evidence every
/// consumer (B36, S36, training) receives. `region` is the caller's draft choice; without one,
/// only this target's own stored binding counts. Another target's region is never borrowed.
pub(super) fn validate_character_selection_with_region(
    connection: &Connection,
    series: &str,
    target: Option<&str>,
    asset: &str,
    region: Option<&super::character_reference_regions::RegionBinding>,
) -> Result<()> {
    validate_character_selection_at_slot(connection, series, target, asset, region, None)
}

/// [`validate_character_selection_with_region`] for the `slot`-th (1-based) reference of a
/// settings save: a refusal names that slot so the user knows which reference needs a person.
pub(super) fn validate_character_selection_at_slot(
    connection: &Connection,
    series: &str,
    target: Option<&str>,
    asset: &str,
    region: Option<&super::character_reference_regions::RegionBinding>,
    slot: Option<usize>,
) -> Result<()> {
    super::characters::scoped_image(connection, series, asset)?;
    if series_asset_excluded(connection, series, asset)? {
        return Err(Error::Invalid(
            "캐릭터 분류에서 제외된 이미지는 선택할 수 없습니다.",
        ));
    }
    let names = other_character_names(connection, target, asset)?;
    if names.is_empty() {
        return Ok(());
    }
    let stored = match (region, target) {
        (None, Some(id)) => {
            super::character_reference_regions::read_regions(connection, id)?.remove(asset)
        }
        _ => None,
    };
    let slot = slot.map(|n| format!("{n}번째 레퍼런스: ")).unwrap_or_default();
    if let Some(region) = region.or(stored.as_ref()) {
        if super::character_reference_regions::is_person_region(connection, series, asset, region)?
        {
            // The person must not be one another character is already registered on.
            let people =
                super::character_reference_regions::known_people_of_others(connection, target, asset)?;
            return match super::character_reference_regions::known_owner(&people, region.bounds) {
                Some(owner) => Err(Error::InvalidMessage(format!(
                    "{slot}이 인물은 {} 등록돼 있어요. 다른 인물을 골라 주세요.",
                    super::character_reference_regions::with_ro(&owner.character)
                ))),
                None => Ok(()),
            };
        }
    }
    Err(Error::InvalidMessage(format!(
        "{slot}다른 캐릭터({})에 등록된 이미지입니다. 인물 영역을 지정하면 레퍼런스로 쓸 수 있습니다.",
        names.join(", ")
    )))
}
