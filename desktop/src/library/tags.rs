//! Read-only counterpart of auto_tags.rs and autoTagModel.ts.
use super::{gallery_eligibility, local_root, open, CATALOG_ERROR};
use std::path::Path;

pub const DICTIONARY: &str = include_str!("../../../_tools/app/src/autotags/dictionaryData.json");

#[derive(Clone)]
pub struct Tag {
    pub key: String,
    pub label: String,
    /// Display group in the PC dictionary, not the model's category.
    pub category: String,
    /// A manual addition without a model prediction and a vocabulary entry use -1.
    pub score: f64,
    pub guessed: bool,
}

// Scope both branches by the indexed column before testing visibility. Only
// the column and parameter numbers come from Rust. All values are bound.
fn visible(scope: &str, dictionary: &str) -> String {
    format!(
        "SELECT e.asset_id,e.tag,e.score,e.added,v.category
         FROM (
             SELECT t.asset_id,t.tag,t.score,0 AS added FROM asset_auto_tags t
             WHERE t.{scope} AND NOT EXISTS (
                 SELECT 1 FROM asset_auto_tag_edits edit
                 WHERE edit.asset_id=t.asset_id AND edit.tag=t.tag
             )
             UNION ALL
             SELECT t.asset_id,t.tag,m.score,1 FROM asset_auto_tag_edits t
             LEFT JOIN asset_auto_tags m ON m.asset_id=t.asset_id AND m.tag=t.tag
             WHERE t.{scope} AND t.state='added'
         ) e LEFT JOIN auto_tag_vocabulary v ON v.tag=e.tag
         WHERE coalesce(v.category,'general') NOT IN ('rating','meta','artist')
           AND e.tag NOT IN (SELECT value FROM json_each({dictionary},'$.hidden'))
           AND (v.category IS NOT 'character' OR e.added OR (
               e.score>=0.85
               AND NOT EXISTS (SELECT 1 FROM character_relations WHERE asset_id=e.asset_id)
               AND NOT EXISTS (SELECT 1 FROM character_references WHERE asset_id=e.asset_id)
               AND e.asset_id NOT IN (SELECT asset_id FROM character_learned_references)
           ))"
    )
}

pub fn filter(index: usize) -> String {
    // The uncorrelated set is computed once per page, not once per asset.
    let matches = visible(&format!("tag=?{}", 12 + index), "?11");
    format!("asset.id IN (SELECT asset_id FROM ({matches}))")
}

const LABELS: &str = "labels AS MATERIALIZED (
    SELECT g.key AS section,l.key AS tag,l.value AS label
    FROM json_each(?1,'$.groups') g, json_each(g.value) l
)";

const COLUMNS: &str = "t.tag,coalesce(l.label,replace(t.tag,'_',' ')),
    CASE WHEN t.category='character' THEN 'character' ELSE coalesce(l.section,'etc') END,
    t.score,t.added";

fn read_tag(row: &rusqlite::Row<'_>) -> rusqlite::Result<Tag> {
    let category: String = row.get(2)?;
    let mut label: String = row.get(1)?;
    if category == "character" {
        // Keep qualifiers visible so names shared by different series stay distinct.
        let mut initial = true;
        label = label
            .chars()
            .map(|ch| {
                let displayed = if initial { ch.to_ascii_uppercase() } else { ch };
                initial = ch == ' ' || ch == '(';
                displayed
            })
            .collect();
    }
    Ok(Tag {
        key: row.get(0)?,
        label,
        guessed: category == "character" && !row.get::<_, bool>(4)?,
        category,
        score: row.get::<_, Option<f64>>(3)?.unwrap_or(-1.0),
    })
}

pub fn vocabulary(root: &Path, safe_only: bool) -> Result<Vec<(Tag, i32)>, String> {
    vocabulary_for(root, safe_only, false)
}

#[cfg(feature = "home-account")]
pub(crate) fn editing_vocabulary(root: &Path, safe_only: bool) -> Result<Vec<(Tag, i32)>, String> {
    // In safe mode keep suggestions confined to the same scope as Ctrl+Q.
    vocabulary_for(root, safe_only, !safe_only)
}

