//! Native clients keep the active gallery in memory. Only the original desktop
//! cache writer publishes manifests and page files.
use super::{error::LibraryError, remote_gallery as gallery, remote_media};
use crate::catalog_source::VpsCatalogSource;

pub use crate::somi::native::{run_somi_worker, SomiClient, SomiCommand, SomiReply};

pub struct Orphans {
    pub root: String,
    pub folders: Vec<super::manga_index::MangaLocalFolder>,
}

impl super::MemoEditor {
    pub fn pc_missing_folders(&self, settings: &std::path::Path) -> Result<Orphans, &'static str> {
        self.pc_manga_settings(settings)?;
        let root = self
            .0
            .manga_root()
            .ok()
            .flatten()
            .ok_or("이 PC의 망가 폴더 설정 필요")?;
        let index = self
            .0
            .manga_local_index()
            .map_err(|_| "망가 폴더와 드라이브 연결 확인 필요")?;
        Ok(Orphans {
            root,
            folders: index.vanished,
        })
    }

    pub fn pc_purge_missing(
        &self,
        settings: &std::path::Path,
        selection: Orphans,
    ) -> Result<super::manga_index::MangaFolderPurgeResult, &'static str> {
        let mut current = self.pc_missing_folders(settings)?;
        for folder in &mut current.folders {
            folder.series_ids.sort();
        }
        let mut paths = Vec::new();
        for mut item in selection.folders {
            item.series_ids.sort();
            if selection.root != current.root
                || !current.folders.iter().any(|now| {
                    now.relative_path == item.relative_path && now.series_ids == item.series_ids
                })
            {
                return Err("폴더 상태 변경 · 목록 다시 확인 필요");
            }
            paths.push(item.relative_path);
        }
        self.0
            .purge_vanished_manga_folders(paths)
            .map_err(|_| "정리 실패 · 폴더 연결과 백업 상태 확인 필요")
    }
}

pub enum MangaTransfer {
    Import(Vec<String>),
    Undo(String),
    Finish { token: String, recycle: bool },
}

impl super::MemoEditor {
    pub fn pc_manga_transfer(
        &self,
        settings: &std::path::Path,
        command: MangaTransfer,
        previous: Option<String>,
    ) -> Result<serde_json::Value, String> {
        self.pc_manga_settings(settings)?;
        match command {
            MangaTransfer::Import(paths) => {
                let result = self.0.import_local_manga(paths)?;
                if let Some(prior) = previous.filter(|_| result["undoToken"].is_string()) {
                    self.0.keep_manga_sources(&prior);
                }
                Ok(result)
            }
            MangaTransfer::Undo(token) => self.0.undo_local_manga_import(&token),
            MangaTransfer::Finish { token, recycle } => {
                if recycle {
                    self.0.dismiss_local_manga_import(&token);
                } else {
                    self.0.keep_manga_sources(&token);
                }
                Ok(serde_json::Value::Null)
            }
        }
    }
}

pub enum CatalogMaintenance {
    Import {
        path: std::path::PathBuf,
        replace: bool,
    },
    ClearCache,
    ResetJapanese,
}

impl super::MemoEditor {
    pub fn pc_catalog_installed(&self) -> bool {
        self.0.root().join("catalogs/kdata.db").is_file()
    }
    pub fn pc_catalog_maintenance(
        &self,
        operation: CatalogMaintenance,
    ) -> Result<String, &'static str> {
        let root = self.0.root();
        match operation {
            CatalogMaintenance::Import { path, replace } => {
                if !replace && !matches!(root.join("catalogs/kdata.db").try_exists(), Ok(false)) {
                    return Err("기존 카탈로그 확인 필요 · 망가 설정에서 교체 가능");
                }
                let status = self
                    .0
                    .import_vck_catalog(&path)
                    .map_err(|_| "가져오기 실패 · VCK 데이터와 태그 파일 확인 필요")?;
                Ok(format!(
                    "카탈로그 가져오기 완료 · 작품 {}개",
                    status.work_count
                ))
            }
            CatalogMaintenance::ClearCache => {
                super::remote_media::clear_remote_cache(root)
                    .map_err(|_| "망가 이미지 캐시 삭제 실패")?;
                Ok("망가 이미지 캐시 삭제 완료".into())
            }
            CatalogMaintenance::ResetJapanese => {
                super::catalog_checkpoint::reset_japanese(&root.join("catalogs/kdata.db"))
                    .map_err(|_| "일본어 체크포인트 재설정 실패")?;
                Ok("일본어 체크포인트 재설정 완료".into())
            }
        }
    }
}

