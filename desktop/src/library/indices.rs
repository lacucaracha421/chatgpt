use super::{
    flatten, listing_columns, listing_eligibility, local_root, open, read_item, Group, Query,
    CATALOG_ERROR,
};
use std::{collections::HashMap, path::Path};

// Keep the scope in SQL, ahead of the page boundary. As in library/query.rs,
// an old bare creator key still opens the artist it has since merged into.
pub(super) fn scope(q: &Query) -> Result<&'static str, &'static str> {
    match q.area {
        0 => Ok("?10=''"),
        1 if !q.group_id.is_empty() => Ok(
            "asset.id IN (SELECT asset_id FROM asset_artist_scope WHERE scope_ref IN
               (?10, (SELECT 'artist:' || artist_id FROM artist_members WHERE creator_key=?10)))",
        ),
        2 if !q.group_id.is_empty() => Ok("asset.id IN (
              WITH RECURSIVE descendants(id) AS (
                SELECT ?10 UNION SELECT a.id FROM albums a
                JOIN descendants d ON a.parent_id=d.id WHERE NOT ?9
              ) SELECT asset_id FROM asset_albums WHERE album_id IN descendants
            )"),
        4 if !q.group_id.is_empty() => Ok("date(asset.collected_at,'localtime')=?10"),
        3 => Ok(
            "?10='' AND NOT EXISTS (SELECT 1 FROM asset_classifications WHERE asset_id=asset.id)",
        ),
        _ => Err(CATALOG_ERROR),
    }
}

fn album_memberships(eligible: &str) -> String {
    // UNION counts an asset only once when linked to siblings or an ancestor.
    format!(
        "memberships(album_id,asset_id,collected_at) AS (
            SELECT link.album_id,asset.id,asset.collected_at
            FROM asset_albums AS link CROSS JOIN assets AS asset ON asset.id=link.asset_id
            WHERE {eligible}
            UNION
            SELECT a.parent_id,m.asset_id,m.collected_at
            FROM memberships m JOIN albums a ON a.id=m.album_id WHERE a.parent_id IS NOT NULL
        )"
    )
}

fn albums(safe_only: bool) -> String {
    let eligible = listing_eligibility(safe_only);
    let columns = listing_columns();
    let scope = album_memberships(&eligible);
    format!(
        "WITH RECURSIVE {scope}, ranked AS (
            SELECT album_id,asset_id,count(*) OVER (PARTITION BY album_id) AS total,
                   row_number() OVER (PARTITION BY album_id ORDER BY collected_at DESC,asset_id DESC) AS pos
            FROM memberships
        )
        SELECT {columns}, a.id AS group_id,a.name AS label,parent.name AS subtitle,
               a.parent_id AS parent_id,coalesce(r.total,0) AS total,
               coalesce(a.icon_key,'') AS icon_key,coalesce(a.color_key,'') AS color_key
        FROM albums a LEFT JOIN ranked r ON a.id=r.album_id AND r.pos<=4
        LEFT JOIN albums parent ON parent.id=a.parent_id
        LEFT JOIN assets AS asset ON asset.id=r.asset_id
        WHERE NOT {safe_only} OR r.pos IS NOT NULL ORDER BY a.parent_id,a.name COLLATE NOCASE,a.id,r.pos"
    )
}

fn artist_scopes(eligible: &str, include_managed: bool) -> String {
    // Match migration 0111 for known creators. Build the excluded ID set once:
    // the bundled SQLite otherwise rescans the view's exclusions for every asset.
    // Opening a specific artist still uses the shipping view directly.
    // An assignment to a different creator contributes art but never a name
    // or account. Only eligible rows participate in choosing the display label.
    format!(
        "excluded(id) AS (
            SELECT classification_id FROM artist_excluded_classifications
            UNION SELECT child.id FROM classification_entries AS child
            JOIN excluded ON child.parent_id=excluded.id
        ), assigned AS (
            SELECT asset.id AS asset_id, coalesce('artist:' || assignment.artist_id,
                'artist:' || member.artist_id, asset.creator_handle, asset.creator_url) AS scope_ref
            FROM assets asset
            LEFT JOIN asset_artist_assignments assignment ON assignment.asset_id=asset.id
            LEFT JOIN artist_members member ON member.creator_key=coalesce(asset.creator_handle,asset.creator_url)
            WHERE asset.id NOT IN (SELECT link.asset_id FROM asset_classifications link
                JOIN excluded ON excluded.id=link.classification_id WHERE link.asset_id IS NOT NULL)
        ), scoped AS (
            SELECT asset.id,asset.collected_at,s.scope_ref,
                   nullif(trim(asset.creator_name),'') AS source_name,
                   coalesce(asset.creator_handle,asset.creator_url) AS source_key,
                   s.scope_ref=coalesce('artist:' || m.artist_id,asset.creator_handle,asset.creator_url) AS own,
                   a.display_name,coalesce(a.pinned,0) AS pinned
            FROM assets AS asset JOIN assigned s ON s.asset_id=asset.id
            LEFT JOIN artists a ON s.scope_ref GLOB 'artist:*' AND a.id=substr(s.scope_ref,8)
            LEFT JOIN artist_members m ON m.creator_key=coalesce(asset.creator_handle,asset.creator_url)
            WHERE s.scope_ref<>'' AND s.scope_ref NOT GLOB 'unknown:*'
              AND ({include_managed} OR (coalesce(a.hidden,0)=0 AND coalesce(a.reposter,0)=0))
              AND {eligible}
        )"
    )
}

