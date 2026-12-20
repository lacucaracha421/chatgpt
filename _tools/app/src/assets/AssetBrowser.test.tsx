import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState, type ReactNode, type ComponentProps } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import { ChromeSettingsDock, ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { WindowControls } from "../layout/WindowControls";
import type { AssetPage, AssetSort, AssetSummary, AssetView, ClassificationEntry, LibraryGateway } from "../library/types";
import * as characterApi from "../characters/api";
import { characterExtrasApi } from "../characters/extrasApi";
import { fixtureTarget } from "../characters/characterFixtures";
import type { CharacterHubApi } from "../characters/hubApi";
import { AssetBrowser, type AssetBrowserStatus, type AssetNavigationMemory } from "./AssetBrowser";
const classifications: ClassificationEntry[] = [];

it("shows only registered series and defaults to the container’s own images", async () => {
  const gateway = createGateway({ items: [asset(0)], nextCursor: null });
  const entries: ClassificationEntry[] = [
    { id: "container", kind: "root", name: "게임", parentId: null, iconKey: null, colorKey: null, isContainer: true, assetCount: 1, totalAssetCount: 4 },
    { id: "series-child", kind: "tag", name: "이환", parentId: "container", iconKey: null, colorKey: null },
    { id: "plain-child", kind: "tag", name: "일반 폴더", parentId: "container", iconKey: null, colorKey: null },
  ];
  renderBrowser(gateway, { view: { kind: "classification", classificationId: "container" }, classifications: entries,
    characterSeries: [{ classificationId: "series-child", heroAssetId: null, autoClassify: true }],
    folderShelfApi: { seriesFolders: vi.fn().mockResolvedValue([]) } });
  await screen.findByRole("option", { name: "asset-0.png" });
  expect(screen.getByRole("heading", { name: "시리즈 1" })).toBeVisible();
  expect(screen.getByRole("button", { name: "이환 시리즈 열기" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "일반 폴더 폴더 열기" })).not.toBeInTheDocument();
  expect(screen.getByRole("radio", { name: "이 폴더만 1" })).toHaveAttribute("aria-checked", "true");
  expect(screen.queryByText("정리 대기")).not.toBeInTheDocument();
});

afterEach(() => { vi.useRealTimers(); cleanup(); localStorage.clear(); });
beforeEach(() => Object.defineProperties(HTMLElement.prototype, {
  offsetWidth: { configurable: true, get: () => 900 },
  clientWidth: { configurable: true, get: () => 840 },
  offsetHeight: { configurable: true, get: () => 600 },
  clientHeight: { configurable: true, get: () => 600 },
}));

describe("AssetBrowser", () => {
  it("adds an unselected menu target to an album without creating a selection", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    vi.mocked(gateway.patchAssetAlbums).mockResolvedValue(undefined);
    renderBrowser(gateway, { albums: [{ id: "album-1", name: "Target album", parentId: null, colorKey: null, iconKey: null }] });
    fireEvent.contextMenu(await screen.findByRole("option", { name: "asset-1.png" }));
    const albumMenu = screen.getByRole("menuitem", { name: /앨범에 추가/ });
    act(() => albumMenu.focus());
    await user.keyboard("{ArrowRight}");
    await user.click(await screen.findByRole("menuitem", { name: "Target album" }));
    await waitFor(() => expect(gateway.patchAssetAlbums).toHaveBeenCalledExactlyOnceWith({ assetIds: ["asset-1"], addAlbumIds: ["album-1"], removeAlbumIds: [] }));
    expect(screen.queryAllByRole("option", { selected: true })).toHaveLength(0);
    expect(screen.queryByRole("toolbar", { name: "선택 작업" })).not.toBeInTheDocument();
  });

  it("shows a bounded return snapshot inert until the current request validates it", async () => {
    const memory: AssetNavigationMemory = new Map();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    const first = renderBrowser(gateway, { navigationMemory: memory });
    await screen.findByRole("option", { name: "asset-0.png" });
    await waitFor(() => expect(memory.size).toBe(1));
    first.unmount();
    let finish!: (page: AssetPage) => void;
    vi.mocked(gateway.listAssets).mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
    const { container } = renderBrowser(gateway, { navigationMemory: memory });
    expect(screen.getByRole("option", { name: "asset-0.png" })).toBeInTheDocument();
    expect(container.querySelector(".asset-browser__results")).toHaveAttribute("inert");
    await act(async () => finish({ items: [asset(1)], nextCursor: null }));
    expect(screen.queryByRole("option", { name: "asset-0.png" })).not.toBeInTheDocument();
    expect(screen.getByRole("option", { name: "asset-1.png" })).toBeInTheDocument();
    expect(container.querySelector(".asset-browser__results")).not.toHaveAttribute("inert");
  });

  it("applies duration bounds, clears them for images and resets the active chip", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    function DurationBrowser() {
      const [durationFilter, setDurationFilter] = useState<import("../shared/assetDurationFilter").AssetDurationFilter>("all");
      return <LibraryProvider gateway={gateway}>{withWorkspaceChrome(<AssetBrowser
        view={{ kind: "classification", classificationId: null }} classifications={[]} sort="newest"
        durationFilter={durationFilter} onDurationFilterChange={setDurationFilter}
        metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()}
        refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()}
      />)}</LibraryProvider>;
    }
    render(<DurationBrowser />);
    await screen.findByRole("option", { name: "asset-0.png" });
    await user.click(screen.getByRole("button", { name: "보기" }));
    await user.click(screen.getByRole("radio", { name: "~1분" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(expect.objectContaining({ durationMsMin: 30_000, durationMsMax: 60_000, after: null })));
    await user.keyboard("{Escape}");
    await user.click(within(screen.getByRole("radiogroup", { name: "종류" })).getByRole("radio", { name: "이미지" }));
    await waitFor(() => {
      const query = vi.mocked(gateway.listAssets).mock.lastCall![0];
      expect(query.mediaKind).toBe("images");
      expect(query.durationMsMin).toBeUndefined();
      expect(query.durationMsMax).toBeUndefined();
    });
    await user.click(screen.getByRole("button", { name: "보기" }));
    expect(screen.queryByRole("radiogroup", { name: "길이" })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    await user.click(within(screen.getByRole("radiogroup", { name: "종류" })).getByRole("radio", { name: "영상" }));
    await user.click(screen.getByRole("button", { name: "보기" }));
    expect(within(screen.getByRole("radiogroup", { name: "길이" })).getByRole("radio", { name: "전체" })).toHaveAttribute("aria-checked", "true");
    await user.click(screen.getByRole("radio", { name: "5분+" }));
    await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "필터 초기화" }));
    await waitFor(() => {
      const query = vi.mocked(gateway.listAssets).mock.lastCall![0];
      expect(query.mediaKind).toBe("videos");
      expect(query.durationMsMin).toBeUndefined();
    });
  });

  it("supports Ctrl, Shift, Ctrl+A, Escape, and roving arrow focus over loaded assets", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1), asset(2)], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    const second = screen.getByRole("option", { name: "asset-1.png" });
    const third = screen.getByRole("option", { name: "asset-2.png" });

    fireEvent.click(first, { ctrlKey: true });
    await user.keyboard("{Control>}");
    await user.click(third);
    await user.keyboard("{/Control}");
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(third).toHaveAttribute("aria-selected", "true");

    fireEvent.click(second, { shiftKey: true });
    expect([first, second, third].map((tile) => tile.getAttribute("aria-selected"))).toEqual(["false", "true", "true"]);
    second.focus();
    await user.keyboard("{Control>}a{/Control}");
    expect([first, second, third].map((tile) => tile.getAttribute("aria-selected"))).toEqual(["true", "true", "true"]);
    await user.keyboard("{Escape}");
    expect([first, second, third].map((tile) => tile.getAttribute("aria-selected"))).toEqual(["false", "false", "false"]);

    first.focus();
    await user.keyboard("{ArrowRight}");
    expect(second).toHaveFocus();
  });

  it("retains assets and offers a retry when the next page fails", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: Array.from({ length: 50 }, (_, index) => asset(index)), nextCursor: { token: "next" } })
      .mockRejectedValueOnce(new Error("next page failed"));

    render(
      <LibraryProvider gateway={gateway}>
        <AssetBrowser galleryLayout="justified"
          view={{ kind: "classification", classificationId: null }}
          classifications={classifications}
          sort="newest"
          metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()}
          refreshVersion={0}
          onSortChange={vi.fn()}
          onMetadataVisibleChange={vi.fn()}
          onStatusChange={vi.fn()}
        />
      </LibraryProvider>,
    );

    expect(await screen.findByRole("img", { name: "asset-0.png" })).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "다시 시도" })).toBeInTheDocument();
  });

  it("keeps the last valid gallery visible while the first page refreshes", async () => {
    let resolveRefresh!: (page: AssetPage) => void;
    const refresh = new Promise<AssetPage>((resolve) => { resolveRefresh = resolve; });
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: [{ ...asset(0), title: "Before" }], nextCursor: null })
      .mockReturnValueOnce(refresh);
    const { rerender } = renderBrowser(gateway);
    expect(await screen.findByRole("option", { name: "Before" })).toBeVisible();

    rerender(browserElement(gateway, { refreshVersion: 1 }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));

    expect(screen.getByRole("option", { name: "Before" })).toBeVisible();
    expect(screen.queryByRole("status", { name: "자산을 불러오는 중" })).not.toBeInTheDocument();

    await act(async () => resolveRefresh({ items: [{ ...asset(1), title: "After" }], nextCursor: null }));
    expect(await screen.findByRole("option", { name: "After" })).toBeVisible();
  });

  it("restores a previous scroll position when returning to a classification", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockResolvedValue({ items: Array.from({ length: 30 }, (_, index) => ({ ...asset(index), title: `Item-${index}` })), nextCursor: null });
    const { container, rerender } = renderBrowser(gateway, { view: { kind: "classification", classificationId: "classification-a" } });
    expect(await screen.findByRole("option", { name: "Item-0" })).toBeVisible();
    const scrollA = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollA.scrollTop = 900;

    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "classification-b" } }));
    expect(await screen.findByRole("option", { name: "Item-0" })).toBeVisible();
    expect((container.querySelector(".asset-gallery__scroll") as HTMLElement).scrollTop).toBe(0);

    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "classification-a" } }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(3));
    expect((container.querySelector(".asset-gallery__scroll") as HTMLElement).scrollTop).toBe(900);
  });
  it("ignores a stale next-page response that resolves after a scope switch", async () => {
    let resolveANext!: (page: AssetPage) => void;
    const aNext = new Promise<AssetPage>((resolve) => { resolveANext = resolve; });
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: Array.from({ length: 100 }, (_, index) => ({ ...asset(index), title: `A-${index}` })), nextCursor: { token: "a-cursor" } })
      .mockReturnValueOnce(aNext)
      .mockResolvedValueOnce({ items: Array.from({ length: 5 }, (_, index) => ({ ...asset(index + 100), title: `B-${index}` })), nextCursor: null });
    const { container, rerender } = renderBrowser(gateway);
    expect(await screen.findByRole("option", { name: "A-0" })).toBeVisible();
    const scrollElement = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollElement.scrollTop = 4000;
    fireEvent.scroll(scrollElement);
    await act(async () => { await Promise.resolve(); });
    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "classification-b" } }));
    expect(await screen.findByRole("option", { name: "B-0" })).toBeVisible();
    expect(screen.queryByRole("option", { name: "A-0" })).not.toBeInTheDocument();

    await act(async () => resolveANext({ items: Array.from({ length: 50 }, (_, index) => ({ ...asset(index + 200), title: `A-next-${index}` })), nextCursor: null }));
    await act(async () => { await aNext; });
    expect(screen.queryByRole("option", { name: "A-next-0" })).not.toBeInTheDocument();
    expect(screen.getByRole("option", { name: "B-0" })).toBeInTheDocument();
    expect(gateway.listAssets).toHaveBeenCalledTimes(3);
  });

  it("preserves selection and detail through refresh when the asset remains", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: [{ ...asset(0), title: "Before" }], nextCursor: null })
      .mockResolvedValueOnce({ items: [{ ...asset(0), title: "After" }], nextCursor: null });
    const { container, rerender } = renderBrowser(gateway);
    const tile = await screen.findByRole("option", { name: "Before" });
    fireEvent.click(tile, { ctrlKey: true });
    fireEvent.keyDown(tile, { key: "Enter" });
    expect(screen.getByRole("dialog")).toBeInTheDocument();

    rerender(browserElement(gateway, { refreshVersion: 1 }));

    await waitFor(() => expect(container.querySelector('[data-asset-id="asset-0"]')).toHaveAttribute("aria-selected", "true"));
    expect(container.querySelector('[data-asset-id="asset-0"]')).toHaveAccessibleName("After");
    expect(screen.getByRole("dialog")).toHaveAccessibleName("After");
  });

  it("opens the viewer from Enter, navigates loaded assets, and restores tile focus", async () => {
    const user = userEvent.setup(); const gateway = createGateway({ items: [{ ...asset(0), title: "첫 자산" }, { ...asset(1), title: "둘째 자산" }], nextCursor: null });
    renderBrowser(gateway);
    const tile = await screen.findByRole("option", { name: "첫 자산" });
    expect(screen.getByRole("img", { name: "첫 자산" })).toHaveAttribute("src", "http://lakomics.localhost/thumbnail/asset-0");
    tile.focus();
    await user.keyboard("{Enter}");
    const dialog = screen.getByRole("dialog", { name: "첫 자산" });
    expect(within(dialog).getByRole("img", { name: "첫 자산" })).toHaveAttribute("src", "http://lakomics.localhost/asset/asset-0");
    fireEvent.keyDown(dialog, { key: "ArrowRight" });
    expect(screen.getByRole("dialog", { name: "둘째 자산" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "감상 화면 닫기" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(tile).toHaveFocus();
  });

  it("keeps the selected page summary in sync after metadata editing", async () => {
    const user = userEvent.setup();
    const original = asset(0);
    const updated = { ...original, creatorName: "Updated Artist" };
    const gateway = createGateway({ items: [original], nextCursor: null });
    vi.mocked(gateway.updateAssetMetadata).mockResolvedValue(updated);
    renderBrowser(gateway);

    await user.click(await screen.findByRole("option", { name: original.originalName }));
    await user.keyboard("i");
    await user.click(screen.getByRole("button", { name: "출처 정보 편집" }));
    await user.type(screen.getByLabelText("제작자 이름"), "Updated Artist");
    await user.click(screen.getByRole("button", { name: "저장" }));

    expect(await screen.findByText("Updated Artist")).toBeVisible();
  });

  it("moves the selected asset to trash and refreshes the gallery", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [{ ...asset(0), title: "Delete me" }], nextCursor: null });
    renderBrowser(gateway);

    fireEvent.click(await screen.findByRole("option", { name: "Delete me" }), { ctrlKey: true });
    await user.click(await selectionAction("휴지통으로"));

    expect(gateway.trashAssets).toHaveBeenCalledWith(["asset-0"]);
    expect(screen.getByText("1개 자산을 휴지통으로 이동했습니다.")).toBeVisible();
  });

  it("notifies membership changes after moving assets to trash", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    const onMembershipChanged = vi.fn();
    render(
      <LibraryProvider gateway={gateway}>
        <AssetBrowser galleryLayout="justified" view={{ kind: "classification", classificationId: null }} classifications={[]} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} onMembershipChanged={onMembershipChanged} />
      </LibraryProvider>,
    );

    fireEvent.click(await screen.findByRole("option", { name: "asset-0.png" }), { ctrlKey: true });
    await user.click(await selectionAction("휴지통으로"));

    expect(onMembershipChanged).toHaveBeenCalledOnce();
  });

  it("expires the trash undo action with its toast", async () => {
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    vi.mocked(gateway.setAssetFavorite).mockRejectedValue(new Error("favorite failed"));
    renderBrowser(gateway);
    const tile = await screen.findByRole("option", { name: "asset-0.png" });
    fireEvent.click(tile, { ctrlKey: true });
    vi.useFakeTimers();

    fireEvent.click(await selectionAction("휴지통으로"));
    await act(async () => { await Promise.resolve(); });
    expect(screen.getByRole("button", { name: "되돌리기" })).toBeVisible();
    act(() => vi.advanceTimersByTime(5_000));
    fireEvent.doubleClick(screen.getByRole("option", { name: "asset-0.png" }));
    fireEvent.click(screen.getByRole("button", { name: "좋아요" }));
    await act(async () => { await Promise.resolve(); });

    expect(gateway.setAssetFavorite).toHaveBeenCalledWith("asset-0", true);
    expect(gateway.setAssetsFavorite).not.toHaveBeenCalled();
    expect(screen.getByText("favorite failed")).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "감상 화면 닫기" }));
    expect(screen.queryByRole("button", { name: "되돌리기" })).not.toBeInTheDocument();
  });

  it("keeps multi-selection for context actions and targets an unselected tile on right click", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1), asset(2)], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    fireEvent.click(first, { ctrlKey: true });
    fireEvent.click(screen.getByRole("option", { name: "asset-1.png" }), { ctrlKey: true });
    fireEvent.contextMenu(first, { clientX: 200, clientY: 180 });
    expect(screen.getByRole("menuitem", { name: "2개 선택" })).toBeInTheDocument();
    for (const name of ["FAULT", "작가 지정", "좋아요 켜기", "좋아요 끄기", "폴더로 이동", "불러온 이미지 선택", "선택 해제"]) {
      expect(screen.queryByRole("menuitem", { name })).not.toBeInTheDocument();
    }
    expect(screen.getByRole("menuitem", { name: "정보 열기" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    fireEvent.contextMenu(screen.getByRole("option", { name: "asset-2.png" }));
    expect(screen.getByRole("menuitem", { name: "1개" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "asset-2.png" })).toHaveAttribute("aria-selected", "false");
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("toolbar", { name: "선택 작업" })).toHaveTextContent("2개 선택");
    await user.click(screen.getByRole("menuitem", { name: "휴지통으로" }));
    expect(gateway.trashAssets).toHaveBeenCalledExactlyOnceWith(["asset-2"]);
    expect(first).toHaveAttribute("aria-selected", "true");
  });

  it("runs keyboard selection, trash, and undo actions", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    render(
      <LibraryProvider gateway={gateway}>
        <AssetBrowser galleryLayout="justified" view={{ kind: "classification", classificationId: null }} classifications={[]} albums={[]} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} />
      </LibraryProvider>,
    );
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    first.focus();
    await user.keyboard("{Control>}a{/Control}");
    const selectionBar = screen.getByRole("toolbar", { name: "선택 작업" });
    expect(selectionBar).toHaveTextContent("2개 선택");

    await user.click(await selectionAction("휴지통으로"));
    expect(gateway.trashAssets).toHaveBeenCalledWith(["asset-0", "asset-1"]);
    await user.click(await screen.findByRole("button", { name: "되돌리기" }));
    expect(gateway.restoreAssets).toHaveBeenCalledWith(["asset-0", "asset-1"]);
  });

  it("keeps the selected asset when moving it to trash fails", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [{ ...asset(0), title: "Keep me" }], nextCursor: null });
    vi.mocked(gateway.trashAssets).mockRejectedValue(new Error("trash failed"));
    renderBrowser(gateway);

    fireEvent.click(await screen.findByRole("option", { name: "Keep me" }), { ctrlKey: true });
    await user.click(await selectionAction("휴지통으로"));

    expect(await screen.findByText("trash failed")).toBeVisible();
    expect(await selectionAction("휴지통으로")).toBeVisible();
  });

  it("disables trash while pending and preserves a newer selection", async () => {
    let resolveTrash!: () => void;
    const pendingTrash = new Promise<void>((resolve) => { resolveTrash = resolve; });
    const user = userEvent.setup();
    const gateway = createGateway({ items: [{ ...asset(0), title: "First" }, { ...asset(1), title: "Second" }], nextCursor: null });
    vi.mocked(gateway.trashAssets).mockReturnValue(pendingTrash);
    renderBrowser(gateway);

    fireEvent.click(await screen.findByRole("option", { name: "First" }), { ctrlKey: true });
    await user.click(await selectionAction("휴지통으로"));
    expect(await selectionAction("휴지통으로")).toBeDisabled();
    await user.keyboard("{Escape}");
    fireEvent.click(screen.getByRole("option", { name: "Second" }), { ctrlKey: true });
    await act(async () => { resolveTrash(); await pendingTrash; });

    expect(await screen.findByRole("option", { name: "Second" })).toHaveAttribute("aria-selected", "true");
    expect(await selectionAction("휴지통으로")).not.toBeDisabled();
  });

  it("excludes selected assets only from the active album without trashing originals", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    vi.mocked(gateway.patchAssetAlbums).mockResolvedValue(undefined);
    renderBrowser(gateway, { view: { kind: "album", albumId: "album-1" } });
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    fireEvent.click(first, { ctrlKey: true });
    first.focus();
    await user.keyboard("{Control>}a{/Control}");
    const previousQueries = vi.mocked(gateway.listAssets).mock.calls.length;
    await user.click(await selectionAction("이 앨범에서 빼기"));
    await waitFor(() => expect(gateway.patchAssetAlbums).toHaveBeenCalledWith({
      assetIds: ["asset-0", "asset-1"], addAlbumIds: [], removeAlbumIds: ["album-1"],
    }));
    expect(gateway.trashAssets).not.toHaveBeenCalled();
    await waitFor(() => expect(vi.mocked(gateway.listAssets).mock.calls.length).toBeGreaterThan(previousQueries));
  });

  it("removes the selection from the active collection and refreshes the gallery", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    const onCollectionsChanged = vi.fn();
    render(<LibraryProvider gateway={gateway}><AssetBrowser galleryLayout="justified" view={{ kind: "collection", collectionId: "collection-1" }} classifications={classifications} collections={[{ id: "collection-1", name: "엘든 링", description: null, type: "game", coverAssetId: null, selectedWorkArtworkId: null, selectedHeroArtworkId: null, selectedBackdropArtworkId: null, assetCount: 2, unreadReleaseCount: 0, year: null, originalTitle: null, runtimeMinutes: null, author: null, developer: null, publisher: null, platforms: null, productionCompany: null, releaseDate: null, director: null, externalScore: null, myScore: null, genres: null, overview: null, showcase: false, showcaseOrder: null, createdAt: "2026-08-10T00:00:00Z", updatedAt: "2026-08-10T00:00:00Z" }]} onCollectionsChanged={onCollectionsChanged} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} /></LibraryProvider>);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    first.focus();
    await user.keyboard("{Control>}a{/Control}");

    await user.click(await selectionAction("이 컬렉션에서 빼기"));

    expect(gateway.patchAssetCollections).toHaveBeenCalledWith({ assetIds: ["asset-0", "asset-1"], addCollectionIds: [], removeCollectionIds: ["collection-1"] });
    expect(onCollectionsChanged).not.toHaveBeenCalled();
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
  });

});

