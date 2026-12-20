//! Read artist metadata using the guarded local reader and retain the
//! existing Home writer when an interactive user confirms an edit.
use super::home_notes::Editor;
use std::{path::Path, sync::Arc};

#[cfg(feature = "home-account")]
pub use app_lib::library::artist_native::Hub;

#[cfg(not(feature = "home-account"))]
#[derive(Clone, Default)]
pub struct Flags {
    pub main: bool,
    pub pinned: bool,
    pub hidden: bool,
    pub reposter: bool,
    pub recent_count: u32,
    pub last_saved_at: Option<String>,
}

#[cfg(not(feature = "home-account"))]
#[derive(Clone, Default)]
pub struct Hub {
    pub main_min_count: u32,
    pub recent_min_count: u32,
    pub recent_days: u32,
    pub flags: std::collections::HashMap<String, Flags>,
    pub today: Vec<(String, String)>,
    pub unknown_none: u32,
    pub unknown_source: u32,
    pub source_fillable: u32,
    pub merges: Vec<(String, String, String, bool)>,
}

#[cfg(feature = "home-account")]
fn local_day() -> (String, i32) {
    let now = chrono::Local::now();
    (
        now.date_naive().to_string(),
        now.offset().local_minus_utc() / 60,
    )
}

pub fn load(root: &Path, seed: u32, excluded: &[String]) -> Result<Hub, String> {
    #[cfg(feature = "home-account")]
    {
        let (db, _guards) =
            super::library::account_connection(root).ok_or("라이브러리 열기 실패")?;
        let (day, offset) = local_day();
        app_lib::library::artist_native::load(&db, &day, offset, seed, excluded)
            .map_err(|_| "작가 목록 불러오기 실패".into())
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (root, seed, excluded);
        Err("이 버전에서는 작가 관리 미지원".into())
    }
}

pub struct ArtistLink {
    pub op: &'static str,
    pub key: String,
    pub title: String,
    pub detail: String,
    pub count: u32,
}

pub fn profile(root: &Path, id: &str) -> Result<(String, Vec<ArtistLink>), String> {
    #[cfg(feature = "home-account")]
    {
        let (db, _guards) =
            super::library::account_connection(root).ok_or("라이브러리 열기 실패")?;
        let (day, offset) = local_day();
        let row = app_lib::library::artist_native::profile(&db, id, &day, offset)
            .map_err(|_| "작가 정보 불러오기 실패")?;
        let date = |value: Option<&str>| {
            value
                .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
                .map(|dt| {
                    dt.with_timezone(&chrono::Local)
                        .format("%Y.%m.%d")
                        .to_string()
                })
                .unwrap_or_else(|| "—".to_owned())
        };
        let summary = &row.summary;
        let mut lines = vec![format!(
            "저장 {}장   {} – {}",
            summary.asset_count,
            date(summary.first_saved_at.as_deref()),
            date(summary.last_saved_at.as_deref())
        )];
        if summary.last_opened_at.is_some() {
            lines.push(format!(
                "최근 감상   {}",
                date(summary.last_opened_at.as_deref())
            ));
        }
        if !row.sources.is_empty() {
            let sources = row
                .sources
                .iter()
                .take(4)
                .map(|site| {
                    let label = if site.host == "manual" {
                        "직접 지정"
                    } else {
                        &site.host
                    };
                    format!("{label} {}장", site.count)
                })
                .collect::<Vec<_>>();
            lines.push(format!("출처   {}", sources.join(" · ")));
        }
        let detachable =
            summary.id.starts_with("artist:") && row.members.len() + row.assignments.len() > 1;
        let mut links = Vec::new();
        for member in row.members {
            let key = &member.key;
            let mut detail = if key.chars().all(|c| c.is_ascii_digit()) {
                format!("작가 번호 {key}")
            } else if key.contains("://") || key.starts_with('@') {
                key.clone()
            } else {
                format!("@{key}")
            };
            if let Some(host) = member.host {
                detail.push_str("  ·  ");
                detail.push_str(&host);
            }
            links.push(ArtistLink {
                op: if detachable { "detach-member" } else { "" },
                title: member.name.unwrap_or_else(|| key.clone()),
                detail,
                key: member.key,
                count: member.asset_count,
            });
        }
        for assignment in row.assignments {
            let title = match assignment.source.as_str() {
                "manual" => "직접 지정",
                "source_url" => "출처에서 채움",
                _ => continue,
            };
            links.push(ArtistLink {
                op: "detach-assignments",
                key: assignment.source,
                title: title.into(),
                detail: format!("최근 연결   {}", date(assignment.latest_at.as_deref())),
                count: assignment.asset_count,
            });
        }
        Ok((lines.join("\n"), links))
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (root, id);
        Err("이 버전에서는 작가 정보 미지원".into())
    }
}

