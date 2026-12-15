import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode, useState, type ReactNode, type ComponentProps } from "react";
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
import { planFolderPrefetch } from "../app/folderPrefetchPlan";
import { resetFolderPrefetch } from "./folderPrefetch";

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
  it.each(["pointer", "ContextMenu", "Shift+F10"])("opens a single target without selecting it via %s", async trigger => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
    const gateway = createGateway({ items: [{ ...asset(0), sourceUrl: "https://example.com/target" }, asset(1)], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    if (trigger === "pointer") await user.pointer({ target: first, keys: "[MouseRight]" });
    else {
      act(() => first.focus());
      fireEvent.keyDown(first, { key: trigger === "ContextMenu" ? "ContextMenu" : "F10", shiftKey: trigger === "Shift+F10" });
    }
    expect(screen.getByRole("menuitem", { name: "1개" })).toBeVisible();
    expect(screen.queryAllByRole("option", { selected: true })).toHaveLength(0);
    expect(screen.queryByRole("toolbar", { name: "선택 작업" })).not.toBeInTheDocument();
    if (trigger === "pointer") expect(first).toHaveAttribute("data-focused", "true");
    await user.click(screen.getByRole("menuitem", { name: "출처 복사" }));
    expect(writeText).toHaveBeenCalledExactlyOnceWith("https://example.com/target");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(screen.queryByRole("toolbar", { name: "선택 작업" })).not.toBeInTheDocument();
    expect(screen.queryAllByRole("option", { selected: true })).toHaveLength(0);
    if (trigger === "pointer") expect(first).not.toHaveAttribute("data-focused");
    writeText.mockRestore();
  });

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

  it("opens information for the menu target while preserving another selection", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    fireEvent.click(first, { ctrlKey: true });
    fireEvent.contextMenu(screen.getByRole("option", { name: "asset-1.png" }));
    await user.click(screen.getByRole("menuitem", { name: "정보 열기" }));
    expect(within(await screen.findByRole("complementary", { name: "자산 정보" })).getByRole("button", { name: "asset-1.png 감상 화면으로 열기" })).toBeVisible();
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("option", { name: "asset-1.png" })).toHaveAttribute("aria-selected", "false");
    fireEvent.click(first);
    expect(within(screen.getByRole("complementary", { name: "자산 정보" })).getByRole("button", { name: "asset-0.png 감상 화면으로 열기" })).toBeVisible();
  });

  it("toggles only the clicked tile heart while F still toggles the selection", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1), asset(2)], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    fireEvent.click(first, { ctrlKey: true });
    fireEvent.click(screen.getByRole("option", { name: "asset-1.png" }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "asset-2.png 좋아요" }));
    expect(gateway.setAssetFavorite).toHaveBeenCalledExactlyOnceWith("asset-2", true);
    expect(gateway.setAssetsFavorite).not.toHaveBeenCalled();
    expect(first).toHaveAttribute("aria-selected", "true");
    act(() => first.focus());
    await user.keyboard("f");
    expect(gateway.setAssetsFavorite).toHaveBeenCalledWith(["asset-0", "asset-1"], true);
  });

  it.each(["ArrowDown", "f", "c"])("handles %s on the first tile reached by Tab", async key => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: Array.from({ length: 12 }, (_, index) => asset(index)), nextCursor: null });
    const { container } = renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    // Date headings immediately precede their first tile in the tab order.
    act(() => container.querySelector<HTMLElement>(".asset-gallery__date")!.focus());
    await user.tab();
    expect(first).toHaveFocus();
    await user.keyboard(key === "ArrowDown" ? "{ArrowDown}" : key);
    if (key === "ArrowDown") {
      expect(first).not.toHaveFocus();
      expect(document.activeElement).toHaveAttribute("role", "option");
    } else if (key === "f") {
      expect(gateway.setAssetFavorite).toHaveBeenCalledWith("asset-0", true);
    } else {
      expect(screen.getByRole("toolbar", { name: "선택 작업" })).toHaveTextContent("1개 선택");
    }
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

  it("does not run an extra global date-bucket scan across folder navigation or refresh", async () => {
    const gateway = createGateway();
    const { rerender } = renderBrowser(gateway);
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(1));
    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "folder-b" } }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "folder-b" }, refreshVersion: 1 }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(3));
    expect(gateway.listAssetDateBuckets).not.toHaveBeenCalled();
  });

  it.each([false, true])("offers video comparison only for a fully video selection (mixed=%s)", async (mixed) => {
    const video = (index: number) => ({ ...asset(index), media: { kind: "video" as const, durationMs: 12000, preparationState: "ready" as const, scrubFrameCount: 12 } });
    const gateway = createGateway({ items: [video(0), mixed ? asset(1) : video(1)], nextCursor: null });
    const onReviewVideos = vi.fn();
    render(<LibraryProvider gateway={gateway}><AssetBrowser
      galleryLayout="justified" view={{ kind: "classification", classificationId: null }}
      classifications={classifications} sort="newest" metadataVisible={false}
      privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0}
      onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()}
      onReviewVideos={onReviewVideos}
    /></LibraryProvider>);
    const first = await screen.findByRole("option", { name: /asset-0.png/ });
    fireEvent.click(first, { ctrlKey: true });
    fireEvent.click(screen.getByRole("option", { name: /asset-1.png/ }), { ctrlKey: true });
    fireEvent.contextMenu(first, { clientX: 200, clientY: 180 });
    if (mixed) {
      expect(screen.queryByRole("menuitem", { name: "선택한 영상 비교" })).not.toBeInTheDocument();
      expect(onReviewVideos).not.toHaveBeenCalled();
    } else {
      fireEvent.click(screen.getByRole("menuitem", { name: "선택한 영상 비교" }));
      expect(onReviewVideos).toHaveBeenCalledExactlyOnceWith(["asset-0", "asset-1"]);
    }
    expect(gateway.trashAssets).not.toHaveBeenCalled();
    expect(gateway.indexMissingSimilarityHashes).not.toHaveBeenCalled();
  });

  it("clears its current selection when the scoped sidebar request changes", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    const status = vi.fn();
    const browser = (clearSelectionRequest: number) => (
      <LibraryProvider gateway={gateway}>
        <AssetBrowser galleryLayout="justified" view={{ kind: "classification", classificationId: null }} classifications={classifications} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} clearSelectionRequest={clearSelectionRequest} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={status} />
      </LibraryProvider>
    );
    const { rerender } = render(browser(0));
    await user.click(await screen.findByRole("option", { name: "asset-0.png" }));
    await user.keyboard("i");
    expect(screen.getByRole("complementary", { name: "자산 정보" })).toBeVisible();
    await waitFor(() => expect(status).toHaveBeenLastCalledWith(expect.objectContaining({ selectedAsset: null })));

    rerender(browser(1));

    await waitFor(() => expect(status).toHaveBeenLastCalledWith(expect.objectContaining({ selectedAsset: null })));
    expect(screen.getByRole("option", { name: "asset-0.png" })).toHaveAttribute("aria-selected", "false");
  });

  it.each<[string, AssetView, AssetSort, Partial<Record<string, unknown>>]>([
    ["Home saved images", { kind: "classification", classificationId: null, savedDay: { localDate: "2026-09-26", startUtc: "2026-09-25T15:00:00.000Z", endUtc: "2026-09-26T15:00:00.000Z" } }, "newest",
      { classificationId: null, directOnly: false, unclassifiedOnly: false, sort: "newest", mediaKind: "images", collectedRange: { localDate: "2026-09-26", startUtc: "2026-09-25T15:00:00.000Z", endUtc: "2026-09-26T15:00:00.000Z" } }],
    ["classification", { kind: "classification", classificationId: "tag" }, "oldest", { classificationId: "tag", directOnly: true, unclassifiedOnly: false, sort: "oldest" }],
    ["unsorted", { kind: "unsorted" }, "newest", { classificationId: null, directOnly: false, unclassifiedOnly: true, sort: "newest" }],
    ["album", { kind: "album", albumId: "album-1" }, "newest", { classificationId: null, albumId: "album-1", directOnly: false, unclassifiedOnly: false, sort: "newest" }],
    ["collection", { kind: "collection", collectionId: "collection-1" }, "newest", { classificationId: null, albumId: null, collectionId: "collection-1", directOnly: false, unclassifiedOnly: false, sort: "newest" }],
  ])("maps the %s view to its first-page query", async (_name, view, sort, expected) => {
    const gateway = createGateway();

    render(
      <LibraryProvider gateway={gateway}>
        <AssetBrowser galleryLayout="justified"
          view={view}
          classifications={classifications}
          sort={sort}
          metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()}
          refreshVersion={0}
          onSortChange={vi.fn()}
          onMetadataVisibleChange={vi.fn()}
          onStatusChange={vi.fn()}
        />
      </LibraryProvider>,
    );

    await waitFor(() =>
      expect(gateway.listAssets).toHaveBeenCalledWith({
        albumId: null,
        collectionId: null,
        creatorKey: null,
        mediaKind: null,
        aspectRatio: null,
        randomPivot: null,
        collectedRange: null,
        ...expected,
        after: null,
        aroundDate: null,
        limit: 100,
      }),
    );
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

  it("applies toolbar filters to asset queries and preserves them across asset views", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    const renderView = (view: AssetView) => (
      <LibraryProvider gateway={gateway}>
        {withWorkspaceChrome(<AssetBrowser galleryLayout="justified"
          view={view}
          classifications={classifications}
          sort="newest"
          metadataVisible={false}
          privacyMode={false}
          onPrivacyModeChange={vi.fn()}
          refreshVersion={0}
          onSortChange={vi.fn()}
          onMetadataVisibleChange={vi.fn()}
          onStatusChange={vi.fn()}
        />)}
      </LibraryProvider>
    );
    const { rerender } = render(renderView({ kind: "classification", classificationId: null }));

    await screen.findByRole("option", { name: "asset-0.png" });
    await user.click(within(screen.getByRole("radiogroup", { name: "종류" })).getByRole("radio", { name: "이미지" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ mediaKind: "images", aspectRatio: null, after: null, aroundDate: null }),
    ));
    expect(await screen.findByRole("option", { name: "asset-0.png" })).toHaveAttribute("aria-selected", "false");

    await user.click(screen.getByRole("button", { name: "보기" }));
    await user.click(within(screen.getByRole("radiogroup", { name: "비율" })).getByRole("radio", { name: "세로형" }));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ mediaKind: "images", aspectRatio: "portrait" }),
    ));

    rerender(renderView({ kind: "unsorted" }));
    await user.click(screen.getByRole("button", { name: "보기" }));
    expect(screen.getByRole("radio", { name: "이미지" })).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ unclassifiedOnly: true, mediaKind: "images", aspectRatio: "portrait" }),
    ));

    await user.keyboard("{Escape}");
    rerender(renderView({ kind: "collection", collectionId: "collection-1" }));
    expect(screen.queryByRole("radiogroup", { name: "종류" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "보기" }));
    expect(screen.queryByRole("radiogroup", { name: "비율" })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(
      expect.objectContaining({ collectionId: "collection-1", mediaKind: null, aspectRatio: null }),
    ));
  });

  it("uses one random pivot for first and next pages", async () => {
    const gateway = createGateway({
      items: Array.from({ length: 50 }, (_, index) => asset(index)),
      nextCursor: { token: "next" },
    });

    render(
      <LibraryProvider gateway={gateway}>
        <AssetBrowser galleryLayout="justified"
          view={{ kind: "classification", classificationId: null }}
          classifications={classifications}
          sort="random"
          metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()}
          refreshVersion={0}
          onSortChange={vi.fn()}
          onMetadataVisibleChange={vi.fn()}
          onStatusChange={vi.fn()}
        />
      </LibraryProvider>,
    );

    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    const [first, next] = vi.mocked(gateway.listAssets).mock.calls;
    expect(first![0].randomPivot).toMatch(/^[\da-f]{32}$/);
    expect(next![0].randomPivot).toBe(first![0].randomPivot);
  });

  it("keeps the gallery layout stable while the next page is loading", async () => {
    const pendingNext = new Promise<AssetPage>(() => undefined);
    const status = vi.fn();
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({
        items: Array.from({ length: 50 }, (_, index) => asset(index)),
        nextCursor: { token: "next" },
      })
      .mockReturnValueOnce(pendingNext);

    const { container } = renderBrowser(gateway, { status });

    expect(await screen.findByRole("option", { name: "asset-0.png" })).toBeInTheDocument();
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    expect(status).toHaveBeenLastCalledWith(expect.objectContaining({ loading: true }));
    expect(container.querySelector(".asset-gallery")).toBeInTheDocument();
    expect(screen.queryByRole("status", { name: "자산을 더 불러오는 중" })).not.toBeInTheDocument();
  });

  it("changes thumbnail density without reloading assets", async () => {
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    const onThumbnailRowHeightChange = vi.fn();
    render(
      <LibraryProvider gateway={gateway}>
        {withWorkspaceChrome(<AssetBrowser galleryLayout="justified"
          view={{ kind: "classification", classificationId: null }}
          classifications={classifications}
          sort="newest"
          metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()}
          thumbnailRowHeight={180}
          refreshVersion={0}
          onSortChange={vi.fn()}
          onMetadataVisibleChange={vi.fn()}
          onThumbnailRowHeightChange={onThumbnailRowHeightChange}
          onStatusChange={vi.fn()}
        />)}
      </LibraryProvider>,
    );
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledOnce());
    await screen.findByRole("option", { name: "asset-0.png" });
    await userEvent.click(await screen.findByRole("button", { name: "보기" }));

    fireEvent.change(screen.getByRole("slider", { name: "한 줄에" }), { target: { value: "8" } });

    expect(screen.getByRole("slider", { name: "한 줄에" })).toHaveValue("8");
    expect(onThumbnailRowHeightChange).not.toHaveBeenCalled();
    expect(gateway.listAssets).toHaveBeenCalledOnce();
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

  it("reserves the full result range from the page total count", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockResolvedValue({
      items: Array.from({ length: 30 }, (_, index) => asset(index)),
      nextCursor: { token: "next" },
      totalCount: 10000,
    });

    const { container } = renderBrowser(gateway);
    await screen.findByRole("img", { name: "asset-0.png" });
    const space = container.querySelector(
      ".asset-gallery__virtual-space",
    ) as HTMLElement;
    // 30 loaded items against a 10000 total must reserve far beyond the
    // measured rows so later appends stop moving the scrollbar thumb.
    expect(Number.parseFloat(space.style.height)).toBeGreaterThan(10000);
  });

  it("shows only the folder itself by default and offers every selectable sort", async () => {
    const gateway = createGateway();
    const { rerender } = renderBrowser(gateway, { view: { kind: "classification", classificationId: "tag" } });
    await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(expect.objectContaining({ directOnly: true, sort: "newest" })));
    for (const sort of ["oldest", "favorites", "random"] as const) {
      rerender(browserElement(gateway, { sort }));
      await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(expect.objectContaining({ sort, randomPivot: sort === "random" ? expect.stringMatching(/^[\da-f]{32}$/) : null })));
    }
  });

  it("shows direct child folders in a sorted shelf with the folder image filter", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    const entries: ClassificationEntry[] = [
      { id: "parent", kind: "root", name: "상위", parentId: null, iconKey: null, colorKey: null, assetCount: 7, totalAssetCount: 20 },
      { id: "child-b", kind: "tag", name: "베타", parentId: "parent", iconKey: null, colorKey: null, assetCount: 3, totalAssetCount: 11 },
      { id: "child-a", kind: "tag", name: "알파", parentId: "parent", iconKey: null, colorKey: null, assetCount: 2, totalAssetCount: 5 },
    ];
    const folderShelfApi: Pick<CharacterHubApi, "seriesFolders"> = {
      seriesFolders: vi.fn().mockResolvedValue([{ classificationId: "child-b", thumbnailAssetId: "thumb-beta" }]),
    };
    const onReorderFolders = vi.fn().mockResolvedValue(undefined);
    renderBrowser(gateway, { view: { kind: "classification", classificationId: "parent" }, classifications: entries, folderShelfApi, onReorderFolders, classificationOrderIds: ["child-a", "child-b"] });

    await screen.findByRole("option", { name: "asset-0.png" });
    await waitFor(() => expect(screen.getByRole("heading", { name: "폴더 2" })).toBeVisible());
    expect(screen.getAllByRole("button", { name: /폴더 열기/ }).map(button => button.getAttribute("aria-label"))).toEqual(["알파 폴더 열기", "베타 폴더 열기"]);
    await act(async () => { fireEvent.keyDown(screen.getByRole("button", { name: "알파 폴더 열기" }), { key: "End", altKey: true }); });
    expect(onReorderFolders).toHaveBeenCalledWith("parent", ["child-b", "child-a"]);
    expect(screen.getByText("11장")).toBeVisible();
    expect(document.querySelector(".asset-gallery__date")).not.toBeNull();
    expect(screen.getByRole("radio", { name: "이 폴더만 7" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("radio", { name: "전체 20" })).toHaveAttribute("aria-checked", "false");
    expect(screen.getByRole("button", { name: "폴더 보기 범위 설명" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "폴더 보기 범위 설명" }));
    expect(screen.getByRole("dialog", { name: "폴더 보기 범위" })).toHaveTextContent("하위 폴더의 이미지까지 모두");

    await user.click(screen.getByRole("radio", { name: "전체 20" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenLastCalledWith(expect.objectContaining({ classificationId: "parent", directOnly: false })));
    expect(screen.getByRole("heading", { name: "폴더 2" })).toBeVisible();
    await waitFor(() => expect(document.querySelector(".asset-gallery__date")).not.toBeNull());
    await user.click(screen.getByRole("radio", { name: "이 폴더만 7" }));
    await waitFor(() => expect(screen.getByRole("heading", { name: "폴더 2" })).toBeVisible());
  });

  it("resets the folder image filter when the classification changes", async () => {
    const user = userEvent.setup();
    const gateway = createGateway();
    const entries: ClassificationEntry[] = [
      { id: "folder-a", kind: "root", name: "폴더 A", parentId: null, iconKey: null, colorKey: null, assetCount: 3, totalAssetCount: 8 },
      { id: "leaf-a", kind: "tag", name: "자식 A", parentId: "folder-a", iconKey: null, colorKey: null, assetCount: 1, totalAssetCount: 2 },
      { id: "folder-b", kind: "root", name: "폴더 B", parentId: null, iconKey: null, colorKey: null, assetCount: 4, totalAssetCount: 9 },
      { id: "leaf-b", kind: "tag", name: "자식 B", parentId: "folder-b", iconKey: null, colorKey: null, assetCount: 1, totalAssetCount: 2 },
    ];
    const folderShelfApi: Pick<CharacterHubApi, "seriesFolders"> = { seriesFolders: vi.fn().mockResolvedValue([]) };
    const { rerender } = renderBrowser(gateway, { view: { kind: "classification", classificationId: "folder-a" }, classifications: entries, folderShelfApi });
    await user.click(await screen.findByRole("radio", { name: "전체 8" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledWith(expect.objectContaining({ classificationId: "folder-a", directOnly: false, limit: 100 })));

    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "folder-b" }, classifications: entries, folderShelfApi }));
    expect(await screen.findByRole("radio", { name: "이 폴더만 4" })).toHaveAttribute("aria-checked", "true");
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledWith(expect.objectContaining({ classificationId: "folder-b", directOnly: true, limit: 100 })));
  });

  it("does not show a shelf or folder image filter when there are no child folders", async () => {
    const gateway = createGateway();
    const entries: ClassificationEntry[] = [{ id: "leaf", kind: "root", name: "단일 폴더", parentId: null, iconKey: null, colorKey: null, assetCount: 2, totalAssetCount: 2 }];
    const folderShelfApi: Pick<CharacterHubApi, "seriesFolders"> = { seriesFolders: vi.fn() };
    renderBrowser(gateway, { view: { kind: "classification", classificationId: "leaf" }, classifications: entries, folderShelfApi });
    await screen.findByRole("heading", { name: "자산 없음" });
    expect(screen.queryByRole("region", { name: "하위 폴더" })).not.toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: "폴더 이미지 필터" })).not.toBeInTheDocument();
    expect(folderShelfApi.seriesFolders).not.toHaveBeenCalled();
  });

  it("replaces the random pivot only when reshuffled", async () => {
    const user = userEvent.setup(); const gateway = createGateway();
    renderBrowser(gateway, { sort: "random" });
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalled());
    const first = vi.mocked(gateway.listAssets).mock.calls[0]![0].randomPivot;
    await user.click(screen.getByRole("button", { name: "보기" }));
    await user.click(screen.getByRole("button", { name: "다시 섞기" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    expect(vi.mocked(gateway.listAssets).mock.calls[1]![0].randomPivot).not.toBe(first);
  });

  it("creates a new pivot after leaving and re-entering random", async () => {
    const gateway = createGateway(); const { rerender } = renderBrowser(gateway, { sort: "random" });
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(1));
    const first = vi.mocked(gateway.listAssets).mock.calls[0]![0].randomPivot;
    rerender(browserElement(gateway, { sort: "oldest" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    rerender(browserElement(gateway, { sort: "random" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(3));
    expect(vi.mocked(gateway.listAssets).mock.calls[2]![0].randomPivot).not.toBe(first);
  });

  it("refreshes a retained 250-image window without dropping an older selection", async () => {
    const retained = [asset(249), ...Array.from({ length: 249 }, (_, i) => asset(i))];
    const gateway = createGateway({ items: retained, nextCursor: null });
    gateway.refreshAssets = vi.fn().mockResolvedValue(retained);
    const status = vi.fn();
    const { rerender } = renderBrowser(gateway, { status });
    fireEvent.click(await screen.findByRole("option", { name: "asset-249.png" }), { ctrlKey: true });
    vi.mocked(gateway.listAssets).mockResolvedValue({ items: retained.slice(1,101), nextCursor: null });
    rerender(browserElement(gateway, { refreshVersion: 1, status }));
    await waitFor(() => expect(gateway.refreshAssets).toHaveBeenCalled());
    await waitFor(() => expect(status).toHaveBeenLastCalledWith(expect.objectContaining({selectedAsset:expect.objectContaining({id:"asset-249"})})));
    expect(vi.mocked(gateway.refreshAssets).mock.calls[0]![1]).toHaveLength(250);
    gateway.refreshAssets = vi.fn().mockResolvedValue(retained.filter(a => a.id !== "asset-249"));
    rerender(browserElement(gateway, { refreshVersion: 2, status }));
    await waitFor(() => expect(gateway.refreshAssets).toHaveBeenCalled());
    await waitFor(() => expect(status).toHaveBeenLastCalledWith(expect.objectContaining({selectedAsset:null})));
  });

  it("opens the fresh first page when new arrivals no longer overlap the retained range", async () => {
    const retained = [asset(1), asset(2)];
    const gateway = createGateway({ items: retained, nextCursor: null });
    gateway.refreshAssets = vi.fn().mockResolvedValue(retained);
    const { rerender } = renderBrowser(gateway);
    await screen.findByRole("option", { name: "asset-1.png" });
    vi.mocked(gateway.listAssets).mockResolvedValue({ items: [asset(300)], nextCursor: null });
    rerender(browserElement(gateway, { refreshVersion: 1 }));
    await userEvent.click(await screen.findByRole("button", { name: "처음부터 보기" }));
    expect(await screen.findByRole("option", { name: "asset-300.png" })).toBeVisible();
    expect(screen.queryByRole("option", { name: "asset-1.png" })).not.toBeInTheDocument();
  });

  it("keeps the random pivot through an ordinary refresh", async () => {
    const gateway = createGateway(); const { rerender } = renderBrowser(gateway, { sort: "random" });
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(1));
    const first = vi.mocked(gateway.listAssets).mock.calls[0]![0].randomPivot;
    rerender(browserElement(gateway, { sort: "random", refreshVersion: 1 }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    expect(vi.mocked(gateway.listAssets).mock.calls[1]![0].randomPivot).toBe(first);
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

  it("keeps the gallery mounted during a scope switch and resets scroll when it lands", async () => {
    let resolveNext!: (page: AssetPage) => void;
    const next = new Promise<AssetPage>((resolve) => { resolveNext = resolve; });
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: [{ ...asset(0), title: "Before" }], nextCursor: null })
      .mockReturnValueOnce(next);
    const { container, rerender } = renderBrowser(gateway);
    expect(await screen.findByRole("option", { name: "Before" })).toBeVisible();
    const scrollElement = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollElement.scrollTop = 240;

    rerender(browserElement(gateway, {
      view: { kind: "classification", classificationId: "classification-2" },
    }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));

    expect(container.querySelector(".asset-gallery__scroll")).toBe(scrollElement);
    expect(scrollElement.isConnected).toBe(true);
    expect(screen.queryByRole("option", { name: "After" })).not.toBeInTheDocument();

    await act(async () => resolveNext({ items: [{ ...asset(1), title: "After" }], nextCursor: null }));
    expect(await screen.findByRole("option", { name: "After" })).toBeVisible();
    expect(container.querySelector(".asset-gallery__scroll")).toBe(scrollElement);
    expect(scrollElement.scrollTop).toBe(0);
    expect(screen.queryByRole("option", { name: "Before" })).not.toBeInTheDocument();
  });

  it("preserves scroll position across a same-scope refresh", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: Array.from({ length: 30 }, (_, index) => ({ ...asset(index), title: `Before-${index}` })), nextCursor: null })
      .mockResolvedValueOnce({ items: [{ ...asset(0), title: "After-0" }, { ...asset(2), title: "After-2" }], nextCursor: null });
    const { container, rerender } = renderBrowser(gateway, { refreshVersion: 0 });
    expect(await screen.findByRole("option", { name: "Before-0" })).toBeVisible();
    const scrollElement = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollElement.scrollTop = 500;

    rerender(browserElement(gateway, { refreshVersion: 1 }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    expect(await screen.findByRole("option", { name: "After-0" })).toBeVisible();

    expect(container.querySelector(".asset-gallery__scroll")).toBe(scrollElement);
    expect(scrollElement.scrollTop).toBe(500);
  });

  it("resets scroll to top when the sort changes within the same classification", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockResolvedValue({ items: Array.from({ length: 30 }, (_, index) => ({ ...asset(index), title: `Item-${index}` })), nextCursor: null });
    const { container, rerender } = renderBrowser(gateway, { sort: "newest" });
    expect(await screen.findByRole("option", { name: "Item-0" })).toBeVisible();
    const scrollElement = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollElement.scrollTop = 500;

    rerender(browserElement(gateway, { sort: "oldest" }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    expect(await screen.findByRole("option", { name: "Item-0" })).toBeVisible();
    expect(scrollElement.scrollTop).toBe(0);
  });

  it("cannot page outside the destination scope after a sharp shrink", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: Array.from({ length: 100 }, (_, index) => ({ ...asset(index), title: `A-${index}` })), nextCursor: { token: "a-cursor" } })
      .mockResolvedValueOnce({ items: Array.from({ length: 5 }, (_, index) => ({ ...asset(index + 100), title: `B-${index}` })), nextCursor: null });
    const { container, rerender } = renderBrowser(gateway);
    expect(await screen.findByRole("option", { name: "A-0" })).toBeVisible();

    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "classification-b" } }));
    expect(await screen.findByRole("option", { name: "B-0" })).toBeVisible();
    for (const title of ["A-0", "A-50", "A-99"]) expect(screen.queryByRole("option", { name: title })).not.toBeInTheDocument();
    expect(gateway.listAssets).toHaveBeenCalledTimes(2);

    const scrollElement = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollElement.scrollTop = 4000;
    fireEvent.scroll(scrollElement);
    await act(async () => { await Promise.resolve(); });
    expect(gateway.listAssets).toHaveBeenCalledTimes(2);
  });

  it("returns to the top when visiting a classification for the first time", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockResolvedValue({ items: Array.from({ length: 30 }, (_, index) => ({ ...asset(index), title: `Item-${index}` })), nextCursor: null });
    const { container } = renderBrowser(gateway, { view: { kind: "classification", classificationId: "classification-a" } });
    expect(await screen.findByRole("option", { name: "Item-0" })).toBeVisible();
    expect((container.querySelector(".asset-gallery__scroll") as HTMLElement).scrollTop).toBe(0);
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
  it("pages the destination scope with its own classification and cursor", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: [{ ...asset(0), title: "A" }], nextCursor: null })
      .mockResolvedValueOnce({ items: Array.from({ length: 100 }, (_, index) => ({ ...asset(index), title: `B-${index}` })), nextCursor: { token: "b-cursor" } })
      .mockResolvedValue({ items: [{ ...asset(50), title: "B-next" }], nextCursor: null });
    const { container, rerender } = renderBrowser(gateway);
    expect(await screen.findByRole("option", { name: "A" })).toBeVisible();

    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "classification-b" } }));
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    const scrollElement = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollElement.scrollTop = 4000;
    fireEvent.scroll(scrollElement);
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(3));

    const nextCall = vi.mocked(gateway.listAssets).mock.calls[2]![0];
    expect(nextCall.classificationId).toBe("classification-b");
    expect(nextCall.after).toEqual({ token: "b-cursor" });
  });

  it("rejects a next-page response whose items already exist in the page", async () => {
    const gateway = createGateway();
    const status = vi.fn();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: Array.from({ length: 50 }, (_, index) => ({ ...asset(index), title: `B-${index}` })), nextCursor: { token: "b-cursor" } })
      .mockResolvedValueOnce({ items: Array.from({ length: 50 }, (_, index) => ({ ...asset(index), title: `B-${index}` })), nextCursor: null });
    renderBrowser(gateway, { view: { kind: "classification", classificationId: "classification-b" }, status });
    expect(await screen.findByRole("option", { name: "B-0" })).toBeVisible();
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    await act(async () => { await new Promise<void>((resolve) => { setTimeout(resolve, 0); }); });

    expect(status).toHaveBeenLastCalledWith(expect.objectContaining({ loadedCount: 50 }));
  });

  it("purges stale gallery rows when the scope shrinks while scrolled", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: Array.from({ length: 100 }, (_, index) => ({ ...asset(index), title: `A-${index}` })), nextCursor: { token: "a-cursor" } })
      .mockResolvedValue({ items: Array.from({ length: 100 }, (_, index) => ({ ...asset(index + 100), title: `A-${index + 100}` })), nextCursor: { token: "a-cursor-2" } });
    const { container, rerender } = renderBrowser(gateway);
    expect(await screen.findByRole("option", { name: "A-0" })).toBeVisible();

    const scrollElement = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scrollElement.scrollTop = 2000;
    fireEvent.scroll(scrollElement);
    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(2));
    await act(async () => { await new Promise<void>((resolve) => { setTimeout(resolve, 0); }); });

    vi.mocked(gateway.listAssets).mockResolvedValueOnce({ items: Array.from({ length: 5 }, (_, index) => ({ ...asset(index + 900), title: `B-${index}` })), nextCursor: null });
    rerender(browserElement(gateway, { view: { kind: "classification", classificationId: "classification-b" } }));
    expect(await screen.findByRole("option", { name: "B-0" })).toBeVisible();


    expect(scrollElement.scrollHeight).toBeLessThan(3000);
    expect(container.querySelectorAll(".asset-gallery__row").length).toBeLessThanOrEqual(6);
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

  it("ignores stale first-page success", async () => {
    let resolveOld!: (page: AssetPage) => void;
    const old = new Promise<AssetPage>((resolve) => { resolveOld = resolve; });
    const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockReturnValueOnce(old).mockResolvedValueOnce({ items: [{ ...asset(1), title: "New" }], nextCursor: null });
    const status = vi.fn();
    const { rerender } = render(browserElement(gateway, { status }));
    rerender(browserElement(gateway, { sort: "oldest", status }));
    expect(await screen.findByRole("option", { name: "New" })).toBeInTheDocument();
    await act(async () => { resolveOld({ items: [{ ...asset(0), title: "Old" }], nextCursor: null }); await old; });
    expect(screen.queryByRole("option", { name: "Old" })).not.toBeInTheDocument();
    expect(status).toHaveBeenLastCalledWith(expect.objectContaining({ loading: false }));
  });

  it("ignores stale first-page failure and finalization", async () => {
    let rejectOld!: (error: Error) => void; let resolveNew!: (page: AssetPage) => void;
    const old = new Promise<AssetPage>((_resolve, reject) => { rejectOld = reject; });
    const next = new Promise<AssetPage>((resolve) => { resolveNew = resolve; });
    const gateway = createGateway(); const status = vi.fn();
    vi.mocked(gateway.listAssets).mockReturnValueOnce(old).mockReturnValueOnce(next);
    const { rerender } = render(browserElement(gateway, { status }));
    rerender(browserElement(gateway, { sort: "oldest", status }));
    await act(async () => { rejectOld(new Error("late failure")); await old.catch(() => undefined); });
    expect(screen.queryByText("late failure")).not.toBeInTheDocument();
    expect(status).toHaveBeenLastCalledWith(expect.objectContaining({ loading: true }));
    await act(async () => { resolveNew({ items: [{ ...asset(1), title: "New" }], nextCursor: null }); await next; });
    expect(await screen.findByRole("option", { name: "New" })).toBeInTheDocument();
  });

  it("retries a failed first page", async () => {
    const user = userEvent.setup(); const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockRejectedValueOnce(new Error("first page failed")).mockResolvedValueOnce({ items: [{ ...asset(0), title: "Recovered" }], nextCursor: null });
    renderBrowser(gateway);
    await user.click(await screen.findByRole("button", { name: "다시 시도" }));
    expect(await screen.findByRole("option", { name: "Recovered" })).toBeInTheDocument();
  });

  it("never loads an old cursor with a newly selected sort", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets)
      .mockResolvedValueOnce({ items: Array.from({ length: 50 }, (_, index) => asset(index)), nextCursor: { token: "old-cursor" } })
      .mockResolvedValue({ items: [], nextCursor: null });
    const { rerender } = renderBrowser(gateway, { sort: "newest" });
    await screen.findByRole("img", { name: "asset-0.png" });

    rerender(<LibraryProvider gateway={gateway}><AssetBrowser galleryLayout="justified" view={{ kind: "classification", classificationId: null }} classifications={classifications} sort="oldest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} /></LibraryProvider>);

    await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledWith(expect.objectContaining({ sort: "oldest", after: null })));
    expect(vi.mocked(gateway.listAssets).mock.calls).not.toContainEqual([expect.objectContaining({ sort: "oldest", after: { token: "old-cursor" } })]);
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

  it("clears selection when the refreshed page no longer contains the asset", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockResolvedValueOnce({ items: [{ ...asset(0), title: "Selected" }], nextCursor: null }).mockResolvedValueOnce({ items: [], nextCursor: null });
    const { rerender } = renderBrowser(gateway); fireEvent.click(await screen.findByRole("option", { name: "Selected" }), { ctrlKey: true });
    rerender(browserElement(gateway, { refreshVersion: 1 }));
    expect(await screen.findByRole("heading", { name: "자산 없음" })).toBeInTheDocument();
  });

  it("clears selection when the view changes", async () => {
    const gateway = createGateway();
    vi.mocked(gateway.listAssets).mockResolvedValue({ items: [{ ...asset(0), title: "Selected" }], nextCursor: null });
    const { rerender } = renderBrowser(gateway); fireEvent.click(await screen.findByRole("option", { name: "Selected" }), { ctrlKey: true });
    rerender(<LibraryProvider gateway={gateway}><AssetBrowser galleryLayout="justified" view={{ kind: "trash" }} classifications={classifications} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} /></LibraryProvider>);
    expect(await screen.findByRole("option", { name: "Selected" })).toHaveAttribute("aria-selected", "false");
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

  it("records each asset once per uninterrupted viewer session and records it again after reopening", async () => {
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    vi.mocked(gateway.recordAssetOpened).mockRejectedValue(new Error("telemetry unavailable"));
    const browser = () => <StrictMode>{browserElement(gateway)}</StrictMode>;
    const { rerender } = render(browser());
    const first = await screen.findByRole("option", { name: "asset-0.png" });

    fireEvent.pointerEnter(first);
    fireEvent.click(first);
    expect(gateway.recordAssetOpened).not.toHaveBeenCalled();

    fireEvent.doubleClick(first);
    await waitFor(() => expect(gateway.recordAssetOpened).toHaveBeenCalledTimes(1));
    expect(gateway.recordAssetOpened).toHaveBeenLastCalledWith("asset-0", expect.any(String));
    expect(screen.getByRole("dialog", { name: "asset-0.png" })).toBeVisible();

    rerender(browser());
    expect(gateway.recordAssetOpened).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(screen.getByRole("dialog"), { key: "ArrowRight" });
    await waitFor(() => expect(gateway.recordAssetOpened).toHaveBeenCalledTimes(2));
    expect(gateway.recordAssetOpened).toHaveBeenLastCalledWith("asset-1", expect.any(String));
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "ArrowLeft" });
    expect(gateway.recordAssetOpened).toHaveBeenCalledTimes(2);

    fireEvent.click(screen.getByRole("button", { name: "감상 화면 닫기" }));
    fireEvent.doubleClick(first);
    await waitFor(() => expect(gateway.recordAssetOpened).toHaveBeenCalledTimes(3));
    expect(gateway.recordAssetOpened).toHaveBeenLastCalledWith("asset-0", expect.any(String));
    expect(screen.getByRole("dialog", { name: "asset-0.png" })).toBeVisible();
  });

  it("records a source-group asset only when it opens in the full viewer", async () => {
    const user = userEvent.setup();
    const items = [asset(0), asset(1)];
    const gateway = createGateway({ items, nextCursor: null });
    vi.mocked(gateway.listSourceGroupAssets!).mockResolvedValue(items);
    renderBrowser(gateway);

    await user.click(await screen.findByRole("option", { name: "asset-0.png" }));
    await user.keyboard("i");
    const sourceGroup = await screen.findByRole("region", { name: "같은 게시물" });
    expect(gateway.recordAssetOpened).not.toHaveBeenCalled();

    await user.click(within(sourceGroup).getByRole("button", { name: "asset-1.png 같은 게시물에서 열기" }));
    await waitFor(() => expect(gateway.recordAssetOpened).toHaveBeenCalledTimes(1));
    expect(gateway.recordAssetOpened).toHaveBeenCalledWith("asset-1", expect.any(String));
    expect(screen.getByRole("dialog", { name: "asset-1.png" })).toBeVisible();
  });

  it("a plain click only picks; 정보 opens with i and follows the pick", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    renderBrowser(gateway);

    const first = await screen.findByRole("option", { name: "asset-0.png" });
    const second = screen.getByRole("option", { name: "asset-1.png" });
    await user.click(first);
    expect(screen.queryByRole("complementary", { name: "자산 정보" })).not.toBeInTheDocument();
    expect(first).toHaveAttribute("aria-selected", "false");

    await user.keyboard("i");
    expect(screen.getByRole("complementary", { name: "자산 정보" })).toBeVisible();
    expect(screen.getByRole("button", { name: "asset-0.png 감상 화면으로 열기" })).toBeVisible();

    await user.click(second);
    expect(screen.getByRole("button", { name: "asset-1.png 감상 화면으로 열기" })).toBeVisible();

    await user.click(within(screen.getByRole("complementary", { name: "자산 정보" })).getByRole("button", { name: "정보 닫기" }));
    await waitFor(() => expect(screen.queryByRole("complementary", { name: "자산 정보" })).not.toBeInTheDocument());

    await user.click(first);
    expect(screen.queryByRole("complementary", { name: "자산 정보" })).not.toBeInTheDocument();
  });

  it("closes info on a grid background click while retaining the last asset during exit", async () => {
    const user = userEvent.setup();
    renderBrowser(createGateway({ items: [asset(0), asset(1)], nextCursor: null }));
    await user.click(await screen.findByRole("option", { name: "asset-0.png" }));
    await user.keyboard("i");
    const panel = screen.getByRole("complementary", { name: "자산 정보" });
    await user.click(screen.getByRole("option", { name: "asset-1.png" }));
    const preview = within(panel).getByRole("button", { name: "asset-1.png 감상 화면으로 열기" });
    expect(preview).toBeVisible();

    fireEvent.click(screen.getByRole("listbox", { name: "자산" }));
    expect(screen.queryByRole("complementary", { name: "자산 정보" })).not.toBeInTheDocument();
    expect(panel).toContainElement(preview);
    await waitFor(() => expect(preview).not.toBeInTheDocument());
    await user.click(screen.getByRole("option", { name: "asset-0.png" }));
    expect(screen.queryByRole("complementary", { name: "자산 정보" })).not.toBeInTheDocument();
  });

  it("focuses on a single click and opens the viewer only on a double click", async () => {
    const user = userEvent.setup();
    renderBrowser(createGateway({ items: [asset(0), asset(1)], nextCursor: null }));
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    await user.click(first);
    expect(first).toHaveAttribute("data-focused", "true");
    expect(first).toHaveAttribute("aria-selected", "false");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await user.dblClick(first);
    expect(await screen.findByRole("dialog", { name: "asset-0.png" })).toBeVisible();
  });

  it("clears a multi-selection when a plain click focuses another asset", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1), asset(2)], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    const second = screen.getByRole("option", { name: "asset-1.png" });
    const third = screen.getByRole("option", { name: "asset-2.png" });
    fireEvent.click(first, { ctrlKey: true });
    fireEvent.click(second, { ctrlKey: true });
    expect(screen.getByRole("toolbar", { name: "선택 작업" })).toBeVisible();

    await user.click(third);

    expect([first, second, third].map((tile) => tile.getAttribute("aria-selected"))).toEqual(["false", "false", "false"]);
    expect(screen.queryByRole("toolbar", { name: "선택 작업" })).not.toBeInTheDocument();
  });

  it("closes the info panel on Escape without clearing a selection", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    await user.click(first);
    await user.keyboard("i");
    fireEvent.click(first, { ctrlKey: true });
    first.focus();
    await user.keyboard("{Escape}");

    await waitFor(() => expect(screen.queryByRole("complementary", { name: "자산 정보" })).not.toBeInTheDocument());
    expect(first).toHaveAttribute("aria-selected", "true");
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

  it("reports the query-wide asset total from the active page without an extra date-bucket scan", async () => {
    const status = vi.fn();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null, totalCount: 4 });
    renderBrowser(gateway, { status });

    await screen.findByRole("option", { name: "asset-0.png" });

    await waitFor(() => expect(status).toHaveBeenLastCalledWith(expect.objectContaining({ loadedCount: 1, totalCount: 4 })));
    expect(gateway.listAssetDateBuckets).not.toHaveBeenCalled();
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

  it("copies selected source URLs without duplicates and disables copying for missing sources", async () => {
    const user = userEvent.setup();
    const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
    const gateway = createGateway({ items: [
      { ...asset(0), sourceUrl: "https://example.com/first" },
      { ...asset(1), sourceUrl: "https://example.com/first" },
      { ...asset(2), sourceUrl: "https://example.com/second" },
      asset(3),
    ], nextCursor: null });
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    first.focus();
    await user.keyboard("{Control>}a{/Control}");
    fireEvent.contextMenu(first);
    await user.click(screen.getByRole("menuitem", { name: "출처 복사" }));
    expect(writeText).toHaveBeenCalledWith("https://example.com/first\nhttps://example.com/second");
    expect(await screen.findByText("출처 2개를 복사했습니다.")).toBeVisible();
    await user.click(first);
    fireEvent.contextMenu(screen.getByRole("option", { name: "asset-3.png" }));
    expect(screen.getByRole("menuitem", { name: "출처 복사" })).toBeDisabled();
    expect(writeText).toHaveBeenCalledTimes(1);
    writeText.mockRestore();
  });

  it("shows the floating selection bar only while assets are selected", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    render(
      <LibraryProvider gateway={gateway}>
        <AssetBrowser galleryLayout="justified" view={{ kind: "classification", classificationId: null }} classifications={[]} albums={[]} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} />
      </LibraryProvider>,
    );
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    expect(screen.queryByRole("toolbar", { name: "선택 작업" })).not.toBeInTheDocument();
    first.focus();
    await user.keyboard("{Control>}a{/Control}");
    expect(screen.queryByRole("button", { name: "좋아요 켜기" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "좋아요 끄기" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "선택 해제" }));
    expect(screen.queryByRole("toolbar", { name: "선택 작업" })).not.toBeInTheDocument();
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

  it("keeps selected tiles visible when a batch mutation fails", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    vi.mocked(gateway.trashAssets).mockRejectedValue(new Error("batch failed"));
    renderBrowser(gateway);
    const first = await screen.findByRole("option", { name: "asset-0.png" });
    first.focus();
    await user.keyboard("{Control>}a{/Control}");

    await user.click(await selectionAction("휴지통으로"));

    expect(await screen.findByText("batch failed")).toBeVisible();
    expect(screen.getByRole("option", { name: "asset-0.png" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("option", { name: "asset-1.png" })).toHaveAttribute("aria-selected", "true");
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

  it("sets the selected asset as the collection cover", async () => {
    const user = userEvent.setup();
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    const onCollectionsChanged = vi.fn();
    render(<LibraryProvider gateway={gateway}><AssetBrowser galleryLayout="justified" view={{ kind: "collection", collectionId: "collection-1" }} classifications={classifications} onCollectionsChanged={onCollectionsChanged} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} /></LibraryProvider>);

    fireEvent.click(await screen.findByRole("option", { name: "asset-0.png" }), { ctrlKey: true });
    await user.click(await selectionAction("대표 이미지로 지정"));

    expect(gateway.setCollectionCover).toHaveBeenCalledWith("collection-1", "asset-0");
    expect(onCollectionsChanged).toHaveBeenCalledOnce();
  });

});

it("opens a requested asset that is not in the loaded page and clears it on close", async () => {
  const requested = asset(99);
  const onRequestedAssetHandled = vi.fn();
  render(
    <LibraryProvider gateway={createGateway()}>
      <AssetBrowser galleryLayout="justified"
        view={{ kind: "classification", classificationId: null }}
        classifications={[]}
        sort="newest"
        metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()}
        refreshVersion={0}
        requestedAsset={requested}
        onRequestedAssetHandled={onRequestedAssetHandled}
        onSortChange={vi.fn()}
        onMetadataVisibleChange={vi.fn()}
        onStatusChange={vi.fn()}
      />
    </LibraryProvider>,
  );

  expect(await screen.findByRole("img", { name: requested.originalName })).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "감상 화면 닫기" }));
  expect(onRequestedAssetHandled).toHaveBeenCalledOnce();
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

