//! Additional inspector fields for the selected, still eligible asset only.
use super::{gallery_eligibility, local_root, open, CATALOG_ERROR};
use std::path::Path;

#[derive(Default)]
pub struct Facts {
    pub class_state: String,
    pub class_name: String,
    pub class_target: String,
    pub class_hash: String,
    pub class_asset: String,
    pub can_clear: bool,
    pub source: String,
    pub creator: [String; 3],
    pub works: Vec<(String, String, String, String)>,
    pub suggestion: Option<Suggestion>,
    pub folders: Vec<(String, String, String)>,
    pub characters: Vec<(String, String, bool, bool)>,
    pub artist_id: String,
    pub artist_name: String,
    pub handle: String,
    pub artist_count: i32,
}

pub struct Suggestion {
    pub artist: String,
    pub label: String,
    pub score: String,
    pub runner: String,
    pub references: Vec<super::Item>,
}

// Only read an existing ranking. Opening a dock cannot start a ranking job.
// Recheck the scope, dismissals and each reference against the live catalog.
fn suggestion(
    root: &Path,
    tx: &rusqlite::Connection,
    id: &str,
    eligible: &str,
) -> Option<Suggestion> {
    tx.query_row("SELECT 1 FROM asset_artist_scope WHERE asset_id=?1 AND scope_ref IN ('unknown:none','unknown:source')", [id], |_|Ok(())).ok()?;
    let (cache, _guards) =
        super::open_database(&root.join(".cache/artist-style/features.sqlite")).ok()?;
    let (artist, score, runner) = cache
        .query_row(
            "SELECT artist_id,score,runner_up_artist FROM suggestions WHERE asset_id=?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, f32>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .ok()?;
    let candidate = |key: &str| {
        tx.query_row(&format!("SELECT COALESCE(NULLIF(a.display_name,''),NULLIF(asset.creator_name,''),asset.creator_handle,asset.creator_url)
          FROM asset_artist_scope s JOIN assets asset ON asset.id=s.asset_id
          LEFT JOIN artists a ON s.scope_ref='artist:'||a.id
          WHERE s.scope_ref=?1 AND coalesce(a.hidden,0)=0 AND coalesce(a.reposter,0)=0
            AND NOT EXISTS (SELECT 1 FROM artist_style_dismissals d LEFT JOIN artist_members m ON m.creator_key=d.artist_id
                WHERE d.asset_id=?2 AND coalesce('artist:'||m.artist_id,d.artist_id)=?1) AND {eligible}
          ORDER BY asset.collected_at DESC,asset.id DESC LIMIT 1"),[key,id], |r|r.get::<_,String>(0)).ok()
    };
    let label = candidate(&artist)?;
    let runner = runner.as_deref().and_then(candidate).unwrap_or_default();
    let mut stmt = cache.prepare("SELECT reference_asset_id FROM suggestion_references WHERE asset_id=?1 ORDER BY score DESC,reference_asset_id LIMIT 3").ok()?;
    let refs = stmt.query_map([id], |r| r.get::<_, String>(0)).ok()?;
    let sql = format!(
        "SELECT {} FROM assets asset JOIN asset_artist_scope s ON s.asset_id=asset.id
      WHERE asset.id=?1 AND s.scope_ref=?2 AND {eligible}",
        super::item_columns()
    );
    let references = refs
        .flatten()
        .filter_map(|key| {
            tx.query_row(&sql, [&key, &artist], |r| super::read_item(root, r))
                .ok()
        })
        .collect();
    Some(Suggestion {
        artist,
        label,
        score: format!("{score:.2}"),
        runner,
        references,
    })
}

fn linked_works(
    tx: &rusqlite::Connection,
    id: &str,
) -> rusqlite::Result<Vec<(String, String, String, String)>> {
    let mut stmt=tx.prepare("SELECT c.id,c.name,substr(coalesce(c.overview,''),1,240),
       CASE c.type WHEN 'movie' THEN '영화' WHEN 'manga' THEN '만화' ELSE '게임' END ||
       CASE WHEN c.type='game' THEN coalesce(' · 제작사 '||coalesce(nullif(c.developer,''),nullif(c.author,'')),'') ||
          coalesce(' · 외부 점수 '||c.external_score,'') || coalesce(' · 내 별점 '||c.my_score,'')
         ELSE CASE WHEN c.type='movie' THEN coalesce(' · 감독 '||nullif(c.director,''),'')
              ELSE coalesce(' · 작가 '||nullif(c.author,''),'') END || coalesce(' · '||c.year||'년','') END
       FROM collection_assets l JOIN collections c ON c.id=l.collection_id
       WHERE l.asset_id=?1 AND c.type IN ('manga','game','movie') AND c.legacy_kind IS NOT 'gacha' ORDER BY c.name,c.id")?;
    let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    rows.collect()
}

pub(super) fn source_url(value: &str) -> String {
    let value = value.trim();
    let Some((scheme, rest)) = value.split_once("://") else {
        return String::new();
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        && !host.is_empty()
        && !host.contains('@')
        && !value.contains('\\')
        && !value.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        value.to_owned()
    } else {
        String::new()
    }
}

pub fn facts(
    root: &Path,
    id: &str,
    safe_only: bool,
    series: &str,
    filter: &str,
) -> Result<Facts, String> {
    let root = local_root(root)?;
    let (mut conn, _guards) = open(&root)?;
    // Read the selection and its artist from the same snapshot, even if the
    // main app changes an asset's status or artist while the panel is opening.
    let tx = conn.transaction().map_err(|_| CATALOG_ERROR)?;
    // An unfinished poster must not hide the selected video's metadata.
    let selected = super::listing_eligibility(safe_only);
    let sql = format!(
        "SELECT asset.source_url,
            (SELECT s.scope_ref FROM asset_artist_scope s
             LEFT JOIN artists a ON s.scope_ref GLOB 'artist:*' AND a.id=substr(s.scope_ref,8)
             WHERE s.asset_id=?1 AND s.scope_ref NOT GLOB 'unknown:*'
               AND coalesce(a.hidden,0)=0 AND coalesce(a.reposter,0)=0),
            coalesce(asset.creator_name,''),coalesce(asset.creator_handle,''),coalesce(asset.creator_url,'')
        FROM assets asset WHERE asset.id=?1 AND {selected}"
    );
    let mut result = tx
        .query_row(&sql, [id], |row| {
            Ok(Facts {
                source: source_url(&row.get::<_, Option<String>>(0)?.unwrap_or_default()),
                artist_id: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                creator: [row.get(2)?, row.get(3)?, row.get(4)?],
                ..Facts::default()
            })
        })
        .map_err(|_| CATALOG_ERROR)?;
    // Retain the exact folder key alongside each breadcrumb. Names may repeat
    // across parents or contain the separator used for display.
    result.folders = tx
        .prepare(
            "WITH RECURSIVE paths(id,name,path) AS (
            SELECT id,name,name FROM classification_entries WHERE parent_id IS NULL
            UNION ALL
            SELECT child.id,child.name,parent.path || ' › ' || child.name
            FROM classification_entries child JOIN paths parent ON child.parent_id=parent.id
        )
        SELECT p.id,p.name,p.path
        FROM asset_classifications link JOIN paths p ON p.id=link.classification_id
        WHERE link.asset_id=?1 ORDER BY p.name COLLATE NOCASE,p.id",
        )
        .and_then(|mut query| {
            query
                .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<rusqlite::Result<_>>()
        })
        .map_err(|_| CATALOG_ERROR)?;
    if !safe_only {
        // Outside a series the inspector still shows the stored links. The
        // series-specific projection below is only needed for estimates.
        if !series.is_empty() {
            #[cfg(feature = "home-account")]
            if let Some(mut p) =
                app_lib::library::character_triage::placements(&tx, &root, series, Some(id))
                    .map_err(|_| CATALOG_ERROR)?
                    .pop()
            {
                if filter != "confirmed" {
                    p.focus_estimate(filter.strip_prefix("target:"));
                }
                result.class_state = p.state;
                result.class_name = if p.count > 1 {
                    format!("{} 외 {}명", p.name, p.count - 1)
                } else {
                    p.name
                };
                result.class_target = p.target;
                result.class_hash = p.hash;
                result.class_asset = p.asset;
                result.can_clear = p.can_clear;
            }
        }
        result.characters = tx
            .prepare(
                "WITH links(id,reference) AS (
                SELECT target_id,0 FROM character_relations WHERE asset_id=?1
                UNION ALL SELECT target_id,1 FROM character_references WHERE asset_id=?1
                UNION ALL SELECT target_id,1 FROM character_learned_references WHERE asset_id=?1
             )
             SELECT t.id,CASE WHEN t.role='extras' THEN COALESCE(g.name,s.name,'기타')
                    ELSE t.display_name END,t.role='extras',MAX(l.reference)
             FROM links l JOIN character_targets t ON t.id=l.id
             LEFT JOIN character_groups g ON g.id=t.extras_group_id
             LEFT JOIN classification_entries s ON s.id=t.series_classification_id
             WHERE (?2='' OR t.series_classification_id=?2) GROUP BY t.id
             ORDER BY t.role='extras',t.display_name,t.id",
            )
            .and_then(|mut q| {
                q.query_map([id, series], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })?
                .collect::<rusqlite::Result<_>>()
            })
            .map_err(|_| CATALOG_ERROR)?;
    }
    result.works = linked_works(&tx, id).unwrap_or_default();
    let eligible = gallery_eligibility(safe_only);
    if result.artist_id.is_empty() {
        result.suggestion = suggestion(&root, &tx, id, &eligible);
        return Ok(result);
    }

    // An assigned work counts, but the original uploader cannot supply
    // the assigned artist's name or account. Match the overview's tie order.
    let sql = format!(
        "WITH works AS MATERIALIZED (
            SELECT asset.id,asset.collected_at,nullif(trim(asset.creator_name),'') AS name,
                   coalesce(asset.creator_handle,asset.creator_url) AS account,
                   ?1=coalesce('artist:' || m.artist_id,asset.creator_handle,asset.creator_url) AS own
            FROM asset_artist_scope s CROSS JOIN assets asset ON asset.id=s.asset_id
            LEFT JOIN artist_members m ON m.creator_key=coalesce(asset.creator_handle,asset.creator_url)
            WHERE s.scope_ref=?1 AND {eligible}
        )
        SELECT count(*),
            coalesce((SELECT display_name FROM artists WHERE ?1 GLOB 'artist:*' AND id=substr(?1,8)),
                     (SELECT name FROM (
                         SELECT name,row_number() OVER (ORDER BY collected_at DESC,id DESC) AS pos
                         FROM works WHERE own AND name IS NOT NULL
                     ) GROUP BY name ORDER BY count(*) DESC,min(pos) LIMIT 1)),
            (SELECT account FROM works WHERE own
             GROUP BY account ORDER BY count(*) DESC,account DESC LIMIT 1)
        FROM works"
    );
    (result.artist_count, result.artist_name, result.handle) = tx
        .query_row(&sql, [&result.artist_id], |row| {
            Ok((
                row.get(0)?,
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            ))
        })
        .map_err(|_| CATALOG_ERROR)?;
    Ok(result)
}
