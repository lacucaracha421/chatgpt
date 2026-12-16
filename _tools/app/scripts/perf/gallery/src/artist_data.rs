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
    pub merges: Vec<(String, String)>,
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
            super::library::account_connection(root).ok_or("라이브러리를 열지 못했어요.")?;
        let (day, offset) = local_day();
        app_lib::library::artist_native::load(&db, &day, offset, seed, excluded)
            .map_err(|_| "작가 목록을 불러오지 못했어요.".into())
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (root, seed, excluded);
        Err("이 버전에서는 작가 관리를 사용할 수 없어요.".into())
    }
}

pub fn profile(root: &Path, id: &str) -> Result<String, String> {
    #[cfg(feature = "home-account")]
    {
        let (db, _guards) =
            super::library::account_connection(root).ok_or("라이브러리를 열지 못했어요.")?;
        let (day, offset) = local_day();
        let row = app_lib::library::artist_native::profile(&db, id, &day, offset)
            .map_err(|_| "작가 정보를 불러오지 못했어요.")?;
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
        if !row.members.is_empty() {
            let keys = row
                .members
                .iter()
                .take(3)
                .map(|m| m.key.as_str())
                .collect::<Vec<_>>();
            lines.push(format!("계정   {}", keys.join(" · ")));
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
        if !row.assignments.is_empty() {
            let assignments = row
                .assignments
                .iter()
                .map(|item| {
                    let label = match item.source.as_str() {
                        "manual" => "직접 지정",
                        "source_url" => "출처에서 채움",
                        _ => "기타",
                    };
                    format!("{label} {}장", item.asset_count)
                })
                .collect::<Vec<_>>();
            lines.push(assignments.join(" · "));
        }
        Ok(lines.join("\n"))
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (root, id);
        Err("이 버전에서는 작가 정보를 사용할 수 없어요.".into())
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
            .ok_or("편집할 수 없어요. 다른 Lakomics 창이 열려 있는지 확인해 주세요.")?;
        editor
            .inner
            .edit_artist(op, id, value)
            .map_err(str::to_owned)
    }
    #[cfg(not(feature = "home-account"))]
    {
        let _ = (root, writer, op, id, value);
        Err("읽기 전용이에요.".into())
    }
}
