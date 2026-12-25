use super::*;
use crate::library::{
    db,
    models::{ClassificationKind, CreateClassification, SetAssetClassification},
};
use std::{fs, path::Path};

#[test]
fn listing_targets_prepares_the_same_statements_for_20_or_200_targets() {
    let f = Fixture::new();
    let mut created = Vec::new();
    let mut counts = Vec::new();
    for total in [20, 200] {
        while created.len() < total {
            let name = format!("Target {:03}", created.len());
            // Every tenth target belongs to another series, where the copied references are
            // out of scope (stored directly: the editor refuses them).
            created.push(if created.len() % 10 == 9 {
                let id = f
                    .library
                    .save_character_target(TargetDraft {
                        id: None,
                        expected_revision: None,
                        series_classification_id: Some(f.outside.clone()),
                        linked_classification_id: None,
                        display_name: name,
                        description: String::new(),
                        thumbnail_asset_id: None,
                        enabled: true,
                    })
                    .unwrap()
                    .id;
                f.library.connection().unwrap().execute(
                    "INSERT INTO character_references SELECT ?1,slot,asset_id,asset_hash FROM character_references WHERE target_id=?2",
                    params![id, created[0]],
                ).unwrap();
                id
            } else {
                f.ready(&name).id
            });
        }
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
        f.library.connection().unwrap().execute(
            "INSERT OR IGNORE INTO character_learned_references(target_id,asset_id,asset_hash,created_at) VALUES(?1,'asset-5',?2,'now')",
            params![created[0], hash],
        ).unwrap();
        crate::library::PREPARED_SELECTS.with(|count| count.set(0));
        let listed = f.library.list_character_targets().unwrap();
        counts.push(crate::library::PREPARED_SELECTS.with(|count| count.get()));
        assert_eq!(listed.len(), total);
        for target in &listed {
            let single = f.library.get_character_target(&target.id).unwrap();
            assert_eq!(target.fingerprint, single.fingerprint);
            let in_series = target.series_classification_id.as_deref() == Some(f.series.as_str());
            assert_eq!(target.ready, in_series, "{}", target.display_name);
            assert_eq!(target.references.len(), 5);
            assert!(target
                .references
                .iter()
                .all(|r| r.status == if in_series { "ready" } else { "ineligible" }));
        }
        let first = listed.iter().find(|t| t.id == created[0]).unwrap();
        assert_eq!(first.learned_references.len(), 1);
        assert_eq!(first.learned_references[0].status, "ready");
    }
    // One read per table for any number of targets (it was several per target).
    assert_eq!(counts[0], counts[1], "{counts:?}");
    assert!(counts[1] <= 40, "{counts:?}");
}

#[test]
fn listed_character_targets_carry_thumbnail_revisions_outside_the_fingerprint() {
    let f = Fixture::new();
    let target = f.ready("Pilot");
    let revision =
        |id: &str| super::super::models::thumbnail_revision(&format!("thumbnails/{id}.webp"));
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE character_targets SET thumbnail_asset_id='asset-5' WHERE id=?1",
            [&target.id],
        )
        .unwrap();
    // A trashed reference has no served thumbnail, so no cacheable URL is claimed for it.
    f.library.trash_assets(&["asset-4".into()]).unwrap();
    let listed = f.library.list_character_targets().unwrap();
    let listed = listed.iter().find(|item| item.id == target.id).unwrap();
    for id in ["asset-0", "asset-1", "asset-2", "asset-3", "asset-5"] {
        assert_eq!(
            listed.thumbnail_revisions.get(id),
            Some(&revision(id)),
            "{id}"
        );
    }
    assert!(!listed.thumbnail_revisions.contains_key("asset-4"));
    assert_eq!(
        serde_json::to_value(listed).unwrap()["thumbnailRevisions"]["asset-5"],
        serde_json::json!(revision("asset-5"))
    );
    let read = f.library.get_character_target(&target.id).unwrap();
    assert_eq!(read.fingerprint, listed.fingerprint);
}

#[test]
fn unified_references_survive_trash_restore_and_settings_save() {
    let f = Fixture::new();
    let target = f.ready("Unified");
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    let target = f
        .library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    let original_fingerprint =
        crate::library::character_reference_candidates::reference_set_hash(&target).unwrap();
    for asset_id in ["asset-0", "asset-5"] {
        f.library.trash_assets(&[asset_id.into()]).unwrap();
        let remaining = f.library.get_character_target(&target.id).unwrap();
        assert!(
            remaining.ready,
            "either kind of reference can be trashed without blocking five remaining references"
        );
        assert_ne!(
            crate::library::character_reference_candidates::reference_set_hash(&remaining).unwrap(),
            original_fingerprint
        );
        let ids = remaining
            .references
            .iter()
            .chain(&remaining.learned_references)
            .filter(|r| r.status == "ready")
            .filter_map(|r| r.asset_id.clone())
            .collect::<Vec<_>>();
        f.library
            .replace_character_references(&target.id, remaining.revision, &ids)
            .unwrap();
        f.library.restore_assets(&[asset_id.into()]).unwrap();
        let restored = f.library.get_character_target(&target.id).unwrap();
        assert_eq!(
            restored
                .references
                .iter()
                .chain(&restored.learned_references)
                .filter(|r| r.status == "ready")
                .count(),
            6
        );
    }
    let refreshes: i64 = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM character_reference_refreshes",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        refreshes, 0,
        "reference edits must not enqueue historical analysis"
    );
}

#[test]
fn unified_reference_selection_accepts_six_and_removes_either_kind() {
    let f = Fixture::new();
    let target = f.target("Unified");
    let ids = (0..6).map(|i| format!("asset-{i}")).collect::<Vec<_>>();
    let target = f
        .library
        .replace_character_references(&target.id, target.revision, &ids)
        .unwrap();
    assert!(target.ready);
    f.decide(&target, &["asset-0", "asset-5"], DecisionKind::Accepted)
        .unwrap();
    let target = f
        .library
        .exclude_character_reference(&target.id, target.revision, "asset-0")
        .unwrap();
    assert!(target.ready);
    let target = f
        .library
        .exclude_character_reference(&target.id, target.revision, "asset-5")
        .unwrap();
    assert!(!target.ready);
    assert_eq!(
        target
            .references
            .iter()
            .chain(&target.learned_references)
            .count(),
        4
    );
    let excluded: i64 = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM character_reference_exclusions WHERE target_id=?1",
            [&target.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(excluded, 2);
    assert_eq!(
        f.library.character_relations_for_asset("asset-0").unwrap(),
        vec![target.id.clone()]
    );
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![target.id.clone()]
    );
}

