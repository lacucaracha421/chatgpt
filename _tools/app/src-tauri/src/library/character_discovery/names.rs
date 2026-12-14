//! Optional second pass over independent, single-person representatives.
use super::{
    Candidate, Connection, Deserialize, Error, Example, Library, Reply, Result, Serialize, Source,
    Worker,
};
use crate::library::identity_hint::sample;
use serde_json::json;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Destination {
    id: String,
    series_id: String,
    name: String,
    revision: i64,
    tags: Vec<String>,
}

pub(super) fn destinations(c: &Connection) -> rusqlite::Result<Vec<Destination>> {
    let mut stmt = c.prepare(
        "SELECT t.id, t.series_classification_id, t.display_name, t.revision, l.tag
        FROM character_targets t LEFT JOIN character_target_tagger_tags l ON l.target_id=t.id
        WHERE t.role='character' AND t.series_classification_id IS NOT NULL ORDER BY t.id,l.tag",
    )?;
    let mut rows = stmt.query([])?;
    let mut result = BTreeMap::new();
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let item = result.entry(id.clone()).or_insert(Destination {
            id,
            series_id: r.get(1)?,
            name: r.get(2)?,
            revision: r.get(3)?,
            tags: vec![],
        });
        if let Some(tag) = r.get(4)? {
            item.tags.push(tag);
        }
    }
    Ok(result.into_values().collect())
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GroupNames {
    name_tag: Option<String>,
    by_name: bool,
    review_ids: Vec<String>,
    extra_ids: Vec<String>,
}
#[derive(Deserialize)]
pub(super) struct Detail {
    tag: Option<String>,
    named: bool,
    review: Vec<usize>,
    extras: Vec<usize>,
}

pub(super) fn group_names(
    d: Option<&Detail>,
    page: &[Candidate],
    images: &[Example],
) -> Result<GroupNames> {
    let Some(d) = d else {
        return Ok(GroupNames::default());
    };
    let ids = |indices: &[usize]| -> Result<Vec<String>> {
        indices
            .iter()
            .map(|&i| {
                let id = &page.get(i).ok_or(Error::Stale)?.example.asset_id;
                if !images.iter().any(|e| &e.asset_id == id) {
                    return Err(Error::Stale);
                }
                Ok(id.clone())
            })
            .collect()
    };
    Ok(GroupNames {
        name_tag: d.tag.clone(),
        by_name: d.named,
        review_ids: ids(&d.review)?,
        extra_ids: ids(&d.extras)?,
    })
}

pub(super) fn expand(
    library: &Library,
    worker: &mut Worker,
    page: &[Candidate],
    indices: &[usize],
) -> Result<Reply> {
    let blocked = library.read_without_lock(|c| {
        let mut stmt = c.prepare(
            "SELECT tag FROM character_suggestion_ignored_tags UNION
            SELECT l.tag FROM character_target_tagger_tags l JOIN character_targets t ON l.target_id=t.id
            WHERE t.series_classification_id IS NOT ?1 OR t.role<>'character'",
        )?;
        let tags = stmt
            .query_map([&page[0].series], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(tags)
    })?;
    worker.send(&json!({"startNames":blocked}))?;
    let mut needed = worker.receive()?;
    let mut cursor = 0;
    while let Some(values) = needed.get("need") {
        let batch: Vec<usize> = serde_json::from_value(values.clone())?;
        if batch.is_empty()
            || batch.len() > 12
            || indices.get(cursor..cursor + batch.len()) != Some(batch.as_slice())
        {
            return Err(Error::Stale);
        }
        cursor += batch.len();
        let mut snapshots = vec![];
        let mut rows = vec![];
        for i in batch {
            let row = page.get(i).ok_or(Error::Stale)?;
            let id = &row.example.asset_id;
            let (item, removed) = library.read_without_lock(|c| {
                let mut stmt = c.prepare(
                    "SELECT tag FROM asset_auto_tag_edits WHERE asset_id=?1 AND state='removed'",
                )?;
                let removed = stmt
                    .query_map([id], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok((sample(c, id)?, removed))
            })?;
            let Some(item) =
                item.filter(|m| m.hash == row.example.content_hash && m.relative == row.path)
            else {
                rows.push(json!(null));
                continue;
            };
            let Ok(snapshot) = Source::capture(library, &item.relative, &item.hash) else {
                rows.push(json!(null));
                continue;
            };
            rows.push(json!({"path":snapshot.path(),"pixai":item.pixai,"removed":removed}));
            snapshots.push(snapshot);
        }
        worker.send(&json!({"nameRows":rows}))?;
        needed = worker.receive()?;
    }
    if needed.get("nameError").is_some() {
        return Err(Error::Invalid(
            "Haruka 이름 분석을 실행하지 못했어요. 모델 파일을 확인해 주세요.",
        ));
    }
    let output: Reply = serde_json::from_value(needed)?;
    if cursor != indices.len() || output.count != page.len() || output.usable != Some(indices.len())
    {
        return Err(Error::Stale);
    }
    Ok(output)
}