it("clears a trashed requested asset so gallery tiles open the viewer again", async () => {
  const user = userEvent.setup();
  const gateway = createGateway({ items: [asset(0)], nextCursor: null });
  const onRequestedAssetHandled = vi.fn();
  function Host() {
    const [requested, setRequested] = useState<AssetSummary | null>(asset(99));
    return <LibraryProvider gateway={gateway}>
      <AssetBrowser galleryLayout="justified"
        view={{ kind: "classification", classificationId: null }}
        classifications={[]} sort="newest"
        metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()}
        refreshVersion={0}
        requestedAsset={requested}
        onRequestedAssetHandled={() => { onRequestedAssetHandled(); setRequested(null); }}
        onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()}
      />
    </LibraryProvider>;
  }
  render(<Host />);

  const viewer = await screen.findByRole("dialog", { name: "asset-99.png" });
  await screen.findByRole("option", { name: "asset-0.png", hidden: true });
  await user.click(within(viewer).getByRole("button", { name: "휴지통으로" }));

  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  expect(gateway.trashAssets).toHaveBeenCalledWith(["asset-99"]);
  expect(onRequestedAssetHandled).toHaveBeenCalledOnce();
  await user.dblClick(screen.getByRole("option", { name: "asset-0.png" }));
  expect(await screen.findByRole("dialog", { name: "asset-0.png" })).toBeVisible();
});

