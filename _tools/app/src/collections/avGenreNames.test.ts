import { expect, it } from "vitest";
import { avGenreMatches, avGenreName, displayAvGenres, hiddenAvGenreCount } from "./avGenreNames";

it("keeps the Japanese original for a tag the table does not know", () => {
  expect(avGenreName("未知のジャンル")).toBe("未知のジャンル");
  expect(avGenreName("  未登録タグ ")).toBe("未登録タグ");
});

it("lists the shown tags with Korean names, without hidden or repeated ones", () => {
  const tags = ["痴女", "セール対象商品", "未知のジャンル", "痴女", "ハイビジョン", " "];
  expect(displayAvGenres(tags)).toEqual([{ original: "痴女", name: "치녀" }, { original: "未知のジャンル", name: "未知のジャンル" }]);
  expect(hiddenAvGenreCount(tags)).toBe(2);
  expect(displayAvGenres(null)).toEqual([]);
});

it("matches a search for either the Korean name or the stored original", () => {
  expect(avGenreMatches("痴女", "치녀")).toBe(true);
  expect(avGenreMatches("痴女", "痴")).toBe(true);
  expect(avGenreMatches("痴女", "분수")).toBe(false);
  expect(avGenreMatches("痴女", "")).toBe(true);
});
