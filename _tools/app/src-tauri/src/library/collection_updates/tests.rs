use super::*;
use std::io::Cursor;

use image::{DynamicImage, ImageFormat};

const TEST_MANGA_ID: &str = "d1a9fdeb-f713-407f-960c-8326b586e6fd";

fn library() -> (tempfile::TempDir, Library) {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path()).unwrap();
    (temp, library)
}
fn binding(library: &Library, id: &str, provider: &str) {
    library.connection().unwrap().execute("INSERT OR IGNORE INTO collections(id,name,type,created_at,updated_at) VALUES(?1,?1,'manga','t','t')",[id]).unwrap();
    library.connection().unwrap().execute("INSERT INTO collection_external_bindings(collection_id,provider,external_id,created_at,updated_at) VALUES(?1,?2,?1,'t','t')",params![id,provider]).unwrap();
}
fn synced(library: &Library, id: &str, provider: &str) -> Result<(), LibraryError> {
    library.connection()?.execute("UPDATE collection_external_bindings SET last_synced_at=?3 WHERE collection_id=?1 AND provider=?2",params![id,provider,chrono::Utc::now().to_rfc3339()])?;
    Ok(())
}

fn make_due(library: &Library, id: &str) {
    library
        .connection()
        .unwrap()
        .execute(
            "UPDATE collection_external_bindings
             SET last_synced_at='2000-01-01T00:00:00Z'
             WHERE collection_id=?1 AND provider='mangadex'",
            [id],
        )
        .unwrap();
}

fn cover_bytes() -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(120, 180)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn refresh_mangadex_covers(
    library: &Library,
    collection_id: &str,
    covers: &[MangaDexCoverCandidate],
) -> Result<(), LibraryError> {
    {
        let mut connection = library.connection()?;
        let transaction = connection.transaction()?;
        reconcile_mangadex_volumes(&transaction, collection_id, TEST_MANGA_ID, covers)?;
        transaction.commit()?;
    }
    synced(library, collection_id, "mangadex")
}
#[test]
fn daily_batches_update_unwatched_works_and_resume_without_rechecking() {
    let (_temp, library) = library();
    for n in 0..18 {
        binding(&library, &format!("m{n:02}"), "kakao");
    }
    let first = library
        .run_collection_updates_with("kakao", |id| synced(&library, id, "kakao"))
        .unwrap();
    assert_eq!((first.checked, first.remaining), (8, 10));
    let second = library
        .run_collection_updates_with("kakao", |id| synced(&library, id, "kakao"))
        .unwrap();
    assert_eq!((second.checked, second.remaining), (16, 2));
    let third = library
        .run_collection_updates_with("kakao", |id| synced(&library, id, "kakao"))
        .unwrap();
    assert_eq!((third.checked, third.remaining), (18, 0));
    library
        .run_collection_updates_with("kakao", |_| panic!("not due"))
        .unwrap();
    assert!(library.list_release_inbox().unwrap().is_empty());
}
#[test]
fn a_work_the_provider_does_not_list_is_never_due() {
    let (_temp, library) = library();
    binding(&library, "unlinked_m", "mangadex");
    binding(&library, "m", "mangadex");
    let mut asked = Vec::new();
    let status = library
        .run_collection_updates_with("mangadex", |id| {
            asked.push(id.to_owned());
            synced(&library, id, "mangadex")
        })
        .unwrap();
    assert_eq!(asked, ["m"]);
    assert_eq!((status.failed, status.remaining), (0, 0));
}
#[test]
fn rate_limit_cools_down_one_provider_and_other_provider_can_continue() {
    let (_temp, library) = library();
    binding(&library, "m", "mangadex");
    binding(&library, "k", "kakao");
    let failed = library
        .run_collection_updates_with("mangadex", |_| Err(LibraryError::MangaDexRateLimited))
        .unwrap();
    assert!(failed.retry_at.is_some());
    assert_eq!(failed.remaining, 1);
    library
        .run_collection_updates_with("mangadex", |_| panic!("cooldown"))
        .unwrap();
    assert_eq!(
        library
            .run_collection_updates_with("kakao", |id| synced(&library, id, "kakao"))
            .unwrap()
            .checked,
        1
    );
}
#[test]
fn temporary_failure_retries_promptly_and_resumes_completed_progress() {
    let (_temp, library) = library();
    binding(&library, "a", "mangadex");
    binding(&library, "b", "mangadex");
    let failed = library
        .run_collection_updates_with("mangadex", |id| {
            if id == "a" {
                synced(&library, id, "mangadex")
            } else {
                Err(LibraryError::MangaDexUnavailable)
            }
        })
        .unwrap();
    assert_eq!((failed.checked, failed.remaining), (1, 1));
    let retry = chrono::DateTime::parse_from_rfc3339(failed.retry_at.as_ref().unwrap()).unwrap();
    assert!(
        retry
            .signed_duration_since(chrono::Utc::now())
            .num_seconds()
            <= 5,
        "temporary failure should not wait one hour"
    );
    library
        .run_collection_updates_with("mangadex", |_| panic!("retry must respect deadline"))
        .unwrap();
    let mut expired = failed;
    expired.retry_at = Some((chrono::Utc::now() - chrono::Duration::seconds(1)).to_rfc3339());
    library
        .connection()
        .unwrap()
        .execute(
            "UPDATE collection_update_status SET status_json=?1 WHERE provider='mangadex'",
            [serde_json::to_string(&expired).unwrap()],
        )
        .unwrap();
    let recovered = library
        .run_collection_updates_with("mangadex", |id| {
            assert_eq!(id, "b", "successful work must not repeat");
            synced(&library, id, "mangadex")
        })
        .unwrap();
    assert_eq!((recovered.checked, recovered.remaining), (2, 0));
    assert!(recovered.retry_at.is_none());
    assert!(recovered.stop_reason.is_none());
}

