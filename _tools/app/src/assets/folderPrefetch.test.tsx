import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { AssetView } from "../library/types";
import { FOLDER_PREFETCH_DWELL_MS, FolderPrefetchContext, invalidateFolderPrefetch, prefetchRead, prefetchedRead, resetFolderPrefetch, useFolderPrefetchIntent, type FolderPrefetchPlan } from "./folderPrefetch";

const api = { read: vi.fn<(id: string) => Promise<string>>() };
const folder = (id: string): AssetView => ({ kind: "classification", classificationId: id });
const plan = vi.fn<FolderPrefetchPlan>(view => view.kind === "classification" && view.classificationId
  ? [prefetchRead(api, "read", view.classificationId, () => api.read(view.classificationId!))] : null);
const switchRead = (id: string) => prefetchedRead(api, "read", id, () => api.read(id));

function Folders({ ids }: { ids: string[] }) {
  const intent = useFolderPrefetchIntent();
  return <>{ids.map(id => <button key={id} {...intent(folder(id))}>{id}</button>)}</>;
}
const renderFolders = (...ids: string[]) => render(<FolderPrefetchContext.Provider value={{ current: plan }}><Folders ids={ids} /></FolderPrefetchContext.Provider>);
const enter = (id: string, init: PointerEventInit = { pointerType: "mouse" }) => fireEvent.pointerEnter(screen.getByRole("button", { name: id }), init);
beforeEach(() => {
  vi.useFakeTimers();
  api.read.mockReset().mockImplementation(async id => `page ${id}`);
  plan.mockClear();
});
afterEach(() => { cleanup(); resetFolderPrefetch(); vi.useRealTimers(); });

it("reads once after the dwell, and the switch takes that result instead of reading again", async () => {
  renderFolders("a");
  enter("a");
  act(() => { vi.advanceTimersByTime(FOLDER_PREFETCH_DWELL_MS); });
  expect(api.read).toHaveBeenCalledTimes(1);
  expect(api.read).toHaveBeenCalledWith("a");
  await expect(switchRead("a")).resolves.toBe("page a");
  expect(api.read).toHaveBeenCalledTimes(1);
  // One-shot: a later reload of the same folder reads normally.
  await expect(switchRead("a")).resolves.toBe("page a");
  expect(api.read).toHaveBeenCalledTimes(2);
});

it("keys a read by its exact arguments and API object", async () => {
  const other = { read: vi.fn(async () => "other") };
  void prefetchRead(api, "browse", { seriesId: "s", limit: 100, after: null }, () => api.read("s"));
  await prefetchedRead(other, "browse", { seriesId: "s", limit: 100, after: null }, other.read);
  expect(other.read).toHaveBeenCalledTimes(1);
  await prefetchedRead(api, "browse", { seriesId: "s", limit: 50, after: null }, () => api.read("s"));
  expect(api.read).toHaveBeenCalledTimes(2);
  // Property order does not matter.
  await prefetchedRead(api, "browse", { after: null, limit: 100, seriesId: "s" }, () => api.read("s"));
  expect(api.read).toHaveBeenCalledTimes(2);
});

it("drops only the reads tagged with a folder whose members changed", async () => {
  const listener = vi.fn();
  const { onFolderPrefetchInvalidated } = await import("./folderPrefetch");
  const stop = onFolderPrefetchInvalidated(listener);
  prefetchRead(api, "read", "a", () => api.read("a"), "a");
  prefetchRead(api, "read", "b", () => api.read("b"), "b");
  prefetchRead(api, "read", "plain", () => api.read("plain"));
  expect(api.read).toHaveBeenCalledTimes(3);
  invalidateFolderPrefetch("a");
  // The mount-wide revision caches (suggestions, counts) are not cleared for a member change.
  expect(listener).not.toHaveBeenCalled();
  await switchRead("a");
  await switchRead("b");
  await switchRead("plain");
  expect(api.read.mock.calls.map(([id]) => id)).toEqual(["a", "b", "plain", "a"]);
  stop();
});
