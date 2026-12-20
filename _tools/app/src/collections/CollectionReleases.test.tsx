import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { CollectionSummary, CollectionTrackingGateway, CollectionUpdateStatus, LibraryGateway, ReleaseBoardEntry, ReleaseInboxItem } from "../library/types";
import { CollectionReleases } from "./CollectionReleases";
import { koreanReleaseLedger, releaseLedgerCounts } from "./releaseLedger";
import { invalidateReleaseData, resetReleaseDataForTests, useReleaseData, type ReleaseData } from "./releaseData";

const today = "2026-09-29";
const work = (id: string) => ({ id, name: id, type: "manga", unreadReleaseCount: 0 }) as CollectionSummary;
const entry = (id: string, owned: number, volumes: [number, string | null, "released" | "upcoming" | null][]): ReleaseBoardEntry => ({
  collectionId: id, releaseWatch: { enabled: true, available: true }, ownedVolumes: [{ editionIndex: 0, count: owned }],
  releaseSchedule: { kakao: { editionIndex: 0, checkedAt: "2026-09-29T15:20:00", volumes: volumes.map(([volumeNumber, date, status]) => ({ volumeNumber, date, status })) }, mangadex: null },
});
const notice = (id: string, volumeNumber: number, provider: ReleaseInboxItem["provider"] = "kakao"): ReleaseInboxItem => ({
  collectionId: id, collectionName: id, provider, event: { id: `${id}-${volumeNumber}`, kind: "new_volume", volumeNumber, previousValue: null, currentValue: null, detectedAt: "2026-09-29T15:20:00" },
});
const works = ["먼 예정", "지난 미보유", "새 권", "가까운 예정"].map(work);
const data: ReleaseData = { board: new Map([
  ["새 권", entry("새 권", 23, [[24, "2026-09-22", "released"], [25, "2027-01-05", "upcoming"]])],
  ["지난 미보유", entry("지난 미보유", 3, [[4, "2026-08-01", "released"], [5, "2026-08-10", "released"], [6, "2026-08-19", "released"]])],
  ["가까운 예정", entry("가까운 예정", 7, [[8, "2026-09-30", "upcoming"]])],
  ["먼 예정", entry("먼 예정", 13, [[14, "2026-10-21", "upcoming"]])],
]), inbox: [notice("새 권", 24)] };
const byWork = new Map([["새 권", data.inbox]]);

beforeEach(() => { vi.useFakeTimers({ toFake: ["Date"] }); vi.setSystemTime(new Date("2026-09-29T16:00:00")); });
afterEach(() => { cleanup(); resetReleaseDataForTests(); vi.useRealTimers(); });

function setup(extra: Partial<CollectionTrackingGateway> = {}) {
  const api = { acknowledge: vi.fn().mockResolvedValue(undefined), ...extra } as unknown as CollectionTrackingGateway;
  const onOpen = vi.fn();
  const onChanged = vi.fn();
  const props = { provider: "kakao" as const, collections: works, data, loading: false, error: null, coverUrl: () => null, onOpen, onChanged, onProviderChange: vi.fn() };
  const wrap = (children: React.ReactNode) => <LibraryProvider gateway={{ collectionTracking: api } as LibraryGateway}>{children}</LibraryProvider>;
  return { api, onOpen, onChanged, props, wrap };
}

it("counts exclusive volume kinds and orders new, released/unowned, then upcoming by date", () => {
  const rows = koreanReleaseLedger(works, data.board, byWork, today);
  expect(rows.map(row => row.work.id)).toEqual(["새 권", "지난 미보유", "가까운 예정", "먼 예정"]);
  expect(releaseLedgerCounts(rows)).toEqual({ fresh: 1, unowned: 3, upcoming: 3 });
  expect(rows[0]).toMatchObject({ owned: 23, status: "NEW", date: "2027-01-05", chips: [{ kind: "new", label: "24권" }, { kind: "upcoming", label: "25권 2027.1.5" }] });
  expect(rows[1]).toMatchObject({ date: "2026-08-19", status: "미보유 3", chips: [{ kind: "plain" }, { kind: "plain" }, { kind: "plain" }] });
  expect(rows[2]).toMatchObject({ status: "D-1", chips: [{ label: "8권 9.30" }] });
  expect(rows[3]).toMatchObject({ status: "D-22" });
});

it("keeps the previous ledger, covers and counts inert while refreshing, then swaps once", () => {
  const { props, wrap, onOpen } = setup();
  const view = render(wrap(<CollectionReleases {...props} coverUrl={() => "/cover-a"} />));
  const table = screen.getByRole("table");
  const row = screen.getByRole("row", { name: "새 권" });
  view.rerender(wrap(<CollectionReleases {...props} collections={[]} data={null} loading coverUrl={() => "/cover-a"} />));
  expect(screen.getByRole("table")).toBe(table);
  expect(screen.getByRole("row", { name: "새 권" })).toBe(row);
  expect(screen.getByLabelText("권별 집계")).toHaveTextContent("미소장 4권");
  expect(row.closest(".collection-releases__body")).toHaveAttribute("inert");
  expect(screen.queryByText("소장하지 않은 정발 권 없음")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("신간 읽는 중")).not.toBeInTheDocument();
  expect(row.querySelector("img")).toHaveAttribute("src", "/cover-a");
  fireEvent.click(row);
  expect(onOpen).not.toHaveBeenCalled();
  view.rerender(wrap(<CollectionReleases {...props} collections={[]} data={{ board: new Map(), inbox: [] }} />));
  expect(screen.queryByRole("table")).not.toBeInTheDocument();
  expect(screen.getByText("신간 알림 켠 만화 없음")).toBeInTheDocument();
});