it.each([false, true])("names view-only empty results and restores assets (ratio only: %s)", async ratioOnly => {
  const gateway = createGateway({ items: [asset(0)], nextCursor: null });
  gateway.listAssets = vi.fn(async query => ({ items: query.mediaKind || query.aspectRatio ? [] : [asset(0)], nextCursor: null }));
  renderBrowser(gateway);
  await screen.findByRole("option", { name: "asset-0.png" });
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "보기" }));
  if (ratioOnly) {
    await user.click(within(screen.getByRole("radiogroup", { name: "비율" })).getByRole("radio", { name: "세로형" }));
  } else {
    await user.click(within(screen.getByRole("radiogroup", { name: "종류" })).getByRole("radio", { name: "영상" }));
  }
  await user.keyboard("{Escape}");
  const empty = (await screen.findByRole("heading", { name: ratioOnly ? "세로형 항목 없음" : "영상 없음" })).closest("section")!;
  expect(within(empty).getByText(ratioOnly ? "세로형만 보는 중" : "영상만 보는 중")).toBeVisible();
  await user.click(within(empty).getByRole("button", { name: "필터 초기화" }));
  expect(await screen.findByRole("option", { name: "asset-0.png" })).toBeVisible();
  expect(gateway.listAssets).toHaveBeenLastCalledWith(expect.objectContaining({ mediaKind: null, aspectRatio: null }));
  expect(screen.queryByRole("group", { name: "보기 필터" })).not.toBeInTheDocument();
});