#[test]
fn character_move_accepts_an_asset_from_an_unrelated_folder() {
    let f = Fixture::new();
    let target = f.target("Manual target");

    assert_eq!(
        f.library
            .move_assets_to_character(
                target.id.clone(),
                target.fingerprint.clone(),
                vec!["asset-6".into()],
            )
            .unwrap(),
        1
    );

    let connection = f.library.connection().unwrap();
    let folder: String = connection
        .query_row(
            "SELECT classification_id FROM asset_classifications WHERE asset_id='asset-6'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(folder, f.series);
    drop(connection);
    assert_eq!(
        f.library.character_relations_for_asset("asset-6").unwrap(),
        vec![target.id]
    );
}

#[test]
fn character_move_corrects_only_the_mistake_and_rolls_back_a_failed_destination() {
    let f = Fixture::new();
    f.library
        .save_character_series(crate::library::character_hub::Series {
            classification_id: f.series.clone(),
            hero_asset_id: None,
            auto_classify: true,
        })
        .unwrap();
    let wrong = f.target("Wrong");
    let other = f.ready_in_series("Other", &f.series);
    let right = f.ready_in_series("Right", &f.series);
    let extras = f.library.ensure_character_extras(&f.series, None).unwrap();
    let link = |target: &Target| CharacterMoveTarget {
        target_id: target.id.clone(),
        expected_fingerprint: target.fingerprint.clone(),
    };
    let correct = |to: &Target| {
        f.library.correct_character_assignment(
            link(&wrong),
            link(to),
            vec!["asset-5".into()],
        )
    };
    for target in [&wrong, &other] {
        f.decide(target, &["asset-5"], DecisionKind::Accepted).unwrap();
    }
    // The other person still belongs, so the unnamed bucket must reject the move.
    assert!(correct(&extras).is_err());
    assert!(f.library.character_relations_for_asset("asset-5").unwrap().contains(&wrong.id));
    assert_eq!(correct(&right).unwrap(), 1);
    let members = f.library.character_relations_for_asset("asset-5").unwrap();
    assert_eq!(members.len(), 2);
    assert!(members.contains(&other.id) && members.contains(&right.id));
}

#[test]
fn character_move_uses_the_first_series_and_accepts_cross_series_targets() {
    let f = Fixture::new();
    let first = f.target("First series target");
    let second_series = folder(&f.library, "Second series", None);
    let second = f
        .library
        .save_character_target(TargetDraft {
            id: None,
            expected_revision: None,
            series_classification_id: Some(second_series),
            linked_classification_id: None,
            display_name: "Second series target".into(),
            description: String::new(),
            thumbnail_asset_id: None,
            enabled: true,
        })
        .unwrap();

    assert_eq!(
        f.library
            .move_assets_to_characters(
                vec![
                    CharacterMoveTarget {
                        target_id: first.id.clone(),
                        expected_fingerprint: first.fingerprint.clone(),
                    },
                    CharacterMoveTarget {
                        target_id: second.id.clone(),
                        expected_fingerprint: second.fingerprint.clone(),
                    },
                ],
                vec!["asset-6".into()],
            )
            .unwrap(),
        1
    );

    let connection = f.library.connection().unwrap();
    let folder: String = connection
        .query_row(
            "SELECT classification_id FROM asset_classifications WHERE asset_id='asset-6'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(folder, f.series);
    drop(connection);
    let relations = f.library.character_relations_for_asset("asset-6").unwrap();
    assert_eq!(relations.len(), 2);
    assert!(relations.contains(&first.id));
    assert!(relations.contains(&second.id));
}

#[test]
fn character_move_consumes_tagger_candidates_for_every_accepted_pair() {
    let f = Fixture::new();
    let first = f.target("First pending target");
    let second = f.target("Second pending target");
    let connection = f.library.connection().unwrap();
    let hash: String = connection
        .query_row(
            "SELECT content_hash FROM assets WHERE id='asset-6'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    for target in [&first, &second] {
        connection
            .execute(
                "INSERT INTO character_tagger_candidates
                 (target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at)
                 VALUES(?1,'asset-6',?2,'recommendation',0.91,0.0,'now')",
                params![target.id, hash],
            )
            .unwrap();
    }
    drop(connection);

    f.library
        .move_assets_to_characters(
            vec![
                CharacterMoveTarget {
                    target_id: first.id,
                    expected_fingerprint: first.fingerprint,
                },
                CharacterMoveTarget {
                    target_id: second.id,
                    expected_fingerprint: second.fingerprint,
                },
            ],
            vec!["asset-6".into()],
        )
        .unwrap();

    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_tagger_candidates WHERE asset_id='asset-6'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap(),
        0
    );
}

#[test]
fn character_move_names_the_target_when_an_exclusion_blocks_acceptance() {
    let f = Fixture::new();
    let target = f.target("제외 대상");
    f.library
        .connection()
        .unwrap()
        .execute(
            "INSERT INTO character_series_asset_exclusions(series_id,asset_id,created_at)
             VALUES(?1,'asset-6','now')",
            [&f.series],
        )
        .unwrap();

    let error = f
        .library
        .move_assets_to_character(target.id, target.fingerprint, vec!["asset-6".into()])
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "제외 대상: 캐릭터 분류에서 제외된 자산입니다. 먼저 제외를 해제해 주세요."
    );
    assert_eq!(
        f.library.get_asset_classifications("asset-6").unwrap()[0].id,
        f.outside
    );
}

#[test]
fn character_move_preserves_originals_and_excluded_source_folders() {
    let f = Fixture::new();
    let target = f.target("보호 대상");
    let originals: String = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT classification_id FROM classification_roles WHERE role='originals'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-6".into()],
            classification_id: Some(originals.clone()),
        })
        .unwrap();

    let error = f
        .library
        .move_assets_to_character(
            target.id.clone(),
            target.fingerprint.clone(),
            vec!["asset-6".into()],
        )
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "보호 대상: 오리지널 보관 영역의 자산은 이동할 수 없습니다."
    );
    // Only a 태거 검토 decision may take an image out of the originals area;
    // the gallery/series 캐릭터 picker and the plain membership-only move keep refusing.
    let error = f
        .library
        .move_assets_to_characters(
            vec![CharacterMoveTarget {
                target_id: target.id.clone(),
                expected_fingerprint: target.fingerprint.clone(),
            }],
            vec!["asset-6".into()],
        )
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "보호 대상: 오리지널 보관 영역의 자산은 이동할 수 없습니다."
    );
    let error = f
        .library
        .move_assets_to_character_without_learning(
            target.id.clone(),
            target.fingerprint.clone(),
            vec!["asset-6".into()],
        )
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "보호 대상: 오리지널 보관 영역의 자산은 이동할 수 없습니다."
    );
    assert_eq!(
        f.library.get_asset_classifications("asset-6").unwrap()[0].id,
        originals
    );
    assert!(f
        .library
        .character_relations_for_asset("asset-6")
        .unwrap()
        .is_empty());

    let excluded_folder = folder(&f.library, "Excluded source", Some(f.series.clone()));
    f.library
        .set_character_folder_excluded(crate::library::character_folders::FolderExclusionRequest {
            classification_id: excluded_folder.clone(),
            excluded: true,
        })
        .unwrap();
    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-6".into()],
            classification_id: Some(excluded_folder.clone()),
        })
        .unwrap();

    let error = f
        .library
        .move_assets_to_character(target.id, target.fingerprint, vec!["asset-6".into()])
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "보호 대상: 캐릭터 분류에서 제외된 폴더의 자산입니다."
    );
    assert_eq!(
        f.library.get_asset_classifications("asset-6").unwrap()[0].id,
        excluded_folder
    );
}

#[test]
fn character_assign_suggestions_only_include_eligible_undecided_pairs() {
    let f = Fixture::new();
    let eligible = f.target("Eligible");
    let disabled = f.target("Disabled");
    let accepted = f.target("Accepted");
    let rejected = f.target("Rejected");
    let excluded_series = folder(&f.library, "Excluded series", None);
    let series_excluded = f
        .library
        .save_character_target(TargetDraft {
            id: None,
            expected_revision: None,
            series_classification_id: Some(excluded_series.clone()),
            linked_classification_id: None,
            display_name: "Series excluded".into(),
            description: String::new(),
            thumbnail_asset_id: None,
            enabled: true,
        })
        .unwrap();
    let folder_excluded = f.target("Folder excluded");
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE character_targets SET enabled=0 WHERE id=?1",
            [&disabled.id],
        )
        .unwrap();
    f.decide(&accepted, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    f.decide(&rejected, &["asset-5"], DecisionKind::Rejected)
        .unwrap();
    let excluded_folder = folder(&f.library, "Excluded", Some(f.series.clone()));
    f.library
        .set_character_folder_excluded(crate::library::character_folders::FolderExclusionRequest {
            classification_id: excluded_folder.clone(),
            excluded: true,
        })
        .unwrap();
    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-6".into()],
            classification_id: Some(excluded_folder),
        })
        .unwrap();

    let connection = f.library.connection().unwrap();
    connection
        .execute(
            "INSERT INTO character_series_asset_exclusions(series_id,asset_id,created_at)
             VALUES(?1,'asset-5','now')",
            [&excluded_series],
        )
        .unwrap();
    connection
        .execute_batch(
            "INSERT INTO tagger_character_vocabulary(source,tag) VALUES
                ('pixai','eligible'),('canary','eligible'),('pixai','disabled'),
                ('pixai','accepted'),('pixai','rejected'),
                ('pixai','series-excluded'),('pixai','folder-excluded');
             INSERT INTO asset_tagger_coverage(asset_id,source) VALUES
                ('asset-5','pixai'),('asset-5','canary'),('asset-6','pixai');",
        )
        .unwrap();
    for (target, tag) in [
        (&eligible, "eligible"),
        (&disabled, "disabled"),
        (&accepted, "accepted"),
        (&rejected, "rejected"),
        (&series_excluded, "series-excluded"),
        (&folder_excluded, "folder-excluded"),
    ] {
        connection
            .execute(
                "INSERT INTO character_target_tagger_tags(target_id,tag) VALUES(?1,?2)",
                params![target.id, tag],
            )
            .unwrap();
    }
    connection
        .execute_batch(
            "INSERT INTO asset_tagger_character_scores VALUES
                ('asset-5','pixai','eligible',0.91),
                ('asset-5','canary','eligible',0.92),
                ('asset-5','pixai','disabled',0.93),
                ('asset-5','pixai','accepted',0.94),
                ('asset-5','pixai','rejected',0.95),
                ('asset-5','pixai','series-excluded',0.96),
                ('asset-6','pixai','folder-excluded',0.97);",
        )
        .unwrap();
    drop(connection);

    let duplicated_selection = std::iter::repeat_n("asset-5".to_string(), 201)
        .chain(std::iter::once("asset-6".to_string()))
        .collect();
    let suggestions = f
        .library
        .character_assign_suggestions(duplicated_selection)
        .unwrap();

    assert_eq!(
        suggestions,
        vec![CharacterAssignSuggestion {
            target_id: eligible.id,
            matched: 1,
            total: 2,
        }]
    );
}

