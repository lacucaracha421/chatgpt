use std::path::Path;

use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    archive::{
        self, ArchiveFolder, ArchiveItemProbe, ArchiveListing, ArchiveQuery, ArchiveRoot,
        ArchiveScanReport, ArchiveTagCount, ArchiveTrashResult,
    },
    library::models::IngestOutcome,
};

use super::{background_task_error, current_required, AppState, CommandError};

fn archive_err(message: String) -> CommandError {
    CommandError {
        code: "archive_error",
        message,
    }
}

#[tauri::command]
pub async fn archive_list_roots(state: State<'_, AppState>) -> Result<Vec<ArchiveRoot>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::list_roots(&conn).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_add_root(
    root_path: String,
    label: Option<String>,
    state: State<'_, AppState>,
) -> Result<ArchiveRoot, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        let root = archive::add_root(&conn, Path::new(&root_path), label.as_deref())
            .map_err(archive_err)?;
        let _ = archive::scan_root(&mut conn, &root.id);
        let roots = archive::list_roots(&conn).map_err(archive_err)?;
        Ok(roots.into_iter().find(|r| r.id == root.id).unwrap_or(root))
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_rename_root(
    root_id: String,
    label: String,
    state: State<'_, AppState>,
) -> Result<ArchiveRoot, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::rename_root(&conn, &root_id, &label).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_remove_root(
    root_id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::remove_root(&conn, library.root(), &root_id).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_scan_root(
    root_id: String,
    state: State<'_, AppState>,
) -> Result<ArchiveScanReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::scan_root(&mut conn, &root_id).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_list_root_folders(
    root_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ArchiveFolder>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::list_root_folders(&conn, &root_id).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_list_tags(
    state: State<'_, AppState>,
) -> Result<Vec<ArchiveTagCount>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::list_tags(&conn).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_query_listing(
    query: ArchiveQuery,
    state: State<'_, AppState>,
) -> Result<ArchiveListing, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::query_listing(&conn, &query).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_probe_video_items(
    item_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ArchiveItemProbe>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        archive::probe_video_items(library.root(), &item_ids).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_set_items_favorite(
    item_ids: Vec<String>,
    favorite: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::set_items_favorite(&conn, &item_ids, favorite).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_set_folder_favorite(
    folder_id: String,
    favorite: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::set_folder_favorite(&conn, &folder_id, favorite).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_update_item_playback(
    item_id: String,
    resume_ms: Option<i64>,
    mark_opened: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::update_item_playback(&conn, &item_id, resume_ms, mark_opened).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_set_items_tags(
    item_ids: Vec<String>,
    add: Vec<String>,
    remove: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::set_items_tags(&conn, &item_ids, &add, &remove).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_set_folder_tags(
    folder_id: String,
    add: Vec<String>,
    remove: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let conn = archive::open_archive_db(library.root()).map_err(archive_err)?;
        archive::set_folder_tags(&conn, &folder_id, &add, &remove).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_trash_entries(
    item_ids: Vec<String>,
    folder_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<ArchiveTrashResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        archive::trash_entries(library.root(), &item_ids, &folder_ids).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_import_to_library(
    item_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<IngestOutcome>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        archive::import_items_to_library(&library, &item_ids).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn archive_open_external(
    item_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    let path = tauri::async_runtime::spawn_blocking(move || {
        archive::resolve_item_open_path(library.root(), &item_id).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())??;

    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| archive_err(format!("외부 앱으로 열지 못했습니다: {e}")))
}

#[tauri::command]
pub async fn archive_reveal_item(
    item_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    let path = tauri::async_runtime::spawn_blocking(move || {
        archive::resolve_item_open_path(library.root(), &item_id).map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())??;

    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| archive_err(format!("폴더에서 열지 못했습니다: {e}")))
}

#[tauri::command]
pub async fn archive_reveal_folder(
    root_id: String,
    folder_rel_path: Option<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    let path = tauri::async_runtime::spawn_blocking(move || {
        archive::resolve_folder_open_path(library.root(), &root_id, folder_rel_path.as_deref())
            .map_err(archive_err)
    })
    .await
    .map_err(|_| background_task_error())??;

    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| archive_err(format!("폴더를 열지 못했습니다: {e}")))
}
