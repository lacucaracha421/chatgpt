use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use super::{
    actions::resolve_safe_path,
    store::{open_archive_db, update_item_probe},
};

const MAX_PROBE_BATCH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveItemProbe {
    pub id: String,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoProbeMeta {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
}

/// Pure-Rust zero-spawn duration & dimension reader for ISO BMFF videos (`.mp4`, `.m4v`, `.mov`).
/// Seeks across top-level boxes (skipping `mdat`) and reads `moov/mvhd` + `moov/trak/tkhd` in
/// under a millisecond. Returns `None` on fragmented/unusual/non-MP4 files so callers can fall
/// back to `ffprobe`.
pub fn fast_probe_mp4(path: &Path) -> Option<VideoProbeMeta> {
    let mut file = File::open(path).ok()?;
    let file_len = file.metadata().ok()?.len();
    if file_len < 16 {
        return None;
    }

    let mut pos = 0u64;
    for _ in 0..128 {
        if pos + 8 > file_len {
            break;
        }
        let (box_type, payload_start, box_end) = read_box_header(&mut file, pos, file_len)?;
        if box_type == *b"moov" {
            return parse_moov(&mut file, payload_start, box_end);
        }
        if box_end <= pos {
            break;
        }
        pos = box_end;
    }
    None
}

fn read_box_header(file: &mut File, pos: u64, limit: u64) -> Option<([u8; 4], u64, u64)> {
    if pos + 8 > limit {
        return None;
    }
    file.seek(SeekFrom::Start(pos)).ok()?;
    let mut header = [0u8; 8];
    file.read_exact(&mut header).ok()?;
    let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as u64;
    let box_type = [header[4], header[5], header[6], header[7]];
    let (header_len, box_end) = match size32 {
        0 => (8u64, limit),
        1 => {
            if pos + 16 > limit {
                return None;
            }
            let mut ext = [0u8; 8];
            file.read_exact(&mut ext).ok()?;
            let size64 = u64::from_be_bytes(ext);
            if size64 < 16 {
                return None;
            }
            (16u64, pos.checked_add(size64)?)
        }
        n if n >= 8 => (8u64, pos.checked_add(n)?),
        _ => return None,
    };
    if box_end > limit || pos + header_len > box_end {
        return None;
    }
    Some((box_type, pos + header_len, box_end))
}

fn parse_moov(file: &mut File, start: u64, end: u64) -> Option<VideoProbeMeta> {
    let mut duration_ms: Option<i64> = None;
    let mut dims: Option<(i64, i64)> = None;
    let mut pos = start;

    for _ in 0..128 {
        if pos + 8 > end {
            break;
        }
        let Some((box_type, payload_start, box_end)) = read_box_header(file, pos, end) else {
            break;
        };
        if box_type == *b"mvhd" && duration_ms.is_none() {
            duration_ms = parse_mvhd(file, payload_start, box_end);
        } else if box_type == *b"trak" && dims.is_none() {
            dims = parse_trak_dims(file, payload_start, box_end);
        }
        if duration_ms.is_some() && dims.is_some() {
            break;
        }
        if box_end <= pos {
            break;
        }
        pos = box_end;
    }

    let dur = duration_ms.filter(|&d| d > 0)?;
    Some(VideoProbeMeta {
        width: dims.map(|(w, _)| w),
        height: dims.map(|(_, h)| h),
        duration_ms: Some(dur),
    })
}

fn parse_mvhd(file: &mut File, start: u64, end: u64) -> Option<i64> {
    let len = (end - start).min(36) as usize;
    if len < 20 {
        return None;
    }
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = [0u8; 36];
    file.read_exact(&mut buf[..len]).ok()?;
    let (timescale, duration) = match buf[0] {
        0 => {
            let ts = u32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]) as u64;
            let dur = u32::from_be_bytes([buf[16], buf[17], buf[18], buf[19]]) as u64;
            if dur == u32::MAX as u64 {
                return None;
            }
            (ts, dur)
        }
        1 if len >= 32 => {
            let ts = u32::from_be_bytes([buf[20], buf[21], buf[22], buf[23]]) as u64;
            let dur = u64::from_be_bytes([
                buf[24], buf[25], buf[26], buf[27], buf[28], buf[29], buf[30], buf[31],
            ]);
            if dur == u64::MAX {
                return None;
            }
            (ts, dur)
        }
        _ => return None,
    };
    if timescale == 0 || duration == 0 {
        return None;
    }
    let ms = ((duration as u128) * 1_000) / (timescale as u128);
    i64::try_from(ms).ok().filter(|&v| v > 0)
}

