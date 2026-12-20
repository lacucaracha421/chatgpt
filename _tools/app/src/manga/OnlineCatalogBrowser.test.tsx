import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { CatalogGroupedSearchEvent, CatalogSearchQuery, CatalogStatus, CatalogVisibilityPolicy, CatalogWork, CatalogWorkDetail, LibraryGateway, ResolvedGallery } from "../library/types";
import { OnlineCatalogBrowser } from "./OnlineCatalogBrowser";
import { ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { PrivacyProvider } from "../privacy/PrivacyContext";
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
afterEach(() => { cleanup(); vi.useRealTimers(); });

const work: CatalogWork = {
  provider: "kHentai",
  providerWorkId: "3",
  title: "오래된 제독",
  titleJpn: null,
  artists: ["artist"],
  series: ["series"],
  thumbnailUrl: "https://ehgt.org/w/00/003/work.webp",
  bookmarked: false,
  fileCount: 24,
  views: 200,
  posted: 1,
};

const detail: CatalogWorkDetail = {
  provider: work.provider,
  providerWorkId: work.providerWorkId,
  title: work.title,
  titleJpn: null,
  thumbnailUrl: work.thumbnailUrl,
  uploader: "tester",
  category: 2,
  posted: 1,
  updated: null,
  fileCount: 3,
  fileSize: 12_345,
  rating: 457,
  views: work.views,
  bookmarked: false,
  tagGroups: [{ namespace: "character", values: ["teitoku"] }],
};

describe("OnlineCatalogBrowser", () => {
  it("blocks and unblocks a detail tag, refreshing quietly without closing the work", async () => {
    const gateway = createGateway(true);
    const tag = { namespace: "character", value: "teitoku" };
    const save = deferred<CatalogVisibilityPolicy>();
    vi.mocked(gateway.setCatalogTagBlocked).mockReturnValueOnce(save.promise)
      .mockResolvedValueOnce({ hiddenCategories: [], blockedTags: [] });
    renderBrowser(gateway);
    await userEvent.click(await screen.findByRole("button", { name: `${work.title} 상세 보기` }));
    const panel = await screen.findByRole("complementary", { name: "망가 상세" });
    const button = within(panel).getByRole("button", { name: "character:teitoku 검색" });
    fireEvent.contextMenu(button);
    fireEvent.contextMenu(button);
    expect(gateway.setCatalogTagBlocked).toHaveBeenCalledExactlyOnceWith(tag, true);
    expect(button).toHaveAccessibleName("character:teitoku 검색");
    const refresh = deferred<void>();
    let emit!: (event: CatalogGroupedSearchEvent) => void;
    vi.mocked(gateway.searchCatalogGroups).mockImplementationOnce((_query, onEvent) => { emit = onEvent; return refresh.promise; });
    await act(async () => save.resolve({ hiddenCategories: [], blockedTags: [tag] }));
    expect(button).toHaveAccessibleName("character:teitoku 검색 (차단됨)");
    expect(gateway.searchCatalogGroups).toHaveBeenCalledTimes(2);
    expect(screen.queryByLabelText("망가 불러오는 중")).not.toBeInTheDocument();
    expect(panel).toBeVisible();
    expect(within(panel).getByRole("heading", { name: work.title })).toBeVisible();
    await act(async () => {
      emit({ type: "page", page: { works: [], page: 0, pageSize: 48 } });
      emit({ type: "end", cancelled: false });
      refresh.resolve();
    });
    expect(screen.queryByRole("button", { name: `${work.title} 상세 보기` })).not.toBeInTheDocument();
    expect(panel).toBeVisible();
    fireEvent.contextMenu(button);
    await waitFor(() => expect(button).toHaveAccessibleName("character:teitoku 검색"));
    expect(gateway.setCatalogTagBlocked).toHaveBeenLastCalledWith(tag, false);
    expect(await screen.findByRole("button", { name: `${work.title} 상세 보기` })).toBeVisible();
    expect(panel).toBeVisible();
  });

  it("keeps shown cards when a replacement search ends without a page", async () => {
    const gateway = createGateway(true);
    const { container } = renderBrowser(gateway);
    await screen.findByRole("button", { name: `${work.title} 상세 보기` });
    let emit!: (event: CatalogGroupedSearchEvent) => void;
    gateway.searchCatalogGroups = vi.fn().mockImplementation(async (_query, onEvent) => { emit = onEvent; });
    await chooseMenu("언어", "일본어");
    expect(container.querySelector(".online-catalog__frame")).toHaveAttribute("inert");
    expect(screen.getByRole("button", { name: `${work.title} 상세 보기` })).toBeVisible();
    act(() => emit({ type: "end", cancelled: true }));
    await waitFor(() => expect(container.querySelector(".online-catalog__frame")).not.toHaveAttribute("inert"));
    expect(screen.getByRole("button", { name: `${work.title} 상세 보기` })).toBeVisible();
    expect(container.querySelector(".manga-card--skeleton")).toBeNull();
  });

  it("searches Korean by default and explicitly switches to Japanese from page zero", async () => {
    const gateway = createGateway(true);
    renderBrowser(gateway);

    await waitFor(() => expect(gateway.searchOnlineCatalog).toHaveBeenLastCalledWith(
      expect.objectContaining({ language: "korean", page: 0 }),
    ));

    await chooseMenu("언어", "일본어");

    await waitFor(() => expect(gateway.searchOnlineCatalog).toHaveBeenLastCalledWith(
      expect.objectContaining({ language: "japanese", page: 0 }),
    ));
  });

  it("does not restore Japanese results when a Japanese update finishes after switching to Korean", async () => {
    const gateway = createGateway(true);
    const update = deferred<Awaited<ReturnType<LibraryGateway["updateOnlineCatalog"]>>>();
    vi.mocked(gateway.getOnlineCatalogStatus).mockResolvedValue(catalogStatusWithJapanese(true));
    vi.mocked(gateway.searchOnlineCatalog).mockImplementation(async (searchQuery) => ({
      works: [{ ...work, title: searchQuery.language === "japanese" ? "일본어 결과" : "한국어 결과" }],
      totalCount: 1,
      page: searchQuery.page,
      pageSize: 48,
    }));
    vi.mocked(gateway.updateOnlineCatalog).mockReturnValue(update.promise);
    renderBrowser(gateway);

    expect(await screen.findByRole("button", { name: "한국어 결과 상세 보기" })).toBeVisible();

    await chooseMenu("언어", "일본어");
    expect(await screen.findByRole("button", { name: "일본어 결과 상세 보기" })).toBeVisible();
    await userEvent.click(await catalogMenuItem("신규 작품 갱신"));

    await chooseMenu("언어", "한국어");
    expect(await screen.findByRole("button", { name: "한국어 결과 상세 보기" })).toBeVisible();
    await act(async () => update.resolve({
      language: "japanese",
      added: 1,
      pages: 1,
      reason: "completed",
      lastSuccessAt: "2026-09-05T02:00:00Z",
    }));

    await waitFor(() => expect(gateway.getOnlineCatalogStatus).toHaveBeenCalledTimes(2));
    expect(screen.queryByText("1개 작품을 갱신했습니다")).not.toBeInTheDocument();
    expect(gateway.searchOnlineCatalog).toHaveBeenLastCalledWith(
      expect.objectContaining({ language: "korean", page: 0 }),
    );
    expect(screen.queryByRole("button", { name: "일본어 결과 상세 보기" })).not.toBeInTheDocument();
  });

  it("temporarily reveals blocked results and sends the policy override to SQLite", async () => {
    const gateway = createGateway(true);
    vi.mocked(gateway.searchOnlineCatalog).mockImplementation(async (query) => ({
      works: [work],
      totalCount: query.revealBlocked ? 3 : 1,
      page: query.page,
      pageSize: 48,
    }));
    renderBrowser(gateway);

    const reveal = await catalogMenuItem("숨긴 결과 표시", "menuitemcheckbox");
    expect(reveal).not.toBeChecked();
    expect(gateway.searchOnlineCatalog).toHaveBeenLastCalledWith(
      expect.objectContaining({ revealBlocked: false }),
    );

    await userEvent.click(reveal);

    await waitFor(() => expect(gateway.searchOnlineCatalog).toHaveBeenLastCalledWith(
      expect.objectContaining({ revealBlocked: true, page: 0 }),
    ));
    expect(await catalogMenuItem("숨긴 결과 표시", "menuitemcheckbox")).toBeChecked();
    await userEvent.keyboard("{Escape}");
    expect(await screen.findByText("숨긴 분류와 차단 태그를 표시 중입니다")).toBeVisible();
    expect(screen.getByText("3개 작품")).toBeVisible();
  });

  it("keeps only the newest search response", async () => {
    const gateway = createGateway(true);
    renderBrowser(gateway);
    await userEvent.click(await screen.findByRole("button", { name: "온라인 만화 검색" }));
    const search = await screen.findByRole("combobox", { name: "온라인 만화 검색" });
    const older = deferred<Awaited<ReturnType<LibraryGateway["searchOnlineCatalog"]>>>();
    const newer = deferred<Awaited<ReturnType<LibraryGateway["searchOnlineCatalog"]>>>();
    vi.mocked(gateway.searchOnlineCatalog)
      .mockReturnValueOnce(older.promise)
      .mockReturnValueOnce(newer.promise);

    fireEvent.change(search, { target: { value: "old" } });
    fireEvent.submit(search.closest("form")!);
    await userEvent.click(await screen.findByRole("button", { name: "온라인 만화 검색" }));
    const newerSearch = await screen.findByRole("combobox", { name: "온라인 만화 검색" });
    fireEvent.change(newerSearch, { target: { value: "new" } });
    fireEvent.submit(newerSearch.closest("form")!);
    await act(async () => newer.resolve({ works: [{ ...work, title: "새 결과" }], totalCount: 1, page: 0, pageSize: 48 }));
    expect(await screen.findByRole("button", { name: "새 결과 상세 보기" })).toBeVisible();
    await act(async () => older.resolve({ works: [{ ...work, title: "옛 결과" }], totalCount: 1, page: 0, pageSize: 48 }));
    expect(screen.queryByRole("button", { name: "옛 결과 상세 보기" })).not.toBeInTheDocument();
  });

  it("disables a bookmark until its write finishes", async () => {
    const gateway = createGateway(true);
    const pending = deferred<void>();
    vi.mocked(gateway.setOnlineCatalogBookmark).mockReturnValue(pending.promise);
    renderBrowser(gateway);
    const bookmark = await screen.findByRole("button", { name: "오래된 제독 북마크" });

    await userEvent.click(bookmark);
    expect(bookmark).toBeDisabled();
    fireEvent.click(bookmark);
    expect(gateway.setOnlineCatalogBookmark).toHaveBeenCalledTimes(1);
    vi.mocked(gateway.searchOnlineCatalog).mockResolvedValue({ works: [{ ...work, bookmarked: true }], totalCount: 1, page: 0, pageSize: 48 });
    await act(async () => pending.resolve());
    expect(await screen.findByRole("button", { name: "오래된 제독 북마크 해제" })).toBeEnabled();
  });

  it("keeps equal provider work ids isolated in UI state and gateway calls", async () => {
    const gateway = createGateway(true);
    vi.mocked(gateway.searchOnlineCatalog).mockResolvedValue({
      works: [
        work,
        { ...work, provider: "heliotrope", title: "다른 공급자 작품" },
      ],
      totalCount: 2,
      page: 0,
      pageSize: 48,
    });
    renderBrowser(gateway);

    await screen.findByRole("button", { name: "다른 공급자 작품 북마크" });
    vi.mocked(gateway.searchOnlineCatalog).mockResolvedValue({ works: [work, { ...work, provider: "heliotrope", title: "다른 공급자 작품", bookmarked: true }], totalCount: 2, page: 0, pageSize: 48 });
    await userEvent.click(screen.getByRole("button", { name: "다른 공급자 작품 북마크" }));

    expect(gateway.setOnlineCatalogBookmark).toHaveBeenCalledWith(
      { provider: "heliotrope", providerWorkId: "3" },
      true,
    );
    expect(screen.getByRole("button", { name: "다른 공급자 작품 북마크 해제" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "오래된 제독 북마크" })).toBeEnabled();
  });

  it("does not open a viewer after closing a pending read", async () => {
    const gateway = createGateway(true);
    const gallery = deferred<ResolvedGallery>();
    vi.mocked(gateway.resolveOnlineCatalogWork).mockReturnValue(gallery.promise);
    renderBrowser(gateway);
    await userEvent.click(await screen.findByRole("button", { name: "오래된 제독 상세 보기" }));
    await userEvent.click(await screen.findByRole("button", { name: "읽기" }));
    await userEvent.click(screen.getByRole("button", { name: "상세 닫기" }));
    await act(async () => gallery.resolve(resolvedGallery()));
    expect(readerPosition()).not.toBeInTheDocument();
  });

  it("keeps every appended bookmark page when a removal refreshes quietly", async () => {
    const io = stubIntersectionObserver();
    const gateway = createGateway(true);
    const removed = () => vi.mocked(gateway.setOnlineCatalogBookmark).mock.calls.length > 0;
    vi.mocked(gateway.searchOnlineCatalog).mockImplementation(async (query) => {
      const page = fullPage(query, removed() ? 96 : 97, "북마크");
      // After the removal the second page closes the gap; its first work moves up.
      const works = page.works.map(item => ({ ...item, bookmarked: true }));
      return { ...page, works: removed() && query.page === 1 ? works.slice(1) : works };
    });
    renderBrowser(gateway, "bookmarked");
    await screen.findByRole("button", { name: "북마크 0-0 상세 보기" });
    await io.reveal();
    await screen.findByRole("button", { name: "북마크 1-5 상세 보기" });
    expect(document.querySelector(".online-catalog__list-end")).toHaveTextContent("96 / 97");
    const grid = document.querySelector<HTMLDivElement>(".online-catalog__content")!;
    grid.scrollTop = 900;
    // Inside 북마크 the covers carry no corner toggle; removal goes through the detail panel.
    expect(screen.queryByRole("button", { name: "북마크 1-0 북마크 해제" })).not.toBeInTheDocument();
    vi.mocked(gateway.getOnlineCatalogWorkDetail).mockResolvedValue({ ...detail, bookmarked: true });
    await userEvent.click(screen.getByRole("button", { name: "북마크 1-0 상세 보기" }));
    const removal = await within(await screen.findByRole("complementary", { name: "망가 상세" })).findByRole("button", { name: "북마크 해제" });
    const before = vi.mocked(gateway.searchOnlineCatalog).mock.calls.length;
    await userEvent.click(removal);
    await waitFor(() => expect(screen.queryByRole("button", { name: "북마크 1-0 상세 보기" })).not.toBeInTheDocument());
    expect(vi.mocked(gateway.searchOnlineCatalog).mock.calls.slice(before).map(([query]) => [query.scope, query.page])).toEqual([["bookmarked", 0], ["bookmarked", 1]]);
    expect(screen.getByRole("button", { name: "북마크 0-0 상세 보기" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "북마크 1-47 상세 보기" })).toBeInTheDocument();
    await waitFor(() => expect(document.querySelector(".online-catalog__list-end")).toHaveTextContent("95 / 96"));
    expect(grid.scrollTop).toBe(900);
  });

  it("closes detail before reading and returns focus to the catalog card on exit", async () => {
    const gateway = createGateway(true);
    renderBrowser(gateway);
    const card = await screen.findByRole("button", { name: "오래된 제독 상세 보기" });
    await userEvent.click(card);
    await userEvent.click(await screen.findByRole("button", { name: "읽기" }));
    await screen.findByRole("button", { name: "망가 뷰어 닫기" });
    expect(document.querySelector('.ui-overlay-panel')).toBeNull();
    await userEvent.keyboard("{Escape}");

    expect(readerPosition()).not.toBeInTheDocument();
    expect(screen.queryByRole("complementary", { name: "망가 상세" })).not.toBeInTheDocument();
    await waitFor(() => expect(card).toHaveFocus());
  });

  it("never saves a reading position when changing pages or closing the viewer", async () => {
    const gateway = createGateway(true);
    renderBrowser(gateway);
    await userEvent.click(await screen.findByRole("button", { name: "오래된 제독 상세 보기" }));
    await userEvent.click(await screen.findByRole("button", { name: "읽기" }));
    await findReaderPosition("1 / 3");
    vi.useFakeTimers();

    fireEvent.keyDown(screen.getByRole("dialog"), { key: "ArrowLeft" });
    fireEvent.click(screen.getByRole("button", { name: "망가 뷰어 닫기" }));

    expect(gateway.saveRemoteReadingProgress).not.toHaveBeenCalled();
    expect(gateway.getRemoteReadingProgress).not.toHaveBeenCalled();
  });
});

/** Opens the top-bar overflow menu (when closed) and returns one of its items. */
async function catalogMenuItem(name: string, role: "menuitem" | "menuitemcheckbox" = "menuitem") {
  if (!screen.queryByRole("menu")) await userEvent.click(await screen.findByRole("button", { name: "카탈로그 더보기" }));
  return screen.findByRole(role, { name });
}

function readerPosition(): HTMLElement | null {
  return document.querySelector<HTMLElement>(".reader-control-bar__jump .numeric");
}

async function findReaderPosition(text: string): Promise<HTMLElement> {
  await waitFor(() => expect(readerPosition()?.textContent).toBe(text));
  return readerPosition()!;
}

function renderBrowser(gateway: LibraryGateway, initialScope: "all" | "bookmarked" = "all") {
  return render(
    <LibraryProvider gateway={gateway}>
      <WorkspaceChromeProvider scope="catalog-test">
        <aside aria-label="카탈로그 인덱스">
          <ChromeTarget name="actions" />
          <ChromeTarget name="search" />
          <ChromeTarget name="navigation" />
        </aside>
        <ChromeTarget name="header" />
        <OnlineCatalogBrowser onSwitchLocal={vi.fn()} initialScope={initialScope} />
      </WorkspaceChromeProvider>
    </LibraryProvider>,
  );
}

function createGateway(installed: boolean): LibraryGateway {
  const gateway = {
    getOnlineCatalogStatus: vi.fn().mockResolvedValue({
      installed,
      workCount: installed ? 1 : 0,
      updateEnabled: true,
      updateIntervalSeconds: 3600,
      lastAttemptAt: null,
      lastSuccessAt: null,
      lastAdded: 0,
      lastError: null,
    }),
    importVckCatalog: vi.fn().mockResolvedValue({ installed: true, workCount: 1 }),
    searchOnlineCatalog: vi.fn().mockImplementation(async (query) => ({
      works: [
        work,
        { ...work, providerWorkId: "4", title: "함대 일지", thumbnailUrl: null },
        { ...work, providerWorkId: "5", title: "제독의 하루", thumbnailUrl: null },
      ],
      totalCount: 97,
      page: query.page,
      pageSize: 48,
    })),
    suggestOnlineCatalog: vi.fn().mockResolvedValue([{ value: "character:teitoku", label: "제독", count: 2 }]),
    getOnlineCatalogWorkDetail: vi.fn().mockResolvedValue(detail),
    setOnlineCatalogBookmark: vi.fn().mockResolvedValue(undefined),
    resolveOnlineCatalogWork: vi.fn().mockResolvedValue(resolvedGallery()),
    getRemoteReadingProgress: vi.fn().mockResolvedValue({ provider: "kHentai", providerWorkId: "3", lastPage: 2, pageCount: 3, lastReadAt: "2026-08-22T12:00:00Z" }),
    saveRemoteReadingProgress: vi.fn().mockResolvedValue(undefined),
    updateOnlineCatalog: vi.fn().mockResolvedValue({
      added: 3,
      pages: 1,
      reason: "completed",
      lastSuccessAt: "2026-08-22T12:00:00Z",
    }),
    getCatalogVisibilityPolicy: vi.fn().mockResolvedValue({
      hiddenCategories: [],
      blockedTags: [],
    }),
    setCatalogCategoryHidden: vi.fn().mockResolvedValue({
      hiddenCategories: [],
      blockedTags: [],
    }),
    setCatalogTagBlocked: vi.fn().mockResolvedValue({
      hiddenCategories: [],
      blockedTags: [],
    }),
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
  } as unknown as LibraryGateway;
  gateway.searchCatalogGroups = vi.fn().mockImplementation(async (query, emit) => {
    const result = await gateway.searchOnlineCatalog(query);
    emit({ type: "page", page: { ...result, works: result.works.map((work) => ({ ...work, groupId: work.providerWorkId, versionCount: 1, hasBookmarkedVersion: work.bookmarked })) } });
    emit({ type: "count", totalCount: result.totalCount });
    emit({ type: "end", cancelled: false });
  });
  return gateway;
}

function catalogStatusWithJapanese(initialComplete: boolean): CatalogStatus {
  return {
    installed: true,
    workCount: 1,
    updateEnabled: true,
    updateIntervalSeconds: 3_600,
    lastAttemptAt: null,
    lastSuccessAt: null,
    lastAdded: 0,
    lastError: null,
    streams: [{
      provider: "kHentai",
      language: "japanese",
      hasState: true,
      initialComplete,
      watermark: 100,
      cursor: null,
      pendingMax: 0,
      lastAttemptAt: null,
      lastProgressAt: null,
      lastCompletedAt: initialComplete ? "2026-09-05T01:00:00Z" : null,
      lastAdded: 0,
      lastError: null,
    }],
  };
}

function resolvedGallery(): ResolvedGallery {
  return {
    provider: "kHentai",
    providerWorkId: "3",
    pageCount: 3,
    pageUrls: [
      "https://a.siam-cdn.net/1.webp?expires=1800000000",
      "https://a.siam-cdn.net/2.webp?expires=1800000000",
      "https://a.siam-cdn.net/3.webp?expires=1800000000",
    ],
  };
}

/** Representative management stays reachable from the detail header. */
async function openEditions(title: string) {
  if (!screen.queryByRole("complementary", { name: "망가 상세" })) {
    await userEvent.click(await screen.findByRole("button", { name: `${title} 상세 보기` }));
  }
  await userEvent.click(await screen.findByRole("button", { name: "상세 더보기" }));
  await userEvent.click(await screen.findByRole("menuitem", { name: "대표 판본 바꾸기" }));
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((next, fail) => { resolve = next; reject = fail; });
  return { promise, resolve, reject };
}

it("refreshes the grouped card when a representative save finishes after closing editions", async () => {
  const gateway = createGateway(true);
  const save = deferred<void>();
  let title = work.title;
  gateway.searchCatalogGroups = vi.fn().mockImplementation(async (_query, emit) => {
    emit({ type: "page", page: { works: [{ ...work, title, groupId: "uuid", versionCount: 2, hasBookmarkedVersion: false }], page: 0, pageSize: 48 } });
    emit({ type: "count", totalCount: 1 });
  });
  gateway.getCatalogGroupEditions = vi.fn().mockResolvedValue({ groupId: "uuid", works: [{ ...work, title: "새 대표 판본" }], totalCount: 1, page: 0, pageSize: 40, selectedProviderWorkId: null });
  gateway.setCatalogGroupRepresentative = vi.fn().mockReturnValue(save.promise);
  renderBrowser(gateway);
  await openEditions(work.title);
  await userEvent.click(await screen.findByRole("button", { name: "새 대표 판본 대표로 지정" }));
  await userEvent.click(screen.getByRole("button", { name: "닫기" }));
  title = "새 대표 판본";
  await act(async () => save.resolve());
  expect(await screen.findByRole("button", { name: "새 대표 판본 상세 보기" })).toBeVisible();
});

/** Picks an option of the 보기 menu's `group` (언어, 정렬). */
async function chooseMenu(group: string, option: string) {
  await userEvent.click(screen.getByRole("button", { name: "보기" }));
  await screen.findByRole("group", { name: group });
  await userEvent.click(await screen.findByRole("menuitemradio", { name: option }));
}

it("masks card, detail and edition covers through the screen's privacy setting", async () => {
  const gateway = createGateway(true);
  gateway.searchCatalogGroups = vi.fn().mockImplementation(async (_query, emit) => {
    emit({ type: "page", page: { works: [{ ...work, groupId: "group", versionCount: 2, hasBookmarkedVersion: false }], page: 0, pageSize: 48 } });
    emit({ type: "count", totalCount: 1 });
  });
  gateway.getCatalogGroupEditions = vi.fn().mockResolvedValue({ groupId: "group", works: [work], totalCount: 1, page: 0, pageSize: 40, selectedProviderWorkId: null });
  const { container } = render(<LibraryProvider gateway={gateway}><PrivacyProvider privacyMode setPrivacyMode={vi.fn()}>
    <OnlineCatalogBrowser onSwitchLocal={vi.fn()} />
  </PrivacyProvider></LibraryProvider>);
  await userEvent.click(await screen.findByRole("button", { name: `${work.title} 상세 보기` }));
  await screen.findByRole("complementary", { name: "망가 상세" });
  expect(container.querySelector("img")).toBeNull();
  expect(screen.getAllByLabelText("비공개 모드")).toHaveLength(3);
});

/** One full catalog page of distinct works named `${prefix} ${page}-${index}`, out of `total`. */
function fullPage(query: CatalogSearchQuery, total: number, prefix = "작품") {
  const size = Math.max(0, Math.min(query.pageSize, total - query.page * query.pageSize));
  return {
    works: Array.from({ length: size }, (_, index) => ({ ...work, providerWorkId: `${query.page}-${index}`, title: `${prefix} ${query.page}-${index}` })),
    totalCount: total,
    page: query.page,
    pageSize: query.pageSize,
  };
}

/** jsdom has no IntersectionObserver; `reveal` scrolls the load-more sentinel into reach. */
function stubIntersectionObserver() {
  const live = new Set<{ callback: IntersectionObserverCallback; targets: Element[]; observer: IntersectionObserver }>();
  class FakeIntersectionObserver {
    root = null; rootMargin = ""; thresholds = [];
    private entry: { callback: IntersectionObserverCallback; targets: Element[]; observer: IntersectionObserver };
    constructor(callback: IntersectionObserverCallback) {
      this.entry = { callback, targets: [], observer: this as unknown as IntersectionObserver };
      live.add(this.entry);
    }
    observe(target: Element) { this.entry.targets.push(target); }
    unobserve() {}
    disconnect() { live.delete(this.entry); }
    takeRecords() { return []; }
  }
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  onTestFinished(() => { vi.unstubAllGlobals(); });
  return {
    observing: () => [...live].some(entry => entry.targets.some(target => target.classList.contains("online-catalog__more-sentinel"))),
    reveal: async () => {
      await act(async () => {
        for (const entry of [...live]) {
          const targets = entry.targets.filter(target => target.classList.contains("online-catalog__more-sentinel"));
          if (targets.length) entry.callback(targets.map(target => ({ isIntersecting: true, target }) as IntersectionObserverEntry), entry.observer);
        }
      });
    },
  };
}

describe("load more", () => {
  it("stops automatic loading after a failure, shows the toast and retries from 더 불러오기", async () => {
    const io = stubIntersectionObserver();
    const gateway = createGateway(true);
    vi.mocked(gateway.searchOnlineCatalog).mockImplementation(async (query) => fullPage(query, 100));
    renderBrowser(gateway);
    await screen.findByRole("button", { name: "작품 0-0 상세 보기" });
    vi.mocked(gateway.searchOnlineCatalog).mockRejectedValueOnce(new Error("카탈로그 DB를 읽지 못했습니다"));
    await io.reveal();
    expect(await screen.findByText("카탈로그 DB를 읽지 못했습니다")).toBeVisible();
    const retry = screen.getByRole("button", { name: "더 불러오기" });
    expect(screen.queryByLabelText("다음 망가 불러오는 중")).not.toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /^작품 0-\d+ 상세 보기$/ })).toHaveLength(48);
    expect(document.querySelector(".online-catalog__list-end")).toHaveTextContent("48 / 100");
    expect(io.observing()).toBe(false);
    await io.reveal();
    expect(gateway.searchOnlineCatalog).toHaveBeenCalledTimes(2);

    await userEvent.click(retry);
    expect(await screen.findByRole("button", { name: "작품 1-0 상세 보기" })).toBeInTheDocument();
    expect(gateway.searchOnlineCatalog).toHaveBeenLastCalledWith(expect.objectContaining({ page: 1 }));
    expect(screen.queryByRole("button", { name: "더 불러오기" })).not.toBeInTheDocument();
    expect(io.observing()).toBe(true);
  });

});
