import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState, type ReactNode } from "react";
import { afterEach, expect, it, vi } from "vitest";
import { BackNavigationProvider } from "../shared/navigation/BackNavigation";
import { SearchSurface } from "./SearchSurface";
import { ViewToolbar } from "./ViewToolbar";
import { WorkspaceChromeProvider } from "./WorkspaceChrome";
import { ChromeTarget } from "./WorkspaceChrome";
import { useWorkspaceChrome } from "./WorkspaceChromeContext";
import { WorkspaceNavigation } from "./WorkspaceNavigation";
import { MangaToolbar } from "../manga/MangaToolbar";
import type { AssetView } from "../library/types";
import { readFileSync } from "node:fs";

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

it("offers a collection list when detail was opened without a remembered list", async () => {
  const onNavigate = vi.fn();
  render(<WorkspaceNavigation view={{kind:"collection",collectionId:"missing"}} collectionType="av" width={208} onWidthChange={vi.fn()} onNavigate={onNavigate} assetNavigation={null} reviewCount={0} trashCount={0}/>);
  await userEvent.click(screen.getByRole("button", { name: "컬렉션" }));
  expect(onNavigate).toHaveBeenCalledWith({ kind: "collections", typeFilter: "av", showcase: false });
});

const baseProps = { collectionType: "game" as const, width: 208, onWidthChange: vi.fn(), assetNavigation: null, reviewCount: 0, trashCount: 0 };
const assetsView = { kind: "classification" as const, classificationId: null };

it("changes index presence without CSS transitions; a user toggle moves it with a view transition instead", () => {
  const css = readFileSync('src/styles/chrome.css', 'utf8');
  const indexRules = css.match(/[^{}]*workspace-index-(?:slot|clip)[^{}]*\{[^}]*\}/g)!;
  expect(indexRules.length).toBeGreaterThan(0);
  expect(indexRules.join('\n')).not.toMatch(/transform|transition|data-toggling/);
  expect(indexRules.join('\n')).toContain('display: none');
});

it("fades an appearing index only when the content cross-fade starts", () => {
  vi.useFakeTimers();
  const animate = vi.fn(() => ({cancel: vi.fn(), onfinish: null}));
  const descriptor = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'animate');
  Object.defineProperty(HTMLElement.prototype, 'animate', {configurable: true, value: animate});
  try {
    const view = render(<WorkspaceNavigation {...baseProps} view={{kind: 'home'}} onNavigate={vi.fn()} />);
    const clip = view.container.querySelector<HTMLElement>('.workspace-index-clip')!;
    view.rerender(<WorkspaceNavigation {...baseProps} view={assetsView} settling onNavigate={vi.fn()} />);
    expect(clip.style.opacity).toBe('0');
    expect(animate).not.toHaveBeenCalled();
    view.rerender(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
    expect(clip.style.opacity).toBe('');
    expect(animate).toHaveBeenCalledExactlyOnceWith([{opacity: 0}, {opacity: 1}], {duration: 150, easing: 'cubic-bezier(0.2, 0, 0, 1)'});
    expect(clip.style.willChange).toBe('opacity');
    vi.advanceTimersByTime(150);
    expect(clip.style.willChange).toBe('');
    view.rerender(<WorkspaceNavigation {...baseProps} view={{kind: 'home'}} onNavigate={vi.fn()} />);
    expect(animate).toHaveBeenCalledTimes(1);
    view.unmount();
  } finally {
    vi.useRealTimers();
    if (descriptor) Object.defineProperty(HTMLElement.prototype, 'animate', descriptor);
    else delete (HTMLElement.prototype as Partial<HTMLElement>).animate;
  }
});

it("keeps the painted index while a destination loads and reuses the column on return", () => {
  const { rerender } = render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
  const index = screen.getByRole("complementary", { name: "탐색 인덱스" });
  const slot = index.closest(".workspace-index-slot")!;
  rerender(<WorkspaceNavigation {...baseProps} view={assetsView} requestedView={{ kind: "home" }} onNavigate={vi.fn()} />);
  expect(slot).toHaveAttribute("data-state", "open");
  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "home" }} onNavigate={vi.fn()} />);
  expect(index.isConnected).toBe(true);
  expect(slot).toHaveAttribute("data-state", "closed");
  expect(slot).toHaveAttribute("inert");
  expect(slot).toHaveAttribute("aria-hidden", "true");
  rerender(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
  expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBe(index);
  expect(slot).toHaveAttribute("data-state", "open");
});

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

