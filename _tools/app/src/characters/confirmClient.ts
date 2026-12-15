import { invoke } from "@tauri-apps/api/core";
import type { CharacterTarget } from "./api";
import { mergeConfirmItems, type ConfirmItem, type ConfirmKind } from "./confirmModel";
import { shadowItemKey, shadowReviewApi, type ShadowReviewApi, type ShadowReviewItem, type ShadowReviewMode } from "./shadowReviewApi";
import type { TaggerReviewItem } from "./taggerReviewClient";

/** The scope a 확인 list opens on: everything, one series, or one character (a character knows its series). */
export type ConfirmScope = { verification?: boolean; deferred?: boolean; series?: { id: string; name: string }; target?: { id: string; name: string } };

/** Pending items of the one list, each (character, image) pair once under its highest kind: the cheap count behind a series' "확인 N" and Home's total. */
export type ConfirmKindCounts = { recognition: number; tag: number; recheck: number };

export interface ConfirmSources {
  /** Changes with the library, decisions, tag publication or S36 cache. */
  revision?(): Promise<string>;
  /** The complete pending tag list (one read). */
  tagger(): Promise<readonly TaggerReviewItem[]>;
  members?(): Promise<readonly ShadowReviewItem[]>;
  /** Exact pending counts, for the whole library or one series. */
  counts(seriesId?: string): Promise<ConfirmKindCounts>;
  shadow: Pick<ShadowReviewApi, "page"> & Partial<Pick<ShadowReviewApi, "inboundStatus">>;
}

export const confirmSources: ConfirmSources = {
  revision: () => invoke<string>("character_confirm_revision"),
  tagger: () => invoke<TaggerReviewItem[]>("tagger_review_items"),
  members: () => invoke<ShadowReviewItem[]>("claude_member_recommendations"),
  counts: seriesId => invoke<ConfirmKindCounts>("character_confirm_counts", { seriesId: seriesId ?? null }),
  shadow: shadowReviewApi,
};

export const confirmTotal = (counts: ConfirmKindCounts) => counts.recognition + counts.tag + counts.recheck;

/** The native page maximum. */
const PAGE = 200;

/** Every page of one shadow list; a page with nothing new means the order shifted under the read, so it stops. */
export async function readShadowList(api: Pick<ShadowReviewApi, "page">, mode: ShadowReviewMode, seriesId: string | undefined, isLive: () => boolean = () => true): Promise<ShadowReviewItem[] | null> {
  const seen = new Set<string>();
  const items: ShadowReviewItem[] = [];
  let offset: number | null = 0;
  while (offset !== null) {
    const page = await api.page({ offset, limit: PAGE, ...(mode !== "candidates" ? { mode } : {}), ...(seriesId ? { seriesId } : {}) });
    if (!isLive()) return null;
    let fresh = 0;
    for (const item of page.items ?? []) {
      const key = shadowItemKey(item);
      if (seen.has(key)) continue;
      seen.add(key); fresh += 1;
      items.push(item);
    }
    offset = fresh > 0 ? page.nextOffset : null;
  }
  return items;
}

export type ConfirmRead = {
  items: ConfirmItem[];
  /** Optional review. Keep it separate even for a single character. */
  folded: ConfirmItem[];
  /** The kinds whose list could not be read this time. */
  failed: ConfirmKind[];
};

/** Review every pending item; the overview alone keeps learning suggestions in its bottom group. */
export const confirmReviewItems = (read: ConfirmRead, deferred = false) => deferred ? read.folded : read.items;

// Reuse the overview's existing full read for continuation; opening a scoped dialog
// must not trigger another library-wide scan just to offer the next character.
const overviewReads = new WeakMap<ConfirmSources, ConfirmRead>();
type ReviewRows = {
  tagger: readonly TaggerReviewItem[];
  candidates: readonly ShadowReviewItem[];
  doubtful: readonly ShadowReviewItem[];
  members: readonly ShadowReviewItem[];
};
// Keep the source partitions: a folded candidate may also have a tag or a
// doubtful verdict. A single-character review must merge those again.
const snapshots = new WeakMap<ConfirmSources, { revision: string; rows: ReviewRows }>();
export const getConfirmOverviewRead = (sources: ConfirmSources): ConfirmRead | undefined => overviewReads.get(sources);

/**
 * Reads the three lists for one scope and merges them. A list that fails is reported in `failed` and the
 * others still show. Resolves null when `isLive` turned false (the reader is no longer wanted).
 */
