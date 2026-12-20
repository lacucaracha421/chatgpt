// These fixtures exercise only the frontend command contracts, never a library on disk.
vi.mock("../physical/collectibleRuntime", async importOriginal => ({ ...await importOriginal<typeof import("../physical/collectibleRuntime")>(), acquireCover: (_request: unknown, callback: (value: null) => void) => { callback(null); return () => undefined; } }));
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../../library/LibraryContext";
import { PrivacyProvider } from "../../privacy/PrivacyContext";
import type { CollectionSummary, LibraryGateway } from "../../library/types";
import type { AvGateway } from "../avTypes";
import { BackNavigationProvider } from "../../shared/navigation/BackNavigation";
import { CollectionBrowser } from "../CollectionBrowser";
import { createDefaultCollectionLibraryState, type CollectionLibraryState } from "../collectionLibrary";
import { CollectionWorkOverlay } from "./CollectionWorkOverlay";
import { AreaSwitch, READY_CAP_MS } from "../../shared/motion/AreaSwitch";

afterEach(cleanup);
const base: CollectionSummary = { id: "a", name: "가 작품", type: "game", description: "기록", coverAssetId: null, selectedWorkArtworkId: null, selectedHeroArtworkId: null, selectedBackdropArtworkId: null, assetCount: 0, unreadReleaseCount: 0, year: 2026, originalTitle: null, runtimeMinutes: null, author: null, developer: "개발", publisher: "배급", platforms: "Switch 2", productionCompany: null, releaseDate: "2026-09-01", director: null, externalScore: null, myScore: 3, genres: null, overview: null, showcase: false, showcaseOrder: null, createdAt: "2026-09-02T00:00:00Z", updatedAt: "r" };
function fixtures(type: "game" | "av" | "movie" = "game", buffered = false) {
  const items = [{ ...base, type }, { ...base, id: "b", name: "나 작품", type }];
  const records: Record<string, {status:string|null;ownedPlatform:string|null;myScore:number|null;memo:string|null}> = {};
  const gateway = { fetchLaunchBoxSpine: vi.fn().mockResolvedValue({ collectionId: "a", status: "no_match" }), getCollectionWorkRecord: vi.fn().mockImplementation(async (id: string) => records[id] ?? {status:null,ownedPlatform:null,myScore:3,memo:"기록"}), saveCollectionWorkRecord: vi.fn().mockImplementation(async (id: string, edit: {field:string;value:string|number|null}) => records[id] = {...(records[id] ?? {status:null,ownedPlatform:null,myScore:3,memo:"기록"}),[edit.field]:edit.value}), listCollectionWorkArtworks: vi.fn().mockResolvedValue([]), importCollectionArtworks: vi.fn().mockResolvedValue(0), getTmdbConnection: vi.fn().mockResolvedValue(null), getIgdbConnection: vi.fn().mockResolvedValue({ gameId: 1 }), updateCollection: vi.fn().mockResolvedValue(undefined), setCollectionShowcase: vi.fn().mockResolvedValue(undefined), deleteCollection: vi.fn().mockResolvedValue(undefined), refreshIgdbGame: vi.fn().mockResolvedValue(undefined) };
  const api = { getDetails: vi.fn().mockImplementation(async (id: string) => ({ collectionId: id, revision: 1, productCode: "ABC-123", titleJa: null, maker: "메이커", label: "레이블", series: null, releaseDate: "2026-09-01", genres: [], people: [{ id: "person", displayName: "배우", role: "performer", order: 0, creditName: null, nameJa: null, workCount: 1, portrait: null }], makerCount: 1, labelCount: 1, seriesCount: 0 })), getCoverSet: vi.fn().mockResolvedValue({ frontId: null, spineId: null, backId: null, revision: "r" }), getRelated: vi.fn().mockResolvedValue({ performers: [], series: null, label: null }), searchPeople: vi.fn().mockResolvedValue([]), getPerformer: vi.fn().mockResolvedValue({ person: { id: "person", displayName: "배우", nameJa: null, memo: null, portrait: null }, stats: { workCount: 1, firstRelease: null, lastRelease: null, averageScore: null }, works: [], coPerformers: [], labels: [] }), getPerformerProfile: vi.fn().mockResolvedValue(null), getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }) };
  const exit = vi.fn(); const changed = vi.fn().mockResolvedValue(undefined);
  function Harness() {
    const [id, setId] = useState<string | null>(null);
    const [order, setOrder] = useState<string[]>([]);
    const [state, setState] = useState<CollectionLibraryState>({ ...createDefaultCollectionLibraryState()[type], sort: "name", direction: "asc" });
    const area = id ? "collection-work" : "collections";
    const content = id ? <CollectionWorkOverlay collection={items.find(item => item.id === id)!} collections={items} listOrder={order} api={api as unknown as AvGateway} onOpenCollection={setId} onExit={() => { exit(); setId(null); }} onChanged={changed} onOpenSettings={vi.fn()} /> : <CollectionBrowser collections={items} typeFilter={type} showcase={false} libraryState={state} onLibraryStateChange={setState} onChanged={changed} onViewChange={view => { if (view.kind === "collection") setId(view.collectionId); }} onOpenWork={(nextId, nextOrder) => { setOrder(nextOrder); setId(nextId); }} />;
    return <BackNavigationProvider><LibraryProvider gateway={gateway as unknown as LibraryGateway}><PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}>
      {buffered ? <AreaSwitch activeKey={area} views={{ [area]: content }} waitForReady /> : content}
    </PrivacyProvider></LibraryProvider></BackNavigationProvider>;
  }
  return { gateway, api, exit, changed, Harness };
}
describe("Collection work open path", () => {
  it("keeps the shelf until the saved device, artwork list and decoded spine and strip are ready", async () => {
    const { Harness, gateway } = fixtures("game", true);
    const { container } = render(<Harness />);
    await act(async () => undefined);
    const shelf = container.querySelector(".collection-list")!;
    let record!: (value: { status: null; ownedPlatform: string; myScore: null; memo: null }) => void;
    let artworks!: (value: unknown[]) => void;
    gateway.getCollectionWorkRecord.mockImplementation(() => new Promise(resolve => { record = resolve; }));
    gateway.listCollectionWorkArtworks.mockImplementation(() => new Promise(resolve => { artworks = resolve; }));
    vi.useFakeTimers();
    try {
      // The first click picks the case, a click on the picked case opens it.
      fireEvent.click(screen.getByRole("button", { name: /^가 작품/ })); fireEvent.click(screen.getByRole("button", { name: /^가 작품/ }));
      await act(async () => vi.advanceTimersByTimeAsync(READY_CAP_MS + 100));
      expect(shelf).toBeVisible();
      expect(container.querySelector(".collection-work")).toBeNull();
      await act(async () => record({ status: null, ownedPlatform: "PS5", myScore: null, memo: null }));
      await act(async () => artworks([{ id: "chosen-spine", kind: "spine", selected: true }, { id: "shot", kind: "screenshot", selected: false }, { id: "art", kind: "artwork", selected: false }]));
      const work = container.querySelector(".collection-work")!;
      expect(work).not.toBeVisible();
      expect(work.querySelector("[data-spine-template]")).toBeNull();
      expect(work.querySelector(".work-stage--no-strip")).toBeNull();
      const spine = work.querySelector<HTMLImageElement>('.k-spine img')!;
      let decode!: () => void;
      spine.decode = () => new Promise<void>(resolve => { decode = resolve; });
      const thumbnail = work.querySelector<HTMLImageElement>('.work-strip img')!;
      let decodeStrip!: () => void;
      thumbnail.decode = () => new Promise<void>(resolve => { decodeStrip = resolve; });
      await act(async () => work.querySelectorAll("img").forEach(image => fireEvent.load(image)));
      expect(shelf).toBeVisible();
      await act(async () => decode());
      expect(shelf).toBeVisible();
      expect(work).not.toBeVisible();
      await act(async () => decodeStrip());
      expect(work).toBeVisible();
      expect(spine).toBeVisible();
      expect(shelf).not.toBeInTheDocument();
      expect(screen.getByRole("button", { name: "소유 기기" })).toHaveTextContent("PS5");
      fireEvent.click(screen.getByRole("button", { name: "목록으로" }));
      await act(async () => undefined);
      expect(container.querySelector(".collection-list")).toBeVisible();
      expect(work).not.toBeInTheDocument();
    } finally { vi.useRealTimers(); }
  });
  it("refreshes a matched game's spine and keeps the template until that image decodes", async () => {
    const { Harness, gateway, changed } = fixtures();
    let resolve!: (value: { collectionId: string; status: string }) => void;
    gateway.fetchLaunchBoxSpine.mockImplementation(() => new Promise(r => { resolve = r; }));
    render(<Harness />); await userEvent.setup().dblClick(screen.getByRole("button", { name: /^가 작품/ }));
    await waitFor(() => expect(gateway.fetchLaunchBoxSpine).toHaveBeenCalledOnce());
    const caseElement = document.querySelector(".collection-case");
    expect(caseElement?.querySelector("[data-spine-template]")).not.toBeNull();
    gateway.listCollectionWorkArtworks.mockResolvedValue([{ id: "received", kind: "spine", selected: true }]);
    await act(async () => resolve({ collectionId: "a", status: "matched" }));
    const image = await waitFor(() => {
      const image = caseElement?.querySelector<HTMLImageElement>('img[src*="received"]');
      expect(image).not.toBeNull(); return image!;
    });
    expect(image).not.toBeVisible();
    let decode!: () => void;
    Object.defineProperty(image, "decode", { value: () => new Promise<void>(r => { decode = r; }) });
    fireEvent.load(image);
    expect(caseElement?.querySelector("[data-spine-template]")).not.toBeNull();
    await act(async () => decode());
    expect(image).toBeVisible();
    expect(caseElement?.querySelector("[data-spine-template]")).toBeNull();
    expect(document.querySelector(".collection-case")).toBe(caseElement);
    expect(changed).not.toHaveBeenCalled();
  });

  it.each(["game", "av", "movie"] as const)("opens %s by double-click / Enter showing the selected work, and Escape returns", async type => {
    const { Harness, exit } = fixtures(type); render(<Harness />); const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /^가 작품/ })); expect(screen.queryByRole("article")).toBeNull();
    await user.dblClick(screen.getByRole("button", { name: /^가 작품/ }));
    const root = await screen.findByRole("article", { name: type === "game" ? "게임 작품 화면" : type === "movie" ? "영화 작품 화면" : "AV 작품 화면" });
    expect(within(root).getByRole("heading", { name: "가 작품", level: 1 })).toBeInTheDocument();
    expect(root.querySelector(".asset-viewer__position")).toBeNull();
    await user.keyboard("{Escape}"); expect(exit).toHaveBeenCalledOnce();
    const second = screen.getByRole("button", { name: /^나 작품/ }); second.focus(); await user.keyboard("{Enter}");
    expect(within(await screen.findByRole("article")).getByRole("heading", { name: "나 작품", level: 1 })).toBeInTheDocument();
  });
  it("saves each personal field through the PC command without a stale full-work write", async () => {
    const {Harness,gateway}=fixtures(); render(<Harness/>); const user=userEvent.setup();
    await user.dblClick(screen.getByRole("button",{name:/^가 작품/}));
    await user.click(await screen.findByRole("button",{name:"내 별점 5점"}));
    await waitFor(()=>expect(gateway.saveCollectionWorkRecord).toHaveBeenCalledWith("a",{field:"myScore",value:5}));
    const memo=screen.getByRole("textbox",{name:"메모"}); await user.clear(memo); await user.type(memo,"새 기록"); await user.tab();
    await waitFor(()=>expect(gateway.saveCollectionWorkRecord).toHaveBeenCalledWith("a",{field:"memo",value:"새 기록"}));
    expect(gateway.updateCollection).not.toHaveBeenCalled();
    expect(screen.queryByRole("button",{name:"저장"})).toBeNull();
  });
  it("keeps AV information editing, artwork selection, performers, Showcase and delete reachable", async () => {
    const { Harness, api, gateway } = fixtures("av"); render(<Harness />); const user = userEvent.setup(); await user.dblClick(screen.getByRole("button", { name: /^가 작품/ }));
    expect(await screen.findByRole("button", { name: "편집" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "쇼케이스" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "작품 관리" }));
    for (const label of ["AV 정보 편집", "표지 앞면·책등·뒷면", "휴지통으로"]) expect(screen.getByRole("menuitem", { name: label })).toBeInTheDocument();
    for (const label of ["컬렉션 편집", "쇼케이스에 추가"]) expect(screen.queryByRole("menuitem", { name: label })).toBeNull();
    await user.click(screen.getByRole("menuitem", { name: "AV 정보 편집" })); expect(screen.getByRole("dialog", { name: "AV 정보 편집" })).toBeInTheDocument(); await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "작품 관리" })); await user.click(screen.getByRole("menuitem", { name: "표지 앞면·책등·뒷면" })); expect(screen.getByRole("dialog", { name: "표지 앞면·책등·뒷면" })).toBeInTheDocument(); await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: /배우.*내 작품/ })); expect(await screen.findByRole("article", { name: "AV 배우 상세" })).toBeInTheDocument(); expect(api.getPerformer).toHaveBeenCalledWith("person"); await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "쇼케이스" })); await waitFor(() => expect(gateway.setCollectionShowcase).toHaveBeenCalledWith("a", true));
    await user.click(screen.getByRole("button", { name: "작품 관리" })); await user.click(screen.getByRole("menuitem", { name: "휴지통으로" })); const dialog = screen.getByRole("dialog", { name: "휴지통으로" });
    expect(gateway.deleteCollection).not.toHaveBeenCalled(); await user.click(within(dialog).getByRole("button", { name: "휴지통으로" })); await waitFor(() => expect(gateway.deleteCollection).toHaveBeenCalledWith("a"));
  });
});
