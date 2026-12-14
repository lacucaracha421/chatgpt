import { invoke } from "@tauri-apps/api/core";
import type { AssetAspectFilter, AssetMediaFilter, AssetSort, AssetSummary } from "../library/types";
export type CharacterSeries = { classificationId: string; heroAssetId: string | null; autoClassify: boolean };
/** `thumbnailRevision`: the preview Asset's current thumbnail revision, for a cacheable card URL. */
export type SeriesFolder = { classificationId: string; isSeries?: boolean; thumbnailAssetId: string | null; thumbnailRevision?: string | null };
export type CharacterGroup = { id: string; seriesId: string; name: string; revision: number;
  /** The group's real characters; its 기타 is `extrasTargetId`. */
  targetIds: string[];
  extrasTargetId?: string | null };
// referenceTargetId selects eligible reference/thumbnail images; an empty ID denotes an unsaved character.
// Pair it with the same targetId to restrict candidates to that character folder.
export type SeriesGalleryFilter = "unclassified" | "extras" | "needs_review" | "all";
/** The 보기 menu's sort and filters for a series, group or character gallery; sent only when not the default (newest, no filters). */
export type CharacterBrowseView = { sort: AssetSort; randomPivot: string | null; mediaKind: Exclude<AssetMediaFilter, "all"> | null; aspectRatio: Exclude<AssetAspectFilter, "all"> | null };
export type CharacterBrowseQuery = { seriesId: string; targetId: string | null; groupId?: string | null; referenceTargetId?: string; seriesFilter?: SeriesGalleryFilter; after: string | null; limit: number; all: boolean; view?: CharacterBrowseView };
export type CharacterBrowsePage = { items: AssetSummary[]; nextCursor: string | null; totalCount: number; unavailableReferenceIds?: string[] };
export type ManualCharacterRequest = { seriesId: string; displayName: string; assetIds: string[] };
export type SeriesAssetExclusionRequest = { seriesId: string; assetIds: string[]; excluded: boolean };
export type CharacterReviewCompletionRequest = { seriesId: string; assetIds: string[] };
export type ReferenceConfirmationMode = "initialize" | "add_learned";
export type ReferenceRegionBinding = { contentHash: string; baselineFingerprint: string; bounds: [number, number, number, number] };
export type ReferenceRegionBindings = Record<string, ReferenceRegionBinding>;
export type ReferenceCandidateSet = {
  targetId: string; targetRevision: number; referenceSetHash: string; confirmationMode: ReferenceConfirmationMode;
  minimumSelection: number; items: AssetSummary[]; suggestedAssetIds: string[];
  regions?: ReferenceRegionBindings; method?: string;
};
export type ConfirmReferenceBatch = {
  targetId: string; expectedRevision: number; expectedReferenceSetHash: string;
  confirmationMode: ReferenceConfirmationMode; assetIds: string[]; regions?: ReferenceRegionBindings;
};
export type ReferenceRefreshReceipt = {
  targetId: string; requestRevision: number; state: "pending" | "running" | "failed" | "completed"; eligibleCount: number;
};
export const characterHubApi = {
  seriesFolders: (seriesId: string): Promise<SeriesFolder[]> => invoke("character_series_folders", { seriesId }),
  series: (): Promise<CharacterSeries[]> => invoke("character_series"),
  groups: async (seriesId: string): Promise<CharacterGroup[]> => (await invoke<Omit<CharacterGroup, "seriesId">[]>("character_groups", { seriesId })).map(group => ({ ...group, seriesId })),
  /** Every series' groups in one call, ordered by series, then the person's order (see `reorderGroups`). */
  allGroups: (): Promise<CharacterGroup[]> => invoke("all_character_groups"),
  /** Stores the order of one series' groups: every group of the series, once each. */
  reorderGroups: (seriesId: string, groupIds: string[]): Promise<void> => invoke("reorder_character_groups", { seriesId, groupIds }),
  /** Stores the order of one visible band of characters: the series' loose characters (`groupId` null) or one group's members, each once. */
  reorderCharacters: (seriesId: string, groupId: string | null, targetIds: string[]): Promise<void> => invoke("reorder_character_folders", { seriesId, groupId, targetIds }),
  saveSeries: (request: CharacterSeries): Promise<CharacterSeries> => invoke("save_character_series", { request }),
  browse: ({ view, ...query }: CharacterBrowseQuery): Promise<CharacterBrowsePage> => invoke("browse_character_assets", view ? { query, view } : { query }),
  createManualCharacter: (request: ManualCharacterRequest, groupId?: string): Promise<import("./api").CharacterTarget> => invoke("create_manual_character", { request, ...(groupId ? { groupId } : {}) }),
  completeReview: (request: CharacterReviewCompletionRequest): Promise<number> => invoke("complete_character_review", { request }),
  setSeriesAssetExcluded: (request: SeriesAssetExclusionRequest): Promise<number> => invoke("set_character_series_asset_excluded", { request }),
  excludedAssets: (seriesId: string, after: string | null, limit = 100): Promise<CharacterBrowsePage> => invoke("character_series_excluded_assets", { seriesId, after, limit }),
  referenceCandidates: (targetId: string, limit = 20): Promise<ReferenceCandidateSet> => invoke("reference_candidates", { targetId, limit }),
  confirmReferenceBatch: ({ regions, ...request }: ConfirmReferenceBatch): Promise<import("./api").CharacterTarget> => invoke("confirm_reference_batch", { request, regions: regions ?? {} }),
  requestReferenceRefresh: (targetId: string, expectedRevision: number): Promise<ReferenceRefreshReceipt> => invoke("request_character_reference_refresh", { targetId, expectedRevision }),
};
export type CharacterHubApi = Pick<typeof characterHubApi, "seriesFolders" | "series" | "saveSeries" | "browse" | "createManualCharacter" | "completeReview" | "setSeriesAssetExcluded" | "excludedAssets" | "referenceCandidates" | "confirmReferenceBatch" | "requestReferenceRefresh">;
export type ReferenceCandidateApi = Pick<typeof characterHubApi, "referenceCandidates" | "confirmReferenceBatch">;
