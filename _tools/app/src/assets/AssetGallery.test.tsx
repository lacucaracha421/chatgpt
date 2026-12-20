import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AssetSummary } from "../library/types";
import { AssetGallery } from "./AssetGallery";
import { GalleryViewMenu } from "./GalleryViewMenu";
import { useState } from "react";
const mediaBridge = vi.hoisted(() => ({ invoke: vi.fn().mockResolvedValue(undefined) }));
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...await original<typeof import("@tauri-apps/api/core")>(),
  invoke: mediaBridge.invoke,
}));

// Width 840 rounds to 848; six square items, 6px gaps, one date heading.
beforeEach(() => Object.defineProperties(HTMLElement.prototype, {
  offsetWidth: { configurable: true, get: () => 900 }, clientWidth: { configurable: true, get: () => 840 }, offsetHeight: { configurable: true, get: () => 600 }, clientHeight: { configurable: true, get: () => 600 },
  setPointerCapture: { configurable: true, value: vi.fn() },
}));
afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("AssetGallery", () => {
  it("selects a focused masonry asset with Space", async () => {
    const select = vi.fn();
    render(<AssetGallery layout="masonry" items={[asset(0)]} onSelectionGesture={select} />);
    fireEvent.keyDown(await screen.findByRole("option", { name: "asset-0.png" }), { key: " " });
    expect(select).toHaveBeenCalledWith(expect.objectContaining({ id: "asset-0" }), { toggle: true, range: false });
  });
  it("routes favorite and trash shortcuts for a focused asset", async () => {
    const favorite = vi.fn();
    const trash = vi.fn();
    render(<AssetGallery layout="masonry" items={[asset(0)]} focusAssetId="asset-0" onToggleFavorite={favorite} onDeleteSelection={trash} />);
    const tile = await screen.findByRole("option", { name: "asset-0.png" });
    fireEvent.keyDown(tile, { key: "f" });
    fireEvent.keyDown(tile, { key: "Delete" });
    expect(favorite).toHaveBeenCalledWith(expect.objectContaining({ id: "asset-0" }));
    expect(trash).toHaveBeenCalledOnce();
  });
  it("bounds masonry DOM and loads the next page only near the displayed end", async () => {
    const next = vi.fn();
    const { container } = render(<AssetGallery layout="masonry" metadataVisible items={Array.from({ length: 50_000 }, (_, index) => asset(index))} hasNextPage onLoadNextPage={next} />);
    expect(await screen.findByRole("option", { name: "asset-0.png" })).toBeInTheDocument();
    expect(screen.getAllByRole("option").length).toBeLessThan(100);
    expect(next).not.toHaveBeenCalled();
    const scroll = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    const height = Number.parseFloat((container.querySelector(".asset-gallery__virtual-space") as HTMLElement).style.height);
    scroll.scrollTop = height - 650;
    fireEvent.scroll(scroll);
    await waitFor(() => expect(next).toHaveBeenCalled());
    expect(screen.getAllByRole("option").length).toBeLessThan(100);
  });

  it("focuses on plain click, selects with Ctrl or Shift, and opens on double click or Enter", async () => {
    const user = userEvent.setup(); const focus = vi.fn(); const select = vi.fn(); const open = vi.fn();
    render(<AssetGallery items={[asset(0)]} selectedAssetIds={new Set()} focusAssetId="asset-0" targetRowHeight={180} onFocusAsset={focus} onSelectionGesture={select} onOpen={open} />);
    const tile = await screen.findByRole("option", { name: "asset-0.png" });
    await user.click(tile); expect(focus).toHaveBeenCalledWith(expect.objectContaining({ id: "asset-0" })); expect(select).not.toHaveBeenCalled(); expect(open).not.toHaveBeenCalled();
    fireEvent.click(tile, { ctrlKey: true }); expect(select).toHaveBeenLastCalledWith(expect.objectContaining({ id: "asset-0" }), { toggle: true, range: false });
    fireEvent.click(tile, { shiftKey: true }); expect(select).toHaveBeenLastCalledWith(expect.objectContaining({ id: "asset-0" }), { toggle: false, range: true });
    await user.dblClick(tile); expect(open).toHaveBeenCalledWith(expect.objectContaining({ id: "asset-0" }));
    fireEvent.keyDown(tile, { key: "Enter" }); expect(open).toHaveBeenCalledTimes(2);
  });

  it("waits for the original image to decode before replacing a quick preview", async () => {
    vi.useFakeTimers();
    let finishDecode!: () => void;
    class DecodingImage {
      src = "";
      decode = vi.fn(() => new Promise<void>((resolve) => { finishDecode = resolve; }));
    }
    vi.stubGlobal("Image", DecodingImage);
    render(<AssetGallery items={[asset(0)]} />);
    fireEvent.pointerEnter(screen.getByRole("button", { name: "asset-0.png 빠른 확대 미리보기" }));
    act(() => vi.advanceTimersByTime(150));
    expect(screen.queryByRole("img", { name: "asset-0.png 빠른 미리보기" })).not.toBeInTheDocument();

    await act(async () => finishDecode());
    expect(screen.getByRole("img", { name: "asset-0.png 빠른 미리보기" })).toBeVisible();
  });

  it("arms a pointer drag with the selected set or only the unselected tile", async () => {
    const onPointerDragStart = vi.fn();
    render(<AssetGallery
      items={[asset(0), asset(1), asset(2)]}
      selectedAssetIds={new Set(["asset-0", "asset-1"])}
      onPointerDragStart={onPointerDragStart}
    />);

    fireEvent.pointerDown(await screen.findByRole("option", { name: "asset-0.png" }), { button: 0, pointerId: 7, clientX: 10, clientY: 10 });
    expect(onPointerDragStart).toHaveBeenLastCalledWith(
      { kind: "assets", assetIds: ["asset-0", "asset-1"] },
      expect.objectContaining({ pointerId: 7 }),
    );

    fireEvent.pointerDown(screen.getByRole("option", { name: "asset-2.png" }), { button: 0, pointerId: 8, clientX: 20, clientY: 20 });
    expect(onPointerDragStart).toHaveBeenLastCalledWith(
      { kind: "assets", assetIds: ["asset-2"] },
      expect.objectContaining({ pointerId: 8 }),
    );
  });

  it("versions video posters and scrub frames with the content revision", () => {
    vi.useFakeTimers();
    render(<AssetGallery items={[{ ...videoAsset(0), thumbnailRevision: "42" }]} />);
    const tile = screen.getByRole("option", { name: "video-0.webm" }).querySelector(".video-tile")!;
    expect(tile.querySelector("img")).toHaveAttribute("src", "http://lakomics.localhost/thumbnail/video-0/v42");
    fireEvent.pointerEnter(tile);
    act(() => vi.advanceTimersByTime(200));
    // Starting playback holds the poster; frames are cycled no more underneath the video.
    expect(tile.querySelector("img")).toHaveAttribute("src", "http://lakomics.localhost/thumbnail/video-0/v42");
    const slider = tile.querySelector(".video-tile__scrub")!;
    vi.spyOn(slider, "getBoundingClientRect").mockReturnValue({ left: 0, width: 100, top: 0, right: 100, bottom: 6, height: 6, x: 0, y: 0, toJSON: () => ({}) });
    fireEvent.pointerDown(slider, { pointerId: 1, clientX: 50 });
    const pending = tile.querySelector<HTMLImageElement>("[data-stable-image-pending]");
    if (pending) fireEvent.load(pending);
    expect(screen.getByRole("img", { name: "video-0.webm" })).toHaveAttribute("src", "http://lakomics.localhost/scrub-frame/video-0/5/v42");
  });

  it("masks every tile with a skeleton and drops quick previews in privacy mode", async () => {
    render(<AssetGallery items={[asset(0), videoAsset(1)]} privacyMode />);

    await screen.findByRole("option", { name: "asset-0.png" });
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(screen.getAllByRole("status", { name: "비공개 모드" })).toHaveLength(2);
    expect(screen.queryByRole("button", { name: "asset-0.png 빠른 확대 미리보기" })).not.toBeInTheDocument();
  });

  it("loads the next page when scrolled deep into the reserved range", async () => {
    const onLoadNextPage = vi.fn();
    const { container } = render(
      <AssetGallery
        items={Array.from({ length: 160 }, (_, index) => asset(index))}
        totalCount={100000}
        hasNextPage
        onLoadNextPage={onLoadNextPage}
      />,
    );
    await waitFor(() =>
      expect(container.querySelector(".asset-gallery__virtual-space")).toBeInTheDocument(),
    );
    expect(onLoadNextPage).not.toHaveBeenCalled();

    const scroller = container.querySelector(".asset-gallery__scroll") as HTMLElement;
    scroller.scrollTop = 20000;
    fireEvent.scroll(scroller);

    await waitFor(() => expect(onLoadNextPage).toHaveBeenCalled());
  });

});

