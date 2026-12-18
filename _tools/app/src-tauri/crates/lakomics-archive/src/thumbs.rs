use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Condvar, Mutex, OnceLock},
};

use image::codecs::jpeg::JpegEncoder;

use super::{
    actions::resolve_safe_path,
    store::{archive_thumbs_dir, open_archive_db, update_item_probe},
};

const THUMB_MAX_EDGE: u32 = 400;
const MAX_CONCURRENT_IMAGE_THUMBS: usize = 6;
const MAX_CONCURRENT_VIDEO_THUMBS: usize = 6;

pub struct VideoThumbOutput {
    pub bytes: Vec<u8>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
}

struct ThumbGate {
    active: Mutex<usize>,
    ready: Condvar,
    limit: usize,
}

struct ThumbPermit(&'static ThumbGate);

impl Drop for ThumbPermit {
    fn drop(&mut self) {
        let mut active = self.0.active.lock().unwrap_or_else(|e| e.into_inner());
        *active = active.saturating_sub(1);
        self.0.ready.notify_one();
    }
}

fn acquire_thumb_permit(is_video: bool) -> ThumbPermit {
    static IMAGE_GATE: OnceLock<ThumbGate> = OnceLock::new();
    static VIDEO_GATE: OnceLock<ThumbGate> = OnceLock::new();
    let gate = if is_video {
        VIDEO_GATE.get_or_init(|| ThumbGate {
            active: Mutex::new(0),
            ready: Condvar::new(),
            limit: std::thread::available_parallelism()
                .map_or(3, |n| (n.get() / 2).clamp(1, MAX_CONCURRENT_VIDEO_THUMBS)),
        })
    } else {
        IMAGE_GATE.get_or_init(|| ThumbGate {
            active: Mutex::new(0),
            ready: Condvar::new(),
            limit: MAX_CONCURRENT_IMAGE_THUMBS,
        })
    };
    let mut active = gate.active.lock().unwrap_or_else(|e| e.into_inner());
    while *active >= gate.limit {
        active = gate.ready.wait(active).unwrap_or_else(|e| e.into_inner());
    }
    *active += 1;
    ThumbPermit(gate)
}

fn read_cached_thumb(thumbs_dir: &Path, item_id: &str) -> Option<Vec<u8>> {
    for ext in ["jpg", "webp"] {
        let candidate = thumbs_dir.join(format!("{item_id}.{ext}"));
        if let Ok(bytes) = fs::read(&candidate) {
            if !bytes.is_empty() {
                return Some(bytes);
            }
        }
    }
    None
}

pub fn load_or_generate_thumbnail<F>(
    library_root: &Path,
    item_id: &str,
    video_thumb: F,
) -> Result<Vec<u8>, String>
where
    F: FnOnce(&Path, &str, Option<i64>) -> Result<VideoThumbOutput, String>,
{
    if item_id.is_empty()
        || item_id.contains('/')
        || item_id.contains('\\')
        || item_id.contains("..")
    {
        return Err("invalid_item_id".into());
    }
    let thumbs_dir = archive_thumbs_dir(library_root);
    if let Some(bytes) = read_cached_thumb(&thumbs_dir, item_id) {
        return Ok(bytes);
    }

    let conn = open_archive_db(library_root)?;
    let row: Option<(String, String, String, String, Option<i64>)> = conn
        .query_row(
            "SELECT r.root_path, i.rel_path, i.media_kind, i.extension, i.duration_ms
             FROM archive_items i
             JOIN archive_roots r ON r.id = i.root_id
             WHERE i.id = ?1 AND i.missing_since IS NULL",
            [item_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .ok();
    drop(conn);

    let (root_path, rel_path, media_kind, extension, existing_duration) =
        row.ok_or_else(|| "not_found".to_string())?;
    let abs_path = resolve_safe_path(Path::new(&root_path), &rel_path)?;
    let is_video = media_kind == "video";

    let _permit = acquire_thumb_permit(is_video);
    if let Some(bytes) = read_cached_thumb(&thumbs_dir, item_id) {
        return Ok(bytes);
    }

    let (thumb_bytes, probed_w, probed_h, probed_dur) = if is_video {
        let out = video_thumb(&abs_path, &extension, existing_duration)?;
        (out.bytes, out.width, out.height, out.duration_ms)
    } else {
        generate_image_thumb(&abs_path)?
    };

    if probed_w.is_some() || probed_h.is_some() || probed_dur.is_some() {
        if let Ok(conn) = open_archive_db(library_root) {
            let _ = update_item_probe(&conn, item_id, probed_w, probed_h, probed_dur);
        }
    }

    let ext = if thumb_bytes.starts_with(b"RIFF") {
        "webp"
    } else {
        "jpg"
    };
    let cache_path = thumbs_dir.join(format!("{item_id}.{ext}"));
    let _ = fs::create_dir_all(&thumbs_dir);
    let tmp = thumbs_dir.join(format!(".{item_id}.{}.tmp", uuid::Uuid::new_v4()));
    if fs::write(&tmp, &thumb_bytes).is_ok() {
        if fs::rename(&tmp, &cache_path).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }

    Ok(thumb_bytes)
}

fn generate_image_thumb(
    path: &Path,
) -> Result<(Vec<u8>, Option<i64>, Option<i64>, Option<i64>), String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    let orig_w = img.width() as i64;
    let orig_h = img.height() as i64;
    let resized = if img.width().max(img.height()) > THUMB_MAX_EDGE {
        img.thumbnail(THUMB_MAX_EDGE, THUMB_MAX_EDGE)
    } else {
        img
    };
    let rgb = resized.to_rgb8();
    let mut out = Vec::with_capacity(24 * 1024);
    let mut encoder = JpegEncoder::new_with_quality(&mut out, 82);
    encoder
        .encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())?;
    Ok((out, Some(orig_w), Some(orig_h), None))
}

#[allow(dead_code)]
pub fn remove_cached_thumb(library_root: &Path, item_id: &str) {
    let dir = archive_thumbs_dir(library_root);
    for ext in ["jpg", "webp"] {
        let p: PathBuf = dir.join(format!("{item_id}.{ext}"));
        let _ = fs::remove_file(p);
    }
}
