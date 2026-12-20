// Counts how often each card renders (the real card is rendered underneath).
const cardRenders = vi.hoisted(() => new Map<string, number>());
vi.mock("./CollectionCard", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./CollectionCard")>();
  return { ...actual, CollectionCard: (props: Parameters<typeof actual.CollectionCard>[0]) => { cardRenders.set(props.collection.id, (cardRenders.get(props.collection.id) ?? 0) + 1); return actual.CollectionCard(props); } };
});
// Raster lifecycle is covered separately; jsdom has no canvas/WebGL implementation.
vi.mock("./physical/collectibleRuntime", async (importOriginal) => ({
  ...await importOriginal<typeof import("./physical/collectibleRuntime")>(),
  acquireCover: (_request: unknown, listener: (value: null) => void) => { listener(null); return () => undefined; },
  attachLiveBook: (_host: unknown, _request: unknown, onReady: (value: boolean) => void) => { onReady(false); return { tilt: () => undefined, refresh: () => undefined, dispose: () => undefined }; },
}));

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import { AppShell } from "../layout/AppShell";
import { ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { useWorkspaceChrome } from "../layout/WorkspaceChromeContext";
import type { CollectionSummary, CollectionTrackingGateway, CollectionUpdateProvider, LibraryGateway, ReleaseBoardEntry, ReleaseInboxItem, ReleaseCalendarGateway } from "../library/types";
import { CollectionBrowser, type CollectionNavigationMemory } from "./CollectionBrowser";
import { createDefaultCollectionLibraryState } from "./collectionLibrary";
import { resetReleaseDataForTests } from "./releaseData";
import type { AvLinkApi } from "./AvLinkInbox";
import { resetMangaShelvesForTests } from "./MangaShelfList";
import type { AvGateway } from "./avTypes";
afterEach(() => { cleanup(); localStorage.clear(); resetReleaseDataForTests(); });

const sample: CollectionSummary = {
  id: "c1",
  name: "Astral Chain",
  description: null,
  type: "game",
  coverAssetId: null,
  selectedWorkArtworkId: null,
  selectedHeroArtworkId: null,
  selectedBackdropArtworkId: null,
  assetCount: 3,
  unreadReleaseCount: 0,
  year: 2019,
  originalTitle: null,
  runtimeMinutes: null,
  author: "PlatinumGames",
  developer: "PlatinumGames",
  publisher: null,
  platforms: null,
  productionCompany: null,
  releaseDate: null,
  director: null,
  externalScore: 87,
  myScore: 5,
  genres: null,
  overview: null,
  showcase: false,
  showcaseOrder: null,
  createdAt: "t",
  updatedAt: "t",
};

function renderBrowser(props: {
  graphite?: boolean;
  collections: CollectionSummary[];
  typeFilter: CollectionSummary["type"];
  showcase: boolean;
  onViewChange?: () => void;
  onOpenWork?: (id: string, order: string[]) => void;
  onChanged?: () => Promise<void>;
  libraryState?: ReturnType<typeof createDefaultCollectionLibraryState>["game"];
  onLibraryStateChange?: (next: ReturnType<typeof createDefaultCollectionLibraryState>["game"]) => void;
  tracking?: CollectionTrackingGateway;
  releaseProvider?: CollectionUpdateProvider;
  releaseCalendar?: boolean;
  kakaoReview?: boolean;
  calendarApi?: ReleaseCalendarGateway;
  avLinkApi?: AvLinkApi;
  fetchLaunchBoxSpines?: LibraryGateway["fetchLaunchBoxSpines"];
  patch?: (gateway: LibraryGateway) => void;
  navigationMemory?: CollectionNavigationMemory;
  avApi?: AvGateway;
}) {
  const gateway = createGateway();
  props.patch?.(gateway);
  if (props.fetchLaunchBoxSpines) gateway.fetchLaunchBoxSpines = props.fetchLaunchBoxSpines;
  if (props.tracking) gateway.collectionTracking = props.tracking;
  if (props.calendarApi) gateway.releaseCalendar = props.calendarApi;
  function Harness() {
    const [state, setState] = useState(props.libraryState ?? createDefaultCollectionLibraryState().game);
    return <LibraryProvider gateway={gateway}><CollectionBrowser releaseProvider={props.releaseProvider} releaseCalendar={props.releaseCalendar} kakaoReview={props.kakaoReview} avLinkApi={props.avLinkApi} avApi={props.avApi} navigationMemory={props.navigationMemory}
      collections={props.collections} typeFilter={props.typeFilter} showcase={props.showcase}
      onOpenWork={props.onOpenWork} onViewChange={props.onViewChange ?? (() => undefined)} onChanged={props.onChanged ?? (async () => undefined)}
      libraryState={state} onLibraryStateChange={(next) => { props.onLibraryStateChange?.(next); setState(next); }}
    /></LibraryProvider>;
  }
  render(
    <WorkspaceChromeProvider scope="collections-test">
      <div className="workspace-titlebar"><ChromeTarget name="header" /></div>
      <ChromeTarget name="navigation" />
      <SearchProbe />
      {props.graphite ? <AppShell graphite sidebar={null} content={<Harness />} /> : <Harness />}
    </WorkspaceChromeProvider>,
  );
  return gateway;
}

/** Stands in for the 찾기 palette: exposes the registered search label and applies a query. */
function SearchProbe() {
  const chrome = useWorkspaceChrome();
  return <><output data-testid="search-label">{chrome?.meta?.search?.label ?? ""}</output>
    <button type="button" onClick={() => chrome?.applySearch("nier")}>팔레트 검색 적용</button></>;
}

describe("CollectionBrowser", () => {
  it("keeps works painted until performer data is complete, then counts performers and remembers the view", async () => {
    type Credits = Awaited<ReturnType<NonNullable<AvGateway['listPerformerCredits']>>>;
    let resolveCredits!: (value: Credits) => void;
    const credits = new Promise<Credits>(resolve => { resolveCredits = resolve; });
    const avApi = {listPerformerCredits:vi.fn(()=>credits)} as unknown as AvGateway;
    renderBrowser({collections:[{...sample,id:'grid-work',name:'Grid work',type:'av'}],typeFilter:'av',showcase:false,avApi});
    await userEvent.click(screen.getByRole('tab',{name:'배우'}));
    expect(screen.getByRole('group',{name:'AV 작품 목록'})).toBeInTheDocument();
    await act(async()=>resolveCredits({people:[{id:'grid-person',displayName:'Grid performer',nameJa:'別名',portrait:null,profile:{birthDate:'1998',cup:'F'}}],credits:[{collectionId:'grid-work',personId:'grid-person',order:0}]}));
    expect(await screen.findByRole('button',{name:/Grid performer/})).toBeInTheDocument();
    expect(screen.getByLabelText('배우 1명')).toBeInTheDocument();
    expect(screen.queryByRole('group',{name:'AV 작품 목록'})).not.toBeInTheDocument();
    expect(screen.queryByText('別名')).not.toBeInTheDocument();
    expect(screen.getByTestId('search-label')).toHaveTextContent('배우 이름 검색');
    await userEvent.click(screen.getByRole('button',{name:'보기'}));
    expect(screen.queryByRole('slider',{name:'내 별점'})).not.toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    cleanup();
    renderBrowser({collections:[{...sample,id:'grid-work',name:'Grid work',type:'av'}],typeFilter:'av',showcase:false,avApi});
    expect(await screen.findByRole('button',{name:/Grid performer/})).toBeInTheDocument();
    expect(screen.getByRole('tab',{name:'배우'})).toHaveAttribute('aria-selected','true');
  });
  it("opens a newly created series with its title and TV search intent", async () => {
    const user = userEvent.setup();
    const onViewChange = vi.fn();
    const onChanged = vi.fn().mockResolvedValue(undefined);
    const gateway = renderBrowser({ collections: [], typeFilter: "movie", showcase: false, onViewChange, onChanged });
    vi.mocked(gateway.createCollection).mockResolvedValue({ ...sample, id: "new-tv", name: "시리즈 제목", type: "movie" });
    await user.click(screen.getByRole("button", { name: "새 컬렉션" }));
    await user.click(await screen.findByRole("menuitem", { name: "직접 입력" }));
    await user.click(screen.getByRole("button", { name: "시리즈" }));
    await user.type(screen.getByRole("textbox", { name: "이름" }), "시리즈 제목");
    await user.click(screen.getByRole("button", { name: "저장" }));
    await waitFor(() => expect(onViewChange).toHaveBeenCalledWith({ kind: "collection", collectionId: "new-tv", tmdbSearch: { query: "시리즈 제목", mediaType: "tv" } }));
    expect(onChanged).toHaveBeenCalledOnce();
  });
  it("groups AV works by performer: a shared work under each performer, 배우 없음 last, the heading opens the performer page", async () => {
    const user = userEvent.setup();
    localStorage.setItem("lakomics.collections.view.av.v1", JSON.stringify({ layout: "shelf", perRow: 8, grouping: "sort" }));
    const av = (id: string, name: string): CollectionSummary => ({ ...sample, id, name, type: "av" });
    const avApi = {
      listPerformerCredits: vi.fn().mockResolvedValue({
        people: [{ id: "mio", displayName: "하야세 미오", nameJa: "早瀬みお", portrait: null }, { id: "rin", displayName: "아마노 린", nameJa: null, portrait: null }],
        credits: [{ collectionId: "duo", personId: "mio", order: 0 }, { collectionId: "duo", personId: "rin", order: 1 }, { collectionId: "solo", personId: "rin", order: 0 }],
      }),
      getPerformer: vi.fn(() => new Promise(() => undefined)),
    } as unknown as AvGateway;
    renderBrowser({ collections: [av("duo", "둘이서"), av("solo", "혼자서"), av("bare", "배우 미상")], typeFilter: "av", showcase: false, avApi });
    await user.click(screen.getByRole("button", { name: "보기" }));
    const grouping = within(screen.getByRole("radiogroup", { name: "묶기" }));
    expect(grouping.getAllByRole("radio").map(radio => radio.getAttribute("aria-label"))).toEqual(["안 묶음", "배우"]);
    await user.click(grouping.getByRole("radio", { name: "배우" }));
    expect(JSON.parse(localStorage.getItem("lakomics.collections.view.av.v1")!)).toMatchObject({ grouping: "performer" });
    await user.keyboard("{Escape}");
    const list = await screen.findByRole("group", { name: "AV 작품 목록" });
    await waitFor(() => expect(list.querySelectorAll(".collection-list__group")).toHaveLength(3));
    // Both are first credited somewhere, so the shown name orders them; the Japanese name sits under the name.
    expect([...list.querySelectorAll(".collection-list__group")].map(group => group.querySelector("button")?.getAttribute("aria-label") ?? group.textContent)).toEqual(["아마노 린 2편", "하야세 미오 1편", "배우 없음 1편"]);
    expect(within(list).getByText("早瀬みお")).toHaveAttribute("lang", "ja");
    // Four cells for three works: 둘이서 stands under both performers; the toolbar still counts works.
    expect(list.querySelectorAll(".collection-list__cell")).toHaveLength(4);
    expect(screen.getByLabelText("작품 3개")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "아마노 린 2편" }));
    expect(avApi.getPerformer).toHaveBeenCalledWith("rin");
    expect(await screen.findByRole("article", { name: "AV 배우 상세" })).toBeInTheDocument();
  });

  it("sets sort and filters rating from the one 보기 menu", async () => {
    const onLibraryStateChange = vi.fn();
    renderBrowser({ collections: [sample], typeFilter: "game", showcase: false, onLibraryStateChange });
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "보기" }));
    await user.click(within(screen.getByRole("radiogroup", { name: "정렬 기준" })).getByRole("radio", { name: "제목" }));
    expect(onLibraryStateChange).toHaveBeenLastCalledWith({ ...createDefaultCollectionLibraryState().game, sort: "name", direction: "asc" });
    const rating = screen.getByRole("slider", { name: "내 별점" });
    expect(rating).toHaveValue("0");
    fireEvent.change(rating, { target: { value: "9" } });
    expect(onLibraryStateChange).toHaveBeenLastCalledWith(expect.objectContaining({ sort: "name", direction: "asc", rating: 4.5 }));
    expect(rating).toHaveValue("9");expect(rating).toHaveAttribute("aria-valuetext", "★ 4.5");
    expect(screen.queryByRole("button", { name: /Astral Chain/ })).not.toBeInTheDocument();
    // The keyboard steps one half-star at a time, like any range input.
    fireEvent.change(rating, { target: { value: "10" } });
    expect(onLibraryStateChange).toHaveBeenLastCalledWith(expect.objectContaining({ rating: 5 }));
    expect(screen.getByRole("button", { name: /Astral Chain/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "미평가" }));
    expect(onLibraryStateChange).toHaveBeenLastCalledWith(expect.objectContaining({rating:"unrated"}));
    expect(screen.getByRole("button", { name: "미평가" })).toHaveAttribute("aria-pressed", "true");
    expect(rating).toHaveAttribute("aria-valuetext", "미평가");
    // A set filter offers 초기화 in the section label.
    await user.click(screen.getByRole("button", { name: "초기화" }));
    expect(onLibraryStateChange).toHaveBeenLastCalledWith(expect.objectContaining({rating:"all"}));
    expect(screen.queryByRole("button", { name: "초기화" })).not.toBeInTheDocument();
  });

  const trackingWith = (items: ReleaseInboxItem[]) => ({ listInbox: vi.fn().mockResolvedValue(items), acknowledge: vi.fn(), setOwnedCount: vi.fn(), listOwnership: vi.fn(), setOwnership: vi.fn() }) as unknown as CollectionTrackingGateway;
  const manga = { ...sample, id: "m1", type: "manga" as const };

  const board = (collectionId: string, owned: number | null, kakao: [number, string | null][], mangadex: number | null = null, watch = true): ReleaseBoardEntry => ({
    collectionId, releaseWatch: { enabled: watch, available: true }, ownedVolumes: owned == null ? [] : [{ editionIndex: 0, count: owned }],
    releaseSchedule: { kakao: { editionIndex: 0, checkedAt: null, volumes: kakao.map(([volumeNumber, date]) => ({ volumeNumber, date, status: null })) }, mangadex: mangadex == null ? null : { checkedAt: null, latestVolume: mangadex, volumes: [] } },
  });
  const event = (collectionId: string, id: string, volumeNumber: number, currentValue: string | null, provider: ReleaseInboxItem["provider"] = "kakao"): ReleaseInboxItem =>
    ({ collectionId, collectionName: collectionId, provider, event: { id, kind: "new_volume", volumeNumber, previousValue: null, currentValue, detectedAt: new Date().toISOString() } });

  it("acknowledges one work's exact events and keeps the release information", async () => {
    const onChanged = vi.fn().mockResolvedValue(undefined);
    const year = new Date().getFullYear();
    const tracking = { ...trackingWith([event("a", "a1", 3, `${year - 1}-09-16`), event("a", "a2", 4, null, "mangadex"), event("z", "z1", 1, null)]), releaseBoard: vi.fn().mockResolvedValue([board("a", 2, [[3, `${year - 1}-09-16`]], 4)]) } as unknown as CollectionTrackingGateway;
    renderBrowser({ collections: [{ ...manga, id: "a", name: "가 작품" }, { ...manga, id: "z", name: "z" }], typeFilter: "manga", showcase: false, tracking, onChanged, releaseProvider: "kakao" });
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "가 작품 확인" }));
    expect(tracking.acknowledge).toHaveBeenCalledWith("a", ["a1", "a2"]);
    await waitFor(() => expect(screen.queryByLabelText("새 알림 2개")).not.toBeInTheDocument());
    expect(screen.getByRole("row", { name: "가 작품" })).toHaveTextContent("3권");
    expect(onChanged).not.toHaveBeenCalled();
    // Unwatched works stay as passive information.
    expect(screen.getByRole("heading", { name: "다른 작품 신간" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "z" })).toHaveTextContent("1권 새로 나옴");
  });

  it("picks with click and arrows, then opens with Enter or double-click", async () => {
    const onOpenWork = vi.fn();
    const works = Array.from({ length: 10 }, (_, index) => ({ ...sample, id: `key-${index}`, name: `작품 ${index}` }));
    renderBrowser({ collections: works, typeFilter: "game", showcase: false, onOpenWork });
    const user = userEvent.setup();
    const first = screen.getByRole("button", { name: /작품 0/ });
    await user.click(first);
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(onOpenWork).not.toHaveBeenCalled();
    await user.keyboard("{ArrowDown}");
    const eighth = screen.getByRole("button", { name: /작품 8/ });
    expect(eighth).toHaveFocus(); expect(eighth).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{Enter}");
    expect(onOpenWork).toHaveBeenLastCalledWith("key-8", works.map(work => work.id));
    await user.dblClick(first);
    expect(onOpenWork).toHaveBeenLastCalledWith("key-0", works.map(work => work.id));
  });

  it("prefers the media-vault cover asset over the source preview", () => {
    renderBrowser({
      collections: [{ ...sample, coverAssetId: "asset-1", sourcePath: "games/astral-chain" }],
      typeFilter: "game",
      showcase: false,
    });

    expect(screen.getByAltText("Astral Chain")).toHaveAttribute(
      "src",
      "http://lakomics.localhost/thumbnail/asset-1",
    );
  });

  it("leaves Showcase through Back and retains it when choosing a type", async () => {
    const user = userEvent.setup();
    const onViewChange = vi.fn();
    renderBrowser({ collections: [{ ...sample, showcase: true }], typeFilter: "game", showcase: true, onViewChange });
    // A drill-down, not a mode: the type section stays current and the library controls step aside.
    expect(screen.getByRole("radio", { name: "게임" })).toBeChecked();
    expect(screen.queryByRole("combobox", { name: "정렬" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "정렬" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "컬렉션으로 돌아가기" }));
    expect(onViewChange).toHaveBeenLastCalledWith({ kind: "collections", typeFilter: "game", showcase: false });
    onViewChange.mockClear();
    await user.click(screen.getByRole("radio", { name: "게임" }));
    expect(onViewChange).not.toHaveBeenCalled();
    await user.click(screen.getByRole("radio", { name: "만화" }));
    expect(onViewChange).toHaveBeenLastCalledWith({ kind: "collections", typeFilter: "manga", showcase: true });
  });

  it("opens the created movie after a successful TMDB import", async () => {
    const user = userEvent.setup();
    const onViewChange = vi.fn();
    const onChanged = vi.fn().mockResolvedValue(undefined);
    const movie = { ...sample, id: "movie-1", name: "기생충", type: "movie" as const };
    const gateway = renderBrowser({ collections: [], typeFilter: "movie", showcase: false, onViewChange, onChanged });
    vi.mocked(gateway.searchTmdbMovies).mockResolvedValue([{ movieId: 10494, title: "기생충", originalTitle: "Parasite", releaseDate: "2019-05-30", posterPath: "/poster.jpg" }]);
    vi.mocked(gateway.previewTmdbMovie).mockResolvedValue({ movieId: 10494, proposedTitle: "기생충", originalTitle: "Parasite", releaseDate: "2019-05-30", runtimeMinutes: 132, director: "봉준호", productionCompany: null, genres: "드라마", overview: "이야기", externalScore: 87, posters: [{ filePath: "/poster.jpg", width: 500, height: 750 }], backdrops: [] });
    vi.mocked(gateway.applyTmdbMovie).mockResolvedValue(movie);

    await user.click(screen.getByRole("button", { name: "TMDB에서 영화 추가" }));
    await user.type(screen.getByRole("searchbox", { name: "영화 검색" }), "기생충");
    await user.click(screen.getByRole("button", { name: "검색" }));
    await user.click(await screen.findByRole("button", { name: /기생충/ }));
    await user.click(screen.getByRole("button", { name: "다음" }));
    await user.click(screen.getByRole("radio", { name: /poster\.jpg/ }));
    await user.click(screen.getByRole("button", { name: "가져오기" }));

    await waitFor(() => expect(onChanged).toHaveBeenCalledOnce());
    expect(onViewChange).toHaveBeenCalledWith({ kind: "collection", collectionId: "movie-1" });
  });

  it("routes IGDB credential setup through Settings and closes import", async () => {
    const user = userEvent.setup();
    const onViewChange = vi.fn();
    const gateway = renderBrowser({ collections: [], typeFilter: "game", showcase: false, onViewChange });
    vi.mocked(gateway.searchIgdbGames).mockRejectedValue({ code: "igdb_credential_not_configured", message: "secret" });
    await user.click(screen.getByRole("button", { name: "IGDB에서 게임 추가" }));
    await user.type(screen.getByRole("searchbox", { name: "게임 검색" }), "astral");
    await user.click(screen.getByRole("button", { name: "검색" }));
    await user.click(await screen.findByRole("button", { name: "IGDB 설정 열기" }));
    expect(onViewChange).toHaveBeenCalledWith({ kind: "settings", section: "connection" });
    expect(screen.queryByRole("heading", { name: "IGDB에서 게임 추가" })).not.toBeInTheDocument();
  });

});