pub enum LocalAction {
    Status,
    SetRoot(String),
    Scan,
    Covers(Option<Vec<String>>),
}

pub struct LocalStatus {
    pub root: Option<String>,
    pub other: Option<String>,
    pub message: String,
    pub failed: bool,
}

impl super::MemoEditor {
    fn pc_manga_settings(&self, settings: &std::path::Path) -> Result<(), &'static str> {
        if !settings.is_absolute() {
            return Err("이 PC의 설정 경로 확인 필요");
        }
        match self.0.machine_settings_path() {
            Some(path) if path != settings => return Err("이 PC의 설정 경로 불일치"),
            None => self.0.use_machine_settings(settings.to_owned()),
            _ => {}
        }
        Ok(())
    }

    pub fn pc_local_manga(
        &self,
        settings: &std::path::Path,
        action: LocalAction,
    ) -> Result<LocalStatus, &'static str> {
        self.pc_manga_settings(settings)?;
        let db = &self.0;
        let mut failed = false;
        let message = match action {
            LocalAction::Status => String::new(),
            LocalAction::SetRoot(path) => {
                if !std::path::Path::new(&path).is_absolute()
                    || !std::path::Path::new(&path).is_dir()
                {
                    return Err("선택한 폴더 확인 필요");
                }
                db.set_manga_root(Some(&path))
                    .map_err(|_| "망가 폴더 저장 실패")?;
                "이 PC의 망가 폴더 변경 완료".into()
            }
            LocalAction::Scan => {
                let n = db
                    .scan_manga()
                    .map_err(|_| "스캔 실패 · 망가 폴더 확인 필요")?;
                format!("폴더 스캔 완료 · {n}개 변경")
            }
            LocalAction::Covers(ids) => {
                let result = db
                    .refresh_local_manga_thumbnails(ids)
                    .map_err(|_| "썸네일 갱신 실패 · 망가 폴더 확인 필요")?;
                let n = result["refreshedIds"].as_array().map_or(0, Vec::len);
                let errors = result["failures"].as_array().map_or(0, Vec::len);
                failed = errors > 0;
                if failed {
                    format!("썸네일 {n}개 갱신 · {errors}개 실패")
                } else {
                    format!("썸네일 {n}개 갱신 완료")
                }
            }
        };
        Ok(LocalStatus {
            root: db.manga_root().map_err(|_| "망가 폴더 확인 실패")?,
            other: db
                .other_machine_manga_root()
                .map_err(|_| "다른 PC 경로 확인 실패")?,
            message,
            failed,
        })
    }
}

pub enum VisibilityChange {
    Category(i64, bool),
    Tag(super::models::CatalogBlockedTag, bool),
}

impl super::MemoEditor {
    pub fn pc_prefer_edition(
        &self,
        group_id: String,
        selected_provider_work_id: Option<String>,
    ) -> Result<(), &'static str> {
        self.0
            .set_catalog_group_representative(super::models::CatalogGroupRepresentativeQuery {
                provider: Default::default(),
                group_id,
                selected_provider_work_id,
            })
            .map_err(|_| "대표 판본 저장 실패")
    }

    pub fn pc_pin_manga_index(
        &self,
        identity: super::manga_index::MangaIndexIdentity,
        pinned: bool,
    ) -> Result<(), &'static str> {
        if pinned {
            self.0.add_manga_index_pin(identity)
        } else {
            self.0.remove_manga_index_pin(identity)
        }
        .map_err(|_| "망가 목차 고정 설정 실패")
    }

    pub fn pc_catalog_visibility(
        &self,
        change: Option<VisibilityChange>,
    ) -> Result<super::models::CatalogVisibilityPolicy, &'static str> {
        match change {
            None => self.0.catalog_visibility_policy(),
            Some(VisibilityChange::Category(id, hidden)) => {
                self.0.set_catalog_category_hidden(id, hidden)
            }
            Some(VisibilityChange::Tag(tag, blocked)) => {
                self.0.set_catalog_tag_blocked(tag, blocked)
            }
        }
        .map_err(|_| "카탈로그 숨김 설정 처리 실패")
    }
}

