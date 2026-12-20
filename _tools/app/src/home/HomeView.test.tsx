import { confirmSourceFor, shadowItem } from "../characters/confirmTestKit";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { readHomeVisit, writeHomeVisit } from "./homeAttentionModel";
import { readWishlistCache } from "./homeReleaseCache";
import { resetReleaseDataForTests } from "../collections/releaseData";
import { ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import type { AuthoritySyncHealth, HomeOverview, ReleaseWishlistItem } from "../library/types";
import { NotesStore, type Note } from "../notes/store";
import { PrivacyProvider } from "../privacy/PrivacyContext";
import { HomeView, type HomeViewProps } from "./HomeView";
vi.mock("../cards/packCover", () => ({ composePackCover: async () => "" }));

const gateway = vi.hoisted(() => ({
  collectionTracking: { listInbox: vi.fn(), releaseBoard: vi.fn() },
  releaseCalendar: { calendar: vi.fn(), wishlist: vi.fn(), acknowledge: vi.fn() },
  getHomeOverview: vi.fn(),
  listAssetDateBuckets: vi.fn(),
  getHomeMedia: vi.fn(),
  getOnlineCatalogStatus: vi.fn(),
  listCatalogReview: vi.fn(),
  getCatalogReviewCount: undefined as undefined | ReturnType<typeof vi.fn>,
  cloudBackfillProgress: vi.fn(),
  authoritySyncHealth: vi.fn(),
  getRevisitSlate: vi.fn(),
  listContinueItems: vi.fn(),
  listAvFavorites: vi.fn(),
}));
vi.mock("../library/LibraryContext", () => ({ useLibrary: () => ({ gateway, library: { root: "fixture" } }), useOptionalLibrary: () => null }));
const artistFixture = vi.hoisted(() => ({ gateway: null as unknown, rows: null as unknown }));
vi.mock("../artists/artistStore", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../artists/artistStore")>();
  return {
    ...actual,
    useArtistGateway: () => artistFixture.gateway,
    useArtistRead: () => ({ data: artistFixture.gateway ? artistFixture.rows : null, error: null }),
  };
});
const workload = vi.hoisted(() => ({ restricted: false }));
vi.mock("../app/workloadProfile", async (importOriginal) => ({ ...await importOriginal<typeof import("../app/workloadProfile")>(), useWorkloadProfile: () => ({ ...workload }) }));
type Scope = { id: string; name: string } | undefined;
vi.mock("../characters/ConfirmList", () => ({ ConfirmList: ({ onClose, scope }: { onClose: () => void; scope?: { series?: Scope; target?: Scope } }) =>
  <div role="dialog" aria-label="확인 목록"><span>{`범위 ${scope?.series?.id ?? "-"}/${scope?.target?.id ?? "-"}`}</span><button type="button" onClick={onClose}>닫기</button></div> }));
vi.mock("../manga/CatalogReviewDialog", () => ({ CatalogReviewDialog: ({ onClose, onChange }: { onClose: () => void; onChange: () => void }) => <div role="dialog" aria-label="중복 후보 검토"><button type="button" onClick={onChange}>Save duplicate decision</button><button type="button" onClick={onClose}>닫기</button></div> }));

// Saturday 2026-09-26 14:31 local.
const NOW = new Date(2026, 8, 26, 14, 31);
const iso = (hours: number, minutes = 0) => new Date(2026, 8, 26, hours, minutes).toISOString();

function title(id: string, name: string, kind: "game" | "movie", date: string, extra: Partial<ReleaseWishlistItem> = {}): ReleaseWishlistItem {
  return { id, kind, provider: kind === "game" ? "igdb" : "tmdb", externalId: id, title: name, originalTitle: null, cover: null, platforms: kind === "game" ? ["PS5", "Switch"] : [],
    date, precision: "exact", region: null, popularity: 0, dates: [], source: "calendar", addedAt: "2026-09-01", muted: false, lastCheckedAt: null, nextCheckAt: null,
    released: false, unread: [], ...extra };
}
const overview = (assets: Pick<HomeOverview["assets"], "total" | "today" | "week"> & Partial<HomeOverview["assets"]>, server: Partial<NonNullable<HomeOverview["server"]>> = {}, extra: Partial<HomeOverview> = {}): HomeOverview =>
  ({ failed: [], assets: { images: assets.total, videos: 0, ...assets }, collections: { game: 0, manga: 0, movie: 0, av: 0 },
    tagger: { total: 0, recommendation: 0, veto: 0 }, avPerformer: null,
    server: { configured: true, live: true, confirmedAt: iso(14, 30), capturesPending: 0, ...server }, ...extra });
