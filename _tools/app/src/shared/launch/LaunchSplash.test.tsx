import { act, cleanup, render } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { afterLaunchSettled, LAUNCH_CAP_MS, LAUNCH_COVER_ID, LAUNCH_IMAGE_CAP_MS, LaunchSplash, resetLaunchSplashForTests, useLaunchReady } from "./LaunchSplash";

const splash = () => document.querySelector<HTMLElement>(".launch-splash");
const start = () => 0;

function Screen({ ready, image = false }: { ready: boolean; image?: boolean }) {
  const host = useRef<HTMLDivElement>(null);
  useLaunchReady(ready, host);
  return <div ref={host} data-testid="screen">{image && <img src="https://img.example/cover.jpg" alt="표지" />}</div>;
}

function reduceMotion(reduce: boolean) {
  window.matchMedia = vi.fn().mockImplementation((query: string) => ({ matches: reduce && query.includes("reduce"), media: query, addEventListener: vi.fn(), removeEventListener: vi.fn() })) as never;
}

beforeEach(() => {
  vi.useFakeTimers();
  resetLaunchSplashForTests();
  reduceMotion(false);
});
afterEach(() => {
  cleanup();
  document.getElementById(LAUNCH_COVER_ID)?.remove();
  vi.useRealTimers();
});

describe("LaunchSplash", () => {
  it('cancels maintenance when its workspace leaves before the idle window', () => {
    const task = vi.fn();
    const cancel = afterLaunchSettled(task);
    cancel();
    act(() => { vi.advanceTimersByTime(1000); });
    expect(task).not.toHaveBeenCalled();
  });
  it("reveals whatever is there at the cap, counted from the page start", () => {
    render(<><Screen ready={false} /><LaunchSplash elapsed={() => LAUNCH_CAP_MS - 500} /></>);
    act(() => { vi.advanceTimersByTime(499); });
    expect(splash()?.dataset.state).toBeUndefined();
    act(() => { vi.advanceTimersByTime(1); });
    expect(splash()?.dataset.state).toBe("leaving");
  });

  it("waits for the first screen's on-screen images, bounded by the image cap", () => {
    const rect = { x: 0, y: 0, top: 0, left: 0, right: 200, bottom: 300, width: 200, height: 300, toJSON: () => ({}) } as DOMRect;
    const rectSpy = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(rect);
    const decode = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, "decode");
    Object.defineProperty(HTMLImageElement.prototype, "decode", { configurable: true, value: () => new Promise<void>(() => undefined) });
    try {
      const view = render(<><Screen ready={false} image /><LaunchSplash elapsed={start} /></>);
      view.rerender(<><Screen ready image /><LaunchSplash elapsed={start} /></>);
      act(() => { vi.advanceTimersByTime(LAUNCH_IMAGE_CAP_MS - 100); });
      expect(splash()?.dataset.state).toBeUndefined();
      act(() => { vi.advanceTimersByTime(300); });
      expect(splash()?.dataset.state).toBe("leaving");
    } finally {
      rectSpy.mockRestore();
      if (decode) Object.defineProperty(HTMLImageElement.prototype, "decode", decode);
      else delete (HTMLImageElement.prototype as { decode?: unknown }).decode;
    }
  });
});
