import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { LONG_PRESS_MS } from "../../shared/useLongPress";
import { CaseInside, CollectionCase, type CaseData } from "./CollectionCase";
import { useState } from "react";
afterEach(cleanup);
const data: CaseData = { title: "게임", front: "/front", platform: "sw2", publisher: "배급사", privacy: false };
function Case({ value = data }: { value?: CaseData }) {
  const [open, setOpen] = useState(false);
  return <CollectionCase data={value} open={open} onOpenChange={setOpen} />;
}
describe("CollectionCase AV disc long press", () => {
  const av: CaseData = { title: "AV", front: null, platform: "av", privacy: false, discLabel: "ABC-123" };
  const mouse = { pointerId: 3, pointerType: "mouse", button: 0, clientX: 100, clientY: 100 };
  function setup(over: Partial<{ data: CaseData; open: boolean; hold: (() => void) | undefined }> = {}) {
    vi.useFakeTimers();
    const hold = "hold" in over ? over.hold : vi.fn(), toggled = vi.fn();
    const view = render(<CollectionCase data={over.data ?? av} open={over.open ?? true} onOpenChange={toggled} onDiscHold={hold} />);
    return { hold, toggled, kase: view.container.querySelector<HTMLElement>(".kase")!, disc: view.container.querySelector<HTMLElement>(".disc")! };
  }
  afterEach(() => vi.useRealTimers());
  it("cancels when the pointer moves away, and ignores presses outside the disc", () => {
    const { hold, kase, disc } = setup();
    fireEvent.pointerDown(disc, mouse);
    fireEvent.pointerMove(kase, { ...mouse, clientX: 130 });
    act(() => { vi.advanceTimersByTime(LONG_PRESS_MS * 2); });
    fireEvent.pointerUp(kase, mouse);
    fireEvent.pointerDown(kase.querySelector(".k-back")!, mouse);
    act(() => { vi.advanceTimersByTime(LONG_PRESS_MS * 2); });
    expect(hold).not.toHaveBeenCalled();
  });
  it("stays inert without a handler, in privacy mode, on other platforms and while closed", () => {
    for (const config of [{ hold: undefined }, { data: { ...av, privacy: true } }, { data: { ...av, platform: "pc" as const } }, { open: false }]) {
      const { hold, disc } = setup(config);
      expect(disc).not.toHaveAttribute("data-hold");
      fireEvent.pointerDown(disc, mouse);
      act(() => { vi.advanceTimersByTime(LONG_PRESS_MS * 2); });
      if (hold) expect(hold).not.toHaveBeenCalled();
      cleanup(); vi.useRealTimers();
    }
  });
});
describe("CollectionCase", () => {
  it("removes AV rim text, booklet and portraits immediately in privacy mode", () => {
    const av = { ...data, platform: "av" as const, front: null, discLabel: "SECRET-123 · Maker · Label" };
    const inside = <CaseInside title="Secret" type="av" record={[]} facts={[["품번", "SECRET-123"]]} people={[{ id: "person", name: "Performer", role: "performer", order: 0, portrait: <img src="/portrait" alt="Performer portrait" /> }]} />;
    const { container, rerender } = render(<CollectionCase data={av} open onOpenChange={vi.fn()} inside={inside} />);
    expect(container.querySelector("textPath")).toBeInTheDocument();
    rerender(<CollectionCase data={{ ...av, privacy: true }} open onOpenChange={vi.fn()} inside={inside} />);
    expect(container.querySelector("textPath, .case-cast, .case-av-book, img")).toBeNull();
    expect(container.querySelector(".k-inner .case-mask")).toBeInTheDocument();
    expect(container).not.toHaveTextContent("SECRET-123");
  });
  it("settles a failed front once and leaves the interior label unprinted", () => {
    const ready = vi.fn();
    const { container } = render(<CollectionCase data={data} open onOpenChange={vi.fn()} onReady={ready} />);
    fireEvent.error(screen.getByRole("img", { name: "게임 앞면" }));
    expect(ready).toHaveBeenCalledTimes(1);
    expect(container.querySelector<HTMLElement>(".media-label")!.style.backgroundImage).toBe("");
    fireEvent.keyDown(screen.getByRole("group", { name: "케이스" }), { key: "ArrowLeft" });
    expect(ready).toHaveBeenCalledTimes(1);
  });
  it("waits for a replacement front and announces each set of faces once", async () => {
    const ready = vi.fn();
    const { container, rerender } = render(<CollectionCase data={data} open onOpenChange={vi.fn()} onReady={ready} />);
    await act(async () => fireEvent.load(screen.getByRole("img", { name: "게임 앞면" })));
    expect(ready).toHaveBeenCalledTimes(1);
    rerender(<CollectionCase data={{ ...data, front: "/next-front" }} open onOpenChange={vi.fn()} onReady={ready} />);
    expect(container.querySelector<HTMLElement>(".media-label")!.style.backgroundImage).toBe("");
    expect(ready).toHaveBeenCalledTimes(1);
    await act(async () => fireEvent.load(screen.getByRole("img", { name: "게임 앞면" })));
    expect(container.querySelector<HTMLElement>(".media-label")!.style.backgroundImage).toContain("/next-front");
    expect(ready).toHaveBeenCalledTimes(2);
    await act(async () => fireEvent.load(screen.getByRole("img", { name: "게임 앞면" })));
    expect(ready).toHaveBeenCalledTimes(2);
  });
  it("settles privacy mode once without waiting for any artwork", () => {
    const ready = vi.fn();
    render(<CollectionCase data={{ ...data, privacy: true, back: "/back", spine: "/spine" }} open onOpenChange={vi.fn()} onReady={ready} />);
    expect(ready).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(screen.getByRole("group", { name: "케이스" }), { key: "ArrowRight" });
    expect(ready).toHaveBeenCalledTimes(1);
  });
  it("rotates by keyboard, resets front, and folds open/closed", () => {
    render(<Case />);
    const object = screen.getByRole("group", { name: "케이스" });
    fireEvent.keyDown(object, { key: "ArrowRight" }); expect(object).toHaveAttribute("data-angle", "43");
    fireEvent.keyDown(object, { key: "ArrowLeft" }); expect(object).toHaveAttribute("data-angle", "28");
    fireEvent.keyDown(object, { key: "Home" }); expect(object).toHaveAttribute("data-angle", "0");
    fireEvent.keyDown(object, { key: "Enter" }); expect(object).toHaveAttribute("aria-expanded", "true");
    fireEvent.keyDown(object, { key: "Enter" }); expect(object).toHaveAttribute("aria-expanded", "false");
    // One click (no drag) opens; a drag never toggles.
    fireEvent.pointerDown(object, { button: 0, clientX: 100 }); fireEvent.pointerUp(object, { clientX: 100 }); expect(object).toHaveAttribute("aria-expanded", "true");
    fireEvent.pointerDown(object, { button: 0, clientX: 100 }); fireEvent.pointerMove(object, { clientX: 160 }); fireEvent.pointerUp(object, { clientX: 160 }); expect(object).toHaveAttribute("aria-expanded", "true");
  });
  it.each(["sw2", "av"] as const)("masks all artwork including the %s media label in privacy mode", async platform => {
    const { container, rerender } = render(<Case value={{ ...data, platform, spine: "/spine", back: "/back" }} />);
    await act(async () => fireEvent.load(screen.getByRole("img", { name: "게임 앞면" })));
    rerender(<Case value={{ ...data, platform, privacy: true, spine: "/spine", back: "/back" }} />);
    expect(screen.queryAllByRole("img")).toHaveLength(0);
    for (const face of [".k-front", ".k-back", ".k-spine", ".media-label"]) {
      expect(container.querySelector(`${face} .case-mask`)).not.toBeNull();
    }
    expect(container.querySelector<HTMLElement>(".media-label")!.style.backgroundImage).toBe("");
  });
});
