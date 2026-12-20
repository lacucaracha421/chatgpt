//! Same-post media in collection order, independent of the current gallery page.
use super::{gallery_eligibility, item_columns, local_root, open, read_item, Item, CATALOG_ERROR};
use rusqlite::OptionalExtension;
use std::path::Path;

// Match src-tauri/src/library/source_group.rs across host and media suffixes.
fn status_id(value: &str) -> Option<String> {
    let url = url::Url::parse(value).ok()?;
    if url.scheme() != "https" || !matches!(url.host_str(), Some("x.com" | "twitter.com")) {
        return None;
    }
    let mut path = url.path_segments()?;
    if path.next()?.is_empty() || path.next()? != "status" {
        return None;
    }
    let id = path.next()?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(id.to_owned())
}

pub fn siblings(root: &Path, id: &str, safe_only: bool) -> Result<Vec<Item>, String> {
    let root = local_root(root)?;
    let (mut conn, _guards) = open(&root)?;
    let tx = conn.transaction().map_err(|_| CATALOG_ERROR)?;
    let eligible = gallery_eligibility(safe_only);
    let source = tx
        .query_row(
            &format!(
                "SELECT asset.source_url FROM assets AS asset WHERE asset.id=?1 AND {eligible}"
            ),
            [id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()
        .map_err(|_| CATALOG_ERROR)?
        .flatten();
    let Some(post) = source.as_deref().and_then(status_id) else {
        return Ok(Vec::new());
    };

    // The substring only narrows candidates. Check the host and full numeric
    // status ID again so a longer ID with the same prefix cannot join the strip.
    let columns = item_columns();
    let sql = format!(
        "SELECT {columns}, asset.source_url AS post_url FROM assets AS asset
         WHERE instr(asset.source_url, ?1)>0 AND {eligible}
         ORDER BY asset.collected_at ASC, asset.id ASC"
    );
    let mut stmt = tx.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let mut rows = stmt
        .query([format!("/status/{post}")])
        .map_err(|_| CATALOG_ERROR)?;
    let mut items = Vec::new();
    while let Some(row) = rows.next().map_err(|_| CATALOG_ERROR)? {
        let url: String = row.get("post_url").map_err(|_| CATALOG_ERROR)?;
        if status_id(&url).as_ref() == Some(&post) {
            items.push(read_item(&root, row).map_err(|_| CATALOG_ERROR)?);
        }
    }
    if items.len() < 2 || !items.iter().any(|item| item.id == id) {
        return Ok(Vec::new());
    }
    Ok(items)
}
