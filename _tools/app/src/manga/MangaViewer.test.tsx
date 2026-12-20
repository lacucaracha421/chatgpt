import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { MangaViewer } from "./MangaViewer";

const progressApi = vi.hoisted(() => ({
  get: vi.fn(),
  save: vi.fn(),
}));
vi.mock("../library/client", () => ({
  libraryGateway: {
    getMangaReadingProgress: progressApi.get,
    saveMangaReadingProgress: progressApi.save,
  },
}));

const openUrl = vi.fn().mockResolvedValue(undefined);
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: (url: string) => openUrl(url) }));

beforeEach(() => {
  progressApi.get.mockResolvedValue(null);
  progressApi.save.mockResolvedValue(undefined);
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
  vi.spyOn(HTMLImageElement.prototype, "naturalWidth", "get").mockReturnValue(100);
  vi.spyOn(window, "requestAnimationFrame").mockImplementation(callback => { callback(0); return 1; });
});

afterEach(() => { cleanup(); openUrl.mockClear(); progressApi.get.mockReset(); progressApi.save.mockReset(); localStorage.clear(); vi.useRealTimers(); vi.restoreAllMocks(); });

function position(): string {
  return document.querySelector(".reader-control-bar__jump .numeric")?.textContent ?? "";
}

describe("MangaViewer", () => {
  it("moves to the next page with the left arrow", async () => {
    const user = userEvent.setup();
    render(<MangaViewer seriesId="s1" galleryId={null} title="T" pageCount={60} onClose={vi.fn()} />);
    await waitFor(() => expect(position()).toBe("1 / 60"));
    await user.keyboard("{ArrowLeft}");
    expect(position()).toBe("2 / 60");
  });

  it("shows the last odd page alone in spread mode", async () => {
    const user = userEvent.setup();
    render(<MangaViewer seriesId="s1" galleryId={null} title="T" pageCount={6} onClose={vi.fn()} />);
    await waitFor(() => expect(position()).toBe("1 / 6"));
    await user.click(screen.getByRole("button", { name: "두 쪽 보기" }));
    await user.keyboard("{ArrowLeft}");
    await user.keyboard("{ArrowLeft}");
    await user.keyboard("{ArrowLeft}");
    expect(position()).toBe("6 / 6");
    expect(screen.getAllByRole("img", { name: /페이지/ })).toHaveLength(1);
  });

  it("opens immediately at page one despite old saved progress and never records pages", async () => {
    progressApi.get.mockResolvedValue({ lastPage: 18, pageCount: 60 });
    const onClose = vi.fn();
    const { unmount } = render(<MangaViewer seriesId="s1" galleryId={null} title="T" pageCount={60} onClose={onClose} />);

    expect(position()).toBe("1 / 60");
    await act(async () => undefined);
    expect(progressApi.get).not.toHaveBeenCalled();
    fireEvent.click(document.querySelector<HTMLButtonElement>(".reader-control-bar button")!);
    expect(position()).toBe("2 / 60");
    fireEvent.click(screen.getByRole("button", { name: "망가 뷰어 닫기" }));
    unmount();
    expect(onClose).toHaveBeenCalledOnce();
    expect(progressApi.save).not.toHaveBeenCalled();
  });

  it("starts a different series at page one when the viewer stays mounted", () => {
    const { rerender } = render(<MangaViewer seriesId="s1" galleryId={null} title="T" pageCount={60} onClose={vi.fn()} />);
    fireEvent.click(document.querySelector<HTMLButtonElement>(".reader-control-bar button")!);
    expect(position()).toBe("2 / 60");

    rerender(<MangaViewer seriesId="s2" galleryId={null} title="Other" pageCount={20} onClose={vi.fn()} />);
    expect(position()).toBe("1 / 20");
    expect(progressApi.get).not.toHaveBeenCalled();
    expect(progressApi.save).not.toHaveBeenCalled();
  });
});