it("names mixed style-suggestion and view filters with the generic empty title", async () => {
  renderBrowser(createGateway({ items: [], nextCursor: null }), { view: { kind: "creator", creatorKey: "unknown:none", styleSuggestionsOnly: true } });
  await screen.findByRole("heading", { name: "추천 있는 자산 없음" });
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "보기" }));
  await user.click(within(screen.getByRole("radiogroup", { name: "종류" })).getByRole("radio", { name: "영상" }));
  await user.keyboard("{Escape}");
  const empty = (await screen.findByRole("heading", { name: "조건에 맞는 자산 없음" })).closest("section")!;
  expect(within(empty).queryByText("영상만 보는 중")).not.toBeInTheDocument();
  expect(within(empty).getByRole("button", { name: "필터 초기화" })).toBeVisible();
});

it("keeps the generic empty state and all-reset when a view filter is mixed with auto tags", async () => {
  const { applyAutoTagFilter, clearAutoTagFilter } = await import("../autotags/autoTagFilter");
  const gateway = createGateway({ items: [asset(0)], nextCursor: null });
  gateway.listAssets = vi.fn(async query => ({ items: query.mediaKind || query.autoTags ? [] : [asset(0)], nextCursor: null }));
  renderBrowser(gateway);
  await screen.findByRole("option", { name: "asset-0.png" });
  const user = userEvent.setup();
  try {
    await user.click(screen.getByRole("button", { name: "보기" }));
    await user.click(within(screen.getByRole("radiogroup", { name: "종류" })).getByRole("radio", { name: "영상" }));
    await user.keyboard("{Escape}");
    await screen.findByRole("heading", { name: "영상 없음" });
    act(() => applyAutoTagFilter("cat"));
    const empty = (await screen.findByRole("heading", { name: "조건에 맞는 자산 없음" })).closest("section")!;
    expect(within(empty).queryByText("영상만 보는 중")).not.toBeInTheDocument();
    await user.click(within(empty).getByRole("button", { name: "필터 초기화" }));
    expect(await screen.findByRole("option", { name: "asset-0.png" })).toBeVisible();
    expect(gateway.listAssets).toHaveBeenLastCalledWith(expect.objectContaining({ mediaKind: null, aspectRatio: null }));
    expect(vi.mocked(gateway.listAssets).mock.lastCall![0]).not.toHaveProperty("autoTags");
  } finally { act(() => clearAutoTagFilter()); }
});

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


