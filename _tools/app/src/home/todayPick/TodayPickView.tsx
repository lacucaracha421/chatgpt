import {
  ArrowLeftIcon,
  ArrowPathIcon,
  BookOpenIcon,
  Cog6ToothIcon,
  EyeSlashIcon,
  FilmIcon,
  NoSymbolIcon,
  PlayCircleIcon,
  XMarkIcon,
} from "@heroicons/react/24/outline";
import { useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { tauriArchiveApi, type ArchiveApi } from "../../archive/api";
import { AreaVisible } from "../../shared/motion/AreaSwitch";
import { ArchiveViewer } from "../../archive/ArchiveViewer";
import type { ArchiveItem, ArchiveRoot } from "../../archive/types";
import {
  archiveMediaUrl,
  archiveThumbnailUrl,
  assetThumbnailUrl,
  nativeMediaUrl,
  playbackUrl,
} from "../../assets/mediaUrl";
import { AssetInfoPanel } from "../../assets/AssetInfoPanel";
import { AssetViewer } from "../../assets/AssetViewer";
import { ViewToolbar } from "../../layout/ViewToolbar";
import { useLibrary } from "../../library/LibraryContext";
import type {
  AssetSummary,
  CatalogGroupedPage,
  CatalogGroupedWork,
  CatalogWorkIdentity,
  ClassificationEntry,
  ResolvedGallery,
} from "../../library/types";
import { PageViewer } from "../../manga/PageViewer";
import { usePrivacy } from "../../privacy/PrivacyContext";
import { useBackHandler } from "../../shared/navigation/BackNavigation";
import { BusyLabel } from "../../shared/ui/BusyLabel";
import { Button } from "../../shared/ui/Button";
import { Dialog as UiDialog } from "../../shared/ui/Dialog";
import { EmptyState } from "../../shared/ui/EmptyState";
import { FilterChip } from "../../shared/ui/FilterChip";
import { StableImage } from "../../shared/ui/StableImage";
import { waitForVideoFrame } from "../../video/waitForVideoFrame";
import { TodayPickShorts } from "./TodayPickShorts";
import {
  appendRecentKeys,
  archiveVideoKey,
  assetVideoKey,
  buildShortsDeck,
  compactVideoTitle,
  defaultAssetClassificationIds,
  effectiveAssetClassificationIds,
  filterLongVideos,
  filterShortVideos,
  formatPickDuration,
  loadTodayPickPrefs,
  mangaItemKey,
  pickRandomItems,
  replaceOneSlot,
  saveTodayPickPrefs,
  type LongDurationMinMs,
  type MangaSourceFilter,
  type ShortDurationMaxMs,
  type TodayPickMangaItem,
  type TodayPickMode,
  type TodayPickPrefs,
  type TodayPickVideoItem,
  type VideoSourceFilter,
} from "./todayPickModel";
import "./todayPick.css";

const PICK_COUNT = 3;
const PROGRESSIVE_INITIAL_PAGES = 20;
const PROGRESSIVE_THRESHOLD_PAGES = 24;
const HOVER_PREVIEW_DELAY_MS = 280;
const ARCHIVE_PROBE_BATCH = 20;
const ARCHIVE_PROBE_MAX = 160;

type MangaViewerState = ResolvedGallery & {
  title: string;
  artist: string | null;
  bookmarked: boolean;
  initialPage: number;
  totalPages: number;
};

type TodayPickViewProps = {
  initialMode: TodayPickMode;
  classifications: ClassificationEntry[];
  onBack: () => void;
  archiveApi?: ArchiveApi;
};

function catalogIdentityOf(work: CatalogWorkIdentity): CatalogWorkIdentity {
  return { provider: work.provider, providerWorkId: work.providerWorkId };
}

function catalogIdentityKey(work: CatalogWorkIdentity): string {
  return `${work.provider}:${work.providerWorkId}`;
}

function VideoPickCard({
  item,
  previewActive,
  onRequestPreview,
  onReleasePreview,
  onOpen,
  onSwap,
  onExclude,
}: {
  item: TodayPickVideoItem;
  previewActive: boolean;
  onRequestPreview: () => void;
  onReleasePreview: () => void;
  onOpen: () => void;
  onSwap: () => void;
  onExclude: () => void;
}) {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const hoverTimer = useRef<number | null>(null);
  const [videoReady, setVideoReady] = useState(false);

  const clearHoverTimer = () => {
    if (hoverTimer.current !== null) {
      window.clearTimeout(hoverTimer.current);
      hoverTimer.current = null;
    }
  };

  useEffect(() => {
    setVideoReady(false);
    return () => clearHoverTimer();
  }, [item.key]);

  useEffect(() => {
    if (!previewActive) {
      setVideoReady(false);
      return;
    }
    const video = videoRef.current;
    if (!video) return;
    setVideoReady(false);
    video.muted = true;
    if (video.getAttribute("src") !== item.mediaUrl) {
      video.src = item.mediaUrl;
    }
    const cancelFrame = waitForVideoFrame(video, 0, () => {
      setVideoReady(true);
    });
    void video.play()?.catch(() => undefined);
    return () => {
      cancelFrame();
      setVideoReady(false);
      video.pause();
      video.removeAttribute("src");
      video.load();
    };
  }, [item.mediaUrl, previewActive]);

  const startHover = () => {
    clearHoverTimer();
    hoverTimer.current = window.setTimeout(() => {
      hoverTimer.current = null;
      onRequestPreview();
    }, HOVER_PREVIEW_DELAY_MS);
  };

  const stopHover = () => {
    clearHoverTimer();
    onReleasePreview();
  };

  const durationText = formatPickDuration(item.durationMs);
  const metaText = item.source === "archive"
    ? `서고 · ${item.folderLabel}`
    : `에셋 · ${item.folderLabel}`;

  return (
    <article className="tp-card" onPointerEnter={startHover} onPointerLeave={stopHover}>
      <button
        type="button"
        className="tp-card__open tp-card__open--video ui-reticle"
        aria-label={`${item.title} 재생`}
        onClick={() => {
          stopHover();
          onOpen();
        }}
      >
        <StableImage
          src={item.thumbUrl}
          alt=""
          className="tp-card__media"
          loading="lazy"
          decoding="async"
        />
        {previewActive && (
          <video
            ref={videoRef}
            className={`tp-card__media tp-card__media--preview${videoReady ? " is-ready" : ""}`}
            muted
            loop
            playsInline
            tabIndex={-1}
            aria-hidden="true"
          />
        )}
        {durationText && <span className="tp-card__duration numeric">{durationText}</span>}
      </button>

      <div className="tp-card__actions">
        <button
          type="button"
          className="tp-card__action-btn"
          aria-label="이 카드만 다시 뽑기"
          onClick={() => {
            stopHover();
            onSwap();
          }}
        >
          <XMarkIcon aria-hidden="true" />
        </button>
        <button
          type="button"
          className="tp-card__action-btn tp-card__action-btn--danger"
          aria-label="추천에서 영구 제외"
          onClick={() => {
            stopHover();
            onExclude();
          }}
        >
          <NoSymbolIcon aria-hidden="true" />
        </button>
      </div>

      <div className="tp-card__caption">
        <p className="tp-card__title">{item.title}</p>
        <p className="tp-card__meta">{metaText}</p>
      </div>
    </article>
  );
}

export function TodayPickView({
  initialMode,
  classifications,
  onBack,
  archiveApi = tauriArchiveApi,
}: TodayPickViewProps) {
  const { gateway, library } = useLibrary();
  const root = library?.root ?? "";
  const { privacyMode } = usePrivacy();
  const areaVisible = useContext(AreaVisible);

  const [mode, setMode] = useState<TodayPickMode>(initialMode);
  const [prefs, setPrefs] = useState<TodayPickPrefs>(() => loadTodayPickPrefs(root));
  const prefsRef = useRef(prefs);
  prefsRef.current = prefs;

  const updatePrefs = useCallback(
    (updater: (current: TodayPickPrefs) => TodayPickPrefs) => {
      setPrefs((current) => {
        const next = updater(current);
        saveTodayPickPrefs(root, next);
        return next;
      });
    },
    [root],
  );

  // Sync prefs if library root changes.
  useEffect(() => {
    setPrefs(loadTodayPickPrefs(root));
  }, [root]);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  // Manga state
  const [mangaPool, setMangaPool] = useState<TodayPickMangaItem[]>([]);
  const [mangaLoaded, setMangaLoaded] = useState(false);
  const [mangaLoading, setMangaLoading] = useState(false);
  const [mangaError, setMangaError] = useState<string | null>(null);
  const [mangaPicks, setMangaPicks] = useState<TodayPickMangaItem[]>([]);
  const [mangaViewer, setMangaViewer] = useState<MangaViewerState | null>(null);
  const [openingMangaKey, setOpeningMangaKey] = useState<string | null>(null);
  const [bookmarkPending, setBookmarkPending] = useState(false);

  // Video & Shorts shared pool state
  const [archiveRoots, setArchiveRoots] = useState<ArchiveRoot[]>([]);
  const [videoPool, setVideoPool] = useState<TodayPickVideoItem[]>([]);
  const [videoLoadedKey, setVideoLoadedKey] = useState<string | null>(null);
  const [videoLoading, setVideoLoading] = useState(false);
  const [videoError, setVideoError] = useState<string | null>(null);
  const [videoPicks, setVideoPicks] = useState<TodayPickVideoItem[]>([]);
  const [shortsDeck, setShortsDeck] = useState<TodayPickVideoItem[]>([]);
  const [shortsIndex, setShortsIndex] = useState(0);
  const [archiveViewerItem, setArchiveViewerItem] = useState<ArchiveItem | null>(null);
  const [assetViewerItem, setAssetViewerItem] = useState<AssetSummary | null>(null);
  const [hoveredVideoKey, setHoveredVideoKey] = useState<string | null>(null);

  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const hasInnerOverlay = Boolean(mangaViewer || archiveViewerItem || assetViewerItem || settingsOpen);
  useBackHandler(onBack, 50, !hasInnerOverlay);

  // Release any card hover preview immediately when leaving the video grid or opening a viewer.
  useEffect(() => {
    if (mode !== "video" || hasInnerOverlay || !areaVisible || privacyMode) {
      setHoveredVideoKey(null);
    }
  }, [areaVisible, hasInnerOverlay, mode, privacyMode]);

  const excludedSet = useMemo(() => new Set(prefs.excludedKeys), [prefs.excludedKeys]);
  const enabledAssetClassIds = useMemo(
    () => effectiveAssetClassificationIds(prefs, classifications),
    [prefs, classifications],
  );
  const enabledArchiveRootSet = useMemo(() => {
    const excluded = new Set(prefs.excludedArchiveRootIds);
    return new Set(archiveRoots.filter((r) => !excluded.has(r.id)).map((r) => r.id));
  }, [archiveRoots, prefs.excludedArchiveRootIds]);

  const videoSourceConfigKey = useMemo(
    () => `${root}|${[...enabledAssetClassIds].sort().join(",")}|${[...prefs.excludedArchiveRootIds].sort().join(",")}`,
    [enabledAssetClassIds, prefs.excludedArchiveRootIds, root],
  );

  // ---- Load Manga pool (weekly popular + bookmarked) ----
  const loadMangaPool = useCallback(async () => {
    if (!gateway.searchCatalogGroups) {
      setMangaLoaded(true);
      setMangaPool([]);
      return;
    }
    setMangaLoading(true);
    setMangaError(null);

    const fetchPage = (query: Parameters<typeof gateway.searchCatalogGroups>[0]) =>
      new Promise<CatalogGroupedWork[]>((resolve, reject) => {
        let works: CatalogGroupedWork[] = [];
        let settled = false;
        const searchId = crypto.randomUUID();
        const finish = (items: CatalogGroupedWork[]) => {
          if (settled) return;
          settled = true;
          resolve(items);
        };
        void gateway
          .searchCatalogGroups(
            query,
            (event) => {
              if (event.type === "page") {
                works = (event.page as CatalogGroupedPage).works;
              } else if (event.type === "end") {
                finish(works);
              }
            },
            searchId,
          )
          .then(() => finish(works))
          .catch((error) => {
            if (!settled) {
              settled = true;
              reject(error);
            }
          });
      });

    try {
      const [hotPage0, hotPage1, bmPage0, bmPage1] = await Promise.all([
        fetchPage({
          provider: "kHentai",
          language: "korean",
          revealBlocked: false,
          text: "",
          sort: "hotWeek",
          scope: "all",
          page: 0,
          pageSize: 60,
        }).catch(() => [] as CatalogGroupedWork[]),
        fetchPage({
          provider: "kHentai",
          language: "korean",
          revealBlocked: false,
          text: "",
          sort: "hotWeek",
          scope: "all",
          page: 1,
          pageSize: 60,
        }).catch(() => [] as CatalogGroupedWork[]),
        fetchPage({
          provider: "kHentai",
          language: undefined,
          revealBlocked: false,
          text: "",
          sort: "bookmarkAdded",
          scope: "bookmarked",
          page: 0,
          pageSize: 80,
        }).catch(() => [] as CatalogGroupedWork[]),
        fetchPage({
          provider: "kHentai",
          language: undefined,
          revealBlocked: false,
          text: "",
          sort: "bookmarkAdded",
          scope: "bookmarked",
          page: 1,
          pageSize: 80,
        }).catch(() => [] as CatalogGroupedWork[]),
      ]);

      if (!mounted.current) return;
      const merged = new Map<string, TodayPickMangaItem>();
      for (const work of [...hotPage0, ...hotPage1]) {
        const key = mangaItemKey(work);
        if (!merged.has(key)) {
          merged.set(key, { key, work, origin: work.bookmarked || work.hasBookmarkedVersion ? "both" : "hotWeek" });
        }
      }
      for (const work of [...bmPage0, ...bmPage1]) {
        const key = mangaItemKey(work);
        const existing = merged.get(key);
        if (existing) {
          existing.origin = "both";
          existing.work = { ...existing.work, bookmarked: true };
        } else {
          merged.set(key, { key, work, origin: "bookmarked" });
        }
      }
      setMangaPool([...merged.values()]);
      setMangaLoaded(true);
    } catch {
      if (mounted.current) {
        setMangaError("카탈로그 목록을 불러오지 못했습니다");
        setMangaLoaded(true);
      }
    } finally {
      if (mounted.current) setMangaLoading(false);
    }
  }, [gateway]);

  useEffect(() => {
    if (mode === "manga" && !mangaLoaded && !mangaLoading && !privacyMode) {
      void loadMangaPool();
    }
  }, [loadMangaPool, mangaLoaded, mangaLoading, mode, privacyMode]);

  // ---- Load Video pool (selected Asset folders + enabled Archive roots) ----
  const loadVideoPool = useCallback(async (configKey: string) => {
    setVideoLoading(true);
    setVideoError(null);
    const clsNameById = new Map(classifications.map((entry) => [entry.id, entry.name]));
    const itemsByKey = new Map<string, TodayPickVideoItem>();

    try {
      // 1. Fetch Asset videos from selected classifications (Rust list_assets requires 1 <= limit <= 200).
      let assetError: unknown = null;
      const assetFetches = enabledAssetClassIds.map(async (classificationId) => {
        const folderLabel = clsNameById.get(classificationId) ?? "에셋";
        let after: { token: string } | null = null;
        try {
          for (let pageIdx = 0; pageIdx < 8; pageIdx += 1) {
            const page = await gateway.listAssets({
              classificationId,
              albumId: null,
              collectionId: null,
              directOnly: false,
              unclassifiedOnly: false,
              mediaKind: "videos",
              aspectRatio: null,
              sort: "newest",
              randomPivot: null,
              after,
              limit: 200,
            });
            for (const asset of page.items) {
              const key = assetVideoKey(asset.id);
              if (itemsByKey.has(key)) continue;
              itemsByKey.set(key, {
                key,
                source: "assets",
                title: compactVideoTitle(asset.title || asset.originalName),
                folderLabel,
                creatorLabel: asset.creatorName || asset.creatorHandle || null,
                durationMs: asset.media.kind === "video" ? asset.media.durationMs ?? null : null,
                thumbUrl: assetThumbnailUrl(asset),
                mediaUrl: playbackUrl(asset.id),
                favorite: asset.favorite,
                width: asset.width || null,
                height: asset.height || null,
                asset,
              });
            }
            if (!page.nextCursor) break;
            after = page.nextCursor;
          }
        } catch (error) {
          assetError = error;
        }
      });

      // 2. Fetch Archive roots & videos (PC-only local roots).
      const archiveFetch = (async () => {
        let roots: ArchiveRoot[] = [];
        try {
          roots = await archiveApi.listRoots();
        } catch {
          roots = [];
        }
        if (!mounted.current) return { roots, unprobedIds: [] as string[] };
        setArchiveRoots(roots);

        const excludedRootSet = new Set(prefsRef.current.excludedArchiveRootIds);
        const activeRoots = roots.filter((r) => r.accessible && !excludedRootSet.has(r.id));
        const unprobedIds: string[] = [];

        await Promise.all(
          activeRoots.map(async (archiveRoot) => {
            try {
              const listing = await archiveApi.queryListing({
                scope: "folder",
                rootId: archiveRoot.id,
                recursive: true,
                mediaKind: "video",
                limit: 2000,
                offset: 0,
              });
              for (const item of listing.items) {
                const key = archiveVideoKey(item.id);
                if (itemsByKey.has(key)) continue;
                const folderPart = item.folderRelPath
                  ? item.folderRelPath.split(/[\\/]/).filter(Boolean).pop() ?? archiveRoot.name
                  : archiveRoot.name;
                if (!item.durationMs || item.durationMs <= 0) {
                  unprobedIds.push(item.id);
                }
                itemsByKey.set(key, {
                  key,
                  source: "archive",
                  title: compactVideoTitle(item.fileName),
                  folderLabel: folderPart === archiveRoot.name ? archiveRoot.name : `${archiveRoot.name} / ${folderPart}`,
                  durationMs: item.durationMs,
                  thumbUrl: archiveThumbnailUrl(item.id),
                  mediaUrl: archiveMediaUrl(item.id),
                  favorite: item.favorite,
                  width: item.width,
                  height: item.height,
                  rootName: archiveRoot.name,
                  archiveItem: item,
                });
              }
            } catch {
              // Skip unreadable root gracefully.
            }
          }),
        );
        return { roots, unprobedIds };
      })();

      const [, archiveResult] = await Promise.all([Promise.all(assetFetches), archiveFetch]);
      if (!mounted.current) return;

      const combined = [...itemsByKey.values()];
      setVideoPool(combined);
      setVideoLoadedKey(configKey);
      if (combined.length === 0 && assetError) {
        setVideoError("영상 목록을 불러오지 못했습니다");
      }

      // Quietly backfill missing archive video durations in small batches without blocking UI.
      if (archiveResult.unprobedIds.length > 0 && archiveApi.probeVideoItems) {
        const probeIds = archiveResult.unprobedIds.slice(0, ARCHIVE_PROBE_MAX);
        void (async () => {
          for (let offset = 0; offset < probeIds.length; offset += ARCHIVE_PROBE_BATCH) {
            if (!mounted.current) return;
            const batch = probeIds.slice(offset, offset + ARCHIVE_PROBE_BATCH);
            try {
              const probed = await archiveApi.probeVideoItems!(batch);
              if (!mounted.current || probed.length === 0) continue;
              const byId = new Map(probed.map((entry) => [entry.id, entry]));
              setVideoPool((current) =>
                current.map((entry) => {
                  if (entry.source !== "archive") return entry;
                  const found = byId.get(entry.archiveItem.id);
                  if (!found || !found.durationMs) return entry;
                  return {
                    ...entry,
                    durationMs: found.durationMs,
                    width: found.width ?? entry.width,
                    height: found.height ?? entry.height,
                    archiveItem: {
                      ...entry.archiveItem,
                      durationMs: found.durationMs,
                      width: found.width ?? entry.archiveItem.width,
                      height: found.height ?? entry.archiveItem.height,
                    },
                  };
                }),
              );
            } catch {
              break;
            }
          }
        })();
      }
    } catch {
      if (mounted.current) {
        setVideoError("영상 목록을 불러오지 못했습니다");
        setVideoLoadedKey(configKey);
      }
    } finally {
      if (mounted.current) setVideoLoading(false);
    }
  }, [archiveApi, classifications, enabledAssetClassIds, gateway]);

  useEffect(() => {
    if ((mode === "video" || mode === "shorts") && videoLoadedKey !== videoSourceConfigKey && !videoLoading && !privacyMode) {
      void loadVideoPool(videoSourceConfigKey);
    }
  }, [loadVideoPool, mode, privacyMode, videoLoadedKey, videoLoading, videoSourceConfigKey]);

  // ---- Filtered candidate pools ----
  const filteredMangaPool = useMemo(() => {
    return mangaPool.filter((item) => {
      if (excludedSet.has(item.key)) return false;
      if (prefs.mangaSource === "hotWeek") return item.origin === "hotWeek" || item.origin === "both";
      if (prefs.mangaSource === "bookmarked") return item.origin === "bookmarked" || item.origin === "both";
      return true;
    });
  }, [excludedSet, mangaPool, prefs.mangaSource]);

  const filteredLongVideos = useMemo(
    () => filterLongVideos(videoPool, prefs.videoSource, prefs.longMinMs, excludedSet),
    [excludedSet, prefs.longMinMs, prefs.videoSource, videoPool],
  );

  const filteredShortVideos = useMemo(
    () => filterShortVideos(videoPool, prefs.shortsSource, prefs.shortMaxMs, excludedSet),
    [excludedSet, prefs.shortMaxMs, prefs.shortsSource, videoPool],
  );

  // ---- Roll / Pick actions ----
  const rollManga = useCallback(
    (avoidCurrent = true) => {
      const avoid = avoidCurrent ? new Set(mangaPicks.map((item) => item.key)) : new Set<string>();
      const picked = pickRandomItems(
        filteredMangaPool,
        PICK_COUNT,
        (item) => item.key,
        prefsRef.current.recentKeys,
        excludedSet,
        avoid,
      );
      // If avoiding current left fewer than PICK_COUNT, retry without avoiding current.
      const finalPicks =
        picked.length < Math.min(PICK_COUNT, filteredMangaPool.length)
          ? pickRandomItems(filteredMangaPool, PICK_COUNT, (item) => item.key, prefsRef.current.recentKeys, excludedSet)
          : picked;
      setMangaPicks(finalPicks);
      if (finalPicks.length > 0) {
        updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, finalPicks.map((p) => p.key)) }));
      }
    },
    [excludedSet, filteredMangaPool, mangaPicks, updatePrefs],
  );

  const rollVideos = useCallback(
    (avoidCurrent = true) => {
      const avoid = avoidCurrent ? new Set(videoPicks.map((item) => item.key)) : new Set<string>();
      const picked = pickRandomItems(
        filteredLongVideos,
        PICK_COUNT,
        (item) => item.key,
        prefsRef.current.recentKeys,
        excludedSet,
        avoid,
      );
      const finalPicks =
        picked.length < Math.min(PICK_COUNT, filteredLongVideos.length)
          ? pickRandomItems(filteredLongVideos, PICK_COUNT, (item) => item.key, prefsRef.current.recentKeys, excludedSet)
          : picked;
      setVideoPicks(finalPicks);
      if (finalPicks.length > 0) {
        updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, finalPicks.map((p) => p.key)) }));
      }
    },
    [excludedSet, filteredLongVideos, updatePrefs, videoPicks],
  );

  const reshuffleShorts = useCallback(() => {
    const deck = buildShortsDeck(filteredShortVideos, (item) => item.key, prefsRef.current.recentKeys, excludedSet);
    setShortsDeck(deck);
    setShortsIndex(0);
    if (deck[0]) {
      updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, [deck[0]!.key]) }));
    }
  }, [excludedSet, filteredShortVideos, updatePrefs]);

  // Initial auto-pick once each mode's pool finishes loading or filter changes.
  const mangaRollKey = `${mangaLoaded}|${prefs.mangaSource}`;
  const lastMangaRollKey = useRef<string | null>(null);
  useEffect(() => {
    if (!mangaLoaded) return;
    if (lastMangaRollKey.current === mangaRollKey) return;
    lastMangaRollKey.current = mangaRollKey;
    const picked = pickRandomItems(filteredMangaPool, PICK_COUNT, (item) => item.key, prefsRef.current.recentKeys, excludedSet);
    setMangaPicks(picked);
    if (picked.length > 0) {
      updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, picked.map((p) => p.key)) }));
    }
  }, [excludedSet, filteredMangaPool, mangaLoaded, mangaRollKey, updatePrefs]);

  const videoRollKey = `${videoLoadedKey ?? ""}|${prefs.videoSource}|${prefs.longMinMs}`;
  const lastVideoRollKey = useRef<string | null>(null);
  useEffect(() => {
    if (!videoLoadedKey) return;
    if (lastVideoRollKey.current === videoRollKey) return;
    lastVideoRollKey.current = videoRollKey;
    const picked = pickRandomItems(filteredLongVideos, PICK_COUNT, (item) => item.key, prefsRef.current.recentKeys, excludedSet);
    setVideoPicks(picked);
    if (picked.length > 0) {
      updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, picked.map((p) => p.key)) }));
    }
  }, [excludedSet, filteredLongVideos, updatePrefs, videoLoadedKey, videoRollKey]);

  const shortsRollKey = `${videoLoadedKey ?? ""}|${prefs.shortsSource}|${prefs.shortMaxMs}`;
  const lastShortsRollKey = useRef<string | null>(null);
  useEffect(() => {
    if (!videoLoadedKey) return;
    if (lastShortsRollKey.current === shortsRollKey) return;
    lastShortsRollKey.current = shortsRollKey;
    const deck = buildShortsDeck(filteredShortVideos, (item) => item.key, prefsRef.current.recentKeys, excludedSet);
    setShortsDeck(deck);
    setShortsIndex(0);
    if (deck[0]) {
      updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, [deck[0]!.key]) }));
    }
  }, [excludedSet, filteredShortVideos, shortsRollKey, updatePrefs, videoLoadedKey]);

  // Keep favorite flags synchronized in videoPicks & shortsDeck when pool updates.
  const appendMoreShorts = useCallback(() => {
    if (filteredShortVideos.length <= 1) return;
    setShortsDeck((current) => {
      if (current.length >= 400) return current;
      const tailKeys = new Set(current.slice(-Math.min(5, filteredShortVideos.length - 1)).map((item) => item.key));
      const nextCycle = buildShortsDeck(filteredShortVideos, (item) => item.key, [...tailKeys], excludedSet);
      return [...current, ...nextCycle];
    });
  }, [excludedSet, filteredShortVideos]);

  // Keyboard shortcut: `R` re-rolls current mode when no viewer/dialog is open.
  useEffect(() => {
    if (hasInnerOverlay || privacyMode) return;
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("input,textarea,select,[contenteditable=true]")) return;
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      if (event.key === "r" || event.key === "R") {
        event.preventDefault();
        if (mode === "manga") rollManga();
        else if (mode === "video") rollVideos();
        else reshuffleShorts();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [hasInnerOverlay, mode, privacyMode, reshuffleShorts, rollManga, rollVideos]);

  // ---- Card swap & permanent exclude ----
  const swapMangaSlot = (slotIndex: number) => {
    const { next, replacedWith } = replaceOneSlot(
      mangaPicks,
      slotIndex,
      filteredMangaPool,
      (item) => item.key,
      prefsRef.current.recentKeys,
      excludedSet,
    );
    setMangaPicks(next);
    if (replacedWith) {
      updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, [replacedWith.key]) }));
    }
  };

  const excludeMangaSlot = (slotIndex: number) => {
    const target = mangaPicks[slotIndex];
    if (!target) return;
    const nextExcluded = new Set(prefsRef.current.excludedKeys);
    nextExcluded.add(target.key);
    const { next, replacedWith } = replaceOneSlot(
      mangaPicks,
      slotIndex,
      filteredMangaPool,
      (item) => item.key,
      prefsRef.current.recentKeys,
      nextExcluded,
    );
    setMangaPicks(next);
    updatePrefs((curr) => ({
      ...curr,
      excludedKeys: [...nextExcluded],
      recentKeys: replacedWith ? appendRecentKeys(curr.recentKeys, [replacedWith.key]) : curr.recentKeys,
    }));
  };

  const swapVideoSlot = (slotIndex: number) => {
    const { next, replacedWith } = replaceOneSlot(
      videoPicks,
      slotIndex,
      filteredLongVideos,
      (item) => item.key,
      prefsRef.current.recentKeys,
      excludedSet,
    );
    setVideoPicks(next);
    if (replacedWith) {
      updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, [replacedWith.key]) }));
    }
  };

  const excludeVideoSlot = (slotIndex: number) => {
    const target = videoPicks[slotIndex];
    if (!target) return;
    const nextExcluded = new Set(prefsRef.current.excludedKeys);
    nextExcluded.add(target.key);
    const { next, replacedWith } = replaceOneSlot(
      videoPicks,
      slotIndex,
      filteredLongVideos,
      (item) => item.key,
      prefsRef.current.recentKeys,
      nextExcluded,
    );
    setVideoPicks(next);
    updatePrefs((curr) => ({
      ...curr,
      excludedKeys: [...nextExcluded],
      recentKeys: replacedWith ? appendRecentKeys(curr.recentKeys, [replacedWith.key]) : curr.recentKeys,
    }));
  };

  const excludeShortItem = (item: TodayPickVideoItem) => {
    const nextExcluded = new Set(prefsRef.current.excludedKeys);
    nextExcluded.add(item.key);
    setShortsDeck((current) => current.filter((entry) => entry.key !== item.key));
    updatePrefs((curr) => ({ ...curr, excludedKeys: [...nextExcluded] }));
  };

  // ---- Open Manga Reader (progressive streaming for long works) ----
  const openMangaWork = async (item: TodayPickMangaItem) => {
    if (openingMangaKey) return;
    const identity = catalogIdentityOf(item.work);
    const key = catalogIdentityKey(identity);
    setOpeningMangaKey(item.key);
    setStatusMessage(null);
    const useInitial = item.work.fileCount > PROGRESSIVE_THRESHOLD_PAGES;
    try {
      const [gallery, progress] = await Promise.all([
        useInitial
          ? gateway.resolveOnlineCatalogWork(identity, PROGRESSIVE_INITIAL_PAGES)
          : gateway.resolveOnlineCatalogWork(identity),
        gateway.getRemoteReadingProgress(identity).catch(() => null),
      ]);
      if (!mounted.current) return;
      const isComplete = gallery.complete !== false;
      const artist = item.work.artists.length > 0 ? item.work.artists.join(" · ") : null;
      const totalPages = isComplete
        ? gallery.pageUrls.length
        : Math.max(gallery.pageUrls.length, item.work.fileCount);
      const initialPage = progress?.lastPage && progress.lastPage <= gallery.pageUrls.length
        ? progress.lastPage
        : 1;
      setMangaViewer({
        ...gallery,
        title: item.work.title,
        artist,
        bookmarked: item.work.bookmarked || item.work.hasBookmarkedVersion,
        initialPage,
        totalPages,
      });
      if (!isComplete) {
        void gateway
          .resolveOnlineCatalogWork(identity)
          .then((full) => {
            if (!mounted.current) return;
            setMangaViewer((current) =>
              current && catalogIdentityKey(current) === key
                ? {
                    ...current,
                    pageUrls: full.pageUrls,
                    pageCount: full.pageCount,
                    totalPages: full.pageUrls.length,
                    complete: true,
                  }
                : current,
            );
          })
          .catch(() => undefined);
      }
    } catch {
      if (mounted.current) setStatusMessage("작품을 열지 못했습니다");
    } finally {
      if (mounted.current) setOpeningMangaKey(null);
    }
  };

  const toggleMangaBookmark = async () => {
    if (!mangaViewer || bookmarkPending) return;
    const nextBookmarked = !mangaViewer.bookmarked;
    const identity = catalogIdentityOf(mangaViewer);
    setBookmarkPending(true);
    try {
      await gateway.setOnlineCatalogBookmark(identity, nextBookmarked);
      if (!mounted.current) return;
      setMangaViewer((current) => (current ? { ...current, bookmarked: nextBookmarked } : null));
      const key = mangaItemKey(identity);
      setMangaPool((current) =>
        current.map((entry) =>
          entry.key === key ? { ...entry, work: { ...entry.work, bookmarked: nextBookmarked } } : entry,
        ),
      );
      setMangaPicks((current) =>
        current.map((entry) =>
          entry.key === key ? { ...entry, work: { ...entry.work, bookmarked: nextBookmarked } } : entry,
        ),
      );
    } catch {
      if (mounted.current) setStatusMessage("북마크를 변경하지 못했습니다");
    } finally {
      if (mounted.current) setBookmarkPending(false);
    }
  };

  // ---- Open Video Viewer & Favorite toggle ----
  const openVideoViewer = (item: TodayPickVideoItem) => {
    if (item.source === "assets") {
      setAssetViewerItem(item.asset);
    } else {
      setArchiveViewerItem(item.archiveItem);
    }
  };

  const toggleVideoFavorite = async (item: TodayPickVideoItem) => {
    const nextFav = !item.favorite;
    const applyLocal = (fav: boolean) => {
      const patch = (entry: TodayPickVideoItem): TodayPickVideoItem =>
        entry.key !== item.key
          ? entry
          : entry.source === "assets"
            ? { ...entry, favorite: fav, asset: { ...entry.asset, favorite: fav } }
            : { ...entry, favorite: fav, archiveItem: { ...entry.archiveItem, favorite: fav } };
      setVideoPool((curr) => curr.map(patch));
      setVideoPicks((curr) => curr.map(patch));
      setShortsDeck((curr) => curr.map(patch));
      setArchiveViewerItem((curr) =>
        item.source === "archive" && curr && curr.id === item.archiveItem.id ? { ...curr, favorite: fav } : curr,
      );
      setAssetViewerItem((curr) =>
        item.source === "assets" && curr && curr.id === item.asset.id ? { ...curr, favorite: fav } : curr,
      );
    };
    applyLocal(nextFav);
    try {
      if (item.source === "assets") {
        await gateway.setAssetFavorite(item.asset.id, nextFav);
      } else {
        await archiveApi.setItemsFavorite([item.archiveItem.id], nextFav);
      }
    } catch {
      applyLocal(!nextFav);
      if (mounted.current) setStatusMessage("즐겨찾기를 저장하지 못했습니다");
    }
  };

  // ---- Settings helpers ----
  const nonRootClassifications = useMemo(() => {
    const byId = new Map(classifications.map((entry) => [entry.id, entry]));
    return classifications
      .filter((entry) => entry.kind !== "root")
      .map((entry) => ({
        entry,
        parentName: entry.parentId ? byId.get(entry.parentId)?.name ?? null : null,
      }))
      .sort((a, b) => (a.parentName ?? "").localeCompare(b.parentName ?? "", "ko") || a.entry.name.localeCompare(b.entry.name, "ko"));
  }, [classifications]);

  const toggleAssetClass = (id: string) => {
    const active = new Set(enabledAssetClassIds);
    if (active.has(id)) active.delete(id);
    else active.add(id);
    updatePrefs((curr) => ({ ...curr, assetClassificationIds: [...active] }));
  };

  const toggleArchiveRoot = (id: string) => {
    const excluded = new Set(prefs.excludedArchiveRootIds);
    if (excluded.has(id)) excluded.delete(id);
    else excluded.add(id);
    updatePrefs((curr) => ({ ...curr, excludedArchiveRootIds: [...excluded] }));
  };

  const resetAssetFoldersToDefault = () => {
    updatePrefs((curr) => ({
      ...curr,
      assetClassificationIds: null,
      excludedArchiveRootIds: [],
    }));
  };

  const modeTabs = (
    <div className="tp-mode-tabs" role="tablist" aria-label="추천 종류">
      <button
        type="button"
        role="tab"
        aria-selected={mode === "manga"}
        className={`tp-mode-tab${mode === "manga" ? " is-active" : ""}`}
        onClick={() => setMode("manga")}
      >
        <BookOpenIcon aria-hidden="true" />
        망가
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={mode === "video"}
        className={`tp-mode-tab${mode === "video" ? " is-active" : ""}`}
        onClick={() => setMode("video")}
      >
        <FilmIcon aria-hidden="true" />
        비디오
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={mode === "shorts"}
        className={`tp-mode-tab${mode === "shorts" ? " is-active" : ""}`}
        onClick={() => setMode("shorts")}
      >
        <PlayCircleIcon aria-hidden="true" />
        쇼츠
      </button>
    </div>
  );

  const setMangaSource = (source: MangaSourceFilter) =>
    updatePrefs((curr) => ({ ...curr, mangaSource: source }));
  const setVideoSource = (source: VideoSourceFilter) =>
    updatePrefs((curr) => ({ ...curr, videoSource: source }));
  const setShortsSource = (source: VideoSourceFilter) =>
    updatePrefs((curr) => ({ ...curr, shortsSource: source }));
  const setLongMinMs = (minMs: LongDurationMinMs) =>
    updatePrefs((curr) => ({ ...curr, longMinMs: minMs }));
  const setShortMaxMs = (maxMs: ShortDurationMaxMs) =>
    updatePrefs((curr) => ({ ...curr, shortMaxMs: maxMs }));

  const currentCount =
    mode === "manga"
      ? filteredMangaPool.length
      : mode === "video"
        ? filteredLongVideos.length
        : filteredShortVideos.length;

  return (
    <div className="tp-view">
      <ViewToolbar
        title="오늘의 픽"
        leadingAction={
          <Button variant="ghost" size="icon" aria-label="홈으로 돌아가기" onClick={onBack}>
            <ArrowLeftIcon aria-hidden="true" />
          </Button>
        }
        titleAccessory={modeTabs}
        actions={
          <Button
            variant="ghost"
            size="icon"
            aria-label="추천 출처 설정"
            onClick={() => setSettingsOpen(true)}
          >
            <Cog6ToothIcon aria-hidden="true" />
          </Button>
        }
      />

      {privacyMode ? (
        <div className="tp-empty">
          <EmptyState
            icon={EyeSlashIcon}
            title="비공개 모드가 켜져 있습니다"
            action={<Button variant="quiet" onClick={onBack}>홈으로</Button>}
          />
        </div>
      ) : (
        <>
          <div className="tp-subbar">
            <div className="tp-subbar__filters">
              {mode === "manga" && (
                <>
                  <FilterChip aria-pressed={prefs.mangaSource === "all"} onClick={() => setMangaSource("all")}>전체</FilterChip>
                  <FilterChip aria-pressed={prefs.mangaSource === "hotWeek"} onClick={() => setMangaSource("hotWeek")}>주간 인기</FilterChip>
                  <FilterChip aria-pressed={prefs.mangaSource === "bookmarked"} onClick={() => setMangaSource("bookmarked")}>북마크</FilterChip>
                </>
              )}
              {mode === "video" && (
                <>
                  <FilterChip aria-pressed={prefs.videoSource === "all"} onClick={() => setVideoSource("all")}>전체</FilterChip>
                  <FilterChip aria-pressed={prefs.videoSource === "archive"} onClick={() => setVideoSource("archive")}>서고</FilterChip>
                  <FilterChip aria-pressed={prefs.videoSource === "assets"} onClick={() => setVideoSource("assets")}>에셋</FilterChip>
                  <span className="tp-subbar__sep" aria-hidden="true" />
                  <FilterChip aria-pressed={prefs.longMinMs === 60_000} onClick={() => setLongMinMs(60_000)}>1분+</FilterChip>
                  <FilterChip aria-pressed={prefs.longMinMs === 180_000} onClick={() => setLongMinMs(180_000)}>3분+</FilterChip>
                  <FilterChip aria-pressed={prefs.longMinMs === 300_000} onClick={() => setLongMinMs(300_000)}>5분+</FilterChip>
                </>
              )}
              {mode === "shorts" && (
                <>
                  <FilterChip aria-pressed={prefs.shortsSource === "all"} onClick={() => setShortsSource("all")}>전체</FilterChip>
                  <FilterChip aria-pressed={prefs.shortsSource === "assets"} onClick={() => setShortsSource("assets")}>에셋</FilterChip>
                  <FilterChip aria-pressed={prefs.shortsSource === "archive"} onClick={() => setShortsSource("archive")}>서고</FilterChip>
                  <span className="tp-subbar__sep" aria-hidden="true" />
                  <FilterChip aria-pressed={prefs.shortMaxMs === 60_000} onClick={() => setShortMaxMs(60_000)}>1분 이하</FilterChip>
                  <FilterChip aria-pressed={prefs.shortMaxMs === 30_000} onClick={() => setShortMaxMs(30_000)}>30초 이하</FilterChip>
                </>
              )}
            </div>

            <div className="tp-subbar__right">
              {currentCount > 0 && (
                <span className="tp-subbar__count numeric">{currentCount.toLocaleString("ko-KR")}개 후보</span>
              )}
              <button
                type="button"
                className="tp-reroll-btn"
                disabled={currentCount <= 1 || mangaLoading || videoLoading}
                onClick={() => {
                  if (mode === "manga") rollManga();
                  else if (mode === "video") rollVideos();
                  else reshuffleShorts();
                }}
              >
                <ArrowPathIcon aria-hidden="true" />
                {mode === "shorts" ? "셔플" : "다시 뽑기"}
              </button>
            </div>
          </div>

          {statusMessage && <p className="tp-status-banner" role="status">{statusMessage}</p>}

          <div className={`tp-body${mode === "shorts" ? " tp-body--shorts" : ""}`}>
            {mode === "manga" && (
              !mangaLoaded ? (
                <div className="tp-loading"><BusyLabel busy>망가 후보 불러오는 중</BusyLabel></div>
              ) : mangaError ? (
                <div className="tp-empty">
                  <EmptyState
                    icon={BookOpenIcon}
                    title={mangaError}
                    action={<Button variant="quiet" onClick={() => void loadMangaPool()}>다시 시도</Button>}
                  />
                </div>
              ) : mangaPicks.length === 0 ? (
                <div className="tp-empty">
                  <EmptyState icon={BookOpenIcon} title="추천할 망가 후보가 없습니다" />
                </div>
              ) : (
                <div className="tp-pick-stage">
                  <div className="tp-grid tp-grid--manga">
                    {mangaPicks.map((item, idx) => {
                      const coverUrl = item.work.thumbnailUrl ? nativeMediaUrl(item.work.thumbnailUrl) : null;
                      const originLabel =
                        item.origin === "both" ? "주간 · 북마크" : item.origin === "bookmarked" ? "북마크" : "주간";
                      const metaParts = [
                        item.work.artists[0] ?? null,
                        item.work.fileCount > 0 ? `${item.work.fileCount}쪽` : null,
                      ].filter(Boolean);
                      return (
                        <article className="tp-card" key={item.key}>
                          <button
                            type="button"
                            className="tp-card__open tp-card__open--manga ui-reticle"
                            aria-label={`${item.work.title} 읽기`}
                            disabled={openingMangaKey !== null}
                            onClick={() => void openMangaWork(item)}
                          >
                            {coverUrl ? (
                              <StableImage
                                src={coverUrl}
                                alt=""
                                className="tp-card__media"
                                loading="lazy"
                                decoding="async"
                              />
                            ) : (
                              <span className="tp-card__placeholder">표지 없음</span>
                            )}
                            <span className="tp-card__origin">{originLabel}</span>
                          </button>

                          <div className="tp-card__actions">
                            <button
                              type="button"
                              className="tp-card__action-btn"
                              aria-label="이 카드만 다시 뽑기"
                              onClick={() => swapMangaSlot(idx)}
                            >
                              <XMarkIcon aria-hidden="true" />
                            </button>
                            <button
                              type="button"
                              className="tp-card__action-btn tp-card__action-btn--danger"
                              aria-label="추천에서 영구 제외"
                              onClick={() => excludeMangaSlot(idx)}
                            >
                              <NoSymbolIcon aria-hidden="true" />
                            </button>
                          </div>

                          <div className="tp-card__caption">
                            <p className="tp-card__title">{item.work.title}</p>
                            <p className="tp-card__meta numeric">{metaParts.join(" · ") || originLabel}</p>
                          </div>
                        </article>
                      );
                    })}
                  </div>
                </div>
              )
            )}

            {mode === "video" && (
              videoLoadedKey !== videoSourceConfigKey ? (
                <div className="tp-loading"><BusyLabel busy>영상 후보 불러오는 중</BusyLabel></div>
              ) : videoError ? (
                <div className="tp-empty">
                  <EmptyState
                    icon={FilmIcon}
                    title={videoError}
                    action={<Button variant="quiet" onClick={() => void loadVideoPool(videoSourceConfigKey)}>다시 시도</Button>}
                  />
                </div>
              ) : videoPicks.length === 0 ? (
                <div className="tp-empty">
                  <EmptyState
                    icon={FilmIcon}
                    title="조건에 맞는 긴 영상이 없습니다"
                    action={<Button variant="quiet" onClick={() => setSettingsOpen(true)}>출처 설정</Button>}
                  />
                </div>
              ) : (
                <div className="tp-pick-stage">
                  <div className="tp-grid">
                    {videoPicks.map((item, idx) => (
                      <VideoPickCard
                        key={item.key}
                        item={item}
                        previewActive={!hasInnerOverlay && areaVisible && !privacyMode && hoveredVideoKey === item.key}
                        onRequestPreview={() => setHoveredVideoKey(item.key)}
                        onReleasePreview={() => setHoveredVideoKey((curr) => (curr === item.key ? null : curr))}
                        onOpen={() => {
                          setHoveredVideoKey(null);
                          openVideoViewer(item);
                        }}
                        onSwap={() => swapVideoSlot(idx)}
                        onExclude={() => excludeVideoSlot(idx)}
                      />
                    ))}
                  </div>
                </div>
              )
            )}

            {mode === "shorts" && (
              videoLoadedKey !== videoSourceConfigKey ? (
                <div className="tp-loading"><BusyLabel busy>쇼츠 불러오는 중</BusyLabel></div>
              ) : videoError ? (
                <div className="tp-empty">
                  <EmptyState
                    icon={PlayCircleIcon}
                    title={videoError}
                    action={<Button variant="quiet" onClick={() => void loadVideoPool(videoSourceConfigKey)}>다시 시도</Button>}
                  />
                </div>
              ) : shortsDeck.length === 0 ? (
                <div className="tp-empty">
                  <EmptyState
                    icon={PlayCircleIcon}
                    title="조건에 맞는 쇼츠 영상이 없습니다"
                    action={<Button variant="quiet" onClick={() => setSettingsOpen(true)}>출처 설정</Button>}
                  />
                </div>
              ) : (
                <TodayPickShorts
                  items={shortsDeck}
                  index={shortsIndex}
                  totalPoolCount={filteredShortVideos.length}
                  muted={prefs.shortsMuted}
                  volume={prefs.shortsVolume}
                  pausedByOverlay={hasInnerOverlay || !areaVisible}
                  onIndexChange={(nextIdx) => {
                    setShortsIndex(nextIdx);
                    const nextItem = shortsDeck[nextIdx];
                    if (nextItem) {
                      updatePrefs((curr) => ({ ...curr, recentKeys: appendRecentKeys(curr.recentKeys, [nextItem.key]) }));
                    }
                  }}
                  onMutedChange={(nextMuted) => updatePrefs((curr) => ({ ...curr, shortsMuted: nextMuted }))}
                  onVolumeChange={(nextVolume) =>
                    updatePrefs((curr) => ({
                      ...curr,
                      shortsVolume: Math.max(0, Math.min(1, nextVolume)),
                      shortsMuted: nextVolume <= 0 ? true : false,
                    }))
                  }
                  onToggleFavorite={(item) => void toggleVideoFavorite(item)}
                  onOpenViewer={openVideoViewer}
                  onExclude={excludeShortItem}
                  onReshuffle={reshuffleShorts}
                  onNeedMore={appendMoreShorts}
                />
              )
            )}
          </div>
        </>
      )}

      {mangaViewer && (
        <PageViewer
          title={mangaViewer.title}
          artist={mangaViewer.artist}
          pageUrls={mangaViewer.pageUrls}
          totalPages={mangaViewer.totalPages}
          initialPage={mangaViewer.initialPage}
          bookmark={{
            bookmarked: mangaViewer.bookmarked,
            disabled: bookmarkPending,
            onToggle: () => void toggleMangaBookmark(),
          }}
          onPageChange={(page) => {
            void gateway
              .saveRemoteReadingProgress({
                provider: mangaViewer.provider,
                providerWorkId: mangaViewer.providerWorkId,
                lastPage: page,
                pageCount: mangaViewer.totalPages,
                lastReadAt: new Date().toISOString(),
              })
              .catch(() => undefined);
          }}
          onClose={() => setMangaViewer(null)}
        />
      )}

      {assetViewerItem && (
        <AssetViewer
          items={[assetViewerItem]}
          activeId={assetViewerItem.id}
          onActiveIdChange={() => undefined}
          onClose={() => setAssetViewerItem(null)}
          onAssetOpened={(asset) => {
            void gateway.recordAssetOpened?.(asset.id, new Date().toISOString())?.catch?.(() => undefined);
          }}
          onToggleFavorite={(asset) => {
            const match = videoPool.find((v) => v.source === "assets" && v.asset.id === asset.id);
            if (match) void toggleVideoFavorite(match);
          }}
          privacyMode={privacyMode}
          totalCount={1}
          classifications={classifications}
          renderInfo={(asset) => (
            <AssetInfoPanel
              preview={false}
              assets={[asset]}
              classifications={classifications}
              privacyMode={privacyMode}
            />
          )}
        />
      )}

      {archiveViewerItem && (
        <ArchiveViewer
          items={[archiveViewerItem]}
          index={0}
          totalCount={1}
          privacyMode={privacyMode}
          onIndexChange={() => undefined}
          onClose={() => setArchiveViewerItem(null)}
          onToggleFavorite={(item) => {
            const match = videoPool.find((v) => v.source === "archive" && v.archiveItem.id === item.id);
            if (match) void toggleVideoFavorite(match);
          }}
          onOpenExternal={(item) => void archiveApi.openExternal(item.id)}
          onRevealItem={(item) => void archiveApi.revealItem(item.id)}
          onSavePlayback={(itemId, resumeMs, markOpened) => {
            void archiveApi.updateItemPlayback(itemId, resumeMs, markOpened).catch(() => undefined);
          }}
        />
      )}

      {settingsOpen && (
        <UiDialog open title="추천 출처 설정" onClose={() => setSettingsOpen(false)}>
          <div className="tp-settings">
            <div className="tp-settings__group">
              <div className="tp-settings__row">
                <p className="tp-settings__heading">에셋 영상 폴더</p>
                <Button
                  variant="quiet"
                  size="sm"
                  onClick={resetAssetFoldersToDefault}
                  disabled={
                    prefs.assetClassificationIds === null &&
                    prefs.excludedArchiveRootIds.length === 0 &&
                    defaultAssetClassificationIds(classifications).length > 0
                  }
                >
                  기본값
                </Button>
              </div>
              <div className="tp-settings__list">
                {nonRootClassifications.map(({ entry, parentName }) => (
                  <label className="tp-settings__check" key={entry.id}>
                    <input
                      type="checkbox"
                      checked={enabledAssetClassIds.includes(entry.id)}
                      onChange={() => toggleAssetClass(entry.id)}
                    />
                    <span>{entry.name}</span>
                    {parentName && <span className="tp-settings__check-sub">{parentName}</span>}
                  </label>
                ))}
              </div>
            </div>

            {archiveRoots.length > 0 && (
              <div className="tp-settings__group">
                <p className="tp-settings__heading">서고 루트</p>
                <div className="tp-settings__list">
                  {archiveRoots.map((archiveRoot) => (
                    <label className="tp-settings__check" key={archiveRoot.id}>
                      <input
                        type="checkbox"
                        checked={enabledArchiveRootSet.has(archiveRoot.id)}
                        onChange={() => toggleArchiveRoot(archiveRoot.id)}
                      />
                      <span>{archiveRoot.name}</span>
                    </label>
                  ))}
                </div>
              </div>
            )}

            <div className="tp-settings__group">
              <div className="tp-settings__row">
                <span>영구 제외된 항목: {prefs.excludedKeys.length}개</span>
                {prefs.excludedKeys.length > 0 && (
                  <Button
                    variant="quiet"
                    size="sm"
                    onClick={() => updatePrefs((curr) => ({ ...curr, excludedKeys: [] }))}
                  >
                    제외 초기화
                  </Button>
                )}
              </div>
            </div>
          </div>
        </UiDialog>
      )}
    </div>
  );
}