it("hides and restores the manga index without replacing the grid or its state", async () => {
  localStorage.setItem(indexHiddenKey, JSON.stringify({ manga: false }));
  const user = userEvent.setup();
  render(<IndexToggleWorkspace />);
  const grid = screen.getByTestId("manga-grid");
  const selection = screen.getByRole("textbox", { name: "그리드 선택 상태" });
  await user.type(selection, " 3");
  const hide = screen.getByRole("button", { name: "사이드바 숨기기" });
  expect(hide.closest(".workspace-index__head-actions")).not.toBeNull();
  expect(hide).toHaveClass("ui-button", "ui-button--icon", "ui-button--ghost");
  await user.click(hide);
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
  expect(screen.queryByRole("separator", { name: "사이드바 너비 조절" })).not.toBeInTheDocument();
  expect(JSON.parse(localStorage.getItem(indexHiddenKey)!)).toEqual({ manga: true });
  const show = screen.getByRole("button", { name: "사이드바 보이기" });
  expect(show.closest(".view-toolbar--context")?.firstElementChild).toBe(show);
  expect(show).toHaveClass("ui-button", "ui-button--icon", "ui-button--ghost");
  expect(screen.getByTestId("manga-grid")).toBe(grid);
  expect(selection).toHaveValue("선택 유지 3");
  await user.click(show);
  expect(screen.getByRole("complementary", { name: "탐색 인덱스" }).style.getPropertyValue("--workspace-index-width")).toBe("256px");
  expect(screen.getByRole("separator", { name: "사이드바 너비 조절" })).toHaveAttribute("aria-valuenow", "256");
  expect(screen.getByRole("navigation", { name: "망가 인덱스" })).toBeInTheDocument();
  expect(screen.getByTestId("manga-grid")).toBe(grid);
  expect(screen.getByRole("textbox", { name: "그리드 선택 상태" })).toBe(selection);
  expect(selection).toHaveValue("선택 유지 3");
});

it("opens 망가 with its index closed, then remembers shown and hidden across workspace remounts", async () => {
  const user = userEvent.setup();
  const first = render(<IndexToggleWorkspace />);
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  expect(JSON.parse(localStorage.getItem(indexHiddenKey)!)).toEqual({ manga: false });
  first.unmount();
  const second = render(<IndexToggleWorkspace />);
  expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "사이드바 숨기기" }));
  second.unmount();
  render(<IndexToggleWorkspace />);
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "사이드바 보이기" })).toBeInTheDocument();
});

it("switches the index at once on a user toggle when view transitions are unavailable", async () => {
  const user = userEvent.setup();
  const { container } = render(<IndexToggleWorkspace />);
  const slot = container.querySelector<HTMLElement>(".workspace-index-slot")!;
  expect(slot).toHaveAttribute("data-state", "closed");
  await user.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  expect(slot).toHaveAttribute("data-state", "open");
  expect(slot).not.toHaveAttribute("data-toggling");
  expect(document.documentElement).not.toHaveAttribute("data-area-view-transition");
});

it("allows toggling the index across assets, manga, archive and exchange while preserving other areas", async () => {
  localStorage.setItem(indexHiddenKey, JSON.stringify({ notes: true, manga: false }));
  const user = userEvent.setup();
  const { rerender } = render(<IndexToggleWorkspace />);
  await user.click(screen.getByRole("button", { name: "사이드바 숨기기" }));
  expect(JSON.parse(localStorage.getItem(indexHiddenKey)!)).toEqual({ notes: true, manga: true });
  for (const view of [assetsView, { kind: "archive" }, { kind: "exchange" }] as AssetView[]) {
    rerender(<IndexToggleWorkspace view={view} />);
    expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "사이드바 숨기기" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "사이드바 숨기기" }));
    expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "사이드바 보이기" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "사이드바 보이기" }));
    expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
  }
  rerender(<IndexToggleWorkspace view={{ kind: "collection", collectionId: "m1" }} />);
  expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "사이드바 숨기기" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "사이드바 보이기" })).not.toBeInTheDocument();
  for (const view of [{ kind: "collections", typeFilter: "game", showcase: false }, { kind: "notes" }, { kind: "home" }] as AssetView[]) {
    rerender(<IndexToggleWorkspace view={view} />);
    expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "사이드바 보이기" })).not.toBeInTheDocument();
  }
  rerender(<IndexToggleWorkspace />);
  await user.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  expect(JSON.parse(localStorage.getItem(indexHiddenKey)!)).toEqual({ notes: true, manga: false, assets: false, archive: false, exchange: false });
});

