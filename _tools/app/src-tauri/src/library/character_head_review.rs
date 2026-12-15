//! Offline head matches are input to the verification page only. Never feed
//! these rows to the score cache, readiness calculation or automatic publisher.
use super::{local, Library, Result, ShadowRow};
use rusqlite::params;
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Review {
    library: String,
    rows: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    asset: String,
    target: String,
    series: String,
    name: String,
    hash: String,
    bounds: [u32; 4],
    distance: f64,
}

fn load(root: &std::path::Path) -> Option<Review> {
    let mut path = root.to_owned();
    for part in [".cache", "characters", "head-review-v1.json"] {
        path.push(part);
        if path.symlink_metadata().ok()?.is_symlink() {
            return None;
        }
    }
    if !path.is_file() || path.metadata().ok()?.len() > 512 * 1024 {
        return None;
    }
    let data: Review =
        serde_json::from_reader(std::fs::File::open(path).ok()?.take(512 * 1024)).ok()?;
    (data.rows.len() <= 512).then_some(data)
}

pub(super) fn append(library: &Library, rows: &mut Vec<ShadowRow>) -> Result<()> {
    let Some(review) = load(&library.root) else {
        return Ok(());
    };
    super::ReviewRead::read(library, |c| {
        if crate::library::library_id_on(c)? != review.library {
            return Ok(());
        }
        let mut live = c.prepare(
            "SELECT EXISTS(SELECT 1 FROM character_targets t JOIN assets a ON a.id=?1
             WHERE t.id=?2 AND t.display_name=?3 AND t.series_classification_id=?4
               AND a.content_hash=?5 AND a.status='normal' AND a.media_kind='image'
               AND a.width>=?6 AND a.height>=?7
               AND EXISTS (
                 WITH RECURSIVE folders(id) AS (
                   SELECT classification_id FROM asset_classifications WHERE asset_id=a.id
                   UNION SELECT e.parent_id FROM classification_entries e JOIN folders f ON e.id=f.id
                   WHERE NOT EXISTS(SELECT 1 FROM character_series s WHERE s.classification_id=f.id)
                 ) SELECT 1 FROM folders WHERE id=?4)
               AND NOT EXISTS (SELECT 1 FROM asset_classifications ac JOIN character_excluded_folders x
                               ON ac.classification_id=x.id WHERE ac.asset_id=a.id)
               AND NOT EXISTS (SELECT 1 FROM character_decisions WHERE target_id=t.id AND source_asset_id=a.id)
               AND NOT EXISTS (SELECT 1 FROM character_tagger_candidates WHERE target_id=t.id AND asset_id=a.id AND reason='veto'))"
        )?;
        for entry in &review.rows {
            let [x, y, right, bottom] = entry.bounds;
            if x >= right
                || y >= bottom
                || !(0.0..=0.16).contains(&entry.distance)
                || !live.query_row(
                    params![
                        entry.asset,
                        entry.target,
                        entry.name,
                        entry.series,
                        entry.hash,
                        right,
                        bottom
                    ],
                    |r| r.get::<_, bool>(0),
                )?
            {
                continue;
            }
            rows.retain(|r| r.asset_id != entry.asset || r.target_id != entry.target);
            rows.push(ShadowRow {
                asset_id: entry.asset.clone(),
                target_id: entry.target.clone(),
                content_hash: entry.hash.clone(),
                knn3: Some(entry.distance),
                visual: Some(local::Visual::head_review(entry.bounds, entry.distance)),
                verdict: "recommended".into(),
                native_outcome: "none".into(),
                origin: "backfill".into(),
                scored_at: String::new(),
            });
        }
        Ok(())
    })
}