fn artists(safe_only: bool, include_managed: bool) -> String {
    let eligible = listing_eligibility(safe_only);
    let columns = listing_columns();
    let scope = artist_scopes(&eligible, include_managed);
    format!(
        "WITH RECURSIVE {scope}, ranked AS (
            SELECT *,row_number() OVER (PARTITION BY scope_ref ORDER BY collected_at DESC,id DESC) AS pos,
                   count(*) OVER (PARTITION BY scope_ref) AS total,
                   min(collected_at) OVER (PARTITION BY scope_ref) AS earliest,
                   max(collected_at) OVER (PARTITION BY scope_ref) AS latest
            FROM scoped
        ), names AS (
            SELECT scope_ref,source_name,row_number() OVER (
                PARTITION BY scope_ref ORDER BY count(*) DESC,min(pos)) AS choice
            FROM ranked WHERE own AND source_name IS NOT NULL GROUP BY scope_ref,source_name
        ), accounts AS (
            SELECT scope_ref,source_key,row_number() OVER (
                PARTITION BY scope_ref ORDER BY count(*) DESC,source_key DESC) AS choice
            FROM ranked WHERE own GROUP BY scope_ref,source_key
        ), aliases AS (
            SELECT scope_ref,json_group_array(value) AS alternate FROM (
                SELECT scope_ref,source_name AS value FROM names
                UNION SELECT scope_ref,source_key FROM accounts WHERE source_key IS NOT NULL
            ) GROUP BY scope_ref
        )
        SELECT {columns},r.scope_ref AS group_id,coalesce(r.display_name,n.source_name) AS label,
               k.source_key AS subtitle,a.alternate AS aliases,r.total AS total,
               strftime('%Y.%m.%d',r.earliest,'localtime') AS first_saved,
               strftime('%Y.%m.%d',r.latest,'localtime') AS last_saved
        FROM ranked r JOIN assets AS asset ON asset.id=r.id
        LEFT JOIN names n ON n.scope_ref=r.scope_ref AND n.choice=1
        LEFT JOIN accounts k ON k.scope_ref=r.scope_ref AND k.choice=1
        LEFT JOIN aliases a ON a.scope_ref=r.scope_ref
        WHERE r.pos<=4 ORDER BY r.pinned DESC,r.latest DESC,r.scope_ref,r.pos"
    )
}

// Count the same eligible destinations as the overview queries, without
// ranking covers, resolving display labels or walking individual pages.
pub fn sidebar_counts(root: &Path, safe_only: bool) -> Result<[i32; 4], &'static str> {
    let root = local_root(root).map_err(|_| CATALOG_ERROR)?;
    let (conn, _guards) = open(&root)?;
    let eligible = listing_eligibility(safe_only);
    let filter = "asset.id IN (SELECT id FROM eligible)";
    let memberships = album_memberships(filter);
    let scopes = artist_scopes(filter, false);
    let sql = format!(
        "WITH RECURSIVE eligible(id) AS MATERIALIZED (
             SELECT asset.id FROM assets asset WHERE {eligible}
         ), {memberships}, {scopes}
         SELECT count(*),
             (SELECT count(DISTINCT scope_ref) FROM scoped),
             (SELECT count(*) FROM albums WHERE NOT {safe_only} OR id IN (SELECT album_id FROM memberships)),
             count(*) FILTER (WHERE NOT EXISTS (
                 SELECT 1 FROM asset_classifications link WHERE link.asset_id=eligible.id
             ))
         FROM eligible"
    );
    conn.query_row(&sql, [], |r| {
        Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?])
    })
    .map_err(|_| CATALOG_ERROR)
}