it("publishes a completed read during continuous ingestion refreshes", async () => {
  const gateway = createGateway();
  let finishFirst!: (value: AssetPage) => void;
  let finishNext!: (value: AssetPage) => void;
  vi.mocked(gateway.listAssets)
    .mockReturnValueOnce(new Promise(resolve => { finishFirst = resolve; }))
    .mockReturnValue(new Promise(resolve => { finishNext = resolve; }));
  const { rerender } = render(browserElement(gateway));
  await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledTimes(1));
  rerender(browserElement(gateway, { refreshVersion: 1 }));
  rerender(browserElement(gateway, { refreshVersion: 2 }));
  await act(async () => { finishFirst({ items: [asset(801)], nextCursor: null }); });
  expect(screen.getByRole("option", { name: "asset-801.png" })).toBeInTheDocument();
  expect(gateway.listAssets).toHaveBeenCalledTimes(2);
  rerender(browserElement(gateway, { refreshVersion: 3 }));
  await act(async () => { finishNext({ items: [asset(802), asset(801)], nextCursor: null }); });
  expect(screen.getByRole("option", { name: "asset-802.png" })).toBeInTheDocument();
});

it("docks info beside the grid and remembers I's state through navigation and remounting", async () => {
  const gateway = createGateway({ items: [asset(0)], nextCursor: null });
  const view = renderBrowser(gateway);
  const tile = await screen.findByRole("option", { name: "asset-0.png" });
  fireEvent.keyDown(tile, { key: "I" });
  const panel = screen.getByRole("complementary", { name: "자산 정보" });
  expect(panel).toHaveClass("asset-inspector--docked");
  expect(panel.closest(".asset-browser__workspace")).toHaveAttribute("data-info-open", "true");
  expect(panel.closest(".ui-overlay-panel")).toBeNull();
  expect(localStorage.getItem("lakomics.assets.infoPanel.open.v1")).toBe("true");
  view.unmount();
  const next = renderBrowser(gateway);
  await screen.findByRole("option", { name: "asset-0.png" });
  expect(screen.getByRole("complementary", { name: "자산 정보" })).toBeVisible();
  fireEvent.keyDown(screen.getByRole("complementary", { name: "자산 정보" }), { key: "i" });
  expect(screen.queryByRole("complementary", { name: "자산 정보" })).toBeNull();
  expect(localStorage.getItem("lakomics.assets.infoPanel.open.v1")).toBe("false");
  next.unmount();
});

