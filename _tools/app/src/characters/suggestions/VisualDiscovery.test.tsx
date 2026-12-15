import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { suggestionApi } from "./client";
import { VisualDiscovery } from "./VisualDiscovery";

vi.mock("@tauri-apps/api/core", async importOriginal => ({
  ...await importOriginal<typeof import("@tauri-apps/api/core")>(), invoke: vi.fn(),
}));

afterEach(() => { vi.mocked(invoke).mockReset(); });

it("registers only the checked examples under the inferred series with their original hashes", async () => {
  const images = ["a", "b", "c"].map(assetId => ({ assetId, contentHash: assetId.repeat(64) }));
  vi.mocked(invoke).mockResolvedValueOnce({
    eligible: 3, usable: 3, groups: [{ seriesId: "s", seriesName: "시리즈", images, seriesIndex: 0, nearest: [], strong: 0 }],
  }).mockImplementation(async command => command === "register_discovery" ? { displayName: "새봄", manualOnly: true } : null);
  const saved = vi.fn();
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={saved} />);
  await user.click(await screen.findByRole("button", { name: "2번째 이미지 선택" }));
  await user.type(screen.getByRole("textbox", { name: "캐릭터 이름" }), "새봄{Enter}");
  expect(invoke).toHaveBeenLastCalledWith("register_discovery", {
    request: { seriesId: "s", displayName: "새봄", images: [images[0], images[2]] },
  });
  expect(saved).toHaveBeenCalledOnce();
  expect(screen.queryByRole("textbox")).toBeNull();
});

it("prepares the next group and registers the current suggestion only on confirmation", async () => {
  const images = ["a", "b", "c", "d"].map(assetId => ({ assetId, contentHash: assetId.repeat(64) }));
  const next = ["e", "f"].map(assetId => ({ assetId, contentHash: assetId.repeat(64) }));
  vi.mocked(invoke).mockResolvedValueOnce({
    eligible: 6, usable: 6, groups: [
      { seriesId: "s", seriesName: "천국", images, seriesIndex: 0, nearest: [], strong: 0 },
      { seriesId: "t", seriesName: "루리", images: next, seriesIndex: 0, nearest: [], strong: 0 },
    ],
  }).mockResolvedValueOnce({ work: "tengoku_daimakyou", character: "kiruko_(tengoku_daimakyou)" })
    .mockResolvedValueOnce({ work: "ruridragon", character: "aoki_ruri" })
    .mockResolvedValueOnce({ displayName: "키루코", manualOnly: true });
  const saved = vi.fn();
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={saved} />);
  expect(await screen.findByDisplayValue("키루코")).toBeEnabled();
  expect(screen.getByText("천국대마경")).toBeVisible();
  expect(invoke).toHaveBeenCalledWith("identity_hint", { assetIds: ["a", "b", "c"] });
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("identity_hint", { assetIds: ["e", "f"] }));
  expect(saved).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "확인 후 4장 등록" }));
  expect(invoke).toHaveBeenLastCalledWith("register_discovery", {
    request: { seriesId: "s", displayName: "키루코", images, linkTag: "kiruko_(tengoku_daimakyou)" },
  });
  expect(saved).toHaveBeenCalledOnce();
  expect(screen.getByRole("textbox")).toHaveValue("아오키 루리");
});

it("drops the old suggestion when samples change and keeps edits made while waiting", async () => {
  const images = ["a", "b", "c"].map(assetId => ({ assetId, contentHash: assetId.repeat(64) }));
  let resolve!: (hint: unknown) => void;
  const pending = new Promise(done => { resolve = done; });
  vi.mocked(invoke).mockResolvedValueOnce({
    eligible: 3, usable: 3, groups: [{ seriesId: "s", seriesName: "시리즈", images, seriesIndex: 0, nearest: [], strong: 0 }],
  }).mockResolvedValueOnce({ work: "sky", character: "yuna_(sky)" }).mockReturnValueOnce(pending);
  const user = userEvent.setup();
  const saved = vi.fn();
  render(<VisualDiscovery onSaved={saved} />);
  await screen.findByDisplayValue("yuna");
  await user.click(screen.getByRole("button", { name: "2번째 이미지 선택" }));
  expect(screen.getByRole("textbox")).toHaveValue("");
  await waitFor(() => expect(invoke).toHaveBeenLastCalledWith("identity_hint", { assetIds: ["a", "c"] }));
  await user.type(screen.getByRole("textbox"), "수정한 이름");
  await act(async () => resolve({ work: "sky", character: "sora_(sky)" }));
  expect(screen.getByRole("textbox")).toHaveValue("수정한 이름");
  expect(saved).not.toHaveBeenCalled();
});

