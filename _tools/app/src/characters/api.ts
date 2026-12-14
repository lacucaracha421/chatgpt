import { invoke } from "@tauri-apps/api/core";
import type { AssetSummary } from "../library/types";
import type { ReferenceRegionBinding, ReferenceRegionBindings } from "./hubApi";

export type ReferenceRegion = ReferenceRegionBinding;
export type ReferenceRegions = ReferenceRegionBindings;

/**
 * One inspected reference image and the person boxes the detector found in it.
 * `state` values are single | selected | automatic | needs_region | no_region | stale_region.
 */
export type ReferenceInspection = {
  assetId: string; contentHash: string; baselineFingerprint: string;
  width: number; height: number; boxes: [number, number, number, number][];
  /** An explicit stored choice, or the single unambiguous detection. */
  selectedIndex: number | null; suggestedIndex: number | null;
  /** The common person the worker inferred on its own; older workers omit it. */
  automaticIndex: number | null; state: string;
  /** Other characters this image already belongs to. Such an image is used only through a
   * person the user chose, so a detected or inferred person arrives as `needs_region`. */
  otherCharacters?: string[];
  /** Boxes (indexes into `boxes`) already registered as another character's person. Such a box
   * cannot be chosen; the save refuses it too. Absent when no person is known for the image. */
  takenBoxes?: { index: number; character: string; targetId: string; source: "reference" | "accepted" }[];
};

/** The character a box is already registered to, or null when it is free to choose. */
export const takenBoxOwner = (region: ReferenceInspection, index: number | null): string | null =>
  index === null ? null : region.takenBoxes?.find(taken => taken.index === index)?.character ?? null;

/**
 * Region states that supply a usable reference without asking the user anything.
 * `single` is a one-person detection and `automatic` is the common person the
 * worker inferred inside a multi-person image. Both are used, not merely advisory;
 * neither of them is a stored user selection.
 */
export const usableReferenceRegionStates = ["single", "selected", "automatic"] as const;

/**
 * A box that covers the entire frame, in either orientation. Mirrors the native
 * `is_whole_frame`, which the save rule and the inspection share: such a box is not a person.
 */
export const isWholeFrameBox = (bounds: readonly number[], width: number, height: number) =>
  bounds[0] === 0 && bounds[1] === 0
  && ((bounds[2] === width && bounds[3] === height) || (bounds[2] === height && bounds[3] === width));

/** A shared image (another character owns it) cannot use the whole frame as its person. */
export const refusedAsWholeFrame = (region: ReferenceInspection, bounds: readonly number[] | null) =>
  Boolean(region.otherCharacters?.length && bounds && isWholeFrameBox(bounds, region.width, region.height));

/**
 * An image the user still has to place. A stale binding is recoverable whenever the
 * detector still offers boxes: the stored region went out of date, but the person can
 * be re-chosen. `no_region` never invents a crop, so it is not treated as a choice.
 * A shared image whose current crop is the whole frame has no person yet either.
 */
export const needsReferenceRegionChoice = (region: ReferenceInspection) =>
  region.state === "needs_region" || (region.state === "stale_region" && region.boxes.length > 0)
  || (usableReferenceRegionStates.some(state => state === region.state)
    && (refusedAsWholeFrame(region, regionBox(region, referenceRegionIndex(region))) || takenBoxOwner(region, referenceRegionIndex(region)) !== null));

/** A stored binding that no longer matches the image and detector. */
export const staleReferenceRegion = (region: ReferenceInspection) => region.state === "stale_region";

/**
 * The crop this image currently stands for. `automatic` is the worker's inferred
 * choice, `single` is the only detection, and `selected` covers both an explicit
 * stored choice and an unambiguous detection.
 */
export function referenceRegionIndex(region: ReferenceInspection): number | null {
  if (region.state === "automatic") return region.automaticIndex;
  if (region.state === "single") return region.selectedIndex ?? 0;
  return region.selectedIndex;
}

export function regionBox(region: ReferenceInspection, index: number | null): [number, number, number, number] | null {
  return index === null ? null : region.boxes[index] ?? null;
}

/** The draft override a person box becomes once the user confirms it. */
export const referenceRegionBinding = (region: ReferenceInspection, index: number): ReferenceRegion | null => {
  const bounds = regionBox(region, index);
  return bounds ? { contentHash: region.contentHash, baselineFingerprint: region.baselineFingerprint, bounds } : null;
};

/** Only changed manual bindings are submitted; ordinary settings saves stay runtime-independent. */
export function draftReferenceRegions(regions: ReferenceRegions | undefined, referenceIds: string[], saved: ReferenceRegions = {}): ReferenceRegions {
  if (!regions) return {};
  return Object.fromEntries(referenceIds.flatMap(id => {
    const region = regions[id], prior = saved[id];
    if (!region || (prior && region.contentHash === prior.contentHash
      && region.baselineFingerprint === prior.baselineFingerprint
      && region.bounds.every((value, index) => value === prior.bounds[index]))) return [];
    return [[id, region] as const];
  }));
}

