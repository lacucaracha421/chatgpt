//! Native Home. Reads use the caller's guarded, read-only connection. Only
//! explicit memo edits use a writer, supplied by the caller as a Library.
mod board;
mod edit;
use super::{
    credential, hex, open_str, state_value, vault, Stored, CHECKLIST, LEDGER, LEDGER_MONTH, TEXT,
};
pub(crate) use board::apply;
pub(in crate::library) use board::{after as next_order, board_apply_with_key};
pub use edit::{save_memo, MemoError};
use rusqlite::Connection;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::Path};
use zeroize::Zeroizing;

const QUICK_TITLE: &str = "빠른 메모";
const DAY_TITLE: &str = "달력 메모 ";

#[derive(Default)]
pub struct Snapshot {
    pub quick: String,
    pub days: BTreeMap<String, String>,
    pub ledger: Vec<Value>,
    pub board: Vec<Value>,
    /// Normal notes hidden from previews. Never include in Home or global search.
    pub concealed: Vec<Value>,
    pub tasks: Vec<(String, Vec<String>)>,
    pub unreadable: usize,
}

pub fn snapshot(root: &Path, db: &Connection) -> Option<Snapshot> {
    let target = format!(
        "Lakomics/Notes/{}",
        hex(&Sha256::digest(root.to_string_lossy().as_bytes()))
    );
    let key = Zeroizing::new(credential::notes_key(&target).ok()??);
    if key.len() != 32 || state_value(db, "vault").ok()?? != vault(&key) {
        return None;
    }
    project(db, &key).ok()
}

pub(in crate::library) fn project(db: &Connection, key: &[u8]) -> rusqlite::Result<Snapshot> {
    let mut snapshot = Snapshot::default();
    let mut first = None;
    let mut stamps = BTreeMap::<String, String>::new();
    let mut stmt = db.prepare("SELECT id,payload,local_revision,dirty,conflict IS NOT NULL,conflict_copy FROM notes ORDER BY id")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let Ok(Stored::Typed(note)) = open_str(key, &id, &row.get::<_, String>(1)?) else {
            snapshot.unreadable += 1;
            continue;
        };
        if note.concealed {
            if matches!(note.kind(), TEXT | CHECKLIST) && !board::is_day(&note) {
                let mut item = board::project(row, &id, &note)?;
                item["concealed"] = Value::Bool(true);
                snapshot.concealed.push(item);
            }
            continue;
        }
        if !matches!(note.kind(), TEXT | CHECKLIST | LEDGER | LEDGER_MONTH) {
            continue;
        }
        if !board::is_day(&note) {
            snapshot.board.push(board::project(row, &id, &note)?);
        }
        if note.deleted {
            continue;
        }
        match note.kind() {
            TEXT if note.title.trim() == QUICK_TITLE => {
                let order = (note.created_at, id);
                if first.as_ref().is_none_or(|old| order < *old) {
                    first = Some(order);
                    snapshot.quick = note.body;
                }
            }
            CHECKLIST if note.title.starts_with(DAY_TITLE) => {
                let month = &note.title[DAY_TITLE.len()..];
                if !super::ledger::valid_month(month) {
                    continue;
                }
                for item in note.items.unwrap_or_default() {
                    if !item.id.starts_with(month) || !super::ledger::valid_date(&item.id) {
                        continue;
                    }
                    if stamps
                        .get(&item.id)
                        .is_some_and(|old| old > &note.updated_at)
                    {
                        continue;
                    }
                    stamps.insert(item.id.clone(), note.updated_at.clone());
                    if item.text.trim().is_empty() {
                        snapshot.days.remove(&item.id);
                    } else {
                        snapshot.days.insert(item.id, item.text);
                    }
                }
            }
            CHECKLIST if !note.archived => {
                let pending: Vec<_> = note
                    .items
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|i| !i.checked && !i.text.trim().is_empty())
                    .map(|i| i.text)
                    .collect();
                if !pending.is_empty() {
                    snapshot.tasks.push((note.title, pending));
                }
            }
            _ => {}
        }
    }
    board::filter_months(&mut snapshot.board);
    snapshot.ledger = snapshot
        .board
        .iter()
        .filter(|n| {
            n["deleted"] != true
                && (n["type"] == LEDGER_MONTH || (n["type"] == LEDGER && n["archived"] != true))
        })
        .cloned()
        .collect();
    Ok(snapshot)
}