function renderBrowser(gateway: LibraryGateway, options: BrowserOptions = {}) {
  return render(browserElement(gateway, options));
}

function withWorkspaceChrome(child: ReactNode) {
  return (
    <WorkspaceChromeProvider scope="asset-test">
      <aside aria-label="자산 인덱스">
        <ChromeTarget name="actions" />
        <ChromeTarget name="search" />
        <ChromeTarget name="navigation" />
        <ChromeSettingsDock />
      </aside>
      <div data-testid="shared-titlebar"><ChromeTarget name="header" /><WindowControls /></div>
      {child}
    </WorkspaceChromeProvider>
  );
}

type BrowserOptions = Pick<ComponentProps<typeof AssetBrowser>, "albums" | "characterSeries" | "characterExtras" | "characterTargets" | "characterGroups" | "onCharactersChanged" | "classificationOrderIds" | "onReorderFolders"> & { navigationMemory?: AssetNavigationMemory; view?: AssetView; sort?: AssetSort; refreshVersion?: number; status?: (status: AssetBrowserStatus) => void; classifications?: ClassificationEntry[]; folderShelfApi?: Pick<CharacterHubApi, "seriesFolders"> };
function browserElement(gateway: LibraryGateway, { navigationMemory, view = { kind: "classification", classificationId: null }, sort = "newest", refreshVersion = 0, status = vi.fn(), classifications: viewClassifications = classifications, folderShelfApi, ...characterProps }: BrowserOptions = {}) {
  return <LibraryProvider gateway={gateway}>{withWorkspaceChrome(<AssetBrowser {...characterProps} navigationMemory={navigationMemory} galleryLayout="justified" view={view} classifications={viewClassifications} folderShelfApi={folderShelfApi} sort={sort} metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={refreshVersion} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={status} />)}</LibraryProvider>;
}