pub struct BoardEntry {
    pub id: String,
    pub title: String,
    pub writer: String,
    pub views: i64,
    pub votes: i64,
    pub comments: i64,
    pub pages: Option<u32>,
    pub bookmarked: bool,
    pub gone: bool,
    pub cover: Option<String>,
}

type Pages = Vec<gallery::RemotePageDescriptor>;

pub struct Reader {
    pages: Pages,
    stream: Option<(u64, VpsCatalogSource)>,
    full: std::sync::OnceLock<Option<Pages>>,
}

/// Use the desktop static WebP path without bypassing the PC reader's allocation limit.
pub fn decode_page_webp(bytes: &[u8]) -> Option<image::DynamicImage> {
    use image::ImageDecoder;
    let mut decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions();
    if decoder.has_animation()
        || w > 16384
        || h > 16384
        || u64::from(w) * u64::from(h) > 128 * 1024 * 1024 / 4
        || decoder.orientation().ok()? != image::metadata::Orientation::NoTransforms
    {
        return None;
    }
    drop(decoder);
    super::ingestion::thumbnail_decode::decode_webp(std::io::Cursor::new(bytes)).ok()
}

impl Reader {
    fn complete(pages: Pages) -> Self {
        Self {
            pages,
            stream: None,
            full: Default::default(),
        }
    }

    pub fn resolve(
        id: u64,
        cached: Option<&[u8]>,
        base: Option<&str>,
    ) -> Result<Self, LibraryError> {
        if let Some(manifest) = cached
            .and_then(|raw| serde_json::from_slice::<gallery::RemoteGalleryManifest>(raw).ok())
        {
            if manifest.provider == gallery::REMOTE_GALLERY_PROVIDER
                && manifest.work_id == id.to_string()
                && !manifest.pages.is_empty()
                && manifest.pages.iter().all(valid)
            {
                return Ok(Self::complete(manifest.pages));
            }
        }
        let pages = if let Some(base) = base {
            let client = VpsCatalogSource::new(base)?;
            match client.fetch_gallery_pages(id, Some(3)) {
                Ok((pages, true)) if !pages.is_empty() => pages,
                Ok((pages, false)) if !pages.is_empty() => {
                    return Ok(Self {
                        pages,
                        stream: Some((id, client)),
                        full: Default::default(),
                    });
                }
                _ => gallery::fetch_khentai_gallery(id, &client)?,
            }
        } else {
            gallery::parse_khentai_gallery(&gallery::fetch_gallery_html_direct(id)?)?
        };
        Ok(Self::complete(pages))
    }

    // A prefix is enough to start reading, but is never a page count.
    pub fn count(&self) -> Option<usize> {
        if self.stream.is_some() {
            self.full.get()?.as_ref().map(Vec::len)
        } else {
            Some(self.pages.len())
        }
    }

    pub fn page(&self, index: usize) -> Result<Vec<u8>, LibraryError> {
        let pages = match &self.stream {
            Some((id, client)) if index >= self.pages.len() => {
                // A single follow-up shares the server's in-flight work. It
                // never blocks the workers fetching the first spread.
                self.full
                    .get_or_init(|| match client.fetch_gallery_pages(*id, None) {
                        Ok((pages, true)) => Some(pages),
                        _ => gallery::fetch_khentai_gallery(*id, client).ok(),
                    })
                    .as_ref()
                    .ok_or(LibraryError::RemoteGalleryUnavailable)?
            }
            _ => &self.pages,
        };
        let p = pages.get(index).ok_or(LibraryError::MediaNotFound)?;
        if !valid(p) {
            return Err(LibraryError::InvalidRemoteGallery);
        }
        remote_media::fetch_remote_image(p)
    }
}

fn valid(p: &gallery::RemotePageDescriptor) -> bool {
    p.expires_at
        .is_none_or(|t| t > chrono::Utc::now().timestamp() + 60)
        && url::Url::parse(&p.url).is_ok_and(|url| {
            url.scheme() == "https"
                && url.username().is_empty()
                && url.password().is_none()
                && url.port_or_known_default() == Some(443)
                && url
                    .host_str()
                    .is_some_and(|h| h == "siam-cdn.net" || h.ends_with(".siam-cdn.net"))
        })
}

pub use super::catalog_review::{ReviewDecision, ReviewPage, ReviewWork};