#[test]
fn unified_settings_reject_stale_edits_after_explicit_reference_changes() {
    let f = Fixture::new();
    let before = f.ready("Unified");
    f.decide(&before, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    let added = f
        .library
        .add_character_learned_references(&before.id, before.revision, &["asset-5".into()])
        .unwrap();
    assert!(matches!(
        f.library
            .replace_character_references(&before.id, before.revision, &f.refs),
        Err(Error::Stale)
    ));
    let removed = f
        .library
        .exclude_character_reference(&added.id, added.revision, "asset-5")
        .unwrap();
    assert!(matches!(
        f.library
            .replace_character_references(&added.id, added.revision, &f.refs),
        Err(Error::Stale)
    ));
    assert_eq!(removed.usable_references().count(), 5);
}

#[test]
fn unified_pool_keeps_all_twenty_five_after_legacy_anchor_removal() {
    let f = Fixture::new();
    let target = f.ready("Unified");
    let connection = f.library.connection().unwrap();
    for index in 0..21 {
        let id = format!("extra-{index}");
        let path = format!("assets/{id}.png");
        let thumbnail = format!("thumbnails/{id}.webp");
        let hash: String = Sha256::digest(id.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        fs::write(f.temp.path().join(&path), id.as_bytes()).unwrap();
        fs::write(f.temp.path().join(&thumbnail), id.as_bytes()).unwrap();
        connection.execute("INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at,status) VALUES(?1,?2,'image',?1,?3,?4,7,1,1,'2026-09-12','normal')", params![id,hash,path,thumbnail]).unwrap();
        connection
            .execute(
                "INSERT INTO asset_classifications VALUES(?1,?2)",
                params![id, f.series],
            )
            .unwrap();
        connection.execute("INSERT INTO character_learned_references(target_id,asset_id,asset_hash,created_at) VALUES(?1,?2,?3,'2026-09-12')", params![target.id,id,hash]).unwrap();
    }
    connection
        .execute(
            "DELETE FROM character_references WHERE target_id=?1 AND slot=0",
            [&target.id],
        )
        .unwrap();
    drop(connection);
    let current = f.library.get_character_target(&target.id).unwrap();
    assert!(current.ready);
    assert_eq!(current.usable_references().count(), 25);
}

#[test]
fn unified_reference_reselection_updates_changed_content_without_excluding_the_image() {
    let f = Fixture::new();
    let target = f.ready("Unified");
    let hash: String = Sha256::digest(b"changed")
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    fs::write(f.temp.path().join("assets/asset-0.png"), b"changed").unwrap();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET content_hash=?1 WHERE id='asset-0'",
            [&hash],
        )
        .unwrap();
    let saved = f
        .library
        .replace_character_references(&target.id, target.revision, &f.refs)
        .unwrap();
    assert!(saved.ready);
    assert_eq!(saved.references[0].asset_hash, hash);
    let excluded: bool = f.library.connection().unwrap().query_row(
        "SELECT EXISTS(SELECT 1 FROM character_reference_exclusions WHERE target_id=?1 AND asset_id='asset-0')", [&target.id], |r| r.get(0),
    ).unwrap();
    assert!(!excluded);
}

pub(in crate::library) struct Fixture {
    pub(in crate::library) library: Library,
    pub(in crate::library) temp: tempfile::TempDir,
    pub(in crate::library) series: String,
    pub(in crate::library) child: String,
    pub(in crate::library) outside: String,
    pub(in crate::library) refs: Vec<String>,
}

fn folder(library: &Library, name: &str, parent: Option<String>) -> String {
    library
        .create_classification(CreateClassification {
            kind: if parent.is_some() {
                ClassificationKind::Tag
            } else {
                ClassificationKind::Root
            },
            name: name.into(),
            parent_id: parent,
        })
        .unwrap()
        .id
}

impl Fixture {
    pub(in crate::library) fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let root = folder(&library, "Root", None);
        let series = folder(&library, "Series is a tag", Some(root));
        let child = folder(&library, "Character or theme", Some(series.clone()));
        let outside = folder(&library, "Other", None);
        let refs = (0..5).map(|i| format!("asset-{i}")).collect();
        for i in 0..7 {
            let id = format!("asset-{i}");
            let original = format!("assets/{id}.png");
            let thumbnail = format!("thumbnails/{id}.webp");
            fs::write(temp.path().join(&original), id.as_bytes()).unwrap();
            fs::write(temp.path().join(&thumbnail), id.as_bytes()).unwrap();
            let connection = library.connection().unwrap();
            connection.execute("INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at,status)
                VALUES(?1,?2,'image',?1,?3,?4,7,1,1,'2026-09-08','normal')", params![id,Sha256::digest(id.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect::<String>(),original,thumbnail]).unwrap();
            connection
                .execute(
                    "INSERT INTO asset_classifications VALUES(?1,?2)",
                    params![
                        id,
                        if i < 5 {
                            &child
                        } else if i == 5 {
                            &series
                        } else {
                            &outside
                        }
                    ],
                )
                .unwrap();
        }
        Self {
            library,
            temp,
            series,
            child,
            outside,
            refs,
        }
    }

    pub(in crate::library) fn target(&self, name: &str) -> Target {
        self.library
            .save_character_target(TargetDraft {
                description: String::new(),
                thumbnail_asset_id: None,
                id: None,
                expected_revision: None,
                series_classification_id: Some(self.series.clone()),
                linked_classification_id: Some(self.child.clone()),
                display_name: name.into(),
                enabled: true,
            })
            .unwrap()
    }

    pub(in crate::library) fn ready(&self, name: &str) -> Target {
        let target = self.target(name);
        self.library
            .replace_character_references(&target.id, target.revision, &self.refs)
            .unwrap()
    }

    pub(in crate::library) fn ready_in_series(&self, name: &str, series: &str) -> Target {
        let target = self
            .library
            .save_character_target(TargetDraft {
                id: None,
                expected_revision: None,
                series_classification_id: Some(series.into()),
                linked_classification_id: None,
                display_name: name.into(),
                description: String::new(),
                thumbnail_asset_id: None,
                enabled: true,
            })
            .unwrap();
        self.library
            .replace_character_references(&target.id, target.revision, &self.refs)
            .unwrap()
    }

    fn decide(&self, target: &Target, asset_ids: &[&str], decision: DecisionKind) -> Result<u64> {
        self.library.record_character_decisions(DecisionRequest {
            target_id: target.id.clone(),
            expected_fingerprint: target.fingerprint.clone(),
            asset_ids: asset_ids.iter().map(|s| s.to_string()).collect(),
            decision,
            baseline_fingerprint: None,
            scan_id: None,
        })
    }
}

fn edit(target: &Target) -> TargetDraft {
    TargetDraft {
        description: String::new(),
        thumbnail_asset_id: None,
        id: Some(target.id.clone()),
        expected_revision: Some(target.revision),
        series_classification_id: target.series_classification_id.clone(),
        linked_classification_id: target.linked_classification_id.clone(),
        display_name: target.display_name.clone(),
        enabled: target.enabled,
    }
}

#[test]
fn manual_decision_eligibility_does_not_read_competing_targets() {
    let f = Fixture::new();
    let target = f.ready("judged");
    for i in 0..12 {
        f.ready(&format!("competitor-{i}"));
    }
    let c = f.library.connection().unwrap();
    unsafe extern "C" fn count_statement(
        event: std::ffi::c_uint,
        context: *mut std::ffi::c_void,
        _: *mut std::ffi::c_void,
        _: *mut std::ffi::c_void,
    ) -> std::ffi::c_int {
        if event == rusqlite::ffi::SQLITE_TRACE_STMT as u32 {
            *(context as *mut usize) += 1;
        }
        0
    }
    let measure = |read: &mut dyn FnMut() -> bool| {
        let mut statements = 0usize;
        unsafe {
            rusqlite::ffi::sqlite3_trace_v2(
                c.handle(),
                rusqlite::ffi::SQLITE_TRACE_STMT as u32,
                Some(count_statement),
                (&mut statements as *mut usize).cast(),
            );
        }
        let start = std::time::Instant::now();
        let result = read();
        let elapsed = start.elapsed();
        unsafe {
            rusqlite::ffi::sqlite3_trace_v2(c.handle(), 0, None, std::ptr::null_mut());
        }
        (result, statements, elapsed)
    };
    let old = measure(&mut || {
        f.library
            .character_autotag_targets(&c, "asset-5")
            .unwrap()
            .iter()
            .any(|row| row.id == target.id)
    });
    let new = measure(&mut || {
        f.library
            .character_autotag_target_eligible(&c, "asset-5", &target)
            .unwrap()
    });
    eprintln!(
        "manual eligibility: old={} statements {:?}, new={} statements {:?}",
        old.1, old.2, new.1, new.2
    );
    assert!(old.0 && new.0);
    assert!(
        old.1 > new.1 * 3,
        "fixture must exercise competing target reads"
    );
    assert!(
        new.1 <= 12,
        "eligibility must not assemble competing target references"
    );
}

#[test]
fn manual_decision_eligibility_matches_automatic_scope() {
    let f = Fixture::new();
    let target = f.ready("ready");
    let disabled = {
        let mut draft = edit(&target);
        draft.enabled = false;
        f.library.save_character_target(draft).unwrap()
    };
    let mut draft = edit(&disabled);
    draft.enabled = true;
    let target = f.library.save_character_target(draft).unwrap();
    let manual = f.target("manual");
    let c = f.library.connection().unwrap();
    for asset in ["asset-0", "asset-5", "asset-6"] {
        let automatic = f.library.character_autotag_targets(&c, asset).unwrap();
        for row in [&target, &manual] {
            assert_eq!(
                f.library
                    .character_autotag_target_eligible(&c, asset, row)
                    .unwrap(),
                automatic.iter().any(|value| value.id == row.id),
                "{} / {asset}",
                row.display_name,
            );
        }
    }
    c.execute(
        "UPDATE character_series SET auto_classify=0 WHERE classification_id=?1",
        [&f.series],
    )
    .unwrap();
    assert!(!f
        .library
        .character_autotag_target_eligible(&c, "asset-5", &target)
        .unwrap());
}

#[test]
fn manual_decision_eligibility_matches_disabled_manual_only_and_multi_folder() {
    let f = Fixture::new();
    let target = f.ready("eligible");
    let c = f.library.connection().unwrap();
    let check = |expected: bool| {
        let target = f.library.read_character_target(&c, &target.id).unwrap();
        let old = f
            .library
            .character_autotag_targets(&c, "asset-5")
            .unwrap()
            .iter()
            .any(|row| row.id == target.id);
        let new = f
            .library
            .character_autotag_target_eligible(&c, "asset-5", &target)
            .unwrap();
        assert_eq!(old, expected);
        assert_eq!(
            new, old,
            "enabled={}, manual_only={}",
            target.enabled, target.manual_only
        );
    };
    check(true);
    c.execute(
        "UPDATE character_targets SET enabled=0 WHERE id=?1",
        [&target.id],
    )
    .unwrap();
    check(false);
    c.execute(
        "UPDATE character_targets SET enabled=1,manual_only=1 WHERE id=?1",
        [&target.id],
    )
    .unwrap();
    check(false);
    c.execute(
        "UPDATE character_targets SET manual_only=0 WHERE id=?1",
        [&target.id],
    )
    .unwrap();
    check(true);
    c.execute(
        "INSERT INTO asset_classifications VALUES('asset-5',?1)",
        [&f.child],
    )
    .unwrap();
    check(false);
}

pub(in crate::library) fn historical_character_library(
    version: usize,
) -> (tempfile::TempDir, rusqlite::Connection) {
    // Apply only the historical prefix; never relabel a current database as old.
    let temp = tempfile::tempdir().unwrap();
    let mut connection = rusqlite::Connection::open(temp.path().join("library.sqlite")).unwrap();
    let mut files = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sql"))
        .collect::<Vec<_>>();
    files.sort();
    let transaction = connection.transaction().unwrap();
    for file in files.iter().take(version) {
        transaction
            .execute_batch(&fs::read_to_string(file).unwrap())
            .unwrap();
    }
    transaction.commit().unwrap();
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap(),
        version as i64
    );
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    connection
        .execute_batch(
            "INSERT INTO classification_entries(id,kind,name,parent_id,created_at) VALUES
         ('series','root','Series',NULL,'2026-09-08'),
         ('character','tag','Character','series','2026-09-08');
         INSERT INTO character_series(classification_id) VALUES('series');
         INSERT INTO character_targets(id,series_classification_id,linked_classification_id,
             display_name,enabled,revision,created_at,updated_at)
         VALUES('target','series','character','Pilot',1,3,'2026-09-08','2026-09-08');",
        )
        .unwrap();
    fs::create_dir(temp.path().join("assets")).unwrap();
    for slot in 0..5 {
        let id = format!("reference-{slot}");
        let hash = format!("hash-{slot}");
        let path = format!("assets/{id}.png");
        fs::write(temp.path().join(&path), id.as_bytes()).unwrap();
        connection
            .execute(
                "INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,
                thumbnail_relative_path,byte_size,width,height,collected_at)
             VALUES(?1,?2,'image',?1,?3,?3,1,1,1,'2026-09-08')",
                params![id, hash, path],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO asset_classifications VALUES(?1,'character')",
                [&id],
            )
            .unwrap();
        connection.execute(
            "INSERT INTO character_references(target_id,slot,asset_id,asset_hash) VALUES('target',?1,?2,?3)",
            params![slot, id, hash],
        ).unwrap();
    }
    (temp, connection)
}