export type CharacterRef = { slot: number; assetId: string | null; assetHash: string; status: string; region?: ReferenceRegion | null };
export type CharacterTarget = { id: string; folderOrder?: number | null; seriesClassificationId: string | null; linkedClassificationId: string | null; displayName: string; description?: string; thumbnailAssetId?: string | null; enabled: boolean; manualOnly: boolean; revision: number; references: CharacterRef[]; learnedReferences?: CharacterRef[]; ready: boolean; fingerprint: string;
  /** "extras" is a 기타 bucket: shown as just "기타", last in its group or series, never recognised. Absent on older data: a character. */
  role?: "character" | "extras";
  /** The group a group's 기타 belongs to; null for characters and for a series' own 기타. */
  extrasGroupId?: string | null;
  /** Current thumbnail revisions of the thumbnail and reference Assets by id (absent: no thumbnail), for cacheable card URLs. */
  thumbnailRevisions?: Record<string, string> };
export type TargetDraft = { id: string | null; expectedRevision: number | null; seriesClassificationId: string; linkedClassificationId: string | null; displayName: string; description?: string; thumbnailAssetId?: string | null; enabled: boolean };
export type CharacterSettingsDraft = TargetDraft & { referenceIds: string[]; referenceRegions?: ReferenceRegions };
export type ScanStatus = { automaticQueued?: number; id: string; targetId: string; targetFingerprint: string; runtimeFingerprint: string | null; state: string; total: number; completed: number; errors: number; reused?: number; cacheHits: number; extractions: number; error: string | null };
export type CharacterScanEvidence = { referenceHashes?: string[]; learnedReferenceCount?: number; distance: number; bestQueryCrop: number; queryBoxes: number[][]; wholeFallback: boolean; evidence: { queryCrop: number; matchedReferences: number[]; referenceDistances: number[] }[] };
export type TaggerReviewEvidence = { source: "tagger"; reason: "veto" | "recommendation"; pixaiScore: number; canaryScore: number };
export type Prediction = { targetId: string; targetName: string; targetFingerprint: string; scanId: string | null; runtimeFingerprint: string | null; state: string; decision: string | null; evidence: CharacterScanEvidence | TaggerReviewEvidence | null; error: string | null };
export type ReviewRow = { asset: AssetSummary; predictions: Prediction[] };
export type ReviewPage = { rows: ReviewRow[]; nextCursor: string | null };
export type ReviewFilter = "all" | "recommended" | "unmatched" | "multiple" | "confirmed" | "pending" | "error" | "rejected";
export type ReviewQuery = { seriesId: string; targetId: string | null; filter: ReviewFilter; after: string | null; limit: number };
export type DecisionKind = "accepted" | "rejected" | "cleared";
/** Membership-only decisions preserve the learning opt-out in the reference snapshot. */
export type DecisionRequestKind = DecisionKind | "accepted_wrong_region" | "classification_excluded";
export type DecisionRequest = { targetId: string; expectedFingerprint: string; assetIds: string[]; decision: DecisionRequestKind; baselineFingerprint: string | null; scanId: string | null };
export type Decision = { origin?: "manual" | "automatic"; sequence: number; assetId: string | null; sourceAssetId: string; decision: DecisionKind; createdAt: string; referenceSnapshot: string; targetFingerprint: string; baselineFingerprint: string | null };
export type CharacterMoveTarget = { targetId: string; expectedFingerprint: string };
export type CharacterAssignSuggestion = { targetId: string; matched: number; total: number };

/** References the PC added on its own after the user put images into the character by hand; one run can be undone. */
export type ReinforcementRun = { runId: string; assetIds: string[]; at: string };
/** A suggested reference that was not added by itself; `region` is the person it would use when known. */
export type ReinforcementGhost = { assetId: string; hash: string; persons: number | null; safe: boolean; region?: ReferenceRegion };
export type ReferenceReinforcement = { pendingRun: ReinforcementRun | null; ghosts: ReinforcementGhost[] };

