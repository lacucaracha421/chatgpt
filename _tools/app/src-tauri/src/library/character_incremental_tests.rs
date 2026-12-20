use super::super::characters::tests::Fixture;
use super::*;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

#[test]
fn augmentation_publication_is_additive_and_respects_manual_vetoes() {
    for mode in [
        "add",
        "off",
        "malformed",
        "gate",
        "compensated",
        "old_policy",
        "missing_policy",
        "collision",
        "wrong_crop",
        "rejected",
        "cleared",
        "rollback",
    ] {
        let f = Fixture::new();
        let a = f.ready("A");
        let b = f.ready("B");
        add_learned_reference(&f, &a.id);
        if matches!(mode, "rejected" | "cleared") {
            f.library
                .record_character_decisions(super::super::characters::DecisionRequest {
                    target_id: b.id.clone(),
                    expected_fingerprint: b.fingerprint.clone(),
                    asset_ids: vec!["asset-5".into()],
                    decision: if mode == "rejected" {
                        super::super::characters::DecisionKind::Rejected
                    } else {
                        super::super::characters::DecisionKind::Cleared
                    },
                    baseline_fingerprint: None,
                    scan_id: None,
                })
                .unwrap();
        }
        character_autotag::enqueue(
            &f.library.connection().unwrap(),
            "asset-5",
            character_autotag::Cause::Ingestion,
        )
        .unwrap();
        let job = f.library.claim_character_autotag().unwrap().unwrap();
        let mut c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        let context = f
            .library
            .character_autotag_context(&tx, &job, &"a".repeat(64))
            .unwrap();
        let boxes = json!([[0, 0, 40, 100], [60, 0, 100, 100]]);
        let predictions = context.targets.iter().map(|target| {
            let n = target.usable_references().count();
            let matched_box = if target.id == a.id { 0 } else { 1 };
            let votes = if target.id == a.id { 6 } else { 0 };
            let rows = (0..2).map(|index| {
                let distances = (0..n).map(|j| if index == matched_box && j < votes { 0.1 } else { 0.4 }).collect::<Vec<_>>();
                json!({"matchedReferences":if index == matched_box { (0..votes).collect::<Vec<_>>() } else { vec![] },"referenceDistances":distances})
            }).collect::<Vec<_>>();
            Prediction { target_id:target.id.clone(),result:ScanResult {asset_id:job.asset_id.clone(),content_hash:job.content_hash.clone(),state:if votes > 0 { "recommended" } else { "unmatched" }.into(),error:None,
                evidence:Some(json!({"passed":votes > 0,"wholeFallback":false,"queryBoxes":boxes,"evidence":rows,"baselineFingerprint":BASELINE,
                    "referenceHashes":target.usable_references().map(|r|r.asset_hash.clone()).collect::<Vec<_>>() }))}}
        }).collect::<Vec<_>>();
        let gate = json!({"enabled":true,"positive":2,"negative":2,"recovered":2,"false_positive":0,"threshold":0.6});
        let mut response = json!({"type":"augmentation_result","policyId":super::super::character_augmentation::RECALL_POLICY,"state":"ready","modelId":"b".repeat(64),"assetId":job.asset_id,"contentHash":job.content_hash,"queryBoxes":boxes,
            "gates":{a.id.clone():gate,b.id.clone():gate},"headDecision":{"unavailable_heads":{},"regions":[
                {"index":0,"state":"accepted_shadow","candidates":[a.id]}, {"index":1,"state":"accepted_shadow","candidates":[b.id]}]}});
        match mode {
            "malformed" => response["queryBoxes"] = json!([]),
            "gate" => response["gates"][&b.id]["false_positive"] = json!(1),
            "compensated" => {
                response["gates"][&b.id] = json!({"enabled":true,"positive":4,"negative":2,"recovered":4,"false_positive":1,"threshold":0.6})
            }
            "old_policy" => response["policyId"] = json!("strict-v1"),
            "missing_policy" => {
                response.as_object_mut().unwrap().remove("policyId");
            }
            "collision" => {
                response["headDecision"]["regions"][1]["candidates"] = json!([a.id, b.id]);
                response["headDecision"]["regions"][1]["state"] = json!("competing_characters");
            }
            "wrong_crop" => {
                response["headDecision"]["regions"][0]["candidates"] = json!([b.id]);
                response["headDecision"]["regions"][1]["candidates"] = json!([a.id]);
            }
            _ => {}
        }
        f.library
            .finalize_incremental_augmented(
                &tx,
                &job,
                &context,
                &predictions,
                &BTreeSet::new(),
                &BTreeSet::new(),
                (mode != "off").then_some(&response),
                &crate::library::character_shadow_review::LearningTargets::default(),
            )
            .unwrap();
        if mode == "rollback" {
            tx.rollback().unwrap();
        } else {
            tx.commit().unwrap();
        }
        drop(c);
        let relations = f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .into_iter()
            .collect::<BTreeSet<_>>();
        let expected = if mode == "rollback" {
            BTreeSet::new()
        } else if matches!(mode, "add" | "compensated") {
            BTreeSet::from([a.id.clone(), b.id.clone()])
        } else {
            BTreeSet::from([a.id.clone()])
        };
        assert_eq!(relations, expected, "{mode}");
        if mode == "add" {
            let snapshot: String = f.library.connection().unwrap().query_row("SELECT reference_snapshot FROM character_decisions WHERE target_id=?1 AND source_asset_id='asset-5' ORDER BY sequence DESC LIMIT 1", [&b.id], |r|r.get(0)).unwrap();
            let snapshot: Value = serde_json::from_str(&snapshot).unwrap();
            assert_eq!(
                snapshot["prediction"]["augmentation"]["modelId"],
                "b".repeat(64)
            );
        }
    }
}

#[test]
#[ignore = "requires explicit test Python; fake augmentation worker in TEMP"]
fn augmentation_idle_warmup_and_transport_failure_preserve_native() {
    for (fail, missing_pdq) in [(false, false), (true, false), (false, true)] {
        let f = Fixture::new();
        let a = f.ready("A");
        let b = f.ready("B");
        add_learned_reference(&f, &a.id);
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE assets SET perceptual_hash=zeroblob(64),perceptual_hash_quality=90",
                [],
            )
            .unwrap();
        if missing_pdq {
            let path = f.temp.path().join("assets/asset-5.png");
            image::RgbImage::from_fn(128, 128, |x, y| {
                image::Rgb([
                    (x * 17 + y * 31) as u8,
                    (x * 43 + y * 7) as u8,
                    (x * 11 + y * 53) as u8,
                ])
            })
            .save(&path)
            .unwrap();
            let hash: String = Sha256::digest(std::fs::read(&path).unwrap())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            f.library.connection().unwrap().execute(
                "UPDATE assets SET content_hash=?1,perceptual_hash=NULL,perceptual_hash_quality=NULL WHERE id='asset-5'",
                [&hash],
            ).unwrap();
        }
        let mut config = config(&f);
        config.augmentation_model = Some(f.temp.path().join("optional.onnx"));
        if fail {
            std::fs::write(f.temp.path().join("fail-optional"), "yes").unwrap();
        }
        std::fs::write(&config.script, r#"
import json,sys,pathlib
base='40246ab31230e100e9592811d032e7383959ad168c1c738520003993bf357199'
def emit(v): print(json.dumps(v),flush=True)
emit({'type':'ready','baselineFingerprint':base,'runtimeFingerprint':'a'*64,'augmentationAvailable':True})
refs=[]; snapshot=None; sid=None; loaded=0
boxes=[[0,0,40,100],[60,0,100,100]]
for line in sys.stdin:
 r=json.loads(line); kind=r['type']
 with pathlib.Path(__file__).with_suffix('.operations').open('a') as log: log.write(kind+'\n')
 if kind=='prepare':
  refs=[v['hash'] for v in r['references']];emit({'type':'prepared','referenceHashes':refs})
 elif kind=='load_query':
  emit({'type':'query_loaded','assetId':r['assetId'],'contentHash':r['hash']})
 elif kind=='compare_query':
  n=len(refs); region=0 if n==6 else 1; votes=6 if n==6 else 0
  rows=[{'matchedReferences':list(range(votes)) if i==region else [], 'referenceDistances':[.1 if i==region and j<votes else .4 for j in range(n)]} for i in range(2)]
  emit({'type':'result','assetId':r['assetId'],'contentHash':r['hash'],'baselineFingerprint':base,'referenceHashes':refs,'passed':votes>0,'distance':.1 if votes else .4,'wholeFallback':False,'queryBoxes':boxes,'evidence':rows})
 elif kind=='augmentation_prepare':
  snapshot=json.loads(pathlib.Path(r['snapshotPath']).read_text())
  assert all(isinstance(a['labels'],dict) and len(a['pdq'])==128 and pathlib.Path(a['path']).is_file() for a in snapshot['assets'])
  assert {ref['assetId'] for t in snapshot['targets'] for ref in t['references']} <= {a['id'] for a in snapshot['assets']}
  if sid!=r['snapshotId']: loaded=0
  sid=r['snapshotId']
  emit({'type':'augmentation_prepared','snapshotId':sid,'state':'ready' if loaded>=len(snapshot['assets']) else 'building','modelId':'b'*64})
 elif kind=='augmentation_step':
  loaded+=1;emit({'type':'augmentation_prepared','snapshotId':sid,'state':'ready' if loaded>=len(snapshot['assets']) else 'building','modelId':'b'*64})
 elif kind=='augment_query':
  assert len(r['queryIdentity']['pdq'])==128 and r['queryIdentity']['quality']>=50
  if pathlib.Path(__file__).with_name('fail-optional').exists(): sys.exit(7)
  regions=[]
  for i in range(2):
   tid=next(t['id'] for t in snapshot['targets'] if (len(t['references'])==6)==(i==0))
   regions.append({'index':i,'state':'accepted_shadow','candidates':[tid]})
  gates={t['id']:{'enabled':True,'positive':2,'negative':2,'recovered':2,'false_positive':0,'threshold':.6} for t in snapshot['targets']}
  emit({'type':'augmentation_result','policyId':'recall-tp-minus-2fp-v1','snapshotId':sid,'modelId':'b'*64,'assetId':r['assetId'],'contentHash':r['hash'],'state':'ready','queryBoxes':boxes,'gates':gates,'headDecision':{'regions':regions,'unavailable_heads':{}}})
 else: raise ValueError(kind)
"#).unwrap();
        run(&f, &config, "asset-5");
        assert_eq!(
            f.library.character_relations_for_asset("asset-5").unwrap(),
            vec![a.id.clone()]
        );
        let operations =
            || std::fs::read_to_string(config.script.with_extension("operations")).unwrap();
        assert!(
            !operations().contains("augmentation_"),
            "cold foreground must do no preparation"
        );
        assert!(f
            .library
            .character_incremental
            .lock()
            .unwrap()
            .training
            .as_ref()
            .unwrap()
            .sources
            .is_empty());
        let stop = Arc::new(AtomicBool::new(false));
        f.library.set_character_incremental_paused(true).unwrap();
        assert!(!f
            .library
            .advance_character_augmentation(&config, stop.clone())
            .unwrap());
        f.library.set_character_incremental_paused(false).unwrap();
        f.library
            .set_character_reference_refresh_paused(true)
            .unwrap();
        assert!(!f
            .library
            .advance_character_augmentation(&config, stop.clone())
            .unwrap());
        f.library
            .set_character_reference_refresh_paused(false)
            .unwrap();
        stop.store(true, Ordering::Release);
        assert!(!f
            .library
            .advance_character_augmentation(&config, stop.clone())
            .unwrap());
        stop.store(false, Ordering::Release);
        let mut disabled = config.clone();
        disabled.augmentation_model = None;
        assert!(!f
            .library
            .advance_character_augmentation(&disabled, stop.clone())
            .unwrap());

        character_autotag::enqueue(
            &f.library.connection().unwrap(),
            "asset-5",
            character_autotag::Cause::ManualScanEnrollment,
        )
        .unwrap();
        assert!(!f
            .library
            .advance_character_augmentation(&config, stop.clone())
            .unwrap());
        run_with_cause(
            &f,
            &config,
            "asset-5",
            character_autotag::Cause::ManualScanEnrollment,
        );
        assert!(
            !operations().contains("augmentation_"),
            "back-to-back jobs never warm up inline"
        );
        assert_eq!(
            f.library.character_relations_for_asset("asset-5").unwrap(),
            vec![a.id.clone()]
        );

        if !fail && !missing_pdq {
            // An idle request cannot silently train after source grouping metadata changes.
            f.library
                .connection()
                .unwrap()
                .execute(
                    "UPDATE assets SET perceptual_hash_quality=91 WHERE id='asset-0'",
                    [],
                )
                .unwrap();
            assert!(!f
                .library
                .advance_character_augmentation(&config, stop.clone())
                .unwrap());
            assert!(f
                .library
                .character_incremental
                .lock()
                .unwrap()
                .training
                .is_none());
            run_with_cause(
                &f,
                &config,
                "asset-5",
                character_autotag::Cause::ManualScanEnrollment,
            );
        }
        let generation = f
            .library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .generation;
        drain_augmentation(&f, &config);
        assert_eq!(
            f.library.character_relations_for_asset("asset-5").unwrap(),
            vec![a.id.clone()]
        );
        let job = f.library.character_autotag_job("asset-5").unwrap().unwrap();
        assert_eq!(
            (job.state.as_str(), job.generation),
            ("completed", generation),
            "warmup must not requeue history"
        );

        if !fail && !missing_pdq {
            f.library
                .character_worker_pool
                .with(
                    &config,
                    &f.temp.path().join("cache"),
                    stop.clone(),
                    false,
                    |_, _| Err::<(), _>(Error::Stale),
                )
                .unwrap_err();
            let steps = operations().matches("augmentation_step").count();
            run_with_cause(
                &f,
                &config,
                "asset-5",
                character_autotag::Cause::ManualScanEnrollment,
            );
            assert_eq!(
                operations().matches("augmentation_step").count(),
                steps,
                "a worker restart cannot trigger inline training"
            );
            assert_eq!(
                f.library.character_relations_for_asset("asset-5").unwrap(),
                vec![a.id.clone()]
            );
            drain_augmentation(&f, &config);
        }
        run_with_cause(
            &f,
            &config,
            "asset-5",
            character_autotag::Cause::ManualScanEnrollment,
        );
        let actual = f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .into_iter()
            .collect::<BTreeSet<_>>();
        assert_eq!(
            actual,
            if fail {
                BTreeSet::from([a.id])
            } else {
                BTreeSet::from([a.id, b.id])
            }
        );
        if missing_pdq {
            let identity = super::super::character_training::query_identity(
                &f.library.connection().unwrap(),
                "asset-5",
            )
            .unwrap();
            assert!(identity["pdq"].is_null());
        }
    }
}

