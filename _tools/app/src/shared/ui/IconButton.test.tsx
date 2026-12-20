import { BookmarkIcon } from "@heroicons/react/24/outline";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { BookmarkToggle } from "./BookmarkToggle";
const pop = vi.hoisted(() => ({ popToggle: vi.fn() }));
vi.mock("../motion/togglePop", () => pop);

afterEach(() => { cleanup(); pop.popToggle.mockReset(); });

it("builds the bookmark toggle in its cover-corner and inline forms", () => {
  const onClick = vi.fn();
  const { rerender } = render(<BookmarkToggle form="corner" label="작품 북마크" bookmarked={false} onClick={onClick} />);
  const corner = screen.getByRole("button", { name: "작품 북마크" });
  expect(corner).toHaveClass("ui-icon-button", "ui-bookmark-corner");
  expect(corner).toHaveAttribute("aria-pressed", "false");
  fireEvent.click(corner);
  expect(pop.popToggle).toHaveBeenLastCalledWith(corner, true);
  expect(onClick).toHaveBeenCalledOnce();

  rerender(<BookmarkToggle label="북마크 해제" bookmarked onClick={onClick} />);
  const inline = screen.getByRole("button", { name: "북마크 해제" });
  expect(inline).not.toHaveClass("ui-bookmark-corner");
  expect(inline).toHaveAttribute("aria-pressed", "true");
  // The on glyph is the solid bookmark, not the outline one.
  const { container } = render(<BookmarkIcon />);
  expect(inline.querySelector("path")?.getAttribute("d")).not.toBe(container.querySelector("path")?.getAttribute("d"));
  fireEvent.click(inline);
  expect(pop.popToggle).toHaveBeenLastCalledWith(inline, false);
});
