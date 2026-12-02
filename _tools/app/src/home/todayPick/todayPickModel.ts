import type { ArchiveItem } from "../../archive/types";
import type { AssetSummary, CatalogGroupedWork, ClassificationEntry } from "../../library/types";

export type TodayPickMode = "manga" | "video" | "shorts";
export type MangaSourceFilter = "all" | "hotWeek" | "bookmarked";
export type VideoSourceFilter = "all" | "archive" | "assets";
export type LongDurationMinMs = 60_000 | 180_000 | 300_000;
export type ShortDurationMaxMs = 60_000 | 30_000;

export type TodayPickMangaItem = {
  key: string;
  work: CatalogGroupedWork;
  origin: "hotWeek" | "bookmarked" | "both";
};

export type TodayPickVideoItem =
  | {
      key: string;
      source: "assets";
      title: string;
      folderLabel: string;
      creatorLabel?: string | null;
      durationMs: number | null;
      thumbUrl: string;
      mediaUrl: string;
      favorite: boolean;
      width: number | null;
      height: number | null;
      asset: AssetSummary;
    }
  | {
      key: string;
      source: "archive";
      title: string;
      folderLabel: string;
      durationMs: number | null;
      thumbUrl: string;
      mediaUrl: string;
      favorite: boolean;
      width: number | null;
      height: number | null;
      rootName: string;
      archiveItem: ArchiveItem;
    };

export type TodayPickPrefs = {
  /** Explicit classification IDs enabled for Asset videos; `null` uses the default 기타 > 실사, 애니메이션 match. */
  assetClassificationIds: string[] | null;
  excludedArchiveRootIds: string[];
  excludedKeys: string[];
  recentKeys: string[];
  mangaSource: MangaSourceFilter;
  videoSource: VideoSourceFilter;
  shortsSource: VideoSourceFilter;
  longMinMs: LongDurationMinMs;
  shortMaxMs: ShortDurationMaxMs;
  shortsMuted: boolean;
  shortsVolume: number;
};

const STORAGE_PREFIX = "lakomics.todayPick.v1:";
const RECENT_LIMIT = 40;
const DEFAULT_ASSET_FOLDER_NAMES = new Set(["실사", "애니메이션"]);
const DEFAULT_ASSET_ROOT_NAME = "기타";

export const DEFAULT_TODAY_PICK_PREFS: TodayPickPrefs = {
  assetClassificationIds: null,
  excludedArchiveRootIds: [],
  excludedKeys: [],
  recentKeys: [],
  mangaSource: "all",
  videoSource: "all",
  shortsSource: "all",
  longMinMs: 60_000,
  shortMaxMs: 60_000,
  shortsMuted: false,
  shortsVolume: 0.7,
};

function storageKey(root: string): string {
  return `${STORAGE_PREFIX}${root || "default"}`;
}

export function loadTodayPickPrefs(root: string): TodayPickPrefs {
  try {
    const raw = window.localStorage.getItem(storageKey(root));
    if (!raw) return { ...DEFAULT_TODAY_PICK_PREFS };
    const parsed = JSON.parse(raw) as Partial<TodayPickPrefs> | null;
    if (!parsed || typeof parsed !== "object") return { ...DEFAULT_TODAY_PICK_PREFS };
    return {
      assetClassificationIds: Array.isArray(parsed.assetClassificationIds)
        ? parsed.assetClassificationIds.filter((id): id is string => typeof id === "string")
        : null,
      excludedArchiveRootIds: Array.isArray(parsed.excludedArchiveRootIds)
        ? parsed.excludedArchiveRootIds.filter((id): id is string => typeof id === "string")
        : [],
      excludedKeys: Array.isArray(parsed.excludedKeys)
        ? parsed.excludedKeys.filter((key): key is string => typeof key === "string")
        : [],
      recentKeys: Array.isArray(parsed.recentKeys)
        ? parsed.recentKeys.filter((key): key is string => typeof key === "string").slice(-RECENT_LIMIT)
        : [],
      mangaSource: parsed.mangaSource === "hotWeek" || parsed.mangaSource === "bookmarked" ? parsed.mangaSource : "all",
      videoSource: parsed.videoSource === "archive" || parsed.videoSource === "assets" ? parsed.videoSource : "all",
      shortsSource: parsed.shortsSource === "archive" || parsed.shortsSource === "assets" ? parsed.shortsSource : "all",
      longMinMs: parsed.longMinMs === 180_000 || parsed.longMinMs === 300_000 ? parsed.longMinMs : 60_000,
      shortMaxMs: parsed.shortMaxMs === 30_000 ? 30_000 : 60_000,
      shortsMuted: parsed.shortsMuted === true,
      shortsVolume:
        typeof parsed.shortsVolume === "number" && Number.isFinite(parsed.shortsVolume)
          ? Math.max(0, Math.min(1, parsed.shortsVolume))
          : 0.7,
    };
  } catch {
    return { ...DEFAULT_TODAY_PICK_PREFS };
  }
}