it.each(["broken", "null", "[]", '"manga"', '{"manga":"true"}'])("falls back to the closed 망가 index for invalid storage: %s", value => {
  localStorage.setItem(indexHiddenKey, value);
  render(<IndexToggleWorkspace />);
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "사이드바 보이기" })).toBeInTheDocument();
});

it("keeps the toggle usable when localStorage reads and writes fail", async () => {
  vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => { throw new Error("Storage unavailable"); });
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => { throw new Error("Storage unavailable"); });
  render(<IndexToggleWorkspace />);
  await userEvent.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "사이드바 숨기기" }));
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
});

it("keeps 홈, 에셋, 컬렉션, 망가, 서고, 메모 and 전송 in the rail, then 찾기 and 더보기", async () => {
  const onNavigate = vi.fn();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} />);
  const rail = screen.getByRole("navigation", { name: "주요 영역" });
  expect(within(rail).getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent))
    .toEqual(["홈", "에셋", "컬렉션", "망가", "서고", "메모", "전송", "찾기", "더보기"]);
  expect(within(rail).getByRole("button", { name: "찾기" })).toHaveAttribute("aria-keyshortcuts", "Control+Q");
  expect(screen.getByRole("button", { name: "전체" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "작가" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "앨범" })).toBeInTheDocument();
  await userEvent.click(within(rail).getByRole("button", { name: "서고" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "archive" });
  await userEvent.click(within(rail).getByRole("button", { name: "메모" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "notes" });
  await userEvent.click(within(rail).getByRole("button", { name: "전송" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "exchange" });
});

it("keeps the three asset index destinations visible and selected across asset modes", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  const { rerender } = render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} />);
  expect(screen.getByRole("button", { name: "전체" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("button", { name: "작가" })).not.toHaveAttribute("aria-current");
  expect(screen.getByRole("button", { name: "앨범" })).not.toHaveAttribute("aria-current");
  await user.click(screen.getByRole("button", { name: "작가" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "artists" });

  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "artists" }} onNavigate={onNavigate} />);
  expect(screen.getByRole("button", { name: "작가" })).toHaveAttribute("aria-current", "page");
  await user.click(screen.getByRole("button", { name: "앨범" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "albums" });

  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "albums" }} onNavigate={onNavigate} />);
  expect(screen.getByRole("button", { name: "앨범" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("button", { name: "전체" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "작가" })).toBeInTheDocument();
});

it("opens Home from the first rail entry, marks it current there and names the index 홈", async () => {
  const onNavigate = vi.fn();
  const { rerender } = render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} />);
  const rail = screen.getByRole("navigation", { name: "주요 영역" });
  await userEvent.click(within(rail).getByRole("button", { name: "홈" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "home" });
  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "home" }} onNavigate={onNavigate} />);
  expect(within(rail).getByRole("button", { name: "홈" })).toHaveAttribute("aria-current", "page");
  expect(within(rail).getByRole("button", { name: "에셋" })).not.toHaveAttribute("aria-current");
  // Home closes the column immediately while keeping its contents mounted.
  expect(document.querySelector(".workspace-index-slot")).toHaveAttribute("data-state", "closed");
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
  // A note opened from Home is not where the 메모 rail entry returns to.
  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "notes", noteId: "n1" }} onNavigate={onNavigate} />);
  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "home" }} onNavigate={onNavigate} />);
  await userEvent.click(within(rail).getByRole("button", { name: "메모" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "notes" });
});

it("shows the 더보기 count only for 유사 이미지 검토, never for 미분류", () => {
  const { rerender } = render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
  const more = screen.getByRole("button", { name: "더보기" });
  expect(more.querySelector(".workspace-rail__count")).toBeNull();
  rerender(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} reviewCount={0} unsortedCount={5000} />);
  expect(screen.getByRole("button", { name: "더보기" }).querySelector(".workspace-rail__count")).toBeNull();
  rerender(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} reviewCount={12} unsortedCount={30} />);
  const counted = screen.getByRole("button", { name: "더보기 · 유사 이미지 검토 12개" });
  expect(counted.querySelector(".workspace-rail__count")).toHaveTextContent("12");
  expect(counted.querySelector(".workspace-rail__icon svg")).not.toBeNull();
});

