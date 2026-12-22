//! S36 scoring and placement. Independent head matches have a separate import gate.
#[path = "character_head.rs"]
pub(super) mod head;
#[path = "character_provisional.rs"]
pub(super) mod provisional;
use super::{
    character_autotag::{Job, Prediction},
    characters::{Error, Result},
    Library,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Default, Deserialize)]
pub(super) struct Policy {
    pub version: String,
    pub feature_id: String,
    scorer: String,
    automatic_max_knn3: f64,
    recommendation_max_knn3: f64,
    automatic_min_prior_manual_rejections: u64,
    #[serde(default)]
    margin_min_peers: Option<usize>,
    #[serde(default)]
    automatic_fallback_max_knn3: Option<f64>,
    #[serde(default)]
    recommendation_fallback_max_knn3: Option<f64>,
    #[serde(default)]
    automatic_min_peer_margin: Option<f64>,
    #[serde(default)]
    automatic_min_median_margin: Option<f64>,
    #[serde(default)]
    recommendation_min_median_margin: Option<f64>,
}
fn valid_unit_opt(value: Option<f64>) -> bool {
    value.is_none_or(|v| v.is_finite() && (0.0..=1.0).contains(&v))
}
fn median_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) * 0.5
    }
}
fn peer_scores_for(
    target: &str,
    scores: &BTreeMap<String, Option<f64>>,
    series_by_target: Option<&BTreeMap<String, Option<String>>>,
) -> Vec<f64> {
    let my_series = series_by_target.and_then(|map| map.get(target)).and_then(Option::as_deref);
    scores
        .iter()
        .filter(|(other, _)| other.as_str() != target)
        .filter(|(other, _)| match (series_by_target, my_series) {
            (Some(map), Some(series)) => map.get(other.as_str()).and_then(Option::as_deref) == Some(series),
            (Some(_), None) => false,
            (None, _) => true,
        })
        .filter_map(|(_, score)| score.filter(|v| v.is_finite()))
        .collect()
}
impl Policy {
    pub(super) fn load(path: &Path, identity: &str) -> Result<Self> {
        let policy: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        if policy.version.trim().is_empty()
            || policy.version.len() > 128
            || policy.scorer != "knn3"
            || !super::character_augmentation::is_hash(&json!(identity))
            || policy.feature_id != identity
            || !policy.automatic_max_knn3.is_finite()
            || !policy.recommendation_max_knn3.is_finite()
            || !(0.0..=1.0).contains(&policy.automatic_max_knn3)
            || !(policy.automatic_max_knn3..=1.0).contains(&policy.recommendation_max_knn3)
            || !valid_unit_opt(policy.automatic_fallback_max_knn3)
            || !valid_unit_opt(policy.recommendation_fallback_max_knn3)
            || !valid_unit_opt(policy.automatic_min_peer_margin)
            || !valid_unit_opt(policy.automatic_min_median_margin)
            || !valid_unit_opt(policy.recommendation_min_median_margin)
        {
            return Err(Error::Invalid(
                "S36 shadow policy or feature identity is invalid",
            ));
        }
        Ok(policy)
    }
    pub(super) fn verdict(&self, score: Option<f64>, rejections: u64) -> &'static str {
        self.verdict_with_peers(score, &[], rejections)
    }
    pub(super) fn verdict_with_peers(
        &self,
        score: Option<f64>,
        peers: &[f64],
        rejections: u64,
    ) -> &'static str {
        let Some(v) = score.filter(|v| v.is_finite()) else {
            return "abstain";
        };
        let Some(min_peers) = self.margin_min_peers else {
            return if v <= self.automatic_max_knn3
                && rejections >= self.automatic_min_prior_manual_rejections
            {
                "automatic"
            } else if v <= self.recommendation_max_knn3 {
                "recommended"
            } else {
                "none"
            };
        };
        let mut finite_peers: Vec<f64> = peers.iter().copied().filter(|p| p.is_finite()).collect();
        if finite_peers.len() < min_peers {
            let auto_max = self
                .automatic_fallback_max_knn3
                .unwrap_or(self.automatic_max_knn3);
            let rec_max = self
                .recommendation_fallback_max_knn3
                .unwrap_or(self.recommendation_max_knn3);
            return if v <= auto_max && rejections >= self.automatic_min_prior_manual_rejections {
                "automatic"
            } else if v <= rec_max {
                "recommended"
            } else {
                "none"
            };
        }
        finite_peers.sort_by(f64::total_cmp);
        const MARGIN_EPS: f64 = 1e-9;
        let peer_margin = finite_peers[0] - v;
        let median_margin = median_sorted(&finite_peers) - v;
        if v <= self.automatic_max_knn3
            && rejections >= self.automatic_min_prior_manual_rejections
            && self
                .automatic_min_peer_margin
                .is_none_or(|min| peer_margin + MARGIN_EPS >= min)
            && self
                .automatic_min_median_margin
                .is_none_or(|min| median_margin + MARGIN_EPS >= min)
        {
            "automatic"
        } else if v <= self.recommendation_max_knn3
            && self
                .recommendation_min_median_margin
                .is_none_or(|min| median_margin + MARGIN_EPS >= min)
        {
            "recommended"
        } else {
            "none"
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Pending {
    pub asset_id: String,
    pub content_hash: String,
    pub relative_path: String,
    pub outcomes: BTreeMap<String, String>,
    pub native_at: String,
}

/// Capture the original outcomes in the same transaction as the durable job.
pub(super) fn observe(c: &Connection, job: &Job, predictions: &[Prediction]) -> Result<Pending> {
    let mut outcomes = BTreeMap::new();
    for p in predictions {
        let decision: Option<(String, String)> = c.query_row(
            "SELECT decision,origin FROM character_decisions WHERE target_id=?1 AND source_asset_id=?2 AND asset_hash=?3 ORDER BY sequence DESC LIMIT 1",
            params![p.target_id, job.asset_id, job.content_hash], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let outcome = match decision {
            Some((d, origin)) if d == "accepted" => format!("accepted_{origin}"),
            Some((d, origin)) if origin == "manual" => format!("{d}_manual"),
            _ if p.result.state == "recommended" => "recommended".into(),
            _ => "none".into(),
        };
        outcomes.insert(p.target_id.clone(), outcome);
    }
    Ok(Pending {
        asset_id: job.asset_id.clone(),
        content_hash: job.content_hash.clone(),
        relative_path: job.relative_path.clone(),
        outcomes,
        native_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// Export only metadata. All images supply duplicate-group bridges, but only
/// the evaluated roster supplies references/labels. No library SQL writes here.
pub(super) fn snapshot(c: &Connection, pending: &Pending) -> Result<(Value, u64)> {
    let ids = serde_json::to_string(&pending.outcomes.keys().collect::<Vec<_>>())?;
    let targets = c.prepare("SELECT id,series_classification_id,created_at,revision FROM character_targets WHERE id IN (SELECT value FROM json_each(?1)) ORDER BY id")?
        .query_map([&ids], |r| Ok(json!({"id":r.get::<_,String>(0)?,"series_id":r.get::<_,Option<String>>(1)?,"created_at":r.get::<_,String>(2)?,"revision":r.get::<_,i64>(3)?,"enabled":true})))?
        .collect::<std::result::Result<Vec<_>,_>>()?;
    if targets.len() != pending.outcomes.len() {
        return Err(Error::Stale);
    }
    let mut names = BTreeMap::<String, Vec<String>>::new();
    let mut pixai = BTreeMap::<String, f64>::new();
    let mut mappings = c.prepare(
        "SELECT m.target_id,m.tag,s.score FROM character_target_tagger_tags m
         LEFT JOIN asset_tagger_character_scores s ON s.tag=m.tag AND s.asset_id=?2
           AND s.source='pixai' AND EXISTS(SELECT 1 FROM asset_tagger_coverage a
              WHERE a.asset_id=s.asset_id AND a.source='pixai')
         WHERE m.target_id IN (SELECT value FROM json_each(?1))",
    )?;
    let mut rows = mappings.query(params![ids, pending.asset_id])?;
    while let Some(row) = rows.next()? {
        let target: String = row.get(0)?;
        if let Some(score) = row.get::<_, Option<f64>>(2)? {
            let best = pixai.entry(target.clone()).or_default();
            *best = best.max(score);
        }
        names.entry(target).or_default().push(row.get(1)?);
    }
    let local_query = json!({"hash": pending.content_hash, "names": names, "pixai": pixai});
    let references = c.prepare("SELECT r.target_id,r.asset_hash,'anchor',NULL FROM character_references r JOIN assets a ON a.id=r.asset_id AND a.content_hash=r.asset_hash AND a.status='normal' AND a.media_kind='image' WHERE r.target_id IN (SELECT value FROM json_each(?1)) UNION ALL SELECT r.target_id,r.asset_hash,'learned',r.created_at FROM character_learned_references r JOIN assets a ON a.id=r.asset_id AND a.content_hash=r.asset_hash AND a.status='normal' AND a.media_kind='image' WHERE r.target_id IN (SELECT value FROM json_each(?1))")?
        .query_map([&ids], |r| Ok(json!({"target_id":r.get::<_,String>(0)?,"asset_hash":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,"created_at":r.get::<_,Option<String>>(3)?})))?
        .collect::<std::result::Result<Vec<_>,_>>()?;
    let regions = c.prepare("SELECT target_id,asset_hash,baseline_fingerprint,bounds_json FROM character_reference_regions WHERE target_id IN (SELECT value FROM json_each(?1))")?
        .query_map([&ids], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?)))?
        .collect::<std::result::Result<Vec<_>,_>>()?.into_iter().map(|(t,h,b,bounds)| Ok(json!({"target_id":t,"asset_hash":h,"baseline_fingerprint":b,"bounds":serde_json::from_str::<Value>(&bounds)?}))).collect::<Result<Vec<_>>>()?;
    // Exclusions retire any earlier label for the same pair without creating
    // a negative witness. Wrong-region acceptances still supply no crop.
    let disabled = super::characters::learning_disabled_sql("d");
    let decisions = c.prepare(&format!(
        "SELECT d.sequence,d.target_id,d.asset_hash,
                CASE WHEN {disabled} THEN 'cleared' ELSE d.decision END,d.created_at
         FROM character_decisions d JOIN assets a ON a.id=d.source_asset_id
           AND a.content_hash=d.asset_hash AND a.status='normal' AND a.media_kind='image'
         WHERE d.origin='manual' AND (d.decision='rejected' OR NOT {disabled})
           AND d.target_id IN (SELECT value FROM json_each(?1)) ORDER BY d.sequence"))?
        .query_map([&ids], |r| Ok(json!({"sequence":r.get::<_,i64>(0)?,"target_id":r.get::<_,String>(1)?,"asset_hash":r.get::<_,String>(2)?,"decision":r.get::<_,String>(3)?,"created_at":r.get::<_,String>(4)?,"origin":"manual"})))?
        .collect::<std::result::Result<Vec<_>,_>>()?;
    let mut images: BTreeMap<String, Value> = BTreeMap::new();
    let mut statement =
        c.prepare("SELECT content_hash,perceptual_hash,source_url FROM assets ORDER BY id")?;
    let mut rows = statement.query([])?;
    while let Some(r) = rows.next()? {
        let Some(hash) = r.get::<_, Option<String>>(0)? else {
            continue;
        };
        if !super::character_augmentation::is_hash(&json!(hash)) {
            continue;
        }
        let image = images
            .entry(hash)
            .or_insert_with(|| json!({"pdq":[],"source_urls":[]}));
        if let Some(blob) = r.get::<_, Option<Vec<u8>>>(1)?.filter(|b| b.len() == 64) {
            let pdq: String = blob[..32].iter().map(|b| format!("{b:02x}")).collect();
            let array = image["pdq"].as_array_mut().unwrap();
            if !array.contains(&json!(pdq)) {
                array.push(json!(pdq));
            }
        }
        if let Some(url) = r.get::<_, Option<String>>(2)? {
            let array = image["source_urls"].as_array_mut().unwrap();
            if !array.contains(&json!(url)) {
                array.push(json!(url));
            }
        }
        if images.len() > 20000 {
            return Err(Error::Invalid("S36 shadow group metadata exceeds budget"));
        }
    }
    let rejections = c.query_row(
        &format!("SELECT COUNT(*) FROM character_decisions d
                  WHERE origin='manual' AND decision='rejected' AND NOT {disabled}"),
        [],
        |r| r.get::<_, i64>(0),
    )? as u64;
    Ok((
        json!({"provisional":provisional::for_asset(c, &pending.asset_id)?,"localQuery":local_query,"targets":targets,"references":references,"regions":regions,"decisions":decisions,"images":images,"policy":super::character_augmentation::policy()}),
        rejections,
    ))
}

/// Recognize only the original schema and our origin upgrade, including keys.
/// Read-only callers use the returned flag to project legacy rows as live.
pub(super) fn cache_has_origin(c: &Connection) -> Result<bool> {
    let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let columns = c
        .prepare("PRAGMA table_info(scores)")?
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let names = [
        "asset_id",
        "content_hash",
        "target_id",
        "knn3",
        "verdict",
        "policy_version",
        "feature_id",
        "native_outcome",
        "native_at",
        "scored_at",
        "prior_manual_rejections",
        "origin",
    ];
    let origin = version == 1 && columns.len() == 12;
    if !(origin || version == 0 && columns.len() == 11)
        || columns
            .iter()
            .enumerate()
            .any(|(i, (name, kind, required, key))| {
                name != names[i]
                    || kind
                        != match i {
                            3 => "REAL",
                            10 => "INTEGER",
                            _ => "TEXT",
                        }
                    || *required != (i != 3)
                    || *key
                        != match i {
                            0 => 1,
                            2 => 2,
                            5 => 3,
                            _ => 0,
                        }
            })
    {
        return Err(Error::Invalid("Unknown S36 shadow cache schema"));
    }
    Ok(origin)
}

pub(super) struct Cache(Connection);
impl Cache {
    pub(super) fn open(root: &Path) -> Result<Self> {
        let mut path = root.to_path_buf();
        for part in [".cache", "characters", "s36_shadow.sqlite"] {
            path.push(part);
            if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(Error::Invalid("Shadow cache must not contain symlinks"));
            }
        }
        std::fs::create_dir_all(path.parent().unwrap())?;
        let mut c = Connection::open(path)?;
        c.busy_timeout(std::time::Duration::from_millis(100))?;
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='scores')",
            [],
            |r| r.get(0),
        )?;
        if !exists {
            let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            let tables: i64 = tx.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table'",
                [],
                |r| r.get(0),
            )?;
            if version != 0 || tables != 0 {
                return Err(Error::Invalid("Unknown S36 shadow cache schema"));
            }
            tx.execute_batch(
                "CREATE TABLE scores (
            asset_id TEXT NOT NULL, content_hash TEXT NOT NULL, target_id TEXT NOT NULL,
            knn3 REAL, verdict TEXT NOT NULL, policy_version TEXT NOT NULL,
            feature_id TEXT NOT NULL, native_outcome TEXT NOT NULL,
            native_at TEXT NOT NULL, scored_at TEXT NOT NULL,
            prior_manual_rejections INTEGER NOT NULL,
            PRIMARY KEY(asset_id,target_id,policy_version))",
            )?;
        }
        if !cache_has_origin(&tx)? {
            tx.execute_batch("ALTER TABLE scores ADD COLUMN origin TEXT NOT NULL DEFAULT 'live'; PRAGMA user_version=1;")?;
        }
        // Separate from scores so older workers and placement rules keep their contract.
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS local_visual_v1 (
             asset_id TEXT NOT NULL, target_id TEXT NOT NULL, policy_version TEXT NOT NULL,
             content_hash TEXT NOT NULL, scored_at TEXT NOT NULL, evidence TEXT NOT NULL,
             PRIMARY KEY(asset_id,target_id,policy_version))",
        )?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS provisional_v1 (
             asset_id TEXT PRIMARY KEY, content_hash TEXT NOT NULL, target_id TEXT,
             evidence TEXT NOT NULL, scored_at TEXT NOT NULL);
             CREATE INDEX IF NOT EXISTS provisional_matches ON provisional_v1(target_id)
             WHERE target_id IS NOT NULL",
        )?;
        // Finds the newest policy without reading every score (see `character_shadow_review`).
        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS scores_by_time ON scores(scored_at, policy_version)",
        )?;
        tx.commit()?;
        Ok(Self(c))
    }
    pub(super) fn record(
        &mut self,
        pending: &Pending,
        policy: &Policy,
        response: &Value,
        rejections: u64,
        at: &str,
    ) -> Result<()> {
        self.record_origin(pending, policy, response, rejections, at, "live")
    }
    pub(super) fn record_origin(
        &mut self,
        pending: &Pending,
        policy: &Policy,
        response: &Value,
        rejections: u64,
        at: &str,
        origin: &str,
    ) -> Result<()> {
        if !matches!(origin, "live" | "backfill") {
            return Err(Error::Stale);
        }
        if response["type"] != "s36_shadow_result"
            || response["assetId"] != pending.asset_id
            || response["contentHash"] != pending.content_hash
            || response["featureId"] != policy.feature_id
        {
            return Err(Error::Stale);
        }
        let scores = response["scores"].as_object().ok_or(Error::Stale)?;
        if scores.keys().collect::<Vec<_>>() != pending.outcomes.keys().collect::<Vec<_>>() {
            return Err(Error::Stale);
        }
        let mut parsed = BTreeMap::new();
        for (target, value) in scores {
            let score = if value.is_null() {
                None
            } else {
                Some(
                    value
                        .as_f64()
                        .filter(|v| v.is_finite() && (-0.00001..=1.00001).contains(v))
                        .ok_or(Error::Stale)?,
                )
            };
            parsed.insert(target.clone(), score);
        }
        let tx = self.0.transaction()?;
        provisional::record(&tx, pending, response, at, origin)?;
        for (target, &score) in &parsed {
            let peers = peer_scores_for(target, &parsed, None);
            let verdict = policy.verdict_with_peers(score, &peers, rejections);
            let recorded = tx.execute("INSERT INTO scores(asset_id,content_hash,target_id,knn3,verdict,policy_version,feature_id,native_outcome,native_at,scored_at,prior_manual_rejections,origin) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
            ON CONFLICT(asset_id,target_id,policy_version) DO UPDATE SET content_hash=excluded.content_hash,knn3=excluded.knn3,verdict=excluded.verdict,feature_id=excluded.feature_id,native_outcome=excluded.native_outcome,native_at=excluded.native_at,scored_at=excluded.scored_at,prior_manual_rejections=excluded.prior_manual_rejections,origin=excluded.origin
            WHERE NOT (excluded.origin='backfill' AND scores.origin='live' AND julianday(scores.scored_at)>=julianday(excluded.scored_at))",
                params![pending.asset_id,pending.content_hash,target,score,verdict,policy.version,policy.feature_id,pending.outcomes[target],pending.native_at,at,rejections as i64,origin])?;
            if recorded == 1 {
                if let Some(evidence) = response["localVisual"].get(target).filter(|v| v.is_object()) {
                    tx.execute(
                        "INSERT OR REPLACE INTO local_visual_v1
                         (asset_id,target_id,policy_version,content_hash,scored_at,evidence)
                         VALUES(?1,?2,?3,?4,?5,?6)",
                        params![pending.asset_id, target, policy.version, pending.content_hash,
                                at, evidence.to_string()],
                    )?;
                } else {
                    tx.execute(
                        "DELETE FROM local_visual_v1 WHERE asset_id=?1 AND target_id=?2 AND policy_version=?3",
                        params![pending.asset_id, target, policy.version],
                    )?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }
}

impl Library {
    pub(super) fn score_character_shadow(
        &self,
        work: &super::character_shadow_queue::Work,
        config: &super::character_worker::RuntimeConfig,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<()> {
        use std::io::Write;
        let pending = &work.pending;
        let cache = self.root.join(".cache/characters");
        let ready =
            self.character_worker_pool
                .with(config, &cache, stop.clone(), false, |_, ready| {
                    Ok(ready.clone())
                })?;
        let identity = ready["s36FeatureId"].as_str().ok_or(Error::Stale)?;
        let policy = Policy::load(&config.script.with_file_name("s36_policy.json"), identity)?;
        let source = super::character_sources::Source::capture(
            self,
            &pending.relative_path,
            &pending.content_hash,
        )?;
        let (snapshot, rejections, at) = {
            let mut c = self.connection()?;
            let tx = c.transaction()?;
            let (snapshot, rejections) = snapshot(&tx, pending)?;
            (snapshot, rejections, chrono::Utc::now().to_rfc3339())
        };
        let mut file = tempfile::NamedTempFile::new()?;
        file.write_all(&serde_json::to_vec(&snapshot)?)?;
        file.flush()?;
        let response = self.character_worker_pool.with(config,&cache,stop.clone(),false,|worker,ready| {
            if ready["s36FeatureId"] != policy.feature_id || !self.augmentation_idle_allowed(&stop)? {return Ok(Value::Null);}
            worker.send(&json!({"type":"s36_shadow","initialImport":work.initial_import,"assetId":pending.asset_id,"hash":pending.content_hash,"path":source.path(),"mediaKind":"image","snapshotPath":file.path(),"featureId":policy.feature_id,"targets":pending.outcomes.keys().collect::<Vec<_>>(),"scoredAt":at}))?;
            worker.receive_while(std::time::Duration::from_secs(120), || self.augmentation_idle_allowed(&stop))
        })?;
        // Policy/cache/protocol refusals do not discard the resident native
        // augmenter. Only transport failure follows the pool's recovery path.
        if !self.augmentation_idle_allowed(&stop)? {
            return Err(Error::Stale);
        }
        if response["type"] != "s36_shadow_result" {
            return Err(Error::Worker(format!(
                "S36 shadow unavailable: {}",
                response["reason"]
            )));
        }
        source.verify(self)?;
        let mut c = self.connection()?;
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        // A newer generation cancels this result. Any error before commit,
        // including a busy cache, leaves the original work available.
        if !work.finish(&tx)? {
            return Ok(());
        }
        Cache::open(&self.root)?.record(pending, &policy, &response, rejections, &at)?;
        if pending.outcomes.is_empty() {
            tx.commit()?;
            return Ok(());
        }
        let ids = pending.outcomes.keys().cloned().collect::<Vec<_>>();
        let learning = self.learning_targets(&tx, &ids);
        let mut published =
            self.publish_s36_in(&tx, pending, &policy, &response, rejections, &learning)?;
        if work.initial_import && rejections >= policy.automatic_min_prior_manual_rejections {
            published += head::publish_live(self, &tx, pending, &response, &policy.version)?;
        }
        tx.commit()?;
        if published > 0 {
            eprintln!(
                "S36 automatic classification: {published} for {}",
                pending.asset_id
            );
        }
        Ok(())
    }

    pub(crate) fn unreviewed_s36_pairs(
        &self,
        series_id: &str,
    ) -> Result<BTreeMap<String, Vec<String>>> {
        let c = self.connection()?;
        let mut rows = c.prepare(
            "SELECT d.target_id,d.source_asset_id FROM character_decisions d
             JOIN character_targets t ON t.id=d.target_id
             WHERE t.series_classification_id=?1 AND d.origin='automatic' AND d.decision='accepted'
               AND json_extract(d.reference_snapshot,'$.prediction.engine')='s36'
               AND d.sequence=(SELECT MAX(x.sequence) FROM character_decisions x
                               WHERE x.target_id=d.target_id AND x.source_asset_id=d.source_asset_id)
             ORDER BY d.target_id,d.source_asset_id",
        )?;
        let found = rows
            .query_map([series_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (target, asset) in found {
            grouped.entry(target).or_default().push(asset);
        }
        Ok(grouped)
    }

    /// Rollback: clear S36-made automatic acceptances of one series that nobody has
    /// judged since, through the ordinary manual decision path. B36 and manual
    /// decisions are never touched. Returns the number cleared.
    pub fn clear_s36_automatic(&self, series_id: &str) -> Result<u64> {
        let pairs = self.unreviewed_s36_pairs(series_id)?;
        let mut cleared = 0;
        for (target_id, assets) in pairs {
            for chunk in assets.chunks(200) {
                let fingerprint = {
                    let c = self.connection()?;
                    self.read_character_target(&c, &target_id)?.fingerprint
                };
                cleared += self.record_character_decisions(super::characters::DecisionRequest {
                    target_id: target_id.clone(),
                    expected_fingerprint: fingerprint,
                    asset_ids: chunk.to_vec(),
                    decision: super::characters::DecisionKind::Cleared,
                    baseline_fingerprint: None,
                    scan_id: None,
                })?;
            }
        }
        Ok(cleared)
    }

    #[cfg(test)]
    pub(super) fn publish_s36(
        &self,
        pending: &Pending,
        policy: &Policy,
        response: &Value,
        rejections: u64,
        learning: &super::character_shadow_review::LearningTargets,
    ) -> Result<usize> {
        let mut c = self.connection()?;
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let count = self.publish_s36_in(&tx, pending, policy, response, rejections, learning)?;
        tx.commit()?;
        Ok(count)
    }

    /// Stage 3. For a character 학습 인식 places (see `LearningTargets`), an automatic verdict
    /// becomes an automatic acceptance. Any earlier decision for the pair (manual, automatic
    /// or cleared) wins, and scope and content are rechecked in this write transaction.
    ///
    /// Nothing is settled between the two recognizers: when 기본 인식 already placed another
    /// character on the same person, the pair stays an open 인식 추천 for a person to decide.
    fn publish_s36_in(
        &self,
        tx: &Connection,
        pending: &Pending,
        policy: &Policy,
        response: &Value,
        rejections: u64,
        learning: &super::character_shadow_review::LearningTargets,
    ) -> Result<usize> {
        let scores = response["scores"].as_object().ok_or(Error::Stale)?;
        let current: Option<String> = tx
            .query_row(
                "SELECT content_hash FROM assets WHERE id=?1 AND status='normal' AND media_kind='image'",
                [&pending.asset_id],
                |r| r.get(0),
            )
            .optional()?;
        if current.as_deref() != Some(pending.content_hash.as_str()) {
            return Ok(0);
        }
        // A late score must not silently settle a crossover or replace a manual placement.
        if super::character_active::managed(tx, &pending.asset_id)?
            || super::character_scope::has_manual_membership(tx, &pending.asset_id, true)?
            || tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_autotag_jobs j
                 JOIN character_autotag_evidence e ON e.asset_id=j.asset_id AND e.generation=j.generation
                 WHERE j.asset_id=?1 AND e.id GLOB 'autotag:crossover:*')",
                [&pending.asset_id], |r| r.get::<_, bool>(0),
            )?
        {
            return Ok(0);
        }
        let mut published = 0;
        // One person is one character: among confident S36 targets, each person crop
        // keeps only its closest character. Characters 학습 인식 does not place (yet) and
        // already-judged ones still take part, so they can block a look-alike, but only
        // open pairs of characters it places are written.
        let people = response["people"].as_array();
        let mut crop_map = response["crops"].as_object().cloned().unwrap_or_default();
        let autotag_targets = self.character_autotag_targets(tx, &pending.asset_id)?;
        let parsed_scores: BTreeMap<String, Option<f64>> = scores
            .iter()
            .map(|(id, val)| (id.clone(), val.as_f64().filter(|v| v.is_finite())))
            .collect();
        let series_by_target: BTreeMap<String, Option<String>> = autotag_targets
            .iter()
            .map(|t| (t.id.clone(), t.series_classification_id.clone()))
            .collect();
        let mut candidates = Vec::new();
        for target in autotag_targets {
            let Some(score) = parsed_scores.get(&target.id).copied().flatten() else {
                continue;
            };
            // The best score for another character may belong to an entirely
            // different person. Compare runners-up on this specific body only.
            let (score, peers) = if let Some(rows) = people {
                let Some(person) = rows.iter().find(|p| p["target"] == target.id) else {
                    continue;
                };
                if person["head"] != false
                    || person["revision"] != target.revision
                    || !person["hashes"].is_null()
                    || !provisional::supported(person)
                {
                    continue;
                }
                let d = person["distance"].as_f64().ok_or(Error::Stale)?;
                if d + 1e-6 < score {
                    continue;
                }
                crop_map.insert(target.id.clone(), person["crop"].clone());
                (
                    d,
                    serde_json::from_value::<Vec<f64>>(person["peers"].clone())?,
                )
            } else {
                (
                    score,
                    peer_scores_for(&target.id, &parsed_scores, Some(&series_by_target)),
                )
            };
            if policy.verdict_with_peers(Some(score), &peers, rejections) != "automatic" {
                continue;
            }
            // Without crop information (older worker) all candidates share one person.
            let crop = crop_map
                .get(&target.id)
                .and_then(Value::as_u64)
                .unwrap_or(u64::MAX);
            candidates.push((crop, score, target));
        }
        let mut winners: BTreeMap<u64, (f64, super::characters::Target)> = BTreeMap::new();
        for (crop, score, target) in candidates {
            if winners.get(&crop).is_none_or(|(best, _)| score < *best) {
                winners.insert(crop, (score, target));
            }
        }
        // Scores for distinct people in different series remain available to the
        // S36 review list. Do not let their processing order decide the series.
        if winners.values().filter_map(|(_, t)| t.series_classification_id.as_deref())
            .collect::<std::collections::BTreeSet<_>>().len() > 1
        {
            return Ok(0);
        }
        let crops = Some(&crop_map);
        for (score, target) in winners.into_values() {
            // Check current links again under the write lock. Characters without a
            // known PixAI name can still use their established manual gallery.
            let (linked, matched): (bool, bool) = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_target_tagger_tags m
                    JOIN tagger_character_vocabulary v ON v.tag=m.tag AND v.source='pixai'
                    WHERE m.target_id=?1),
                 EXISTS(SELECT 1 FROM character_target_tagger_tags m
                    JOIN tagger_character_vocabulary v ON v.tag=m.tag AND v.source='pixai'
                    JOIN asset_tagger_character_scores s ON s.tag=m.tag AND s.source='pixai'
                    JOIN asset_tagger_coverage a ON a.asset_id=s.asset_id AND a.source=s.source
                    WHERE m.target_id=?1 AND s.asset_id=?2 AND s.score>=?3)",
                params![target.id, pending.asset_id, super::auto_tags::CHARACTER_MIN_SCORE],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if !matched && (linked || !learning.owns(&target.id)) {
                continue;
            }
            // Only strong PixAI recommendations may reach automatic acceptance.
            let earlier: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_decisions WHERE target_id=?1 AND source_asset_id=?2)
                 OR EXISTS(SELECT 1 FROM character_tagger_candidates WHERE target_id=?1 AND asset_id=?2 AND asset_hash=?3
                           AND NOT (reason='recommendation' AND pixai_score>=0.85))",
                params![target.id, pending.asset_id, pending.content_hash],
                |r| r.get(0),
            )?;
            if earlier {
                continue;
            }
            if placed_by_base_on_same_person(tx, &pending.asset_id, &target.id, crops)? {
                continue;
            }
            let mut snapshot = json!({
                "scanId": null,
                "prediction": {
                    "engine": "s36",
                    "policyVersion": policy.version,
                    "featureId": policy.feature_id,
                    "knn3": score,
                    "priorManualRejections": rejections,
                    "automaticScope": true,
                    "taggerAgreement": matched,
                },
                "references": target.usable_references().collect::<Vec<_>>(),
            });
            // The person this acceptance was made on: an index into the image's detector boxes,
            // which `character_reference_regions::known_people_of_others` resolves later.
            if let Some(crop) = crops
                .and_then(|c| c.get(&target.id))
                .and_then(Value::as_u64)
            {
                snapshot["prediction"]["queryCrop"] = json!(crop);
                if let Some(person) =
                    people.and_then(|rows| rows.iter().find(|p| p["target"] == target.id))
                {
                    snapshot["prediction"]["personBounds"] = person["bounds"].clone();
                }
            }
            self.accept_s36_in(
                tx,
                &target,
                &pending.asset_id,
                &pending.content_hash,
                &snapshot,
            )?;
            published += 1;
        }
        Ok(published)
    }

    /// Shared automatic acceptance path. Membership is the character_relations view of this
    /// decision; inference never changes the user's saved folder or adds learning examples.
    pub(super) fn accept_s36_in(
        &self,
        tx: &Connection,
        target: &super::characters::Target,
        asset_id: &str,
        asset_hash: &str,
        snapshot: &Value,
    ) -> Result<()> {
        tx.execute(
            "INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
             VALUES(?1,?2,?2,?3,'accepted',?4,?5,'automatic',?6)",
            params![target.id, asset_id, asset_hash, target.fingerprint, serde_json::to_string(snapshot)?, chrono::Utc::now().to_rfc3339()],
        )?;
        // The accepted pair no longer belongs in the pending review queue.
        tx.execute(
            "DELETE FROM character_tagger_candidates WHERE target_id=?1 AND asset_id=?2 AND reason='recommendation'",
            params![target.id, asset_id],
        )?;
        super::character_autotag::refresh_character_review_state(tx, asset_id)?;
        self.character_changes
            .series_analysed(target.series_classification_id.as_deref());
        Ok(())
    }
}

