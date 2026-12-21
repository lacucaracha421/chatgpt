//! The Slint host has a validated writer lease, but no Tauri AppState or event bus.
use super::{Bookstore, FetchError};
use crate::library::{manga_spine_scans::valid_isbn, Library};
use std::sync::{Mutex, OnceLock};

impl Library {
    pub(crate) fn pc_scan_books(
        &self,
        work: Option<&str>,
        active: impl Fn() -> bool,
        progress: impl Fn(usize, usize, usize, usize),
    ) -> Result<(), &'static str> {
        // Keep request pacing across manual retries and automatic batches.
        static STORE: OnceLock<Mutex<Bookstore>> = OnceLock::new();
        let mut store = STORE
            .get_or_init(|| Mutex::new(Bookstore::new()))
            .try_lock()
            .map_err(|_| "책등 수집기 사용 중")?;
        let library = self;
        let running = || {
            active()
                && !crate::auto_jobs::stopped(library, "mangaSpines")
                && (work.is_some()
                    || crate::auto_jobs::manual(library, "mangaSpines")
                    || !crate::workload::is_restricted())
        };
        if !running() {
            return Err("책등 수집 중지");
        }
        let isbns = if let Some(id) = work {
            let db = library.connection().map_err(|_| "라이브러리 열기 실패")?;
            let mut stmt = db.prepare(
                "SELECT DISTINCT s.isbn13 FROM collection_volume_sources s
                 JOIN collection_volumes v ON v.collection_id=s.collection_id AND v.volume_number=s.volume_number
                 JOIN collections c ON c.id=v.collection_id
                 LEFT JOIN collection_volume_ranges r ON r.collection_id=c.id
                 WHERE c.type='manga' AND c.id=?1 AND s.provider IN ('kakao','aladin')
                   AND (r.restart_numbering OR r.min_volume IS NULL OR v.volume_number>=r.min_volume)
                   AND (r.restart_numbering OR r.max_volume IS NULL OR v.volume_number<=r.max_volume)
                   AND s.provider=(SELECT p.provider FROM collection_volume_sources p
                       WHERE p.collection_id=c.id AND p.volume_number=v.volume_number
                       AND p.provider IN ('kakao','aladin') ORDER BY p.provider='kakao' DESC LIMIT 1)
                 ORDER BY v.volume_number"
            ).map_err(|_| "권별 정보 조회 실패")?;
            let rows = stmt
                .query_map([id], |row| row.get::<_, Option<String>>(0))
                .map_err(|_| "ISBN 조회 실패")?;
            let list = rows
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| "ISBN 조회 실패")?
                .into_iter()
                .flatten()
                .filter(|s| valid_isbn(s))
                .collect::<Vec<_>>();
            if list.is_empty() {
                return Err("ISBN 없음 · 카카오 도서 연결 확인 필요");
            }
            list
        } else {
            library
                .due_spine_isbns(chrono::Utc::now().timestamp())
                .map_err(|_| "수집 대상 조회 실패")?
        };
        let total = isbns.len();
        let (mut found, mut errors) = (0, 0);
        if total > 0 {
            progress(0, total, 0, 0);
        }
        for (i, isbn) in isbns.iter().enumerate() {
            match store.fetch(library, isbn, running) {
                Ok("real") => found += 1,
                Ok(_) => (),
                Err(FetchError::Cancelled) => return Err("책등 수집 중지"),
                Err(_) => errors += 1,
            }
            progress(i + 1, total, found, errors);
        }
        Ok(())
    }
}
