import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { StableImage } from "./StableImage";

afterEach(cleanup);

it.each([false, true])("keeps a genuinely slow first decode's fade, respecting the tablet reduced-motion opt-in (%s)", async respectReducedMotion => {
  const media = Object.getOwnPropertyDescriptor(window, "matchMedia");
  Object.defineProperty(window, "matchMedia", { configurable: true, value: () => ({ matches: true }) });
  try {
    render(<StableImage src="/slow" alt="Slow" respectReducedMotion={respectReducedMotion} />);
    const image = screen.getByRole<HTMLImageElement>("img");
    let finish!: () => void;
    image.decode = () => new Promise<void>(resolve => { finish = resolve; });
    image.animate = vi.fn(() => ({ cancel: vi.fn() } as unknown as Animation));
    fireEvent.load(image);
    expect(image.style.opacity).toBe("0");
    await act(async () => { await new Promise<void>(resolve => window.requestAnimationFrame(() => resolve())); });
    await act(async () => finish());
    expect(image.style.opacity).toBe("");
    expect(image.animate).toHaveBeenCalledTimes(respectReducedMotion ? 0 : 1);
  } finally {
    if (media) Object.defineProperty(window, "matchMedia", media);
    else Reflect.deleteProperty(window, "matchMedia");
  }
});

it("never leaves a held first bitmap invisible when its source changes during decode", async () => {
  const { container, rerender } = render(<StableImage src="/first" alt="Cover" loading="lazy" />);
  const first = screen.getByRole<HTMLImageElement>("img");
  let finish!: () => void;
  first.decode = () => new Promise<void>(resolve => { finish = resolve; });
  fireEvent.load(first);
  expect(first.style.opacity).toBe("0");
  rerender(<StableImage src="/next" alt="Cover" loading="lazy" />);
  await act(async () => finish());
  first.decode = () => Promise.resolve();
  // The stale hold is released: this element is still the painted image until /next decodes.
  expect(first.style.opacity).toBe("");
  expect(screen.getByRole("img")).toBe(first);
  const next = container.querySelector<HTMLImageElement>('img[src="/next"]')!;
  fireEvent.load(next);
  await act(async () => undefined);
  expect(screen.getByRole("img")).toBe(next);
  expect(next.style.opacity).toBe("");
  // The old slot is recycled for later sources and must not carry the hold either.
  rerender(<StableImage src="/third" alt="Cover" loading="lazy" />);
  const third = container.querySelector<HTMLImageElement>('img[src="/third"]')!;
  expect(third).toBe(first);
  fireEvent.load(third);
  await act(async () => undefined);
  expect(screen.getByRole("img")).toBe(third);
  expect(third.style.opacity).toBe("");
});

it("does not promote B when its decode completes after returning to A", async () => {
  const { container, rerender } = render(<StableImage src="/a" alt="A" />);
  fireEvent.load(screen.getByRole("img"));
  rerender(<StableImage src="/b" alt="B" />);
  let finish!: () => void;
  const b = container.querySelector<HTMLImageElement>('img[src="/b"]')!;
  b.decode = () => new Promise<void>(resolve => { finish = resolve; });
  fireEvent.load(b);
  rerender(<StableImage src="/a" alt="A" />);
  await act(async () => finish());
  expect(screen.getByRole("img")).toHaveAttribute("src", "/a");
});

it("keeps the painted image during a slow next decode and ignores a superseded prefetch", async () => {
  const { container, rerender } = render(<StableImage src="/a" alt="A" prefetchSrc="/b" />);
  fireEvent.load(screen.getByRole("img"));
  const a = screen.getByRole("img");
  const b = container.querySelector<HTMLImageElement>('img[src="/b"]')!;
  let finish!: () => void;
  b.decode = () => new Promise<void>(resolve => { finish = resolve; });
  fireEvent.load(b);
  rerender(<StableImage src="/c" alt="C" prefetchSrc="/d" />);
  await act(async () => finish());
  expect(screen.getByRole("img")).toBe(a);
  fireEvent.load(container.querySelector('img[src="/c"]')!);
  // The reused slot still has the mocked asynchronous decode.
  await act(async () => finish());
  expect(screen.getByRole("img", { name: "C" })).toHaveAttribute("src", "/c");
});

it("reports a speculative failure only when that source is requested", () => {
  let errors = 0;
  const onPreloadError = () => { errors++; };
  const { container, rerender } = render(<StableImage src="/a" alt="A" prefetchSrc="/b" onPreloadError={onPreloadError} />);
  fireEvent.load(screen.getByRole("img"));
  fireEvent.error(container.querySelector('img[src="/b"]')!);
  expect(errors).toBe(0);
  expect(screen.getByRole("img")).toHaveAttribute("src", "/a");
  rerender(<StableImage src="/b" alt="B" onPreloadError={onPreloadError} />);
  expect(errors).toBeGreaterThan(0);
});
