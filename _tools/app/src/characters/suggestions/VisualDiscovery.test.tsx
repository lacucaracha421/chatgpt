import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { suggestionApi } from "./client";
import { VisualDiscovery } from "./VisualDiscovery";

vi.mock("@tauri-apps/api/core", async importOriginal => ({
  ...await importOriginal<typeof import("@tauri-apps/api/core")>(), invoke: vi.fn(),
}));

beforeEach(() => { vi.spyOn(suggestionApi, "groups").mockResolvedValue([]); });
afterEach(() => { vi.restoreAllMocks(); vi.mocked(invoke).mockReset(); });

function visualResults(scan: unknown) {
  return vi.mocked(invoke)
    .mockResolvedValueOnce({ seeds: [], targets: [], decided: [] })
    .mockResolvedValueOnce(scan);
}

it("registers only the checked examples under the inferred series with their original hashes", async () => {
  const images = ["a", "b", "c"].map(assetId => ({ assetId, contentHash: assetId.repeat(64) }));
  visualResults({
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

it("combines only chosen groups from the same series and keeps exclusions when switching groups", async () => {
  const group = (id: string, seriesId: string, seriesIndex: number, nearest: number[], strong = 0) => ({
    seriesId, seriesName: seriesId, seriesIndex, nearest, strong,
    images: [0, 1, 2].map(n => ({ assetId: id + n, contentHash: id.repeat(63) + n })),
  });
  const [a, b, c, other] = [
    group("a", "Sky", 0, [1, 2], 1), group("b", "Sky", 1, [0, 2]),
    group("c", "Sky", 2, [1, 0]), group("d", "Sea", 0, []),
  ];
  visualResults({ eligible: 12, usable: 12, groups: [b, other, a, c] })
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

it("combines identical tags automatically and remembers a corrected Korean name", async () => {
  const tag = "lorelei_(reverse:1999)";
  const groups = [0, 1, 2].map(i => ({
    seriesId: "s", seriesName: "리버스", seriesIndex: i, nearest: [[1, 2], [2, 0], [0, 1]][i],
    strong: 1, nameTag: i === 1 ? "melania_(reverse:1999)" : tag,
    images: [0, 1].map(n => ({ assetId: i + "-" + n, contentHash: "h" })),
  }));
  visualResults({ eligible: 6, usable: 6, groups, named: true })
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

it("postpones only the reviewed set across a restart and brings it back for a new image", async () => {
  const seed = { seriesId: "s", seriesName: "리버스", tag: "lucy_(reverse:1999)", assetId: "one", contentHash: "hash", score: .99 };
  const seeds = [seed];
  vi.mocked(invoke).mockImplementation(async cmd => cmd === "discovery_inbox"
    ? { seeds: [...seeds], targets: [], decided: [] } : { groups: [] });
  const open = () => render(<VisualDiscovery scope="review-test" onSaved={vi.fn()} />);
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
