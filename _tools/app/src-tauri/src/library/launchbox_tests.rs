use super::*;

use std::{
    cell::{Cell, RefCell},
    io::Cursor,
};

struct FakeHttp {
    now: Cell<u64>,
    bulk: Vec<u8>,
    image: Vec<u8>,
    requests: RefCell<Vec<(String, u64)>>,
    fail_bulk: Cell<bool>,
    stall_bulk: Cell<bool>,
}
impl FakeHttp {
    fn new(xml: &str) -> Self {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file(
            "Metadata.xml",
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
        let bulk = zip.finish().unwrap().into_inner();
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgb8(8, 64)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        Self {
            now: Cell::new(DAY_MS * 5),
            bulk,
            image: png.into_inner(),
            requests: RefCell::new(Vec::new()),
            fail_bulk: Cell::new(false),
            stall_bulk: Cell::new(false),
        }
    }
    fn bulk_count(&self) -> usize {
        self.requests
            .borrow()
            .iter()
            .filter(|(url, _)| url == BULK_URL)
            .count()
    }
}
impl Transport for FakeHttp {
    fn now_ms(&self) -> u64 {
        self.now.get()
    }
    fn download(
        &self,
        url: &str,
        max: u64,
        out: &mut dyn Write,
        cancel: &AtomicBool,
    ) -> Result<()> {
        check_cancel(cancel)?;
        self.requests
            .borrow_mut()
            .push((url.into(), self.now.get()));
        let bytes = if url == BULK_URL {
            &self.bulk
        } else {
            &self.image
        };
        assert!(bytes.len() as u64 <= max);
        if url == BULK_URL && self.fail_bulk.get() {
            out.write_all(&bytes[..bytes.len() / 2])?;
            return Err(Error::Http("fixture_partial_failure".into()));
        }
        if url == BULK_URL && self.stall_bulk.get() {
            self.now.set(self.now.get() + STALL_WINDOW_MS);
        }
        out.write_all(bytes)?;
        Ok(())
    }
}
fn metadata(games: &[(&str, &str, &str)], images: &[(&str, &str, &str)]) -> String {
    let mut s = "<?xml version=\"1.0\"?><LaunchBox>".to_owned();
    for (id, title, platform) in games {
        s+=&format!("<Game><DatabaseID>{id}</DatabaseID><Name>{title}</Name><Platform>{platform}</Platform><Overview>ignored</Overview></Game>");
    }
    for (id, file, region) in images {
        s+=&format!("<GameImage><DatabaseID>{id}</DatabaseID><FileName>{file}</FileName><Type>Box - Spine</Type><Region>{region}</Region></GameImage>");
    }
    s + "</LaunchBox>"
}

#[test]
fn launchbox_bulk_reuses_weekly_cache_and_preserves_good_copy_after_partial_failure() {
    let cache = tempfile::tempdir().unwrap();
    let io = FakeHttp::new(&metadata(
        &[("1", "Game", "Windows")],
        &[("1", "spine.jpg", "World")],
    ));
    let cancel = AtomicBool::new(false);
    assert_eq!(
        ensure_index(cache.path(), &io, &cancel)
            .unwrap()
            .games
            .len(),
        1
    );
    let state: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    let good = cache.path().join(format!(
        "Metadata-{}.zip",
        state.generation.as_ref().unwrap()
    ));
    let bytes = fs::read(&good).unwrap();
    io.now.set(io.now.get() + WEEK_MS - 1);
    ensure_index(cache.path(), &io, &cancel).unwrap();
    assert_eq!(io.bulk_count(), 1);
    io.now.set(io.now.get() + 1);
    io.fail_bulk.set(true);
    ensure_index(cache.path(), &io, &cancel).unwrap();
    assert_eq!(io.bulk_count(), 2);
    assert_eq!(fs::read(&good).unwrap(), bytes);
    let after: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    assert_eq!(after.generation, state.generation);
    assert_eq!(after.downloaded_at, state.downloaded_at);
    ensure_index(cache.path(), &io, &cancel).unwrap();
    assert_eq!(io.bulk_count(), 2);
    assert_eq!(fs::read_dir(cache.path()).unwrap().count(), 4);
}
#[test]
fn launchbox_failed_download_is_retried_after_a_short_pause_and_cleans_leftovers() {
    let cache = tempfile::tempdir().unwrap();
    let io = FakeHttp::new("<LaunchBox></LaunchBox>");
    io.fail_bulk.set(true);
    let cancel = AtomicBool::new(false);
    assert!(ensure_index(cache.path(), &io, &cancel).is_err());
    assert!(ensure_index(cache.path(), &io, &cancel).is_err());
    assert_eq!(io.bulk_count(), 1);
    // A download the app did not finish (closed mid-way) leaves a temp file behind.
    fs::write(cache.path().join(".tmpLeftover"), b"partial").unwrap();
    io.now.set(io.now.get() + RETRY_MS - 1);
    assert!(ensure_index(cache.path(), &io, &cancel).is_err());
    assert_eq!(io.bulk_count(), 1);
    io.now.set(io.now.get() + 1);
    assert!(ensure_index(cache.path(), &io, &cancel).is_err());
    assert_eq!(io.bulk_count(), 2);
    assert!(!cache.path().join(".tmpLeftover").exists());
}
#[test]
fn launchbox_streaming_xml_handles_entities_and_ignores_other_image_types() {
    let xml="<LaunchBox><Game><DatabaseID>1</DatabaseID><Name>Rock &amp; Roll &#50;<![CDATA[: More]]></Name><Platform>Windows</Platform></Game><GameImage><DatabaseID>1</DatabaseID><FileName>cover.png</FileName><Type>Box - Front</Type></GameImage><GameImage><DatabaseID>1</DatabaseID><FileName>spine.png</FileName><Type>Box - Spine</Type></GameImage></LaunchBox>";
    let io = FakeHttp::new(xml);
    let temp = tempfile::tempdir().unwrap();
    let p = temp.path().join("fixture.zip");
    fs::write(&p, &io.bulk).unwrap();
    let index = parse_zip(&p, &AtomicBool::new(false)).unwrap();
    assert_eq!(index.games[0].title, "Rock & Roll 2: More");
    assert_eq!(index.games[0].images.len(), 1);
    fs::write(&p, FakeHttp::new("<LaunchBox><Game>").bulk).unwrap();
    assert!(parse_zip(&p, &AtomicBool::new(false)).is_err());
    fs::write(
        &p,
        FakeHttp::new(&metadata(
            &[("1", "Game", "PC")],
            &[("1", "../escape.jpg", "Korea")],
        ))
        .bulk,
    )
    .unwrap();
    assert!(parse_zip(&p, &AtomicBool::new(false)).is_err());
}

#[test]
fn launchbox_lost_derived_index_is_rebuilt_without_a_network_request() {
    let cache = tempfile::tempdir().unwrap();
    let io = FakeHttp::new(&metadata(
        &[("1", "Game", "PC")],
        &[("1", "spine.jpg", "Japan")],
    ));
    let cancel = AtomicBool::new(false);
    ensure_index(cache.path(), &io, &cancel).unwrap();
    let state: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    let index_path = cache
        .path()
        .join(format!("index-{}.json", state.generation.unwrap()));
    fs::remove_file(&index_path).unwrap();
    assert_eq!(
        ensure_index(cache.path(), &io, &cancel)
            .unwrap()
            .games
            .len(),
        1
    );
    assert!(index_path.is_file());
    assert_eq!(io.bulk_count(), 1);
}

#[test]
fn launchbox_normalises_punctuation_trademarks_and_canonical_roman_numerals() {
    assert_eq!(
        normalise_title("Final Fantasy XVI™", false),
        normalise_title("final-fantasy 16®", false)
    );
    assert_eq!(
        normalise_title("Baldur’s Gate III", false),
        normalise_title("Baldur's Gate 3", false)
    );
    assert_eq!(
        normalise_title("Game XL: Subtitle", true),
        normalise_title("Game 40", false)
    );
    assert_eq!(roman_number("mmmcmxcix"), Some(3999));
    assert_eq!(roman_number("iiii"), None);
}

fn sekiro_metadata() -> &'static str {
    r#"<LaunchBox>
      <Game><DatabaseID>164149</DatabaseID><Name>Sekiro: Shadows Die Twice</Name><Platform>Windows</Platform><SteamAppId>814380</SteamAppId></Game>
      <Game><DatabaseID>165025</DatabaseID><Name>Sekiro: Shadows Die Twice</Name><Platform>Sony Playstation 4</Platform></Game>
      <GameAlternateName><AlternateName>세키로: 섀도우 다이 트와이스</AlternateName><DatabaseID>164149</DatabaseID><Region>Korea</Region></GameAlternateName>
      <GameAlternateName><AlternateName>セキロ</AlternateName><DatabaseID>164149</DatabaseID><Region>Japan</Region></GameAlternateName>
      <GameAlternateName><AlternateName>Sekiro Alternate</AlternateName><DatabaseID>164149</DatabaseID><Region>Europe</Region></GameAlternateName>
      <GameAlternateName><AlternateName>Sekiro™ Alternate</AlternateName><DatabaseID>164149</DatabaseID><Region>World</Region></GameAlternateName>
      <GameImage><DatabaseID>165025</DatabaseID><FileName>sekiro-ps4.png</FileName><Type>Box - Spine</Type><Region>Japan</Region></GameImage>
    </LaunchBox>"#
}

