import {
  ArchiveBoxIcon,
  ArrowDownTrayIcon,
  ArrowPathIcon,
  CheckIcon,
  ExclamationTriangleIcon,
  EyeSlashIcon,
  FolderIcon,
  FolderOpenIcon,
  FolderPlusIcon,
  HeartIcon as HeartOutlineIcon,
  MagnifyingGlassIcon,
  PlusIcon,
  TagIcon,
  TrashIcon,
  XMarkIcon,
} from "@heroicons/react/24/outline";
import { HeartIcon as HeartSolidIcon } from "@heroicons/react/24/solid";
import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type FormEvent,
  type MouseEvent,
} from "react";
import { ViewToolbar } from "../layout/ViewToolbar";
import { commandErrorMessage } from "../library/errorMessage";
import { useMediaViewChanged } from "../library/mediaViewChanged";
import { usePrivacy } from "../privacy/PrivacyContext";
import { AreaRequested } from "../shared/motion/AreaSwitch";
import { useBackHandler } from "../shared/navigation/BackNavigation";
import { ActiveFilterChip } from "../shared/ui/ActiveFilterChip";
import { Button } from "../shared/ui/Button";
import { ContextMenu, type ContextMenuItem } from "../shared/ui/ContextMenu";
import { Dialog } from "../shared/ui/Dialog";
import { EmptyState } from "../shared/ui/EmptyState";
import { SectionLabel } from "../shared/ui/SectionLabel";
import { SegmentedControl } from "../shared/ui/SegmentedControl";
import { Switch } from "../shared/ui/Switch";
import { Field, TextInput } from "../shared/ui/TextInput";
import { Toast } from "../shared/ui/Toast";
import { ViewOptionsMenu } from "../shared/ui/ViewOptionsMenu";
import { ViewOptionsSection } from "../shared/ui/ViewOptionsSection";
import { tauriArchiveApi, type ArchiveApi } from "./api";
import { ArchiveSidebar, type ArchiveLocation } from "./ArchiveSidebar";
import { ArchiveThumb } from "./ArchiveThumb";
import { ArchiveViewer } from "./ArchiveViewer";
import { breadcrumbSegments, formatBytes, formatDurationMs } from "./format";
import type {
  ArchiveFolder,
  ArchiveItem,
  ArchiveListing,
  ArchiveMediaFilter,
  ArchiveQuery,
  ArchiveRoot,
  ArchiveSortDirection,
  ArchiveSortKey,
  ArchiveTagCount,
} from "./types";
import "./archive.css";

const PAGE_SIZE = 60;
const AUTO_SCAN_STALE_SECS = 300;
const ARCHIVE_VIEW_PREFS_KEY = "lakomics.archive.viewPrefs.v1";

type ArchiveLayoutMode = "masonry" | "grid";

type ArchiveViewPrefs = {
  layout: ArchiveLayoutMode;
  perRow: number;
  showCaptions: boolean;
};

function loadArchiveViewPrefs(): ArchiveViewPrefs {
  try {
    const raw = JSON.parse(localStorage.getItem(ARCHIVE_VIEW_PREFS_KEY) ?? "{}") as Partial<ArchiveViewPrefs>;
    return {
      layout: raw.layout === "grid" ? "grid" : "masonry",
      perRow: typeof raw.perRow === "number" && raw.perRow >= 2 && raw.perRow <= 8 ? Math.round(raw.perRow) : 5,
      showCaptions: Boolean(raw.showCaptions),
    };
  } catch {
    return { layout: "masonry", perRow: 5, showCaptions: false };
  }
}

