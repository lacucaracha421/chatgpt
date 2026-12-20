import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AssetSummary } from "../library/types";
import { VideoPlayer } from "./VideoPlayer";
import { mockVideoFrames } from "./videoFrameTestUtils";

let presentFrame: ReturnType<typeof mockVideoFrames>;

const progressApi = vi.hoisted(() => ({
  get: vi.fn(),
  save: vi.fn(),
  clear: vi.fn(),
}));

beforeEach(() => {
  presentFrame = mockVideoFrames();
  progressApi.get.mockResolvedValue(null);
  progressApi.save.mockResolvedValue(undefined);
  progressApi.clear.mockResolvedValue(undefined);
  Object.defineProperty(globalThis, "__TAURI_INTERNALS__", {configurable: true, writable: true, value: {
    invoke: (command: string, args?: {assetId?: string; positionMs?: number; durationMs?: number}) => {
      if (command === "get_video_playback_progress") return progressApi.get(args?.assetId);
      if (command === "save_video_playback_progress") return progressApi.save(args?.assetId, args?.positionMs, args?.durationMs);
      if (command === "clear_video_playback_progress") return progressApi.clear(args?.assetId);
      return Promise.reject(new Error(`Unexpected IPC command: ${command}`));
    },
  }});
  vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
  vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => undefined);
  vi.spyOn(HTMLMediaElement.prototype, "load").mockImplementation(() => undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  progressApi.get.mockReset();
  progressApi.save.mockReset();
  progressApi.clear.mockReset();
  Reflect.deleteProperty(globalThis, "__TAURI_INTERNALS__");
});

