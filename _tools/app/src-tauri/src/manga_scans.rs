//! One desktop worker for all bookstore HTTP requests, including across library switches.
use crate::library::{
    manga_spine_scans::{aladin_item_id, aladin_spine_jpeg, goods_id, real_jpeg},
    Library,
};
use std::{
    io::Read,
    time::{Duration, Instant},
};

fn pause_until(deadline: Instant, active: impl Fn() -> bool) -> bool {
    while Instant::now() < deadline {
        if !active() {
            return false;
        }
        std::thread::sleep(
            deadline
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(100)),
        );
    }
    active()
}

#[derive(Debug, PartialEq, Eq)]
enum FetchError {
    Network,
    Invalid,
    Cancelled,
}

struct RequestSchedule {
    next: Instant,
    failures: u8,
}
impl RequestSchedule {
    fn requested(&mut self, now: Instant) {
        self.next = now + Duration::from_secs(1);
    }
    fn completed(&mut self, result: &Result<Vec<u8>, FetchError>, now: Instant) -> bool {
        if *result == Err(FetchError::Network) {
            self.failures += 1;
            if self.failures >= 5 {
                self.next = now + Duration::from_secs(600);
                self.failures = 0;
                return true;
            }
        } else {
            self.failures = 0;
        }
        false
    }
}

const ALADIN_SPINE: &str = "https://www.aladin.co.kr/shop/book/wbookspine_down.aspx?itemid=";

/// Aladin answers HTTP 200 with an HTML page when a book has no spine, and an oversized body is
/// not a spine either, so only a network failure or cancellation stops the volume.
fn soft_get(
    get: &mut impl FnMut(&str) -> Result<Vec<u8>, FetchError>,
    url: &str,
) -> Result<Vec<u8>, FetchError> {
    match get(url) {
        Err(FetchError::Invalid) => Ok(Vec::new()),
        other => other,
    }
}

/// HTTP is injected here so parsing, partial results and persistence run offline in tests.
///
/// Aladin is asked first and supplies the preferred side. YES24 then fills only what is still
/// missing: the back, and the side when Aladin had none; it never replaces an Aladin side.
fn fetch_volume(
    library: &Library,
    isbn: &str,
    mut get: impl FnMut(&str) -> Result<Vec<u8>, FetchError>,
    is_active: impl Fn() -> bool,
) -> Result<&'static str, FetchError> {
    if !is_active() {
        return Err(FetchError::Cancelled);
    }
    let mut side = library
        .spine_scan_path(isbn, "side")
        .is_some_and(|p| p.is_file());
    let mut back = library
        .spine_scan_path(isbn, "back")
        .is_some_and(|p| p.is_file());
    let mut side_source = None;
    let mut aladin_checked_at = None;
    let mut found = false;
    let result = (|| {
        let html = soft_get(
            &mut get,
            &format!("https://www.aladin.co.kr/search/wsearchresult.aspx?SearchTarget=Book&SearchWord={isbn}"),
        )?;
        if !is_active() {
            return Err(FetchError::Cancelled);
        }
        if let Some(item) = aladin_item_id(&String::from_utf8_lossy(&html)) {
            found = true;
            let bytes = soft_get(
                &mut get,
                &format!("{ALADIN_SPINE}{item}"),
            )?;
            if !is_active() {
                return Err(FetchError::Cancelled);
            }
            if aladin_spine_jpeg(&bytes) {
                library
                    .save_spine_bytes(isbn, "side", &bytes)
                    .map_err(|_| FetchError::Invalid)?;
                side = true;
                side_source = Some("aladin");
            }
        }
        aladin_checked_at = Some(chrono::Utc::now().timestamp());
        if !(side && back) {
            let html = get(&format!(
                "https://www.yes24.com/product/search?domain=BOOK&query={isbn}"
            ))?;
            let html = String::from_utf8_lossy(&html);
            if let Some(goods) = goods_id(&html) {
                found = true;
                for (part, available) in [("side", &mut side), ("back", &mut back)] {
                    if *available {
                        continue;
                    }
                    if !is_active() {
                        return Err(FetchError::Cancelled);
                    }
                    let bytes = get(&format!(
                        "https://image.yes24.com/goods/{goods}/{}/XL",
                        part.to_ascii_uppercase()
                    ))?;
                    if !is_active() {
                        return Err(FetchError::Cancelled);
                    }
                    if real_jpeg(&bytes).map_err(|_| FetchError::Invalid)? {
                        library
                            .save_spine_bytes(isbn, part, &bytes)
                            .map_err(|_| FetchError::Invalid)?;
                        *available = true;
                        if part == "side" {
                            side_source = Some("yes24");
                        }
                    }
                }
            }
        }
        Ok(if side || back {
            "real"
        } else if found {
            "missing"
        } else {
            "not_found"
        })
    })();
    if !is_active() || result == Err(FetchError::Cancelled) {
        return Err(FetchError::Cancelled);
    }
    let status = result.as_ref().copied().unwrap_or("error");
    library
        .save_spine_status(isbn, status, side, back, chrono::Utc::now().timestamp())
        .map_err(|_| FetchError::Invalid)?;
    library
        .save_spine_sources(isbn, side_source, aladin_checked_at)
        .map_err(|_| FetchError::Invalid)?;
    result
}