function saveArchiveViewPrefs(prefs: ArchiveViewPrefs) {
  try {
    localStorage.setItem(ARCHIVE_VIEW_PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage errors
  }
}

const EMPTY_LISTING: ArchiveListing = {
  folders: [],
  items: [],
  totalItems: 0,
  rootAccessible: true,
};

type Props = {
  api?: ArchiveApi;
  privacyMode?: boolean;
  onAssetsImported?: () => void;
};

type TagEditTarget =
  | { kind: "items"; itemIds: string[]; initialTags: string[]; title: string }
  | { kind: "folder"; folder: ArchiveFolder; initialTags: string[]; title: string };

type TrashTarget = {
  itemIds: string[];
  folderIds: string[];
  summary: string;
};

const MEDIA_OPTIONS: { value: ArchiveMediaFilter; label: string }[] = [
  { value: "all", label: "전체" },
  { value: "image", label: "이미지" },
  { value: "video", label: "영상" },
];

const SORT_OPTIONS: { value: ArchiveSortKey; label: string }[] = [
  { value: "name", label: "이름" },
  { value: "mtime", label: "수정일" },
  { value: "size", label: "용량" },
  { value: "duration", label: "길이" },
];

const DIRECTION_OPTIONS: { value: ArchiveSortDirection; label: string }[] = [
  { value: "asc", label: "오름차순" },
  { value: "desc", label: "내림차순" },
];

const SCOPE_OPTIONS: { value: "direct" | "recursive"; label: string }[] = [
  { value: "direct", label: "현재 폴더" },
  { value: "recursive", label: "하위 포함" },
];

const LAYOUT_OPTIONS: { value: ArchiveLayoutMode; label: string }[] = [
  { value: "masonry", label: "비율 맞춤" },
  { value: "grid", label: "격자" },
];

export function ArchiveBrowser({ api = tauriArchiveApi, privacyMode = false, onAssetsImported }: Props) {
  const privacy = usePrivacy();
  const effectivePrivacy = privacyMode || privacy.privacyMode;

  const [roots, setRoots] = useState<ArchiveRoot[]>([]);
  const [rootsLoaded, setRootsLoaded] = useState(false);
  const [foldersByRoot, setFoldersByRoot] = useState<Record<string, ArchiveFolder[]>>({});
  const [tags, setTags] = useState<ArchiveTagCount[]>([]);
  const [location, setLocation] = useState<ArchiveLocation>({ scope: "favorites" });
  const [listing, setListing] = useState<ArchiveListing>(EMPTY_LISTING);
  const [listedQuery, setListedQuery] = useState<ArchiveQuery | null>(null);
  const [listingError, setListingError] = useState<string | null>(null);
  const [loadingListing, setLoadingListing] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [scanningRootId, setScanningRootId] = useState<string | null>(null);

  const [viewPrefs, setViewPrefs] = useState<ArchiveViewPrefs>(loadArchiveViewPrefs);
  const [searchDraft, setSearchDraft] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [mediaKind, setMediaKind] = useState<ArchiveMediaFilter>("all");
  const [sort, setSort] = useState<ArchiveSortKey>("name");
  const [direction, setDirection] = useState<ArchiveSortDirection>("asc");
  const [recursive, setRecursive] = useState(false);

  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [viewerIndex, setViewerIndex] = useState<number | null>(null);
  const [renameTarget, setRenameTarget] = useState<ArchiveRoot | null>(null);
  const [renameDraft, setRenameDraft] = useState("");
  const [removeTarget, setRemoveTarget] = useState<ArchiveRoot | null>(null);
  const [tagTarget, setTagTarget] = useState<TagEditTarget | null>(null);
  const [trashTarget, setTrashTarget] = useState<TrashTarget | null>(null);
  const [busyAction, setBusyAction] = useState(false);
  const [toast, setToast] = useState<{ tone: "status" | "error"; message: string } | null>(null);

  const areaActive = useContext(AreaRequested);
  const requestSeq = useRef(0);
  const autoScannedRef = useRef<Set<string>>(new Set());
  const probedVideoIdsRef = useRef<Set<string>>(new Set());
  const contentRef = useRef<HTMLDivElement | null>(null);
  const loadMoreRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const locationHistoryRef = useRef<ArchiveLocation[]>([]);

  const updateViewPrefs = useCallback((patch: Partial<ArchiveViewPrefs>) => {
    setViewPrefs((prev) => {
      const next = { ...prev, ...patch };
      saveArchiveViewPrefs(next);
      return next;
    });
  }, []);

  const sameLocation = (a: ArchiveLocation, b: ArchiveLocation): boolean => {
    if (a.scope !== b.scope) return false;
    if (a.scope === "folder" && b.scope === "folder") {
      return a.rootId === b.rootId && a.folderRelPath === b.folderRelPath;
    }
    if (a.scope === "tag" && b.scope === "tag") {
      return a.tag === b.tag;
    }
    return true;
  };

  const navigateLocation = useCallback((next: ArchiveLocation) => {
    setLocation((prev) => {
      if (sameLocation(prev, next)) return prev;
      const hist = locationHistoryRef.current;
      hist.push(prev);
      if (hist.length > 50) hist.shift();
      return next;
    });
  }, []);

  // Mouse button 4 & Escape via shared BackNavigation chain (gated on active tab since 서고 is retained)
  useBackHandler(
    () => {
      if (selectedIds.size > 0) {
        setSelectedIds(new Set());
        return true;
      }
      const prev = locationHistoryRef.current.pop();
      if (prev) {
        setLocation(prev);
        return true;
      }
      if (location.scope === "folder" && location.folderRelPath !== "") {
        const lastSlash = location.folderRelPath.lastIndexOf("/");
        setLocation({
          scope: "folder",
          rootId: location.rootId,
          folderRelPath: lastSlash >= 0 ? location.folderRelPath.slice(0, lastSlash) : "",
        });
        return true;
      }
      return false;
    },
    30,
    areaActive && viewerIndex === null,
  );

  // Prioritize the active folder/filter's thumbnails in the native media queue immediately.
  const mediaQueueScope = useMemo(
    () => JSON.stringify({ location, recursive, mediaKind, searchQuery }),
    [location, recursive, mediaKind, searchQuery],
  );
  useMediaViewChanged(mediaQueueScope, areaActive);

  // Debounce search input gently
  useEffect(() => {
    const timer = window.setTimeout(() => setSearchQuery(searchDraft.trim()), 180);
    return () => window.clearTimeout(timer);
  }, [searchDraft]);

  const showToast = useCallback((message: string, tone: "status" | "error" = "status") => {
    setToast({ message, tone });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const timer = window.setTimeout(() => setToast(null), 4000);
    return () => window.clearTimeout(timer);
  }, [toast]);

  const loadRootTree = useCallback(
    async (rootId: string) => {
      try {
        const list = await api.listRootFolders(rootId);
        setFoldersByRoot((prev) => ({ ...prev, [rootId]: list }));
      } catch {
        // Keep previous tree snapshot on transient failure.
      }
    },
    [api],
  );

  const loadTags = useCallback(async () => {
    try {
      const next = await api.listTags();
      setTags(next);
    } catch {
      // Non-fatal
    }
  }, [api]);

  const refreshRoots = useCallback(
    async (selectFirstIfUnset = false) => {
      try {
        const nextRoots = await api.listRoots();
        setRoots(nextRoots);
        setRootsLoaded(true);
        if (selectFirstIfUnset && nextRoots.length > 0) {
          setLocation((prev) =>
            prev.scope === "favorites"
              ? { scope: "folder", rootId: nextRoots[0].id, folderRelPath: "" }
              : prev,
          );
        }
        await Promise.all(nextRoots.map((r) => loadRootTree(r.id)));
        await loadTags();
        return nextRoots;
      } catch (err) {
        setRootsLoaded(true);
        showToast(commandErrorMessage(err, "서고 목록을 불러오지 못했습니다."), "error");
        return [] as ArchiveRoot[];
      }
    },
    [api, loadRootTree, loadTags, showToast],
  );

  const query = useMemo<ArchiveQuery>(() => ({
    scope: location.scope,
    rootId: location.scope === "folder" ? location.rootId : null,
    folderRelPath: location.scope === "folder" ? location.folderRelPath : null,
    recursive: location.scope === "folder" ? recursive : false,
    mediaKind,
    search: searchQuery || null,
    tag: location.scope === "tag" ? location.tag : null,
    sort: location.scope === "recent" ? "recent" : sort,
    direction: location.scope === "recent" ? "desc" : direction,
    limit: PAGE_SIZE,
  }), [location, recursive, mediaKind, searchQuery, sort, direction]);
  const activeQuery = useRef(query);
  useLayoutEffect(() => { activeQuery.current = query; }, [query]);
  const listingCurrent = listedQuery === query;

  const fetchListing = useCallback(
    async (offset = 0, append = false) => {
      // A delayed scan or mutation refreshes the folder now on screen. A page only belongs to its original query.
      const requested = activeQuery.current;
      if (append && requested !== query) return;
      const seq = ++requestSeq.current;
      if (append) setLoadingMore(true);
      else setLoadingListing(true);
      try {
        const result = await api.queryListing({ ...requested, offset });
        if (seq !== requestSeq.current || activeQuery.current !== requested) return;
        setListingError(null);
        setListedQuery(requested);
        // A refresh can return just page one or remove an unfavorited item.
        if (!append) setSelectedIds((previous) => {
          if (!previous.size) return previous;
          const retained = new Set(result.items.filter((item) => previous.has(item.id)).map((item) => item.id));
          return retained.size === previous.size ? previous : retained;
        });
        setListing((prev) =>
          append
            ? {
                ...result,
                folders: prev.folders,
                items: [...prev.items, ...result.items],
              }
            : result,
        );
      } catch (err) {
        if (seq === requestSeq.current && activeQuery.current === requested) {
          const message = commandErrorMessage(err, "항목을 불러오지 못했습니다.");
          if (append) showToast(message, "error");
          else {
            setListingError(message);
            setSelectedIds(new Set());
            setViewerIndex(null);
          }
        }
      } finally {
        if (seq === requestSeq.current) {
          setLoadingListing(false);
          setLoadingMore(false);
        }
      }
    },
    [api, query, showToast],
  );

  // Backfill missing video durations in the background so thumbnails show `▶ 05:20` instead of `▶ MP4`
  // without slowing down initial listing or thumbnail rendering.
  const applyProbedVideoMeta = useCallback(
    (entries: { id: string; width: number | null; height: number | null; durationMs: number | null }[]) => {
      if (entries.length === 0) return;
      const byId = new Map(entries.map((entry) => [entry.id, entry]));
      setListing((prev) => {
        let changed = false;
        const nextItems = prev.items.map((item) => {
          const probe = byId.get(item.id);
          if (!probe) return item;
          const nextDuration = probe.durationMs && probe.durationMs > 0 ? probe.durationMs : item.durationMs;
          const nextWidth = probe.width ?? item.width;
          const nextHeight = probe.height ?? item.height;
          if (
            nextDuration === item.durationMs &&
            nextWidth === item.width &&
            nextHeight === item.height
          ) {
            return item;
          }
          changed = true;
          return { ...item, durationMs: nextDuration, width: nextWidth, height: nextHeight };
        });
        return changed ? { ...prev, items: nextItems } : prev;
      });
    },
    [],
  );

  useEffect(() => {
    const probeFn = api.probeVideoItems;
    if (!probeFn) return;
    const pendingIds = listing.items
      .filter(
        (item) =>
          item.mediaKind === "video" &&
          (!item.durationMs || item.durationMs <= 0) &&
          !probedVideoIdsRef.current.has(item.id),
      )
      .map((item) => item.id);
    if (pendingIds.length === 0) return;

    for (const id of pendingIds) {
      probedVideoIdsRef.current.add(id);
    }

    let cancelled = false;
    let startedIndex = 0;
    const CHUNK_SIZE = 16;

    void (async () => {
      for (let i = 0; i < pendingIds.length; i += CHUNK_SIZE) {
        if (cancelled) break;
        const chunk = pendingIds.slice(i, i + CHUNK_SIZE);
        startedIndex = i + chunk.length;
        try {
          const probed = await probeFn(chunk);
          if (!cancelled && probed.length > 0) {
            applyProbedVideoMeta(probed);
          }
        } catch {
          // Non-fatal: keep fallback badge until next open.
        }
      }
    })();

    return () => {
      cancelled = true;
      for (let i = startedIndex; i < pendingIds.length; i += 1) {
        probedVideoIdsRef.current.delete(pendingIds[i]);
      }
    };
  }, [api, listing.items, applyProbedVideoMeta]);

  const handleViewerVideoDurationKnown = useCallback(
    (itemId: string, durationMs: number, width: number | null, height: number | null) => {
      applyProbedVideoMeta([{ id: itemId, durationMs, width, height }]);
    },
    [applyProbedVideoMeta],
  );

  const scanRootAndRefresh = useCallback(
    async (rootId: string, silent = false) => {
      setScanningRootId(rootId);
      try {
        const report = await api.scanRoot(rootId);
        const changes = report.added + report.updated + report.relinked + report.removed;
        if (!silent || changes > 0 || !report.accessible) {
          const nextRoots = await api.listRoots();
          setRoots(nextRoots);
          await loadRootTree(rootId);
          await loadTags();
          await fetchListing(0, false);
        }
        if (!silent) {
          if (!report.accessible) {
            showToast("폴더에 접근할 수 없습니다. 드라이브 연결 상태를 확인해 주세요.", "error");
          } else {
            showToast(
              changes > 0
                ? `스캔 완료: 추가 ${report.added}, 변경 ${report.updated}, 이동 연결 ${report.relinked}, 제외 ${report.removed}`
                : `최신 상태입니다 (${report.scannedFiles.toLocaleString("ko-KR")}개 파일).`,
            );
          }
        }
      } catch (err) {
        if (!silent) {
          showToast(commandErrorMessage(err, "폴더 스캔에 실패했습니다."), "error");
        }
      } finally {
        setScanningRootId((curr) => (curr === rootId ? null : curr));
      }
    },
    [api, loadRootTree, loadTags, fetchListing, showToast],
  );

  // Initial load from SQLite immediately; defer gentle sequential stale-root checks so initial
  // thumbnails are never starved by parallel disk scans.
  useEffect(() => {
    let active = true;
    let timerId: number | undefined;
    void refreshRoots(true).then((loaded) => {
      if (!active || loaded.length === 0) return;
      const nowSecs = Math.floor(Date.now() / 1000);
      const staleRoots = loaded.filter((root) => {
        if (autoScannedRef.current.has(root.id)) return false;
        const scannedAt = root.lastScannedAt ? Number(root.lastScannedAt) : 0;
        return !Number.isFinite(scannedAt) || nowSecs - scannedAt >= AUTO_SCAN_STALE_SECS;
      });
      if (staleRoots.length === 0) return;
      timerId = window.setTimeout(() => {
        void (async () => {
          for (const root of staleRoots) {
            if (!active) return;
            autoScannedRef.current.add(root.id);
            await scanRootAndRefresh(root.id, true);
          }
        })();
      }, 1500);
    });
    return () => {
      active = false;
      if (timerId !== undefined) window.clearTimeout(timerId);
    };
  }, []);

  // Re-query when navigation/filter/sort changes
  useEffect(() => {
    if (!rootsLoaded) return;
    setListingError(null);
    setSelectedIds(new Set());
    setViewerIndex(null);
    if (roots.length === 0) {
      setListing(EMPTY_LISTING);
      return;
    }
    if (contentRef.current) contentRef.current.scrollTop = 0;
    void fetchListing(0, false);
  }, [rootsLoaded, roots.length, fetchListing]);

  // Automatic infinite scroll when nearing the bottom of the grid
  const hasMoreItems = listingCurrent && !listingError && listing.items.length < listing.totalItems;
  useEffect(() => {
    if (!hasMoreItems || loadingMore || loadingListing) return;
    const sentinel = loadMoreRef.current;
    const rootEl = contentRef.current;
    if (!sentinel || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          observer.disconnect();
          void fetchListing(listing.items.length, true);
        }
      },
      { root: rootEl, rootMargin: "400px 0px" },
    );
    observer.observe(sentinel);
    return () => observer.disconnect();
  }, [hasMoreItems, loadingMore, loadingListing, listing.items.length, fetchListing]);

  const activeRoot = useMemo(
    () => (location.scope === "folder" ? roots.find((r) => r.id === location.rootId) ?? null : null),
    [location, roots],
  );

  const handleAddRoot = useCallback(async () => {
    try {
      const picked = await api.pickDirectory();
      if (!picked) return;
      setScanningRootId("__adding__");
      const added = await api.addRoot(picked, null);
      autoScannedRef.current.add(added.id);
      await refreshRoots(false);
      navigateLocation({ scope: "folder", rootId: added.id, folderRelPath: "" });
      showToast(`‘${added.name}’ 폴더를 서고에 연결했습니다 (${added.itemCount.toLocaleString("ko-KR")}개).`);
    } catch (err) {
      showToast(commandErrorMessage(err, "폴더를 연결하지 못했습니다."), "error");
    } finally {
      setScanningRootId(null);
    }
  }, [api, navigateLocation, refreshRoots, showToast]);

  const handleRenameSubmit = async (event: FormEvent) => {
    event.preventDefault();
    if (!renameTarget || !renameDraft.trim()) return;
    setBusyAction(true);
    try {
      const updated = await api.renameRoot(renameTarget.id, renameDraft.trim());
      setRoots((prev) => prev.map((r) => (r.id === updated.id ? updated : r)));
      setRenameTarget(null);
      showToast(`폴더 이름을 ‘${updated.name}’(으)로 변경했습니다.`);
    } catch (err) {
      showToast(commandErrorMessage(err, "이름을 변경하지 못했습니다."), "error");
    } finally {
      setBusyAction(false);
    }
  };

  const handleConfirmRemoveRoot = async () => {
    if (!removeTarget) return;
    setBusyAction(true);
    try {
      await api.removeRoot(removeTarget.id);
      const nextRoots = await refreshRoots(false);
      if (location.scope === "folder" && location.rootId === removeTarget.id) {
        if (nextRoots.length > 0) {
          setLocation({ scope: "folder", rootId: nextRoots[0].id, folderRelPath: "" });
        } else {
          setLocation({ scope: "favorites" });
        }
      }
      showToast(`‘${removeTarget.name}’ 연결을 해제했습니다. 원본 파일은 그대로 유지됩니다.`);
      setRemoveTarget(null);
    } catch (err) {
      showToast(commandErrorMessage(err, "연결 해제에 실패했습니다."), "error");
    } finally {
      setBusyAction(false);
    }
  };

  const handleToggleItemFavorite = useCallback(
    async (item: ArchiveItem) => {
      const nextFav = !item.favorite;
      setListing((prev) => ({
        ...prev,
        items: prev.items.map((it) => (it.id === item.id ? { ...it, favorite: nextFav } : it)),
      }));
      try {
        await api.setItemsFavorite([item.id], nextFav);
        if (location.scope === "favorites" && !nextFav) {
          void fetchListing(0, false);
        }
      } catch (err) {
        showToast(commandErrorMessage(err, "즐겨찾기 변경에 실패했습니다."), "error");
        void fetchListing(0, false);
      }
    },
    [api, location.scope, fetchListing, showToast],
  );

  const handleBatchFavorite = async (favorite: boolean) => {
    const ids = Array.from(selectedIds);
    if (ids.length === 0) return;
    try {
      await api.setItemsFavorite(ids, favorite);
      await fetchListing(0, false);
      showToast(favorite ? `${ids.length}개 항목을 즐겨찾기에 추가했습니다.` : `${ids.length}개 즐겨찾기를 해제했습니다.`);
    } catch (err) {
      showToast(commandErrorMessage(err, "즐겨찾기 변경에 실패했습니다."), "error");
    }
  };

  const handleToggleFolderFavorite = async (folder: ArchiveFolder) => {
    const nextFav = !folder.favorite;
    setListing((prev) => ({
      ...prev,
      folders: prev.folders.map((f) => (f.id === folder.id ? { ...f, favorite: nextFav } : f)),
    }));
    try {
      await api.setFolderFavorite(folder.id, nextFav);
      await loadRootTree(folder.rootId);
      if (location.scope === "favorites" && !nextFav) {
        void fetchListing(0, false);
      }
    } catch (err) {
      showToast(commandErrorMessage(err, "폴더 즐겨찾기 변경에 실패했습니다."), "error");
      void fetchListing(0, false);
    }
  };

  const handleImportItems = async (itemIds: string[]) => {
    if (itemIds.length === 0) return;
    setBusyAction(true);
    try {
      const outcomes = await api.importToLibrary(itemIds);
      const imported = outcomes.filter((o) => o.status === "added").length;
      const duplicates = outcomes.filter((o) => o.status === "exact_duplicate").length;
      onAssetsImported?.();
      showToast(
        duplicates > 0
          ? `에셋 라이브러리로 ${imported}개 복사 완료 (이미 있는 항목 ${duplicates}개 건너뜀)`
          : `에셋 라이브러리로 ${imported}개 복사했습니다.`,
      );
      setSelectedIds(new Set());
    } catch (err) {
      showToast(commandErrorMessage(err, "에셋으로 복사하지 못했습니다."), "error");
    } finally {
      setBusyAction(false);
    }
  };

  const handleConfirmTrash = async () => {
    if (!trashTarget) return;
    setBusyAction(true);
    try {
      const res = await api.trashEntries(trashTarget.itemIds, trashTarget.folderIds);
      setTrashTarget(null);
      setSelectedIds(new Set());
      setViewerIndex(null);
      await refreshRoots(false);
      await fetchListing(0, false);
      if (res.failures.length > 0) {
        showToast(`일부 항목을 휴지통으로 보내지 못했습니다: ${res.failures[0]}`, "error");
      } else {
        const parts: string[] = [];
        if (res.trashedFolders > 0) parts.push(`폴더 ${res.trashedFolders}개`);
        if (res.trashedItems > 0) parts.push(`파일 ${res.trashedItems}개`);
        showToast(`${parts.join(", ")}를 OS 휴지통으로 이동했습니다.`);
      }
    } catch (err) {
      showToast(commandErrorMessage(err, "휴지통 이동에 실패했습니다."), "error");
    } finally {
      setBusyAction(false);
    }
  };

  const handleSavePlayback = useCallback(
    (itemId: string, resumeMs: number | null, markOpened: boolean) => {
      if (resumeMs !== null) {
        setListing((prev) => ({
          ...prev,
          items: prev.items.map((it) => (it.id === itemId ? { ...it, resumeMs } : it)),
        }));
      }
      void api.updateItemPlayback(itemId, resumeMs, markOpened).catch(() => {});
    },
    [api],
  );

  const handleOpenExternal = useCallback(
    async (item: ArchiveItem) => {
      try {
        await api.openExternal(item.id);
        void api.updateItemPlayback(item.id, null, true).catch(() => {});
      } catch (err) {
        showToast(commandErrorMessage(err, "외부 앱으로 열지 못했습니다."), "error");
      }
    },
    [api, showToast],
  );

  const handleRevealItem = useCallback(
    async (item: ArchiveItem) => {
      try {
        await api.revealItem(item.id);
      } catch (err) {
        showToast(commandErrorMessage(err, "탐색기에서 열지 못했습니다."), "error");
      }
    },
    [api, showToast],
  );

  const handleRevealFolder = useCallback(
    async (rootId: string, folderRelPath: string) => {
      try {
        await api.revealFolder(rootId, folderRelPath || null);
      } catch (err) {
        showToast(commandErrorMessage(err, "폴더를 열지 못했습니다."), "error");
      }
    },
    [api, showToast],
  );

  const toggleSelect = useCallback((id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const handleItemClick = (event: MouseEvent<HTMLButtonElement>, item: ArchiveItem, idx: number) => {
    if (event.ctrlKey || event.metaKey || selectedIds.size > 0) {
      event.preventDefault();
      toggleSelect(item.id);
      return;
    }
    setViewerIndex(idx);
  };

  const sidebarNode = useMemo(
    () => (
      <ArchiveSidebar
        roots={roots}
        foldersByRoot={foldersByRoot}
        tags={tags}
        location={location}
        scanningRootId={scanningRootId}
        onSelectLocation={navigateLocation}
        onScanRoot={(rootId) => void scanRootAndRefresh(rootId, false)}
        onRenameRoot={(root) => {
          setRenameTarget(root);
          setRenameDraft(root.name);
        }}
        onRemoveRoot={(root) => setRemoveTarget(root)}
        onRevealFolder={(rootId, rel) => void handleRevealFolder(rootId, rel)}
      />
    ),
    [roots, foldersByRoot, tags, location, scanningRootId, navigateLocation, scanRootAndRefresh, handleRevealFolder],
  );

  const crumbs = location.scope === "folder" ? breadcrumbSegments(location.folderRelPath) : [];
  const selectedArray = Array.from(selectedIds);
  const showFolderCards = listing.folders.length > 0 && !(location.scope === "folder" && recursive);

  const plainTitle =
    location.scope === "favorites"
      ? "즐겨찾기"
      : location.scope === "recent"
        ? "최근 본 항목"
        : location.scope === "tag"
          ? `#${location.tag}`
          : crumbs.length > 0
            ? crumbs[crumbs.length - 1].label
            : activeRoot?.name ?? "서고";

  const titleContent =
    location.scope === "folder" && activeRoot ? (
      <span className="archive-title-crumbs">
        <button
          type="button"
          className="archive-title-crumbs__btn"
          title={activeRoot.name}
          onClick={() =>
            navigateLocation({
              scope: "folder",
              rootId: location.rootId,
              folderRelPath: "",
            })
          }
        >
          {activeRoot.name}
        </button>
        {crumbs.map((seg) => (
          <span key={seg.relPath} className="archive-title-crumbs__item">
            <span className="archive-title-crumbs__sep" aria-hidden="true">
              ›
            </span>
            <button
              type="button"
              className="archive-title-crumbs__btn"
              title={seg.label}
              onClick={() =>
                navigateLocation({
                  scope: "folder",
                  rootId: location.rootId,
                  folderRelPath: seg.relPath,
                })
              }
            >
              {seg.label}
            </button>
          </span>
        ))}
      </span>
    ) : (
      plainTitle
    );

  const filterLabel = location.scope === "folder" && recursive ? "하위 포함" : "";

  const clearAllFilters = () => {
    setRecursive(false);
  };

  const viewMenu = (
    <ViewOptionsMenu
      layout={viewPrefs.layout}
      options={LAYOUT_OPTIONS}
      onLayoutChange={(layout) => updateViewPrefs({ layout })}
      perRow={viewPrefs.perRow}
      min={2}
      max={8}
      onPerRowChange={(perRow) => updateViewPrefs({ perRow })}
      leading={
        location.scope === "folder" ? (
          <ViewOptionsSection title="범위">
            <SegmentedControl
              label="범위"
              options={SCOPE_OPTIONS}
              value={recursive ? "recursive" : "direct"}
              onChange={(v) => setRecursive(v === "recursive")}
              fullWidth
            />
          </ViewOptionsSection>
        ) : undefined
      }
    >
      {location.scope !== "recent" && (
        <ViewOptionsSection title="정렬">
          <SegmentedControl
            label="정렬"
            options={SORT_OPTIONS}
            value={sort}
            onChange={setSort}
            fullWidth
          />
          <SegmentedControl
            label="순서"
            options={DIRECTION_OPTIONS}
            value={direction}
            onChange={setDirection}
            fullWidth
          />
        </ViewOptionsSection>
      )}
      <ViewOptionsSection title="표시">
        <Switch
          label="파일명 표시"
          checked={viewPrefs.showCaptions}
          onChange={(e) => updateViewPrefs({ showCaptions: e.target.checked })}
        />
        <Switch
          label="비공개 모드"
          checked={effectivePrivacy}
          onChange={(e) => privacy.setPrivacyMode(e.target.checked)}
        />
      </ViewOptionsSection>
      {location.scope === "folder" && activeRoot && (
        <ViewOptionsSection title="폴더">
          <div className="archive-menu-actions">
            <Button
              type="button"
              size="sm"
              variant="ghost"
              disabled={scanningRootId === activeRoot.id}
              onClick={() => void scanRootAndRefresh(activeRoot.id, false)}
            >
              <ArrowPathIcon className={scanningRootId === activeRoot.id ? "is-spinning" : undefined} aria-hidden="true" />
              <span>다시 스캔</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => void handleRevealFolder(activeRoot.id, location.folderRelPath)}
            >
              <FolderOpenIcon aria-hidden="true" />
              <span>탐색기 열기</span>
            </Button>
          </div>
        </ViewOptionsSection>
      )}
    </ViewOptionsMenu>
  );

  const gridStyle = { "--archive-columns": viewPrefs.perRow } as CSSProperties;

  return (
    <section className="archive-browser" aria-label="서고">
      <ViewToolbar
        title={plainTitle}
        titleContent={titleContent}
        sidebarArea="archive"
        ariaLabel="서고 도구"
        titleAccessory={
          <>
            {filterLabel && <ActiveFilterChip label={filterLabel} onClear={clearAllFilters} />}
          </>
        }
        trailingAction={
          <div className="asset-toolbar__controls archive-toolbar">
            <SegmentedControl
              className="asset-toolbar__media-switch"
              label="종류"
              options={MEDIA_OPTIONS}
              value={mediaKind}
              onChange={setMediaKind}
            />
            <div className={`archive-inline-search${searchDraft ? " has-query" : ""}`} role="search">
              <MagnifyingGlassIcon className="archive-inline-search__icon" aria-hidden="true" />
              <input
                ref={searchInputRef}
                type="search"
                className="archive-inline-search__input"
                aria-label="서고 내 검색어"
                placeholder="파일·폴더·태그 검색"
                value={searchDraft}
                onChange={(e) => setSearchDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    e.stopPropagation();
                    if (searchDraft) {
                      setSearchDraft("");
                      setSearchQuery("");
                    } else {
                      e.currentTarget.blur();
                    }
                  }
                }}
              />
              {searchDraft && (
                <button
                  type="button"
                  className="archive-inline-search__clear"
                  aria-label="검색어 지우기"
                  onClick={() => {
                    setSearchDraft("");
                    setSearchQuery("");
                    searchInputRef.current?.focus();
                  }}
                >
                  <XMarkIcon aria-hidden="true" />
                </button>
              )}
            </div>
            {viewMenu}
          </div>
        }
        chrome={{
          navigation: sidebarNode,
          actions: (
            <Button
              type="button"
              size="icon"
              variant="ghost"
              aria-label="서고 폴더 추가"
              title="서고 폴더 추가"
              aria-description="외부 폴더를 서고에 연결"
              onClick={() => void handleAddRoot()}
            >
              <PlusIcon aria-hidden="true" />
            </Button>
          ),
          search: {
            scope: "서고",
            label: "서고 내 파일·폴더 검색",
            query: searchQuery,
            inline: true,
            onApply: (q: string) => {
              setSearchDraft(q);
              setSearchQuery(q.trim());
              searchInputRef.current?.focus();
            },
          },
        }}
      />

      {listingCurrent && !listingError && !listing.rootAccessible && location.scope === "folder" && (
        <div className="archive-offline-banner" role="status">
          <ExclamationTriangleIcon aria-hidden="true" />
          <span>
            현재 이 폴더({activeRoot?.rootPath})에 접근할 수 없습니다. 기존 목록·태그·즐겨찾기는 그대로 유지됩니다.
          </span>
        </div>
      )}

      {listingCurrent && selectedArray.length > 0 && (
        <div className="archive-selection-bar" role="region" aria-label="선택된 항목 작업">
          <div className="archive-selection-bar__group">
            <strong className="archive-selection-bar__count">{selectedArray.length}개 선택됨</strong>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => setSelectedIds(new Set(listing.items.map((it) => it.id)))}
            >
              {hasMoreItems ? `불러온 ${listing.items.length.toLocaleString("ko-KR")}개 선택` : "모두 선택"}
            </Button>
            <Button type="button" size="sm" variant="ghost" onClick={() => setSelectedIds(new Set())}>
              해제
            </Button>
          </div>
          <div className="archive-selection-bar__group">
            <Button type="button" size="sm" variant="ghost" onClick={() => void handleBatchFavorite(true)}>
              <HeartOutlineIcon aria-hidden="true" />
              <span>즐겨찾기</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => {
                const first = listing.items.find((it) => selectedIds.has(it.id));
                setTagTarget({
                  kind: "items",
                  itemIds: selectedArray,
                  initialTags: selectedArray.length === 1 && first ? first.tags : [],
                  title: `${selectedArray.length}개 항목 태그 편집`,
                });
              }}
            >
              <TagIcon aria-hidden="true" />
              <span>태그</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              disabled={busyAction}
              onClick={() => void handleImportItems(selectedArray)}
            >
              <ArrowDownTrayIcon aria-hidden="true" />
              <span>에셋으로 복사</span>
            </Button>
            <Button
              type="button"
              size="sm"
              variant="danger"
              disabled={busyAction}
              onClick={() =>
                setTrashTarget({
                  itemIds: selectedArray,
                  folderIds: [],
                  summary: `선택한 파일 ${selectedArray.length}개`,
                })
              }
            >
              <TrashIcon aria-hidden="true" />
              <span>휴지통</span>
            </Button>
          </div>
        </div>
      )}

      {listingError && roots.length > 0 ? (
        <div className="archive-content">
          <EmptyState role="alert" icon={ExclamationTriangleIcon} title={listingError}
            action={<Button disabled={loadingListing} onClick={() => void fetchListing()}>다시 시도</Button>} />
        </div>
      ) : rootsLoaded && roots.length === 0 ? (
        <div className="archive-content">
          <EmptyState
            icon={ArchiveBoxIcon}
            title="연결된 서고 폴더가 없습니다"
            hint="외부 드라이브의 대용량 영상이나 이미지 폴더를 원본 그대로 로컬에서 탐색하세요. 에셋 라이브러리나 서버에는 올라가지 않습니다."
            action={
              <Button type="button" variant="primary" onClick={() => void handleAddRoot()}>
                <FolderPlusIcon aria-hidden="true" />
                <span>폴더 연결하기</span>
              </Button>
            }
          />
        </div>
      ) : (
        <div
          ref={contentRef}
          className="archive-content"
          inert={!listingCurrent || undefined}
          aria-busy={loadingListing}
        >
          {showFolderCards && (
            <section className="archive-section" aria-label="하위 폴더">
              <SectionLabel title="폴더" count={listing.folders.length} as="h2" />
              <div className="archive-folder-grid" style={gridStyle}>
                {listing.folders.map((folder) => {
                  const folderMenu: ContextMenuItem[] = [
                    {
                      id: "open",
                      label: "폴더 열기",
                      onSelect: () =>
                        navigateLocation({
                          scope: "folder",
                          rootId: folder.rootId,
                          folderRelPath: folder.relPath,
                        }),
                    },
                    {
                      id: "fav",
                      label: folder.favorite ? "즐겨찾기 해제" : "즐겨찾기 추가",
                      onSelect: () => void handleToggleFolderFavorite(folder),
                    },
                    {
                      id: "tag",
                      label: "태그 편집",
                      onSelect: () =>
                        setTagTarget({
                          kind: "folder",
                          folder,
                          initialTags: folder.tags,
                          title: `‘${folder.name}’ 폴더 태그`,
                        }),
                    },
                    {
                      id: "reveal",
                      label: "탐색기에서 열기",
                      onSelect: () => void handleRevealFolder(folder.rootId, folder.relPath),
                    },
                    {
                      id: "trash",
                      label: "OS 휴지통으로",
                      destructive: true,
                      separatorBefore: true,
                      onSelect: () =>
                        setTrashTarget({
                          itemIds: [],
                          folderIds: [folder.id],
                          summary: `‘${folder.name}’ 폴더와 하위 파일 ${folder.recursiveItemCount}개`,
                        }),
                    },
                  ];
                  return (
                    <ContextMenu key={folder.id} items={folderMenu}>
                      <article className="archive-folder-tile">
                        <div className="archive-folder-tile__frame ui-reticle">
                          <button
                            type="button"
                            className="archive-folder-tile__cover"
                            aria-label={`${folder.name} 폴더 열기`}
                            onClick={() =>
                              navigateLocation({
                                scope: "folder",
                                rootId: folder.rootId,
                                folderRelPath: folder.relPath,
                              })
                            }
                          >
                            {effectivePrivacy ? (
                              <EyeSlashIcon className="archive-placeholder-icon" aria-hidden="true" />
                            ) : folder.coverItemId ? (
                              <ArchiveThumb itemId={folder.coverItemId} alt="" />
                            ) : (
                              <FolderIcon className="archive-placeholder-icon" aria-hidden="true" />
                            )}
                          </button>
                          <button
                            type="button"
                            className="archive-tile__heart"
                            aria-label={`${folder.name} 즐겨찾기`}
                            aria-pressed={folder.favorite}
                            onClick={(e) => {
                              e.stopPropagation();
                              void handleToggleFolderFavorite(folder);
                            }}
                          >
                            {folder.favorite ? (
                              <HeartSolidIcon className="archive-heart-filled" aria-hidden="true" />
                            ) : (
                              <HeartOutlineIcon aria-hidden="true" />
                            )}
                          </button>
                        </div>
                        <div className="archive-folder-tile__caption">
                          <button
                            type="button"
                            className="archive-folder-tile__name"
                            aria-description={folder.relPath}
                            onClick={() =>
                              navigateLocation({
                                scope: "folder",
                                rootId: folder.rootId,
                                folderRelPath: folder.relPath,
                              })
                            }
                          >
                            {folder.name}
                          </button>
                          <span className="archive-folder-tile__meta">
                            {folder.recursiveItemCount.toLocaleString("ko-KR")}
                            {folder.totalBytes > 0 ? ` · ${formatBytes(folder.totalBytes)}` : ""}
                          </span>
                        </div>
                      </article>
                    </ContextMenu>
                  );
                })}
              </div>
            </section>
          )}

          {listing.items.length > 0 ? (
            <section className="archive-section" aria-label="미디어 항목">
              {showFolderCards && <SectionLabel title="파일" count={listing.totalItems} as="h2" />}
              <div
                className={viewPrefs.layout === "masonry" ? "archive-masonry" : "archive-grid"}
                style={gridStyle}
              >
                {listing.items.map((item, idx) => {
                  const selected = selectedIds.has(item.id);
                  const resumeRatio =
                    item.mediaKind === "video" && item.durationMs && item.durationMs > 0 && item.resumeMs > 0
                      ? Math.min(100, Math.round((item.resumeMs / item.durationMs) * 100))
                      : 0;
                  const ratio =
                    viewPrefs.layout === "masonry" && item.width && item.height
                      ? Math.max(0.58, Math.min(2.0, item.width / item.height))
                      : item.mediaKind === "video"
                        ? 16 / 10
                        : 4 / 5;

                  const itemMenu: ContextMenuItem[] = [
                    { id: "open", label: "열기", onSelect: () => setViewerIndex(idx) },
                    {
                      id: "external",
                      label: "외부 플레이어로 열기",
                      onSelect: () => void handleOpenExternal(item),
                    },
                    {
                      id: "fav",
                      label: item.favorite ? "즐겨찾기 해제" : "즐겨찾기 추가",
                      separatorBefore: true,
                      onSelect: () => void handleToggleItemFavorite(item),
                    },
                    {
                      id: "tag",
                      label: "태그 편집",
                      onSelect: () =>
                        setTagTarget({
                          kind: "items",
                          itemIds: [item.id],
                          initialTags: item.tags,
                          title: `‘${item.fileName}’ 태그 편집`,
                        }),
                    },
                    {
                      id: "select",
                      label: selected ? "선택 해제" : "선택",
                      onSelect: () => toggleSelect(item.id),
                    },
                    {
                      id: "import",
                      label: "에셋 라이브러리로 복사",
                      separatorBefore: true,
                      onSelect: () => void handleImportItems([item.id]),
                    },
                    {
                      id: "reveal",
                      label: "탐색기에서 보기",
                      onSelect: () => void handleRevealItem(item),
                    },
                    {
                      id: "trash",
                      label: "OS 휴지통으로",
                      destructive: true,
                      separatorBefore: true,
                      onSelect: () =>
                        setTrashTarget({
                          itemIds: [item.id],
                          folderIds: [],
                          summary: `‘${item.fileName}’`,
                        }),
                    },
                  ];

                  return (
                    <ContextMenu key={item.id} items={itemMenu}>
                      <article className={`archive-tile${selected ? " is-selected" : ""}`}>
                        <div className="archive-tile__frame ui-reticle" data-selected={selected ? "true" : undefined} style={{ aspectRatio: `${ratio}` }}>
                          <button
                            type="button"
                            className="archive-tile__media"
                            aria-label={`${item.fileName} 열기`}
                            aria-description={`${formatBytes(item.byteSize)}${item.durationMs ? ` · ${formatDurationMs(item.durationMs)}` : ""}`}
                            onClick={(e) => handleItemClick(e, item, idx)}
                          >
                            {effectivePrivacy ? (
                              <EyeSlashIcon className="archive-placeholder-icon" aria-hidden="true" />
                            ) : (
                              <ArchiveThumb itemId={item.id} alt={item.fileName} />
                            )}
                          </button>

                          {selected && (
                            <span className="archive-tile__check" aria-hidden="true">
                              <CheckIcon />
                            </span>
                          )}

                          <button
                            type="button"
                            className="archive-tile__heart"
                            aria-label={`${item.fileName} 즐겨찾기`}
                            aria-pressed={item.favorite}
                            onClick={(e) => {
                              e.stopPropagation();
                              void handleToggleItemFavorite(item);
                            }}
                          >
                            {item.favorite ? (
                              <HeartSolidIcon className="archive-heart-filled" aria-hidden="true" />
                            ) : (
                              <HeartOutlineIcon aria-hidden="true" />
                            )}
                          </button>

                          {item.mediaKind === "video" && (
                            <div className="archive-tile__badges" aria-hidden="true">
                              <span className="archive-duration-badge">
                                ▶ {item.durationMs ? formatDurationMs(item.durationMs) : item.extension.toUpperCase()}
                              </span>
                            </div>
                          )}

                          {resumeRatio > 0 && (
                            <div className="archive-tile__progress" aria-hidden="true">
                              <div className="archive-tile__progress-fill" style={{ width: `${resumeRatio}%` }} />
                            </div>
                          )}
                        </div>

                        {viewPrefs.showCaptions && (
                          <span className="archive-tile__caption" aria-hidden="true">
                            {item.fileName}
                          </span>
                        )}
                      </article>
                    </ContextMenu>
                  );
                })}
              </div>

              {hasMoreItems && (
                <div ref={loadMoreRef} className="archive-load-more">
                  <Button
                    type="button"
                    variant="ghost"
                    disabled={loadingMore}
                    onClick={() => void fetchListing(listing.items.length, true)}
                  >
                    {loadingMore
                      ? "불러오는 중…"
                      : `더 보기 (${listing.items.length.toLocaleString("ko-KR")} / ${listing.totalItems.toLocaleString("ko-KR")})`}
                  </Button>
                </div>
              )}
            </section>
          ) : (
            !showFolderCards &&
            listingCurrent && !loadingListing && (
              <EmptyState
                icon={searchQuery ? MagnifyingGlassIcon : FolderIcon}
                title={searchQuery ? "검색 결과 없음" : "표시할 항목이 없습니다"}
                hint={
                  searchQuery
                    ? "검색어나 필터를 바꿔 보세요."
                    : location.scope === "favorites"
                      ? "항목이나 폴더의 하트를 누르면 이곳에 모아 볼 수 있습니다."
                      : location.scope === "recent"
                        ? "뷰어나 외부 플레이어로 연 항목이 이곳에 기록됩니다."
                        : "이 폴더에는 지원하는 이미지·영상 파일이 없습니다."
                }
              />
            )
          )}
        </div>
      )}

      {listingCurrent && viewerIndex !== null && listing.items[viewerIndex] && (
        <ArchiveViewer
          items={listing.items}
          index={viewerIndex}
          totalCount={listing.totalItems}
          privacyMode={effectivePrivacy}
          onIndexChange={setViewerIndex}
          onClose={() => setViewerIndex(null)}
          onToggleFavorite={(item) => void handleToggleItemFavorite(item)}
          onEditTags={(item) =>
            setTagTarget({
              kind: "items",
              itemIds: [item.id],
              initialTags: item.tags,
              title: `‘${item.fileName}’ 태그 편집`,
            })
          }
          onImportToLibrary={(item) => void handleImportItems([item.id])}
          onOpenExternal={(item) => void handleOpenExternal(item)}
          onRevealItem={(item) => void handleRevealItem(item)}
          onRequestTrash={(item) =>
            setTrashTarget({
              itemIds: [item.id],
              folderIds: [],
              summary: `‘${item.fileName}’`,
            })
          }
          onSavePlayback={handleSavePlayback}
          onVideoDurationKnown={handleViewerVideoDurationKnown}
          onNearEnd={
            hasMoreItems && !loadingMore && !loadingListing
              ? () => void fetchListing(listing.items.length, true)
              : undefined
          }
        />
      )}

      <Dialog
        open={renameTarget !== null}
        title="서고 폴더 이름 변경"
        onClose={() => setRenameTarget(null)}
      >
        <form className="archive-dialog-body" onSubmit={(e) => void handleRenameSubmit(e)}>
          <Field label="표시 이름 (디스크의 실제 폴더 이름은 바뀌지 않습니다)">
            <TextInput
              value={renameDraft}
              onChange={(e) => setRenameDraft(e.target.value)}
              autoFocus
            />
          </Field>
          <div className="archive-dialog-actions">
            <Button type="button" variant="ghost" onClick={() => setRenameTarget(null)}>
              취소
            </Button>
            <Button type="submit" variant="primary" disabled={busyAction || !renameDraft.trim()}>
              저장
            </Button>
          </div>
        </form>
      </Dialog>

      <Dialog
        open={removeTarget !== null}
        title="서고에서 폴더 연결 해제"
        onClose={() => setRemoveTarget(null)}
      >
        <div className="archive-dialog-body">
          <p>
            <strong>{removeTarget?.name}</strong> ({removeTarget?.rootPath})의 연결을 해제할까요?
          </p>
          <p className="archive-dialog-hint">
            디스크의 원본 파일은 삭제되지 않으며, 이 폴더의 서고 인덱스·태그·이어보기 기록만 지워집니다.
          </p>
          <div className="archive-dialog-actions">
            <Button type="button" variant="ghost" onClick={() => setRemoveTarget(null)}>
              취소
            </Button>
            <Button type="button" variant="danger" disabled={busyAction} onClick={() => void handleConfirmRemoveRoot()}>
              연결 해제
            </Button>
          </div>
        </div>
      </Dialog>

      <Dialog
        open={trashTarget !== null}
        title="OS 휴지통으로"
        onClose={() => setTrashTarget(null)}
      >
        <div className="archive-dialog-body">
          <p>
            <strong>{trashTarget?.summary}</strong>을(를) OS 휴지통으로 이동할까요?
          </p>
          <p className="archive-dialog-hint">
            원본 파일이 실제 휴지통으로 이동되며, 필요하면 시스템 휴지통에서 복원할 수 있습니다. 영구 삭제는 수행하지 않습니다.
          </p>
          <div className="archive-dialog-actions">
            <Button type="button" variant="ghost" onClick={() => setTrashTarget(null)}>
              취소
            </Button>
            <Button type="button" variant="danger" disabled={busyAction} onClick={() => void handleConfirmTrash()}>
              휴지통으로
            </Button>
          </div>
        </div>
      </Dialog>

      {tagTarget && (
        <TagEditorDialog
          target={tagTarget}
          allTags={tags}
          onClose={() => setTagTarget(null)}
          onApply={async (add, remove) => {
            setBusyAction(true);
            try {
              if (tagTarget.kind === "items") {
                await api.setItemsTags(tagTarget.itemIds, add, remove);
              } else {
                await api.setFolderTags(tagTarget.folder.id, add, remove);
              }
              await loadTags();
              await fetchListing(0, false);
              setTagTarget(null);
              showToast("태그를 저장했습니다.");
            } catch (err) {
              showToast(commandErrorMessage(err, "태그 저장에 실패했습니다."), "error");
            } finally {
              setBusyAction(false);
            }
          }}
        />
      )}

      {toast && (
        <Toast tone={toast.tone} onDismiss={() => setToast(null)}>
          {toast.message}
        </Toast>
      )}
    </section>
  );
}

