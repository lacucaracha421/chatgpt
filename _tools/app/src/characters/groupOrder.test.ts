import { expect, it } from "vitest";
import { movedGroupIds, withGroupOrder } from "./groupOrder";

const groups = [
  { id: "a", seriesId: "s1" }, { id: "b", seriesId: "s1" }, { id: "x", seriesId: "s2" }, { id: "c", seriesId: "s1" },
];

it("drops a group before or after another group of its series", () => {
  expect(movedGroupIds(groups, "s1", "c", "a", "before")).toEqual(["c", "a", "b"]);
  expect(movedGroupIds(groups, "s1", "a", "c", "after")).toEqual(["b", "c", "a"]);
  expect(movedGroupIds(groups, "s1", "a", "c", "before")).toEqual(["b", "a", "c"]);
});

it("applies a stored order to its series only, keeping the other series' slots", () => {
  const ordered = withGroupOrder(groups, "s1", ["c", "a", "b"]);
  expect(ordered.map(group => group.id)).toEqual(["c", "a", "x", "b"]);
  expect(ordered[2]).toBe(groups[2]);
});

it("places a group made since after the listed ones, skips one removed since, and keeps identity when nothing moves", () => {
  expect(withGroupOrder(groups, "s1", ["c", "gone", "a"]).map(group => group.id)).toEqual(["c", "a", "x", "b"]);
  expect(withGroupOrder(groups, "s1", ["a", "b", "c"])).toBe(groups);
});