pub fn apply(
    root: &Path,
    writer: Option<Arc<Editor>>,
    op: &str,
    id: &str,
    value: &str,
) -> Result<String, String> {
    #[cfg(feature = "home-account")]
    {
        let editor = writer
            .or_else(|| Editor::for_assets(root).map(Arc::new))
            .ok_or("편집 시작 실패 · 다른 Lakomics 창의 사용 여부 확인 필요")?;
        editor
            .inner
            .edit_artist(op, id, value)
            .map_err(str::to_owned)
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (root, writer, op, id, value);
        Err("읽기 전용".into())
    }
}

#[derive(Clone)]
pub struct StyleGroup {
    pub artist: String,
    pub name: String,
    pub images: Vec<(String, f32)>,
}

pub fn unknown(id: &str) -> Option<&str> {
    match id.strip_prefix("style:").unwrap_or(id) {
        "unknown:source" => Some("unknown:source"),
        "unknown:none" => Some("unknown:none"),
        _ => None,
    }
}

const UNAVAILABLE: &str = "닮은 작가 추천 불러오기 실패";

#[cfg(feature = "home-account")]
pub fn refresh_ranking(root: &Path, writer: &Editor) -> Result<bool, &'static str> {
    let path = style_root(root)?.join(".cache/artist-style/features.sqlite");
    if !path.try_exists().map_err(|_| UNAVAILABLE)? {
        return Ok(false);
    }
    let (cache, _guards) = crate::library::open_database(&path)?;
    // Imported features are optional. A snapshot with only suggestions is
    // still readable but cannot be used as the input to a new ranking.
    let ready = cache.query_row(
        "SELECT count(*)=2 FROM sqlite_master WHERE type='table' AND name IN ('features','meta')",
        [], |r| r.get::<_,bool>(0)
    ).map_err(|_| UNAVAILABLE)?;
    drop(cache);
    if !ready {
        return Ok(false);
    }
    writer.inner.refresh_artist_style()
}

fn style_root(path: &Path) -> Result<std::path::PathBuf, &'static str> {
    if !crate::library::local(path) {
        return Err(UNAVAILABLE);
    }
    path.canonicalize()
        .ok()
        .filter(|p| crate::library::local(p))
        .ok_or(UNAVAILABLE)
}

