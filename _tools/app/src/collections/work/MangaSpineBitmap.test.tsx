import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { MangaSpineBitmap } from "./MangaSpineBitmap";
import { peekSpineBitmap, requestSpineBitmap, type SpineBitmap } from "./mangaSpineBitmaps";
import { spineBitmapKey, type SpineBitmapSpec } from "./mangaSpineBitmapCache";

vi.mock("./mangaSpineBitmaps", () => ({ peekSpineBitmap: vi.fn(() => undefined), requestSpineBitmap: vi.fn(() => () => {}) }));
afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.clearAllMocks(); vi.mocked(peekSpineBitmap).mockReturnValue(undefined); });
const spec: SpineBitmapSpec = {
  id: "volume", art: "cover-64", scan: null, ink: "#45423e", title: "제목", author: "작가", publisher: "출판사", number: 1,
  width: 15, height: 200, print: 15.4, scale: 1, dpr: 1.25, zoom: 1, privacy: false, opacity: 1, focus: .4,
  numberMix: 4, titleFont: 10, labelFont: 4, authorFont: 4, publisherFont: 4, font: "Pretendard Variable",
};

it("keys identity, sources and each printed input independently of object property order", () => {
  const key = spineBitmapKey(spec);
  expect(spineBitmapKey({ ...spec })).toBe(key);
  const changes: Partial<SpineBitmapSpec>[] = [
    { id: "other" }, { art: "new-cover" }, { scan: "real-scan" }, { ink: "#123456" },
    { width: 16 }, { height: 228 }, { scale: 1.5 }, { dpr: 2 }, { privacy: true },
    { title: "수정" }, { author: null }, { publisher: null }, { number: 2 }, { focus: .7 },
    { opacity: .3 }, { numberMix: 8 }, { print: 18 }, { zoom: 1.2 }, { font: "other font" },
    { titleFont: 8 }, { labelFont: 3 }, { authorFont: 3 }, { publisherFont: 3 },
  ];
  for (const change of changes) expect(spineBitmapKey({ ...spec, ...change })).not.toBe(key);
});

it("retains DOM on bitmap failure and ignores an old decode after privacy changes", async () => {
  let finish!: (value: SpineBitmap) => void;
  const cancel = vi.fn();
  vi.mocked(requestSpineBitmap).mockImplementation((_spec, consumer) => { finish = consumer.done; return cancel; });
  const view = render(<MangaSpineBitmap spec={spec}><span>Printed fallback</span></MangaSpineBitmap>);
  const image = view.container.querySelector("img")!;
  await act(async () => { finish({ url: "blob:old", bytes: 100, ratio: null }); });
  image.decode = vi.fn().mockRejectedValueOnce(new Error("decode failed"));
  await act(async () => { fireEvent.load(image); });
  expect(view.getByText("Printed fallback")).toBeTruthy();
  let decode!: () => void;
  image.decode = vi.fn(() => new Promise<void>(resolve => { decode = resolve; }));
  fireEvent.load(image);
  view.rerender(<MangaSpineBitmap spec={{ ...spec, privacy: true }}><span>Private paper</span></MangaSpineBitmap>);
  await act(async () => { decode(); });
  expect(view.getByText("Private paper")).toBeTruthy();
  expect(image.style.visibility).toBe("hidden");
  expect(cancel).toHaveBeenCalled();
});

it("reuses a cached bitmap immediately on remount without mounting the pending DOM print or queueing a job", async () => {
  vi.mocked(peekSpineBitmap).mockReturnValue({ url: "blob:cached", bytes: 100, ratio: null });
  const view = render(<MangaSpineBitmap spec={spec}><span>Printed fallback</span></MangaSpineBitmap>);
  const image = view.container.querySelector("img")!;
  expect(image.getAttribute("src")).toBe("blob:cached");
  expect(view.queryByText("Printed fallback")).toBeNull();
  expect(requestSpineBitmap).not.toHaveBeenCalled();
  image.decode = vi.fn().mockResolvedValue(undefined);
  await act(async () => { fireEvent.load(image); });
  expect(image.style.visibility).not.toBe("hidden");
});
