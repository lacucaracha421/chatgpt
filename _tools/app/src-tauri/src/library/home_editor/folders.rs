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