fn drain_augmentation(f: &Fixture, config: &RuntimeConfig) {
    for _ in 0..40 {
        let (before, ready) = {
            let engine = f.library.character_incremental.lock().unwrap();
            let training = engine.training.as_ref().unwrap();
            (training.sources.len(), training.ready)
        };
        if ready {
            return;
        }
        let count_steps = || {
            std::fs::read_to_string(config.script.with_extension("operations"))
                .unwrap()
                .matches("augmentation_step")
                .count()
        };
        let steps = count_steps();
        assert!(f
            .library
            .advance_character_augmentation(config, Arc::new(AtomicBool::new(false)))
            .unwrap());
        let engine = f.library.character_incremental.lock().unwrap();
        assert!(engine.training.as_ref().unwrap().sources.len() <= before + 1);
        assert!(count_steps() <= steps + 1);
    }
    panic!("idle augmentation never became ready");
}

#[test]
fn augmentation_idle_guard_yields_to_undiscovered_history_and_processing_jobs() {
    let f = Fixture::new();
    let target = f.ready("A");
    let stop = AtomicBool::new(false);
    assert!(f.library.augmentation_idle_allowed(&stop).unwrap());
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    assert_eq!(job.state, "processing");
    assert!(!f.library.augmentation_idle_allowed(&stop).unwrap());
    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM character_autotag_jobs", [])
        .unwrap();
    f.library
        .request_character_reference_refresh(&target.id, target.revision)
        .unwrap();
    assert!(!f.library.augmentation_idle_allowed(&stop).unwrap());
}

#[test]
fn automation_setting_reports_the_worker_pause_independently_of_history_pause() {
    let f = Fixture::new();
    f.library.set_character_incremental_paused(true).unwrap();
    let status = serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();
    assert_eq!(status["automationEnabled"], false);
    assert_eq!(status["paused"], false);
    f.library
        .set_character_reference_refresh_paused(true)
        .unwrap();
    f.library.set_character_incremental_paused(false).unwrap();
    let status = serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();
    assert_eq!(status["automationEnabled"], true);
    assert_eq!(status["paused"], true);
    let connection = f.library.connection().unwrap();
    let jobs: i64 = connection
        .query_row("SELECT COUNT(*) FROM character_autotag_jobs", [], |r| {
            r.get(0)
        })
        .unwrap();
    let refreshes: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM character_reference_refreshes",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!((jobs, refreshes), (0, 0));
    drop(connection);
    drop(f.library);
    let reopened = crate::library::Library::open(f.temp.path()).unwrap();
    let status = serde_json::to_value(reopened.character_incremental_status().unwrap()).unwrap();
    assert_eq!(status["automationEnabled"], true);
    assert_eq!(status["paused"], true);
}

/// Five anchors cap matched references at five, so `AUTOMATIC_REFERENCE_SUPPORT` above
/// five needs an extra reference. Register one in-series asset as a learned reference.
fn add_learned_reference(f: &Fixture, target_id: &str) {
    let id = format!("learned-{target_id}");
    let hash: String = Sha256::digest(id.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let original = format!("assets/{id}.png");
    let thumbnail = format!("thumbnails/{id}.webp");
    std::fs::write(f.temp.path().join(&original), id.as_bytes()).unwrap();
    std::fs::write(f.temp.path().join(&thumbnail), id.as_bytes()).unwrap();
    let connection = f.library.connection().unwrap();
    connection
        .execute(
            "INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at,status)
             VALUES(?1,?2,'image',?1,?3,?4,7,1,1,'2026-09-08','normal')",
            params![id, hash, original, thumbnail],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO asset_classifications SELECT ?1,series_classification_id FROM character_targets WHERE id=?2",
            params![id, target_id],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO character_learned_references(target_id,asset_id,asset_hash,created_at) VALUES(?1,?2,?3,'2026-09-11')",
            params![target_id, id, hash],
        )
        .unwrap();
}

fn config(f: &Fixture) -> RuntimeConfig {
    let script = f.temp.path().join("worker.py");
    std::fs::write(&script,r#"
import json,sys,pathlib
log=pathlib.Path(__file__).with_suffix('.log')
def record(message):
    with log.open('a') as out: out.write(message+'\n')
def emit(value): print(json.dumps(value),flush=True)
baseline='40246ab31230e100e9592811d032e7383959ad168c1c738520003993bf357199'
record('start')
emit({'type':'ready','baselineFingerprint':baseline,'runtimeFingerprint':'a'*64})
refs=[];resident=None
for line in sys.stdin:
    r=json.loads(line);record(r['type'])
    if r['type']=='compare_query' and pathlib.Path(__file__).with_name('change-reference').exists():
        pathlib.Path(__file__).with_name('assets').joinpath('asset-0.png').write_bytes(b'changed')
    if r['type']=='prepare':
        record('prepare_paths:'+json.dumps([i['path'] for i in r['references']]))
        refs=[i['hash'] for i in r['references']]
        emit({'type':'prepared','referenceHashes':refs})
    elif r['type']=='load_query':
        resident=(r['assetId'],r['hash'])
        emit({'type':'query_loaded','assetId':r['assetId'],'contentHash':r['hash']})
    elif r['type']=='compare_delta':
        assert resident==(r['assetId'],r['hash'])
        refs=list(r['oldEvidence']['referenceHashes'])+[i['hash'] for i in r['addedReferences']]
        emit({'type':'result','assetId':r['assetId'],'contentHash':r['hash'],'baselineFingerprint':baseline,
              'referenceHashes':refs,'passed':True,'distance':0.1,'wholeFallback':False,'bestQueryCrop':0,
              'queryBoxes':[[0,0,10,10]],'referenceBoxes':[[] for _ in refs],
              'referenceWholeFallback':[False for _ in refs],
              'evidence':[{'matchedReferences':list(range(len(refs))),'referenceDistances':[0.1]*len(refs)}]})
    else:
        if r['type']=='compare_query': assert resident==(r['assetId'],r['hash'])
        emit({'type':'result','assetId':r['assetId'],'contentHash':r['hash'],'baselineFingerprint':baseline,
              'referenceHashes':refs,'passed':True,'distance':0.1,'wholeFallback':False,'bestQueryCrop':0,
              'queryBoxes':[[0,0,10,10]],'referenceBoxes':[[] for _ in refs],
              'referenceWholeFallback':[False for _ in refs],
              'evidence':[{'matchedReferences':[0,1,2,3],'referenceDistances':[0.1]*len(refs)}]})
"#).unwrap();
    RuntimeConfig {
        performance: crate::performance::Profile::Laptop.budgets(),
        python: std::env::var_os("LAKOMICS_CHARACTER_TEST_PYTHON")
            .expect("explicit test Python")
            .into(),
        script,
        models: f.temp.path().into(),
        augmentation_model: None,
        s36_shadow_disabled: true,
        shadow_model: None,
    }
}
fn prepare_paths(config: &RuntimeConfig) -> Vec<Vec<String>> {
    std::fs::read_to_string(config.script.with_extension("log"))
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("prepare_paths:"))
        .map(|paths| serde_json::from_str(paths).unwrap())
        .collect()
}
fn run(f: &Fixture, config: &RuntimeConfig, id: &str) {
    run_with_cause(f, config, id, character_autotag::Cause::Ingestion);
}
fn run_with_cause(f: &Fixture, config: &RuntimeConfig, id: &str, cause: character_autotag::Cause) {
    character_autotag::enqueue(&f.library.connection().unwrap(), id, cause).unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    assert_eq!(job.asset_id, id);
    f.library
        .compare_incremental_asset(&job, config, Arc::new(AtomicBool::new(false)))
        .unwrap();
}

#[test]
#[ignore = "requires LAKOMICS_CHARACTER_TEST_PYTHON"]
fn unified_reference_pool_compares_remaining_images_and_restores_six_vote_acceptance() {
    let f = Fixture::new();
    let target = f.ready("Unified");
    add_learned_reference(&f, &target.id);
    let config = config(&f);
    let worker = std::fs::read_to_string(&config.script).unwrap().replace(
        "'matchedReferences':[0,1,2,3]",
        "'matchedReferences':list(range(len(refs)))",
    );
    std::fs::write(&config.script, worker).unwrap();

    f.library.trash_assets(&["asset-0".into()]).unwrap();
    run(&f, &config, "asset-5");
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());
    assert_eq!(prepare_paths(&config)[0].len(), 5);

    f.library.restore_assets(&["asset-0".into()]).unwrap();
    // Restore enrollment is independent of this query; isolate its next claim.
    f.library
        .connection()
        .unwrap()
        .execute(
            "DELETE FROM character_autotag_jobs WHERE asset_id='asset-0'",
            [],
        )
        .unwrap();
    run_with_cause(
        &f,
        &config,
        "asset-5",
        character_autotag::Cause::ManualScanEnrollment,
    );
    assert_eq!(prepare_paths(&config)[1].len(), 6);
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![target.id.clone()]
    );
    let current = f.library.get_character_target(&target.id).unwrap();
    assert_eq!(
        current.usable_references().count(),
        6,
        "automatic acceptance never adds a reference"
    );
}

#[test]
fn status_exposes_only_quiet_control_state_for_explicit_history_refresh() {
    let f = Fixture::new();
    let target = f.ready("A");
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE character_autotag_jobs
             SET state='completed',review_state='unresolved',claim_id=NULL
             WHERE asset_id='asset-5'",
            [],
        )
        .unwrap();
    f.library
        .request_character_reference_refresh(&target.id, target.revision)
        .unwrap();
    f.library
        .set_character_reference_refresh_paused(true)
        .unwrap();

    let status = serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();

    assert_eq!(status["historyRefreshActive"], true);
    assert_eq!(status["paused"], true);
    assert!(status.get("persistentError").is_some());
    for hidden in [
        "pending",
        "pendingAutomatic",
        "pendingLegacy",
        "pendingManual",
        "pendingReconsideration",
        "activeAssetId",
        "activeSeriesName",
        "activeTargetName",
        "activeTargetIndex",
        "activeReconsideration",
        "activeCause",
        "total",
        "compared",
        "error",
    ] {
        assert!(status.get(hidden).is_none(), "{hidden} leaked into status");
    }
    assert_eq!(status["activeWork"]["reconsiderationRemaining"], 0);
    let c = f.library.connection().unwrap();
    character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Reconsideration).unwrap();
    drop(c);
    for state in ["pending", "processing", "completed"] {
        let c = f.library.connection().unwrap();
        c.execute(
            "UPDATE character_autotag_jobs SET state=?1,
             claim_id=CASE WHEN ?1='processing' THEN 'status-test' ELSE NULL END
             WHERE asset_id='asset-5'",
            [state],
        )
        .unwrap();
        drop(c);
        let status =
            serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();
        assert_eq!(
            status["activeWork"]["reconsiderationRemaining"],
            if state == "completed" { 0 } else { 1 }
        );
        assert_eq!(status["activeWork"]["freshRemaining"], 0);
    }
}

#[test]
fn history_refresh_pause_does_not_pause_normal_character_work() {
    let f = Fixture::new();
    let target = f.ready("A");
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE character_autotag_jobs SET state='completed',review_state='unresolved',claim_id=NULL WHERE asset_id='asset-5'",
            [],
        )
        .unwrap();
    f.library
        .request_character_reference_refresh(&target.id, target.revision)
        .unwrap();

    f.library
        .set_character_reference_refresh_paused(true)
        .unwrap();

    let status = serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();
    assert_eq!(status["historyRefreshActive"], true);
    assert_eq!(status["paused"], true);
    assert_eq!(
        f.library.advance_character_reference_refresh(32).unwrap(),
        0
    );
    let globally_paused: bool = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT paused FROM character_autotag_control WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!globally_paused);
}

#[test]
fn manual_request_promotes_pending_work_without_creating_a_new_generation() {
    let f = Fixture::new();
    f.ready("A");
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let before = f.library.character_autotag_job("asset-5").unwrap().unwrap();

    assert!(character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::ManualScanEnrollment,
    )
    .unwrap());
    let after = f.library.character_autotag_job("asset-5").unwrap().unwrap();
    assert_eq!(after.generation, before.generation);
    assert_eq!(after.source_generation, before.source_generation);
    assert_eq!(after.state, "pending");
    assert_eq!(after.cause, "manual_scan");
    let claimed = f.library.claim_character_autotag().unwrap().unwrap();
    assert_eq!(claimed.asset_id, "asset-5");
    assert_eq!(claimed.cause, "manual_scan");
}

#[test]
fn mixed_root_work_labels_the_scope_instead_of_the_first_series() {
    let f = Fixture::new();
    let first = f.ready("A");
    let root: String = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT parent_id FROM classification_entries WHERE id=?1",
            [&f.series],
            |row| row.get(0),
        )
        .unwrap();
    let second_series = f
        .library
        .create_classification(crate::library::models::CreateClassification {
            kind: crate::library::models::ClassificationKind::Tag,
            name: "Second series".into(),
            parent_id: Some(root.clone()),
        })
        .unwrap()
        .id;
    let second = f
        .library
        .save_character_target(crate::library::characters::TargetDraft {
            id: None,
            expected_revision: None,
            series_classification_id: Some(second_series),
            linked_classification_id: None,
            display_name: "B".into(),
            description: String::new(),
            thumbnail_asset_id: None,
            enabled: true,
        })
        .unwrap();
    let job = Job {
        asset_id: "asset-5".into(),
        generation: 2,
        source_generation: 1,
        content_hash: String::new(),
        relative_path: String::new(),
        classification_ids: vec![root],
        state: "processing".into(),
        review_state: "unresolved".into(),
        claim_id: None,
        attempts: 1,
        cause: "reconsideration".into(),
        error: None,
    };
    let connection = f.library.connection().unwrap();
    let mixed = Context {
        hash: String::new(),
        runtime: String::new(),
        scope: json!({}),
        targets: vec![first.clone(), second],
    };
    assert_eq!(
        active_scope_name(&connection, &job, &mixed)
            .unwrap()
            .as_deref(),
        Some("Root · 여러 시리즈")
    );
    let single = Context {
        targets: vec![first],
        ..mixed
    };
    assert_eq!(
        active_scope_name(&connection, &job, &single)
            .unwrap()
            .as_deref(),
        Some("Series is a tag")
    );
}

