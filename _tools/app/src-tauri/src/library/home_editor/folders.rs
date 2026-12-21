//! Native setup and exclusive recovery must not start ingestion workers.
use super::super::{Library, LibraryLease, db};
use std::{fs, path::Path};

impl Library {
    pub fn create_pc_folder(root: &Path) -> Result<(), &'static str> {
        let _lease = LibraryLease::acquire(root).map_err(|_| "라이브러리 폴더 사용 중")?;
        for file in fs::read_dir(root).map_err(|_| "폴더 확인 실패")? {
            if file.map_err(|_| "폴더 확인 실패")?.file_name() != ".lakomics.lock" {
                return Err("새 라이브러리는 빈 폴더만 사용 가능");
            }
        }
        for name in [
            "assets",
            "thumbnails",
            "backups",
            "video-media",
            "work-artwork",
        ] {
            fs::create_dir(root.join(name)).map_err(|_| "라이브러리 하위 폴더 생성 실패")?;
        }
        db::initialize_database(&root.join("library.sqlite"))
            .map_err(|_| "라이브러리 DB 생성 실패")?;
        Ok(())
    }
}

use super::MemoEditor;
use crate::library::{restore_guard, backup, error::LibraryError};
use serde_json::{json, Value};

fn recovery_error(e: LibraryError) -> &'static str {
    match e {
        LibraryError::RestoreAuthorityActive { .. } => "서버 관리 데이터가 있어 전체 복원 불가",
        LibraryError::RestoreAuthorityUnknown => "서버 관리 여부 확인 실패 · 복원 중단",
        LibraryError::InvalidBackup => "복원 지점 확인 필요",
        LibraryError::CloudMetadataBackupNotFound => "서버에 복원 지점 없음",
        LibraryError::RestoreFailed { .. } => {
            "복구 중단 · 라이브러리를 열기 전에 복원 상태 확인 필요"
        }
        _ => "백업 또는 복원 실패 · 현재 라이브러리와 서버 연결 확인 필요",
    }
}

impl MemoEditor {
    pub fn pc_backups(&self, server: bool) -> Result<Value, &'static str> {
        let lib = &self.0;
        let library = lib.library_id().map_err(recovery_error)?;
        let blocked = {
            let db = lib.connection().map_err(recovery_error)?;
            !restore_guard::adopted_domains(&db)
                .map_err(|_| "서버 관리 여부 확인 실패")?
                .is_empty()
        };
        let endpoint = if server {
            lib.cloud_sync_config()
                .map_err(recovery_error)?
                .api_base_url
        } else {
            None
        };
        let files = lib.list_backups().map_err(recovery_error)?;
        Ok(json!({"library":library,"blocked":blocked,"server":endpoint,"files":files}))
    }

    pub fn pc_save_backup(
        &self,
        expected: &str,
        server: Option<&str>,
    ) -> Result<String, &'static str> {
        let lib = &self.0;
        if lib.library_id().map_err(recovery_error)? != expected {
            return Err("라이브러리 변경됨 · 다시 확인 필요");
        }
        if let Some(endpoint) = server {
            if endpoint.is_empty()
                || lib
                    .cloud_sync_config()
                    .map_err(recovery_error)?
                    .api_base_url
                    .as_deref()
                    != Some(endpoint)
            {
                return Err("대상 서버 변경됨 · 연결 설정 확인 필요");
            }
            let bytes = lib.push_cloud_metadata_backup().map_err(recovery_error)?;
            Ok(format!(
                "서버 백업 완료 · {:.1} MiB",
                bytes as f64 / 1048576.0
            ))
        } else {
            lib.force_daily_backup(chrono::Utc::now())
                .map_err(recovery_error)?
                .ok_or("백업 파일 확인 필요")?;
            Ok("로컬 백업 완료".into())
        }
    }

    /// Called only by the new process after the old process released its
    /// handles. No media reader or background scheduler has started yet.
    pub fn pc_recover(root: &Path, request: &Value) -> Result<String, &'static str> {
        let canonical = root
            .canonicalize()
            .map_err(|_| "라이브러리 폴더 확인 필요")?;
        let file = canonical.join("library.sqlite");
        if file.canonicalize().ok().as_ref() != Some(&file) {
            return Err("라이브러리 파일 확인 필요");
        }
        let lease = std::sync::Arc::new(
            LibraryLease::acquire(root).map_err(|_| "라이브러리 사용 중 · 복원 중단")?,
        );
        backup::check_interrupted_restore(root).map_err(recovery_error)?;
        let lib = Library::from_lease(root.into(), canonical, lease);
        if request["library"].as_str() != Some(lib.library_id().map_err(recovery_error)?.as_str()) {
            return Err("라이브러리 변경됨 · 복원 중단");
        }
        match request["kind"].as_str() {
            Some("local") => {
                let chosen = &request["file"];
                let id = chosen["id"].as_str().ok_or("복원 지점 확인 필요")?;
                let matches = lib
                    .list_backups()
                    .map_err(recovery_error)?
                    .iter()
                    .any(|item| item.id == id && json!(item) == *chosen);
                if !matches {
                    return Err("선택한 복원 지점 변경됨 · 다시 확인 필요");
                }
                lib.restore_backup(id).map_err(recovery_error)?;
                Ok("선택한 시점으로 복원 완료 · 이전 상태는 복원 전 백업에 보관".into())
            }
            Some("server") => {
                let expected = request["server"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or("대상 서버 확인 필요")?;
                let settings = super::machine_settings().ok_or("PC 연결 설정 확인 필요")?;
                lib.use_machine_settings(settings);
                if lib
                    .cloud_sync_config()
                    .map_err(recovery_error)?
                    .api_base_url
                    .as_deref()
                    != Some(expected)
                {
                    return Err("대상 서버 변경됨 · 복원 중단");
                }
                let result = lib
                    .restore_cloud_library_from_server()
                    .map_err(recovery_error)?;
                Ok(format!(
                    "서버 복원 완료 · 원본 {}개 · 미리보기 {}개 · 건너뜀 {}개 · 수신 불가 {}개",
                    result.originals_restored,
                    result.thumbnails_restored,
                    result.files_skipped,
                    result.files_unavailable
                ))
            }
            _ => Err("복원 지점 확인 필요"),
        }
    }
}
