import { ArrowDownTrayIcon, ArrowLeftIcon, MagnifyingGlassIcon, PlusIcon, SparklesIcon, CalendarDaysIcon, BellIcon, XMarkIcon, UserGroupIcon, Squares2X2Icon } from "@heroicons/react/24/outline";
import { SparklesIcon as SparklesSolidIcon, StarIcon as StarSolidIcon } from "@heroicons/react/24/solid";
import { useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { collectionCoverUrl } from "./collectionCover";
export { collectionCoverUrl } from "./collectionCover";
import { useLibrary } from "../library/LibraryContext";
import { commandErrorMessage } from "../library/errorMessage";
import type { AssetView, ClassificationEntry, CollectionSummary, CollectionType, CollectionUpdateProvider, CollectionVolumeRangeInput, CreateCollection, ReleaseInboxItem, UpdateCollection } from "../library/types";
import type { CharacterTarget } from "../characters/api";
import type { ViewChromeSpec } from "../layout/WorkspaceChrome";
import { useGraphite } from "../layout/AppShell";
import { ViewToolbar } from "../layout/ViewToolbar";
import { useInWorkspaceChrome } from "../layout/WorkspaceChromeContext";
import { Scrubber } from "../shared/ui/scrubber/Scrubber";
import type { ScrubberSort } from "../shared/ui/scrubber/scrubberModel";
import { useScrubberList } from "../shared/ui/scrubber/useScrubberList";
import { Button } from "../shared/ui/Button";
import { ViewOptionsLabel, ViewOptionsMenu } from "../shared/ui/ViewOptionsMenu";
import { ViewOptionsSection } from "../shared/ui/ViewOptionsSection";
import { BusyLabel } from "../shared/ui/BusyLabel";
import { CollectionRatingSection, CollectionSortSection, SpineSizeRow } from "./CollectionViewSections";
import { useLaunchBoxSpineBatch } from "./launchBoxSpines";
import { CollectionList, hasBookcase, shelfGroups, useCollectionView } from "./CollectionList";
import { SpineShelf, type SpineShelfControl } from "./SpineShelf";
import { useSpineShelfWorks } from "./spineShelfData";
import { spineScale } from "./case/caseDimensions";
import { usePrivacy } from "../privacy/PrivacyContext";
import { useShelfPutDown } from "./useShelfPutDown";
import { MangaShelfList } from "./MangaShelfList";
import type { MangaShelfPick } from "./MangaShelfRow";
import { requestMangaVolume } from "./work/mangaVolumeRequest";
import { TextInput } from "../shared/ui/TextInput";
import { bindMenuItems, collectionActionDefs } from "../shared/contextActions";
import { Dialog } from "../shared/ui/Dialog";
import { EmptyState } from "../shared/ui/EmptyState";
import { Menu } from "../shared/ui/Menu";
import { SectionBar } from "../shared/ui/SectionBar";
import { Toast } from "../shared/ui/Toast";
import { useAutoDismiss } from "../shared/ui/useAutoDismiss";
import { useCollectionCoverPerf } from "./collectionPerf";
import { ShelfCollectionCard } from "./ShelfCollectionCard";
import { exhibitionPage } from "./physical/CollectionExhibition";
import { CollectionEditDialog, type CollectionEditMode } from "./CollectionEditDialog";
import { restoreCollectionByName } from "./restoreCollection";
import { MangaDexImportDialog } from "./MangaDexImportDialog";
import { IgdbImportDialog } from "./IgdbImportDialog";
import { TmdbMovieDialog } from "./TmdbMovieDialog";
import { CollectionReleases } from "./CollectionReleases";
import { KakaoReviewScreen, useKakaoReviews } from "./KakaoReviewScreen";
import { kakaoReviewSegment } from "./kakaoReviewModel";
import { BookOpenIcon, FilmIcon, VideoCameraIcon, PuzzlePieceIcon, LinkIcon, RectangleStackIcon, ViewColumnsIcon } from "@heroicons/react/24/outline";
import { ReleaseCalendarView } from "./ReleaseCalendarView";
import { groupInbox, localDay } from "./releaseCaption";
import { useReleaseData } from "./releaseData";
import { deriveCollectionLibrary, type CollectionLibrarySort, type CollectionLibraryState } from "./collectionLibrary";
import { AvLinkInbox, useAvLinkInbox, type AvLinkApi } from "./AvLinkInbox";
import { KIND_LABEL } from "./collectionFormat";
import { AreaRequested, AreaVisible } from "../shared/motion/AreaSwitch";
import { cancelSegmentSwap, swapSegment } from "../shared/motion/viewSwap";
import { FavoriteCharactersView, favoritePlaces } from "./favorites/FavoriteCharactersView";
import { useFavoriteCharacters } from "./favorites/useFavoriteCharacters";
import { useFavoriteCatalog } from "./favorites/useFavoriteCatalog";
import { avGateway } from "./avClient";
import type { AvGateway } from "./avTypes";
import { AvPerformerPage } from "./av/AvPerformerPage";
import { useAvPerformerGroups } from "./av/useAvPerformerGroups";
import { PerformerGrid, PerformerViewSwitch } from "./av/PerformerGrid";
import { PerformerViewOptions } from "./av/PerformerViewOptions";
import { usePerformerView, type PerformerView } from "./av/usePerformerView";
import { usePerformerGridData } from "./av/usePerformerGridData";
import { performerName } from "./av/performerName";
import { PERFORMER_SORTS, performerDirections, performerSortLabel, sortPerformerEntries } from "./av/performerGridModel";
import { AvPortrait } from "./av/AvPortrait";
import { useBackHandler } from "../shared/navigation/BackNavigation";
import "./CollectionBrowser.css";
import "./collectionGraphite.css";
import "./work/collectionWork.css";
import "../styles/collectionSpines.css";

const TYPE_LABEL: Record<CollectionType, string> = KIND_LABEL;
const typeIcons = { game: PuzzlePieceIcon, manga: BookOpenIcon, movie: FilmIcon, av: VideoCameraIcon };
const TYPES: CollectionType[] = ["game", "manga", "movie", "av"];
const LAYOUTS = [
  { value: "grid", label: "격자", Icon: Squares2X2Icon },
  { value: "shelf", label: "선반", Icon: RectangleStackIcon },
  { value: "bookcase", label: "책장", Icon: ViewColumnsIcon },
] as const;
/** One shared empty list, so a card without release events keeps the same prop and stays memoised. */
const NO_INBOX: ReleaseInboxItem[] = [];
/** Shelves whose first appearance has played this session; revisits, sorts and filters do not animate. */
const enteredSpineShelves = new Set<string>();
/**
 * Per list scope: scroll, the work last opened and the exhibition page. `pick` marks a work screen opened from that list:
 * coming back from it puts that case back out on the 책장 once; leaving Collections otherwise clears it
 * (App clears every mark when another area opens).
 */
/** `performer`: the AV performer page a work was opened from, shown again on the way back (with `pick`). */
export type CollectionNavigationMemory = Map<string, { scrollTop: number; focusId: string | null; page?: number; pick?: boolean; performer?: string }>;

type CollectionBrowserProps = {
  /** The 신간 view: kakao = 한국 정발, mangadex = 일본. */
  releaseProvider?: CollectionUpdateProvider;
  /** The 발매 캘린더 (upcoming games and movies, and the 관심 목록). */
  releaseCalendar?: boolean;
  kakaoReview?: boolean;
  navigationMemory?: CollectionNavigationMemory;
  collections: CollectionSummary[];
  characterTargets?: CharacterTarget[];
  classifications?: ClassificationEntry[];
  typeFilter: CollectionType;
  showcase: boolean;
  onViewChange: (next: AssetView) => void;
  onChanged: () => Promise<void>;
  onOpenWork?: (id: string, order: string[]) => void;
  libraryState: CollectionLibraryState;
  onLibraryStateChange: (next: CollectionLibraryState) => void;
  avLinkApi?: AvLinkApi;
  /** AV details: the 배우 grouping's credits and the performer page it opens. */
  avApi?: AvGateway;
};

/**
 * The Collections browser. The section bar under the top bar holds the types with the shortcuts, then one
 * 보기 menu (내 별점, 배치, 정렬, 관리) at its right end. The list spans the workspace
 * beside the rail; shortcuts open the existing news views and paged Showcase exhibition.
 */
export function CollectionBrowser({
  releaseProvider,
  releaseCalendar = false,
  kakaoReview = false,
  navigationMemory,
  collections,
  characterTargets,
  classifications,
  typeFilter,
  showcase,
  onViewChange,
  onChanged,
  onOpenWork,
  libraryState,
  onLibraryStateChange,
  avLinkApi,
  avApi = avGateway,
}: CollectionBrowserProps) {
  const { gateway, library } = useLibrary();
  const favorites = useFavoriteCharacters(gateway, library?.root ?? "");
  const [charactersOpen, setCharactersOpen] = useState(() => favoritePlaces.get(library?.root ?? "")?.open ?? false);
  const favoriteCatalog = useFavoriteCatalog(gateway, library?.root ?? "", favorites.document?.entries, charactersOpen, characterTargets, classifications);
  const charactersReady = Boolean(favorites.document && favoriteCatalog.data);
  const showingCharacters = charactersOpen && charactersReady;
  const closeCharacters = () => {
    const root = library?.root ?? "";
    favoritePlaces.set(root, { open: false, scope: "all", detail: null, scrollTop: 0 });
    setCharactersOpen(false);
  };
  // Presence only: the chrome's published title changes with every type switch, and re-rendering the whole list for it cost a frame.
  const workspace = useInWorkspaceChrome();
  const graphite = useGraphite() && workspace;
  const layoutShortcuts = useRef<HTMLDivElement>(null);
  const spineBatch = useLaunchBoxSpineBatch(gateway, library?.root ?? "");
  useAutoDismiss(spineBatch.message, spineBatch.dismiss);
  const [viewSettings, patchViewSettings] = useCollectionView(typeFilter);
  const [performerView, patchPerformerView] = usePerformerView(library?.root ?? "");
  const avLibrary = typeFilter === "av" && !showcase && !releaseProvider && !releaseCalendar && !kakaoReview;
  const performerGrid = avLibrary && performerView.view === "performers";
  const [pendingPerformers, setPendingPerformers] = useState(false);
  const [pickedId, setPickedId] = useState<string | null>(null);
  const [mangaPick, setMangaPick] = useState<MangaShelfPick>(null);
  // Another type tab starts with every case on the shelf.
  const [pickType, setPickType] = useState(typeFilter);
  if (pickType !== typeFilter) { setPickType(typeFilter); setPickedId(null); setMangaPick(null); }
  const [editMode, setEditMode] = useState<CollectionEditMode | null>(null);
  const [mangaDexOpen, setMangaDexOpen] = useState(false);
  const [igdbOpen, setIgdbOpen] = useState(false);
  const [tmdbOpen, setTmdbOpen] = useState(false);
  const areaVisible = useContext(AreaVisible);
  const areaRequested = useContext(AreaRequested);
  const areaActive = areaRequested || areaVisible;
  const kakaoReviewOpen = kakaoReview;
  const setKakaoReviewOpen = (open: boolean) => onViewChange({ kind: "collections", typeFilter, showcase, ...(open ? { kakaoReview: true } : {}) });
  const kakaoReviews = useKakaoReviews(collections, typeFilter === "manga");
  const unlinkedCount = (kakaoReviews.reviews ?? []).filter(review => kakaoReviewSegment(review) === "unlinked").length;
  const avInboxActive = areaActive && typeFilter === "av" && !releaseProvider && !releaseCalendar && !showcase;
  const avInbox = useAvLinkInbox({ enabled: avInboxActive, api: avLinkApi, poll: avInboxActive,
    refreshKey: `${typeFilter}:${releaseProvider ?? ""}:${releaseCalendar ? 1 : 0}:${showcase ? 1 : 0}` });

  const [deleteTarget, setDeleteTarget] = useState<CollectionSummary | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const tracking = gateway.collectionTracking;
  // Manga tiles and the 신간 view share one cached read of the release board and inbox.
  const releases = useReleaseData(tracking, collections, Boolean(tracking) && (typeFilter === "manga" || Boolean(releaseProvider)));
  const inboxByWork = useMemo(() => groupInbox(releases.data?.inbox ?? []), [releases.data]);
  const unreadTotal = collections.reduce((sum, collection) => sum + (collection.type === "manga" && releases.data?.board.get(collection.id)?.releaseWatch.enabled ? inboxByWork.get(collection.id)?.length ?? 0 : 0), 0);
  const today = localDay();
  const openInbox = (provider: CollectionUpdateProvider) => { closeCharacters(); onViewChange({ kind: "collections", typeFilter, showcase, releaseProvider: provider }); };
  const closeInbox = () => onViewChange({ kind: "collections", typeFilter, showcase });
  const calendarApi = gateway.releaseCalendar;
  const openCalendar = () => { closeCharacters(); onViewChange({ kind: "collections", typeFilter, showcase: false, releaseCalendar: true }); };
  // The calendar reports the count from its own reads, including edits and server events.
  const [unreadCount, setUnreadCount] = useState<number | null>(null);
  const wishlistUnread = unreadCount ?? 0;
  useEffect(() => {
    if (!calendarApi || releaseCalendar || unreadCount !== null) return;
    let active = true;
    void calendarApi.wishlist().then(items => {
      if (active) setUnreadCount(items.reduce((sum, item) => sum + item.unread.length, 0));
    }, () => undefined);
    return () => { active = false; };
  }, [calendarApi, releaseCalendar, unreadCount]);
  const libraryStateRef = useRef(libraryState);
  libraryStateRef.current = libraryState;
  useAutoDismiss(message, setMessage);
  const stageRef = useRef<HTMLDivElement>(null);
  const savedScrollTopRef = useRef(0);
  const rememberStageScroll = useCallback((event: React.UIEvent<HTMLDivElement>) => {
    if (areaVisible) savedScrollTopRef.current = event.currentTarget.scrollTop;
  }, [areaVisible]);
  useLayoutEffect(() => {
    if (!areaVisible) return;
    const stage = stageRef.current;
    if (stage && savedScrollTopRef.current > 0 && stage.scrollTop === 0) {
      stage.scrollTop = savedScrollTopRef.current;
    }
  }, [areaVisible]);
  const typeSwap = useRef({}).current;
  useEffect(() => () => cancelSegmentSwap(typeSwap), [typeSwap]);
  const [pageMemory] = useState<{ scope: string; page: number } | null>(null);
  const scope = JSON.stringify([library?.root ?? "", typeFilter, showcase, libraryState.query, libraryState.sort, libraryState.direction, libraryState.rating, releaseProvider, releaseCalendar, kakaoReviewOpen, ...(performerGrid ? [performerView.view, performerView.sort, performerView.direction, performerView.columns] : [])]);
  useCollectionCoverPerf(stageRef, scope, collections);
  // A return from the work screen puts its case back out once: the mark is read when the scope first shows, then spent.
  const returnPick = useRef<{ scope: string; pick: boolean } | null>(null);
  if (returnPick.current?.scope !== scope) returnPick.current = { scope, pick: Boolean(navigationMemory?.get(scope)?.pick) };
  useEffect(() => {
    const entry = navigationMemory?.get(scope);
    if (entry?.pick) navigationMemory!.set(scope, { ...entry, pick: false });
  }, [scope, navigationMemory]);
  useLayoutEffect(() => {
    const stage = stageRef.current;
    if (!stage) return;
    const remembered = navigationMemory?.get(scope);
    const nextTop = remembered?.scrollTop ?? 0;
    stage.scrollTop = nextTop;
    savedScrollTopRef.current = nextTop;
    let restoreFrame = 0;
    let observer: MutationObserver | null = null;
    let timeout: ReturnType<typeof setTimeout> | undefined;
    if (remembered?.focusId) {
      const focus = () => {
        const card = [...stage.querySelectorAll<HTMLElement>("[data-collection-id], [data-performer-id]")].find(item => (item.dataset.collectionId ?? item.dataset.performerId) === remembered.focusId);
        if (!card) return;
        card.focus({ preventScroll: true }); observer?.disconnect(); clearTimeout(timeout);
      };
      // Virtual rows can arrive after their first measurement; do not poll forever.
      observer = new MutationObserver(focus); observer.observe(stage, { childList: true, subtree: true });
      timeout = setTimeout(() => observer?.disconnect(), 800);
      restoreFrame = requestAnimationFrame(() => { restoreFrame = requestAnimationFrame(focus); });
    }
    return () => { cancelAnimationFrame(restoreFrame); clearTimeout(timeout); observer?.disconnect(); navigationMemory?.set(scope, { ...navigationMemory.get(scope), scrollTop: stage.scrollTop, focusId: navigationMemory.get(scope)?.focusId ?? null }); };
  }, [scope, navigationMemory]);

  const showcaseItems = useMemo(() => collections.filter((collection) => collection.type === typeFilter && collection.showcase).sort((a, b) => (a.showcaseOrder ?? Number.MAX_SAFE_INTEGER) - (b.showcaseOrder ?? Number.MAX_SAFE_INTEGER) || a.name.localeCompare(b.name) || a.id.localeCompare(b.id)), [collections, typeFilter]);
  const libraryItems = useMemo(() => deriveCollectionLibrary(collections, typeFilter, libraryState), [collections, typeFilter, libraryState]);
  // 책장 for games and AV: the spine-only shelf. Showcase keeps the turned-case shelf.
  const spineBookcase = !performerGrid && !showcase && (typeFilter === "game" || typeFilter === "av" || typeFilter === "movie") && viewSettings.layout === "bookcase";
  // 배우 묶기 (AV, 선반 and 격자): one group per performer; a work with several performers stands under each.
  // Back from a work opened on a performer page shows that page again, as on the tablet.
  const [performer, setPerformer] = useState<string | null>(() => returnPick.current?.pick ? navigationMemory?.get(scope)?.performer ?? null : null);
  useBackHandler(() => setPerformer(null), 20, areaVisible && Boolean(performer));
  const gridData = usePerformerGridData(avApi, gateway, library?.root ?? "", collections, avLibrary && !performer);
  const gridEntries = useMemo(() => sortPerformerEntries((gridData.entries ?? []).filter(entry => performerName(entry.person).primary.toLocaleLowerCase().includes(libraryState.query.trim().toLocaleLowerCase())), performerView.sort, performerView.direction), [gridData.entries, libraryState.query, performerView.sort, performerView.direction]);
  const changePerformerView = (patch: Partial<PerformerView>) => {
    if (patch.view === "performers" && !gridData.entries) { setPendingPerformers(true); return; }
    setPendingPerformers(false);
    const stage = stageRef.current;
    swapSegment(typeSwap, { forward: patch.view ? patch.view === "performers" : undefined, target: stage, commit: () => patchPerformerView(patch) });
  };
  useEffect(() => { if (pendingPerformers && gridData.entries && avLibrary) changePerformerView({ view: "performers" }); }, [pendingPerformers, gridData.entries, avLibrary]);
  const openGridPerformer = (id: string) => {
    navigationMemory?.set(scope, { scrollTop: stageRef.current?.scrollTop ?? 0, focusId: id });
    setPerformer(id);
  };
  const performerGrouping = !performerGrid && typeFilter === "av" && !showcase && viewSettings.grouping === "performer" && viewSettings.layout !== "bookcase";
  const performerList = useAvPerformerGroups({ api: avApi, root: library?.root ?? "", enabled: performerGrouping, items: libraryItems, refreshKey: collections, onOpenPerformer: setPerformer });
  const listGroups = performerGrouping ? performerList.groups : undefined;
  // A list already on screen for this type stays (ungrouped) until the first credits read lands; a type opened
  // straight into the grouping waits for it instead of showing the ungrouped list for a moment.
  const listPainted = useRef<CollectionType | null>(null);
  const holdList = performerGrouping && performerList.waiting && listPainted.current !== typeFilter;
  useEffect(() => { if (!holdList) listPainted.current = typeFilter; });
  // Every cell in list order (a work under two performers twice), for the scrubber.
  const listCells = useMemo(() => listGroups?.flatMap(group => group.items), [listGroups]);
  const visible = useMemo(() => showcase ? showcaseItems : listCells ? [...new Set(listCells)] : (viewSettings.layout === "shelf" || spineBookcase) && (typeFilter === "game" || typeFilter === "movie") ? shelfGroups(libraryItems, viewSettings.grouping).flatMap(group => group.items) : libraryItems, [showcase, showcaseItems, listCells, viewSettings.layout, viewSettings.grouping, typeFilter, libraryItems, spineBookcase]);
  const filtered = Boolean(libraryState.query.trim()) || libraryState.rating !== "all";
  const sectionLabel = performerGrid ? "AV 배우" : TYPE_LABEL[typeFilter];
  const exhibition = exhibitionPage(visible.length, pageMemory?.scope === scope ? pageMemory.page : navigationMemory?.get(scope)?.page ?? 0);

  function setTypeFilter(next: CollectionType) {
    setPendingPerformers(false);
    if (next === typeFilter && !releaseProvider && !releaseCalendar && !kakaoReviewOpen) return;
    const commit = () => onViewChange({ kind: "collections", typeFilter: next, showcase });
    // These views keep their own motion; a type switch retains Showcase and closes releases.
    if (releaseProvider || releaseCalendar || showcase || kakaoReviewOpen) { commit(); return; }
    // A type switch moves the list in from the side of the chosen type (the shared view swap);
    // the section bar stays still. The old list stays painted until the new one commits.
    const stage = stageRef.current;
    swapSegment(typeSwap, { forward: TYPES.indexOf(next) >= TYPES.indexOf(typeFilter), target: stage, commit });
  }

  function setShowcase(next: boolean) {
    onViewChange({ kind: "collections", typeFilter, showcase: next });
  }

  function patchLibraryState(update: Partial<CollectionLibraryState>) {
    const next = { ...libraryStateRef.current, ...update };
    libraryStateRef.current = next;
    onLibraryStateChange(next);
  }

  async function handleSubmit(input: CreateCollection | UpdateCollection, mediaType?: "movie" | "tv") {
    if (editMode?.kind === "create") {
      const created = await gateway.createCollection(input as CreateCollection);
      await onChanged();
      onViewChange({ kind: "collection", collectionId: created.id,
        ...(created.type === "movie" ? { tmdbSearch: { query: created.name, mediaType: mediaType ?? "movie" } } : {}),
      });
      return;
    } else if (editMode?.kind === "edit") {
      await gateway.updateCollection(editMode.collection.id, input as UpdateCollection);
    }
    await onChanged();
  }

  async function handleMangaSettings(input: CollectionVolumeRangeInput) {
    if (editMode?.kind !== "edit" || editMode.collection.type !== "manga") return;
    if (!gateway.setCollectionVolumeRange) return;
    await gateway.setCollectionVolumeRange(editMode.collection.id, input);
    await onChanged();
  }

  async function toggleShowcase(collection: CollectionSummary) {
    try {
      await gateway.setCollectionShowcase(collection.id, !collection.showcase);
      await onChanged();
    } catch (error) {
      setMessage(commandErrorMessage(error, "쇼케이스를 변경하지 못했습니다."));
    }
  }

  async function removeCollection() {
    if (!deleteTarget) return;
    try {
      await gateway.deleteCollection(deleteTarget.id);
      setDeleteTarget(null);
      await onChanged();
    } catch (error) {
      setMessage(commandErrorMessage(error, "컬렉션을 삭제하지 못했습니다."));
    }
  }

  const openCollection = (collection: CollectionSummary, order = visible) => {
    navigationMemory?.set(scope, { scrollTop: stageRef.current?.scrollTop ?? 0, focusId: collection.id, page: exhibition.page, pick: true });
    if (onOpenWork && (collection.type === "game" || collection.type === "av" || collection.type === "movie")) onOpenWork(collection.id, order.map(item => item.id));
    else onViewChange({ kind: "collection", collectionId: collection.id });
  };

  // Cards call the latest handlers through this ref, so the list's render callback below changes only
  // with what the cards show. Re-rendering a few hundred cards for an unrelated browser update (the chrome
  // title on a type switch, the AV inbox, a toast) cost about a frame each.
  const latest = useRef({ openCollection, toggleShowcase });
  useLayoutEffect(() => { latest.current = { openCollection, toggleShowcase }; });
  const collectionMenu = useCallback((collection: CollectionSummary) => bindMenuItems(collectionActionDefs({ showcase: collection.showcase }), {
    edit: () => setEditMode({ kind: "edit", collection }),
    showcase: () => void latest.current.toggleShowcase(collection),
    delete: () => setDeleteTarget(collection),
  }), []);
  // 책장 keeps the per-work volume rows; 선반 uses the shared work cases.
  const mangaBookcase = typeFilter === "manga" && viewSettings.layout === "bookcase";
  const openMangaAt = (collection: CollectionSummary, volumeId: string | null) => {
    if (volumeId) requestMangaVolume(collection.id, volumeId);
    openCollection(collection);
  };
  const mangaShelfList = (items: CollectionSummary[], label: string) => <MangaShelfList items={items} label={label} size={viewSettings.spineSize ?? "normal"} board={releases.data?.board}
    pick={mangaPick} onPick={setMangaPick} menu={collectionMenu} onOpen={openMangaAt} />;

  const libraryRoot = library?.root ?? "";
  const { privacyMode } = usePrivacy();
  const shelfScale = spineScale("pc", typeFilter, viewSettings.spineSize ?? "normal");
  const spineData = useSpineShelfWorks(libraryItems, typeFilter === "av" ? "av" : typeFilter === "movie" ? "movie" : "game", { enabled: spineBookcase, gateway, root: libraryRoot, privacy: privacyMode, coverUrl: collectionCoverUrl, refreshKey: spineBatch.running, scale: shelfScale });
  const spineGroups = useMemo(() => spineBookcase ? shelfGroups(libraryItems, viewSettings.grouping).map(group => ({ label: group.label, works: group.items.map(spineData.toWork) })) : [],
    [spineBookcase, libraryItems, viewSettings.grouping, spineData.toWork]);
  const libraryById = useMemo(() => new Map(libraryItems.map(item => [item.id, item])), [libraryItems]);
  const spineMenu = useCallback((id: string) => { const item = libraryById.get(id); return item ? collectionMenu(item) : []; }, [libraryById, collectionMenu]);
  const openSpine = useCallback((id: string) => { const item = libraryById.get(id); if (item) latest.current.openCollection(item); }, [libraryById]);
  const spineControl = useRef<SpineShelfControl | null>(null);
  const spineShelfKey = `${libraryRoot}:${typeFilter}`;
  const spineEntrance = spineBookcase && !enteredSpineShelves.has(spineShelfKey);
  useEffect(() => { if (spineBookcase) enteredSpineShelves.add(spineShelfKey); }, [spineBookcase, spineShelfKey]);
  const board = releases.data?.board;
  const viewLayout = viewSettings.layout;
  const openFromCard = useCallback((collection: CollectionSummary) => latest.current.openCollection(collection), []);
  const renderCollection = useCallback((collection: CollectionSummary) => {
    // 쇼케이스 is laid out on the same shelf as the library (user, 2026-10-05): the paged exhibition wall
    // squeezed its cards until the names ran into the covers.
    const shelf = showcase || viewLayout === "shelf";
    return <ShelfCollectionCard key={collection.id} collection={collection} coverUrl={collectionCoverUrl(collection)} picked={pickedId === collection.id}
      shelf={shelf} work={collection.type !== "manga" || shelf} boardEntry={board?.get(collection.id)} inbox={inboxByWork.get(collection.id) ?? NO_INBOX}
      today={today} menu={collectionMenu} onPick={setPickedId} onOpen={openFromCard} />;
  }, [collectionMenu, pickedId, showcase, viewLayout, typeFilter, board, inboxByWork, today, libraryRoot, openFromCard]);

  const collectionActions = (
          <>
          <Menu
            label="새 컬렉션"
            trigger={<PlusIcon aria-hidden="true" />}
            items={[
              ...(typeFilter === "game" ? [{ id: "igdb", label: "IGDB에서 게임 추가", onSelect: () => setIgdbOpen(true) }] : []),
              ...(typeFilter === "manga" ? [{ id: "mangadex", label: "MangaDex에서 만화 추가", onSelect: () => setMangaDexOpen(true) }] : []),
              ...(typeFilter === "movie" ? [{ id: "tmdb", label: "TMDB에서 영화 추가", onSelect: () => setTmdbOpen(true) }] : []),
              { id: "manual", label: "직접 입력", onSelect: () => setEditMode({ kind: "create", type: typeFilter }) },
            ]}
          />
          </>
        );

  const inbox = Boolean(releaseProvider) || releaseCalendar || kakaoReviewOpen;
  const libraryView = !inbox && !showcase;
  const shortcuts = <div className="collection-shortcuts" role="group" aria-label="컬렉션 바로가기">
    <Button variant="quiet" size="sm" aria-pressed={showcase && !charactersOpen} aria-label="쇼케이스" onClick={() => { closeCharacters(); setShowcase(!showcase); }}>
      {showcase ? <SparklesSolidIcon aria-hidden="true" /> : <SparklesIcon aria-hidden="true" />}<span className="collection-shortcuts__label">쇼케이스</span>
    </Button>
    <Button variant="quiet" size="sm" aria-pressed={charactersOpen} aria-label="캐릭터" onClick={() => {
      if (charactersOpen) closeCharacters();
      else { favoritePlaces.set(library?.root ?? "", { open: true, scope: "all", detail: null, scrollTop: 0 }); setCharactersOpen(true); }
    }}>
      <UserGroupIcon aria-hidden="true" /><span className="collection-shortcuts__label">캐릭터</span>
    </Button>
    {(typeFilter === "game" || typeFilter === "movie") && <Button variant="quiet" size="sm" aria-pressed={releaseCalendar && !charactersOpen}
      aria-label={wishlistUnread > 0 ? `발매 캘린더 보기, 관심 목록 새 알림 ${wishlistUnread.toLocaleString()}개` : "발매 캘린더 보기"} onClick={openCalendar}>
      <CalendarDaysIcon aria-hidden="true" /><span className="collection-shortcuts__label">발매 캘린더</span>{wishlistUnread > 0 && <span className="collection-shortcuts__count is-new" aria-hidden="true">{wishlistUnread.toLocaleString()}</span>}
    </Button>}
    {typeFilter === "manga" && (!releaseProvider || showingCharacters) && <Button variant="quiet" size="sm"
      aria-label={unreadTotal > 0 ? `신간 보기, 새 알림 ${unreadTotal.toLocaleString()}개` : "신간 보기"} onClick={() => openInbox("kakao")}>
      <BellIcon aria-hidden="true" /><span className="collection-shortcuts__label">신간</span>{unreadTotal > 0 && <span className="collection-shortcuts__count is-new" aria-hidden="true">{unreadTotal.toLocaleString()}</span>}
    </Button>}
    {typeFilter === "manga" && unlinkedCount > 0 && <Button variant="quiet" size="sm" aria-label={`연결 점검 ${unlinkedCount}`} onClick={() => { closeCharacters(); setKakaoReviewOpen(true); }}><LinkIcon aria-hidden="true" /><span className="collection-shortcuts__label">연결 점검</span><span className="collection-shortcuts__count">{unlinkedCount}</span></Button>}
  </div>;
  const counts = useMemo(() => {
    const totals = { game: 0, manga: 0, movie: 0, av: 0 };
    for (const item of collections) if (!showcase || item.showcase) totals[item.type]++;
    return totals;
  }, [collections, showcase]);
  const typeOptions = TYPES.map(value => ({ value, label: TYPE_LABEL[value] }));

  const sectionRow = workspace && libraryState.rating === "all" ? null : <div className="collection-browser__section collection-browser__section--all">
    {/* The count is shown once, beside the title in the top bar. */}
    {!workspace && <h3>{filtered ? "검색 결과" : "전체"}</h3>}
    {libraryState.rating !== "all" && <button type="button" className="collection-filter-chip" aria-label="내 별점 필터 빼기" onClick={() => patchLibraryState({ rating: "all" })}>
      <StarSolidIcon className="collection-filter-chip__star" aria-hidden="true" /><span>내 별점 {ratingLabel(libraryState.rating)}</span>
      <span className="collection-filter-chip__x"><XMarkIcon aria-hidden="true" /></span>
    </button>}
  </div>;
  const leading = <>{typeFilter === "av" && <AvLinkInbox items={avInbox.items} collections={collections} api={avLinkApi} error={avInbox.error}
    onRefresh={avInbox.refresh} onCollectionsChanged={onChanged} />}{sectionRow}</>;
  const emptyLibrary = filtered ? <EmptyState title="조건에 맞는 작품 없음"><p>검색어 또는 별점 필터 변경 필요</p><Button onClick={() => patchLibraryState({ query: "", rating: "all" })}>검색·필터 초기화</Button></EmptyState>
    : <EmptyState title="컬렉션 없음"><p>등록된 작품 없음</p><Button type="button" onClick={() => typeFilter === "manga" ? setMangaDexOpen(true) : typeFilter === "game" ? setIgdbOpen(true) : typeFilter === "movie" ? setTmdbOpen(true) : setEditMode({ kind: "create", type: typeFilter })}>{typeFilter === "manga" ? "MangaDex에서 만화 추가" : typeFilter === "game" ? "IGDB에서 게임 추가" : typeFilter === "movie" ? "TMDB에서 영화 추가" : "직접 입력"}</Button></EmptyState>;

  // 관리 (games, PC only): 책등 받기; while it runs, its progress and 취소 take the row's place.
  const manageSection = typeFilter === "game" && gateway.fetchLaunchBoxSpines ? <ViewOptionsSection title="관리">
    {spineBatch.running
      ? <div className="collection-view-manage__run">
        <span role="status" className="collection-view-manage__status"><BusyLabel busy delay={400}>{spineBatch.phase} 받는 중 </BusyLabel><span>{spineBatch.processed}/{spineBatch.total}</span></span>
        <span className="collection-view-manage__grow" />
        <Button variant="ghost" size="sm" aria-label="책등 받기 취소" disabled={spineBatch.cancelling} onClick={() => void spineBatch.cancel()}>취소</Button>
      </div>
      : <button type="button" className="collection-view-manage__row" onClick={() => void spineBatch.run(collections, onChanged)}>
        <ArrowDownTrayIcon aria-hidden="true" /><span>책등 받기</span>
      </button>}
  </ViewOptionsSection> : null;
  // AV groups by performer on 선반 and 격자; its 책장 packs each work once, so it offers no grouping.
  const groupable = typeFilter === "game" || typeFilter === "movie" || (typeFilter === "av" && viewSettings.layout !== "bookcase");
  // 보기, in the shared order (DESIGN.md §12): 내 별점 → 배치 → 정렬 → 관리.
  const layouts = LAYOUTS.filter(({ value }) => value !== "bookcase" || hasBookcase(typeFilter));
  const viewControls = libraryView && performerGrid ? <Menu label="보기" align="end" triggerClassName="asset-toolbar__quiet-menu"
    trigger={<ViewOptionsLabel />} contentClassName="ui-view-options"
    content={<div className="ui-view-options__content" onKeyDown={event => event.stopPropagation()}>
      <PerformerViewOptions value={performerView} onChange={changePerformerView} />
    </div>} /> : libraryView ? <ViewOptionsMenu layout={viewSettings.layout} options={layouts} layoutShortcuts={graphite ? layoutShortcuts : undefined}
    onLayoutChange={layout => patchViewSettings({ layout })} perRow={viewSettings.perRow} min={5} max={12} onPerRowChange={perRow => patchViewSettings({ perRow })}
    sizeControl={spineBookcase || mangaBookcase ? <SpineSizeRow value={viewSettings.spineSize ?? "normal"} av={typeFilter === "av" || typeFilter === "movie"} onChange={spineSize => patchViewSettings({ spineSize })} /> : undefined}
    leading={<CollectionRatingSection rating={libraryState.rating} onChange={rating => patchLibraryState({ rating })} />}>
    <CollectionSortSection sort={libraryState.sort} direction={libraryState.direction} onSortChange={next => patchLibraryState(next)}
      movie={typeFilter === "movie"} av={typeFilter === "av"} grouping={groupable ? viewSettings.grouping : undefined} onGroupingChange={groupable ? grouping => patchViewSettings({ grouping }) : undefined} />
    {manageSection}
  </ViewOptionsMenu> : undefined;
  const collectionSearch = <Menu label="컬렉션 검색" align="end" trigger={<MagnifyingGlassIcon aria-hidden="true" />}
    content={<div className="collection-toolbar__rating" onKeyDown={event => event.stopPropagation()}>
      <TextInput type="search" aria-label={performerGrid ? "배우 이름 검색" : "제목 검색"} placeholder={performerGrid ? "배우 이름 검색" : "작품 제목 검색"} autoFocus value={libraryState.query} onChange={event => patchLibraryState({ query: event.target.value })} />
    </div>} />;
  const showSpineProgress = typeFilter === "game" && spineBatch.running;
  const toolbarControls = libraryView && (!graphite || showSpineProgress) ? <div className="collection-toolbar__controls">
    {!graphite && collectionSearch}
    {showSpineProgress && <span className="collection-toolbar__spine-progress">
      <span role="status" className="collection-toolbar__spine-status">
        <span className="collection-toolbar__spine-spinner" aria-hidden="true" />
        <span className="collection-toolbar__spine-phase">{spineBatch.phase}{" "}</span>
        <span className="collection-toolbar__spine-count">{spineBatch.processed}/{spineBatch.total}</span>
      </span>
      <Button variant="quiet" size="sm" disabled={spineBatch.cancelling} onClick={() => void spineBatch.cancel()}>취소</Button>
    </span>}
  </div> : undefined;

  const performerSwitch = avLibrary && <PerformerViewSwitch value={performerView.view} onChange={view => changePerformerView({ view })} />;
  const summary = <>
        {!graphite && performerSwitch}
        <span className="collection-toolbar__count" aria-label={performerGrid ? `배우 ${gridEntries.length}명` : `작품 ${visible.length.toLocaleString()}개`}>{(performerGrid ? gridEntries.length : visible.length).toLocaleString()}</span>
        {graphite && performerSwitch}
        {toolbarControls}
        <BusyLabel busy={pendingPerformers && !gridData.error}>배우 확인 중</BusyLabel>
        <BusyLabel busy={charactersOpen && !charactersReady} delay={400}>캐릭터 확인 중</BusyLabel>
  </>;
  const sectionBar = !workspace && !inbox && !showingCharacters ? (
    <SectionBar placement="toolbar" label="컬렉션 유형" options={typeOptions} value={typeFilter} onChange={setTypeFilter}
      afterSwitch={summary}
      trailing={<>{shortcuts}<div className="collection-shortcuts__end-slot">{viewControls && <><span className="collection-shortcuts__divider" aria-hidden="true" />{viewControls}</>}</div></>}
    />
  ) : undefined;

  const chrome: ViewChromeSpec = {
    navigation: <nav className="collection-index" aria-label="컬렉션 탐색">
      <div className="workspace-group-label">분류</div>
      <div role="radiogroup" aria-label="컬렉션 유형">
        {typeOptions.map(({ value, label }) => {
          const Icon = typeIcons[value];
          return <label key={value} className="collection-index__type">
            <input type="radio" name="collection-type" checked={typeFilter === value}
              aria-label={label} onChange={() => setTypeFilter(value)} />
            <Icon aria-hidden="true" />{label}<span aria-hidden="true">{counts[value].toLocaleString()}</span>
          </label>;
        })}
      </div>
      <div className="workspace-group-label">둘러보기</div>
      {shortcuts}
    </nav>,
    actions: collectionActions,
    summary: performerGrid ? `${PERFORMER_SORTS.find(option=>option.value===performerView.sort)!.label} ${performerDirections(performerView.sort).find(option=>option.value===performerView.direction)!.label}` : `${sortLabel(libraryState.sort, libraryState.direction)}${libraryState.rating !== "all" ? ` · 내 별점 ${ratingLabel(libraryState.rating)}` : ""}`,
    search: showcase ? undefined : { scope: releaseCalendar ? "발매 캘린더" : releaseProvider ? "신간" : `${sectionLabel} 컬렉션`, query: libraryState.query, label: performerGrid ? "배우 이름 검색" : "제목 검색", placeholder: performerGrid ? "배우 이름 검색" : "작품 제목 검색", onApply: (query) => patchLibraryState({ query }) },
  };

  const scrubberSort = useMemo<ScrubberSort>(() => performerGrid ? { kind: "value", values: gridEntries.map(entry=>performerSortLabel(entry,performerView.sort)) } : listCells ? { kind: "fallback" } : libraryState.sort === "name"
    ? {kind: "name", values: visible.map(work => work.name)}
    : {kind: "date", values: visible.map(work => libraryState.sort === "recent" ? work.createdAt : work.releaseDate ?? work.createdAt)},
  [performerGrid, gridEntries, performerView.sort, visible, listCells, libraryState.sort]);
  const listScrubber = useScrubberList(stageRef, performerGrid ? ".performer-card" : mangaBookcase ? ".manga-shelf-list__item" : ".collection-list__cell");
  // The spine shelf mounts only a window of rows, so it seeks by its own packing.
  const spineSeek = useCallback((index: number) => spineControl.current?.seek(index), []);
  const spineIndexAtScroll = useCallback(() => spineControl.current?.indexAtScroll() ?? 0, []);
  const scrubberList = spineBookcase ? { onSeek: spineSeek, indexAtScroll: spineIndexAtScroll } : listScrubber;
  const shelfPutDown = useShelfPutDown(() => { setPickedId(null); setMangaPick(null); });

  if (showingCharacters) return <FavoriteCharactersView root={library?.root ?? ""} state={favorites} catalog={favoriteCatalog.data} catalogError={favoriteCatalog.error}
    collections={collections} shortcuts={shortcuts} onBack={closeCharacters} onNavigate={onViewChange} onWork={work => openCollection(work, collections)} onRefreshCatalog={favoriteCatalog.refresh} />;

  return (
    <section className="collection-browser" data-design="graphite" aria-label="컬렉션">
      {!kakaoReviewOpen && (!releaseProvider || releaseCalendar) && <ViewToolbar sectionBar={sectionBar}
        title={releaseCalendar ? "발매 캘린더" : releaseProvider ? "신간" : showcase ? `${sectionLabel} 쇼케이스` : `${sectionLabel} 컬렉션`}
        titleContent={releaseCalendar ? "발매 캘린더" : releaseProvider ? "신간" : showcase ? `${sectionLabel} 쇼케이스` : sectionLabel}
        ariaLabel="컬렉션 도구"
        titleAccessory={workspace && !inbox ? summary : undefined}
        trailingAction={workspace && libraryView ? <div className="collection-arrange">
          {!performerGrid && <div ref={layoutShortcuts} role="group" aria-label="작품 배치">
            {layouts.map(({ value: layout, label, Icon }) =>
              <Button key={layout} variant="ghost" size="icon" title={label} aria-label={label} aria-pressed={viewLayout === layout}
                onClick={() => patchViewSettings({ layout })}><Icon aria-hidden="true" /></Button>)}
          </div>}
          {viewControls}
          {graphite && collectionSearch}
        </div> : undefined}
        leadingAction={libraryView ? undefined : <Button size="icon" variant="ghost" aria-label="컬렉션으로 돌아가기" onClick={inbox ? closeInbox : () => setShowcase(false)}><ArrowLeftIcon aria-hidden="true" /></Button>}
        chrome={chrome}
      />}
      {spineBatch.message && <Toast tone={spineBatch.error ? "error" : "status"} onDismiss={spineBatch.dismiss}>{spineBatch.message}</Toast>}
      {message && <Toast onDismiss={() => setMessage(null)}>{message}</Toast>}
      {charactersOpen && !charactersReady && (favorites.error || favoriteCatalog.error) && <Toast tone="error" actionLabel="다시 시도" onAction={() => { void favorites.refresh(); favoriteCatalog.refresh(); }} onDismiss={closeCharacters}>{favorites.error || favoriteCatalog.error}</Toast>}
      <div className={`collection-browser__stage${showcase ? " collection-browser__stage--showcase" : ""}`} inert={charactersOpen && !charactersReady}>
        {!inbox && !workspace && <div className="collection-browser__heading">
          <div>
            <h3>{sectionLabel} {showcase ? "쇼케이스" : "컬렉션"}</h3>
          </div>
          <span>{showcase ? "선정 작품" : "작품"} {visible.length}개</span>
        </div>}
        <div
          className="collection-browser__content-final"
          data-search-results=""
          onContextMenu={(event) => {
            if (inbox || (event.target as HTMLElement).closest(".collection-card, .performer-card, .manga-shelf-row, .ui-section-bar, .spine, .spine-shelf__out")) return;
            event.preventDefault();
            setEditMode({ kind: "create", type: typeFilter });
          }}
        >
          {kakaoReviewOpen && <KakaoReviewScreen collections={collections} data={kakaoReviews} coverUrl={collectionCoverUrl} onBack={() => setKakaoReviewOpen(false)} onChanged={onChanged} />}
          {releaseProvider && !releaseCalendar && <CollectionReleases chrome={chrome} onBack={closeInbox} provider={releaseProvider} collections={collections} data={releases.data} loading={releases.loading} error={releases.error}
            query={libraryState.query} coverUrl={collectionCoverUrl} onOpen={collectionId => onViewChange({ kind: "collection", collectionId })} onChanged={onChanged} onProviderChange={openInbox} />}
          {releaseCalendar && <ReleaseCalendarView query={libraryState.query} onWishlistChange={setUnreadCount}
            onOpenSettings={() => onViewChange({ kind: "settings", section: "connection" })} />}
          {!inbox && showcase && visible.length > 0 && <div ref={stageRef} className="collection-browser__list-scroll" tabIndex={0} data-cover-scroll-root="" onScroll={rememberStageScroll} {...shelfPutDown}>
            <CollectionList items={visible} showcase="auto" windowRows pickedId={pickedId} restoredFocusId={navigationMemory?.get(scope)?.focusId} view={{ ...viewSettings, layout: "shelf", grouping: "sort" }} render={renderCollection} label={`${sectionLabel} 쇼케이스`} onPick={setPickedId} />
          </div>}
          {!inbox && showcase && visible.length === 0 && <div className="collection-browser__showcase-scroll"><div className="collection-browser__empty"><EmptyState title="쇼케이스에 컬렉션 없음">라이브러리에서 쇼케이스에 추가한 컬렉션이 여기에 표시됩니다.</EmptyState></div></div>}
          {!inbox && !showcase && <div ref={stageRef} className="collection-browser__list-scroll" tabIndex={0} data-cover-scroll-root="" onScroll={rememberStageScroll} {...shelfPutDown}>
            {gridData.error && (performerGrid || pendingPerformers) && <p role="alert">{gridData.error}<Button variant="ghost" onClick={gridData.retry}>다시 시도</Button></p>}
            {!performerGrid && leading}
            {performerGrid ? gridData.entries ? <PerformerGrid entries={gridEntries} sort={performerView.sort} columns={performerView.columns} onOpen={openGridPerformer} renderPortrait={({person})=><AvPortrait portrait={person.portrait} name={performerName(person).primary} size="performer" stable/>}/> : <BusyLabel busy>배우 확인 중</BusyLabel>
              : mangaBookcase ? mangaShelfList(libraryItems, `${sectionLabel} 작품 목록`)
              : spineBookcase ? spineData.settled && libraryItems.length > 0 && <SpineShelf key={typeFilter} groups={spineGroups} scale={shelfScale} label={`${sectionLabel} 작품 목록`}
                pickedId={pickedId} onPick={setPickedId} onOpen={openSpine} privacy={privacyMode} menu={spineMenu} onWindow={spineData.onWindow} prepare={spineData.prepare} controlRef={spineControl}
                restoredFocusId={navigationMemory?.get(scope)?.focusId} restorePick={returnPick.current.pick} entrance={spineEntrance} />
              : holdList ? null
              : <CollectionList items={libraryItems} groups={listGroups} windowRows pickedId={pickedId} restoredFocusId={navigationMemory?.get(scope)?.focusId} view={viewSettings} render={renderCollection} label={`${sectionLabel} 작품 목록`} onPick={setPickedId} />}
            {(performerGrid ? !!gridData.entries && gridEntries.length === 0 : visible.length === 0) && <div className="collection-browser__empty">{performerGrid ? <EmptyState title="조건에 맞는 배우가 없습니다"/> : emptyLibrary}</div>}
          </div>}
          {!inbox && !showcase && <Scrubber key={`${typeFilter}:${performerGrid ? 'performers' : viewSettings.layout}`} input="pointer" scrollRef={stageRef} total={performerGrid ? gridEntries.length : listCells?.length ?? visible.length} sort={scrubberSort} {...scrubberList} />}

        </div>
      </div>
      {performer && <div className="work-person-page"><AvPerformerPage personId={performer} api={avApi} onBack={() => setPerformer(null)}
        onOpenCollection={id => {
          const work = collections.find(item => item.id === id);
          if (!work) return;
          openCollection(work);
          const entry = navigationMemory?.get(scope);
          if (entry) navigationMemory!.set(scope, { ...entry, performer });
        }}
        onOpenPerformer={setPerformer} onOpenSettings={() => { setPerformer(null); onViewChange({ kind: "settings", section: "connection" }); }} /></div>}
      {editMode && (
        <CollectionEditDialog
          open
          mode={editMode}
          onClose={() => setEditMode(null)}
          onSubmit={handleSubmit}
          onRestore={async (type, name) => {
            const restored = await restoreCollectionByName(gateway, type, name);
            await onChanged();
            onViewChange({ kind: "collection", collectionId: restored.id });
          }}
          onSubmitMangaSettings={editMode.kind === "edit" && editMode.collection.type === "manga" ? handleMangaSettings : undefined}
        />
      )}
      {mangaDexOpen && (
        <MangaDexImportDialog
          open
          target={{ kind: "new" }}
          onClose={() => setMangaDexOpen(false)}
          onApplied={async (collection) => {
            await onChanged();
            onViewChange({ kind: "collection", collectionId: collection.id });
          }}
        />
      )}
      {igdbOpen && (
        <IgdbImportDialog
          open
          target={{ kind: "new" }}
          onClose={() => setIgdbOpen(false)}
          onOpenSettings={() => {
            setIgdbOpen(false);
            onViewChange({ kind: "settings", section: "connection" });
          }}
          onApplied={async (collection) => {
            try {
              await onChanged();
              onViewChange({ kind: "collection", collectionId: collection.id });
            } catch (error) {
              setMessage(commandErrorMessage(error, "IGDB 게임을 불러온 뒤 화면을 갱신하지 못했습니다."));
            }
          }}
        />
      )}
      {tmdbOpen && (
        <TmdbMovieDialog
          open
          target={{ kind: "new" }}
          onClose={() => setTmdbOpen(false)}
          onOpenSettings={() => {
            setTmdbOpen(false);
            onViewChange({ kind: "settings", section: "connection" });
          }}
          onApplied={async (collection) => {
            try {
              await onChanged();
              onViewChange({ kind: "collection", collectionId: collection.id });
            } catch (error) {
              setMessage(commandErrorMessage(error, "TMDB 영화를 불러온 뒤 화면을 갱신하지 못했습니다."));
            }
          }}
        />
      )}
      {deleteTarget && (
        <Dialog open title="휴지통으로" onClose={() => setDeleteTarget(null)}>
          <div className="collection-browser__delete">
            <p>컬렉션 '{deleteTarget.name}'을 휴지통으로 옮깁니다. 속한 자산은 라이브러리에 보존됩니다.</p>
            <div className="ui-dialog__actions">
              <Button type="button" onClick={() => setDeleteTarget(null)}>취소</Button>
              <Button type="button" variant="danger" onClick={() => void removeCollection()}>휴지통으로</Button>
            </div>
          </div>
        </Dialog>
      )}
    </section>
  );
}

const SORT_OPTIONS: Array<[CollectionLibrarySort, "asc" | "desc", string]> = [
  ["media_date", "desc", "최신순"],
  ["media_date", "asc", "오래된순"],
  ["recent", "desc", "최근 추가 · 최신순"],
  ["recent", "asc", "최근 추가 · 오래된순"],
  ["name", "asc", "제목 · 가나다순"],
  ["name", "desc", "제목 · 역순"],
];

function sortLabel(sort: CollectionLibrarySort, direction: "asc" | "desc"): string {
  return SORT_OPTIONS.find(([value, order]) => value === sort && order === direction)?.[2] ?? "최근 추가";
}

function ratingLabel(rating: CollectionLibraryState["rating"]): string {
  return rating === "all" ? "전체" : rating === "unrated" ? "미평가" : rating.toFixed(1);
}
