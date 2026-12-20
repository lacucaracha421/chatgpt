import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { ViewToolbar } from "./ViewToolbar";
import { WorkspaceChromeProvider } from "./WorkspaceChrome";
import { ChromeTarget } from "./WorkspaceChrome";
import { WorkspaceNavigation } from "./WorkspaceNavigation";
import { MangaToolbar } from "../manga/MangaToolbar";
import type { AssetView } from "../library/types";

const indexHiddenKey = "lakomics.workspace.indexHidden.v1";
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.removeItem(indexHiddenKey);
  localStorage.removeItem("lakomics.find.recent.v1:workspace");
});
it("returns from collection detail to the last collection list when its rail button is clicked", async () => {
  const onNavigate = vi.fn();
  const props = { collectionType: "av" as const, width: 208, onWidthChange: vi.fn(), onNavigate,
    assetNavigation: null, reviewCount: 0, trashCount: 0 };
  const list = { kind: "collections" as const, typeFilter: "av" as const, showcase: true };
  const { rerender } = render(<WorkspaceNavigation {...props} view={list} />);
  rerender(<WorkspaceNavigation {...props} view={{ kind: "collection", collectionId: "av-1" }} />);
  await userEvent.click(screen.getByRole("button", { name: "컬렉션" }));
  expect(onNavigate).toHaveBeenCalledWith(list);
});

const baseProps = { collectionType: "game" as const, width: 208, onWidthChange: vi.fn(), assetNavigation: null, reviewCount: 0, trashCount: 0 };
const assetsView = { kind: "classification" as const, classificationId: null };

function IndexToggleWorkspace({ view = { kind: "manga" } }: { view?: AssetView }) {
  return <WorkspaceChromeProvider scope={view.kind}>
    <WorkspaceNavigation {...baseProps} width={256} view={view} onNavigate={vi.fn()} />
    <ChromeTarget name="header" />
    <section className="manga-browser">
      {view.kind === "manga" ? <MangaToolbar source="all" onSourceChange={vi.fn()} chrome={{ navigation: <nav aria-label="망가 인덱스">고정</nav> }} /> : <ViewToolbar title={view.kind} chrome={{}} />}
      <div className="manga-browser__content" data-testid="manga-grid"><input aria-label="그리드 선택 상태" defaultValue="선택 유지" /></div>
    </section>
  </WorkspaceChromeProvider>;
}

it("keeps the toggle usable when localStorage reads and writes fail", async () => {
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => { throw new Error("Storage unavailable"); });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => { throw new Error("Storage unavailable"); });
  render(<IndexToggleWorkspace />);
  await userEvent.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "사이드바 숨기기" }));
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
});

it("reaches every former rail and 관리 destination from 더보기 with focus return", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  const onQueuesRequested = vi.fn();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} reviewCount={2} trashCount={3}
    unsortedCount={0} onQueuesRequested={onQueuesRequested} />);

  const trigger = screen.getByRole("button", { name: "더보기 · 유사 이미지 검토 2개" });
  trigger.focus();
  await user.keyboard("{Enter}");
  expect(onQueuesRequested).toHaveBeenCalled();
  const panel = screen.getByRole("dialog", { name: "더보기" });
  expect(panel).not.toHaveTextContent("진행 중인 작업");
  const queues = within(panel).getByRole("navigation", { name: "확인할 것" });
  expect(within(queues).getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent)).toEqual(["유사 이미지 검토 2개"]);
  const destinations = within(panel).getByRole("navigation", { name: "이동" });
  expect(within(destinations).getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent))
    .toEqual(["미분류", "링크 보관", "작가", "휴지통 3개", "설정"]);

  const expected: [string, unknown][] = [["미분류", { kind: "unsorted" }],
    ["작가", { kind: "artists" }], ["휴지통 3개", { kind: "trash" }], ["설정", { kind: "settings" }], ["유사 이미지 검토 2개", { kind: "similarity_review" }]];
  for (const [name, view] of expected) {
    if (!screen.queryByRole("dialog", { name: "더보기" })) await user.click(trigger);
    await user.click(within(screen.getByRole("dialog", { name: "더보기" })).getByRole("button", { name }));
    expect(onNavigate).toHaveBeenLastCalledWith(view);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  }
  await user.click(trigger);
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(trigger).toHaveFocus();
});

