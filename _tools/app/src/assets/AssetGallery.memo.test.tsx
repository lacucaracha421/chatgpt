import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AssetSummary } from "../library/types";
import { AssetGallery } from "./AssetGallery";
import * as mediaUrl from "./mediaUrl";
function asset(index: number): AssetSummary {
  return {
    id: `asset-${index}`, title: null, originalName: `asset-${index}.png`, byteSize: 1,
    width: 200, height: 200, collectedAt: "2026-09-01T00:00:00Z", favorite: false,
    sourceUrl: null, sourcePublishedAt: null, creatorName: null, creatorHandle: null,
    creatorUrl: null, importSource: null, importBatchId: null, originalModifiedAt: null,
    media: { kind: "image" }, thumbnailRevision: "r1",
  };
}

beforeEach(() => {
  Object.defineProperties(HTMLElement.prototype, {
    offsetWidth: { configurable: true, get: () => 900 }, clientWidth: { configurable: true, get: () => 840 },
    offsetHeight: { configurable: true, get: () => 600 }, clientHeight: { configurable: true, get: () => 600 },
  });
  vi.stubGlobal("ResizeObserver", class { observe() {} unobserve() {} disconnect() {} });
});
afterEach(() => { cleanup(); localStorage.clear(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

describe.each(["masonry", "justified"] as const)("%s tile memoization", layout => {
  it("uses current callbacks and drag selection when an unchanged tile skips rendering", () => {
    const thumbnail = vi.spyOn(mediaUrl, "assetThumbnailUrl");
    const items = Array.from({ length: 3 }, (_, index) => asset(index));
    const previousOpen = vi.fn(), nextOpen = vi.fn(), previousDrag = vi.fn(), nextDrag = vi.fn();
    const { rerender } = render(<AssetGallery layout={layout} items={items}
      selectedAssetIds={new Set(["asset-0", "asset-1"])} onOpen={previousOpen} onPointerDragStart={previousDrag} />);
    const tile = screen.getByRole("option", { name: "asset-0.png" });
    thumbnail.mockClear();
    rerender(<AssetGallery layout={layout} items={items}
      selectedAssetIds={new Set(["asset-0", "asset-2"])} onOpen={nextOpen} onPointerDragStart={nextDrag} />);
    expect(thumbnail.mock.calls.map(([entry]) => entry.id)).not.toContain("asset-0");
    fireEvent.doubleClick(tile);
    fireEvent.pointerDown(tile, { button: 0 });
    expect(previousOpen).not.toHaveBeenCalled();
    expect(previousDrag).not.toHaveBeenCalled();
    expect(nextOpen).toHaveBeenCalledOnce();
    expect(nextDrag).toHaveBeenCalledWith({ kind: "assets", assetIds: ["asset-0", "asset-2"] }, expect.anything());
  });

});
