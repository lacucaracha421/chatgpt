//! Compact artist hub for the native client. Reads use its guarded catalog
//! connection, while all edits go through the existing desktop writer lease.
use super::{
    apply_source_fill_checked, detail, merge_suggestions_from, now_utc, parse_utc_timestamp,
    source_fill_plan, today_from, ArtistDetail, ArtistSettings, LibraryError, Snapshot,
};
use crate::library::Library;
use rusqlite::Connection;
use std::collections::HashMap;

#[derive(Clone, Default)]
pub struct Flags {
    pub main: bool,
    pub pinned: bool,
    pub hidden: bool,
    pub reposter: bool,
    pub recent_count: u32,
    pub last_saved_at: Option<String>,
}

#[derive(Clone, Default)]
pub struct Hub {
    pub main_min_count: u32,
    pub recent_min_count: u32,
    pub recent_days: u32,
    pub flags: HashMap<String, Flags>,
    pub today: Vec<(String, String)>,
    pub unknown_none: u32,
    pub unknown_source: u32,
    pub source_fillable: u32,
    pub source_preview: Option<super::SourceFillPreview>,
    pub source_token: String,
    pub merges: Vec<(String, String, String, bool)>,
}

pub fn load(
    reader: &Connection,
    local_date: &str,
    offset_minutes: i32,
    seed: u32,
    excluded: &[String],
) -> Result<Hub, LibraryError> {
    let timestamp = now_utc();
    let now = parse_utc_timestamp(&timestamp)?;
    let tx = reader.unchecked_transaction()?;
    let snapshot = Snapshot::load(&tx)?;
    let today = today_from(
        &snapshot,
        &tx,
        local_date,
        offset_minutes,
        &timestamp,
        seed,
        excluded,
    )?;
    tx.commit()?;
    let (unknown_none, unknown_source) = snapshot.unknown_counts();
    let flags = snapshot
        .summaries(&now)
        .into_iter()
        .map(|row| {
            (
                row.id,
                Flags {
                    main: row.main,
                    pinned: row.pinned,
                    hidden: row.hidden,
                    reposter: row.reposter,
                    recent_count: row.recent_count,
                    last_saved_at: row.last_saved_at,
                },
            )
        })
        .collect();
    let plan = source_fill_plan(&snapshot, &now, None);
    Ok(Hub {
        main_min_count: snapshot.settings.main_min_count,
        recent_min_count: snapshot.settings.recent_min_count,
        recent_days: snapshot.settings.recent_days,
        flags,
        today: today
            .into_iter()
            .map(|row| (row.artist.id, row.reason))
            .collect(),
        unknown_none,
        unknown_source,
        source_fillable: plan.preview.fillable,
        source_token: plan.selection_token(),
        source_preview: Some(plan.preview),
        merges: merge_suggestions_from(&snapshot, &now)
            .into_iter()
            .map(|pair| (pair.left.id, pair.right.id, pair.kind, pair.uncertain))
            .collect(),
    })
}

pub fn profile(
    reader: &Connection,
    id: &str,
    local_date: &str,
    offset_minutes: i32,
) -> Result<ArtistDetail, LibraryError> {
    let tx = reader.unchecked_transaction()?;
    let row = detail(&tx, id, local_date, offset_minutes, &now_utc())?;
    tx.commit()?;
    Ok(row)
}

pub(crate) fn edit_native(
    library: &Library,
    op: &str,
    id: &str,
    value: &str,
) -> Result<String, &'static str> {
    const FAILED: &str = "작가 정보 저장 실패 · 새로고침 후 다시 시도";
    match op {
        "pin" | "unpin" => library.set_artist_flags(id, Some(op == "pin"), None, None),
        "hide" | "unhide" => library.set_artist_flags(id, None, Some(op == "hide"), None),
        "repost" | "unrepost" => library.set_artist_flags(id, None, None, Some(op == "repost")),
        "rename" => library.set_artist_display_name(id, Some(value)),
        "detach-member" | "detach-assignments" => {
            const CHANGED: &str = "연결 내역 변경됨 · 작가 정보 다시 열기";
            let (count, key) = value.split_once('|').ok_or(CHANGED)?;
            let count = count.parse::<u32>().map_err(|_| CHANGED)?;
            let db = library.connection().map_err(|_| FAILED)?;
            let now = now_utc();
            let row = detail(&db, id, &now[..10], 0, &now).map_err(|_| CHANGED)?;
            let detached = if op == "detach-member" {
                if row.members.len() + row.assignments.len() < 2
                    || !row
                        .members
                        .iter()
                        .any(|m| m.key == key && m.asset_count == count)
                {
                    return Err(CHANGED);
                }
                super::detach_member(&db, id, key, &now)
            } else {
                if !row
                    .assignments
                    .iter()
                    .any(|a| a.source == key && a.asset_count == count)
                {
                    return Err(CHANGED);
                }
                super::detach_assignments(&db, id, key, &now)
            }
            .map_err(|_| FAILED)?;
            drop(db);
            library.publication_inputs.signal(&[10]);
            return Ok(detached);
        }
        "merge" if !value.is_empty() && value != id => {
            library.merge_artists(id, &[value.to_owned()], None)
        }
        "dismiss" => {
            // Dismissals are keyed by the source accounts. A materialized
            // artist ID may represent several of those keys.
            let pair = library
                .artist_merge_suggestions()
                .map_err(|_| FAILED)?
                .into_iter()
                .find(|pair| {
                    (pair.left.id == id && pair.right.id == value)
                        || (pair.right.id == id && pair.left.id == value)
                })
                .ok_or("합치기 후보가 달라졌어요. 새로 고침해 주세요.")?;
            library
                .dismiss_artist_merge(&pair.key_a, &pair.key_b)
                .map(|_| String::new())
        }
        "settings" => {
            const INVALID: &str = "주요 작가 기준의 장수와 기간을 확인해 주세요.";
            let mut fields = value.split(',').map(|v| v.trim().parse::<u32>().ok());
            let settings = ArtistSettings {
                main_min_count: fields.next().flatten().ok_or(INVALID)?,
                recent_min_count: fields.next().flatten().ok_or(INVALID)?,
                recent_days: fields.next().flatten().ok_or(INVALID)?,
            };
            if fields.next().is_some() {
                return Err(INVALID);
            }
            return library
                .set_artist_settings(settings)
                .map(|_| String::new())
                .map_err(|_| INVALID);
        }
        "fill" => {
            let expected = value.parse::<u32>().ok().filter(|&n| n > 0).ok_or(FAILED)?;
            let db = library.connection().map_err(|_| FAILED)?;
            let preview = Some((expected, id));
            apply_source_fill_checked(&db, &now_utc(), preview).map_err(|error| match error {
                LibraryError::InvalidArtist(_) => "연결 대상 변경됨 · 새로고침 후 미리보기 다시 확인",
                _ => FAILED,
            })?;
            drop(db);
            library.publication_inputs.signal(&[10]);
            return Ok(String::new());
        }
        "dismiss-style" if !id.is_empty() && !value.is_empty() => library
            .dismiss_artist_style_suggestion(&[id.to_owned()], value)
            .map(|_| String::new()),
        _ => return Err(FAILED),
    }
    .map_err(|_| FAILED)
}