export function saveTodayPickPrefs(root: string, prefs: TodayPickPrefs): void {
  try {
    window.localStorage.setItem(storageKey(root), JSON.stringify({
      ...prefs,
      recentKeys: prefs.recentKeys.slice(-RECENT_LIMIT),
    }));
  } catch {
    // Ignore storage quota / private browsing errors.
  }
}

export function appendRecentKeys(current: string[], added: string[]): string[] {
  if (added.length === 0) return current;
  const deduped = current.filter((key) => !added.includes(key));
  for (const key of added) {
    if (!deduped.includes(key)) deduped.push(key);
  }
  return deduped.slice(-RECENT_LIMIT);
}

/**
 * Default NSFW asset folders: `기타 > 실사` and `기타 > 애니메이션` (resolved by name so no UUID is hardcoded).
 * Falls back to any classification named `실사` or `애니메이션` if no `기타` root exists.
 */
export function defaultAssetClassificationIds(classifications: ClassificationEntry[]): string[] {
  const byId = new Map(classifications.map((entry) => [entry.id, entry]));
  const isUnderEtc = (entry: ClassificationEntry): boolean => {
    let parentId = entry.parentId;
    while (parentId) {
      const parent = byId.get(parentId);
      if (!parent) return false;
      if (parent.name.trim() === DEFAULT_ASSET_ROOT_NAME) return true;
      parentId = parent.parentId;
    }
    return false;
  };
  const underEtc = classifications.filter(
    (entry) => DEFAULT_ASSET_FOLDER_NAMES.has(entry.name.trim()) && isUnderEtc(entry),
  );
  if (underEtc.length > 0) return underEtc.map((entry) => entry.id);
  return classifications
    .filter((entry) => DEFAULT_ASSET_FOLDER_NAMES.has(entry.name.trim()))
    .map((entry) => entry.id);
}

export function effectiveAssetClassificationIds(
  prefs: Pick<TodayPickPrefs, "assetClassificationIds">,
  classifications: ClassificationEntry[],
): string[] {
  if (prefs.assetClassificationIds !== null) {
    const validIds = new Set(classifications.map((entry) => entry.id));
    return prefs.assetClassificationIds.filter((id) => validIds.has(id));
  }
  return defaultAssetClassificationIds(classifications);
}

export function mangaItemKey(work: Pick<CatalogGroupedWork, "provider" | "providerWorkId">): string {
  return `manga:${work.provider}:${work.providerWorkId}`;
}

export function assetVideoKey(assetId: string): string {
  return `asset:${assetId}`;
}

export function archiveVideoKey(itemId: string): string {
  return `archive:${itemId}`;
}

export function shuffleCopy<T>(items: readonly T[], rng: () => number = Math.random): T[] {
  const out = [...items];
  for (let i = out.length - 1; i > 0; i -= 1) {
    const j = Math.floor(rng() * (i + 1));
    [out[i], out[j]] = [out[j]!, out[i]!];
  }
  return out;
}

/**
 * Picks up to `count` random items, preferring candidates not in `recentKeys` and never picking
 * anything in `excludeKeys` or `avoidKeys`. Falls back to `recentKeys` if fresh candidates run short.
 */
