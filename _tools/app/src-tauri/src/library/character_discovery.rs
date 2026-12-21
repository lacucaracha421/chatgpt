//! Read-only discovery. A user-approved selection is rechecked inside the creation transaction.
use super::{
    character_sources::Source,
    character_worker::{RuntimeConfig, Worker},
    character_workflow::ManualCharacterRequest,
    characters::{DecisionKind, DecisionRequest, Error, Result, Target},
    Library,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
mod inbox;
mod names;
pub use inbox::Inbox;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Example {
    pub asset_id: String,
    pub content_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default)]
    pub membership_only: bool,
}

struct Candidate {
    series: String,
    name: String,
    example: Example,
    path: String,
    pdq: Option<String>,
    url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    series_id: String,
    series_name: String,
    images: Vec<Example>,
    series_index: usize,
    #[serde(flatten)]
    names: names::GroupNames,
    #[serde(flatten)]
    ranking: Ranking,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovery {
    eligible: usize,
    usable: usize,
    groups: Vec<Group>,
    targets: Vec<names::Destination>,
    named: bool,
    skipped: usize,
    people: Vec<(String, String, Example, String)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub series_id: String,
    pub display_name: String,
    pub images: Vec<Example>,
    pub existing: Option<Existing>,
    pub link_tag: Option<String>,
    #[serde(default)]
    pub group_id: Option<String>,
}

#[derive(Deserialize)]
pub struct Existing {
    id: String,
    revision: i64,
}

fn candidates(c: &Connection) -> rusqlite::Result<Vec<Candidate>> {
    candidates_for(c, None)
}

// Remembering a tag on the first group can move a sibling into the known queue.
// Permit that sibling only when the user appends to the same linked target.
fn candidates_for(c: &Connection, append_to: Option<&str>) -> rusqlite::Result<Vec<Candidate>> {
    c.prepare(include_str!("character_discovery.sql"))?
        .query_map([append_to], |r| {
            Ok(Candidate {
                series: r.get(0)?,
                name: r.get(1)?,
                example: Example {
                    asset_id: r.get(2)?,
                    content_hash: r.get(3)?,
                    tag: None,
                    membership_only: false,
                },
                path: r.get(4)?,
                pdq: r.get(5)?,
                url: r.get(6)?,
            })
        })?
        .collect()
}

#[derive(Deserialize)]
struct Reply {
    count: usize,
    usable: Option<usize>,
    groups: Option<Vec<Vec<usize>>>,
    representatives: Option<Vec<usize>>,
    #[serde(default)]
    details: Vec<names::Detail>,
    #[serde(default)]
    skipped: usize,
    #[serde(default)]
    people: Vec<(usize, String, bool)>,
}

#[derive(Default, Deserialize, Serialize)]
struct Ranking {
    nearest: Vec<usize>,
    strong: usize,
}

impl Library {
    pub fn discover_characters(&self, config: RuntimeConfig, named: bool) -> Result<Discovery> {
        self.compare_candidates(
            config,
            named,
            self.read_without_lock(|c| Ok(candidates(c)?))?,
            Default::default(),
        )
    }

    // Save-time discovery and the series menu share the same candidate snapshot.
    // Never hold the catalog lock across a Python request. Registrations revalidate
    // the selected hashes in their own transaction.
    pub(super) fn discover_series(
        &self,
        config: RuntimeConfig,
        id: &str,
        named: bool,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<serde_json::Value> {
        use std::sync::Mutex;
        type Key = (std::path::PathBuf, String, bool, Vec<(String, String)>);
        static RECENT: Mutex<Vec<(Key, serde_json::Value)>> = Mutex::new(Vec::new());
        let entries = self.read_without_lock(|db| {
            let unknown = super::character_triage::placements(db, self.root(), id, None)?
                .into_iter()
                .filter(|p| p.state == "unclassified")
                .map(|p| p.asset)
                .collect::<BTreeSet<_>>();
            Ok(candidates(db)?
                .into_iter()
                .filter(|r| r.series == id && unknown.contains(&r.example.asset_id))
                .collect::<Vec<_>>())
        })?;
        let key = (
            self.root().to_owned(),
            id.to_owned(),
            named,
            entries
                .iter()
                .map(|r| (r.example.asset_id.clone(), r.example.content_hash.clone()))
                .collect(),
        );
        let mut cache = RECENT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, value)) = cache.iter().find(|(k, _)| k == &key) {
            let mut result = value.clone();
            drop(cache);
            result["targets"] =
                serde_json::to_value(self.read_without_lock(|c| Ok(names::destinations(c)?))?)?;
            return Ok(result);
        }
        let result = if entries.is_empty() {
            Discovery {
                named,
                ..Discovery::default()
            }
        } else {
            self.compare_candidates(config, named, entries, stop)?
        };
        let value = serde_json::to_value(result)?;
        cache.retain(|(k, _)| k.0 != key.0 || k.1 != key.1);
        if cache.len() >= 6 {
            cache.remove(0);
        }
        cache.push((key, value.clone()));
        Ok(value)
    }