// Reuse the read-only ranking just like the inspector. A ranking can be older
// than a dismissal, manual assignment, trash operation or artist merge.
pub fn styles(root: &Path, scope: Option<&str>) -> Result<Vec<StyleGroup>, &'static str> {
    use super::library;
    let root = style_root(root)?;
    let path = root.join(".cache/artist-style/features.sqlite");
    if !path.try_exists().map_err(|_| UNAVAILABLE)? {
        return Ok(Vec::new());
    }
    let (cache, _cache_files) = library::open_database(&path)?;
    let (mut catalog, _files) = library::open_database(&root.join("library.sqlite"))?;
    let db = catalog.transaction().map_err(|_| UNAVAILABLE)?;
    let mut pairs = cache
        .prepare("SELECT asset_id,artist_id,score FROM suggestions ORDER BY score DESC,asset_id")
        .map_err(|_| UNAVAILABLE)?;
    let candidates = pairs
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f32>(2)?,
            ))
        })
        .map_err(|_| UNAVAILABLE)?;
    let eligible = library::eligibility();
    let mut valid = db.prepare(&format!("SELECT EXISTS (
        SELECT 1 FROM assets asset JOIN asset_artist_scope s ON s.asset_id=asset.id
        WHERE asset.id=?1 AND {eligible} AND s.scope_ref IN ('unknown:none','unknown:source')
        AND (?3 IS NULL OR s.scope_ref=?3)
        AND NOT EXISTS (SELECT 1 FROM artist_style_dismissals d LEFT JOIN artist_members m ON m.creator_key=d.artist_id
            WHERE d.asset_id=?1 AND coalesce('artist:'||m.artist_id,d.artist_id)=?2))")).map_err(|_|UNAVAILABLE)?;
    let mut name = db.prepare(&format!("SELECT coalesce(nullif(a.display_name,''),nullif(asset.creator_name,''),nullif(asset.creator_handle,''),asset.creator_url,s.scope_ref)
        FROM asset_artist_scope s JOIN assets asset ON asset.id=s.asset_id
        LEFT JOIN artists a ON s.scope_ref='artist:'||a.id
        WHERE s.scope_ref=?1 AND s.scope_ref NOT GLOB 'unknown:*' AND coalesce(a.hidden,0)=0 AND coalesce(a.reposter,0)=0
        AND {eligible} ORDER BY asset.collected_at DESC,asset.id DESC LIMIT 1")).map_err(|_|UNAVAILABLE)?;
    use rusqlite::OptionalExtension;
    let mut groups = std::collections::HashMap::<String, Option<StyleGroup>>::new();
    for entry in candidates {
        let (id, artist, score) = entry.map_err(|_| UNAVAILABLE)?;
        if !valid
            .query_row(rusqlite::params![id, artist, scope], |r| {
                r.get::<_, bool>(0)
            })
            .map_err(|_| UNAVAILABLE)?
        {
            continue;
        }
        if !groups.contains_key(&artist) {
            let label = name
                .query_row([&artist], |r| r.get::<_, String>(0))
                .optional()
                .map_err(|_| UNAVAILABLE)?;
            groups.insert(
                artist.clone(),
                label.map(|name| StyleGroup {
                    artist: artist.clone(),
                    name,
                    images: Vec::new(),
                }),
            );
        }
        if let Some(Some(g)) = groups.get_mut(&artist) {
            g.images.push((id, score));
        }
    }
    let mut groups: Vec<_> = groups.into_values().flatten().collect();
    groups.sort_by(|a, b| {
        b.images
            .len()
            .cmp(&a.images.len())
            .then_with(|| b.images[0].1.total_cmp(&a.images[0].1))
            .then_with(|| a.artist.cmp(&b.artist))
    });
    Ok(groups)
}

pub fn style_scope(root: &Path, id: &str, area: i32, safe: bool) -> Result<Option<String>, String> {
    if area != 1 || !id.starts_with("style:") {
        return Ok(None);
    }
    let scope = unknown(id).ok_or(UNAVAILABLE)?;
    if safe {
        return Ok(Some("[]".into()));
    }
    let groups = styles(root, Some(scope))?;
    let ids: Vec<_> = groups
        .iter()
        .flat_map(|g| g.images.iter().map(|(id, _)| id))
        .collect();
    serde_json::to_string(&ids)
        .map(Some)
        .map_err(|_| UNAVAILABLE.to_owned())
}

pub fn style_references(root: &Path, artist: &str) -> Result<Vec<String>, &'static str> {
    use super::library;
    let root = style_root(root)?;
    let (cache, _files) =
        library::open_database(&root.join(".cache/artist-style/features.sqlite"))?;
    let (db, _guards) = library::open_database(&root.join("library.sqlite"))?;
    let mut stmt=cache.prepare("SELECT r.reference_asset_id FROM suggestion_references r JOIN suggestions s ON s.asset_id=r.asset_id WHERE s.artist_id=?1 GROUP BY r.reference_asset_id ORDER BY max(r.score) DESC,r.reference_asset_id LIMIT 4").map_err(|_|UNAVAILABLE)?;
    let refs = stmt
        .query_map([artist], |r| r.get::<_, String>(0))
        .map_err(|_| UNAVAILABLE)?;
    let mut result = Vec::new();
    for entry in refs {
        let id = entry.map_err(|_| UNAVAILABLE)?;
        if db.query_row("SELECT EXISTS(SELECT 1 FROM asset_artist_scope WHERE asset_id=?1 AND scope_ref=?2)",[&id,artist],|r|r.get::<_,bool>(0)).map_err(|_|UNAVAILABLE)? {
            result.push(id);
        }
    }
    Ok(result)
}

pub fn resolve_style(
    root: &Path,
    writer: Option<Arc<Editor>>,
    artist: &str,
    ids: &[String],
    op: &str,
) -> Result<(), &'static str> {
    #[cfg(feature = "home-account")]
    {
        let editor = crate::asset_actions::editing::editor(Some(root.to_owned()), writer)?;
        let stale = "추천 목록 변경 · 다시 열어 확인 필요";
        let group = styles(root, None)?
            .into_iter()
            .find(|g| g.artist == artist)
            .ok_or(stale)?;
        if !ids
            .iter()
            .all(|id| group.images.iter().any(|(key, _)| key == id))
        {
            return Err(stale);
        }
        match op {
            "assign" if !ids.is_empty() => editor.inner.manage_assets("artist", ids, artist),
            "dismiss" if !ids.is_empty() => editor.inner.dismiss_style_group(ids, artist),
            "repost" => editor.inner.edit_artist("repost", artist, "").map(|_| ()),
            _ => Err(stale),
        }
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (root, writer, artist, ids, op);
        Err("읽기 전용")
    }
}