it("keeps folder covers through both background lookup stages and clears a confirmed empty cover", async () => {
  const gateway = createGateway();
  const entries: ClassificationEntry[] = [
    { id: "parent", kind: "root", name: "Parent", parentId: null, iconKey: null, colorKey: null },
    { id: "child", kind: "tag", name: "Child", parentId: "parent", iconKey: null, colorKey: null },
  ];
  const seriesFolders = vi.fn().mockResolvedValue([]);
  const options: BrowserOptions = { view: { kind: "classification", classificationId: "parent" }, classifications: entries, folderShelfApi: { seriesFolders } };
  vi.mocked(gateway.listAssets).mockImplementation(async query => ({ items: query.limit === 1 ? [asset(7)] : [], nextCursor: null }));
  const { rerender } = renderBrowser(gateway, options);
  const card = screen.getByRole("button", { name: "Child 폴더 열기" });
  await waitFor(() => expect(card.querySelector("img")).toHaveAttribute("src", expect.stringContaining("asset-7")));
  const image = card.querySelector("img");
  let finishFolders!: (value: []) => void;
  let finishFallback!: (value: AssetPage) => void;
  seriesFolders.mockReturnValueOnce(new Promise(resolve => { finishFolders = resolve; }));
  vi.mocked(gateway.listAssets).mockImplementation(query => query.limit === 1
    ? new Promise(resolve => { finishFallback = resolve; })
    : Promise.resolve({ items: [], nextCursor: null }));
  rerender(browserElement(gateway, { ...options, refreshVersion: 1 }));
  expect(card.querySelector("img")).toBe(image);
  await act(async () => finishFolders([]));
  expect(card.querySelector("img")).toBe(image);
  await act(async () => finishFallback({ items: [], nextCursor: null }));
  expect(card.querySelector("img")).toBeNull();
});


