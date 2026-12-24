//! Explicit LaunchBox spine lookup. Provider files and outcome history live in the app cache.
use quick_xml::{events::Event, Reader};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, LazyLock, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const BULK_URL: &str = "https://gamesdb.launchbox-app.com/Metadata.zip";
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const WEEK_MS: u64 = 7 * DAY_MS;
const STALL_WINDOW_MS: u64 = 3 * 60 * 1000;
const MIN_BULK_BYTES_PER_SEC: u64 = 32 * 1024;
/// A failed or interrupted bulk download may be retried after this pause (user, 2026-10-01);
/// a successful download still holds for a week.
const RETRY_MS: u64 = 30 * 60 * 1000;
const MAX_BULK_BYTES: u64 = 256 * 1024 * 1024;
const MAX_XML_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
const INDEX_VERSION: u32 = 3;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("LaunchBox lookup is already running")]
    Busy,
    #[error("LaunchBox lookup cancelled")]
    Cancelled,
    #[error("Invalid LaunchBox metadata or cache")]
    InvalidMetadata,
    #[error("LaunchBox {0}")]
    Http(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Library(#[from] super::error::LibraryError),
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Library(error.into())
    }
}

type Result<T> = std::result::Result<T, Error>;

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

trait Transport {
    fn now_ms(&self) -> u64;
    fn download(
        &self,
        url: &str,
        max: u64,
        output: &mut dyn Write,
        cancel: &AtomicBool,
    ) -> Result<()>;
}
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, DefaultConnector, NextTimeout,
    Transport as HttpTransport,
};

#[derive(Debug)]
struct StallConnector;
impl Connector<Box<dyn HttpTransport>> for StallConnector {
    type Out = Box<dyn HttpTransport>;
    fn connect(
        &self,
        _: &ConnectionDetails,
        chained: Option<Box<dyn HttpTransport>>,
    ) -> std::result::Result<Option<Self::Out>, ureq::Error> {
        Ok(chained.map(|inner| Box::new(StallTransport(inner)) as Self::Out))
    }
}
#[derive(Debug)]
struct StallTransport(Box<dyn HttpTransport>);
fn capped_read_timeout(mut timeout: NextTimeout) -> NextTimeout {
    timeout.after = timeout
        .after
        .min(ureq::unversioned::transport::time::Duration::from_millis(
            STALL_WINDOW_MS,
        ));
    timeout
}
impl HttpTransport for StallTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.0.buffers()
    }
    fn transmit_output(
        &mut self,
        amount: usize,
        timeout: NextTimeout,
    ) -> std::result::Result<(), ureq::Error> {
        self.0.transmit_output(amount, timeout)
    }
    fn await_input(&mut self, timeout: NextTimeout) -> std::result::Result<bool, ureq::Error> {
        // A body with zero further bytes cannot reach the progress writer. Bound each
        // socket wait as well as checking throughput, without capping a healthy whole body.
        self.0.await_input(capped_read_timeout(timeout))
    }
    fn is_open(&mut self) -> bool {
        self.0.is_open()
    }
    fn is_tls(&self) -> bool {
        self.0.is_tls()
    }
}

pub struct Http {
    agent: ureq::Agent,
}
impl Default for Http {
    fn default() -> Self {
        Self {
            agent: ureq::Agent::with_parts(
                ureq::Agent::config_builder()
                    .https_only(true)
                    .max_redirects(0)
                    .user_agent(concat!(
                        "Lakomics/",
                        env!("CARGO_PKG_VERSION"),
                        " (LaunchBox spine artwork lookup)"
                    ))
                    .timeout_connect(Some(Duration::from_secs(10)))
                    .timeout_recv_response(Some(Duration::from_secs(30)))
                    .timeout_recv_body(Some(Duration::from_secs(180)))
                    .timeout_global(Some(Duration::from_secs(180)))
                    .build(),
                DefaultConnector::default().chain(StallConnector),
                ureq::unversioned::resolver::DefaultResolver::default(),
            ),
        }
    }
}
impl Transport for Http {
    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
    fn download(
        &self,
        url: &str,
        max: u64,
        output: &mut dyn Write,
        cancel: &AtomicBool,
    ) -> Result<()> {
        check_cancel(cancel)?;
        let timeout = if url == BULK_URL { 30 * 60 } else { 30 };
        let mut response = self
            .agent
            .get(url)
            .config()
            .timeout_global(Some(Duration::from_secs(timeout)))
            .timeout_recv_body(Some(Duration::from_secs(timeout)))
            .build()
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(code) => Error::Http(format!("http_status_{code}")),
                _ => Error::Http("transport_error".into()),
            })?;
        let mut input = response.body_mut().as_reader();
        let mut total = 0;
        let mut buf = [0u8; 64 * 1024];
        loop {
            check_cancel(cancel)?;
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > max {
                return Err(Error::InvalidMetadata);
            }
            output.write_all(&buf[..n])?;
        }
        if total == 0 {
            return Err(Error::InvalidMetadata);
        }
        check_cancel(cancel)
    }
}