fn legacy_v43(path: &Path) {
    fs::create_dir_all(path.parent().unwrap().join("backups")).unwrap();
    let mut connection = rusqlite::Connection::open(path).unwrap();
    connection
        .pragma_update(None, "foreign_keys", "OFF")
        .unwrap();
    let transaction = connection.transaction().unwrap();
    let mut files = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations"))
        .unwrap()
        .map(|p| p.unwrap().path())
        .filter(|p| {
            p.extension().is_some_and(|s| s == "sql")
                && p.file_name().unwrap().to_string_lossy().as_ref() < "0044"
        })
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(files.len(), 43);
    for file in files {
        transaction
            .execute_batch(&fs::read_to_string(file).unwrap())
            .unwrap();
    }
    transaction
        .execute(
            "INSERT INTO notes(id,payload,operation_id) VALUES('preserved','ciphertext','op')",
            [],
        )
        .unwrap();
    transaction.commit().unwrap();
}

#[test]
fn registry_accepts_recursive_refs_and_rejects_invalid_atomic_replacement() {
    let f = Fixture::new();
    let target = f.target("A");
    assert!(!target.ready);
    let partial = f
        .library
        .replace_character_references(&target.id, target.revision, &f.refs[..2])
        .unwrap();
    assert!(!partial.ready);
    let target = f
        .library
        .replace_character_references(&target.id, partial.revision, &f.refs)
        .unwrap();
    assert!(target.ready);
    assert_eq!(
        f.library
            .replace_character_references(&target.id, target.revision, &f.refs)
            .unwrap()
            .revision,
        target.revision
    );
    for invalid in [
        vec!["asset-0".into(), "asset-0".into()],
        vec!["asset-0".into(), "asset-6".into()],
        vec!["missing".into()],
        (0..26).map(|i| format!("asset-{i}")).collect(),
    ] {
        assert!(f
            .library
            .replace_character_references(&target.id, target.revision, &invalid)
            .is_err());
        assert_eq!(
            f.library
                .get_character_target(&target.id)
                .unwrap()
                .fingerprint,
            target.fingerprint
        );
    }
    assert!(matches!(
        f.library
            .replace_character_references(&target.id, partial.revision, &[]),
        Err(Error::Stale)
    ));
    let mut changed = edit(&target);
    changed.display_name = "renamed".into();
    let updated = f.library.save_character_target(changed).unwrap();
    assert_eq!(updated.revision, target.revision + 1);
    assert!(matches!(
        f.library.save_character_target(edit(&target)),
        Err(Error::Stale)
    ));
}

#[test]
fn display_name_edit_keeps_recognition_fingerprint_and_does_not_reconsider() {
    let f = Fixture::new();
    let target = f.ready("Before");
    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM character_autotag_reconsideration", [])
        .unwrap();
    let mut draft = edit(&target);
    draft.display_name = "After".into();

    let updated = f.library.save_character_target(draft).unwrap();

    assert_eq!(updated.revision, target.revision + 1);
    assert_eq!(updated.fingerprint, target.fingerprint);
    assert_eq!(updated.display_name, "After");
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_autotag_reconsideration",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap(),
        0
    );
}

#[test]
fn base_reference_change_updates_fingerprint_without_implicit_history() {
    let f = Fixture::new();
    let target = f.ready("A");
    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM character_autotag_reconsideration", [])
        .unwrap();

    let changed = f
        .library
        .replace_character_references(
            &target.id,
            target.revision,
            &[
                "asset-0".into(),
                "asset-1".into(),
                "asset-2".into(),
                "asset-3".into(),
                "asset-5".into(),
            ],
        )
        .unwrap();

    assert_ne!(changed.fingerprint, target.fingerprint);
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_autotag_reconsideration WHERE series_id=?1",
                [&f.series],
                |row| row.get::<_, i64>(0),
            )
            .unwrap(),
        0
    );
}

