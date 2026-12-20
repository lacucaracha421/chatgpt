import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { AssetSummary } from "../library/types";
import { VideoTileMedia } from "./VideoTileMedia";
import { mockVideoFrames } from "./videoFrameTestUtils";

let presentFrame: ReturnType<typeof mockVideoFrames>;
const loadStill = () => {
  const pending = document.querySelector<HTMLImageElement>("[data-stable-image-pending]");
  if (pending) fireEvent.load(pending);
};

const workload = vi.hoisted(() => ({ restricted: false, ready: true }));
vi.mock("../app/workloadProfile", () => ({ useWorkloadProfile: () => workload }));

beforeEach(() => {
  presentFrame = mockVideoFrames();
  vi.useFakeTimers();
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => undefined);
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => undefined);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ drawImage: vi.fn() } as unknown as CanvasRenderingContext2D);
});
afterEach(() => { cleanup(); workload.restricted = false; workload.ready = true; vi.useRealTimers(); vi.restoreAllMocks(); });

it("plays the video live on hover, holding one still until its first frame shows", () => {
  const request = vi.fn();
  const release = vi.fn();
  const { container, rerender } = render(<VideoTileMedia asset={video()} active={false} onRequestActive={request} onReleaseActive={release} onRetry={vi.fn()} />);
  fireEvent.pointerEnter(container.querySelector(".video-tile")!);
  act(() => vi.advanceTimersByTime(159));
  expect(request).not.toHaveBeenCalled();
  act(() => vi.advanceTimersByTime(1));
  expect(request).toHaveBeenCalledOnce();

  rerender(<VideoTileMedia asset={video()} active onRequestActive={request} onReleaseActive={release} onRetry={vi.fn()} />);
  const media = container.querySelector("video") as HTMLVideoElement;
  expect(media.muted).toBe(true);
  expect(media.loop).toBe(true);
  expect(media.play).toHaveBeenCalledOnce();
  expect(media).not.toHaveAttribute("data-shown");
  // Playback startup must not cycle unrelated prepared frames underneath the video.
  loadStill();
  const startupStill = screen.getByRole("img", { name: "clip.webm" }).getAttribute("src");
  act(() => vi.advanceTimersByTime(720));
  loadStill();
  expect(screen.getByRole("img", { name: "clip.webm" })).toHaveAttribute("src", startupStill!);

  fireEvent.playing(media);
  presentFrame(media, 0, { expectedDisplayTime: performance.now() + 16 });
  expect(media).not.toHaveAttribute("data-shown");
  act(() => vi.advanceTimersToNextFrame());
  expect(media).not.toHaveAttribute("data-shown");
  act(() => vi.advanceTimersToNextFrame());
  expect(media).toHaveAttribute("data-shown");
  for (const image of container.querySelectorAll("img")) expect(image.style.opacity).toBe("0");
  const still = screen.getByRole("img", { name: "clip.webm" }).getAttribute("src");
  act(() => vi.advanceTimersByTime(1_440));
  expect(screen.getByRole("img", { name: "clip.webm" })).toHaveAttribute("src", still!);
  for (const time of [0.04, 0.08, 0]) {
    media.currentTime = time;
    fireEvent.timeUpdate(media);
    fireEvent.waiting(media);
    fireEvent.playing(media);
    expect(media).toHaveAttribute("data-shown");
    for (const image of container.querySelectorAll("img")) expect(image.style.opacity).toBe("0");
  }

  fireEvent.pointerLeave(container.querySelector(".video-tile")!);
  expect(release).toHaveBeenCalledOnce();
  expect(container.querySelector("video")).toBeNull();
});

it("maps pointer position to a scrub frame and delays video seeking", () => {
  render(<VideoTileMedia asset={video()} active onRequestActive={vi.fn()} onReleaseActive={vi.fn()} onRetry={vi.fn()} />);
  const slider = screen.getByRole("slider", { name: "영상 탐색" });
  vi.spyOn(slider, "getBoundingClientRect").mockReturnValue({ left: 0, width: 100, top: 0, right: 100, bottom: 6, height: 6, x: 0, y: 0, toJSON: () => ({}) });
  fireEvent.pointerDown(slider, { pointerId: 1, clientX: 50 });
  loadStill();
  expect(screen.getByRole("img")).toHaveAttribute("src", expect.stringContaining("/scrub-frame/video-1/5"));
  const media = screen.getByLabelText("clip.webm 미리보기") as HTMLVideoElement;
  expect(media.currentTime).toBe(0);
  vi.advanceTimersByTime(120);
  expect(media.currentTime).toBe(5);
});

it("does not attach the original video merely because a tile is active", () => {
  const { container } = render(<VideoTileMedia asset={video()} active onRequestActive={vi.fn()} onReleaseActive={vi.fn()} onRetry={vi.fn()} />);
  expect(container.querySelector("video")).toBeNull();
  loadStill();
  expect(screen.getByRole("img", { name: "clip.webm" })).toHaveAttribute("src", expect.stringContaining("/scrub-frame/video-1/1"));
});

function video(state: "pending" | "processing" | "ready" | "failed" = "ready"): AssetSummary & { media: Extract<AssetSummary["media"], { kind: "video" }> } {
  return {
    id: "video-1", title: null, originalName: "clip.webm", byteSize: 10,
    width: 1280, height: 720, collectedAt: "2026-08-09T00:00:00Z", favorite: false, sourceUrl: null,
    sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null,
    importSource: null, importBatchId: null, originalModifiedAt: null,
    media: { kind: "video" as const, durationMs: 10_000, preparationState: state, scrubFrameCount: 10 },
  };
}

it("keeps the decoded still until the replacement scrub image loads", () => {
  render(<VideoTileMedia asset={video()} active={false} onRequestActive={vi.fn()} onReleaseActive={vi.fn()} onRetry={vi.fn()} />);
  const still = screen.getByRole("img", { name: "clip.webm" });
  fireEvent.load(still);
  fireEvent.keyDown(screen.getByRole("slider"), { key: "ArrowRight" });
  expect(screen.getByRole("img", { name: "clip.webm" })).toBe(still);
  expect(still).toHaveAttribute("src", expect.stringContaining("/thumbnail/"));
  loadStill();
  expect(screen.getByRole("img", { name: "clip.webm" })).toHaveAttribute("src", expect.stringContaining("/scrub-frame/video-1/5"));
});