const healthy: AuthoritySyncHealth = {
  albums: { blockedCount: 0, waitingCount: 0, droppedCount: 0, lastDropReason: null, lastDroppedAt: null } as never,
  classifications: { blockedCount: 0, waitingCount: 0, droppedCount: 0, lastDropReason: null, lastDroppedAt: null } as never,
  assets: { rejectedCount: 0, rejectedReason: null, stopped: false },
  characterExclusions: { skippedCount: 0, lastSkipReason: null, lastSkippedAt: null },
  authorityPassFailure: null, assetLaneFailure: null,
};
const note = (id: string, fields: Partial<Note>): Note => ({ id, title: "", body: "", pinned: true, deleted: false, createdAt: iso(1), updatedAt: iso(1), localRevision: 1, pending: false, conflict: false, ...fields });

function notesWith(notes: Note[]) {
  return new NotesStore(async <T,>() => ({ unlocked: true, notes, lastSyncedAt: null }) as T);
}

type Candidate = { targetId: string; targetName: string };
type Setup = { props?: Partial<HomeViewProps>; notes?: Note[]; characters?: number; candidates?: Candidate[]; privacy?: boolean };
function renderHome({ props = {}, notes = [], characters = 0, candidates = [], privacy = false }: Setup = {}) {
  const onNavigate = vi.fn();
  const confirmSource = confirmSourceFor({ counts: { recognition: Math.max(characters, candidates.length) }, candidates: candidates.map((item, index) => shadowItem(`asset-${index}`, item.targetId, item.targetName)) });
  const view = render(<PrivacyProvider privacyMode={privacy} setPrivacyMode={vi.fn()}><WorkspaceChromeProvider scope="home"><ChromeTarget name="navigation" />
    <HomeView collections={[]} reviewCount={0} unsortedCount={0} trashCount={0} onNavigate={onNavigate} notes={notesWith(notes)}
      confirmSource={confirmSource} now={() => NOW} {...props} />
  </WorkspaceChromeProvider></PrivacyProvider>);
  return { onNavigate, confirmSource, view };
}

/** A day cell of the month grid, and the day panel beside or under it. */
const cell = (date: string) => document.querySelector<HTMLElement>(`[data-day="${date}"]`)!;
const dayPanel = () => document.querySelector<HTMLElement>('.home-day')!;
const calendarRegion = () => screen.findByRole('region', { name: '달력' });
async function pickDay(date: string) {
  await waitFor(() => expect(cell(date)).toBeTruthy());
  fireEvent.click(cell(date));
}

beforeEach(() => {
  localStorage.clear();
  vi.clearAllMocks();
  workload.restricted = false;
  resetReleaseDataForTests();
  gateway.collectionTracking.listInbox.mockResolvedValue([]);
  gateway.collectionTracking.releaseBoard.mockResolvedValue([]);
  gateway.releaseCalendar.wishlist.mockResolvedValue([]);
  gateway.getRevisitSlate.mockResolvedValue({ localDate: "2026-09-26", createdAt: "", revision: 1, bundles: [{ id: "b1", kind: "date", title: "과거 수집함", reason: "이맘때 수집한 오래된 자료", assetIds: ["d1", "d2"], revision: 1 }] });
  gateway.releaseCalendar.calendar.mockResolvedValue({ rangeStart: "2026-09-26", rangeEnd: "2027-03-26", entries: [], sources: [
    { provider: "igdb", fetchedAt: iso(12, 31), attemptedAt: null, errorCode: null, due: false }, { provider: "tmdb", fetchedAt: iso(12, 31), attemptedAt: null, errorCode: null, due: false }] });
  gateway.getHomeOverview.mockResolvedValue(overview({ total: 48213, today: 0, week: 41 }));
  gateway.listAssetDateBuckets.mockResolvedValue([]);
  gateway.getOnlineCatalogStatus.mockResolvedValue({ installed: true, workCount: 1, updateEnabled: true, updateIntervalSeconds: 3600, lastAttemptAt: iso(14, 19), lastSuccessAt: iso(14, 19), lastAdded: 0, lastError: null, streams: [] });
  gateway.listCatalogReview.mockResolvedValue({ rows: [], inspectedWorks: 0, comparisons: 0, skippedBuckets: 0 });
  gateway.getCatalogReviewCount = undefined;
  gateway.cloudBackfillProgress.mockResolvedValue({ controlState: "idle", totalAssets: 1, queued: 0, preparing: 0, uploading: 0, committing: 0, completed: 1, failed: 0, activeWorkers: 0, lastError: null });
  gateway.authoritySyncHealth.mockResolvedValue(healthy);
  gateway.listContinueItems.mockResolvedValue([]);
  gateway.listAvFavorites.mockResolvedValue([]);
});
afterEach(() => {
  artistFixture.gateway = null;
  artistFixture.rows = null;
  cleanup();
});