it("clears NEW immediately without a reload, leaves other actions usable and survives stale reads", async () => {
  let complete!: () => void;
  const notices = [notice("새 권", 24), notice("지난 미보유", 6)];
  const { api, props, wrap, onChanged } = setup({ releaseBoard: vi.fn().mockResolvedValue([...data.board.values()]), listInbox: vi.fn().mockResolvedValue(notices), acknowledge: vi.fn().mockImplementation(() => new Promise<void>(resolve => { complete = resolve; })) });
  function View() {
    const release = useReleaseData(api, works, true);
    return <CollectionReleases {...props} data={release.data} loading={release.loading} />;
  }
  render(wrap(<View />));
  await screen.findByRole("button", { name: "새 권 확인" });
  const rows = screen.getAllByRole("row");
  const other = screen.getByRole("row", { name: "지난 미보유" });
  await userEvent.click(screen.getByRole("button", { name: "새 권 확인" }));
  expect(within(screen.getByRole("row", { name: "새 권" })).queryByText("NEW")).not.toBeInTheDocument();
  expect(screen.getByLabelText("권별 집계")).toHaveTextContent("미소장 4권");
  expect(within(other).getByRole("button", { name: "지난 미보유 확인" })).toBeEnabled();
  expect(screen.getAllByRole("row")).toEqual(rows);
  expect(api.listInbox).toHaveBeenCalledTimes(1);
  expect(onChanged).not.toHaveBeenCalled();
  act(() => invalidateReleaseData());
  await waitFor(() => expect(api.listInbox).toHaveBeenCalledTimes(2));
  await act(async () => complete());
  await waitFor(() => expect(screen.getByRole("button", { name: "지난 미보유 확인" })).toBeEnabled());
  expect(within(screen.getByRole("row", { name: "새 권" })).queryByText("NEW")).not.toBeInTheDocument();
});

const checkStatus = (over: Partial<CollectionUpdateStatus> = {}): CollectionUpdateStatus => ({
  provider: "kakao", checked: 0, changedCollections: 0, failed: 0, remaining: 0, requests: 0, elapsedMs: 0, networkMs: 0, throttleMs: 0,
  startedAt: null, finishedAt: null, retryAt: null, stopReason: null, busy: false, ...over,
});

it("asks the server to check when it owns Kakao checks, follows it for a bounded time, and does no local check", async () => {
  vi.useFakeTimers({ now: new Date("2026-09-29T16:00:00") });
  const runUpdates = vi.fn();
  const updateStatus = vi.fn().mockResolvedValue(checkStatus({ busy: true, remaining: 3 }));
  const requestServerCheck = vi.fn().mockResolvedValue({ outcome: "started", status: checkStatus({ busy: true, remaining: 3 }) });
  const { props, wrap, onChanged } = setup({ runUpdates, updateStatus, serverChecks: vi.fn().mockResolvedValue(true), requestServerCheck });
  render(wrap(<CollectionReleases {...props} />));
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "새로고침" }));
  await act(async () => { await vi.advanceTimersByTimeAsync(0); });
  expect(requestServerCheck).toHaveBeenCalledWith("kakao");
  expect(onChanged).not.toHaveBeenCalled();
  // The server stays busy, yet following it stops after the bounded number of reads.
  await act(async () => { await vi.advanceTimersByTimeAsync(30_000); });
  expect(onChanged).toHaveBeenCalledTimes(1);
  expect(runUpdates).not.toHaveBeenCalled();
  expect(requestServerCheck).toHaveBeenCalledTimes(1);
});

it("falls back to the local check when the server turns out not to check Kakao (404)", async () => {
  vi.useFakeTimers({ now: new Date("2026-09-29T16:00:00") });
  const runUpdates = vi.fn().mockResolvedValue(checkStatus({ checked: 2 }));
  const requestServerCheck = vi.fn().mockResolvedValue({ outcome: "local" });
  const { props, wrap } = setup({ runUpdates, updateStatus: vi.fn().mockResolvedValue(checkStatus()), serverChecks: vi.fn().mockResolvedValueOnce(true).mockResolvedValue(false), requestServerCheck });
  render(wrap(<CollectionReleases {...props} />));
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "새로고침" }));
  await act(async () => { await vi.advanceTimersByTimeAsync(0); });
  expect(requestServerCheck).toHaveBeenCalledTimes(1);
  expect(runUpdates).toHaveBeenCalledWith("kakao");
});

it("stops with a message when the server declines although the gate is still cached (409/503)", async () => {
  vi.useFakeTimers({ now: new Date("2026-09-29T16:00:00") });
  const runUpdates = vi.fn().mockResolvedValue(checkStatus({ remaining: 5 }));
  const requestServerCheck = vi.fn().mockResolvedValue({ outcome: "local" });
  const { props, wrap } = setup({ runUpdates, updateStatus: vi.fn().mockResolvedValue(checkStatus()), serverChecks: vi.fn().mockResolvedValue(true), requestServerCheck });
  render(wrap(<CollectionReleases {...props} />));
  await act(async () => {});
  fireEvent.click(screen.getByRole("button", { name: "새로고침" }));
  await act(async () => { await vi.advanceTimersByTimeAsync(10_000); });
  expect(screen.getByRole("alert")).toHaveTextContent("서버 신간 확인 불가");
  expect(runUpdates).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "새로고침" })).toBeEnabled();
});
