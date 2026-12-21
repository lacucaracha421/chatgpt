//! Explicit one-shot operations only. Scheduling and credential handling
//! remain with the existing publication and verification services.
use super::MemoEditor;
use crate::{
    cloud::{collection_authority_verify::VerifyError, publication::PublishProgress},
    library::error::LibraryError,
};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn error(e: LibraryError) -> String {
    match e {
        LibraryError::CloudSyncHeld => "이 PC의 송신 보류 중",
        LibraryError::CloudCredentialNotConfigured => "서버 키 설정 필요",
        LibraryError::CloudUnauthorized => "서버 키 또는 권한 확인 필요",
        _ => "작업 실패 · 연결과 서버 상태 확인 필요",
    }
    .into()
}
fn report_text(report: &Value) -> String {
    match report["verdict"].as_str() {
        Some("lossless") => "컬렉션 점검 완료 · 누락 없음".into(),
        Some("blocked") => "점검 보류 · 보고서에서 사유 확인 필요".into(),
        Some(_) if report["diffs"]["total"].is_number() => {
            let works = &report["works"];
            let lists = ["missing", "unknown", "typeMismatch"]
                .map(|key| works[key].as_array().map_or(0, Vec::len));
            let sampled = lists.iter().any(|n| *n >= 20);
            let counts = [
                &report["diffs"]["total"],
                &report["people"]["diffs"],
                &report["artworks"]["originalMissing"],
                &report["artworks"]["unconfirmedBlobs"],
            ];
            let total = counts
                .into_iter()
                .filter_map(Value::as_u64)
                .fold(lists.iter().sum::<usize>() as u64, u64::saturating_add);
            format!(
                "컬렉션 차이 {total}건{} · 보고서 확인 필요",
                if sampled { " 이상" } else { "" }
            )
        }
        _ => "점검 결과는 보고서에서 확인".into(),
    }
}
fn directory() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("com.lakomics.desktop"))
        .ok_or_else(|| "앱 데이터 폴더 확인 필요".into())
}

fn checked_path(root: &Path, path: &Path) -> Option<PathBuf> {
    let directory = root.join("collection-authority").canonicalize().ok()?;
    if directory.parent() != Some(root.canonicalize().ok()?.as_path()) {
        return None;
    }
    let actual = path.canonicalize().ok()?;
    let name = actual.file_name()?.to_str()?;
    if actual.parent() != Some(directory.as_path())
        || !actual.is_file()
        || !name.starts_with("verify-")
        || !name.ends_with(".json")
    {
        return None;
    }
    Some(actual)
}

impl MemoEditor {
    pub fn pc_checked_report(path: &Path) -> Result<PathBuf, String> {
        checked_path(&directory()?, path).ok_or_else(|| "저장된 점검 보고서 확인 필요".into())
    }

    pub fn pc_cloud_job(
        &self,
        op: &str,
        expected: &str,
        progress: impl Fn(&str, u64, Option<u64>, &str) + Sync,
    ) -> Result<(String, Option<PathBuf>), String> {
        let library = &self.0;
        let config = library.cloud_sync_config().map_err(error)?;
        if expected.is_empty() || config.api_base_url.as_deref() != Some(expected) {
            return Err("대상 서버가 변경됨 · 설정 다시 열기 필요".into());
        }
        let update = |p: PublishProgress| progress(p.phase, p.completed, p.total, p.unit);
        match op {
            "verify" => {
                let result = library
                    .verify_collection_authority_baseline(&directory()?, &update)
                    .map_err(|e| match e {
                        VerifyError::Library(e) => error(e),
                        VerifyError::Http(401 | 403) => "서버 키 또는 점검 권한 확인 필요".into(),
                        VerifyError::Http(404) => "서버에서 이전 점검 미지원".into(),
                        VerifyError::Http(_) => "서버 점검 요청 실패".into(),
                        VerifyError::TooLarge => "점검 자료 크기 제한 초과".into(),
                        VerifyError::Save => "보고서 저장 실패".into(),
                        VerifyError::Busy => "컬렉션 점검 진행 중".into(),
                    })?;
                let path = Self::pc_checked_report(Path::new(&result.report_path))?;
                Ok((report_text(&result.report), Some(path)))
            }
            "catalog" => {
                let result = library.push_cloud_catalog(&update).map_err(error)?;
                Ok((
                    format!("카탈로그 게시 완료 · 작품 {}개", result.works),
                    None,
                ))
            }
            "characters" => {
                let result = library.push_cloud_characters(&update).map_err(error)?;
                Ok((
                    format!("모바일 캐릭터 게시 완료 · 보기 {}개", result.nodes),
                    None,
                ))
            }
            _ => Err("지원하지 않는 게시 작업".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pc_report_requires_the_collection_report_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("collection-authority");
        std::fs::create_dir(&folder).unwrap();
        let report = folder.join("verify-fixture.json");
        std::fs::write(&report, b"{}").unwrap();
        assert!(checked_path(dir.path(), &report).is_some());
        let other = dir.path().join("verify-fixture.json");
        std::fs::rename(report, &other).unwrap();
        assert!(checked_path(dir.path(), &other).is_none());
    }
}