#[derive(Default, Serialize, Deserialize)]
struct BulkState {
    last_attempt_at: Option<u64>,
    downloaded_at: Option<u64>,
    generation: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SpineImage {
    file_name: String,
    region: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct IndexedGame {
    database_id: String,
    title: String,
    platform: String,
    #[serde(default)]
    release_date: Option<i64>,
    #[serde(default)]
    steam_app_id: Option<String>,
    #[serde(default)]
    alternate_names: Vec<String>,
    images: Vec<SpineImage>,
}
#[derive(Serialize, Deserialize)]
struct Index {
    version: u32,
    games: Vec<IndexedGame>,
}
fn read_json<T: serde::de::DeserializeOwned>(path: &Path, max: u64) -> Result<T> {
    let file = File::open(path)?;
    if file.metadata()?.len() > max {
        return Err(Error::InvalidMetadata);
    }
    Ok(serde_json::from_reader(BufReader::new(file))?)
}
fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let parent = path.parent().ok_or(Error::InvalidMetadata)?;
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut temp, value)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
fn within(now: u64, then: Option<u64>, span: u64) -> bool {
    then.is_some_and(|t| now.saturating_sub(t) < span)
}
static INDEX_CACHE: LazyLock<Mutex<Option<(PathBuf, (u64, SystemTime), Arc<Index>)>>> =
    LazyLock::new(|| Mutex::new(None));

struct DownloadProgress {
    since: u64,
    bytes: u64,
}
impl DownloadProgress {
    fn new(now: u64) -> Self {
        Self {
            since: now,
            bytes: 0,
        }
    }
    fn check(&mut self, now: u64, total: u64) -> Result<()> {
        let elapsed = now.saturating_sub(self.since);
        if elapsed >= STALL_WINDOW_MS {
            if total.saturating_sub(self.bytes) < MIN_BULK_BYTES_PER_SEC * elapsed / 1000 {
                return Err(Error::Http("bulk_download_stalled".into()));
            }
            self.since = now;
            self.bytes = total;
        }
        Ok(())
    }
}

struct BulkWriter<'a, T> {
    output: &'a mut dyn Write,
    io: &'a T,
    total: u64,
    progress: DownloadProgress,
}
impl<T: Transport> Write for BulkWriter<'_, T> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.progress
            .check(self.io.now_ms(), self.total + bytes.len() as u64)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        let written = self.output.write(bytes)?;
        self.total += written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.output.flush()
    }
}