#[test]
fn trash_restore_missing_file_and_hard_delete_preserve_reference_slots() {
    let f = Fixture::new();
    let target = f.ready("A");
    f.library.trash_assets(&[f.refs[0].clone()]).unwrap();
    let trashed = f.library.get_character_target(&target.id).unwrap();
    assert!(!trashed.ready);
    assert_eq!(trashed.references[0].asset_id.as_deref(), Some("asset-0"));
    assert!(matches!(
        f.decide(&target, &["asset-5"], DecisionKind::Accepted),
        Err(Error::Stale)
    ));
    f.library.restore_assets(&[f.refs[0].clone()]).unwrap();
    assert_eq!(
        f.library
            .get_character_target(&target.id)
            .unwrap()
            .fingerprint,
        target.fingerprint
    );
    let path = f.temp.path().join("assets/asset-0.png");
    fs::remove_file(&path).unwrap();
    assert_eq!(
        f.library
            .get_character_target(&target.id)
            .unwrap()
            .references[0]
            .status,
        "missing_file"
    );
    fs::write(path, b"asset-0").unwrap();
    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM assets WHERE id='asset-0'", [])
        .unwrap();
    let deleted = f.library.get_character_target(&target.id).unwrap();
    assert_eq!(deleted.references.len(), 5);
    assert_eq!(deleted.references[0].asset_id, None);
    assert_eq!(
        deleted.references[0].asset_hash,
        target.references[0].asset_hash
    );
    assert!(!deleted.ready);
}

#[test]
fn references_in_other_scope_or_unsupported_state_are_not_ready() {
    let f = Fixture::new();
    let target = f.ready("A");
    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-0".into()],
            classification_id: Some(f.outside.clone()),
        })
        .unwrap();
    assert!(!f.library.get_character_target(&target.id).unwrap().ready);
    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-0".into()],
            classification_id: Some(f.child.clone()),
        })
        .unwrap();
    f.library
        .connection()
        .unwrap()
        .execute("UPDATE assets SET media_kind='gif' WHERE id='asset-0'", [])
        .unwrap();
    assert!(!f.library.get_character_target(&target.id).unwrap().ready);
    assert!(f
        .library
        .replace_character_references(&target.id, target.revision, &f.refs)
        .is_err());
}

#[test]
fn deleting_folders_detaches_targets_without_reparenting_or_losing_history() {
    let f = Fixture::new();
    let target = f.ready("A");
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    f.library.delete_classification(&f.child).unwrap();
    let detached_link = f.library.get_character_target(&target.id).unwrap();
    assert!(detached_link.ready);
    assert_eq!(detached_link.linked_classification_id, None);
    f.library.delete_classification(&f.series).unwrap();
    let detached = f.library.get_character_target(&target.id).unwrap();
    assert_eq!(detached.series_classification_id, None);
    assert!(!detached.ready);
    assert_eq!(
        f.library
            .list_character_decisions(&target.id, None, 200)
            .unwrap()
            .len(),
        1
    );
    let mut draft = edit(&detached);
    draft.enabled = false;
    assert!(!f.library.save_character_target(draft).unwrap().enabled);
}

#[test]
fn disabled_automatic_target_still_accepts_direct_manual_membership() {
    let f = Fixture::new();
    let target = f.ready("Manual while disabled");
    let mut draft = edit(&target);
    draft.enabled = false;
    let disabled = f.library.save_character_target(draft).unwrap();
    assert!(!disabled.enabled);
    assert!(!disabled.ready);

    assert_eq!(
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: disabled.id.clone(),
                expected_fingerprint: disabled.fingerprint.clone(),
                asset_ids: vec!["asset-5".into()],
                decision: DecisionKind::Accepted,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap(),
        1
    );
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![disabled.id],
    );
}

#[test]
fn human_relations_are_multi_character_atomic_idempotent_and_folder_independent() {
    let f = Fixture::new();
    let a = f.ready("A");
    let b = f.ready("B");
    let bytes = fs::read(f.temp.path().join("assets/asset-5.png")).unwrap();
    assert_eq!(
        f.decide(&a, &["asset-5", "asset-5"], DecisionKind::Accepted)
            .unwrap(),
        1
    );
    assert_eq!(
        f.decide(&a, &["asset-5"], DecisionKind::Accepted).unwrap(),
        0
    );
    f.decide(&b, &["asset-5"], DecisionKind::Accepted).unwrap();
    assert_eq!(
        f.library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .len(),
        2
    );
    assert!(f
        .decide(&a, &["asset-0", "asset-6"], DecisionKind::Accepted)
        .is_err());
    assert!(f
        .library
        .character_relations_for_asset("asset-0")
        .unwrap()
        .is_empty());
    assert_eq!(
        f.library.get_asset_classifications("asset-5").unwrap()[0].id,
        f.series
    );
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM cloud_sync_queue", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-5".into()],
            classification_id: Some(f.outside.clone()),
        })
        .unwrap();
    assert_eq!(
        f.library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .len(),
        2
    );
    f.decide(&a, &["asset-5"], DecisionKind::Cleared).unwrap();
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![b.id]
    );
    assert_eq!(
        fs::read(f.temp.path().join("assets/asset-5.png")).unwrap(),
        bytes
    );
}

#[test]
fn an_image_outside_the_series_can_be_rejected_but_not_accepted() {
    let f = Fixture::new();
    let target = f.ready("A");
    // Joining still needs the series folder. Only "아님" is free of it.
    assert!(matches!(
        f.decide(&target, &["asset-6"], DecisionKind::Accepted),
        Err(Error::Invalid(_))
    ));
    assert_eq!(
        f.decide(&target, &["asset-6"], DecisionKind::Rejected)
            .unwrap(),
        1
    );
}

#[test]
fn decision_history_survives_ref_changes_trash_and_asset_deletion() {
    let f = Fixture::new();
    let target = f.ready("A");
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    let updated = f
        .library
        .replace_character_references(&target.id, target.revision, &f.refs[..2])
        .unwrap();
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![target.id.clone()]
    );
    assert!(matches!(
        f.decide(&target, &["asset-5"], DecisionKind::Rejected),
        Err(Error::Stale)
    ));
    f.decide(&updated, &["asset-5"], DecisionKind::Rejected)
        .unwrap();
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());
    f.decide(&updated, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    f.library.trash_assets(&["asset-5".into()]).unwrap();
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());
    f.library.restore_assets(&["asset-5".into()]).unwrap();
    assert_eq!(
        f.library
            .character_relations_for_asset("asset-5")
            .unwrap()
            .len(),
        1
    );
    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM assets WHERE id='asset-5'", [])
        .unwrap();
    let history = f
        .library
        .list_character_decisions(&target.id, None, 200)
        .unwrap();
    assert_eq!(history.len(), 3);
    assert!(history
        .iter()
        .all(|d| d.asset_id.is_none() && d.source_asset_id == "asset-5"));
    let old_refs: serde_json::Value = serde_json::from_str(&history[2].reference_snapshot).unwrap();
    assert_eq!(old_refs.as_array().unwrap().len(), 5);
    assert_eq!(
        f.library
            .list_character_decisions(&target.id, Some(history[1].sequence), 1)
            .unwrap()[0]
            .sequence,
        history[2].sequence
    );
}

#[test]
fn restart_and_cloud_snapshot_restore_keep_registry_refs_and_human_decisions() {
    let f = Fixture::new();
    let a = f.ready("A");
    let b = f.ready("B");
    f.decide(&a, &["asset-5"], DecisionKind::Accepted).unwrap();
    f.decide(&b, &["asset-5"], DecisionKind::Rejected).unwrap();
    let snapshot = f.temp.path().join("snapshot.sqlite");
    f.library.create_cloud_metadata_snapshot(&snapshot).unwrap();
    f.library
        .replace_character_references(&a.id, a.revision, &[])
        .unwrap();
    f.library
        .restore_cloud_metadata_snapshot(&snapshot)
        .unwrap();
    assert!(f.library.get_character_target(&a.id).unwrap().ready);
    assert_eq!(
        f.library.list_character_decisions(&b.id, None, 10).unwrap()[0].decision,
        "rejected"
    );
    let Fixture { library, temp, .. } = f;
    drop(library);
    let library = Library::open(temp.path()).unwrap();
    assert!(library.get_character_target(&a.id).unwrap().ready);
    assert_eq!(
        library.character_relations_for_asset("asset-5").unwrap(),
        vec![a.id]
    );
    fs::remove_file(temp.path().join("assets/asset-0.png")).unwrap();
    library.restore_cloud_metadata_snapshot(&snapshot).unwrap();
    assert!(!library.list_character_targets().unwrap()[0].ready);
}

