use std::path::{Path, PathBuf};

pub use lakomics_archive::{
    add_root, list_root_folders, list_roots, list_tags, open_archive_db, query_listing,
    remove_root, rename_root, resolve_folder_open_path, resolve_item_open_path, scan_root,
    set_folder_favorite, set_folder_tags, set_items_favorite, set_items_tags,
    update_item_playback, ArchiveFolder, ArchiveItemProbe, ArchiveListing, ArchiveQuery,
    ArchiveRoot, ArchiveScanReport, ArchiveTagCount, ArchiveTrashResult,
};

use crate::library::{
    manga::manga_import,
    models::{ImportSource, IngestMediaRequest, IngestOutcome},
    video_media, Library, MediaResponse,
};

pub fn load_or_generate_thumbnail(library_root: &Path, item_id: &str) -> Result<Vec<u8>, String> {
    lakomics_archive::load_or_generate_thumbnail(library_root, item_id, |path, ext, existing_dur| {
        let fast_meta = if existing_dur.unwrap_or(0) <= 0
            && matches!(ext, "mp4" | "m4v" | "mov")
        {
            lakomics_archive::fast_probe_mp4(path)
        } else {
            None
        };
        let effective_dur = existing_dur
            .filter(|&d| d > 0)
            .or_else(|| fast_meta.as_ref().and_then(|m| m.duration_ms));
        let seek_ms = effective_dur
            .filter(|&d| d > 2_000)
            .map(|d| ((d as u64) / 10).clamp(1_000, 15_000))
            .unwrap_or(1_500);

        let bytes = video_media::render_video_frame_jpeg(path, seek_ms)
            .ok()
            .filter(|b| !b.is_empty())
            .or_else(|| {
                video_media::render_video_frame_jpeg(path, 0)
                    .ok()
                    .filter(|b| !b.is_empty())
            })
            .ok_or_else(|| "영상 썸네일 생성 실패".to_string())?;

        Ok(lakomics_archive::VideoThumbOutput {
            bytes,
            width: fast_meta.as_ref().and_then(|m| m.width),
            height: fast_meta.as_ref().and_then(|m| m.height),
            duration_ms: fast_meta.as_ref().and_then(|m| m.duration_ms),
        })
    })
}

pub fn probe_video_items(
    library_root: &Path,
    item_ids: &[String],
) -> Result<Vec<ArchiveItemProbe>, String> {
    lakomics_archive::probe_video_items(library_root, item_ids, |path, ext| {
        video_media::probe_video(path, ext)
            .ok()
            .map(|p| lakomics_archive::VideoProbeMeta {
                width: (p.width > 0).then_some(p.width as i64),
                height: (p.height > 0).then_some(p.height as i64),
                duration_ms: (p.duration_ms > 0).then_some(p.duration_ms as i64),
            })
    })
}

pub fn resolve_item_media(
    library_root: &Path,
    item_id: &str,
) -> Result<(MediaResponse, String), String> {
    let media = lakomics_archive::resolve_item_media(library_root, item_id)?;
    Ok((
        MediaResponse {
            file: media.file,
            length: media.length,
            mime: media.mime,
        },
        media.media_kind,
    ))
}

pub fn trash_entries(
    library_root: &Path,
    item_ids: &[String],
    folder_ids: &[String],
) -> Result<ArchiveTrashResult, String> {
    lakomics_archive::trash_entries(library_root, item_ids, folder_ids, manga_import::trash_path)
}