// Both desktop hosts use the same request limits, cooldown and image validation.
struct Bookstore {
    agent: ureq::Agent,
    schedule: RequestSchedule,
}

impl Bookstore {
    fn new() -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(8)))
            .build()
            .into();
        let schedule = RequestSchedule {
            next: Instant::now(),
            failures: 0,
        };
        Self { agent, schedule }
    }

    fn fetch(
        &mut self,
        library: &Library,
        isbn: &str,
        active: impl Fn() -> bool,
    ) -> Result<&'static str, FetchError> {
        fetch_volume(
            library,
            isbn,
            |url| {
                if !pause_until(self.schedule.next, &active) {
                    return Err(FetchError::Cancelled);
                }
                self.schedule.requested(Instant::now());
                let result = (|| {
                    // The public spine download is an empty form POST. A GET now
                    // returns an HTML error page with status 200 even for available spines.
                    let mut response = if url.starts_with(ALADIN_SPINE) {
                        self.agent
                            .post(url)
                            .header("User-Agent", "Mozilla/5.0")
                            .header("Content-Type", "application/x-www-form-urlencoded")
                            .send_empty()
                    } else {
                        self.agent.get(url).header("User-Agent", "Mozilla/5.0").call()
                    }
                    .map_err(|_| FetchError::Network)?;
                    if !response.status().is_success() {
                        return Err(FetchError::Network);
                    }
                    let mut bytes = Vec::new();
                    response
                        .body_mut()
                        .as_reader()
                        .take(12 * 1024 * 1024 + 1)
                        .read_to_end(&mut bytes)
                        .map_err(|_| FetchError::Network)?;
                    if bytes.len() > 12 * 1024 * 1024 {
                        return Err(FetchError::Invalid);
                    }
                    Ok(bytes)
                })();
                if self.schedule.completed(&result, Instant::now()) {
                    eprintln!("[manga scans] repeated HTTP failures; pausing 10 minutes");
                }
                result
            },
            &active,
        )
    }
}

mod native;

