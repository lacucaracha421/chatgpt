import { expect, it } from "vitest";
import { displayGenres } from "./displayGenres";

it("preserves other genres, separators, and partial or case-mismatched names", () => {
  expect(displayGenres("Action & Adventure · 애니메이션, Talk")).toBe("액션 & 모험 · 애니메이션, 토크");
  expect(displayGenres("Action, Kids & Family · talk · Newsroom")).toBe("Action, Kids & Family · talk · Newsroom");
  expect(displayGenres(null)).toBe("");
});
