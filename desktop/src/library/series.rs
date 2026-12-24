//! Read a registered series and its shelf without opening an editor. The same
//! membership predicates drive the strip counts and the paged gallery.
use super::{item_columns, local_root, open, read_item, Item, Query, CATALOG_ERROR};
use rusqlite::{Connection, OptionalExtension};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
pub struct Series {
    pub entries: Vec<SeriesEntry>,
    pub folders: Vec<String>,
    pub all: i32,
    pub confirmed: i32,
    pub estimated: i32,
    pub unclassified: i32,
    pub needs_review: i32,
    pub excluded: i32,
    pub extras: i32,
}

#[derive(Clone, Default)]
pub struct SeriesEntry {
    pub owner_id: String,
    pub owner_name: String,
    pub id: String,
    pub name: String,
    pub group_id: String,
    pub is_group: bool,
    pub group_revision: i64,
    pub extras: bool,
    pub enabled: bool,
    pub manual: bool,
    pub description: String,
    pub appearance: String,
    pub thumbnail_id: String,
    pub count: i32,
    pub covers: Vec<Item>,
    pub references: Vec<Item>,
}

// As in character_hub, accepted decisions extend into ancestor folders.
// Reference membership alone is restricted to the series subtree.
const BASE: &str = "WITH RECURSIVE folders(id) AS (
    SELECT classification_id FROM character_series WHERE classification_id=?1
    UNION SELECT e.id FROM classification_entries e JOIN folders f ON e.parent_id=f.id
), ancestors(id,parent_id) AS (
    SELECT id,parent_id FROM classification_entries WHERE id=?1
    UNION SELECT e.id,e.parent_id FROM classification_entries e JOIN ancestors a ON e.id=a.parent_id
), targets AS MATERIALIZED (
    SELECT t.id,t.role,coalesce(m.group_id,t.extras_group_id) AS group_id FROM character_targets t
    LEFT JOIN character_group_members m ON m.target_id=t.id
    WHERE t.series_classification_id=?1
";

const MEMBERS: &str = "), memberships(target_id,asset_id,accepted) AS (
    SELECT t.id,r.asset_id,1 FROM targets t CROSS JOIN character_relations r ON r.target_id=t.id
    UNION ALL SELECT t.id,r.asset_id,0 FROM targets t CROSS JOIN character_references r ON r.target_id=t.id
        WHERE r.asset_id IS NOT NULL
    UNION ALL SELECT t.id,r.asset_id,0 FROM targets t CROSS JOIN character_learned_references r ON r.target_id=t.id
), members AS (
    SELECT target_id,asset_id,max(accepted) AS accepted FROM memberships GROUP BY target_id,asset_id
), shown AS (
    SELECT m.target_id,m.asset_id,t.group_id FROM members m JOIN targets t ON t.id=m.target_id
    WHERE EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=m.asset_id AND ac.classification_id IN folders)
       OR (m.accepted=1 AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=m.asset_id AND ac.classification_id IN (SELECT id FROM ancestors)))
)";

#[derive(Debug, Default)]
pub(super) struct Class {
    state: String,
    estimates: Vec<(String, String)>,
}

impl Class {
    pub(super) fn mark(&self, filter: &str) -> String {
        let wanted = filter.strip_prefix("target:");
        if filter != "confirmed" {
            if let Some((_, name)) = self
                .estimates
                .iter()
                .find(|(id, _)| wanted.is_none_or(|t| t == id))
            {
                return format!("{name} 추정");
            }
        }
        match self.state.as_str() {
            "unclassified" => "미분류".into(),
            "extras" => "엑스트라".into(),
            _ => String::new(),
        }
    }
}

type Classes = HashMap<String, Class>;

// The shelf, filter tabs and continuation pages share one immutable
// classification pass. Reloading the shelf creates a new snapshot, so late
// reads from a previous navigation cannot repopulate the active one.
#[derive(Clone, Default, Debug)]
pub struct SeriesSnapshot(Arc<Mutex<Option<Arc<Classes>>>>);