it("combines only chosen groups from the same series and keeps exclusions when switching groups", async () => {
  const group = (id: string, seriesId: string, seriesIndex: number, nearest: number[], strong = 0) => ({
    seriesId, seriesName: seriesId, seriesIndex, nearest, strong,
    images: [0, 1, 2].map(n => ({ assetId: id + n, contentHash: id.repeat(63) + n })),
  });
  const [a, b, c, other] = [
    group("a", "Sky", 0, [1, 2], 1), group("b", "Sky", 1, [0, 2]),
    group("c", "Sky", 2, [1, 0]), group("d", "Sea", 0, []),
  ];
  vi.mocked(invoke).mockResolvedValueOnce({ eligible: 12, usable: 12, groups: [b, other, a, c] })
    .mockImplementation(async command => command === "register_discovery" ? { displayName: "민트", manualOnly: false } : null);
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={vi.fn()} />);
  await user.click(await screen.findByRole("button", { name: "2번째 이미지 선택" }));
  await user.click(screen.getAllByRole("button", { name: /Sky 3장/ })[1]);
  expect(screen.getByRole("button", { name: "추천만 보기" })).toBeEnabled();
  const related = screen.getByRole("button", { name: "1번째 묶음 3장 함께 등록" });
  expect(related).toHaveAttribute("aria-pressed", "false");
  await user.click(related);
  await user.type(screen.getByRole("textbox"), "민트");
  await user.click(screen.getByRole("button", { name: "5장으로 등록" }));
  expect(invoke).toHaveBeenLastCalledWith("register_discovery", {
    request: { seriesId: "Sky", displayName: "민트", images: [a.images[0], b.images[0], a.images[1], b.images[2], a.images[2]] },
  });
  expect(screen.getAllByRole("button", { name: /Sky 3장/ })).toHaveLength(1);
  expect(screen.getByRole("button", { name: /Sea 3장/ })).toBeEnabled();
});

it("shows the closest sibling first even below the recommendation threshold and reranks on selection", async () => {
  const groups = [5, 4, 2].map((size, index) => ({
    seriesId: "s", seriesName: "Sky", seriesIndex: index, strong: 0,
    nearest: [[2, 1], [0, 2], [0, 1]][index],
    images: Array.from({ length: size }, (_, j) => ({ assetId: index + "-" + j, contentHash: "h" })),
  }));
  vi.mocked(invoke).mockResolvedValueOnce({ eligible: 11, usable: 11, groups });
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={vi.fn()} />);
  expect(await screen.findByRole("button", { name: "1번째 묶음 2장 함께 등록" })).toBeEnabled();
  await user.click(screen.getByRole("button", { name: /Sky 4장/ }));
  expect(screen.getByRole("button", { name: "1번째 묶음 5장 함께 등록" })).toBeEnabled();
});

it("offers the linked character for name groups and leaves the outlier unchecked", async () => {
  const images = ["a", "b", "c"].map(assetId => ({ assetId, contentHash: assetId.repeat(64) }));
  const tag = "lucy_(reverse:1999)";
  vi.mocked(invoke).mockResolvedValueOnce({ eligible: 3, usable: 3, named: true,
      targets: [{ id: "old", name: "내 루시", seriesId: "s", revision: 4, tags: [tag] }],
      groups: [{ seriesId: "s", seriesName: "리버스", images, seriesIndex: 0, nearest: [], strong: 0,
        byName: true, reviewIds: ["c"], nameTag: tag }],
    })
    .mockResolvedValueOnce({ id: "old", displayName: "내 루시", revision: 5 });
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={vi.fn()} />);
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("discover_characters", { withNames: true }));
  expect(await screen.findByRole("button", { name: "3번째 이미지 선택" })).toHaveAttribute("aria-pressed", "false");
  await user.click(await screen.findByRole("button", { name: "2장 추가" }));
  expect(invoke).toHaveBeenLastCalledWith("register_discovery", {
    request: { seriesId: "s", displayName: "내 루시", images: images.slice(0, 2), existing: { id: "old", revision: 4 } },
  });
});

it("keeps name linking in settings and respects opting out before changing the destination", async () => {
  const images = [{ assetId: "a", contentHash: "h" }];
  vi.mocked(invoke).mockResolvedValueOnce({
    groups: [{ seriesId: "s", seriesName: "리버스", nameTag: "lucy_(reverse:1999)", images, seriesIndex: 0, nearest: [], strong: 0 }],
    targets: [{ id: "old", name: "윌로우", seriesId: "s", revision: 4, tags: [] }],
  }).mockResolvedValueOnce({ id: "old", displayName: "윌로우", revision: 5 });
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={vi.fn()} />);
  const settings = await screen.findByRole("button", { name: "세부 설정" });
  const label = { name: "이 이름으로 다음에도 찾기" };
  expect(screen.queryByRole("checkbox", label)).toBeNull();
  await user.click(settings);
  const remember = await screen.findByRole("checkbox", label);
  expect(remember).toBeChecked();
  await user.click(remember);
  await user.keyboard("{Escape}");
  await user.selectOptions(screen.getByRole("combobox", { name: "등록 대상" }), "old");
  await user.click(screen.getByRole("button", { name: "1장 추가" }));
  expect(invoke).toHaveBeenLastCalledWith("register_discovery", { request: {
    seriesId: "s", displayName: "윌로우", images, existing: { id: "old", revision: 4 },
  } });
});