#[test]
fn v43_migration_preserves_user_data_and_a_verified_pre_migration_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("library.sqlite");
    legacy_v43(&path);
    let connection = db::initialize_database(&path).unwrap();
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        db::SCHEMA_VERSION
    );
    assert_eq!(
        connection
            .query_row("SELECT payload FROM notes WHERE id='preserved'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
        "ciphertext"
    );
    assert!(!connection
        .prepare("PRAGMA foreign_key_check")
        .unwrap()
        .exists([])
        .unwrap());
    let backup = fs::read_dir(temp.path().join("backups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let original = rusqlite::Connection::open(backup).unwrap();
    assert_eq!(
        original
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        43
    );
    assert_eq!(
        original
            .pragma_query_value(None, "quick_check", |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
}

#[test]
fn old_snapshot_restore_has_new_schema_before_character_api_resumes() {
    let f = Fixture::new();
    f.ready("Will be replaced");
    let old = f.temp.path().join("old.sqlite");
    legacy_v43(&old);
    f.library.restore_cloud_metadata_snapshot(&old).unwrap();
    assert!(f.library.list_character_targets().unwrap().is_empty());
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        db::SCHEMA_VERSION
    );
    assert_eq!(
        rusqlite::Connection::open(old)
            .unwrap()
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        43
    );
}

#[test]
fn migration_failure_and_restore_failure_leave_original_data_intact() {
    let f = Fixture::new();
    let target = f.ready("keep");
    let old = f.temp.path().join("broken.sqlite");
    legacy_v43(&old);
    let connection = rusqlite::Connection::open(&old).unwrap();
    connection
        .execute_batch("CREATE TABLE character_targets(conflicting_column TEXT);")
        .unwrap();
    drop(connection);
    assert!(f.library.restore_cloud_metadata_snapshot(&old).is_err());
    assert_eq!(
        f.library
            .get_character_target(&target.id)
            .unwrap()
            .fingerprint,
        target.fingerprint
    );
    assert!(!f.temp.path().join("library.sqlite.restore.part").exists());
    assert!(db::initialize_database(&old).is_err());
    let old = rusqlite::Connection::open(old).unwrap();
    assert_eq!(
        old.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        43
    );
    assert_eq!(
        old.query_row("SELECT payload FROM notes WHERE id='preserved'", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        "ciphertext"
    );
    assert!(!old
        .prepare("SELECT name FROM sqlite_master WHERE name='character_references'")
        .unwrap()
        .exists([])
        .unwrap());
}

#[test]
fn foreign_key_failure_rolls_back_new_schema_before_commit() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("library.sqlite");
    legacy_v43(&path);
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch("PRAGMA foreign_keys=OFF; INSERT INTO asset_classifications VALUES('absent-asset','absent-folder');").unwrap();
    drop(connection);
    assert!(db::initialize_database(&path).is_err());
    let connection = rusqlite::Connection::open(path).unwrap();
    assert_eq!(
        connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        43
    );
    assert!(!connection
        .prepare("SELECT name FROM sqlite_master WHERE name='character_targets'")
        .unwrap()
        .exists([])
        .unwrap());
}

#[test]
fn character_settings_save_rolls_back_target_changes_when_references_fail() {
    let f = Fixture::new();
    let before = f.ready("Atomic");
    let mut draft = edit(&before);
    draft.display_name = "Should roll back".into();

    assert!(f
        .library
        .save_character_settings(
            CharacterSettingsDraft {
                reference_regions: Default::default(),
                target: draft,
                reference_ids: vec!["asset-6".into()],
            },
            true
        )
        .is_err());

    let after = f.library.get_character_target(&before.id).unwrap();
    assert_eq!(after.display_name, before.display_name);
    assert_eq!(after.revision, before.revision);
    assert_eq!(
        after
            .references
            .iter()
            .map(|reference| (&reference.asset_id, &reference.asset_hash))
            .collect::<Vec<_>>(),
        before
            .references
            .iter()
            .map(|reference| (&reference.asset_id, &reference.asset_hash))
            .collect::<Vec<_>>(),
    );
}

#[test]
fn learned_examples_are_explicit_and_stable_without_implicit_history() {
    let f = Fixture::new();
    let target = f.ready("Towa");
    let clear_reconsideration = || {
        f.library
            .connection()
            .unwrap()
            .execute("DELETE FROM character_autotag_reconsideration", [])
            .unwrap();
    };
    let reconsideration_count = || {
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_autotag_reconsideration WHERE series_id=?1",
                [&f.series],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
    };

    clear_reconsideration();
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    assert!(f
        .library
        .get_character_target(&target.id)
        .unwrap()
        .learned_references
        .is_empty());
    assert_eq!(reconsideration_count(), 0);

    let learned = f
        .library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    assert_eq!(learned.learned_references.len(), 1);
    assert_eq!(reconsideration_count(), 0);

    clear_reconsideration();
    f.decide(&target, &["asset-5"], DecisionKind::Rejected)
        .unwrap();
    assert_eq!(
        f.library
            .get_character_target(&target.id)
            .unwrap()
            .learned_references
            .len(),
        1
    );
    assert_eq!(reconsideration_count(), 0);
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    assert_eq!(
        f.library
            .get_character_target(&target.id)
            .unwrap()
            .learned_references
            .len(),
        1
    );
    assert_eq!(reconsideration_count(), 0);
}

#[test]
fn explicit_learning_changes_do_not_schedule_history_and_remain_idempotent() {
    let f = Fixture::new();
    let target = f.ready("Towa");
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    let clear = || {
        f.library
            .connection()
            .unwrap()
            .execute("DELETE FROM character_autotag_reconsideration", [])
            .unwrap();
    };
    let count = || {
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_autotag_reconsideration WHERE series_id=?1",
                [&f.series],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
    };

    clear();
    let target = f
        .library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    assert_eq!(count(), 0);
    clear();
    f.library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    assert_eq!(count(), 0);

    let target = f
        .library
        .exclude_character_reference(&target.id, target.revision, "asset-5")
        .unwrap();
    assert_eq!(count(), 0);
    clear();
    f.library
        .exclude_character_reference(&target.id, target.revision, "asset-5")
        .unwrap();
    assert_eq!(count(), 0);

    f.library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    assert_eq!(count(), 0);
    assert_eq!(
        f.library
            .get_character_target(&target.id)
            .unwrap()
            .learned_references
            .len(),
        1
    );
}

#[test]
fn source_changes_to_explicit_references_do_not_schedule_history() {
    let f = Fixture::new();
    let target = f.ready("Towa");
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    let clear = || {
        f.library
            .connection()
            .unwrap()
            .execute("DELETE FROM character_autotag_reconsideration", [])
            .unwrap();
    };
    let count = || {
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_autotag_reconsideration WHERE series_id=?1",
                [&f.series],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
    };
    let original: String = f
        .library
        .connection()
        .unwrap()
        .query_row(
            "SELECT relative_path FROM assets WHERE id='asset-5'",
            [],
            |row| row.get(0),
        )
        .unwrap();

    clear();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET relative_path=?1 WHERE id='asset-5'",
            [format!("{original}.tmp")],
        )
        .unwrap();
    assert_eq!(count(), 0);
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET relative_path=?1 WHERE id='asset-5'",
            [&original],
        )
        .unwrap();
    assert_eq!(count(), 0);

    f.library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    clear();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET relative_path=?1 WHERE id='asset-5'",
            [format!("{original}.tmp")],
        )
        .unwrap();
    assert_eq!(count(), 0);
}

#[test]
fn folder_registration_rejects_same_count_asset_replacement() {
    let f = Fixture::new();
    let snapshot = f
        .library
        .character_folder_asset_snapshot(f.child.clone(), false)
        .unwrap();
    let connection = f.library.connection().unwrap();
    connection
        .execute(
            "DELETE FROM asset_classifications WHERE asset_id='asset-0'",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO asset_classifications VALUES('asset-0',?1)",
            [&f.outside],
        )
        .unwrap();
    connection
        .execute(
            "DELETE FROM asset_classifications WHERE asset_id='asset-5'",
            [],
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO asset_classifications VALUES('asset-5',?1)",
            [&f.child],
        )
        .unwrap();
    drop(connection);
    assert_eq!(
        f.library
            .character_folder_asset_count(f.child.clone(), false)
            .unwrap(),
        snapshot.count
    );

    assert!(f
        .library
        .register_character_folder(FolderRegistration {
            folder_id: f.child.clone(),
            series_id: f.series.clone(),
            recursive: false,
            cleanup_folder: false,
            expected_count: snapshot.count,
            expected_asset_fingerprint: snapshot.fingerprint,
            target_id: None,
            expected_fingerprint: None,
            display_name: "Stale".into(),
            reference_ids: vec![],
            thumbnail_id: None,
        })
        .is_err());
    assert!(f.library.list_character_targets().unwrap().is_empty());
}

#[test]
fn folder_registration_is_atomic_idempotent_and_preserves_memberships() {
    let f = Fixture::new();
    assert_eq!(
        f.library
            .character_folder_image_count(f.series.clone(), false)
            .unwrap(),
        1
    );
    assert_eq!(
        f.library
            .character_folder_image_count(f.series.clone(), true)
            .unwrap(),
        6
    );
    let asset_fingerprint = f
        .library
        .character_folder_asset_snapshot(f.child.clone(), false)
        .unwrap()
        .fingerprint;
    let request = |target: Option<&Target>, count| FolderRegistration {
        folder_id: f.child.clone(),
        series_id: f.series.clone(),
        recursive: false,
        cleanup_folder: false,
        expected_count: count,
        expected_asset_fingerprint: asset_fingerprint.clone(),
        target_id: target.map(|t| t.id.clone()),
        expected_fingerprint: target.map(|t| t.fingerprint.clone()),
        display_name: "Imported".into(),
        reference_ids: vec![],
        thumbnail_id: None,
    };
    assert!(f
        .library
        .register_character_folder(request(None, 6))
        .is_err());
    assert!(f.library.list_character_targets().unwrap().is_empty());
    let target = f
        .library
        .register_character_folder(request(None, 5))
        .unwrap();
    assert!(
        target.manual_only,
        "converted folders wait for an explicit reference batch before automatic recognition"
    );
    assert_eq!(
        f.library.character_relations_for_asset("asset-0").unwrap(),
        vec![target.id.clone()]
    );
    assert_eq!(
        f.library.get_asset_classifications("asset-0").unwrap()[0].id,
        f.child
    );
    assert!(f
        .library
        .register_character_folder(request(None, 5))
        .is_err());
    f.library
        .register_character_folder(request(Some(&target), 5))
        .unwrap();
    assert_eq!(
        f.library
            .list_character_decisions(&target.id, None, 200)
            .unwrap()
            .len(),
        5
    );
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());
}

