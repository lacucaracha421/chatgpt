import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CollectionWorkScreen, type CollectionWorkData, type WorkActions } from "./CollectionWorkScreen";
import type { CollectionSummary } from "../../library/types";
import { defaultRecord } from "./WorkRecord";
import { PrivacyProvider } from "../../privacy/PrivacyContext";
vi.mock("../case/caseSounds", async original => ({ ...await original<typeof import("../case/caseSounds")>(), playCaseSound: vi.fn(), preloadCaseSounds: vi.fn() }));
const pop = vi.hoisted(() => ({ popToggle: vi.fn() }));
vi.mock("../../shared/motion/togglePop", () => pop);

afterEach(cleanup);
const fixtureWork: CollectionSummary = {
  id: "game-1", name: "게임 하나", type: "game", description: "기존 메모", coverAssetId: null, selectedWorkArtworkId: "front", selectedHeroArtworkId: null, selectedBackdropArtworkId: null,
  assetCount: 0, unreadReleaseCount: 0, year: 2026, originalTitle: null, runtimeMinutes: null, author: null, developer: "개발사", publisher: "배급사", platforms: "Switch 2", productionCompany: null, releaseDate: "2026-09-01", director: null, externalScore: 80, myScore: 3.5, genres: "RPG", overview: "개요는 표시하지 않음", showcase: false, showcaseOrder: null, createdAt: "2026-09-02T00:00:00Z", updatedAt: "r1",
};
function value(av = false): CollectionWorkData {
  const collection = { ...fixtureWork, type: av ? "av" as const : "game" as const };
  return { collection, providerConnected: true, covers: null, related: null, position: 2, total: 3, case: { title: collection.name, platform: av ? "av" : "sw2", front: "/front", spine: av ? "/spine" : null, back: av ? "/back" : null, privacy: false }, artworks: [], av: av ? { collectionId: collection.id, revision: 1, productCode: "ABC-123", titleJa: null, maker: "메이커", label: "레이블", series: null, releaseDate: "2026-09-01", genres: ["태그"], people: [], makerCount: 1, labelCount: 1, seriesCount: 0 } : null };
}
function callbacks(): WorkActions {
  return { onClose: vi.fn(), onStep: vi.fn(), onEdit: vi.fn(), onShowcase: vi.fn(), onManage: () => [], onSave: vi.fn().mockImplementation(async (collection, edit) => ({ ...defaultRecord(collection), [edit.field === "myScore" ? "myScore" : edit.field]: edit.value })), onOpenPerson: vi.fn(), onOpenCollection: vi.fn(), onCopyCode: vi.fn() };
}
function view(data = value(), actions = callbacks()) {
  return { actions, ...render(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}><CollectionWorkScreen data={data} pending={false} actions={actions} /></PrivacyProvider>) };
}
describe("merged work screen", () => {
  it("can switch through three private cases even when the shelf reuses a surface", async () => {
    const base = value();
    const actions = callbacks();
    function work(id: string) {
      const data = { ...base, collection: { ...base.collection, id, name: id }, case: { ...base.case, title: id, privacy: true } };
      return <PrivacyProvider privacyMode setPrivacyMode={vi.fn()}><CollectionWorkScreen data={data} pending={false} actions={actions}/></PrivacyProvider>;
    }
    const { rerender } = render(work("첫 작품"));
    for (const title of ["두 번째 작품", "세 번째 작품"]) {
      await act(async () => rerender(work(title)));
      expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(title);
    }
  });

  it("keeps the same screen and old work until the incoming cover decodes", async () => {
    const actions = callbacks(); const first = value(); const second = { ...value(), collection: { ...fixtureWork, id: "game-2", name: "게임 둘" }, case: { ...first.case, title: "게임 둘", front: "/next" }, position: 3 };
    const { rerender, container } = view(first, actions); const root = screen.getByRole("article");
    rerender(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}><CollectionWorkScreen data={second} pending={false} actions={actions} /></PrivacyProvider>);
    expect(screen.getByRole("heading", { name: "게임 하나" })).toBeInTheDocument();
    expect(container.querySelector('.work-surface:not([aria-hidden="true"])')).toHaveAttribute("inert");
    const incoming = container.querySelector<HTMLImageElement>('.k-front img[src="/next"]')!;
    let decode!: () => void; Object.defineProperty(incoming, "decode", { value: () => new Promise<void>(resolve => { decode = resolve; }) });
    fireEvent.load(incoming); expect(screen.getByRole("heading", { name: "게임 하나" })).toBeInTheDocument();
    await act(async () => decode());
    expect(screen.getByRole("heading", { name: "게임 둘" })).toBeInTheDocument();
    expect(screen.getByRole("article")).toBe(root);
    expect(document.activeElement).toBe(root);
    expect(container.querySelector(".asset-viewer__position")).toBeNull();
  });
  it("auto-saves the clicked stars, preserves a stored half and offers quiet record menus", async () => {
    const { actions, container } = view(); const user = userEvent.setup();
    expect(container.querySelectorAll('.work-stars button > span')[3]).toHaveStyle({width:"50%"});
    expect(screen.queryByRole("spinbutton")).toBeNull(); expect(screen.queryByRole("button",{name:"저장"})).toBeNull();
    await user.click(screen.getByRole("button", {name:"내 별점 5점"}));
    expect(actions.onSave).toHaveBeenCalledWith(fixtureWork,{field:"myScore",value:5});
    await user.click(screen.getByRole("button", {name:"내 별점 5점"}));
    expect(actions.onSave).toHaveBeenLastCalledWith(fixtureWork,{field:"myScore",value:null});
    await user.click(screen.getByRole("button",{name:"상태"}));
    await user.click(screen.getByRole("menuitemradio",{name:"하는 중"}));
    expect(actions.onSave).toHaveBeenLastCalledWith(fixtureWork,{field:"status",value:"playing"});
    expect(screen.getByRole("button",{name:"소유 기기"})).toBeInTheDocument();
  });
  it("masks the painted artwork immediately when privacy changes", () => {
    const first = value(); const { rerender } = view(first);
    rerender(<PrivacyProvider privacyMode setPrivacyMode={vi.fn()}><CollectionWorkScreen data={{ ...first, case: { ...first.case, privacy: true } }} pending={false} actions={callbacks()} /></PrivacyProvider>);
    expect(screen.queryAllByRole("img").filter(element => element.tagName === "IMG")).toHaveLength(0);
  });
});

