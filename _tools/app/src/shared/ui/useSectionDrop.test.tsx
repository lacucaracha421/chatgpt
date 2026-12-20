import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { useState, type ReactNode } from "react";
import { ViewToolbar } from "../../layout/ViewToolbar";
import { ChromeTarget, WorkspaceChromeProvider } from "../../layout/WorkspaceChrome";
import { Menu } from "./Menu";
import { useSectionDrop } from "./useSectionDrop";

const options = [{ value: "game", label: "게임" }, { value: "manga", label: "만화" }] as const;
function Fixture({ portal = false, extra }: { portal?: boolean; extra?: ReactNode }) {
  const [value, setValue] = useState<"game" | "manga">("game");
  const drop = useSectionDrop({ label: "유형", options, value, onChange: setValue, extra,
    trailing: <Menu label="정렬" trigger="정렬" items={[{ id: "sort", label: "제목순", onSelect: () => {} }]} /> });
  const content = <section className="test-host">
    <ViewToolbar title="컬렉션" sectionDrop={drop} chrome={{}} />
    <div data-testid="list" style={{ overflowY: "auto" }}>{drop.inline}<p>Retained list</p></div>
    <button type="button">Outside</button>
  </section>;
  return portal ? <WorkspaceChromeProvider scope="collection"><div className="workspace-titlebar"><ChromeTarget name="header" /><button type="button">Window action</button></div>{content}</WorkspaceChromeProvider> : content;
}
function away() {
  const list = screen.getByTestId("list");
  list.scrollTop = 100;
  fireEvent.scroll(list);
  return list;
}
const title = () => screen.getByRole("button", { name: "컬렉션 · 게임" });
const shade = () => document.querySelector<HTMLElement>(".ui-section-drop")!;
const tick = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });
afterEach(() => { cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); });

it("title clicks toggle, a click-opened bar survives pointer leave, and outside dismisses it", () => {
  vi.useFakeTimers(); render(<Fixture />); away();
  fireEvent.click(title()); fireEvent.pointerLeave(screen.getByRole("toolbar")); tick(1000);
  expect(shade()).toHaveClass("is-open");
  fireEvent.click(title()); expect(shade()).not.toHaveClass("is-open");
  fireEvent.click(title()); fireEvent.pointerDown(screen.getByRole("button", { name: "Outside" }));
  expect(shade()).not.toHaveClass("is-open");
});
it("Escape closes and returns focus to the title; keyboard opening focuses the selected section", () => {
  vi.useFakeTimers(); render(<Fixture />); away();
  fireEvent.click(title(), { detail: 0 }); tick(20);
  expect(within(shade()).getByRole("radio", { name: "게임" })).toHaveFocus();
  fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(shade()).not.toHaveClass("is-open"); expect(title()).toHaveFocus();
});
it("picking a section closes the copy, updates the title, and retains list content", () => {
  render(<Fixture />); away(); const retained = screen.getByText("Retained list");
  fireEvent.click(title()); fireEvent.click(within(shade()).getByRole("radio", { name: "만화" }));
  expect(screen.getByRole("button", { name: "컬렉션 · 만화" })).toHaveAttribute("aria-expanded", "false");
  expect(screen.getByText("Retained list")).toBe(retained);
});
it("a menu portalled outside the shade keeps it open, and its interactions are not outside clicks", async () => {
  const user = userEvent.setup(); render(<Fixture />); away();
  vi.useFakeTimers(); fireEvent.pointerEnter(screen.getByRole("toolbar")); tick(150); vi.useRealTimers();
  const trigger = within(shade()).getByRole("button", { name: "정렬" });
  trigger.focus(); await user.keyboard("{ArrowDown}");
  const menu = screen.getByRole("menu"); expect(shade()).not.toContainElement(menu);
  // Remove focus as well: the menu's open state alone protects the shade.
  act(() => (document.activeElement as HTMLElement).blur());
  expect(trigger).toHaveAttribute("aria-expanded", "true");
  vi.useFakeTimers(); fireEvent.pointerLeave(screen.getByRole("toolbar")); tick(500);
  expect(shade()).toHaveClass("is-open");
  fireEvent.pointerDown(menu); expect(shade()).toHaveClass("is-open");
  vi.useRealTimers(); await user.keyboard("{Escape}");
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  vi.useFakeTimers();
  act(() => screen.getByRole("button", { name: "Outside" }).focus());
  tick(300); expect(shade()).not.toHaveClass("is-open");
});