/// Whether another character that is not placed by 학습 인식 holds an automatic acceptance of
/// the asset on the person `target_id` was matched to (or on a person nobody can tell apart).
/// Such a pair is left to a person: the two recognizers are never ranked here.
fn placed_by_base_on_same_person(
    tx: &Connection,
    asset_id: &str,
    target_id: &str,
    crops: Option<&serde_json::Map<String, Value>>,
) -> Result<bool> {
    let person = |target: &str| crops.and_then(|c| c.get(target)).and_then(Value::as_u64);
    let others = tx
        .prepare(
            "SELECT d.target_id FROM character_decisions d
             WHERE d.source_asset_id=?1 AND d.target_id<>?2 AND d.origin='automatic' AND d.decision='accepted'
               AND COALESCE(json_extract(d.reference_snapshot,'$.prediction.engine'),'')<>'s36'
               AND d.sequence=(SELECT MAX(x.sequence) FROM character_decisions x
                               WHERE x.target_id=d.target_id AND x.source_asset_id=d.source_asset_id)
               AND NOT EXISTS(SELECT 1 FROM character_targets t WHERE t.id=d.target_id AND t.role='extras')",
        )?
        .query_map(params![asset_id, target_id], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mine = person(target_id);
    Ok(others
        .iter()
        .any(|other| mine.is_none() || person(other).is_none_or(|theirs| Some(theirs) == mine)))
}

#[cfg(test)]
mod tests {
    use super::super::character_shadow_review::LearningTargets;
    use super::super::characters::{tests::Fixture, Target};
    use super::*;
    fn policy_file(root: &Path) -> std::path::PathBuf {
        let path = root.join("s36_policy.json");
        std::fs::write(
            &path,
            include_str!("../../../character-runtime/s36_policy.json"),
        )
        .unwrap();
        path
    }
    #[test]
    fn character_shadow_policy_validation_and_feature_binding() {
        let temp = tempfile::tempdir().unwrap();
        let path = policy_file(temp.path());
        let value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let id = value["feature_id"].as_str().unwrap();
        assert!(Policy::load(&path, id).is_ok());
        assert!(Policy::load(&path, &"f".repeat(64)).is_err());
        assert!(Policy::load(&temp.path().join("missing"), id).is_err());
        for (key, bad) in [
            ("version", json!("")),
            ("feature_id", json!("wrong")),
            ("scorer", json!("contrast")),
            ("automatic_max_knn3", json!(-1)),
            ("recommendation_max_knn3", json!(0)),
            ("automatic_min_prior_manual_rejections", json!(-1)),
            ("automatic_min_prior_manual_rejections", json!(2.5)),
        ] {
            let mut changed = value.clone();
            changed[key] = bad;
            std::fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
            assert!(Policy::load(&path, id).is_err(), "{key}");
        }
        std::fs::write(&path, b"{").unwrap();
        assert!(Policy::load(&path, id).is_err());
    }
    #[test]
    fn character_shadow_thresholds_guard_and_abstention() {
        let p = Policy {
            version: "v".into(),
            feature_id: "a".repeat(64),
            scorer: "knn3".into(),
            automatic_max_knn3: 0.13,
            recommendation_max_knn3: 0.15,
            automatic_min_prior_manual_rejections: 100,
            ..Default::default()
        };
        assert_eq!(p.verdict(Some(0.13), 100), "automatic");
        assert_eq!(p.verdict(Some(0.13), 99), "recommended");
        assert_eq!(p.verdict(Some(0.15), 100), "recommended");
        assert_eq!(p.verdict(Some(0.150001), 100), "none");
        assert_eq!(p.verdict(None, 100), "abstain");
        assert_eq!(p.verdict(Some(f64::NAN), 100), "abstain");
    }
    #[test]
    fn character_shadow_cache_upsert_is_atomic_and_never_writes_library_db() {
        let f = super::super::characters::tests::Fixture::new();
        let target = f.ready("Shadow");
        let c = f.library.connection().unwrap();
        c.execute_batch("PRAGMA query_only=ON").unwrap();
        let changes = c.total_changes();
        let pending = Pending {
            asset_id: "asset-5".into(),
            content_hash: "a".repeat(64),
            relative_path: "unused".into(),
            outcomes: BTreeMap::from([(target.id.clone(), "none".into())]),
            native_at: "2026-09-23T00:00:00Z".into(),
        };
        let (snapshot, count) = snapshot(&c, &pending).unwrap();
        assert_eq!(snapshot["targets"][0]["id"], target.id);
        assert_eq!(count, 0);
        let p: Policy =
            serde_json::from_str(include_str!("../../../character-runtime/s36_policy.json"))
                .unwrap();
        let mut response = json!({"type":"s36_shadow_result","assetId":pending.asset_id,"contentHash":pending.content_hash,"featureId":p.feature_id,"scores":{target.id.clone():0.1}});
        let mut cache = Cache::open(f.temp.path()).unwrap();
        response["localVisual"] = json!({target.id.clone(): {"distance":0.08,"crop":0,
            "margin":0.07,"marginCrop":0,"positiveGroups":4,"negativeGroups":3,"contested":false}});
        cache.record(&pending, &p, &response, 100, "first").unwrap();
        let visual_count = |c: &Connection| {
            c.query_row("SELECT COUNT(*) FROM local_visual_v1", [], |r| r.get::<_, i64>(0)).unwrap()
        };
        assert_eq!(visual_count(&cache.0), 1);
        response["localVisual"] = Value::Null;
        response["scores"][&target.id] = Value::Null;
        cache.record(&pending, &p, &response, 99, "second").unwrap();
        assert_eq!(visual_count(&cache.0), 0);
        let row: (i64, String, String) = cache
            .0
            .query_row("SELECT COUNT(*),verdict,scored_at FROM scores", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(row, (1, "abstain".into(), "second".into()));
        response["scores"]["foreign"] = json!(0.1);
        assert!(cache.record(&pending, &p, &response, 100, "bad").is_err());
        assert_eq!(c.total_changes(), changes);
        assert_eq!(
            c.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name='scores'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
        c.execute_batch("PRAGMA query_only=OFF").unwrap();
    }
    #[test]
    fn character_shadow_origin_upgrade_refuses_unknown_schema() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".cache/characters/s36_shadow.sqlite");
        let cache = Cache::open(temp.path()).unwrap();
        cache
            .0
            .execute_batch("ALTER TABLE scores DROP COLUMN origin; PRAGMA user_version=0;")
            .unwrap();
        drop(cache);
        let legacy = Connection::open(&path).unwrap();
        legacy.execute("INSERT INTO scores VALUES('a','hash','t',0.1,'automatic','v','f','none','n','s',100)", []).unwrap();
        assert!(!cache_has_origin(&legacy).unwrap());
        drop(legacy);
        let upgraded = Cache::open(temp.path()).unwrap();
        assert!(cache_has_origin(&upgraded.0).unwrap());
        assert_eq!(
            upgraded
                .0
                .query_row("SELECT origin FROM scores", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "live"
        );
        upgraded.0.execute_batch("PRAGMA user_version=2").unwrap();
        assert!(Cache::open(temp.path()).is_err());
        upgraded
            .0
            .execute_batch("PRAGMA user_version=1; ALTER TABLE scores ADD COLUMN future TEXT;")
            .unwrap();
        assert!(Cache::open(temp.path()).is_err());
    }

    #[test]
    fn character_shadow_backfill_cannot_replace_newer_live_row() {
        let temp = tempfile::tempdir().unwrap();
        let policy: Policy =
            serde_json::from_str(include_str!("../../../character-runtime/s36_policy.json"))
                .unwrap();
        let pending = Pending {
            asset_id: "a".into(),
            content_hash: "a".repeat(64),
            relative_path: "unused".into(),
            outcomes: BTreeMap::from([("t".into(), "none".into())]),
            native_at: "2026-01-01T00:00:00Z".into(),
        };
        let response = json!({"type":"s36_shadow_result","assetId":"a","contentHash":pending.content_hash,"featureId":policy.feature_id,"scores":{"t":0.1}});
        let mut cache = Cache::open(temp.path()).unwrap();
        cache
            .record(&pending, &policy, &response, 100, "2026-01-02T00:00:00Z")
            .unwrap();
        cache
            .record_origin(
                &pending,
                &policy,
                &response,
                0,
                "2026-01-01T00:00:00Z",
                "backfill",
            )
            .unwrap();
        assert_eq!(
            cache
                .0
                .query_row("SELECT origin,verdict FROM scores", [], |r| Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?
                )))
                .unwrap(),
            ("live".into(), "automatic".into())
        );
        cache
            .record_origin(
                &pending,
                &policy,
                &response,
                0,
                "2026-01-03T00:00:00Z",
                "backfill",
            )
            .unwrap();
        assert_eq!(
            cache
                .0
                .query_row("SELECT origin,verdict FROM scores", [], |r| Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?
                )))
                .unwrap(),
            ("backfill".into(), "recommended".into())
        );
    }
    fn s36_fixture() -> (
        super::super::characters::tests::Fixture,
        super::super::characters::Target,
        Policy,
        Pending,
    ) {
        let f = super::super::characters::tests::Fixture::new();
        let target = f.ready("S36");
        let policy = Policy {
            version: "s36-knn3-v2".into(),
            feature_id: "a".repeat(64),
            scorer: "knn3".into(),
            automatic_max_knn3: 0.1085,
            recommendation_max_knn3: 0.12,
            automatic_min_prior_manual_rejections: 100,
            ..Default::default()
        };
        let hash: String = f
            .library
            .connection()
            .unwrap()
            .query_row(
                "SELECT content_hash FROM assets WHERE id='asset-5'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let pending = Pending {
            asset_id: "asset-5".into(),
            content_hash: hash,
            relative_path: String::new(),
            outcomes: BTreeMap::from([(target.id.clone(), "none".into())]),
            native_at: "2026-09-24T00:00:00Z".into(),
        };
        (f, target, policy, pending)
    }
    fn response(pending: &Pending, target: &str, score: f64) -> Value {
        json!({"type":"s36_shadow_result","assetId":pending.asset_id,"contentHash":pending.content_hash,
               "featureId":"a".repeat(64),"queryAvailable":true,"scores":{target: score}})
    }
    #[test]
    fn separate_people_keep_the_other_estimate_after_automatic_placement() {
        use crate::library::{character_triage, home_editor::MemoEditor};
        let (f, first, mut policy, mut pending) = s36_fixture();
        let other = f.ready("Second");
        pending.outcomes.insert(other.id.clone(), "none".into());
        policy.margin_min_peers = Some(1);
        policy.automatic_min_peer_margin = Some(0.04);
        let result = json!({
            "type":"s36_shadow_result","assetId":pending.asset_id,
            "contentHash":pending.content_hash,"featureId":policy.feature_id,"queryAvailable":true,
            "scores":{first.id.clone():0.07,other.id.clone():0.08},
            "crops":{first.id.clone():0,other.id.clone():1},
            "people":[
                {"target":first.id,"revision":first.revision,"distance":0.07,"support":5,
                 "peers":[0.21],"crop":0,"head":false,"bounds":[2,2,40,80]},
                {"target":other.id,"revision":other.revision,"distance":0.08,"support":5,
                 "peers":[0.23],"crop":1,"head":false,"bounds":[52,2,90,80]}
            ]
        });
        Cache::open(f.library.root())
            .unwrap()
            .record(&pending, &policy, &result, 100, &pending.native_at)
            .unwrap();
        let read = || {
            character_triage::placements(
                &f.library.connection().unwrap(),
                f.library.root(),
                &f.series,
                None,
            )
            .unwrap()
            .into_iter()
            .find(|p| p.asset == pending.asset_id)
            .unwrap()
        };
        assert_eq!(read().estimates.len(), 2);
        let learning = LearningTargets::of([first.id.clone()]);
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &result, 100, &learning)
                .unwrap(),
            1
        );
        let mixed = read();
        assert_eq!(mixed.state, "confirmed");
        assert_eq!(mixed.target, first.id);
        assert_eq!(
            mixed.estimates,
            vec![(other.id.clone(), other.display_name.clone())]
        );
        let editor = MemoEditor(f.library.clone());
        let decide = |op| {
            editor
                .classify_photo(
                    &f.series,
                    &pending.asset_id,
                    "estimated",
                    &other.id,
                    &pending.content_hash,
                    op,
                )
                .unwrap()
        };
        let token = decide("accept");
        assert_eq!(read().count, 2);
        assert!(read().estimates.is_empty());
        editor.undo_classification(token).unwrap();
        assert_eq!(read(), mixed);
        decide("reject");
        assert!(read().estimates.is_empty());
        assert_eq!(read().target, first.id);
    }

    #[test]
    fn manual_examples_can_only_suggest_and_a_correction_retires_the_guess() {
        use crate::library::{
            character_triage, character_workflow::ManualCharacterRequest, home_editor::MemoEditor,
        };
        let (f, automatic, policy, pending) = s36_fixture();
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
                [&f.series],
            )
            .unwrap();
        let manual = f
            .library
            .create_manual_character(ManualCharacterRequest {
                display_name: "One example".into(),
                series_id: f.series.clone(),
                asset_ids: vec!["asset-6".into()],
            })
            .unwrap();
        let db = f.library.connection().unwrap();
        let (data, _) = snapshot(&db, &pending).unwrap();
        assert_eq!(data["targets"].as_array().unwrap().len(), 1);
        let examples = &data["provisional"][&manual.id];
        assert_eq!(examples.as_array().unwrap().len(), 1);
        let mut result = response(&pending, &automatic.id, 0.4);
        result["provisional"] = json!({"target":manual.id, "hashes":examples});
        let mut cache = Cache::open(f.library.root()).unwrap();
        cache
            .record(&pending, &policy, &result, 100, &pending.native_at)
            .unwrap();
        let read = |db: &Connection| {
            character_triage::placements(db, f.library.root(), &f.series, Some("asset-5"))
                .unwrap()
                .pop()
                .unwrap()
        };
        let guess = read(&db);
        assert_eq!(guess.state, "estimated");
        assert_eq!(guess.target, manual.id);
        assert_eq!(guess.count, 0);
        db.execute("INSERT INTO character_reference_exclusions(target_id,asset_id,created_at) VALUES(?1,'asset-6','now')", [&manual.id]).unwrap();
        assert_eq!(read(&db).state, "unclassified");
        db.execute(
            "DELETE FROM character_reference_exclusions WHERE target_id=?1",
            [&manual.id],
        )
        .unwrap();
        drop(db);
        let editor = MemoEditor(f.library.clone());
        editor
            .classify_photo(
                &f.series,
                "asset-5",
                "estimated",
                &manual.id,
                &guess.hash,
                "reject",
            )
            .unwrap();
        assert_eq!(read(&f.library.connection().unwrap()).state, "unclassified");
    }

    #[test]
    fn head_import_rechecks_late_pixai_once_and_never_promotes_rescans() {
        use super::super::character_shadow_queue as queue;
        let (f, target, policy, mut pending) = s36_fixture();
        super::super::tagger_review::tests::signals(&f, &target, 0.10, 0.0);
        let c = f.library.connection().unwrap();
        pending.relative_path = c.query_row("SELECT relative_path FROM assets WHERE id='asset-5'", [], |r|r.get(0)).unwrap();
        c.execute("INSERT OR REPLACE INTO character_autotag_jobs
            (asset_id,generation,content_hash,relative_path,classification_ids,state,review_state,updated_at,cause)
            VALUES('asset-5',1,?1,?2,'[]','completed','unresolved',?3,'ingestion')",
            params![pending.content_hash,pending.relative_path,pending.native_at]).unwrap();
        queue::enqueue(&c,&pending,Some(1)).unwrap();
        drop(c);
        let c = f.library.connection().unwrap();
        let work = queue::next(&c).unwrap().unwrap();
        assert!(work.initial_import);
        assert_eq!(work.pending.outcomes,pending.outcomes);
        assert!(work.finish(&c).unwrap());
        let mut data = response(&pending, &target.id, 0.38);
        data["localVisual"] = json!({target.id.clone():{"headMatches":[{
            "tag":"alice","score":0.98,"work":"story","workScore":0.93,"workTags":["story"],
            "generic":false,"distinct":true,"distance":0.11,"gap":0.04,"support":5,
            "bounds":[5,8,70,90],"revision":target.revision,"series":f.series
        }]}});
        Cache::open(f.temp.path()).unwrap().record(&pending,&policy,&data,100,&pending.native_at).unwrap();
        assert_eq!(head::publish_live(&f.library,&c,&pending,&data,&policy.version).unwrap(),0);
        c.execute("UPDATE asset_tagger_character_scores SET score=0.95 WHERE source='pixai'",[]).unwrap();
        c.execute("UPDATE character_autotag_jobs SET cause='reconsideration' WHERE asset_id='asset-5'",[]).unwrap();
        assert_eq!(f.library.publish_agreed_pairs_in(&c).unwrap(),0);
        c.execute("UPDATE character_autotag_jobs SET cause='ingestion' WHERE asset_id='asset-5'",[]).unwrap();
        assert_eq!(f.library.publish_agreed_pairs_in(&c).unwrap(),1);
        assert_eq!(f.library.publish_agreed_pairs_in(&c).unwrap(),0);
    }

    #[test]
    fn live_pixai_and_s36_can_place_before_personal_learning() {
        let (f, target, policy, pending) = s36_fixture();
        super::super::tagger_review::tests::signals(&f, &target, 0.92, 0.0);
        let mut result = response(&pending, &target.id, 0.05);
        result["localVisual"] = json!({target.id.clone(): {"harukaScore": 0.99}});
        let publish = || {
            f.library
                .publish_s36(&pending, &policy, &result, 100, &LearningTargets::default())
                .unwrap()
        };
        let c = f.library.connection().unwrap();
        let (data, _) = snapshot(&c, &pending).unwrap();
        assert_eq!(data["localQuery"]["pixai"][&target.id], 0.92);
        c.execute("UPDATE asset_tagger_character_scores SET score=0.12 WHERE source='pixai'", [])
            .unwrap();
        drop(c);
        assert_eq!(publish(), 0);
        f.library
            .connection()
            .unwrap()
            .execute("UPDATE asset_tagger_character_scores SET score=0.92 WHERE source='pixai'", [])
            .unwrap();
        assert_eq!(publish(), 1);
    }

    #[test]
    fn s36_publication_tagger_agreement_requires_automatic_verdict() {
        let (f, target, policy, pending) = s36_fixture();
        let s36 = LearningTargets::of([target.id.clone()]);
        for (reason, pixai, canary, score, rejections, accepted) in [
            ("recommendation", 0.85, 0.85, 0.05, 100, true),
            ("recommendation", 0.9, 0.9, 0.11, 100, false),
            ("recommendation", 0.9, 0.9, 0.9, 100, false),
            ("recommendation", 0.9, 0.9, 0.05, 99, false),
            ("recommendation", 0.9, 0.0, 0.05, 100, true),
            ("recommendation", 0.849, 0.9, 0.05, 100, false),
            ("veto", 0.2, 0.2, 0.05, 100, false),
            ("veto", 0.9, 0.9, 0.05, 100, false),
        ] {
            let c = f.library.connection().unwrap();
            // Reuse the migrated fixture, resetting only this test pair between cases.
            c.execute(
                "DELETE FROM character_tagger_candidates WHERE target_id=?1 AND asset_id=?2",
                params![target.id, pending.asset_id],
            )
            .unwrap();
            c.execute(
                "DELETE FROM character_decisions WHERE target_id=?1 AND source_asset_id=?2",
                params![target.id, pending.asset_id],
            )
            .unwrap();
            c.execute(
                "INSERT INTO character_tagger_candidates(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at)
                 VALUES(?1,?2,?3,?4,?5,?6,'now')",
                params![target.id, pending.asset_id, pending.content_hash, reason, pixai, canary],
            ).unwrap();
            drop(c);
            assert_eq!(f.library.tagger_review_counts().unwrap().total, 1);
            assert_eq!(
                f.library
                    .publish_s36(
                        &pending,
                        &policy,
                        &response(&pending, &target.id, score),
                        rejections,
                        &s36,
                    )
                    .unwrap(),
                usize::from(accepted),
                "{reason}, pixai={pixai}, canary={canary}, score={score}, rejections={rejections}",
            );
            let expected_pending = i64::from(!accepted);
            assert_eq!(
                f.library
                    .connection()
                    .unwrap()
                    .query_row("SELECT COUNT(*) FROM character_tagger_pending", [], |r| {
                        r.get::<_, i64>(0)
                    })
                    .unwrap(),
                expected_pending,
            );
            let counts = f.library.tagger_review_counts().unwrap();
            assert_eq!(counts.total, expected_pending);
            assert_eq!(
                counts.recommendation,
                i64::from(!accepted && reason == "recommendation")
            );
            assert_eq!(counts.veto, i64::from(!accepted && reason == "veto"));
            assert_eq!(
                f.library.tagger_review_items().unwrap().len(),
                usize::from(!accepted)
            );
            assert_eq!(
                f.library
                    .character_relations_for_asset(&pending.asset_id)
                    .unwrap(),
                if accepted {
                    vec![target.id.clone()]
                } else {
                    vec![]
                },
            );
            let c = f.library.connection().unwrap();
            let decisions = c.prepare(
                "SELECT decision,origin,json_extract(reference_snapshot,'$.prediction.engine')
                 FROM character_decisions WHERE target_id=?1 AND source_asset_id=?2 ORDER BY sequence",
            ).unwrap().query_map(params![target.id, pending.asset_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            }).unwrap().collect::<std::result::Result<Vec<_>, _>>().unwrap();
            assert_eq!(
                decisions,
                if accepted {
                    vec![("accepted".into(), "automatic".into(), "s36".into())]
                } else {
                    vec![]
                }
            );
        }
    }
    #[test]
    fn s36_publication_tagger_agreement_never_overrides_existing_decisions() {
        let (f, target, policy, pending) = s36_fixture();
        let s36 = LearningTargets::of([target.id.clone()]);
        for origin in ["manual", "automatic"] {
            for decision in ["accepted", "rejected", "cleared"] {
                let c = f.library.connection().unwrap();
                c.execute(
                    "DELETE FROM character_tagger_candidates WHERE target_id=?1 AND asset_id=?2",
                    params![target.id, pending.asset_id],
                )
                .unwrap();
                c.execute(
                    "DELETE FROM character_decisions WHERE target_id=?1 AND source_asset_id=?2",
                    params![target.id, pending.asset_id],
                )
                .unwrap();
                c.execute(
                    "INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
                     VALUES(?1,?2,?2,?3,?4,?5,'{}',?6,'before')",
                    params![target.id, pending.asset_id, pending.content_hash, decision, target.fingerprint, origin],
                ).unwrap();
                let sequence = c.last_insert_rowid();
                // Keep an agreement candidate present even for manual decisions,
                // whose insert trigger would otherwise consume an earlier candidate.
                c.execute(
                    "INSERT INTO character_tagger_candidates(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at)
                     VALUES(?1,?2,?3,'recommendation',0.9,0.9,'now')",
                    params![target.id, pending.asset_id, pending.content_hash],
                ).unwrap();
                drop(c);
                assert_eq!(
                    f.library
                        .publish_s36(
                            &pending,
                            &policy,
                            &response(&pending, &target.id, 0.05),
                            100,
                            &s36
                        )
                        .unwrap(),
                    0,
                    "{origin} {decision}",
                );
                let c = f.library.connection().unwrap();
                let decisions = c.prepare(
                    "SELECT sequence,decision,origin,reference_snapshot FROM character_decisions
                     WHERE target_id=?1 AND source_asset_id=?2 ORDER BY sequence",
                ).unwrap().query_map(params![target.id, pending.asset_id], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?))
                }).unwrap().collect::<std::result::Result<Vec<_>, _>>().unwrap();
                drop(c);
                assert_eq!(
                    decisions,
                    vec![(sequence, decision.into(), origin.into(), "{}".into())]
                );
                assert_eq!(
                    f.library
                        .character_relations_for_asset(&pending.asset_id)
                        .unwrap(),
                    if decision == "accepted" {
                        vec![target.id.clone()]
                    } else {
                        vec![]
                    },
                );
                assert_eq!(
                    f.library.tagger_review_counts().unwrap().total,
                    i64::from(decision == "cleared")
                );
            }
        }
    }
    #[test]
    fn s36_publication_accepts_only_confident_unjudged_pairs_of_learning_characters_and_rolls_back()
    {
        let (f, target, policy, pending) = s36_fixture();
        let mut s36 = LearningTargets::default();
        let confident = response(&pending, &target.id, 0.05);
        // 학습 인식 places nobody here: nothing is published.
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &confident, 100, &s36)
                .unwrap(),
            0
        );
        s36 = LearningTargets::of([target.id.clone()]);
        // Below the guard or above the threshold: nothing is published.
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &confident, 99, &s36)
                .unwrap(),
            0
        );
        let unsure = response(&pending, &target.id, 0.11);
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &unsure, 100, &s36)
                .unwrap(),
            0
        );
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &confident, 100, &s36)
                .unwrap(),
            1
        );
        let (origin, engine): (String, String) = f.library.connection().unwrap().query_row(
            "SELECT origin,json_extract(reference_snapshot,'$.prediction.engine') FROM character_decisions WHERE target_id=?1 AND source_asset_id='asset-5' ORDER BY sequence DESC LIMIT 1",
            [&target.id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((origin.as_str(), engine.as_str()), ("automatic", "s36"));
        assert_eq!(
            f.library.character_relations_for_asset("asset-5").unwrap(),
            vec![target.id.clone()]
        );
        // An earlier decision always wins; publishing again changes nothing.
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &confident, 100, &s36)
                .unwrap(),
            0
        );
        // Rollback clears it through the manual path, and S36 does not re-add it.
        assert_eq!(f.library.clear_s36_automatic(&f.series).unwrap(), 1);
        assert!(f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .is_empty());
        assert_eq!(f.library.clear_s36_automatic(&f.series).unwrap(), 0);
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &confident, 100, &s36)
                .unwrap(),
            0
        );
    }
    #[test]
    fn s36_publication_skips_changed_content() {
        let (f, target, policy, mut pending) = s36_fixture();
        let s36 = LearningTargets::of([target.id.clone()]);
        pending.content_hash = "b".repeat(64);
        let confident = response(&pending, &target.id, 0.05);
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &confident, 100, &s36)
                .unwrap(),
            0
        );
    }
    #[test]
    fn s36_publication_gives_one_person_crop_only_its_closest_character() {
        let (f, target, policy, mut pending) = s36_fixture();
        let other = f.ready("Look-alike");
        pending.outcomes.insert(other.id.clone(), "none".into());
        let s36 = LearningTargets::of([target.id.clone()]);
        let same = json!({"type":"s36_shadow_result","assetId":pending.asset_id,"contentHash":pending.content_hash,
            "featureId":"a".repeat(64),"queryAvailable":true,
            "scores":{target.id.clone(): 0.05, other.id.clone(): 0.10},
            "crops":{target.id.clone(): 0, other.id.clone(): 0}});
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &same, 100, &s36)
                .unwrap(),
            1
        );
        assert_eq!(
            f.library.character_relations_for_asset("asset-5").unwrap(),
            vec![target.id.clone()]
        );
        // The person the acceptance was made on is recorded as an index into the image boxes.
        let crop: i64 = f.library.connection().unwrap().query_row(
            "SELECT json_extract(reference_snapshot,'$.prediction.queryCrop') FROM character_decisions WHERE target_id=?1 AND source_asset_id='asset-5'",
            [&target.id], |r| r.get(0)).unwrap();
        assert_eq!(crop, 0);
    }
    #[test]
    fn s36_publication_accepts_two_characters_on_two_people_and_a_closer_base_character_still_blocks(
    ) {
        let (f, target, policy, mut pending) = s36_fixture();
        let other = f.ready("Second");
        pending.outcomes.insert(other.id.clone(), "none".into());
        // The closer character is not placed by 학습 인식 (yet): it still wins its person.
        let only_other = LearningTargets::of([other.id.clone()]);
        let same = json!({"type":"s36_shadow_result","assetId":pending.asset_id,"contentHash":pending.content_hash,
            "featureId":"a".repeat(64),"queryAvailable":true,
            "scores":{target.id.clone(): 0.05, other.id.clone(): 0.10},
            "crops":{target.id.clone(): 0, other.id.clone(): 0}});
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &same, 100, &only_other)
                .unwrap(),
            0
        );
        let both = LearningTargets::of([target.id.clone(), other.id.clone()]);
        let two = json!({"type":"s36_shadow_result","assetId":pending.asset_id,"contentHash":pending.content_hash,
            "featureId":"a".repeat(64),"queryAvailable":true,
            "scores":{target.id.clone(): 0.05, other.id.clone(): 0.10},
            "crops":{target.id.clone(): 0, other.id.clone(): 1}});
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &two, 100, &both)
                .unwrap(),
            2
        );
    }
    /// 기본 인식 placed `base` on the asset; nothing is ranked between the recognizers.
    fn base_places(f: &Fixture, base: &Target, asset: &str, hash: &str) {
        f.library.connection().unwrap().execute(
            "INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
             VALUES(?1,?2,?2,?3,'accepted',?4,'{\"prediction\":{\"distance\":0.1}}','automatic','2026-09-24T00:00:00Z')",
            params![base.id, asset, hash, base.fingerprint],
        ).unwrap();
    }
    #[test]
    fn s36_publication_leaves_a_person_basic_recognition_already_placed_to_a_human() {
        let (f, target, policy, mut pending) = s36_fixture();
        let base = f.ready("Base");
        pending
            .outcomes
            .insert(base.id.clone(), "accepted_automatic".into());
        base_places(&f, &base, &pending.asset_id, &pending.content_hash);
        let learning = LearningTargets::of([target.id.clone()]);
        let result = |crops: Value| {
            json!({"type":"s36_shadow_result","assetId":pending.asset_id,"contentHash":pending.content_hash,
            "featureId":"a".repeat(64),"queryAvailable":true,
            "scores":{target.id.clone(): 0.05, base.id.clone(): 0.5}, "crops": crops})
        };
        // Both would claim the same person: nothing is written, the pair stays open.
        for crops in [
            json!({target.id.clone(): 0, base.id.clone(): 0}),
            json!({target.id.clone(): 0}),
        ] {
            assert_eq!(
                f.library
                    .publish_s36(&pending, &policy, &result(crops), 100, &learning)
                    .unwrap(),
                0
            );
        }
        let mut older = result(json!({}));
        older.as_object_mut().unwrap().remove("crops");
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &older, 100, &learning)
                .unwrap(),
            0
        );
        assert_eq!(
            f.library.character_relations_for_asset("asset-5").unwrap(),
            vec![base.id.clone()]
        );
        // Another person in the image: both placements stand.
        let apart = result(json!({target.id.clone(): 0, base.id.clone(): 1}));
        assert_eq!(
            f.library
                .publish_s36(&pending, &policy, &apart, 100, &learning)
                .unwrap(),
            1
        );
        let mut related = f.library.character_relations_for_asset("asset-5").unwrap();
        related.sort();
        let mut expected = vec![base.id.clone(), target.id.clone()];
        expected.sort();
        assert_eq!(related, expected);
    }

    #[test]
    fn s36_v3_margin_policy_blocks_style_bias_and_recovers_distinct_matches() {
        let policy_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../character-runtime/s36_policy.json");
        let feature_id = "e4be203d4030b1e58ff6b4577476701d438bfe3902d712cd9b03655a717eba9f";
        let policy = Policy::load(&policy_path, feature_id).unwrap();
        assert_eq!(policy.version, "s36-knn3-v3");

        // Style-bias false positive: close absolute distance, but peers are just as close.
        assert_eq!(
            policy.verdict_with_peers(Some(0.08), &[0.085, 0.09, 0.095], 100),
            "none"
        );
        // Distinct match at relaxed distance: beats 2nd peer by >=0.02 and median by >=0.07.
        assert_eq!(
            policy.verdict_with_peers(Some(0.14), &[0.17, 0.22, 0.25], 100),
            "automatic"
        );
        // Cold-start guard still demotes automatic to recommended when rejections < 100.
        assert_eq!(
            policy.verdict_with_peers(Some(0.14), &[0.17, 0.22, 0.25], 99),
            "recommended"
        );
        // Two-character image: 2nd peer is also close (m_2nd < 0.02), but median margin >= 0.08 keeps recommendation.
        assert_eq!(
            policy.verdict_with_peers(Some(0.11), &[0.115, 0.22, 0.24, 0.25], 100),
            "recommended"
        );
        // Small series (<2 peers): falls back to 0.10 / 0.12 thresholds.
        assert_eq!(policy.verdict_with_peers(Some(0.095), &[0.20], 100), "automatic");
        assert_eq!(policy.verdict_with_peers(Some(0.115), &[0.20], 100), "recommended");
        assert_eq!(policy.verdict_with_peers(Some(0.14), &[0.20], 100), "none");
        assert_eq!(policy.verdict_with_peers(None, &[0.20, 0.25], 100), "abstain");
    }
}