fn vocabulary_for(
    root: &Path,
    safe_only: bool,
    include_unused: bool,
) -> Result<Vec<(Tag, i32)>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let eligible = gallery_eligibility(safe_only);
    let matches = visible("asset_id IN eligible", "?1");
    // An imported tag can be added even before its first prediction.
    let unused = if include_unused {
        " UNION ALL SELECT v.tag,v.category,NULL,1,0 FROM auto_tag_vocabulary v
          WHERE v.category NOT IN ('rating','meta','artist')
            AND v.tag NOT IN (SELECT value FROM json_each(?1,'$.hidden'))
            AND NOT EXISTS (SELECT 1 FROM counts c WHERE c.tag=v.tag)"
    } else {
        ""
    };
    // Materialize eligible IDs once. Group exact keys before attaching labels,
    // so two tags with the same translation never merge.
    let sql = format!(
        "WITH eligible(id) AS MATERIALIZED (
             SELECT asset.id FROM assets asset WHERE {eligible}
         ), {LABELS}, counts AS (
             SELECT tag,category,NULL AS score,max(added) AS added,count(*) AS n
             FROM ({matches}) GROUP BY tag
         )
         SELECT {COLUMNS},t.n FROM (SELECT * FROM counts{unused}) t LEFT JOIN labels l ON l.tag=t.tag
         ORDER BY t.n DESC,t.tag"
    );
    let mut stmt = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = stmt
        .query_map([DICTIONARY], |row| Ok((read_tag(row)?, row.get(5)?)))
        .map_err(|_| CATALOG_ERROR)?;
    rows.collect::<Result<_, _>>()
        .map_err(|_| CATALOG_ERROR.into())
}

pub fn tags(root: &Path, id: &str, safe_only: bool) -> Result<Vec<Tag>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let eligible = super::listing_eligibility(safe_only);
    let matches = visible("asset_id=?2", "?1");
    let sql = format!(
        "WITH {LABELS}
         SELECT {COLUMNS}
         FROM ({matches}) t LEFT JOIN labels l ON l.tag=t.tag
         WHERE EXISTS (SELECT 1 FROM assets asset WHERE asset.id=?2 AND {eligible})
         ORDER BY CASE WHEN t.category='character' THEN 0 ELSE
                      CASE l.section WHEN 'body' THEN 1 WHEN 'wear' THEN 2
                         WHEN 'pose' THEN 3 WHEN 'sex' THEN 4 WHEN 'scene' THEN 5 ELSE 6 END END,
                  t.category IS 'character' AND t.added,
                  t.tag IN ('1girl','1boy','1other','solo','solo_focus','looking_at_viewer',
                      'simple_background','white_background','grey_background','gradient_background',
                      'upper_body','cowboy_shot','full_body','portrait','blush','smile','closed_mouth',
                      'open_mouth','parted_lips','standing','long_hair','breasts','short_hair',
                      'holding','teeth','border'),
                  t.score IS NULL DESC,t.score DESC,t.tag"
    );
    let mut stmt = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = stmt
        .query_map([DICTIONARY, id], read_tag)
        .map_err(|_| CATALOG_ERROR)?;
    rows.collect::<Result<_, _>>()
        .map_err(|_| CATALOG_ERROR.into())
}

/// Searchable traits from the displayed portrait, respecting manual tag edits.
pub(super) fn appearance(
    db: &rusqlite::Connection,
    entries: &mut [super::SeriesEntry],
) -> rusqlite::Result<()> {
    let ids: Vec<_> = entries
        .iter()
        .filter(|e| !e.is_group && !e.extras)
        .filter_map(|e| e.covers.first().map(|c| &c.id))
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let source = visible("asset_id IN (SELECT value FROM json_each(?1))", "?2");
    let mut q = db.prepare(&format!("SELECT asset_id,tag FROM ({source})"))?;
    let mut tags = std::collections::HashMap::<String, String>::new();
    let mut rows = q.query((serde_json::to_string(&ids).unwrap_or_default(), DICTIONARY))?;
    while let Some(row) = rows.next()? {
        let word = match row.get::<_, String>(1)?.as_str() {
            "black_hair" => "흑발",
            "white_hair" => "백발",
            "blonde_hair" => "금발",
            "silver_hair" => "은발",
            "brown_hair" => "갈색",
            "pink_hair" => "분홍",
            "red_hair" => "빨강",
            "blue_hair" => "파랑",
            "green_hair" => "초록",
            "purple_hair" => "보라",
            "short_hair" => "단발",
            "long_hair" => "긴머리",
            "twintails" => "양갈래",
            "hat" => "모자",
            "glasses" => "안경",
            "scarf" => "목도리",
            "headphones" => "헤드폰",
            _ => continue,
        };
        tags.entry(row.get(0)?).or_default().push_str(word);
    }
    for entry in entries {
        if let Some(words) = entry.covers.first().and_then(|c| tags.get(&c.id)) {
            entry.appearance.clone_from(words);
        }
    }
    Ok(())
}