export interface CharacterApi {
  /** Optional so tests and older hosts can skip inspection entirely. */
  inspectReferenceRegions?(seriesId: string, targetId: string | null, assetIds: string[], regions?: ReferenceRegions): Promise<ReferenceInspection[]>;
  /** Optional like the inspection: tests and older hosts can skip the quiet reinforcement. */
  referenceReinforcement?(targetId: string): Promise<ReferenceReinforcement>;
  undoReferenceReinforcement?(targetId: string, runId: string): Promise<CharacterTarget>;
  acknowledgeReferenceReinforcement?(targetId: string, runId: string): Promise<null>;
  targets(): Promise<CharacterTarget[]>;
  save(request: TargetDraft, strictSelection?: boolean): Promise<CharacterTarget>;
  saveSettings(request: CharacterSettingsDraft, strictSelection?: boolean, groupId?: string): Promise<CharacterTarget>;
  refs(targetId: string, expectedRevision: number, assetIds: string[], strictSelection?: boolean): Promise<CharacterTarget>;
  learnReferences?(targetId: string, expectedRevision: number, assetIds: string[]): Promise<CharacterTarget>;
  excludeReference?(targetId: string, expectedRevision: number, assetId: string): Promise<CharacterTarget>;
  runs(): Promise<ScanStatus[]>;
  start(targetId: string, expectedFingerprint: string, automatic?: boolean): Promise<ScanStatus>;
  cancel(scanId: string): Promise<ScanStatus>;
  review(query: ReviewQuery): Promise<ReviewPage>;
  reviewPending?(seriesId: string, targetId: string): Promise<boolean>;
  decide(request: DecisionRequest): Promise<number>;
  decideBatch(requests: DecisionRequest[]): Promise<number>;
  history(targetId: string, before: number | null): Promise<Decision[]>;
  retryFailed?(seriesId: string): Promise<number>;
  failedCount?(seriesId: string): Promise<number>;
  runtime(): Promise<boolean>;
  setup(): Promise<boolean>;
}
export const characterApi: CharacterApi = {
  inspectReferenceRegions: (seriesId, targetId, assetIds, regions = {}) => invoke("inspect_character_reference_regions", { seriesId, targetId, assetIds, regions }),
  referenceReinforcement: targetId => invoke("character_reference_reinforcement", { targetId }),
  undoReferenceReinforcement: (targetId, runId) => invoke("undo_reference_reinforcement", { targetId, runId }),
  acknowledgeReferenceReinforcement: (targetId, runId) => invoke("acknowledge_reference_reinforcement", { targetId, runId }),
  targets: () => invoke("list_character_targets"),
  save: (request, strictSelection = false) => invoke("save_character_target", { request, strictSelection }),
  saveSettings: (request, strictSelection = false, groupId) => invoke("save_character_settings", { request, strictSelection, ...(groupId ? { groupId } : {}) }),
  refs: (targetId, expectedRevision, assetIds, strictSelection = false) => invoke("replace_character_references", { targetId, expectedRevision, assetIds, strictSelection }),
  learnReferences: (targetId, expectedRevision, assetIds) => invoke("add_character_learned_references", { targetId, expectedRevision, assetIds }),
  excludeReference: (targetId, expectedRevision, assetId) => invoke("exclude_character_reference", { targetId, expectedRevision, assetId }),
  runs: () => invoke("character_scan_runs"),
  start: (targetId, expectedFingerprint, automatic = false) => invoke("start_character_scan", { targetId, expectedFingerprint, automatic }),
  cancel: scanId => invoke("cancel_character_scan", { scanId }),
  reviewPending: (seriesId, targetId) => invoke("character_review_pending", { seriesId, targetId }),
  review: query => invoke("character_review_page", { query }),
  decide: request => invoke("record_character_decisions", { request }),
  decideBatch: requests => invoke("record_character_decision_batch", { requests }),
  history: (targetId, before) => invoke("list_character_decisions", { targetId, before, limit: 50 }),
  retryFailed: seriesId => invoke("retry_failed_character_assets", { seriesId }),
  failedCount: seriesId => invoke("failed_character_asset_count", { seriesId }),
  runtime: () => invoke("character_runtime_status"),
  setup: () => invoke("setup_character_runtime"),
};

export const isRunning = (scan: ScanStatus) => scan.state === "running" || scan.state === "cancelling";
export function predictionRequest(prediction: Prediction, assetIds: string[], decision: DecisionKind): DecisionRequest {
  if (!prediction.scanId || !prediction.runtimeFingerprint || !prediction.evidence || !["recommended", "unmatched"].includes(prediction.state)) throw new Error("분석 결과가 오래되었습니다. 다시 분석해 주세요.");
  return { targetId: prediction.targetId, expectedFingerprint: prediction.targetFingerprint, assetIds, decision, scanId: prediction.scanId, baselineFingerprint: prediction.runtimeFingerprint };
}

/** 태거 검토 맞음 only: the one move allowed to take an image out of the 오리지널 folder. */
export function moveTaggerReviewAssetsToCharacter(targetId: string, expectedFingerprint: string, assetIds: string[], learning = true): Promise<number> {
  return invoke("move_assets_to_character", { targetId, expectedFingerprint, assetIds, learning, taggerReview: true });
}

export function moveAssetsToCharacters(targets: CharacterMoveTarget[], assetIds: string[], replace?: CharacterMoveTarget): Promise<number> {
  return invoke("move_assets_to_characters", { targets, assetIds, ...(replace ? { replace } : {}) });
}

export function characterAssignSuggestions(assetIds: string[]): Promise<CharacterAssignSuggestion[]> {
  return invoke("character_assign_suggestions", { assetIds });
}