function asset(index: number): AssetSummary { return { id: `asset-${index}`, title: null, originalName: `asset-${index}.png`, byteSize: 1, width: 200, height: 200, collectedAt: "2026-07-30T00:00:00Z", favorite: false, sourceUrl: null, sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null, importBatchId: null, originalModifiedAt: null, media: { kind: "image" } }; }
function videoAsset(index: number): AssetSummary { return { ...asset(index), id: `video-${index}`, originalName: `video-${index}.webm`, media: { kind: "video", durationMs: 10_000, preparationState: "ready", scrubFrameCount: 10 } }; }

it("keeps painted asset cells and images mounted when N, layout and width change", async () => {
  let resize: ResizeObserverCallback | undefined;
  vi.stubGlobal("ResizeObserver", class {
    constructor(private readonly callback: ResizeObserverCallback) {}
    observe(element: HTMLElement) { if (element.classList.contains("asset-gallery__scroll")) resize = this.callback; }
    disconnect() {} unobserve() {}
  });
  const items = Array.from({ length: 12 }, (_, index) => asset(index));
  function Harness() {
    const [layout, setLayout] = useState<"masonry" | "justified">("masonry");
    return <><GalleryViewMenu galleryLayout={layout} onGalleryLayoutChange={setLayout} thumbnailRowHeight={180} onThumbnailRowHeightChange={vi.fn()} />
      <AssetGallery layout={layout} items={items} groupDates={false} /></>;
  }
  const { container } = render(<Harness />);
  const cell = screen.getByRole("option", { name: "asset-0.png" });
  const image = cell.querySelector("img");
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "보기" }));
  fireEvent.change(screen.getByRole("slider", { name: "한 줄에" }), { target: { value: "9" } });
  expect(container.querySelector(".asset-gallery")).toHaveAttribute("data-per-row", "9");
  expect(new Set([...container.querySelectorAll<HTMLElement>("[data-gallery-cell]")].map(tile => tile.style.left)).size).toBe(9);
  expect(screen.getByRole("option", { name: "asset-0.png" })).toBe(cell);
  expect(cell.querySelector("img")).toBe(image);
  await user.click(screen.getByRole("radio", { name: "같은 높이" }));
  expect(screen.getByRole("option", { name: "asset-0.png" })).toBe(cell);
  expect(cell.querySelector("img")).toBe(image);
  expect(container.querySelector(".asset-gallery")).toHaveClass("asset-gallery--justified");
  const oldHeight = cell.style.height;
  act(() => resize?.([{ contentRect: { width: 600, height: 600 } } as ResizeObserverEntry], {} as ResizeObserver));
  expect(cell.style.height).not.toBe(oldHeight);
  expect(screen.getByRole("option", { name: "asset-0.png" })).toBe(cell);
  expect(cell.querySelector("img")).toBe(image);
});

