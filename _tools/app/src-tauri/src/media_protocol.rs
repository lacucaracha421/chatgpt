use std::{
    collections::{HashMap, VecDeque},
    io::Read,
    sync::{Mutex, OnceLock},
    time::Duration,
};

use tauri::http::{
    header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_TYPE},
    Response, StatusCode,
};

use crate::library::{
    igdb::{IgdbClient, IgdbImageSize},
    tmdb::{TmdbClient, TmdbImageSize},
    MAX_WORK_ARTWORK_BYTES,
};


const PREVIEW_CACHE_CONTROL: &str = "private, max-age=86400";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum PreviewVariant {
    IgdbCover,
    TmdbPoster,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct PreviewCacheKey {
    variant: PreviewVariant,
    image_path: String,
}

impl PreviewCacheKey {
    fn new(variant: PreviewVariant, image_path: &str) -> Self {
        Self {
            variant,
            image_path: image_path.to_owned(),
        }
    }
}

struct PreviewCacheEntry {
    bytes: Vec<u8>,
    content_type: String,
}

struct PreviewCache {
    entries: HashMap<PreviewCacheKey, PreviewCacheEntry>,
    lru: VecDeque<PreviewCacheKey>,
    total_bytes: usize,
    max_bytes: usize,
}

impl PreviewCache {
    fn new(max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            lru: VecDeque::new(),
            total_bytes: 0,
            max_bytes,
        }
    }

    fn get(&mut self, key: &PreviewCacheKey) -> Option<Response<Vec<u8>>> {
        let (bytes, content_type) = {
            let entry = self.entries.get(key)?;
            (entry.bytes.clone(), entry.content_type.clone())
        };
        self.touch(key);
        Some(preview_response(bytes, &content_type))
    }

    fn insert(&mut self, key: PreviewCacheKey, response: &Response<Vec<u8>>) {
        if response.status() != StatusCode::OK {
            return;
        }
        let Some(content_type) = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
        else {
            return;
        };
        let bytes = response.body().clone();

        self.remove(&key);
        if bytes.len() > self.max_bytes {
            return;
        }
        while bytes.len() > self.max_bytes.saturating_sub(self.total_bytes) {
            let Some(oldest) = self.lru.pop_front() else {
                break;
            };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.total_bytes -= entry.bytes.len();
            }
        }

        self.total_bytes += bytes.len();
        self.lru.push_back(key.clone());
        self.entries.insert(
            key,
            PreviewCacheEntry {
                bytes,
                content_type,
            },
        );
    }

    fn remove(&mut self, key: &PreviewCacheKey) {
        if let Some(entry) = self.entries.remove(key) {
            self.total_bytes -= entry.bytes.len();
        }
        if let Some(position) = self.lru.iter().position(|candidate| candidate == key) {
            self.lru.remove(position);
        }
    }

    fn touch(&mut self, key: &PreviewCacheKey) {
        if let Some(position) = self.lru.iter().position(|candidate| candidate == key) {
            self.lru.remove(position);
        }
        self.lru.push_back(key.clone());
    }
}

static PREVIEW_CACHE: OnceLock<Mutex<PreviewCache>> = OnceLock::new();

fn preview_cache() -> &'static Mutex<PreviewCache> {
    PREVIEW_CACHE.get_or_init(|| Mutex::new(PreviewCache::new(crate::performance::budgets().preview_cache_bytes)))
}

fn cached_preview(
    key: PreviewCacheKey,
    fetch: impl FnOnce() -> Response<Vec<u8>>,
) -> Response<Vec<u8>> {
    cached_preview_from(preview_cache(), key, fetch)
}

fn cached_preview_from(
    cache: &Mutex<PreviewCache>,
    key: PreviewCacheKey,
    fetch: impl FnOnce() -> Response<Vec<u8>>,
) -> Response<Vec<u8>> {
    if let Ok(mut cache) = cache.lock() {
        if let Some(response) = cache.get(&key) {
            return response;
        }
    }

    let response = fetch();
    if response.status() == StatusCode::OK {
        if let Ok(mut cache) = cache.lock() {
            cache.insert(key, &response);
        }
    }
    response
}

fn preview_response(bytes: Vec<u8>, content_type: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::OK)
        .header(CONTENT_TYPE, content_type)
        .header(CACHE_CONTROL, PREVIEW_CACHE_CONTROL)
        .header(CONTENT_LENGTH, bytes.len().to_string())
        .body(bytes)
        .expect("preview image response is valid")
}

/// Native calendar covers share the desktop protocol's validated CDN paths and preview cache.
pub(crate) fn release_cover(provider: &str, key: &str) -> Option<Vec<u8>> {
    let response = match provider {
        "igdb" => igdb_image_response(key),
        "tmdb" | "tmdb_tv" => tmdb_image_response(key),
        _ => return None,
    };
    response.status().is_success().then(|| response.into_body())
}

fn igdb_image_response(image_id: &str) -> Response<Vec<u8>> {
    let Ok(url) = IgdbClient::image_url(image_id, IgdbImageSize::CoverBig) else {
        return empty_response(StatusCode::BAD_REQUEST);
    };
    cached_preview(PreviewCacheKey::new(PreviewVariant::IgdbCover, image_id), || {
        let response = igdb_image_agent().get(&url).call();
        let mut response = match response {
            Ok(response) => response,
            Err(ureq::Error::StatusCode(404)) => return empty_response(StatusCode::NOT_FOUND),
            Err(ureq::Error::StatusCode(429)) => {
                return empty_response(StatusCode::TOO_MANY_REQUESTS);
            }
            Err(_) => return empty_response(StatusCode::BAD_GATEWAY),
        };
        let mut bytes = Vec::new();
        if response
            .body_mut()
            .as_reader()
            .take((MAX_WORK_ARTWORK_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() > MAX_WORK_ARTWORK_BYTES
        {
            return empty_response(StatusCode::BAD_GATEWAY);
        }
        preview_response(bytes, "image/jpeg")
    })
}

fn igdb_image_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .into()
    })
}

fn tmdb_image_response(file_path: &str) -> Response<Vec<u8>> {
    let Ok(url) = TmdbClient::image_url(file_path, TmdbImageSize::W342) else {
        return empty_response(StatusCode::BAD_REQUEST);
    };
    let content_type = tmdb_image_mime(file_path);
    cached_preview(PreviewCacheKey::new(PreviewVariant::TmdbPoster, file_path), || {
        let response = tmdb_image_agent().get(&url).call();
        let mut response = match response {
            Ok(response) => response,
            Err(ureq::Error::StatusCode(404)) => return empty_response(StatusCode::NOT_FOUND),
            Err(ureq::Error::StatusCode(429)) => {
                return empty_response(StatusCode::TOO_MANY_REQUESTS);
            }
            Err(_) => return empty_response(StatusCode::BAD_GATEWAY),
        };
        let mut bytes = Vec::new();
        if response
            .body_mut()
            .as_reader()
            .take((MAX_WORK_ARTWORK_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() > MAX_WORK_ARTWORK_BYTES
        {
            return empty_response(StatusCode::BAD_GATEWAY);
        }
        preview_response(bytes, content_type)
    })
}

fn tmdb_image_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .into()
    })
}

fn tmdb_image_mime(file_path: &str) -> &'static str {
    match file_path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    }
}


fn empty_response(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .body(Vec::new())
        .expect("static empty response is valid")
}

#[cfg(test)]
#[path = "media_protocol_tests.rs"]
mod tests;
