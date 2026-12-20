import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { CommandPalette, type PaletteDescriptionSearch } from "./CommandPalette";
import { readRecent } from "./findModel";
import type { NavigationEntry } from "./navigationEntries";
import type { DescriptionSearchResult, DescriptionSearchStatus } from "../library/types";
import { DESCRIPTION_SEARCH_LIMIT, type DescriptionSearchSource } from "../assets/descriptionSearch";

let testNumber = 0;
const nextKey = () => `description-find-test-${testNumber++}`;
afterEach(() => { cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); });

const status = (available = true): DescriptionSearchStatus => ({ available, indexed: 10, qwenIndexed: 10, precise: true, worker: "ready" });
const result = (...assetIds: string[]): DescriptionSearchResult => ({ route: "cosine", assetIds, precise: true });
const entries: NavigationEntry[] = [{ id: "place", group: "place", label: "첫눈내리는폴더", icon: null, run: vi.fn() }];

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}

function setup({ available = true, search = vi.fn(async (query: string) => result(`${query}-1`, `${query}-2`)) }: { available?: boolean; search?: ReturnType<typeof vi.fn> } = {}) {
  const open = vi.fn();
  const source = { status: vi.fn(async () => status(available)), prewarm: vi.fn(async () => undefined), search };
  const descriptionSearch: PaletteDescriptionSearch = { source: { ...source, search: search as unknown as DescriptionSearchSource["search"] }, open };
  const recentKey = nextKey();
  const view = render(<CommandPalette open onClose={vi.fn()} entries={entries} recentKey={recentKey} descriptionSearch={descriptionSearch} />);
  return { ...view, open, source, search, recentKey, input: screen.getByRole("combobox") };
}

/** Let the status read (and other settled promises) land. */
const ticks = async () => { for (let index = 0; index < 6; index += 1) await Promise.resolve(); };
const flush = () => act(ticks);
const pause = (ms: number) => act(async () => { vi.advanceTimersByTime(ms); await ticks(); });
const type = (input: HTMLElement, value: string) => fireEvent.change(input, { target: { value } });
const thumbs = () => [...document.body.querySelectorAll<HTMLImageElement>(".command-palette__thumb img")].map(image => decodeURIComponent(image.src.split("/thumbnail/")[1] ?? ""));

describe("이미지 내용 palette group", () => {
  it("runs one request at a time and ignores a stale answer", async () => {
    vi.useFakeTimers();
    const first = deferred<DescriptionSearchResult>();
    const second = deferred<DescriptionSearchResult>();
    const search = vi.fn().mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const { input } = setup({ search });
    await flush();
    type(input, "눈 내리는");
    await pause(400);
    type(input, "비 오는 거리");
    await pause(400);
    expect(search).toHaveBeenCalledTimes(1);
    await act(async () => { first.resolve(result("snow-1")); await ticks(); });
    expect(thumbs()).toEqual([]);
    expect(search).toHaveBeenCalledTimes(2);
    expect(search).toHaveBeenLastCalledWith("비 오는 거리", DESCRIPTION_SEARCH_LIMIT);
    await act(async () => { second.resolve(result("rain-1")); await ticks(); });
    expect(thumbs()).toEqual(["rain-1"]);
  });

  it("opens the result state on Enter with the typed query and does not record it as recent", async () => {
    const { input, open, recentKey } = setup();
    await flush();
    type(input, "눈 내리는 겨울");
    fireEvent.keyDown(input, { key: "Enter", keyCode: 229 });
    expect(open).not.toHaveBeenCalled();
    fireEvent.keyDown(input, { key: "Enter" });
    expect(open).toHaveBeenCalledExactlyOnceWith("눈 내리는 겨울");
    expect(readRecent(recentKey)).not.toContain("description-search");
  });

});

// Exercise the retained feature while the shipped default remains paused.
vi.mock("../../nl-search-runtime/enabled.json", () => ({ default: true }));