it("renders a known folder cover immediately on A → leaf B → A and after remount, including failed reads", async () => {
  const gateway = createGateway();
  const entries: ClassificationEntry[] = [
    { id: "f2-a", kind: "root", name: "A", parentId: null, iconKey: null, colorKey: null },
    { id: "f2-child", kind: "tag", name: "Child", parentId: "f2-a", iconKey: null, colorKey: null },
    { id: "f2-b", kind: "root", name: "B", parentId: null, iconKey: null, colorKey: null },
  ];
  const seriesFolders = vi.fn().mockResolvedValue([{ classificationId: "f2-child", thumbnailAssetId: "f2-cover" }]);
  const options: BrowserOptions = { view: { kind: "classification", classificationId: "f2-a" }, classifications: entries, folderShelfApi: { seriesFolders } };
  const view = renderBrowser(gateway, options);
  const card = () => screen.getByRole("button", { name: "Child 폴더 열기" });
  await waitFor(() => expect(card().querySelector("img")).toHaveAttribute("src", expect.stringContaining("f2-cover")));
  view.rerender(browserElement(gateway, { ...options, view: { kind: "classification", classificationId: "f2-b" } }));
  let fail!: (error: Error) => void;
  seriesFolders.mockReturnValueOnce(new Promise((_, reject) => { fail = reject; }));
  vi.mocked(gateway.listAssets).mockImplementation(query => query.limit === 1
    ? Promise.reject(new Error("offline")) : Promise.resolve({ items: [], nextCursor: null }));
  view.rerender(browserElement(gateway, options));
  expect(card().querySelector("img")).toHaveAttribute("src", expect.stringContaining("f2-cover"));
  expect(card()).not.toHaveTextContent("폴더 이미지 없음");
  await act(async () => fail(new Error("offline")));
  expect(card().querySelector("img")).toHaveAttribute("src", expect.stringContaining("f2-cover"));
  expect(card()).not.toHaveTextContent("폴더 이미지 없음");
  view.unmount();
  seriesFolders.mockReturnValue(new Promise(() => {}));
  renderBrowser(gateway, options);
  expect(card().querySelector("img")).toHaveAttribute("src", expect.stringContaining("f2-cover"));
  expect(card()).not.toHaveTextContent("폴더 이미지 없음");
});

it("publishes each folder cover progressively and labels only confirmed empty folders as none", async () => {
  const gateway = createGateway();
  const entries: ClassificationEntry[] = [
    { id: "f2-parent", kind: "root", name: "Parent", parentId: null, iconKey: null, colorKey: null },
    ...["fast", "slow", "empty", "failed"].map(id => ({ id, kind: "tag" as const, name: id, parentId: "f2-parent", iconKey: null, colorKey: null })),
  ];
  let finish!: (page: AssetPage) => void;
  vi.mocked(gateway.listAssets).mockImplementation(query => {
    if (query.limit !== 1) return Promise.resolve({ items: [], nextCursor: null });
    if (query.classificationId === "slow") return new Promise(resolve => { finish = resolve; });
    if (query.classificationId === "failed") return Promise.reject(new Error("offline"));
    return Promise.resolve({ items: query.classificationId === "fast" ? [asset(7)] : [], nextCursor: null });
  });
  renderBrowser(gateway, { view: { kind: "classification", classificationId: "f2-parent" }, classifications: entries, folderShelfApi: { seriesFolders: vi.fn().mockResolvedValue([]) } });
  const card = (name: string) => screen.getByRole("button", { name: `${name} 폴더 열기` });
  expect(card("slow")).not.toHaveTextContent("폴더 이미지 없음");
  await waitFor(() => expect(card("fast").querySelector("img")).toHaveAttribute("src", expect.stringContaining("asset-7")));
  expect(card("empty")).toHaveTextContent("폴더 이미지 없음");
  expect(card("slow")).not.toHaveTextContent("폴더 이미지 없음");
  expect(card("failed")).not.toHaveTextContent("폴더 이미지 없음");
  await act(async () => finish({ items: [asset(8)], nextCursor: null }));
  expect(card("slow").querySelector("img")).toHaveAttribute("src", expect.stringContaining("asset-8"));
});

