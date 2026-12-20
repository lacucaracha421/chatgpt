import { act, cleanup, render, renderHook, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { BusyLabel } from "./BusyLabel";
import { useDelayedBusy } from "../useDelayedBusy";

const advance = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });
describe("shared busy presentation", () => {
  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { cleanup(); vi.useRealTimers(); });
  it("disables immediately while keeping the normal label for quick work", () => {
    const button = (busy: boolean) => <button disabled={busy}><BusyLabel busy={busy} idle="저장">저장 중…</BusyLabel></button>;
    const view = render(button(false));
    view.rerender(button(true));
    expect(screen.getByRole("button", { name: "저장" })).toBeDisabled();
    advance(599); view.rerender(button(false)); advance(1000);
    expect(screen.queryByText("저장 중…")).toBeNull();
    expect(screen.getByRole("button", { name: "저장" })).not.toBeDisabled();
  });
  it("cancels callbacks when unmounted", () => {
    const { unmount } = renderHook(() => useDelayedBusy(true));
    unmount(); expect(vi.getTimerCount()).toBe(0);
  });
});
