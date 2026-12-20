import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { PrivacyProvider } from "../privacy/PrivacyContext";
import { MangaCard } from "./MangaCard";
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });
const props = { title: "한 줄 제목", artist: "", coverUrl: null, pageCount: 76, onOpen: vi.fn() };

it.each([false, true])("keeps the painted cover without another fade through opening, selection and deselection (reduced=%s)", async reduced => {
  vi.stubGlobal("matchMedia", () => ({ matches: reduced }));
  const base = readFileSync("src/styles/shared-base.css", "utf8");
  const css = readFileSync("src/manga/manga.css", "utf8");
  const controls = readFileSync("src/styles/controls.css", "utf8");
  const style = document.createElement("style");
  style.textContent = `${base.match(/button:disabled,[\s\S]*?\}/)![0]}\n${controls}\n${css}`;
  document.head.append(style);
  try {
    const cardProps = { ...props, coverUrl: "https://example.com/cover.jpg" };
    const { container, rerender } = render(<MangaCard {...cardProps} selected={false} />);
    const card = container.querySelector("article");
    const button = screen.getByRole("button");
    const image = screen.getByAltText<HTMLImageElement>(`${props.title} 표지`);
    const animate = vi.fn(() => ({ cancel: vi.fn() }));
    image.animate = animate as unknown as HTMLImageElement["animate"];
    await act(async () => { fireEvent.load(image); });
    animate.mockClear();
    for (const state of [{ opening: true, selected: false }, { opening: false, selected: true }, { opening: false, selected: false }]) {
      rerender(<MangaCard {...cardProps} {...state} />);
      expect(container.querySelector("article")).toBe(card);
      expect(screen.getByAltText(`${props.title} 표지`)).toBe(image);
      expect(image).toHaveAttribute("src", cardProps.coverUrl);
      expect(image).toBeVisible();
      expect(container.querySelectorAll("img")).toHaveLength(1);
      expect(getComputedStyle(button).opacity || "1").toBe("1");
      for (const layer of [button, image.parentElement!, image]) {
        const paint = getComputedStyle(layer);
        expect(paint.opacity || "1").toBe("1");
        expect(paint.filter || "none").toBe("none");
        expect(paint.transform || "none").toBe("none");
      }
      expect(animate).not.toHaveBeenCalled();
    }
  } finally { style.remove(); }
});

it("keeps bookmark pending state separate from opening", async () => {
  const onOpen = vi.fn();
  const onBookmark = vi.fn();
  const { rerender } = render(<MangaCard {...props} onOpen={onOpen} onBookmark={onBookmark} bookmarked bookmarkPending />);
  const bookmark = screen.getByRole("button", { name: "한 줄 제목 북마크 해제" });
  expect(bookmark).toBeDisabled();
  expect(bookmark).toHaveAttribute("aria-pressed", "true");
  fireEvent.click(bookmark);
  expect(onBookmark).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "한 줄 제목 상세 보기" }));
  expect(onOpen).toHaveBeenCalledOnce();
  rerender(<MangaCard {...props} onBookmark={onBookmark} />);
  await userEvent.click(screen.getByRole("button", { name: "한 줄 제목 북마크" }));
  expect(onBookmark).toHaveBeenCalledOnce();
});

it("masks a local manga card with only the NSFW filter enabled", () => {
  const { container } = render(<PrivacyProvider privacyMode={false} nsfwFilter setPrivacyMode={vi.fn()}><MangaCard {...props} coverUrl="https://example.com/cover.jpg" /></PrivacyProvider>);
  expect(container.querySelector("img")).toBeNull();
  expect(container.querySelector("[src]")).toBeNull();
  expect(container.querySelector(".privacy-mask")).toBeVisible();
});