function asset(index: number) {
  return {
    id: `asset-${index}`,
    title: null,
    originalName: `asset-${index}.png`,
    byteSize: 1,
    width: 200,
    height: 200,
    collectedAt: "2026-07-30T00:00:00Z",
    favorite: false,
    sourceUrl: null,
    sourcePublishedAt: null,
    creatorName: null,
    creatorHandle: null,
    creatorUrl: null,
    importSource: null,
    importBatchId: null,
    originalModifiedAt: null,
    media: { kind: "image" as const },
  };
}

function createGateway(page: AssetPage = { items: [], nextCursor: null }): LibraryGateway {
  return {
    resetJapaneseCatalogCheckpoint: vi.fn(),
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
    openLibrary: vi.fn(), importVckCatalog: vi.fn(), getOnlineCatalogStatus: vi.fn(), getCatalogVisibilityPolicy: vi.fn().mockResolvedValue({ hiddenCategories: [], blockedTags: [] }), setCatalogCategoryHidden: vi.fn(), setCatalogTagBlocked: vi.fn(), searchCatalogGroups: vi.fn(), getCatalogGroupEditions: vi.fn(), setCatalogGroupRepresentative: vi.fn(), listCatalogReview: vi.fn(), generateCatalogReview: vi.fn(), decideCatalogReview: vi.fn(), searchOnlineCatalog: vi.fn(), suggestOnlineCatalog: vi.fn(), updateOnlineCatalog: vi.fn(), setOnlineCatalogUpdateSettings: vi.fn(), runDueOnlineCatalogUpdate: vi.fn(), getCloudCaptureSettings: vi.fn().mockResolvedValue({ enabled: false, apiBaseUrl: null, tokenConfigured: false }), setCloudCaptureSettings: vi.fn(), setCloudApiToken: vi.fn(), deleteCloudApiToken: vi.fn(), testCloudCaptureConnection: vi.fn().mockResolvedValue({ pendingCount: 0 }), runDueCloudCaptureSync: vi.fn().mockResolvedValue({ attempted: 0, acknowledged: 0, failed: 0, reviewPending: 0, added: 0, videoAdded: 0, classificationChanged: 0 }), cloudBackfillPreflight: vi.fn(), cloudBackfillSeed: vi.fn(), cloudBackfillRunCycle: vi.fn(), cloudBackfillProgress: vi.fn(), cloudBackfillRetryFailed: vi.fn(), getOnlineCatalogWorkDetail: vi.fn(), setOnlineCatalogBookmark: vi.fn(), resolveOnlineCatalogWork: vi.fn(), getRemoteReadingProgress: vi.fn(), saveRemoteReadingProgress: vi.fn(), clearRemoteMangaCache: vi.fn(), getExtensionConnection: vi.fn(), listClassifications: vi.fn(),
    listAlbums: vi.fn().mockResolvedValue([]), createAlbum: vi.fn(), renameAlbum: vi.fn(), moveAlbum: vi.fn(), updateAlbumAppearance: vi.fn(), deleteAlbum: vi.fn(),
    createClassification: vi.fn(), renameClassification: vi.fn(), moveClassification: vi.fn(), updateClassificationAppearance: vi.fn(),
    deleteClassification: vi.fn(), listAssets: vi.fn().mockResolvedValue(page), listAssetDateBuckets: vi.fn().mockResolvedValue([]),
    listSourceGroupAssets: vi.fn().mockResolvedValue([]),
    listAssetCreators: vi.fn().mockResolvedValue([]),
    getRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    prepareRevisitColorBundle: vi.fn().mockResolvedValue(null),
    reshuffleRevisitBundle: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    reshuffleRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    recordAssetOpened: vi.fn().mockResolvedValue(undefined),
    recordAssetsExposed: vi.fn().mockResolvedValue(undefined),
    setRevisitPreference: vi.fn().mockResolvedValue(undefined),
    indexMissingSimilarityHashes: vi.fn(), listSimilarityReviews: vi.fn(), decideSimilarityReview: vi.fn(), getAsset: vi.fn(), updateAssetMetadata: vi.fn(),
    trashAssets: vi.fn().mockResolvedValue(undefined), restoreAsset: vi.fn(), restoreAssets: vi.fn().mockResolvedValue(undefined), listTrash: vi.fn(), emptyTrash: vi.fn(),
    getTrashPolicy: vi.fn(), setTrashPolicy: vi.fn(),
    ensureDailyBackup: vi.fn(), listMetadataBackups: vi.fn(),
    restoreMetadataBackup: vi.fn(), purgeExpiredTrash: vi.fn(),
    setAssetFavorite: vi.fn(), setAssetsFavorite: vi.fn().mockResolvedValue(undefined),
    getAssetClassifications: vi.fn().mockResolvedValue([]), setAssetClassification: vi.fn(), patchAssetAlbums: vi.fn(), getAssetAlbums: vi.fn().mockResolvedValue([]), ingestMedia: vi.fn(),
    listCollections: vi.fn().mockResolvedValue([]), searchMangaDex: vi.fn(), previewMangaDex: vi.fn(), applyMangaDex: vi.fn(), refreshMangaDex: vi.fn(), getMangaDexConnection: vi.fn().mockResolvedValue(null), createCollection: vi.fn(), updateCollection: vi.fn(), deleteCollection: vi.fn(), setCollectionCover: vi.fn(), setCollectionShowcase: vi.fn(), getAssetCollections: vi.fn().mockResolvedValue([]), patchAssetCollections: vi.fn(),
    getMangaRoot: vi.fn().mockResolvedValue(null), setMangaRoot: vi.fn().mockResolvedValue(undefined), scanManga: vi.fn().mockResolvedValue(0), listMangaSeries: vi.fn().mockResolvedValue([]),
    preparePendingVideos: vi.fn(), retryVideoPreparation: vi.fn(), inspectBookImport: vi.fn(), importBookCollections: vi.fn(), getCollectionSourceRoot: vi.fn(), setCollectionSourceRoot: vi.fn(), importCollectionArtworks: vi.fn().mockResolvedValue(0),
  listCollectionWorkArtworks: vi.fn().mockResolvedValue([]), listCollectionCovers: vi.fn(), listCollectionVolumes: vi.fn(), syncMangaDexVolumeCovers: vi.fn(), inspectLegacyPackageMigration: vi.fn(), executeLegacyPackageMigration: vi.fn(), getKakaoCredentialStatus: vi.fn(), setKakaoApiKey: vi.fn(), deleteKakaoApiKey: vi.fn(), searchKakao: vi.fn(), applyKakao: vi.fn(), refreshKakao: vi.fn(), getBookConnection: vi.fn(), getReleaseWatchStatus: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), setReleaseWatchEnabled: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), takeUnreadReleaseChanges: vi.fn().mockResolvedValue([]), listUnreadReleaseChanges: vi.fn().mockResolvedValue([]), runDueReleaseWatch: vi.fn().mockResolvedValue({ checked: 0, changedCollections: 0, skipped: 0, stopReason: null }),
  };
}

