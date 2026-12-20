import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { ClassificationEntry } from "../library/types";
import { fixtureTarget } from "./characterFixtures";
import { CharacterAssignPicker, CHARACTER_ASSIGN_RECENT_KEY } from "./CharacterAssignPicker";

const series: ClassificationEntry[] = [
  { id: "blue", kind: "work", name: "블루 아카이브", parentId: null, iconKey: null, colorKey: null },
  { id: "frieren", kind: "work", name: "장송의 프리렌", parentId: null, iconKey: null, colorKey: null },
];
const targets = [
  { ...fixtureTarget("kazusa", "카즈사"), seriesClassificationId: "blue", thumbnailAssetId: "thumb-kazusa" },
  { ...fixtureTarget("yoshimi", "요시미"), seriesClassificationId: "blue", thumbnailAssetId: "thumb-yoshimi" },
  { ...fixtureTarget("meguri", "미노시마 메구리"), seriesClassificationId: "blue", thumbnailAssetId: "thumb-meguri", enabled: false },
  { ...fixtureTarget("fern", "페른"), seriesClassificationId: "frieren", thumbnailAssetId: "thumb-fern" },
];
const groups = [{ id: "sweets", seriesId: "blue", name: "방과후 스위츠부", revision: 1, targetIds: ["kazusa", "yoshimi"] }];
const counts = { kazusa: 20, yoshimi: 10, meguri: 30, fern: 40 };

afterEach(() => { cleanup(); localStorage.clear(); });

it("focuses search, supports Korean initial search and assigns the highlighted suggestion with Enter", async () => {
  const assign = vi.fn().mockResolvedValue(undefined);
  render(<CharacterAssignPicker assetIds={["a"]} targets={targets} groups={groups} classifications={series} counts={counts} privacyMode={false}
    onAssign={assign} onClose={vi.fn()} loadSuggestions={vi.fn().mockResolvedValue([{ targetId: "meguri", matched: 1, total: 1 }])} />);
  const search = screen.getByRole("searchbox", { name: "캐릭터 찾기" });
  await waitFor(() => expect(search).toHaveFocus());
  await waitFor(() => expect(screen.getAllByRole("option", { name: /미노시마 메구리/ }).find(row => row.hasAttribute("data-highlighted"))).toBeTruthy());
  fireEvent.keyDown(search, { key: "Enter" });
  await waitFor(() => expect(assign).toHaveBeenCalledWith([expect.objectContaining({ id: "meguri" })]));

  await userEvent.type(search, "ㅍㄹ");
  expect(screen.getAllByRole("option").map(row => row.textContent)).toEqual([expect.stringContaining("페른")]);
});

it("checks several characters with Ctrl click, confirms a cross-series move, and enforces the 200 pair limit", async () => {
  const assign = vi.fn().mockResolvedValue(undefined);
  const manyAssets = Array.from({ length: 101 }, (_, index) => `asset-${index}`);
  render(<CharacterAssignPicker assetIds={manyAssets} targets={targets} groups={groups} classifications={series} counts={counts} privacyMode={false}
    onAssign={assign} onClose={vi.fn()} loadSuggestions={vi.fn().mockResolvedValue([])} />);
  fireEvent.click(await screen.findByRole("option", { name: /^카즈사 · 20$/ }), { ctrlKey: true });
  fireEvent.click(screen.getByRole("option", { name: /^페른 · 40$/ }), { ctrlKey: true });
  await userEvent.click(screen.getByRole("button", { name: "2명에게 넣기" }));
  expect(screen.getByRole("status")).toHaveTextContent("이미지 수 × 캐릭터 수는 한 번에 200개까지 지정할 수 있습니다.");
  expect(assign).not.toHaveBeenCalled();

  cleanup();
  render(<CharacterAssignPicker assetIds={["a"]} targets={targets} groups={groups} classifications={series} counts={counts} privacyMode={false}
    onAssign={assign} onClose={vi.fn()} loadSuggestions={vi.fn().mockResolvedValue([])} />);
  fireEvent.click(await screen.findByRole("option", { name: /^카즈사 · 20$/ }), { ctrlKey: true });
  fireEvent.click(screen.getByRole("option", { name: /^페른 · 40$/ }), { ctrlKey: true });
  await userEvent.click(screen.getByRole("button", { name: "2명에게 넣기" }));
  expect(screen.getByText("시리즈가 다른 캐릭터 — 첫 캐릭터의 시리즈 폴더로 옮김")).toBeVisible();
  await userEvent.click(screen.getByRole("button", { name: "계속 넣기" }));
  expect(assign).toHaveBeenCalledWith([
    expect.objectContaining({ id: "kazusa" }),
    expect.objectContaining({ id: "fern" }),
  ]);
});

