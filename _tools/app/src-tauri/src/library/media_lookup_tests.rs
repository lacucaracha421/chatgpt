use rusqlite::params;

use super::{error::LibraryError, Library, MediaVariant};

const ASSET_ID: &str = "00000000-0000-4000-8000-000000000001";
const REVIEW_ID: &str = "00000000-0000-4000-8000-000000000003";
const TRASH_ID: &str = "00000000-0000-4000-8000-000000000004";

fn read(library: &Library, id: &str, variant: MediaVariant) -> Option<Vec<u8>> {
    match library.resolve_media(id, variant) {
        Ok(mut media) => {
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut media.file, &mut bytes).unwrap();
            assert_eq!(bytes.len() as u64, media.length);
            Some(bytes)
        }
        Err(LibraryError::AssetNotFound) => None,
        Err(error) => panic!("{error}"),
    }
}

fn insert_asset(
    library: &Library,
    id: &str,
    relative_path: &str,
    thumbnail_relative_path: &str,
    status: &str,
) {
    library
        .connection()
        .unwrap()
        .execute(
            "INSERT INTO assets (
                id, content_hash, media_kind, original_name, relative_path,
                thumbnail_relative_path, byte_size, width, height, collected_at, status
             ) VALUES (?1, ?2, 'image', 'image.png', ?3, ?4, 11, 4, 3, ?5, ?6)",
            params![
                id,
                format!("hash-{id}"),
                relative_path,
                thumbnail_relative_path,
                "2026-07-30T00:00:00Z",
                status,
            ],
        )
        .unwrap();
}

fn set_thumbnail(library: &Library, id: &str, relative_path: &str, bytes: &[u8]) {
    let path = library.root().join(relative_path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
    library
        .connection()
        .unwrap()
        .execute(
            "UPDATE assets SET thumbnail_relative_path = ?2 WHERE id = ?1",
            params![id, relative_path],
        )
        .unwrap();
}

#[test]
fn asset_and_thumbnail_are_read_with_their_types_and_trash_stays_hidden() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path().join("library")).unwrap();
    for (id, status) in [(ASSET_ID, "normal"), (REVIEW_ID, "review"), (TRASH_ID, "trash")] {
        let asset = format!("assets/{id}.png");
        insert_asset(&library, id, &asset, "unset", status);
        set_thumbnail(&library, id, &format!("thumbnails/{id}.webp"), b"thumbnail");
        std::fs::write(library.root().join(asset), b"original").unwrap();
        let visible = status != "trash";
        assert_eq!(read(&library, id, MediaVariant::Asset), visible.then(|| b"original".to_vec()), "{status}");
        assert_eq!(read(&library, id, MediaVariant::Thumbnail), visible.then(|| b"thumbnail".to_vec()), "{status}");
    }
    assert_eq!(library.resolve_media(ASSET_ID, MediaVariant::Asset).unwrap().mime, "image/png");
    assert_eq!(library.resolve_media(ASSET_ID, MediaVariant::Thumbnail).unwrap().mime, "image/webp");
    assert_eq!(read(&library, "missing", MediaVariant::Asset), None);
}

#[test]
fn resolve_media_rejects_a_canonical_path_outside_the_library_root() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path().join("library")).unwrap();
    std::fs::write(temp.path().join("outside.png"), b"outside bytes").unwrap();
    insert_asset(
        &library,
        ASSET_ID,
        "../outside.png",
        "thumbnails/missing.webp",
        "normal",
    );

    let error = library
        .resolve_media(ASSET_ID, MediaVariant::Asset)
        .unwrap_err();

    assert!(matches!(error, LibraryError::UnsafeMediaPath));
}

#[test]
fn thumbnail_lookups_read_the_current_row_on_every_request() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path().join("library")).unwrap();
    insert_asset(&library, ASSET_ID, "assets/a.png", "thumbnails/aa/old.webp", "normal");
    set_thumbnail(&library, ASSET_ID, "thumbnails/aa/old.webp", b"old");
    assert_eq!(read(&library, ASSET_ID, MediaVariant::Thumbnail).unwrap(), b"old");

    // A replaced thumbnail is served from the next request on.
    set_thumbnail(&library, ASSET_ID, "thumbnails/aa/new.webp", b"new");
    assert_eq!(read(&library, ASSET_ID, MediaVariant::Thumbnail).unwrap(), b"new");

    // Trash hides it at once; restore brings it back.
    library.trash_assets(&[ASSET_ID.to_owned()]).unwrap();
    assert_eq!(read(&library, ASSET_ID, MediaVariant::Thumbnail), None);
    library.restore_assets(&[ASSET_ID.to_owned()]).unwrap();
    assert_eq!(read(&library, ASSET_ID, MediaVariant::Thumbnail).unwrap(), b"new");

    // Review keeps it, any other status hides it, and a deleted row is gone.
    for (status, expected) in [
        ("review", true),
        ("trash", false),
        ("normal", true),
    ] {
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE assets SET status = ?2 WHERE id = ?1",
                params![ASSET_ID, status],
            )
            .unwrap();
        assert_eq!(read(&library, ASSET_ID, MediaVariant::Thumbnail).is_some(), expected, "{status}");
    }
    library
        .connection()
        .unwrap()
        .execute("DELETE FROM assets WHERE id = ?1", [ASSET_ID])
        .unwrap();
    assert_eq!(read(&library, ASSET_ID, MediaVariant::Thumbnail), None);
    // The reads reuse a bounded set of connections instead of opening one each.
    assert_eq!(library.media_reads_idle(), 1);
}

#[test]
fn thumbnail_lookups_do_not_wait_for_the_database_lock_or_see_uncommitted_rows() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path().join("library")).unwrap();
    insert_asset(&library, ASSET_ID, "assets/a.png", "thumbnails/old.webp", "normal");
    set_thumbnail(&library, ASSET_ID, "thumbnails/old.webp", b"old");
    std::fs::write(library.root().join("thumbnails/new.webp"), b"new").unwrap();

    // Hold the database lock inside an open write transaction that replaces the thumbnail.
    let mut connection = library.connection().unwrap();
    let transaction = connection.transaction().unwrap();
    transaction
        .execute(
            "UPDATE assets SET thumbnail_relative_path = 'thumbnails/new.webp' WHERE id = ?1",
            [ASSET_ID],
        )
        .unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let sender = sender.clone();
            let library = &library;
            scope.spawn(move || sender.send(read(library, ASSET_ID, MediaVariant::Thumbnail)).unwrap());
        }
        for _ in 0..4 {
            let response = receiver
                .recv_timeout(std::time::Duration::from_secs(10))
                .expect("a thumbnail lookup waited for the database lock");
            assert_eq!(response.unwrap(), b"old");
        }
    });
    transaction.commit().unwrap();
    drop(connection);
    assert_eq!(read(&library, ASSET_ID, MediaVariant::Thumbnail).unwrap(), b"new");
}