#[test]
fn malformed_work_does_not_starve_later_works_or_spin() {
    let (_temp, library) = library();
    binding(&library, "a", "mangadex");
    binding(&library, "b", "mangadex");
    let result = library
        .run_collection_updates_with("mangadex", |id| {
            if id == "a" {
                Err(LibraryError::InvalidMangaDexResponse)
            } else {
                synced(&library, id, "mangadex")
            }
        })
        .unwrap();
    assert_eq!((result.checked, result.failed, result.remaining), (1, 1, 0));
    library
        .run_collection_updates_with("mangadex", |_| panic!("not due"))
        .unwrap();
}
fn cover(volume: &str) -> MangaDexCoverCandidate {
    MangaDexCoverCandidate {
        cover_id: format!("cover-{volume}"),
        file_name: format!("{volume}.jpg"),
        volume: Some(volume.into()),
        language: Some("ja".into()),
    }
}
#[test]
fn mangadex_baseline_is_quiet_and_new_volumes_are_provider_specific_and_monotonic() {
    let (_temp, library) = library();
    binding(&library, "m", "mangadex");
    let mut connection = library.connection().unwrap();
    for covers in [
        vec![cover("1")],
        vec![cover("1"), cover("2")],
        vec![cover("1")],
        vec![cover("1"), cover("2")],
    ] {
        let tx = connection.transaction().unwrap();
        reconcile_mangadex_volumes(&tx, "m", "md", &covers).unwrap();
        tx.commit().unwrap();
    }
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM collection_volumes WHERE collection_id='m'",
                [],
                |row| row.get::<_, i64>(0)
            )
            .unwrap(),
        2
    );
    drop(connection);
    let inbox = library.list_release_inbox().unwrap();
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].provider, "mangadex");
    assert_eq!(inbox[0].event.volume_number, 2);
}

