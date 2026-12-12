import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_UI_PREFERENCES, saveUiPreferences, UI_PREFERENCES_KEY } from "../preferences/uiPreferences";
import { PrivacyProvider } from "../privacy/PrivacyContext";
import { PageViewer } from "./PageViewer";
import { BackNavigationProvider, useBackRequest } from "../shared/navigation/BackNavigation";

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

function readerWithRect() {
  const reader = document.querySelector<HTMLElement>(".manga-reader")!;
  vi.spyOn(reader, "getBoundingClientRect").mockReturnValue(new DOMRect(100, 50, 1000, 800));
  return reader;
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

  it.each(["rtl", "ltr"] as const)("maps horizontal wheels like the edges in %s without closing", direction => {
    vi.useFakeTimers();
    try {
      seedReaderPrefs({ mangaReadingDirection: direction });
      const props = viewerProps({ initialPage: 3 });
      render(<PageViewer {...props} />);
      const reader = document.querySelector(".manga-reader")!;
      fireEvent.wheel(reader, { deltaX: -100, deltaY: 5 });
      expect(position()).toBe(direction === "rtl" ? "4 / 6" : "2 / 6");
      fireEvent.wheel(reader, { deltaX: -100, deltaY: 5 });
      expect(props.onPageChange).toHaveBeenCalledTimes(1);
      act(() => { vi.advanceTimersByTime(201); });
      fireEvent.wheel(reader, { deltaX: 100, deltaY: -5 });
      expect(position()).toBe("3 / 6");
      expect(props.onClose).not.toHaveBeenCalled();
    } finally { vi.useRealTimers(); }
  });

  it.each(["rtl", "ltr"] as const)("normalizes line and page wheel units and advances whole spreads in %s", direction => {
    vi.useFakeTimers();
    try {
      seedReaderPrefs({ mangaReadingDirection: direction, mangaPageMode: "double" });
      render(<PageViewer {...viewerProps()} />);
      const reader = document.querySelector(".manga-reader")!;
      fireEvent.wheel(reader, { deltaY: 1, deltaMode: 1 });
      expect(position()).toBe("1 / 6");
      fireEvent.wheel(reader, { deltaY: 2, deltaMode: 1 });
      expect(position()).toBe("2-3 / 6");
      act(() => { vi.advanceTimersByTime(201); });
      fireEvent.wheel(reader, { deltaY: 1, deltaMode: 2 });
      expect(position()).toBe("4-5 / 6");
      act(() => { vi.advanceTimersByTime(201); });
      fireEvent.wheel(reader, { deltaY: -1, deltaMode: 2 });
      expect(position()).toBe("2-3 / 6");
    } finally { vi.useRealTimers(); }
  });

  it("ignores wheels while the overview is open, including horizontal Back gestures", () => {
    const props = viewerProps({ initialPage: 2 });
    render(<PageViewer {...props} />);
    fireEvent.click(screen.getByRole("button", { name: "페이지 목록" }));
    fireEvent.wheel(screen.getByRole("dialog", { name: "페이지 목록" }), { deltaY: 120 });
    fireEvent.wheel(screen.getByRole("dialog", { name: "페이지 목록" }), { deltaX: -120 });
    expect(position()).toBe("2 / 6");
    expect(screen.getByRole("dialog", { name: "페이지 목록" })).toBeVisible();
    expect(props.onPageChange).not.toHaveBeenCalled();
    expect(props.onClose).not.toHaveBeenCalled();
  });

  it("leaves slider and Ctrl-wheel behavior alone", () => {
    const props = viewerProps({ initialPage: 2 });
    render(<PageViewer {...props} />);
    const slider = screen.getByRole("slider");
    expect(fireEvent.wheel(slider, { deltaY: 120 })).toBe(true);
    expect(fireEvent.wheel(slider, { deltaX: -120 })).toBe(true);
    fireEvent.wheel(document.querySelector(".manga-reader")!, { deltaY: 120, ctrlKey: true });
    expect(props.onPageChange).not.toHaveBeenCalled();
    expect(props.onClose).not.toHaveBeenCalled();
  });

  it("does not turn pages while a reader menu or nested dialog is open", async () => {
    const props = viewerProps({ initialPage: 2 });
    render(<PageViewer {...props} />);
    await userEvent.click(screen.getByRole("button", { name: "읽기 설정" }));
    fireEvent.wheel(document.querySelector(".manga-reader")!, { deltaY: 120 });
    expect(props.onPageChange).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    vi.useFakeTimers();
    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.append(dialog);
    try {
      act(() => { vi.advanceTimersByTime(201); });
      fireEvent.wheel(document.querySelector(".manga-reader")!, { deltaY: 120 });
      expect(props.onPageChange).not.toHaveBeenCalled();
    } finally { dialog.remove(); vi.useRealTimers(); }
  });

  it("opens with Japanese direction by default and preserves a later toggle across reopening", async () => {
    localStorage.clear();
    const user = userEvent.setup();
    const { unmount } = render(<PageViewer {...viewerProps()} />);
    expect(screen.getByRole("slider")).toHaveAttribute("dir", "rtl");
    await user.keyboard("{ArrowLeft}");
    expect(position()).toBe("2 / 6");
    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    await user.click(screen.getByRole("menuitemcheckbox", { name: "오른쪽에서 왼쪽으로 읽기" }));
    unmount();
    render(<PageViewer {...viewerProps()} />);
    expect(screen.getByRole("slider")).toHaveAttribute("dir", "ltr");
  });

  it.each(["rtl", "ltr"] as const)("mirrors the bottom bar and turns pages and spreads in %s", (direction) => {
    seedReaderPrefs({ mangaReadingDirection: direction });
    const props = viewerProps();
    render(<PageViewer {...props} />);
    const bar = document.querySelector(".reader-control-bar")!;
    const buttons = Array.from(bar.querySelectorAll("button"));
    const next = buttons[direction === "rtl" ? 0 : 1];
    const previous = buttons[direction === "rtl" ? 1 : 0];
    expect(next).toHaveAccessibleName("다음 페이지");
    expect(previous).toBeDisabled();
    expect(screen.getByRole("slider")).toHaveAttribute("dir", direction);
    expect(bar).toHaveTextContent("1 / 6");
    fireEvent.click(next);
    expect(position()).toBe("2 / 6");
    fireEvent.click(previous);
    expect(position()).toBe("1 / 6");
    fireEvent.click(screen.getByRole("button", { name: "두 쪽 보기" }));
    fireEvent.click(next);
    expect(position()).toBe("2-3 / 6");
    fireEvent.click(next);
    expect(position()).toBe("4-5 / 6");
    fireEvent.click(next);
    expect(position()).toBe("6 / 6");
    expect(next).toBeDisabled();
    fireEvent.click(previous);
    expect(position()).toBe("4-5 / 6");
  });

  it("previews a drag without turning pages, holds chrome, commits on release and cancels safely", () => {
    vi.useFakeTimers();
    try {
      const props = viewerProps();
      render(<PageViewer {...props} />);
      const slider = screen.getByRole("slider");
      const reader = readerWithRect();
      const bottom = document.querySelector(".manga-reader__bottom")!;
      fireEvent.pointerDown(slider, { pointerId: 1 });
      fireEvent.change(slider, { target: { value: "5" } });
      expect(bottom).toHaveTextContent("5 / 6");
      expect(slider).toHaveAttribute("aria-valuetext", "5 / 6페이지");
      expect(props.onPageChange).not.toHaveBeenCalled();
      fireEvent.pointerMove(slider, { clientX: 600, clientY: 450 });
      fireEvent.pointerLeave(reader);
      act(() => { vi.advanceTimersByTime(3000); });
      expect(reader).toHaveAttribute("data-chrome-visible", "true");
      fireEvent.pointerUp(slider, { pointerId: 1 });
      expect(position()).toBe("5 / 6");
      expect(props.onPageChange).toHaveBeenCalledExactlyOnceWith(5);
      fireEvent.pointerDown(slider, { pointerId: 2 });
      fireEvent.change(slider, { target: { value: "2" } });
      fireEvent.pointerCancel(slider, { pointerId: 2 });
      expect(slider).toHaveValue("5");
      expect(props.onPageChange).toHaveBeenCalledTimes(1);
      act(() => { vi.advanceTimersByTime(1500); });
      expect(reader).toHaveAttribute("data-chrome-visible", "false");
    } finally { vi.useRealTimers(); }
  });

  it("reveals controls during Tab traversal and preserves the slider's native arrow keys", async () => {
    const user = userEvent.setup();
    const props = viewerProps();
    render(<PageViewer {...props} />);
    const reader = document.querySelector(".manga-reader")!;
    const slider = screen.getByRole("slider");
    act(() => slider.focus());
    await user.tab();
    expect(slider).not.toHaveFocus();
    expect(reader).toHaveAttribute("data-chrome-visible", "true");
    await user.tab({ shift: true });
    expect(slider).toHaveFocus();
    expect(fireEvent.keyDown(slider, { key: "ArrowLeft" })).toBe(true);
    expect(props.onPageChange).not.toHaveBeenCalled();
    fireEvent.change(slider, { target: { value: "3" } });
    expect(props.onPageChange).toHaveBeenLastCalledWith(3);
    fireEvent.pointerDown(reader);
    expect(reader).toHaveAttribute("data-chrome-visible", "false");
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

  it("reports navigation and shows a failed-image placeholder", async () => {
    const onPageChange = vi.fn();
    render(<PageViewer
      title="Remote"
      pageUrls={["page-1", "page-2"]}
      initialPage={1}
      onPageChange={onPageChange}
      onClose={vi.fn()}
    />);
    await userEvent.keyboard("{ArrowRight}");
    expect(onPageChange).toHaveBeenLastCalledWith(2);
    fireEvent.error(screen.getByRole("img", { name: "Remote 2페이지" }));
    expect(screen.getByText("2페이지를 불러오지 못했습니다")).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(screen.getByRole("img", { name: "Remote 2페이지" })).toHaveAttribute("src", "page-2");
    expect(position()).toBe("2 / 2");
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

  it("preloads the previous page and five pages ahead", () => {
    render(<PageViewer
      title="Remote"
      pageUrls={Array.from({ length: 10 }, (_, index) => `page-${index + 1}`)}
      initialPage={3}
      onPageChange={vi.fn()}
      onClose={vi.fn()}
    />);

    expect(Array.from(document.querySelectorAll(".manga-viewer__preload"), (image) => image.getAttribute("src")))
      .toEqual(["page-2", "page-4", "page-5", "page-6", "page-7", "page-8"]);
  });

  it("holds preload requests until the visible spread finishes loading", () => {
    vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(false);
    render(<PageViewer
      title="Remote"
      pageUrls={Array.from({ length: 6 }, (_, index) => `page-${index + 1}`)}
      initialPage={2}
      onPageChange={vi.fn()}
      onClose={vi.fn()}
    />);

    expect(document.querySelectorAll(".manga-viewer__preload")).toHaveLength(0);
    fireEvent.load(screen.getByRole("img", { name: "Remote 2페이지" }));
    expect(Array.from(document.querySelectorAll(".manga-viewer__preload"), (image) => image.getAttribute("src")))
      .toEqual(["page-1", "page-3", "page-4", "page-5", "page-6"]);
  });

  it("keeps pointer-only page edge navigation out of keyboard focus", async () => {
    const user = userEvent.setup();
    render(<PageViewer
      title="Remote"
      pageUrls={["page-1", "page-2"]}
      initialPage={1}
      onPageChange={vi.fn()}
      onClose={vi.fn()}
    />);
    const nextEdge = document.querySelector<HTMLElement>(".asset-viewer__edge--right")!;

    await user.click(nextEdge);

    expect(document.activeElement).not.toBe(nextEdge);
    expect(position()).toBe("2 / 2");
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

  it("pairs cover-single spreads and keeps boundaries stable", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    render(<PageViewer {...viewerProps({ onPageChange })} />);

    await user.keyboard("v");
    expect(position()).toBe("1 / 6");
    await user.keyboard("{ArrowRight}");
    expect(position()).toBe("2-3 / 6");
    expect(onPageChange).toHaveBeenLastCalledWith(2);
    await user.keyboard("{ArrowRight}");
    expect(position()).toBe("4-5 / 6");
    await user.keyboard("{ArrowRight}");
    expect(position()).toBe("6 / 6");
    expect(onPageChange).toHaveBeenLastCalledWith(6);
  });

  it("shows LTR spreads in logical order", async () => {
    const user = userEvent.setup();
    render(<PageViewer {...viewerProps({ initialPage: 2 })} />);

    await user.keyboard("v");
    expect(shownImages()).toEqual(["Remote 2페이지", "Remote 3페이지"]);
  });

  it("shows RTL spreads mirrored without renumbering", async () => {
    seedReaderPrefs({ mangaReadingDirection: "rtl" });
    const user = userEvent.setup();
    render(<PageViewer {...viewerProps({ initialPage: 2 })} />);

    await user.keyboard("v");
    expect(shownImages()).toEqual(["Remote 3페이지", "Remote 2페이지"]);
    expect(position()).toBe("2-3 / 6");
  });

  it("navigates physical edges per direction", async () => {
    const user = userEvent.setup();
    const { unmount } = render(<PageViewer {...viewerProps({ initialPage: 2 })} />);
    const edge = (side: "left" | "right") => document.querySelector<HTMLElement>(`.manga-reader__edge.asset-viewer__edge--${side}`);

    await user.click(edge("left")!);
    expect(position()).toBe("1 / 6");
    expect(edge("left")).toBeNull();
    await user.click(edge("right")!);
    expect(position()).toBe("2 / 6");
    unmount();

    seedReaderPrefs({ mangaReadingDirection: "rtl" });
    render(<PageViewer {...viewerProps({ initialPage: 1 })} />);
    expect(edge("right")).toBeNull();
    expect(edge("left")).toHaveAccessibleName("다음 페이지");
    await user.click(edge("left")!);
    expect(position()).toBe("2 / 6");
  });

  it("maps arrow keys per direction", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    const { unmount } = render(<PageViewer {...viewerProps({ initialPage: 2, onPageChange })} />);

    await user.keyboard("{ArrowLeft}");
    expect(onPageChange).toHaveBeenLastCalledWith(1);
    unmount();

    seedReaderPrefs({ mangaReadingDirection: "rtl" });
    const rtlChange = vi.fn();
    render(<PageViewer {...viewerProps({ initialPage: 1, onPageChange: rtlChange })} />);
    await user.keyboard("{ArrowLeft}");
    expect(rtlChange).toHaveBeenLastCalledWith(2);
    await user.keyboard("{ArrowRight}");
    expect(rtlChange).toHaveBeenLastCalledWith(1);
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

  it("closes the overview on Escape without closing the viewer", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<PageViewer {...viewerProps({ onClose })} />);

    await user.click(screen.getByRole("button", { name: "페이지 목록" }));
    expect(screen.getByRole("dialog", { name: "페이지 목록" })).toBeVisible();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "페이지 목록" })).not.toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
    expect(position()).toBe("1 / 6");
  });

  it("returns from the overview before closing the viewer through shared back navigation", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    let requestBack = () => false;
    function BackProbe() { requestBack = useBackRequest(); return null; }
    const { act } = await import("@testing-library/react");
    render(<BackNavigationProvider><BackProbe /><PageViewer {...viewerProps({ initialPage: 3, onClose })} /></BackNavigationProvider>);
    await user.click(screen.getByRole("button", { name: "페이지 목록" }));
    act(() => { requestBack(); });
    expect(screen.queryByRole("dialog", { name: "페이지 목록" })).not.toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
    expect(position()).toBe("3 / 6");
    await user.click(screen.getByRole("button", { name: "페이지 목록" }));
    await user.click(screen.getByRole("button", { name: "뷰어로 돌아가기" }));
    expect(onClose).not.toHaveBeenCalled();
    act(() => { requestBack(); });
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("lets an open settings menu own Escape before the overview", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<PageViewer {...viewerProps({ onClose })} />);

    await user.click(screen.getByRole("button", { name: "페이지 목록" }));
    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    expect(screen.getByRole("menu")).toBeVisible();

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "페이지 목록" })).toBeVisible();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("reaches viewer close on Escape with no nested transient open", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(<PageViewer {...viewerProps({ onClose })} />);

    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it.each(["privacy", "nsfw"])("closes an open reader and removes all image sources when %s turns on", (mode) => {
    const close = vi.fn();
    const { container, rerender } = render(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}>
      <PageViewer {...viewerProps({onClose: close})} />
    </PrivacyProvider>);
    expect(container.querySelector("img") || screen.queryAllByRole("img").length).toBeTruthy();
    rerender(<PrivacyProvider privacyMode={mode === "privacy"} nsfwFilter={mode === "nsfw"} setPrivacyMode={vi.fn()}>
      <PageViewer {...viewerProps({onClose: close})} />
    </PrivacyProvider>);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(document.querySelector("img[src]")).toBeNull();
    expect(close).toHaveBeenCalledOnce();
  });

  it("restores persisted reader preferences on open", async () => {
    seedReaderPrefs({ mangaReadingDirection: "rtl", mangaPageMode: "double" });
    render(<PageViewer {...viewerProps({ initialPage: 2 })} />);

    expect(position()).toBe("2-3 / 6");
    expect(shownImages()).toEqual(["Remote 3페이지", "Remote 2페이지"]);
  });

  it("applies margin and gap preferences to the spread", async () => {
    const user = userEvent.setup();
    render(<PageViewer {...viewerProps()} />);

    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    await user.click(within(screen.getByRole("group", { name: "여백" })).getByRole("menuitemradio", { name: "넓게" }));
    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    await user.click(within(screen.getByRole("group", { name: "페이지 간격" })).getByRole("menuitemradio", { name: "넓게" }));

    const spread = document.querySelector('[data-reader-buffer="active"] .manga-reader__spread') as HTMLElement;
    expect(spread.style.padding).toBe("48px");
    expect(spread.style.columnGap).toBe("24px");
  });

  it("preloads the previous spread and logical pages ahead in double mode", () => {
    render(<PageViewer {...viewerProps({
      pageUrls: Array.from({ length: 10 }, (_, index) => `page-${index + 1}`),
      initialPage: 2,
    })} />);
    fireEvent.click(screen.getByRole("button", { name: "두 쪽 보기" }));

    expect(Array.from(document.querySelectorAll(".manga-viewer__preload"), (image) => image.getAttribute("src")))
      .toEqual(["page-1", "page-4", "page-5", "page-6", "page-7"]);
  });

  it("keeps logical preload order in RTL", () => {
    seedReaderPrefs({ mangaReadingDirection: "rtl" });
    render(<PageViewer {...viewerProps({
      pageUrls: Array.from({ length: 10 }, (_, index) => `page-${index + 1}`),
      initialPage: 2,
    })} />);
    fireEvent.click(screen.getByRole("button", { name: "두 쪽 보기" }));

    expect(Array.from(document.querySelectorAll(".manga-viewer__preload"), (image) => image.getAttribute("src")))
      .toEqual(["page-1", "page-4", "page-5", "page-6", "page-7"]);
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

  it("keeps one tab stop in the overview and moves with arrows", async () => {
    const user = userEvent.setup();
    const onPageChange = vi.fn();
    render(<PageViewer {...viewerProps({ onPageChange })} />);

    await user.click(screen.getByRole("button", { name: "페이지 목록" }));
    const buttons = () => Array.from(
      document.querySelectorAll(".manga-viewer__overview-item"),
      (element) => element as HTMLElement,
    );
    expect(buttons().map((button) => button.tabIndex)).toEqual([0, -1, -1, -1, -1, -1]);
    expect(buttons()[0]).toHaveFocus();
    await user.tab({ shift: true });
    expect(document.querySelector(".manga-viewer__overview-header button")).toHaveFocus();
    await user.tab();
    expect(buttons()[0]).toHaveFocus();

    await user.keyboard("{ArrowRight}");
    expect(buttons()[1]).toHaveFocus();
    expect(buttons().map((button) => button.tabIndex)).toEqual([-1, 0, -1, -1, -1, -1]);

    await user.keyboard("{End}");
    expect(buttons()[5]).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(onPageChange).toHaveBeenLastCalledWith(6);
    expect(screen.queryByRole("dialog", { name: "페이지 목록" })).not.toBeInTheDocument();
  });

  it("shows the immersive chrome: one position, title, artist without a source caption, and the bookmark only when given", async () => {
    const user = userEvent.setup();
    const onToggle = vi.fn();
    const { unmount } = render(<PageViewer {...viewerProps({ initialPage: 4, artist: "tatsuwaipu", bookmark: { bookmarked: false, onToggle } })} />);

    const reader = readerWithRect();
    fireEvent.pointerMove(reader, { clientX: 600, clientY: 60 });
    expect(reader).toHaveAttribute("data-chrome-visible", "true");
    expect(position()).toBe("4 / 6");
    expect(document.querySelector(".asset-viewer__title strong")).toHaveTextContent("Remote");
    expect(document.querySelector(".asset-viewer__title small")).toHaveTextContent(/^tatsuwaipu$/);
    expect(screen.getAllByText("4 / 6")).toHaveLength(1);
    for (const name of ["뒤로", "두 쪽 보기", "페이지 목록", "읽기 설정", "망가 뷰어 닫기"]) expect(screen.getByRole("button", { name })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "북마크" }));
    expect(onToggle).toHaveBeenCalledOnce();
    unmount();

    render(<PageViewer {...viewerProps()} />);
    expect(screen.queryByRole("button", { name: "북마크" })).not.toBeInTheDocument();
    expect(document.querySelector(".asset-viewer__title small")).toBeNull();
  });

  it("keeps page progress and navigation without a bottom thumbnail strip", async () => {
    const onPageChange = vi.fn();
    render(<PageViewer {...viewerProps({ onPageChange })} />);

    fireEvent.change(screen.getByRole("slider", { name: "페이지 위치" }), { target: { value: "5" } });
    expect(position()).toBe("5 / 6");
    expect(onPageChange).toHaveBeenLastCalledWith(5);
    expect(document.querySelector(".asset-viewer__filmstrip-button, .manga-reader__strip")).toBeNull();
    fireEvent.change(screen.getByRole("slider", { name: "페이지 위치" }), { target: { value: "2" } });
    expect(position()).toBe("2 / 6");
    await waitFor(() => expect(shownImages()).toEqual(["Remote 2페이지"]));
    expect(screen.getByRole("slider", { name: "페이지 위치" })).toHaveValue("2");
  });

  it("does not render bottom image previews even for a long work", () => {
    render(<PageViewer {...viewerProps({ pageUrls: Array.from({ length: 40 }, (_, index) => `page-${index + 1}`), initialPage: 20 })} />);
    expect(document.querySelector(".manga-reader__bottom img")).toBeNull();
    expect(screen.getByRole("slider", { name: "페이지 위치" })).toHaveValue("20");
  });

  it("holds the bars while a chrome menu is open and reapplies the pointer rule on close", async () => {
    const user = userEvent.setup();
    const props = viewerProps();
    render(<PageViewer {...props} />);
    const reader = readerWithRect();
    const bar = document.querySelector<HTMLElement>(".asset-viewer__topbar")!;
    expect(bar).toHaveAttribute("data-tauri-drag-region", "deep");
    // A bar can extend beyond the reveal band and still hold the chrome.
    vi.spyOn(bar, "getBoundingClientRect").mockReturnValue(new DOMRect(100, 50, 1000, 120));
    fireEvent.pointerMove(reader, { clientX: 600, clientY: 60 });
    fireEvent.pointerMove(bar, { clientX: 600, clientY: 160 });
    expect(reader).toHaveAttribute("data-chrome-visible", "true");
    expect(fireEvent.pointerDown(bar, { button: 0, pointerId: 1 })).toBe(true);
    expect(props.onPageChange).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "읽기 설정" }));
    const menu = screen.getByRole("menu");
    fireEvent.pointerMove(menu, { clientX: 600, clientY: 400 });
    fireEvent.pointerLeave(reader);
    expect(reader).toHaveAttribute("data-chrome-visible", "true");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(reader).toHaveAttribute("data-chrome-visible", "false"));
    expect(props.onClose).not.toHaveBeenCalled();
  });

  it("opens hidden, reveals only at the reader's edges, and ignores keys, focus and pointer jitter", () => {
    vi.useFakeTimers();
    try {
      render(<PageViewer {...viewerProps()} />);
      const reader = readerWithRect();
      expect(reader).toHaveAttribute("data-chrome-visible", "false");
      fireEvent.pointerMove(reader, { clientX: 600, clientY: 450 });
      expect(reader).toHaveAttribute("data-chrome-visible", "false");
      fireEvent.pointerMove(reader, { clientX: 600, clientY: 145 });
      expect(reader).toHaveAttribute("data-chrome-visible", "true");
      act(() => vi.advanceTimersByTime(3000));
      expect(reader).toHaveAttribute("data-chrome-visible", "true");
      fireEvent.pointerMove(reader, { clientX: 600, clientY: 146 });
      expect(reader).toHaveAttribute("data-chrome-visible", "true");
      fireEvent.pointerMove(reader, { clientX: 600, clientY: 450 });
      expect(reader).toHaveAttribute("data-chrome-visible", "false");

      fireEvent.keyDown(reader, { key: "ArrowRight" });
      expect(position()).toBe("2 / 6");
      fireEvent.wheel(reader, { deltaY: 400 });
      expect(position()).toBe("3 / 6");
      fireEvent.click(document.querySelector(".manga-reader__edge.asset-viewer__edge--right")!);
      expect(position()).toBe("4 / 6");
      fireEvent.pointerMove(reader, { clientX: 600, clientY: 450 });
      fireEvent.keyDown(reader, { key: "v" });
      act(() => screen.getByRole("slider").focus());
      expect(reader).toHaveAttribute("data-chrome-visible", "false");

      fireEvent.pointerMove(reader, { clientX: 600, clientY: 755 });
      expect(reader).toHaveAttribute("data-chrome-visible", "true");
      fireEvent.pointerLeave(reader);
      expect(reader).toHaveAttribute("data-chrome-visible", "false");
      fireEvent.pointerMove(reader, { clientX: 600, clientY: 60 });
      fireEvent.blur(window);
      expect(reader).toHaveAttribute("data-chrome-visible", "false");
    } finally { vi.useRealTimers(); }
  });

  it("shows a page-shaped placeholder while a page loads and keeps the previous page until the next is ready", async () => {
    vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockReturnValue(false);
    vi.spyOn(HTMLImageElement.prototype, "naturalHeight", "get").mockReturnValue(200);
    const user = userEvent.setup();
    render(<PageViewer {...viewerProps()} />);

    const first = screen.getByRole("img", { name: "Remote 1페이지" });
    expect(screen.getByRole("status", { name: "불러오는 중" })).toBeInTheDocument();
    expect(first).toHaveStyle({ opacity: "0" });
    expect(first.closest(".manga-reader__page")).toHaveStyle({ "--reader-page-ratio": "0.7" });

    fireEvent.load(first);
    expect(screen.queryByRole("status", { name: "불러오는 중" })).not.toBeInTheDocument();
    expect(first).not.toHaveStyle({ opacity: "0" });
    expect(first.closest(".manga-reader__page")).toHaveStyle({ "--reader-page-ratio": "0.5" });

    await user.keyboard("{ArrowRight}");
    // Page 1 stays painted on top; page 2 waits in the hidden buffer with a placeholder of the known shape.
    expect(shownImages()).toEqual(["Remote 1페이지"]);
    const active = document.querySelector('[data-reader-buffer="active"]')!;
    expect(active.querySelector(".manga-reader__placeholder")).toBeNull();
    const pending = document.querySelector('[data-reader-buffer="pending"]')!;
    expect(pending.querySelector(".manga-reader__placeholder")).not.toBeNull();
    expect(pending.querySelector(".manga-reader__page")).toHaveStyle({ "--reader-page-ratio": "0.5" });
  });

  it("flips preload lookahead backward when stepping backward", async () => {
    const user = userEvent.setup();
    render(<PageViewer
      title="Remote"
      pageUrls={Array.from({ length: 10 }, (_, index) => `page-${index + 1}`)}
      initialPage={8}
      onPageChange={vi.fn()}
      onClose={vi.fn()}
    />);

    await user.keyboard("{ArrowLeft}");
    expect(position()).toBe("7 / 10");
    expect(Array.from(document.querySelectorAll(".manga-viewer__preload"), (image) => image.getAttribute("src")))
      .toEqual(["page-8", "page-6", "page-5", "page-4", "page-3", "page-2"]);
  });
});