#[test]
fn manual_video_membership_is_visible_but_not_recognition_evidence() {
    let f = Fixture::new();
    let target = f.ready("Video owner");
    f.library.connection().unwrap().execute("INSERT INTO video_assets(asset_id,duration_ms,container,video_codec,preparation_state) VALUES('asset-5',1000,'mp4','h264','pending')", []).unwrap();
    f.library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET media_kind='video' WHERE id IN ('asset-5','asset-6')",
            [],
        )
        .unwrap();
    let request = |id: &str, decision| DecisionRequest {
        target_id: target.id.clone(),
        expected_fingerprint: target.fingerprint.clone(),
        asset_ids: vec![id.into()],
        decision,
        baseline_fingerprint: None,
        scan_id: None,
    };
    assert!(f
        .library
        .record_character_decisions(request("asset-6", DecisionKind::Accepted))
        .is_err());
    f.library
        .record_character_decisions(request("asset-5", DecisionKind::Accepted))
        .unwrap();
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![target.id.clone()]
    );
    let page = f
        .library
        .browse_character_assets(super::super::character_hub::BrowseQuery {
            series_id: f.series.clone(),
            target_id: Some(target.id.clone()),
            group_id: None,
            reference_target_id: None,
            all: false,
            series_filter: None,
            after: None,
            limit: 100,
        })
        .unwrap();
    assert!(page.items.iter().any(|a| a.id == "asset-5"));
    let c = f.library.connection().unwrap();
    assert!(super::super::character_hub::candidate_image(&c, &f.series, "asset-5").is_err());
    assert!(scoped_image(&c, &f.series, "asset-5").is_err());
    assert!(!super::super::character_autotag::enqueue(
        &c,
        "asset-5",
        super::super::character_autotag::Cause::Ingestion
    )
    .unwrap());
    drop(c);
    assert!(f
        .library
        .get_character_target(&target.id)
        .unwrap()
        .learned_references
        .is_empty());
    f.library
        .record_character_decisions(request("asset-5", DecisionKind::Cleared))
        .unwrap();
    assert!(f
        .library
        .character_relations_for_asset("asset-5")
        .unwrap()
        .is_empty());
}

#[test]
fn removing_explicit_learning_preserves_character_membership() {
    let f = Fixture::new();
    let target = f.ready("Towa");
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    let target = f
        .library
        .add_character_learned_references(&target.id, target.revision, &["asset-5".into()])
        .unwrap();
    let result = f
        .library
        .exclude_character_reference(&target.id, target.revision, "asset-5")
        .unwrap();
    assert!(result.learned_references.is_empty());
    assert_eq!(result.fingerprint, target.fingerprint);
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![target.id.clone()]
    );
    assert!(f
        .library
        .add_character_learned_references(&target.id, target.revision, &["asset-0".into()])
        .is_err());
}

#[test]
fn character_groups_do_not_change_recognition_and_reject_cross_series() {
    use super::super::character_groups::GroupDraft;
    let f = Fixture::new();
    let a = f.ready("A");
    let b = f.ready("B");
    let save = |id: Option<String>, revision: Option<i64>, ids: Vec<String>, delete| {
        f.library.save_character_group(GroupDraft {
            id,
            series_id: f.series.clone(),
            expected_revision: revision,
            name: "Group".into(),
            target_ids: ids,
            delete,
        })
    };
    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM character_autotag_reconsideration", [])
        .unwrap();
    save(None, None, vec![a.id.clone()], false).unwrap();
    let group = f.library.character_groups(&f.series).unwrap().remove(0);
    assert_eq!(
        f.library.get_character_target(&a.id).unwrap().fingerprint,
        a.fingerprint
    );
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_autotag_reconsideration",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
    assert!(save(None, None, vec![a.id.clone()], false).is_err());
    assert!(save(Some(group.id.clone()), Some(0), vec![b.id.clone()], false).is_err());
    save(
        Some(group.id.clone()),
        Some(group.revision),
        vec![a.id.clone(), b.id.clone()],
        false,
    )
    .unwrap();
    save(Some(group.id), Some(group.revision + 1), vec![], true).unwrap();
    assert!(f.library.character_groups(&f.series).unwrap().is_empty());
    assert_eq!(f.library.list_character_targets().unwrap().len(), 2);
}

#[test]
fn conversion_merges_same_name_and_preserves_other_character() {
    let f = Fixture::new();
    let target = f.ready("Converted");
    let other = f.ready("Other");
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    f.decide(&other, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    let folder = f
        .library
        .create_classification(super::super::models::CreateClassification {
            kind: super::super::models::ClassificationKind::Tag,
            name: "Converted".into(),
            parent_id: Some(f.series.clone()),
        })
        .unwrap();
    let preview = f.library.character_conversion_preview(&target.id).unwrap();
    assert_eq!(preview.asset_count, 6);
    assert_eq!(preview.shared_count, 1);
    assert_eq!(preview.destination_id, Some(folder.id.clone()));
    assert!(f
        .library
        .convert_character_to_folder(&target.id, &preview.token, "wrong")
        .is_err());
    assert!(f.library.get_character_target(&target.id).is_ok());
    let result = f
        .library
        .convert_character_to_folder(&target.id, &preview.token, "Converted")
        .unwrap();
    assert_eq!(result, folder.id);
    assert!(f.library.get_character_target(&target.id).is_err());
    assert_eq!(
        f.library.character_relations_for_asset("asset-5").unwrap(),
        vec![other.id.clone()]
    );
    assert_eq!(
        f.library
            .get_character_target(&other.id)
            .unwrap()
            .fingerprint,
        other.fingerprint
    );
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM asset_classifications WHERE classification_id=?1",
                [&folder.id],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        6
    );
}

#[test]
fn registration_cleanup_moves_direct_assets_and_removes_only_empty_folder() {
    let f = Fixture::new();
    let result = f
        .library
        .register_character_folder(FolderRegistration {
            folder_id: f.child.clone(),
            series_id: f.series.clone(),
            recursive: false,
            cleanup_folder: true,
            expected_count: 5,
            expected_asset_fingerprint: f
                .library
                .character_folder_asset_snapshot(f.child.clone(), false)
                .unwrap()
                .fingerprint,
            target_id: None,
            expected_fingerprint: None,
            display_name: "Registered".into(),
            reference_ids: vec![],
            thumbnail_id: None,
        })
        .unwrap();
    assert_eq!(result.linked_asset_count, 5);
    assert_eq!(result.reference_candidate_count, 5);
    assert!(result.source_folder_removed);
    let target = result.target;
    assert!(target.linked_classification_id.is_none());
    assert!(!f
        .library
        .list_classifications()
        .unwrap()
        .iter()
        .any(|entry| entry.id == f.child));
    assert_eq!(
        f.library.character_relations_for_asset("asset-0").unwrap(),
        vec![target.id]
    );
    assert_eq!(
        f.library.connection().unwrap().query_row(
            "SELECT COUNT(*) FROM character_autotag_jobs WHERE asset_id IN ('asset-0','asset-1','asset-2','asset-3','asset-4')",
            [],
            |row| row.get::<_, i64>(0),
        ).unwrap(),
        0,
        "authoritative folder conversion must not enqueue recognition for moved members",
    );
}

#[test]
fn conversion_rejects_changed_assets_before_creating_a_folder() {
    let f = Fixture::new();
    let target = f.ready("Conversion");
    let preview = f.library.character_conversion_preview(&target.id).unwrap();
    f.decide(&target, &["asset-5"], DecisionKind::Accepted)
        .unwrap();
    assert!(matches!(
        f.library
            .convert_character_to_folder(&target.id, &preview.token, "Conversion"),
        Err(Error::Stale)
    ));
    assert!(f.library.get_character_target(&target.id).is_ok());
    assert!(!f
        .library
        .list_classifications()
        .unwrap()
        .iter()
        .any(|entry| entry.name == "Conversion"));
}