describe("VideoPlayer", () => {
  it("offers a fresh playback source after the first frame fails", async () => {
    const resolve = vi.fn().mockResolvedValueOnce("http://localhost/first").mockResolvedValue("http://localhost/retry");
    const { container } = render(<VideoPlayer asset={videoAsset()} poster="poster.webp" sourceUrl="lakomics://video" resolvePlaybackUrl={resolve} />);
    const video = container.querySelector("video")!;
    await waitFor(() => expect(video).toHaveAttribute("src", "http://localhost/first"));
    fireEvent.error(video);
    expect(screen.getByRole("alert")).toHaveTextContent("재생하지 못했습니다");
    fireEvent.click(screen.getByRole("button", { name: "다시 시도" }));
    await waitFor(() => expect(video).toHaveAttribute("src", "http://localhost/retry"));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(video.play).not.toHaveBeenCalled();
  });

  it("holds one good frame through seeks, seeked and timeouts until the final position is presented", () => {
    vi.useFakeTimers();
    const drawImage = vi.fn();
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ drawImage } as unknown as CanvasRenderingContext2D);
    const { container, unmount } = render(<VideoPlayer asset={videoAsset()} poster="poster.webp" />);
    const video = screen.getByLabelText("sample.webm 영상") as HTMLVideoElement;
    const timeline = screen.getByRole("slider", { name: "재생 위치" });
    presentFrame(video);
    vi.spyOn(video, "getBoundingClientRect").mockReturnValue({ width: 1280, height: 720 } as DOMRect);
    Object.defineProperty(video, "videoWidth", { configurable: true, value: 3840 });
    Object.defineProperty(video, "videoHeight", { configurable: true, value: 2160 });
    const freeze = container.querySelector("canvas")!;
    fireEvent.change(timeline, { target: { value: "50" } });
    expect(freeze.width).toBe(1280);
    expect(freeze.height).toBe(720);
    expect(drawImage).toHaveBeenCalledWith(video, 0, 0, freeze.width, freeze.height);
    fireEvent.seeked(video);
    fireEvent.playing(video);
    act(() => vi.advanceTimersByTime(2_000));
    expect(freeze.style.display).not.toBe("none");
    fireEvent.change(timeline, { target: { value: "20" } });
    presentFrame(video, 50);
    expect(freeze.style.display).not.toBe("none");
    expect(freeze.width).toBe(1280);
    expect(drawImage).toHaveBeenCalledOnce();
    fireEvent.seeked(video);
    presentFrame(video, 20);
    expect(freeze.style.display).toBe("none");
    expect(freeze.width).toBe(0);
    expect(freeze.height).toBe(0);
    fireEvent.change(timeline, { target: { value: "30" } });
    expect(freeze.width).toBeGreaterThan(0);
    unmount();
    expect(freeze.width).toBe(0);
    expect(freeze.height).toBe(0);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("uses the playback stream and reflects native time events", () => {
    render(<VideoPlayer asset={videoAsset()} />);
    const video = screen.getByLabelText("sample.webm 영상");
    expect(video).toHaveAttribute("src", "http://lakomics.localhost/playback/video-1");

    setMediaNumber(video, "duration", 90);
    setMediaNumber(video, "currentTime", 5);
    fireEvent.durationChange(video);
    fireEvent.timeUpdate(video);

    expect(screen.getByText("0:05 / 1:30")).toBeInTheDocument();
  });

  it("toggles playback with Space unless a control owns focus", () => {
    render(<VideoPlayer asset={videoAsset()} />);
    const player = screen.getByTestId("video-player");
    fireEvent.keyDown(player, { key: " ", code: "Space" });
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalledOnce();

    fireEvent.keyDown(screen.getByRole("button", { name: "재생" }), { key: " ", code: "Space" });
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalledOnce();
  });

  it("seeks with the timeline and shows the matching scrub frame", () => {
    render(<VideoPlayer asset={videoAsset()} />);
    const video = screen.getByLabelText("sample.webm 영상");
    const timeline = screen.getByRole("slider", { name: "재생 위치" });
    setMediaNumber(video, "duration", 100);
    fireEvent.durationChange(video);

    Object.defineProperty(timeline, "getBoundingClientRect", { configurable: true, value: () => ({ left: 0, width: 100, right: 100, top: 0, bottom: 20, height: 20, x: 0, y: 0, toJSON: () => ({}) }) });
    fireEvent.pointerMove(timeline, { clientX: 50 });
    expect(screen.getByRole("img", { name: "0:50 미리보기" })).toHaveAttribute("src", "http://lakomics.localhost/scrub-frame/video-1/5");

    fireEvent.change(timeline, { target: { value: "25" } });
    expect(video).toHaveProperty("currentTime", 25);
  });

  it("cleans up the player timers when unmounted", () => {
    vi.useFakeTimers();
    const { unmount } = render(<VideoPlayer asset={videoAsset()} />);
    fireEvent.play(screen.getByLabelText("sample.webm 영상"));
    expect(vi.getTimerCount()).toBe(1);

    unmount();

    expect(vi.getTimerCount()).toBe(0);
  });

  it("enters and exits fullscreen through the platform API", () => {
    const requestFullscreen = vi.fn().mockResolvedValue(undefined);
    const exitFullscreen = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(HTMLElement.prototype, "requestFullscreen", { configurable: true, value: requestFullscreen });
    Object.defineProperty(document, "exitFullscreen", { configurable: true, value: exitFullscreen });
    let fullscreenElement: Element | null = null;
    Object.defineProperty(document, "fullscreenElement", { configurable: true, get: () => fullscreenElement });

    render(<VideoPlayer asset={videoAsset()} />);
    const player = screen.getByTestId("video-player");
    fireEvent.click(screen.getByRole("button", { name: "전체 화면" }));
    expect(requestFullscreen).toHaveBeenCalledOnce();

    fullscreenElement = player;
    fireEvent(document, new Event("fullscreenchange"));
    fireEvent.click(screen.getByRole("button", { name: "전체 화면 종료" }));
    expect(exitFullscreen).toHaveBeenCalledOnce();
  });

});

function videoAsset(durationMs = 100_000): AssetSummary & { media: Extract<AssetSummary["media"], { kind: "video" }> } {
  return { id: "video-1", title: null, originalName: "sample.webm", byteSize: 1, width: 1920, height: 1080, collectedAt: "2026-08-09T00:00:00Z", favorite: false, sourceUrl: null, sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null, importBatchId: null, originalModifiedAt: null, media: { kind: "video", durationMs, preparationState: "ready", scrubFrameCount: 11 } };
}

function setMediaNumber(element: HTMLElement, property: "duration" | "currentTime", value: number) {
  Object.defineProperty(element, property, { configurable: true, writable: true, value });
}
