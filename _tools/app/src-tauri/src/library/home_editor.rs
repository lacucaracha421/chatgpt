//! Native Home and Assets edit only an existing, current library. Skip migrations, catalog
//! preparation, recovery jobs and maintenance from the full desktop startup.
use super::{backup, db, home, library_id_on, Library, LibraryLease};
use rusqlite::Connection;
use std::{path::Path, sync::Arc};

mod artists;
mod works;
mod performers;
pub use performers::PcPerformerSession;
mod automation;
mod personal;
pub use personal::PersonalBatch;
mod assets;
mod assignments;
pub use assignments::AssignmentUndo;
mod child_series;
mod cleanup;
mod discovery;
mod recovery;
mod releases;
mod organizer;
mod inbox;
mod vault;
mod cloud;
mod folders;
pub use inbox::IdleInbox;
mod style;
mod media_tools;
mod series;
mod uploads;

pub struct MemoEditor(pub(super) Library);

impl MemoEditor {
    pub fn pc_use_machine_settings(&self, settings: std::path::PathBuf) {
        self.0.use_machine_settings(settings);
    }
    pub(crate) fn pc_library(&self) -> &Library {
        &self.0
    }
    pub(crate) fn pc_worker_runtime() -> Option<super::character_worker::RuntimeConfig> {
        series::runtime().ok()
    }
    pub fn pc_trim_caches(&self) {
        self.0.trim_memory_caches();
    }

    /// Match Home's last observation without polling the server on the UI's behalf.
    /// None means the watcher has not established the count yet.
    pub fn pc_pending_captures(&self) -> Option<i64> {
        let config = self.0.cloud_sync_config().ok()?;
        let Some(endpoint) = config.api_base_url.filter(|_| config.enabled) else {
            return Some(0);
        };
        crate::cloud::status_watch::observed(&endpoint)?.2
    }

    pub fn pc_pending_codes(&self, online: bool) -> Option<i64> {
        // A PC started without sync may read the local inbox but must not
        // silently use account credentials to contact its remote authority.
        if !online && self.0.av_link_route().ok()? == super::av_link::routed::Route::Server {
            return None;
        }
        self.0.av_link_pending_count().ok()
    }

    pub fn catalog_position_on(
        db: &Connection,
        id: u64,
    ) -> Result<Option<u32>, super::error::LibraryError> {
        let key = super::catalog_provider::CatalogWorkIdentity::khentai(id);
        Ok(super::remote_progress::get_progress_on(
            db,
            key.provider.as_str(),
            &key.provider_work_id,
        )?
        .map(|row| row.last_page))
    }

    pub fn save_catalog_position(
        &self,
        id: u64,
        page: u32,
        count: u32,
    ) -> Result<(), super::error::LibraryError> {
        super::remote_progress::save_progress(
            &self.0,
            &super::models::RemoteReadingProgress {
                identity: super::catalog_provider::CatalogWorkIdentity::khentai(id),
                last_page: page,
                page_count: count,
                last_read_at: String::new(),
            },
        )
    }

    pub fn catalog_bookmark(&self, id: u64, saved: bool) -> Result<(), super::error::LibraryError> {
        self.0.set_online_catalog_bookmark(
            &super::catalog_provider::CatalogWorkIdentity::khentai(id),
            saved,
        )
    }

    pub fn edit_artist(&self, op: &str, id: &str, value: &str) -> Result<String, &'static str> {
        super::artists::edit_native(&self.0, op, id, value)
    }

    pub fn open(root: &Path, reader: &Connection) -> Option<Self> {
        let canonical = root.canonicalize().ok()?;
        let path = canonical.join("library.sqlite");
        if path.canonicalize().ok()? != path
            || reader
                .path()
                .and_then(|p| Path::new(p).canonicalize().ok())?
                != path
        {
            return None;
        }
        let lease = Arc::new(LibraryLease::acquire(root).ok()?);
        backup::check_interrupted_restore(root).ok()?;
        let version: i64 = reader
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .ok()?;
        if version != db::SCHEMA_VERSION {
            return None;
        }
        library_id_on(reader).ok()?;
        Some(Self(Library::from_lease(root.into(), canonical, lease)))
    }

    pub fn save(&self, date: &str, expected: &str, value: &str) -> Result<(), home::MemoError> {
        home::save_memo(&self.0, date, expected, value)
    }

    /// The desktop notebook shares the same public-URL checks, preview cache
    /// and explicit image ingestion as Home in the web client.
    pub fn link_preview(url: &str) -> Result<serde_json::Value, String> {
        crate::link_preview::preview(url).map(|data| serde_json::json!(data))
    }

    pub fn link_thumbnail(url: &str) -> Result<String, String> {
        crate::link_preview::thumbnail(url)
    }

    pub fn import_link_images(
        &self,
        url: &str,
        image: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        crate::link_preview::import_images(&self.0, url, image).map(|data| serde_json::json!(data))
    }

    pub fn apply(&self, command: serde_json::Value) -> Result<String, home::MemoError> {
        home::apply(&self.0, command)
    }

    pub fn snapshot(&self) -> Option<home::Snapshot> {
        let db = self.0.connection().ok()?;
        home::snapshot(self.0.root(), &db)
    }

    /// Only after the user accepts the configured origin. The normal desktop
    /// sync gate, vault binding and conflict handling also apply to Home.
    pub fn sync(&self, approved: &str) -> Option<bool> {
        let db = self.0.connection().ok()?;
        if home::album_origin(&db)?.as_str() != approved {
            return None;
        }
        drop(db);
        let settings = machine_settings()?;
        self.0.use_machine_settings(settings);
        let state = self.0.notes_sync().ok()?;
        Some(
            !state
                .notes
                .iter()
                .any(|n| n.pending || n.conflict || n.conflict_copy),
        )
    }
}

pub(super) fn machine_settings() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    let config = std::path::PathBuf::from(std::env::var_os("APPDATA")?);
    #[cfg(not(windows))]
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".config"))
        })?;
    let settings = config.join("com.lakomics.desktop/library-machine.json");
    if !settings.is_absolute() || !settings.is_file() {
        return None;
    }
    Some(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_memo_editor_respects_desktop_lease() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = Library::open(dir.path()).unwrap();
        let reader = Connection::open_with_flags(
            dir.path().join("library.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        assert!(MemoEditor::open(dir.path(), &reader).is_none());
        drop(desktop);
        assert!(MemoEditor::open(dir.path(), &reader).is_some());
    }
}
