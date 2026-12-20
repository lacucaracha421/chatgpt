//! Native PC runs the VPS transport on a worker, without a Tauri window.
use super::{
    catalog_checkpoint::{self as checkpoints, Checkpoint, RunStatus},
    commit_page, is_update_due, CatalogLanguage, Connection, LibraryError, PageTrack, Path,
    RemoteCatalogPage, MAX_UPDATE_PAGES,
};
use crate::{
    catalog_source::{retry_transient, VpsCatalogSource},
    library::{credential, MemoEditor},
};
use std::time::Duration;

pub(super) fn recent(main: &Checkpoint, status: &RunStatus) -> Option<Checkpoint> {
    if main.initial_complete || main.cursor.is_none() {
        return None;
    }
    Some(status.recent.clone().unwrap_or(Checkpoint {
        watermark: main.pending_max,
        pending_max: main.pending_max,
        cursor: None,
        initial_complete: true,
    }))
}

// Keep the initial Japanese cursor intact while filling newer pages first.
// Restrict historical ingestion to one page per run. Never claim that the
// initial pass finished merely because the incremental pass caught up.
fn ingest(
    path: &Path,
    language: CatalogLanguage,
    main: Checkpoint,
    mut fetch: impl FnMut(Option<u64>) -> Result<RemoteCatalogPage, LibraryError>,
) -> Result<u64, LibraryError> {
    let status = checkpoints::run_status(&Connection::open(path)?, language)?;
    let mut count = 0;
    let mut added = 0;
    let mut read = |current: &Checkpoint, track: PageTrack| {
        let cursor = if track == PageTrack::Preview {
            None
        } else {
            current.cursor
        };
        let page = fetch(cursor)?;
        let (n, next) = commit_page(
            path,
            language,
            current,
            &page,
            chrono::Utc::now().timestamp(),
            track,
        )?;
        added += n;
        count += 1;
        Ok::<_, LibraryError>((next, count))
    };
    if let Some(mut head) = recent(&main, &status) {
        if head.cursor.is_some() {
            read(&head, PageTrack::Preview)?;
        }
        loop {
            let (next, pages) = read(&head, PageTrack::Recent)?;
            if next.cursor.is_none() || pages >= MAX_UPDATE_PAGES - 1 {
                break;
            }
            head = next;
        }
    }
    let mut current = main;
    loop {
        let (next, pages) = read(&current, PageTrack::Main)?;
        if !current.initial_complete || next.cursor.is_none() || pages >= MAX_UPDATE_PAGES {
            break;
        }
        current = next;
    }
    Ok(added)
}

fn message(error: &LibraryError) -> &'static str {
    match error {
        LibraryError::CatalogTransportRejected(429) => "요청 한도 초과",
        LibraryError::CloudCredentialNotConfigured
        | LibraryError::CatalogTransportRejected(401 | 403) => "서버 인증 확인 필요",
        LibraryError::CatalogJapaneseTransportRequired => "일본어 응답 확인 필요",
        LibraryError::InvalidOnlineCatalog => "데이터 확인 필요",
        _ => "갱신 실패",
    }
}