#[test]
#[ignore = "requires explicit test Python; fake protocol worker in TEMP"]
fn native_auto_and_manual_scan_share_one_worker_and_keep_review_durable() {
    let f = Fixture::new();
    let target = f.ready("A");
    let config = config(&f);
    run(&f, &config, "asset-5");
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![target.id.clone()]
    );
    assert!(f
        .library
        .get_character_target(&target.id)
        .unwrap()
        .learned_references
        .is_empty());
    let status = f
        .library
        .start_character_scan(&target.id, &target.fingerprint, config.clone())
        .unwrap();
    let start = std::time::Instant::now();
    loop {
        let state = f.library.character_scan_status().unwrap();
        assert!(start.elapsed() < Duration::from_secs(5));
        if state.state != "running" {
            assert_eq!(state.state, "completed", "{:?}", state.error);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!f
        .library
        .character_scan_results(&status.id, None, 20)
        .unwrap()
        .is_empty());
    let log = std::fs::read_to_string(config.script.with_extension("log")).unwrap();
    assert_eq!(log.lines().filter(|l| *l == "start").count(), 1);
    assert_eq!(log.lines().filter(|l| *l == "load_query").count(), 1);
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .state,
        "completed"
    );
    assert!(f.library.claim_character_autotag().unwrap().is_none());
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![target.id]
    );
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .state,
        "completed"
    );
}
#[test]
#[ignore = "requires explicit test Python; fake protocol worker in TEMP"]
fn same_scope_history_growth_does_not_add_queries_or_worker_starts() {
    let f = Fixture::new();
    f.ready("A");
    f.ready("B");
    let config = config(&f);
    {
        let c = f.library.connection().unwrap();
        c.execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
            [&f.series],
        )
        .unwrap();
    }
    let mut previous = 0;
    for (count, id) in [(1000, "asset-5"), (8000, "asset-6")] {
        {
            let mut c = f.library.connection().unwrap();
            let tx = c.transaction().unwrap();
            for n in previous..count {
                let asset = format!("covered-{n}");
                tx.execute("INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at,status)
                    VALUES(?1,?1,'image',?1,?1,?1,7,1,1,'before','normal')",[&asset]).unwrap();
                tx.execute(
                    "INSERT INTO asset_classifications VALUES(?1,?2)",
                    params![asset, f.series],
                )
                .unwrap();
            }
            tx.commit().unwrap();
        }
        run(&f, &config, id);
        previous = count;
        let log = std::fs::read_to_string(config.script.with_extension("log")).unwrap();
        let jobs = if count == 1000 { 1 } else { 2 };
        assert_eq!(log.lines().filter(|l| *l == "start").count(), 1);
        assert_eq!(log.lines().filter(|l| *l == "load_query").count(), jobs);
        assert_eq!(
            log.lines().filter(|l| *l == "compare_query").count(),
            jobs * 2
        );
        assert!(
            f.library
                .character_relations_for_asset(id)
                .unwrap()
                .is_empty(),
            "competing matches remain for review"
        );
        assert_eq!(
            f.library
                .character_autotag_job(id)
                .unwrap()
                .unwrap()
                .review_state,
            "unresolved"
        );
    }
    let paths = prepare_paths(&config);
    assert_eq!(paths.len(), 4);
    assert_eq!(
        paths[0], paths[2],
        "warm candidates must reuse target A snapshots"
    );
    assert_eq!(
        paths[1], paths[3],
        "warm candidates must reuse target B snapshots"
    );
    assert!(f
        .library
        .character_incremental
        .lock()
        .unwrap()
        .prepared_references
        .is_some());
    f.library.stop_character_scan();
    assert!(f
        .library
        .character_incremental
        .lock()
        .unwrap()
        .prepared_references
        .is_none());
}

#[test]
#[ignore = "requires explicit test Python; fake protocol worker in TEMP"]
fn anchors_and_explicit_learning_invalidate_prepared_reference_snapshots() {
    let f = Fixture::new();
    let mut target = f.ready("A");
    let config = config(&f);
    run(&f, &config, "asset-5");
    let first = prepare_paths(&config).last().unwrap().clone();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
            [&f.child],
        )
        .unwrap();
    let mut anchors = f.refs[..4].to_vec();
    anchors.push("asset-6".into());
    target = f
        .library
        .replace_character_references(&target.id, target.revision, &anchors)
        .unwrap();
    run_with_cause(
        &f,
        &config,
        "asset-5",
        character_autotag::Cause::Reconsideration,
    );
    let changed_anchors = prepare_paths(&config).last().unwrap().clone();
    assert_ne!(first, changed_anchors);
    f.library
        .record_character_decisions(super::super::characters::DecisionRequest {
            target_id: target.id.clone(),
            expected_fingerprint: target.fingerprint.clone(),
            asset_ids: vec!["asset-5".into()],
            decision: super::super::characters::DecisionKind::Accepted,
            baseline_fingerprint: None,
            scan_id: None,
        })
        .unwrap();
    target = f
        .library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    run_with_cause(
        &f,
        &config,
        "asset-5",
        character_autotag::Cause::Reconsideration,
    );
    let with_learning = prepare_paths(&config).last().unwrap().clone();
    assert_eq!(with_learning.len(), 6);
    assert_ne!(changed_anchors, with_learning);
    f.library
        .exclude_character_reference(&target.id, target.revision, "asset-5")
        .unwrap();
    run_with_cause(
        &f,
        &config,
        "asset-5",
        character_autotag::Cause::Reconsideration,
    );
    let without_learning = prepare_paths(&config).last().unwrap().clone();
    assert_eq!(without_learning.len(), 5);
    assert_ne!(with_learning, without_learning);
}
#[test]
#[ignore = "requires explicit test Python; fake protocol worker in TEMP"]
fn scheduler_preserves_pause_and_processes_new_work_without_renderer() {
    let f = Fixture::new();
    f.ready("A");
    let config = config(&f);
    f.library.set_character_incremental_paused(true).unwrap();
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    f.library.start_character_incremental(config);
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .state,
        "pending"
    );
    f.library.set_character_incremental_paused(false).unwrap();
    let start = std::time::Instant::now();
    while f
        .library
        .character_autotag_job("asset-5")
        .unwrap()
        .unwrap()
        .state
        != "completed"
    {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            f.library.character_incremental_status()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    f.library.stop_character_incremental();
}

#[test]
#[ignore = "requires explicit test Python; fake protocol worker in TEMP"]
fn externally_changed_reference_cannot_authorize_automatic_decisions() {
    let f = Fixture::new();
    f.ready("A");
    let config = config(&f);
    std::fs::write(f.temp.path().join("change-reference"), b"test").unwrap();
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    assert!(f
        .library
        .compare_incremental_asset(&job, &config, Arc::new(AtomicBool::new(false)))
        .is_err());
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM character_autotag_evidence", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(f
        .library
        .character_incremental
        .lock()
        .unwrap()
        .prepared_references
        .is_none());
}