describe("CollectionBrowser manga shelf", () => {
  afterEach(() => resetMangaShelvesForTests());
  const manga = (id: string, name: string, extra: Partial<CollectionSummary> = {}): CollectionSummary => ({ ...sample, id, name, type: "manga", ...extra });
  it("defaults manga to one paper book per work on the shared shelf and Showcase plank", async () => {
    const onViewChange = vi.fn();
    const gateway = renderBrowser({ collections: [manga("m1", "다이의 대모험", { selectedWorkArtworkId: "cover-m1", showcase: true }), manga("m2", "빈 작품")], typeFilter: "manga", showcase: false, onViewChange });
    const list = screen.getByRole("group", { name: "만화 작품 목록" });
    expect(list).toHaveClass("collection-list--shelf");
    expect(list.querySelectorAll(".collection-light-case--book")).toHaveLength(2);
    expect(list.querySelector(".manga-shelf-row")).toBeNull();
    expect(list.querySelector(".collection-list__group")).toBeNull();
    expect(list.querySelectorAll(".collection-list__plank")).toHaveLength(1);
    expect(list.querySelector(".cs-front img")).toHaveAttribute("src", "http://lakomics.localhost/work-artwork-thumbnail/cover-m1");
    expect(list.querySelector('.cs-spine .manga-jspine-title')).toHaveTextContent("다이의 대모험");
    expect(gateway.listCollectionVolumes).not.toHaveBeenCalled();
    const first = within(list).getByRole("button", { name: /다이의 대모험/ });
    fireEvent.click(first);
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(first.querySelector(".collection-light-case")).toHaveAttribute("data-front");
    expect(onViewChange).not.toHaveBeenCalled();
    fireEvent.click(first);
    expect(onViewChange).toHaveBeenLastCalledWith({ kind: "collection", collectionId: "m1" });
    fireEvent.keyDown(within(list).getByRole("button", { name: /빈 작품/ }), { key: "Enter" });
    expect(onViewChange).toHaveBeenLastCalledWith({ kind: "collection", collectionId: "m2" });
    expect(screen.getByRole("button", { name: "쇼케이스" })).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "쇼케이스" })).not.toBeInTheDocument();
  });

});