async function selectionAction(name: string) {
  if (!screen.queryByRole("menu")) {
    await act(async () => { fireEvent.contextMenu(screen.getAllByRole("option", { selected: true }).find((element) => element.hasAttribute("data-asset-id"))!); });
  }
  return screen.getByRole("menuitem", { name });
}

describe("내용 검색 result state", () => {
  const rankedView: AssetView = { kind: "description_search", query: "눈 내리는 겨울" };
  function describedGateway(search: LibraryGateway["searchByDescription"]) {
    const gateway = createGateway({ items: [asset(9)], nextCursor: null });
    gateway.searchByDescription = search;
    // The summary read does not keep the requested order.
    gateway.refreshAssets = vi.fn(async (_query, ids: string[]) => [asset(0), asset(1), asset(2)].filter(item => ids.includes(item.id)));
    return gateway;
  }
  function renderRanked(gateway: LibraryGateway, onExit = vi.fn(), view: AssetView = rankedView, onViewChange = vi.fn()) {
    const element = (next: AssetView) => <LibraryProvider gateway={gateway}>{withWorkspaceChrome(<AssetBrowser galleryLayout="justified" view={next} onViewChange={onViewChange} classifications={classifications} sort="favorites" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} onExitDescriptionSearch={onExit} />)}</LibraryProvider>;
    const result = render(element(view));
    return { ...result, rerenderView: (next: AssetView) => result.rerender(element(next)) };
  }
  const tileNames = () => screen.getAllByRole("option").filter(option => option.hasAttribute("data-asset-id")).map(option => option.getAttribute("aria-label") ?? option.textContent);

  it("keeps the previous results painted and inert while the next query loads", async () => {
    let finish!: (value: { route: "cosine"; assetIds: string[]; precise: boolean }) => void;
    const search = vi.fn().mockResolvedValueOnce({ route: "cosine", assetIds: ["asset-0"], precise: true })
      .mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
    const { container, rerenderView } = renderRanked(describedGateway(search));
    await screen.findByRole("option", { name: "asset-0.png" });
    rerenderView({ kind: "description_search", query: "비 오는 거리" });
    expect(screen.getByRole("option", { name: "asset-0.png" })).toBeInTheDocument();
    expect(container.querySelector(".asset-browser__results")).toHaveAttribute("inert");
    await act(async () => finish({ route: "cosine", assetIds: ["asset-2"], precise: true }));
    expect(tileNames()).toEqual(["asset-2.png"]);
  });

});