#[test]
fn launchbox_old_index_rebuilds_from_cached_zip_even_when_refresh_is_due() {
    let cache = tempfile::tempdir().unwrap();
    let io = FakeHttp::new(&sekiro_metadata().replace(
        "<SteamAppId>814380",
        "<ReleaseDate>2019-03-22</ReleaseDate><SteamAppId>814380",
    ));
    let cancel = AtomicBool::new(false);
    ensure_index(cache.path(), &io, &cancel).unwrap();
    let state: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    let generation = state.generation.as_ref().unwrap();
    let index_path = cache.path().join(format!("index-{generation}.json"));
    let zip_path = cache.path().join(format!("Metadata-{generation}.zip"));
    let zip_before = fs::read(&zip_path).unwrap();
    // The old index contained only entries with images and had no identity fields.
    write_json(&index_path, &serde_json::json!({"version":2,"games":[{
        "database_id":"165025","title":"Sekiro: Shadows Die Twice",
        "platform":"Sony Playstation 4","images":[{"file_name":"sekiro-ps4.png","region":"Japan"}]
    }]})).unwrap();
    io.now.set(io.now.get() + DAY_MS);
    let rebuilt = ensure_index(cache.path(), &io, &cancel).unwrap();
    assert_eq!(rebuilt.version, INDEX_VERSION);
    assert_eq!(rebuilt.games.len(), 2);
    assert_eq!(rebuilt.games[0].steam_app_id.as_deref(), Some("814380"));
    assert_eq!(rebuilt.games[0].release_date, Some(17977));
    assert_eq!(rebuilt.games[0].alternate_names.len(), 3);
    assert_eq!(io.bulk_count(), 1);
    assert_eq!(fs::read(&zip_path).unwrap(), zip_before);
    let after: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    assert_eq!(after.downloaded_at, state.downloaded_at);
    assert_eq!(after.last_attempt_at, state.last_attempt_at);
    assert_eq!(
        read_json::<Index>(&index_path, MAX_INDEX_BYTES)
            .unwrap()
            .version,
        INDEX_VERSION
    );
}

