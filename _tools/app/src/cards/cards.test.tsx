import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { BoosterPack } from "./BoosterPack";
import { PackOpening } from "./PackOpening";
import { cardTiers, revealOrder, type CardData } from "./types";

const artUrl = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='600' height='840'/%3E";
const fixture = {
  cards: cardTiers.map((tier, index): CardData => ({
    id: 'card-' + index, characterName: 'Character ' + index, seriesName: 'Series', tier,
    artUrl, artWidth: 600, artHeight: 840, cutoutUrl: index >= 3 ? artUrl : undefined,
    count: index + 1, level: Math.min(5, index + 1), isNew: index !== 1,
  })),
  cover: { imageUrls: Array.from({ length: 7 }, () => artUrl), centreCutoutUrl: artUrl },
};
const originalAnimate = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "animate");
let reduced = false;
beforeEach(() => {
  vi.useFakeTimers(); reduced = false;
  vi.stubGlobal("matchMedia", vi.fn(() => ({ matches: reduced, addEventListener: vi.fn(), removeEventListener: vi.fn() })));
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
});
afterEach(() => {
  vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals();
  if (originalAnimate) Object.defineProperty(HTMLElement.prototype, "animate", originalAnimate);
  else Reflect.deleteProperty(HTMLElement.prototype, "animate");
});

it("tears by keyboard exactly once", () => {
  const opened = vi.fn(); render(<BoosterPack onOpened={opened} />);
  const grip = screen.getByRole("button", { name: /팩 뜯기/ });
  fireEvent.keyDown(grip, { key: "Enter" }); fireEvent.keyDown(grip, { key: " " }); expect(opened).toHaveBeenCalledTimes(1);
});

it("all-reveal sorts low to high and leaves the stable last best card", () => {
  const cards = [fixture.cards[5], fixture.cards[2], fixture.cards[0], { ...fixture.cards[5], id: "tied-best" }];
  expect(revealOrder(cards, new Set())).toEqual([cards[2].id, cards[1].id, cards[0].id]);
  expect(revealOrder(cards, new Set(["tied-best"]))).toEqual([cards[2].id, cards[1].id]);
});

it("skip immediately shows results and stale opening cannot overwrite them", async () => {
  render(<PackOpening cards={fixture.cards} cover={fixture.cover} onClose={vi.fn()} />);
  fireEvent.keyDown(screen.getByRole("button", { name: /팩 뜯기/ }), { key: "Enter" });
  fireEvent.click(screen.getByRole("button", { name: "건너뛰기" }));
  await act(async () => { await vi.advanceTimersByTimeAsync(5000); });
  expect(screen.getByRole("status")).toHaveTextContent("공개 완료"); expect(screen.queryByRole("button", { name: "카드 뒤집기" })).not.toBeInTheDocument();
});

it("honours a motion preference change during all-reveal without leaving controls locked", async () => {
  reduced = true;
  const { rerender } = render(<PackOpening cards={fixture.cards} cover={fixture.cover} onClose={vi.fn()} />);
  fireEvent.keyDown(screen.getByRole("button", { name: /팩 뜯기/ }), { key: "Enter" });
  await act(async () => { await vi.advanceTimersByTimeAsync(1600); });
  fireEvent.click(screen.getByRole("button", { name: "모두 공개" }));
  reduced = false; rerender(<PackOpening cards={fixture.cards} cover={fixture.cover} onClose={vi.fn()} />);
  await act(async () => { await vi.advanceTimersByTimeAsync(1000); });
  expect(screen.getByRole("button", { name: "모두 공개" })).not.toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: "모두 공개" }));
  await act(async () => { await vi.advanceTimersByTimeAsync(2000); });
  expect(screen.getAllByRole("button", { name: "카드 뒤집기" })).toHaveLength(1);
});

/** Opens the pack with instant animations, then switches `animate` to controllable ones for the cut-in. */
async function openForCutin() {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const c = this.classList, index = this.parentElement ? [...this.parentElement.children].indexOf(this) : 0;
    if (c.contains("pack-opening__stage") || c.contains("cutin")) return { left: 0, top: 0, width: 1000, height: 500 } as DOMRect;
    if (c.contains("cutin-card")) return { left: 375, top: 160, width: 250, height: 350 } as DOMRect;
    if (c.contains("pack-opening__wrapper")) return { left: 405, top: 100, width: 190, height: 380 } as DOMRect;
    return { left: index * 150, top: 100, width: 128, height: 179 } as DOMRect;
  });
  type Log = { element: HTMLElement; frames: Keyframe[]; cancel: ReturnType<typeof vi.fn>; finish: () => void; name: string };
  const log: Log[] = []; let controlled = false;
  const nameOf = (element: HTMLElement) => element.classList.contains("cutin-dim") ? "cutin-dim" : element.classList.contains("cutin-card") ? "cutin-card" : element.parentElement?.classList.contains("cutin-banner") ? "cutin-banner" : "other";
  Object.defineProperty(HTMLElement.prototype, "animate", { configurable: true, writable: true, value: vi.fn() });
  vi.spyOn(HTMLElement.prototype, "animate").mockImplementation(function (this: HTMLElement, frames) {
    const cancel = vi.fn(); let finish = () => {};
    const finished = controlled ? new Promise<void>(resolve => { finish = resolve; }) : Promise.resolve();
    if (controlled) log.push({ element: this, frames: frames as Keyframe[], cancel, finish, name: nameOf(this) });
    return { finished, cancel } as unknown as Animation;
  });
  render(<PackOpening cards={fixture.cards} cover={fixture.cover} onClose={vi.fn()} />);
  fireEvent.keyDown(screen.getByRole("button", { name: /팩 뜯기/ }), { key: "Enter" });
  await act(async () => { await vi.advanceTimersByTimeAsync(6000); });
  controlled = true;
  const flush = () => act(async () => { await vi.advanceTimersByTimeAsync(0); });
  const finishLast = async (name: string) => { const entry = [...log].reverse().find(item => item.name === name)!; entry.finish(); await flush(); return entry; };
  return { log, flush, finishLast };
}
const stage = () => document.querySelector(".pack-opening__stage")!;
const bursting = () => stage().querySelectorAll(".cutin .card-reveal-fx").length;

it("tap or Escape skips the LR cut-in at any step, cancels its animations and restores the slot card", async () => {
  const { log, flush, finishLast } = await openForCutin();
  fireEvent.click(screen.getAllByRole("button", { name: "카드 뒤집기" })[5]);
  await act(async () => { await vi.advanceTimersByTimeAsync(500); });
  await finishLast("cutin-dim"); await finishLast("cutin-card"); // arrived: burst playing
  expect(bursting()).toBe(2);
  const slotCard = stage().querySelectorAll<HTMLElement>(".pack-opening__slot .trading-card")[5]; expect(slotCard.style.visibility).toBe("hidden");
  const count = log.length;
  fireEvent.click(screen.getByRole("button", { name: "별빛 한정 연출 건너뛰기" })); await flush();
  expect(stage().querySelector(".cutin")).toBeNull(); expect(bursting()).toBe(0); expect(slotCard.style.visibility).toBe("");
  await act(async () => { await vi.advanceTimersByTimeAsync(5000); });
  expect(log).toHaveLength(count); // nothing from the old timeline starts after the skip
});
