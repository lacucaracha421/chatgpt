vi.mock("./physical/collectibleRuntime", async importOriginal => ({ ...await importOriginal<typeof import("./physical/collectibleRuntime")>(), acquireCover: (_request: unknown, callback: (value: null) => void) => { callback(null); return () => undefined; } }));
import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { CollectionSummary, LibraryGateway, LaunchBoxSpineBatchResult, LaunchBoxSpineProgress, LaunchBoxSpineOutcome } from "../library/types";
import { CollectionBrowser } from "./CollectionBrowser";
import { createDefaultCollectionLibraryState } from "./collectionLibrary";
import { requestMissingGameSpine } from "./launchBoxSpines";
import { resetShelfCasesForTests } from "./case/shelfCaseInfo";
afterEach(() => { cleanup(); resetShelfCasesForTests(); });
const game = { id: "a", name: "게임", type: "game", updatedAt: "r", platforms: "Switch 2", unreadReleaseCount: 0, createdAt: "r", showcase: false } as CollectionSummary;
const outcome = (id: string, status: LaunchBoxSpineOutcome["status"]): LaunchBoxSpineOutcome => ({ collectionId: id, status, reason: "", artworkId: null, databaseId: null, platform: null, fileName: null, region: null, cached: false });
function setup() {
  const gateway = { listCollectionWorkArtworks: vi.fn().mockResolvedValue([]), listCollectionShelfCases: vi.fn().mockResolvedValue([]), fetchLaunchBoxSpines: vi.fn<NonNullable<LibraryGateway["fetchLaunchBoxSpines"]>>() };
  const changed = vi.fn().mockResolvedValue(undefined);
  function Browser() {
    return <LibraryProvider gateway={gateway as unknown as LibraryGateway}><CollectionBrowser
      collections={[game, { ...game, id: "b" }, { ...game, id: "c" }, { ...game, id: "d" }, { ...game, id: "e" }, { ...game, id: "manga", type: "manga" }]} typeFilter="game" showcase={false}
      libraryState={createDefaultCollectionLibraryState().game} onLibraryStateChange={vi.fn()} onViewChange={vi.fn()} onChanged={changed} /></LibraryProvider>;
  }
  return { gateway, changed, Browser };
}
async function start() {
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "보기" }));
  await user.click(screen.getByRole("button", { name: "책등 받기" }));
  return user;
}
it("follows the cursor, displays cumulative progress, prevents another batch and summarises", async () => {
  const { gateway, changed, Browser } = setup();
  let finish!: (value: LaunchBoxSpineBatchResult) => void;
  let report!: (value: LaunchBoxSpineProgress) => void;
  let job = "";
  gateway.fetchLaunchBoxSpines.mockImplementation(async (request, progress) => {
    if (request.action === "cancel") throw new Error("unexpected cancel");
    if (request.informationOnly) return { jobId: request.jobId, outcomes: [], nextCursor: null, hasMore: false, cancelled: false, platformsFilled: 0 };
    if (!request.afterCollectionId) return { jobId: request.jobId, outcomes: [outcome("a", "matched")], nextCursor: "a", hasMore: true, cancelled: false };
    job = request.jobId; report = progress!;
    return new Promise(resolve => { finish = resolve; });
  });
  render(<Browser />); const user = await start();
  await waitFor(() => expect(gateway.fetchLaunchBoxSpines).toHaveBeenCalledTimes(3));
  expect(gateway.fetchLaunchBoxSpines.mock.calls[0][0]).toMatchObject({ action: "run", limit: 50, informationOnly: true });
  expect(gateway.fetchLaunchBoxSpines.mock.calls[1][0]).toMatchObject({ action: "run", limit: 50 });
  expect(gateway.fetchLaunchBoxSpines.mock.calls[2][0]).toMatchObject({ action: "run", limit: 50, afterCollectionId: "a" });
  expect(gateway.listCollectionShelfCases.mock.calls.flatMap(args => args[0])).not.toContain("manga");
  act(() => report({ jobId: job, phase: "game_completed", processed: 1, total: 2, outcome: outcome("b", "no_match") }));
  expect(document.querySelector(".collection-toolbar__spine-status")).toHaveTextContent(/^책등 2\/5$/);
  // While it runs, 관리 swaps the row for the progress and its own 취소 (the top bar keeps the indicator).
  expect(screen.queryByRole("button", { name: "책등 받기" })).toBeNull();
  expect(screen.getByRole("button", { name: "책등 받기 취소" })).toBeInTheDocument();
  await user.keyboard("{Escape}");
  await act(async () => finish({ jobId: job, outcomes: [outcome("b", "no_match"), outcome("c", "ambiguous"), outcome("d", "failed"), outcome("e", "skipped")], nextCursor: "e", hasMore: false, cancelled: false }));
  expect(screen.getByText("책등 1개 받음 · 못 찾음 1 · 애매함 1 · 실패 1 · 플랫폼 0개 채움")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "취소" })).toBeNull();
  expect(changed).toHaveBeenCalledOnce();
});
it("cancels the active job and stops before another cursor call", async () => {
  const { gateway, Browser } = setup();
  let finish!: (value: LaunchBoxSpineBatchResult) => void;
  let job = "";
  gateway.fetchLaunchBoxSpines.mockImplementation(async request => {
    if (request.action === "cancel") return { jobId: request.jobId, outcomes: [], cancelled: true, nextCursor: null, hasMore: false };
    job = request.jobId; return new Promise(resolve => { finish = resolve; });
  });
  render(<Browser />); const user = await start();
  await waitFor(() => expect(gateway.fetchLaunchBoxSpines).toHaveBeenCalledOnce());
  await user.click(screen.getByRole("button", { name: "취소" }));
  expect(gateway.fetchLaunchBoxSpines).toHaveBeenLastCalledWith({ action: "cancel", jobId: job });
  expect(screen.getByRole("button", { name: "취소" })).toBeDisabled();
  await act(async () => finish({ jobId: job, outcomes: [outcome("a", "matched")], cancelled: true, nextCursor: "a", hasMore: true }));
  expect(gateway.fetchLaunchBoxSpines).toHaveBeenCalledTimes(2);
  expect(screen.getByText("책등 0개 받음 · 못 찾음 0 · 애매함 0 · 실패 0 · 플랫폼 0개 채움 · 취소됨")).toBeInTheDocument();
});
it("retries failed outcomes and information failures without a warning", async () => {
  vi.useFakeTimers();
  try {
    for (const failure of [outcome("a", "failed"), { ...outcome("a", "skipped"), informationError: "offline" }]) {
      const gateway = { fetchLaunchBoxSpine: vi.fn().mockResolvedValueOnce(failure).mockResolvedValue(outcome("a", "matched")) } as unknown as LibraryGateway;
      await expect(requestMissingGameSpine(gateway, "", game, [])).resolves.toBeNull();
      vi.advanceTimersByTime(30_000);
      await expect(requestMissingGameSpine(gateway, "", game, [])).resolves.toMatchObject({ status: "matched" });
      expect(gateway.fetchLaunchBoxSpine).toHaveBeenCalledTimes(2);
    }
  } finally { vi.useRealTimers(); }
});

it("settles an authority fence quietly across automatic detail reopens", async () => {
  const gateway = { fetchLaunchBoxSpine: vi.fn().mockRejectedValue({code:"collection_authority_operation_unavailable",message:"서버 이전 후 다음 단계에서 다시 지원합니다."}) } as unknown as LibraryGateway;
  const first = await requestMissingGameSpine(gateway,"authority-library",game,[]);
  expect(first).toMatchObject({status:"skipped",reason:"authority_fenced"});
  expect(await requestMissingGameSpine(gateway,"authority-library",game,[])).toBe(first);
  expect(gateway.fetchLaunchBoxSpine).toHaveBeenCalledTimes(1);
});