fn account_label(key: &str) -> &str {
    key.strip_prefix("https://")
        .or_else(|| key.strip_prefix("http://"))
        .and_then(|url| url.split(['?', '#']).next()?.split_once('/'))
        .and_then(|(_, path)| path.rsplit('/').find(|part| !part.is_empty()))
        .unwrap_or(key)
}

pub fn groups(root: &Path, area: i32, safe_only: bool) -> Result<Vec<Group>, String> {
    read_groups(root, area, safe_only, false)
}

// Only the artist management screen can opt into hidden and reposting
// accounts. Keep ordinary search and sidebar counts scoped to visible artists.
pub fn artist_groups(root: &Path) -> Result<Vec<Group>, String> {
    read_groups(root, 1, false, true)
}

fn read_groups(
    root: &Path,
    area: i32,
    safe_only: bool,
    include_managed: bool,
) -> Result<Vec<Group>, String> {
    let sql = match area {
        1 => artists(safe_only, include_managed),
        2 => albums(safe_only),
        _ => return Err(CATALOG_ERROR.into()),
    };
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let mut stmt = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let mut rows = stmt.query([]).map_err(|_| CATALOG_ERROR)?;
    let mut artists = Vec::<Group>::new();
    let mut albums = HashMap::<String, Vec<Group>>::new();
    while let Some(row) = rows.next().map_err(|_| CATALOG_ERROR)? {
        let bucket = if area == 2 {
            let parent: Option<String> = row.get("parent_id").map_err(|_| CATALOG_ERROR)?;
            albums.entry(parent.unwrap_or_default()).or_default()
        } else {
            &mut artists
        };
        let id: String = row.get("group_id").map_err(|_| CATALOG_ERROR)?;
        if bucket.last().is_none_or(|group| group.id != id) {
            let label: Option<String> = row.get("label").map_err(|_| CATALOG_ERROR)?;
            let subtitle: Option<String> = row.get("subtitle").map_err(|_| CATALOG_ERROR)?;
            let mut subtitle = subtitle.unwrap_or_default();
            if area == 1 {
                subtitle = account_label(&subtitle).to_owned();
            }
            let name = label.unwrap_or_else(|| {
                if subtitle.is_empty() {
                    id.clone()
                } else {
                    subtitle.clone()
                }
            });
            if name == subtitle {
                subtitle.clear();
            }
            let saved = |field: &str| {
                if area == 1 {
                    row.get::<_, String>(field).map_err(|_| CATALOG_ERROR)
                } else {
                    Ok(String::new())
                }
            };
            let appearance = |field: &str| {
                if area == 2 {
                    row.get::<_, String>(field).map_err(|_| CATALOG_ERROR)
                } else {
                    Ok(String::new())
                }
            };
            let mut aliases = Vec::new();
            if area == 1 {
                let data: Option<String> = row.get("aliases").map_err(|_| CATALOG_ERROR)?;
                if let Some(data) = data {
                    for alias in
                        serde_json::from_str::<Vec<String>>(&data).map_err(|_| CATALOG_ERROR)?
                    {
                        let label = account_label(&alias);
                        if !label.is_empty() && label != name {
                            aliases.push(label.to_owned());
                        }
                    }
                }
            }
            bucket.push(Group {
                aliases,
                icon_key: appearance("icon_key")?,
                color_key: appearance("color_key")?,
                first_saved: saved("first_saved")?,
                last_saved: saved("last_saved")?,
                id,
                name,
                subtitle,
                depth: 0,
                count: row.get("total").map_err(|_| CATALOG_ERROR)?,
                covers: Vec::new(),
            });
        }
        if area == 2 && bucket.last().is_some_and(|g| g.count == 0) {
            continue;
        }
        let cover = read_item(&root, row).map_err(|_| CATALOG_ERROR)?;
        if cover.preparation == 0 {
            bucket.last_mut().ok_or(CATALOG_ERROR)?.covers.push(cover);
        }
    }
    Ok(if area == 2 {
        flatten(albums, |row| &row.id, |row, depth| row.depth = depth)
    } else {
        artists
    })
}