fn parse_trak_dims(file: &mut File, start: u64, end: u64) -> Option<(i64, i64)> {
    let mut pos = start;
    for _ in 0..64 {
        if pos + 8 > end {
            break;
        }
        let Some((box_type, payload_start, box_end)) = read_box_header(file, pos, end) else {
            break;
        };
        if box_type == *b"tkhd" {
            return parse_tkhd(file, payload_start, box_end);
        }
        if box_end <= pos {
            break;
        }
        pos = box_end;
    }
    None
}

fn parse_tkhd(file: &mut File, start: u64, end: u64) -> Option<(i64, i64)> {
    let len = (end - start).min(96) as usize;
    if len < 84 {
        return None;
    }
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = [0u8; 96];
    file.read_exact(&mut buf[..len]).ok()?;
    let (matrix_off, dims_off) = match buf[0] {
        0 => (40usize, 76usize),
        1 if len >= 96 => (52usize, 88usize),
        _ => return None,
    };
    let raw_w = u32::from_be_bytes([
        buf[dims_off],
        buf[dims_off + 1],
        buf[dims_off + 2],
        buf[dims_off + 3],
    ]) >> 16;
    let raw_h = u32::from_be_bytes([
        buf[dims_off + 4],
        buf[dims_off + 5],
        buf[dims_off + 6],
        buf[dims_off + 7],
    ]) >> 16;
    if raw_w == 0 || raw_h == 0 {
        return None;
    }
    let a = i32::from_be_bytes([
        buf[matrix_off],
        buf[matrix_off + 1],
        buf[matrix_off + 2],
        buf[matrix_off + 3],
    ]);
    let b = i32::from_be_bytes([
        buf[matrix_off + 4],
        buf[matrix_off + 5],
        buf[matrix_off + 6],
        buf[matrix_off + 7],
    ]);
    let c = i32::from_be_bytes([
        buf[matrix_off + 12],
        buf[matrix_off + 13],
        buf[matrix_off + 14],
        buf[matrix_off + 15],
    ]);
    let d = i32::from_be_bytes([
        buf[matrix_off + 16],
        buf[matrix_off + 17],
        buf[matrix_off + 18],
        buf[matrix_off + 19],
    ]);
    let rotated = a == 0 && d == 0 && b != 0 && c != 0;
    let (w, h) = if rotated {
        (raw_h as i64, raw_w as i64)
    } else {
        (raw_w as i64, raw_h as i64)
    };
    Some((w, h))
}

struct PendingProbeRow {
    id: String,
    root_path: String,
    rel_path: String,
    extension: String,
    width: Option<i64>,
    height: Option<i64>,
    duration_ms: Option<i64>,
}