it("keeps the painted folder image until its replacement loads", async () => {
  const gateway = createGateway();
  const entries: ClassificationEntry[] = [
    { id: "swap-parent", kind: "root", name: "Parent", parentId: null, iconKey: null, colorKey: null },
    { id: "swap-child", kind: "tag", name: "Child", parentId: "swap-parent", iconKey: null, colorKey: null },
  ];
  const seriesFolders = vi.fn().mockResolvedValue([{ classificationId: "swap-child", thumbnailAssetId: "swap-a" }]);
  const options: BrowserOptions = { view: { kind: "classification", classificationId: "swap-parent" }, classifications: entries, folderShelfApi: { seriesFolders } };
  const view = renderBrowser(gateway, options);
  const card = screen.getByRole("button", { name: "Child 폴더 열기" });
  const first = await waitFor(() => { const image = card.querySelector("img")!; expect(image).toHaveAttribute("src", expect.stringContaining("swap-a")); return image; });
  fireEvent.load(first);
  seriesFolders.mockResolvedValue([{ classificationId: "swap-child", thumbnailAssetId: "swap-b" }]);
  view.rerender(browserElement(gateway, { ...options, refreshVersion: 1 }));
  const next = await waitFor(() => { const image = card.querySelector<HTMLImageElement>('[data-stable-image-loading="true"]')!; expect(image).toHaveAttribute("src", expect.stringContaining("swap-b")); return image; });
  expect(first).toBeVisible();
  fireEvent.load(next);
  expect(next).toBeVisible();
  expect(first).toHaveAttribute("aria-hidden", "true");
});


it("keeps every displayed cover when a large active shelf exceeds the revisit cache limit", async () => {
  const gateway = createGateway();
  const entries: ClassificationEntry[] = [
    { id: "large-parent", kind: "root", name: "Parent", parentId: null, iconKey: null, colorKey: null },
    ...Array.from({ length: 257 }, (_, index) => ({ id: `large-${index}`, kind: "tag" as const, name: `Child ${index}`, parentId: "large-parent", iconKey: null, colorKey: null })),
  ];
  renderBrowser(gateway, { view: { kind: "classification", classificationId: "large-parent" }, classifications: entries,
    folderShelfApi: { seriesFolders: vi.fn().mockResolvedValue(entries.slice(1).map(child => ({ classificationId: child.id, thumbnailAssetId: `cover-${child.id}` }))) } });
  await waitFor(() => expect(screen.getByRole("button", { name: "Child 256 폴더 열기" }).querySelector("img")).toHaveAttribute("src", expect.stringContaining("cover-large-256")));
  expect(screen.getByRole("button", { name: "Child 0 폴더 열기" }).querySelector("img")).toHaveAttribute("src", expect.stringContaining("cover-large-0"));
});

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

  it("shows the ranked images in rank order with the badge, query and count, without paging or sort", async () => {
    const user = userEvent.setup();
    const search = vi.fn().mockResolvedValue({ route: "cosine", assetIds: ["asset-2", "asset-0", "gone", "asset-1"], precise: true });
    const gateway = describedGateway(search);
    renderRanked(gateway);
    await screen.findByRole("option", { name: "asset-2.png" });
    expect(tileNames()).toEqual(["asset-2.png", "asset-0.png", "asset-1.png"]);
    expect(search).toHaveBeenCalledExactlyOnceWith("눈 내리는 겨울", 200);
    expect(gateway.refreshAssets).toHaveBeenCalledWith(expect.objectContaining({ classificationId: null, albumId: null, collectionId: null, unclassifiedOnly: false, mediaKind: null }), ["asset-2", "asset-0", "gone", "asset-1"]);
    expect(gateway.listAssets).not.toHaveBeenCalledWith(expect.objectContaining({ limit: expect.any(Number), after: null }));
    const header = screen.getByRole("toolbar", { name: "자산 도구" });
    expect(within(header).getByText("이미지 내용")).toHaveClass("ui-badge");
    expect(within(header).getByRole("heading", { name: "눈 내리는 겨울" })).toBeVisible();
    expect(within(header).getByText("관련도순 · 상위 3장")).toBeVisible();
    // Rank order, not date groups.
    expect(document.querySelector(".asset-gallery__date")).toBeNull();
    await user.click(within(header).getByRole("button", { name: "보기" }));
    expect(screen.getByRole("radiogroup", { name: "배치" })).toBeVisible();
    expect(screen.queryByRole("radiogroup", { name: "정렬" })).not.toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "날짜 구분" })).toBeDisabled();
  });

  it("reuses the palette's answer for the same query", async () => {
    const search = vi.fn().mockResolvedValue({ route: "tags", assetIds: ["asset-1"], precise: true });
    const gateway = describedGateway(search);
    const { searchDescription } = await import("./descriptionSearch");
    await searchDescription(search, "눈 내리는 겨울 ");
    renderRanked(gateway);
    await screen.findByRole("option", { name: "asset-1.png" });
    expect(search).toHaveBeenCalledOnce();
  });

  it("검색 해제 leaves the result state through the caller", async () => {
    const user = userEvent.setup();
    const onExit = vi.fn();
    renderRanked(describedGateway(vi.fn().mockResolvedValue({ route: "cosine", assetIds: ["asset-0"], precise: true })), onExit);
    await screen.findByRole("option", { name: "asset-0.png" });
    await user.click(screen.getByRole("button", { name: "검색 해제" }));
    expect(onExit).toHaveBeenCalledOnce();
  });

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

  it("shows the empty line without a filter reset", async () => {
    renderRanked(describedGateway(vi.fn().mockResolvedValue({ route: "cosine", assetIds: [], precise: true })));
    expect(await screen.findByText("검색 결과 없음")).toBeVisible();
    expect(screen.queryByRole("button", { name: "필터 초기화" })).toBeNull();
  });

  it("answers no match from the gate with a button that opens the forced view, which ranks anyway", async () => {
    const user = userEvent.setup();
    const search = vi.fn(async (_query: string, _limit?: number, force?: boolean) => force
      ? { route: "cosine" as const, assetIds: ["asset-1", "asset-0"], precise: false }
      : { route: "noMatch" as const, assetIds: [], precise: false });
    const gateway = describedGateway(search);
    const onViewChange = vi.fn();
    const gated: AssetView = { kind: "description_search", query: "ㅁㄴㅇㄹ" };
    const { rerenderView } = renderRanked(gateway, vi.fn(), gated, onViewChange);
    expect(await screen.findByText("검색 결과 없음")).toBeVisible();
    expect(search).toHaveBeenCalledExactlyOnceWith("ㅁㄴㅇㄹ", 200);
    expect(gateway.refreshAssets).not.toHaveBeenCalled();
    expect(screen.queryByText(/관련도순/)).toBeNull();
    await user.click(screen.getByRole("button", { name: "그래도 가장 비슷한 그림 보기" }));
    expect(onViewChange).toHaveBeenCalledExactlyOnceWith({ kind: "description_search", query: "ㅁㄴㅇㄹ", force: true });
    // The forced view is its own view (back returns to the gated one): it asks with force and shows normal results.
    rerenderView({ kind: "description_search", query: "ㅁㄴㅇㄹ", force: true });
    // The gated answer stays painted until the forced one arrives (no flash).
    expect(screen.getByText("검색 결과 없음")).toBeVisible();
    await screen.findByRole("option", { name: "asset-1.png" });
    expect(tileNames()).toEqual(["asset-1.png", "asset-0.png"]);
    expect(search).toHaveBeenLastCalledWith("ㅁㄴㅇㄹ", 200, true);
    expect(screen.getByText("관련도순 · 상위 2장")).toBeVisible();
    expect(screen.queryByRole("button", { name: "그래도 가장 비슷한 그림 보기" })).toBeNull();
    // Back to the gated view: both answers are cached separately, so nothing is asked again.
    rerenderView(gated);
    expect(await screen.findByRole("button", { name: "그래도 가장 비슷한 그림 보기" })).toBeVisible();
    expect(search).toHaveBeenCalledTimes(2);
  });

  it("offers no forced view for an ordinary empty answer", async () => {
    renderRanked(describedGateway(vi.fn().mockResolvedValue({ route: "cosine", assetIds: [], precise: false })));
    expect(await screen.findByText("검색 결과 없음")).toBeVisible();
    expect(screen.queryByRole("button", { name: "그래도 가장 비슷한 그림 보기" })).toBeNull();
  });

  it("shows one error message with 다시 시도, and retrying asks again", async () => {
    const user = userEvent.setup();
    const search = vi.fn().mockRejectedValueOnce(new Error("모델이 없습니다")).mockResolvedValueOnce({ route: "cosine", assetIds: ["asset-1"], precise: true });
    renderRanked(describedGateway(search));
    expect(await screen.findByText("내용 검색을 할 수 없습니다: 모델이 없습니다")).toBeVisible();
    expect(screen.getAllByText(/내용 검색을 할 수 없습니다/)).toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(await screen.findByRole("option", { name: "asset-1.png" })).toBeInTheDocument();
    expect(search).toHaveBeenCalledTimes(2);
  });

  it("reports an unavailable search without a gateway method", async () => {
    renderRanked(describedGateway(undefined));
    expect(await screen.findByText("내용 검색을 할 수 없습니다: 이 환경에서는 지원하지 않습니다.")).toBeVisible();
  });
});