describe('Home attention', () => {
  it('loads saved counts with the initial layout, keeps them through refresh, reuses the loaded ledger and hides only amounts in privacy mode', async () => {
    let finish!: (value: { date: string; count: number }[]) => void;
    gateway.listAssetDateBuckets.mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
    const recurring = [{ id: 'netflix', name: '넷플릭스', amount: 13500, every: 1, unit: 'month' as const, start: '2026-01-26', until: null, trial: false, memo: '', order: 'a', remindDays: 1 }];
    const store = notesWith([note('ledger', { type: 'ledger', recurring })]);
    const load = vi.spyOn(store, 'load');
    const { view, onNavigate } = renderHome({ props: { notes: store }, privacy: true });
    await act(async () => {});
    expect(screen.queryByRole('region', { name: '달력' })).toBeNull();
    await act(async () => finish([{ date: '2026-09-26', count: 12 }]));
    const calendar = await calendarRegion();
    expect(cell('2026-09-26')).toHaveAccessibleName(/저장 12장/);
    expect(within(cell('2026-09-26')).queryByText(/^12장?$/)).toBeNull();
    fireEvent.click(within(dayPanel()).getByRole('button', { name: /저장한 이미지.*12장/ }));
    expect(onNavigate).toHaveBeenCalledWith({ kind: 'classification', classificationId: null,
      savedDay: gateway.listAssetDateBuckets.mock.calls.flatMap(call => call[0].localDays ?? []).find(day => day.localDate === '2026-09-26') });
    // The subscription charge stays visible by name; its amount is hidden everywhere, 오늘 할 것 included.
    expect(within(cell('2026-09-26')).getByText(/넷플릭스/)).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/13,500/);
    expect(screen.getAllByLabelText('금액 숨김').length).toBeGreaterThan(0);
    expect(screen.getByRole('button', { name: /구독 이번 달 ••••/ })).toBeTruthy();
    expect(load).toHaveBeenCalledOnce();
    expect(gateway.listAssetDateBuckets).toHaveBeenCalledTimes(2);
    expect(gateway.listAssetDateBuckets.mock.calls[0]![0]).toMatchObject({ imagesOnly: true });
    expect(gateway.listAssetDateBuckets.mock.calls.flatMap(call => call[0].localDays ?? [])).toHaveLength(42);

    gateway.listAssetDateBuckets.mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
    const props = { collections: [], reviewCount: 0, unsortedCount: 0, trashCount: 0, notes: store, now: () => NOW, onNavigate };
    view.rerender(<PrivacyProvider privacyMode setPrivacyMode={vi.fn()}><WorkspaceChromeProvider scope="home"><ChromeTarget name="navigation" />
      <HomeView {...props} refreshVersion={1} />
    </WorkspaceChromeProvider></PrivacyProvider>);
    await waitFor(() => expect(gateway.listAssetDateBuckets).toHaveBeenCalledTimes(4));
    expect(screen.getByRole('region', { name: '달력' })).toBe(calendar);
    expect(cell('2026-09-26')).toHaveAccessibleName(/저장 12장/);
    await act(async () => finish([{ date: '2026-09-26', count: 15 }]));
    expect(cell('2026-09-26')).toHaveAccessibleName(/저장 15장/);
    expect(load).toHaveBeenCalledOnce();
  });

  it('hides ledger names while the keyring is locked even if stale note data remains', async () => {
    const store = new NotesStore(async <T,>() => ({ unlocked: false, keyringLocked: true, lastSyncedAt: null,
      notes: [note('locked', { type: 'ledger', recurring: [{ id: 'r', name: '숨긴 결제명', amount: 1000, every: 1, unit: 'month', start: '2026-01-26', until: null, trial: false, memo: '', order: 'a' }] })] }) as T);
    renderHome({ props: { notes: store } });
    await calendarRegion();
    expect(document.querySelector('.home-month-layout')!.textContent).not.toMatch(/숨긴 결제명/);
  });

  it('orders nonzero reviews, routes them, and removes the old Home sections', async () => {
    gateway.getHomeOverview.mockResolvedValue(overview({ total: 48213, today: 10, week: 41 }, { capturesPending: 3 }, { tagger: { total: 7, recommendation: 7, veto: 0 } }));
    const { onNavigate } = renderHome({ characters: 7, props: { unsortedCount: 27, reviewCount: 2 } });
    const today = await screen.findByRole('region', { name: '오늘 할 것' });
    await waitFor(() => expect(within(today).getAllByRole('button').map(b => b.textContent)).toEqual(['미분류 에셋27', '유사 이미지 검토2쌍', '처리 대기3', '확인7']));
    fireEvent.click(within(today).getByRole('button', { name: /미분류 에셋/ }));
    expect(onNavigate).toHaveBeenCalledWith({ kind: 'unsorted' });
    fireEvent.click(within(today).getByRole('button', { name: /유사 이미지 검토/ }));
    expect(onNavigate).toHaveBeenCalledWith({ kind: 'similarity_review' });
    for (const label of ['자산 현황', '작가', 'AV 배우', '상태', '이어지는 시리즈', '즐겨찾는 배우']) expect(screen.queryByRole('region', { name: label })).toBeNull();
    expect(gateway.listAvFavorites).not.toHaveBeenCalled();
  });
  it('shows connection failures only, using the problem wording rather than a last-success time', async () => {
    gateway.getOnlineCatalogStatus.mockResolvedValue({ installed: true, lastSuccessAt: iso(12), lastError: 'offline' });
    const { onNavigate } = renderHome();
    const button = await screen.findByRole('button', { name: /카탈로그갱신 실패/ });
    fireEvent.click(button); expect(onNavigate).toHaveBeenCalledWith({ kind: 'settings', section: 'catalog' });
    expect(screen.queryByText('동기화됨')).toBeNull();
    expect(screen.queryByText('연결됨')).toBeNull();
  });
  it('keeps shown counts during an overview refresh and a failed read', async () => {
    gateway.getHomeOverview.mockResolvedValue(overview({total: 0, today: 0, week: 0}, {capturesPending: 3}));
    const store = notesWith([]);
    const props = { collections: [], reviewCount: 0, unsortedCount: 0, trashCount: 0, notes: store, onNavigate: vi.fn(), now: () => NOW };
    const view = render(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}><HomeView {...props}/></PrivacyProvider>);
    await screen.findByRole('button', {name: /처리 대기3/});
    let resolve!: (value: HomeOverview) => void;
    gateway.getHomeOverview.mockReturnValue(new Promise<HomeOverview>(r => {resolve = r;}));
    view.rerender(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}><HomeView {...props} refreshVersion={1}/></PrivacyProvider>);
    expect(screen.getByRole('button', {name: /처리 대기3/})).toBeTruthy();
    await act(async () => resolve(overview({total: 0,today: 0,week: 0}, {capturesPending: 0})));
    await waitFor(() => expect(screen.queryByRole('button', {name: /처리 대기/})).toBeNull());
  });
});