fn current_index(cache: &Path, cancel: &AtomicBool) -> Result<Arc<Index>> {
    let state: BulkState = read_json(&cache.join("bulk-state.json"), 4096)?;
    cached_index(cache, &state, cancel, false)
}
fn cached_index(
    cache: &Path,
    state: &BulkState,
    cancel: &AtomicBool,
    rebuild: bool,
) -> Result<Arc<Index>> {
    check_cancel(cancel)?;
    let generation = state.generation.as_deref().ok_or(Error::InvalidMetadata)?;
    uuid::Uuid::parse_str(generation).map_err(|_| Error::InvalidMetadata)?;
    let bulk_path = cache.join(format!("Metadata-{generation}.zip"));
    let index_path = cache.join(format!("index-{generation}.json"));
    let stamp = fs::metadata(&index_path)
        .ok()
        .and_then(|m| Some((m.len(), m.modified().ok()?)));
    {
        let memory = INDEX_CACHE.lock().map_err(|_| Error::Busy)?;
        if let Some((path, cached_stamp, index)) = memory.as_ref() {
            if *path == index_path && stamp.as_ref() == Some(cached_stamp) && bulk_path.is_file() {
                return Ok(index.clone());
            }
        }
    }
    if let Ok(index) = read_json::<Index>(&index_path, MAX_INDEX_BYTES) {
        if index.version == INDEX_VERSION && bulk_path.is_file() {
            let index = Arc::new(index);
            *INDEX_CACHE.lock().map_err(|_| Error::Busy)? = Some((
                index_path.clone(),
                (
                    fs::metadata(&index_path)?.len(),
                    fs::metadata(&index_path)?.modified()?,
                ),
                index.clone(),
            ));
            return Ok(index);
        }
    }
    if !rebuild {
        return Err(Error::InvalidMetadata);
    }
    // A lost/corrupt derived index is rebuilt from the good ZIP, never redownloaded.
    let index = parse_zip(&bulk_path, cancel)?;
    write_json(&index_path, &index)?;
    let index = Arc::new(index);
    *INDEX_CACHE.lock().map_err(|_| Error::Busy)? = Some((
        index_path.clone(),
        (
            fs::metadata(&index_path)?.len(),
            fs::metadata(&index_path)?.modified()?,
        ),
        index.clone(),
    ));
    Ok(index)
}
fn ensure_index(cache: &Path, io: &impl Transport, cancel: &AtomicBool) -> Result<Arc<Index>> {
    ensure_index_mode(cache, io, cancel, false)
}
fn ensure_index_mode(
    cache: &Path,
    io: &impl Transport,
    cancel: &AtomicBool,
    force: bool,
) -> Result<Arc<Index>> {
    fs::create_dir_all(cache)?;
    let lease_dir = cache.join("refresh-lease");
    fs::create_dir_all(&lease_dir)?;
    let _lease = match super::lock::LibraryLease::acquire(&lease_dir) {
        Ok(lease) => lease,
        Err(super::error::LibraryError::LibraryInUse) => return current_index(cache, cancel),
        Err(error) => return Err(error.into()),
    };
    let state_path = cache.join("bulk-state.json");
    // Invalid bookkeeping fails closed rather than bypassing the weekly limit.
    let mut state: BulkState = if state_path.exists() {
        read_json(&state_path, 4096)?
    } else {
        BulkState::default()
    };
    // An index upgrade uses the existing ZIP even when its weekly refresh is due.
    if let Some(generation) = state.generation.as_deref().filter(|_| !force) {
        uuid::Uuid::parse_str(generation).map_err(|_| Error::InvalidMetadata)?;
        let index_path = cache.join(format!("index-{generation}.json"));
        if cache.join(format!("Metadata-{generation}.zip")).is_file()
            && read_json::<Index>(&index_path, MAX_INDEX_BYTES)
                .map_or(true, |index| index.version != INDEX_VERSION)
        {
            return cached_index(cache, &state, cancel, true);
        }
    }
    if !force && within(io.now_ms(), state.downloaded_at, WEEK_MS) {
        return cached_index(cache, &state, cancel, true);
    }
    if within(io.now_ms(), state.last_attempt_at, RETRY_MS) {
        if state.generation.is_none() {
            return Err(Error::Http("bulk_download_cooldown".into()));
        }
        return cached_index(cache, &state, cancel, true);
    }
    // Leftovers of a download the app did not finish (closed mid-way) are removed before retrying.
    if let Ok(entries) = fs::read_dir(cache) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(".tmp") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    if let Ok(entries) = fs::read_dir(cache) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let generation = name
                .strip_prefix("Metadata-")
                .and_then(|s| s.strip_suffix(".zip"))
                .or_else(|| {
                    name.strip_prefix("index-")
                        .and_then(|s| s.strip_suffix(".json"))
                });
            if generation.is_some_and(|g| {
                uuid::Uuid::parse_str(g).is_ok() && Some(g) != state.generation.as_deref()
            }) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    state.last_attempt_at = Some(io.now_ms());
    write_json(&state_path, &state)?; // A failed attempt pauses retries for RETRY_MS.
    let previous = state.generation.clone();
    let attempt = (|| {
        let mut temp = tempfile::NamedTempFile::new_in(cache)?;
        let mut output = BulkWriter {
            output: &mut temp,
            io,
            total: 0,
            progress: DownloadProgress::new(io.now_ms()),
        };
        io.download(BULK_URL, MAX_BULK_BYTES, &mut output, cancel)?;
        temp.as_file().sync_all()?;
        let index = parse_zip(temp.path(), cancel)?;
        check_cancel(cancel)?;
        let generation = uuid::Uuid::new_v4().to_string();
        let zip_path = cache.join(format!("Metadata-{generation}.zip"));
        let index_path = cache.join(format!("index-{generation}.json"));
        // Promote by switching a tiny manifest only after both files are complete.
        temp.persist(&zip_path).map_err(|e| e.error)?;
        if let Err(error) = write_json(&index_path, &index) {
            let _ = fs::remove_file(zip_path);
            return Err(error);
        }
        state.generation = Some(generation);
        state.downloaded_at = Some(io.now_ms());
        if let Err(error) = write_json(&state_path, &state) {
            let _ = fs::remove_file(zip_path);
            let _ = fs::remove_file(index_path);
            return Err(error);
        }
        let index = Arc::new(index);
        *INDEX_CACHE.lock().map_err(|_| Error::Busy)? = Some((
            index_path.clone(),
            (
                fs::metadata(&index_path)?.len(),
                fs::metadata(&index_path)?.modified()?,
            ),
            index.clone(),
        ));
        Ok(index)
    })();
    match attempt {
        Ok(index) => {
            // Readers may have captured the previous manifest. Keep that generation until
            // the next refresh; the refresh lease excludes competing cleanup/downloads.
            Ok(index)
        }
        Err(Error::Cancelled) => Err(Error::Cancelled),
        Err(error) => {
            // A failed refresh leaves the previous good cache usable, including offline.
            state.generation = previous;
            cached_index(cache, &state, cancel, true).or(Err(error))
        }
    }
}

