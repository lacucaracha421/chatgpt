import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_UI_PREFERENCES, saveUiPreferences, UI_PREFERENCES_KEY } from "../preferences/uiPreferences";
import { PrivacyProvider } from "../privacy/PrivacyContext";
import { PageViewer } from "./PageViewer";
beforeEach(() => {
  saveUiPreferences({ ...DEFAULT_UI_PREFERENCES, mangaReadingDirection: "ltr" });
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(true);
  vi.spyOn(HTMLImageElement.prototype, "naturalWidth", "get").mockReturnValue(100);
  vi.spyOn(window, "requestAnimationFrame").mockImplementation(callback => { callback(0); return 1; });
});

afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.restoreAllMocks();
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

function seedReaderPrefs(value: object) {
  saveUiPreferences({ ...DEFAULT_UI_PREFERENCES, ...value });
}

function viewerProps(overrides: object = {}) {
  return {
    title: "Remote",
    pageUrls: ["page-1", "page-2", "page-3", "page-4", "page-5", "page-6"],
    initialPage: 1,
    onPageChange: vi.fn(),
    onClose: vi.fn(),
    ...overrides,
  };
}

function shownImages(): string[] {
  return Array.from(
    document.querySelectorAll('[data-reader-buffer="active"] .manga-reader__image'),
    (element) => element.getAttribute("alt") ?? "",
  ).filter((alt) => alt.endsWith("페이지"));
}

function position(): string {
  return document.querySelector(".reader-control-bar__jump .numeric")?.textContent ?? "";
}

