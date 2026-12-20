import { describe, expect, it } from "vitest";
import { canMove, inCentralZone, movedIds, withCharacterOrder, withListedOrder } from "./shelfOrder";

describe("band moves", () => {
  it("steps one place and jumps to the ends, and reports a card that cannot move", () => {
    const ids = ["a", "b", "c", "d"];
    expect(movedIds(ids, "b", "prev")).toEqual(["b", "a", "c", "d"]);
    expect(movedIds(ids, "b", "next")).toEqual(["a", "c", "b", "d"]);
    expect(movedIds(ids, "c", "first")).toEqual(["c", "a", "b", "d"]);
    expect(movedIds(ids, "b", "last")).toEqual(["a", "c", "d", "b"]);
    expect(movedIds(ids, "a", "prev")).toBeNull();
    expect(movedIds(ids, "a", "first")).toBeNull();
    expect(movedIds(ids, "d", "next")).toBeNull();
    expect(movedIds(ids, "d", "last")).toBeNull();
    expect(movedIds(ids, "x", "next")).toBeNull();
    expect(canMove(ids, "a", "prev")).toBe(false);
    expect(canMove(ids, "a", "last")).toBe(true);
  });

});

describe("carrying", () => {
  it("recognises the middle of a group card as the put-in zone", () => {
    // 60% of 132 is 79.2 px: 26.4 px stay free on each side.
    expect(inCentralZone(0, 132, 10)).toBe(false);
    expect(inCentralZone(0, 132, 27)).toBe(true);
    expect(inCentralZone(0, 132, 66)).toBe(true);
    expect(inCentralZone(0, 132, 105)).toBe(true);
    expect(inCentralZone(0, 132, 106)).toBe(false);
  });

});

describe("lists", () => {
  it("rearranges the listed items inside their own slots", () => {
    const items = ["a", "x", "b", "y", "c"].map(id => ({ id }));
    expect(withListedOrder(items, ["c", "a", "b"]).map(item => item.id)).toEqual(["c", "x", "a", "y", "b"]);
    // Unknown ids are skipped and an already ordered list is returned as it is.
    expect(withListedOrder(items, ["ghost", "a", "b", "c"])).toBe(items);
  });

  it("orders one series' band only", () => {
    const targets = [
      { id: "a", seriesClassificationId: "s" }, { id: "o", seriesClassificationId: "other" },
      { id: "b", seriesClassificationId: "s" }, { id: "c", seriesClassificationId: "s" },
    ];
    expect(withCharacterOrder(targets, "s", ["c", "b", "o"]).map(target => target.id)).toEqual(["a", "o", "c", "b"]);
    expect(withCharacterOrder(targets, "s", ["a", "b", "c"])).toBe(targets);
  });
});
