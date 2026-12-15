//! Additional inspector fields for the selected, still eligible asset only.
use super::{gallery_eligibility, local_root, open, CATALOG_ERROR};
use std::path::Path;

#[derive(Default)]
pub struct Facts {
    pub source: String,
    pub creator: [String; 3],
    pub folders: Vec<(String, String, String)>,
    pub artist_id: String,
    pub artist_name: String,
    pub handle: String,
    pub artist_count: i32,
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

pub fn facts(root: &Path, id: &str, safe_only: bool) -> Result<Facts, String> {
    let root = local_root(root)?;
    let (mut conn, _guards) = open(&root)?;
    // Read the selection and its artist from the same snapshot, even if the
    // main app changes an asset's status or artist while the panel is opening.
    let tx = conn.transaction().map_err(|_| CATALOG_ERROR)?;
    let eligible = gallery_eligibility(safe_only);
    let sql = format!(
        "SELECT asset.source_url,
            (SELECT s.scope_ref FROM asset_artist_scope s
             LEFT JOIN artists a ON s.scope_ref GLOB 'artist:*' AND a.id=substr(s.scope_ref,8)
             WHERE s.asset_id=?1 AND s.scope_ref NOT GLOB 'unknown:*'
               AND coalesce(a.hidden,0)=0 AND coalesce(a.reposter,0)=0),
            coalesce(asset.creator_name,''),coalesce(asset.creator_handle,''),coalesce(asset.creator_url,'')
        FROM assets asset WHERE asset.id=?1 AND {eligible}"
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
    if result.artist_id.is_empty() {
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
