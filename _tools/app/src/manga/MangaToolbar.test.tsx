import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { MangaToolbar, MangaViewMenu, type MangaSource } from "./MangaToolbar";

afterEach(cleanup);
it.each(["all", "bookmarked", "local", "somi"] as MangaSource[])("renders the %s source switch and 보기 menu inside the unified toolbar", source => {
  const label = { all: "카탈로그", bookmarked: "북마크", local: "로컬", somi: "소미" }[source];
  render(<WorkspaceChromeProvider scope="manga"><ChromeTarget name="header" /><section className="manga-browser">
    <MangaToolbar source={source} onSourceChange={vi.fn()} localCount={30} bookmarkCount={280} chrome={{}} controls={<MangaViewMenu choices={[{ label: "정렬", value: "recent", onChange: vi.fn(), options: [{ value: "recent", label: "최근 변경순" }] }]} />} />
    <div className="manga-browser__content" data-testid="manga-scroll" style={{ overflowY: "auto" }}><p>Retained manga</p></div>
  </section></WorkspaceChromeProvider>);
  const toolbar = screen.getByRole("toolbar", { name: "망가 도구" });
  const bar = screen.getByRole("radiogroup", { name: "망가 출처" }).closest<HTMLElement>(".ui-section-bar")!;
  expect(bar).toHaveClass("ui-section-bar--toolbar");
  expect(toolbar).toContainElement(bar);
  for (const name of ["카탈로그", "북마크", "로컬"]) expect(within(bar).getByRole("radio", { name })).not.toHaveTextContent(/\d/);
  expect(within(bar).getByRole("radio", { name: label })).toHaveAttribute("aria-checked", "true");
  expect(within(bar).getByRole("button", { name: "보기" })).toBeInTheDocument();
});
