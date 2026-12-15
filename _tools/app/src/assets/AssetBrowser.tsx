import { displayDate } from "../shared/displayDate";
import { DURATION_BOUNDS, type AssetDurationFilter } from "../shared/assetDurationFilter";
import { useAssetContextTarget } from "./useAssetContextTarget";
import { pcPerfEnabled, pcFolderReady, pcFolderScope } from "../shared/pcPerfLog";
import { useCoalescedRefreshVersion } from "../shared/useCoalescedRefreshVersion";
import { libraryContextHandlers } from "./libraryContextItems";
import { MoveToFolder } from "./MoveToFolder";
import { AssetOrganizer } from "../characters/AssetOrganizer";
import { bindMenuItems, imageActionDefs, uniqueSources } from "../shared/contextActions";
import { useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { AreaPainted } from "../shared/motion/AreaSwitch";
import { FolderIcon, FunnelIcon, UserGroupIcon } from "@heroicons/react/24/outline";
import { ASSET_PAGE_SIZE } from "../library/constants";
import { useLibrary } from "../library/LibraryContext";
import { commandErrorMessage } from "../library/errorMessage";
import type { AlbumEntry, AssetAspectFilter, AssetCursor, AssetMediaFilter, AssetQuery, AssetSort, AssetSummary, AssetView, ClassificationEntry, CollectionSummary, LibraryGateway } from "../library/types";
import { Badge } from "../shared/ui/Badge";
import { Button } from "../shared/ui/Button";
import { ContextMenu, type ContextMenuItem } from "../shared/ui/ContextMenu";
import { viewFilterEmptyTitle, viewFilterLabel } from "../shared/viewFilterLabel";
import { EmptyState } from "../shared/ui/EmptyState";
import { Skeleton } from "../shared/ui/Skeleton";
import { Toast } from "../shared/ui/Toast";
import { useAutoDismiss } from "../shared/ui/useAutoDismiss";
import type { InternalDragPayload } from "../shared/interaction/pointerDrag";
import { useArtistGateway, useArtistRevision } from "../artists/artistStore";
import { AssignArtistDialog } from "../artists/AssignArtistDialog";
import { useArtistScopeChrome } from "../artists/ArtistPage";
import { isUnknownArtist } from "../artists/types";
import { AutoTagFilterBadges } from "../autotags/AutoTagFilterBadges";
import { clearAutoTagFilter, hasAutoTagFilter, useAutoTagFilter } from "../autotags/autoTagFilter";
import { useInfoPanelPreference } from "./useInfoPanelPreference";
import { isDateSort, useDateGrouping } from "./galleryDateGrouping";
import { galleryFirstScreen, AssetGallery, tileThumbnailUrl } from "./AssetGallery";
import { folderMoveScope } from "./FolderWave";
import { cancelSegmentSwap, swapSegment } from "../shared/motion/viewSwap";
import { preloadImages } from "../shared/motion/viewportImages";
import { shareAssetSummaries } from "./shareAssetSummaries";
import { AssetInfoPanel } from "./AssetInfoPanel";
import { AssetInspector } from "./AssetInspector";
import { useGraphite } from "../layout/AppShell";
import { GalleryStatus } from "./GalleryStatus";
import { AssetToolbar, MEDIA_OPTIONS } from "./AssetToolbar";
import { visibleTileRect, type TileRect } from "../shared/viewer/useViewerMotion";
import { AssetViewer } from "./AssetViewer";
import { CharacterAssignToast, markAssignedTiles, type CharacterAssignNoticeState } from "./characterAssignNotice";
import { SelectionBar } from "./SelectionBar";
import { thumbnailUrl } from "./mediaUrl";
import { folderPreviewCache, rememberFolderPreview } from "./folderPreviewCache";
import { AssetStableImage as StableImage } from "../privacy/AssetImage";
import { characterPickerSeriesId } from "./characterPickerScope";
import { characterExtrasApi } from "../characters/extrasApi";
import { NewManualCharacter } from "../characters/NewManualCharacter";
import { CharacterAssignPicker } from "../characters/CharacterAssignPicker";
import { moveAssetsToCharacters, type CharacterTarget } from "../characters/api";
import { characterHubApi, type CharacterGroup, type CharacterHubApi, type CharacterSeries } from "../characters/hubApi";
import { applySelectionGesture, emptySelection, focusAsset, moveSelectionFocus, reconcileSelection, selectAllLoaded, type SelectionGesture, type SelectionState } from "./selection";
import { sortFolders } from "../classification/buildTree";
import { FolderFilterControl, FolderShelf } from "./FolderShelf";
import { SegmentedControl } from "../shared/ui/SegmentedControl";
import { BrowsePath, ShelfDropContext } from "./BrowseHeader";
import { BrowseFilters, ShelfTools } from "../shared/ui/BrowseLayout";
import { descriptionSearchError, searchDescription } from "./descriptionSearch";
import { prefetchedRead, publishAssetFolderFilters } from "./folderPrefetch";
import type { AutoTagFilter } from "../autotags/types";

/** The first-page query of a view; a hover prefetch builds the switch's exact request through it. */
export function assetQueryBase(view: AssetView, { directOnly, mediaFilter, aspectFilter, durationFilter = "all", sort, randomPivot, autoTags }: {
  durationFilter?: AssetDurationFilter; directOnly: boolean; mediaFilter: AssetMediaFilter; aspectFilter: AssetAspectFilter; sort: AssetSort; randomPivot: string | null; autoTags: AutoTagFilter | null;
}): Omit<AssetQuery, "after"> {
  const filterable = view.kind === "classification" || view.kind === "unsorted" || view.kind === "album" || view.kind === "creator";
  const savedDay = view.kind === "classification" ? view.savedDay : undefined;
  if (savedDay) { mediaFilter = "images"; aspectFilter = "all"; autoTags = null; }
  const bounds = filterable && mediaFilter !== "images" ? DURATION_BOUNDS[durationFilter] : {};
  return { ...(bounds.min !== undefined ? { durationMsMin: bounds.min } : {}), ...(bounds.max !== undefined ? { durationMsMax: bounds.max } : {}), classificationId: view.kind === "classification" ? view.classificationId : null, albumId: view.kind === "album" ? view.albumId : null, collectionId: view.kind === "collection" ? view.collectionId : null, creatorKey: view.kind === "creator" ? view.creatorKey : null, directOnly: view.kind === "classification" && Boolean(view.classificationId) && !view.characterId && !view.characterGroupId ? directOnly : false, unclassifiedOnly: view.kind === "unsorted", mediaKind: filterable && mediaFilter !== "all" ? mediaFilter : null, aspectRatio: filterable && aspectFilter !== "all" ? aspectFilter : null, sort, randomPivot: sort === "random" ? randomPivot : null, collectedRange: savedDay ?? null, ...(autoTags ? { autoTags } : {}), limit: ASSET_PAGE_SIZE };
}

export type AssetBrowserStatus = { loadedCount: number; totalCount?: number; selectedAsset: AssetSummary | null; loading: boolean };
type Props = { durationFilter?: AssetDurationFilter; onDurationFilterChange?: (value: AssetDurationFilter) => void; classificationOrderIds?: string[]; onReorderFolders?: (parentId: string, ids: string[]) => Promise<void>; navigationMemory?: AssetNavigationMemory; onReviewVideos?: (assetIds: string[]) => void; galleryLayout?: "masonry" | "justified"; onGalleryLayoutChange?: (layout: "masonry" | "justified") => void; view: AssetView; onViewChange?: (view: AssetView) => void; classifications: ClassificationEntry[]; characterTargets?: CharacterTarget[]; characterGroups?: CharacterGroup[]; characterSeries?: CharacterSeries[]; characterExtras?: CharacterTarget[]; onCharactersChanged?: () => void; albums?: AlbumEntry[]; collections?: CollectionSummary[]; onCollectionsChanged?: () => void; onMembershipChanged?: () => void; sort: AssetSort; metadataVisible: boolean; privacyMode: boolean; onPrivacyModeChange: (privacyMode: boolean) => void; thumbnailRowHeight?: number; refreshVersion: number; clearSelectionRequest?: number; requestedAsset?: AssetSummary | null; onRequestedAssetHandled?: () => void; onSortChange: (sort: AssetSort) => void; onMetadataVisibleChange: (visible: boolean) => void; onThumbnailRowHeightChange?: (height: number) => void; onStatusChange: (status: AssetBrowserStatus) => void; folderShelfApi?: Pick<CharacterHubApi, "seriesFolders">; onPointerDragStart?: (payload: InternalDragPayload, event: React.PointerEvent<HTMLElement>) => void; onPointerDragMove?: (event: React.PointerEvent<HTMLElement>) => void; onPointerDragEnd?: (event: React.PointerEvent<HTMLElement>) => void; onPointerDragCancel?: (event: React.PointerEvent<HTMLElement>) => void; /** 내용 검색 검색 해제: back to the view the search was opened from. */ onExitDescriptionSearch?: () => void };
/** `noMatchQuery`: a 내용 검색 page whose query the "no match" gate turned away (not forced). */
type PageState = { sort: AssetSort; queryKey: string; items: AssetSummary[]; headCursor: AssetCursor | null; tailCursor: AssetCursor | null; totalCount: number | null; noMatchQuery?: string };
export type AssetNavigationMemory = Map<string, PageState>;
type QueryError = { queryKey: string; message: string };
const EMPTY_ASSETS: AssetSummary[] = [];

function useStyleSuggestionAssetIds(enabled: boolean) {
  const gateway = useArtistGateway();
  const revision = useArtistRevision();
  const [result, setResult] = useState<{ ids: Set<string>; totalImages: number } | null>(null);
  useEffect(() => {
    if (!enabled || !gateway) { setResult(null); return; }
    let active = true;
    let timer: number | undefined;
    const load = async () => {
      try {
        const status = await gateway.styleStatus();
        const ids: string[] = [];
        let offset = 0;
        let totalImages = 0;
        for (;;) {
          const page = await gateway.styleSuggestions(offset, 100);
          totalImages = page.totalImages;
          ids.push(...page.groups.flatMap((group) => group.candidates.map((candidate) => candidate.assetId)));
          offset += page.groups.length;
          if (page.groups.length === 0 || offset >= page.totalArtists) break;
        }
        if (active) setResult({ ids: new Set(ids), totalImages });
        if (active && status.computing) timer = window.setTimeout(() => { void load(); }, 1500);
      } catch {
        if (active) setResult({ ids: new Set(), totalImages: 0 });
      }
    };
    void load();
    return () => {
      active = false;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [enabled, gateway, revision]);
  return result;
}



export function AssetBrowser({ durationFilter = "all", onDurationFilterChange, classificationOrderIds = [], onReorderFolders, navigationMemory, onReviewVideos, galleryLayout = "masonry", onGalleryLayoutChange, view, onViewChange, classifications, characterTargets = [], characterGroups = [], characterSeries = [], characterExtras = [], onCharactersChanged = () => undefined, albums = [], collections = [], onCollectionsChanged = () => undefined, onMembershipChanged = () => undefined, sort, metadataVisible, privacyMode, onPrivacyModeChange, thumbnailRowHeight = 180, refreshVersion, clearSelectionRequest = 0, requestedAsset = null, onRequestedAssetHandled = () => undefined, onSortChange, onMetadataVisibleChange, onThumbnailRowHeightChange = () => undefined, onStatusChange, folderShelfApi = characterHubApi, onPointerDragStart, onPointerDragMove, onPointerDragEnd, onPointerDragCancel, onExitDescriptionSearch }: Props) {
  const { gateway, library } = useLibrary();
  const previewCache = folderPreviewCache(gateway, library?.root);
  const [assignOpen, setAssignOpen] = useState(false);
  const [directOnlyState, setDirectOnlyState] = useState<{ folderId: string | null; value: boolean }>({ folderId: null, value: true });
  const [mediaFilter, setMediaFilter] = useState<AssetMediaFilter>("all");
  const [aspectFilter, setAspectFilter] = useState<AssetAspectFilter>("all");
  const [page, setPage] = useState<PageState | null>(null);
  const [firstLoading, setFirstLoading] = useState(true);
  const [nextLoading, setNextLoading] = useState(false);
  const [prevLoading, setPrevLoading] = useState(false);
  const galleryRefreshVersion = useCoalescedRefreshVersion(refreshVersion, firstLoading || nextLoading || prevLoading);
  const [firstError, setFirstError] = useState<QueryError | null>(null);
  const [nextError, setNextError] = useState<QueryError | null>(null);
  const [prevError, setPrevError] = useState<QueryError | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [newAssetsAvailable, setNewAssetsAvailable] = useState(false);
  const [retryVersion, setRetryVersion] = useState(0);
  const [randomVersion, setRandomVersion] = useState(0);
  const [selectedAsset, setSelectedAsset] = useState<AssetSummary | null>(null);
  const [selection, setSelection] = useState<SelectionState>(emptySelection);
  const viewerOriginRect = useRef<TileRect | undefined>(undefined);
  const [viewerAssetId, setViewerAssetId] = useState<string | null>(null);
  const areaPainted = useContext(AreaPainted);
  const wasAreaPaintedRef = useRef(areaPainted);
  useEffect(() => {
    // Closing a Home-opened viewer switches away via AreaSwitch; once this area finishes hiding,
    // clear viewerAssetId so the hidden AssetViewer (and any playing video/Radix modal) unmounts cleanly.
    if (wasAreaPaintedRef.current && !areaPainted && viewerAssetId !== null) {
      setViewerAssetId(null);
    }
    wasAreaPaintedRef.current = areaPainted;
  }, [areaPainted, viewerAssetId]);
  const graphite = useGraphite();
  const [inspectorOpen, setInspectorOpen] = useInfoPanelPreference();
  const [batchPending, setBatchPending] = useState(false);
  const [undoAssetIds, setUndoAssetIds] = useState<string[] | null>(null);
  const [newCharacter, setNewCharacter] = useState<{ name: string; assetIds: string[] } | null>(null);
  const [characterOpen, setCharacterOpen] = useState(false);
  const [characterCounts, setCharacterCounts] = useState<Record<string, number>>({});
  const [characterNotice, setCharacterNotice] = useState<CharacterAssignNoticeState | null>(null);
  const dismissMessage = useCallback((value: null) => { setMessage(value); setUndoAssetIds(null); }, []);
  useAutoDismiss(message, dismissMessage);
  const dismissCharacterNotice = useCallback((_value: null) => setCharacterNotice(null), []);
  useAutoDismiss(characterNotice ? String(characterNotice.id) : null, dismissCharacterNotice);
  const selectedViewKeyRef = useRef<string | null>(null);
  const viewerViewKeyRef = useRef<string | null>(null);
  const requestedAssetRef = useRef<AssetSummary | null>(requestedAsset);
  const clearSelectionRequestRef = useRef(clearSelectionRequest);
  requestedAssetRef.current = requestedAsset;
  const generationRef = useRef(0);
  const characterNoticeIdRef = useRef(0);
  const nextLoadingRef = useRef(false);
  const prevLoadingRef = useRef(false);
  const randomPivotRef = useRef<string | null>(null);
  const filterable = view.kind === "classification" || view.kind === "unsorted" || view.kind === "album" || view.kind === "creator";
  if (sort === "random" && !randomPivotRef.current) randomPivotRef.current = createRandomPivot();
  useEffect(() => { if (sort !== "random") randomPivotRef.current = null; }, [sort]);
  const plainFolderId = view.kind === "classification" && view.classificationId && !view.characterId && !view.characterGroupId ? view.classificationId : null;
  const creationFolder = plainFolderId ? classifications.find(entry => entry.id === plainFolderId) : undefined;
  const scopeSeriesId = creationFolder?.isContainer ? creationFolder.id : characterPickerSeriesId(view, classifications, characterSeries);
  // All series' 기타 buckets (inside a series or a container such as 게임), so the picker finds another series' group
  // and its existing 기타 once the scope is cleared.
  const seriesExtras = useMemo(() => scopeSeriesId ? characterExtras : undefined, [characterExtras, scopeSeriesId]);
  const folderChildren = useMemo(() => plainFolderId
    ? sortFolders(classifications.filter(entry => entry.parentId === plainFolderId), classificationOrderIds)
    : [], [classifications, plainFolderId, classificationOrderIds]);
  const folderEntry = creationFolder;
  const folderParent = folderEntry?.parentId ? classifications.find(entry => entry.id === folderEntry.parentId) : undefined;
  const registered = useMemo(() => new Set(characterSeries.map(series => series.classificationId)), [characterSeries]);
  const shelfFolders = folderEntry?.isContainer ? folderChildren.filter(entry => registered.has(entry.id)) : folderChildren;
  const shelfLabel = folderEntry?.isContainer ? "시리즈" : "폴더";
  const shelfDropId = useContext(ShelfDropContext);
  const [folded, setFolded] = useState(false);
  const directOnly = directOnlyState.folderId === plainFolderId ? directOnlyState.value : true;
  const folderChildrenKey = folderChildren.map(entry => entry.id).sort().join(",");
  const [, updateFolderThumbnails] = useState(0);
  // Cache eviction must not remove a cover already displayed in the current shelf.
  const folderThumbnails = useMemo(() => new Map(previewCache.thumbnails), [previewCache, plainFolderId]);
  useEffect(() => {
    setDirectOnlyState(current => current.folderId === plainFolderId ? current : { folderId: plainFolderId, value: true });
  }, [plainFolderId]);
  useEffect(() => {
    if (!plainFolderId || folderChildren.length === 0) return;
    let active = true;
    const publish = (id: string, thumbnail: string | null) => {
      if (!active) return;
      rememberFolderPreview(previewCache.thumbnails, id, thumbnail);
      folderThumbnails.set(id, thumbnail);
      updateFolderThumbnails(version => version + 1);
    };
    // Touch visible covers so switching among nearby folders retains them longest.
    for (const child of folderChildren) {
      if (folderThumbnails.has(child.id)) rememberFolderPreview(previewCache.thumbnails, child.id, folderThumbnails.get(child.id)!);
    }
    void folderShelfApi.seriesFolders(plainFolderId).catch(() => []).then(result => {
      if (!active) return;
      const thumbnails = new Map((Array.isArray(result) ? result : []).map(item => [item.classificationId, item.thumbnailAssetId]));
      for (const child of folderChildren) {
        const thumbnail = thumbnails.get(child.id);
        if (thumbnail) publish(child.id, thumbnail);
      }
      // Series/character folders omitted by seriesFolders need their newest descendant image.
      // Publish each finished read without waiting for slower siblings. Errors retain the cache.
      for (const child of folderChildren.filter(child => !thumbnails.get(child.id)).slice(0, 40)) {
        void gateway.listAssets({ classificationId: child.id, albumId: null, collectionId: null, directOnly: false, unclassifiedOnly: false, mediaKind: "images", aspectRatio: null, sort: "newest", randomPivot: null, after: null, limit: 1 })
          .then(page => publish(child.id, page.items[0]?.id ?? null), () => undefined);
      }
    });
    return () => { active = false; };
    // folderChildren is keyed by folderChildrenKey.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [folderChildren.length, folderChildrenKey, folderShelfApi, gateway, previewCache, plainFolderId, refreshVersion]);
  const styleSuggestionsOnly = view.kind === "creator" && isUnknownArtist(view.creatorKey) && view.styleSuggestionsOnly === true;
  const styleSuggestionAssets = useStyleSuggestionAssetIds(styleSuggestionsOnly);
  const autoTagFilter = useAutoTagFilter();
  // 내용 검색 ranks every image by the description; the rank order is the order, so sort and tag filters do not apply.
  const descriptionQuery = view.kind === "description_search" ? view.query : null;
  const descriptionForce = view.kind === "description_search" && view.force === true;
  const savedDay = view.kind === "classification" ? view.savedDay : undefined;
  const autoTagFiltered = !savedDay && hasAutoTagFilter(autoTagFilter) && descriptionQuery === null;
  const querySort: AssetSort = descriptionQuery === null ? sort : "newest";
  const queryBase = useMemo<Omit<AssetQuery, "after">>(() => assetQueryBase(view, { directOnly, mediaFilter, aspectFilter, durationFilter, sort: querySort, randomPivot: randomPivotRef.current, autoTags: autoTagFiltered ? autoTagFilter : null }), [durationFilter, aspectFilter, autoTagFilter, autoTagFiltered, directOnly, querySort, mediaFilter, randomVersion, view]);
  // A hover prefetch of another plain folder builds the query this browser would read for it.
  useEffect(() => publishAssetFolderFilters(() => ({ mediaFilter, aspectFilter, durationFilter, randomPivot: randomPivotRef.current })), [mediaFilter, aspectFilter, durationFilter]);
  // The summary read uses the all-assets query; the description only keys the page.
  const queryKey = descriptionQuery === null ? JSON.stringify(queryBase) : JSON.stringify({ ...queryBase, descriptionQuery, ...(descriptionForce ? { descriptionForce } : {}) });
  useEffect(() => setNewAssetsAvailable(false), [queryKey]);
  const viewKey = view.kind === "classification" ? `classification:${view.classificationId}` : view.kind === "album" ? `album:${view.albumId}` : view.kind === "collection" ? `collection:${view.collectionId}` : view.kind === "creator" ? `creator:${view.creatorKey}:${view.styleSuggestionsOnly ? "suggested" : "all"}` : view.kind === "description_search" ? `description:${view.query}${view.force ? ":force" : ""}` : view.kind;
  const activePage = page?.queryKey === queryKey ? page : null;
  const rawItems = activePage?.items ?? EMPTY_ASSETS;
  const items = styleSuggestionsOnly
    ? styleSuggestionAssets ? rawItems.filter((asset) => styleSuggestionAssets.ids.has(asset.id)) : EMPTY_ASSETS
    : rawItems;
  const itemIds = useMemo(() => items.map((asset) => asset.id), [items]);
  const pageRef = useRef(activePage);
  pageRef.current = activePage;
  // The committed page on screen (also while the next query loads), for the search/filter swap.
  const shownPageRef = useRef(page);
  shownPageRef.current = page;
  const resultsRef = useRef<HTMLDivElement>(null);
  const perfHostRef = useRef<HTMLElement>(null);
  const searchSwapOwner = useRef({}).current;
  const privacyModeRef = useRef(privacyMode); privacyModeRef.current = privacyMode;
  useEffect(() => () => cancelSegmentSwap(searchSwapOwner), [searchSwapOwner]);
  const headCursor = activePage?.headCursor ?? null;
  const tailCursor = activePage?.tailCursor ?? null;
  const currentFirstError = firstError?.queryKey === queryKey ? firstError.message : null;
  const currentNextError = nextError?.queryKey === queryKey ? nextError.message : null;
  const currentPrevError = prevError?.queryKey === queryKey ? prevError.message : null;
  const refresh = useCallback(() => setRetryVersion((value) => value + 1), []);
  useEffect(() => {
    if (!page || !navigationMemory) return;
    // Display-only snapshots: mutations and paging always use a freshly read page.
    navigationMemory.delete(page.queryKey);
    navigationMemory.set(page.queryKey, { ...page, items: page.items.slice(0, 200) });
    while (navigationMemory.size > 8) navigationMemory.delete(navigationMemory.keys().next().value!);
  }, [page, navigationMemory]);
  useEffect(() => {
    nextLoadingRef.current = false; prevLoadingRef.current = false; setFirstLoading(true); setNextLoading(false); setPrevLoading(false); setFirstError(null); setNextError(null); setPrevError(null);
    const generation = ++generationRef.current;
    const request = { ...queryBase, after: null, aroundDate: null };
    const retained = pageRef.current;
    const load = async () => {
      if (descriptionQuery !== null) return loadDescriptionPage(gateway, descriptionQuery, descriptionForce, request);
      if (!retained?.items.length || !gateway.refreshAssets) return prefetchedRead(gateway, "listAssets", request, () => gateway.listAssets(request));
      const first = retained.headCursor === null ? await gateway.listAssets(request) : null;
      const refreshed = new Map<string, AssetSummary>();
      for (let offset = 0; offset < retained.items.length; offset += 500) {
        if (generation !== generationRef.current) return null;
        const batch = await gateway.refreshAssets(request, retained.items.slice(offset, offset + 500).map(asset => asset.id));
        for (const asset of batch) refreshed.set(asset.id, asset);
      }
      let items = retained.items.flatMap(asset => { const fresh = refreshed.get(asset.id); return fresh ? [fresh] : []; });
      if (!items.length) return first ?? gateway.listAssets(request);
      if (generation !== generationRef.current) return null;
      if (first) {
        const overlap = first.items.some(asset => refreshed.has(asset.id));
        setNewAssetsAvailable(!overlap && first.items.length > 0);
        if (overlap) {
          const retainedIds = new Set(retained.items.map(asset => asset.id));
          const freshItems = first.items.filter(asset => !retainedIds.has(asset.id) || refreshed.has(asset.id))
            .map(asset => refreshed.get(asset.id) ?? asset);
          const freshIds = new Set(freshItems.map(asset => asset.id));
          items = [...freshItems, ...items.filter(asset => !freshIds.has(asset.id))];
        }
      }
      if (queryBase.sort !== "random") items.sort((a, b) => {
        if (queryBase.sort === "favorites" && a.favorite !== b.favorite) return Number(b.favorite) - Number(a.favorite);
        const order = a.collectedAt.localeCompare(b.collectedAt) || a.id.localeCompare(b.id);
        return queryBase.sort === "oldest" ? order : -order;
      });
      return { items, previousCursor: retained.headCursor, nextCursor: retained.tailCursor, totalCount: first?.totalCount ?? retained.totalCount };
    };
    void load().then(async (result) => {
      if (!result) return;
      if (generation !== generationRef.current) return;
      const items = shareAssetSummaries(retained?.items ?? EMPTY_ASSETS, result.items);
      const turnedAway = (result as { noMatchQuery?: string }).noMatchQuery;
      const commit = () => {
        if (generation !== generationRef.current) return;
        setPage({ sort: queryBase.sort, queryKey, items, headCursor: result.previousCursor ?? null, tailCursor: result.nextCursor, totalCount: result.totalCount ?? null, ...(turnedAway !== undefined ? { noMatchQuery: turnedAway } : {}) });
        setSelectedAsset((selected) => reconcileAsset(selected, selectedViewKeyRef.current, viewKey, items));
        setViewerAssetId((assetId) => requestedAssetRef.current?.id === assetId ? assetId : reconcileAssetId(assetId, viewerViewKeyRef.current, viewKey, items));
      };
      // A search or tag filter applied or cleared in the same place: the old results stay painted
      // until the new first screen's thumbnails decode (capped), then one view swap shows them.
      const shown = shownPageRef.current;
      if (!shown?.items.length || !searchChanged(shown.queryKey, queryKey)) { commit(); return; }
      if (!privacyModeRef.current) await preloadImages(items.slice(0, SEARCH_SWAP_THUMBNAILS).map(asset => tileThumbnailUrl(asset)));
      if (generation !== generationRef.current) return;
      swapSegment(searchSwapOwner, { target: resultsRef.current, commit });
    }).catch((error: unknown) => { if (generation === generationRef.current) setFirstError({ queryKey, message: descriptionQuery !== null ? descriptionSearchError(error) : commandErrorMessage(error, "자산을 불러오지 못했습니다.") }); }).finally(() => { if (generation === generationRef.current) setFirstLoading(false); });
    return () => { ++generationRef.current; };
  }, [gateway, queryKey, galleryRefreshVersion, retryVersion, view.kind, viewKey]);
  const totalAssets = activePage?.totalCount ?? undefined;
  useEffect(() => onStatusChange({ loadedCount: items.length, totalCount: totalAssets, selectedAsset, loading: firstLoading || nextLoading || prevLoading }), [firstLoading, items.length, nextLoading, onStatusChange, prevLoading, selectedAsset, totalAssets]);
  useEffect(() => {
    setSelection((current) => reconcileSelection(current, itemIds));
  }, [itemIds]);
  useEffect(() => {
    setSelection(emptySelection());
    setSelectedAsset(null);
  }, [viewKey]);
  useEffect(() => {
    if (!requestedAsset) return;
    viewerViewKeyRef.current = null;
    setViewerAssetId(requestedAsset.id);
  }, [requestedAsset]);
  useEffect(() => {
    if (selection.ids.size === 0) setCharacterOpen(false);
  }, [selection.ids.size]);
  useEffect(() => {
    if (!characterOpen) return;
    const close = (event: PointerEvent) => {
      if (!(event.target instanceof Element) || !event.target.closest(".asset-selection-bar__character")) setCharacterOpen(false);
    };
    document.addEventListener("pointerdown", close, true);
    return () => document.removeEventListener("pointerdown", close, true);
  }, [characterOpen]);
  const loadNextPage = useCallback((retry = false) => {
    if (!activePage || !tailCursor || nextLoadingRef.current || (currentNextError && !retry)) return;
    const generation = generationRef.current; const cursor = tailCursor; nextLoadingRef.current = true; setNextLoading(true); setNextError(null);
    void gateway.listAssets({ ...queryBase, after: cursor, aroundDate: null }).then((result) => {
      if (generation !== generationRef.current) return;
      setPage((current) => {
        if (current?.queryKey !== queryKey) return current;
        const existing = new Set(current.items.map((asset) => asset.id));
        const fresh = result.items.filter((asset) => !existing.has(asset.id));
        // A terminal page can contain only overlap; it still ends pagination.
        if (fresh.length === 0) return result.nextCursor === null ? { ...current, tailCursor: null } : current;
        return { sort: queryBase.sort, queryKey, items: [...current.items, ...fresh], headCursor: current.headCursor, tailCursor: result.nextCursor, totalCount: result.totalCount ?? current.totalCount };
      });
    }).catch((error: unknown) => { if (generation === generationRef.current) setNextError({ queryKey, message: commandErrorMessage(error, "다음 자산을 불러오지 못했습니다.") }); }).finally(() => { if (generation === generationRef.current) { nextLoadingRef.current = false; setNextLoading(false); } });
  }, [activePage, currentNextError, gateway, queryBase, queryKey, tailCursor]);
  const loadPrevPage = useCallback((retry = false) => {
    if (!activePage || !headCursor || prevLoadingRef.current || (currentPrevError && !retry)) return;
    const generation = generationRef.current; const cursor = headCursor; prevLoadingRef.current = true; setPrevLoading(true); setPrevError(null);
    void gateway.listAssets({ ...queryBase, after: null, before: cursor, aroundDate: null }).then((result) => { if (generation !== generationRef.current) return; setPage((current) => { if (current?.queryKey !== queryKey) return current; const existing = new Set(current.items.map((asset) => asset.id)); const fresh = result.items.filter((asset) => !existing.has(asset.id)); if (fresh.length === 0) return current; return { sort: queryBase.sort, queryKey, items: [...fresh, ...current.items], headCursor: result.previousCursor ?? null, tailCursor: current.tailCursor, totalCount: result.totalCount ?? current.totalCount }; }); }).catch((error: unknown) => { if (generation === generationRef.current) setPrevError({ queryKey, message: commandErrorMessage(error, "이전 자산을 불러오지 못했습니다.") }); }).finally(() => { if (generation === generationRef.current) { prevLoadingRef.current = false; setPrevLoading(false); } });
  }, [activePage, currentPrevError, gateway, queryBase, queryKey, headCursor]);
  useEffect(() => {
    if (!styleSuggestionsOnly || !styleSuggestionAssets || !activePage || items.length > 0 || !tailCursor || nextLoadingRef.current) return;
    loadNextPage();
  }, [activePage, items.length, loadNextPage, styleSuggestionAssets, styleSuggestionsOnly, tailCursor]);
  const reshuffle = () => { randomPivotRef.current = createRandomPivot(); setRandomVersion((value) => value + 1); };
  const selectWithGesture = (asset: AssetSummary, gesture: SelectionGesture) => {
    const next = applySelectionGesture(selection, itemIds, asset.id, gesture);
    setSelection(next);
    selectedViewKeyRef.current = next.ids.size > 0 ? viewKey : null;
    setSelectedAsset(next.ids.has(asset.id) ? asset : items.find((item) => next.ids.has(item.id)) ?? null);
  };
  const focusAssetOnly = (asset: AssetSummary, preserveSelection = false) => {
    if (preserveSelection) {
      setSelection(previous => ({ ...previous, focusId: asset.id, anchorId: previous.anchorId ?? asset.id }));
      return;
    }
    const next = focusAsset(selection, itemIds, asset.id);
    setSelection(next);
    selectedViewKeyRef.current = null;
    setSelectedAsset(null);
    // A click only picks the asset; 정보 stays as the user left it (i or 보기 › 정보) and follows the pick (user, 2026-09-29).
  };
  const clearSelection = () => {
    setSelection(emptySelection());
    selectedViewKeyRef.current = null;
    setSelectedAsset(null);
  };
  useEffect(() => {
    if (clearSelectionRequestRef.current === clearSelectionRequest) return;
    clearSelectionRequestRef.current = clearSelectionRequest;
    clearSelection();
  }, [clearSelectionRequest]);
  const resetFilterNavigation = () => {
    clearSelection();
  };
  const changeMediaFilter = (next: AssetMediaFilter) => {
    resetFilterNavigation();
    setMediaFilter(next);
    if (next === "images") onDurationFilterChange?.("all");
  };
  const changeDurationFilter = (next: AssetDurationFilter) => {
    resetFilterNavigation();
    onDurationFilterChange?.(next);
  };
  const changeAspectFilter = (next: AssetAspectFilter) => {
    resetFilterNavigation();
    setAspectFilter(next);
  };
  const selectAll = () => {
    const next = selectAllLoaded(selection, itemIds);
    setSelection(next);
    selectedViewKeyRef.current = next.ids.size > 0 ? viewKey : null;
    setSelectedAsset((current) => current && next.ids.has(current.id) ? current : items[0] ?? null);
  };
  const moveFocus = (delta: number, extend: boolean) => {
    const next = moveSelectionFocus(selection, itemIds, delta, extend);
    setSelection(next);
    selectedViewKeyRef.current = next.ids.size > 0 ? viewKey : null;
    setSelectedAsset(items.find((item) => item.id === next.focusId) ?? null);
  };
  const selectedIds = itemIds.filter((id) => selection.ids.has(id));
  const selectedAssets = items.filter((asset) => selection.ids.has(asset.id));
  const focusedAsset = selection.focusId ? items.find((asset) => asset.id === selection.focusId) ?? null : null;
  const contextTarget = useAssetContextTarget(items, selection, viewKey);
  const inspectorAssets = contextTarget.infoAssets ?? (selectedAssets.length > 0 ? selectedAssets : focusedAsset ? [focusedAsset] : EMPTY_ASSETS);
  const openCharacterPicker = (asset?: AssetSummary) => {
    if (characterOpen) return;
    if (selectedIds.length === 0 && asset) selectWithGesture(asset, { toggle: false, range: false });
    if (gateway.characterSidebarCounts) void gateway.characterSidebarCounts().then(result => setCharacterCounts(result.targets)).catch(() => setCharacterCounts({}));
    setCharacterOpen(true);
  };
  const toggleCharacterPicker = () => characterOpen ? setCharacterOpen(false) : openCharacterPicker();
  const updateAssetSummary = (updated: AssetSummary) => {
    setPage((current) => current ? {
      ...current,
      items: current.items.map((item) => item.id === updated.id ? updated : item),
    } : current);
    setSelectedAsset((current) => current?.id === updated.id ? updated : current);
  };
  const setVideoThumbnailFromFrame = async (asset: AssetSummary, timeMs: number) => {
    if (!gateway.setVideoThumbnailFromFrame) return;
    try {
      updateAssetSummary(await gateway.setVideoThumbnailFromFrame(asset.id, timeMs));
      setUndoAssetIds(null);
      setMessage("이 프레임을 썸네일로 지정했습니다.");
    } catch (error) {
      setMessage(commandErrorMessage(error, "썸네일을 바꾸지 못했습니다."));
    }
  };
  const runBatch = async (operation: () => Promise<void>, failureMessage: string, targetIds = selectedIds) => {
    if (batchPending || targetIds.length === 0) return false;
    setBatchPending(true);
    setUndoAssetIds(null);
    try {
      await operation();
      refresh();
      return true;
    } catch (error) {
      setMessage(commandErrorMessage(error, failureMessage));
      return false;
    } finally {
      setBatchPending(false);
    }
  };
  const changeMembership = (operation: () => Promise<void>, targetIds = selectedIds) => void (async () => {
    if (await runBatch(operation, "분류를 변경하지 못했습니다.", targetIds)) onMembershipChanged();
  })();
  const toggleFavorite = (asset: AssetSummary) => void (async () => {
    try {
      await gateway.setAssetFavorite(asset.id, !asset.favorite);
      refresh();
      onMembershipChanged();
    } catch (error) {
      setMessage(commandErrorMessage(error, "좋아요를 변경하지 못했습니다."));
    }
  })();
  const toggleFocusedFavorite = (asset: AssetSummary) => {
    if (selectedIds.length > 0) {
      const favorite = !selectedAssets.every((selected) => selected.favorite);
      void runBatch(() => gateway.setAssetsFavorite(selectedIds, favorite), "좋아요를 변경하지 못했습니다.").then(changed => { if (changed) onMembershipChanged(); });
      return;
    }
    toggleFavorite(asset);
  };
  const removeFromCollection = (targetIds = selectedIds) => void (async () => {
    if (view.kind !== "collection") return;
    await runBatch(() => gateway.patchAssetCollections({
      assetIds: targetIds,
      addCollectionIds: [],
      removeCollectionIds: [view.collectionId],
    }), "컬렉션에서 빼지 못했습니다.", targetIds);
  })();
  const setCover = (assetId: string) => void (async () => {
    if (view.kind !== "collection") return;
    try {
      await gateway.setCollectionCover(view.collectionId, assetId);
      onCollectionsChanged();
    } catch (error) {
      setMessage(commandErrorMessage(error, "대표 이미지를 지정하지 못했습니다."));
    }
  })();
  const trashAssets = (assetIds: string[]) => void (async () => {
    const succeeded = await runBatch(() => gateway.trashAssets(assetIds), "자산을 휴지통으로 이동하지 못했습니다.", assetIds);
    if (succeeded) {
      setUndoAssetIds(assetIds);
      setMessage(`${assetIds.length}개 자산을 휴지통으로 이동했습니다.`);
      onMembershipChanged();
    }
  })();
  const trashSelection = () => trashAssets(selectedIds.length > 0 ? [...selectedIds] : focusedAsset ? [focusedAsset.id] : []);
  const assignCharactersToAssets = async (assetIds: string[], targets: CharacterTarget[], clearCurrentSelection = false) => {
    if (batchPending || assetIds.length === 0 || targets.length === 0) return;
    setBatchPending(true); setUndoAssetIds(null); setMessage(null);
    try {
      const moved = await moveAssetsToCharacters(targets.map(target => ({ targetId: target.id, expectedFingerprint: target.fingerprint })), assetIds);
      const first = targets[0]!.role === "extras" ? { ...targets[0]!, displayName: "기타" } : targets[0]!;
      markAssignedTiles(assetIds, first.displayName);
      setCharacterNotice({ id: ++characterNoticeIdRef.current, count: moved, target: first });
      if (clearCurrentSelection) {
        setCharacterOpen(false);
        clearSelection();
      }
      refresh();
      onCharactersChanged();
    } catch (error) {
      setMessage(commandErrorMessage(error, "캐릭터에 넣지 못했습니다."));
      throw error;
    } finally {
      setBatchPending(false);
    }
  };
  const assignCharacters = (targets: CharacterTarget[]) => assignCharactersToAssets([...selectedIds], targets, true);
  const undoTrash = () => void (async () => {
    const assetIds = undoAssetIds;
    if (!assetIds || batchPending) return;
    setBatchPending(true);
    try {
      await gateway.restoreAssets(assetIds);
      setUndoAssetIds(null);
      setMessage("휴지통 이동을 취소했습니다.");
      refresh();
      onMembershipChanged();
    } catch (error) {
      setMessage(commandErrorMessage(error, "휴지통 이동을 취소하지 못했습니다."));
    } finally {
      setBatchPending(false);
    }
  })();
  // "기존 자산 열기"로 요청된 자산이 현재 페이지에 없으면 뷰어는 그 한 장만 보여 준다.
  const viewerItems = requestedAsset && !items.some((item) => item.id === requestedAsset.id) ? [requestedAsset] : items;
  const trashViewerAsset = (asset: AssetSummary) => void (async () => {
    const index = viewerItems.findIndex((item) => item.id === asset.id);
    const next = index < 0 ? undefined : viewerItems[index + 1] ?? viewerItems[index - 1];
    try {
      await gateway.trashAssets([asset.id]);
      setUndoAssetIds([asset.id]);
      setMessage("휴지통으로 이동했습니다.");
      setViewerAssetId(next?.id ?? null);
      // 휴지통으로 간 요청 자산이 남아 있으면 이후 갤러리 열기와 시리즈 뷰어가 그 자산에 묶인다.
      if (requestedAssetRef.current?.id === asset.id) onRequestedAssetHandled();
      refresh();
      onMembershipChanged();
    } catch (error) {
      setMessage(commandErrorMessage(error, "자산을 휴지통으로 이동하지 못했습니다."));
    }
  })();
  const hasActiveFilters = !savedDay && filterable && (mediaFilter !== "all" || aspectFilter !== "all" || durationFilter !== "all");
  const resetFilters = () => { changeMediaFilter("all"); changeAspectFilter("all"); changeDurationFilter("all"); };
  const resetStyleSuggestionFilter = () => {
    if (view.kind === "creator") onViewChange?.({ kind: "creator", creatorKey: view.creatorKey });
  };
  // A search/filter change keeps the shown results until its swap commits; a remembered snapshot of
  // the target query is for returning to a place, not for a search swap.
  const searchSwapping = !activePage && page !== null && searchChanged(page.queryKey, queryKey);
  const visiblePage = activePage ?? (savedDay ? navigationMemory?.get(queryKey) ?? null : !currentFirstError ? (searchSwapping ? page : navigationMemory?.get(queryKey) ?? page) : null);
  // Follow the painted page, which can still belong to the outgoing folder while loading.
  const galleryFolderPath = useMemo(() => {
    if (!visiblePage?.queryKey) return undefined;
    const query = JSON.parse(visiblePage.queryKey) as AssetQuery;
    if (query.albumId || query.collectionId || query.creatorKey || query.unclassifiedOnly) return undefined;
    const id = query.classificationId;
    const path: string[] = [];
    let entry = classifications.find(item => item.id === id);
    while (entry && !path.includes(entry.id)) {
      path.unshift(entry.id);
      entry = classifications.find(item => item.id === entry!.parentId);
    }
    return id && !path.length ? undefined : path;
  }, [visiblePage?.queryKey, classifications]);
  const viewerTotalCount = styleSuggestionsOnly ? styleSuggestionAssets?.totalImages ?? null : visiblePage?.totalCount ?? null;
  // 이미지 · 영상 switch at once: while the filtered query loads, narrow the loaded 전체 page in place.
  const narrowingLoadedPage = !activePage && visiblePage === page && page !== null && mediaFilter !== "all" && page.queryKey === JSON.stringify({ ...queryBase, mediaKind: null });
  const rawVisibleItems = narrowingLoadedPage ? page.items.filter((asset) => (asset.media.kind === "video") === (mediaFilter === "videos")) : visiblePage?.items ?? [];
  const visibleItems = styleSuggestionsOnly
    ? styleSuggestionAssets ? rawVisibleItems.filter((asset) => styleSuggestionAssets.ids.has(asset.id)) : EMPTY_ASSETS
    : rawVisibleItems;
  const openGalleryItem = (asset: AssetSummary) => {
    viewerViewKeyRef.current = viewKey;
    viewerOriginRect.current = visibleTileRect(asset.id);
    setViewerAssetId(asset.id);
  };
  const artistScope = useArtistScopeChrome(view, { onNavigate: onViewChange, privacyMode, onPlay: () => {
    const first = visibleItems[0];
    if (first) { viewerViewKeyRef.current = viewKey; setViewerAssetId(first.id); }
  } });
  const videoCompare = !!onReviewVideos && contextTarget.targetAssets.length >= 2 && contextTarget.targetAssets.length <= 100 && contextTarget.targetAssets.every(asset => asset.media.kind === "video");
  const contextItems: ContextMenuItem[] = bindMenuItems(
    imageActionDefs({ count: contextTarget.targetIds.length, targetsSelection: contextTarget.targetsSelection, busy: batchPending,
      sourceCount: uniqueSources(contextTarget.targetAssets.map(asset => asset.sourceUrl)).length, albumCount: albums.length,
      inAlbum: view.kind === "album", inCollection: view.kind === "collection", videoCompare }),
    {
      ...(videoCompare ? { "video-similarity": () => onReviewVideos([...contextTarget.targetIds]) } : {}),
      ...libraryContextHandlers({ disabled: batchPending || contextTarget.targetIds.length === 0, albums,
        sourceUrls: contextTarget.targetAssets.map(asset => asset.sourceUrl),
        onMessage: message => { setUndoAssetIds(null); setMessage(message); },
        onAlbum: id => changeMembership(() => gateway.patchAssetAlbums({ assetIds: contextTarget.targetIds, addAlbumIds: [id], removeAlbumIds: [] }), contextTarget.targetIds) }),
      "remove-album": () => view.kind === "album" && changeMembership(() => gateway.patchAssetAlbums({ assetIds: contextTarget.targetIds, addAlbumIds: [], removeAlbumIds: [view.albumId] }), contextTarget.targetIds),
      remove: () => removeFromCollection(contextTarget.targetIds),
      cover: () => setCover(contextTarget.targetIds[0]!),
      info: () => { contextTarget.showInfo(); setInspectorOpen(true); },
      trash: () => trashAssets(contextTarget.targetIds),
    },
  );
  const descriptionCount = visiblePage?.queryKey === queryKey ? visiblePage.totalCount : null;
  const descriptionAccessory = <span className="auto-tag-filters">
    {descriptionCount ? <span className="auto-tag-filters__note" role="status">관련도순 · 상위 {descriptionCount.toLocaleString("ko-KR")}장</span> : null}
    <Button variant="quiet" size="sm" onClick={onExitDescriptionSearch}>검색 해제</Button>
  </span>;
  const showNewest = () => { setPage(null); pageRef.current = null; setNewAssetsAvailable(false); refresh(); }; // no-flash-ok: 처음부터 보기 is an explicit restart
  const folderShelfIntro = view.kind === "unsorted" ? <AssetOrganizer folderlessCount={totalAssets}
    series={characterSeries} classifications={classifications} targets={characterTargets} extras={characterExtras}
    privacyMode={privacyMode} version={refreshVersion} onNavigate={onViewChange}
    onChanged={() => { refresh(); onCharactersChanged(); }} />
    : folderEntry && plainFolderId ? <>
    {shelfFolders.length > 0 && <FolderShelf
      className="browse-shelf"
      accessory={<ShelfTools label={shelfLabel} folded={folded} setFolded={setFolded} />}
      label={`${shelfLabel} ${shelfFolders.length.toLocaleString()}`}
      ariaLabel="하위 폴더"
      appearanceKey="classification-folders"
      entrance={false}
      reorder={onReorderFolders && shelfFolders.length === folderChildren.length ? { ids: shelfFolders.map(child => child.id), names: Object.fromEntries(shelfFolders.map(child => [child.id, child.name])), onReorder: ids => onReorderFolders(plainFolderId, ids) } : undefined}
      cards={shelfFolders.map(child => <article className="folder-shelf__card" key={child.id}
        data-series-drop-id={registered.has(child.id) ? child.id : undefined}
        data-drop-state={shelfDropId === child.id ? "valid" : undefined} data-order-id={child.id} data-order-kind="folder">
        <button type="button" className="folder-shelf__card-open" aria-label={`${child.name} ${registered.has(child.id) ? "시리즈" : "폴더"} 열기`} onClick={() => onViewChange?.({ kind: "classification", classificationId: child.id })}>
          {folderThumbnails.get(child.id) && !privacyMode
            ? <StableImage draggable={false} loading="lazy" src={thumbnailUrl(folderThumbnails.get(child.id)!)} alt="" />
            : <span className="folder-shelf__placeholder"><FolderIcon aria-hidden="true" />{privacyMode ? "비공개 폴더" : folderThumbnails.get(child.id) === null ? "폴더 이미지 없음" : ""}</span>}
          <strong>{registered.has(child.id) ? <UserGroupIcon className="folder-shelf__icon" aria-hidden="true" /> : <FolderIcon className="folder-shelf__icon" aria-hidden="true" />}<span className="folder-shelf__name">{child.name}</span></strong>
          {(child.totalAssetCount ?? child.assetCount) !== undefined && <small className="folder-shelf__meta">{(child.totalAssetCount ?? child.assetCount)!.toLocaleString("ko-KR")}장</small>}
        </button>
      </article>)}
    />}
    <BrowseFilters media={<SegmentedControl label="종류" options={MEDIA_OPTIONS} value={mediaFilter} onChange={changeMediaFilter} />}>
      {folderChildren.length > 0 && <FolderFilterControl series={false} label="폴더 이미지 필터"
        options={[{ value: "all", label: "전체", count: folderEntry.totalAssetCount }, { value: "direct", label: "이 폴더만", count: folderEntry.assetCount }]}
        value={directOnly ? "direct" : "all"}
        onChange={value => setDirectOnlyState({ folderId: plainFolderId, value: value === "direct" })} />}
    </BrowseFilters>
  </> : null;
  // Outside the gallery (loading, empty, error) the shelf needs the gallery's own side padding.
  // Same padding as the gallery scroll area (layout-dependent gap + scrollbar lane), so the shelf does
  // not shift when the view moves between a loading/empty state and the gallery.
  const folderHead = folderShelfIntro && <div className={`asset-browser__folder-head${galleryLayout === "masonry" ? " asset-gallery--masonry" : ""}`}>{folderShelfIntro}</div>;
  // The gate turned the painted query away: offer the nearest images anyway (a forced view, so back returns here).
  const noMatchQuery = visiblePage?.noMatchQuery;
  const directOnlyEmpty = plainFolderId !== null && folderChildren.length > 0 && directOnly;
  const [dateGrouping] = useDateGrouping();
  const groupDates = dateGrouping && descriptionQuery === null && isDateSort(visiblePage?.sort);
  useEffect(() => {
    if (!pcPerfEnabled() || !activePage || firstLoading) return;
    return pcFolderReady(pcFolderScope(view), perfHostRef.current, () => galleryFirstScreen(perfHostRef.current, visibleItems, {
      layout: galleryLayout, groupDates,
    }).length, view.kind === "classification" ? "plain" : view.kind === "album" ? "album" : "other");
  }, [view, activePage, firstLoading, galleryLayout, visibleItems, groupDates]);
  const assetResults = (firstLoading && visibleItems.length === 0 && !visiblePage) || (!visiblePage && !currentFirstError)
    ? <>{folderHead}<Skeleton className="asset-browser__skeleton" label="자산을 불러오는 중" /></>
    : currentFirstError && !activePage
      ? <>{folderHead}<EmptyState title={descriptionQuery !== null ? currentFirstError : "자산을 불러오지 못했습니다"}><Button onClick={refresh}>다시 시도</Button></EmptyState></>
      : visibleItems.length === 0 && descriptionQuery !== null
        ? <EmptyState title="검색 결과 없음">{noMatchQuery !== undefined && <Button onClick={() => onViewChange?.({ kind: "description_search", query: noMatchQuery, force: true })}>그래도 가장 비슷한 그림 보기</Button>}</EmptyState>
      : visibleItems.length === 0 && (hasActiveFilters || autoTagFiltered || styleSuggestionsOnly)
        ? hasActiveFilters && !autoTagFiltered && !styleSuggestionsOnly
          ? <>{folderHead}<EmptyState icon={FunnelIcon} title={viewFilterEmptyTitle(mediaFilter, aspectFilter, durationFilter)} hint={`${viewFilterLabel(mediaFilter, aspectFilter, durationFilter)} 보는 중`} action={<Button onClick={resetFilters}>필터 초기화</Button>} /></>
          : <>{folderHead}<EmptyState title={styleSuggestionsOnly && !hasActiveFilters && !autoTagFiltered ? "추천 있는 자산 없음" : "조건에 맞는 자산 없음"}><Button onClick={() => { resetFilters(); clearAutoTagFilter(); resetStyleSuggestionFilter(); }}>필터 초기화</Button></EmptyState></>
      : visibleItems.length === 0
        ? directOnlyEmpty
          ? <>{folderHead}<EmptyState title="이 폴더에 바로 들어 있는 이미지가 없습니다">하위 폴더와 캐릭터의 이미지는 전체에서 볼 수 있어요.<Button onClick={() => setDirectOnlyState({ folderId: plainFolderId, value: false })}>전체 보기</Button></EmptyState></>
          : <>{folderHead}<EmptyState title={view.kind === "unsorted" ? "폴더 정리 완료" : view.kind === "album" ? "이 앨범에 자산 없음" : view.kind === "collection" ? "이 컬렉션에 자산 없음" : "자산 없음"}>{view.kind === "unsorted" ? "모든 에셋에 폴더가 지정됐어요." : view.kind === "album" ? "원하는 자산을 이 앨범에 추가하세요." : view.kind === "collection" ? "원하는 자산을 이 컬렉션에 추가하세요." : "여기에 이미지와 영상 파일을 놓아 추가하세요."}</EmptyState></>
      : <ContextMenu items={contextItems} onOpenChange={contextTarget.onOpenChange}><div onContextMenu={contextTarget.onContextMenu} onKeyDown={contextTarget.onKeyDown} onPointerDownCapture={contextTarget.onPointerDownCapture} ref={resultsRef} data-search-results="" className="asset-browser__results" aria-busy={firstLoading && !visiblePage} inert={!activePage ? true : undefined}><AssetGallery scrubberHidden={viewerAssetId !== null} layout={galleryLayout} intro={<>{artistScope?.intro}{folderShelfIntro}</>} infoOpen={inspectorOpen} favoritesView={sort === "favorites" && descriptionQuery === null} groupDates={groupDates} items={visibleItems} scopeKey={visiblePage?.queryKey} folderPath={galleryFolderPath} totalCount={styleSuggestionsOnly ? styleSuggestionAssets?.totalImages ?? null : visiblePage?.totalCount ?? null} selectedAssetIds={selection.ids} focusAssetId={selection.focusId} contextTargetId={contextTarget.targetId} targetRowHeight={thumbnailRowHeight} metadataVisible={metadataVisible} privacyMode={privacyMode} hasNextPage={Boolean(activePage && tailCursor !== null)} onLoadNextPage={loadNextPage} hasPreviousPage={Boolean(activePage && headCursor !== null)} onLoadPrevPage={loadPrevPage} onSelectionGesture={selectWithGesture} onFocusAsset={focusAssetOnly} onSelectAll={selectAll} onDeleteSelection={trashSelection} onClearSelection={clearSelection} onBackgroundClick={() => { clearSelection(); setInspectorOpen(false); }} onAssignCharacter={openCharacterPicker} onToggleFavorite={toggleFavorite} onToggleFocusedFavorite={toggleFocusedFavorite} onToggleInfo={() => setInspectorOpen((open) => !open)} onEscape={() => { if (inspectorOpen) setInspectorOpen(false); else clearSelection(); }} onMoveFocus={moveFocus} onOpen={openGalleryItem} onRetryVideo={(asset) => void gateway.retryVideoPreparation(asset.id).then(() => gateway.preparePendingVideos(1)).then(refresh).catch((error) => setMessage(commandErrorMessage(error, "미리보기 준비를 다시 시작하지 못했습니다.")))} onPointerDragStart={onPointerDragStart} onPointerDragMove={onPointerDragMove} onPointerDragEnd={onPointerDragEnd} onPointerDragCancel={onPointerDragCancel} /></div></ContextMenu>;
  // One step, no shift: while the artist intro is still the placeholder, the screen already painted stays as it was
  // (inert, same element, so nothing remounts); with nothing painted yet, the loading skeleton shows instead of
  // a gallery whose intro would grow when the detail arrives.
  const introPending = Boolean(gateway.artists) && artistScope !== null && !artistScope.ready;
  const paintedResults = useRef<ReactNode>(null);
  if (!introPending) paintedResults.current = assetResults;
  const shownResults = introPending ? paintedResults.current ?? <>{folderHead}<Skeleton className="asset-browser__skeleton" label="자산을 불러오는 중" /></> : assetResults;
  return <section ref={perfHostRef} className="asset-browser browse-layout" data-folded={folded} aria-label="저장소" onKeyDown={event => {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.key.toLowerCase() !== "i" || (event.target as HTMLElement).closest("input, textarea, select, [contenteditable='true']")) return;
    event.preventDefault(); setInspectorOpen(open => !open);
  }}>
    {newCharacter && creationFolder && <NewManualCharacter {...newCharacter} series={classifications.find(entry => entry.id === scopeSeriesId) ?? creationFolder} entries={classifications} onClose={() => setNewCharacter(null)} onSaved={target => { setNewCharacter(null); setCharacterOpen(false); clearSelection(); onCharactersChanged(); onMembershipChanged(); refresh(); onViewChange?.({ kind: "classification", classificationId: target.seriesClassificationId!, characterId: target.id }); }} />}
    {<AssetToolbar separateMediaFilter={!!folderEntry} titleContent={folderEntry && <BrowsePath name={folderEntry.name}
      count={directOnly ? folderEntry.assetCount : folderEntry.totalAssetCount}
      parents={[folderParent && { name: folderParent.name, secondary: true, onOpen: () => onViewChange?.({ kind: "classification", classificationId: folderParent.id }) }]} />}
      title={savedDay ? `${displayDate(savedDay.localDate)} 저장한 이미지` : descriptionQuery ?? artistScope?.title ?? (graphite && view.kind === "classification" && view.classificationId === null ? "모든 에셋" : undefined)} titleLeading={descriptionQuery !== null ? <Badge>이미지 내용</Badge> : undefined} titleAccessory={savedDay ? null : descriptionQuery !== null ? descriptionAccessory : <>{artistScope?.accessory}<AutoTagFilterBadges resultCount={activePage?.totalCount ?? null} /></>} galleryLayout={galleryLayout} onGalleryLayoutChange={onGalleryLayoutChange} view={view} classifications={classifications} albums={albums} collections={collections} sort={sort} mediaFilter={mediaFilter} aspectFilter={aspectFilter} durationFilter={durationFilter} onDurationFilterChange={onDurationFilterChange ? changeDurationFilter : undefined} metadataVisible={metadataVisible} privacyMode={privacyMode} onPrivacyModeChange={onPrivacyModeChange} thumbnailRowHeight={thumbnailRowHeight} hideThumbnailSize={graphite} onSortChange={onSortChange} onMediaFilterChange={savedDay ? undefined : changeMediaFilter} onAspectFilterChange={savedDay ? undefined : changeAspectFilter} onMetadataVisibleChange={onMetadataVisibleChange} onThumbnailRowHeightChange={onThumbnailRowHeightChange} onReshuffle={reshuffle} inspectorOpen={inspectorOpen} inspectorAvailable onInspectorOpenChange={setInspectorOpen} />}
    {newAssetsAvailable && <div role="status">새 자료가 있습니다. <Button size="sm" onClick={showNewest}>처음부터 보기</Button></div>}
    {message && <Toast actionLabel={undoAssetIds ? "되돌리기" : undefined} onAction={undoAssetIds ? undoTrash : undefined} actionDisabled={batchPending} onDismiss={() => dismissMessage(null)}>{message}</Toast>}
    {characterNotice && <CharacterAssignToast notice={characterNotice} privacyMode={privacyMode} busy={batchPending} onDismiss={() => setCharacterNotice(null)} onOpen={() => {
      const target = characterNotice.target;
      if (target.seriesClassificationId) onViewChange?.({ kind: "classification", classificationId: target.seriesClassificationId, characterId: target.id });
      setCharacterNotice(null);
    }} />}
    {currentFirstError && descriptionQuery === null && <Toast tone="error">{currentFirstError}</Toast>}
    <div className="asset-browser__workspace" data-info-open={inspectorOpen}>
      <div className="asset-browser__gallery">
        {shownResults}
        {graphite && <GalleryStatus total={viewerTotalCount} selected={selectedIds.length} thumbnailRowHeight={thumbnailRowHeight}
          onOpen={activePage && focusedAsset ? () => openGalleryItem(focusedAsset) : undefined} />}
        {artistScope?.panel}
        <SelectionBar view={view} extraActions={(view.kind === "classification" || view.kind === "unsorted") &&
          <MoveToFolder ids={selectedIds} folders={classifications} disabled={batchPending} onMoved={label => {
            clearSelection(); setMessage(label); setUndoAssetIds(null); refresh(); onCharactersChanged();
          }} />} onAssignArtist={gateway.artists ? () => setAssignOpen(true) : undefined} selectedCount={selectedIds.length} batchPending={batchPending} characterOpen={characterOpen} onCharacterToggle={toggleCharacterPicker} characterPicker={<CharacterAssignPicker assetIds={[...selectedIds]} targets={characterTargets} extras={seriesExtras} ensureExtras={characterExtrasApi.ensure} scopeSeriesId={scopeSeriesId} groups={characterGroups} classifications={classifications} counts={characterCounts} privacyMode={privacyMode} busy={batchPending} onCreate={creationFolder ? name => setNewCharacter({ name, assetIds: [...selectedIds] }) : undefined} onAssign={assignCharacters} onClose={() => setCharacterOpen(false)} />} onRemoveFromCollection={() => removeFromCollection()} onSetCover={() => selectedIds[0] && setCover(selectedIds[0])} onTrash={trashSelection} onClearSelection={clearSelection} />
        {currentNextError && <div className="asset-browser__next-error"><Toast tone="error">{currentNextError}</Toast><Button onClick={() => loadNextPage(true)}>다시 시도</Button></div>}
        {currentPrevError && <div className="asset-browser__next-error"><Toast tone="error">{currentPrevError}</Toast><Button onClick={() => loadPrevPage(true)}>다시 시도</Button></div>}
      </div>
      <AssetInspector presentation="docked" onToggleFavorite={toggleFavorite} assets={inspectorAssets} classifications={classifications} currentCollection={view.kind === "collection" ? collections.find((entry) => entry.id === view.collectionId) ?? null : null} open={inspectorOpen} onOpenChange={setInspectorOpen} onOpenAsset={openGalleryItem} onOpenArtist={(artistId) => onViewChange?.({ kind: "creator", creatorKey: artistId })} onAssetUpdated={updateAssetSummary} privacyMode={privacyMode} />
    </div>
    {assignOpen && selectedIds.length > 0 && <AssignArtistDialog assetIds={[...selectedIds]} privacyMode={privacyMode} onClose={() => setAssignOpen(false)}
      onAssigned={(_artistId, label) => { setAssignOpen(false); setUndoAssetIds(null); setMessage(`${selectedIds.length.toLocaleString("ko-KR")}장을 ${label}에 붙였어요`); clearSelection(); refresh(); }} />}
    <AssetViewer
      originRect={viewerOriginRect.current}
      items={viewerItems}
      activeId={viewerAssetId}
      onActiveIdChange={setViewerAssetId}
      onClose={() => { viewerOriginRect.current = undefined; setViewerAssetId(null); onRequestedAssetHandled(); }}
      onAssetOpened={(asset) => gateway.recordAssetOpened(asset.id, new Date().toISOString())}
      onToggleFavorite={toggleFavorite}
      onTrash={trashViewerAsset}
      privacyMode={privacyMode}
      totalCount={viewerTotalCount}
      classifications={classifications}
      onSetVideoThumbnail={gateway.setVideoThumbnailFromFrame ? (asset, timeMs) => void setVideoThumbnailFromFrame(asset, timeMs) : undefined}
      renderInfo={(asset) => <AssetInfoPanel preview={false} assets={[asset]} classifications={classifications} onOpenArtist={(artistId) => onViewChange?.({ kind: "creator", creatorKey: artistId })} onAssetUpdated={updateAssetSummary} privacyMode={privacyMode} />}
      onNearEnd={activePage && tailCursor !== null ? loadNextPage : undefined}
    />
  </section>;
}

/** Resolve the ranked ids to summaries (the read does not keep order), restore the rank order and drop ids that no longer resolve. */
async function loadDescriptionPage(gateway: LibraryGateway, query: string, force: boolean, request: AssetQuery) {
  if (!gateway.searchByDescription || !gateway.refreshAssets) throw new Error("이 환경에서는 지원하지 않습니다.");
  const { route, assetIds } = await searchDescription(gateway.searchByDescription, query, force);
  if (route === "noMatch" && !force) return { items: [], previousCursor: null, nextCursor: null, totalCount: 0, noMatchQuery: query };
  const found = new Map<string, AssetSummary>();
  for (let offset = 0; offset < assetIds.length; offset += 500) {
    for (const asset of await gateway.refreshAssets(request, assetIds.slice(offset, offset + 500))) found.set(asset.id, asset);
  }
  const items = assetIds.flatMap(id => found.get(id) ?? []);
  return { items, previousCursor: null, nextCursor: null, totalCount: items.length };
}

function reconcileAsset(current: AssetSummary | null, currentViewKey: string | null, viewKey: string, items: AssetSummary[]) {
  if (!current || currentViewKey !== viewKey) return null;
  return items.find((asset) => asset.id === current.id) ?? null;
}

function reconcileAssetId(current: string | null, currentViewKey: string | null, viewKey: string, items: AssetSummary[]) {
  if (!current || currentViewKey !== viewKey) return null;
  return items.some((asset) => asset.id === current) ? current : null;
}

function createRandomPivot() {
  return (crypto.randomUUID() as unknown as { replaceAll(search: string, replacement: string): string }).replaceAll("-", "");
}

/** Thumbnails readied before a search/filter swap: about the first viewport. */
const SEARCH_SWAP_THUMBNAILS = 24;
/** The same place (no folder move) with a different 내용 검색 or 자동 태그 filter. */
function searchChanged(previousKey: string, nextKey: string) {
  if (previousKey === nextKey || folderMoveScope(previousKey) !== folderMoveScope(nextKey)) return false;
  const part = (key: string) => {
    try {
      const query = JSON.parse(key) as { descriptionQuery?: string; descriptionForce?: boolean; autoTags?: unknown };
      return JSON.stringify([query.descriptionQuery ?? null, query.descriptionForce ?? false, query.autoTags ?? null]);
    } catch { return key; }
  };
  return part(previousKey) !== part(nextKey);
}
