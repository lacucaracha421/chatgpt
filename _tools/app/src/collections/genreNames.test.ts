import { expect, it } from "vitest";
import { koreanGenreName, koreanGenres, koreanGenreText } from "./genreNames";

it("translates a multi-word MangaDex tag", () => {
  expect(koreanGenreName("Long Strip")).toBe("세로 스크롤");
});

it("matches regardless of case, curly apostrophes and spacing", () => {
  expect(koreanGenreName("slice of life")).toBe("일상");
  expect(koreanGenreName("  SCHOOL   LIFE ")).toBe("학원");
  expect(koreanGenreName("Boys’ Love")).toBe("BL");
});

it("passes unknown and already-Korean names through unchanged", () => {
  expect(koreanGenreName("Cyberpunk Noir")).toBe("Cyberpunk Noir");
  expect(koreanGenreName("판타지")).toBe("판타지");
});

it("splits a stored list, translates it and drops duplicates after mapping", () => {
  expect(koreanGenres("Action, Romance, Isekai")).toEqual(["액션", "로맨스", "이세계"]);
  expect(koreanGenres("Fantasy · 판타지, fantasy,  , Wuxia")).toEqual(["판타지", "무협"]);
  expect(koreanGenres("Girls' Love, Shoujo Ai")).toEqual(["백합"]);
  expect(koreanGenres(null)).toEqual([]);
  expect(koreanGenres("")).toEqual([]);
  expect(koreanGenreText("Comedy, Drama, Unknown Tag")).toBe("코미디, 드라마, Unknown Tag");
});