impl SeriesSnapshot {
    pub(super) fn get(
        &self,
        db: &Connection,
        root: &Path,
        id: &str,
    ) -> rusqlite::Result<Arc<Classes>> {
        let mut snapshot = self.0.lock().unwrap();
        if let Some(ready) = snapshot.as_ref() {
            return Ok(ready.clone());
        }
        let ready = Arc::new(classes(db, root, id)?);
        *snapshot = Some(ready.clone());
        Ok(ready)
    }
}

fn classes(db: &Connection, root: &Path, id: &str) -> rusqlite::Result<Classes> {
    #[cfg(feature = "home-account")]
    return Ok(
        app_lib::library::character_triage::placements(db, root, id, None)?
            .into_iter()
            .map(|mut p| {
                if p.state == "estimated" && p.estimates.is_empty() {
                    p.estimates.push((p.target, p.name));
                }
                (
                    p.asset,
                    Class {
                        state: p.state,
                        estimates: p.estimates,
                    },
                )
            })
            .collect(),
    );
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (db, root, id);
        Ok(Classes::new())
    }
}
pub(super) fn projected(classes: &Classes, filter: &str) -> String {
    let members = filter.contains(':') || filter == "ungrouped";
    let mut list: Vec<(&str, &str)> = Vec::new();
    for (id, class) in classes {
        if members {
            for (target, _) in &class.estimates {
                list.push((id, target));
            }
            if class.state == "extras" {
                list.push((id, ""));
            }
        } else if class.state == filter || (filter == "estimated" && !class.estimates.is_empty()) {
            // The estimated tab counts photos, even when several people are pending.
            list.push((id, ""));
        }
    }
    serde_json::to_string(&list).unwrap_or_default()
}
fn with_estimates(slot: &str) -> String {
    // Preserve an old work-only decision for undo, but hide that membership
    // while the image is deliberately archived as background.
    MEMBERS.replace(
        "), members AS (",
        &format!(" UNION ALL SELECT t.id,j.value->>0,0 FROM json_each({slot}) j
            JOIN targets t ON t.id=(j.value->>1) ), members AS ("),
    ).replace(
        "WHERE EXISTS(SELECT 1 FROM asset_classifications",
        &format!("WHERE (t.role!='extras' OR m.asset_id NOT IN
            (SELECT value->>0 FROM json_each({slot}) WHERE (value->>1)=''))
            AND (EXISTS(SELECT 1 FROM asset_classifications"),
    ) + ")"
}

// A pending tag may point outside this subtree. It is eligible only for 확인.
const PENDING: &str = concat!(
    ", pending(id) AS MATERIALIZED (
    SELECT asset_id FROM character_tagger_pending WHERE series_id=?1
    UNION SELECT asset_id FROM (",
    include_str!("../../../_tools/app/src-tauri/src/library/character_crossover_pending.sql"),
    ") WHERE series_id=?1)"
);
const FILTERS: &str = ", scoped(id) AS MATERIALIZED (
    SELECT DISTINCT ac.asset_id FROM folders f CROSS JOIN asset_classifications ac ON ac.classification_id=f.id
), candidates AS (
    SELECT id FROM scoped UNION SELECT id FROM pending
), flags AS (
    SELECT c.id,c.id IN scoped AS inside, c.id IN pending AS pending_tag,
        EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=?1 AND x.asset_id=c.id) AS excluded,
        EXISTS(SELECT 1 FROM asset_classifications ac JOIN character_excluded_folders e ON e.id=ac.classification_id WHERE ac.asset_id=c.id) AS blocked
    FROM candidates c
), filters AS (
    SELECT f.id,f.inside AS total,
        NOT f.excluded AND NOT f.blocked AND (f.pending_tag OR EXISTS(
            SELECT 1 FROM character_autotag_jobs j WHERE j.asset_id=f.id
            AND j.state='completed' AND j.review_state='partially_resolved'
            AND NOT EXISTS(SELECT 1 FROM character_review_completions rc WHERE rc.asset_id=j.asset_id
                AND rc.generation=j.generation AND rc.source_generation=j.source_generation)
        )) AS needs_review
    FROM flags f
)";

// ?8 is the folder and ?10 is the selected group/target. Keep all other
// parameters in their original slots, including dictionary and tag filters.
pub(super) fn scope(q: &Query) -> Result<(String, &str), &'static str> {
    if q.area != 0 || !q.group_id.is_empty() || q.folder_id.is_empty() {
        return Err(CATALOG_ERROR);
    }
    let (sql, id) = match q.series_filter.as_str() {
        "all" => (
            format!(
                "{BASE}) SELECT ac.asset_id FROM folders f
                     CROSS JOIN asset_classifications ac ON ac.classification_id=f.id
                     WHERE ?2=''"
            ),
            "",
        ),
        "unclassified" | "extras" | "excluded" | "confirmed" | "estimated" => (
            "SELECT value->>0 AS asset_id FROM json_each(:placements) WHERE ?1<>'' AND ?2=''"
                .into(),
            "",
        ),
        // Only this folder: leave out subfolders and every group. Characters
        // that belong to no group stay with the unclassified images.
        "ungrouped" => (
            format!(
                "{BASE} {} SELECT asset_id FROM asset_classifications
                     WHERE classification_id=?1 AND ?2=''
                     AND asset_id NOT IN (SELECT asset_id FROM shown WHERE group_id IS NOT NULL)",
                with_estimates(":placements")
            ),
            "",
        ),
        "needs_review" => (
            format!("{BASE}){PENDING}{FILTERS} SELECT id AS asset_id FROM filters WHERE ?2='' AND needs_review"),
            "",
        ),
        mode => {
            let (kind, id) = mode
                .split_once(':')
                .filter(|(_, id)| !id.is_empty())
                .ok_or(CATALOG_ERROR)?;
            if kind=="target" && !q.together.is_empty(){
                let slot=11+q.tags.len()+usize::from(!q.tags.is_empty());
                let sql=format!("{BASE} AND t.id IN (?2,:other) {} SELECT asset_id FROM shown GROUP BY asset_id HAVING count(DISTINCT target_id)=2",with_estimates(":placements"));
                return Ok((sql.replace("?1","?8").replace("?2","?10").replace(":placements",&format!("?{slot}")).replace(":other",&format!("?{}",slot+1)),id));
            }
            let key = match kind {
                "target" => "t.id",
                "group" => "coalesce(m.group_id,t.extras_group_id)",
                _ => return Err(CATALOG_ERROR),
            };
            (
                format!(
                    "{BASE} AND {key}=?2 {} SELECT asset_id FROM shown",
                    with_estimates(":placements")
                ),
                id,
            )
        }
    };
    let slot = 11 + q.tags.len() + usize::from(!q.tags.is_empty());
    let sql = sql
        .replace("?1", "?8")
        .replace("?2", "?10")
        .replace(":placements", &format!("?{slot}"));
    Ok((sql, id))
}

// The inner gallery scope and the outer series membership use the same
// projection slot. Never limit candidates to the visible group or first page.
pub(super) fn group_picture_sql(filtered: &str, slot: usize) -> String {
    let base = BASE.replace("?1", "?8");
    let members = with_estimates(&format!("?{slot}"));
    format!(
        "{base} AND t.role!='extras' AND t.id!=?10 {members}
         SELECT target_id, count(DISTINCT asset_id) FROM shown
         WHERE asset_id IN (SELECT id FROM ({filtered}))
         GROUP BY target_id ORDER BY 2 DESC, target_id"
    )
}

// Series views jump between decisions and the linked media rows. Map a
// bounded prefix on these short-lived readers. SQLite may decline the hint.
pub(super) fn tune_reader(db: &Connection) {
    let _ = db.pragma_update_and_check(None, "mmap_size", 256_i64 << 20, |r| r.get::<_, i64>(0));
}

pub struct SeriesPlace {
    pub series_id: String,
    pub id: String,
    pub name: String,
    pub group_id: String,
    pub kind: PlaceKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlaceKind {
    Character,
    Group,
    Extras,
}

// Ctrl+Q needs the names and stable destinations, without loading the art,
// references and review queues of every shelf. Restricted names must have
// visible membership under the same rules as the shelf.
pub fn series_places(root: &Path, safe_only: bool) -> Result<Vec<SeriesPlace>, String> {
    let (mut db, _guards) = open(&local_root(root)?)?;
    let snapshot = db.transaction().map_err(|_| CATALOG_ERROR)?;
    read_places(&snapshot, safe_only).map_err(|_| CATALOG_ERROR.into())
}

fn read_places(db: &Connection, safe_only: bool) -> rusqlite::Result<Vec<SeriesPlace>> {
    let mut visible = HashSet::new();
    if safe_only {
        let mut owners = db.prepare("SELECT classification_id FROM character_series")?;
        let eligible = super::listing_eligibility(true);
        let mut members = db.prepare(&format!(
            "{BASE}{MEMBERS}
             SELECT DISTINCT s.target_id FROM shown s
             CROSS JOIN assets asset ON asset.id=s.asset_id WHERE {eligible}"
        ))?;
        for owner in owners.query_map([], |r| r.get::<_, String>(0))? {
            for id in members.query_map([owner?], |r| r.get::<_, String>(0))? {
                visible.insert(id?);
            }
        }
    }
    let mut places = Vec::new();
    let mut groups = HashSet::new();
    let mut targets = db.prepare(
        "SELECT t.series_classification_id,t.id,t.display_name,coalesce(g.id,''),t.role='extras'
         FROM character_targets t JOIN character_series s ON s.classification_id=t.series_classification_id
         LEFT JOIN character_group_members m ON m.target_id=t.id
         LEFT JOIN character_groups g ON g.id=coalesce(m.group_id,t.extras_group_id) AND g.series_id=s.classification_id
         WHERE t.extras_group_id IS NULL OR g.id IS NOT NULL
         ORDER BY t.role,t.display_name,t.id",
    )?;
    let mut rows = targets.query([])?;
    while let Some(row) = rows.next()? {
        let id = row.get::<_, String>(1)?;
        if safe_only && !visible.contains(&id) {
            continue;
        }
        let group_id = row.get::<_, String>(3)?;
        if safe_only && !group_id.is_empty() {
            groups.insert(group_id.clone());
        }
        let extras = row.get::<_, bool>(4)?;
        places.push(SeriesPlace {
            series_id: row.get(0)?,
            id,
            name: if extras { "기타".into() } else { row.get(2)? },
            group_id,
            kind: if extras {
                PlaceKind::Extras
            } else {
                PlaceKind::Character
            },
        });
    }
    for (series_id, id, name) in super::read_series_groups(db)? {
        if !safe_only || groups.contains(&id) {
            places.push(SeriesPlace {
                series_id,
                id,
                name,
                group_id: String::new(),
                kind: PlaceKind::Group,
            });
        }
    }
    Ok(places)
}

// Use the same scoped memberships and displayable media as the gallery.
// A shared image counts once per group, including when two targets match.
#[cfg(feature = "home-account")]
pub fn series_group_counts(db: &mut Connection) -> rusqlite::Result<HashMap<String, i32>> {
    tune_reader(db);
    let snapshot = db.transaction()?;
    let mut owners = snapshot.prepare("SELECT DISTINCT series_id FROM character_groups")?;
    let eligible = super::listing_eligibility(false);
    let mut counts = snapshot.prepare(&format!(
        "{BASE}{MEMBERS}
         SELECT s.group_id,count(DISTINCT s.asset_id) FROM shown s
         CROSS JOIN assets asset ON asset.id=s.asset_id
         WHERE s.group_id IS NOT NULL AND {eligible} GROUP BY s.group_id"
    ))?;
    let mut groups = HashMap::new();
    for owner in owners.query_map([], |row| row.get::<_, String>(0))? {
        let mut rows = counts.query([owner?])?;
        while let Some(row) = rows.next()? {
            groups.insert(row.get(0)?, row.get(1)?);
        }
    }
    Ok(groups)
}

pub fn series(
    root: &Path,
    series_id: &str,
    safe_only: bool,
    classification: SeriesSnapshot,
    preview: impl FnMut(Series),
) -> Result<Series, String> {
    let root = local_root(root)?;
    let (mut db, _guards) = open(&root)?;
    tune_reader(&db);
    let snapshot = db.transaction().map_err(|_| CATALOG_ERROR)?;
    load(
        &snapshot,
        &root,
        series_id,
        safe_only,
        &classification,
        preview,
    )
    .map_err(|_| CATALOG_ERROR.into())
}

fn load(
    db: &Connection,
    root: &Path,
    id: &str,
    safe_only: bool,
    classification: &SeriesSnapshot,
    mut preview: impl FnMut(Series),
) -> rusqlite::Result<Series> {
    // Fails for a folder that is not a registered series.
    db.query_row(
        "SELECT 1 FROM character_series WHERE classification_id=?1",
        [id],
        |_| Ok(()),
    )?;
    let columns = item_columns();
    let eligible = super::listing_eligibility(safe_only);
    let mut data = Series::default();
    // Match character_series_folders: linked character folders already have cards.
    data.folders = db
        .prepare(
            "SELECT c.id FROM classification_entries c WHERE c.parent_id=?1
         AND NOT EXISTS(SELECT 1 FROM character_targets t WHERE t.linked_classification_id=c.id)",
        )?
        .query_map([id], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut groups = db.prepare("SELECT id,name,revision FROM character_groups WHERE series_id=?1 ORDER BY position IS NULL,position,name,id")?;
    for row in groups.query_map([id], |r| {
        Ok(SeriesEntry {
            id: r.get(0)?,
            name: r.get(1)?,
            is_group: true,
            group_revision: r.get(2)?,
            ..Default::default()
        })
    })? {
        data.entries.push(row?);
    }
    let mut targets = db.prepare(
        "SELECT t.id,t.display_name,t.description,t.enabled,t.manual_only,t.role='extras',
        coalesce(m.group_id,t.extras_group_id,'')
        FROM character_targets t LEFT JOIN character_group_members m ON m.target_id=t.id
        LEFT JOIN character_folder_order o ON o.target_id=t.id WHERE t.series_classification_id=?1
        ORDER BY t.role='extras',o.position IS NULL,o.position,t.display_name,t.id",
    )?;
    for row in targets.query_map([id], |r| {
        let extras: bool = r.get(5)?;
        Ok(SeriesEntry {
            id: r.get(0)?,
            name: if extras {
                "기타".to_owned()
            } else {
                r.get(1)?
            },
            description: r.get(2)?,
            enabled: r.get(3)?,
            manual: r.get(4)?,
            extras,
            group_id: r.get(6)?,
            ..Default::default()
        })
    })? {
        data.entries.push(row?);
    }

    let lookup: HashMap<_, _> = data
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| ((e.is_group, e.id.clone()), i))
        .collect();
    let art_sql = format!("{BASE}), art(id,asset_id,slot,hash) AS (
        SELECT t.id,t.thumbnail_asset_id,-1,NULL FROM character_targets t WHERE t.series_classification_id=?1
        UNION ALL SELECT t.id,r.asset_id,r.slot,r.asset_hash FROM targets t CROSS JOIN character_references r ON r.target_id=t.id
            WHERE EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=r.asset_id AND ac.classification_id IN folders)
        UNION ALL SELECT t.id,r.asset_id,25 + row_number() OVER (PARTITION BY t.id ORDER BY r.created_at,r.asset_id),r.asset_hash
            FROM targets t CROSS JOIN character_learned_references r ON r.target_id=t.id
            WHERE EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=r.asset_id AND ac.classification_id IN folders)
    )
    SELECT {columns}, art.id,art.slot FROM art CROSS JOIN assets asset ON asset.id=art.asset_id
        WHERE (art.hash IS NULL OR art.hash=asset.content_hash) AND asset.media_kind IN ('image','gif') AND {eligible}
        ORDER BY art.id,art.slot");
    let mut art = db.prepare(&art_sql)?;
    let mut rows = art.query([id])?;
    while let Some(row) = rows.next()? {
        let Some(&index) = lookup.get(&(false, row.get(20)?)) else {
            continue;
        };
        let entry = &mut data.entries[index];
        let image = read_item(root, row)?;
        if row.get::<_, i32>(21)? < 0 {
            entry.thumbnail_id = image.id.clone();
            entry.covers.push(image);
        } else {
            entry.references.push(image);
        }
    }
    // Publish names and selected artwork before scanning memberships. A restricted
    // view must wait for eligible counts before revealing any character names.
    if !safe_only {
        preview(shelf(&data, false));
    }
    // The gallery worker computes the shared classification snapshot. Read
    // independent visibility and review flags before waiting for its result.
    let mut visible = Vec::new();
    let counts = format!("{BASE}){PENDING}{FILTERS}
        SELECT f.id,f.total,f.needs_review FROM filters f CROSS JOIN assets asset ON asset.id=f.id WHERE {eligible}");
    let mut counts = db.prepare(&counts)?;
    let mut rows = counts.query([id])?;
    while let Some(row) = rows.next()? {
        data.all += row.get::<_, i32>(1)?;
        data.needs_review += row.get::<_, i32>(2)?;
        visible.push(row.get::<_, String>(0)?);
    }
    let classes = classification.get(db, root, id)?;
    for asset in visible {
        if let Some(class) = classes.get(&asset) {
            if !class.estimates.is_empty() {
                data.estimated += 1;
            }
            match class.state.as_str() {
                "confirmed" => data.confirmed += 1,
                "unclassified" => data.unclassified += 1,
                "extras" => data.extras += 1,
                "excluded" => data.excluded += 1,
                _ => {}
            }
        }
    }

    // Count a shared image only once in a group. Keep a small fallback for
    // characters without chosen art, and four recent thumbnails for 기타.
    let guesses = projected(&classes, "target:");
    let members = with_estimates("?2");
    let stats_sql = format!("{BASE}{members}, ranked AS (
        SELECT s.*, count(*) OVER (PARTITION BY s.target_id) AS total,
            row_number() OVER (PARTITION BY s.target_id ORDER BY asset.collected_at DESC,asset.id DESC) AS pos
        FROM shown s CROSS JOIN assets asset ON asset.id=s.asset_id WHERE {eligible}
    )
    SELECT 1,group_id,count(DISTINCT asset_id),NULL,NULL FROM ranked WHERE group_id IS NOT NULL GROUP BY group_id
    UNION ALL SELECT 0,target_id,total,asset_id,pos FROM ranked WHERE pos<=4
    ORDER BY 1 DESC,2,5");
    let mut stats = db.prepare(&stats_sql)?;
    let mut fallback = HashMap::<usize, Vec<String>>::new();
    let mut rows = stats.query([id, &guesses])?;
    while let Some(row) = rows.next()? {
        let group: bool = row.get(0)?;
        let Some(&index) = lookup.get(&(group, row.get(1)?)) else {
            continue;
        };
        let entry = &mut data.entries[index];
        entry.count = row.get(2)?;
        if !group && row.get::<_, i32>(4)? <= if entry.extras { 4 } else { 1 } {
            fallback.entry(index).or_default().push(row.get(3)?);
        }
    }
    let mut added_art = false;
    let mut fallback_art = db.prepare(&format!(
        "SELECT {columns} FROM assets asset WHERE asset.id=?1 AND {eligible}"
    ))?;
    for (index, entry) in data
        .entries
        .iter_mut()
        .enumerate()
        .filter(|(_, e)| !e.is_group)
    {
        if entry.covers.is_empty() {
            if let Some(first) = entry.references.first() {
                entry.covers.push(first.clone());
            } else if let Some(ids) = fallback.get(&index) {
                added_art = true;
                for asset in ids {
                    entry
                        .covers
                        .push(fallback_art.query_row([asset], |row| read_item(root, row))?);
                }
            }
        }
    }
    group_covers(&mut data.entries);
    if added_art && !safe_only {
        // Publish fallback artwork before looking up portrait tags.
        preview(shelf(&data, true));
    }
    if safe_only {
        data.entries.retain(|e| e.count > 0);
    }
    // Use only the eligible artwork already selected for this shelf.
    super::tags::appearance(db, &mut data.entries)?;
    Ok(data)
}

fn shelf(data: &Series, ranked: bool) -> Series {
    let mut early = Series {
        folders: data.folders.clone(),
        ..Default::default()
    };
    for item in &data.entries {
        let mut entry = SeriesEntry {
            id: item.id.clone(),
            name: item.name.clone(),
            group_id: item.group_id.clone(),
            is_group: item.is_group,
            group_revision: item.group_revision,
            extras: item.extras,
            count: if ranked { item.count } else { -1 },
            ..Default::default()
        };
        if ranked {
            entry.covers.clone_from(&item.covers);
        } else if let Some(cover) = item.covers.first().or_else(|| item.references.first()) {
            entry.covers.push(cover.clone());
        }
        early.entries.push(entry);
    }
    if !ranked {
        group_covers(&mut early.entries);
    }
    early
}

fn group_covers(entries: &mut [SeriesEntry]) {
    let mut mosaic = HashMap::<String, Vec<Item>>::new();
    for entry in entries.iter().filter(|e| !e.is_group) {
        if !entry.group_id.is_empty() {
            let slots = mosaic.entry(entry.group_id.clone()).or_default();
            if slots.len() < 4 && (!entry.extras || slots.is_empty()) {
                slots.extend(entry.covers.iter().take(4 - slots.len()).cloned());
            }
        }
    }
    for entry in entries.iter_mut().filter(|e| e.is_group) {
        entry.covers = mosaic.remove(&entry.id).unwrap_or_default();
    }
}

/// Read a single, bounded cover per character for the library or a parent
/// folder. Never expose a restricted character through an ineligible cover.
pub fn overview_people(root: &Path, folder: &str, safe: bool) -> Result<Series, String> {
    let root = local_root(root)?;
    let (db, _guards) = open(&root)?;
    db.busy_timeout(std::time::Duration::from_millis(350))
        .map_err(super::listing_error)?;
    tune_reader(&db);
    let read = || -> rusqlite::Result<Series> {
        let db = db.unchecked_transaction()?;
        let mut result = Series::default();
        let mut names = db.prepare(
            "WITH RECURSIVE branch(id) AS (
                SELECT id FROM classification_entries WHERE ?1='' OR id=?1
                UNION SELECT e.id FROM classification_entries e JOIN branch b ON e.parent_id=b.id
             )
             SELECT t.id,t.display_name,e.id,e.name,coalesce(t.description,'')
             FROM character_targets t JOIN character_series s ON s.classification_id=t.series_classification_id
             JOIN classification_entries e ON e.id=s.classification_id
             WHERE e.id IN branch AND t.role!='extras' ORDER BY e.name,t.display_name,t.id")?;
        let mut cover = db.prepare(&format!(
            "WITH candidates(id,priority) AS (
                SELECT thumbnail_asset_id,0 FROM character_targets WHERE id=?1
                UNION ALL SELECT asset_id,1 FROM character_references WHERE target_id=?1
                UNION ALL SELECT asset_id,2 FROM character_learned_references WHERE target_id=?1
                UNION ALL SELECT asset_id,3 FROM character_relations WHERE target_id=?1
             ), eligible AS (
                SELECT asset.id, MIN(c.priority) priority FROM candidates c
                CROSS JOIN assets asset ON asset.id=c.id
                WHERE asset.media_kind IN ('image','gif') AND {} GROUP BY asset.id
             ) SELECT {},COUNT(*) OVER () FROM eligible e CROSS JOIN assets asset ON asset.id=e.id
             ORDER BY e.priority,asset.collected_at DESC,asset.id LIMIT 1",
            super::listing_eligibility(safe),
            item_columns()
        ))?;
        let mut rows = names.query([folder])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let art = cover
                .query_row([&id], |r| Ok((read_item(&root, r)?, r.get(20)?)))
                .optional()?;
            if safe && art.is_none() {
                continue;
            }
            let mut entry = SeriesEntry {
                id,
                name: row.get(1)?,
                owner_id: row.get(2)?,
                owner_name: row.get(3)?,
                description: row.get(4)?,
                ..Default::default()
            };
            if let Some((image, n)) = art {
                entry.covers.push(image);
                entry.count = n;
            }
            result.entries.push(entry);
        }
        super::tags::appearance(&db, &mut result.entries)?;
        result.entries.sort_by_key(|e| std::cmp::Reverse(e.count));
        Ok(result)
    };
    read().map_err(|_| CATALOG_ERROR.into())
}