describe("plain-folder character picker", () => {
  afterEach(() => vi.restoreAllMocks());
  const folder = (id: string, parentId: string | null, name = id): ClassificationEntry => ({ id, parentId, name, kind: parentId ? "tag" : "root", iconKey: null, colorKey: null });
  const folders = [folder("root", null), folder("outer", "root"), folder("series", "outer", "기타 만화"), folder("plain", "series", "야니네코"), folder("outside", "root"), folder("other", "root")];
  const groupExtras = { ...fixtureTarget("group-extras", "야니네코 기타"), role: "extras" as const, extrasGroupId: "group", references: [] };
  const seriesExtras = { ...groupExtras, id: "series-extras", extrasGroupId: null };
  const otherTarget = { ...fixtureTarget("other-character", "다른 캐릭터"), seriesClassificationId: "other" };
  const characterProps = {
    characterSeries: ["outer", "series", "other"].map(classificationId => ({ classificationId, heroAssetId: null, autoClassify: true })),
    characterTargets: [fixtureTarget(), otherTarget],
    characterExtras: [groupExtras, seriesExtras, { ...groupExtras, id: "other-extras", seriesClassificationId: "other" }],
    characterGroups: [{ id: "group", name: "야니네코", seriesId: "series", revision: 1, targetIds: [], extrasTargetId: groupExtras.id }],
  };

  it("moves just the selected asset to the chosen folder without dragging", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    renderBrowser(gateway, { classifications: folders, view: { kind: "classification", classificationId: "plain" } });
    fireEvent.click(await screen.findByRole("option", { name: "asset-0.png" }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "폴더 이동" }));
    await user.selectOptions(screen.getByRole("combobox", { name: "옮길 폴더" }), "other");
    await user.click(screen.getByRole("button", { name: "옮기기" }));
    expect(gateway.setAssetClassification).toHaveBeenCalledWith({ assetIds: [asset(0).id], classificationId: "other" });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "폴더 이동" })).toBeNull());
  });

  async function openPicker(source: "selection" | "keyboard") {
    const tile = await screen.findByRole("option", { name: "asset-0.png" });
    if (source === "selection") {
      fireEvent.click(tile, { ctrlKey: true });
      fireEvent.click(screen.getByRole("button", { name: "캐릭터 지정" }));
    } else {
      fireEvent.click(tile);
      fireEvent.keyDown(tile, { key: "c" });
    }
    const results = await screen.findByRole("listbox", { name: "캐릭터에 넣기" });
    expect(screen.getByRole("searchbox", { name: "캐릭터 찾기" })).toHaveAttribute("aria-controls", results.id);
    return results;
  }

  it.each(["selection", "keyboard"] as const)("scopes the %s picker to the nearest series and assigns the extras-only group's 기타", async source => {
    vi.spyOn(characterApi, "characterAssignSuggestions").mockResolvedValue([]);
    const move = vi.spyOn(characterApi, "moveAssetsToCharacters").mockResolvedValue(1);
    const ensure = vi.spyOn(characterExtrasApi, "ensure");
    const changed = vi.fn();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    renderBrowser(gateway, { ...characterProps, classifications: folders, view: { kind: "classification", classificationId: "plain" }, onCharactersChanged: changed });
    const picker = await openPicker(source);
    expect(screen.getByRole("button", { name: "기타 만화 범위 빼기" })).toBeVisible();
    expect(within(picker).queryByRole("option", { name: /다른 캐릭터/ })).not.toBeInTheDocument();
    expect(within(picker).getAllByRole("option", { name: /^기타 · (그룹|시리즈) ·/ })).toHaveLength(2);
    const group = within(picker).getByRole("group", { name: "야니네코" });
    fireEvent.click(within(group).getByRole("option", { name: /^기타 · (그룹|시리즈) ·/ }));
    await waitFor(() => expect(move).toHaveBeenCalledExactlyOnceWith([{ targetId: groupExtras.id, expectedFingerprint: groupExtras.fingerprint }], ["asset-0"]));
    expect(ensure).not.toHaveBeenCalled();
    await waitFor(() => expect(changed).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
  });

});
