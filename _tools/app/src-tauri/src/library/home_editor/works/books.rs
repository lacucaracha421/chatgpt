use super::{failure, json, LibraryError, MemoEditor, Reply, Value};
use crate::library::{collection_authority, collection_volume_range, kakao_review};

impl MemoEditor {
    pub fn pc_scan_books(
        &self,
        work: Option<&str>,
        active: impl Fn() -> bool,
        progress: impl Fn(usize, usize, usize, usize),
    ) -> Result<(), &'static str> {
        let mut job = crate::auto_jobs::Run::begin(&self.0, "mangaSpines")
            .map_err(|_| "다른 작업 진행 중")?;
        let last = std::cell::Cell::new((0, 0));
        let result = self
            .0
            .pc_scan_books(work, active, |done, total, found, errors| {
                last.set((found, errors));
                crate::auto_jobs::progress(
                    &self.0,
                    "mangaSpines",
                    done as u64,
                    total as u64,
                    Some(total.saturating_sub(done) as u64),
                    Some(errors as u64),
                );
                progress(done, total, found, errors);
            });
        let (found, errors) = last.get();
        job.finish(result.is_ok() && errors == 0, Some(found as u64));
        result
    }

    pub(super) fn pc_books(&self, op: &str, id: &str, v: &Value) -> Reply {
        let db = &self.0;
        let work = db.get_collection(id).map_err(failure)?;
        if !matches!(work.collection_type, crate::library::models::CollectionType::Manga) {
            return Err("만화 작품만 지원합니다.");
        }
        let flag = |key: &str| v[key].as_bool().ok_or("설정값 확인 필요");
        match op {
            "book-count" => {
                let edition = v["edition"]
                    .as_u64()
                    .filter(|e| *e <= 3)
                    .ok_or("판본 확인 필요")?;
                let count = v["count"]
                    .as_i64()
                    .filter(|n| (0..=2000).contains(n))
                    .ok_or("소장 권수는 0~2000권까지 입력하십시오.")?;
                db.set_owned_volume_count(id, edition as u8, count)
                    .map_err(failure)?;
            }
            "book-watch" => {
                let enabled = flag("enabled")?;
                if enabled && db.get_kakao_connection(id).map_err(failure)?.is_none() {
                    return Err("카카오 도서 연결 필요");
                }
                db.set_release_watch_enabled(id, enabled).map_err(failure)?;
            }
            "book-range" => {
                let bound = |key: &str| match v.get(key) {
                    Some(Value::Null) => Ok(None),
                    Some(n) if n.is_i64() => Ok(n.as_i64()),
                    _ => Err("권 범위 확인 필요"),
                };
                db.set_collection_volume_range(
                    id,
                    bound("min")?,
                    bound("max")?,
                    flag("hide")?,
                    flag("restart")?,
                )
                .map_err(failure)?;
            }
            "book-review" => db
                .set_kakao_partial_dismissed(id, flag("dismissed")?)
                .map_err(failure)?,
            "book-import" => {
                db.list_collection_volumes(id).map_err(failure)?;
            }
            _ => (),
        }
        self.pc_book_state(id).map_err(failure)
    }

    fn pc_book_state(&self, id: &str) -> Result<Value, LibraryError> {
        let db = &self.0;
        let mut watch = db.get_release_watch_status(id)?.enabled;
        let mut counts = [None; 4];
        let mut pending = false;
        let mut blocked = false;
        let connection = db.connection()?;
        let authority = collection_authority::collection_write_status(&connection)?.active;
        if authority {
            // Count writes replace a complete edition. Use the same FIFO projection as the writer.
            for edition in 0..4u8 {
                let (tracked, rows) =
                    collection_authority::pending_ownership(&connection, id, edition)?;
                if tracked || !rows.is_empty() {
                    counts[edition as usize] = Some(rows.values().filter(|r| r.0 || r.1).count());
                }
            }
            let mut stmt = connection.prepare(
                "SELECT command_type,state,json_extract(payload,'$.enabled') FROM collection_authority_outbox
                 WHERE state IN ('pending','blocked') AND command_type IN ('setReleaseSubscription','setOwnershipTracking','setVolumeOwnership','setVolumeRange')
                 AND json_extract(payload,'$.workId')=?1 ORDER BY seq")?;
            let mut rows = stmt.query([id])?;
            while let Some(row) = rows.next()? {
                blocked |= row.get::<_, String>(1)? == "blocked";
                pending = true;
                if row.get::<_, String>(0)? == "setReleaseSubscription" {
                    watch = row.get(2)?;
                }
            }
        } else {
            drop(connection);
            for edition in db.list_ownership_tracking(id)? {
                if let Some(n) = counts.get_mut(edition as usize) {
                    *n = Some(0);
                }
            }
            for entry in db.list_volume_ownership(id)? {
                if entry.physical || entry.digital {
                    if let Some(n) = counts.get_mut(entry.edition_index as usize) {
                        *n.get_or_insert(0) += 1;
                    }
                }
            }
            return self.pc_book_details(id, counts, watch, pending, blocked);
        }
        drop(connection);
        self.pc_book_details(id, counts, watch, pending, blocked)
    }

    fn pc_book_details(
        &self,
        id: &str,
        counts: [Option<usize>; 4],
        watch: bool,
        pending: bool,
        blocked: bool,
    ) -> Result<Value, LibraryError> {
        let db = &self.0;
        let conn = db.connection()?;
        let range = collection_volume_range::load(&conn, id)?;
        let volumes = db.projected_volumes(&conn, id, range)?;
        let review = kakao_review::load(&conn, id)?;
        Ok(
            json!({"volumes":volumes,"counts":counts,"watch":watch,"review":review,"pending":pending,"blocked":blocked}),
        )
    }
}