pub fn refresh_due(cache: &Path, now: u64) -> bool {
    let state: BulkState = read_json(&cache.join("bulk-state.json"), 4096).unwrap_or_default();
    let needs_index = state.generation.as_ref().is_some_and(|g| {
        let path = cache.join(format!("index-{g}.json"));
        // Read only the current index header, not the game array, on the scheduler thread.
        File::open(path).ok().and_then(|mut file| {
            let mut header = [0; 64];
            let n = file.read(&mut header).ok()?;
            Some(
                String::from_utf8_lossy(&header[..n])
                    .contains(&format!("\"version\":{INDEX_VERSION},")),
            )
        }) != Some(true)
    });
    needs_index
        || (!within(now, state.downloaded_at, WEEK_MS)
            && !within(now, state.last_attempt_at, RETRY_MS))
}
pub(crate) fn refresh_now(cache: &Path, cancel: &AtomicBool) -> Result<u64> {
    let before: BulkState = read_json(&cache.join("bulk-state.json"), 4096).unwrap_or_default();
    let index = ensure_index_mode(cache, &Http::default(), cancel, true)?;
    let after: BulkState = read_json(&cache.join("bulk-state.json"), 4096)?;
    if before.downloaded_at == after.downloaded_at {
        return Err(Error::Http("bulk_download_cooldown_or_failed".into()));
    }
    Ok(index.games.len() as u64)
}
pub(crate) fn last_bulk_download(cache: &Path) -> Option<u64> {
    read_json::<BulkState>(&cache.join("bulk-state.json"), 4096)
        .ok()?
        .downloaded_at
}
pub fn refresh(cache: &Path, cancel: &AtomicBool) -> Result<()> {
    ensure_index(cache, &Http::default(), cancel).map(|_| ())
}