function createGateway(): LibraryGateway {
  return {
    resetJapaneseCatalogCheckpoint: vi.fn(),
    getCatalogVisibilityPolicy: vi.fn().mockResolvedValue({ hiddenCategories: [], blockedTags: [] }),
    setCatalogCategoryHidden: vi.fn(),
    setCatalogTagBlocked: vi.fn(),
    getIgdbCredentialStatus: vi.fn(),
    setIgdbCredentials: vi.fn(),
    deleteIgdbCredentials: vi.fn(),
    searchIgdbGames: vi.fn(),
    previewIgdbGame: vi.fn(),
    applyIgdbGame: vi.fn(),
    refreshIgdbGame: vi.fn(),
    getIgdbConnection: vi.fn(),
    replaceIgdbGameArtwork: vi.fn(),
    getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    setStashdbCredentials: vi.fn(),
    deleteStashdbCredentials: vi.fn(),
    getTmdbCredentialStatus: vi.fn(),
    setTmdbToken: vi.fn(),
    deleteTmdbToken: vi.fn(),
    searchTmdbMovies: vi.fn(),
    previewTmdbMovie: vi.fn(),
    applyTmdbMovie: vi.fn(),
    refreshTmdbMovie: vi.fn(),
    getTmdbConnection: vi.fn(),
    replaceTmdbMovieArtwork: vi.fn(),
    openLibrary: vi.fn(),
    importVckCatalog: vi.fn(), getOnlineCatalogStatus: vi.fn(), searchCatalogGroups: vi.fn(), getCatalogGroupEditions: vi.fn(), setCatalogGroupRepresentative: vi.fn(), listCatalogReview: vi.fn(), generateCatalogReview: vi.fn(), decideCatalogReview: vi.fn(), searchOnlineCatalog: vi.fn(), suggestOnlineCatalog: vi.fn(), updateOnlineCatalog: vi.fn(), setOnlineCatalogUpdateSettings: vi.fn(), runDueOnlineCatalogUpdate: vi.fn(), getCloudCaptureSettings: vi.fn().mockResolvedValue({ enabled: false, apiBaseUrl: null, tokenConfigured: false }), setCloudCaptureSettings: vi.fn(), setCloudApiToken: vi.fn(), deleteCloudApiToken: vi.fn(), testCloudCaptureConnection: vi.fn().mockResolvedValue({ pendingCount: 0 }), runDueCloudCaptureSync: vi.fn().mockResolvedValue({ attempted: 0, acknowledged: 0, failed: 0, reviewPending: 0, added: 0, videoAdded: 0, classificationChanged: 0 }), cloudBackfillPreflight: vi.fn(), cloudBackfillSeed: vi.fn(), cloudBackfillRunCycle: vi.fn(), cloudBackfillProgress: vi.fn(), cloudBackfillRetryFailed: vi.fn(), getOnlineCatalogWorkDetail: vi.fn(), setOnlineCatalogBookmark: vi.fn(), resolveOnlineCatalogWork: vi.fn(), getRemoteReadingProgress: vi.fn(), saveRemoteReadingProgress: vi.fn(), clearRemoteMangaCache: vi.fn(),
    getExtensionConnection: vi.fn(),
    listClassifications: vi.fn(),
    listAlbums: vi.fn().mockResolvedValue([]),
    createAlbum: vi.fn(),
    renameAlbum: vi.fn(),
    moveAlbum: vi.fn(),
    updateAlbumAppearance: vi.fn(),
    deleteAlbum: vi.fn(),
    createClassification: vi.fn(),
    renameClassification: vi.fn(),
    moveClassification: vi.fn(),
    updateClassificationAppearance: vi.fn(),
    deleteClassification: vi.fn(),
    listAssets: vi.fn(),
    listAssetDateBuckets: vi.fn().mockResolvedValue([]),
    listAssetCreators: vi.fn().mockResolvedValue([]),
    getRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    prepareRevisitColorBundle: vi.fn().mockResolvedValue(null),
    reshuffleRevisitBundle: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    reshuffleRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    recordAssetOpened: vi.fn().mockResolvedValue(undefined),
    recordAssetsExposed: vi.fn().mockResolvedValue(undefined),
    setRevisitPreference: vi.fn().mockResolvedValue(undefined),
    indexMissingSimilarityHashes: vi.fn(),
    listSimilarityReviews: vi.fn(),
    decideSimilarityReview: vi.fn(),
    getAsset: vi.fn(),
    updateAssetMetadata: vi.fn(),
    trashAssets: vi.fn(),
    restoreAsset: vi.fn(),
    restoreAssets: vi.fn(),
    listTrash: vi.fn(),
    emptyTrash: vi.fn(),
    getTrashPolicy: vi.fn(),
    setTrashPolicy: vi.fn(),
    ensureDailyBackup: vi.fn(),
    listMetadataBackups: vi.fn(),
    restoreMetadataBackup: vi.fn(),
    purgeExpiredTrash: vi.fn(),
    setAssetFavorite: vi.fn(),
    setAssetsFavorite: vi.fn(),
    getAssetClassifications: vi.fn(),
    setAssetClassification: vi.fn(),
    patchAssetAlbums: vi.fn(),
    getAssetAlbums: vi.fn().mockResolvedValue([]),
    listCollections: vi.fn().mockResolvedValue([]),
    searchMangaDex: vi.fn(), previewMangaDex: vi.fn(), applyMangaDex: vi.fn(), refreshMangaDex: vi.fn(), getMangaDexConnection: vi.fn().mockResolvedValue(null),
    createCollection: vi.fn(),
    updateCollection: vi.fn(),
    deleteCollection: vi.fn(),
    setCollectionCover: vi.fn(),
    setCollectionShowcase: vi.fn(),
    getAssetCollections: vi.fn().mockResolvedValue([]),
    patchAssetCollections: vi.fn(),
    getMangaRoot: vi.fn().mockResolvedValue(null),
    setMangaRoot: vi.fn().mockResolvedValue(undefined),
    scanManga: vi.fn().mockResolvedValue(0),
    listMangaSeries: vi.fn().mockResolvedValue([]),
    ingestMedia: vi.fn(),
    preparePendingVideos: vi.fn(),
    retryVideoPreparation: vi.fn(), inspectBookImport: vi.fn(), importBookCollections: vi.fn(), getCollectionSourceRoot: vi.fn(), setCollectionSourceRoot: vi.fn(), importCollectionArtworks: vi.fn().mockResolvedValue(0),
  listCollectionWorkArtworks: vi.fn().mockResolvedValue([]), listCollectionCovers: vi.fn(), listCollectionVolumes: vi.fn(), syncMangaDexVolumeCovers: vi.fn(), inspectLegacyPackageMigration: vi.fn(), executeLegacyPackageMigration: vi.fn(), getKakaoCredentialStatus: vi.fn(), setKakaoApiKey: vi.fn(), deleteKakaoApiKey: vi.fn(), searchKakao: vi.fn(), applyKakao: vi.fn(), refreshKakao: vi.fn(), getBookConnection: vi.fn(), getReleaseWatchStatus: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), setReleaseWatchEnabled: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), takeUnreadReleaseChanges: vi.fn().mockResolvedValue([]), listUnreadReleaseChanges: vi.fn().mockResolvedValue([]), runDueReleaseWatch: vi.fn().mockResolvedValue({ checked: 0, changedCollections: 0, skipped: 0, stopReason: null }),
  };
}