function filmValue(): CollectionWorkData {
  const game = value();
  return { ...game, collection: { ...fixtureWork, type: "movie", name: "영화 하나", director: "감독 이름", productionCompany: "제작사 이름", runtimeMinutes: 81, genres: "애니메이션 · 스릴러", overview: "한국어 개요 전체 내용" }, case: { ...game.case, platform: "film", title: "영화 하나", spine: null, back: null } };
}
it("holds a film's painted cover until the next film decodes without remounting", async () => {
  const first = filmValue(); const actions = callbacks(); const { container, rerender } = view(first, actions);
  const root = screen.getByRole("article"); const painted = container.querySelector('.k-front img');
  const second = { ...first, collection: { ...first.collection, id: "film-2", name: "영화 둘" }, case: { ...first.case, title: "영화 둘", front: "/film-next" }, position: 3 };
  rerender(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}><CollectionWorkScreen data={second} pending={false} actions={actions} /></PrivacyProvider>);
  expect(painted).toBeVisible();
  expect(screen.getByRole("heading", { name: "영화 하나" })).toBeInTheDocument();
  const incoming = container.querySelector<HTMLImageElement>('.k-front img[src="/film-next"]')!;
  let decoded!: () => void; Object.defineProperty(incoming, "decode", { value: () => new Promise<void>(resolve => { decoded = resolve; }) });
  fireEvent.load(incoming); expect(screen.getByRole("heading", { name: "영화 하나" })).toBeInTheDocument();
  await act(async () => decoded());
  expect(screen.getByRole("article")).toBe(root);
  expect(screen.getByRole("heading", { name: "영화 둘" })).toBeInTheDocument();
  expect(incoming).toBeVisible();
  fireEvent.keyDown(root, { key: "ArrowLeft" }); expect(actions.onStep).toHaveBeenCalledWith(-1);
});
describe("hero art band", () => {
  it("has no band without art and removes a decoded band immediately in privacy mode", async () => {
    const { container, rerender } = view(); expect(container.querySelector('.work-hero-band')).toBeNull();
    const hero = { ...value(), collection: { ...fixtureWork, selectedHeroArtworkId: "hero" } };
    const privacy = (data: CollectionWorkData) => <PrivacyProvider privacyMode={data.case.privacy} setPrivacyMode={vi.fn()}><CollectionWorkScreen data={data} pending={false} actions={callbacks()} /></PrivacyProvider>;
    rerender(privacy(hero));
    await act(async () => { container.querySelectorAll('.work-surface[aria-hidden="true"] img').forEach(image => fireEvent.load(image)); });
    expect(container.querySelector('.work-hero-band img')).toBeVisible();
    rerender(privacy({ ...hero, case: { ...hero.case, privacy: true } }));
    expect(container.querySelector('.work-hero-band')).toBeNull();
  });
});