    fn compare_candidates(
        &self,
        mut config: RuntimeConfig,
        named: bool,
        entries: Vec<Candidate>,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<Discovery> {
        if config.s36_shadow_disabled || config.shadow_model.is_none() {
            return Err(Error::Invalid("설정에서 S36 학습 인식을 켜 주세요."));
        }
        let mut series = BTreeMap::<String, Vec<Candidate>>::new();
        let mut result = Discovery {
            named,
            ..Discovery::default()
        };
        for row in entries {
            series.entry(row.series.clone()).or_default().push(row);
        }
        let cache = self.root.join(".cache/characters");
        let policy: serde_json::Value =
            serde_json::from_slice(&std::fs::read(config.sibling_script("s36_policy.json"))?)?;
        let features = cache
            .join("s36-augmentation-v1")
            .join(policy["feature_id"].as_str().ok_or(Error::Stale)?);
        config.script = config.sibling_script("character_discovery.py");
        let mut worker = Worker::start(&config, &cache, stop)?;
        for rows in series.values() {
            let series_start = result.groups.len();
            // Bound each distance matrix. Keep each source snapshot alive only for its request.
            for page in rows.chunks(2048) {
                result.eligible += page.len();
                if !named && page.len() < 2 {
                    continue;
                }
                let mut reply = None;
                let mut sent = 0;
                for batch in page.chunks(24) {
                    let mut snapshots = Vec::new();
                    let mut input = Vec::new();
                    for row in batch {
                        let h = &row.example.content_hash;
                        let mut source = None;
                        if !features.join(format!("{h}.npz")).is_file() {
                            if let Ok(file) = Source::capture(self, &row.path, h) {
                                source = Some(file.path());
                                snapshots.push(file);
                            }
                        }
                        input.push(json!([h, row.pdq, row.url, source]));
                    }
                    sent += input.len();
                    worker.send(&json!({"rows":input,"finish":sent==page.len(),"named":named}))?;
                    let output: Reply = serde_json::from_value(worker.receive()?)?;
                    if output.count != sent {
                        return Err(Error::Stale);
                    }
                    reply = Some(output);
                }
                let mut output = reply.ok_or(Error::Stale)?;
                if named {
                    let indices = output.representatives.take().ok_or(Error::Stale)?;
                    output = names::expand(self, &mut worker, page, &indices)?;
                    result.skipped += output.skipped;
                    for (index, tag, multiple) in output.people.drain(..) {
                        let row = page.get(index).ok_or(Error::Stale)?;
                        let mut example = row.example.clone();
                        example.membership_only = multiple;
                        result
                            .people
                            .push((row.series.clone(), row.name.clone(), example, tag));
                    }
                }
                let mut used = BTreeSet::new();
                let usable = output.usable.ok_or(Error::Stale)?;
                let groups = output.groups.ok_or(Error::Stale)?;
                if named && groups.len() != output.details.len() {
                    return Err(Error::Stale);
                }
                for (index, group) in groups.into_iter().enumerate() {
                    if !(2..=200).contains(&group.len()) {
                        return Err(Error::Stale);
                    }
                    let mut images = Vec::new();
                    for idx in group {
                        if !used.insert(idx) {
                            return Err(Error::Stale);
                        }
                        images.push(page.get(idx).ok_or(Error::Stale)?.example.clone());
                    }
                    let names = names::group_names(output.details.get(index), page, &images)?;
                    result.groups.push(Group {
                        names,
                        series_id: page[0].series.clone(),
                        series_name: page[0].name.clone(),
                        series_index: result.groups.len() - series_start,
                        ranking: Ranking::default(),
                        images,
                    });
                }
                if used.len() > usable || usable > page.len() {
                    return Err(Error::Stale);
                }
                result.usable += usable;
            }
            let current = &mut result.groups[series_start..];
            let count = current.len();
            if count > 0 {
                worker.send(&json!({"rank": count}))?;
                for group in current {
                    let ranking: Ranking = serde_json::from_value(worker.receive()?)?;
                    let mut seen = vec![false; count];
                    seen[group.series_index] = true;
                    if ranking.nearest.len() != count - 1
                        || ranking.strong > 3.min(count - 1)
                        || ranking
                            .nearest
                            .iter()
                            .any(|&n| n >= count || std::mem::replace(&mut seen[n], true))
                    {
                        return Err(Error::Stale);
                    }
                    group.ranking = ranking;
                }
            }
        }
        result
            .groups
            .sort_by_key(|g| std::cmp::Reverse(g.images.len()));
        result.targets = self.read_without_lock(|c| Ok(names::destinations(c)?))?;
        Ok(result)
    }

    pub(super) fn accept_discovery(
        &self,
        tx: &rusqlite::Transaction<'_>,
        id: &str,
        images: &[Example],
    ) -> Result<()> {
        for limited in [false, true] {
            let asset_ids: Vec<_> = images
                .iter()
                .filter(|i| i.membership_only == limited)
                .map(|i| i.asset_id.clone())
                .collect();
            if asset_ids.is_empty() {
                continue;
            }
            self.write_character_decisions(
                tx,
                DecisionRequest {
                    target_id: id.to_owned(),
                    expected_fingerprint: self.read_character_target(tx, id)?.fingerprint,
                    asset_ids,
                    decision: if limited {
                        DecisionKind::AcceptedMembershipOnly
                    } else {
                        DecisionKind::Accepted
                    },
                    baseline_fingerprint: None,
                    scan_id: None,
                },
            )?;
        }
        Ok(())
    }

    pub fn register_discovery(&self, request: Registration) -> Result<Target> {
        if request.images.is_empty() || request.images.len() > 200 {
            return Err(Error::Invalid("등록할 이미지를 1~200장 선택해 주세요."));
        }
        let ids = request.images.iter().map(|x| x.asset_id.clone()).collect();
        if let Some(existing) = request.existing {
            let mut c = self.connection()?;
            let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            validate_selection(&tx, &request.series_id, &request.images, Some(&existing.id))?;
            let target = self.read_character_target(&tx, &existing.id)?;
            if target.is_extras()
                || target.series_classification_id.as_ref() != Some(&request.series_id)
                || target.revision != existing.revision
                || target.display_name != request.display_name
            {
                return Err(Error::Stale);
            }
            self.accept_discovery(&tx, &existing.id, &request.images)?;
            if let Some(tag) = request.link_tag.as_deref() {
                remember(&tx, &existing.id, tag)?;
            }
            let result = self.read_character_target(&tx, &existing.id)?;
            tx.commit()?;
            self.character_changes.suggestion_inputs_changed();
            return Ok(result);
        }
        self.create_character_from_images(
            ManualCharacterRequest {
                series_id: request.series_id,
                display_name: request.display_name,
                asset_ids: ids,
            },
            Some((&request.images, request.link_tag.as_deref())),
            request.group_id.as_deref(),
        )
    }
}

pub(super) fn remember(c: &Connection, id: &str, tag: &str) -> Result<()> {
    if tag.is_empty() || tag.len() > 512 || tag.chars().any(char::is_whitespace)
        || c.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_target_tagger_tags WHERE tag=?1 AND target_id<>?2)
             OR EXISTS(SELECT 1 FROM character_suggestion_ignored_tags WHERE tag=?1)
             OR EXISTS(SELECT 1 FROM character_target_tagger_tag_exclusions WHERE tag=?1 AND target_id=?2)",
            [tag,id], |r| r.get::<_, bool>(0))? {
        return Err(Error::Invalid("이미 연결했거나 제외한 이름 태그예요. 태그 기억을 해제해 주세요."));
    }
    super::character_tagger_tags::explicitly_link(c, id, tag)
}

