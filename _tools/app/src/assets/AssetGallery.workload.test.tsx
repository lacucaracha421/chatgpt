import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { AssetSummary } from "../library/types";

const bridge = vi.hoisted(() => ({ invoke: vi.fn(), handlers: new Map<string, (event: { payload: unknown }) => void>() }));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...await importOriginal<typeof import("@tauri-apps/api/core")>(),
  invoke: bridge.invoke,
  isTauri: () => false,
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async (name, handler) => {
  bridge.handlers.set(name, handler);
  return () => bridge.handlers.delete(name);
}) }));

const normal = { lightweight: false, autoEnterMinutes: null, closeToTray: true, restricted: false, hidden: false, trayAvailable: true };
beforeEach(() => {
  Object.defineProperty(window, "__TAURI_INTERNALS__", { configurable: true, value: {} });
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(840);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(600);
  bridge.invoke.mockResolvedValue(normal);
});
afterEach(() => {
  cleanup();
  Reflect.deleteProperty(window, "__TAURI_INTERNALS__");
  bridge.handlers.clear();
  localStorage.clear();
  vi.restoreAllMocks();
  vi.clearAllMocks();
  vi.resetModules();
});

it("reads lightweight mode on first load and removes the waiting badge when a video becomes ready", async () => {
  bridge.invoke.mockResolvedValue({ ...normal, lightweight: true, restricted: true });
  const { AssetGallery } = await import("./AssetGallery");
  const waiting = video("pending");
  const { rerender } = render(<AssetGallery layout="justified" items={[waiting]} />);
  expect(await screen.findByText("절약 모드 대기 중")).toBeInTheDocument();
  rerender(<AssetGallery layout="justified" items={[{ ...waiting, media: video("ready").media }]} />);
  expect(screen.queryByRole("status")).not.toBeInTheDocument();
  expect(screen.getByRole("img", { name: "pending.mp4" })).toBeInTheDocument();
});

function video(state: "pending" | "processing" | "ready" | "failed"): AssetSummary {
  return {
    id: state, title: null, originalName: `${state}.mp4`, byteSize: 10, width: 200, height: 200,
    collectedAt: "2026-09-29T00:00:00Z", favorite: false, sourceUrl: null, sourcePublishedAt: null,
    creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null, importBatchId: null,
    originalModifiedAt: null, media: { kind: "video", durationMs: 10_000, preparationState: state, scrubFrameCount: 0 },
  };
}
