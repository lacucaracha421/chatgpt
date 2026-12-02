pub(crate) mod somi;
use crate::library::manga_index::{
    MangaFolderPurgeResult, MangaFrequentIndex, MangaIndexIdentity, MangaLocalIndex,
};
#[cfg(target_os = "linux")]
mod linux_drag;
use std::sync::RwLock;
use std::sync::Arc;
#[cfg(windows)]
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, State};
#[cfg(windows)]
use tauri::Emitter;

use crate::{
    catalog_transport::CatalogTransport,
    cloud::models::CloudSyncConfig,
    library::{
        book_migration::{BookImportPlan, BookMigrationReport},
        catalog_provider::CatalogWorkIdentity,
        catalog_update::{self, CatalogUpdateState},
        credential,
        error::LibraryError,
        legacy_package_migration::{
            self, LegacyPackageMigrationPlan, LegacyPackageMigrationReport, LegacyPackagePaths,
        },
        metadata_import::{self, MetadataImportPlan},
        models::{
            AladinApplyRequest, AladinConnection, AladinSeriesCandidate,
            AlbumEntry, AssetAlbumPatch, AssetCollectionPatch, AssetCursor, AssetDateBucket,
            AssetDateBucketQuery, AssetMetadataPatch, AssetPage, AssetQuery, AssetSummary,
            CatalogBlockedTag, CatalogLanguage, CatalogSearchPage, CatalogSearchQuery,
            CatalogStatus, CatalogSuggestion, CatalogUpdateResult, CatalogUpdateStopReason,
            CatalogVisibilityPolicy, CatalogWorkDetail, ClassificationEntry, CollectionCover,
            CollectionSummary, CollectionVolume, CreateAlbum, CreateClassification,
            CreateCollection, ImageSimilarityScan, IngestMediaRequest, IngestOutcome,
            LibrarySummary, MangaCatalogRecoveryApplyResult, MangaCatalogRecoveryPreview,
            MangaCatalogRecoveryRemoteResult, MangaCatalogRecoverySelection, MangaDexApplyRequest,
            MangaDexConnection, MangaDexSearchResult, MangaDexVolumeSyncResult,
            MangaDexWorkPreview, MangaSeries, MetadataBackup, PurgeSummary, ReleaseWatchEvent,
            ReleaseWatchRunResult, ReleaseWatchRunStopReason, ReleaseWatchStatus,
            RemoteReadingProgress, ResolvedGallery, SetAssetClassification,
            SimilarityDecisionRequest, SimilarityIndexProgress,
            SimilarityReviewPage, TrashPage, TrashPolicy, UpdateCollection,
            VideoPreparationProgress, VolumeImportProgress,
            WorkArtworkSummary,
        },
        Library,
    },
};

use crate::library::models::{
    IgdbApplyRequest, IgdbArtworkReplaceRequest, IgdbConnection, IgdbCredentialStatus,
    IgdbGamePreview, IgdbSearchResult, TmdbApplyRequest, TmdbArtworkReplaceRequest, TmdbConnection,
    TmdbCredentialStatus, TmdbMoviePreview, TmdbSearchResult,
};

pub(crate) mod characters;
pub(crate) mod nl_search;
pub(crate) mod av;
pub(crate) mod av_link;
pub(crate) mod video_similarity;
pub(crate) mod release_calendar;
pub(crate) mod artists;
pub(crate) mod auto_tags;
pub(crate) mod tagger_review;
pub(crate) mod character_suggestions;
pub(crate) mod home;
pub(crate) mod cards;
pub(crate) mod folder_pins;
pub(crate) mod favorite_characters;
pub(crate) mod clipboard_image;
pub(crate) mod home_media;
pub(crate) mod launchbox;
pub(crate) mod archive;