describe("PageViewer", () => {
  it.each(["rtl", "ltr"] as const)("turns only once per wheel gesture and waits for a pause in %s", direction => {
    vi.useFakeTimers();
    try {
      seedReaderPrefs({ mangaReadingDirection: direction });
      const props = viewerProps({ initialPage: 2 });
      render(<PageViewer {...props} />);
      const reader = document.querySelector(".manga-reader")!;
      fireEvent.wheel(reader, { deltaY: 20 });
      fireEvent.wheel(reader, { deltaY: 20 });
      expect(position()).toBe("2 / 6");
      fireEvent.wheel(reader, { deltaY: 20 });
      expect(position()).toBe("3 / 6");
      fireEvent.wheel(reader, { deltaY: 120 });
      act(() => { vi.advanceTimersByTime(199); });
      fireEvent.wheel(reader, { deltaY: 120 });
      act(() => { vi.advanceTimersByTime(199); });
      fireEvent.wheel(reader, { deltaY: 120 });
      expect(props.onPageChange).toHaveBeenCalledExactlyOnceWith(3);
      act(() => { vi.advanceTimersByTime(201); });
      fireEvent.wheel(reader, { deltaY: 120 });
      expect(position()).toBe("4 / 6");
      act(() => { vi.advanceTimersByTime(201); });
      fireEvent.wheel(reader, { deltaY: -120 });
      expect(position()).toBe("3 / 6");
      expect(props.onPageChange).toHaveBeenCalledTimes(3);
    } finally { vi.useRealTimers(); }
  });

  it("keeps the painted page mounted while the next page is still loading", async () => {
    vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(false);
    const user = userEvent.setup();
    render(<PageViewer {...viewerProps()} />);
    const painted = screen.getByRole("img", { name: "Remote 1페이지" });

    await user.keyboard("{ArrowRight}");

    expect(painted).toBeInTheDocument();
    expect(document.querySelector('[data-reader-buffer="pending"] img'))
      .toHaveAttribute("src", "page-2");
  });

  it("starts at the restored page", () => {
    render(<PageViewer
      title="Remote"
      pageUrls={["page-1", "page-2", "page-3"]}
      initialPage={2}
      onPageChange={vi.fn()}
      onClose={vi.fn()}
    />);
    expect(position()).toBe("2 / 3");
    expect(screen.getByRole("img", { name: "Remote 2페이지" })).toHaveAttribute("src", "page-2");
  });

  it("keeps a failed page retryable until its URL resolver succeeds", async () => {
    const onRetryPage = vi.fn().mockRejectedValueOnce(new Error("offline")).mockResolvedValueOnce(undefined);
    render(<PageViewer {...viewerProps({ onRetryPage })} />);
    fireEvent.error(screen.getByRole("img", { name: "Remote 1페이지" }));
    await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(screen.getByRole("button", { name: "다시 시도" })).toBeEnabled();
    await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(onRetryPage).toHaveBeenCalledTimes(2);
    expect(screen.getByRole("img", { name: "Remote 1페이지" })).toBeVisible();
  });

  it.each(["privacy", "nsfw"])("masks pages and skips preloading under %s", (mode) => {
    render(<PrivacyProvider privacyMode={mode === "privacy"} nsfwFilter={mode === "nsfw"} setPrivacyMode={vi.fn()}>
      <PageViewer
        title="Remote"
        pageUrls={Array.from({ length: 10 }, (_, index) => `page-${index + 1}`)}
        initialPage={3}
        onPageChange={vi.fn()}
        onClose={vi.fn()}
      />
    </PrivacyProvider>);

    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(screen.getAllByRole("status", { name: "비공개 모드" })).toHaveLength(1);
    expect(document.querySelectorAll(".manga-viewer__preload")).toHaveLength(0);
  });

  it("shows RTL spreads mirrored without renumbering", async () => {
    seedReaderPrefs({ mangaReadingDirection: "rtl" });
    const user = userEvent.setup();
    render(<PageViewer {...viewerProps({ initialPage: 2 })} />);

    await user.keyboard("v");
    expect(shownImages()).toEqual(["Remote 3페이지", "Remote 2페이지"]);
    expect(position()).toBe("2-3 / 6");
  });

  it("switches mode and direction without moving or reporting progress", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    render(<PageViewer {...viewerProps({ initialPage: 3, onPageChange })} />);

    await user.keyboard("v");
    expect(shownImages()).toEqual(["Remote 2페이지", "Remote 3페이지"]);
    expect(onPageChange).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    await user.click(screen.getByRole("menuitemcheckbox", { name: "오른쪽에서 왼쪽으로 읽기" }));
    expect(shownImages()).toEqual(["Remote 3페이지", "Remote 2페이지"]);
    expect(position()).toBe("2-3 / 6");
    expect(onPageChange).not.toHaveBeenCalled();
    expect(JSON.parse(localStorage.getItem(UI_PREFERENCES_KEY) ?? "{}").mangaReadingDirection).toBe("rtl");
  });

  it("opens the overview, jumps to a page, and returns focus", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    render(<PageViewer {...viewerProps({ onPageChange })} />);

    await user.click(screen.getByRole("button", { name: "페이지 목록" }));
    expect(screen.getByRole("dialog", { name: "페이지 목록" })).toBeVisible();
    expect(screen.getByRole("button", { name: "1페이지로 이동" })).toHaveAttribute("aria-current", "true");

    await user.click(screen.getByRole("button", { name: "4페이지로 이동" }));
    expect(onPageChange).toHaveBeenLastCalledWith(4);
    expect(position()).toBe("4 / 6");
    expect(screen.queryByRole("dialog", { name: "페이지 목록" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "페이지 목록" })).toHaveFocus();
  });

  it("restores persisted reader preferences on open", async () => {
    seedReaderPrefs({ mangaReadingDirection: "rtl", mangaPageMode: "double" });
    render(<PageViewer {...viewerProps({ initialPage: 2 })} />);

    expect(position()).toBe("2-3 / 6");
    expect(shownImages()).toEqual(["Remote 3페이지", "Remote 2페이지"]);
  });

  it("does not report progress for presentation-only changes", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    render(<PageViewer {...viewerProps({ onPageChange })} />);

    await user.keyboard("v");
    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    await user.click(screen.getByRole("menuitemcheckbox", { name: "오른쪽에서 왼쪽으로 읽기" }));
    expect(onPageChange).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    await user.click(within(screen.getByRole("group", { name: "여백" })).getByRole("menuitemradio", { name: "넓게" }));
    expect(onPageChange).not.toHaveBeenCalled();

    await user.keyboard("{ArrowRight}");
    expect(onPageChange).toHaveBeenCalledTimes(1);
  });

});