export function pickRandomItems<T>(
  pool: readonly T[],
  count: number,
  getKey: (item: T) => string,
  recentKeys: readonly string[],
  excludeKeys: ReadonlySet<string>,
  avoidKeys: ReadonlySet<string> = new Set(),
  rng: () => number = Math.random,
): T[] {
  const eligible = pool.filter((item) => {
    const key = getKey(item);
    return !excludeKeys.has(key) && !avoidKeys.has(key);
  });
  if (eligible.length <= count) return shuffleCopy(eligible, rng);
  const recentSet = new Set(recentKeys);
  const fresh = eligible.filter((item) => !recentSet.has(getKey(item)));
  const stale = eligible.filter((item) => recentSet.has(getKey(item)));
  const picked = shuffleCopy(fresh, rng).slice(0, count);
  if (picked.length < count) {
    picked.push(...shuffleCopy(stale, rng).slice(0, count - picked.length));
  }
  return picked;
}

/** Replaces only `slotIndex` in `current` with a fresh candidate not already shown. */
export function replaceOneSlot<T>(
  current: readonly T[],
  slotIndex: number,
  pool: readonly T[],
  getKey: (item: T) => string,
  recentKeys: readonly string[],
  excludeKeys: ReadonlySet<string>,
  rng: () => number = Math.random,
): { next: T[]; replacedWith: T | null } {
  if (slotIndex < 0 || slotIndex >= current.length) {
    return { next: [...current], replacedWith: null };
  }
  const shownKeys = new Set(current.map(getKey));
  const [replacement] = pickRandomItems(pool, 1, getKey, recentKeys, excludeKeys, shownKeys, rng);
  if (!replacement) {
    // No unused candidate left; remove the slot if it was excluded, otherwise keep as-is.
    const removedKey = getKey(current[slotIndex]!);
    if (excludeKeys.has(removedKey)) {
      return { next: current.filter((_, i) => i !== slotIndex), replacedWith: null };
    }
    return { next: [...current], replacedWith: null };
  }
  const next = [...current];
  next[slotIndex] = replacement;
  return { next, replacedWith: replacement };
}

/** Builds a shuffled shorts deck prioritizing items not in `recentKeys`. */
export function buildShortsDeck<T>(
  pool: readonly T[],
  getKey: (item: T) => string,
  recentKeys: readonly string[],
  excludeKeys: ReadonlySet<string>,
  rng: () => number = Math.random,
): T[] {
  const eligible = pool.filter((item) => !excludeKeys.has(getKey(item)));
  const recentSet = new Set(recentKeys);
  const fresh = shuffleCopy(eligible.filter((item) => !recentSet.has(getKey(item))), rng);
  const stale = shuffleCopy(eligible.filter((item) => recentSet.has(getKey(item))), rng);
  return [...fresh, ...stale];
}

export function filterLongVideos(
  pool: readonly TodayPickVideoItem[],
  source: VideoSourceFilter,
  minMs: LongDurationMinMs,
  excludeKeys: ReadonlySet<string>,
): TodayPickVideoItem[] {
  return pool.filter((item) => {
    if (excludeKeys.has(item.key)) return false;
    if (source !== "all" && item.source !== source) return false;
    return item.durationMs !== null && item.durationMs > minMs;
  });
}

export function filterShortVideos(
  pool: readonly TodayPickVideoItem[],
  source: VideoSourceFilter,
  maxMs: ShortDurationMaxMs,
  excludeKeys: ReadonlySet<string>,
): TodayPickVideoItem[] {
  return pool.filter((item) => {
    if (excludeKeys.has(item.key)) return false;
    if (source !== "all" && item.source !== source) return false;
    return item.durationMs !== null && item.durationMs > 0 && item.durationMs <= maxMs;
  });
}

export function formatPickDuration(ms: number | null): string {
  if (ms === null || !Number.isFinite(ms) || ms <= 0) return "";
  const totalSec = Math.max(1, Math.round(ms / 1000));
  const hours = Math.floor(totalSec / 3600);
  const mins = Math.floor((totalSec % 3600) / 60);
  const secs = totalSec % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return hours > 0 ? `${hours}:${pad(mins)}:${pad(secs)}` : `${mins}:${pad(secs)}`;
}

export function compactVideoTitle(raw: string): string {
  return raw.replace(/\.[a-z0-9]{2,5}$/i, "").trim() || raw;
}