#[test]
#[ignore = "real external fixture and models; explicit environment required"]
fn real_native_incremental_queue_reuses_kisaki_references() {
    let fixture = PathBuf::from(std::env::var_os("LAKOMICS_CHARACTER_TEST_FIXTURE").unwrap());
    let mut refs = std::fs::read_dir(fixture.join("refs"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    let mut queries = std::fs::read_dir(fixture.join("target"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    refs.sort();
    queries.sort();
    assert_eq!(refs.len(), 5);
    assert!(queries.len() >= 2);
    let f = Fixture::new();
    for (index, source) in refs.iter().chain(queries.iter().take(2)).enumerate() {
        let destination = f.temp.path().join(format!("assets/asset-{index}.png"));
        std::fs::copy(source, &destination).unwrap();
        let bytes = std::fs::read(&destination).unwrap();
        let hash = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        f.library
            .connection()
            .unwrap()
            .execute(
                "UPDATE assets SET content_hash=?2,byte_size=?3 WHERE id=?1",
                params![format!("asset-{index}"), hash, bytes.len() as i64],
            )
            .unwrap();
    }
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
            [&f.series],
        )
        .unwrap();
    let target = f.ready("Kisaki");
    let config = RuntimeConfig {
        performance: crate::performance::Profile::Laptop.budgets(),
        python: std::env::var_os("LAKOMICS_CHARACTER_TEST_PYTHON")
            .unwrap()
            .into(),
        script: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../character-runtime/scan_worker.py"),
        augmentation_model: None,
        s36_shadow_disabled: true,
        shadow_model: None,
        models: std::env::var_os("LAKOMICS_CHARACTER_TEST_MODELS")
            .unwrap()
            .into(),
    };
    f.library
        .start_character_scan(&target.id, &target.fingerprint, config.clone())
        .unwrap();
    let wait_started = std::time::Instant::now();
    loop {
        let status = f.library.character_scan_status().unwrap();
        assert!(
            wait_started.elapsed() < Duration::from_secs(60),
            "{status:?}"
        );
        if status.state != "running" {
            assert_eq!(status.state, "completed", "{status:?}");
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let started = std::time::Instant::now();
    run(&f, &config, "asset-5");
    let first = started.elapsed();
    let started = std::time::Instant::now();
    run(&f, &config, "asset-6");
    let second = started.elapsed();
    assert!(f
        .library
        .character_incremental
        .lock()
        .unwrap()
        .prepared_references
        .is_some());
    for id in ["asset-5", "asset-6"] {
        assert_eq!(
            f.library.character_autotag_job(id).unwrap().unwrap().state,
            "completed"
        );
    }
    println!("kisaki incremental first={first:?} warm={second:?}");
}

#[test]
fn incremental_owner_feeds_only_explicit_reference_refresh() {
    let f = Fixture::new();
    let target = f.target("A");
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let c = f.library.connection().unwrap();
    c.execute(
        "UPDATE character_autotag_jobs SET state='completed',claim_id=NULL,review_state='awaiting_candidates' WHERE asset_id=?1",
        [&job.asset_id],
    ).unwrap();
    drop(c);
    let target = f
        .library
        .replace_character_references(&target.id, target.revision, &f.refs)
        .unwrap();
    assert_eq!(
        f.library.advance_character_reference_refresh(32).unwrap(),
        0
    );
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .state,
        "completed"
    );

    let receipt = f
        .library
        .request_character_reference_refresh(&target.id, target.revision)
        .unwrap();
    assert_eq!(receipt.eligible_count, 1);
    assert_eq!(
        f.library.advance_character_reference_refresh(32).unwrap(),
        1
    );
    let refreshed = f.library.character_autotag_job("asset-5").unwrap().unwrap();
    assert_eq!(refreshed.state, "pending");
    assert_eq!(refreshed.cause, "reconsideration");

    f.library
        .connection()
        .unwrap()
        .execute("UPDATE assets SET status='trash' WHERE id='asset-0'", [])
        .unwrap();
    let scheduled: i64 = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM character_autotag_reconsideration",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(scheduled, 0);
}

#[test]
#[ignore = "requires explicit test Python; fake protocol worker in TEMP"]
fn parent_inference_reuses_one_query_per_image_across_two_dozen_characters() {
    let f = Fixture::new();
    for index in 0..24 {
        let series = if index % 2 == 0 { &f.series } else { &f.child };
        f.ready_in_series(&format!("Character {index}"), series);
    }
    f.library.connection().unwrap().execute(
        "UPDATE asset_classifications SET classification_id=(SELECT parent_id FROM classification_entries WHERE id=?1) WHERE asset_id IN ('asset-5','asset-6')",
        [&f.series],
    ).unwrap();
    let config = config(&f);
    for id in ["asset-5", "asset-6"] {
        run(&f, &config, id);
        assert_eq!(
            f.library.character_autotag_job(id).unwrap().unwrap().state,
            "completed"
        );
        assert!(f
            .library
            .character_relations_for_asset(id)
            .unwrap()
            .is_empty());
    }
    let log = std::fs::read_to_string(config.script.with_extension("log")).unwrap();
    assert_eq!(log.lines().filter(|line| *line == "start").count(), 1);
    assert_eq!(log.lines().filter(|line| *line == "load_query").count(), 2);
    assert_eq!(
        log.lines().filter(|line| *line == "compare_query").count(),
        48
    );
    let c = f.library.connection().unwrap();
    let predictions: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM character_autotag_predictions",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(predictions, 48);
}

#[test]
fn parent_inference_moves_only_unambiguous_matches_and_records_the_saved_folder() {
    use super::super::characters::{DecisionKind, DecisionRequest};
    // An intermediate parent exercises the same policy as a top-level category.
    for (intermediate, competing_votes, expected) in [(false, 0, 1), (true, 0, 1), (true, 2, 0)] {
        let f = Fixture::new();
        f.library.set_character_broad_folder_scope(true).unwrap();
        let a = f.ready("A");
        let b = f.ready_in_series("Nested B", &f.child);
        add_learned_reference(&f, &a.id);
        add_learned_reference(&f, &b.id);
        let c = f.library.connection().unwrap();
        let root: String = c
            .query_row(
                "SELECT parent_id FROM classification_entries WHERE id=?1",
                [&f.series],
                |r| r.get(0),
            )
            .unwrap();
        drop(c);
        let parent = if intermediate {
            f.library
                .create_classification(super::super::models::CreateClassification {
                    kind: super::super::models::ClassificationKind::Tag,
                    name: "Intermediate".into(),
                    parent_id: Some(root),
                })
                .unwrap()
                .id
        } else {
            root
        };
        let c = f.library.connection().unwrap();
        c.execute(
            "UPDATE classification_entries SET parent_id=?1 WHERE id=?2",
            params![parent, f.series],
        )
        .unwrap();
        c.execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
            [&parent],
        )
        .unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
        );
        drop(c);
        let job = f.library.claim_character_autotag().unwrap().unwrap();
        let mut c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        let context = f
            .library
            .character_autotag_context(&tx, &job, &"a".repeat(64))
            .unwrap();
        assert_eq!(context.targets.len(), 2);
        let predictions = [(&a, 6), (&b, competing_votes)].into_iter().map(|(target, votes)| Prediction {
            target_id: target.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(), content_hash: job.content_hash.clone(),
                state: "recommended".into(), error: None,
                evidence: Some(json!({"passed": votes >= 2, "wholeFallback": false,
                    "queryBoxes": [[0,0,40,100]], "evidence": [{"matchedReferences": (0..votes).collect::<Vec<_>>(), "referenceDistances": vec![0.1; 6]}]})),
            },
        }).collect::<Vec<_>>();
        f.library
            .finalize_incremental(
                &tx,
                &job,
                &context,
                &predictions,
                &BTreeSet::new(),
                &BTreeSet::new(),
            )
            .unwrap();
        tx.commit().unwrap();
        let saved: String = c
            .query_row(
                "SELECT classification_id FROM asset_classifications WHERE asset_id='asset-5'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        drop(c);
        if expected == 1 {
            assert_eq!(saved, f.series);
            assert_eq!(
                f.library.asset_routing_state("asset-5").unwrap(),
                Some((Some(parent.clone()), "manual".into()))
            );
        } else {
            assert_eq!(saved, parent);
        }
        assert_eq!(
            f.library
                .character_relations_for_asset("asset-5")
                .unwrap()
                .len(),
            expected
        );
        if expected == 1 {
            let page = f
                .library
                .browse_character_assets(super::super::character_hub::BrowseQuery {
                    series_id: f.series.clone(),
                    target_id: Some(a.id.clone()),
                    group_id: None,
                    reference_target_id: None,
                    after: None,
                    limit: 100,
                    all: false,
                    series_filter: None,
                })
                .unwrap();
            assert!(page.items.iter().any(|asset| asset.id == "asset-5"));
            f.library
                .record_character_decisions(DecisionRequest {
                    target_id: a.id.clone(),
                    expected_fingerprint: a.fingerprint,
                    asset_ids: vec!["asset-5".into()],
                    decision: DecisionKind::Rejected,
                    baseline_fingerprint: None,
                    scan_id: None,
                })
                .unwrap();
            assert!(f
                .library
                .character_relations_for_asset("asset-5")
                .unwrap()
                .is_empty());
        } else {
            assert!(f
                .library
                .character_review_pending(&f.series, &a.id)
                .unwrap());
            for target_id in [Some(a.id.clone()), None] {
                let page = f
                    .library
                    .character_review_page(super::super::character_scan::ReviewQuery {
                        series_id: f.series.clone(),
                        target_id,
                        filter: "recommended".into(),
                        after: None,
                        limit: 2,
                    })
                    .unwrap();
                assert_eq!(
                    page.rows
                        .iter()
                        .map(|row| row.asset.id.as_str())
                        .collect::<Vec<_>>(),
                    vec!["asset-5"]
                );
            }
        }
    }
}

#[test]
fn arbitration_uses_latest_judgment_and_keeps_ambiguous_people_for_review() {
    use super::super::characters::{DecisionKind, DecisionRequest};
    // strength is the matched-reference count; AUTOMATIC_REFERENCE_SUPPORT decides which
    // values auto-accept. Both people must clear it for the two-person case to confirm.
    for (a_person, b_person, strength, rejected, reaccepted, expected) in [
        (0, 0, 6, false, false, 0),
        (0, 1, 6, false, false, 2),
        (0, 1, 5, false, false, 0),
        (0, 0, 6, true, false, 1),
        (0, 0, 6, true, true, 1),
    ] {
        let f = Fixture::new();
        let a = f.ready("A");
        let b = f.ready("B");
        add_learned_reference(&f, &a.id);
        add_learned_reference(&f, &b.id);
        if rejected {
            for decision in [
                Some(DecisionKind::Rejected),
                reaccepted.then_some(DecisionKind::Accepted),
            ]
            .into_iter()
            .flatten()
            {
                f.library
                    .record_character_decisions(DecisionRequest {
                        target_id: a.id.clone(),
                        expected_fingerprint: a.fingerprint.clone(),
                        asset_ids: vec!["asset-5".into()],
                        decision,
                        baseline_fingerprint: None,
                        scan_id: None,
                    })
                    .unwrap();
            }
        }
        character_autotag::enqueue(
            &f.library.connection().unwrap(),
            "asset-5",
            character_autotag::Cause::Ingestion,
        )
        .unwrap();
        let job = f.library.claim_character_autotag().unwrap().unwrap();
        let mut c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        let context = f
            .library
            .character_autotag_context(&tx, &job, &"a".repeat(64))
            .unwrap();
        let predictions = [(&a, a_person), (&b, b_person)]
            .into_iter()
            .map(|(target, person)| {
                let mut evidence = vec![
                    json!({"matchedReferences":[]}),
                    json!({"matchedReferences":[]}),
                ];
                evidence[person] = json!({"matchedReferences":(0..strength).collect::<Vec<_>>(), "referenceDistances": vec![0.1; 6]});
                Prediction {
                    target_id: target.id.clone(),
                    result: ScanResult {
                        asset_id: job.asset_id.clone(),
                        content_hash: job.content_hash.clone(),
                        state: "recommended".into(),
                        error: None,
                        evidence: Some(
                            json!({"passed":true,"wholeFallback":false,"bestQueryCrop":person,
                    "queryBoxes":[[0,0,40,100],[60,0,100,100]],"evidence":evidence}),
                        ),
                    },
                }
            })
            .collect::<Vec<_>>();
        f.library
            .finalize_incremental(
                &tx,
                &job,
                &context,
                &predictions,
                &std::collections::BTreeSet::new(),
                &std::collections::BTreeSet::new(),
            )
            .unwrap();
        tx.commit().unwrap();
        drop(c);
        let relations: Vec<String> = f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .into_iter()
            .filter(|id| id == &a.id || id == &b.id)
            .collect();
        assert_eq!(relations.len(), expected);
        if reaccepted {
            assert_eq!(relations, vec![a.id]);
        }
    }
}

#[test]
fn arbitration_releases_monie_only_when_the_rival_is_safely_weaker() {
    let monie = vec![
        0.0930563360452652,
        0.06063959002494812,
        0.0923059955239296,
        0.1261855512857437,
        0.062034815549850464,
        0.19817233085632324,
        0.10088373720645905,
        0.1669408231973648,
        0.11253073066473009,
        0.06524112075567245,
        0.07422041893005371,
        0.2249622642993927,
        0.06969894468784332,
        0.05852421745657921,
    ];
    let hiyuki = vec![
        0.25773942470550537,
        0.30683422088623047,
        0.19877029955387115,
        0.2447524070739746,
        1.0,
        0.24989449977874756,
        0.18796686828136444,
    ];
    for (rival_distances, invalid, expected) in [
        (hiyuki.clone(), "", true),
        (vec![0.12, 0.12, 0.4, 0.4, 0.4, 0.4], "", false),
        (vec![0.16; 6], "", false),
        (hiyuki.clone(), "missing", false),
        (hiyuki.clone(), "fallback", false),
        (hiyuki.clone(), "error", false),
        (hiyuki.clone(), "error_field", false),
        (hiyuki, "stale", false),
    ] {
        let f = Fixture::new();
        let a = f.ready("Monie");
        let b = f.ready("Hiyuki");
        add_learned_reference(&f, &a.id);
        add_learned_reference(&f, &b.id);
        character_autotag::enqueue(
            &f.library.connection().unwrap(),
            "asset-5",
            character_autotag::Cause::Ingestion,
        )
        .unwrap();
        let job = f.library.claim_character_autotag().unwrap().unwrap();
        let mut c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        let context = f
            .library
            .character_autotag_context(&tx, &job, &"a".repeat(64))
            .unwrap();
        let mut predictions = [(&a, &monie), (&b, &rival_distances)].into_iter().map(|(target, distances)| {
            let votes = distances.iter().enumerate().filter_map(|(i,d)| (*d <= 0.21323118981474148).then_some(i)).collect::<Vec<_>>();
            Prediction {
                target_id: target.id.clone(),
                result: ScanResult {
                    asset_id: job.asset_id.clone(), content_hash: job.content_hash.clone(),
                    state: "recommended".into(), error: None,
                    evidence: Some(json!({
                        "passed": true, "wholeFallback": false, "queryBoxes": [[0,0,832,1216]],
                        "evidence": [{"matchedReferences": votes, "referenceDistances": distances}]
                    })),
                },
            }
        }).collect::<Vec<_>>();
        match invalid {
            "missing" => {
                predictions[1].result.evidence = None;
                predictions[1].result.state = "error".into();
            }
            "fallback" => {
                predictions[1].result.evidence.as_mut().unwrap()["wholeFallback"] = json!(true)
            }
            "error" | "stale" => predictions[1].result.state = invalid.into(),
            "error_field" => predictions[1].result.error = Some("comparison failed".into()),
            _ => {}
        }
        f.library
            .finalize_incremental(
                &tx,
                &job,
                &context,
                &predictions,
                &BTreeSet::new(),
                &BTreeSet::new(),
            )
            .unwrap();
        tx.commit().unwrap();
        drop(c);
        let relations = f.library.character_relations_for_asset("asset-5").unwrap();
        assert_eq!(
            relations,
            if expected { vec![a.id] } else { vec![] },
            "{invalid}"
        );
    }
}

#[test]
fn an_automatic_acceptance_records_its_person_box_for_the_shared_image_rule() {
    use crate::library::character_reference_regions::{known_owner, known_people_of_others};
    let f = Fixture::new();
    let a = f.ready("A");
    let b = f.ready("B");
    add_learned_reference(&f, &a.id);
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET width=100,height=100 WHERE id='asset-5'",
            [],
        )
        .unwrap();
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let evidence = vec![
        json!({"matchedReferences":[]}),
        json!({"matchedReferences":(0..6).collect::<Vec<_>>(), "referenceDistances": vec![0.1; 6]}),
    ];
    let prediction = Prediction {
        target_id: a.id.clone(),
        result: ScanResult {
            asset_id: job.asset_id.clone(),
            content_hash: job.content_hash.clone(),
            state: "recommended".into(),
            error: None,
            evidence: Some(
                json!({"passed":true,"wholeFallback":false,"bestQueryCrop":1,
                "queryBoxes":[[0,0,40,100],[60,0,100,100]],"evidence":evidence}),
            ),
        },
    };
    let unmatched = Prediction {
        target_id: b.id.clone(),
        result: ScanResult {
            asset_id: job.asset_id.clone(),
            content_hash: job.content_hash.clone(),
            state: "unmatched".into(),
            error: None,
            evidence: Some(
                json!({"passed":false,"wholeFallback":false,"bestQueryCrop":0,
                "queryBoxes":[[0,0,40,100],[60,0,100,100]],
                "evidence":[{"matchedReferences":[]},{"matchedReferences":[]}]}),
            ),
        },
    };
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &[prediction, unmatched],
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    drop(c);
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![a.id.clone()]
    );
    let connection = f.library.connection().unwrap();
    // B sees A person on this image; A sees nobody else.
    let people = known_people_of_others(&connection, Some(&b.id), "asset-5").unwrap();
    assert_eq!(people.len(), 1);
    assert_eq!(
        (people[0].character.as_str(), people[0].bounds),
        ("A", [60.0, 0.0, 100.0, 100.0])
    );
    assert!(known_people_of_others(&connection, Some(&a.id), "asset-5")
        .unwrap()
        .is_empty());
    // The person A was accepted on is taken; the other one is free.
    assert!(known_owner(&people, [60, 0, 100, 100]).is_some());
    assert!(known_owner(&people, [0, 0, 40, 100]).is_none());
}

#[test]
fn arbitration_keeps_weak_six_vote_companion_crop_for_review() {
    let f = Fixture::new();
    let target = f.ready("A");
    add_learned_reference(&f, &target.id);
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let prediction = Prediction {
        target_id: target.id.clone(),
        result: ScanResult {
            asset_id: job.asset_id.clone(),
            content_hash: job.content_hash.clone(),
            state: "recommended".into(),
            error: None,
            evidence: Some(json!({
                "passed": true,
                "wholeFallback": false,
                "bestQueryCrop": 0,
                "queryBoxes": [[0,0,40,100],[60,0,100,100]],
                "evidence": [
                    {"matchedReferences":[0,1,2,3,4,5],"referenceDistances":[0.10,0.11,0.12,0.13,0.14,0.15]},
                    {"matchedReferences":[0,1,2,3,4,5],"referenceDistances":[0.10,0.11,0.12,0.13,0.14,0.17]}
                ]
            })),
        },
    };
    let definitions = f.library.character_changes.definition_revision();
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &[prediction],
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    drop(c);
    // The UI refreshes this series' gallery for the result, but not the character hub.
    let status = serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();
    assert_eq!(status["seriesRevisions"][&f.series], 1);
    assert_eq!(status["definitionRevision"], definitions);
    let state: String = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT review_state FROM character_autotag_jobs WHERE asset_id='asset-5'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state, "partially_resolved");
}

#[test]
fn reference_image_blocks_only_its_own_target_and_keeps_other_people_for_review() {
    let f = Fixture::new();
    let a = f.ready("A");
    let b = f.ready("B");
    add_learned_reference(&f, &a.id);
    add_learned_reference(&f, &b.id);
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let predictions = [(&a, 0usize), (&b, 1usize)]
        .into_iter()
        .map(|(target, person)| {
            let mut evidence = vec![
                json!({"matchedReferences": []}),
                json!({"matchedReferences": []}),
            ];
            evidence[person] = json!({"matchedReferences": [0, 1, 2, 3, 4, 5], "referenceDistances": [0.10, 0.11, 0.12, 0.13, 0.14, 0.15]});
            Prediction {
                target_id: target.id.clone(),
                result: ScanResult {
                    asset_id: job.asset_id.clone(),
                    content_hash: job.content_hash.clone(),
                    state: "recommended".into(),
                    error: None,
                    evidence: Some(json!({
                        "passed": true,
                        "wholeFallback": false,
                        "bestQueryCrop": person,
                        "queryBoxes": [[0,0,40,100],[60,0,100,100]],
                        "evidence": evidence
                    })),
                },
            }
        })
        .collect::<Vec<_>>();
    let reference_targets = std::collections::BTreeSet::from([a.id.clone()]);
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &predictions,
            &reference_targets,
            &std::collections::BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    drop(c);

    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![b.id]
    );
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .review_state,
        "partially_resolved"
    );
}

#[test]
fn arbitration_accepts_a_six_vote_region_even_when_best_crop_has_only_two_votes() {
    let f = Fixture::new();
    let a = f.ready("A");
    add_learned_reference(&f, &a.id);
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let predictions = vec![Prediction {
        target_id: a.id.clone(),
        result: ScanResult {
            asset_id: job.asset_id.clone(),
            content_hash: job.content_hash.clone(),
            state: "recommended".into(),
            error: None,
            evidence: Some(json!({
                "passed": true,
                "wholeFallback": false,
                "bestQueryCrop": 0,
                "queryBoxes": [[0,0,40,100],[60,0,100,100]],
                "evidence": [
                    {"matchedReferences": [0,1], "referenceDistances": [0.10,0.11,0.30,0.30,0.30,0.30]},
                    {"matchedReferences": [0,1,2,3,4,5], "referenceDistances": [0.10,0.11,0.12,0.13,0.14,0.15]}
                ]
            })),
        },
    }];
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &predictions,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    drop(c);

    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![a.id]
    );
}