it("marks 에셋 current in the 작가 quick view, 메모 on notes and 더보기 on its destinations", () => {
  const { rerender } = render(<WorkspaceNavigation {...baseProps} view={{ kind: "artists" }} onNavigate={vi.fn()} />);
  expect(screen.getByRole("button", { name: "에셋" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("button", { name: "더보기" })).not.toHaveAttribute("aria-current");
  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "notes" }} onNavigate={vi.fn()} />);
  expect(screen.getByRole("button", { name: "메모" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("button", { name: "더보기" })).not.toHaveAttribute("aria-current");
  expect(screen.getByRole("button", { name: "에셋" })).not.toHaveAttribute("aria-current");
  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "trash" }} onNavigate={vi.fn()} />);
  expect(screen.getByRole("button", { name: "더보기" })).toHaveAttribute("aria-current", "page");
  expect(screen.getByRole("button", { name: "메모" })).not.toHaveAttribute("aria-current");
});

it("omits the empty index column from 메모", async () => {
  render(<WorkspaceChromeProvider scope="notes">
    <WorkspaceNavigation {...baseProps} view={{ kind: "notes" }} onNavigate={vi.fn()} />
    <ViewToolbar title="메모" chrome={{ search: { scope: "메모", query: "", label: "메모 검색", onApply: vi.fn() } }} />
  </WorkspaceChromeProvider>);

  await waitFor(() => expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument());
});

it("keeps the index column when another view contributes navigation", async () => {
  render(<WorkspaceChromeProvider scope="home">
    <WorkspaceNavigation {...baseProps} view={{ kind: "home" }} onNavigate={vi.fn()} />
    <ViewToolbar title="홈" chrome={{ navigation: <nav aria-label="홈 인덱스" /> }} />
  </WorkspaceChromeProvider>);

  expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
  expect(await screen.findByRole("navigation", { name: "홈 인덱스" })).toBeInTheDocument();
});

it("keeps status out of the rail and shows no search placeholder where search is unsupported", () => {
  render(<WorkspaceNavigation {...baseProps} view={{ kind: "trash" }} onNavigate={vi.fn()} reviewCount={4} />);
  const rail = screen.getByRole("navigation", { name: "주요 영역" });
  expect(within(rail).queryByRole("button", { name: /동기화 문제/ })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "검색 미지원" })).not.toBeInTheDocument();
  expect(document.querySelector(".workspace-index__head")).toHaveTextContent("더보기");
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

it("never offers asset text search in the palette", async () => {
  const user = userEvent.setup();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
  await user.click(screen.getByRole("button", { name: "찾기" }));
  await user.type(screen.getByRole("combobox"), "sunset");
  expect(screen.queryAllByRole("option")).toHaveLength(0);
  expect(screen.getByText("검색 결과 없음")).toBeVisible();
  expect(screen.queryByText("이 화면은 검색이 없어 이름으로 이동만 합니다")).not.toBeInTheDocument();
});

it.each([
  ["발매 캘린더", {kind:"collections",typeFilter:"game",showcase:false,releaseCalendar:true}],
  ["쇼케이스", {kind:"collections",typeFilter:"game",showcase:true}],
  ["신간", {kind:"collections",typeFilter:"manga",showcase:false,releaseProvider:"kakao"}],
] as const)("opens the existing %s view from find",async(label,destination)=>{
  const user=userEvent.setup(),onNavigate=vi.fn();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate}/>);
  await user.click(screen.getByRole("button",{name:"찾기"}));
  await user.type(screen.getByRole("combobox"),label);
  expect(screen.getAllByRole("option")[0]).toHaveTextContent(label);
  await user.keyboard("{Enter}");expect(onNavigate).toHaveBeenLastCalledWith(destination);
});

it("closes the palette with Escape and returns focus to the rail button", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} />);
  const trigger = screen.getByRole("button", { name: "찾기" });
  await user.click(trigger);
  await user.type(screen.getByRole("combobox"), "전송");
  expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual(["전송"]);
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  expect(trigger).toHaveFocus();
  expect(onNavigate).not.toHaveBeenCalled();
});