describe("Home visit read acknowledgement", () => {
  const previous = new Date(2026, 8, 24, 12).toISOString();
  const seedVisit = () => writeHomeVisit("fixture", { lastVisit: previous, pending: [], opened: [] });

  it.each(["wishlist", "calendar", "board"])("does not advance a visit after a failed %s read", async source => {
    seedVisit();
    const read = source === "board" ? gateway.collectionTracking.releaseBoard : gateway.releaseCalendar[source as "wishlist" | "calendar"];
    read.mockRejectedValueOnce(new Error("offline"));
    const first = renderHome();
    await act(async () => {});
    expect(readHomeVisit("fixture").lastVisit).toBe(previous);
    first.view.unmount();
    gateway.releaseCalendar.wishlist.mockResolvedValue([title("retry", "Recovered release", "game", "2026-09-25")]);
    renderHome();
    await screen.findByText("Recovered release");
    await waitFor(() => expect(readHomeVisit("fixture").lastVisit).toBe(NOW.toISOString()));
    expect(readHomeVisit("fixture").pending).toContain("title:retry:2026-09-25:");
  });
});

describe("Home server-owned release reads", () => {
  it("saves the first server reply, an empty list included, for the next start", async () => {
    renderHome();
    await waitFor(() => expect(readWishlistCache("fixture")).toEqual([]));
  });
});