#[cfg(test)]
mod manga_spine_fetch_tests {
    use super::*;
    const ISBN: &str = "9780000000001";
    const SIDE: &[u8] = include_bytes!("library/fixtures/yes24-side.jpg");
    const PLACEHOLDER: &[u8] = include_bytes!("library/fixtures/yes24-placeholder.jpg");
    #[test]
    fn every_request_is_paced_and_five_network_failures_pause_for_ten_minutes() {
        let now = Instant::now();
        let mut schedule = RequestSchedule {
            next: now,
            failures: 0,
        };
        for index in 0..5 {
            let at = now + Duration::from_secs(index);
            schedule.requested(at);
            assert_eq!(schedule.next, at + Duration::from_secs(1));
            assert_eq!(
                schedule.completed(&Err(FetchError::Network), at),
                index == 4
            );
        }
        assert_eq!(schedule.next, now + Duration::from_secs(604));
        schedule.completed(&Err(FetchError::Network), now);
        schedule.completed(&Ok(vec![]), now);
        assert_eq!(schedule.failures, 0);
        assert!(!pause_until(now + Duration::from_secs(600), || false));
    }
    /// Aladin search result page with a banner link ahead of the real result.
    const ALADIN_SEARCH: &[u8] = b"<a href=\"wproduct.aspx?ItemId=406522102\" class=\"banner\">\
        <a href=\"wproduct.aspx?ItemId=777\" class=\"bo3\">";
    type Stored = (String, bool, bool, Option<String>, bool);
    fn stored(library: &Library) -> Stored {
        library
            .connection()
            .unwrap()
            .query_row(
                "SELECT status,side,back,side_source,aladin_checked_at IS NOT NULL
                 FROM manga_spine_scans WHERE isbn13=?1",
                [ISBN],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap()
    }
    #[test]
    fn offline_fetch_persists_real_parts_and_status_without_placeholder_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let mut calls = Vec::new();
        let result = fetch_volume(
            &library,
            ISBN,
            |url| {
                calls.push(url.to_owned());
                Ok(if url.contains("aladin.co.kr") {
                    Vec::new()
                } else if url.contains("search?") {
                    b"/goods/123".to_vec()
                } else if url.contains("/SIDE/") {
                    SIDE.to_vec()
                } else {
                    PLACEHOLDER.to_vec()
                })
            },
            || true,
        );
        assert_eq!(result, Ok("real"));
        assert_eq!(calls.len(), 4);
        assert_eq!(
            std::fs::read(library.spine_scan_path(ISBN, "side").unwrap()).unwrap(),
            SIDE
        );
        assert!(!library.spine_scan_path(ISBN, "back").unwrap().exists());
        assert!(library.spine_scan(ISBN).unwrap().unwrap().side.is_some());
        assert!(library
            .due_spine_isbns(chrono::Utc::now().timestamp())
            .unwrap()
            .is_empty());
        assert_eq!(
            stored(&library),
            ("real".into(), true, false, Some("yes24".into()), true)
        );
    }
    #[test]
    fn aladin_side_replaces_yes24_side_and_yes24_only_fetches_the_missing_back() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        library
            .save_spine_bytes(ISBN, "side", b"older yes24 side")
            .unwrap();
        library
            .save_spine_status(ISBN, "real", true, false, 1)
            .unwrap();
        library
            .save_spine_sources(ISBN, Some("yes24"), None)
            .unwrap();
        let mut calls = Vec::new();
        let result = fetch_volume(
            &library,
            ISBN,
            |url| {
                calls.push(url.to_owned());
                Ok(if url.contains("wsearchresult") {
                    ALADIN_SEARCH.to_vec()
                } else if url.contains("search?") {
                    b"/goods/123".to_vec()
                } else {
                    SIDE.to_vec()
                })
            },
            || true,
        );
        assert_eq!(result, Ok("real"));
        assert!(calls[1].ends_with("wbookspine_down.aspx?itemid=777"));
        assert!(calls.iter().any(|url| url.ends_with("/BACK/XL")));
        assert!(!calls.iter().any(|url| url.contains("/SIDE/")));
        assert_eq!(
            std::fs::read(library.spine_scan_path(ISBN, "side").unwrap()).unwrap(),
            SIDE
        );
        assert_eq!(
            stored(&library),
            ("real".into(), true, true, Some("aladin".into()), true)
        );
    }
    #[test]
    fn aladin_without_a_spine_falls_back_to_the_yes24_side() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let result = fetch_volume(
            &library,
            ISBN,
            |url| {
                Ok(if url.contains("wsearchresult") {
                    ALADIN_SEARCH.to_vec()
                } else if url.contains("wbookspine_down") {
                    b"<html>no spine</html>".to_vec()
                } else if url.contains("search?") {
                    b"/goods/123".to_vec()
                } else if url.contains("/SIDE/") {
                    SIDE.to_vec()
                } else {
                    PLACEHOLDER.to_vec()
                })
            },
            || true,
        );
        assert_eq!(result, Ok("real"));
        assert_eq!(
            stored(&library),
            ("real".into(), true, false, Some("yes24".into()), true)
        );
    }
    #[test]
    fn yes24_is_not_contacted_when_nothing_is_missing() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        library.save_spine_bytes(ISBN, "back", SIDE).unwrap();
        let mut calls = Vec::new();
        let result = fetch_volume(
            &library,
            ISBN,
            |url| {
                calls.push(url.to_owned());
                Ok(if url.contains("wsearchresult") {
                    ALADIN_SEARCH.to_vec()
                } else {
                    SIDE.to_vec()
                })
            },
            || true,
        );
        assert_eq!(result, Ok("real"));
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|url| url.contains("aladin.co.kr")));
    }
    #[test]
    fn not_found_errors_and_cancellation_are_distinct() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        assert_eq!(
            fetch_volume(&library, ISBN, |_| Ok(b"no results".to_vec()), || true),
            Ok("not_found")
        );
        assert_eq!(
            fetch_volume(&library, ISBN, |_| Err(FetchError::Network), || true),
            Err(FetchError::Network)
        );
        assert_eq!(
            fetch_volume(&library, ISBN, |_| Err(FetchError::Cancelled), || false),
            Err(FetchError::Cancelled)
        );
        assert_eq!(stored(&library).0, "error");
    }
    #[test]
    fn a_failed_back_keeps_the_real_side_and_cancellation_prevents_writes() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let result = fetch_volume(
            &library,
            ISBN,
            |url| {
                if url.contains("aladin.co.kr") {
                    Ok(Vec::new())
                } else if url.contains("search?") {
                    Ok(b"goods/123".to_vec())
                } else if url.contains("SIDE") {
                    Ok(SIDE.to_vec())
                } else {
                    Err(FetchError::Network)
                }
            },
            || true,
        );
        assert_eq!(result, Err(FetchError::Network));
        assert!(library.spine_scan(ISBN).unwrap().unwrap().side.is_some());
        use std::sync::atomic::{AtomicBool, Ordering};
        let active = AtomicBool::new(true);
        let result = fetch_volume(
            &library,
            "9780000000002",
            |url| {
                if url.contains("wsearchresult") {
                    Ok(ALADIN_SEARCH.to_vec())
                } else {
                    active.store(false, Ordering::Release);
                    Ok(SIDE.to_vec())
                }
            },
            || active.load(Ordering::Acquire),
        );
        assert_eq!(result, Err(FetchError::Cancelled));
        assert!(!library
            .spine_scan_path("9780000000002", "side")
            .unwrap()
            .exists());
        assert!(library.spine_scan("9780000000002").unwrap().is_none());
    }
}