it("no longer opens with the retired Ctrl+K / Ctrl+F, and Ctrl+Q works from a text field", async () => {
  const user = userEvent.setup();
  render(<><input aria-label="다른 입력" /><WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} /></>);
  await user.click(screen.getByRole("textbox", { name: "다른 입력" }));
  await user.keyboard("{Control>}k{/Control}");
  await user.keyboard("{Control>}f{/Control}");
  await user.keyboard("{Meta>}q{/Meta}");
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  await user.keyboard("{Control>}q{/Control}");
  expect(screen.getByRole("dialog", { name: "찾기" })).toBeInTheDocument();
});

it("opens with Ctrl+Q while the Korean IME reports the Q key as ㅂ", () => {
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
  fireEvent.keyDown(window, { key: "ㅂ", code: "KeyQ", ctrlKey: true });
  expect(screen.getByRole("dialog", { name: "찾기" })).toBeInTheDocument();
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

it("keeps the highlighted recent entry when a queue count arrives", async () => {
  localStorage.setItem("lakomics.find.recent.v1:workspace", JSON.stringify(["notes"]));
  const user = userEvent.setup();
  const { rerender } = render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} unsortedCount={null} />);
  await user.click(screen.getByRole("button", { name: "찾기" }));
  await user.keyboard("{ArrowDown}");
  expect(screen.getByRole("option", { name: "메모" })).toHaveAttribute("aria-selected", "true");
  rerender(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} unsortedCount={30} />);
  expect(screen.getAllByRole("option")[0]).toHaveAccessibleName("미분류 30개");
  expect(screen.getByRole("option", { name: "메모" })).toHaveAttribute("aria-selected", "true");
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

it("returns focus to the 찾기 button when the opener is gone", async () => {
  const user = userEvent.setup();
  const tree = (temporary: boolean) => <>{temporary && <button type="button">임시</button>}<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} /></>;
  const { rerender } = render(tree(true));
  screen.getByRole("button", { name: "임시" }).focus();
  await user.keyboard("{Control>}q{/Control}");
  expect(screen.getByRole("dialog", { name: "찾기" })).toBeInTheDocument();
  rerender(tree(false));
  await user.keyboard("{Escape}");
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "찾기" })).toHaveFocus();
});

it("does not reopen or stack the palette with Ctrl+Q while it is open", async () => {
  const user = userEvent.setup();
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
  await user.keyboard("{Control>}q{/Control}");
  const field = screen.getByRole("combobox");
  await user.type(field, "휴지");
  await user.keyboard("{Control>}q{/Control}");
  expect(screen.getAllByRole("dialog")).toHaveLength(1);
  expect(field).toHaveValue("휴지");
});

function SearchableView({ initial = "", onApply }: { initial?: string; onApply?: (query: string) => void }) {
  const [query, setQuery] = useState(initial);
  return <ViewToolbar title="컬렉션" chrome={{ search: { scope: "게임 컬렉션", label: "제목 검색", query, onApply: (next) => { onApply?.(next); setQuery(next); } } }} />;
}

function renderWithView(view: ReactNode) {
  return render(<BackNavigationProvider><WorkspaceChromeProvider scope="test">
    <WorkspaceNavigation {...baseProps} view={{ kind: "collections", typeFilter: "game", showcase: false }} onNavigate={vi.fn()} />
    {view}
  </WorkspaceChromeProvider></BackNavigationProvider>);
}

it("uses the view's search when no strong name matches and applies it with Enter", async () => {
  const user = userEvent.setup();
  const onApply = vi.fn();
  renderWithView(<SearchableView onApply={onApply} />);
  expect(screen.queryByRole("button", { name: "제목 검색" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "찾기" }));
  const field = screen.getByRole("combobox", { name: "작품, 폴더·캐릭터, 태그, 작가, 메모 또는 메뉴 이름" });
  expect(field).toHaveAttribute("placeholder", "작품 찾기");
  expect(screen.queryByRole("option", { name: /에서 검색/ })).not.toBeInTheDocument();
  await user.type(field, "없는 작품");
  const options = screen.getAllByRole("option");
  expect(options[0]).toHaveTextContent("게임 컬렉션에서 ‘없는 작품’ 검색");
  expect(options[0]).toHaveAttribute("aria-selected", "true");
  expect(options).toHaveLength(1);
  await user.keyboard("{Enter}");
  expect(onApply).toHaveBeenLastCalledWith("없는 작품");
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "찾기" })).toHaveFocus();
  // The active query stays visible with its own clear button.
  expect(screen.getByRole("button", { name: "검색 해제" })).toBeInTheDocument();
});