#[test]
fn manual_decisions_recalculate_cross_series_review_state_from_saved_regions() {
    use super::super::characters::{DecisionKind, DecisionRequest};
    let f = Fixture::new();
    f.library.set_character_broad_folder_scope(true).unwrap();
    let a = f.ready("A");
    let b = f.ready_in_series("B", &f.child);
    f.library.connection().unwrap().execute(
        "UPDATE asset_classifications SET classification_id=(SELECT parent_id FROM classification_entries WHERE id=?1) WHERE asset_id='asset-5'",
        [&f.series],
    ).unwrap();
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let predictions = [(&a, 0usize), (&b, 1usize)]
        .into_iter()
        .map(|(target, person)| {
            let reference_hashes = target
                .usable_references()
                .map(|reference| reference.asset_hash.clone())
                .collect::<Vec<_>>();
            let mut evidence = vec![
                json!({"matchedReferences": []}),
                json!({"matchedReferences": []}),
            ];
            evidence[person] = json!({"matchedReferences": [0, 1]});
            Prediction {
                target_id: target.id.clone(),
                result: ScanResult {
                    asset_id: job.asset_id.clone(),
                    content_hash: job.content_hash.clone(),
                    state: "recommended".into(),
                    error: None,
                    evidence: Some(json!({
                        "passed": true,
                        "wholeFallback": false,
                        "bestQueryCrop": person,
                        "queryBoxes": [[0,0,40,100],[60,0,100,100]],
                        "referenceHashes": reference_hashes,
                        "referenceSelections": [null, null, null, null, null],
                        "evidence": evidence
                    })),
                },
            }
        })
        .collect::<Vec<_>>();
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &predictions,
            &std::collections::BTreeSet::new(),
            &std::collections::BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    let evidence_id: String = c
        .query_row(
            "SELECT id FROM character_autotag_evidence WHERE asset_id='asset-5'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    for target in [&a, &b] {
        let (_, saved) = character_autotag::evidence_row(&c, &evidence_id, &target.id)
            .unwrap()
            .unwrap();
        assert!(
            super::super::character_reference_regions::selections_match(
                saved.evidence.as_ref().unwrap(),
                target,
            ),
            "saved incremental evidence must retain the target's reference selections: evidence={:?}, references={:?}",
            saved.evidence,
            target.usable_references().collect::<Vec<_>>(),
        );
    }
    drop(c);
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .review_state,
        "unresolved"
    );

    f.library
        .record_character_decisions(DecisionRequest {
            target_id: a.id.clone(),
            expected_fingerprint: a.fingerprint.clone(),
            asset_ids: vec!["asset-5".into()],
            decision: DecisionKind::Accepted,
            baseline_fingerprint: Some("a".repeat(64)),
            scan_id: Some(evidence_id.clone()),
        })
        .unwrap();
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .review_state,
        "partially_resolved"
    );

    f.library
        .record_character_decisions(DecisionRequest {
            target_id: b.id.clone(),
            expected_fingerprint: b.fingerprint.clone(),
            asset_ids: vec!["asset-5".into()],
            decision: DecisionKind::Accepted,
            baseline_fingerprint: Some("a".repeat(64)),
            scan_id: Some(evidence_id),
        })
        .unwrap();
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .review_state,
        "resolved"
    );
}

#[test]
#[ignore = "requires explicit test Python; fake protocol worker in TEMP"]
fn explicit_reference_refresh_uses_delta_when_old_evidence_is_reusable() {
    let f = Fixture::new();
    let target = f.ready("A");
    let competitor = f.ready("B");
    let config = config(&f);
    run(&f, &config, "asset-5");
    assert_eq!(
        f.library
            .character_autotag_job("asset-5")
            .unwrap()
            .unwrap()
            .review_state,
        "unresolved"
    );

    add_learned_reference(&f, &target.id);
    let current = f.library.get_character_target(&target.id).unwrap();
    let receipt = f
        .library
        .request_character_reference_refresh(&target.id, current.revision)
        .unwrap();
    assert_eq!(receipt.eligible_count, 1);
    assert_eq!(
        f.library.advance_character_reference_refresh(32).unwrap(),
        1
    );
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    f.library
        .compare_incremental_asset(&job, &config, Arc::new(AtomicBool::new(false)))
        .unwrap();

    let c = f.library.connection().unwrap();
    let state: (String,i64) = c.query_row(
        "SELECT state,used_delta FROM character_reference_refresh_items WHERE target_id=?1 AND request_revision=?2 AND asset_id='asset-5'",
        params![target.id,receipt.request_revision], |row| Ok((row.get(0)?,row.get(1)?)),
    ).unwrap();
    assert_eq!(state, ("completed".into(), 1));
    let log = std::fs::read_to_string(config.script.with_extension("log")).unwrap();
    assert!(log.lines().any(|line| line == "compare_delta"));
    assert_eq!(
        log.lines().filter(|line| *line == "compare_query").count(),
        2,
        "the unchanged competitor must reuse its validated stored prediction"
    );
    assert_ne!(competitor.id, target.id);
}