it("limits a scoped picker to one series, marks the current character, and widens from the all-series row", async () => {
  const user = userEvent.setup();
  render(<CharacterAssignPicker assetIds={["a"]} targets={targets} groups={groups} classifications={series} counts={counts}
    scopeSeriesId="blue" currentTargetId="kazusa" privacyMode={false} onAssign={vi.fn()} onClose={vi.fn()}
    loadSuggestions={vi.fn().mockResolvedValue([{ targetId: "fern", matched: 1, total: 1 }, { targetId: "kazusa", matched: 1, total: 1 }])} />);

  const picker = await screen.findByRole("listbox", { name: "캐릭터에 넣기" });
  expect(screen.getByRole("button", { name: "블루 아카이브 범위 빼기" })).toBeVisible();
  expect(within(picker).getAllByRole("option", { name: /카즈사 · 현재/ })[0]).toBeVisible();
  expect(within(picker).queryByRole("option", { name: /페른/ })).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "모든 시리즈" }));
  expect(screen.queryByRole("button", { name: "블루 아카이브 범위 빼기" })).not.toBeInTheDocument();
  expect(screen.getByRole("option", { name: /페른 · 40/ })).toBeVisible();
});

it("offers 기타 for the series and for each group, creating a missing one when it is chosen", async () => {
  const user = userEvent.setup();
  const onAssign = vi.fn();
  const ensureExtras = vi.fn(async (seriesId: string, groupId: string | null) => ({
    ...fixtureTarget("extras-new", "방과후 스위츠부 기타"), seriesClassificationId: seriesId, role: "extras" as const, extrasGroupId: groupId,
  }));
  const seriesExtras = { ...fixtureTarget("extras-series", "블루 아카이브 기타"), seriesClassificationId: "blue", role: "extras" as const, extrasGroupId: null };
  render(<CharacterAssignPicker assetIds={["a"]} targets={targets} groups={groups} classifications={series} counts={{ ...counts, "extras-series": 12 }}
    scopeSeriesId="blue" privacyMode={false} onAssign={onAssign} onClose={vi.fn()} extras={[seriesExtras]} ensureExtras={ensureExtras}
    loadSuggestions={vi.fn().mockResolvedValue([])} />);
  // The two destinations explain what the image will be filed under.
  const groupRows = await screen.findByRole("group", { name: "방과후 스위츠부" });
  const groupExtras = within(groupRows).getByRole("option", { name: /^기타 · 그룹/ });
  expect(screen.getByRole("option", { name: "기타 · 시리즈 · 12" })).toBeVisible();
  expect(screen.queryByText(/블루 아카이브 기타/)).not.toBeInTheDocument();
  // It is the last row of its group and of the series.
  const rows = within(groupRows).getAllByRole("option");
  expect(rows[rows.length - 1]).toBe(groupExtras);
  await user.click(groupExtras);
  await waitFor(() => expect(ensureExtras).toHaveBeenCalledWith("blue", "sweets"));
  await waitFor(() => expect(onAssign).toHaveBeenCalledWith([expect.objectContaining({ id: "extras-new", role: "extras" })]));
  // A 기타 is not remembered as a recent character.
  expect(localStorage.getItem(CHARACTER_ASSIGN_RECENT_KEY)).not.toContain("extras");
});

const gameSeries: ClassificationEntry[] = [
  ...series,
  { id: "etc-game", kind: "work", name: "기타 게임", parentId: null, iconKey: null, colorKey: null },
];
const gameGroups = [
  ...groups,
  { id: "mihoyo", seriesId: "etc-game", name: "미호요", revision: 1, targetIds: [], extrasTargetId: "extras-mihoyo" },
  { id: "empty", seriesId: "etc-game", name: "빈 그룹", revision: 1, targetIds: [] },
];
const mihoyoExtras = { ...fixtureTarget("extras-mihoyo", "미호요 기타"), seriesClassificationId: "etc-game", role: "extras" as const, extrasGroupId: "mihoyo" };

it("finds another series' group that holds only a 기타 and assigns to its existing bucket", async () => {
  const user = userEvent.setup();
  const onAssign = vi.fn();
  const ensureExtras = vi.fn();
  render(<CharacterAssignPicker assetIds={["a"]} targets={targets} groups={gameGroups} classifications={gameSeries} counts={{ ...counts, "extras-mihoyo": 5 }}
    scopeSeriesId="blue" privacyMode={false} onAssign={onAssign} onClose={vi.fn()} extras={[mihoyoExtras]} ensureExtras={ensureExtras}
    loadSuggestions={vi.fn().mockResolvedValue([])} />);
  // The scoped default view stays on the open series.
  await screen.findByRole("group", { name: "방과후 스위츠부" });
  expect(screen.queryByRole("group", { name: "미호요" })).not.toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "블루 아카이브 범위 빼기" }));
  await user.type(screen.getByRole("searchbox", { name: "캐릭터 찾기" }), "미호요");
  expect(screen.queryByText("검색 결과 없음")).not.toBeInTheDocument();
  const group = screen.getByRole("group", { name: "미호요" });
  await user.click(within(group).getByRole("option", { name: "기타 · 그룹 · 5" }));
  await waitFor(() => expect(onAssign).toHaveBeenCalledWith([expect.objectContaining({ id: "extras-mihoyo" })]));
  expect(ensureExtras).not.toHaveBeenCalled();
});
