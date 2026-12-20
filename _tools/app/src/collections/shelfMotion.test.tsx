import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { LightCase } from "./case/LightCase";
import { MangaBookcase, type MangaWorkData } from "./work/MangaBookcase";

const data = { title: "Game", platform: "pc" as const, front: null, spine: null, privacy: false };
const manga: MangaWorkData = {
  volumes: [{ id: "v1", volumeNumber: 1, editionIndex: 0, displayLabel: "1", coverArtworkId: "a1", localReleaseDate: null, isbn13: null, releaseStatus: "released" }],
  activeVolumeId: null, editionIndex: 0, focuses: [], ownedNumbers: null, scope: "", revision: "", ownership: null, management: null,
};
afterEach(() => { cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
function motion(reduced: boolean) {
  vi.stubGlobal("matchMedia", () => ({ matches: reduced }));
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => { callback(0); return 1; });
}

it("paints the selected case above a later neighbour that is still settling", () => {
  vi.useFakeTimers(); motion(false);
  const style = document.createElement("style");
  style.textContent = readFileSync("src/collections/collectionShelfRules.css", "utf8");
  document.head.append(style);
  try {
    const draw = (selected: number) => <div className="collection-list collection-list--shelf">{[0, 1].map(index =>
      <div key={index} className="collection-list__cell"><button className="collection-card" aria-selected={selected === index}>
        <LightCase data={{ ...data, platform: "book" }} selected={selected === index} />
      </button></div>)}</div>;
    const { container, rerender } = render(draw(1));
    rerender(draw(0));
    const cells = container.querySelectorAll<HTMLElement>(".collection-list__cell");
    expect(cells[1].querySelector("[data-settling]")).not.toBeNull();
    expect(Number(getComputedStyle(cells[0]).zIndex)).toBeGreaterThan(Number(getComputedStyle(cells[1]).zIndex));
  } finally { style.remove(); }
});

it.each([false, true])("swaps a painted book with its retained slot on put-back (reduced=%s)", async reduced => {
  vi.useFakeTimers(); motion(reduced);
  const view = render(<MangaBookcase list manga={manga} privacy={false} coverUrl={() => "/cover"} onPick={vi.fn()} />);
  const button = view.container.querySelector<HTMLElement>("[data-volume-id]")!;
  const strip = button.querySelector(".manga-spine-strip");
  fireEvent.click(button);
  const out = document.querySelector<HTMLElement>(".manga-shelf-out")!;
  if (!reduced) {
    expect(button).not.toHaveAttribute("data-out");
    expect(out).toHaveClass("is-preparing");
  }
  await act(async () => { fireEvent.load(out.querySelector(".paperback-front img")!); });
  expect(button).toHaveAttribute("data-out");
  expect(button.querySelector(".manga-spine-strip")).toBe(strip);
  fireEvent.keyDown(window, { key: "Escape" });
  if (!reduced) {
    expect(out).toHaveClass("is-leaving");
    expect(button).toHaveAttribute("data-out");
    act(() => vi.advanceTimersByTime(440));
  }
  expect(document.querySelector(".manga-shelf-out")).toBeNull();
  expect(button).not.toHaveAttribute("data-out");
  expect(button.querySelector(".manga-spine-strip")).toBe(strip);
});

it("opens a held book by click, suppresses the end of a drag, and permits a later tap", () => {
  motion(true);
  const open = vi.fn();
  const view = render(<MangaBookcase list manga={manga} privacy onPick={vi.fn()} onEnlarge={open} />);
  fireEvent.click(view.container.querySelector("[data-volume-id]")!);
  const book = document.querySelector<HTMLElement>(".manga-shelf-out .kase")!;
  function pointer(type: string, x: number) {
    const event = new MouseEvent(type, { bubbles: true, clientX: x, button: 0 });
    Object.defineProperties(event, { pointerId: { value: 1 }, pointerType: { value: "touch" } });
    fireEvent(book, event);
  }
  pointer("pointerdown", 50); pointer("pointermove", 220); pointer("pointerup", 220);
  fireEvent.click(book);
  expect(open).not.toHaveBeenCalled();
  pointer("pointerdown", 220); pointer("pointerup", 220);
  fireEvent.click(book);
  expect(open).toHaveBeenCalledExactlyOnceWith("v1");
  expect(document.querySelector(".manga-shelf-out")).toBeNull();
});
