import { useDelayedBusy } from "../shared/useDelayedBusy";
import { Scrubber } from "../shared/ui/scrubber/Scrubber";
import type { ScrubberSort } from "../shared/ui/scrubber/scrubberModel";
import { EllipsisHorizontalIcon } from "@heroicons/react/24/outline";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent, type ReactNode } from "react";
import { AreaVisible } from "../shared/motion/AreaSwitch";
import { useWorkspaceChrome } from "../layout/WorkspaceChromeContext";
import { SearchSurface, SearchSurfaceField } from "../layout/SearchSurface";
import { SectionLabel } from "../shared/ui/SectionLabel";
import { ChromeQueryBadge } from "../layout/ChromeSearch";
import { Menu } from "../shared/ui/Menu";
import { useLibrary } from "../library/LibraryContext";
import { CATALOG_BOOKMARKS_CHANGED_EVENT } from "../app/useCatalogBookmarkSync";
import { catalogStreamStatus, latestCatalogUpdate } from "../library/catalogStreams";
import { commandErrorMessage } from "../library/errorMessage";
import { nativeMediaUrl } from "../assets/mediaUrl";
import { useCatalogMasked } from "../privacy/catalogMask";
import type {
  CatalogBlockedTag,
  CatalogLanguage,
  CatalogGroupedPage,
  CatalogGroupedSearchEvent,
  CatalogGroupedWork,
  CatalogGroupEditionsPage,
  CatalogGroupEditionsQuery,
  CatalogScope,
  CatalogSort,
  CatalogStatus,
  CatalogSuggestion,
  CatalogWork,
  CatalogWorkDetail,
  CatalogWorkIdentity,
  ResolvedGallery,
} from "../library/types";
import { Button } from "../shared/ui/Button";
import { EmptyState } from "../shared/ui/EmptyState";
import { SegmentedControl } from "../shared/ui/SegmentedControl";
import { Toast } from "../shared/ui/Toast";
import { useAutoDismiss } from "../shared/ui/useAutoDismiss";
import { PageViewer } from "./PageViewer";
import { CatalogEditionsDialog } from "./CatalogEditionsDialog";
import { CatalogReviewDialog } from "./CatalogReviewDialog";
import { OnlineCatalogCard } from "./OnlineCatalogCard";
import { MangaDetail } from "./MangaDetail";
import { OverlayPanel } from "../shared/ui/OverlayPanel";
import { catalogIdentityKey, catalogIdentityOf } from "./catalogIdentity";
import { MangaSkeletonGrid } from "./MangaCard";
import { MangaToolbar, MangaViewMenu, useElementVisible, type MangaSource } from "./MangaToolbar";
import { MangaIndexToken } from "./MangaIndex";
import { mangaIndexQuery, withMangaIndexQuery } from "./mangaIndexModel";
import type { MangaIndexIdentity } from "../library/types";
import { displayCount, displayDateTime } from "../shared/displayDate";
import { matchedSpans } from "../shared/findModel";

import { BOOKMARK_SORT_OPTIONS, readBookmarkSort, writeBookmarkSort, type BookmarkSort } from "./bookmarkSort";

const CATALOG_PAGE_SIZE = 48;
const VIEW_CACHE_LIMIT = 12;
const READER_CACHE_LIMIT = 24;
const DETAIL_READER_PREFETCH_MS = 250;
const PROGRESSIVE_THRESHOLD_PAGES = 24;
const PROGRESSIVE_INITIAL_PAGES = 20;
const HOT_SORT_OPTIONS = [
  { value: "hotDay" as const, label: "오늘", ariaLabel: "오늘 인기" },
  { value: "hotWeek" as const, label: "주간", ariaLabel: "주간 인기" },
  { value: "hotMonth" as const, label: "월간", ariaLabel: "월간 인기" },
];

type CatalogView = { indexQuery: string; text: string; sort: CatalogSort; scope: CatalogScope; revealBlocked: boolean; language: CatalogLanguage };
/** Every page loaded so far for one view, in order, without repeating a group. */
type CatalogList = { works: CatalogGroupedWork[]; pages: number; complete: boolean };
type CachedCatalogView = { works: CatalogGroupedWork[]; complete: boolean };
type ReaderPrefetch = { key: string; token: number; promise: Promise<ResolvedGallery> };
type PageStream = { first: Promise<CatalogGroupedPage | null>; done: Promise<void> };

function lruGet<K, V>(map: Map<K, V>, key: K): V | undefined {
  const value = map.get(key);
  if (value === undefined) return undefined;
  map.delete(key);
  map.set(key, value);
  return value;
}

function lruSet<K, V>(map: Map<K, V>, key: K, value: V, limit: number) {
  map.delete(key);
  map.set(key, value);
  while (map.size > limit) {
    const oldest = map.keys().next().value;
    if (oldest === undefined) break;
    map.delete(oldest);
  }
}

function viewKey(view: CatalogView | null): string {
  return view ? JSON.stringify([view.text, view.indexQuery, view.sort, view.scope, view.revealBlocked, view.language]) : "";
}

function appendWorks(current: CatalogGroupedWork[], next: CatalogGroupedWork[]): CatalogGroupedWork[] {
  // Rows can shift between page requests (new uploads, bookmark removals); a group is shown once.
  const seen = new Set(current.map(work => `${work.provider}:${work.groupId}`));
  return [...current, ...next.filter(work => !seen.has(`${work.provider}:${work.groupId}`))];
}

type OnlineCatalogBrowserProps = {
  indexFilter?: MangaIndexIdentity | null;
  onClearIndexFilter?: () => void;
  onBookmarksChanged?: () => void;
  onSwitchLocal: () => void;
  initialScope?: CatalogScope;
  bookmarkSwitch?: ReactNode;
  toolbarSource?: MangaSource;
  requestedSource?: MangaSource;
  active?: boolean;
  combined?: boolean;
  onSourceChange?: (source: MangaSource) => void;
  onReady?: (scope: CatalogScope) => void;
  localCount?: number;
  bookmarkCount?: number;
  onBookmarkCount?: (count: number | undefined) => void;
};