/// Stream one record at a time, keeping only the fields needed for spine lookup.
fn scan_xml(
    input: impl BufRead,
    record: &str,
    cancel: &AtomicBool,
    mut visit: impl FnMut(HashMap<String, String>) -> Result<()>,
) -> Result<()> {
    let mut reader = Reader::from_reader(input);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut fields = HashMap::new();
    let mut field: Option<String> = None;
    let mut in_record = false;
    let mut saw_root = false;
    let mut closed_root = false;
    let mut events = 0usize;
    loop {
        events += 1;
        if events % 1024 == 0 {
            check_cancel(cancel)?;
        }
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|_| Error::InvalidMetadata)?;
        match event {
            Event::Start(e) => {
                depth += 1;
                if depth == 1 {
                    if e.name().as_ref() != "LaunchBox" || saw_root {
                        return Err(Error::InvalidMetadata);
                    }
                    saw_root = true;
                }
                if depth == 2 && e.name().as_ref() == record {
                    in_record = true;
                    fields.clear();
                }
                if in_record && depth == 3 {
                    let name = e.name().as_ref().to_owned();
                    field = matches!(
                        name.as_str(),
                        "DatabaseID"
                            | "Name"
                            | "Platform"
                            | "ReleaseDate"
                            | "SteamAppId"
                            | "AlternateName"
                            | "Type"
                            | "FileName"
                            | "Region"
                    )
                    .then_some(name);
                }
            }
            Event::Text(e) if in_record && depth == 3 => {
                if let Some(name) = &field {
                    fields
                        .entry(name.clone())
                        .or_insert_with(String::new)
                        .push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0));
                }
            }
            Event::CData(e) if in_record && depth == 3 => {
                if let Some(name) = &field {
                    fields
                        .entry(name.clone())
                        .or_insert_with(String::new)
                        .push_str(&e.xml_content(quick_xml::XmlVersion::Implicit1_0));
                }
            }
            Event::GeneralRef(e) if in_record && depth == 3 => {
                if let Some(name) = &field {
                    let value = match e.resolve_char_ref().map_err(|_| Error::InvalidMetadata)? {
                        Some(c) => c.to_string(),
                        None => match e.as_ref() {
                            "amp" => "&",
                            "lt" => "<",
                            "gt" => ">",
                            "quot" => "\"",
                            "apos" => "'",
                            _ => return Err(Error::InvalidMetadata),
                        }
                        .into(),
                    };
                    fields
                        .entry(name.clone())
                        .or_insert_with(String::new)
                        .push_str(&value);
                }
            }
            Event::End(_) => {
                if in_record && depth == 3 {
                    field = None;
                }
                if in_record && depth == 2 {
                    visit(std::mem::take(&mut fields))?;
                    in_record = false;
                }
                if depth == 1 {
                    closed_root = true;
                }
                depth = depth.checked_sub(1).ok_or(Error::InvalidMetadata)?;
            }
            Event::DocType(_) => return Err(Error::InvalidMetadata),
            Event::Eof => break,
            _ => {}
        }
        if buf.len() > 1024 * 1024 || fields.values().any(|s| s.len() > 64 * 1024) {
            return Err(Error::InvalidMetadata);
        }
        buf.clear();
    }
    check_cancel(cancel)?;
    if !saw_root || !closed_root || depth != 0 {
        return Err(Error::InvalidMetadata);
    }
    Ok(())
}
fn valid_filename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && !name.contains("..")
        && matches!(
            name.rsplit('.')
                .next()
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("jpg" | "jpeg" | "png" | "webp")
        )
}
fn parse_zip(path: &Path, cancel: &AtomicBool) -> Result<Index> {
    let mut archive =
        zip::ZipArchive::new(File::open(path)?).map_err(|_| Error::InvalidMetadata)?;
    let mut images: HashMap<String, Vec<SpineImage>> = HashMap::new();
    {
        let xml = archive
            .by_name("Metadata.xml")
            .map_err(|_| Error::InvalidMetadata)?;
        if xml.size() > MAX_XML_BYTES {
            return Err(Error::InvalidMetadata);
        }
        scan_xml(
            BufReader::new(xml.take(MAX_XML_BYTES + 1)),
            "GameImage",
            cancel,
            |fields| {
                if fields.get("Type").map(|s| s.trim()) == Some("Box - Spine") {
                    let id = fields
                        .get("DatabaseID")
                        .ok_or(Error::InvalidMetadata)?
                        .trim();
                    let file_name = fields.get("FileName").ok_or(Error::InvalidMetadata)?.trim();
                    if !id.bytes().all(|b| b.is_ascii_digit())
                        || id.is_empty()
                        || !valid_filename(file_name)
                    {
                        return Err(Error::InvalidMetadata);
                    }
                    images.entry(id.into()).or_default().push(SpineImage {
                        file_name: file_name.into(),
                        region: fields
                            .get("Region")
                            .map(|s| s.trim().to_owned())
                            .unwrap_or_default(),
                    });
                    if images.len() > 250_000 {
                        return Err(Error::InvalidMetadata);
                    }
                }
                Ok(())
            },
        )?;
    }
    let mut alternate_names: HashMap<String, Vec<String>> = HashMap::new();
    {
        let xml = archive
            .by_name("Metadata.xml")
            .map_err(|_| Error::InvalidMetadata)?;
        scan_xml(
            BufReader::new(xml.take(MAX_XML_BYTES + 1)),
            "GameAlternateName",
            cancel,
            |fields| {
                if let (Some(id), Some(name)) =
                    (fields.get("DatabaseID"), fields.get("AlternateName"))
                {
                    let name = normalise_title(name, false);
                    if !name.is_empty() {
                        let names = alternate_names.entry(id.trim().into()).or_default();
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                    if alternate_names.len() > 250_000 {
                        return Err(Error::InvalidMetadata);
                    }
                }
                Ok(())
            },
        )?;
    }
    let mut games = Vec::new();
    {
        let xml = archive
            .by_name("Metadata.xml")
            .map_err(|_| Error::InvalidMetadata)?;
        scan_xml(
            BufReader::new(xml.take(MAX_XML_BYTES + 1)),
            "Game",
            cancel,
            |fields| {
                if let Some(id) = fields.get("DatabaseID").map(|s| s.trim()) {
                    let title = fields.get("Name").ok_or(Error::InvalidMetadata)?.trim();
                    let platform = fields.get("Platform").ok_or(Error::InvalidMetadata)?.trim();
                    if id.is_empty()
                        || !id.bytes().all(|b| b.is_ascii_digit())
                        || title.is_empty()
                        || platform.is_empty()
                    {
                        return Err(Error::InvalidMetadata);
                    }
                    // Identity sources (notably Windows Steam IDs) may have no spine.
                    games.push(IndexedGame {
                        database_id: id.into(),
                        title: title.into(),
                        platform: platform.into(),
                        release_date: fields
                            .get("ReleaseDate")
                            .and_then(|s| s.trim().get(..10))
                            .and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                            .map(|d| {
                                d.and_hms_opt(0, 0, 0)
                                    .unwrap()
                                    .and_utc()
                                    .timestamp()
                                    .div_euclid(86400)
                            }),
                        steam_app_id: fields
                            .get("SteamAppId")
                            .map(|s| s.trim())
                            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                            .map(Into::into),
                        alternate_names: alternate_names.remove(id).unwrap_or_default(),
                        images: images.remove(id).unwrap_or_default(),
                    });
                    if games.len() > 250_000 {
                        return Err(Error::InvalidMetadata);
                    }
                }
                Ok(())
            },
        )?;
    }
    Ok(Index {
        version: INDEX_VERSION,
        games,
    })
}

fn roman_number(word: &str) -> Option<u16> {
    static ROMAN: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^m{0,3}(cm|cd|d?c{0,3})(xc|xl|l?x{0,3})(ix|iv|v?i{0,3})$").unwrap()
    });
    if word.is_empty() || !ROMAN.is_match(word) {
        return None;
    }
    let mut total = 0i32;
    let mut previous = 0;
    for c in word.chars().rev() {
        let value = match c {
            'i' => 1,
            'v' => 5,
            'x' => 10,
            'l' => 50,
            'c' => 100,
            'd' => 500,
            'm' => 1000,
            _ => return None,
        };
        total += if value < previous { -value } else { value };
        previous = value;
    }
    Some(total as u16)
}
fn normalise_title(title: &str, strip_subtitle: bool) -> String {
    let title = if strip_subtitle {
        title.split([':', '：']).next().unwrap_or(title)
    } else {
        title
    };
    let words = title
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '™' | '®' | '\'' | '’'))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>();
    words
        .split_whitespace()
        .map(|word| {
            roman_number(word)
                .map(|n| n.to_string())
                .unwrap_or_else(|| word.into())
        })
        .collect()
}

#[cfg(test)]
#[path = "launchbox_tests.rs"]
mod tests;