#[test]
fn mangadex_update_records_hidden_volumes_without_notifying_until_they_are_visible() {
    let (_temp, library) = library();
    binding(&library, "m", "mangadex");
    library
        .set_collection_volume_range("m", Some(1), Some(11), false, false)
        .unwrap();
    let mut connection = library.connection().unwrap();
    let tx = connection.transaction().unwrap();
    reconcile_mangadex_volumes(&tx, "m", "md", &[cover("1"), cover("12")]).unwrap();
    tx.commit().unwrap();
    let tx = connection.transaction().unwrap();
    reconcile_mangadex_volumes(
        &tx,
        "m",
        "md",
        &[cover("1"), cover("2"), cover("12"), cover("13")],
    )
    .unwrap();
    tx.commit().unwrap();
    drop(connection);
    assert_eq!(
        library
            .list_release_inbox()
            .unwrap()
            .iter()
            .map(|item| item.event.volume_number)
            .collect::<Vec<_>>(),
        vec![2]
    );
    assert_eq!(
        library
            .connection()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM collection_mangadex_seen_volumes WHERE collection_id='m'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap(),
        4
    );

    library
        .set_collection_volume_range("m", None, None, false, false)
        .unwrap();
    let mut connection = library.connection().unwrap();
    let tx = connection.transaction().unwrap();
    reconcile_mangadex_volumes(
        &tx,
        "m",
        "md",
        &[
            cover("1"),
            cover("2"),
            cover("12"),
            cover("13"),
            cover("14"),
        ],
    )
    .unwrap();
    tx.commit().unwrap();
    drop(connection);
    assert_eq!(
        library
            .list_release_inbox()
            .unwrap()
            .iter()
            .map(|item| item.event.volume_number)
            .collect::<Vec<_>>(),
        vec![14, 2]
    );
}