// A shared IPv4 address alone does not establish a Tailscale route. Ask
// Windows for the selected adapter without making a network request.
#[cfg(windows)]
fn tailnet_route(ip: std::net::Ipv4Addr) -> bool {
    #[link(name = "iphlpapi")]
    extern "system" {
        fn GetBestInterface(destination: u32, index: *mut u32) -> u32;
        fn ConvertInterfaceIndexToLuid(index: u32, luid: *mut u64) -> u32;
        fn ConvertInterfaceLuidToAlias(luid: *const u64, alias: *mut u16, len: usize) -> u32;
    }
    let mut index = 0;
    let mut luid = 0;
    let mut alias = [0u16; 257];
    // SAFETY: NET_LUID is a 64-bit union. Output pointers remain valid and
    // the alias capacity is supplied in UTF-16 code units, including the NUL.
    unsafe {
        if GetBestInterface(u32::from_ne_bytes(ip.octets()), &mut index) != 0
            || ConvertInterfaceIndexToLuid(index, &mut luid) != 0
            || ConvertInterfaceLuidToAlias(&luid, alias.as_mut_ptr(), alias.len()) != 0
        {
            return false;
        }
    }
    let len = alias.iter().position(|&c| c == 0).unwrap_or(alias.len());
    String::from_utf16_lossy(&alias[..len]).eq_ignore_ascii_case("Tailscale")
}

fn album_transport(url: &url::Url) -> bool {
    if url.scheme() == "https" {
        return true;
    }
    #[cfg(windows)]
    if let ("http", Some(url::Host::Ipv4(ip))) = (url.scheme(), url.host()) {
        return matches!(ip.octets(), [100, 64..=127, _, _])
            && ["http_proxy", "all_proxy", "https_proxy"]
                .iter()
                .all(|name| std::env::var_os(name).is_none())
            && tailnet_route(ip);
    }
    false
}

/// Home shows the configured origin before requesting a page. Recheck the
/// origin and route for every page before accessing the account credential.
pub fn album_origin(db: &Connection) -> Option<String> {
    let base: String = db
        .query_row(
            "SELECT cloud_api_base_url FROM library_settings
         WHERE singleton=1 AND cloud_sync_enabled=1",
            [],
            |r| r.get(0),
        )
        .ok()?;
    let url = url::Url::parse(base.trim()).ok()?;
    if !album_transport(&url)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        return None;
    }
    Some(url.origin().ascii_serialization())
}

/// The native pack view uses the same client-token requests as the PC host.
/// Never pass account credentials out to the UI or accept an origin change.
pub enum PackRequest<'a> {
    State,
    Open(&'a str, &'a str),
    Read(&'a str),
    Keep(&'a str, &'a str, &'a [u8]),
}

pub fn card_operation_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

// A client without a library gate deliberately rejects every write in release builds.
fn card_writer(
    db: &Connection,
    approved: &str,
    settings: std::path::PathBuf,
) -> Option<crate::cloud::client::CloudClient> {
    use crate::library::{library_id_on, sync_hold};
    let gate = sync_hold::process_session().gate(
        settings,
        library_id_on(db).ok()?,
        sync_hold::endpoint_key(approved).ok()?,
    );
    crate::cloud::client::CloudClient::with_gate(approved, gate).ok()
}

pub fn pack(db: &Connection, approved: &str, request: PackRequest<'_>) -> Option<Value> {
    if album_origin(db)?.as_str() != approved {
        return None;
    }
    let client = if matches!(&request, PackRequest::Open(..) | PackRequest::Keep(..)) {
        card_writer(db, approved, crate::library::home_editor::machine_settings()?)?
    } else {
        crate::cloud::client::CloudClient::new(approved).ok()?
    };
    let secret = credential::read_cloud_api_token_os().ok()?;
    let token = secret.expose();
    match request {
        PackRequest::State => {
            // A new pack may list art that still needs its separated subject.
            crate::card_cutouts::wake();
            client.card_state(token)
        }
        PackRequest::Open(id, key) => client.card_open_pack(id, key, token),
        PackRequest::Read(id) => client.card_pack(id, token),
        PackRequest::Keep(id, key, slots) => client.card_keep_pack(id, key, slots, token),
    }
    .ok()
}

pub enum AlbumRequest<'a> {
    Page {
        cursor: Option<&'a str>,
        trashed: bool,
    },
    Move {
        character: &'a str,
        tier: &'a str,
        trashed: bool,
    },
}

