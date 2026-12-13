//! Read-only discovery. A user-approved selection is rechecked inside the creation transaction.
use super::{
    character_sources::Source,
    character_worker::{RuntimeConfig, Worker},
    character_workflow::ManualCharacterRequest,
    characters::{Error, Result, Target},
    Library,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Example {
    pub asset_id: String,
    pub content_hash: String,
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
    ranking: Ranking,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Discovery {
    eligible: usize,
    usable: usize,
    groups: Vec<Group>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub series_id: String,
    pub display_name: String,
    pub images: Vec<Example>,
}

fn candidates(c: &Connection) -> rusqlite::Result<Vec<Candidate>> {
    c.prepare(include_str!("character_discovery.sql"))?
        .query_map([], |r| {
            Ok(Candidate {
                series: r.get(0)?,
                name: r.get(1)?,
                example: Example {
                    asset_id: r.get(2)?,
                    content_hash: r.get(3)?,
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
}

#[derive(Default, Deserialize, Serialize)]
struct Ranking {
    nearest: Vec<usize>,
    strong: usize,
}

impl Library {
    pub fn discover_characters(&self, mut config: RuntimeConfig) -> Result<Discovery> {
        if config.s36_shadow_disabled || config.shadow_model.is_none() {
            return Err(Error::Invalid("설정에서 S36 학습 인식을 켜 주세요."));
        }
        let mut series = BTreeMap::<String, Vec<Candidate>>::new();
        let mut result = Discovery::default();
        let entries = self.read_without_lock(|c| Ok(candidates(c)?))?;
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
        let mut worker = Worker::start(&config, &cache, Default::default())?;
        for rows in series.values() {
            let series_start = result.groups.len();
            // Bound each distance matrix. Keep each source snapshot alive only for its request.
            for page in rows.chunks(2048) {
                result.eligible += page.len();
                if page.len() < 2 {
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
                    worker.send(&json!({"rows":input,"finish":sent==page.len()}))?;
                    let output: Reply = serde_json::from_value(worker.receive()?)?;
                    if output.count != sent {
                        return Err(Error::Stale);
                    }
                    reply = Some(output);
                }
                let output = reply.ok_or(Error::Stale)?;
                let mut used = BTreeSet::new();
                let usable = output.usable.ok_or(Error::Stale)?;
                let groups = output.groups.ok_or(Error::Stale)?;
                for group in groups {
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
                    result.groups.push(Group {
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
        Ok(result)
    }

    pub fn register_discovery(&self, request: Registration) -> Result<Target> {
        let ids = request.images.iter().map(|x| x.asset_id.clone()).collect();
        self.create_character_from_images(
            ManualCharacterRequest {
                series_id: request.series_id,
                display_name: request.display_name,
                asset_ids: ids,
            },
            Some(&request.images),
        )
    }
}

pub(super) fn validate_selection(c: &Connection, series: &str, images: &[Example]) -> Result<()> {
    let current = candidates(c)?
        .into_iter()
        .filter(|r| r.series == series)
        .map(|r| (r.example.asset_id, r.example.content_hash))
        .collect::<BTreeMap<_, _>>();
    let mut seen = BTreeSet::new();
    if images
        .iter()
        .any(|i| !seen.insert(&i.asset_id) || current.get(&i.asset_id) != Some(&i.content_hash))
    {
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
            .discover_characters(RuntimeConfig {
                performance: crate::performance::Profile::Laptop.budgets(),
                python,
                script: runtime.join("scan_worker.py"),
                models: f.temp.path().into(),
                augmentation_model: None,
                shadow_model: Some(f.temp.path().join("not-used")),
                s36_shadow_disabled: false,
            })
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
