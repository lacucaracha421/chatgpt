import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ShelfBridge } from "../shared/ui/ShelfScroller";
import { ShelfDrag, type DragOver, type DropIntent, type ShelfDragHost } from "./shelfDrag";
import type { OrderKind } from "./shelfOrder";

const TRACK = { left: 100, top: 40, width: 600, height: 200 };
const CARD = { width: 132, height: 170, pitch: 144 };
let cleanups: (() => void)[] = [];

type Spec = [OrderKind | "take-out", string];

/** A shelf of `specs` laid out like the real one, with rectangles that follow the track's scroll. */
function mountShelf(specs: Spec[], overrides: Partial<ShelfDragHost> = {}) {
  const root = document.createElement("div");
  const track = document.createElement("div");
  root.append(track);
  document.body.append(root);
  Object.defineProperties(track, { clientWidth: { value: TRACK.width }, scrollWidth: { value: specs.length * CARD.pitch } });
  track.getBoundingClientRect = () => new DOMRect(TRACK.left, TRACK.top, TRACK.width, TRACK.height);
  const cards = specs.map(([kind, id], index) => {
    const card = document.createElement("article");
    if (kind === "take-out") card.setAttribute("data-take-out", "");
    else { card.dataset.orderKind = kind; card.dataset.orderId = id; }
    card.innerHTML = `<button class="series-character__open">${id}</button><button class="series-character__info">i</button>`;
    card.getBoundingClientRect = () => new DOMRect(TRACK.left + index * CARD.pitch - track.scrollLeft, TRACK.top, CARD.width, CARD.height);
    track.append(card);
    return card;
  });
  const bridge: ShelfBridge = { locked: false, track };
  const events = { lifts: [] as [OrderKind, string][], overs: [] as DragOver[], ends: [] as (DropIntent | null)[] };
  const host: ShelfDragHost = {
    band: (kind, id) => { const ids = specs.filter(([k]) => k === kind).map(([, value]) => value); return ids.includes(id) ? ids : null; },
    canPutIn: true, canTakeOut: specs.some(([kind]) => kind === "take-out"),
    onLift: (kind, id) => { events.lifts.push([kind, id]); },
    onOver: over => { events.overs.push(over); },
    onEnd: intent => { events.ends.push(intent); },
    ...overrides,
  };
  const drag = new ShelfDrag(root, bridge, () => host);
  cleanups.push(drag.attach(), () => root.remove());
  const button = (id: string) => cards.find(card => card.dataset.orderId === id)!.querySelector<HTMLElement>(".series-character__open")!;
  return { root, track, cards, bridge, events, button, card: (id: string) => cards.find(card => card.dataset.orderId === id)! };
}

const pointer = (type: string, x: number, y: number, target: EventTarget = document) =>
  target.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, pointerType: "mouse", button: 0, clientX: x, clientY: y }));
/** The middle of the card in slot `index`. */
const slotX = (index: number, scroll = 0) => TRACK.left + index * CARD.pitch + CARD.width / 2 - scroll;
const Y = TRACK.top + 60;
const hold = () => vi.advanceTimersByTime(250);

beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { cleanups.forEach(cleanup => cleanup()); cleanups = []; vi.useRealTimers(); document.documentElement.className = ""; document.body.innerHTML = ""; });

describe("hold or pan", () => {
  it("treats a short press as an ordinary click", () => {
    const shelf = mountShelf([["character", "a"], ["character", "b"]]);
    pointer("pointerdown", slotX(1), Y, shelf.button("b"));
    vi.advanceTimersByTime(100);
    pointer("pointerup", slotX(1), Y);
    hold();
    expect(shelf.events.lifts).toEqual([]);
    const click = vi.fn();
    shelf.button("b").addEventListener("click", click);
    shelf.button("b").click();
    expect(click).toHaveBeenCalledTimes(1);
  });

});

describe("carrying inside a band", () => {
  it("keeps a group inside the group band however far it is carried", () => {
    const shelf = mountShelf([["group", "g1"], ["group", "g2"], ["character", "c1"], ["character", "c2"]]);
    pointer("pointerdown", slotX(0), Y, shelf.button("g1"));
    hold();
    pointer("pointermove", slotX(3), Y);
    expect(shelf.card("c1").style.transform).toBe("");
    expect(shelf.card("c2").style.transform).toBe("");
    pointer("pointerup", slotX(3), Y);
    expect(shelf.events.ends).toEqual([{ type: "reorder", kind: "group", ids: ["g2", "g1"] }]);
  });

});

describe("leaving the band", () => {
  it("shows 그룹에 넣기 over the middle of a group card and drops into it", () => {
    const shelf = mountShelf([["group", "g1"], ["group", "g2"], ["character", "c1"], ["character", "c2"]]);
    pointer("pointerdown", slotX(2), Y, shelf.button("c1"));
    hold();
    pointer("pointermove", slotX(1), Y);
    expect(shelf.events.overs[shelf.events.overs.length - 1]).toEqual({ groupId: "g2", takeOut: false });
    // No gap is open while a drop place is under the card.
    expect(shelf.card("c2").style.transform).toBe("");
    pointer("pointerup", slotX(1), Y);
    expect(shelf.events.ends).toEqual([{ type: "into", targetId: "c1", groupId: "g2" }]);
  });

  it("drops on the 그룹에서 빼기 slot of a group view", () => {
    const shelf = mountShelf([["take-out", ""], ["character", "c1"], ["character", "c2"]], { canPutIn: false });
    pointer("pointerdown", slotX(1), Y, shelf.button("c1"));
    hold();
    pointer("pointermove", slotX(0), Y);
    expect(shelf.events.overs[shelf.events.overs.length - 1]).toEqual({ groupId: null, takeOut: true });
    pointer("pointerup", slotX(0), Y);
    expect(shelf.events.ends).toEqual([{ type: "out", targetId: "c1" }]);
  });
});

describe("cancelling", () => {
  it("Esc puts everything back and reports no change", () => {
    const shelf = mountShelf([["character", "a"], ["character", "b"], ["character", "c"]]);
    pointer("pointerdown", slotX(0), Y, shelf.button("a"));
    hold();
    pointer("pointermove", slotX(2), Y);
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    document.dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(true);
    expect(shelf.events.ends).toEqual([null]);
    expect(shelf.cards.every(card => card.style.transform === "")).toBe(true);
    expect(document.querySelector(".shelf-drag-ghost")).toBeNull();
    expect(shelf.bridge.locked).toBe(false);
    // The release afterwards is not a second drop.
    pointer("pointerup", slotX(2), Y);
    expect(shelf.events.ends).toEqual([null]);
  });

  it("dropping off the shelf cancels, and the card can be carried again afterwards", () => {
    const shelf = mountShelf([["character", "a"], ["character", "b"]]);
    pointer("pointerdown", slotX(0), Y, shelf.button("a"));
    hold();
    pointer("pointermove", slotX(1), TRACK.top + TRACK.height + 200);
    expect(shelf.card("b").style.transform).toBe("");
    pointer("pointerup", slotX(1), TRACK.top + TRACK.height + 200);
    expect(shelf.events.ends).toEqual([null]);
    pointer("pointerdown", slotX(0), Y, shelf.button("a"));
    hold();
    expect(shelf.events.lifts).toHaveLength(2);
  });
});