#[test]
fn new_mangadex_volume_syncs_only_its_cover_after_baseline() {
    let (_temp, library) = library();
    let work = library
        .create_collection(crate::library::models::CreateCollection {
            name: "Work".into(),
            description: None,
            collection_type: crate::library::models::CollectionType::Manga,
        })
        .unwrap();
    binding(&library, &work.id, "mangadex");
    library
        .connection()
        .unwrap()
        .execute(
            "UPDATE collection_external_bindings SET external_id=?1
             WHERE collection_id=?2 AND provider='mangadex'",
            params![TEST_MANGA_ID, work.id],
        )
        .unwrap();

    let baseline_covers = vec![cover("1")];
    let mut baseline_calls = Vec::new();
    let baseline = library
        .run_collection_updates_with_cover_downloader(
            "mangadex",
            |id| refresh_mangadex_covers(&library, id, &baseline_covers),
            |manga_id, file_name| {
                baseline_calls.push((manga_id.to_owned(), file_name.to_owned()));
                Ok(cover_bytes())
            },
        )
        .unwrap();
    assert_eq!(baseline.changed_collections, 0);
    assert!(baseline_calls.is_empty());

    make_due(&library, &work.id);
    let all_covers = vec![cover("1"), cover("2")];
    let mut calls = Vec::new();
    let second = library
        .run_collection_updates_with_cover_downloader(
            "mangadex",
            |id| refresh_mangadex_covers(&library, id, &all_covers),
            |manga_id, file_name| {
                calls.push((manga_id.to_owned(), file_name.to_owned()));
                Ok(cover_bytes())
            },
        )
        .unwrap();

    assert_eq!(calls, vec![(TEST_MANGA_ID.to_owned(), "2.jpg".to_owned())]);
    assert_eq!(second.changed_collections, 1);
    assert_eq!(second.failed, 0);
    assert_eq!(second.stop_reason, None);
    let connection = library.connection().unwrap();
    let covers: Vec<(i64, Option<String>)> = connection
        .prepare(
            "SELECT volume_number, cover_artwork_id FROM collection_volumes
             WHERE collection_id=?1 ORDER BY volume_number",
        )
        .unwrap()
        .query_map([&work.id], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(covers.len(), 2);
    assert!(
        covers[0].1.is_none(),
        "old missing cover must stay untouched"
    );
    assert!(covers[1].1.is_some(), "the new cover must be attached");
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM release_watch_events
                 WHERE collection_id=?1 AND provider='mangadex'",
                [&work.id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap(),
        1
    );
}

#[test]
fn failed_new_mangadex_cover_does_not_fail_update_or_lose_event() {
    let (_temp, library) = library();
    let work = library
        .create_collection(crate::library::models::CreateCollection {
            name: "Work".into(),
            description: None,
            collection_type: crate::library::models::CollectionType::Manga,
        })
        .unwrap();
    binding(&library, &work.id, "mangadex");
    library
        .connection()
        .unwrap()
        .execute(
            "UPDATE collection_external_bindings SET external_id=?1
             WHERE collection_id=?2 AND provider='mangadex'",
            params![TEST_MANGA_ID, work.id],
        )
        .unwrap();

    let baseline_covers = vec![cover("1")];
    library
        .run_collection_updates_with_cover_downloader(
            "mangadex",
            |id| refresh_mangadex_covers(&library, id, &baseline_covers),
            |_, _| Ok(cover_bytes()),
        )
        .unwrap();
    make_due(&library, &work.id);

    let all_covers = vec![cover("1"), cover("2")];
    let second = library
        .run_collection_updates_with_cover_downloader(
            "mangadex",
            |id| refresh_mangadex_covers(&library, id, &all_covers),
            |_, _| Err(LibraryError::MangaDexUnavailable),
        )
        .unwrap();

    assert_eq!(second.failed, 0);
    assert_eq!(second.stop_reason, None);
    let connection = library.connection().unwrap();
    assert_eq!(
        connection
            .query_row(
                "SELECT COUNT(*) FROM release_watch_events
                 WHERE collection_id=?1 AND provider='mangadex'",
                [&work.id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap(),
        1
    );
    let new_volume_cover: Option<String> = connection
        .query_row(
            "SELECT cover_artwork_id FROM collection_volumes
             WHERE collection_id=?1 AND volume_number=2 AND edition_index=0",
            [&work.id],
            |row| row.get(0),
        )
        .unwrap();
    assert!(new_volume_cover.is_none());
}

#[test]
fn active_mangadex_worker_detects_queued_events_downloads_cover_and_does_not_spin() {
    let (_temp, library) = library();
    let library_id = library.library_id().unwrap();
    binding(&library, TEST_MANGA_ID, "mangadex");
    {
        let mut connection = library.connection().unwrap();
        let tx = connection.transaction().unwrap();
        reconcile_mangadex_volumes(&tx, TEST_MANGA_ID, TEST_MANGA_ID, &[cover("1")]).unwrap();
        tx.commit().unwrap();
        connection.execute("INSERT INTO collection_authority_sync(singleton,library_id,epoch,contract_version,cursor,adopted,generation,updated_at) VALUES(1,?1,1,1,0,1,'fixture','t')", [library_id]).unwrap();
    }
    let mut calls = Vec::new();
    let status = library
        .run_collection_updates_with_cover_downloader(
            "mangadex",
            |id| {
                let mut connection = library.connection()?;
                let tx = connection.transaction()?;
                reconcile_mangadex_volumes(&tx, id, TEST_MANGA_ID, &[cover("1"), cover("2")])?;
                tx.commit()?;
                Ok(())
            },
            |manga_id, file| {
                calls.push((manga_id.to_owned(), file.to_owned()));
                Ok(cover_bytes())
            },
        )
        .unwrap();
    assert_eq!(status.changed_collections, 1);
    assert_eq!(status.failed, 0);
    assert_eq!(calls, vec![(TEST_MANGA_ID.into(), "2.jpg".into())]);
    library
        .run_collection_updates_with("mangadex", |_| panic!("daily cooldown must hold"))
        .unwrap();
    let connection = library.connection().unwrap();
    assert_eq!(
        worker_event_count(&connection, TEST_MANGA_ID, "mangadex").unwrap(),
        1
    );
    assert_eq!(
        connection
            .query_row("SELECT COUNT(*) FROM release_watch_events", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(connection.query_row("SELECT cover_artwork_id FROM collection_volumes WHERE collection_id=?1 AND volume_number=2", [TEST_MANGA_ID], |r| r.get::<_, Option<String>>(0)).unwrap().is_some());
}

#[test]
fn explicit_zero_is_distinct_from_never_entered() {
    let (_temp, library) = library();
    binding(&library, "m", "kakao");
    assert!(library.list_ownership_tracking("m").unwrap().is_empty());
    library.set_owned_volume_count("m", 0, 0).unwrap();
    assert_eq!(library.list_ownership_tracking("m").unwrap(), vec![0]);
    assert!(library.list_volume_ownership("m").unwrap().is_empty());
}

/// Opt-in, read-only provider timing. Uses public sample titles and the configured
/// Kakao credential. Never opens or migrates a library; never prints key bytes.
#[test]
#[ignore = "requires network and optional OS Kakao credential"]
fn live_provider_latency_sample() {
    for (name, id) in [("Dungeon Meshi", "d1a9fdeb-f713-407f-960c-8326b586e6fd")] {
        for sample in 1..=3 {
            let before = provider_requests::metrics();
            let start = Instant::now();
            let result = super::super::mangadex::fetch_work(id);
            let after = provider_requests::metrics();
            println!("mangadex {name} sample={sample} ok={} elapsed_ms={} requests={} network_ms={} throttle_ms={} covers={}",result.is_ok(),start.elapsed().as_millis(),after.requests-before.requests,after.network_ms-before.network_ms,after.throttle_ms-before.throttle_ms,result.as_ref().map(|work|work.preview.covers.len()).unwrap_or(0));
            if let Err(error) = result {
                println!("mangadex failure={:?}", stop_reason(&error));
                break;
            }
        }
    }
    match super::super::credential::read_kakao_key() {
        Ok(key) => {
            for query in ["던전밥", "원피스", "명탐정 코난"] {
                let before = provider_requests::metrics();
                let start = Instant::now();
                let result = super::super::kakao_books::search(&key, query);
                let after = provider_requests::metrics();
                println!("kakao query={query} ok={} elapsed_ms={} requests={} network_ms={} throttle_ms={} volumes={}",result.is_ok(),start.elapsed().as_millis(),after.requests-before.requests,after.network_ms-before.network_ms,after.throttle_ms-before.throttle_ms,result.as_ref().map(|outcome| outcome.items.len()).unwrap_or(0));
                if let Err(error) = result {
                    println!("kakao failure={:?}", stop_reason(&error));
                    break;
                }
            }
        }
        Err(_) => println!(
            "kakao latency unverified: configured credential unavailable to this test process"
        ),
    }
}

#[test]
fn migration_preserves_existing_counts_and_unread_events() {
    let temp = tempfile::tempdir().unwrap();
    let mut connection = rusqlite::Connection::open(temp.path().join("library.sqlite")).unwrap();
    let mut migrations =
        std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "sql"))
            .collect::<Vec<_>>();
    migrations.sort();
    let tx = connection.transaction().unwrap();
    for path in migrations.iter().take(72) {
        tx.execute_batch(&std::fs::read_to_string(path).unwrap())
            .unwrap();
    }
    tx.execute_batch("INSERT INTO collections(id,name,type,created_at,updated_at) VALUES('m','Manga','manga','t','t'); INSERT INTO collection_volume_ownership VALUES('m',1,0,1,0); INSERT INTO release_watch_events(id,collection_id,event_kind,volume_number,detected_at) VALUES('old','m','new_volume',2,'t');").unwrap();
    tx.commit().unwrap();
    drop(connection);
    let library = Library::open(temp.path()).unwrap();
    assert_eq!(library.list_ownership_tracking("m").unwrap(), vec![0]);
    assert_eq!(library.list_volume_ownership("m").unwrap().len(), 1);
    assert_eq!(library.list_release_inbox().unwrap()[0].event.id, "old");
}

#[test]
fn repeated_failures_back_off_and_success_resets_the_retry_budget() {
    let (_temp, library) = library();
    binding(&library, "a", "mangadex");
    for (index, seconds) in [5, 30, 120, 600, 600].into_iter().enumerate() {
        let mut failed = library
            .run_collection_updates_with("mangadex", |_| Err(LibraryError::MangaDexUnavailable))
            .unwrap();
        assert_eq!(failed.consecutive_failures, index as u32 + 1);
        let retry =
            chrono::DateTime::parse_from_rfc3339(failed.retry_at.as_ref().unwrap()).unwrap();
        let delay = retry
            .signed_duration_since(chrono::Utc::now())
            .num_seconds();
        assert!((seconds - 1..=seconds).contains(&delay));
        failed.retry_at = Some((chrono::Utc::now() - chrono::Duration::seconds(1)).to_rfc3339());
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE collection_update_status SET status_json=?1",
                [serde_json::to_string(&failed).unwrap()],
            )
            .unwrap();
    }
    let recovered = library
        .run_collection_updates_with("mangadex", |id| synced(&library, id, "mangadex"))
        .unwrap();
    assert_eq!(recovered.consecutive_failures, 0);
    assert!(recovered.last_failure.is_none());
}

#[test]
fn server_retry_deadline_and_safe_failure_details_survive_status_reload() {
    let (_temp, library) = library();
    binding(&library, "a", "mangadex");
    let result = library
        .run_collection_updates_with("mangadex", |_| {
            let mut headers = ureq::http::HeaderMap::new();
            headers.insert("retry-after", "180".parse().unwrap());
            provider_requests::record_failure(provider_requests::Failure::http(
                429, &headers, "covers",
            ));
            Err(LibraryError::MangaDexRateLimited)
        })
        .unwrap();
    let retry = chrono::DateTime::parse_from_rfc3339(result.retry_at.as_ref().unwrap()).unwrap();
    assert!(
        retry
            .signed_duration_since(chrono::Utc::now())
            .num_seconds()
            >= 179
    );
    let reloaded = library.collection_update_status("mangadex").unwrap();
    let failure = reloaded.last_failure.unwrap();
    assert_eq!(failure.collection_id, "a");
    assert_eq!(failure.request.http_status, Some(429));
    assert_eq!(failure.request.endpoint, "covers");
    library
        .run_collection_updates_with("mangadex", |_| panic!("server minimum wait must hold"))
        .unwrap();
}

#[test]
fn rejected_work_is_deferred_without_stopping_later_works() {
    let (_temp, library) = library();
    binding(&library, "a", "mangadex");
    binding(&library, "b", "mangadex");
    let result = library
        .run_collection_updates_with("mangadex", |id| {
            if id == "a" {
                provider_requests::record_failure(provider_requests::Failure::http(
                    400,
                    &ureq::http::HeaderMap::new(),
                    "detail",
                ));
                Err(LibraryError::MangaDexUnavailable)
            } else {
                synced(&library, id, "mangadex")
            }
        })
        .unwrap();
    assert_eq!((result.checked, result.failed, result.remaining), (1, 1, 0));
    assert!(result.stop_reason.is_none());
    assert_eq!(result.last_failure.unwrap().collection_id, "a");
    library
        .run_collection_updates_with("mangadex", |_| panic!("deferred work must not spin"))
        .unwrap();
}

#[test]
fn legacy_transport_cooldown_is_shortened_but_legacy_quota_wait_is_preserved() {
    let (_temp, library) = library();
    binding(&library, "a", "mangadex");
    let retry = (chrono::Utc::now() + chrono::Duration::minutes(50)).to_rfc3339();
    for reason in ["rate_limited", "unavailable"] {
        let mut value = serde_json::to_value(CollectionUpdateStatus {
            provider: "mangadex".into(),
            retry_at: Some(retry.clone()),
            ..Default::default()
        })
        .unwrap();
        value["stopReason"] = serde_json::json!(reason);
        value.as_object_mut().unwrap().remove("consecutiveFailures");
        value.as_object_mut().unwrap().remove("lastFailure");
        library.connection().unwrap().execute("INSERT OR REPLACE INTO collection_update_status(provider,status_json) VALUES('mangadex',?1)",[value.to_string()]).unwrap();
        let status = library.collection_update_status("mangadex").unwrap();
        let deadline =
            chrono::DateTime::parse_from_rfc3339(status.retry_at.as_ref().unwrap()).unwrap();
        assert_eq!(deadline > chrono::Utc::now(), reason == "rate_limited");
    }
}