describe("search and filter swap", () => {
  const descriptor = Object.getOwnPropertyDescriptor(document, "startViewTransition");
  let transitions: { update: () => void; finish(): void }[];
  beforeEach(() => {
    transitions = [];
    Object.defineProperty(document, "startViewTransition", { configurable: true, value: (update: () => void) => {
      let finish!: () => void; const finished = new Promise<void>(resolve => { finish = resolve; });
      transitions.push({ update, finish: () => finish() });
      return { ready: Promise.resolve(), finished, updateCallbackDone: Promise.resolve(), skipTransition: vi.fn() };
    } });
  });
  afterEach(async () => {
    const { clearAutoTagFilter } = await import("../autotags/autoTagFilter");
    clearAutoTagFilter();
    if (descriptor) Object.defineProperty(document, "startViewTransition", descriptor); else Reflect.deleteProperty(document, "startViewTransition");
  });
  const names = () => screen.queryAllByRole("option").filter(option => option.hasAttribute("data-asset-id")).map(option => option.getAttribute("aria-label"));
  /** Old results stay until the browser has its old snapshot; the new page commits once, in the callback. */
  async function expectSwap(oldName: string, newNames: string[], results: () => HTMLElement) {
    await waitFor(() => expect(transitions).toHaveLength(1));
    expect(names()).toContain(oldName);
    expect(document.documentElement).toHaveAttribute("data-view-swap", "rise");
    expect(results()).toHaveAttribute("data-view-swap-target");
    act(() => transitions[0].update());
    expect(names()).toEqual(newNames);
    await act(async () => transitions[0].finish());
    expect(document.documentElement).not.toHaveAttribute("data-view-swap");
    expect(results()).not.toHaveAttribute("data-view-swap-target");
    expect(transitions).toHaveLength(1);
  }

  it("검색 해제 from 내용 검색 back to the same place swaps the results once", async () => {
    const gateway = createGateway({ items: [asset(9)], nextCursor: null });
    gateway.searchByDescription = vi.fn().mockResolvedValue({ route: "cosine", assetIds: ["asset-0"], precise: true });
    gateway.refreshAssets = vi.fn(async (_query, ids: string[]) => [asset(0)].filter(item => ids.includes(item.id)));
    const element = (view: AssetView) => <LibraryProvider gateway={gateway}>{withWorkspaceChrome(<AssetBrowser galleryLayout="justified" view={view} classifications={classifications} sort="newest" metadataVisible={false} privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} />)}</LibraryProvider>;
    const view = render(element({ kind: "description_search", query: "눈" }));
    await screen.findByRole("option", { name: "asset-0.png" });
    expect(transitions).toHaveLength(0);
    view.rerender(element({ kind: "classification", classificationId: null }));
    await expectSwap("asset-0.png", ["asset-9.png"], () => view.container.querySelector(".asset-browser__results")!);
  });

  it("adding and clearing a 자동 태그 filter swaps the results, keeping the shown ones until each commit", async () => {
    const { applyAutoTagFilter, clearAutoTagFilter } = await import("../autotags/autoTagFilter");
    const gateway = createGateway({ items: [asset(0)], nextCursor: null });
    gateway.listAssets = vi.fn(async query => ({ items: [query.autoTags ? asset(5) : asset(0)], nextCursor: null }));
    const memory: AssetNavigationMemory = new Map();
    const view = renderBrowser(gateway, { navigationMemory: memory });
    await screen.findByRole("option", { name: "asset-0.png" });
    const results = () => view.container.querySelector<HTMLElement>(".asset-browser__results")!;
    act(() => applyAutoTagFilter("cat"));
    await expectSwap("asset-0.png", ["asset-5.png"], results);
    transitions.length = 0;
    // Clearing returns to a query remembered in navigation memory: the filtered results still stay
    // until the swap instead of cutting to the remembered snapshot.
    act(() => clearAutoTagFilter());
    expect(names()).toEqual(["asset-5.png"]);
    await expectSwap("asset-5.png", ["asset-0.png"], results);
  });

  it("without the browser API commits at once and, under reduced motion, does not move", async () => {
    Reflect.deleteProperty(document, "startViewTransition");
    vi.stubGlobal("matchMedia", () => ({ matches: true, addEventListener() {}, removeEventListener() {} }));
    const animate = vi.fn();
    Object.defineProperty(HTMLElement.prototype, "animate", { configurable: true, value: animate });
    try {
      const { applyAutoTagFilter } = await import("../autotags/autoTagFilter");
      const gateway = createGateway({ items: [asset(0)], nextCursor: null });
      gateway.listAssets = vi.fn(async query => ({ items: [query.autoTags ? asset(5) : asset(0)], nextCursor: null }));
      renderBrowser(gateway);
      await screen.findByRole("option", { name: "asset-0.png" });
      act(() => applyAutoTagFilter("cat"));
      await screen.findByRole("option", { name: "asset-5.png" });
      expect(animate.mock.calls.some(([frames]) => JSON.stringify(frames).includes("translateY(8px)"))).toBe(false);
    } finally { delete (HTMLElement.prototype as Partial<HTMLElement>).animate; vi.unstubAllGlobals(); }
  });
});

describe("hover prefetch of a plain folder", () => {
  afterEach(() => resetFolderPrefetch());
  it("switches to the prefetched folder without reading its first page again", async () => {
    const gateway = createGateway({ items: [asset(0), asset(1)], nextCursor: null });
    const folders: ClassificationEntry[] = [
      { id: "a", kind: "tag", name: "A", parentId: null, iconKey: null, colorKey: null },
      { id: "b", kind: "tag", name: "B", parentId: null, iconKey: null, colorKey: null },
    ];
    const from: AssetView = { kind: "classification", classificationId: "a" }, to: AssetView = { kind: "classification", classificationId: "b" };
    const view = renderBrowser(gateway, { view: from, classifications: folders });
    await screen.findByRole("option", { name: "asset-0.png" });
    const pageReads = () => vi.mocked(gateway.listAssets).mock.calls.filter(([query]) => query.classificationId === "b" && query.limit > 1).length;
    vi.mocked(gateway.listAssets).mockResolvedValueOnce({ items: [asset(3)], nextCursor: null });
    const reads = planFolderPrefetch(to, { current: from, gateway, series: [], classifications: folders, sort: "newest" });
    expect(reads).toHaveLength(1);
    await Promise.all(reads!);
    expect(pageReads()).toBe(1);
    vi.mocked(gateway.listAssets).mockResolvedValue({ items: [asset(7)], nextCursor: null });
    view.rerender(browserElement(gateway, { view: to, classifications: folders }));
    // The prefetched page is what the switch shows; nothing read the page again.
    expect(await screen.findByRole("option", { name: "asset-3.png" })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: "asset-7.png" })).not.toBeInTheDocument();
    expect(pageReads()).toBe(1);
    expect(planFolderPrefetch(to, { current: to, gateway, series: [], classifications: folders, sort: "newest" })).toBeNull();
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

  it("creates a missing group 기타 through the existing extras API before assigning", async () => {
    vi.spyOn(characterApi, "characterAssignSuggestions").mockResolvedValue([]);
    const move = vi.spyOn(characterApi, "moveAssetsToCharacters").mockResolvedValue(1);
    const ensure = vi.spyOn(characterExtrasApi, "ensure").mockResolvedValue(groupExtras);
    renderBrowser(createGateway({ items: [asset(0)], nextCursor: null }), { ...characterProps, characterExtras: [], classifications: folders, view: { kind: "classification", classificationId: "plain" } });
    const picker = await openPicker("selection");
    fireEvent.click(within(within(picker).getByRole("group", { name: "야니네코" })).getByRole("option", { name: /^기타 · (그룹|시리즈) ·/ }));
    await waitFor(() => expect(ensure).toHaveBeenCalledExactlyOnceWith("series", "group"));
    await waitFor(() => expect(move).toHaveBeenCalledExactlyOnceWith([{ targetId: groupExtras.id, expectedFingerprint: groupExtras.fingerprint }], ["asset-0"]));
  });

  it.each([
    ["outside folder", { kind: "classification", classificationId: "outside" } as AssetView, folders],
    ["non-folder view", { kind: "unsorted" } as AssetView, folders],
    ["originals ID", { kind: "classification", classificationId: "plain" } as AssetView, [folder("lakomics-originals", null), folder("series", "lakomics-originals"), folder("plain", "series")]],
    ["originals name", { kind: "classification", classificationId: "plain" } as AssetView, [folder("original-root", null, "오리지널"), folder("series", "original-root"), folder("plain", "series")]],
  ])("keeps the %s picker global without 기타 rows", async (_name, view, classifications) => {
    vi.spyOn(characterApi, "characterAssignSuggestions").mockResolvedValue([]);
    renderBrowser(createGateway({ items: [asset(0)], nextCursor: null }), { ...characterProps, classifications, view });
    const picker = await openPicker("selection");
    expect(screen.queryByRole("button", { name: /범위 빼기/ })).not.toBeInTheDocument();
    expect(within(picker).queryByRole("option", { name: /^기타 · (그룹|시리즈) ·/ })).not.toBeInTheDocument();
    expect(within(picker).getByRole("option", { name: /다른 캐릭터/ })).toBeInTheDocument();
    expect(within(picker).getByRole("option", { name: /히나/ })).toBeInTheDocument();
  });
});

it("shows an artist page in one step: no gallery until the artist detail (with its 다시보기 section) has arrived", async () => {
  const gateway = createGateway({ items: [asset(0)], nextCursor: null });
  let resolveDetail!: (value: unknown) => void;
  const detail = { summary: { id: "artist:moon", label: "달그림자", displayName: null, keys: [], assetCount: 1, pinned: false, hidden: false, reposter: false, firstSavedAt: null, lastSavedAt: null },
    members: [], assignments: [], sources: [], mergeSuggestions: [], onThisDay: { total: 3, assetIds: [], yearsAgo: 2, localDate: "2024-10-13" }, longUnseen: null };
  gateway.artists = new Proxy({ detail: vi.fn(() => new Promise(resolve => { resolveDetail = resolve; })) }, {
    get: (target, key) => key in target ? (target as Record<PropertyKey, unknown>)[key] : vi.fn().mockResolvedValue(null),
  }) as unknown as LibraryGateway["artists"];
  renderBrowser(gateway, { view: { kind: "creator", creatorKey: "artist:moon" } });
  // The page itself is read first, yet the gallery waits: the intro would otherwise grow under it.
  await waitFor(() => expect(gateway.listAssets).toHaveBeenCalled());
  await act(async () => { await Promise.resolve(); });
  expect(screen.queryByRole("option", { name: "asset-0.png" })).toBeNull();
  expect(screen.getByLabelText("자산을 불러오는 중")).toBeInTheDocument();
  await act(async () => resolveDetail(detail));
  expect(await screen.findByRole("option", { name: "asset-0.png" })).toBeInTheDocument();
  expect(screen.getByRole("region", { name: "다시보기" })).toBeInTheDocument();
});
