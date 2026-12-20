import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { invoke } from "@tauri-apps/api/core";
import { beginNativePhase, nativePerfEnabled } from "./nativePerf";
import { flushPcPerf, initPcPerfLog, pcFolderReady, pcFolderScope, pcNavigation, pcStartupMark, pcStartupRead, pcTabShown, pcViewerOpened, resetPcPerfForTests } from "./pcPerfLog";

let frames: Map<number, FrameRequestCallback>;
let sequence: number;
const ipc = (enabled: boolean) => vi.fn(async (command: string) => command === "perf_log_enabled" ? enabled : undefined);
const init = (send: ReturnType<typeof ipc>) => initPcPerfLog(send as unknown as typeof invoke);
const rows = (send: ReturnType<typeof ipc>) => send.mock.calls.flatMap(call => {
  const args = (call as unknown[])[1] as { lines?: string[] } | undefined;
  return args?.lines?.map(line => JSON.parse(line)) ?? [];
});
function paint() {
  for (let round = 0; round < 2; round++) {
    const current = [...frames.values()]; frames.clear();
    current.forEach(callback => callback(performance.now()));
  }
}
beforeEach(() => {
  vi.useFakeTimers(); frames = new Map(); sequence = 0;
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => { frames.set(++sequence, callback); return sequence; });
  vi.stubGlobal("cancelAnimationFrame", (id: number) => frames.delete(id));
  vi.stubGlobal("PerformanceObserver", class {
    observe = vi.fn(); disconnect = vi.fn(); takeRecords = () => [];
  });
});
afterEach(() => { resetPcPerfForTests(); document.body.innerHTML = ""; vi.useRealTimers(); vi.unstubAllGlobals(); vi.restoreAllMocks(); });

it("disabled performs one startup IPC and never observes, times interactions or writes", async () => {
  const send = ipc(false), mark = vi.spyOn(performance, "mark");
  await init(send); await init(send);
  pcNavigation("home", "assets", "plain", "private/path"); pcStartupMark("homeDataReady");
  vi.advanceTimersByTime(3000); window.dispatchEvent(new Event("pagehide"));
  expect(send).toHaveBeenCalledTimes(1); expect(send).toHaveBeenCalledWith("perf_log_enabled");
  expect(mark).not.toHaveBeenCalled(); expect(nativePerfEnabled()).toBe(false);
});
it("startup read timing preserves replies and errors without recording their payloads", async () => {
  const send = ipc(true); await init(send);
  const value = { privatePath: "secret" };
  expect(await pcStartupRead("home.media", async () => value)).toBe(value);
  const error = new Error("private failure");
  await expect(pcStartupRead("home.media", async () => { throw error; })).rejects.toBe(error);
  flushPcPerf();
  expect(rows(send).filter(row => row.name === "home.media.reply").map(row => row.status)).toEqual(["ok", "error"]);
  expect(JSON.stringify(rows(send))).not.toContain("secret");
  expect(JSON.stringify(rows(send))).not.toContain("private failure");
});
it("superseded tabs and folders are cancelled, with no private scope in payloads", async () => {
  const send = ipc(true); await init(send);
  const scope = pcFolderScope({ kind: "classification", classificationId: "C:/private/folder", characterId: "private-asset-id" });
  pcNavigation("home", "assets", "character", scope);
  pcTabShown("assets");
  pcNavigation("assets", "manga"); paint(); pcTabShown("manga"); paint(); flushPcPerf();
  const interactions = rows(send).filter(row => row.event === "interaction" && row.name !== "startup");
  expect(interactions.map(row => [row.name, row.label, row.status])).toEqual([
    ["tab.switch", "assets", "cancelled"], ["library.folder-switch", "character", "cancelled"], ["tab.switch", "manga", "ok"],
  ]);
  const payload = JSON.stringify(rows(send));
  expect(payload).not.toContain("private"); expect(payload).not.toContain("classificationId"); expect(payload).not.toContain("https:");
});
it("folder waits for actual decoding and never promotes lazy loading", async () => {
  const send = ipc(true); await init(send);
  const host = document.createElement("div"), image = document.createElement("img");
  image.src = "https://private.example/private-asset.jpg"; image.loading = "lazy";
  host.append(image); document.body.append(host);
  const rect = { width: 40, height: 40, top: 0, bottom: 40, left: 0, right: 40, x: 0, y: 0, toJSON() {} };
  vi.spyOn(host, "getBoundingClientRect").mockReturnValue(rect);
  vi.spyOn(image, "getBoundingClientRect").mockReturnValue(rect);
  Object.defineProperties(image, { complete: { value: true }, naturalWidth: { value: 40 } });
  let decoded!: () => void;
  image.decode = vi.fn(() => new Promise<void>(resolve => { decoded = resolve; }));
  pcNavigation("assets", "assets", "plain", "private-folder");
  pcFolderReady("private-folder", host, () => 1); paint();
  await Promise.resolve(); flushPcPerf();
  expect(rows(send).filter(row => row.event === "interaction")).toHaveLength(0);
  expect(image.loading).toBe("lazy"); expect(image.decode).toHaveBeenCalledOnce();
  decoded(); await vi.advanceTimersByTimeAsync(0); paint(); paint(); flushPcPerf();
  expect(rows(send).filter(row => row.event === "interaction")).toMatchObject([{ name: "library.folder-switch", tileCount: 1, status: "ok" }]);
  expect(JSON.stringify(rows(send))).not.toContain("private");
});
it("IPC and observer failures do not escape", async () => {
  await expect(initPcPerfLog(vi.fn().mockRejectedValue(new Error("no IPC")))).resolves.toBeUndefined();
  resetPcPerfForTests();
  vi.stubGlobal("PerformanceObserver", class { constructor() { throw new Error("unavailable"); } });
  await expect(init(ipc(true))).resolves.toBeUndefined();
  expect(() => pcNavigation("home", "assets")).not.toThrow();
});
const interactions = (send: ReturnType<typeof ipc>, name: string) => rows(send).filter(row => row.event === "interaction" && row.name === name);
it("viewer open runs from the tile click to the thumbnail, the decoded image and the painted image", async () => {
  const send = ipc(true); await init(send);
  const tile = document.createElement("div"); tile.dataset.assetId = "private-id"; document.body.append(tile);
  tile.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  vi.advanceTimersByTime(40);
  pcViewerOpened();
  const preview = document.createElement("img"); preview.dataset.viewerZoomPreview = "true"; document.body.append(preview);
  const request = beginNativePhase("viewer.request")!;
  request.afterPaint("mounted-paint"); paint();
  vi.advanceTimersByTime(60);
  beginNativePhase("viewer.decode")!.mark("done");
  vi.advanceTimersByTime(30);
  request.mark("visible"); flushPcPerf();
  expect(interactions(send, "viewer.open").map(row => [row.label, row.status, row.durationMs])).toEqual([
    ["first-visible", "ok", 40], ["full-res-decoded", "ok", 100], ["full-res-visible", "ok", 130],
  ]);
  expect(JSON.stringify(rows(send))).not.toContain("private-id");
});