#[test]
fn character_reference_refresh_retains_competitor_with_five_remaining_valid_references() {
    let f = Fixture::new();
    let refreshed = f.ready("Refreshed");
    let competitor = f.ready("Competitor");
    add_learned_reference(&f, &competitor.id);
    character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion,
    )
    .unwrap();
    let original = f.library.claim_character_autotag().unwrap().unwrap();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE character_autotag_jobs
         SET state='completed',review_state='unresolved',claim_id=NULL
         WHERE asset_id=?1",
            [&original.asset_id],
        )
        .unwrap();
    let receipt = f
        .library
        .request_character_reference_refresh(&refreshed.id, refreshed.revision)
        .unwrap();
    f.library.advance_character_reference_refresh(32).unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET content_hash='changed-after-claim' WHERE id=?1",
            [format!("learned-{}", competitor.id)],
        )
        .unwrap();
    let c = f.library.connection().unwrap();
    let context = f
        .library
        .character_autotag_context(&c, &job, &"a".repeat(64))
        .unwrap();
    assert_eq!(context.targets.len(), 2);
    let remaining = context
        .targets
        .iter()
        .find(|target| target.id == competitor.id)
        .unwrap();
    assert_eq!(remaining.usable_references().count(), 5);
    let item_state: String = c
        .query_row(
            "SELECT state FROM character_reference_refresh_items
         WHERE target_id=?1 AND request_revision=?2 AND asset_id='asset-5'",
            params![refreshed.id, receipt.request_revision],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(item_state, "processing");
    let request_state: String = c
        .query_row(
            "SELECT state FROM character_reference_refreshes WHERE target_id=?1",
            [&refreshed.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(request_state, "running");
}

#[test]
fn work_status_uses_snapshot_totals_and_the_actual_comparison_target() {
    let f = Fixture::new();
    let target = f.ready("A");
    let c = f.library.connection().unwrap();
    c.execute("INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at,status)
        SELECT 'second','second',media_kind,original_name,'assets/second.png','thumbnails/second.webp',byte_size,width,height,collected_at,status FROM assets WHERE id='asset-5'", []).unwrap();
    c.execute(
        "INSERT INTO asset_classifications VALUES('second',?1)",
        [&f.series],
    )
    .unwrap();
    drop(c);
    f.library
        .request_character_reference_refresh(&target.id, target.revision)
        .unwrap();
    f.library.advance_character_reference_refresh(1).unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    {
        let mut engine = f.library.character_incremental.lock().unwrap();
        engine.active = Some(job.asset_id.clone());
        engine.active_series_name = Some("Series".into());
        engine.active_target_name = Some("Competing character".into());
        engine.active_cause = Some("reconsideration".into());
    }
    let status = serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();
    assert_eq!(status["activeWork"]["targetName"], "Competing character");
    assert_eq!(status["historyRefreshes"][0]["targetName"], "A");
    assert_eq!(status["historyRefreshes"][0]["total"], 2);
    assert_eq!(status["historyRefreshes"][0]["remaining"], 2);
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    f.library
        .complete_reference_refresh_item(&tx, &job, &BTreeSet::new(), true, false)
        .unwrap();
    tx.commit().unwrap();
    drop(c);
    let status = serde_json::to_value(f.library.character_incremental_status().unwrap()).unwrap();
    assert_eq!(status["historyRefreshes"][0]["processed"], 1);
    assert_eq!(status["historyRefreshes"][0]["remaining"], 1);
}

#[test]
#[ignore = "requires LAKOMICS_CHARACTER_TEST_PYTHON"]
fn character_shadow_queue_publication_is_unchanged_on_off_and_failure() {
    for mode in ["off", "on", "failure"] {
        let f = Fixture::new();
        let target = f.ready("Shadow");
        let mut config = config(&f);
        if mode != "off" {
            config.shadow_model = Some(f.temp.path().join("fixture.onnx"));
        }
        if mode == "on" {
            let policy: Value =
                serde_json::from_str(include_str!("../../../character-runtime/s36_policy.json"))
                    .unwrap();
            std::fs::write(
                config.script.with_file_name("s36_policy.json"),
                serde_json::to_vec(&policy).unwrap(),
            )
            .unwrap();
            let script=std::fs::read_to_string(&config.script).unwrap()
                .replace("'runtimeFingerprint':'a'*64",&format!("'runtimeFingerprint':'a'*64,'s36FeatureId':'{}'",policy["feature_id"].as_str().unwrap()))
                .replace("    elif r['type']=='load_query':", "    elif r['type']=='s36_shadow':\n        emit({'type':'s36_shadow_result','assetId':r['assetId'],'contentHash':r['hash'],'featureId':r['featureId'],'scores':{t:0.1 for t in r['targets']}})\n    elif r['type']=='load_query':");
            std::fs::write(&config.script, script).unwrap();
        }
        run(&f, &config, "asset-5");
        let c = f.library.connection().unwrap();
        let before: (String,String,i64,i64)=c.query_row("SELECT state,review_state,(SELECT COUNT(*) FROM character_autotag_predictions),(SELECT COUNT(*) FROM character_decisions) FROM character_autotag_jobs WHERE asset_id='asset-5'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
        assert_eq!(before, ("completed".into(), "unresolved".into(), 1, 0));
        let prediction: String = c
            .query_row(
                "SELECT result_json FROM character_autotag_predictions WHERE target_id=?1",
                [&target.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&prediction).unwrap()["state"],
            "recommended"
        );
        drop(c);
        assert!(f
            .library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .is_empty());
        let queued = f
            .library
            .character_incremental_status()
            .unwrap()
            .shadow
            .remaining;
        assert_eq!(queued, usize::from(mode != "off"));
        // Interrupt a score write with another SQLite writer. Restart with
        // a real, persisted retry and no in-memory engine or worker.
        let mut f = f;
        if mode == "on" {
            let _cache = crate::library::character_shadow::Cache::open(f.temp.path()).unwrap();
            let blocker = rusqlite::Connection::open(
                f.temp.path().join(".cache/characters/s36_shadow.sqlite"),
            )
            .unwrap();
            blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
            assert!(f
                .library
                .advance_character_shadow(&config, Arc::default())
                .unwrap());
            blocker.execute_batch("ROLLBACK").unwrap();
            let counts = f.library.character_incremental_status().unwrap().shadow;
            assert_eq!((counts.remaining, counts.failed), (1, 1));
            drop(f.library);
            f.library = Library::open(f.temp.path()).unwrap();
            let c = f.library.connection().unwrap();
            assert!(shadow_queue::next(&c).unwrap().is_none());
            c.execute("UPDATE character_shadow_jobs SET retry_at=0", [])
                .unwrap();
        }
        if mode != "off" {
            assert!(f
                .library
                .advance_character_shadow(&config, Arc::new(AtomicBool::new(false)))
                .unwrap());
            assert!(f
                .library
                .character_incremental
                .lock()
                .unwrap()
                .error
                .is_none());
        }
        f.library
            .character_worker_pool
            .with(
                &config,
                &f.temp.path().join(".cache/characters"),
                Arc::new(AtomicBool::new(false)),
                false,
                |_, _| Ok(()),
            )
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(config.script.with_extension("log"))
                .unwrap()
                .lines()
                .filter(|line| *line == "start")
                .count(),
            if mode == "on" { 2 } else { 1 },
            "only the simulated restart should start a new worker"
        );
        let c = f.library.connection().unwrap();
        let after:(String,String,i64,i64)=c.query_row("SELECT state,review_state,(SELECT COUNT(*) FROM character_autotag_predictions),(SELECT COUNT(*) FROM character_decisions) FROM character_autotag_jobs WHERE asset_id='asset-5'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
        assert_eq!(before, after);
        let jobs = shadow_queue::counts(&c).unwrap();
        let expected = usize::from(mode == "failure");
        assert_eq!((jobs.remaining, jobs.failed), (expected, expected));
        let after_prediction: String = c
            .query_row(
                "SELECT result_json FROM character_autotag_predictions WHERE target_id=?1",
                [&target.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(prediction, after_prediction);
        assert_eq!(
            f.temp
                .path()
                .join(".cache/characters/s36_shadow.sqlite")
                .exists(),
            mode == "on"
        );
    }
}

#[test]
fn learning_recognition_suppresses_native_automatic_membership_only_for_its_characters() {
    for learning in [false, true] {
        let f = Fixture::new();
        let target = f.ready("A");
        add_learned_reference(&f, &target.id);
        character_autotag::enqueue(
            &f.library.connection().unwrap(),
            "asset-5",
            character_autotag::Cause::Ingestion,
        )
        .unwrap();
        let job = f.library.claim_character_autotag().unwrap().unwrap();
        let mut c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        let context = f
            .library
            .character_autotag_context(&tx, &job, &"a".repeat(64))
            .unwrap();
        let prediction = Prediction {
            target_id: target.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(),
                content_hash: job.content_hash.clone(),
                state: "recommended".into(),
                error: None,
                evidence: Some(json!({
                    "passed": true, "wholeFallback": false, "queryBoxes": [[0,0,832,1216]],
                    "evidence": [{"matchedReferences": [0,1,2,3,4,5], "referenceDistances": vec![0.05; 6]}]
                })),
            },
        };
        let s36 = if learning {
            crate::library::character_shadow_review::LearningTargets::of([target.id.clone()])
        } else {
            Default::default()
        };
        f.library
            .finalize_incremental_augmented(
                &tx,
                &job,
                &context,
                &[prediction],
                &BTreeSet::new(),
                &BTreeSet::new(),
                None,
                &s36,
            )
            .unwrap();
        tx.commit().unwrap();
        drop(c);
        let relations = f.library.character_relations_for_asset("asset-5").unwrap();
        assert_eq!(
            relations.is_empty(),
            learning,
            "learning character = {learning}"
        );
    }
}

/// The user's normal state: runtime, augmentation and S36 scoring configured, nothing
/// queued. The worker executable does not exist, so no model process can start.
fn idle_config(f: &Fixture) -> RuntimeConfig {
    let runtime = f.temp.path().join("runtime");
    std::fs::create_dir_all(&runtime).unwrap();
    let script = runtime.join("scan_worker.py");
    std::fs::write(&script, "raise SystemExit(1)\n").unwrap();
    std::fs::write(
        runtime.join("s36_policy.json"),
        r#"{"version":"idle-gate"}"#,
    )
    .unwrap();
    RuntimeConfig {
        performance: crate::performance::Profile::Laptop.budgets(),
        python: f.temp.path().join("no-python"),
        script,
        models: f.temp.path().into(),
        augmentation_model: Some(runtime.join("augmentation-model")),
        s36_shadow_disabled: false,
        shadow_model: Some(runtime.join("augmentation-model")),
    }
}

fn wait_for(limit: Duration, mut done: impl FnMut() -> bool) -> Duration {
    let started = Instant::now();
    while !done() {
        assert!(
            started.elapsed() < limit,
            "condition not reached within {limit:?}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    started.elapsed()
}

fn job_state(f: &Fixture, id: &str) -> Option<String> {
    f.library
        .character_autotag_job(id)
        .unwrap()
        .map(|job| job.state)
}

/// Tighten-only gate (PERF-ALL-001): library connections the idle owner opens per
/// minute. Before the wake signal it re-checked the queue every 500 ms: about 120 turns
/// of 7 connections (840/min in this fixture, 928/min measured on the real library).
/// Now one turn per safety timeout: 7 queue checks + 1 delayed-job lookup.
const IDLE_OWNER_CONNECTIONS_PER_MINUTE_GATE: usize = 8;

#[test]
fn idle_owner_blocks_instead_of_polling_the_queue() {
    let f = Fixture::new();
    f.target("A");
    let wake = f.library.character_wake.clone();
    let opened = || wake.owner_connections.load(Ordering::Relaxed);
    f.library.start_character_incremental(idle_config(&f));
    wait_for(Duration::from_secs(10), || {
        f.library.character_incremental_turns().1 >= 1
    });
    // Let the first turn's delayed-job lookup finish so the loop is blocked.
    std::thread::sleep(Duration::from_millis(100));

    // Real time with the real 60 s safety timeout: no turn and no connection at all.
    let (connections, turns) = (opened(), f.library.character_incremental_turns().0);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        opened() - connections,
        0,
        "idle owner opened connections while blocked"
    );
    assert_eq!(f.library.character_incremental_turns().0 - turns, 0);

    // Fast-forward: without new work the owner runs one turn per safety timeout, i.e.
    // at most one per idle minute. Trigger those turns directly and count each one.
    assert!(IDLE_SAFETY_TIMEOUT >= Duration::from_secs(60));
    let minutes = 5;
    let connections = opened();
    for _ in 0..minutes {
        let (turns, idle) = f.library.character_incremental_turns();
        wake.notify();
        wait_for(Duration::from_secs(5), || {
            f.library.character_incremental_turns().1 > idle
        });
        // The delayed-job lookup follows the turn; then the loop is blocked again.
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(
            f.library.character_incremental_turns(),
            (turns + 1, idle + 1),
            "an idle owner found work"
        );
    }
    let connections = opened() - connections;
    eprintln!(
        "idle owner: {connections} connections over {minutes} simulated minutes ({:.1}/min)",
        connections as f64 / minutes as f64
    );
    assert!(
        connections <= minutes * IDLE_OWNER_CONNECTIONS_PER_MINUTE_GATE,
        "{connections} connections over {minutes} idle minutes exceeds {IDLE_OWNER_CONNECTIONS_PER_MINUTE_GATE}/min"
    );
    f.library.stop_character_incremental();
}

#[test]
fn idle_owner_resumes_queued_import_when_reader_closes() {
    let f = Fixture::new();
    f.target("A");
    let editor = crate::library::MemoEditor(f.library.clone());
    editor.suspend_organizer(true);
    f.library.start_character_incremental(idle_config(&f));
    assert!(character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion
    )
    .unwrap());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(job_state(&f, "asset-5").as_deref(), Some("pending"));
    editor.suspend_organizer(false);
    wait_for(Duration::from_secs(10), || {
        job_state(&f, "asset-5").as_deref() == Some("completed")
    });
    editor.stop_organizer();
}

#[test]
fn idle_owner_wakes_for_new_work_unpause_retry_time_and_stop() {
    let f = Fixture::new();
    f.target("A");
    f.library.start_character_incremental(idle_config(&f));
    wait_for(Duration::from_secs(10), || {
        f.library.character_incremental_turns().1 >= 1
    });
    std::thread::sleep(Duration::from_millis(100));
    // The safety timeout stays 60 s: anything below that proves a wake.
    let prompt = Duration::from_secs(2);

    // New work from another thread (an import, a folder move, a synced decision).
    assert!(character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-5",
        character_autotag::Cause::Ingestion
    )
    .unwrap());
    let took = wait_for(Duration::from_secs(10), || {
        job_state(&f, "asset-5").as_deref() == Some("completed")
    });
    assert!(took < prompt, "queued work waited {took:?}");

    // Paused work stays queued and starts as soon as automation resumes.
    f.library.set_character_incremental_paused(true).unwrap();
    // A turn that read the flag just before the pause may still claim; let it finish.
    std::thread::sleep(Duration::from_millis(300));
    assert!(character_autotag::enqueue(
        &f.library.connection().unwrap(),
        "asset-4",
        character_autotag::Cause::Ingestion
    )
    .unwrap());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(job_state(&f, "asset-4").as_deref(), Some("pending"));
    f.library.set_character_incremental_paused(false).unwrap();
    let took = wait_for(Duration::from_secs(10), || {
        job_state(&f, "asset-4").as_deref() == Some("completed")
    });
    assert!(took < prompt, "resumed work waited {took:?}");

    // A delayed job is claimed when its retry time arrives, not at the safety timeout.
    {
        let c = f.library.connection().unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-3", character_autotag::Cause::Ingestion).unwrap()
        );
        c.execute(
            "UPDATE character_autotag_jobs SET retry_at=?1 WHERE asset_id='asset-3'",
            [chrono::Utc::now().timestamp() + 2],
        )
        .unwrap();
    }
    let took = wait_for(Duration::from_secs(10), || {
        job_state(&f, "asset-3").as_deref() == Some("completed")
    });
    assert!(
        took >= Duration::from_millis(900) && took < Duration::from_secs(4),
        "delayed job ran after {took:?}"
    );

    // Stop reaches a blocked owner at once.
    let stopped = Instant::now();
    f.library.stop_character_incremental();
    wait_for(Duration::from_secs(5), || {
        !f.library.character_incremental.lock().unwrap().running
    });
    assert!(
        stopped.elapsed() < Duration::from_millis(400),
        "stop took {:?}",
        stopped.elapsed()
    );
}

#[test]
fn review_regression_retry_due_between_claim_and_deadline_runs_immediately() {
    let f = Fixture::new();
    f.target("A");
    let retry_at = chrono::Utc::now().timestamp() + 60;
    {
        let c = f.library.connection().unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
        );
        c.execute("UPDATE character_autotag_jobs SET retry_at=?1", [retry_at])
            .unwrap();
    }
    assert!(f
        .library
        .claim_character_autotag_with_profile(false)
        .unwrap()
        .is_none());
    // Advance only the deadline query's clock across the retry boundary, without a write/wake.
    let due = f
        .library
        .next_character_retry_at(false, retry_at * 1000)
        .unwrap();
    assert!(
        due.is_some(),
        "already-due work must not fall back to the 60-second safety sleep"
    );
    assert!(due.unwrap() <= Instant::now());
}

#[test]
fn review_regression_ineligible_retries_do_not_spin() {
    let f = Fixture::new();
    f.target("A");
    let now = chrono::Utc::now().timestamp_millis();
    let c = f.library.connection().unwrap();
    assert!(
        character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
    );
    drop(c);
    let execute = |sql: &str| f.library.connection().unwrap().execute(sql, []).unwrap();
    for retry in [0, now / 1000 + 60] {
        f.library
            .connection()
            .unwrap()
            .execute("UPDATE character_autotag_jobs SET retry_at=?1", [retry])
            .unwrap();
        execute("UPDATE character_autotag_control SET paused=1");
        assert!(f
            .library
            .next_character_retry_at(false, now)
            .unwrap()
            .is_none());
        execute("UPDATE character_autotag_control SET paused=0, reference_refresh_paused=1");
        execute("UPDATE character_autotag_jobs SET cause='reconsideration'");
        assert!(f
            .library
            .next_character_retry_at(false, now)
            .unwrap()
            .is_none());
        execute("UPDATE character_autotag_control SET reference_refresh_paused=0");
        assert!(f
            .library
            .next_character_retry_at(true, now)
            .unwrap()
            .is_none());
        execute("UPDATE character_autotag_jobs SET cause='manual_scan'");
        assert!(f
            .library
            .next_character_retry_at(true, now)
            .unwrap()
            .is_none());
        execute("UPDATE character_autotag_jobs SET cause='ingestion'");
    }
}

#[test]
fn broad_folder_rule_is_off_by_default_and_hides_without_deleting() {
    let f = Fixture::new();
    let a = f.ready("A");
    let b = f.ready_in_series("Nested B", &f.child);
    let c = f.library.connection().unwrap();
    let root: String = c
        .query_row(
            "SELECT parent_id FROM classification_entries WHERE id=?1",
            [&f.series],
            |r| r.get(0),
        )
        .unwrap();
    c.execute(
        "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
        [&root],
    )
    .unwrap();
    drop(c);
    // Off (the default): no job for an image saved directly in the broad folder.
    assert!(
        !f.library
            .character_incremental_status()
            .unwrap()
            .broad_folder_enabled
    );
    let c = f.library.connection().unwrap();
    assert!(
        !character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
    );
    let jobs = |c: &rusqlite::Connection| -> Vec<String> {
        c.prepare("SELECT state FROM character_autotag_jobs WHERE asset_id='asset-5'")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    assert!(jobs(&c).is_empty());
    drop(c);

    // On: a job; switched off before it runs, it waits unclaimed and does not count as work.
    f.library.set_character_broad_folder_scope(true).unwrap();
    let c = f.library.connection().unwrap();
    assert!(
        character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
    );
    drop(c);
    f.library.set_character_broad_folder_scope(false).unwrap();
    assert!(f.library.claim_character_autotag().unwrap().is_none());
    assert!(f
        .library
        .next_character_retry_at(false, 0)
        .unwrap()
        .is_none());
    assert!(
        !f.library
            .character_incremental_status()
            .unwrap()
            .work_active
    );
    f.library.set_character_broad_folder_scope(true).unwrap();
    assert!(
        f.library
            .character_incremental_status()
            .unwrap()
            .broad_folder_enabled
    );
    let job = f.library.claim_character_autotag().unwrap().unwrap();

    // Compared with both series; the competing vote keeps "A" a recommendation.
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    assert_eq!(context.targets.len(), 2);
    let predictions = [(&a, 6), (&b, 2)].into_iter().map(|(target, votes)| Prediction {
        target_id: target.id.clone(),
        result: ScanResult {
            asset_id: job.asset_id.clone(), content_hash: job.content_hash.clone(),
            state: "recommended".into(), error: None,
            evidence: Some(json!({"passed": votes >= 2, "wholeFallback": false,
                "queryBoxes": [[0,0,40,100]], "evidence": [{"matchedReferences": (0..votes).collect::<Vec<_>>(), "referenceDistances": vec![0.1; 6]}]})),
        },
    }).collect::<Vec<_>>();
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &predictions,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    drop(c);
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());

    let listed = |f: &Fixture| -> (bool, Vec<String>, bool) {
        let page = f
            .library
            .character_review_page(super::super::character_scan::ReviewQuery {
                series_id: f.series.clone(),
                target_id: Some(a.id.clone()),
                filter: "recommended".into(),
                after: None,
                limit: 10,
            })
            .unwrap();
        (
            f.library
                .character_review_pending(&f.series, &a.id)
                .unwrap(),
            page.rows.iter().map(|row| row.asset.id.clone()).collect(),
            f.library
                .b36_recommended_pairs()
                .unwrap()
                .iter()
                .any(|(_, asset)| asset == "asset-5"),
        )
    };
    assert_eq!(listed(&f), (true, vec!["asset-5".to_string()], true));

    // Off: hidden from review; re-saving the same image keeps the job and its evidence.
    f.library.set_character_broad_folder_scope(false).unwrap();
    assert_eq!(listed(&f), (false, Vec::new(), false));
    let c = f.library.connection().unwrap();
    assert!(
        !character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Classification)
            .unwrap()
    );
    assert_eq!(jobs(&c), vec!["completed".to_string()]);
    drop(c);

    // On again: the same candidate is back.
    f.library.set_character_broad_folder_scope(true).unwrap();
    assert_eq!(listed(&f), (true, vec!["asset-5".to_string()], true));
}

#[test]
fn tagger_pending_blocks_native_automatic_pass_and_manual_reaccept_sticks() {
    for reason in ["veto", "recommendation"] {
        let f = Fixture::new();
        let t = f.ready("Tagger");
        add_learned_reference(&f, &t.id);
        // Older pending rows remain visible but a Canary-only match cannot approve them.
        f.library.connection().unwrap().execute(
            "INSERT INTO character_tagger_candidates SELECT ?1,id,content_hash,?2,0.2,0.9,'now' FROM assets WHERE id='asset-5'",
            params![t.id, reason],
        ).unwrap();
        for manual in [false, true] {
            if manual {
                let t = f.library.get_character_target(&t.id).unwrap();
                f.library
                    .record_character_decisions(crate::library::characters::DecisionRequest {
                        target_id: t.id,
                        expected_fingerprint: t.fingerprint,
                        asset_ids: vec!["asset-5".into()],
                        decision: crate::library::characters::DecisionKind::Accepted,
                        scan_id: None,
                        baseline_fingerprint: None,
                    })
                    .unwrap();
            }
            character_autotag::enqueue(
                &f.library.connection().unwrap(),
                "asset-5",
                character_autotag::Cause::Reconsideration,
            )
            .unwrap();
            let job = f.library.claim_character_autotag().unwrap().unwrap();
            let mut c = f.library.connection().unwrap();
            let tx = c.transaction().unwrap();
            let context = f
                .library
                .character_autotag_context(&tx, &job, &"a".repeat(64))
                .unwrap();
            let prediction = Prediction {
                target_id: t.id.clone(),
                result: ScanResult {
                    asset_id: job.asset_id.clone(),
                    content_hash: job.content_hash.clone(),
                    state: "recommended".into(),
                    error: None,
                    evidence: Some(
                        json!({"passed":true,"wholeFallback":false,"queryBoxes":[[0,0,832,1216]],
                    "evidence":[{"matchedReferences":[0,1,2,3,4,5],"referenceDistances":vec![0.05;6]}]}),
                    ),
                },
            };
            f.library
                .finalize_incremental(
                    &tx,
                    &job,
                    &context,
                    &[prediction],
                    &BTreeSet::new(),
                    &BTreeSet::new(),
                )
                .unwrap();
            tx.commit().unwrap();
            drop(c);
            assert_eq!(
                !f.library
                    .character_relations_for_asset("asset-5")
                    .unwrap()
                    .is_empty(),
                manual
            );
            if manual {
                assert_eq!(f.library.connection().unwrap().query_row("SELECT origin FROM character_decisions WHERE target_id=?1 AND source_asset_id='asset-5' ORDER BY sequence DESC LIMIT 1",[&t.id],|r|r.get::<_,String>(0)).unwrap(),"manual");
            }
        }
    }
}

#[test]
fn tagger_agreement_requires_native_acceptance_and_preserves_manual_rejection() {
    for (pixai, canary, native_accepts, manual_reject) in [
        (0.85, 0.85, true, false),
        (0.9, 0.9, false, false),
        (0.9, 0.849, true, false),
        (0.849, 0.9, true, false),
        (0.9, 0.9, true, true),
    ] {
        let f = Fixture::new();
        let t = f.ready("Agreement");
        add_learned_reference(&f, &t.id);
        // Isolate the persisted pair consumed by the automatic pass. Registration
        // creates this row even when only one tagger clears the threshold.
        f.library.connection().unwrap().execute(
            "INSERT INTO character_tagger_candidates(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at)
             SELECT ?1,id,content_hash,'recommendation',?2,?3,'now' FROM assets WHERE id='asset-5'",
            params![t.id, pixai, canary],
        ).unwrap();
        assert_eq!(f.library.tagger_review_counts().unwrap().total, 1);
        if manual_reject {
            let current = f.library.get_character_target(&t.id).unwrap();
            f.library
                .record_character_decisions(crate::library::characters::DecisionRequest {
                    target_id: current.id,
                    expected_fingerprint: current.fingerprint,
                    asset_ids: vec!["asset-5".into()],
                    decision: crate::library::characters::DecisionKind::Rejected,
                    scan_id: None,
                    baseline_fingerprint: None,
                })
                .unwrap();
        }
        character_autotag::enqueue(
            &f.library.connection().unwrap(),
            "asset-5",
            character_autotag::Cause::Reconsideration,
        )
        .unwrap();
        let job = f.library.claim_character_autotag().unwrap().unwrap();
        let mut c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        let context = f
            .library
            .character_autotag_context(&tx, &job, &"a".repeat(64))
            .unwrap();
        let prediction = Prediction {
            target_id: t.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(),
                content_hash: job.content_hash.clone(),
                state: "recommended".into(),
                error: None,
                evidence: Some(
                    json!({"passed":native_accepts,"wholeFallback":false,"queryBoxes":[[0,0,832,1216]],
                "evidence":[{"matchedReferences":[0,1,2,3,4,5],"referenceDistances":vec![if native_accepts {0.05} else {0.9};6]}]}),
                ),
            },
        };
        f.library
            .finalize_incremental(
                &tx,
                &job,
                &context,
                &[prediction],
                &BTreeSet::new(),
                &BTreeSet::new(),
            )
            .unwrap();
        tx.commit().unwrap();
        drop(c);
        let accepted = pixai >= 0.85 && native_accepts && !manual_reject;
        assert_eq!(
            !f.library
                .character_relations_for_asset("asset-5")
                .unwrap()
                .is_empty(),
            accepted
        );
        assert_eq!(
            f.library.tagger_review_counts().unwrap().total,
            i64::from(!accepted && !manual_reject)
        );
        assert_eq!(
            f.library.tagger_review_items().unwrap().len(),
            usize::from(!accepted && !manual_reject)
        );
        if accepted || manual_reject {
            let decision: (String, String) = f.library.connection().unwrap().query_row("SELECT decision,origin FROM character_decisions WHERE target_id=?1 AND source_asset_id='asset-5' ORDER BY sequence DESC LIMIT 1", [&t.id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            assert_eq!(
                decision,
                if accepted {
                    ("accepted".into(), "automatic".into())
                } else {
                    ("rejected".into(), "manual".into())
                }
            );
        }
    }
}

#[test]
fn s36_catch_up_skips_scored_references_and_reuses_the_score_cache() {
    use crate::library::character_sources::ORIGINAL_OPENS;
    let f = Fixture::new();
    let target = f.ready("Cached");
    let cfg = idle_config(&f);
    let now = chrono::Utc::now().to_rfc3339();
    {
        let c = f.library.connection().unwrap();
        for id in [
            "asset-0", "asset-1", "asset-2", "asset-3", "asset-4", "asset-5",
        ] {
            character_autotag::enqueue(&c, id, character_autotag::Cause::Ingestion).unwrap();
            c.execute("UPDATE character_autotag_jobs SET state='completed',updated_at=?2 WHERE asset_id=?1", params![id, now]).unwrap();
        }
    }
    // 학습 인식 places this character: enough judged candidates and examples.
    crate::library::character_shadow_review::seed_readiness(
        f.temp.path(),
        &f.library.connection().unwrap(),
        &target.id,
        "idle-gate",
        "catch-up",
        (30, 0, 20),
    );
    let cache_path = f.temp.path().join(".cache/characters/s36_shadow.sqlite");
    let cache = rusqlite::Connection::open(&cache_path).unwrap();
    for i in 0..6 {
        cache
            .execute(
                "INSERT INTO scores(asset_id,content_hash,target_id,knn3,verdict,policy_version,feature_id,native_outcome,native_at,scored_at,prior_manual_rejections,origin)
                 VALUES(?1,'hash',?2,0.5,'none','idle-gate','feature','none','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',100,'live')",
                params![format!("asset-{i}"), target.id],
            )
            .unwrap();
    }
    struct Owner;
    impl Drop for Owner {
        fn drop(&mut self) {
            OWNER_THREAD.with(|owner| owner.set(false));
        }
    }
    OWNER_THREAD.with(|owner| owner.set(true));
    let _owner = Owner;
    let connections = || {
        f.library
            .character_wake
            .owner_connections
            .load(Ordering::Relaxed)
    };
    let before = connections();
    ORIGINAL_OPENS.with(|n| n.set(0));
    assert!(f.library.s36_catch_up(&cfg).unwrap().is_none());
    assert_eq!(
        ORIGINAL_OPENS.with(|n| n.get()),
        0,
        "cached scores must not resolve reference files"
    );
    assert_eq!(
        connections() - before,
        2,
        "one library and one cache connection for the whole pass"
    );
    let before = connections();
    assert!(f.library.s36_catch_up(&cfg).unwrap().is_none());
    assert_eq!(
        connections() - before,
        1,
        "a drained catch-up must not reopen the score cache"
    );
    cache
        .execute("DELETE FROM scores WHERE asset_id='asset-5'", [])
        .unwrap();
    f.library
        .character_incremental
        .lock()
        .unwrap()
        .s36_checked
        .clear();
    let pending = f.library.s36_catch_up(&cfg).unwrap().unwrap();
    assert_eq!(pending.asset_id, "asset-5");
    assert_eq!(
        pending.outcomes,
        BTreeMap::from([(target.id.clone(), "none".into())])
    );
    // The character is taken off automatic recognition: nobody is placed by 학습 인식.
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE character_targets SET manual_only=1 WHERE id=?1",
            [&target.id],
        )
        .unwrap();
    f.library
        .character_incremental
        .lock()
        .unwrap()
        .s36_checked
        .clear();
    #[cfg(unix)]
    f.library.character_reference_files.lock().unwrap().clear();
    ORIGINAL_OPENS.with(|n| n.set(0));
    assert!(f.library.s36_catch_up(&cfg).unwrap().is_none());
    assert_eq!(
        ORIGINAL_OPENS.with(|n| n.get()),
        0,
        "a series without a learning character must not resolve references even without a cached score"
    );
}

#[test]
fn character_shadow_queue_bulk_restart_and_replacement() {
    let f = Fixture::new();
    let target = f.ready("Bulk");
    {
        let mut c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        for i in 0..600 {
            let id = format!("bulk-{i}");
            let hash = format!("{i:064x}");
            tx.execute(
                "INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,
                    thumbnail_relative_path,byte_size,width,height,collected_at,status)
                 VALUES(?1,?2,'image',?1,?1,?1,1,1,1,'2026-01-01','normal')",
                params![id, hash],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO character_autotag_jobs(asset_id,generation,content_hash,relative_path,
                    classification_ids,state,review_state,updated_at)
                 VALUES(?1,1,?2,?1,'[]','completed','unresolved','2026-01-01')",
                params![id, hash],
            )
            .unwrap();
            let pending = crate::library::character_shadow::Pending {
                asset_id: id.clone(),
                relative_path: id,
                native_at: "2026-01-01".into(),
                content_hash: hash,
                outcomes: BTreeMap::from([(target.id.clone(), "recommended".into())]),
            };
            shadow_queue::enqueue(&tx, &pending, Some(1)).unwrap();
        }
        tx.commit().unwrap();
        // A crash between calculation and placement rolls back the acknowledgement.
        let tx = c.transaction().unwrap();
        let interrupted = shadow_queue::next(&tx).unwrap().unwrap();
        assert!(interrupted.finish(&tx).unwrap());
        tx.rollback().unwrap();
    }
    drop(f.library);
    let library = Library::open(f.temp.path()).unwrap();
    let mut c = library.connection().unwrap();
    let tx = c.transaction().unwrap();
    assert_eq!(shadow_queue::counts(&tx).unwrap().remaining, 600);
    let old = shadow_queue::next(&tx).unwrap().unwrap();
    assert_eq!(old.pending.asset_id, "bulk-0");
    tx.execute(
        "UPDATE character_autotag_jobs SET generation=2,state='pending' WHERE asset_id='bulk-0'",
        [],
    )
    .unwrap();
    tx.execute(
        "UPDATE character_autotag_jobs SET state='completed' WHERE asset_id='bulk-0'",
        [],
    )
    .unwrap();
    shadow_queue::enqueue(&tx, &old.pending, Some(2)).unwrap();
    assert!(!old.finish(&tx).unwrap());
    let mut seen = BTreeSet::new();
    while let Some(work) = shadow_queue::next(&tx).unwrap() {
        assert_eq!(work.pending.outcomes[&target.id], "recommended");
        assert!(seen.insert(work.pending.asset_id.clone()));
        assert!(work.finish(&tx).unwrap());
    }
    assert_eq!(seen.len(), 600);
    assert_eq!(shadow_queue::counts(&tx).unwrap().remaining, 0);
    tx.commit().unwrap();
}