#[tauri::command]
pub async fn asset_image_text(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<Option<crate::library::image_text::AssetImageText>, CommandError> {
    image_text_command(current_required(state)?, asset_id, false).await
}

#[tauri::command]
pub async fn refresh_asset_image_text(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<Option<crate::library::image_text::AssetImageText>, CommandError> {
    image_text_command(current_required(state)?, asset_id, true).await
}

async fn image_text_command(
    library: Library,
    asset_id: String,
    refresh: bool,
) -> Result<Option<crate::library::image_text::AssetImageText>, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        if refresh {
            library.refresh_asset_image_text(&asset_id)
        } else {
            library.asset_image_text(&asset_id)
        }
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[cfg(test)]
mod image_text_command_tests {
    use super::*;

    #[test]
    fn image_text_commands_return_local_and_refresh_without_cloud() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        library.connection().unwrap().execute("INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at) VALUES('a','a','image','a','a','a',1,1,1,'t')", []).unwrap();
        let text = crate::library::image_text::validate(
            &serde_json::json!([{"original":"hello", "korean":"안녕"}]),
        )
        .unwrap();
        library.store_asset_image_text("a", &text).unwrap();
        for refresh in [false, true] {
            assert_eq!(
                tauri::async_runtime::block_on(image_text_command(
                    library.clone(),
                    "a".into(),
                    refresh
                ))
                .unwrap(),
                Some(text.clone())
            );
            assert_eq!(
                tauri::async_runtime::block_on(image_text_command(
                    library.clone(),
                    "missing".into(),
                    refresh
                ))
                .unwrap(),
                None
            );
        }
    }
}

#[tauri::command]
pub async fn inspect_metadata_import(folder: String) -> Result<MetadataImportPlan, CommandError> {
    tauri::async_runtime::spawn_blocking(move || metadata_import::inspect(folder.as_ref()))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[derive(Clone, Default)]
pub struct AppState {
    library: Arc<RwLock<Option<Library>>>,
    picker_privacy: Arc<crate::extension_api::PickerPrivacyGate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AladinCredentialStatus {
    pub configured: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudCaptureSettings {
    pub enabled: bool,
    pub capture_enabled: bool,
    pub api_base_url: Option<String>,
    pub token_configured: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudCredentialStatus {
    pub configured: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudCaptureConnectionStatus {
    pub pending_count: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionPairingLink {
    pub pairing_url: String,
    pub expires_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudMetadataBackupResult {
    pub byte_size: u64,
}

impl From<LibraryError> for CommandError {
    fn from(error: LibraryError) -> Self {
        let message = match &error {
            LibraryError::Backup { .. } => "SQLite 백업 작업에 실패했습니다.".into(),
            // 데이터베이스 오류는 원인을 그대로 드러낸다. 잠금·경합과 제약 위반을
            // 구별할 수 있어야 사용자가 재시도할지 신고할지 판단한다.
            LibraryError::Database(source) => match source {
                rusqlite::Error::SqliteFailure(code, _)
                    if matches!(
                        code.code,
                        rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                    ) =>
                {
                    "데이터베이스가 다른 작업으로 바쁩니다. 잠시 후 다시 시도해 주세요.".into()
                }
                _ => format!("SQLite 작업이 실패했습니다: {source}"),
            },
            LibraryError::WriteAsset { .. } => {
                "이미지 파일을 정리하지 못했습니다. 다시 시도해 주세요.".into()
            }
            LibraryError::WriteWorkArtwork { .. } => {
                "Work 표지 파일을 저장하지 못했습니다. 다시 시도해 주세요.".into()
            }
            LibraryError::WriteCollectionThumbnail { .. } => {
                "컬렉션 썸네일을 저장하지 못했습니다. 다시 시도해 주세요.".into()
            }
            _ => error.to_string(),
        };
        let code = match error {
            LibraryError::WishlistSeedTooLarge => "wishlist_seed_too_large",
            LibraryError::WishlistHandoverPending => "wishlist_handover_pending",
            LibraryError::WishlistManualUnavailable => "wishlist_manual_unavailable",
            LibraryError::WishlistRequestRejected(_) => "wishlist_request_rejected",
            LibraryError::LibraryInUse => "library_in_use",
            LibraryError::LibraryLock { .. } => "library_lock_failed",
            LibraryError::Backup { .. } => "backup_failed",
            LibraryError::InvalidBackup => "invalid_backup",
            LibraryError::RestoreFailed { .. } => "restore_failed",
            LibraryError::CreateDirectory { .. } => "create_directory_failed",
            LibraryError::Database(_) => "database_failed",
            LibraryError::InvalidCloudSyncConfig => "invalid_cloud_sync_config",
            LibraryError::InvalidCloudSyncQueueItem => "invalid_cloud_sync_queue_item",
            LibraryError::CloudCredentialNotConfigured => "cloud_credential_not_configured",
            LibraryError::InvalidCloudCredentialValue => "invalid_cloud_credential_value",
            LibraryError::CloudUnauthorized => "cloud_unauthorized",
            LibraryError::CloudRequestTimedOut => "cloud_request_timed_out",
            LibraryError::CloudReplicationUpgradeRequired => "cloud_replication_upgrade_required",
            LibraryError::CloudRequestUnavailable => "cloud_request_unavailable",
            LibraryError::CloudSyncHeld => "cloud_sync_held",
            LibraryError::InvalidCloudResponse => "invalid_cloud_response",
            LibraryError::CollectionAuthorityNotAdopted => "collection_authority_not_adopted",
            LibraryError::CollectionAuthorityMismatch => "collection_authority_mismatch",
            LibraryError::CollectionAuthorityTypeChangeUnavailable => "collection_authority_type_change_unavailable",
            LibraryError::CollectionAuthorityOperationUnavailable => "collection_authority_operation_unavailable",
            LibraryError::CloudMetadataBackupNotFound => "cloud_metadata_backup_not_found",
            LibraryError::CloudMetadataBackupTooLarge => "cloud_metadata_backup_too_large",
            LibraryError::RestoreAuthorityActive { .. } => "restore_authority_active",
            LibraryError::RestoreAuthorityUnknown => "restore_authority_unknown",
            LibraryError::SyncProtocolUnsupported => "sync_protocol_unsupported",
            LibraryError::CloudPresignRejected(_) => "cloud_presign_rejected",
            LibraryError::CloudUploadRejected(_) => "cloud_upload_rejected",
            LibraryError::CloudAssetRegistrationRejected(_) => "cloud_asset_registration_rejected",
            LibraryError::CloudObjectKeyConflict => "cloud_object_key_conflict",
            LibraryError::CloudSnapshotChanged => "cloud_snapshot_changed",
            LibraryError::CloudSourceUnavailable => "cloud_source_unavailable",
            LibraryError::CloudSourceChanged => "cloud_source_changed",
            LibraryError::CloudThumbnailUnavailable => "cloud_thumbnail_unavailable",
            LibraryError::CloudReplicationPrepareRejected(_) => {
                "cloud_replication_prepare_rejected"
            }
            LibraryError::CloudReplicationCommitRejected(_) => "cloud_replication_commit_rejected",
            LibraryError::CloudCaptureListRejected(_) => "cloud_capture_list_rejected",
            LibraryError::CloudCaptureTicketRejected(_) => "cloud_capture_ticket_rejected",
            LibraryError::CloudCaptureDownloadRejected(_) => "cloud_capture_download_rejected",
            LibraryError::CloudCaptureTooLarge => "cloud_capture_too_large",
            LibraryError::CloudCaptureStagingFailed => "cloud_capture_staging_failed",
            LibraryError::CloudCaptureAcknowledgementRejected(_) => "cloud_capture_ack_rejected",
            LibraryError::InvalidCloudCaptureRecord => "invalid_cloud_capture_record",
            LibraryError::CloudCaptureReviewPending => "cloud_capture_review_pending",
            LibraryError::CloudClassificationsPublishRejected(_) => {
                "cloud_classifications_publish_rejected"
            }
            LibraryError::CloudSavedXMediaPublishRejected(_) => {
                "cloud_saved_x_media_publish_rejected"
            }
            LibraryError::CloudCollectionsPublishRejected(_) => "cloud_collections_publish_rejected",
            LibraryError::InvalidClassificationSnapshot => "invalid_classification_snapshot",
            LibraryError::OnlineCatalogNotInstalled => "online_catalog_not_installed",
            LibraryError::OnlineCatalogWorkNotFound => "online_catalog_work_not_found",
            LibraryError::InvalidOnlineCatalog => "invalid_online_catalog",
            LibraryError::CatalogBookmarkAuthorityMismatch => "catalog_bookmark_authority_mismatch",
            LibraryError::CatalogBookmarkContractUnsupported => {
                "catalog_bookmark_contract_unsupported"
            }
            LibraryError::CatalogBookmarkCursorAhead => "catalog_bookmark_cursor_ahead",
            LibraryError::CatalogBookmarkCursorExpired => "catalog_bookmark_cursor_expired",
            LibraryError::CatalogBookmarkSyncRejected(_) => "catalog_bookmark_sync_rejected",
            LibraryError::CatalogBookmarkAuthorityUnavailable => {
                "catalog_bookmark_authority_unavailable"
            }
            LibraryError::CatalogBookmarkRevisionConflict { .. } => {
                "catalog_bookmark_revision_conflict"
            }
            LibraryError::CharacterExclusionSyncRejected(_) => "character_exclusion_sync_rejected",
            LibraryError::CharacterExclusionContractUnsupported => {
                "character_exclusion_contract_unsupported"
            }
            LibraryError::CharacterExclusionUnsupported => "character_exclusion_unsupported",
            LibraryError::CharacterExclusionCursorRejected => "character_exclusion_cursor_rejected",
            LibraryError::CharacterExclusionInvalid => "character_exclusion_invalid",
            LibraryError::CharacterExclusionTargetMissing => "character_exclusion_target_missing",
            LibraryError::CharacterExclusionAssetChanged => "character_exclusion_asset_changed",
            LibraryError::CharacterExclusionProtectedReference => {
                "character_exclusion_protected_reference"
            }
            LibraryError::CollectionPersonalEditUnsupported => "collection_personal_edit_unsupported",
            LibraryError::CollectionPersonalEditCursorRejected => {
                "collection_personal_edit_cursor_rejected"
            }
            LibraryError::CollectionPersonalEditSyncRejected(_) => {
                "collection_personal_edit_sync_rejected"
            }
            LibraryError::CollectionPersonalEditInvalid => "collection_personal_edit_invalid",
            LibraryError::CharacterReviewUnsupported => "character_review_unsupported",
            LibraryError::CharacterReviewCursorRejected => "character_review_cursor_rejected",
            LibraryError::CharacterReviewSyncRejected(_) => "character_review_sync_rejected",
            LibraryError::CharacterReviewInvalid => "character_review_invalid",
            LibraryError::SimilarityReviewUnsupported => "similarity_review_unsupported",
            LibraryError::SimilarityReviewCursorRejected => "similarity_review_cursor_rejected",
            LibraryError::SimilarityReviewSyncRejected(_) => "similarity_review_sync_rejected",
            LibraryError::SimilarityReviewInvalid => "similarity_review_invalid",
            LibraryError::SimilarityReviewFeedConflict => "similarity_review_feed_conflict",
            LibraryError::CatalogDuplicateUnsupported => "catalog_duplicate_unsupported",
            LibraryError::CatalogDuplicateSyncRejected(_) => "catalog_duplicate_sync_rejected",
            LibraryError::CatalogDuplicateInvalid => "catalog_duplicate_invalid",
            LibraryError::CatalogDuplicateCursorRejected => "catalog_duplicate_cursor_rejected",
            LibraryError::ReleaseSyncRejected(_) => "release_sync_rejected",
            LibraryError::ReleaseSyncInvalid => "release_sync_invalid",
            LibraryError::ReleaseReadCursorExpired(_) => "release_read_cursor_expired",
            LibraryError::ReleaseCursorRejected => "release_cursor_rejected",
            LibraryError::ReleaseGenerationStale => "release_generation_stale",
            LibraryError::BindingSyncRejected(_) => "binding_sync_rejected",
            LibraryError::BindingSyncInvalid => "binding_sync_invalid",
            LibraryError::BindingCursorRejected => "binding_cursor_rejected",
            LibraryError::CharacterPublicationRejected(_) => "character_publication_rejected",
            LibraryError::CharacterPublicationConflict => "character_publication_conflict",
            LibraryError::CharacterPublicationTooLarge => "character_publication_too_large",
            LibraryError::ClassificationAuthorityInactive => "classification_authority_inactive",
            LibraryError::ClassificationAuthorityMismatch => "classification_authority_mismatch",
            LibraryError::ClassificationContractUnsupported => {
                "classification_contract_unsupported"
            }
            LibraryError::ClassificationCursorAhead => "classification_cursor_ahead",
            LibraryError::ClassificationCursorExpired => "classification_cursor_expired",
            LibraryError::ClassificationBaselineChanged => "classification_baseline_changed",
            LibraryError::ClassificationFirstAdoptionMismatch => {
                "classification_first_adoption_mismatch"
            }
            LibraryError::AuthorityReceivePreconditionChanged { .. } => {
                "authority_receive_precondition_changed"
            }
            LibraryError::ClassificationSyncRejected(_) => "classification_sync_rejected",
            LibraryError::ClassificationOperationConflict => "classification_operation_conflict",
            LibraryError::ClassificationCommandRejected { .. } => "classification_command_rejected",
            LibraryError::ClassificationCommandOutcomeUnknown => {
                "classification_command_outcome_unknown"
            }
            LibraryError::AlbumAuthorityInactive => "album_authority_inactive",
            LibraryError::AlbumAuthorityMismatch => "album_authority_mismatch",
            LibraryError::AlbumContractUnsupported => "album_contract_unsupported",
            LibraryError::AlbumCursorAhead => "album_cursor_ahead",
            LibraryError::AlbumCursorExpired => "album_cursor_expired",
            LibraryError::AlbumBaselineChanged => "album_baseline_changed",
            LibraryError::AlbumFirstAdoptionMismatch => "album_first_adoption_mismatch",
            LibraryError::AlbumSyncRejected(_) => "album_sync_rejected",
            LibraryError::AlbumRevisionConflict { .. } => "album_revision_conflict",
            LibraryError::AlbumDuplicateNameFromServer => "album_duplicate_name",
            LibraryError::AlbumCycleFromServer => "album_cycle",
            LibraryError::AlbumHasChildrenFromServer => "album_has_children",
            LibraryError::AlbumOperationConflict => "album_operation_conflict",
            LibraryError::AlbumCommandRejected { .. } => "album_command_rejected",
            LibraryError::AlbumNotFoundFromServer => "album_not_found",
            LibraryError::AlbumCommandOutcomeUnknown => "album_command_outcome_unknown",
            LibraryError::UnsupportedCatalogProvider => "unsupported_catalog_provider",
            LibraryError::CatalogQuerySyntax { .. } => "catalog_query_syntax",
            LibraryError::InvalidCatalogTransportPath => "invalid_catalog_transport_path",
            LibraryError::CatalogTransportRejected(_) => "catalog_transport_rejected",
            LibraryError::InvalidCatalogTransportResponse => "invalid_catalog_transport_response",
            LibraryError::CatalogTransportTimedOut => "catalog_transport_timed_out",
            LibraryError::CatalogTransportBusy => "catalog_transport_busy",
            LibraryError::AutoJobBusy => "auto_job_busy",
            LibraryError::CatalogTransportUnavailable => "catalog_transport_unavailable",
            LibraryError::InvalidCatalogUpdateInterval => "invalid_catalog_update_interval",
            LibraryError::CatalogJapaneseTransportRequired => "catalog_japanese_transport_required",
            LibraryError::InvalidCatalogVisibilityPolicy => "invalid_catalog_visibility_policy",
            LibraryError::InvalidRemoteGallery => "invalid_remote_gallery",
            LibraryError::RemoteGalleryUnavailable => "remote_gallery_unavailable",
            LibraryError::InvalidRemoteReadingProgress => "invalid_remote_reading_progress",
            LibraryError::OnlineCatalogImport { .. } => "online_catalog_import_failed",
            LibraryError::UnsupportedSchema(_) => "unsupported_schema",
            LibraryError::AssetAuthorityRejected { .. } | LibraryError::AssetAuthorityConflict { .. } => "asset_authority_rejected",
            LibraryError::DevelopmentMigrationBlocked { .. } => "development_migration_blocked",
            LibraryError::MetadataImportManifestCount => "metadata_import_manifest_count",
            LibraryError::UnsupportedMetadataImport => "unsupported_metadata_import",
            LibraryError::InvalidMetadataImport => "invalid_metadata_import",
            LibraryError::MetadataImportTooLarge => "metadata_import_too_large",
            LibraryError::UnsafeMetadataImportPath => "unsafe_metadata_import_path",
            LibraryError::ReadMetadataImport { .. } => "read_metadata_import_failed",
            LibraryError::InvalidTrashRetention => "invalid_trash_retention",
            LibraryError::UnsupportedManagedFileDeletion => "unsupported_managed_file_deletion",
            LibraryError::EmptyClassificationName => "empty_classification_name",
            LibraryError::ClassificationNotFound => "classification_not_found",
            LibraryError::ProtectedClassification => "protected_classification",
            LibraryError::ContainerClassificationMove => "container_classification_move",
            LibraryError::DuplicateClassificationName => "duplicate_classification_name",
            LibraryError::InvalidClassificationParent => "invalid_classification_parent",
            LibraryError::ClassificationCycle => "classification_cycle",
            LibraryError::InvalidClassificationAppearance => "invalid_classification_appearance",
            LibraryError::ClassificationHasChildren => "classification_has_children",
            LibraryError::EmptyAlbumName => "empty_album_name",
            LibraryError::AlbumNotFound => "album_not_found",
            LibraryError::DuplicateAlbumName => "duplicate_album_name",
            LibraryError::AlbumCycle => "album_cycle",
            LibraryError::AlbumHasChildren => "album_has_children",
            LibraryError::LikesAlbumProtected => "likes_album_protected",
            LibraryError::LikesAlbumAmbiguous => "likes_album_ambiguous",
            LibraryError::InvalidAlbumAppearance => "invalid_album_appearance",
            LibraryError::EmptyCollectionName => "empty_collection_name",
            LibraryError::CollectionNameTooLong => "collection_name_too_long",
            LibraryError::CollectionDescriptionTooLong => "collection_description_too_long",
            LibraryError::CollectionNotFound => "collection_not_found",
            LibraryError::InvalidExternalBinding => "invalid_external_binding",
            LibraryError::DuplicateCollectionName => "duplicate_collection_name",
            LibraryError::CollectionNameInTrash => "collection_name_in_trash",
            LibraryError::CollectionCoverNotMember => "collection_cover_not_member",
            LibraryError::InvalidCollectionType => "invalid_collection_type",
            LibraryError::InvalidCollectionMetadata => "invalid_collection_metadata",
            LibraryError::InvalidCollectionReleaseDate => "invalid_collection_release_date",
            LibraryError::InvalidPersonalRating => "invalid_personal_rating",
            LibraryError::InvalidMovieRuntime => "invalid_movie_runtime",
            LibraryError::AssetNotFound => "asset_not_found",
            LibraryError::EmptyAssetSelection => "empty_asset_selection",
            LibraryError::DuplicateInTrash => "duplicate_in_trash",
            LibraryError::DuplicateOriginalCorrupt => "duplicate_original_corrupt",
            LibraryError::InvalidAssetSelection => "invalid_asset_selection",
            LibraryError::AssetDragFailed { .. } => "asset_drag_failed",
            LibraryError::InvalidAssetPageLimit => "invalid_asset_page_limit",
            LibraryError::InvalidAssetScope => "invalid_asset_scope",
            LibraryError::InvalidAssetCursor => "invalid_asset_cursor",
            LibraryError::InvalidAssetDateRange => "invalid_asset_date_range",
            LibraryError::InvalidPerceptualHash => "invalid_perceptual_hash",
            LibraryError::SimilarityReviewNotFound => "similarity_review_not_found",
            LibraryError::SimilarityReviewConflict => "similarity_review_conflict",
            LibraryError::InvalidTrashTimestamp => "invalid_trash_timestamp",
            LibraryError::InvalidCollectedAt => "invalid_collected_at",
            LibraryError::InvalidSourcePublishedAt => "invalid_source_published_at",
            LibraryError::InvalidCreatorUrl => "invalid_creator_url",
            LibraryError::InvalidImportBatchId => "invalid_import_batch_id",
            LibraryError::ReadLegacySnapshot { .. } => "read_legacy_snapshot_failed",
            LibraryError::InvalidLegacySnapshot { .. } => "invalid_legacy_snapshot",
            LibraryError::DuplicateLegacyMetadata(_) => "duplicate_legacy_metadata",
            LibraryError::ReadLegacyRoot { .. } => "read_legacy_root_failed",
            LibraryError::LegacyLibraryMismatch => "legacy_library_mismatch",
            LibraryError::ReadLegacyPackage { .. } => "read_legacy_package_failed",
            LibraryError::InvalidLegacyPackage(_) => "invalid_legacy_package",
            LibraryError::MediaNotFound => "media_not_found",
            LibraryError::UnsafeMediaPath => "unsafe_media_path",
            LibraryError::ReadMedia { .. } => "read_media_failed",
            LibraryError::ReadSource { .. } => "read_source_failed",
            LibraryError::UnsupportedImage => "unsupported_image",
            LibraryError::InvalidWorkArtwork => "invalid_work_artwork",
            LibraryError::WriteWorkArtwork { .. } => "write_work_artwork_failed",
            LibraryError::WriteCollectionThumbnail { .. } => "write_collection_thumbnail_failed",
            LibraryError::InvalidMangaDexQuery => "invalid_mangadex_query",
            LibraryError::InvalidMangaDexIdentity => "invalid_mangadex_identity",
            LibraryError::MangaDexUnavailable => "mangadex_unavailable",
            LibraryError::MangaDexTimedOut => "mangadex_timed_out",
            LibraryError::MangaDexRateLimited => "mangadex_rate_limited",
            LibraryError::MangaDexNotFound => "mangadex_not_found",
            LibraryError::InvalidMangaDexResponse => "invalid_mangadex_response",
            LibraryError::DuplicateProviderBinding => "duplicate_provider_binding",
            LibraryError::InvalidAladinQuery => "invalid_aladin_query",
            LibraryError::InvalidAladinCredential => "invalid_aladin_credential",
            LibraryError::AladinCredentialNotConfigured => "aladin_credential_not_configured",
            LibraryError::InvalidAladinCredentialValue => "invalid_aladin_credential_value",
            LibraryError::CredentialStoreUnavailable => "credential_store_unavailable",
            LibraryError::CredentialStoreLocked => "credential_store_locked",
            LibraryError::CredentialStoreFailed => "credential_store_failed",
            LibraryError::InvalidIgdbCredential => "invalid_igdb_credential",
            LibraryError::IgdbCredentialNotConfigured => "igdb_credential_not_configured",
            LibraryError::InvalidIgdbCredentialValue => "invalid_igdb_credential_value",
            LibraryError::IgdbInvalidRequest => "igdb_invalid_request",
            LibraryError::IgdbUnauthorized => "igdb_unauthorized",
            LibraryError::IgdbNotFound => "igdb_not_found",
            LibraryError::IgdbRateLimited => "igdb_rate_limited",
            LibraryError::IgdbTimedOut => "igdb_timed_out",
            LibraryError::IgdbUnavailable => "igdb_unavailable",
            LibraryError::IgdbInvalidResponse => "igdb_invalid_response",
            LibraryError::IgdbInvalidImageId => "igdb_invalid_image_id",
            LibraryError::InvalidIgdbIdentity => "invalid_igdb_identity",
            LibraryError::TmdbCredentialNotConfigured => "tmdb_credential_not_configured",
            LibraryError::InvalidStashdbCredentialValue => "invalid_stashdb_credential_value",
            LibraryError::InvalidClaudeCredentialValue => "invalid_claude_credential_value",
            LibraryError::InvalidTmdbCredentialValue => "invalid_tmdb_credential_value",
            LibraryError::TmdbUnauthorized => "tmdb_unauthorized",
            LibraryError::TmdbRateLimited => "tmdb_rate_limited",
            LibraryError::TmdbTimedOut => "tmdb_timed_out",
            LibraryError::TmdbUnavailable => "tmdb_unavailable",
            LibraryError::TmdbNotFound => "tmdb_not_found",
            LibraryError::TmdbInvalidResponse => "tmdb_invalid_response",
            LibraryError::TmdbInvalidImagePath => "tmdb_invalid_image_path",
            LibraryError::InvalidTmdbIdentity => "invalid_tmdb_identity",
            LibraryError::AladinUnavailable => "aladin_unavailable",
            LibraryError::AladinTimedOut => "aladin_timed_out",
            LibraryError::AladinRateLimited => "aladin_rate_limited",
            LibraryError::InvalidAladinResponse => "invalid_aladin_response",
            LibraryError::AmbiguousAladinBinding => "ambiguous_aladin_binding",
            LibraryError::ReleaseWatchRequiresAladinBinding => {
                "release_watch_requires_aladin_binding"
            }
            LibraryError::DuplicateAladinProviderItem => "duplicate_aladin_provider_item",
            LibraryError::UnsupportedVideo => "unsupported_video",
            LibraryError::VideoPreparationFailed => "video_preparation_failed",
            LibraryError::VideoToolUnavailable => "video_tool_unavailable",
            LibraryError::EncryptedVaultWrongSecret => "encrypted_vault_wrong_secret",
            LibraryError::EncryptedVaultLocked => "encrypted_vault_locked",
            LibraryError::EncryptedVaultNotFound => "encrypted_vault_not_found",
            LibraryError::EncryptedVaultAlreadyExists => "encrypted_vault_already_exists",
            LibraryError::EncryptedVaultEmptyPassword => "encrypted_vault_empty_password",
            LibraryError::EncryptedVaultInvalidRecoveryKey => "encrypted_vault_invalid_recovery_key",
            LibraryError::EncryptedVaultUnsupportedFormat => "encrypted_vault_unsupported_format",
            LibraryError::EncryptedVaultCorrupt => "encrypted_vault_corrupt",
            LibraryError::EncryptedVaultIo => "encrypted_vault_io_failed",
            LibraryError::EncryptedVaultCrypto => "encrypted_vault_crypto_failed",
            LibraryError::EncryptedVaultInvalidRoot => "encrypted_vault_invalid_root",
            LibraryError::EncryptedVaultFolderUnavailable => "encrypted_vault_folder_unavailable",
            LibraryError::EncryptedVaultImportRunning => "encrypted_vault_import_running",
            LibraryError::EncryptedVaultReadOnly => "encrypted_vault_read_only",
            LibraryError::InvalidEncryptedVaultTitle => "invalid_encrypted_vault_title",
            LibraryError::InvalidEncryptedVaultFolderName => "invalid_encrypted_vault_folder_name",
            LibraryError::EncryptedVaultFolderNotFound => "encrypted_vault_folder_not_found",
            LibraryError::DuplicateEncryptedVaultFolderName => {
                "duplicate_encrypted_vault_folder_name"
            }
            LibraryError::EncryptedVaultFolderCycle => "encrypted_vault_folder_cycle",
            LibraryError::EncryptedVaultFolderHasChildren => "encrypted_vault_folder_has_children",
            LibraryError::WriteAsset { .. } => "write_asset_failed",
            LibraryError::MangaRootNotSet => "manga_root_not_set",
            LibraryError::UnsafeMangaRoot(_) => "unsafe_manga_root",
            LibraryError::InvalidMangaIndexRequest => "invalid_manga_index_request",
            LibraryError::MachineSettings { .. } => "machine_settings_failed",
            LibraryError::CollectionSourceRootNotSet => "collection_source_root_not_set",
            LibraryError::CollectionSourcePathNotSet => "collection_source_path_not_set",
            LibraryError::MangaSeriesNotFound => "manga_series_not_found",
            LibraryError::ArtistNotFound => "artist_not_found",
            LibraryError::InvalidArtist(_) => "invalid_artist",
            LibraryError::InvalidAutoTag(_) => "invalid_auto_tag",
        };
        Self { code, message }
    }
}

impl AppState {
    /// How the extension service learns the PC window's privacy mode and NSFW filter.
    pub(crate) fn picker_privacy_gate(&self) -> &crate::extension_api::PickerPrivacyGate {
        &self.picker_privacy
    }

    pub(crate) fn current_library(&self) -> Option<Library> {
        self.library
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[tauri::command]
pub fn get_extension_connection(
    runtime: State<'_, crate::extension_api::ExtensionRuntime>,
) -> crate::extension_api::ExtensionConnection {
    runtime.connection()
}

#[tauri::command]
pub fn get_internal_playback_url(asset_id: String, runtime: State<'_, crate::extension_api::ExtensionRuntime>) -> Result<String, CommandError> {
    runtime.playback_url(&asset_id).ok_or_else(|| CommandError { code: "playback_unavailable", message: "영상 재생 서버를 사용할 수 없습니다. 앱을 다시 실행해 주세요.".into() })
}

#[tauri::command]
pub fn get_internal_vault_playback_url(item_id: String, runtime: State<'_, crate::extension_api::ExtensionRuntime>) -> Result<String, CommandError> {
    runtime.vault_playback_url(&item_id).ok_or_else(|| CommandError { code: "playback_unavailable", message: "영상 재생 서버를 사용할 수 없습니다. 앱을 다시 실행해 주세요.".into() })
}

#[tauri::command]
pub async fn open_library(
    path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LibrarySummary, CommandError> {
    // 폴더 스캔·스키마 확인이 포함되어 수 초 걸릴 수 있으므로 메인 스레드를 막지 않는다.
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Per-computer values (the manga root) live beside character-runtime.json,
        // never in the library database that Windows and Linux share.
        use tauri::Manager;
        let machine_settings = app
            .path()
            .app_config_dir()
            .ok()
            .map(|dir| dir.join("library-machine.json"));
        let summary=open_library_in_state(path,&state,machine_settings)?;
        if let Some(library)=state.current_library(){characters::start_incremental_if_configured(&app,&library);}
        Ok(summary)
    })
        .await
        .map_err(|_| background_task_error())?
}

fn open_library_in_state(
    path: String,
    state: &AppState,
    machine_settings: Option<std::path::PathBuf>,
) -> Result<LibrarySummary, CommandError> {
    // Opens are serialized among themselves only. `Library::open` (lease, migrations,
    // recovery) runs without the AppState lock, so the `lakomics://` handler and every
    // command reading the current library keep working meanwhile (review M1).
    static OPENING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _opening = OPENING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(library) = state
        .current_library()
        .filter(|library| library.root() == std::path::Path::new(&path))
    {
        return library.summary().map_err(CommandError::from);
    }

    let library = open_library_at(path)?;
    if let Some(settings) = machine_settings {
        library.use_machine_settings(settings);
    }
    let summary = library.summary().map_err(CommandError::from)?;
    let previous = state
        .library
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .replace(library);
    crate::manga_scans::wake();
    // Stopped after the swap: the scan stop can wait up to 2 s and must not hold the lock.
    if let Some(previous) = previous {
        previous.stop_character_scan();
        previous.stop_video_similarity_scan();
        // The Private Vault session belongs to the library runtime: lock it so two runtimes
        // never hold the same vault unlocked (a running import stops at its next step).
        previous.lock_encrypted_vault();
    }
    Ok(summary)
}

fn open_library_at(path: String) -> Result<Library, CommandError> {
    if !std::path::Path::new(&path).is_dir() {
        return Err(CommandError {
            code: "library_root_unavailable",
            message: "선택한 라이브러리 폴더를 찾을 수 없습니다.".into(),
        });
    }
    Library::open(path).map_err(CommandError::from)
}

#[tauri::command]
pub async fn ensure_daily_backup(
    state: State<'_, AppState>,
) -> Result<Option<MetadataBackup>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || crate::activities::Job::run(
        "daily-backup", "maintenance", "자동 백업 · 휴지통 정리", None,
        |_| library.ensure_daily_backup(chrono::Utc::now()),
    ))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn restore_metadata_backup(
    backup_id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.restore_backup(&backup_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_metadata_backups(
    state: State<'_, AppState>,
) -> Result<Vec<MetadataBackup>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.list_backups())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}
#[tauri::command]
pub async fn list_classifications(
    state: State<'_, AppState>,
) -> Result<Vec<ClassificationEntry>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library
        .list_classifications())
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn create_classification(
    request: CreateClassification,
    state: State<'_, AppState>,
) -> Result<ClassificationEntry, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.create_classification(request).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn rename_classification(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.rename_classification(&id, &name).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn update_classification_appearance(
    id: String,
    icon_key: Option<String>,
    color_key: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .update_classification_appearance(&id, icon_key.as_deref(), color_key.as_deref())
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn move_classification(
    id: String,
    parent_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .move_classification(&id, parent_id.as_deref())
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn delete_classification(
    id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .delete_classification(&id)
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn get_asset_classifications(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<String>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library
        .get_asset_classifications(&asset_id)
        .map(|entries| entries.into_iter().map(|entry| entry.id).collect()))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn refresh_assets(query: AssetQuery, asset_ids: Vec<String>, state: State<'_, AppState>) -> Result<Vec<AssetSummary>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.refresh_assets(query, asset_ids))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_assets(
    query: AssetQuery,
    state: State<'_, AppState>,
) -> Result<AssetPage, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.list_assets(query))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_source_group_assets(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<AssetSummary>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library
        .list_source_group_assets(&asset_id))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_asset_date_buckets(
    query: AssetDateBucketQuery,
    state: State<'_, AppState>,
) -> Result<Vec<AssetDateBucket>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.list_asset_date_buckets(query))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_asset_creators(
    query: AssetQuery,
    state: State<'_, AppState>,
) -> Result<Vec<crate::library::models::AssetCreatorSummary>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library
            .list_asset_creators(query)
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn get_revisit_slate(
    local_date: String,
    now_utc: String,
    state: State<'_, AppState>,
) -> Result<crate::library::models::RevisitSlate, CommandError> {
    let library = current_required(state)?;
    let _total = crate::perf_log::StartupSpan::start("command.get_revisit_slate.total");
    tauri::async_runtime::spawn_blocking(move || {
        let _work = crate::perf_log::StartupSpan::start("command.get_revisit_slate.work");
        library
            .get_home_revisit_slate(&local_date, &now_utc)
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn prepare_revisit_color_bundle(
    local_date: String,
    now_utc: String,
    expected_revision: i64,
    state: State<'_, AppState>,
) -> Result<Option<crate::library::models::RevisitSlate>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.prepare_revisit_color_bundle(&local_date, &now_utc, expected_revision).map_err(CommandError::from)
    }).await.map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn reshuffle_revisit_bundle(
    local_date: String,
    bundle_id: String,
    now_utc: String,
    state: State<'_, AppState>,
) -> Result<crate::library::models::RevisitSlate, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library
            .reshuffle_revisit_bundle(&local_date, &bundle_id, &now_utc)
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn reshuffle_revisit_slate(
    local_date: String,
    now_utc: String,
    state: State<'_, AppState>,
) -> Result<crate::library::models::RevisitSlate, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library
            .reshuffle_revisit_slate(&local_date, &now_utc)
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn record_asset_opened(
    asset_id: String,
    opened_at: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library
        .record_asset_opened(&asset_id, &opened_at)
        .map_err(CommandError::from)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn record_assets_exposed(
    asset_ids: Vec<String>,
    exposed_at: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library
        .record_assets_exposed(&asset_ids, &exposed_at)
        .map_err(CommandError::from)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub fn set_revisit_preference(
    feedback: crate::library::models::RevisitFeedback,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    current_required(state)?
        .set_revisit_preference(
            feedback.dimension(),
            &feedback.value(),
            &feedback.recorded_at(),
        )
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn index_missing_similarity_hashes(
    state: State<'_, AppState>,
) -> Result<SimilarityIndexProgress, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.index_missing_similarity_hashes())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_image_similarity_scan(
    state: State<'_, AppState>,
) -> Result<Option<ImageSimilarityScan>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.get_image_similarity_scan())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn start_image_similarity_scan(
    state: State<'_, AppState>,
) -> Result<ImageSimilarityScan, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.start_image_similarity_scan())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn run_image_similarity_scan_batch(
    scan_id: String,
    state: State<'_, AppState>,
) -> Result<ImageSimilarityScan, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.run_image_similarity_scan_batch(&scan_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_similarity_reviews(
    after: Option<AssetCursor>,
    limit: u32,
    state: State<'_, AppState>,
) -> Result<SimilarityReviewPage, CommandError> {
    let library = current_required(state)?;
    let _queue = crate::perf_log::StartupSpan::start("command.list_similarity_reviews.total");
    tauri::async_runtime::spawn_blocking(move || {
        let _work = crate::perf_log::StartupSpan::start("command.list_similarity_reviews.work");
        library.list_similarity_reviews(after, limit)
    }).await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn decide_similarity_review(
    request: SimilarityDecisionRequest,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.decide_similarity_review(request))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Cheap counter of mobile similarity decisions applied on this PC; the desktop reloads the
/// review screen and the trash count when it changes.
#[tauri::command]
pub async fn similarity_review_inbound_status(
    state: State<'_, AppState>,
) -> Result<crate::library::similarity_review_sync::SimilarityInboundStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.similarity_review_inbound_status())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_asset(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<AssetSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library
        .get_asset(&asset_id))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn update_asset_metadata(
    request: AssetMetadataPatch,
    state: State<'_, AppState>,
) -> Result<AssetSummary, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.update_asset_metadata(request).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn trash_assets(
    asset_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.trash_assets(&asset_ids).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn restore_asset(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.restore_asset(&asset_id).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn restore_assets(
    asset_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .restore_assets(&asset_ids)
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn list_trash(
    after: Option<crate::library::models::AssetCursor>,
    limit: u32,
    state: State<'_, AppState>,
) -> Result<TrashPage, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.list_trash(after, limit).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn empty_trash(state: State<'_, AppState>) -> Result<PurgeSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.empty_trash())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_trash_policy(state: State<'_, AppState>) -> Result<TrashPolicy, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.trash_policy().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn set_trash_policy(
    policy: TrashPolicy,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.set_trash_policy(policy).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn purge_expired_trash(state: State<'_, AppState>) -> Result<PurgeSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || crate::activities::Job::run(
        "trash-cleanup", "maintenance", "자동 백업 · 휴지통 정리", None,
        |_| library.purge_expired_trash(chrono::Utc::now()),
    ))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_albums(state: State<'_, AppState>) -> Result<Vec<AlbumEntry>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library
        .list_albums())
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn ensure_likes_album(state: State<'_, AppState>) -> Result<AlbumEntry, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.ensure_likes_album().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn create_album(
    request: CreateAlbum,
    state: State<'_, AppState>,
) -> Result<AlbumEntry, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.create_album(request).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn rename_album(
    id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.rename_album(&id, &name).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn move_album(
    id: String,
    parent_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .move_album(&id, parent_id.as_deref())
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn update_album_appearance(
    id: String,
    icon_key: Option<String>,
    color_key: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .update_album_appearance(&id, icon_key.as_deref(), color_key.as_deref())
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn delete_album(id: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.delete_album(&id).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn get_asset_albums(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<String>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library
        .get_asset_albums(&asset_id)
        .map(|entries| entries.into_iter().map(|entry| entry.id).collect()))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn patch_asset_albums(
    patch: AssetAlbumPatch,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.patch_asset_albums(patch).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn list_collections(
    state: State<'_, AppState>,
) -> Result<Vec<CollectionSummary>, CommandError> {
    let library = current_required(state)?;
    let _total = crate::perf_log::StartupSpan::start("command.list_collections.total");
    tauri::async_runtime::spawn_blocking(move || {
        let _work = crate::perf_log::StartupSpan::start("command.list_collections.work");
        library.list_collections()
    }).await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn search_mangadex(
    query: String,
    collection_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<MangaDexSearchResult>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.search_mangadex_routed(&query, collection_id.as_deref()))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn preview_mangadex(
    manga_id: String,
    state: State<'_, AppState>,
) -> Result<MangaDexWorkPreview, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.preview_mangadex(&manga_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn apply_mangadex(
    request: MangaDexApplyRequest,
    state: State<'_, AppState>,
) -> Result<crate::library::server_mangadex_binds::MangaDexOperationResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.apply_mangadex_routed(request))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn refresh_mangadex(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.refresh_mangadex(&collection_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_igdb_credential_status() -> Result<IgdbCredentialStatus, CommandError> {
    off_ui_thread(|| credential::igdb_credential_status().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn set_igdb_credentials(
    client_id: String,
    client_secret: String,
) -> Result<IgdbCredentialStatus, CommandError> {
    off_ui_thread(move || {
        credential::set_igdb_credentials_os(&client_id, &client_secret).map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn delete_igdb_credentials() -> Result<IgdbCredentialStatus, CommandError> {
    off_ui_thread(|| credential::delete_igdb_credentials_os().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn search_igdb_games(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<IgdbSearchResult>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.search_igdb_games(&query))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn preview_igdb_game(
    game_id: i64,
    state: State<'_, AppState>,
) -> Result<IgdbGamePreview, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.preview_igdb_game(game_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn apply_igdb_game(
    request: IgdbApplyRequest,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.apply_igdb_game(request))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn refresh_igdb_game(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.refresh_igdb_game(&collection_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn connect_igdb_game(
    collection_id: String,
    game_id: i64,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.connect_igdb_game(&collection_id, game_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn get_igdb_connection(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<Option<IgdbConnection>, CommandError> {
    current_required(state)?
        .get_igdb_connection(&collection_id)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn replace_igdb_game_artwork(
    request: IgdbArtworkReplaceRequest,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.replace_igdb_game_artwork(request))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_stashdb_credential_status() -> Result<credential::StashdbCredentialStatus, CommandError> {
    off_ui_thread(|| credential::stashdb_credential_status().map_err(CommandError::from)).await
}
#[tauri::command]
pub async fn set_stashdb_credentials(api_key: String) -> Result<credential::StashdbCredentialStatus, CommandError> {
    off_ui_thread(move || credential::set_stashdb_credentials_os(&api_key).map_err(CommandError::from)).await
}
#[tauri::command]
pub async fn delete_stashdb_credentials() -> Result<credential::StashdbCredentialStatus, CommandError> {
    off_ui_thread(|| credential::delete_stashdb_credentials_os().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn get_tmdb_credential_status() -> Result<TmdbCredentialStatus, CommandError> {
    off_ui_thread(|| credential::tmdb_credential_status().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn set_tmdb_token(token: String) -> Result<TmdbCredentialStatus, CommandError> {
    off_ui_thread(move || credential::set_tmdb_token_os(&token).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn delete_tmdb_token() -> Result<TmdbCredentialStatus, CommandError> {
    off_ui_thread(|| credential::delete_tmdb_token_os().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn search_tmdb_movies(
    query: String,
    media_type: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<TmdbSearchResult>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.search_tmdb_titles(&query, media_type.as_deref()))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn preview_tmdb_movie(
    movie_id: i64,
    media_type: Option<String>,
    state: State<'_, AppState>,
) -> Result<TmdbMoviePreview, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.preview_tmdb_title(movie_id, media_type.as_deref()))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn apply_tmdb_movie(
    request: TmdbApplyRequest,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.apply_tmdb_movie(request))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn refresh_tmdb_movie(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.refresh_tmdb_movie(&collection_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn get_tmdb_connection(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<Option<TmdbConnection>, CommandError> {
    current_required(state)?
        .get_tmdb_connection(&collection_id)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn replace_tmdb_movie_artwork(
    request: TmdbArtworkReplaceRequest,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.replace_tmdb_movie_artwork(request))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn get_mangadex_connection(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<Option<MangaDexConnection>, CommandError> {
    current_required(state)?
        .get_mangadex_connection(&collection_id)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_kakao_credential_status() -> Result<AladinCredentialStatus, CommandError> {
    off_ui_thread(|| {
        credential::kakao_key_status()
            .map(|configured| AladinCredentialStatus { configured })
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn set_kakao_api_key(api_key: String) -> Result<AladinCredentialStatus, CommandError> {
    off_ui_thread(move || {
        credential::set_kakao_key(&api_key).map_err(CommandError::from)?;
        Ok(AladinCredentialStatus { configured: true })
    })
    .await
}

#[tauri::command]
pub async fn delete_kakao_api_key() -> Result<AladinCredentialStatus, CommandError> {
    off_ui_thread(|| {
        credential::delete_kakao_key().map_err(CommandError::from)?;
        Ok(AladinCredentialStatus { configured: false })
    })
    .await
}

#[tauri::command]
pub async fn search_kakao(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<AladinSeriesCandidate>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        if library.server_kakao_binds_enabled()? {
            return library.search_server_kakao(&query);
        }
        let key = credential::read_kakao_key()?;
        library.search_kakao(&key, &query)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn apply_kakao(
    request: AladinApplyRequest,
    state: State<'_, AppState>,
) -> Result<crate::library::server_kakao_binds::KakaoOperationResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.apply_kakao_routed(request)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn refresh_kakao(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<crate::library::server_kakao_binds::KakaoOperationResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        if library.server_kakao_binds_enabled()? && library.server_release_checks_enabled("kakao") {
            return library.refresh_server_kakao(&collection_id);
        }
        let key = credential::read_kakao_key()?;
        library.refresh_kakao(&key, &collection_id).map(crate::library::server_kakao_binds::KakaoOperationResult::Local)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub fn get_book_connection(collection_id: String, state: State<'_, AppState>) -> Result<Option<AladinConnection>, CommandError> {
    current_required(state)?.get_book_connection(&collection_id).map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_release_watch_status(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<ReleaseWatchStatus, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .get_release_watch_status(&collection_id)
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub fn set_release_watch_enabled(
    collection_id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<ReleaseWatchStatus, CommandError> {
    current_required(state)?
        .set_release_watch_enabled(&collection_id, enabled)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn take_unread_release_changes(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ReleaseWatchEvent>, CommandError> {
    current_required(state)?
        .take_unread_release_changes(&collection_id)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn list_unread_release_changes(
    state: State<'_, AppState>,
) -> Result<Vec<ReleaseWatchEvent>, CommandError> {
    current_required(state)?
        .list_unread_release_changes()
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn list_volume_ownership(collection_id: String, state: State<'_, AppState>) -> Result<Vec<crate::library::collection_tracking::VolumeOwnership>, CommandError> {
    current_required(state)?.list_volume_ownership(&collection_id).map_err(CommandError::from)
}

#[tauri::command]
pub async fn notes_request(root:String, operation:String, input:serde_json::Value, app:tauri::AppHandle, state:State<'_,AppState>) -> Result<serde_json::Value,String> {
    let library=current_required(state).map_err(|_|"라이브러리를 열어 주세요.".to_string())?;
    if library.root().to_string_lossy()!=root {return Err("라이브러리가 변경됐습니다. 메모를 다시 열어 주세요.".into());}
    tauri::async_runtime::spawn_blocking(move || -> crate::library::notes::Result<serde_json::Value> {
        use crate::library::notes::{Error,generate_key,MAX_BACKUP_BYTES};
        use tauri_plugin_dialog::DialogExt;
        use std::io::Read;
        Ok(match operation.as_str() {
            "state"=>serde_json::to_value(library.notes_state()?)?,
            "generateKey"=>serde_json::json!({"key":generate_key()?}),
            "recoveryKey"=>serde_json::json!({"key":library.notes_recovery_key()?}),
            "unlock"=>serde_json::to_value(library.notes_unlock(input.get("key").and_then(|v|v.as_str()).ok_or(Error::Message("복구키를 입력해 주세요."))?)?)?,
            "save"=>serde_json::to_value(library.notes_save(serde_json::from_value(input)?)?)?,
            "sync"=>serde_json::to_value(library.notes_sync()?)?,
            "export"=>{
                let backup=library.notes_export()?;
                let bytes=serde_json::to_vec(&backup)?;
                if bytes.len()>MAX_BACKUP_BYTES{return Err(Error::Message("메모 백업은 64 MiB까지 저장할 수 있습니다."));}
                if let Some(file)=app.dialog().file().add_filter("Lakomics 암호화 메모",&["lakonotes"]).set_file_name("lakomics-notes.lakonotes").blocking_save_file(){
                    let path=file.into_path().map_err(|_|Error::Message("백업 경로를 열 수 없습니다."))?;
                    std::fs::write(path,bytes).map_err(|_|Error::Message("메모 백업을 저장하지 못했습니다."))?;
                    serde_json::json!(true)
                }else{serde_json::Value::Null}
            },
            "import"=>{
                if let Some(file)=app.dialog().file().add_filter("Lakomics 암호화 메모",&["lakonotes"]).blocking_pick_file(){
                    let path=file.into_path().map_err(|_|Error::Message("백업 경로를 열 수 없습니다."))?;
                    let file=std::fs::File::open(path).map_err(|_|Error::Message("메모 백업을 열 수 없습니다."))?;
                    let mut bytes=Vec::new();file.take(MAX_BACKUP_BYTES as u64+1).read_to_end(&mut bytes).map_err(|_|Error::Message("메모 백업을 읽지 못했습니다."))?;
                    if bytes.len()>MAX_BACKUP_BYTES{return Err(Error::Message("메모 백업은 64 MiB까지 불러올 수 있습니다."));}
                    serde_json::to_value(library.notes_import(serde_json::from_slice(&bytes)?)?)?
                }else{serde_json::Value::Null}
            },
            "unlockKeyring"=>serde_json::to_value(library.notes_unlock_keyring()?)?,
            "secretStatus"=>serde_json::to_value(library.notes_secret_status()?)?,
            "secretSetPin"=>serde_json::to_value(library.notes_secret_set_pin(input.get("pin").and_then(|v|v.as_str()).unwrap_or(""))?)?,
            "secretUnlock"=>serde_json::to_value(library.notes_secret_unlock(input.get("pin").and_then(|v|v.as_str()).unwrap_or(""))?)?,
            "secretResetPin"=>serde_json::to_value(library.notes_secret_reset_pin(input.get("recoveryKey").and_then(|v|v.as_str()).unwrap_or(""),input.get("pin").and_then(|v|v.as_str()).unwrap_or(""))?)?,
            "secretLock"=>{library.notes_secret_lock();serde_json::Value::Null},
            "secretTouch"=>serde_json::json!({"unlocked":library.notes_secret_touch()}),
            "ledgerMonthId"=>serde_json::json!({"id":library.notes_ledger_month_id(input.get("ledger").and_then(|v|v.as_str()).unwrap_or(""),input.get("month").and_then(|v|v.as_str()).unwrap_or(""))?}),
            "dismissConflictCopy"=>{library.notes_dismiss_conflict_copy(input.get("id").and_then(|v|v.as_str()).ok_or(Error::Message("메모를 선택해 주세요."))?)?;serde_json::Value::Null},
            "resolve"=>serde_json::to_value(library.notes_resolve(input.get("id").and_then(|v|v.as_str()).ok_or(Error::Message("메모를 선택해 주세요."))?,input.get("expectedRevision").and_then(|v|v.as_i64()).unwrap_or(-1),input.get("keepCopy").and_then(|v|v.as_bool()).unwrap_or(true))?)?,
            _=>return Err(Error::Message("지원하지 않는 메모 요청입니다."))
        })
    }).await.map_err(|_|"메모 작업을 완료하지 못했습니다.".to_string())?.map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn get_library_statistics(state: State<'_, AppState>) -> Result<crate::library::statistics::LibraryStatistics, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.get_library_statistics()).await
        .map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn measure_library_derivative_storage(state: State<'_, AppState>) -> Result<crate::library::statistics::DerivativeStorage, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.measure_library_derivative_storage()).await
        .map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn record_collection_opened(collection_id: String, opened_at: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.record_collection_opened(&collection_id, &opened_at)).await
        .map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub fn set_owned_volume_count(collection_id: String, edition_index: u8, count: i64, state: State<'_, AppState>) -> Result<Vec<crate::library::collection_tracking::VolumeOwnership>, CommandError> {
    current_required(state)?.set_owned_volume_count(&collection_id, edition_index, count).map_err(CommandError::from)
}

#[tauri::command]
pub fn set_volume_ownership(collection_id: String, edition_index: u8, volume_numbers: Vec<i64>, format: String, owned: bool, state: State<'_, AppState>) -> Result<Vec<crate::library::collection_tracking::VolumeOwnership>, CommandError> {
    current_required(state)?.set_volume_ownership(&collection_id, edition_index, volume_numbers, &format, owned).map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_release_inbox(state: State<'_, AppState>) -> Result<Vec<crate::library::collection_tracking::ReleaseInboxItem>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.list_release_inbox()).await
        .map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_release_board(state: State<'_, AppState>) -> Result<Vec<crate::cloud::collections::ReleaseBoardEntry>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.list_release_board()).await
        .map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub fn acknowledge_release_events(collection_id: String, event_ids: Vec<String>, state: State<'_, AppState>) -> Result<(), CommandError> {
    current_required(state)?.acknowledge_release_events(&collection_id, event_ids).map_err(CommandError::from)
}

#[tauri::command]
pub fn list_ownership_tracking(collection_id: String, state: State<'_, AppState>) -> Result<Vec<u8>, CommandError> {
    current_required(state)?.list_ownership_tracking(&collection_id).map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_collection_update_status(
    provider: String,
    state: State<'_, AppState>,
) -> Result<crate::library::collection_updates::CollectionUpdateStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.collection_update_status(&provider))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Whether the server owns this provider's new-volume checks (cached authority status only).
#[tauri::command]
pub async fn server_release_checks_enabled(provider: String, state: State<'_, AppState>) -> Result<bool, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.server_release_checks_enabled(&provider)).await
        .map_err(|_| background_task_error())
}

/// 새로고침 for a server-owned provider: ask the server to check now.
#[tauri::command]
pub async fn request_server_release_check(provider: String, state: State<'_, AppState>) -> Result<crate::library::server_release_checks::ServerReleaseCheck, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.request_server_release_check(&provider)).await
        .map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn run_collection_updates(provider: String, state: State<'_, AppState>) -> Result<crate::library::collection_updates::CollectionUpdateStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let key = if provider == "kakao" { credential::read_kakao_key() } else { Ok(String::new()) };
        library.run_collection_updates(&provider, key)
    }).await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn run_due_release_watch(
    state: State<'_, AppState>,
) -> Result<ReleaseWatchRunResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        run_release_watch_with_key(&library, credential::read_kakao_key())
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

fn run_release_watch_with_key(
    library: &Library,
    key: Result<String, LibraryError>,
) -> Result<ReleaseWatchRunResult, LibraryError> {
    // The server owns Kakao checks while it advertises so: this legacy loop does nothing.
    if library.server_release_checks_enabled("kakao") {
        return Ok(ReleaseWatchRunResult {
            checked: 0,
            changed_collections: 0,
            skipped: 0,
            stop_reason: None,
        });
    }
    match key {
        Ok(key) => library.run_due_kakao_release_watch(&key),
        Err(LibraryError::AladinCredentialNotConfigured) => Ok(ReleaseWatchRunResult {
            checked: 0,
            changed_collections: 0,
            skipped: 0,
            stop_reason: Some(ReleaseWatchRunStopReason::CredentialNotConfigured),
        }),
        Err(error) => Err(error),
    }
}

#[tauri::command]
pub fn create_collection(
    request: CreateCollection,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    current_required(state)?
        .create_collection(request)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn update_collection(
    id: String,
    request: UpdateCollection,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    current_required(state)?
        .update_collection(&id, request)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn delete_collection(id: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    current_required(state)?
        .delete_collection(&id)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn set_collection_cover(
    collection_id: String,
    asset_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    current_required(state)?
        .set_collection_cover(&collection_id, asset_id.as_deref())
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_asset_collections(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<String>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library
        .get_asset_collections(&asset_id))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn patch_asset_collections(
    patch: AssetCollectionPatch,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .patch_asset_collections(patch)
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub fn set_collection_showcase(
    collection_id: String,
    showcase: bool,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    current_required(state)?
        .set_collection_showcase(&collection_id, showcase)
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn set_collection_volume_range(
    collection_id: String,
    min_volume: Option<i64>,
    max_volume: Option<i64>,
    hide_connection_prompt: bool,
    restart_numbering: Option<bool>,
    state: State<'_, AppState>,
) -> Result<CollectionSummary, CommandError> {
    current_required(state)?
        .set_collection_volume_range(
            &collection_id,
            min_volume,
            max_volume,
            hide_connection_prompt,
            restart_numbering.unwrap_or(false),
        )
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_kakao_reviews(
    state: State<'_, AppState>,
) -> Result<Vec<crate::library::kakao_review::KakaoReview>, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.list_kakao_reviews().map_err(CommandError::from)).await
}

#[tauri::command]
pub fn set_kakao_partial_dismissed(collection_id: String, dismissed: bool, state: State<'_, AppState>) -> Result<(), CommandError> {
    current_required(state)?.set_kakao_partial_dismissed(&collection_id, dismissed).map_err(CommandError::from)
}

#[tauri::command]
pub async fn set_asset_classification(
    request: SetAssetClassification,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .set_asset_classification(request)
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn ingest_media(
    request: IngestMediaRequest,
    state: State<'_, AppState>,
) -> Result<IngestOutcome, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.ingest_media(request))
        .await
        .map_err(|error| CommandError {
            code: "ingest_failed",
            message: error.to_string(),
        })?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn prepare_pending_videos(
    limit: u32,
    state: State<'_, AppState>,
) -> Result<VideoPreparationProgress, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.prepare_pending_videos(limit))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn retry_video_preparation(
    asset_id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    current_required(state)?
        .retry_video_preparation(&asset_id)
        .map_err(CommandError::from)
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub async fn start_asset_drag(
    asset_ids: Vec<String>, privacy_mode: Option<bool>, nsfw_filter: Option<bool>, window: tauri::Window, state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    let prepare_ids = asset_ids.clone();
    let mask_preview = privacy_mode.unwrap_or(false) || (nsfw_filter.unwrap_or(false) && prepare_ids.first().is_none_or(|id|library.get_asset(id).ok().and_then(|asset|asset.content_rating).as_deref()!=Some("g")));
    #[cfg(debug_assertions)]
    eprintln!("asset drag: preparing {} images", prepare_ids.len());
    let prepared = tauri::async_runtime::spawn_blocking(move || library.prepare_asset_drag_masked(&prepare_ids,mask_preview))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)?;
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    let drag_window = window.clone();
    window.run_on_main_thread(move || {
        let _ = sender.try_send(linux_drag::start(&drag_window, prepared, asset_ids));
    }).map_err(|_| background_task_error())?;
    receiver.recv().await.ok_or_else(background_task_error)?
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub fn start_asset_drag(
    asset_ids: Vec<String>,
    privacy_mode: Option<bool>,
    nsfw_filter: Option<bool>,
    window: tauri::Window,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (asset_ids, privacy_mode, nsfw_filter, window, state);
        Err(CommandError {
            code: "unsupported_platform",
            message: "Desktop drag-out is not supported on this platform.".into(),
        })
    }
    #[cfg(windows)]
    {
        let library=current_required(state)?;
        let mask_preview=privacy_mode.unwrap_or(false)||(nsfw_filter.unwrap_or(false)&&asset_ids.first().is_none_or(|id|library.get_asset(id).ok().and_then(|asset|asset.content_rating).as_deref()!=Some("g")));
        let prepared = library
            .prepare_asset_drag_masked(&asset_ids,mask_preview)
            .map_err(CommandError::from)?;
        let files = prepared.files.clone();
        let preview = prepared.preview.clone();
        let cleanup = Arc::new(Mutex::new(Some(prepared)));
        let callback_cleanup = Arc::clone(&cleanup);
        let callback_window = window.clone();
        let ended_asset_ids = asset_ids.clone();
        let result = drag::start_drag(
            &window,
            drag::DragItem::Files(files),
            drag::Image::File(preview),
            move |drag_result, _cursor| {
                let _ = callback_window.emit("asset-drag://ended", ended_asset_ids.clone());
                if let Some(prepared) = callback_cleanup
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take()
                {
                    if matches!(drag_result, drag::DragResult::Dropped) {
                        // Browsers and other async drop targets read dropped files after
                        // DoDragDrop returns; Library::open cleans up `.drag-out`.
                        prepared.retain_for_external_copy();
                    }
                }
            },
            drag::Options {
                mode: drag::DragMode::Copy,
                ..Default::default()
            },
        );
        if result.is_err() {
            drop(
                cleanup
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take(),
            );
            return Err(CommandError {
                code: "asset_drag_failed",
                message: "자산 드래그를 시작하지 못했습니다.".into(),
            });
        }
        Ok(())
    }
}

#[tauri::command(async)]
pub fn get_manga_root(state: State<'_, AppState>) -> Result<Option<String>, CommandError> {
    let library = current_required(state)?;
    library.manga_root().map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn get_other_machine_manga_root(
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    let library = current_required(state)?;
    library
        .other_machine_manga_root()
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn set_manga_root(
    path: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.set_manga_root(path.as_deref()).map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn scan_manga(state: State<'_, AppState>) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.scan_manga())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn import_local_manga(
    paths: Vec<String>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let library = current_required(state).map_err(|e| e.message)?;
    tauri::async_runtime::spawn_blocking(move || library.import_local_manga(paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn undo_local_manga_import(
    token: String,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let library = current_required(state).map_err(|e| e.message)?;
    tauri::async_runtime::spawn_blocking(move || library.undo_local_manga_import(&token))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn dismiss_local_manga_import(
    token: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.dismiss_local_manga_import(&token))
        .await
        .map_err(|_| background_task_error())?;
    Ok(())
}

#[tauri::command]
pub async fn refresh_local_manga_thumbnails(
    ids: Option<Vec<String>>,
    state: State<'_, AppState>,
) -> Result<serde_json::Value, String> {
    let library = current_required(state).map_err(|e| e.message)?;
    tauri::async_runtime::spawn_blocking(move || library.refresh_local_manga_thumbnails(ids))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_manga_series(
    state: State<'_, AppState>,
) -> Result<Vec<MangaSeries>, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.list_manga_series().map_err(CommandError::from)).await
}

#[tauri::command]
pub async fn get_manga_frequent_index(
    tag_limit: Option<usize>,
    artist_limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<MangaFrequentIndex, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.manga_frequent_index(tag_limit, artist_limit)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn list_manga_index_pins(
    state: State<'_, AppState>,
) -> Result<Vec<MangaIndexIdentity>, CommandError> {
    let library = current_required(state)?;
    library.list_manga_index_pins().map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn add_manga_index_pin(
    identity: MangaIndexIdentity,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    library
        .add_manga_index_pin(identity)
        .map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn remove_manga_index_pin(
    identity: MangaIndexIdentity,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    library
        .remove_manga_index_pin(identity)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_manga_local_index(
    state: State<'_, AppState>,
) -> Result<MangaLocalIndex, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.manga_local_index())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn purge_vanished_manga_folders(
    paths: Vec<String>,
    state: State<'_, AppState>,
) -> Result<MangaFolderPurgeResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.purge_vanished_manga_folders(paths))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn preview_manga_catalog_recovery(
    state: State<'_, AppState>,
) -> Result<MangaCatalogRecoveryPreview, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.preview_manga_catalog_recovery())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn refresh_manga_catalog_recovery_remote(
    state: State<'_, AppState>,
) -> Result<MangaCatalogRecoveryRemoteResult, CommandError> {
    let library = current_required(state)?;
    let lookup_library = library.clone();
    let ids = tauri::async_runtime::spawn_blocking(move || {
        lookup_library.missing_manga_catalog_recovery_gallery_ids()
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)?;
    if ids.is_empty() {
        return Ok(MangaCatalogRecoveryRemoteResult {
            attempted_count: 0,
            imported_count: 0,
            not_found_count: 0,
        });
    }
    let base_url = library
        .cloud_sync_config()
        .map_err(CommandError::from)?
        .api_base_url
        .ok_or_else(|| CommandError {
            code: "catalog_remote_not_configured",
            message: "카탈로그 원격 조회용 VPS 주소가 설정되지 않았습니다.".into(),
        })?;
    let token = credential::read_cloud_api_token_os().map_err(CommandError::from)?;
    let token = token.expose().to_owned();
    let source =
        crate::catalog_source::VpsCatalogSource::new(&base_url).map_err(CommandError::from)?;
    let catalog_path = library.root().join("catalogs/kdata.db");
    let attempted_count = ids.len() as u64;
    let mut imported_count = 0u64;
    for id in ids {
        let cursor = id.checked_add(1).ok_or_else(|| CommandError {
            code: "invalid_catalog_id",
            message: "카탈로그 ID가 올바르지 않습니다.".into(),
        })?;
        let body = crate::catalog_source::retry_transient(|| {
            source.fetch_search_page_bearer(Some(cursor), &token)
        })
        .await
        .map_err(CommandError::from)?;
        let path = catalog_path.clone();
        let import_library = library.clone();
        let found = tauri::async_runtime::spawn_blocking(move || {
            let previous = import_library.catalog_source_revision().ok().flatten();
            let result = catalog_update::import_targeted_work(&path, &body, id);
            let _ = import_library.catalog_source_published(previous.as_deref());
            result
        })
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)?;
        imported_count += u64::from(found);
    }
    if imported_count > 0 {
        let rebuild_library = library.clone();
        tauri::async_runtime::spawn_blocking(move || rebuild_library.rebuild_catalog_suggestions())
            .await
            .map_err(|_| background_task_error())?
            .map_err(CommandError::from)?;
    }
    Ok(MangaCatalogRecoveryRemoteResult {
        attempted_count,
        imported_count,
        not_found_count: attempted_count - imported_count,
    })
}

#[tauri::command]
pub async fn apply_manga_catalog_recovery(
    state: State<'_, AppState>,
) -> Result<MangaCatalogRecoveryApplyResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.apply_manga_catalog_recovery())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn apply_manga_catalog_recovery_selection(
    selections: Vec<MangaCatalogRecoverySelection>,
    state: State<'_, AppState>,
) -> Result<MangaCatalogRecoveryApplyResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.apply_manga_catalog_recovery_selection(&selections)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn import_vck_catalog(
    vck_root: String,
    state: State<'_, AppState>,
) -> Result<CatalogStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.import_vck_catalog(vck_root.as_ref()))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_online_catalog_status(
    state: State<'_, AppState>,
) -> Result<CatalogStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.catalog_status())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn get_catalog_visibility_policy(
    state: State<'_, AppState>,
) -> Result<CatalogVisibilityPolicy, CommandError> {
    current_required(state)?
        .catalog_visibility_policy()
        .map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn set_catalog_category_hidden(
    category: i64,
    hidden: bool,
    state: State<'_, AppState>,
) -> Result<CatalogVisibilityPolicy, CommandError> {
    current_required(state)?
        .set_catalog_category_hidden(category, hidden)
        .map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn set_catalog_tag_blocked(
    tag: CatalogBlockedTag,
    blocked: bool,
    state: State<'_, AppState>,
) -> Result<CatalogVisibilityPolicy, CommandError> {
    current_required(state)?
        .set_catalog_tag_blocked(tag, blocked)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn search_online_catalog(
    query: CatalogSearchQuery,
    state: State<'_, AppState>,
) -> Result<CatalogSearchPage, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.search_online_catalog(query))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

// Superseded searches release SQLite through its progress callback, including COUNT.
struct CatalogSearchState {
    generation: std::sync::atomic::AtomicU64,
    current_id: std::sync::Mutex<Option<String>>,
    workers: std::sync::atomic::AtomicUsize,
}
impl CatalogSearchState {
    const fn new() -> Self {
        Self {
            generation: std::sync::atomic::AtomicU64::new(0),
            current_id: std::sync::Mutex::new(None),
            workers: std::sync::atomic::AtomicUsize::new(0),
        }
    }
    fn begin(&self, search_id: String) -> u64 {
        let mut current_id = self.current_id.lock().unwrap_or_else(|e| e.into_inner());
        let generation = self.generation.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1;
        *current_id = Some(search_id);
        generation
    }
    fn cancel(&self, search_id: &str) {
        // Serialize the identity check with begin, so a stale cancel cannot
        // invalidate a search that starts between the check and the increment.
        let mut current_id = self.current_id.lock().unwrap_or_else(|e| e.into_inner());
        if current_id.as_deref() == Some(search_id) {
            self.generation.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
            *current_id = None;
        }
    }
    fn cancelled(&self, generation: u64) -> bool {
        self.generation.load(std::sync::atomic::Ordering::Acquire) != generation
    }
}
static CATALOG_SEARCH: CatalogSearchState = CatalogSearchState::new();
struct CatalogSearchPermit<'a>(&'a CatalogSearchState);
impl<'a> CatalogSearchPermit<'a> {
    fn acquire(state: &'a CatalogSearchState, generation: u64) -> Option<Self> {
        use std::sync::atomic::Ordering;
        loop {
            if state.cancelled(generation) { return None; }
            if state.workers.fetch_update(Ordering::AcqRel, Ordering::Acquire,
                |n| (n < 4).then_some(n + 1)).is_ok() { return Some(Self(state)); }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}
impl Drop for CatalogSearchPermit<'_> {
    fn drop(&mut self) { self.0.workers.fetch_sub(1, std::sync::atomic::Ordering::AcqRel); }
}
fn finish_catalog_search(
    result: Result<(), CommandError>,
    cancelled: bool,
    emit: impl FnOnce(crate::library::models::CatalogGroupedSearchEvent) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    // Attempt terminal delivery on errors as well, while retaining the original
    // command error. The channel preserves page/count/end order.
    let end = emit(crate::library::models::CatalogGroupedSearchEvent::End { cancelled });
    result.and(end)
}
#[tauri::command]
pub fn cancel_catalog_search(search_id: String) {
    CATALOG_SEARCH.cancel(&search_id);
}
#[tauri::command]
pub async fn search_catalog_groups(
    query: CatalogSearchQuery,
    search_id: String,
    on_event: tauri::ipc::Channel<crate::library::models::CatalogGroupedSearchEvent>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let generation = CATALOG_SEARCH.begin(search_id);
    let events = on_event.clone();
    let result = async {
        let library = current_required(state)?;
        tauri::async_runtime::spawn_blocking(move || {
            let Some(_permit) = CatalogSearchPermit::acquire(&CATALOG_SEARCH, generation) else { return Ok(()); };
            library.search_catalog_groups_cancellable(query, move || {
                CATALOG_SEARCH.cancelled(generation)
            }, |event| events.send(event).map_err(|_| LibraryError::InvalidOnlineCatalog))
        }).await.map_err(|_| background_task_error())?.map_err(CommandError::from)
    }.await;
    finish_catalog_search(result, CATALOG_SEARCH.cancelled(generation), |event| {
        on_event.send(event).map_err(|_| CommandError::from(LibraryError::InvalidOnlineCatalog))
    })
}

#[tauri::command]
pub async fn get_catalog_group_editions(
    query: crate::library::models::CatalogGroupEditionsQuery,
    state: State<'_, AppState>,
) -> Result<crate::library::models::CatalogGroupEditionsPage, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.get_catalog_group_editions(query))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum CatalogReviewResponse {
    Count(usize),
    Page(crate::library::catalog_review::ReviewPage),
}

#[tauri::command]
pub async fn list_catalog_review(
    state: State<'_, AppState>,
    count_only: Option<bool>,
) -> Result<CatalogReviewResponse, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        if count_only.unwrap_or(false) {
            library
                .catalog_review_count()
                .map(CatalogReviewResponse::Count)
        } else {
            library
                .list_catalog_review()
                .map(CatalogReviewResponse::Page)
        }
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn generate_catalog_review(
    state: State<'_, AppState>,
) -> Result<crate::library::catalog_review::ReviewPage, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.generate_catalog_review())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn decide_catalog_review(
    query: crate::library::catalog_review::ReviewDecision,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.decide_catalog_review(query))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn set_catalog_group_representative(
    query: crate::library::models::CatalogGroupRepresentativeQuery,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.set_catalog_group_representative(query))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn suggest_online_catalog(
    text: String,
    limit: u32,
    state: State<'_, AppState>,
) -> Result<Vec<CatalogSuggestion>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.suggest_online_catalog(&text, limit))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_online_catalog_work_detail(
    identity: CatalogWorkIdentity,
    state: State<'_, AppState>,
) -> Result<CatalogWorkDetail, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.online_catalog_work_detail(&identity))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command(async)]
pub fn set_online_catalog_bookmark(
    identity: CatalogWorkIdentity,
    bookmarked: bool,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    current_required(state)?
        .set_online_catalog_bookmark(&identity, bookmarked)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn update_online_catalog(
    language: Option<CatalogLanguage>,
    max_pages: Option<u32>,
    app: AppHandle,
    state: State<'_, AppState>,
    transport: State<'_, CatalogTransport>,
    update_state: State<'_, CatalogUpdateState>,
) -> Result<CatalogUpdateResult, CommandError> {
    let language = language.unwrap_or(CatalogLanguage::Korean);
    let max_pages = max_pages.unwrap_or(if language == CatalogLanguage::Japanese {
        1
    } else {
        catalog_update::MAX_UPDATE_PAGES
    });
    run_online_catalog_update(app, state, transport, update_state, language, max_pages).await
}

#[tauri::command]
pub async fn reset_japanese_catalog_checkpoint(
    state: State<'_, AppState>,
    update_state: State<'_, CatalogUpdateState>,
) -> Result<CatalogStatus, CommandError> {
    let library = current_required(state)?;
    let _guard = update_state
        .begin()
        .ok_or_else(|| CommandError::from(LibraryError::CatalogTransportBusy))?;
    tauri::async_runtime::spawn_blocking(move || {
        crate::library::catalog_checkpoint::reset_japanese(
            &library.root().join("catalogs/kdata.db"),
        )?;
        library.catalog_status()
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn run_due_online_catalog_update(
    language: Option<CatalogLanguage>,
    app: AppHandle,
    state: State<'_, AppState>,
    transport: State<'_, CatalogTransport>,
    update_state: State<'_, CatalogUpdateState>,
) -> Result<Option<CatalogUpdateResult>, CommandError> {
    if crate::workload::is_restricted() { return Ok(None); }
    let library = current_required(state.clone())?;
    let status = library.catalog_status().map_err(CommandError::from)?;
    let language = language.unwrap_or(CatalogLanguage::Korean);
    let stream = status
        .streams
        .iter()
        .find(|stream| stream.language == language);
    // Initial Japanese ingestion is an explicit, bounded user action only.
    if language == CatalogLanguage::Japanese && stream.is_none_or(|stream| !stream.initial_complete)
    {
        return Ok(None);
    }
    let last_attempt = stream
        .and_then(|stream| stream.last_attempt_at.as_deref())
        .or_else(|| {
            (language == CatalogLanguage::Korean)
                .then_some(status.last_attempt_at.as_deref())
                .flatten()
        });
    if !status.installed
        || !catalog_update::is_update_due(
            status.update_enabled,
            status.update_interval_seconds,
            last_attempt,
            chrono::Utc::now(),
        )
    {
        return Ok(None);
    }
    run_online_catalog_update(
        app,
        state,
        transport,
        update_state,
        language,
        catalog_update::MAX_UPDATE_PAGES,
    )
    .await
    .map(Some)
}

async fn run_online_catalog_update(
    app: AppHandle,
    state: State<'_, AppState>,
    transport: State<'_, CatalogTransport>,
    update_state: State<'_, CatalogUpdateState>,
    language: CatalogLanguage,
    max_pages: u32,
) -> Result<CatalogUpdateResult, CommandError> {
    let library = current_required(state)?;
    let Some(_guard) = update_state.begin() else {
        return Ok(CatalogUpdateResult {
            language,
            added: 0,
            pages: 0,
            reason: CatalogUpdateStopReason::AlreadyRunning,
            last_success_at: library
                .catalog_status()
                .map_err(CommandError::from)?
                .streams
                .into_iter()
                .find(|stream| stream.language == language)
                .and_then(|stream| stream.last_progress_at),
        });
    };
    let mut auto_job_run =
        crate::auto_jobs::Run::begin(&library, "catalog").map_err(CommandError::from)?;
    let vps_base_url = library
        .cloud_sync_config()
        .ok()
        .and_then(|config| config.api_base_url);
    // VPS base url이 설정된 경우 PC는 k-hentai 직접 연결 없이 VPS를 경유한다.
    let result = catalog_update::execute_catalog_update(
        library,
        &transport,
        &app,
        vps_base_url,
        language,
        max_pages,
    )
    .await;
    auto_job_run.finish(result.is_ok(), result.as_ref().ok().map(|r| r.added));
    result.map_err(CommandError::from)
}

#[tauri::command]
pub async fn set_online_catalog_update_settings(
    enabled: bool,
    interval_seconds: u64,
    state: State<'_, AppState>,
) -> Result<CatalogStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.set_catalog_update_settings(enabled, interval_seconds)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_cloud_capture_settings(
    state: State<'_, AppState>,
) -> Result<CloudCaptureSettings, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let config = library.cloud_sync_config().map_err(CommandError::from)?;
    let token_configured = credential::cloud_api_token_status().map_err(CommandError::from)?;
    Ok(CloudCaptureSettings {
        enabled: config.enabled,
        capture_enabled: library.cloud_capture_enabled().map_err(CommandError::from)?,
        api_base_url: config.api_base_url,
        token_configured,
    })
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn set_cloud_capture_settings(
    enabled: bool,
    api_base_url: Option<String>,
    capture_enabled: Option<bool>,
    state: State<'_, AppState>,
) -> Result<CloudCaptureSettings, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let config = library
        .set_cloud_settings(CloudSyncConfig { enabled, api_base_url }, capture_enabled.unwrap_or(enabled))
        .map_err(CommandError::from)?;
    let token_configured = credential::cloud_api_token_status().map_err(CommandError::from)?;
    Ok(CloudCaptureSettings {
        enabled: config.enabled,
        capture_enabled: library.cloud_capture_enabled().map_err(CommandError::from)?,
        api_base_url: config.api_base_url,
        token_configured,
    })
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn set_cloud_api_token(token: String) -> Result<CloudCredentialStatus, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        credential::set_cloud_api_token_os(&token).map_err(CommandError::from)?;
    Ok(CloudCredentialStatus { configured: true })
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn delete_cloud_api_token() -> Result<CloudCredentialStatus, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        credential::delete_cloud_api_token_os().map_err(CommandError::from)?;
    Ok(CloudCredentialStatus { configured: false })
    })
    .await
    .map_err(|_| background_task_error())?
}

/// Store the catalog publisher credential.
///
/// Separate from the general cloud token because catalog publication and
/// authority management are `publisher` operations on the server. The raw value
/// goes only to the OS credential store; it is never returned, logged, or written
/// into library settings.
#[tauri::command]
pub async fn set_cloud_publisher_token(token: String) -> Result<CloudCredentialStatus, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        credential::set_cloud_publisher_token_os(&token).map_err(CommandError::from)?;
    Ok(CloudCredentialStatus { configured: true })
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn delete_cloud_publisher_token() -> Result<CloudCredentialStatus, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        credential::delete_cloud_publisher_token_os().map_err(CommandError::from)?;
    Ok(CloudCredentialStatus { configured: false })
    })
    .await
    .map_err(|_| background_task_error())?
}

/// Whether a publisher credential is stored. Reports presence only, never a value.
#[tauri::command]
pub async fn cloud_publisher_token_status() -> Result<CloudCredentialStatus, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let configured = credential::cloud_publisher_token_status().map_err(CommandError::from)?;
    Ok(CloudCredentialStatus { configured })
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn create_extension_pairing(
    state: State<'_, AppState>,
) -> Result<ExtensionPairingLink, CommandError> {
    let library = current_required(state)?;
    let pairing = tauri::async_runtime::spawn_blocking(move || library.create_extension_pairing())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)?;
    Ok(ExtensionPairingLink { pairing_url: pairing.pairing_url, expires_at: pairing.expires_at })
}

#[tauri::command]
pub async fn test_cloud_capture_connection(
    state: State<'_, AppState>,
) -> Result<CloudCaptureConnectionStatus, CommandError> {
    let library = current_required(state)?;
    let pending_count =
        tauri::async_runtime::spawn_blocking(move || library.test_cloud_capture_connection())
            .await
            .map_err(|_| background_task_error())?
            .map_err(CommandError::from)?;
    Ok(CloudCaptureConnectionStatus { pending_count })
}

#[tauri::command]
pub async fn verify_collection_authority_baseline(
    app: AppHandle,
    state: State<'_, AppState>,
    on_progress: tauri::ipc::Channel<crate::cloud::publication::PublishProgress>,
) -> Result<crate::cloud::collection_authority_verify::VerifyResult, CommandError> {
    use tauri::Manager;
    let library = current_required(state)?;
    let directory = app.path().app_local_data_dir().map_err(|_| CommandError::from(crate::cloud::collection_authority_verify::VerifyError::Save))?;
    tauri::async_runtime::spawn_blocking(move || library.verify_collection_authority_baseline(&directory, &|progress| { let _ = on_progress.send(progress); }))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_collection_trash(
    state: State<'_, AppState>,
) -> Result<crate::library::collection_authority::CollectionTrashPage, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || library.list_collection_trash().map_err(CommandError::from)).await
}

/// Raw cover bytes for one trashed work; an absent cover is `MediaNotFound`.
#[tauri::command]
pub async fn get_collection_trash_cover(
    state: State<'_, AppState>,
    work_id: String,
) -> Result<tauri::ipc::Response, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .collection_trash_cover(&work_id)
            .map_err(CommandError::from)?
            .map(tauri::ipc::Response::new)
            .ok_or_else(|| CommandError::from(LibraryError::MediaNotFound))
    })
    .await
}

#[tauri::command]
pub async fn restore_collection_work(
    state: State<'_, AppState>,
    work_id: String,
    expected_revision: i64,
    library_id: String,
    epoch: i64,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .restore_collection_work(&work_id, expected_revision, &library_id, epoch)
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn open_collection_authority_report(app: AppHandle, path: String) -> Result<(), CommandError> {
    use tauri::Manager;
    use tauri_plugin_opener::OpenerExt;
    let error = || CommandError { code: "collection_authority_report_open_failed", message: "점검 보고서를 열지 못했습니다.".into() };
    let directory = app.path().app_local_data_dir().map_err(|_| error())?.join("collection-authority").canonicalize().map_err(|_| error())?;
    let path = std::path::PathBuf::from(path).canonicalize().map_err(|_| error())?;
    if path.parent() != Some(directory.as_path()) || !path.is_file()
        || !path.file_name().and_then(|s| s.to_str()).is_some_and(|s| s.starts_with("verify-") && s.ends_with(".json")) {
        return Err(error());
    }
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|_| error())
}

#[tauri::command]
pub async fn push_cloud_characters(
    state: State<'_, AppState>,
    on_progress: tauri::ipc::Channel<crate::cloud::publication::PublishProgress>,
) -> Result<crate::cloud::characters::CharacterPublishResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut activity = crate::activities::Job::start("publication_characters", "publication_characters", "모바일 캐릭터 업데이트", None);
        let result = library.push_cloud_characters(&|progress| {
            activity.progress(progress.completed, progress.total, Some(progress.phase.into()));
            let _ = on_progress.send(progress);
        });
        activity.complete(&result);
        result
    })
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn push_cloud_catalog(
    state: State<'_, AppState>,
    on_progress: tauri::ipc::Channel<crate::cloud::publication::PublishProgress>,
) -> Result<crate::cloud::catalog::MobileCatalogPublishResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut activity = crate::activities::Job::start("publication_catalog", "publication_catalog", "카탈로그 게시", None);
        let result = library.push_cloud_catalog(&|progress| {
            activity.progress(progress.completed, progress.total, Some(progress.phase.into()));
            let _ = on_progress.send(progress);
        });
        activity.complete(&result);
        result
    })
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

/// Adopt or catch up with the server-owned bookmark authority (B5, receive only).
///
/// Read-only against the server: no bookmark command is sent from here.
#[tauri::command]
pub async fn reconcile_catalog_bookmarks(
    state: State<'_, AppState>,
) -> Result<crate::library::bookmark_reconciliation::BookmarkReconciliation, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.reconcile_catalog_bookmarks())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Send pending local bookmark intents to the authority (B6).
///
/// Every intent carries the operation id minted with its local mutation, so a
/// repeated call — including after a restart — cannot duplicate a logical write.
#[tauri::command]
pub async fn flush_catalog_bookmark_outbox(
    state: State<'_, AppState>,
) -> Result<crate::library::bookmark_outbox::BookmarkOutboxFlush, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.flush_catalog_bookmark_outbox())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Adopt or catch up with the server Album authority.
///
/// Refuses to receive while any local Album intent is unresolved, reported as
/// `deferredToOutbox`: the user's structural edit takes precedence over an unrelated
/// remote page that would otherwise overwrite it.
#[tauri::command]
pub async fn reconcile_album_authority(
    state: State<'_, AppState>,
) -> Result<crate::library::album_reconciliation::AlbumReconciliation, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.reconcile_albums())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Adopt or catch up with the server Classification authority.
///
/// Refuses to receive while any local Classification intent is unresolved, reported as
/// `deferredToOutbox`: the user's structural edit takes precedence over an unrelated
/// remote page that would otherwise overwrite it. A blocked intent defers receive until
/// a later conflict-resolution batch or user action clears it.
#[tauri::command]
pub async fn reconcile_classification_authority(
    state: State<'_, AppState>,
) -> Result<
    crate::library::classification_authority::ClassificationReconciliation,
    CommandError,
> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.reconcile_classifications())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Send pending local Classification intents to the authority.
///
/// Every intent carries the operation id minted with its local mutation, so a repeated
/// call — including after a restart — cannot duplicate a logical write.
#[tauri::command]
pub async fn flush_classification_outbox(
    state: State<'_, AppState>,
) -> Result<
    crate::library::classification_authority::ClassificationOutboxFlush,
    CommandError,
> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.flush_classification_outbox())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Local-only Classification delivery status, without a network round trip.
#[tauri::command]
pub fn classification_sync_status(
    state: State<'_, AppState>,
) -> Result<crate::library::classification_authority::ClassificationSyncStatus, CommandError> {
    current_required(state)?
        .classification_sync_status()
        .map_err(CommandError::from)
}

/// Send pending local Album intents to the authority.
///
/// Every intent carries the operation id minted with its local mutation, so a repeated
/// call — including after a restart — cannot duplicate a logical write.
#[tauri::command]
pub async fn flush_album_outbox(
    state: State<'_, AppState>,
) -> Result<crate::library::album_authority::AlbumOutboxFlush, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.flush_album_outbox())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Local-only Album delivery status, without a network round trip.
#[tauri::command]
pub fn album_sync_status(
    state: State<'_, AppState>,
) -> Result<crate::library::album_authority::AlbumSyncStatus, CommandError> {
    current_required(state)?
        .album_sync_status()
        .map_err(CommandError::from)
}

/// Local-only view of silent sync trouble (blocked, waiting, dropped and rejected intents,
/// and the background lanes' latest failure). Reads the database and memory only.
#[tauri::command]
pub async fn authority_sync_health(
    state: State<'_, AppState>,
) -> Result<crate::library::authority_pass::AuthoritySyncHealth, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut health = library.authority_sync_health()?;
        let (authority, assets, stopped, authority_held, asset_held) =
            crate::workload::lane_health(library.root());
        health.authority_pass_failure = authority;
        health.asset_lane_failure = assets.or(library.asset_materialization_recovery_failure()?);
        health.assets.stopped = stopped;
        health.assets.held = asset_held;
        health.authority_held = authority_held;
        Ok::<_, crate::library::error::LibraryError>(health)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn acknowledge_authority_drops(state: State<'_, AppState>) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.acknowledge_authority_drops())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn push_cloud_metadata_backup(
    state: State<'_, AppState>,
) -> Result<CloudMetadataBackupResult, CommandError> {
    let library = current_required(state)?;
    let byte_size =
        tauri::async_runtime::spawn_blocking(move || library.push_cloud_metadata_backup())
            .await
            .map_err(|_| background_task_error())?
            .map_err(CommandError::from)?;
    Ok(CloudMetadataBackupResult { byte_size })
}

#[tauri::command]
pub async fn restore_cloud_metadata_backup(
    state: State<'_, AppState>,
) -> Result<crate::cloud::metadata_backup::CloudLibraryRestoreReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.restore_cloud_library_from_server())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

// --- CLOUD-006 배치 3.5: 백필 수동 제어 커맨드 ------------------------------
// 설정 UI 없이 제어된 수동 호출과 향후 UI 재사용을 위한 최소 표면.
// 비즈니스 로직은 cloud/backfill.rs 구현을 그대로 위임한다.
// 자동 시작은 없다: 앱 시작 시 백필을 임의로 구동하지 않는다.

#[tauri::command]
pub async fn cloud_backfill_preflight(
    state: State<'_, AppState>,
) -> Result<crate::library::cloud_preflight::PreflightReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.preflight_full_library())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn cloud_backfill_seed(
    state: State<'_, AppState>,
) -> Result<crate::cloud::backfill::BackfillSeedReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.seed_cloud_backfill_queue())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn cloud_backfill_run_cycle(
    state: State<'_, AppState>,
) -> Result<crate::cloud::backfill::BackfillRunSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.run_cloud_backfill_cycle())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn cloud_backfill_progress(
    state: State<'_, AppState>,
) -> Result<crate::cloud::backfill::BackfillProgress, CommandError> {
    let library = current_required(state)?;
    crate::workload::after_launch_settled().await;
    tauri::async_runtime::spawn_blocking(move || library.cloud_backfill_progress())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn cloud_backfill_retry_failed(
    state: State<'_, AppState>,
) -> Result<crate::cloud::backfill::BackfillRetryReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.retry_failed_cloud_backfill())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn cloud_backfill_set_control_state(
    state: crate::cloud::backfill::BackfillControlState,
    app_state: State<'_, AppState>,
) -> Result<crate::cloud::backfill::BackfillControlState, CommandError> {
    let library = current_required(app_state)?;
    tauri::async_runtime::spawn_blocking(move || library.set_cloud_backfill_control_state(state))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn cloud_backfill_reconcile(
    state: State<'_, AppState>,
) -> Result<crate::cloud::backfill::BackfillReconcileReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.reconcile_cloud_backfill())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// One capture poll's result plus whether the poll may now rest.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CloudCaptureSyncReply {
    #[serde(flatten)]
    result: crate::cloud::captures::CloudCaptureSyncResult,
    /// The server's capture inbox is empty and a live status watcher will announce the next
    /// capture (`cloud://captures-pending`), so the poll may wait for that event.
    signals_quiet: bool,
}

#[tauri::command]
pub async fn run_due_cloud_capture_sync(
    on_progress: tauri::ipc::Channel<IngestOutcome>,
    state: State<'_, AppState>,
) -> Result<CloudCaptureSyncReply, CommandError> {
    // 수집 파일 해시·썸네일 작업이 포함되므로 블로킹 스레드에서 실행한다.
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let result = library.sync_next_cloud_capture(&|outcome| {
            // The client always supplies a channel, even without a progress listener.
            // A closed window does not fail or repeat an already committed import.
            let _ = on_progress.send(outcome.clone());
        })?;
        let signals_quiet = library
            .cloud_sync_config()
            .ok()
            .filter(|config| config.enabled)
            .and_then(|config| config.api_base_url)
            .is_some_and(|endpoint| {
                crate::cloud::status_watch::captures_quiet(
                    &endpoint,
                    crate::cloud::status_watch::unix_now(),
                )
            });
        Ok::<_, LibraryError>(CloudCaptureSyncReply {
            result,
            signals_quiet,
        })
    })
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// 가장 최근 저장된 갤러리 HTML을 VPS에서 받아 페이지 목록으로 만든다.
/// 직렬 resolver: 유효한 manifest 캐시가 있으면 네트워크 없이 즉시 돌아간다.
fn resolved_gallery_from_cache_or_source(
    root: &std::path::Path,
    work_id: u64,
    source: &dyn crate::catalog_source::CatalogSource,
) -> Result<ResolvedGallery, LibraryError> {
    if let Some(manifest) = crate::library::remote_gallery::load_valid_manifest(root, work_id)? {
        return Ok(ResolvedGallery {
            identity: CatalogWorkIdentity::khentai(work_id),
            page_count: manifest.pages.len() as u32,
            page_urls: manifest.pages.into_iter().map(|page| page.url).collect(),
            complete: true,
        });
    }
    let pages = crate::library::remote_gallery::fetch_khentai_gallery(work_id, source)?;
    let page_count = pages.len() as u32;
    let page_urls = pages.iter().map(|page| page.url.clone()).collect();
    crate::library::remote_gallery::write_manifest(
        root,
        &crate::library::remote_gallery::RemoteGalleryManifest::khentai(work_id, pages),
    )?;
    Ok(ResolvedGallery {
        identity: CatalogWorkIdentity::khentai(work_id),
        page_count,
        page_urls,
        complete: true,
    })
}

#[tauri::command]
pub async fn resolve_online_catalog_work(
    identity: CatalogWorkIdentity,
    initial_pages: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ResolvedGallery, CommandError> {
    let work_id = identity.khentai_numeric_id()?;
    let library = current_required(state)?;
    let root = library.root().to_path_buf();
    let vps_base_url = library
        .cloud_sync_config()
        .ok()
        .and_then(|config| config.api_base_url);
    let initial = initial_pages.filter(|count| (1..=100).contains(count));
    tauri::async_runtime::spawn_blocking(move || -> Result<ResolvedGallery, LibraryError> {
        match vps_base_url.as_deref() {
            Some(base_url) => {
                if let Some(manifest) =
                    crate::library::remote_gallery::load_valid_manifest(&root, work_id)?
                {
                    return Ok(ResolvedGallery {
                        identity: CatalogWorkIdentity::khentai(work_id),
                        page_count: manifest.pages.len() as u32,
                        page_urls: manifest.pages.into_iter().map(|page| page.url).collect(),
                        complete: true,
                    });
                }
                let client = crate::catalog_source::VpsCatalogSource::new(base_url)?;
                if let Some(limit) = initial {
                    if let Ok((pages, complete)) = client.fetch_gallery_pages(work_id, Some(limit)) {
                        let page_count = pages.len() as u32;
                        let page_urls = pages.iter().map(|page| page.url.clone()).collect();
                        if complete {
                            crate::library::remote_gallery::write_manifest(
                                &root,
                                &crate::library::remote_gallery::RemoteGalleryManifest::khentai(
                                    work_id, pages,
                                ),
                            )?;
                        }
                        return Ok(ResolvedGallery {
                            identity: CatalogWorkIdentity::khentai(work_id),
                            page_count,
                            page_urls,
                            complete,
                        });
                    }
                }
                if let Ok((pages, true)) = client.fetch_gallery_pages(work_id, None) {
                    let page_count = pages.len() as u32;
                    let page_urls = pages.iter().map(|page| page.url.clone()).collect();
                    crate::library::remote_gallery::write_manifest(
                        &root,
                        &crate::library::remote_gallery::RemoteGalleryManifest::khentai(
                            work_id, pages,
                        ),
                    )?;
                    return Ok(ResolvedGallery {
                        identity: CatalogWorkIdentity::khentai(work_id),
                        page_count,
                        page_urls,
                        complete: true,
                    });
                }
                resolved_gallery_from_cache_or_source(&root, work_id, &client)
            }
            None => {
                // VPS 미설정 시 기존 동작: PC가 k-hentai에 직접 닿는다(레거시).
                let html = crate::library::remote_gallery::fetch_gallery_html_direct(work_id)?;
                let pages = crate::library::remote_gallery::parse_khentai_gallery(&html)?;
                let page_count = pages.len() as u32;
                let page_urls = pages.iter().map(|page| page.url.clone()).collect();
                crate::library::remote_gallery::write_manifest(
                    &root,
                    &crate::library::remote_gallery::RemoteGalleryManifest::khentai(work_id, pages),
                )?;
                Ok(ResolvedGallery {
                    identity: CatalogWorkIdentity::khentai(work_id),
                    page_count,
                    page_urls,
                    complete: true,
                })
            }
        }
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub fn get_remote_reading_progress(
    identity: CatalogWorkIdentity,
    state: State<'_, AppState>,
) -> Result<Option<RemoteReadingProgress>, CommandError> {
    crate::library::remote_progress::get_progress(
        &current_required(state)?,
        identity.provider.as_str(),
        &identity.provider_work_id,
    )
    .map_err(CommandError::from)
}

#[tauri::command]
pub fn save_remote_reading_progress(
    progress: RemoteReadingProgress,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::library::remote_progress::save_progress(&current_required(state)?, &progress)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn clear_remote_manga_cache(state: State<'_, AppState>) -> Result<(), CommandError> {
    let root = current_required(state)?.root().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        crate::library::remote_media::clear_remote_cache(&root)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub fn inspect_book_import(
    root: String,
    state: State<'_, AppState>,
) -> Result<BookImportPlan, CommandError> {
    let library = current_required(state)?;
    library
        .inspect_book_import(&root)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn inspect_legacy_package_migration(
    package_root: String,
    metadata_snapshot: String,
    book_root: String,
    state: State<'_, AppState>,
) -> Result<LegacyPackageMigrationPlan, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let paths = LegacyPackagePaths {
            library_root: library.root().to_path_buf(),
            package_root: package_root.into(),
            metadata_snapshot: metadata_snapshot.into(),
            book_root: book_root.into(),
        };
        legacy_package_migration::inspect_legacy_package_migration(&paths)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn import_book_collections(
    root: String,
    state: State<'_, AppState>,
) -> Result<BookMigrationReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.import_book_collections(&root))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn execute_legacy_package_migration(
    package_root: String,
    metadata_snapshot: String,
    book_root: String,
    expected_fingerprint: String,
    state: State<'_, AppState>,
) -> Result<LegacyPackageMigrationReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let paths = LegacyPackagePaths {
            library_root: library.root().to_path_buf(),
            package_root: package_root.into(),
            metadata_snapshot: metadata_snapshot.into(),
            book_root: book_root.into(),
        };
        let plan = legacy_package_migration::inspect_legacy_package_migration(&paths)?;
        if plan.source.fingerprint != expected_fingerprint {
            return Err(LibraryError::InvalidLegacyPackage(
                "source changed after the migration preview".into(),
            ));
        }
        library.execute_legacy_package_migration(&plan, |_| {})
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn encrypted_vault_status(
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.encrypted_vault_status())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn create_encrypted_vault(
    root: String,
    mut password: String,
    remember: bool,
    state: State<'_, AppState>,
) -> Result<crate::library::models::CreatedEncryptedVault, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let result = library.create_encrypted_vault(std::path::Path::new(&root), &password, remember);
        zeroize::Zeroize::zeroize(&mut password);
        result
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn unlock_encrypted_vault(
    secret: crate::library::models::EncryptedVaultSecretInput,
    remember: bool,
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.unlock_encrypted_vault(&secret, remember))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn lock_encrypted_vault(
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultStatus, CommandError> {
    Ok(current_required(state)?.lock_encrypted_vault())
}

#[tauri::command]
pub async fn forget_encrypted_vault_key(
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultStatus, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.forget_encrypted_vault_key())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn change_encrypted_vault_password(
    current: crate::library::models::EncryptedVaultSecretInput,
    mut new_password: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let result = library.change_encrypted_vault_password(&current, &new_password);
        zeroize::Zeroize::zeroize(&mut new_password);
        result
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn import_into_encrypted_vault(
    source_folder: String,
    on_progress: tauri::ipc::Channel<crate::library::models::EncryptedVaultImportProgress>,
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultImportReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut activity = crate::activities::Job::start("vault_import", "vault_import", "비밀 보관함 가져오기", None);
        let result = library.import_into_encrypted_vault(std::path::Path::new(&source_folder), &mut |progress| {
            activity.progress(progress.processed, Some(progress.total), None);
            let _ = on_progress.send(progress.clone());
        });
        activity.complete(&result);
        result
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

/// The current or last Private Vault import, so the UI can reattach to it after leaving
/// the vault view or reloading.
#[tauri::command]
pub fn encrypted_vault_import_status(
    state: State<'_, AppState>,
) -> Result<Option<crate::library::models::EncryptedVaultImportJob>, CommandError> {
    Ok(current_required(state)?.encrypted_vault_import_job())
}

#[tauri::command]
pub fn list_encrypted_vault_items(
    query: crate::library::models::EncryptedVaultQuery,
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultItemPage, CommandError> {
    current_required(state)?
        .list_encrypted_vault_items(query)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn set_encrypted_vault_title(
    item_id: String,
    title: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.set_encrypted_vault_title(&item_id, title.as_deref()))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// "이 프레임을 썸네일로" for a library video.
#[tauri::command]
pub async fn set_video_thumbnail_from_frame(
    asset_id: String,
    time_ms: u64,
    state: State<'_, AppState>,
) -> Result<crate::library::models::AssetSummary, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.set_video_thumbnail_from_frame(&asset_id, time_ms))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Fills in the length of a few vault videos imported before it was recorded.
#[tauri::command]
pub async fn fill_encrypted_vault_video_durations(
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultDurationFill, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.fill_encrypted_vault_video_durations(|item_id, work| {
            crate::extension_api::with_vault_stream(&library, item_id, work)
        })
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

/// "이 프레임을 썸네일로" for a vault video: the frame is read through a decrypting loopback
/// stream of its own, never from a plaintext file.
#[tauri::command]
pub async fn set_encrypted_vault_thumbnail_from_frame(
    item_id: String,
    time_ms: u64,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.set_encrypted_vault_thumbnail_from_frame(&item_id, time_ms, |item_id, work| {
            crate::extension_api::with_vault_stream(&library, item_id, work)
        })
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

/// "이 프레임을 썸네일로" for a vault video when the viewer captured the frame itself
/// (`image` is any decodable image; it is re-encoded like other vault thumbnails).
#[tauri::command]
pub async fn set_encrypted_vault_thumbnail_image(
    item_id: String,
    image: Vec<u8>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.set_encrypted_vault_thumbnail(&item_id, &image))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Stores vault video lengths the viewer measured itself (FFprobe could not read them).
#[tauri::command]
pub async fn record_encrypted_vault_video_durations(
    durations: Vec<crate::library::models::EncryptedVaultDuration>,
    state: State<'_, AppState>,
) -> Result<usize, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.record_encrypted_vault_video_durations(&durations))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn list_encrypted_vault_folders(
    state: State<'_, AppState>,
) -> Result<Vec<crate::library::models::EncryptedVaultFolder>, CommandError> {
    current_required(state)?
        .list_encrypted_vault_folders()
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn create_encrypted_vault_folder(
    name: String,
    parent_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultFolder, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.create_encrypted_vault_folder(&name, parent_id.as_deref())
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn rename_encrypted_vault_folder(
    folder_id: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.rename_encrypted_vault_folder(&folder_id, &name))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn move_encrypted_vault_folder(
    folder_id: String,
    parent_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.move_encrypted_vault_folder(&folder_id, parent_id.as_deref())
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn delete_encrypted_vault_folder(
    folder_id: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.delete_encrypted_vault_folder(&folder_id))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn move_encrypted_vault_items_to_folder(
    item_ids: Vec<String>,
    folder_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.move_encrypted_vault_items_to_folder(&item_ids, folder_id.as_deref())
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn import_files_into_encrypted_vault(
    files: Vec<String>,
    on_progress: tauri::ipc::Channel<crate::library::models::EncryptedVaultImportProgress>,
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultImportReport, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut activity = crate::activities::Job::start("vault_import", "vault_import", "비밀 보관함 가져오기", None);
        let files = files.into_iter().map(std::path::PathBuf::from).collect::<Vec<_>>();
        let result = library.import_files_into_encrypted_vault(&files, &mut |progress| {
            activity.progress(progress.processed, Some(progress.total), None);
            let _ = on_progress.send(progress.clone());
        });
        activity.complete(&result);
        result
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn trash_encrypted_vault_items(
    item_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.trash_encrypted_vault_items(&item_ids))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn restore_encrypted_vault_items(
    item_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.restore_encrypted_vault_items(&item_ids))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

/// Permanently deletes the given items; only items already in the vault trash qualify.
#[tauri::command]
pub async fn delete_encrypted_vault_items(
    item_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.delete_encrypted_vault_items(&item_ids))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn empty_encrypted_vault_trash(
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.empty_encrypted_vault_trash())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn export_encrypted_vault_items(
    item_ids: Vec<String>,
    destination: String,
    on_progress: tauri::ipc::Channel<crate::library::models::EncryptedVaultExportProgress>,
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultExportProgress, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut activity = crate::activities::Job::start("vault_export", "vault_export", "비밀 보관함 내보내기", None);
        let result = library.export_encrypted_vault_items(&item_ids, std::path::Path::new(&destination), &mut |progress| {
            activity.progress(progress.processed, Some(progress.total), None);
            let _ = on_progress.send(progress.clone());
        });
        activity.complete(&result);
        result
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

/// The current or last Private Vault export, so the UI can reattach to it.
#[tauri::command]
pub fn encrypted_vault_export_status(
    state: State<'_, AppState>,
) -> Result<Option<crate::library::models::EncryptedVaultExportJob>, CommandError> {
    Ok(current_required(state)?.encrypted_vault_export_job())
}

#[tauri::command]
pub fn preview_encrypted_vault_sidecar_cleanup(
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultSidecarCleanupPreview, CommandError> {
    current_required(state)?
        .preview_encrypted_vault_sidecar_cleanup()
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn apply_encrypted_vault_sidecar_cleanup(
    state: State<'_, AppState>,
) -> Result<crate::library::models::EncryptedVaultSidecarCleanupResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.apply_encrypted_vault_sidecar_cleanup())
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}

#[tauri::command]
pub fn get_collection_source_root(
    state: State<'_, AppState>,
) -> Result<Option<String>, CommandError> {
    let library = current_required(state)?;
    library.collection_source_root().map_err(CommandError::from)
}

#[tauri::command]
pub async fn set_collection_source_root(
    path: Option<String>,
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library
            .set_collection_source_root(path.as_deref())
            .map_err(CommandError::from)?;
        library
            .backfill_legacy_collection_kinds()
            .map_err(CommandError::from)
    })
    .await
    .map_err(|_| background_task_error())?
}

#[tauri::command]
pub async fn list_collection_covers(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<CollectionCover>, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .list_collection_covers(&collection_id)
            .map_err(CommandError::from)
    })
    .await
}

#[tauri::command]
pub async fn list_collection_volumes(
    collection_id: String,
    on_progress: tauri::ipc::Channel<VolumeImportProgress>,
    state: State<'_, AppState>,
) -> Result<Vec<CollectionVolume>, CommandError> {
    let library = current_required(state)?;
    let queued = std::time::Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        let spawn_wait_ms = queued.elapsed().as_secs_f64() * 1000.0;
        let mut reporter: Box<dyn FnMut(u32, u32) + Send> = Box::new(move |imported, total| {
            let _ = on_progress.send(VolumeImportProgress { imported, total });
        });
        let result = library.list_collection_volumes_with(
            &collection_id,
            Some(reporter.as_mut() as &mut dyn FnMut(u32, u32)),
        )
        .inspect(|_| crate::manga_scans::wake());
        crate::perf_log::native_record(
            "collection.volumes.dispatch",
            serde_json::json!({
                "spawnWaitMs": spawn_wait_ms,
                "totalMs": queued.elapsed().as_secs_f64() * 1000.0,
                "ok": result.is_ok(),
            }),
        );
        result
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn import_collection_artworks(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<u64, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.import_local_collection_artworks(&collection_id)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_collection_work_artworks(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<WorkArtworkSummary>, CommandError> {
    let library = current_required(state)?;
    library
        .list_collection_work_artworks(&collection_id)
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn sync_mangadex_volume_covers(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<MangaDexVolumeSyncResult, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.sync_mangadex_volume_covers(&collection_id)
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

/// Run blocking work (SQLite locks, OS credential stores) off the UI thread.
async fn off_ui_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| background_task_error())?
}

fn background_task_error() -> CommandError {
    CommandError {
        code: "background_task_failed",
        message: "백그라운드 작업을 완료하지 못했습니다. 다시 시도해 주세요.".into(),
    }
}

fn current(state: State<'_, AppState>) -> Option<Library> {
    state.current_library()
}

fn current_required(state: State<'_, AppState>) -> Result<Library, CommandError> {
    current(state).ok_or_else(|| CommandError {
        code: "library_not_open",
        message: "먼저 라이브러리를 선택해 주세요.".into(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn catalog_review_count_response_preserves_the_existing_page_wire_shape() {
        assert_eq!(
            serde_json::to_value(super::CatalogReviewResponse::Count(7)).unwrap(),
            serde_json::json!(7)
        );
        let page = super::CatalogReviewResponse::Page(crate::library::catalog_review::ReviewPage {
            rows: vec![],
            inspected_works: 0,
            comparisons: 0,
            skipped_buckets: 0,
        });
        assert_eq!(
            serde_json::to_value(page).unwrap(),
            serde_json::json!({
                "rows": [], "inspectedWorks": 0, "comparisons": 0, "skippedBuckets": 0,
            })
        );
    }

    use std::{io, path::PathBuf};

    use crate::library::{
        error::LibraryError,
        models::{
            ReleaseWatchEvent, ReleaseWatchEventKind, ReleaseWatchRunResult,
            ReleaseWatchRunStopReason,
        },
    };

    use super::{
        open_library_at, open_library_in_state, run_release_watch_with_key, AppState, CommandError,
    };

    #[test]
    fn command_error_has_stable_json_fields() {
        let error = CommandError::from(LibraryError::ClassificationNotFound);
        let value = serde_json::to_value(error).unwrap();

        assert_eq!(value["code"], "classification_not_found");
        assert_eq!(value["message"], "요청한 분류 항목을 찾을 수 없습니다.");
    }

    #[test]
    fn catalog_query_errors_have_a_stable_code_and_source_position() {
        let error = CommandError::from(LibraryError::CatalogQuerySyntax {
            start: 7,
            end: 7,
            message: "검색 조건이 더 필요합니다".into(),
        });
        let value = serde_json::to_value(error).unwrap();

        assert_eq!(value["code"], "catalog_query_syntax");
        assert_eq!(value["message"], "검색식 7..7 위치: 검색 조건이 더 필요합니다");
    }

    #[test]
    fn release_watch_commands_serialize_public_fields_only() {
        let value = serde_json::json!({
            "run": ReleaseWatchRunResult {
                checked: 2,
                changed_collections: 1,
                skipped: 0,
                stop_reason: Some(ReleaseWatchRunStopReason::RateLimited),
            },
            "events": [ReleaseWatchEvent {
                id: "event-1".into(),
                kind: ReleaseWatchEventKind::ReleaseDateChanged,
                volume_number: 12,
                previous_value: Some("2026-08-21".into()),
                current_value: Some("2026-08-23".into()),
                detected_at: "2026-08-22T00:00:00Z".into(),
            }],
        });

        assert_eq!(value["run"]["changedCollections"], 1);
        assert_eq!(value["run"]["stopReason"], "rate_limited");
        assert_eq!(value["events"][0]["kind"], "release_date_changed");
        assert_eq!(value["events"][0]["volumeNumber"], 12);
        let serialized = value.to_string();
        for forbidden in ["ttbKey", "providerUrl", "providerDataJson", "relativePath"] {
            assert!(!serialized.contains(forbidden));
        }
    }

    #[test]
    fn missing_aladin_credential_returns_a_public_release_watch_stop() {
        let temp = tempfile::tempdir().unwrap();
        let library = crate::library::Library::open(temp.path()).unwrap();

        let result =
            run_release_watch_with_key(&library, Err(LibraryError::AladinCredentialNotConfigured))
                .unwrap();

        assert_eq!(result.checked, 0);
        assert_eq!(result.changed_collections, 0);
        assert_eq!(result.skipped, 0);
        assert_eq!(
            result.stop_reason,
            Some(ReleaseWatchRunStopReason::CredentialNotConfigured)
        );
        assert!(matches!(
            run_release_watch_with_key(&library, Err(LibraryError::CredentialStoreFailed)),
            Err(LibraryError::CredentialStoreFailed)
        ));
    }

    #[test]
    fn invalid_classification_appearance_has_a_stable_public_error() {
        let error = CommandError::from(LibraryError::InvalidClassificationAppearance);

        assert_eq!(error.code, "invalid_classification_appearance");
        assert_eq!(error.message, "지원하지 않는 폴더 아이콘 또는 색상입니다.");
    }

    #[test]
    fn asset_source_metadata_errors_have_stable_codes() {
        assert_eq!(
            CommandError::from(LibraryError::InvalidSourcePublishedAt).code,
            "invalid_source_published_at"
        );
        assert_eq!(
            CommandError::from(LibraryError::InvalidCreatorUrl).code,
            "invalid_creator_url"
        );
    }

    #[test]
    fn mangadex_errors_have_stable_codes() {
        assert_eq!(
            CommandError::from(LibraryError::MangaDexRateLimited).code,
            "mangadex_rate_limited"
        );
        assert_eq!(
            CommandError::from(LibraryError::InvalidWorkArtwork).code,
            "invalid_work_artwork"
        );
        assert_eq!(
            CommandError::from(LibraryError::DuplicateProviderBinding).code,
            "duplicate_provider_binding"
        );
    }

    #[test]
    fn aladin_errors_have_stable_codes() {
        let cases = [
            (
                LibraryError::AladinCredentialNotConfigured,
                "aladin_credential_not_configured",
            ),
            (
                LibraryError::InvalidAladinCredential,
                "invalid_aladin_credential",
            ),
            (LibraryError::InvalidAladinQuery, "invalid_aladin_query"),
            (LibraryError::AladinTimedOut, "aladin_timed_out"),
            (LibraryError::AladinRateLimited, "aladin_rate_limited"),
            (
                LibraryError::InvalidAladinResponse,
                "invalid_aladin_response",
            ),
            (
                LibraryError::AmbiguousAladinBinding,
                "ambiguous_aladin_binding",
            ),
            (
                LibraryError::DuplicateAladinProviderItem,
                "duplicate_aladin_provider_item",
            ),
            (
                LibraryError::CredentialStoreUnavailable,
                "credential_store_unavailable",
            ),
            (LibraryError::CredentialStoreLocked, "credential_store_locked"),
        ];
        for (error, expected) in cases {
            assert_eq!(CommandError::from(error).code, expected);
        }
    }

    #[test]
    fn maps_igdb_errors_without_secret_details() {
        let cases = [
            (LibraryError::IgdbUnauthorized, "igdb_unauthorized"),
            (LibraryError::IgdbRateLimited, "igdb_rate_limited"),
            (LibraryError::IgdbTimedOut, "igdb_timed_out"),
            (LibraryError::IgdbUnavailable, "igdb_unavailable"),
            (LibraryError::IgdbNotFound, "igdb_not_found"),
            (LibraryError::IgdbInvalidImageId, "igdb_invalid_image_id"),
            (LibraryError::IgdbInvalidResponse, "igdb_invalid_response"),
        ];
        for (error, code) in cases {
            let public = CommandError::from(error);
            assert_eq!(public.code, code);
            assert!(!public.message.contains("client-secret"));
            assert!(!public.message.contains("access_token"));
            assert!(!public.message.contains("images.igdb.com"));
        }
    }

    #[test]
    fn maps_tmdb_errors_without_secret_details() {
        let cases = [
            (
                LibraryError::TmdbCredentialNotConfigured,
                "tmdb_credential_not_configured",
            ),
            (
                LibraryError::InvalidTmdbCredentialValue,
                "invalid_tmdb_credential_value",
            ),
            (LibraryError::TmdbUnauthorized, "tmdb_unauthorized"),
            (LibraryError::TmdbRateLimited, "tmdb_rate_limited"),
            (LibraryError::TmdbTimedOut, "tmdb_timed_out"),
            (LibraryError::TmdbUnavailable, "tmdb_unavailable"),
            (LibraryError::TmdbNotFound, "tmdb_not_found"),
            (LibraryError::TmdbInvalidResponse, "tmdb_invalid_response"),
            (
                LibraryError::TmdbInvalidImagePath,
                "tmdb_invalid_image_path",
            ),
            (LibraryError::InvalidTmdbIdentity, "invalid_tmdb_identity"),
        ];
        for (error, code) in cases {
            let public = CommandError::from(error);
            assert_eq!(public.code, code);
            assert!(!public.message.contains("api.themoviedb.org"));
            assert!(!public.message.contains("eyJhbGciOiJIUzI1NiIs"));
        }
    }

    #[test]
    fn library_safety_errors_have_stable_codes() {
        let in_use = serde_json::to_value(CommandError::from(LibraryError::LibraryInUse)).unwrap();
        assert_eq!(
            in_use["message"],
            "다른 Lakomics에서 사용 중인 라이브러리입니다."
        );

        let cases = [
            (LibraryError::LibraryInUse, "library_in_use"),
            (
                LibraryError::LibraryLock {
                    path: PathBuf::from(".lakomics.lock"),
                    source: io::Error::other("lock failed"),
                },
                "library_lock_failed",
            ),
            (
                LibraryError::Backup {
                    path: PathBuf::from("snapshot.sqlite"),
                    source: io::Error::other("backup failed"),
                },
                "backup_failed",
            ),
            (LibraryError::InvalidBackup, "invalid_backup"),
            (
                LibraryError::RestoreFailed {
                    recovery_path: PathBuf::from("library.sqlite.restore-old.sqlite"),
                },
                "restore_failed",
            ),
        ];

        for (error, code) in cases {
            let value = serde_json::to_value(CommandError::from(error)).unwrap();
            assert_eq!(value["code"], code);
        }
    }

    /// The restore guard's refusals are user-visible states, not generic failures.
    #[test]
    fn restore_guard_errors_have_stable_codes_and_no_internal_paths() {
        let active = CommandError::from(LibraryError::RestoreAuthorityActive {
            domains: "catalog-bookmarks".into(),
        });
        assert_eq!(active.code, "restore_authority_active");
        assert!(active.message.contains("catalog-bookmarks"));

        let unknown = CommandError::from(LibraryError::RestoreAuthorityUnknown);
        assert_eq!(unknown.code, "restore_authority_unknown");

        let unsupported = CommandError::from(LibraryError::SyncProtocolUnsupported);
        assert_eq!(unsupported.code, "sync_protocol_unsupported");

        for message in [active.message, unknown.message, unsupported.message] {
            assert!(!message.contains("library.sqlite"));
            assert!(!message.contains("C:\\library"));
        }
    }

    #[test]
    fn unsupported_video_has_a_stable_public_error() {
        let error = CommandError::from(LibraryError::UnsupportedVideo);

        assert_eq!(error.code, "unsupported_video");
        assert_eq!(
            error.message,
            "영상 형식을 지원하지 않거나 파일이 손상됐습니다"
        );
    }

    #[test]
    fn similarity_errors_have_stable_codes_without_internal_details() {
        for (error, code) in [
            (
                LibraryError::InvalidPerceptualHash,
                "invalid_perceptual_hash",
            ),
            (
                LibraryError::SimilarityReviewNotFound,
                "similarity_review_not_found",
            ),
            (
                LibraryError::SimilarityReviewConflict,
                "similarity_review_conflict",
            ),
        ] {
            let error = CommandError::from(error);
            assert_eq!(error.code, code);
            assert!(!error.message.contains("review-1"));
            assert!(!error.message.contains("C:\\library"));
        }
    }

    #[test]
    fn backup_command_errors_do_not_expose_internal_backup_paths() {
        let error = CommandError::from(LibraryError::Backup {
            path: PathBuf::from(r"C:\\library\\backups\\daily-secret.sqlite"),
            source: io::Error::other("backup failed"),
        });

        assert!(!error.message.contains("daily-secret.sqlite"));
        assert!(!error.message.contains("C:\\library"));
    }

    #[test]
    fn drag_command_errors_have_stable_codes_without_internal_paths() {
        let invalid = CommandError::from(LibraryError::InvalidAssetSelection);
        assert_eq!(invalid.code, "invalid_asset_selection");

        let failed = CommandError::from(LibraryError::AssetDragFailed {
            source: io::Error::other(r"C:\library\.drag-out\secret.png"),
        });
        assert_eq!(failed.code, "asset_drag_failed");
        assert!(!failed.message.contains("secret.png"));
        assert!(!failed.message.contains("C:\\library"));
    }

    #[test]
    fn opening_a_missing_library_root_returns_an_error_without_creating_it() {
        let temp = tempfile::tempdir().unwrap();
        let missing = temp.path().join("missing-library");

        let error = open_library_at(missing.to_string_lossy().into_owned()).unwrap_err();

        assert_eq!(error.code, "library_root_unavailable");
        assert_eq!(error.message, "선택한 라이브러리 폴더를 찾을 수 없습니다.");
        assert!(!missing.exists());
    }

    #[test]
    fn reopening_the_current_library_reuses_its_existing_lease() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("library");
        std::fs::create_dir(&root).unwrap();
        let state = AppState::default();

        let first =
            open_library_in_state(root.to_string_lossy().into_owned(), &state, None).unwrap();
        let second =
            open_library_in_state(root.to_string_lossy().into_owned(), &state, None).unwrap();

        assert_eq!(second, first);
        assert_eq!(second.root, root.to_string_lossy());
    }

    #[test]
    fn switching_libraries_locks_the_previous_private_vault() {
        use crate::library::models::EncryptedVaultState;

        let temp = tempfile::tempdir().unwrap();
        let (first_root, second_root, vault) = (
            temp.path().join("first"),
            temp.path().join("second"),
            temp.path().join("vault"),
        );
        for dir in [&first_root, &second_root, &vault] {
            std::fs::create_dir(dir).unwrap();
        }
        let state = AppState::default();
        open_library_in_state(first_root.to_string_lossy().into_owned(), &state, None).unwrap();
        let first = state.current_library().unwrap();
        first
            .create_encrypted_vault(&vault, "correct horse", false)
            .unwrap();
        assert_eq!(
            first.encrypted_vault_status().unwrap().state,
            EncryptedVaultState::Unlocked
        );

        open_library_in_state(second_root.to_string_lossy().into_owned(), &state, None).unwrap();
        assert_eq!(
            first.encrypted_vault_status().unwrap().state,
            EncryptedVaultState::Locked
        );
    }
}

#[cfg(test)]
mod catalog_admission_tests {
    use super::{finish_catalog_search, CatalogSearchPermit, CatalogSearchState, CommandError};
    use crate::library::models::{CatalogGroupedPage, CatalogGroupedSearchEvent};

    #[test]
    fn stale_cancel_does_not_cancel_a_newer_generation() {
        let state = CatalogSearchState::new();
        let old = state.begin("old".into());
        let fresh = state.begin("fresh".into());
        assert!(state.cancelled(old));
        state.cancel("old");
        assert!(!state.cancelled(fresh));
        state.cancel("fresh");
        assert!(state.cancelled(fresh));
        let newest = state.begin("newest".into());
        state.cancel("fresh");
        assert!(!state.cancelled(newest));
    }

    #[test]
    fn superseded_search_without_a_permit_still_emits_end() {
        let state = CatalogSearchState::new();
        let old = state.begin("old".into());
        state.begin("fresh".into());
        assert!(CatalogSearchPermit::acquire(&state, old).is_none());
        let mut events = Vec::new();
        finish_catalog_search(Ok(()), state.cancelled(old), |event| {
            events.push(event);
            Ok(())
        }).unwrap();
        assert_eq!(events, vec![CatalogGroupedSearchEvent::End { cancelled: true }]);
    }

    #[test]
    fn terminal_event_follows_page_and_count() {
        let mut events = vec![
            CatalogGroupedSearchEvent::Page {
                page: CatalogGroupedPage { works: vec![], page: 0, page_size: 48 },
            },
            CatalogGroupedSearchEvent::Count { total_count: 0 },
        ];
        finish_catalog_search(Ok(()), false, |event| {
            events.push(event);
            Ok(())
        }).unwrap();
        assert!(matches!(events.as_slice(), [
            CatalogGroupedSearchEvent::Page { .. },
            CatalogGroupedSearchEvent::Count { .. },
            CatalogGroupedSearchEvent::End { cancelled: false },
        ]));
        assert_eq!(serde_json::to_value(events.last().unwrap()).unwrap(),
            serde_json::json!({ "type": "end", "cancelled": false }));
    }

    #[test]
    fn terminal_event_preserves_command_errors_even_if_delivery_fails() {
        let mut events = Vec::new();
        let result = finish_catalog_search(
            Err(CommandError { code: "search_failed", message: "original".into() }),
            false,
            |event| {
                events.push(event);
                Err(CommandError { code: "delivery_failed", message: "channel".into() })
            },
        );
        assert_eq!(events, vec![CatalogGroupedSearchEvent::End { cancelled: false }]);
        assert_eq!(result.unwrap_err().code, "search_failed");
    }

    #[test]
    fn latest_search_waits_for_a_slot_and_superseded_waiters_exit() {
        let state = std::sync::Arc::new(CatalogSearchState::new());
        let old = state.begin("old".into());
        let permits = (0..4).map(|_| CatalogSearchPermit::acquire(&state, old).unwrap()).collect::<Vec<_>>();
        let fresh = state.begin("fresh".into());
        assert!(CatalogSearchPermit::acquire(&state, old).is_none());
        let (send, receive) = std::sync::mpsc::channel();
        let worker_state = state.clone();
        let worker = std::thread::spawn(move || {
            let _permit = CatalogSearchPermit::acquire(&worker_state, fresh).unwrap();
            send.send(()).unwrap();
        });
        assert!(receive.recv_timeout(std::time::Duration::from_millis(50)).is_err());
        drop(permits);
        receive.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
        worker.join().unwrap();
    }
}

#[tauri::command]
pub async fn run_due_mobile_publications(app: tauri::AppHandle, state: State<'_, AppState>, order_ids: Vec<String>) -> Result<(),CommandError> {
    let picker_state = state.inner().clone();
    let library=current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.save_mobile_navigation_order(order_ids)?;
        let (order, pins) = crate::extension_api::picker_display_context(&app, &picker_state, &library)?;
        library.save_picker_display(order, pins)
    })
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn sync_asset_authority(state: State<'_, AppState>) -> Result<crate::library::asset_authority::AssetSyncResult,CommandError>{
    let library=current_required(state)?;
    tauri::async_runtime::spawn_blocking(move ||library.sync_asset_authority()).await.map_err(|_|background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_collection_work_record(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<crate::library::collection_pc::WorkRecord, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .collection_work_record(&collection_id)
            .map_err(CommandError::from)
    })
    .await
}
/// The shelf's per-case data in one read, off the main thread: a list of a few hundred cases
/// asking one by one blocked the window's frames.
#[tauri::command]
pub async fn list_collection_shelf_cases(
    collection_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<crate::library::collection_pc::ShelfCase>, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.collection_shelf_cases(&collection_ids))
        .await
        .map_err(|_| background_task_error())?
        .map_err(CommandError::from)
}
#[tauri::command]
pub fn save_collection_work_record(
    collection_id: String,
    edit: crate::library::collection_pc::WorkRecordEdit,
    state: State<'_, AppState>,
) -> Result<crate::library::collection_pc::WorkRecord, CommandError> {
    current_required(state)?
        .save_collection_work_record(&collection_id, edit)
        .map_err(CommandError::from)
}
#[tauri::command]
pub async fn list_collection_cover_focus(
    collection_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<crate::library::collection_pc::CoverFocus>, CommandError> {
    let library = current_required(state)?;
    off_ui_thread(move || {
        library
            .collection_cover_focus(&collection_id)
            .map_err(CommandError::from)
    })
    .await
}
#[tauri::command]
pub async fn start_collection_cover_focus(
    collection_id: String,
    on_focus: tauri::ipc::Channel<crate::library::collection_pc::CoverFocus>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::library::collection_pc::FocusJobResult, CommandError> {
    let library = current_required(state)?;
    crate::library::collection_authority::fence_collection_operation(&*library.connection()?)?;
    let (script, settings) = characters::runtime_paths(&app)?;
    let config = crate::library::character_worker::RuntimeConfig::configured(script, &settings)?;
    tauri::async_runtime::spawn_blocking(move || {
        library.compute_collection_cover_focus(&collection_id, &config, &|focus| {
            let _ = on_focus.send(focus);
        })
    })
    .await
    .map_err(|_| background_task_error())?
    .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_cloud_sync_hold(endpoint: String, state: State<'_, AppState>) -> Result<crate::library::sync_hold::Status, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.cloud_sync_hold(&endpoint))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}

#[tauri::command]
pub async fn set_cloud_sync_hold(endpoint: String, held: bool, state: State<'_, AppState>) -> Result<crate::library::sync_hold::Status, CommandError> {
    let library = current_required(state)?;
    tauri::async_runtime::spawn_blocking(move || library.set_cloud_sync_hold(&endpoint, held))
        .await.map_err(|_| background_task_error())?.map_err(CommandError::from)
}