it("combines identical tags automatically and remembers a corrected Korean name", async () => {
  const tag = "lorelei_(reverse:1999)";
  const groups = [0, 1, 2].map(i => ({
    seriesId: "s", seriesName: "리버스", seriesIndex: i, nearest: [[1, 2], [2, 0], [0, 1]][i],
    strong: 1, nameTag: i === 1 ? "melania_(reverse:1999)" : tag,
    images: [0, 1].map(n => ({ assetId: i + "-" + n, contentHash: "h" })),
  }));
  vi.mocked(invoke).mockResolvedValueOnce({ eligible: 6, usable: 6, groups, named: true })
    .mockResolvedValue({ work: "reverse:1999", character: tag });
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={vi.fn()} />);
  const field = await screen.findByDisplayValue("로렐라이");
  await user.clear(field);
  await user.type(field, "로렐라이 수정");
  vi.mocked(invoke).mockResolvedValueOnce({ id: "created", displayName: "로렐라이 수정", revision: 1 });
  await user.click(screen.getByRole("button", { name: "4장으로 등록" }));
  expect(invoke).toHaveBeenLastCalledWith("register_discovery", { request: {
    seriesId: "s", displayName: "로렐라이 수정", linkTag: tag,
    images: [...groups[0].images, ...groups[2].images],
  } });
});

it("keeps a single strong image, skips decided pairs and never checks late additions under an edit", async () => {
  const tag = "lucy_(reverse:1999)";
  const seed = { seriesId: "s", seriesName: "리버스", tag, assetId: "one", contentHash: "hash", membershipOnly: false, score: .99 };
  const target = { id: "old", name: "루시", seriesId: "s", revision: 4, tags: [] };
  let complete!: (value: unknown) => void;
  const analysis = new Promise(resolve => { complete = resolve; });
  vi.mocked(invoke).mockImplementation(async cmd => {
    if (cmd === "discovery_inbox") return {
      seeds: [seed, { ...seed, assetId: "before" }, { ...seed, tag: "weak", assetId: "weak", score: .86 }],
      targets: [target], decided: [["before", "old"]],
    };
    if (cmd === "discover_characters") return analysis;
    return null;
  });
  const api = { ...suggestionApi, groups: vi.fn().mockResolvedValue([]) };
  const view = (active: boolean) => <VisualDiscovery api={api} active={active} onSaved={vi.fn()} />;
  const mounted = render(view(false));
  expect(invoke).not.toHaveBeenCalled();
  mounted.rerender(view(true));
  const user = userEvent.setup();
  await screen.findByRole("button", { name: "1장 추가" });
  expect(screen.getByRole("button", { name: "보류 1" })).toBeEnabled();
  expect(screen.queryByRole("button", { name: "2번째 이미지 선택" })).toBeNull();
  await user.click(screen.getByRole("button", { name: "1번째 이미지 선택" }));
  await act(async () => complete({ groups: [], people: [["s", "리버스", { assetId: "late", contentHash: "h", membershipOnly: true }, tag]] }));
  expect(screen.getByRole("button", { name: "2번째 이미지 선택" })).toHaveAttribute("aria-pressed","false");
  expect(screen.getByRole("button", { name: "1번째 이미지 선택" })).toHaveAttribute("aria-pressed","false");
});

it("postpones only the reviewed set across a restart and brings it back for a new image", async () => {
  const seed = { seriesId: "s", seriesName: "리버스", tag: "lucy_(reverse:1999)", assetId: "one", contentHash: "hash", score: .99 };
  const seeds = [seed];
  const api = { ...suggestionApi, groups: vi.fn().mockResolvedValue([]) };
  vi.mocked(invoke).mockImplementation(async cmd => cmd === "discovery_inbox"
    ? { seeds: [...seeds], targets: [], decided: [] } : { groups: [] });
  const open = () => render(<VisualDiscovery scope="review-test" api={api} onSaved={vi.fn()} />);
  const user = userEvent.setup();
  const first = open();
  await user.click(await screen.findByRole("button", { name: "보류하기" }));
  first.unmount();
  const second = open();
  await screen.findByRole("button", { name: "보류 1" });
  expect(screen.queryByRole("textbox")).toBeNull();
  second.unmount();
  seeds.push({ ...seed, assetId: "two" });
  open();
  expect(await screen.findByRole("button", { name: "확인 후 2장 등록" })).toBeEnabled();
  localStorage.removeItem("lakomics.discovery.later.v1.review-test");
});