function TagEditorDialog({
  target,
  allTags,
  onClose,
  onApply,
}: {
  target: TagEditTarget;
  allTags: ArchiveTagCount[];
  onClose: () => void;
  onApply: (add: string[], remove: string[]) => Promise<void>;
}) {
  const [selected, setSelected] = useState<Set<string>>(() => new Set(target.initialTags));
  const [input, setInput] = useState("");
  const [saving, setSaving] = useState(false);

  const knownTags = useMemo(() => {
    const names = new Set<string>(allTags.map((t) => t.name));
    for (const t of target.initialTags) names.add(t);
    for (const t of selected) names.add(t);
    return Array.from(names).sort((a, b) => a.localeCompare(b, "ko"));
  }, [allTags, target.initialTags, selected]);

  const addFromInput = () => {
    const parts = input
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    if (parts.length === 0) return;
    setSelected((prev) => {
      const next = new Set(prev);
      for (const p of parts) next.add(p);
      return next;
    });
    setInput("");
  };

  const toggleTag = (name: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    const finalSet = new Set(selected);
    for (const part of input
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean)) {
      finalSet.add(part);
    }
    const initialSet = new Set(target.initialTags);
    const add = Array.from(finalSet).filter((t) => !initialSet.has(t));
    const remove = Array.from(initialSet).filter((t) => !finalSet.has(t));
    if (add.length === 0 && remove.length === 0) {
      onClose();
      return;
    }
    setSaving(true);
    try {
      await onApply(add, remove);
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open title={target.title} onClose={onClose}>
      <form className="archive-dialog-body" onSubmit={(e) => void handleSubmit(e)}>
        <Field label="새 태그 추가 (쉼표로 여러 개 입력)">
          <div className="archive-tag-input-row">
            <TextInput
              value={input}
              placeholder="예: 베스트, 행사명, 4K"
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && input.trim()) {
                  e.preventDefault();
                  addFromInput();
                }
              }}
              autoFocus
            />
            <Button type="button" variant="secondary" onClick={addFromInput} disabled={!input.trim()}>
              추가
            </Button>
          </div>
        </Field>

        {knownTags.length > 0 && (
          <div className="archive-tag-editor__existing" role="group" aria-label="태그 목록">
            {knownTags.map((name) => {
              const active = selected.has(name);
              return (
                <button
                  key={name}
                  type="button"
                  className={`archive-tag-editor__chip${active ? " is-active" : ""}`}
                  aria-pressed={active}
                  onClick={() => toggleTag(name)}
                >
                  #{name}
                </button>
              );
            })}
          </div>
        )}

        <div className="archive-dialog-actions">
          <Button type="button" variant="ghost" onClick={onClose}>
            취소
          </Button>
          <Button type="submit" variant="primary" disabled={saving}>
            적용
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
