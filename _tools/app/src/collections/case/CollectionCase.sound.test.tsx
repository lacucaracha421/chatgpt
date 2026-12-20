import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { CollectionCase, type CaseData } from "./CollectionCase";
import { playCaseSound } from "./caseSounds";

vi.mock("./caseSounds", async original => ({ ...await original<typeof import("./caseSounds")>(), playCaseSound: vi.fn(), preloadCaseSounds: vi.fn() }));
const play = vi.mocked(playCaseSound);
const data: CaseData = { title: "게임", front: null, platform: "ps5", privacy: false };
/** A work screen in miniature: the case's own click/key bumps the turn, as `pick` does on PC and tablet. */
function Screen({ work = "w1", active = true, initiallyOpen = false }: { work?: string; active?: boolean; initiallyOpen?: boolean }) {
  const [open, setOpen] = useState(initiallyOpen);
  const [turn, setTurn] = useState(0);
  return <CollectionCase data={data} open={open} sound={active ? { turn, work } : undefined} onOpenChange={next => { setOpen(next); setTurn(value => value + 1); }} />;
}
const toggle = () => fireEvent.keyDown(screen.getByRole("group", { name: "케이스" }), { key: "Enter" });
beforeEach(() => { vi.useFakeTimers(); play.mockClear(); });
afterEach(() => { cleanup(); vi.useRealTimers(); vi.unstubAllGlobals(); });

describe("CollectionCase sounds", () => {
  it("opens with one sound at once and closes with one as the lid lands", () => {
    render(<Screen />);
    toggle();
    expect(play.mock.calls).toEqual([["ps5", "open"]]);
    toggle();
    act(() => vi.advanceTimersByTime(529));
    expect(play).toHaveBeenCalledTimes(1);
    // 560 ms lid minus the clip's 30 ms attack.
    act(() => vi.advanceTimersByTime(1));
    expect(play.mock.calls).toEqual([["ps5", "open"], ["ps5", "close"]]);
    act(() => vi.advanceTimersByTime(2000));
    expect(play).toHaveBeenCalledTimes(2);
  });
  it("cancels a waiting close sound when the case reopens, the work changes, the surface goes inactive or unmounts", () => {
    const { rerender, unmount } = render(<Screen initiallyOpen />);
    toggle(); toggle();
    expect(play.mock.calls).toEqual([["ps5", "open"]]);
    act(() => vi.advanceTimersByTime(2000));
    expect(play).toHaveBeenCalledTimes(1);
    toggle();
    rerender(<Screen work="w2" />);
    act(() => vi.advanceTimersByTime(2000));
    expect(play).toHaveBeenCalledTimes(1);
    toggle(); toggle(); play.mockClear();
    rerender(<Screen work="w2" active={false} />);
    act(() => vi.advanceTimersByTime(2000));
    rerender(<Screen work="w2" />);
    act(() => vi.advanceTimersByTime(2000));
    expect(play).not.toHaveBeenCalled();
    toggle(); toggle(); play.mockClear();
    unmount();
    act(() => vi.advanceTimersByTime(2000));
    expect(play).not.toHaveBeenCalled();
  });
});