it("opens the palette with Ctrl+Q, also from a text field, and offers 검색 해제 for an active query", async () => {
  const user = userEvent.setup();
  const onApply = vi.fn();
  renderWithView(<><input aria-label="다른 입력" /><SearchableView initial="nier" onApply={onApply} /></>);
  await user.click(screen.getByRole("textbox", { name: "다른 입력" }));
  await user.keyboard("{Control>}q{/Control}");
  const palette = screen.getByRole("dialog", { name: "찾기" });
  const first = within(palette).getAllByRole("option")[0];
  expect(first).toHaveTextContent("검색 해제");
  expect(first).toHaveTextContent("‘nier’");
  await user.keyboard("{Enter}");
  expect(onApply).toHaveBeenLastCalledWith("");
  expect(screen.queryByRole("button", { name: "검색 해제" })).not.toBeInTheDocument();
});

it("opens a view's own search editor from the palette with the typed draft", async () => {
  const user = userEvent.setup();
  function SurfaceView() {
    const [open, setOpen] = useState(false);
    const [draft, setDraft] = useState("");
    return <ViewToolbar title="망가" chrome={{ searchSurface: {
      scope: "온라인 카탈로그", label: "온라인 만화 검색", query: "", onApply: vi.fn(),
      open: (text) => { setDraft(text); setOpen(true); },
      content: <SearchSurface label="온라인 만화 검색" scope="온라인 카탈로그" active={false} open={open} onOpen={() => setOpen(true)} onClose={() => setOpen(false)}>
        <input autoFocus aria-label="온라인 검색어" value={draft} onChange={(event) => setDraft(event.target.value)} />
      </SearchSurface>,
    } }} />;
  }
  localStorage.setItem(indexHiddenKey, JSON.stringify({ manga: false }));
  render(<BackNavigationProvider><WorkspaceChromeProvider scope="test">
    <WorkspaceNavigation {...baseProps} view={{ kind: "manga" }} onNavigate={vi.fn()} />
    <SurfaceView />
  </WorkspaceChromeProvider></BackNavigationProvider>);
  // The online catalog keeps its own trigger in the index head.
  expect(screen.getByRole("button", { name: "온라인 만화 검색" })).toBeInTheDocument();
  // Ctrl+Q goes straight to the catalog search; the rail button still opens the palette.
  await user.keyboard("{Control>}q{/Control}");
  expect(await screen.findByRole("dialog", { name: "온라인 카탈로그에서 검색" })).toBeInTheDocument();
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  await user.keyboard("{Escape}");
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "온라인 카탈로그에서 검색" })).not.toBeInTheDocument());
  await user.click(screen.getByRole("button", { name: "찾기" }));
  expect(screen.getAllByRole("option")[0]).toHaveTextContent("온라인 카탈로그 검색 열기");
  await user.type(screen.getByRole("combobox"), "태그");
  expect(screen.getAllByRole("option")[0]).toHaveTextContent("온라인 카탈로그에서 ‘태그’ 검색");
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("dialog", { name: "온라인 카탈로그에서 검색" })).toBeInTheDocument();
  expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
  await waitFor(() => expect(screen.getByRole("textbox", { name: "온라인 검색어" })).toHaveFocus());
  expect(screen.getByRole("textbox", { name: "온라인 검색어" })).toHaveValue("태그");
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

it("opens a group, its member and its own extras by qualified name", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  const places = {
    classifications: [
      { id: "game", kind: "root" as const, name: "게임", parentId: null, iconKey: null, colorKey: null },
      { id: "zzz", kind: "tag" as const, name: "젠레스", parentId: "game", iconKey: null, colorKey: null },
    ],
    albums: [],
    extras: [{ id: "etc", seriesClassificationId: "zzz", extrasGroupId: "aod" }],
    characters: [{ id: "miyabi", displayName: "미야비", seriesClassificationId: "zzz" }],
    characterGroups: [{ id: "aod", name: "AOD", seriesId: "zzz", targetIds: ["miyabi"] }],
  };
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={onNavigate} places={places} />);
  await user.click(screen.getByRole("button", { name: "찾기" }));
  await user.type(screen.getByRole("combobox"), "젠레스 미야비");
  await user.click(screen.getByRole("option", { name: "미야비 · 게임 › 젠레스 › AOD" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "classification", classificationId: "zzz", characterId: "miyabi" });
  await user.keyboard("{Control>}q{/Control}");
  await user.type(screen.getByRole("combobox"), "젠레스 AOD");
  await user.keyboard("{Enter}");
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "classification", classificationId: "zzz", characterGroupId: "aod" });
  await user.keyboard("{Control>}q{/Control}");
  await user.type(screen.getByRole("combobox"), "AOD 기타");
  await user.keyboard("{Enter}");
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "classification", classificationId: "zzz", characterId: "etc" });
});