pub fn import_items_to_library(
    library: &Library,
    item_ids: &[String],
) -> Result<Vec<IngestOutcome>, String> {
    let library_root = library.root();
    let mut paths = Vec::with_capacity(item_ids.len());
    for id in item_ids {
        paths.push(resolve_item_open_path(library_root, id)?);
    }
    let batch_id = format!("archive:{}", uuid::Uuid::new_v4());
    let mut outcomes = Vec::with_capacity(paths.len());
    for path in paths {
        let outcome = library
            .ingest_media(IngestMediaRequest {
                source_path: PathBuf::from(path),
                classification_id: None,
                source_url: None,
                collected_at: None,
                replace_duplicate_metadata: false,
                source_published_at: None,
                creator_name: None,
                creator_handle: None,
                creator_url: None,
                import_source: ImportSource::Direct,
                import_batch_id: batch_id.clone(),
            })
            .map_err(|e| e.to_string())?;
        outcomes.push(outcome);
    }
    Ok(outcomes)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use tauri::http::{Method, StatusCode};

    use super::*;

    #[test]
    fn serves_archive_thumb_and_range_media_via_protocol() {
        let lib_dir = tempfile::tempdir().unwrap();
        let library = crate::library::Library::open(lib_dir.path()).unwrap();
        let ext_dir = tempfile::tempdir().unwrap();
        let video_path = ext_dir.path().join("clip.mp4");
        fs::write(&video_path, vec![0x42u8; 64]).unwrap();
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([20, 120, 220, 255]));
        img.save(ext_dir.path().join("pic.png")).unwrap();

        let mut conn = open_archive_db(library.root()).unwrap();
        let root = add_root(&conn, ext_dir.path(), Some("mix")).unwrap();
        scan_root(&mut conn, &root.id).unwrap();
        let listing = query_listing(
            &conn,
            &ArchiveQuery {
                root_id: Some(root.id),
                ..Default::default()
            },
        )
        .unwrap();
        let pic = listing
            .items
            .iter()
            .find(|i| i.file_name == "pic.png")
            .unwrap();
        let clip = listing
            .items
            .iter()
            .find(|i| i.file_name == "clip.mp4")
            .unwrap();

        let thumb_res = crate::media_protocol::media_response_with_range(
            Some(&library),
            &Method::GET,
            &format!("/archive-thumb/{}", pic.id),
            None,
        );
        assert_eq!(thumb_res.status(), StatusCode::OK);
        assert!(thumb_res.body().starts_with(&[0xFF, 0xD8]) || thumb_res.body().starts_with(b"RIFF"));

        let full_img_res = crate::media_protocol::media_response_with_range(
            Some(&library),
            &Method::GET,
            &format!("/archive-media/{}", pic.id),
            None,
        );
        assert_eq!(full_img_res.status(), StatusCode::OK);
        assert_eq!(
            full_img_res.headers().get("cache-control").unwrap(),
            "private, max-age=3600"
        );

        let preview_img_res = crate::media_protocol::media_response_with_range(
            Some(&library),
            &Method::GET,
            &format!("/archive-preview/{}/2560", pic.id),
            None,
        );
        assert_eq!(preview_img_res.status(), StatusCode::OK);
        assert_eq!(
            preview_img_res.headers().get("cache-control").unwrap(),
            "private, max-age=300"
        );
        let preview_video_res = crate::media_protocol::media_response_with_range(
            Some(&library),
            &Method::GET,
            &format!("/archive-preview/{}/2560", clip.id),
            None,
        );
        assert_eq!(preview_video_res.status(), StatusCode::NOT_FOUND);

        let head_res = crate::media_protocol::media_response_with_range(
            Some(&library),
            &Method::HEAD,
            &format!("/archive-media/{}", clip.id),
            None,
        );
        assert_eq!(head_res.status(), StatusCode::OK);
        assert_eq!(head_res.headers().get("content-length").unwrap(), "64");
        assert!(head_res.body().is_empty());

        let range_res = crate::media_protocol::media_response_with_range(
            Some(&library),
            &Method::GET,
            &format!("/archive-media/{}", clip.id),
            Some("bytes=0-15"),
        );
        assert_eq!(range_res.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(range_res.body().len(), 16);
        assert_eq!(
            range_res.headers().get("content-range").unwrap(),
            "bytes 0-15/64"
        );

        let bad_res = crate::media_protocol::media_response_with_range(
            Some(&library),
            &Method::GET,
            "/archive-media/not-a-uuid",
            None,
        );
        assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);
    }
}