#[test]
fn folder_registration_inherits_video_and_gif_without_using_them_as_references() {
    let f = Fixture::new();
    let c = f.library.connection().unwrap();
    c.execute(
        "UPDATE assets SET media_kind='video' WHERE id='asset-0'",
        [],
    )
    .unwrap();
    c.execute("UPDATE assets SET media_kind='gif' WHERE id='asset-1'", [])
        .unwrap();
    drop(c);
    assert_eq!(
        f.library
            .character_folder_image_count(f.child.clone(), false)
            .unwrap(),
        3
    );
    assert_eq!(
        f.library
            .character_folder_asset_count(f.child.clone(), false)
            .unwrap(),
        5
    );
    let asset_fingerprint = f
        .library
        .character_folder_asset_snapshot(f.child.clone(), false)
        .unwrap()
        .fingerprint;
    let request = |references| FolderRegistration {
        folder_id: f.child.clone(),
        series_id: f.series.clone(),
        recursive: false,
        cleanup_folder: true,
        expected_count: 5,
        expected_asset_fingerprint: asset_fingerprint.clone(),
        target_id: None,
        expected_fingerprint: None,
        display_name: "Mixed".into(),
        reference_ids: references,
        thumbnail_id: None,
    };
    assert!(f
        .library
        .register_character_folder(request(vec!["asset-0".into()]))
        .is_err());
    assert!(f.library.list_character_targets().unwrap().is_empty());
    let target = f
        .library
        .register_character_folder(request(vec![]))
        .unwrap();
    for id in ["asset-0", "asset-1", "asset-2"] {
        assert_eq!(
            f.library.character_relations_for_asset(id).unwrap(),
            vec![target.id.clone()]
        );
        assert_eq!(
            f.library.get_asset_classifications(id).unwrap()[0].id,
            f.series
        );
        assert!(f.temp.path().join(format!("assets/{id}.png")).exists());
    }
    assert!(target.references.is_empty());
    assert!(target.linked_classification_id.is_none());
    assert!(super::super::character_hub::candidate_image_mode(
        &f.library.connection().unwrap(),
        &f.series,
        "asset-0",
        false
    )
    .is_err());
}

#[test]
fn character_drop_moves_video_and_gif_out_of_original_folder() {
    let f = Fixture::new();
    let target = f.target("Marcus");
    let other = f.target("Other character");
    let connection = f.library.connection().unwrap();
    connection
        .execute(
            "UPDATE assets SET media_kind='video' WHERE id='asset-0'",
            [],
        )
        .unwrap();
    connection
        .execute("UPDATE assets SET media_kind='gif' WHERE id='asset-1'", [])
        .unwrap();
    drop(connection);
    f.decide(&other, &["asset-0"], DecisionKind::Accepted)
        .unwrap();
    assert_eq!(
        f.library
            .move_assets_to_character(
                target.id.clone(),
                target.fingerprint.clone(),
                vec!["asset-0".into(), "asset-1".into()]
            )
            .unwrap(),
        2
    );
    let connection = f.library.connection().unwrap();
    for id in ["asset-0", "asset-1"] {
        let folder: String = connection
            .query_row(
                "SELECT classification_id FROM asset_classifications WHERE asset_id=?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(folder, f.series);
        let assigned: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM character_relations WHERE target_id=?1 AND asset_id=?2)", params![target.id, id], |r| r.get(0)).unwrap();
        assert!(assigned);
        assert!(f.temp.path().join(format!("assets/{id}.png")).exists());
    }
    let retained: bool = connection.query_row("SELECT EXISTS(SELECT 1 FROM character_relations WHERE target_id=?1 AND asset_id='asset-0')", [&other.id], |r| r.get(0)).unwrap();
    assert!(retained);
}

#[test]
fn character_move_rejects_multiple_classifications_atomically() {
    let f = Fixture::new();
    let target = f.target("Marcus");
    f.library
        .connection()
        .unwrap()
        .execute(
            "INSERT INTO asset_classifications(asset_id,classification_id) VALUES('asset-6',?1)",
            [&f.child],
        )
        .unwrap();
    assert!(f
        .library
        .move_assets_to_character(
            target.id.clone(),
            target.fingerprint.clone(),
            vec!["asset-0".into(), "asset-6".into()]
        )
        .is_err());
    let connection = f.library.connection().unwrap();
    let folder: String = connection
        .query_row(
            "SELECT classification_id FROM asset_classifications WHERE asset_id='asset-0'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(folder, f.child);
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM character_relations WHERE target_id=?1",
            [&target.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
    drop(connection);
    assert!(f
        .library
        .move_assets_to_character(target.id, "stale".into(), vec!["asset-0".into()])
        .is_err());
}

#[test]
fn moved_reference_is_excluded_without_blocking_remaining_references_or_competitors() {
    let f = Fixture::new();
    let a = f.ready("A");
    let _b = f.ready("B");
    f.decide(&a, &["asset-5"], DecisionKind::Accepted).unwrap();
    let a = f
        .library
        .add_character_learned_references(&a.id, a.revision, &["asset-5".into()])
        .unwrap();
    assert!(a.ready);
    assert_eq!(a.learned_references[0].status, "ready");

    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-5".into()],
            classification_id: Some(f.outside.clone()),
        })
        .unwrap();
    let broken = f.library.get_character_target(&a.id).unwrap();
    assert!(broken.ready);
    assert_eq!(broken.learned_references.len(), 1);
    assert_eq!(broken.learned_references[0].status, "ineligible");

    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM character_autotag_jobs", [])
        .unwrap();
    f.library
        .connection()
        .unwrap()
        .execute("DELETE FROM character_autotag_reconsideration", [])
        .unwrap();
    f.library
        .set_asset_classification(SetAssetClassification {
            asset_ids: vec!["asset-6".into()],
            classification_id: Some(f.series.clone()),
        })
        .unwrap();
    let job = f.library.claim_character_autotag().unwrap().unwrap();
    assert_eq!(job.asset_id, "asset-6");
    let context = f
        .library
        .character_autotag_context(&f.library.connection().unwrap(), &job, &"a".repeat(64))
        .unwrap();
    assert_eq!(context.targets.len(), 2);
    assert_eq!(
        context.scope["invalidReferenceTargetIds"],
        serde_json::json!([])
    );
}

#[test]
fn reference_region_settings_persist_and_reject_stale_content_atomically() {
    let f = Fixture::new();
    let target = f.ready("Region");
    f.library
        .connection()
        .unwrap()
        .execute("UPDATE assets SET width=200,height=200", [])
        .unwrap();
    let region = serde_json::json!({"contentHash":target.references[0].asset_hash,
        "baselineFingerprint":crate::library::character_worker::BASELINE,"bounds":[0,0,80,100]});
    let draft = |revision, hash: &str| {
        serde_json::from_value::<CharacterSettingsDraft>(serde_json::json!({
        "id":target.id,"expectedRevision":revision,"seriesClassificationId":f.series,
        "linkedClassificationId":f.child,"displayName":"Region","description":"kept",
        "thumbnailAssetId":null,"enabled":true,"referenceIds":f.refs,
        "referenceRegions":{"asset-0":{"contentHash":hash,
            "baselineFingerprint":crate::library::character_worker::BASELINE,"bounds":[0,0,80,100]}}
    })).unwrap()
    };
    let saved = f
        .library
        .save_character_settings(
            draft(target.revision, &target.references[0].asset_hash),
            true,
        )
        .unwrap();
    assert_eq!(
        serde_json::to_value(&saved.references[0]).unwrap()["region"],
        region
    );
    assert_ne!(target.fingerprint, saved.fingerprint);
    assert!(matches!(
        f.library
            .save_character_settings(draft(saved.revision, &"f".repeat(64)), true),
        Err(Error::Stale)
    ));
    let after = f.library.get_character_target(&target.id).unwrap();
    assert_eq!(after.revision, saved.revision);
    assert_eq!(
        serde_json::to_value(&after.references[0]).unwrap()["region"],
        region
    );
    assert_eq!(
        f.library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM character_reference_refreshes",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        0
    );
}

#[test]
fn duplicate_character_name_in_a_series_is_a_readable_error() {
    let f = Fixture::new();
    let first = f.target("Same name");
    let draft = |id: Option<String>, revision: Option<i64>, name: &str| TargetDraft {
        id,
        expected_revision: revision,
        series_classification_id: first.series_classification_id.clone(),
        linked_classification_id: None,
        display_name: name.into(),
        description: String::new(),
        thumbnail_asset_id: None,
        enabled: true,
    };
    let created = f
        .library
        .save_character_target(draft(None, None, "Same name"));
    assert!(matches!(created, Err(Error::Invalid(message)) if message.contains("같은 이름")));
    let other = f
        .library
        .save_character_target(draft(None, None, "Other"))
        .unwrap();
    let renamed = f.library.save_character_target(draft(
        Some(other.id.clone()),
        Some(other.revision),
        "Same name",
    ));
    assert!(matches!(renamed, Err(Error::Invalid(message)) if message.contains("같은 이름")));
    // Saving a character under its own name stays allowed.
    f.library
        .save_character_target(draft(
            Some(first.id.clone()),
            Some(first.revision),
            "Same name",
        ))
        .unwrap();
}