pub fn probe_video_items<F>(
    library_root: &Path,
    item_ids: &[String],
    fallback_probe: F,
) -> Result<Vec<ArchiveItemProbe>, String>
where
    F: Fn(&Path, &str) -> Option<VideoProbeMeta>,
{
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut rows = Vec::new();
    {
        let conn = open_archive_db(library_root)?;
        let mut stmt = conn
            .prepare(
                "SELECT i.id, r.root_path, i.rel_path, i.extension, i.width, i.height, i.duration_ms
                 FROM archive_items i
                 JOIN archive_roots r ON r.id = i.root_id
                 WHERE i.id = ?1 AND i.media_kind = 'video' AND i.missing_since IS NULL",
            )
            .map_err(|e| e.to_string())?;
        for id in item_ids.iter().take(MAX_PROBE_BATCH) {
            if let Some(row) = stmt
                .query_row([id], |r| {
                    Ok(PendingProbeRow {
                        id: r.get(0)?,
                        root_path: r.get(1)?,
                        rel_path: r.get(2)?,
                        extension: r.get(3)?,
                        width: r.get(4)?,
                        height: r.get(5)?,
                        duration_ms: r.get(6)?,
                    })
                })
                .optional()
                .map_err(|e| e.to_string())?
            {
                rows.push(row);
            }
        }
    }

    let mut results = Vec::new();
    let mut updates: Vec<ArchiveItemProbe> = Vec::new();

    for row in rows {
        if row.duration_ms.unwrap_or(0) > 0 {
            results.push(ArchiveItemProbe {
                id: row.id,
                width: row.width,
                height: row.height,
                duration_ms: row.duration_ms,
            });
            continue;
        }
        let Ok(abs_path) = resolve_safe_path(Path::new(&row.root_path), &row.rel_path) else {
            continue;
        };
        let meta = if matches!(row.extension.as_str(), "mp4" | "m4v" | "mov") {
            fast_probe_mp4(&abs_path).or_else(|| fallback_probe(&abs_path, &row.extension))
        } else {
            fallback_probe(&abs_path, &row.extension)
        };
        if let Some(m) = meta {
            if m.duration_ms.unwrap_or(0) > 0 || m.width.is_some() || m.height.is_some() {
                let probed = ArchiveItemProbe {
                    id: row.id,
                    width: m.width.or(row.width),
                    height: m.height.or(row.height),
                    duration_ms: m.duration_ms.filter(|&d| d > 0).or(row.duration_ms),
                };
                updates.push(probed.clone());
                results.push(probed);
            }
        }
    }

    if !updates.is_empty() {
        let mut conn = open_archive_db(library_root)?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for item in &updates {
            update_item_probe(&tx, &item.id, item.width, item.height, item.duration_ms)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn box_bytes(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(size as usize);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        out
    }

    fn build_synthetic_mp4(version: u8, timescale: u32, duration: u64, w: u32, h: u32, rotated: bool) -> Vec<u8> {
        let mut mvhd = vec![0u8; if version == 0 { 24 } else { 36 }];
        mvhd[0] = version;
        if version == 0 {
            mvhd[12..16].copy_from_slice(&timescale.to_be_bytes());
            mvhd[16..20].copy_from_slice(&(duration as u32).to_be_bytes());
        } else {
            mvhd[20..24].copy_from_slice(&timescale.to_be_bytes());
            mvhd[24..32].copy_from_slice(&duration.to_be_bytes());
        }
        let mut tkhd = vec![0u8; 84];
        tkhd[0] = 0;
        if rotated {
            // 90 deg rotation matrix: [0, 1<<16, 0, -(1<<16), 0, 0, ...]
            tkhd[44..48].copy_from_slice(&(1i32 << 16).to_be_bytes());
            tkhd[52..56].copy_from_slice(&(-(1i32 << 16)).to_be_bytes());
        } else {
            tkhd[40..44].copy_from_slice(&(1i32 << 16).to_be_bytes());
            tkhd[56..60].copy_from_slice(&(1i32 << 16).to_be_bytes());
        }
        tkhd[76..80].copy_from_slice(&(w << 16).to_be_bytes());
        tkhd[80..84].copy_from_slice(&(h << 16).to_be_bytes());

        let mut moov_payload = Vec::new();
        moov_payload.extend_from_slice(&box_bytes(b"mvhd", &mvhd));
        moov_payload.extend_from_slice(&box_bytes(b"trak", &box_bytes(b"tkhd", &tkhd)));

        let mut file = Vec::new();
        file.extend_from_slice(&box_bytes(b"ftyp", b"isom\0\0\x02\0"));
        file.extend_from_slice(&box_bytes(b"mdat", &[0u8; 128]));
        file.extend_from_slice(&box_bytes(b"moov", &moov_payload));
        file
    }

    #[test]
    fn fast_probes_mp4_v0_v1_and_rotation() {
        let dir = tempfile::tempdir().unwrap();

        let p0 = dir.path().join("v0.mp4");
        fs::write(&p0, build_synthetic_mp4(0, 1_000, 320_500, 1920, 1080, false)).unwrap();
        let m0 = fast_probe_mp4(&p0).unwrap();
        assert_eq!(m0.duration_ms, Some(320_500));
        assert_eq!(m0.width, Some(1920));
        assert_eq!(m0.height, Some(1080));

        let p1 = dir.path().join("v1_portrait.mp4");
        fs::write(&p1, build_synthetic_mp4(1, 90_000, 90_000 * 95, 1920, 1080, true)).unwrap();
        let m1 = fast_probe_mp4(&p1).unwrap();
        assert_eq!(m1.duration_ms, Some(95_000));
        assert_eq!(m1.width, Some(1080));
        assert_eq!(m1.height, Some(1920));

        let invalid = dir.path().join("junk.mp4");
        fs::write(&invalid, b"not a valid mp4").unwrap();
        assert_eq!(fast_probe_mp4(&invalid), None);
    }
}
