import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { WorkBackdrop } from "./WorkBackdrop";

beforeEach(() => vi.useFakeTimers());
afterEach(() => { cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });
const image = (container: HTMLElement, src: string) => container.querySelector<HTMLImageElement>(`img[src="${src}"]`)!;

it.each([false, true])("keeps the old paint until decode and through the crossfade (reduced: %s)", async reduced => {
  vi.stubGlobal("matchMedia", () => ({ matches: reduced }));
  const ready = vi.fn(), view = render(<WorkBackdrop src="/one" onReady={ready} />);
  const old = image(view.container, "/one");
  await act(async () => fireEvent.load(old));
  act(() => vi.advanceTimersByTime(240));
  ready.mockClear();
  view.rerender(<WorkBackdrop src="/two" onReady={ready} />);
  const next = image(view.container, "/two");
  let decode!: () => void;
  Object.defineProperty(next, "decode", { value: () => new Promise<void>(resolve => { decode = resolve; }) });
  fireEvent.load(next);
  expect(old).toHaveClass("is-painted");
  expect(next).not.toHaveClass("is-painted");
  expect(ready).not.toHaveBeenCalled();
  await act(async () => decode());
  expect(old).toHaveClass("is-underlay");
  expect(next).toHaveClass("is-painted");
  expect(ready).toHaveBeenCalled();
  act(() => vi.advanceTimersByTime((reduced ? 120 : 240) - 1));
  expect(old).toBeInTheDocument();
  act(() => vi.advanceTimersByTime(1));
  expect(old).not.toBeInTheDocument();
  expect(next).toBeInTheDocument();
});
