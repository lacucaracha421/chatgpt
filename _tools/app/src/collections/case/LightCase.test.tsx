import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { workCasePlatform, type CaseData } from "./CollectionCase";
import type { CollectionSummary } from "../../library/types";
import { CollectionShelfCase, LightCase } from "./LightCase";
import { READY_CAP_MS } from "../../shared/motion/AreaSwitch";

const gateway = vi.hoisted(() => ({ listCollectionShelfCases: vi.fn() }));
const av = vi.hoisted(() => ({ getCoverSet: vi.fn() }));
vi.mock("../../library/LibraryContext", () => ({ useLibrary: () => ({ gateway, library: null }) }));
vi.mock("../avClient", () => ({ avGateway: av }));
const frames = new Map<number, FrameRequestCallback>();
let frameId = 0;
beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  vi.spyOn(globalThis, "requestAnimationFrame").mockImplementation(callback => { frames.set(++frameId, callback); return frameId; });
  vi.spyOn(globalThis, "cancelAnimationFrame").mockImplementation(id => { frames.delete(id); });
});
function paintFrame() {
  act(() => {
    const pending = [...frames.values()]; frames.clear();
    pending.forEach(callback => callback(16));
  });
}
async function showFirstBook(container: HTMLElement) {
  fireEvent.load(container.querySelector(".cs-front img")!);
  paintFrame(); paintFrame();
  await act(async () => { fireEvent.load(container.querySelector(".cs-spine img")!); });
}
afterEach(() => { cleanup(); vi.useRealTimers(); frames.clear(); gateway.listCollectionShelfCases.mockReset(); av.getCoverSet.mockReset(); vi.restoreAllMocks(); delete (window as Window & { __nativeCheckPerf?: unknown }).__nativeCheckPerf; });
const book: CaseData = { title: "책 제목", platform: workCasePlatform("manga", null), front: "https://example.invalid/cover", spine: null, author: "작가 이름", privacy: false };

it("masks both book faces in privacy mode and keeps the selection lift", () => {
  const { container } = render(<LightCase data={{ ...book, privacy: true }} selected />);
  const object = container.querySelector(".collection-light-case--book")!;
  expect(object).toHaveAttribute("data-front");
  expect(object.querySelectorAll(".case-mask")).toHaveLength(2);
  expect(object.querySelector("img, .manga-jspine")).toBeNull();
});

it("keeps both faces until both replacement elements decode, and reuses a previously painted cover", async () => {
  const { container, rerender } = render(<LightCase data={book} selected={false} />);
  const images = (src: string) => [...container.querySelectorAll<HTMLImageElement>("img")].filter(image => image.getAttribute("src") === src);
  await showFirstBook(container);
  const first = images(book.front!);
  expect(first.every(image => image.style.visibility === "")).toBe(true);
  rerender(<LightCase data={{ ...book, front: "/next" }} selected={false} />);
  const next = images("/next");
  let decoded!: () => void;
  Object.defineProperty(next[1], "decode", { value: () => new Promise<void>(resolve => { decoded = resolve; }) });
  await act(async () => next.forEach(image => fireEvent.load(image)));
  expect(first.every(image => image.style.visibility === "")).toBe(true);
  expect(next.every(image => image.style.visibility === "hidden")).toBe(true);
  await act(async () => decoded());
  expect(next.every(image => image.style.visibility === "")).toBe(true);
  expect(first.every(image => image.style.visibility === "hidden")).toBe(true);
  rerender(<LightCase data={book} selected={false} />);
  expect(first.every(image => image.style.visibility === "")).toBe(true);
  expect(next.every(image => image.style.visibility === "hidden")).toBe(true);
});

it("ignores stale replacement decodes when a source changes away and back", async () => {
  const { container, rerender } = render(<LightCase data={book} selected={false} />);
  await showFirstBook(container);
  const original = container.querySelector<HTMLImageElement>(".cs-front img")!;
  rerender(<LightCase data={{ ...book, front: "/next" }} selected={false} />);
  const front = container.querySelector<HTMLImageElement>('.cs-front img[src="/next"]')!;
  const pending: (() => void)[] = [];
  Object.defineProperty(front, "decode", { value: () => new Promise<void>(resolve => pending.push(resolve)) });
  fireEvent.load(front);
  rerender(<LightCase data={{ ...book, front: "/other" }} selected={false} />);
  rerender(<LightCase data={{ ...book, front: "/next" }} selected={false} />);
  await act(async () => container.querySelectorAll('img[src="/next"]').forEach(image => fireEvent.load(image)));
  await act(async () => pending[0]());
  expect(front.style.visibility).toBe("hidden");
  expect(original.style.visibility).toBe("");
  await act(async () => pending[1]());
  expect(front.style.visibility).toBe("");
  expect(container.querySelector<HTMLImageElement>('.cs-spine img[src="/next"]')!.style.visibility).toBe("");
});

it("keeps a completely failed item neutral and ends the initial wait at the cap", () => {
  const { container } = render(<LightCase data={{ ...book, front: "/both-failed" }} selected={false} />);
  container.querySelectorAll("img").forEach(image => fireEvent.error(image));
  act(() => vi.advanceTimersByTime(READY_CAP_MS));
  expect(container.querySelector(".collection-light-case")).toHaveAttribute("data-revealed", "true");
  expect([...container.querySelectorAll<HTMLImageElement>("img")].every(image => image.style.visibility === "hidden")).toBe(true);
  expect(container.querySelector(".manga-jspine-title")).not.toBeVisible();
});

it("reuses AV artwork choices on a warm remount without waiting for metadata again", async () => {
  const collection = { id: "cached-av", name: "AV", type: "av", updatedAt: "r1" } as CollectionSummary;
  av.getCoverSet.mockResolvedValue({ frontId: "av-front", spineId: "av-spine", revision: "r1" });
  const first = render(<CollectionShelfCase collection={collection} front={null} privacy={false} active selected={false} />);
  await act(async () => {});
  first.container.querySelectorAll("img").forEach(image => {
    Object.defineProperties(image, { naturalWidth: { value: 600 }, naturalHeight: { value: 900 } });
    fireEvent.load(image);
  });
  first.unmount();
  av.getCoverSet.mockReturnValue(new Promise(() => {}));
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
  vi.spyOn(HTMLImageElement.prototype, "naturalWidth", "get").mockReturnValue(600);
  vi.spyOn(HTMLImageElement.prototype, "naturalHeight", "get").mockReturnValue(900);
  const second = render(<CollectionShelfCase collection={collection} front={null} privacy={false} active selected={false} />);
  expect(second.container.querySelector(".collection-light-case")).toHaveAttribute("data-ready", "true");
  expect(vi.getTimerCount()).toBe(0);
});
