import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { LibraryGateway, MangaIndexIdentity, MangaLocalIndex } from "../library/types";
import { MangaIndex, MangaIndexToken } from "./MangaIndex";
import { useState } from "react";
const tag = (n: number) => ({ kind: "tag" as const, namespace: "female", value: `tag${n}`, label: `태그 ${n}`, count: 12 - n });
afterEach(cleanup);
function gatewayFixture() {
  let pins: MangaIndexIdentity[] = [];
  let local: MangaLocalIndex = { folders: [{ name: "작가 A", relativePath: "작가 A", seriesCount: 3, seriesIds: ["a", "b", "c"] }], vanished: [{ name: "gone", relativePath: "gone", seriesCount: 2, seriesIds: ["x", "y"] }, { name: "old", relativePath: "old", seriesCount: 1, seriesIds: ["z"] }] };
  return { open: vi.fn(), close: vi.fn(),
    getMangaFrequentIndex: vi.fn(async () => ({ bookmarkCount: 12, tagLimit: 8, artistLimit: 5, tags: Array.from({ length: 10 }, (_, n) => tag(n)), artists: Array.from({ length: 6 }, (_, n) => ({ kind: "artist" as const, namespace: "artist", value: `artist${n}`, label: `작가 ${n}`, count: 6 - n })) })),
    listMangaIndexPins: vi.fn(async () => [...pins]),
    addMangaIndexPin: vi.fn(async (pin: MangaIndexIdentity) => { pins.push(pin); }),
    removeMangaIndexPin: vi.fn(async (pin: MangaIndexIdentity) => { pins = pins.filter(p => p.value !== pin.value); }),
    getMangaLocalIndex: vi.fn(async () => local),
    purgeVanishedMangaFolders: vi.fn(async (paths: string[]) => { const removedFolders = local.vanished.filter(f => paths.includes(f.relativePath)); local = { ...local, vanished: local.vanished.filter(f => !paths.includes(f.relativePath)) }; return { removedFolders, removedSeriesCount: 2, backupPath: "/test/backups/verified.sqlite" }; }),
  };
}
function Fixture({ local = false, onPurge = async () => {}, onFolder = vi.fn() }: { local?: boolean; onPurge?: () => Promise<void>; onFolder?: (folder: string | null) => void }) {
  const [filter, setFilter] = useState<MangaIndexIdentity | null>(null);
  return <><MangaIndexToken filter={filter} onClear={() => setFilter(null)} /><MangaIndex source={local ? "local" : "all"} filter={filter} onFilter={setFilter} folder={null} onFolder={onFolder} localCount={6} revision={0} onLocalIndex={() => {}} onPurge={onPurge} /></>;
}
function mount(gateway: ReturnType<typeof gatewayFixture>, props = {}) {
  return render(<LibraryProvider gateway={gateway as unknown as LibraryGateway}><Fixture {...props} /></LibraryProvider>);
}
describe("PC Manga index", () => {
  it("shows the root safety reason and removes stale purge choices after a failed reload", async () => {
    const gateway = gatewayFixture();
    const view = render(<LibraryProvider gateway={gateway as unknown as LibraryGateway}><MangaIndex source="local" filter={null} onFilter={() => {}} folder={null} onFolder={() => {}} localCount={6} revision={0} onLocalIndex={() => {}} onPurge={async () => {}} /></LibraryProvider>);
    await userEvent.click(await screen.findByRole("button", { name: "목록 보기" }));
    const message = "망가 폴더 정리를 중단했습니다. 저장된 작품이 있지만 루트 폴더가 비어 있습니다.";
    gateway.getMangaLocalIndex.mockRejectedValue({ code: "unsafe_manga_root", message });
    view.rerender(<LibraryProvider gateway={gateway as unknown as LibraryGateway}><MangaIndex source="local" filter={null} onFilter={() => {}} folder={null} onFolder={() => {}} localCount={6} revision={1} onLocalIndex={() => {}} onPurge={async () => {}} /></LibraryProvider>);
    expect(await screen.findByText(message)).toBeVisible();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "목록 보기" })).not.toBeInTheDocument();
    expect(gateway.purgeVanishedMangaFolders).not.toHaveBeenCalled();
  });
  it("withdraws the purge offer when the root changes after the review opens", async () => {
    const gateway = gatewayFixture();
    const message = "망가 폴더 정리를 중단했습니다. 루트 폴더 또는 드라이브가 이전과 다릅니다.";
    gateway.purgeVanishedMangaFolders.mockRejectedValue({ code: "unsafe_manga_root", message });
    mount(gateway, { local: true });
    await userEvent.click(await screen.findByRole("button", { name: "목록 보기" }));
    await userEvent.click(screen.getByRole("button", { name: "백업하고 2개 지우기" }));
    expect(await screen.findByText(message)).toBeVisible();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "목록 보기" })).not.toBeInTheDocument();
  });
  it("keeps cleanup success but withdraws remaining choices when the subsequent root check fails", async () => {
    const gateway = gatewayFixture();
    mount(gateway, { local: true });
    await userEvent.click(await screen.findByRole("button", { name: "목록 보기" }));
    gateway.getMangaLocalIndex.mockRejectedValue({ code: "unsafe_manga_root", message: "루트 드라이브가 이전과 다릅니다." });
    await userEvent.click(screen.getByRole("button", { name: "백업하고 2개 지우기" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("루트 드라이브가 이전과 다릅니다."));
    expect(screen.getByRole("status")).toHaveTextContent("백업 완료");
    expect(screen.queryByRole("button", { name: "목록 보기" })).not.toBeInTheDocument();
  });
  it("reports committed cleanup accurately when the following grid refresh fails", async () => {
    const gateway = gatewayFixture();
    mount(gateway, { local: true, onPurge: vi.fn().mockRejectedValue(new Error("refresh failed")) });
    await userEvent.click(await screen.findByRole("button", { name: "목록 보기" }));
    await userEvent.click(screen.getByRole("button", { name: "백업하고 2개 지우기" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(screen.getByRole("status")).toHaveTextContent("백업 완료. 목록을 새로 불러오지 못했습니다");
  });
  it("keeps failed purge review open, supports cancel, and disables an empty selection", async () => {
    const gateway=gatewayFixture();gateway.purgeVanishedMangaFolders.mockRejectedValue(new Error("restored"));mount(gateway,{local:true});
    await userEvent.click(await screen.findByRole("button",{name:"목록 보기"}));
    await userEvent.click(screen.getByRole("button",{name:"백업하고 2개 지우기"}));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("정리하지 못했습니다"));
    for(const checkbox of screen.getAllByRole("checkbox")) await userEvent.click(checkbox);
    expect(screen.getByRole("button",{name:"백업하고 0개 지우기"})).toBeDisabled();
    await userEvent.click(screen.getByRole("button",{name:"취소"}));expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