it("rotates the focused manga book, returns to the front with Home and navigates with screen arrows", () => {
  const first = value();
  const manga = { volumes: [{ id: "v1", volumeNumber: 1, editionIndex: 0, displayLabel: "1", coverArtworkId: "cover", localReleaseDate: null, isbn13: null, releaseStatus: null }], activeVolumeId: "v1", editionIndex: 0, focuses: [], ownedNumbers: null, scope: "", revision: "", ownership: null, management: null };
  const { actions } = view({ ...first, collection: { ...fixtureWork, type: "manga", author: "작가" }, manga });
  const book = screen.getByRole("group", { name: "책" }); book.focus();
  fireEvent.keyDown(book, { key: "ArrowRight" });
  expect(book).toHaveAttribute("data-angle", "15"); expect(actions.onStep).not.toHaveBeenCalled();
  fireEvent.click(book); expect(book).toHaveAttribute("data-angle", "15");
  fireEvent.keyDown(book, { key: "Home" }); expect(book).toHaveAttribute("data-angle", "0");
  const root = screen.getByRole("article"); root.focus(); fireEvent.keyDown(root, { key: "ArrowLeft" });
  expect(actions.onStep).toHaveBeenCalledWith(-1);
});

it("returns from focus to the same open case and artwork background without closing the work", async () => {
  const { actions, container } = view();
  const user = userEvent.setup();
  const object = screen.getByRole("group", { name: "케이스" });
  fireEvent.click(screen.getByRole("button", { name: "스튜디오" }));
  expect(screen.getByRole("button", { name: "스튜디오" })).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(screen.getByRole("button", { name: "아트워크" }));
  expect(container.querySelector(".work-backdrop img")).toHaveAttribute("src", "/front");
  await user.click(object);
  fireEvent.click(screen.getByRole("button", { name: "집중 감상" }));
  expect(screen.queryByRole("complementary")).toBeNull();
  fireEvent.keyDown(screen.getByRole("article"), { key: "Escape" });
  expect(actions.onClose).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "집중 감상" })).toHaveFocus();
  expect(screen.getByRole("button", { name: "아트워크" })).toHaveAttribute("aria-pressed", "true");
  expect(object).toHaveAttribute("aria-expanded", "true");
  await user.click(object);
  expect(object).toHaveAttribute("aria-expanded", "false");
});