#[test]
fn active_import_groups_people_and_holds_rivals_even_when_tags_arrive_late() {
    use super::super::tagger_review::tests::signals;
    for mode in ["pair", "collision", "series", "crossover", "corrected", "fallback", "work"] {
        let f = Fixture::new();
        f.library.set_character_broad_folder_scope(true).unwrap();
        let a = f.ready("A");
        let b = if mode == "crossover" {
            f.ready_in_series("B", &f.child)
        } else {
            f.ready("B")
        };
        let mut c = f.library.connection().unwrap();
        let parent: String = c.query_row("SELECT parent_id FROM classification_entries WHERE id=?1",
            [&f.series], |r| r.get(0)).unwrap();
        c.execute("UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'", [&parent]).unwrap();
        character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap();
        drop(c);
        if mode == "fallback" {
            f.library.save_character_series(crate::library::character_hub::Series {
                classification_id: f.child.clone(), hero_asset_id: None, auto_classify: true,
            }).unwrap();
            f.library.set_character_broad_folder_fallback(&parent, Some(&f.child)).unwrap();
        }
        let late = matches!(mode, "collision" | "corrected" | "fallback" | "work");
        let tag = || {
            if mode == "work" {
                f.library.connection().unwrap().execute_batch(
                    "INSERT INTO auto_tag_vocabulary VALUES('story','copyright');
                     INSERT INTO asset_auto_tags SELECT id,'story',0.95 FROM assets
                       WHERE id IN ('asset-0','asset-1','asset-2','asset-3','asset-5');"
                ).unwrap();
                return;
            }
            signals(&f, &a, 0.91, 0.0);
            signals(&f, &b, 0.91, 0.0);
        };
        if !late { tag(); }
        let job = f.library.claim_character_autotag().unwrap().unwrap();
        c = f.library.connection().unwrap();
        let tx = c.transaction().unwrap();
        let context = f.library.character_autotag_context(&tx, &job, &"a".repeat(64)).unwrap();
        let pass = mode != "series";
        let predictions = [&a, &b].into_iter().enumerate().map(|(i, target)| Prediction {
            target_id: target.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(), content_hash: job.content_hash.clone(),
                state: if pass { "recommended" } else { "unmatched" }.into(), error: None,
                evidence: Some(json!({"passed":pass,"wholeFallback":false,
                    "bestQueryCrop":if mode == "collision" {0} else {i},
                    "queryBoxes":[[0,0,40,100],[60,0,100,100]],
                    "evidence":[{"matchedReferences":[0,1]},{"matchedReferences":[0,1]}]})),
            },
        }).collect::<Vec<_>>();
        let learning = super::super::character_shadow_review::LearningTargets::of(
            context.targets.iter().map(|t| t.id.clone()));
        f.library.finalize_incremental_augmented(&tx, &job, &context, &predictions,
            &BTreeSet::new(), &BTreeSet::new(), None, &learning).unwrap();
        tx.commit().unwrap();
        drop(c);
        if late {
            if mode == "fallback" {
                assert_eq!(f.library.asset_routing_state("asset-5").unwrap(),
                    Some((Some(parent.clone()), "auto_unmatched".into())));
            }
            tag();
            let mut db = f.library.connection().unwrap();
            if mode == "corrected" {
                super::super::character_scope::mark_user_corrected(&db, "asset-5").unwrap();
            }
            f.library.apply_imported_recommendations(&mut db).unwrap();
        }
        let db = f.library.connection().unwrap();
        let folder: String = db.query_row("SELECT classification_id FROM asset_classifications WHERE asset_id='asset-5'",
            [], |r| r.get(0)).unwrap();
        assert_eq!(folder, if matches!(mode,"crossover" | "corrected") {parent} else {f.series.clone()}, "{mode}");
        let count = |role: &str| db.query_row("SELECT COUNT(*) FROM character_relations r JOIN character_targets t ON t.id=r.target_id
            WHERE r.asset_id='asset-5' AND t.role=?1", [role], |r| r.get::<_,i64>(0)).unwrap();
        assert_eq!(count("character"), if matches!(mode,"pair" | "fallback") {2} else {0}, "{mode}");
        assert_eq!(count("extras"), i64::from(matches!(mode,"series" | "work")), "{mode}");
        let pending: i64 = db.query_row("SELECT COUNT(*) FROM character_tagger_pending WHERE asset_id='asset-5'",
            [], |r| r.get(0)).unwrap();
        assert_eq!(pending, if matches!(mode,"pair" | "series" | "fallback" | "work") {0} else {2}, "{mode}");
    }
}