pub(super) fn validate_selection(
    c: &Connection,
    series: &str,
    images: &[Example],
    append_to: Option<&str>,
) -> Result<()> {
    let current = candidates_for(c, append_to)?
        .into_iter()
        .filter(|r| r.series == series)
        .map(|r| (r.example.asset_id, r.example.content_hash))
        .collect::<BTreeMap<_, _>>();
    let tagged = if images.iter().any(|i| i.tag.is_some()) {
        inbox::seeds(c, append_to)?
            .into_iter()
            .filter(|s| s.series_id == series)
            .map(|s| {
                (
                    (s.image.asset_id, s.image.tag),
                    (s.image.content_hash, s.image.membership_only),
                )
            })
            .collect::<BTreeMap<_, _>>()
    } else {
        BTreeMap::new()
    };
    if let Some(target) = append_to {
        for image in images {
            if inbox::decided(c, target, &image.asset_id)? {
                return Err(Error::Stale);
            }
        }
    }
    let mut seen = BTreeSet::new();
    if images.iter().any(|i| {
        !seen.insert(&i.asset_id)
            || if i.tag.is_some() {
                !tagged
                    .get(&(i.asset_id.clone(), i.tag.clone()))
                    .is_some_and(|(h, limited)| {
                        h == &i.content_hash && (!limited || i.membership_only)
                    })
            } else {
                current.get(&i.asset_id) != Some(&i.content_hash)
            }
    }) {
        return Err(Error::Invalid(
            "분류나 이미지가 변경됐어요. 다시 찾아 주세요.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{character_hub::Series, characters::tests::Fixture};

    fn registered() -> Fixture {
        let f = Fixture::new();
        f.library
            .save_character_series(Series {
                classification_id: f.series.clone(),
                hero_asset_id: None,
                auto_classify: true,
            })
            .unwrap();
        f
    }

    #[test]
    fn discovery_registers_only_checked_images_and_rejects_stale_groups() {
        let f = registered();
        let images = candidates(&f.library.connection().unwrap())
            .unwrap()
            .into_iter()
            .map(|r| r.example)
            .collect::<Vec<_>>();
        assert_eq!(images.len(), 6);
        let request = |name: &str, chosen: &[Example]| Registration {
            group_id: None,
            existing: None,
            link_tag: None,
            series_id: f.series.clone(),
            display_name: name.into(),
            images: chosen.to_vec(),
        };
        let target = f
            .library
            .register_discovery(request("New", &images[..5]))
            .unwrap();
        assert!(target.ready && !target.manual_only);
        assert_eq!(
            target
                .references
                .iter()
                .filter(|r| r.asset_id.is_some())
                .count(),
            5
        );
        assert!(f
            .library
            .register_discovery(request("Stale", &images[4..]))
            .is_err());
        assert!(f
            .library
            .character_relations_for_asset(&images[5].asset_id)
            .unwrap()
            .is_empty());
        let c = f.library.connection().unwrap();
        assert_eq!(candidates(&c).unwrap().len(), 1);
        assert_eq!(
            c.query_row("SELECT COUNT(*) FROM character_targets", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    fn tagged_fixture() -> (Fixture, Vec<Example>, Example) {
        let f = registered();
        let images: Vec<_> = candidates(&f.library.connection().unwrap())
            .unwrap()
            .into_iter()
            .map(|r| r.example)
            .collect();
        let c = f.library.connection().unwrap();
        c.execute(
            "INSERT INTO tagger_character_vocabulary VALUES('pixai','willow_(reverse:1999)')",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO asset_tagger_coverage VALUES(?1,'pixai')",
            [&images[2].asset_id],
        )
        .unwrap();
        c.execute(
            "INSERT INTO asset_tagger_character_scores VALUES(?1,'pixai','willow_(reverse:1999)',0.94)",
            [&images[2].asset_id],
        )
        .unwrap();
        let seeds = inbox::seeds(&c, None).unwrap();
        assert_eq!(seeds.len(), 1);
        assert!(seeds[0].image.membership_only);
        drop(c);
        (f, images, seeds[0].image.clone())
    }

    #[test]
    fn discovery_one_person_in_a_group_photo_does_not_supply_a_reference() {
        let (f, images, seed) = tagged_fixture();
        let seen = f.library.discovery_inbox().unwrap();
        assert_eq!(
            serde_json::to_value(seen).unwrap()["seeds"][0]["membershipOnly"],
            true
        );
        let target = f
            .library
            .register_discovery(Registration {
                series_id: f.series.clone(),
                display_name: "윌로우".into(),
                group_id: None,
                existing: None,
                link_tag: None,
                images: vec![seed.clone()],
            })
            .unwrap();
        assert!(target.manual_only && target.references.iter().all(|r| r.asset_id.is_none()));
        let c = f.library.connection().unwrap();
        assert!(inbox::decided(&c, &target.id, &images[2].asset_id).unwrap());
    }

    #[test]
    fn discovery_adds_checked_assets_to_the_linked_target_and_rejects_stale_edits() {
        let (f, images, seed) = tagged_fixture();
        let first = f
            .library
            .register_discovery(Registration {
                group_id: None,
                series_id: f.series.clone(),
                display_name: "윌로우".into(),
                images: images[..2].to_vec(),
                existing: None,
                link_tag: Some("willow_(reverse:1999)".into()),
            })
            .unwrap();
        let list = {
            let c = f.library.connection().unwrap();
            assert!(validate_selection(&c, &f.series, &images[2..4], None).is_err());
            names::destinations(&c).unwrap()
        };
        assert_eq!(
            serde_json::to_value(&list).unwrap()[0]["tags"][0],
            "willow_(reverse:1999)"
        );
        let add = |revision| Registration {
            group_id: None,
            series_id: f.series.clone(),
            display_name: first.display_name.clone(),
            images: vec![seed.clone(), images[3].clone()],
            existing: Some(Existing {
                id: first.id.clone(),
                revision,
            }),
            link_tag: None,
        };
        assert!(f
            .library
            .register_discovery(add(first.revision + 1))
            .is_err());
        let result = f.library.register_discovery(add(first.revision)).unwrap();
        assert_eq!(first.id, result.id);
        let c = f.library.connection().unwrap();
        assert!(inbox::seeds(&c, None).unwrap().is_empty());
        assert!(c.query_row("SELECT json_extract(reference_snapshot,'$.learningDisabled') FROM character_decisions WHERE target_id=?1 AND source_asset_id=?2",
            [&first.id,&images[2].asset_id],|r|r.get::<_,bool>(0)).unwrap());
        drop(c);
        assert!(f.library.register_discovery(add(first.revision)).is_err());
        assert_eq!(
            candidates(&f.library.connection().unwrap()).unwrap().len(),
            2
        );
    }

    #[test]
    #[ignore = "needs the character Python runtime"]
    fn discovery_worker_registers_a_small_group_without_auto_placement() {
        let f = registered();
        let python =
            std::path::PathBuf::from(std::env::var_os("LAKOMICS_CHARACTER_TEST_PYTHON").unwrap());
        let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../character-runtime");
        let policy: serde_json::Value =
            serde_json::from_str(include_str!("../../../character-runtime/s36_policy.json"))
                .unwrap();
        let dir = f
            .temp
            .path()
            .join(".cache/characters/s36-augmentation-v1")
            .join(policy["feature_id"].as_str().unwrap());
        std::fs::create_dir_all(&dir).unwrap();
        let hashes = candidates(&f.library.connection().unwrap())
            .unwrap()
            .into_iter()
            .map(|r| r.example.content_hash)
            .collect::<Vec<_>>();
        // A receipt for the synthetic cache only, inside the disposable fixture.
        let status = std::process::Command::new(&python)
            .current_dir(&runtime)
            .args(["-B", "-c", r#"
import json, numpy as np, sys
from pathlib import Path
from character_encoder import feature_id
p=Path(sys.argv[1])
(p.parents[3]/"s36-compatibility.json").write_text(json.dumps({feature_id():p.name}))
for i,h in enumerate(sys.argv[2:]):
    v=np.zeros((1,768),dtype='f')
    v[0,i//2]=1
    if i//2==1:
        v[0,0]=0.77
        v[0,1]=(1-0.77**2)**0.5
    if i//2==2:
        v[0,1]=0.6
        v[0,2]=0.8
    np.savez(p/(h+'.npz'),feature_id=p.name,content_hash=h,vectors=v,boxes=np.array([[0,0,50,50]]),fallback=False)
"#])
            .arg(dir)
            .args(hashes)
            .status()
            .unwrap();
        assert!(status.success());
        let found = f
            .library
            .discover_characters(
                RuntimeConfig {
                    performance: crate::performance::Profile::Laptop.budgets(),
                    python,
                    script: runtime.join("scan_worker.py"),
                    models: f.temp.path().into(),
                    augmentation_model: None,
                    shadow_model: Some(f.temp.path().join("not-used")),
                    s36_shadow_disabled: false,
                },
                false,
            )
            .unwrap();
        assert_eq!(found.groups.len(), 3);
        assert_eq!(found.groups[0].ranking.strong, 1);
        assert_eq!(found.groups[0].ranking.nearest, [1, 2]);
        // The third group has no strong recommendation. Rank its closer peer first anyway.
        assert_eq!(found.groups[2].ranking.strong, 0);
        assert_eq!(found.groups[2].ranking.nearest, [1, 0]);
        let result = f
            .library
            .register_discovery(Registration {
                group_id: None,
                existing: None,
                link_tag: None,
                series_id: f.series.clone(),
                display_name: "Pair".into(),
                images: found.groups[0].images.clone(),
            })
            .unwrap();
        assert!(result.manual_only && !result.ready);
        assert_eq!(
            result
                .references
                .iter()
                .filter(|r| r.asset_id.is_some())
                .count(),
            2
        );
    }
}