it("never paints a supplied filename or creator caption, even on hover", () => {
  const item = { ...asset(0), creatorName: "Visible only in info" };
  render(<AssetGallery layout="masonry" items={[item]} captionLabel={() => "Creator caption"} />);
  const tile = screen.getByRole("option", { name: "asset-0.png" });
  fireEvent.pointerOver(tile);
  expect(tile).toHaveAttribute("aria-description", expect.stringContaining("Creator caption"));
  expect(tile.querySelector(".asset-gallery__metadata")).toBeNull();
  expect(screen.queryByText("Creator caption")).toBeNull();
});

it.each([false,true])('NSFW filters each tile without media requests; privacy=%s',async privacy=>{
  const {PrivacyProvider}=await import('../privacy/PrivacyContext');
  const items=[{...asset(0),contentRating:'g' as const},{...asset(1),contentRating:'s' as const},{...asset(2),contentRating:'q' as const},{...asset(3),contentRating:'e' as const},asset(4),videoAsset(5)];
  const {container}=render(<PrivacyProvider privacyMode={privacy} setPrivacyMode={vi.fn()} nsfwFilter><AssetGallery layout="masonry" items={items}/></PrivacyProvider>);
  expect(container.querySelectorAll('[data-asset-id]')).toHaveLength(6);
  expect(container.querySelectorAll('img[src]')).toHaveLength(privacy?0:1);
  expect(container.querySelector('video[src]')).toBeNull();
  expect(container.querySelectorAll('.privacy-mask')).toHaveLength(privacy?6:5);
});
