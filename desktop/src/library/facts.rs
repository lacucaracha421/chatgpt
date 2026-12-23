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
    pub characters: Vec<Person>,
    pub class_series: String,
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
    result.class_asset = id.to_owned();
    if !safe_only {
        result.characters =
            linked_people(&tx, &root, &[id.to_owned()], series, filter, &mut result)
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

#[derive(Default)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub place: String,
    pub extras: bool,
    pub reference: bool,
    pub estimates: i32,
    pub cover: Option<super::Item>,
}

pub fn common_people(root: &Path, ids: &[String], series: &str) -> Result<Vec<Person>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let tx = conn.unchecked_transaction().map_err(|_| CATALOG_ERROR)?;
    linked_people(&tx, &root, ids, series, "", &mut Facts::default())
        .map_err(|_| CATALOG_ERROR.into())
}

// One placement projection per relevant series, even for a multi-selection.
// Only offer a replacement if the source exists on every selected picture.
fn linked_people(
    db: &rusqlite::Connection,
    root: &Path,
    ids: &[String],
    series: &str,
    filter: &str,
    facts: &mut Facts,
) -> rusqlite::Result<Vec<Person>> {
    use rusqlite::OptionalExtension;
    use std::collections::{HashMap, HashSet};
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let json = serde_json::to_string(ids).unwrap();
    let mut links: HashMap<String, HashSet<String>> = HashMap::new();
    let mut refs = HashSet::new();
    let mut guesses = HashMap::<String, i32>::new();
    let mut q=db.prepare("WITH sel AS (SELECT value FROM json_each(?1))
        SELECT target_id,asset_id,0 FROM character_relations WHERE asset_id IN sel
        UNION ALL SELECT target_id,asset_id,1 FROM character_references WHERE asset_id IN sel
        UNION ALL SELECT target_id,asset_id,1 FROM character_learned_references WHERE asset_id IN sel")?;
    let mut rows = q.query([&json])?;
    while let Some(row) = rows.next()? {
        let target: String = row.get(0)?;
        if row.get::<_, bool>(2)? {
            refs.insert(target.clone());
        }
        links.entry(target).or_default().insert(row.get(1)?);
    }
    #[cfg(feature = "home-account")]
    {
        let mut owners=db.prepare("WITH RECURSIVE path(id) AS (
            SELECT classification_id FROM asset_classifications WHERE asset_id IN (SELECT value FROM json_each(?1))
            UNION SELECT e.parent_id FROM classification_entries e JOIN path p ON e.id=p.id
            )
            SELECT classification_id FROM character_series WHERE classification_id IN path OR classification_id=?2
            ORDER BY classification_id=?2 DESC,classification_id")?;
        let wanted: HashSet<_> = ids.iter().collect();
        for owner in owners.query_map([&json, series], |r| r.get::<_, String>(0))? {
            let owner = owner?;
            let single = (ids.len() == 1).then_some(ids[0].as_str());
            for mut p in app_lib::library::character_triage::placements(db, root, &owner, single)? {
                if !wanted.contains(&p.asset) {
                    continue;
                }
                if filter != "confirmed" {
                    if p.state == "estimated" && !p.target.is_empty() {
                        p.estimates.push((p.target.clone(), p.name.clone()));
                    }
                    p.focus_estimate(filter.strip_prefix("target:"));
                    for (key, _) in &p.estimates {
                        if links
                            .entry(key.clone())
                            .or_default()
                            .insert(p.asset.clone())
                        {
                            *guesses.entry(key.clone()).or_default() += 1;
                        }
                    }
                }
                if ids.len() == 1
                    && (facts.class_series.is_empty()
                        || (series.is_empty()
                            && facts.class_state != "estimated"
                            && p.state == "estimated"))
                {
                    facts.class_series = owner.clone();
                    facts.class_state = p.state;
                    facts.class_name = p.name;
                    facts.class_target = p.target;
                    facts.class_hash = p.hash;
                    facts.class_asset = p.asset;
                    facts.can_clear = p.can_clear;
                }
            }
        }
    }
    let mut details=db.prepare("SELECT t.display_name,t.role='extras',s.id,s.name,coalesce(g.name,''),coalesce(t.thumbnail_asset_id,
            (SELECT asset_id FROM character_references WHERE target_id=t.id ORDER BY slot LIMIT 1),
            (SELECT asset_id FROM character_relations WHERE target_id=t.id LIMIT 1))
        FROM character_targets t JOIN classification_entries s ON s.id=t.series_classification_id
        LEFT JOIN character_group_members m ON m.target_id=t.id
        LEFT JOIN character_groups g ON g.id=coalesce(t.extras_group_id,m.group_id) WHERE t.id=?1")?;
    let mut art = db.prepare(&format!(
        "SELECT {} FROM assets asset WHERE asset.id=?1 AND {}",
        super::item_columns(),
        gallery_eligibility(false)
    ))?;
    let mut people = Vec::new();
    for (id, set) in links {
        if set.len() != ids.len() {
            continue;
        }
        let Some((mut p, asset)) = details
            .query_row([&id], |r| {
                let extras = r.get::<_, bool>(1)?;
                let group: String = r.get(4)?;
                let title: String = r.get(3)?;
                let name = if !extras {
                    r.get(0)?
                } else if group.is_empty() {
                    title.clone()
                } else {
                    group.clone()
                };
                let place = if group.is_empty() || extras {
                    title
                } else {
                    format!("{title} › {group}")
                };
                Ok((
                    Person {
                        id: id.clone(),
                        name,
                        owner: r.get(2)?,
                        place,
                        extras,
                        reference: refs.contains(&id),
                        estimates: guesses.get(&id).copied().unwrap_or_default(),
                        cover: None,
                    },
                    r.get::<_, Option<String>>(5)?,
                ))
            })
            .optional()?
        else {
            continue;
        };
        if let Some(cover) = asset {
            p.cover = art
                .query_row([cover], |r| super::read_item(root, r))
                .optional()?;
        }
        people.push(p);
    }
    people.sort_by_key(|p| (p.extras, p.estimates == 0, p.name.clone(), p.id.clone()));
    Ok(people)
}
