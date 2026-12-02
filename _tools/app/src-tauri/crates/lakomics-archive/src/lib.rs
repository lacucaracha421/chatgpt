pub mod actions;
pub mod probe;
pub mod scanner;
pub mod store;
pub mod thumbs;

pub use actions::{
    resolve_folder_open_path, resolve_item_media, resolve_item_open_path, resolve_safe_path,
    trash_entries, ArchiveMediaFile,
};
pub use probe::{fast_probe_mp4, probe_video_items, ArchiveItemProbe, VideoProbeMeta};
pub use scanner::scan_root;
pub use store::{
    add_root, list_root_folders, list_roots, list_tags, open_archive_db, query_listing,
    remove_root, rename_root, set_folder_favorite, set_folder_tags, set_items_favorite,
    set_items_tags, update_item_playback, ArchiveFolder, ArchiveItem, ArchiveListing, ArchiveQuery,
    ArchiveRoot, ArchiveScanReport, ArchiveTagCount, ArchiveTrashResult,
};
pub use thumbs::{load_or_generate_thumbnail, VideoThumbOutput};

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write_tiny_png(path: &std::path::Path) {
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([20, 120, 220, 255]));
        img.save(path).unwrap();
    }

    #[test]
    fn scans_nested_folders_incrementally_and_preserves_metadata_across_renames() {
        let lib_dir = tempfile::tempdir().unwrap();
        let ext_dir = tempfile::tempdir().unwrap();

        let deep = ext_dir.path().join("top/sub/leaf");
        fs::create_dir_all(&deep).unwrap();
        let img1 = deep.join("shot01.png");
        let img2 = ext_dir.path().join("top/shot02.png");
        write_tiny_png(&img1);
        let img2_alt = image::RgbaImage::from_pixel(24, 24, image::Rgba([200, 40, 80, 255]));
        img2_alt.save(&img2).unwrap();
        fs::write(deep.join("notes.txt"), b"ignore").unwrap();

        let mut conn = open_archive_db(lib_dir.path()).unwrap();
        let root = add_root(&conn, ext_dir.path(), Some("코스프레")).unwrap();
        let report1 = scan_root(&mut conn, &root.id).unwrap();
        assert!(report1.accessible);
        assert_eq!(report1.scanned_files, 2);
        assert_eq!(report1.added, 2);
        assert_eq!(report1.folders, 3);

        let report2 = scan_root(&mut conn, &root.id).unwrap();
        assert_eq!(report2.added, 0);
        assert_eq!(report2.updated, 0);
        assert_eq!(report2.removed, 0);

        let listing = query_listing(
            &conn,
            &ArchiveQuery {
                root_id: Some(root.id.clone()),
                folder_rel_path: Some("top/sub/leaf".into()),
                recursive: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(listing.items.len(), 1);
        let item_id = listing.items[0].id.clone();
        set_items_favorite(&conn, std::slice::from_ref(&item_id), true).unwrap();
        set_items_tags(
            &conn,
            std::slice::from_ref(&item_id),
            &["베스트".into()],
            &[],
        )
        .unwrap();
        update_item_playback(&conn, &item_id, Some(42_000), true).unwrap();

        let moved_dir = ext_dir.path().join("renamed");
        fs::create_dir_all(&moved_dir).unwrap();
        fs::rename(&img1, moved_dir.join("shot01-moved.png")).unwrap();

        let report3 = scan_root(&mut conn, &root.id).unwrap();
        assert_eq!(report3.relinked, 1);
        assert_eq!(report3.added, 0);

        let favs = query_listing(
            &conn,
            &ArchiveQuery {
                scope: Some("favorites".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(favs.items.len(), 1);
        assert_eq!(favs.items[0].id, item_id);
        assert_eq!(favs.items[0].rel_path, "renamed/shot01-moved.png");
        assert_eq!(favs.items[0].resume_ms, 42_000);
        assert_eq!(favs.items[0].tags, vec!["베스트".to_string()]);
    }

    #[test]
    fn offline_root_preserves_index_and_metadata() {
        let lib_dir = tempfile::tempdir().unwrap();
        let ext_parent = tempfile::tempdir().unwrap();
        let ext_root = ext_parent.path().join("videos");
        fs::create_dir_all(&ext_root).unwrap();
        write_tiny_png(&ext_root.join("cover.png"));

        let mut conn = open_archive_db(lib_dir.path()).unwrap();
        let root = add_root(&conn, &ext_root, Some("영상")).unwrap();
        let r1 = scan_root(&mut conn, &root.id).unwrap();
        assert_eq!(r1.added, 1);

        fs::remove_dir_all(&ext_root).unwrap();
        let r2 = scan_root(&mut conn, &root.id).unwrap();
        assert!(!r2.accessible);

        let listing = query_listing(
            &conn,
            &ArchiveQuery {
                root_id: Some(root.id.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!listing.root_accessible);
        assert_eq!(listing.items.len(), 1);
    }

    #[test]
    fn rejects_path_traversal_and_generates_webp_thumbnail() {
        let lib_dir = tempfile::tempdir().unwrap();
        let ext_dir = tempfile::tempdir().unwrap();
        write_tiny_png(&ext_dir.path().join("a.png"));

        assert!(resolve_safe_path(ext_dir.path(), "../secret.png").is_err());
        assert!(resolve_safe_path(ext_dir.path(), "a.png").is_ok());

        let mut conn = open_archive_db(lib_dir.path()).unwrap();
        let root = add_root(&conn, ext_dir.path(), None).unwrap();
        scan_root(&mut conn, &root.id).unwrap();
        let listing = query_listing(
            &conn,
            &ArchiveQuery {
                root_id: Some(root.id),
                ..Default::default()
            },
        )
        .unwrap();
        let id = &listing.items[0].id;

        let thumb = load_or_generate_thumbnail(lib_dir.path(), id, |_, _, _| {
            Err("unexpected video callback".into())
        })
        .unwrap();
        assert!(thumb.starts_with(&[0xFF, 0xD8]) || thumb.starts_with(b"RIFF"));
        let media = resolve_item_media(lib_dir.path(), id).unwrap();
        assert_eq!(media.media_kind, "image");
        assert_eq!(media.mime, "image/png");
        assert!(media.length > 0);
    }
}
