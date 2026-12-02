use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbCredentials {
    pub client_id: String,
    pub client_secret: String,
}

impl fmt::Debug for IgdbCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("IgdbCredentials")
            .field("client_id", &"[redacted]")
            .field("client_secret", &"[redacted]")
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbSeriesData {
    pub status: Option<String>,
    pub last_air_date: Option<String>,
    pub seasons: Vec<TmdbSeason>,
    pub cast: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbSeason {
    pub id: i64,
    pub season_number: i64,
    pub name: String,
    pub overview: Option<String>,
    pub air_date: Option<String>,
    pub poster_path: Option<String>,
    pub poster_artwork_id: Option<String>,
    pub episodes: Vec<TmdbEpisode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbEpisode {
    pub id: i64,
    pub episode_number: i64,
    pub name: String,
    pub overview: Option<String>,
    pub air_date: Option<String>,
    pub runtime_minutes: Option<i64>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct TmdbCredentials {
    pub read_access_token: String,
}

impl fmt::Debug for TmdbCredentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TmdbCredentials")
            .field("read_access_token", &"[redacted]")
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbCredentialStatus {
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbImageRef {
    pub file_path: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbRemoteMovie {
    pub series: Option<TmdbSeriesData>,
    pub media_type: Option<String>,
    pub id: i64,
    pub title: String,
    pub original_title: Option<String>,
    pub overview: Option<String>,
    pub release_date: Option<String>,
    pub runtime_minutes: Option<i64>,
    pub genres: Vec<String>,
    pub directors: Vec<String>,
    pub production_companies: Vec<String>,
    pub external_score: Option<i64>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub posters: Vec<TmdbImageRef>,
    pub backdrops: Vec<TmdbImageRef>,
    pub snapshot_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbSearchResult {
    pub media_type: Option<String>,
    pub movie_id: i64,
    pub title: String,
    pub original_title: Option<String>,
    pub release_date: Option<String>,
    pub poster_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbMoviePreview {
    pub series: Option<TmdbSeriesData>,
    pub media_type: Option<String>,
    pub movie_id: i64,
    pub proposed_title: String,
    pub original_title: Option<String>,
    pub release_date: Option<String>,
    pub runtime_minutes: Option<i64>,
    pub director: Option<String>,
    pub production_company: Option<String>,
    pub genres: Option<String>,
    pub overview: Option<String>,
    pub external_score: Option<i64>,
    pub posters: Vec<TmdbImageCandidate>,
    pub backdrops: Vec<TmdbImageCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbImageCandidate {
    pub file_path: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbConnection {
    #[serde(default)]
    pub film: Option<TmdbFilmData>,
    pub series: Option<TmdbSeriesData>,
    pub media_type: Option<String>,
    pub movie_id: i64,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbFilmData {
    #[serde(default)]
    pub cast: Vec<TmdbFilmCast>,
    #[serde(default)]
    pub releases: Vec<TmdbFilmRelease>,
    #[serde(default)]
    pub related: Option<TmdbRelatedFilms>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbFilmCast {
    pub name: String,
    pub character: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbFilmRelease {
    pub country: String,
    pub release_type: u8,
    pub date: String,
    pub certification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbRelatedFilms {
    pub collection_name: String,
    pub parts: Vec<TmdbRelatedFilm>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbRelatedFilm {
    pub movie_id: i64,
    pub title: String,
    pub release_date: Option<String>,
    pub poster_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_collection_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum TmdbApplyTarget {
    New,
    Existing { collection_id: String },
    Reconnect { collection_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbApplyRequest {
    pub media_type: Option<String>,
    pub target: TmdbApplyTarget,
    pub movie_id: i64,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum TmdbArtworkDecision {
    Keep,
    Clear,
    Select { file_path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TmdbArtworkReplaceRequest {
    pub collection_id: String,
    pub poster: TmdbArtworkDecision,
    pub backdrop: TmdbArtworkDecision,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbCredentialStatus {
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbImageRef {
    pub image_id: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbRemoteGame {
    pub id: i64,
    pub name: String,
    pub summary: Option<String>,
    pub release_date: Option<String>,
    pub genres: Vec<String>,
    pub platforms: Vec<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub cover: Option<IgdbImageRef>,
    pub artworks: Vec<IgdbImageRef>,
    pub screenshots: Vec<IgdbImageRef>,
    pub snapshot_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbImageCandidate {
    pub image_id: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbSearchResult {
    pub game_id: i64,
    pub title: String,
    pub developer: Option<String>,
    pub release_date: Option<String>,
    pub cover: Option<IgdbImageCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbGamePreview {
    pub game_id: i64,
    pub proposed_title: String,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_date: Option<String>,
    pub platforms: Vec<String>,
    pub genres: Vec<String>,
    pub overview: Option<String>,
    pub covers: Vec<IgdbImageCandidate>,
    pub artworks: Vec<IgdbImageCandidate>,
    pub screenshots: Vec<IgdbImageCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbConnection {
    pub game_id: i64,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbApplyRequest {
    pub game_id: i64,
    pub cover_image_id: Option<String>,
    pub hero_image_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum IgdbArtworkDecision {
    Keep,
    Clear,
    Select { image_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IgdbArtworkReplaceRequest {
    pub collection_id: String,
    pub cover: IgdbArtworkDecision,
    pub hero: IgdbArtworkDecision,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    Daily,
    PreMigration,
    PreRestore,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MetadataBackup {
    pub id: String,
    pub kind: BackupKind,
    pub created_at: String,
    pub byte_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrashPolicy {
    pub retention_days: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestMediaRequest {
    pub source_path: std::path::PathBuf,
    pub classification_id: Option<String>,
    pub source_url: Option<String>,
    pub collected_at: Option<String>,
    #[serde(default)]
    pub replace_duplicate_metadata: bool,
    pub source_published_at: Option<String>,
    pub creator_name: Option<String>,
    pub creator_handle: Option<String>,
    pub creator_url: Option<String>,
    pub import_source: ImportSource,
    pub import_batch_id: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VideoPreparationState {
    Pending,
    Processing,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VideoPreparationProgress {
    pub processed: u32,
    pub remaining: u32,
    pub failed: u32,
    pub changed_asset_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum MediaSummary {
    Image,
    Gif,
    Video {
        duration_ms: u64,
        preparation_state: VideoPreparationState,
        scrub_frame_count: u32,
    },
}

/// 상단바의 미디어 종류 필터.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MediaKindFilter {
    Images,
    Videos,
}

/// 상단바의 종횡비 필터.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AspectRatioFilter {
    Square,
    Landscape,
    Portrait,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportSource {
    Direct,
    /// Character artwork: retained for media access/sync, excluded from Asset readers.
    FavoriteCover,
    BrowserExtension,
    MetadataImport,
    LegacyLakomics,
}

impl ImportSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::FavoriteCover => "favorite_cover",
            Self::BrowserExtension => "browser_extension",
            Self::MetadataImport => "metadata_import",
            Self::LegacyLakomics => "legacy_lakomics",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "direct" => Some(Self::Direct),
            "favorite_cover" => Some(Self::FavoriteCover),
            "browser_extension" => Some(Self::BrowserExtension),
            "metadata_import" => Some(Self::MetadataImport),
            "legacy_lakomics" => Some(Self::LegacyLakomics),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetSummary {
    #[serde(default)]
    pub content_rating: Option<String>,
    pub id: String,
    pub title: Option<String>,
    pub original_name: String,
    #[serde(skip_serializing)]
    pub relative_path: String,
    /// Sent to the frontend only as `thumbnailRevision` (see [`thumbnail_revision`]), never
    /// as a path.
    #[serde(
        rename = "thumbnailRevision",
        serialize_with = "serialize_thumbnail_revision",
        skip_deserializing
    )]
    pub thumbnail_relative_path: Option<String>,
    pub byte_size: u64,
    pub width: u32,
    pub height: u32,
    pub collected_at: String,
    pub favorite: bool,
    pub source_url: Option<String>,
    pub source_published_at: Option<String>,
    pub creator_name: Option<String>,
    pub creator_handle: Option<String>,
    pub creator_url: Option<String>,
    pub import_source: Option<ImportSource>,
    pub import_batch_id: Option<String>,
    pub original_modified_at: Option<String>,
    pub media: MediaSummary,
}

/// Bump when thumbnails or scrub frames are ever regenerated in place with visibly
/// different content, so every cached `/thumbnail/<id>/v<revision>` URL changes.
const THUMBNAIL_REVISION_GENERATION: &str = "1";

/// The content revision the media protocol puts in thumbnail and scrub-frame URLs, which
/// it serves as immutable only while the revision still matches the Asset's thumbnail.
///
/// Derived from the recorded thumbnail path: image thumbnails are content-addressed
/// (`thumbnails/<hash>.webp` of the immutable original), and a video's poster and scrub
/// frames are regenerated only from the same immutable original at fixed timestamps. A
/// new thumbnail file therefore means a new path and a new revision. Decimal FNV-1a 64 so
/// it is stable across builds and fits the protocol's `v<digits>` segment.
pub(crate) fn thumbnail_revision(thumbnail_relative_path: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in THUMBNAIL_REVISION_GENERATION
        .bytes()
        .chain([0])
        .chain(thumbnail_relative_path.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash.to_string()
}

fn serialize_thumbnail_revision<S: serde::Serializer>(
    thumbnail_relative_path: &Option<String>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    thumbnail_relative_path
        .as_deref()
        .map(thumbnail_revision)
        .serialize(serializer)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetMetadataPatch {
    pub asset_id: String,
    pub source_published_at: Option<String>,
    pub creator_name: Option<String>,
    pub creator_handle: Option<String>,
    pub creator_url: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AssetSort {
    #[default]
    Newest,
    Oldest,
    Favorites,
    Random,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetCursor {
    pub token: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SimilarityDecision {
    KeepExisting,
    ReplaceExisting,
    KeepBoth,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimilarityDecisionRequest {
    pub review_id: String,
    pub decision: SimilarityDecision,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SimilarityReviewAsset {
    pub account_role: AccountRole,
    pub asset: AssetSummary,
    pub format: String,
    pub classifications: Vec<ClassificationEntry>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AccountRole {
    Artist,
    #[default]
    Unknown,
    Reposter,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClueSide {
    A,
    B,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClueKey {
    Account,
    Posted,
    Resolution,
    Bytes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct SimilarityClues {
    pub account: Option<ClueSide>,
    pub posted: Option<ClueSide>,
    pub resolution: Option<ClueSide>,
    pub bytes: Option<ClueSide>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SimilarityReviewSummary {
    pub id: String,
    pub distance: u32,
    pub historical: bool,
    pub recommended_asset_id: Option<String>,
    pub clues: SimilarityClues,
    pub reason: Option<ClueKey>,
    pub existing: SimilarityReviewAsset,
    pub candidate: SimilarityReviewAsset,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SimilarityReviewPage {
    pub items: Vec<SimilarityReviewSummary>,
    pub next_cursor: Option<AssetCursor>,
    pub total_count: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SimilarityIndexProgress {
    pub remaining: u64,
    pub failed: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImageSimilarityScan {
    pub id: String,
    pub total_assets: u64,
    pub skipped_assets: u64,
    pub compared_pairs: u64,
    pub total_pairs: u64,
    pub reviews_created: u64,
    pub completed: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AssetQuery {
    pub classification_id: Option<String>,
    pub album_id: Option<String>,
    pub collection_id: Option<String>,
    /// Artist scope (`artists.rs`): a creator key (resolved through its artist when merged),
    /// `artist:<id>`, or `unknown:none` / `unknown:source` for assets without an artist.
    pub creator_key: Option<String>,
    pub direct_only: bool,
    pub favorite_only: bool,
    pub unclassified_only: bool,
    /// 미디어 종류 필터. None은 전체.
    pub media_kind: Option<MediaKindFilter>,
    /// 가로·세로·정사각 필터. None은 전체.
    pub aspect_ratio: Option<AspectRatioFilter>,
    /// Video-only bounds: inclusive minimum, exclusive maximum; unknown durations do not match.
    pub duration_ms_min: Option<u64>,
    pub duration_ms_max: Option<u64>,
    pub sort: AssetSort,
    pub random_pivot: Option<String>,
    pub after: Option<AssetCursor>,
    pub before: Option<AssetCursor>,
    pub around_date: Option<String>,
    pub collected_range: Option<UtcDateRange>,
    /// 자동 태그 filter (`auto_tags.rs`): every included tag and none of the excluded ones.
    pub auto_tags: Option<AutoTagFilter>,
    pub limit: u32,
}

#[derive(Debug, Clone, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AutoTagFilter {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UtcDateRange {
    pub local_date: String,
    pub start_utc: String,
    pub end_utc: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetDateBucketQuery {
    pub start_utc: String,
    pub end_utc: String,
    pub offset_minutes: i32,
    #[serde(default)]
    pub images_only: bool,
    pub local_days: Option<Vec<UtcDateRange>>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetCreatorSummary {
    /// 목록 그룹핑 키. creator_handle이 있으면 그 값, 없으면 creator_url.
    pub key: String,
    pub creator_name: Option<String>,
    pub creator_handle: Option<String>,
    pub creator_url: Option<String>,
    pub asset_count: u64,
    pub last_collected_at: Option<String>,
    /// 마지막으로 자산을 연 시각. 스키마 27 전까지는 항상 None.
    pub last_opened_at: Option<String>,
    /// 메타데이터 기반 추천 점수. 스키마 27 전까지는 수집 개수·시간 기반.
    pub recommendation_score: i64,
    /// 대표 썸네일 후보(최근 수집 최대 3장). 스택 프리뷰로 쓴다.
    pub cover_asset_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RevisitBundle {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub reason: String,
    pub asset_ids: Vec<String>,
    pub revision: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RevisitSlate {
    pub local_date: String,
    pub created_at: String,
    pub revision: i64,
    pub bundles: Vec<RevisitBundle>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RevisitSlateSummary {
    pub local_date: String,
    pub created_at: String,
    pub revision: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetClassificationPatch {
    pub asset_ids: Vec<String>,
    pub add_classification_ids: Vec<String>,
    pub remove_classification_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetPage {
    pub items: Vec<AssetSummary>,
    pub next_cursor: Option<AssetCursor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_cursor: Option<AssetCursor>,
    pub total_count: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AssetDateBucket {
    pub date: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrashAssetSummary {
    pub asset: AssetSummary,
    pub trashed_at: String,
    pub purge_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrashPage {
    pub items: Vec<TrashAssetSummary>,
    pub next_cursor: Option<AssetCursor>,
    pub total_count: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PurgeSummary {
    pub deleted_count: u64,
    pub failed_asset_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[allow(clippy::large_enum_variant)] // Command results are returned once, never stored in a collection.
pub enum IngestOutcome {
    Added {
        asset: AssetSummary,
    },
    ExactDuplicate {
        existing_asset_id: String,
        classification_changed: bool,
        metadata_changed: bool,
    },
    ReviewPending {
        review_id: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClassificationKind {
    Root,
    Work,
    Tag,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClassificationEntry {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_container: bool,
    pub id: String,
    pub kind: ClassificationKind,
    pub name: String,
    pub parent_id: Option<String>,
    pub icon_key: Option<String>,
    pub color_key: Option<String>,
    /// Normal-status Assets linked directly to this entry.
    #[serde(default)]
    pub asset_count: u64,
    /// Distinct normal-status Assets in this entry and all its descendants. Only the
    /// full tree listing computes it; single-entry reads leave it `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_asset_count: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetAssetClassification {
    pub asset_ids: Vec<String>,
    pub classification_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateClassification {
    pub kind: ClassificationKind,
    pub name: String,
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AlbumEntry {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub icon_key: Option<String>,
    pub color_key: Option<String>,
    #[serde(default)]
    pub asset_count: u64,
    #[serde(default)]
    pub is_likes_album: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAlbum {
    pub name: String,
    pub parent_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetAlbumPatch {
    pub asset_ids: Vec<String>,
    pub add_album_ids: Vec<String>,
    pub remove_album_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CollectionType {
    Game,
    Manga,
    Movie,
    Av,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionSummary {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped_provider_artwork: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season_date_range: Option<[String; 2]>,
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub collection_type: CollectionType,
    pub cover_asset_id: Option<String>,
    pub selected_work_artwork_id: Option<String>,
    pub selected_hero_artwork_id: Option<String>,
    pub selected_backdrop_artwork_id: Option<String>,
    pub asset_count: u64,
    pub unread_release_count: u64,
    pub year: Option<i64>,
    pub original_title: Option<String>,
    pub runtime_minutes: Option<i64>,
    pub author: Option<String>,
    pub director: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub platforms: Option<String>,
    pub production_company: Option<String>,
    pub release_date: Option<String>,
    pub external_score: Option<i64>,
    pub my_score: Option<f64>,
    pub genres: Option<String>,
    pub overview: Option<String>,
    pub showcase: bool,
    pub showcase_order: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    pub min_volume: Option<i64>,
    pub max_volume: Option<i64>,
    pub hide_connection_prompt: bool,
    #[serde(default)]
    pub restart_numbering: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCollection {
    pub name: String,
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub collection_type: CollectionType,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalBindingInput {
    pub provider: String,
    pub external_id: String,
    pub provider_config_json: Option<String>,
    pub provider_data_json: Option<String>,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExternalBinding {
    pub provider: String,
    pub external_id: String,
    pub provider_config_json: Option<String>,
    pub provider_data_json: Option<String>,
    pub last_synced_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseWatchStatus {
    pub enabled: bool,
    pub last_checked_at: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseWatchEventKind {
    NewVolume,
    ReleaseDateChanged,
    ReleaseStatusChanged,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseWatchEvent {
    pub id: String,
    pub kind: ReleaseWatchEventKind,
    pub volume_number: i64,
    pub previous_value: Option<String>,
    pub current_value: Option<String>,
    pub detected_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseWatchRunStopReason {
    CredentialNotConfigured,
    InvalidCredential,
    RateLimited,
    TimedOut,
    Unavailable,
    InvalidResponse,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseWatchRunResult {
    pub checked: u64,
    pub changed_collections: u64,
    pub skipped: u64,
    pub stop_reason: Option<ReleaseWatchRunStopReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MangaDexSearchResult {
    pub manga_id: String,
    pub title: String,
    pub alternate_titles: Vec<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub status: Option<String>,
    pub primary_cover_file_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MangaDexCoverCandidate {
    pub cover_id: String,
    pub file_name: String,
    pub volume: Option<String>,
    pub language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MangaDexWorkPreview {
    pub manga_id: String,
    pub proposed_title: String,
    pub alternate_titles: Vec<String>,
    /// The Japanese title (native `ja`, else romanized `ja-ro`), filled into a blank
    /// Collection `original_title` on apply and refresh.
    #[serde(default)]
    pub japanese_title: Option<String>,
    pub author: Option<String>,
    pub year: Option<i64>,
    pub status: Option<String>,
    pub genres: Option<String>,
    pub overview: Option<String>,
    pub covers: Vec<MangaDexCoverCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum MangaDexApplyTarget {
    New { name: String },
    Existing { collection_id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MangaDexApplyRequest {
    pub target: MangaDexApplyTarget,
    pub manga_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MangaDexConnection {
    pub manga_id: String,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionVolume {
    pub id: String,
    pub volume_number: i64,
    pub edition_index: u8,
    pub display_label: String,
    pub cover_artwork_id: Option<String>,
    pub local_release_date: Option<String>,
    pub isbn13: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spine_scan: Option<super::manga_spine_scans::SpineScan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contents: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    pub release_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AladinVolumeCandidate {
    pub volume_number: i64,
    pub provider_item_id: String,
    pub title: String,
    pub publication_date: Option<String>,
    pub isbn13: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AladinSeriesCandidate {
    pub anchor_item_id: String,
    pub group_fingerprint: String,
    pub title: String,
    pub author: Option<String>,
    pub publisher: Option<String>,
    pub volumes: Vec<AladinVolumeCandidate>,
    /// Products of this series that were a duplicate of a volume already listed.
    pub ignored_count: u64,
    /// Products of the whole search left out because they are not a volume (sets, guides,
    /// ranges, unreadable numbers). The same count on every group of one search.
    #[serde(default)]
    pub unparsed_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AladinApplyRequest {
    pub collection_id: String,
    pub query: String,
    /// One or more series groups of the same search, bound together (1-10, unique by
    /// fingerprint). Their volumes merge by volume number.
    pub groups: Vec<AladinGroupSelection>,
}

/// One series group picked from a search: its anchor item and fingerprint.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AladinGroupSelection {
    pub anchor_item_id: String,
    pub group_fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AladinConnection {
    pub provider: String,
    pub anchor_item_id: String,
    pub query: String,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AladinSyncResult {
    pub added: u64,
    pub updated: u64,
    pub unchanged: u64,
    pub ignored: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MangaDexVolumeSyncResult {
    pub completed: u64,
    pub skipped: u64,
    pub failed: u64,
}

// 만화 뷰어 첫 오픈에서 권 표지 import 진행 상황. 뷰어가 "표지 N/M 가져오는 중"
// 상태를 보여주는 데 쓰인다.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VolumeImportProgress {
    pub imported: u32,
    pub total: u32,
}

// 컬렉션에 등록된 Work 아트워크 한 장. 갤러리 목록과 선택 표시에 쓰인다.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WorkArtworkSummary {
    pub id: String,
    pub kind: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCollection {
    pub name: String,
    pub description: Option<String>,
    #[serde(rename = "type")]
    pub collection_type: CollectionType,
    pub year: Option<i64>,
    pub original_title: Option<String>,
    pub runtime_minutes: Option<i64>,
    pub author: Option<String>,
    pub director: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub platforms: Option<String>,
    pub production_company: Option<String>,
    pub release_date: Option<String>,
    pub external_score: Option<i64>,
    pub my_score: Option<f64>,
    /// The personal values the edit dialog loaded. When present, `my_score` and
    /// `description` are written only if the user changed them from this base, so a stale
    /// dialog cannot overwrite a value a mobile edit applied meanwhile. Absent = write both.
    #[serde(default)]
    pub personal_base: Option<CollectionPersonalBase>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionPersonalBase {
    pub my_score: Option<f64>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetCollectionPatch {
    pub asset_ids: Vec<String>,
    pub add_collection_ids: Vec<String>,
    pub remove_collection_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionCover {
    pub file_name: String,
    pub shelf: u8,
    pub volume_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogStatus {
    pub installed: bool,
    pub work_count: u64,
    pub update_enabled: bool,
    pub update_interval_seconds: u64,
    pub last_attempt_at: Option<String>,
    pub last_success_at: Option<String>,
    pub last_added: u64,
    pub last_error: Option<String>,
    #[serde(default)]
    pub streams: Vec<CatalogStreamStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogStreamStatus {
    pub provider: super::catalog_provider::CatalogProvider,
    pub language: CatalogLanguage,
    pub has_state: bool,
    pub initial_complete: bool,
    pub watermark: u64,
    pub cursor: Option<u64>,
    pub pending_max: u64,
    pub last_attempt_at: Option<String>,
    pub last_progress_at: Option<String>,
    pub last_completed_at: Option<String>,
    pub last_added: u64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CatalogUpdateStopReason {
    Completed,
    UpToDate,
    PageLimit,
    RateLimited,
    AlreadyRunning,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogUpdateResult {
    pub language: CatalogLanguage,
    pub added: u64,
    pub pages: u32,
    pub reason: CatalogUpdateStopReason,
    pub last_success_at: Option<String>,
}

pub type RemoteProvider = super::catalog_provider::CatalogProvider;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedGallery {
    #[serde(flatten)]
    pub identity: super::catalog_provider::CatalogWorkIdentity,
    pub page_count: u32,
    pub page_urls: Vec<String>,
    pub complete: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteReadingProgress {
    #[serde(flatten)]
    pub identity: super::catalog_provider::CatalogWorkIdentity,
    pub last_page: u32,
    pub page_count: u32,
    pub last_read_at: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CatalogSort {
    Latest,
    BookmarkAdded,
    Views,
    HotDay,
    HotWeek,
    HotMonth,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CatalogScope {
    All,
    Bookmarked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CatalogLanguage {
    Korean,
    Japanese,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogBlockedTag {
    pub namespace: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogVisibilityPolicy {
    pub hidden_categories: Vec<i64>,
    pub blocked_tags: Vec<CatalogBlockedTag>,
}

impl CatalogLanguage {
    pub(crate) const fn as_tag(self) -> &'static str {
        match self {
            Self::Korean => "korean",
            Self::Japanese => "japanese",
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSearchQuery {
    #[serde(default)]
    pub provider: super::catalog_provider::CatalogProvider,
    #[serde(default)]
    pub language: Option<CatalogLanguage>,
    #[serde(default)]
    pub reveal_blocked: bool,
    pub text: String,
    pub sort: CatalogSort,
    pub scope: CatalogScope,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSuggestion {
    pub value: String,
    pub label: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogWork {
    #[serde(flatten)]
    pub identity: super::catalog_provider::CatalogWorkIdentity,
    pub title: String,
    pub title_jpn: Option<String>,
    pub artists: Vec<String>,
    pub series: Vec<String>,
    pub thumbnail_url: Option<String>,
    pub bookmarked: bool,
    pub file_count: u32,
    pub views: u64,
    pub posted: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogTagGroup {
    pub namespace: String,
    pub values: Vec<String>,
    pub labels: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogWorkDetail {
    #[serde(flatten)]
    pub identity: super::catalog_provider::CatalogWorkIdentity,
    pub title: String,
    pub title_jpn: Option<String>,
    pub thumbnail_url: Option<String>,
    pub uploader: Option<String>,
    pub category: Option<i64>,
    pub posted: Option<i64>,
    pub updated: Option<i64>,
    pub file_count: u32,
    pub file_size: Option<u64>,
    pub rating: Option<i64>,
    pub views: u64,
    pub bookmarked: bool,
    pub tag_groups: Vec<CatalogTagGroup>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSearchPage {
    pub works: Vec<CatalogWork>,
    pub total_count: u64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySummary {
    pub root: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EncryptedVaultState {
    Absent,
    Locked,
    Unlocked,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultStatus {
    pub state: EncryptedVaultState,
    pub vault_id: Option<String>,
    pub root: Option<String>,
    /// Only when unlocked; trashed items are not counted.
    pub item_count: Option<u64>,
    /// Only when unlocked: items in the vault trash.
    pub trashed_count: Option<u64>,
    pub remembered: bool,
    /// The unlocked index came from its backup generation (`index.prev.bin`): this session
    /// never deletes anything, so permanent deletion is refused.
    pub backup_index: bool,
}

/// Returned only by vault creation: the recovery key is never shown again.
#[derive(Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CreatedEncryptedVault {
    pub status: EncryptedVaultStatus,
    pub recovery_key: String,
}

impl fmt::Debug for CreatedEncryptedVault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CreatedEncryptedVault")
            .field("status", &self.status)
            .field("recovery_key", &"[redacted]")
            .finish()
    }
}

/// A secret typed by the user: `{ "kind": "password" | "recoveryKey", "value": "..." }`.
#[derive(Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum EncryptedVaultSecretInput {
    Password(String),
    RecoveryKey(String),
}

impl fmt::Debug for EncryptedVaultSecretInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EncryptedVaultSecretInput([redacted])")
    }
}

impl Drop for EncryptedVaultSecretInput {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        match self {
            Self::Password(value) | Self::RecoveryKey(value) => value.zeroize(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EncryptedVaultItemKind {
    Image,
    Video,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultQuery {
    pub kind: Option<EncryptedVaultItemKind>,
    pub offset: u64,
    pub limit: u32,
    /// Lists the vault trash instead of the gallery.
    #[serde(default)]
    pub trashed: bool,
    /// Only items in this folder or its descendants.
    #[serde(default)]
    pub folder_id: Option<String>,
    /// Only items in no folder.
    #[serde(default)]
    pub unfiled_only: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultItemSummary {
    pub id: String,
    pub kind: EncryptedVaultItemKind,
    pub byte_size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub title: Option<String>,
    pub original_file_name: String,
    pub imported_at: String,
    pub has_thumbnail: bool,
    /// Changes whenever the thumbnail does; versions the thumbnail URL.
    pub thumbnail_revision: Option<String>,
    /// Set while the item is in the vault trash.
    pub trashed_at: Option<String>,
    pub folder_id: Option<String>,
    /// Video length when known.
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultDuration {
    pub id: String,
    pub duration_ms: u64,
}

/// One step of filling in the length of vault videos imported before it was recorded.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultDurationFill {
    /// The videos whose length was filled in by this step.
    pub filled: Vec<EncryptedVaultDuration>,
    /// Videos still without a length that were not tried yet in this session.
    pub remaining: u64,
}

/// A user folder of the unlocked vault (names exist only in its encrypted index).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultFolder {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub created_at: String,
    /// Items directly in the folder, trash excluded.
    pub item_count: u64,
    /// Items in the folder and its descendants, trash excluded.
    pub total_item_count: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultItemPage {
    pub items: Vec<EncryptedVaultItemSummary>,
    pub total_count: u64,
    pub next_offset: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultImportProgress {
    pub processed: u64,
    pub total: u64,
    pub imported: u64,
    pub skipped: u64,
    pub failed: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultImportReport {
    pub total: u64,
    pub imported: u64,
    pub skipped: u64,
    pub failed: u64,
    /// Imported items that have no thumbnail (undecodable image, video without FFmpeg).
    pub without_thumbnail: u64,
    pub legacy_titles: u64,
    pub legacy_thumbnails: u64,
    /// `<video>_thumb.<image>` files applied as their sibling video's custom thumbnail
    /// instead of being imported as separate images.
    pub sidecar_thumbnails: u64,
    /// `_thumb` sidecar files not stored because their video already has a different
    /// custom thumbnail (disposable derived files; neither present nor failed).
    pub sidecar_skipped: u64,
}

/// Image items that are really a sibling video's `_thumb` sidecar (imported before the
/// sidecar rule existed). `examples` holds up to five original file names.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultSidecarCleanupPreview {
    pub count: u64,
    pub examples: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultSidecarCleanupResult {
    /// Sidecars that became their video's custom thumbnail.
    pub moved_to_video_thumbnail: u64,
    /// Image items removed from the vault list (moved or not).
    pub removed: u64,
}

/// The app-level Private Vault import: running with live progress, or finished with a
/// report or an error code. It survives the view that started it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultImportJob {
    /// Increases with every import in this app session.
    pub id: u64,
    pub running: bool,
    pub progress: EncryptedVaultImportProgress,
    pub report: Option<EncryptedVaultImportReport>,
    /// Command error code when the import stopped (e.g. `encrypted_vault_locked`).
    pub error: Option<String>,
}

/// Progress and final result of a Private Vault export to a PC folder.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultExportProgress {
    pub processed: u64,
    pub total: u64,
    pub exported: u64,
    pub failed: u64,
}

/// The app-level Private Vault export, like `EncryptedVaultImportJob`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVaultExportJob {
    pub id: u64,
    pub running: bool,
    pub progress: EncryptedVaultExportProgress,
    /// Command error code when the export stopped.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaSeries {
    pub id: String,
    pub title: String,
    pub author: String,
    pub gallery_id: Option<String>,
    pub page_count: u64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MangaCatalogRecoveryStatus {
    ExactActive,
    Historical,
    Fallback,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MangaRecoveryConfidence {
    Suggested,
    Review,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaRecoveryCandidate {
    pub work_id: u64,
    pub title: String,
    pub title_jpn: Option<String>,
    pub artist: Option<String>,
    pub file_count: Option<u64>,
    pub reasons: Vec<String>,
    pub confidence: MangaRecoveryConfidence,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaCatalogRecoveryItem {
    pub manga_id: String,
    pub title: String,
    pub author: String,
    pub gallery_id: Option<String>,
    pub page_count: u64,
    pub status: MangaCatalogRecoveryStatus,
    pub work_id: Option<u64>,
    pub catalog_title: Option<String>,
    pub catalog_title_jpn: Option<String>,
    pub catalog_file_count: Option<u64>,
    pub bookmarked: bool,
    pub suggested_work_id: Option<u64>,
    pub suggestion_reason: Option<String>,
    pub suggestion_title: Option<String>,
    pub candidates: Vec<MangaRecoveryCandidate>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaCatalogRecoverySelection {
    pub manga_id: String,
    pub work_id: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaCatalogRecoveryPreview {
    pub total_count: u64,
    pub exact_active_count: u64,
    pub historical_count: u64,
    pub fallback_count: u64,
    pub already_bookmarked_count: u64,
    pub items: Vec<MangaCatalogRecoveryItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaCatalogRecoveryApplyResult {
    pub matched_count: u64,
    pub created_bookmarks: u64,
    pub existing_bookmarks: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MangaCatalogRecoveryRemoteResult {
    pub attempted_count: u64,
    pub imported_count: u64,
    pub not_found_count: u64,
}

#[cfg(test)]
mod tests {
    use super::{
        AccountRole, AssetSummary, BackupKind, ClassificationEntry, ClassificationKind,
        CollectionSummary, CollectionType, MangaDexApplyRequest, MangaDexApplyTarget, MediaSummary,
        MetadataBackup, SimilarityClues, SimilarityReviewAsset, SimilarityReviewSummary,
        VideoPreparationState,
    };
    use super::thumbnail_revision;

    #[test]
    fn serializes_mangadex_apply_targets_for_the_typescript_gateway() {
        let value = serde_json::to_value(MangaDexApplyRequest {
            target: MangaDexApplyTarget::Existing {
                collection_id: "work-1".into(),
            },
            manga_id: "manga-1".into(),
            title: None,
        })
        .unwrap();

        assert_eq!(
            value,
            serde_json::json!({
                "target": { "kind": "existing", "collectionId": "work-1" },
                "mangaId": "manga-1"
            })
        );
    }

    #[test]
    fn collection_summary_omits_legacy_provider_identity() {
        let value = serde_json::to_value(CollectionSummary {
            skipped_provider_artwork: vec![],
            season_date_range: None,
            id: "work-1".into(),
            name: "Dungeon Meshi".into(),
            description: None,
            collection_type: CollectionType::Manga,
            cover_asset_id: None,
            selected_work_artwork_id: None,
            selected_hero_artwork_id: None,
            selected_backdrop_artwork_id: None,
            asset_count: 0,
            unread_release_count: 0,
            year: Some(2014),
            original_title: None,
            runtime_minutes: None,
            author: Some("Ryoko Kui".into()),
            director: None,
            developer: None,
            publisher: None,
            platforms: None,
            production_company: None,
            release_date: None,
            external_score: None,
            my_score: None,
            genres: Some("Fantasy".into()),
            overview: None,
            showcase: false,
            showcase_order: None,
            created_at: "2026-08-20T00:00:00Z".into(),
            updated_at: "2026-08-20T00:00:00Z".into(),
            source_path: None,
            min_volume: None,
            max_volume: None,
            hide_connection_prompt: false,
            restart_numbering: false,
        })
        .unwrap();

        for field in ["externalId", "externalSource", "externalSyncedAt"] {
            assert!(value.get(field).is_none());
        }
    }

    #[test]
    fn asset_summary_serialization_omits_managed_paths() {
        let asset = AssetSummary {
            content_rating: None,
            id: "asset-1".into(),
            title: None,
            original_name: "source.png".into(),
            relative_path: "assets/aa/asset.png".into(),
            thumbnail_relative_path: Some("thumbnails/aa/asset.webp".into()),
            byte_size: 1,
            width: 1,
            height: 1,
            collected_at: "2026-08-02T00:00:00Z".into(),
            favorite: false,
            source_url: None,
            source_published_at: None,
            creator_name: None,
            creator_handle: None,
            creator_url: None,
            import_source: None,
            import_batch_id: None,
            original_modified_at: None,
            media: MediaSummary::Image,
        };

        let value = serde_json::to_value(&asset).unwrap();

        assert!(value.get("relativePath").is_none());
        assert!(value.get("thumbnailRelativePath").is_none());
        assert!(!value.to_string().contains("thumbnails/aa"));
        // The thumbnail is identified only by an opaque, stable, path-derived revision.
        assert_eq!(
            value["thumbnailRevision"],
            thumbnail_revision("thumbnails/aa/asset.webp")
        );
        assert_eq!(
            thumbnail_revision("thumbnails/aa/asset.webp"),
            "6343793473580718685"
        );
        assert_ne!(
            thumbnail_revision("thumbnails/aa/asset.webp"),
            thumbnail_revision("thumbnails/aa/other.webp")
        );
        let without = AssetSummary {
            content_rating: None,
            thumbnail_relative_path: None,
            ..asset
        };
        assert!(serde_json::to_value(without).unwrap()["thumbnailRevision"].is_null());
    }

    #[test]
    fn metadata_backup_serialization_exposes_an_opaque_id_without_a_filename() {
        let backup = MetadataBackup {
            id: "550e8400-e29b-41d4-a716-446655440000".into(),
            kind: BackupKind::Daily,
            created_at: "2026-08-01T12:00:00+00:00".into(),
            byte_size: 42,
        };

        let value = serde_json::to_value(backup).unwrap();

        assert_eq!(value["id"], "550e8400-e29b-41d4-a716-446655440000");
        assert!(value.get("path").is_none());
        assert!(value.get("filename").is_none());
    }

    #[test]
    fn video_asset_summary_serialization_hides_internal_media_details() {
        let asset = AssetSummary {
            content_rating: None,
            id: "video-1".into(),
            title: None,
            original_name: "clip.webm".into(),
            relative_path: "assets/aa/clip.webm".into(),
            thumbnail_relative_path: None,
            byte_size: 42,
            width: 1920,
            height: 1080,
            collected_at: "2026-08-09T00:00:00Z".into(),
            favorite: false,
            source_url: None,
            source_published_at: None,
            creator_name: None,
            creator_handle: None,
            creator_url: None,
            import_source: None,
            import_batch_id: None,
            original_modified_at: None,
            media: MediaSummary::Video {
                duration_ms: 12_345,
                preparation_state: VideoPreparationState::Pending,
                scrub_frame_count: 0,
            },
        };

        let value = serde_json::to_value(asset).unwrap();

        assert_eq!(value["media"]["kind"], "video");
        assert_eq!(value["media"]["durationMs"], 12_345);
        assert_eq!(value["media"]["preparationState"], "pending");
        assert_eq!(value["media"]["scrubFrameCount"], 0);
        let serialized = value.to_string();
        for forbidden in [
            "relativePath",
            "thumbnailRelativePath",
            "videoCodec",
            "audioCodec",
            "assets/aa/clip.webm",
        ] {
            assert!(!serialized.contains(forbidden));
        }
    }

    #[test]
    fn similarity_review_serialization_omits_internal_hashes_and_paths() {
        let asset = AssetSummary {
            content_rating: None,
            id: "asset-1".into(),
            title: None,
            original_name: "source.png".into(),
            relative_path: "assets/aa/asset.png".into(),
            thumbnail_relative_path: Some("thumbnails/aa/asset.webp".into()),
            byte_size: 42,
            width: 8,
            height: 6,
            collected_at: "2026-08-09T00:00:00Z".into(),
            favorite: false,
            source_url: Some("https://example.test/source".into()),
            source_published_at: None,
            creator_name: None,
            creator_handle: None,
            creator_url: None,
            import_source: None,
            import_batch_id: None,
            original_modified_at: None,
            media: MediaSummary::Image,
        };
        let review_asset = SimilarityReviewAsset {
            account_role: AccountRole::Unknown,
            asset,
            format: "PNG".into(),
            classifications: vec![ClassificationEntry {
                id: "tag-1".into(),
                kind: ClassificationKind::Tag,
                name: "아로나".into(),
                parent_id: Some("work-1".into()),
                icon_key: None,
                color_key: None,
                asset_count: 0,
                is_container: false,
                total_asset_count: None,
            }],
        };
        let value = serde_json::to_value(SimilarityReviewSummary {
            clues: SimilarityClues::default(),
            reason: None,
            id: "review-1".into(),
            distance: 2,
            historical: false,
            recommended_asset_id: None,
            existing: review_asset.clone(),
            candidate: review_asset,
        })
        .unwrap();

        let serialized = value.to_string();
        assert_eq!(value["existing"]["asset"]["id"], "asset-1");
        for forbidden in [
            "relativePath",
            "thumbnailRelativePath",
            "contentHash",
            "perceptualHash",
            "assets/aa/asset.png",
        ] {
            assert!(!serialized.contains(forbidden));
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RevisitFeedback {
    Bundle { bundle_id: String },
    Creator { creator_key: String },
    #[serde(rename = "recommendation_type", alias = "recommendationType")]
    RecommendationType { recommendation_type: String },
}

impl RevisitFeedback {
    pub fn dimension(&self) -> &'static str {
        match self {
            Self::Bundle { .. } => "bundle",
            Self::Creator { .. } => "creator",
            Self::RecommendationType { .. } => "recommendation_type",
        }
    }

    pub fn value(&self) -> String {
        match self {
            Self::Bundle { bundle_id } => bundle_id.clone(),
            Self::Creator { creator_key } => creator_key.clone(),
            Self::RecommendationType { recommendation_type } => recommendation_type.clone(),
        }
    }

    pub fn recorded_at(&self) -> String {
        chrono::Utc::now().to_rfc3339()
    }
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGroupedWork {
    #[serde(flatten)]
    pub work: CatalogWork,
    pub group_id: String,
    pub version_count: u64,
    pub has_bookmarked_version: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGroupedPage {
    pub works: Vec<CatalogGroupedWork>,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CatalogGroupedSearchEvent {
    Page { page: CatalogGroupedPage },
    Count { total_count: u64 },
    CountError { message: String },
    End { cancelled: bool },
}

fn default_editions_page_size() -> u32 {
    40
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGroupEditionsQuery {
    pub provider: super::catalog_provider::CatalogProvider,
    pub group_id: String,
    #[serde(default)]
    pub language: Option<CatalogLanguage>,
    #[serde(default)]
    pub reveal_blocked: bool,
    #[serde(default)]
    pub page: u32,
    #[serde(default = "default_editions_page_size")]
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGroupEditionsPage {
    pub group_id: String,
    pub works: Vec<CatalogWork>,
    pub total_count: u64,
    pub page: u32,
    pub page_size: u32,
    pub selected_provider_work_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogGroupRepresentativeQuery {
    pub provider: super::catalog_provider::CatalogProvider,
    pub group_id: String,
    pub selected_provider_work_id: Option<String>,
}
