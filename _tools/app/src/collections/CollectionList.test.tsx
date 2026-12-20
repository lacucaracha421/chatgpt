import { act, cleanup, fireEvent, render, renderHook } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { CollectionSummary, CollectionType } from "../library/types";
import { CollectionList, useCollectionView } from "./CollectionList";

const works = Array.from({ length: 24 }, (_, index) => ({ id: `work-${index}`, name: `작품 ${index}`, type: "game", platforms: "Switch 2", year: 2026 - Math.floor(index / 8) })) as CollectionSummary[];
afterEach(() => { cleanup(); localStorage.clear(); vi.restoreAllMocks(); });
it("persists layout and count independently for each collection type", () => {
  const { result, rerender, unmount } = renderHook(({ type }: { type: CollectionType }) => useCollectionView(type), { initialProps: { type: "game" as CollectionType } });
  act(() => result.current[1]({ layout: "grid", perRow: 6 }));
  rerender({ type: "movie" });
  expect(result.current[0]).toMatchObject({ layout: "shelf", perRow: 8 });
  act(() => result.current[1]({ perRow: 12 }));
  rerender({ type: "game" });
  expect(result.current[0]).toMatchObject({ layout: "grid", perRow: 6 });
  unmount();
  const restored = renderHook(() => useCollectionView("movie"));
  expect(restored.result.current[0].perRow).toBe(12);
});
// A reference-width list with 500px available below the collection chrome. jsdom has no layout:
// supply rectangles from the grid's card tracks and group headings.
function shelfGeometry() {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1216);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function(this: HTMLElement) {
    return this.classList.contains("collection-browser__list-scroll") ? 500 : 0;
  });
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function(this: HTMLElement) {
    const root = this.closest<HTMLElement>(".collection-browser__list-scroll");
    const list = this.closest<HTMLElement>(".collection-list");
    let top = 0, height = 500;
    if (this.classList.contains("collection-list__cell") && list) {
      const cardHeight = parseFloat(list.style.getPropertyValue("--case-reserve")) + 64;
      const groupRows = new Set([...list.querySelectorAll<HTMLElement>(".collection-list__group")].map(group => Number(group.style.gridRow)));
      const row = Number(this.style.gridRow);
      top = 16 - (root?.scrollTop ?? 0);
      for (let previous = 1; previous < row; previous++) top += (groupRows.has(previous) ? 18 : cardHeight) + 16;
      height = cardHeight;
    }
    return { top, bottom: top + height, left: 0, right: 1440, width: 1440, height, x: 0, y: top, toJSON() {} };
  });
}
const largeShelf = Array.from({ length: 181 }, (_, index) => ({ ...works[index % works.length], id: `work-${index}` }));
const drawCase = (work: CollectionSummary) => <button data-collection-id={work.id}>{work.name}</button>;
function windowedShelf(perRow = 8, options: { pickedId?: string; restoredFocusId?: string; grouping?: "sort" | "year"; windowRows?: boolean; onPick?: (id: string) => void } = {}) {
  return <div className="collection-browser__list-scroll"><CollectionList items={largeShelf} windowRows={options.windowRows ?? true}
    pickedId={options.pickedId} restoredFocusId={options.restoredFocusId} view={{ layout: "shelf", perRow, grouping: options.grouping ?? "sort" }}
    label="작품" onPick={options.onPick ?? (() => undefined)} render={drawCase} /></div>;
}
it("mounts only near rows, including half a viewport ahead, while retaining all shelf tracks", () => {
  shelfGeometry();
  const { container } = render(windowedShelf());
  const mounted = () => [...container.querySelectorAll<HTMLElement>("[data-collection-id]")].map(card => card.dataset.collectionId);
  expect(mounted()).toEqual(largeShelf.slice(0, 24).map(work => work.id));
  expect(container.querySelectorAll(".collection-list__cell")).toHaveLength(181);
  expect(container.querySelectorAll(".collection-list__plank")).toHaveLength(23);
  const cells = [...container.querySelectorAll<HTMLElement>(".collection-list__cell")];
  const before = cells.map(cell => [cell.style.gridRow, cell.style.height]);
  const root = container.firstElementChild as HTMLElement;
  root.scrollTop = 2000; fireEvent.scroll(root);
  expect(mounted().length).toBeLessThanOrEqual(40);
  expect(mounted()).toContain("work-48");
  expect(mounted()).not.toContain("work-0");
  expect(cells.map(cell => [cell.style.gridRow, cell.style.height])).toEqual(before);
  root.scrollTop = 0; fireEvent.scroll(root);
  expect(mounted()).toEqual(largeShelf.slice(0, 24).map(work => work.id));
});
it("keeps the tablet's default opt-out fully mounted", () => {
  shelfGeometry();
  const { container } = render(windowedShelf(8, { windowRows: false }));
  expect(container.querySelectorAll("[data-collection-id]")).toHaveLength(181);
});

it("windows manga shelf rows with the same tracks as the other work cases", () => {
  shelfGeometry();
  const manga = largeShelf.map(work => ({ ...work, type: "manga" as const }));
  const { container } = render(<div className="collection-browser__list-scroll"><CollectionList items={manga} windowRows
    view={{ layout: "shelf", perRow: 8, grouping: "device" }} label="만화" onPick={() => undefined} render={drawCase} /></div>);
  expect(container.querySelectorAll(".collection-list__cell")).toHaveLength(181);
  expect(container.querySelectorAll(".collection-list__plank")).toHaveLength(23);
  expect(container.querySelectorAll("[data-collection-id]")).toHaveLength(24);
  const root = container.firstElementChild as HTMLElement;
  root.scrollTop = 2000; fireEvent.scroll(root);
  expect(container.querySelector('[data-collection-id="work-0"]')).toBeNull();
  expect(container.querySelector('[data-collection-id="work-48"]')).not.toBeNull();
});