#[test]
fn v2_cross_series_crossover_routes_to_review_without_auto_assignment() {
    let f = Fixture::new();
    f.library.set_character_broad_folder_scope(true).unwrap();
    let a = f.ready("A");
    let b = f.ready_in_series("B", &f.child);
    add_learned_reference(&f, &a.id);
    add_learned_reference(&f, &b.id);
    let parent: String = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT parent_id FROM classification_entries WHERE id=?1",
            [&f.series],
            |r| r.get(0),
        )
        .unwrap();
    {
        let c = f.library.connection().unwrap();
        c.execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
            [&parent],
        )
        .unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
        );
    }
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let boxes = json!([[0, 0, 40, 100], [60, 0, 100, 100]]);
    let predictions = [(&a, 0usize), (&b, 1usize)]
        .into_iter()
        .map(|(target, person)| {
            let mut rows = vec![
                json!({"matchedReferences": [], "referenceDistances": vec![0.4; 6]}),
                json!({"matchedReferences": [], "referenceDistances": vec![0.4; 6]}),
            ];
            rows[person] = json!({
                "matchedReferences": [0, 1, 2, 3, 4, 5],
                "referenceDistances": vec![0.1; 6]
            });
            Prediction {
                target_id: target.id.clone(),
                result: ScanResult {
                    asset_id: job.asset_id.clone(),
                    content_hash: job.content_hash.clone(),
                    state: "recommended".into(),
                    error: None,
                    evidence: Some(json!({
                        "passed": true,
                        "wholeFallback": false,
                        "queryBoxes": boxes,
                        "evidence": rows
                    })),
                },
            }
        })
        .collect::<Vec<_>>();
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &predictions,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    let saved_folder: String = c
        .query_row(
            "SELECT classification_id FROM asset_classifications WHERE asset_id='asset-5'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    drop(c);
    assert_eq!(saved_folder, parent);
    assert!(f.library.character_relations_for_asset("asset-5").unwrap().is_empty());
    assert_eq!(
        f.library.character_autotag_job("asset-5").unwrap().unwrap().review_state,
        "unresolved"
    );
    let editor = crate::library::MemoEditor(f.library.clone());
    let pending = || {
        let (rows, _) = editor.confirmation_snapshot("").unwrap();
        rows.into_iter()
            .filter(|r| r["id"] == "asset-5")
            .map(|r| r["target"].as_str().unwrap().to_owned())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(pending(), BTreeSet::from([a.id.clone(), b.id.clone()]));
    assert_eq!(editor.series_confirm_count(&f.series), Some(1));
    f.library.record_character_decisions(super::super::characters::DecisionRequest {
        target_id: a.id.clone(),
        expected_fingerprint: a.fingerprint.clone(),
        asset_ids: vec!["asset-5".into()],
        decision: super::super::characters::DecisionKind::Accepted,
        baseline_fingerprint: None,
        scan_id: None,
    }).unwrap();
    assert_eq!(pending(), BTreeSet::from([b.id.clone()]));
}

#[test]
fn v2_normal_unmatched_routes_series_and_broad_folder_to_extras() {
    let f = Fixture::new();
    f.library.set_character_broad_folder_scope(true).unwrap();
    let a = f.ready("A");
    // 1. Direct series save (e.g. 젠레스/명조/리버스) -> own series 미등록.
    {
        let c = f.library.connection().unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
        );
    }
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let unmatched = vec![Prediction {
        target_id: a.id.clone(),
        result: ScanResult {
            asset_id: job.asset_id.clone(),
            content_hash: job.content_hash.clone(),
            state: "unmatched".into(),
            error: None,
            evidence: Some(json!({
                "passed": false,
                "wholeFallback": false,
                "queryBoxes": [[0, 0, 40, 100]],
                "evidence": [{"matchedReferences": [], "referenceDistances": vec![0.4; 5]}]
            })),
        },
    }];
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &unmatched,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    let series_extras: String = c
        .query_row(
            "SELECT id FROM character_targets WHERE series_classification_id=?1 AND role='extras' AND extras_group_id IS NULL",
            [&f.series],
            |r| r.get(0),
        )
        .unwrap();
    drop(c);
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![series_extras]
    );
    assert_eq!(
        f.library.asset_routing_state("asset-5").unwrap(),
        Some((None, "auto_unmatched".into()))
    );

    // 2. Broad folder save (e.g. 게임) with fallback series (게임 모음) -> fallback series 미등록.
    f.library
        .save_character_series(crate::library::character_hub::Series {
            classification_id: f.child.clone(),
            hero_asset_id: None,
            auto_classify: true,
        })
        .unwrap();
    let parent: String = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT parent_id FROM classification_entries WHERE id=?1",
            [&f.series],
            |r| r.get(0),
        )
        .unwrap();
    f.library
        .set_character_broad_folder_fallback(&parent, Some(&f.child))
        .unwrap();
    {
        let c = f.library.connection().unwrap();
        c.execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
            [&parent],
        )
        .unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-6", character_autotag::Cause::Ingestion).unwrap()
        );
    }
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let unmatched = context
        .targets
        .iter()
        .map(|t| Prediction {
            target_id: t.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(),
                content_hash: job.content_hash.clone(),
                state: "unmatched".into(),
                error: None,
                evidence: Some(json!({
                    "passed": false,
                    "wholeFallback": false,
                    "queryBoxes": [[0, 0, 40, 100]],
                    "evidence": [{"matchedReferences": [], "referenceDistances": vec![0.4; 5]}]
                })),
            },
        })
        .collect::<Vec<_>>();
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &unmatched,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    let moved_folder: String = c
        .query_row(
            "SELECT classification_id FROM asset_classifications WHERE asset_id='asset-6'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let fallback_extras: String = c
        .query_row(
            "SELECT id FROM character_targets WHERE series_classification_id=?1 AND role='extras' AND extras_group_id IS NULL",
            [&f.child],
            |r| r.get(0),
        )
        .unwrap();
    drop(c);
    assert_eq!(moved_folder, f.child);
    assert_eq!(
        f.library.character_relations_for_asset("asset-6").unwrap(),
        vec![fallback_extras]
    );
    assert_eq!(
        f.library.asset_routing_state("asset-6").unwrap(),
        Some((Some(parent), "auto_unmatched".into()))
    );
}

#[test]
fn v2_user_edit_protection_guards_in_flight_result_and_refresh_selection() {
    use super::super::characters::{DecisionKind, DecisionRequest};
    let f = Fixture::new();
    let a = f.ready("A");
    let b = f.ready("B");
    add_learned_reference(&f, &a.id);
    {
        let c = f.library.connection().unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
        );
    }
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    // User manually assigns B while analysis for asset-5 is in flight.
    f.library
        .record_character_decisions(DecisionRequest {
            target_id: b.id.clone(),
            expected_fingerprint: b.fingerprint.clone(),
            asset_ids: vec!["asset-5".into()],
            decision: DecisionKind::Accepted,
            baseline_fingerprint: None,
            scan_id: None,
        })
        .unwrap();
    assert_eq!(
        f.library.asset_routing_state("asset-5").unwrap(),
        Some((None, "user_corrected".into()))
    );
    // Late-arriving automatic result recommends A -> must preserve user's B without adding A.
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let predictions = vec![
        Prediction {
            target_id: a.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(),
                content_hash: job.content_hash.clone(),
                state: "recommended".into(),
                error: None,
                evidence: Some(json!({
                    "passed": true,
                    "wholeFallback": false,
                    "queryBoxes": [[0, 0, 40, 100]],
                    "evidence": [{"matchedReferences": [0, 1, 2, 3, 4, 5], "referenceDistances": vec![0.1; 6]}]
                })),
            },
        },
        Prediction {
            target_id: b.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(),
                content_hash: job.content_hash.clone(),
                state: "unmatched".into(),
                error: None,
                evidence: Some(json!({
                    "passed": false,
                    "wholeFallback": false,
                    "queryBoxes": [[0, 0, 40, 100]],
                    "evidence": [{"matchedReferences": [], "referenceDistances": vec![0.4; 5]}]
                })),
            },
        },
    ];
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &predictions,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    drop(c);
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![b.id.clone()]
    );
}

#[test]
fn v2_weak_recommended_not_in_attention_queue_routes_to_extras() {
    weak_recommendation_with_fallback(true);
}

#[test]
fn v2_disabled_fallback_keeps_the_original_folder() {
    weak_recommendation_with_fallback(false);
}

fn weak_recommendation_with_fallback(enabled: bool) {
    let f = Fixture::new();
    f.library.set_character_broad_folder_scope(true).unwrap();
    let a = f.ready("A");
    let b = f.ready("B");
    f.library
        .save_character_series(crate::library::character_hub::Series {
            classification_id: f.child.clone(),
            hero_asset_id: None,
            auto_classify: true,
        })
        .unwrap();
    let parent: String = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT parent_id FROM classification_entries WHERE id=?1",
            [&f.series],
            |r| r.get(0),
        )
        .unwrap();
    f.library
        .set_character_broad_folder_fallback(&parent, Some(&f.child))
        .unwrap();
    if !enabled {
        f.library.save_character_series(crate::library::character_hub::Series {
            classification_id: f.child.clone(),
            hero_asset_id: None,
            auto_classify: false,
        }).unwrap();
        assert!(f.library.set_character_broad_folder_fallback(&parent, Some(&f.child)).is_err());
    }
    {
        let c = f.library.connection().unwrap();
        c.execute(
            "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-6'",
            [&parent],
        )
        .unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-6", character_autotag::Cause::Ingestion).unwrap()
        );
    }
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    // Real-world case: 1 weak raw `recommended` (2 matched refs, below automatic threshold)
    // alongside `unmatched` targets, with nothing in `character_tagger_pending` or
    // `character_member_pending` -> must route to fallback series 미등록.
    let predictions = vec![
        Prediction {
            target_id: a.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(),
                content_hash: job.content_hash.clone(),
                state: "recommended".into(),
                error: None,
                evidence: Some(json!({
                    "passed": true,
                    "wholeFallback": false,
                    "distance": 0.1946,
                    "queryBoxes": [[0, 0, 40, 100], [50, 0, 90, 100], [1418, 698, 1539, 794]],
                    "evidence": [
                        {"matchedReferences": [], "referenceDistances": vec![0.4; 5]},
                        {"matchedReferences": [], "referenceDistances": vec![0.4; 5]},
                        {"matchedReferences": [14, 23], "referenceDistances": vec![0.1946, 0.201, 0.35, 0.4, 0.45]}
                    ]
                })),
            },
        },
        Prediction {
            target_id: b.id.clone(),
            result: ScanResult {
                asset_id: job.asset_id.clone(),
                content_hash: job.content_hash.clone(),
                state: "unmatched".into(),
                error: None,
                evidence: Some(json!({
                    "passed": false,
                    "wholeFallback": false,
                    "queryBoxes": [[0, 0, 40, 100], [50, 0, 90, 100], [1418, 698, 1539, 794]],
                    "evidence": [
                        {"matchedReferences": [], "referenceDistances": vec![0.4; 5]},
                        {"matchedReferences": [], "referenceDistances": vec![0.4; 5]},
                        {"matchedReferences": [], "referenceDistances": vec![0.4; 5]}
                    ]
                })),
            },
        },
    ];
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &predictions,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    let moved_folder: String = c
        .query_row(
            "SELECT classification_id FROM asset_classifications WHERE asset_id='asset-6'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    if !enabled {
        drop(c);
        assert_eq!(moved_folder, parent);
        assert!(f.library.character_relations_for_asset("asset-6").unwrap().is_empty());
        assert_eq!(f.library.asset_routing_state("asset-6").unwrap(), None);
        return;
    }
    let fallback_extras: String = c
        .query_row(
            "SELECT id FROM character_targets WHERE series_classification_id=?1 AND role='extras' AND extras_group_id IS NULL",
            [&f.child],
            |r| r.get(0),
        )
        .unwrap();
    drop(c);
    assert_eq!(moved_folder, f.child);
    assert_eq!(
        f.library.character_relations_for_asset("asset-6").unwrap(),
        vec![fallback_extras]
    );
    assert_eq!(
        f.library.asset_routing_state("asset-6").unwrap(),
        Some((Some(parent), "auto_unmatched".into()))
    );
}

#[test]
fn v2_attention_review_queue_item_stays_out_of_extras() {
    let f = Fixture::new();
    let a = f.ready("A");
    {
        let c = f.library.connection().unwrap();
        let (asset_hash, revision): (String, i64) = c
            .query_row(
                "SELECT (SELECT content_hash FROM assets WHERE id='asset-5'),
                        (SELECT revision FROM character_targets WHERE id=?1)",
                [&a.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        c.execute(
            "INSERT INTO character_member_recommendations(asset_id,asset_hash,target_id,target_revision,evidence_json)
             VALUES('asset-5',?1,?2,?3,'{}')",
            params![asset_hash, a.id, revision],
        )
        .unwrap();
        assert!(
            character_autotag::enqueue(&c, "asset-5", character_autotag::Cause::Ingestion).unwrap()
        );
    }
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    let mut c = f.library.connection().unwrap();
    let tx = c.transaction().unwrap();
    let context = f
        .library
        .character_autotag_context(&tx, &job, &"a".repeat(64))
        .unwrap();
    let unmatched = vec![Prediction {
        target_id: a.id.clone(),
        result: ScanResult {
            asset_id: job.asset_id.clone(),
            content_hash: job.content_hash.clone(),
            state: "unmatched".into(),
            error: None,
            evidence: Some(json!({
                "passed": false,
                "wholeFallback": false,
                "queryBoxes": [[0, 0, 40, 100]],
                "evidence": [{"matchedReferences": [], "referenceDistances": vec![0.4; 5]}]
            })),
        },
    }];
    f.library
        .finalize_incremental(
            &tx,
            &job,
            &context,
            &unmatched,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
    tx.commit().unwrap();
    drop(c);
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());
    assert_eq!(f.library.asset_routing_state("asset-5").unwrap(), None);
}