export function OnlineCatalogBrowser({ combined, indexFilter = null, onClearIndexFilter, onBookmarksChanged, onSwitchLocal, initialScope = "all", bookmarkSwitch, toolbarSource, requestedSource, active = true, onSourceChange, onReady, localCount, bookmarkCount, onBookmarkCount }: OnlineCatalogBrowserProps) {
  const { gateway } = useLibrary();
  const areaVisible = useContext(AreaVisible);
  const privacyMode = useCatalogMasked();
  const workspace = useWorkspaceChrome();
  const [searchOpen, setSearchOpen] = useState(false);
  const [appliedQuery, setAppliedQuery] = useState("");
  const [status, setStatus] = useState<CatalogStatus | null>(null);
  const [results, setResults] = useState<CatalogList | null>(null);
  const gridScroll = useRef<HTMLDivElement>(null);
  const moreSentinel = useRef<HTMLDivElement>(null);
  const displayedView = useRef<CatalogView | null>(null);
  const loadedPages = useRef(0);
  const resetGridScroll = useRef(false);
  useLayoutEffect(() => {
    if (resetGridScroll.current && gridScroll.current) gridScroll.current.scrollTop = 0;
    resetGridScroll.current = false;
  }, [results]);
  const [knownBookmarkCount, setKnownBookmarkCount] = useState<number | undefined>();
  const [totalCount, setTotalCount] = useState<number | null>(null);
  const [countError, setCountError] = useState<string | null>(null);
  const [editions, setEditions] = useState<CatalogGroupedWork | null>(null);
  const mounted = useRef(true);
  const refreshSearch = useRef<(quiet?: boolean) => Promise<boolean>>(async () => false);
  const [query, setQuery] = useState("");
  const [language, setLanguage] = useState<CatalogLanguage>("korean");
  const languageRef = useRef<CatalogLanguage>("korean");
  const [bookmarkSort, setBookmarkSort] = useState<BookmarkSort>(readBookmarkSort);
  const [sort, setSort] = useState<CatalogSort>(initialScope === "bookmarked" ? bookmarkSort : "hotDay");
  const [scope, setScope] = useState<CatalogScope>(initialScope);
  const [revealBlocked, setRevealBlocked] = useState(false);
  const [reviewOpen, setReviewOpen] = useState(false);
  const [suggestions, setSuggestions] = useState<CatalogSuggestion[]>([]);
  const [activeSuggestionIndex, setActiveSuggestionIndex] = useState(-1);
  const suggestionsListboxId = useId();
  const searchFormRef = useRef<HTMLFormElement>(null);
  const [loading, setLoading] = useState(false);
  // Any search (quiet refresh included) still fetching its pages; appending waits for it.
  const [searchPending, setSearchPending] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [loadMoreFailed, setLoadMoreFailed] = useState(false);
  const [updating, setUpdating] = useState(false);
  const showUpdating = useDelayedBusy(updating);
  const showCounting = useDelayedBusy(totalCount === null && !!status?.installed && !countError);
  const [openingWorkKey, setOpeningWorkKey] = useState<string | null>(null);
  const [detail, setDetail] = useState<CatalogWorkDetail | null>(null);
  const [detailOpen, setDetailOpen] = useState(false);
  const [detailGroup, setDetailGroup] = useState<CatalogGroupedWork | null>(null);
  const [detailEditions, setDetailEditions] = useState<CatalogGroupEditionsPage | null>(null);
  const [editionsLoading, setEditionsLoading] = useState(false);
  const [editionsError, setEditionsError] = useState(false);
  const editionQuery = useRef<CatalogGroupEditionsQuery | null>(null);
  const editionRequest = useRef(0);
  const detailReturnFocus = useRef<HTMLElement | null>(null);
  const panelHost = useRef<HTMLDivElement>(null);
  const [bookmarkPendingKeys, setBookmarkPendingKeys] = useState<Set<string>>(() => new Set());
  const [reading, setReading] = useState(false);
  const [viewer, setViewer] = useState<{
    title: string;
    provider: CatalogWorkIdentity["provider"];
    providerWorkId: string;
    pageCount: number;
    totalPages?: number;
    pageUrls: string[];
    initialPage: number;
    artist: string | null;
  } | null>(null);
  const searchRequest = useRef(0);
  const activeSearchId = useRef<string | null>(null);
  const suggestionRequest = useRef(0);
  const detailRequest = useRef(0);
  const readRequest = useRef(0);
  const viewCache = useRef(new Map<string, CachedCatalogView>());
  const countCache = useRef(new Map<string, number>());
  const readerCache = useRef(new Map<string, ResolvedGallery>());
  const readerPrefetch = useRef<ReaderPrefetch | null>(null);
  const readerPrefetchToken = useRef(0);
  const clearViewCache = useCallback(() => {
    viewCache.current.clear();
    countCache.current.clear();
  }, []);
  const cancelReaderPrefetch = useCallback(() => {
    readerPrefetchToken.current += 1;
    readerPrefetch.current = null;
  }, []);
  const bookmarkRequests = useRef(new Set<string>());
  const [blockedTags, setBlockedTags] = useState<ReadonlySet<string>>(() => new Set());
  const policyRequest = useRef(0);
  const tagBlockRequests = useRef(new Set<string>());
  const [message, setMessage] = useState<string | null>(null);
  useAutoDismiss(message, setMessage);
  const latestUpdate = status?.installed ? latestCatalogUpdate(status) : null;
  const [refreshedAt, setRefreshedAt] = useState<string | null>(null);
  const [loadError, setLoadError] = useState(false);
  useEffect(() => {
    if (status && !status.installed) onReady?.(scope);
  }, [status, scope, onReady]);
  useEffect(() => {
    if (!requestedSource || requestedSource === "local" || requestedSource === "somi" || requestedSource === scope) return;
    const nextSort = requestedSource === "bookmarked" ? bookmarkSort : sort === "bookmarkAdded" ? "latest" : sort;
    setScope(requestedSource); setSort(nextSort);
    if (status?.installed) void search(query.trim(), nextSort, requestedSource);
    // The selected source owns scope; all accepted pages report their own scope back.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestedSource]);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      searchRequest.current += 1;
      if (activeSearchId.current) void gateway.cancelCatalogSearch?.(activeSearchId.current);
      activeSearchId.current = null;
      detailRequest.current += 1;
      editionRequest.current += 1;
      readRequest.current += 1;
      cancelReaderPrefetch();
      policyRequest.current += 1;
    };
  }, [cancelReaderPrefetch, gateway]);

  const loadVisibilityPolicy = useCallback(async () => {
    const request = ++policyRequest.current;
    try {
      const policy = await gateway.getCatalogVisibilityPolicy();
      if (mounted.current && request === policyRequest.current) {
        setBlockedTags(new Set(policy.blockedTags.map(tag => `${tag.namespace}:${tag.value}`)));
      }
    } catch {
      // Keep the last known marks; the tag still blocks or unblocks from them.
    }
  }, [gateway]);

  useEffect(() => { void loadVisibilityPolicy(); }, [loadVisibilityPolicy]);

  async function blockTag(tag: CatalogBlockedTag, blocked: boolean) {
    const key = `${tag.namespace}:${tag.value}`;
    if (tag.namespace === "language" || tagBlockRequests.current.has(key)) return;
    tagBlockRequests.current.add(key);
    policyRequest.current += 1;
    try {
      const policy = await gateway.setCatalogTagBlocked(tag, blocked);
      if (!mounted.current) return;
      policyRequest.current += 1;
      setBlockedTags(new Set(policy.blockedTags.map(tag => `${tag.namespace}:${tag.value}`)));
      clearViewCache();
      void refreshSearch.current(true);
    } catch (error) {
      if (mounted.current) setMessage(commandErrorMessage(error, "태그 차단 설정을 저장하지 못했습니다."));
    } finally {
      tagBlockRequests.current.delete(key);
    }
  }

  function applyCount(event: Extract<CatalogGroupedSearchEvent, { type: "count" | "countError" }>, view: CatalogView) {
    const key = viewKey(view);
    if (event.type === "countError") { countCache.current.delete(key); setTotalCount(null); setCountError(event.message); return; }
    lruSet(countCache.current, key, event.totalCount, VIEW_CACHE_LIMIT);
    setTotalCount(event.totalCount); setCountError(null);
    if (view.scope === "bookmarked" && !view.text && !view.revealBlocked) { setKnownBookmarkCount(event.totalCount); onBookmarkCount?.(event.totalCount); }
  }

  /** `first` follows page delivery; `done` follows command completion, which can precede delivery. */
  function streamPage(view: CatalogView, page: number, request: number): PageStream {
    let deliver: (page: CatalogGroupedPage | null) => void = () => undefined;
    let reject: (error: unknown) => void = () => undefined;
    const delivered = new Promise<CatalogGroupedPage | null>((resolve, rejectPage) => { deliver = resolve; reject = rejectPage; });
    const searchId = crypto.randomUUID();
    activeSearchId.current = searchId;
    const done = gateway.searchCatalogGroups({
      provider: "kHentai",
      language: view.language,
      revealBlocked: view.revealBlocked,
      text: withMangaIndexQuery(view.text, view.indexQuery),
      sort: view.sort,
      scope: view.scope,
      page,
      pageSize: CATALOG_PAGE_SIZE,
    }, (event) => {
      if (event.type === "end") {
        deliver(null);
        if (activeSearchId.current === searchId) activeSearchId.current = null;
        return;
      }
      if (request !== searchRequest.current) return;
      if (event.type === "page") deliver(event.page);
      else applyCount(event, view);
    }, searchId);
    // Tauri fetches large channel payloads asynchronously. A successful invocation
    // does not mean its page has arrived; end settles a stream with no page.
    void done.catch(reject);
    return { first: delivered, done };
  }

  /** Load a view from its first page. A refresh passes the number of pages shown, so appended cards keep their place. */
  async function search(text: string, nextSort = sort, nextScope = scope, nextRevealBlocked = revealBlocked, nextLanguage = language, quiet = false, pages = 1) {
    if (!mounted.current) return false;
    // A new catalog search lists the newest first (user, 2026-11-05); the sort menu can still change it afterwards.
    if (text && text !== appliedQuery && nextScope !== "bookmarked" && nextSort !== "latest") { nextSort = "latest"; setSort("latest"); }
    setAppliedQuery(text);
    setSearchOpen(false);
    const request = ++searchRequest.current;
    const view: CatalogView = { indexQuery: mangaIndexQuery(indexFilter), text, sort: nextSort, scope: nextScope, revealBlocked: nextRevealBlocked, language: nextLanguage };
    const key = viewKey(view);
    const cached = !quiet && pages === 1 && viewKey(displayedView.current) !== key ? lruGet(viewCache.current, key) : undefined;
    if (cached) {
      resetGridScroll.current = true;
      displayedView.current = view;
      loadedPages.current = 1;
      setResults({ works: cached.works, pages: 1, complete: cached.complete });
      setTotalCount(lruGet(countCache.current, key) ?? null);
      setLoading(false);
      setLoadError(false);
      onReady?.(nextScope);
    } else {
      setLoading(!quiet);
      if (!quiet) setTotalCount(null);
    }
    setSearchPending(true);
    setLoadingMore(false);
    setLoadMoreFailed(false);
    setCountError(null);
    refreshSearch.current = (quiet = false) => search(text, nextSort, nextScope, nextRevealBlocked, nextLanguage, quiet, Math.max(1, loadedPages.current));
    suggestionRequest.current += 1;
    setSuggestions([]);
    setActiveSuggestionIndex(-1);
    let committed = Boolean(cached);
    try {
      let works: CatalogGroupedWork[] = [];
      let loaded = 0;
      let complete = false;
      let stream: PageStream | null = null;
      // Each next request supersedes the previous page's count natively; only the last count matters.
      for (let page = 0; page < pages && !complete; page += 1) {
        stream = streamPage(view, page, request);
        const next = await stream.first;
        if (request !== searchRequest.current) return false;
        if (!next) break;
        if (page === 0) lruSet(viewCache.current, key, { works: next.works, complete: next.works.length < next.pageSize }, VIEW_CACHE_LIMIT);
        works = appendWorks(works, next.works);
        loaded = page + 1;
        complete = next.works.length < next.pageSize;
      }
      if (loaded > 0) {
        // The old cards stay (inert) until this moment, then the whole list swaps at once; a new view
        // or a shorter reload starts at the top, a refresh in place keeps the scroll position.
        resetGridScroll.current = !quiet && !cached && (viewKey(displayedView.current) !== key || loaded < loadedPages.current);
        displayedView.current = view;
        loadedPages.current = loaded;
        setResults({ works, pages: loaded, complete });
        setLoading(false); setSearchPending(false); setLoadError(false);
        if (!committed) onReady?.(nextScope);
        committed = true;
      }
      await stream?.done;
      return committed;
    } catch (error) {
      if (request === searchRequest.current) {
        setMessage(commandErrorMessage(error, "온라인 카탈로그 검색에 실패했습니다"));
        if (!committed) { setCountError("결과 수를 불러오지 못했습니다"); setLoadError(true); onReady?.(nextScope); }
      }
      return committed;
    } finally {
      if (request === searchRequest.current) { setLoading(false); setSearchPending(false); }
    }
  }

  /** Append the next page of the shown view. Its stream also carries the view's count. */
  async function loadMore() {
    const view = displayedView.current;
    if (!mounted.current || !view || !results || results.complete || searchPending || loadingMore) return;
    const request = ++searchRequest.current;
    const page = results.pages;
    let appended = false;
    setLoadingMore(true);
    setLoadMoreFailed(false);
    try {
      const stream = streamPage(view, page, request);
      const next = await stream.first;
      if (request !== searchRequest.current) return;
      if (next) {
        appended = true;
        loadedPages.current = page + 1;
        setResults(current => current && { works: appendWorks(current.works, next.works), pages: page + 1, complete: next.works.length < next.pageSize });
      }
      setLoadingMore(false);
      await stream.done;
    } catch (error) {
      if (!mounted.current || request !== searchRequest.current) return;
      setLoadingMore(false);
      // Automatic loading stops after a failure; the quiet button at the end retries.
      if (!appended) setLoadMoreFailed(true);
      setMessage(commandErrorMessage(error, "다음 결과를 불러오지 못했습니다"));
      if (totalCount === null) setCountError("결과 수를 불러오지 못했습니다");
    }
  }

  const indexQuery = mangaIndexQuery(indexFilter);
  const previousIndexQuery = useRef(indexQuery);
  useEffect(() => {
    if (previousIndexQuery.current === indexQuery) return;
    previousIndexQuery.current = indexQuery;
    if (status?.installed) void search(appliedQuery);
    // The applied typed search remains separate; an index pick adds a single AND clause.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [indexQuery, status?.installed]);

  const initialSearch = useRef(() => search(""));
  initialSearch.current = () => search("");
  useEffect(() => {
    let active = true;
    void gateway.getOnlineCatalogStatus().then((next) => {
      if (!active) return;
      setStatus(next);
      if (next.installed) void initialSearch.current();
    }).catch(() => { if (active) { setMessage("온라인 카탈로그 상태를 불러오지 못했습니다"); setLoadError(true); onReady?.(requestedSource === "bookmarked" ? "bookmarked" : "all"); } });
    return () => { active = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [gateway]);

  useEffect(() => {
    const refreshBookmarks = () => {
      clearViewCache();
      setKnownBookmarkCount(undefined); onBookmarkCount?.(undefined);
      void refreshSearch.current(true);
      // A pending card switch owns the next detail; never replace it with the old work.
      if (!detail || !detailOpen || openingWorkKey) return;
      const request = ++detailRequest.current;
      const identity = catalogIdentityOf(detail);
      void gateway.getOnlineCatalogWorkDetail(identity).then((next) => {
        if (mounted.current && request === detailRequest.current) setDetail(next);
      }).catch(() => undefined);
    };
    window.addEventListener(CATALOG_BOOKMARKS_CHANGED_EVENT, refreshBookmarks);
    return () => window.removeEventListener(CATALOG_BOOKMARKS_CHANGED_EVENT, refreshBookmarks);
  }, [gateway, detail, detailOpen, openingWorkKey, onBookmarkCount]);

  useEffect(() => {
    if (!detailOpen || viewer || editions) return;
    const outside = (event: PointerEvent) => {
      if (!(event.target instanceof Element)) return;
      if (panelHost.current?.contains(event.target) || event.target.closest(".ui-menu, [role='dialog']")) return;
      // Opening another card swaps the same panel, without an exit/entry cycle.
      if (gridScroll.current?.contains(event.target) && event.target.closest(".manga-card__body")) return;
      closeDetail();
    };
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      event.preventDefault();
      closeDetail();
    };
    document.addEventListener("pointerdown", outside, true);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside, true);
      document.removeEventListener("keydown", escape);
    };
  }, [detailOpen, viewer, editions]);

  useEffect(() => {
    if (!active) closeDetail();
  }, [active]);

  useEffect(() => {
    if (privacyMode) cancelReaderPrefetch();
  }, [cancelReaderPrefetch, privacyMode]);

  const detailProvider = detail?.provider;
  const detailWorkId = detail?.providerWorkId;
  useEffect(() => {
    if (!detailOpen || !detailProvider || !detailWorkId || !active || privacyMode || viewer || openingWorkKey || reading) return;
    const identity: CatalogWorkIdentity = { provider: detailProvider, providerWorkId: detailWorkId };
    const key = catalogIdentityKey(identity);
    if (readerCache.current.has(key) || readerPrefetch.current?.key === key) return;
    const timer = window.setTimeout(() => {
      if (!mounted.current || readerCache.current.has(key) || readerPrefetch.current?.key === key) return;
      const token = ++readerPrefetchToken.current;
      const promise = gateway.resolveOnlineCatalogWork(identity);
      readerPrefetch.current = { key, token, promise };
      void promise.then((gallery) => {
        if (!mounted.current || readerPrefetch.current?.token !== token) return;
        lruSet(readerCache.current, key, gallery, READER_CACHE_LIMIT);
      }).catch(() => {
        // 읽기 실행 시 다시 요청한다.
      }).finally(() => {
        if (readerPrefetch.current?.token === token) readerPrefetch.current = null;
      });
    }, DETAIL_READER_PREFETCH_MS);
    return () => window.clearTimeout(timer);
  }, [active, detailOpen, detailProvider, detailWorkId, gateway, openingWorkKey, privacyMode, reading, viewer]);

  useEffect(() => {
    const request = ++suggestionRequest.current;
    const text = query.trim();
    // `artist:asa` and the short `a:asa` are suggested too; the library matches the
    // namespace:value text and expands the short namespace.
    if (!status?.installed || text.length < 1) {
      setSuggestions([]);
      setActiveSuggestionIndex(-1);
      return;
    }
    const timer = window.setTimeout(() => {
      void gateway.suggestOnlineCatalog(text, 10).then((nextSuggestions) => {
        if (request !== suggestionRequest.current) return;
        setSuggestions(nextSuggestions);
        setActiveSuggestionIndex(-1);
      }).catch(() => {
        if (request !== suggestionRequest.current) return;
        setSuggestions([]);
        setActiveSuggestionIndex(-1);
      });
    }, 120);
    return () => window.clearTimeout(timer);
  }, [gateway, query, status?.installed]);

  useEffect(() => {
    // A short window can clip the list; arrow keys keep the active option in view.
    if (activeSuggestionIndex < 0) return;
    document.getElementById(`${suggestionsListboxId}-option-${activeSuggestionIndex}`)?.scrollIntoView?.({ block: "nearest" });
  }, [activeSuggestionIndex, suggestionsListboxId]);

  async function importCatalog() {
    const selected = await open({ directory: true, multiple: false });
    if (typeof selected !== "string") return;
    setLoading(true);
    try {
      const next = await gateway.importVckCatalog(selected);
      clearViewCache();
      setStatus(next);
      await search("");
    } catch {
      setMessage("VCK 데이터를 가져오지 못했습니다");
      setLoading(false);
    }
  }

  function closeSuggestions() {
    suggestionRequest.current += 1;
    setSuggestions([]);
    setActiveSuggestionIndex(-1);
  }

  function selectSuggestion(suggestion: CatalogSuggestion) {
    setQuery(suggestion.value);
    closeSuggestions();
    void search(suggestion.value);
  }

  function handleSearchKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (suggestions.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActiveSuggestionIndex((current) => current >= suggestions.length - 1 ? 0 : current + 1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActiveSuggestionIndex((current) => current <= 0 ? suggestions.length - 1 : current - 1);
    } else if (event.key === "Enter" && activeSuggestionIndex >= 0) {
      event.preventDefault();
      selectSuggestion(suggestions[activeSuggestionIndex]);
    } else if (event.key === "Escape") {
      event.preventDefault();
      closeSuggestions();
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    closeSuggestions();
    void search(query.trim());
  }

  /** Commit the detail and its edition row together, retaining the previous body meanwhile. */
  async function openDetail(work: CatalogWork, group: CatalogGroupedWork | null = null, opener?: HTMLButtonElement) {
    void loadVisibilityPolicy();
    const request = ++detailRequest.current;
    editionRequest.current += 1;
    readRequest.current += 1;
    cancelReaderPrefetch();
    setReading(false);
    setEditionsLoading(false);
    const identity = catalogIdentityOf(work);
    setOpeningWorkKey(catalogIdentityKey(identity));
    const reuseEditions = Boolean(detailOpen && group && group.versionCount >= 2 && editionQuery.current
      && group.provider === detailGroup?.provider && group.groupId === detailGroup.groupId);
    const nextEditionQuery: CatalogGroupEditionsQuery | null = group && group.versionCount >= 2
      ? reuseEditions ? editionQuery.current : { provider: group.provider, groupId: group.groupId, language, revealBlocked, page: 0, pageSize: 40 }
      : null;
    try {
      const [nextDetail, editionResult] = await Promise.all([
        gateway.getOnlineCatalogWorkDetail(identity),
        nextEditionQuery && !reuseEditions
          ? gateway.getCatalogGroupEditions(nextEditionQuery).then(page => ({ page, error: null })).catch(error => ({ page: null, error }))
          : Promise.resolve({ page: reuseEditions ? detailEditions : null, error: null }),
      ]);
      if (!mounted.current || request !== detailRequest.current) return;
      setDetail(nextDetail);
      setDetailGroup(group);
      setDetailEditions(editionResult.page);
      setEditionsError(Boolean(editionResult.error) || (reuseEditions && editionsError));
      editionQuery.current = nextEditionQuery;
      if (editionResult.error) setMessage(commandErrorMessage(editionResult.error, "판본을 불러오지 못했습니다"));
      if (opener) detailReturnFocus.current = opener;
      setDetailOpen(true);
      // The panel itself stays mounted, so a card switch explicitly moves focus back in.
      if (detailOpen) panelHost.current?.querySelector<HTMLElement>(".ui-overlay-panel__header button:not(:disabled)")?.focus({ preventScroll: true });
    } catch (error) {
      if (mounted.current && request === detailRequest.current) {
        setMessage(commandErrorMessage(error, "작품 정보를 불러오지 못했습니다"));
      }
    } finally {
      if (mounted.current && request === detailRequest.current) setOpeningWorkKey(null);
    }
  }

  async function loadMoreDetailEditions() {
    if (!editionQuery.current || editionsLoading) return;
    const request = ++editionRequest.current;
    const query = { ...editionQuery.current, page: detailEditions ? detailEditions.page + 1 : 0 };
    setEditionsLoading(true);
    setEditionsError(false);
    try {
      const next = await gateway.getCatalogGroupEditions(query);
      if (!mounted.current || request !== editionRequest.current) return;
      setDetailEditions(current => ({ ...next, works: [...(current?.works ?? []), ...next.works] }));
    } catch (error) {
      if (mounted.current && request === editionRequest.current) {
        setEditionsError(true);
        setMessage(commandErrorMessage(error, "판본을 불러오지 못했습니다"));
      }
    } finally {
      if (mounted.current && request === editionRequest.current) setEditionsLoading(false);
    }
  }

  function toggleRevealBlocked() {
    const next = !revealBlocked;
    setRevealBlocked(next);
    void search(query.trim(), sort, scope, next);
  }

  async function bookmarkWork(identity: CatalogWorkIdentity, bookmarked: boolean) {
    const identityKey = catalogIdentityKey(identity);
    if (bookmarkRequests.current.has(identityKey)) return false;
    searchRequest.current += 1;
    clearViewCache();
    setCountError(null);
    bookmarkRequests.current.add(identityKey);
    setBookmarkPendingKeys(new Set(bookmarkRequests.current));
    setKnownBookmarkCount(undefined); onBookmarkCount?.(undefined);
    try {
      await gateway.setOnlineCatalogBookmark(identity, bookmarked);
      if (!mounted.current) return false;
      // Group bookmark flags must arrive together from the authoritative page.
      // Updating only the representative briefly invents a saved-other-edition state.
      setDetail((current) => current && catalogIdentityKey(current) === identityKey ? { ...current, bookmarked } : current);
      await refreshSearch.current(true);
      onBookmarksChanged?.();
      return true;
    } catch {
      if (!mounted.current) return false;
      setMessage("북마크를 변경하지 못했습니다");
      await refreshSearch.current(true);
      return false;
    } finally {
      bookmarkRequests.current.delete(identityKey);
      if (mounted.current) setBookmarkPendingKeys(new Set(bookmarkRequests.current));
    }
  }

  async function bookmarkDetail(bookmarked: boolean) {
    if (!detail || !detailOpen || openingWorkKey) return;
    await bookmarkWork(catalogIdentityOf(detail), bookmarked);
  }

  async function readDetail() {
    if (!detail || !detailOpen || openingWorkKey || reading) return;
    await readWork(detail, detail.tagGroups.find(group => group.namespace === "artist")?.values.join(" · ") || null);
  }

  async function readWork(work: CatalogWorkIdentity & { title: string; fileCount?: number }, artist: string | null, opener?: HTMLButtonElement) {
    detailRequest.current += 1;
    editionRequest.current += 1;
    const request = ++readRequest.current;
    const identity = catalogIdentityOf(work);
    const key = catalogIdentityKey(identity);
    setEditionsLoading(false);
    if (opener) detailReturnFocus.current = opener;
    const cached = lruGet(readerCache.current, key);
    if (cached) {
      cancelReaderPrefetch();
      setOpeningWorkKey(null);
      setReading(false);
      setDetailOpen(false);
      setViewer({ title: work.title, ...cached, initialPage: 1, artist });
      return;
    }
    const running = readerPrefetch.current?.key === key ? readerPrefetch.current : null;
    if (!running) cancelReaderPrefetch();
    const useInitial = !running && (work.fileCount ?? 0) > PROGRESSIVE_THRESHOLD_PAGES;
    setOpeningWorkKey(opener ? key : null);
    setReading(true);
    try {
      const gallery = await (running
        ? running.promise
        : useInitial
          ? gateway.resolveOnlineCatalogWork(identity, PROGRESSIVE_INITIAL_PAGES)
          : gateway.resolveOnlineCatalogWork(identity));
      if (!mounted.current || request !== readRequest.current) return;
      const isComplete = gallery.complete !== false;
      if (isComplete) {
        lruSet(readerCache.current, key, gallery, READER_CACHE_LIMIT);
      }
      setDetailOpen(false);
      setViewer({
        title: work.title,
        ...gallery,
        totalPages: isComplete ? gallery.pageUrls.length : Math.max(gallery.pageUrls.length, work.fileCount ?? 0),
        initialPage: 1,
        artist,
      });
      if (!isComplete) {
        void gateway.resolveOnlineCatalogWork(identity).then((full) => {
          if (!mounted.current) return;
          lruSet(readerCache.current, key, { ...full, complete: true }, READER_CACHE_LIMIT);
          setViewer((current) => current && catalogIdentityKey(current) === key
            ? { ...current, pageUrls: full.pageUrls, pageCount: full.pageCount, totalPages: full.pageUrls.length }
            : current);
        }).catch(() => { /* Retry button inside PageViewer handles recovery if completion fails. */ });
      }
    } catch (error) {
      if (mounted.current && request === readRequest.current) {
        setMessage(commandErrorMessage(error, "온라인 작품을 열지 못했습니다"));
      }
    } finally {
      if (mounted.current && request === readRequest.current) {
        setReading(false);
        setOpeningWorkKey(null);
      }
    }
  }

  function closeDetail() {
    detailRequest.current += 1;
    editionRequest.current += 1;
    readRequest.current += 1;
    cancelReaderPrefetch();
    setOpeningWorkKey(null);
    setReading(false);
    setDetailOpen(false);
    // Retain the body during the shared panel's single exit animation.
  }

  function searchTag(nextQuery: string) {
    closeDetail();
    setQuery(nextQuery);
    void search(nextQuery, sort, scope);
  }

  function closeViewer() {
    setViewer(null);
    // The read button leaves with the panel; return to the work that opened it after the
    // reader dialog has finished its own focus cleanup.
    requestAnimationFrame(() => detailReturnFocus.current?.focus({ preventScroll: true }));
  }

  // The reader's bookmark follows the same state the detail panel shows; the detail row is the reader's own work.
  const viewerIdentity: CatalogWorkIdentity | null = viewer ? { provider: viewer.provider, providerWorkId: viewer.providerWorkId } : null;
  const viewerKey = viewerIdentity ? catalogIdentityKey(viewerIdentity) : null;
  const viewerBookmark = viewerIdentity && viewerKey ? {
    bookmarked: Boolean(detail && catalogIdentityKey(detail) === viewerKey && detail.bookmarked),
    disabled: bookmarkPendingKeys.has(viewerKey) || !detail || catalogIdentityKey(detail) !== viewerKey,
    onToggle: () => { if (detail) void bookmarkWork(viewerIdentity, !detail.bookmarked); },
  } : undefined;

  async function updateCatalog() {
    if (updating) return;
    const updateLanguage = language;
    setUpdating(true);
    try {
      const currentStream = status ? catalogStreamStatus(status, updateLanguage) : null;
      const result = updateLanguage === "korean"
        ? await gateway.updateOnlineCatalog()
        : await gateway.updateOnlineCatalog("japanese", currentStream?.initialComplete ? 40 : 1);
      const next = await gateway.getOnlineCatalogStatus();
      setStatus(next);
      if (result.added > 0) clearViewCache();
      if (result.added > 0 && languageRef.current === updateLanguage) {
        await search(query.trim(), sort, scope, revealBlocked, updateLanguage);
      }
      if (result.reason !== "rateLimited" && result.reason !== "alreadyRunning") setRefreshedAt(new Date().toISOString());
      if (result.reason === "alreadyRunning") setMessage("카탈로그 갱신이 이미 진행 중입니다");
      if (result.reason === "rateLimited") setMessage("요청이 제한되었습니다. 잠시 후 다시 시도하세요");
    } catch (error) {
      setMessage(commandErrorMessage(error, "온라인 카탈로그를 갱신하지 못했습니다"));
    } finally {
      setUpdating(false);
    }
  }

  function selectSource(next: MangaSource) {
    if (next === "local") { closeDetail(); closeViewer(); onSwitchLocal(); return; }
    if (next === "somi") { closeDetail(); closeViewer(); onSourceChange?.(next); return; }
    if (onSourceChange) { onSourceChange(next); return; }
    if (next === scope) return;
    const nextSort = next === "bookmarked" ? bookmarkSort : sort === "bookmarkAdded" ? "latest" : sort;
    setScope(next); setSort(nextSort);
    void search(query.trim(), nextSort, next);
  }
  const showHotQuickFilter = Boolean(status?.installed && scope === "all" && !indexFilter && !appliedQuery);
  const hotSwitch = useElementVisible(active && showHotQuickFilter);
  const catalogControls = status?.installed ? <MangaViewMenu choices={[
    { label: "언어", value: language, options: [{ value: "korean", label: "한국어" }, { value: "japanese", label: "일본어" }], onChange: next => {
      const nextLanguage = next as typeof language;
      languageRef.current = nextLanguage; setLanguage(nextLanguage);
      setKnownBookmarkCount(undefined); onBookmarkCount?.(undefined);
      void search(query.trim(), sort, scope, revealBlocked, nextLanguage);
    } },
    { label: "정렬", value: sort, options: scope === "bookmarked" ? BOOKMARK_SORT_OPTIONS : [
      { value: "latest", label: "최신순" }, { value: "views", label: "조회순" },
      ...(!hotSwitch.visible ? [
        { value: "hotDay", label: "오늘 인기" }, { value: "hotWeek", label: "주간 인기" }, { value: "hotMonth", label: "월간 인기" },
      ] : []),
    ], onChange: next => {
      const nextSort = next as typeof sort;
      if (scope === "bookmarked") { setBookmarkSort(nextSort as BookmarkSort); writeBookmarkSort(nextSort as BookmarkSort); }
      setSort(nextSort); void search(appliedQuery, nextSort, scope);
    } },
  ]} /> : undefined;
  // Rarely used catalog actions share one overflow menu in the top bar; the catalog also refreshes hourly on its own.
  const catalogMenu = status?.installed ? <Menu label="카탈로그 더보기" trigger={<EllipsisHorizontalIcon aria-hidden="true" />} items={[
    { id: "refresh", label: "새로고침", disabled: loading, onSelect: () => { void refreshSearch.current().then(success => { if (success) setRefreshedAt(new Date().toISOString()); }); } },
    { id: "reveal", label: "숨긴 결과 표시", checked: revealBlocked, disabled: loading, onSelect: toggleRevealBlocked },
    { id: "update", label: showUpdating ? "갱신 중…" : "신규 작품 갱신", disabled: updating, onSelect: () => void updateCatalog() },
    { id: "review", label: "중복 후보 검토", onSelect: () => setReviewOpen(true) },
  ]} /> : undefined;
  const suggestionNeedle = tagNeedle(query);
  const searchForm = (status?.installed && <form ref={searchFormRef} className="chrome-search-editor__form online-catalog__search" role="search" onSubmit={submit}>
          <SearchSurfaceField
            autoFocus={Boolean(workspace)}
            role="combobox"
            aria-label="온라인 만화 검색"
            aria-autocomplete="list"
            aria-expanded={suggestions.length > 0}
            aria-controls={suggestions.length > 0 ? suggestionsListboxId : undefined}
            aria-activedescendant={activeSuggestionIndex >= 0 ? `${suggestionsListboxId}-option-${activeSuggestionIndex}` : undefined}
            placeholder={`제목 또는 ${language === "korean" ? "한국어" : "일본어"} 태그 검색`}
            value={query}
            onChange={(event) => {
              // The shown suggestions stay until the next ones arrive, so the list does not blink while typing.
              setQuery(event.target.value);
              setActiveSuggestionIndex(-1);
            }}
            onClear={() => { setQuery(""); closeSuggestions(); }}
            onKeyDown={handleSearchKeyDown}
            onBlur={closeSuggestions}
          />
          {suggestions.length > 0 ? <div id={suggestionsListboxId} className="online-catalog__suggestions" role="listbox" aria-label="검색 제안">
            {suggestions.map((suggestion, index) => {
              const tag = suggestionParts(suggestion);
              return <button
                id={`${suggestionsListboxId}-option-${index}`}
                key={suggestion.value}
                type="button"
                role="option"
                tabIndex={-1}
                aria-selected={activeSuggestionIndex === index}
                aria-label={`${tag.name}${tag.original ? ` (${tag.original})` : ""} · ${tag.namespace} · ${displayCount(suggestion.count)}개`}
                onMouseDown={(event) => event.preventDefault()}
                onMouseEnter={() => setActiveSuggestionIndex(index)}
                onClick={() => selectSuggestion(suggestion)}
              >
                <span className="online-catalog__suggestion-namespace">{tag.namespace}</span>
                <span className="online-catalog__suggestion-name">
                  <Marked text={tag.name} query={suggestionNeedle} />
                  {tag.original && <span className="online-catalog__suggestion-original"><Marked text={tag.original} query={suggestionNeedle} /></span>}
                </span>
                <span className="online-catalog__suggestion-count">{displayCount(suggestion.count)}</span>
              </button>;
            })}
          </div> : !query.trim() && <div className="online-catalog__namespaces" role="group" aria-label="분류로 찾기">
            {NAMESPACE_SHORTCUTS.map(([short, namespace]) => <Button key={short} type="button" size="sm" variant="quiet"
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => { setQuery(`${short}:`); searchFormRef.current?.querySelector("input")?.focus(); }}>
              {namespaceLabel(namespace)}<span className="online-catalog__namespace-key">{short}:</span>
            </Button>)}
          </div>}
        </form>);

  const searchScope = scope === "bookmarked" ? "망가 북마크" : "온라인 카탈로그";
  const moreAvailable = Boolean(results && !results.complete && (totalCount === null || results.pages * CATALOG_PAGE_SIZE < totalCount));
  const autoLoadSupported = typeof IntersectionObserver !== "undefined";
  const canAutoLoad = moreAvailable && autoLoadSupported && areaVisible && active && requestedSource !== "local" && requestedSource !== "somi" && !loading && !searchPending && !loadingMore && !loadMoreFailed;
  const loadMoreRef = useRef(loadMore);
  loadMoreRef.current = loadMore;
  useEffect(() => {
    // Re-created after every append, so a sentinel still in reach keeps loading until the view is filled.
    const target = moreSentinel.current;
    if (!canAutoLoad || !target) return;
    const observer = new IntersectionObserver((entries) => {
      if (!entries.some(entry => entry.isIntersecting)) return;
      observer.disconnect();
      void loadMoreRef.current();
    }, { root: gridScroll.current, rootMargin: "0px 0px 1500px 0px" });
    observer.observe(target);
    return () => observer.disconnect();
  }, [canAutoLoad, results]);
  // Stable card handlers (latest closures through a ref) so memoized cards skip re-rendering on append.
  const cardActions = useRef({ openDetail, readWork, bookmarkWork });
  cardActions.current = { openDetail, readWork, bookmarkWork };
  const cardOpen = useCallback((selected: CatalogWork, opener: HTMLButtonElement) => { void cardActions.current.openDetail(selected, selected as CatalogGroupedWork, opener); }, []);
  const cardRead = useCallback((selected: CatalogWork, opener: HTMLButtonElement) => { void cardActions.current.readWork(selected, selected.artists.join(" · ") || null, opener); }, []);
  const cardBookmark = useCallback((identity: CatalogWorkIdentity, bookmarked: boolean) => { void cardActions.current.bookmarkWork(identity, bookmarked); }, []);
  const scrubberSort = useMemo<ScrubberSort>(() => results && displayedView.current?.sort === "latest"
    ? {kind: "date", values: results.works.map(work => work.posted)} : {kind: "fallback"}, [results]);
  return <section className="manga-browser online-catalog" aria-label="온라인 망가">
    {active && <MangaToolbar source={toolbarSource ?? requestedSource ?? scope} onSourceChange={selectSource} bookmarkSwitch={bookmarkSwitch} localCount={localCount} bookmarkCount={bookmarkCount ?? knownBookmarkCount}
      filterToken={<MangaIndexToken filter={indexFilter} onClear={() => onClearIndexFilter?.()} />}
      quickFilter={showHotQuickFilter
        ? <div ref={hotSwitch.ref} className="manga-toolbar__quick-switch"><SegmentedControl label="인기 정렬" options={HOT_SORT_OPTIONS} value={sort as "hotDay" | "hotWeek" | "hotMonth"} onChange={(next) => { setSort(next); void search(appliedQuery, next, scope); }} /></div>
        : undefined}
      countLabel={combined ? undefined : showCounting ? "결과 수 계산 중…" : totalCount !== null ? `${totalCount.toLocaleString()}${appliedQuery || indexFilter ? "개 결과" : "개 작품"}` : countError ? "결과 수 확인 실패" : undefined}
      controls={catalogControls} refreshedAt={refreshedAt ?? latestUpdate}
      ariaLabel="온라인 망가 도구" actions={catalogMenu} chrome={{
        summary: `${catalogSortLabel(sort)} · ${language === "korean" ? "한국어" : "일본어"}${revealBlocked ? " · 숨김 포함" : ""}`,
        status: <ChromeQueryBadge search={{ scope: "온라인 카탈로그", label: "온라인 만화 검색", query: appliedQuery, onApply: (text) => { setQuery(text); void search(text); } }} />,
        searchSurface: status?.installed ? {
          scope: searchScope, label: "온라인 만화 검색", query: appliedQuery, onApply: (text) => { setQuery(text); void search(text); },
          // The 찾기 palette passes what the user typed there as the starting draft.
          open: (draft) => { setQuery(draft.trim() || appliedQuery); setSearchOpen(true); },
          content: <SearchSurface label="온라인 만화 검색" scope={searchScope} active={Boolean(appliedQuery)} open={searchOpen}
            onOpen={() => { setQuery(appliedQuery); setSearchOpen(true); }} onClose={() => { setSearchOpen(false); setQuery(appliedQuery); closeSuggestions(); }}>
            {searchForm}<div className="ui-dialog__actions chrome-search-editor__foot">
              <span className="chrome-search-editor__keys"><kbd>↑↓</kbd> 선택 <kbd>Enter</kbd> 검색 <kbd>Esc</kbd> 닫기</span>
              <Button type="button" variant="ghost" onClick={() => { setSearchOpen(false); setQuery(appliedQuery); closeSuggestions(); }}>취소</Button><Button type="button" variant="primary" onClick={() => { closeSuggestions(); void search(query.trim()); }}>검색</Button>
            </div>
          </SearchSurface>,
        } : undefined,
      }}
    />}
    {combined && <div className="manga-bookmark-heading"><SectionLabel title="카탈로그" count={totalCount ?? undefined} /></div>}
    {status?.installed && <div className="online-catalog__sync-summary">
      {reviewOpen && <CatalogReviewDialog onClose={() => setReviewOpen(false)} onChange={async () => { clearViewCache(); await refreshSearch.current(); }} />}
      {revealBlocked && <span className="online-catalog__visibility-status" role="status">숨긴 분류와 차단 태그를 표시 중입니다</span>}
      {catalogStreamStatus(status, language).lastError ? <span className="online-catalog__sync-status" role="alert">마지막 갱신 실패 — {catalogStreamStatus(status, language).lastError}</span>
        : !workspace && catalogStreamStatus(status, language).lastProgressAt ? <span className="online-catalog__sync-status">마지막 갱신 {displayDateTime(catalogStreamStatus(status, language).lastProgressAt!)}{catalogStreamStatus(status, language).lastAdded > 0 ? ` · 신규 ${catalogStreamStatus(status, language).lastAdded.toLocaleString()}개` : ""}</span>
        : !workspace && <span className="online-catalog__sync-status">아직 갱신 기록이 없습니다</span>}
    </div>}
    {message && <Toast onDismiss={() => setMessage(null)}>{message}</Toast>}
    <div className="online-catalog__workspace">
    <div ref={gridScroll} tabIndex={0} className="manga-browser__content online-catalog__content">
      <div className="online-catalog__frame" style={{ display: "contents" }} inert={!active || loading || requestedSource === "local" || requestedSource === "somi"}>
      {loadError && !results ? <EmptyState title="온라인 카탈로그를 불러오지 못했습니다" />
        : !status ? <MangaSkeletonGrid />
        : !status.installed ? <EmptyState title="온라인 카탈로그 없음">
          <p>기존 VCK 폴더 데이터를 가져오면 Lakomics에서 단독 사용 가능</p>
          <Button onClick={() => void importCatalog()} disabled={loading}>VCK 데이터 가져오기</Button>
        </EmptyState>
        : loading && !results ? <MangaSkeletonGrid />
        : results?.works.length === 0 ? <EmptyState title="검색 결과 없음" hint="다른 제목이나 태그로 검색" />
        : results && <>
          <div className="manga-grid">
            {results.works.map((work) => <OnlineCatalogCard
              key={`${work.provider}:${work.groupId}`}
              work={work}
              opening={reading || loading}
              selected={detailOpen && detailGroup?.provider === work.provider && detailGroup.groupId === work.groupId}
              bookmarkPending={bookmarkPendingKeys.has(catalogIdentityKey(work))}
              onOpen={cardOpen}
              onRead={cardRead}
              onBookmark={displayedView.current?.scope === "bookmarked" ? undefined : cardBookmark}
            />)}
          </div>
          {loadingMore && <MangaSkeletonGrid more />}
          <div ref={moreSentinel} className="online-catalog__more-sentinel" aria-hidden="true" />
          {/* Counts and appended pages are background work, not initial area readiness. */}
          <footer className="online-catalog__list-end">
            {/* The header already states a complete count; the footer only shows paging progress. */}
            {totalCount === null || results.works.length < totalCount ? <span>{totalCount === null ? `${results.works.length.toLocaleString()}개` : `${results.works.length.toLocaleString()} / ${totalCount.toLocaleString()}`}</span> : null}
            {moreAvailable && !loadingMore && (loadMoreFailed || !autoLoadSupported) && <Button size="sm" variant="quiet" disabled={searchPending} onClick={() => void loadMore()}>더 불러오기</Button>}
          </footer>
        </>}
      </div>
    </div>
    <Scrubber input="pointer" scrollRef={gridScroll} total={results?.works.length ?? 0} sort={scrubberSort} hidden={!active || loading || requestedSource === "local" || requestedSource === "somi" || detailOpen || !!viewer} onEndReached={moreAvailable ? () => { void loadMoreRef.current(); } : undefined} />
    <div ref={panelHost} className="online-catalog__panel-host">
      {!viewer && active && <OverlayPanel open={detailOpen} title="상세" ariaLabel="망가 상세" closeLabel="상세 닫기" width={380} returnFocusRef={detailReturnFocus}
        onOpenChange={(open) => { if (!open) closeDetail(); }} actions={detailGroup && detailGroup.versionCount >= 2 && <span onKeyDown={(event) => {
          // Escape belongs to the portalled menu before the panel beneath it.
          if (event.key === "Escape" && event.target instanceof Element && event.target.closest("[role='menu']")) event.stopPropagation();
        }}><Menu label="상세 더보기" align="end"
          disabled={Boolean(openingWorkKey)} trigger={<EllipsisHorizontalIcon aria-hidden="true" />} items={[
            { id: "representative", label: "대표 판본 바꾸기", onSelect: () => setEditions(detailGroup) },
          ]} /></span>}>
        {detail && <div inert={Boolean(openingWorkKey) || !detailOpen} aria-busy={Boolean(openingWorkKey)}>
          <MangaDetail detail={{ ...detail, thumbnailUrl: detail.thumbnailUrl ? nativeMediaUrl(detail.thumbnailUrl) : null }} privacyMode={privacyMode}
            bookmarkPending={bookmarkPendingKeys.has(catalogIdentityKey(detail))} reading={reading}
            blockedTags={blockedTags} onTagBlock={(tag, blocked) => void blockTag(tag, blocked)}
            onBookmark={(bookmarked) => void bookmarkDetail(bookmarked)} onTagSearch={searchTag} onRead={() => void readDetail()}
            editionCount={detailGroup?.versionCount ?? 0} editions={(detailEditions?.works ?? []).map(edition => ({ ...edition,
              thumbnailUrl: edition.thumbnailUrl ? nativeMediaUrl(edition.thumbnailUrl) : null, language: editionQuery.current?.language ?? language }))}
            editionsLoading={editionsLoading} editionsError={editionsError}
            hasMoreEditions={Boolean(detailEditions && (detailEditions.page + 1) * detailEditions.pageSize < detailEditions.totalCount)}
            onEdition={(edition) => void openDetail(edition, detailGroup)} onMoreEditions={() => void loadMoreDetailEditions()} />
        </div>}
      </OverlayPanel>}
    </div>
    </div>
    {editions && <CatalogEditionsDialog work={editions} language={language} revealBlocked={revealBlocked}
      onClose={() => setEditions(null)} onOpen={(work) => { const group = editions; setEditions(null); void openDetail(work, group); }}
      onRepresentativeChange={async () => { clearViewCache(); await refreshSearch.current(); }} />}
    {viewer && <PageViewer
      title={viewer.title}
      pageUrls={viewer.pageUrls}
      totalPages={viewer.totalPages}
      initialPage={viewer.initialPage}
      artist={viewer.artist}
      bookmark={viewerBookmark}
      onRetryPage={async () => {
        const owner = viewer;
        const ownerIdentity = { provider: owner.provider, providerWorkId: owner.providerWorkId };
        const ownerKey = catalogIdentityKey(ownerIdentity);
        readerCache.current.delete(ownerKey);
        if (readerPrefetch.current?.key === ownerKey) cancelReaderPrefetch();
        const gallery = await gateway.resolveOnlineCatalogWork(ownerIdentity);
        if (mounted.current) lruSet(readerCache.current, ownerKey, gallery, READER_CACHE_LIMIT);
        setViewer(current => current === owner ? { ...current, pageUrls: gallery.pageUrls } : current);
      }}
      onClose={closeViewer}
    />}
  </section>;
}

