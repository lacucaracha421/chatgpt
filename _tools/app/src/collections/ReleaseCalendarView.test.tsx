import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { LibraryGateway, ReleaseCalendar, ReleaseCalendarGateway, ReleaseTitle, ReleaseWishlistItem } from "../library/types";
import { releaseDateLabel, releaseEventLine, releaseTokenLabel } from "./releaseCalendarFormat";
import { upcomingRows } from "../home/homeModel";
import { ReleaseCalendarView } from "./ReleaseCalendarView";

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 8, 27, 12));
});
afterEach(() => { cleanup(); vi.useRealTimers(); });

function title(id: string, name: string, date: string | null, precision: ReleaseTitle["precision"], kind: ReleaseTitle["kind"] = "game"): ReleaseTitle {
  return { id, kind, provider: kind === "game" ? "igdb" : "tmdb", externalId: id.slice(id.indexOf(":") + 1), title: name, originalTitle: null, cover: null,
    platforms: kind === "game" ? ["PC", "PS5"] : [], date, precision, region: kind === "game" ? "worldwide" : kind === "anime" ? "JP" : "korea", popularity: 1, dates: [] };
}

function calendar(entries: ReleaseCalendar["entries"], sources: ReleaseCalendar["sources"] = [
  { provider: "igdb", fetchedAt: new Date().toISOString(), attemptedAt: null, errorCode: null, due: false },
  { provider: "tmdb", fetchedAt: new Date().toISOString(), attemptedAt: null, errorCode: null, due: false },
]): ReleaseCalendar {
  return { rangeStart: "2026-09-26", rangeEnd: "2027-03-28", entries, sources };
}

function gateway(initial: ReleaseCalendar, wishlist: ReleaseWishlistItem[] = []): ReleaseCalendarGateway {
  let items = wishlist;
  return {
    calendar: vi.fn().mockResolvedValue(initial),
    refresh: vi.fn().mockResolvedValue(initial),
    refreshNow: vi.fn().mockResolvedValue(initial),
    wishlist: vi.fn().mockImplementation(async () => items),
    add: vi.fn().mockImplementation(async (id: string) => {
      const entry = initial.entries.find(candidate => candidate.id === id)!;
      const item: ReleaseWishlistItem = { ...entry, source: "calendar", addedAt: "", muted: false, lastCheckedAt: null, nextCheckAt: null, released: false, unread: [] };
      items = [...items, item];
      return item;
    }),
    remove: vi.fn().mockImplementation(async (id: string) => { items = items.filter(item => item.id !== id); }),
    setMuted: vi.fn(),
    acknowledge: vi.fn().mockImplementation(async (ids: string[]) => { items = items.map(item => ({ ...item, unread: item.unread.filter(event => !ids.includes(event.id)) })); }),
    runDue: vi.fn(),
  };
}

function mount(api: ReleaseCalendarGateway, onWishlistChange = vi.fn(), props: { query?: string; onOpenSettings?: () => void } = {}) {
  return render(<LibraryProvider gateway={{ releaseCalendar: api } as unknown as LibraryGateway}><ReleaseCalendarView {...props} onWishlistChange={onWishlistChange} /></LibraryProvider>);
}