it("limits each name group to five matches and lets it expand", async () => {
  const user = userEvent.setup();
  const classifications = Array.from({ length: 12 }, (_, index) => ({ id: `f${index}`, kind: "root" as const, name: `설정 폴더 ${index}`, parentId: null, iconKey: null, colorKey: null }));
  render(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} places={{ classifications, albums: [] }} />);
  await user.click(screen.getByRole("button", { name: "찾기" }));
  await user.type(screen.getByRole("combobox"), "설정");
  const options = screen.getAllByRole("option");
  // The best match sits alone in the heading-free top row, then the group shows five more.
  expect(options.slice(0, 6).every((option) => option.textContent?.startsWith("설정 폴더"))).toBe(true);
  expect(options[6]).toHaveTextContent("폴더·캐릭터 6개 더 보기");
  await user.click(options[6]);
  expect(screen.getAllByRole("option").filter(option => option.textContent?.startsWith("설정 폴더"))).toHaveLength(12);
});

it.each([
  { kind: "collections", typeFilter: "game", showcase: false },
  { kind: "collections", typeFilter: "movie", showcase: true },
  { kind: "collections", typeFilter: "manga", showcase: false, releaseProvider: "kakao" },
  { kind: "collections", typeFilter: "game", showcase: false, releaseCalendar: true },
] as const)("uses only the rail for the collection list destination %j", view => {
  const { rerender } = render(<WorkspaceNavigation {...baseProps} view={view} onNavigate={vi.fn()} />);
  expect(screen.getByRole("navigation", { name: "주요 영역" })).toBeInTheDocument();
  expect(screen.queryByRole("complementary", { name: "탐색 인덱스" })).not.toBeInTheDocument();
  expect(document.querySelector(".workspace-index")).toBeNull();
  expect(document.querySelector(".workspace-index-slot")).toHaveAttribute("data-state", "closed");
  expect(document.querySelector(".workspace-index-slot")).toHaveAttribute("inert");
  expect(screen.queryByRole("separator", { name: "사이드바 너비 조절" })).not.toBeInTheDocument();
  rerender(<WorkspaceNavigation {...baseProps} view={assetsView} onNavigate={vi.fn()} />);
  expect(screen.getByRole("complementary", { name: "탐색 인덱스" })).toBeInTheDocument();
  rerender(<WorkspaceNavigation {...baseProps} view={{ kind: "collection", collectionId: "m1" }} onNavigate={vi.fn()} />);
  expect(document.querySelector('[data-chrome-slot="details"]')).toBeInTheDocument();
});

it("opens the existing find surface from a toolbar search action and keeps asset counts quiet", async () => {
  function ToolbarSearch() {
    const chrome = useWorkspaceChrome();
    return <ViewToolbar title="전체" trailingAction={<button onClick={chrome?.openFind}>에셋 검색</button>} chrome={{}} />;
  }
  render(<WorkspaceChromeProvider scope="assets"><ChromeTarget name="header" />
    <WorkspaceNavigation view={{ kind: "classification", classificationId: null }} collectionType="game" width={208} onWidthChange={vi.fn()} onNavigate={vi.fn()} assetNavigation={null} reviewCount={0} trashCount={0} places={{ classifications: [], albums: [{ id: "one", name: "표지", parentId: null, iconKey: null, colorKey: null }], characters: [] }} />
    <ToolbarSearch />
  </WorkspaceChromeProvider>);
  const row = screen.getByRole("button", { name: "앨범 1개" });
  expect(row.querySelector(".asset-index__top-count")).toHaveTextContent("1");
  expect(screen.getByRole("button", { name: "전체" })).toHaveAttribute("aria-current", "page");
  await userEvent.click(screen.getByRole("button", { name: "에셋 검색" }));
  expect(screen.getByRole("dialog", { name: "찾기" })).toBeVisible();
});
