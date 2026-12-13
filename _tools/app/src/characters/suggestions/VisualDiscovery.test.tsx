import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { VisualDiscovery } from "./VisualDiscovery";

vi.mock("@tauri-apps/api/core", async importOriginal => ({
  ...await importOriginal<typeof import("@tauri-apps/api/core")>(), invoke: vi.fn(),
}));

it("registers only the checked examples under the inferred series with their original hashes", async () => {
  const images = ["a", "b", "c"].map(assetId => ({ assetId, contentHash: assetId.repeat(64) }));
  vi.mocked(invoke).mockResolvedValueOnce({
    eligible: 3, usable: 3, groups: [{ seriesId: "s", seriesName: "시리즈", images, seriesIndex: 0, nearest: [], strong: 0 }],
  }).mockResolvedValueOnce({ displayName: "새봄", manualOnly: true });
  const saved = vi.fn();
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={saved} />);
  await user.click(screen.getByRole("button", { name: "외형으로 찾기" }));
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
  vi.mocked(invoke).mockResolvedValueOnce({ eligible: 12, usable: 12, groups: [b, other, a, c] })
    .mockResolvedValueOnce({ displayName: "민트", manualOnly: false });
  const user = userEvent.setup();
  render(<VisualDiscovery onSaved={vi.fn()} />);
  await user.click(screen.getByRole("button", { name: "외형으로 찾기" }));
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
  await user.click(screen.getByRole("button", { name: "외형으로 찾기" }));
  expect(await screen.findByRole("button", { name: "1번째 묶음 2장 함께 등록" })).toBeEnabled();
  await user.click(screen.getByRole("button", { name: /Sky 4장/ }));
  expect(screen.getByRole("button", { name: "1번째 묶음 5장 함께 등록" })).toBeEnabled();
});