function catalogSortLabel(sort: CatalogSort): string {
  return sort === "bookmarkAdded" ? BOOKMARK_SORT_OPTIONS[1].label : sort === "views" ? "조회순" : sort === "hotDay" ? "오늘 인기" : sort === "hotWeek" ? "주간 인기" : sort === "hotMonth" ? "월간 인기" : "최신순";
}

// Same words as the detail panel's tag groups (MangaDetail).
const NAMESPACE_LABELS: Record<string, string> = {
  artist: "작가", group: "그룹", language: "언어", parody: "원작", series: "시리즈",
  character: "등장인물", female: "여성", male: "남성", mixed: "혼합", other: "기타",
  misc: "기타", reclass: "분류", cosplayer: "코스플레이어", location: "장소", temp: "임시",
};
/** Short namespaces the search reads (`a:` is `artist:`), offered while the field is empty. */
const NAMESPACE_SHORTCUTS: [string, string][] = [
  ["a", "artist"], ["g", "group"], ["p", "parody"], ["c", "character"], ["f", "female"], ["m", "male"], ["o", "other"],
];

function namespaceLabel(namespace: string): string {
  return NAMESPACE_LABELS[namespace] ?? namespace;
}

/** A suggestion as read: its namespace in words, the Korean name when there is one, else the tag with spaces. */
function suggestionParts(suggestion: CatalogSuggestion): { namespace: string; name: string; original: string | null } {
  const colon = suggestion.value.indexOf(":");
  const namespace = colon > 0 ? suggestion.value.slice(0, colon) : "";
  const tag = (colon > 0 ? suggestion.value.slice(colon + 1) : suggestion.value).replace(/_/g, " ");
  const label = suggestion.label.startsWith(`${namespace}:`) ? suggestion.label.slice(namespace.length + 1) : suggestion.label;
  // A translated label may list alternative names (`후지마루 리츠카|구다오`).
  const translated = suggestion.label !== suggestion.value ? label.split("|").map(part => part.trim()).filter(Boolean).join(" · ") : "";
  return { namespace: namespace ? namespaceLabel(namespace) : "태그", name: translated || tag, original: translated ? tag : null };
}

/** The typed text without its namespace (`f:futa` marks `futa`), with tag underscores read as spaces. */
function tagNeedle(query: string): string {
  const text = query.trim();
  return (text.includes(":") ? text.slice(text.indexOf(":") + 1) : text).replace(/_/g, " ");
}

function Marked({ text, query }: { text: string; query: string }) {
  return <>{matchedSpans(text, query).map((span, index) => span.matched ? <mark key={index}>{span.text}</mark> : span.text)}</>;
}