describe("Home wishlist arrivals", () => {
  it("acknowledges the displayed release notices when Home opens a title", async () => {
    const watched = title("wish", "관심 영화", "movie", "2026-09-23", { released: true, unread: [{ id: "event", itemId: "wish", kind: "released", previousValue: null, currentValue: "2026-09-23", detectedAt: iso(12), readAt: null }] });
    gateway.releaseCalendar.wishlist.mockResolvedValue([watched]);
    gateway.releaseCalendar.acknowledge.mockResolvedValue(undefined);
    renderHome();
    await pickDay("2026-09-23");
    fireEvent.click(within(dayPanel()).getByRole("button", { name: /관심 영화/ }));
    await waitFor(() => expect(gateway.releaseCalendar.acknowledge).toHaveBeenCalledWith(["event"]));
  });
  it("reports a failed notice acknowledgement while keeping the title open", async () => {
    const watched = title("wish", "관심 영화", "movie", "2026-09-23", { released: true, unread: [{ id: "event", itemId: "wish", kind: "released", previousValue: null, currentValue: "2026-09-23", detectedAt: iso(12), readAt: null }] });
    gateway.releaseCalendar.wishlist.mockResolvedValue([watched]);
    gateway.releaseCalendar.acknowledge.mockRejectedValueOnce(new Error("offline"));
    renderHome();
    await pickDay("2026-09-23");
    fireEvent.click(within(dayPanel()).getByRole("button", { name: /관심 영화/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("발매 캘린더에서 다시 확인");
    expect(screen.getByRole("dialog", {name: "관심 영화"})).toBeTruthy();
  });
});

describe("Home day panel", () => {
  const ledgerNote = note("L", { type: "ledger", title: "가계부", pinned: true, recurring: [{ id: "claude", name: "클로드", amount: 159000, every: 1, unit: "month" as const, start: "2026-01-28", until: null, trial: false, memo: "", order: "a" }] });
  /** In-memory stand-in for the notes backend: saves store the draft; month notes are `m-YYYY-MM`. */
  async function liveStore(initial: Note[] = [ledgerNote]) {
    let notes = initial;
    const saves: Record<string, any>[] = [];
    const store = new NotesStore((async (op: string, input: Record<string, any>) => {
      if (op === "ledgerMonthId") return { id: `m-${input.month}` };
      if (op === "save") {
        const { expectedRevision, ...draft } = input;
        saves.push(draft);
        const saved = { ...(notes.find(n => n.id === draft.id) ?? {}), ...draft, localRevision: expectedRevision + 1, pending: true, deleted: false, createdAt: iso(1), updatedAt: iso(1), body: "", conflict: false } as Note;
        notes = [saved, ...notes.filter(n => n.id !== saved.id)];
        return saved;
      }
      return { unlocked: true, notes, lastSyncedAt: null };
    }) as never);
    await store.load();
    return { store, saves };
  }

  it("saves a day memo into a hidden month note and marks the day", async () => {
    const { store, saves } = await liveStore();
    renderHome({ props: { notes: store } });
    await calendarRegion();
    await pickDay("2026-09-24");
    const memo = within(dayPanel()).getByRole("textbox", { name: "9월 24일 메모" });
    fireEvent.change(memo, { target: { value: "서점 가기" } });
    expect(memo).toHaveValue("서점 가기");
    fireEvent.blur(memo);
    await waitFor(() => expect(saves.some(save => save.type === "checklist")).toBe(true));
    expect(saves.find(save => save.type === "checklist")).toMatchObject({ title: "달력 메모 2026-09", archived: true, items: [{ id: "2026-09-24", text: "서점 가기" }] });
    await waitFor(() => expect(cell("2026-09-24")).toHaveAccessibleName(/메모 있음/));
    // The text stays while the notes report it back, and the note stays out of the 오늘 할 것 list.
    expect(memo).toHaveValue("서점 가기");
    // Switching days swaps the panel content in one step; coming back shows the saved memo.
    await pickDay("2026-09-25");
    expect(within(dayPanel()).getByRole("textbox", { name: "9월 25일 메모" })).toHaveValue("");
    await pickDay("2026-09-24");
    expect(within(dayPanel()).getByRole("textbox", { name: "9월 24일 메모" })).toHaveValue("서점 가기");
  });

});