#[test]
fn launchbox_stalled_bulk_preserves_current_generation_and_cleans_partial_file() {
    let cache = tempfile::tempdir().unwrap();
    let io = FakeHttp::new("<LaunchBox></LaunchBox>");
    let cancel = AtomicBool::new(false);
    ensure_index(cache.path(), &io, &cancel).unwrap();
    let before: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    io.now.set(io.now.get() + WEEK_MS);
    io.stall_bulk.set(true);
    ensure_index(cache.path(), &io, &cancel).unwrap();
    let after: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    assert_eq!(before.generation, after.generation);
    assert_eq!(before.downloaded_at, after.downloaded_at);
    assert!(!fs::read_dir(cache.path())
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with(".tmp")));
    let mut progress = DownloadProgress::new(0);
    assert!(progress.check(STALL_WINDOW_MS - 1, 1).is_ok());
    assert!(progress
        .check(STALL_WINDOW_MS, 17 * 1024 * STALL_WINDOW_MS / 1000)
        .is_err());
    let mut progress = DownloadProgress::new(0);
    assert!(progress
        .check(
            STALL_WINDOW_MS,
            MIN_BULK_BYTES_PER_SEC * STALL_WINDOW_MS / 1000
        )
        .is_ok());
}

#[test]
fn launchbox_idle_due_respects_week_and_failure_cooldown() {
    let cache = tempfile::tempdir().unwrap();
    let io = FakeHttp::new("<LaunchBox></LaunchBox>");
    ensure_index(cache.path(), &io, &AtomicBool::new(false)).unwrap();
    let now = io.now_ms();
    assert!(!refresh_due(cache.path(), now + DAY_MS));
    assert!(!refresh_due(cache.path(), now + WEEK_MS - 1));
    assert!(refresh_due(cache.path(), now + WEEK_MS));
    let mut state: BulkState = read_json(&cache.path().join("bulk-state.json"), 4096).unwrap();
    state.last_attempt_at = Some(now + WEEK_MS);
    write_json(&cache.path().join("bulk-state.json"), &state).unwrap();
    assert!(!refresh_due(cache.path(), now + WEEK_MS + RETRY_MS - 1));
    assert!(refresh_due(cache.path(), now + WEEK_MS + RETRY_MS));
}

#[test]
fn launchbox_stall_caps_a_socket_wait_even_without_body_bytes() {
    use ureq::unversioned::transport::time::Duration as HttpDuration;
    let long = NextTimeout {
        after: HttpDuration::from_secs(1800),
        reason: ureq::Timeout::RecvBody,
    };
    assert_eq!(
        capped_read_timeout(long).after,
        HttpDuration::from_millis(STALL_WINDOW_MS)
    );
    let short = NextTimeout {
        after: HttpDuration::from_secs(30),
        ..long
    };
    assert_eq!(capped_read_timeout(short), short);
}