describe("server calendar handover", () => {
  it("shows a pending wishlist add immediately while retaining the covers", async () => {
    const entry = { ...title("igdb:1", "Pending title", "2026-10-22", "exact"), watched: false };
    const api = gateway(calendar([entry]));
    let resolveAdd!: (item: ReleaseWishlistItem) => void;
    let changed!: () => void;
    api.subscribeChanged = handler => { changed = handler; return () => {}; };
    api.add = vi.fn().mockImplementation(() => new Promise<ReleaseWishlistItem>(resolve => { resolveAdd = resolve; }));
    mount(api);
    await screen.findByText("Pending title");
    fireEvent.click(screen.getByRole("button", { name: "Pending title 관심 목록에 추가" }));
    expect(screen.getByRole("button", { name: "Pending title 관심 목록에서 빼기" })).toBeInTheDocument();
    expect(screen.getByText("Pending title")).toBeInTheDocument();
    await act(async () => { changed(); });
    expect(screen.getByRole("button", { name: "Pending title 관심 목록에서 빼기" })).toBeInTheDocument();
    const item: ReleaseWishlistItem = { ...entry, source: "calendar", addedAt: "", muted: false, lastCheckedAt: null, nextCheckAt: null, released: false, unread: [] };
    api.wishlist = vi.fn().mockResolvedValue([item]);
    await act(async () => { resolveAdd(item); });
    expect(screen.getByRole("button", { name: "Pending title 관심 목록에서 빼기" })).toBeInTheDocument();
  });

  it("restores membership after a real rejected edit without clearing the calendar", async () => {
    const entry = { ...title("igdb:1", "Rejected title", "2026-10-22", "exact"), watched: false };
    const api = gateway(calendar([entry]));
    api.add = vi.fn().mockRejectedValue(new Error("rejected"));
    mount(api);
    await screen.findByText("Rejected title");
    fireEvent.click(screen.getByRole("button", { name: "Rejected title 관심 목록에 추가" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Rejected title 관심 목록에 추가" })).toBeInTheDocument());
    expect(screen.getByText("Rejected title")).toBeInTheDocument();
  });

  it("falls back to a local refresh when the run response observes OFF", async () => {
    const cached = calendar([{ ...title("igdb:1", "Keep title", "2026-10-22", "exact"), watched: false }]);
    const api = gateway(cached);
    api.serverEnabled = vi.fn().mockResolvedValue(true);
    api.serverStatus = vi.fn().mockResolvedValue({ version: 1, busy: false, sources: cached.sources });
    api.requestServerRun = vi.fn().mockResolvedValue({ outcome: "local" });
    mount(api);
    await screen.findByText("Keep title");
    await userEvent.click(screen.getByRole("button", { name: "새로고침" }));
    await waitFor(() => expect(api.refresh).toHaveBeenCalledWith(true));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("swaps the calendar after the requested server wake completes", async () => {
    vi.useFakeTimers();
    const cached = calendar([{ ...title("igdb:1", "Before check", "2026-10-22", "exact"), watched: false }]);
    const fresh = calendar([{ ...title("igdb:2", "After check", "2026-10-23", "exact"), watched: false }]);
    const api = gateway(cached);
    vi.mocked(api.calendar).mockResolvedValueOnce(cached).mockResolvedValue(fresh);
    api.serverEnabled = vi.fn().mockResolvedValue(true);
    const before = { version: 1, busy: false, finishedAt: "before", sources: cached.sources };
    api.serverStatus = vi.fn().mockResolvedValueOnce(before).mockResolvedValueOnce(before)
      .mockResolvedValue({ ...before, finishedAt: "after", sources: fresh.sources });
    api.requestServerRun = vi.fn().mockResolvedValue({ outcome: "queued" });
    mount(api);
    await act(async () => { await vi.advanceTimersByTimeAsync(0); });
    fireEvent.click(screen.getByRole("button", { name: "새로고침" }));
    expect(screen.getByText("Before check")).toBeInTheDocument();
    await act(async () => { await vi.advanceTimersByTimeAsync(1500); });
    expect(screen.getByText("After check")).toBeInTheDocument();
    expect(screen.queryByText("Before check")).toBeNull();
    expect(api.serverStatus).toHaveBeenCalledTimes(3);
    expect(api.refresh).not.toHaveBeenCalled();
  });

});

describe("release calendar wording", () => {
  it("states each precision the way it is known", () => {
    expect(releaseDateLabel("2026-10-22", "exact", 2026)).toBe("10.22");
    expect(releaseDateLabel("2026-10-01", "month", 2026)).toBe("10월 중");
    expect(releaseDateLabel("2027-01-01", "month", 2026)).toBe("2027년 1월 중");
    expect(releaseDateLabel("2027-01-01", "quarter", 2026)).toBe("2027 Q1");
    expect(releaseDateLabel("2027-01-01", "year", 2026)).toBe("2027년 중");
    expect(releaseDateLabel(null, "tbd", 2026)).toBe("미정");
    expect(releaseTokenLabel("2026-Q4", 2026)).toBe("2026 Q4");
    expect(releaseTokenLabel("2026-11", 2026)).toBe("11월 중");
    expect(releaseEventLine({ id: "e", itemId: "igdb:1", kind: "date_changed", previousValue: "2026-10-02", currentValue: "2026-10-09", detectedAt: "", readAt: null }, 2026)).toBe("발매일 변경 · 10.2 → 10.9");
  });

});

it("preserves anime kind and Japanese broadcast wording in Home rows", () => {
  const watched: ReleaseWishlistItem = {
    ...title("tmdb:tv:123:s2", "애니 · 시즌 2", "2026-10-09", "exact", "anime"),
    source: "calendar", addedAt: "", muted: false, lastCheckedAt: null, nextCheckAt: null, released: false, unread: [],
  };
  const rows = upcomingRows([], new Map(), new Map(), [watched], "2026-09-27");
  expect(rows).toHaveLength(1);
  // Home shows only the kind chip for movies and anime (2026-09-28), no "일본 방영" text.
  expect(rows[0]).toMatchObject({ kind: "anime", detail: "", name: "애니 · 시즌 2" });
});