it("opens the 찾기 palette with Ctrl+Q, filters by name and navigates with Enter", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} reviewCount={5} trashCount={1} />);
  const focusBefore = screen.getByRole("button", { name: "에셋" });
  focusBefore.focus();

  await user.keyboard("{Control>}q{/Control}");
  const palette = screen.getByRole("dialog", { name: "찾기" });
  const field = within(palette).getByRole("combobox", { name: "작품, 폴더·캐릭터, 태그, 작가, 메모 또는 메뉴 이름" });
  expect(field).toHaveFocus();
  const groups = within(palette).getAllByRole("group").filter(group => group.hasAttribute("aria-labelledby")).map((group) => group.getAttribute("aria-labelledby") && document.getElementById(group.getAttribute("aria-labelledby")!)?.textContent);
  expect(groups[0]).toBe("확인할 것");
  expect(within(palette).getAllByRole("option")[0]).toHaveAccessibleName("유사 이미지 검토 5개");
  expect(within(palette).queryByRole("option", { name: /설정 › 클라우드/ })).not.toBeInTheDocument();
  expect(within(palette).queryByRole("option", { name: "메모" })).not.toBeInTheDocument();

  await user.type(field, "휴지");
  expect(within(palette).getAllByRole("option").map((option) => option.getAttribute("aria-label") ?? option.textContent)).toEqual(["휴지통 1개"]);
  await user.clear(field);
  await user.type(field, "설정");
  expect(within(palette).getAllByRole("option")[0]).toHaveTextContent("설정");
  expect(within(palette).getByText("메뉴 3개 더 보기")).toBeVisible();
  const connectionIndex = within(palette).getAllByRole("option").findIndex(option => option.textContent === "설정 › 연결");
  for (let at = 0; at < connectionIndex; at += 1) await user.keyboard("{ArrowDown}");
  expect(within(palette).getByRole("option", { name: "설정 › 연결" })).toHaveAttribute("aria-selected", "true");
  await user.keyboard("{Enter}");
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "settings", section: "connection" });
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  expect(focusBefore).toHaveFocus();
});

it("does not open the palette over a modal dialog but does over a non-modal panel", async () => {
  const user = userEvent.setup();
  const { rerender } = render(<><div role="dialog" aria-label="표지 감상" /><WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} /></>);
  await user.keyboard("{Control>}q{/Control}");
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  rerender(<><div role="dialog" aria-modal="true" aria-label="미리보기" /><WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} /></>);
  await user.keyboard("{Control>}q{/Control}");
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  rerender(<><div role="dialog" aria-modal="false" aria-label="상태" /><WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} /></>);
  await user.keyboard("{Control>}q{/Control}");
  expect(screen.getByRole("dialog", { name: "찾기" })).toBeInTheDocument();
});

it("ignores Enter and Escape that confirm an IME composition", async () => {
  const onNavigate = vi.fn();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} />);
  await userEvent.click(screen.getByRole("button", { name: "찾기" }));
  const field = screen.getByRole("combobox");
  fireEvent.keyDown(field, { key: "Enter", keyCode: 229 });
  fireEvent.keyDown(field, { key: "Escape", keyCode: 229 });
  expect(onNavigate).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog", { name: "찾기" })).toBeInTheDocument();
  fireEvent.change(field, { target: { value: "메모" } });
  fireEvent.keyDown(field, { key: "Enter" });
  expect(onNavigate).toHaveBeenCalledTimes(1);
});

it("finds folders, albums and characters by name with their path and opens them", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  const places = {
    classifications: [
      { id: "game", kind: "root" as const, name: "게임", parentId: null, iconKey: null, colorKey: null },
      { id: "zzz", kind: "tag" as const, name: "젠레스", parentId: "game", iconKey: null, colorKey: null },
      { id: "zzz-art", kind: "tag" as const, name: "젠레스 팬아트", parentId: "zzz", iconKey: null, colorKey: null },
    ],
    albums: [{ id: "album", name: "젠레스 표지", parentId: null, iconKey: null, colorKey: null }],
    characters: [{ id: "ellen", displayName: "엘렌", seriesClassificationId: "zzz" }],
  };
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} places={places} />);
  await user.click(screen.getByRole("button", { name: "찾기" }));
  const palette = screen.getByRole("dialog", { name: "찾기" });
  expect(within(palette).queryByRole("option", { name: /젠레스/ })).not.toBeInTheDocument();
  const field = within(palette).getByRole("combobox");
  await user.type(field, "젠레스");
  expect(within(palette).getAllByRole("option").map((option) => option.getAttribute("aria-label"))).toEqual([
    "젠레스 · 게임", "젠레스 표지 · 앨범", "젠레스 팬아트 · 게임 › 젠레스",
  ]);
  await user.keyboard("{Enter}");
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "classification", classificationId: "zzz" });
  await user.click(screen.getByRole("button", { name: "찾기" }));
  await user.type(screen.getByRole("combobox"), "엘렌");
  await user.click(screen.getByRole("option", { name: "엘렌 · 게임 › 젠레스" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "classification", classificationId: "zzz", characterId: "ellen" });
});