impl MemoEditor {
    /// Read or change the settings consumed by both native catalog streams.
    pub fn pc_catalog_schedule(
        &self,
        change: Option<(bool, u64)>,
    ) -> Result<(bool, u64), &'static str> {
        let status = if let Some((enabled, seconds)) = change {
            self.0
                .set_catalog_update_settings(enabled, seconds)
                .map_err(|_| "갱신 설정 저장 실패")?
        } else {
            self.0.catalog_status().map_err(|_| "갱신 설정 확인 실패")?
        };
        Ok((status.update_enabled, status.update_interval_seconds))
    }

    /// Called off the UI thread. A manual refresh bypasses the schedule only.
    pub fn pc_refresh_catalogs(&self, manual: bool) -> Result<Option<String>, &'static str> {
        let db = &self.0;
        let state = db.catalog_status().map_err(|_| "카탈로그 상태 확인 실패")?;
        if !state.installed {
            return if manual {
                Err("카탈로그 설치 필요")
            } else {
                Ok(None)
            };
        }
        let now = chrono::Utc::now();
        let due = state
            .streams
            .iter()
            .filter(|s| {
                let last = s.last_attempt_at.as_deref().or_else(|| {
                    if s.language == CatalogLanguage::Korean {
                        state.last_attempt_at.as_deref()
                    } else {
                        None
                    }
                });
                manual
                    || is_update_due(
                        state.update_enabled,
                        state.update_interval_seconds,
                        last,
                        now,
                    )
            })
            .collect::<Vec<_>>();
        if due.is_empty() {
            return Ok(None);
        }
        let mut job =
            crate::auto_jobs::Run::begin(db, "catalog").map_err(|_| "다른 작업 진행 중")?;
        let path = db.root().join("catalogs/kdata.db");
        let before = db
            .catalog_source_revision()
            .map_err(|_| "카탈로그 확인 실패")?;
        let mut messages = Vec::new();
        let mut total = 0;
        let mut ok = true;
        for stream in due {
            let language = stream.language;
            let korean = language == CatalogLanguage::Korean;
            let label = if korean { "한국어" } else { "일본어" };
            let at = chrono::Utc::now().to_rfc3339();
            let result = (|| {
                if korean {
                    db.record_catalog_update_attempt(&at)?;
                }
                let main = checkpoints::start(&path, language, &at)?;
                let base = db
                    .cloud_sync_config()?
                    .api_base_url
                    .ok_or(LibraryError::CloudCredentialNotConfigured)?;
                let source = VpsCatalogSource::new(&base)?;
                let token = credential::read_cloud_api_token_os()?;
                let mut first = true;
                let added = ingest(&path, language, main, |cursor| {
                    if !first {
                        std::thread::sleep(Duration::from_millis(400));
                    }
                    first = false;
                    let body = tauri::async_runtime::block_on(retry_transient(|| {
                        source.fetch_search_page_for_language_bearer(
                            cursor,
                            language,
                            token.expose(),
                        )
                    }))?;
                    RemoteCatalogPage::parse(&body)
                })?;
                if korean {
                    db.record_catalog_update_success(&chrono::Utc::now().to_rfc3339(), added)?;
                }
                Ok::<_, LibraryError>(added)
            })();
            match result {
                Ok(n) => {
                    total += n;
                    messages.push(format!("{label} {n}건 추가"));
                }
                Err(e) => {
                    ok = false;
                    let detail = message(&e);
                    let _ = checkpoints::record_error(&path, language, detail);
                    if korean {
                        let _ = db.record_catalog_update_error(detail);
                    }
                    messages.push(format!("{label} {detail}"));
                }
            }
            if checkpoints::record_finished(&path, language).is_err() {
                ok = false;
                messages.push(format!("{label} 상태 저장 실패"));
            }
        }
        // Partial runs can publish committed pages even after transport errors.
        let changed = db
            .catalog_source_revision()
            .map(|v| v != before)
            .unwrap_or(true);
        if changed {
            let _ = db.catalog_source_published(before.as_deref());
            if db.rebuild_catalog_suggestions().is_err() {
                ok = false;
                messages.push("검색어 갱신 실패".into());
            }
        }
        job.finish(ok, Some(total));
        Ok(Some(messages.join(" · ")))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{catalog, page};
    use super::*;

    #[test]
    fn native_updates_new_japanese_titles_before_resuming_history() {
        let (_dir, path) = catalog();
        let lang = CatalogLanguage::Japanese;
        let run = |expected: Vec<Option<u64>>, batches: Vec<Vec<u64>>| {
            let main = checkpoints::start(&path, lang, "2026-01-01T00:00:00Z").unwrap();
            let mut calls = Vec::new();
            let mut batches = batches.into_iter();
            let n = ingest(&path, lang, main, |cursor| {
                calls.push(cursor);
                RemoteCatalogPage::parse(
                    &page(&batches.next().unwrap()).replace("korean", "japanese"),
                )
            })
            .unwrap();
            assert_eq!(calls, expected);
            n
        };
        assert_eq!(run(vec![None], vec![(101..=150).rev().collect()]), 50);
        assert_eq!(
            run(
                vec![None, Some(101)],
                vec![vec![155, 150], (51..=100).rev().collect()]
            ),
            51
        );
        let db = Connection::open(&path).unwrap();
        let main = checkpoints::load(&db, lang).unwrap();
        assert_eq!((main.cursor, main.watermark), (Some(51), 0));
        assert!(!main.initial_complete);
        assert_eq!(run(vec![None, Some(51)], vec![vec![160, 155], vec![50]]), 2);
        let done = checkpoints::load(&db, lang).unwrap();
        assert!(done.initial_complete);
        assert_eq!(done.watermark, 160);
        assert_eq!(
            checkpoints::load(&db, CatalogLanguage::Korean)
                .unwrap()
                .watermark,
            0
        );
    }
}