pub fn album(db: &Connection, approved: &str, request: AlbumRequest<'_>) -> Option<Value> {
    if album_origin(db)?.as_str() != approved {
        return None;
    }
    let client = if matches!(&request, AlbumRequest::Move { .. }) {
        card_writer(db, approved, crate::library::home_editor::machine_settings()?)?
    } else {
        crate::cloud::client::CloudClient::new(approved).ok()?
    };
    let credential = credential::read_cloud_api_token_os().ok()?;
    let token = credential.expose();
    match request {
        AlbumRequest::Page { cursor, trashed } => client.card_album(cursor, 50, trashed, token),
        AlbumRequest::Move {
            character,
            tier,
            trashed,
        } => client.card_set_trashed(character, tier, trashed, token),
    }
    .ok()
}

/// Resolve the existing signed card ticket entirely in Rust. Do not send the
/// account token to the media host or persist URLs or downloaded originals.
pub fn album_art(db: &Connection, approved: &str, id: &str) -> Option<Vec<u8>> {
    signed_card(db, approved, id, false)
}

/// The separated subject of a card made on this PC. Never uses the network.
pub fn local_cutout(id: &str) -> Option<Vec<u8>> {
    crate::cloud::client::card_cutouts::valid_id(id)
        .then(|| crate::card_cutouts::protocol_file(id))?
        .map(|(bytes, _)| bytes)
}

/// The separated subject that the server lists for a card.
pub fn album_cutout(db: &Connection, approved: &str, id: &str) -> Option<Vec<u8>> {
    signed_card(db, approved, id, true)
}

fn signed_card(db: &Connection, approved: &str, id: &str, cutout: bool) -> Option<Vec<u8>> {
    if album_origin(db)?.as_str() != approved {
        return None;
    }
    let client = crate::cloud::client::CloudClient::new(approved).ok()?;
    let credential = credential::read_cloud_api_token_os().ok()?;
    let url = client.card_ticket(id, cutout, credential.expose()).ok()?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0)
        .timeout_global(Some(std::time::Duration::from_secs(20)))
        .build()
        .into();
    let mut response = agent.get(&url).call().ok()?;
    if response.status().as_u16() != 200 {
        return None;
    }
    response
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_vec()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::super::{seal, Content};
    use super::*;

    #[test]
    fn card_writes_follow_the_library_hold() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("library-machine.json");
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE library_settings(singleton, library_id);
            INSERT INTO library_settings VALUES(1, '0123456789abcdef0123456789abcdef');")
            .unwrap();
        let id = crate::library::library_id_on(&db).unwrap();
        for (origin, held) in [("https://pc.example", false), ("https://held.example", true)] {
            crate::library::machine_settings::set_receive_only_hold(&settings, &id, origin, held)
                .unwrap();
            let client = card_writer(&db, origin, settings.clone()).unwrap();
            assert_eq!(client.ensure_send().is_err(), held);
        }
    }

    #[test]
    fn home_only_projects_readable_non_secret_drafts() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE notes(id TEXT PRIMARY KEY,payload TEXT NOT NULL,local_revision INTEGER DEFAULT 1,dirty INTEGER DEFAULT 1,conflict TEXT,conflict_copy INTEGER DEFAULT 0)")
            .unwrap();
        let key = [7; 32];
        for (id, kind, concealed, deleted) in [
            ("a", "secret", false, false),
            ("b", "text", true, false),
            ("c", "text", false, true),
            ("d", "text", false, false),
        ] {
            let mut note = Content::new("2026-12-16T12:00:00Z");
            note.title = "빠른 메모".into();
            note.kind = Some(kind.into());
            note.concealed = concealed;
            note.deleted = deleted;
            note.body = id.into();
            let payload = serde_json::to_string(&seal(&key, id, &note).unwrap()).unwrap();
            db.execute(
                "INSERT INTO notes(id,payload) VALUES(?1,?2)",
                [id, payload.as_str()],
            )
            .unwrap();
        }
        let result = project(&db, &key).unwrap();
        assert_eq!(result.quick, "d");
        assert_eq!(
            result
                .board
                .iter()
                .map(|n| n["id"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["c", "d"]
        );
    }
}