impl super::MemoEditor {
    pub fn pc_review_pairs(&self, generate: bool) -> Result<ReviewPage, &'static str> {
        if generate {
            self.0.generate_catalog_review()
        } else {
            self.0.list_catalog_review()
        }
        .map_err(|_| "검토 목록 불러오기 실패 · 카탈로그 확인 필요")
    }

    pub fn pc_review_decide(&self, decision: ReviewDecision) -> Result<(), &'static str> {
        // Standalone edit leases can use a fresh Library for each action. Load
        // its persisted queue before checking the exact evidence token sent
        // by the window. The shared writer rechecks it in its transaction.
        self.pc_review_pairs(false)?;
        self.0
            .decide_catalog_review(decision)
            .map_err(|_| "결정 저장 실패 · 새로고침 후 후보 확인 필요")
    }
}

pub enum RecoveryAction {
    Preview,
    Remote(std::collections::BTreeSet<u64>),
    Exact(std::collections::BTreeMap<String, u64>),
    Select(super::models::MangaCatalogRecoverySelection),
}

impl super::MemoEditor {
    pub fn pc_recovery_preview(
        &self,
    ) -> Result<super::models::MangaCatalogRecoveryPreview, &'static str> {
        self.0
            .preview_manga_catalog_recovery()
            .map_err(|_| "목록 대조 실패 · 카탈로그 확인 필요")
    }

    pub fn pc_recover_manga(&self, command: RecoveryAction) -> Result<String, &'static str> {
        let result = match command {
            RecoveryAction::Preview => return Ok(String::new()),
            RecoveryAction::Remote(expected) => return self.pc_check_gallery_ids(expected),
            RecoveryAction::Exact(expected) => {
                super::manga::apply_checked_catalog_recovery(&self.0, Some(&expected))
            }
            RecoveryAction::Select(selection) => {
                self.0.apply_manga_catalog_recovery_selection(&[selection])
            }
        }
        .map_err(|_| "등록 실패 · 목록을 새로고침한 뒤 다시 확인")?;
        if result.matched_count == 0 {
            return Err("등록 대상 변경 · 목록 새로고침 필요");
        }
        Ok(format!(
            "작품 {}개 연결 · 새 북마크 {}개 · 기존 북마크 {}개",
            result.matched_count, result.created_bookmarks, result.existing_bookmarks
        ))
    }

    fn pc_check_gallery_ids(
        &self,
        expected: std::collections::BTreeSet<u64>,
    ) -> Result<String, &'static str> {
        let db = &self.0;
        let ids = db
            .missing_manga_catalog_recovery_gallery_ids()
            .map_err(|_| "로컬 ID 확인 실패")?;
        let ids = ids
            .into_iter()
            .filter(|id| expected.contains(id))
            .collect::<Vec<_>>();
        if ids.is_empty() {
            return Ok("원격 확인 대상 없음".into());
        }
        let base = db
            .cloud_sync_config()
            .ok()
            .and_then(|s| s.api_base_url)
            .ok_or("서버 주소 설정 필요")?;
        let source = VpsCatalogSource::new(&base).map_err(|_| "서버 주소 확인 필요")?;
        let token =
            super::credential::read_cloud_api_token_os().map_err(|_| "서버 인증 확인 필요")?;
        let path = db.root().join("catalogs/kdata.db");
        let mut imported = 0;
        let mut failed = 0;
        for (index, id) in ids.iter().enumerate() {
            let response =
                tauri::async_runtime::block_on(crate::catalog_source::retry_transient(|| {
                    source.fetch_search_page_bearer(id.checked_add(1), token.expose())
                }));
            let Ok(body) = response else {
                failed += ids.len() - index;
                break;
            };
            let previous = db.catalog_source_revision().ok().flatten();
            let found = super::catalog_update::import_targeted_work(&path, &body, *id);
            let _ = db.catalog_source_published(previous.as_deref());
            match found {
                Ok(true) => imported += 1,
                Ok(false) => {}
                Err(_) => {
                    failed += 1;
                }
            }
        }
        if imported > 0 {
            db.rebuild_catalog_suggestions()
                .map_err(|_| "원격 작품 반영 · 검색 제안 갱신 실패")?;
        }
        Ok(format!(
            "원격 ID {}개 · 가져옴 {}개 · 미확인 {}개 · 조회 실패 {}개",
            ids.len(),
            imported,
            ids.len() - imported - failed,
            failed
        ))
    }
}