export async function readConfirmItems(sources: ConfirmSources, scope: ConfirmScope, targets: readonly CharacterTarget[], isLive: () => boolean = () => true, intent: "fresh" | "overview" | "open" = "fresh"): Promise<ConfirmRead | null> {
  const failed: ConfirmKind[] = [];
  const attempt = async <T,>(kind: ConfirmKind, read: () => Promise<T>, empty: T): Promise<T> => {
    try { return await read(); } catch { if (!failed.includes(kind)) failed.push(kind); return empty; }
  };
  const seriesId = scope.series?.id;
  if (scope.verification) {
    const rows = await attempt("recognition", () => readShadowList(sources.shadow, "verification", seriesId, isLive), []);
    if (!isLive() || rows === null) return null;
    const candidates = rows.filter(item => item.localHint === "personal" || item.localHint === "perPerson" || item.localHint === "bothChecks" || item.localHint === "headAgreement");
    return { items: mergeConfirmItems({ tagger: [], candidates, doubtful: [], targets }), folded: [], failed };
  }
  // Read the token before the pages. A change during the read invalidates
  // this snapshot at the next open. Never reuse a partial or failed read.
  let revision: string | undefined;
  if (intent !== "fresh" && sources.revision) {
    try { revision = await sources.revision(); } catch { /* Fall through to a full read. */ }
    if (!isLive()) return null;
    const snapshot = snapshots.get(sources);
    if (snapshot && revision === snapshot.revision) {
      const { candidates, doubtful } = snapshot.rows;
      const byTarget = new Map(targets.map(t => [t.id, t.seriesClassificationId]));
      const known = (row: ShadowReviewItem) => byTarget.has(row.targetId);
      if (!seriesId || (candidates.every(known) && doubtful.every(known))) {
        const inSeries = (row: ShadowReviewItem) => byTarget.get(row.targetId) === seriesId;
        const read = mergeRows(seriesId ? { ...snapshot.rows, candidates: candidates.filter(inSeries), doubtful: doubtful.filter(inSeries) } : snapshot.rows, scope, targets, []);
        if (intent === "overview") overviewReads.set(sources, read);
        return read;
      }
    }
  }
  const [tagger, candidates, doubtful, members] = await Promise.all([
    attempt<readonly TaggerReviewItem[]>("tag", () => sources.tagger(), []),
    attempt<ShadowReviewItem[] | null>("recognition", () => readShadowList(sources.shadow, "candidates", seriesId, isLive), []),
    attempt<ShadowReviewItem[] | null>("recheck", () => readShadowList(sources.shadow, "doubtful", seriesId, isLive), []),
    attempt<readonly ShadowReviewItem[]>("recognition", () => sources.members?.() ?? Promise.resolve([]), []),
  ]);
  if (!isLive() || !candidates || !doubtful) return null;
  const rows = { tagger, candidates, doubtful, members };
  const read = mergeRows(rows, scope, targets, failed);
  if (!scope.series && !scope.target) {
    overviewReads.set(sources, read);
    if (intent === "overview" && revision && !failed.length) snapshots.set(sources, { revision, rows });
    else snapshots.delete(sources);
  }
  return read;
}

function mergeRows({ tagger, candidates, doubtful, members }: ReviewRows, scope: ConfirmScope, targets: readonly CharacterTarget[], failed: ConfirmKind[]): ConfirmRead {
  const seriesId = scope.series?.id;
  const inScope = <T extends { targetId: string }>(items: readonly T[]) => scope.target ? items.filter(item => item.targetId === scope.target!.id) : items;
  const tagItems = tagger.filter(item => (!seriesId || item.seriesId === seriesId));
  const memberIds = new Set(members.map(item => shadowItemKey(item)));
  const allCandidates = [...members.filter(item => !seriesId || targets.find(t => t.id === item.targetId)?.seriesClassificationId === seriesId), ...candidates.filter(item => !memberIds.has(shadowItemKey(item)))];
  const shown = inScope(allCandidates).filter(item => !item.folded);
  const items = mergeConfirmItems({ tagger: inScope(tagItems), candidates: shown, doubtful: inScope(doubtful), targets });
  const have = new Set(items.map(item => item.key));
  const folded = mergeConfirmItems({ tagger: [], candidates: inScope(allCandidates).filter(item => item.folded), doubtful: [], targets }).filter(item => !have.has(item.key));
  return { items, folded, failed };
}
