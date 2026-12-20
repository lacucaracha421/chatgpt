import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { AppShell } from "./AppShell";
import { ChromeTarget, WorkspaceChromeProvider } from "./WorkspaceChrome";
import { WorkspaceNavigation } from "./WorkspaceNavigation";
import { MangaToolbar } from "../manga/MangaToolbar";
const indexHiddenKey = "lakomics.workspace.indexHidden.v1";
const AREA = "data-area-view-transition";
const props = { collectionType: "game" as const, width: 256, onWidthChange: vi.fn(), onNavigate: vi.fn(), assetNavigation: null, reviewCount: 0, trashCount: 0 };

type Pending = { update: () => void; skip: ReturnType<typeof vi.fn>; finish(): void };
let pending: Pending[];
const transitionDescriptor = Object.getOwnPropertyDescriptor(document, "startViewTransition");
function mockViewTransitions() {
  Object.defineProperty(document, "startViewTransition", { configurable: true, value: (update: () => void) => {
    let finish!: () => void;
    const finished = new Promise<void>(resolve => { finish = resolve; });
    const entry: Pending = { update, skip: vi.fn(), finish: () => finish() };
    pending.push(entry);
    return { ready: Promise.resolve(), finished, updateCallbackDone: Promise.resolve(), skipTransition: entry.skip } as unknown as ViewTransition;
  } });
}
function reduceMotion(reduce: boolean) {
  vi.stubGlobal("matchMedia", (query: string) => ({ matches: reduce && query.includes("reduce"), addEventListener() {}, removeEventListener() {} }));
}

beforeEach(() => {
  pending = [];
  reduceMotion(false);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  if (transitionDescriptor) Object.defineProperty(document, "startViewTransition", transitionDescriptor);
  else Reflect.deleteProperty(document, "startViewTransition");
  localStorage.removeItem(indexHiddenKey);
  document.documentElement.removeAttribute(AREA);
});

function Workspace() {
  return <WorkspaceChromeProvider scope="manga">
    <AppShell sidebar={<WorkspaceNavigation {...props} view={{ kind: "manga" }} />} content={<div className="workspace-content">
      <ChromeTarget name="header" />
      <div className="library-content" data-testid="content">
        <MangaToolbar source="all" onSourceChange={vi.fn()} chrome={{ navigation: <nav aria-label="망가 인덱스">고정</nav> }} />
      </div>
    </div>} />
  </WorkspaceChromeProvider>;
}
const slot = (container: HTMLElement) => container.querySelector<HTMLElement>(".workspace-index-slot")!;
const stored = () => JSON.parse(localStorage.getItem(indexHiddenKey)!);

it("ends in the last requested state when toggled again, before or after the first snapshot commits", async () => {
  mockViewTransitions();
  const { container } = render(<Workspace />);
  // Twice before the first snapshot: the first is skipped and its commit dropped.
  fireEvent.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  fireEvent.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  expect(pending[0].skip).toHaveBeenCalledOnce();
  act(() => pending[0].update());
  expect(slot(container)).toHaveAttribute("data-state", "closed");
  act(() => pending[1].update());
  expect(slot(container)).toHaveAttribute("data-state", "open");
  // Hidden again while that one still animates: it ends at once and the next one takes over.
  fireEvent.click(screen.getByRole("button", { name: "사이드바 숨기기" }));
  expect(pending[1].skip).toHaveBeenCalledOnce();
  expect(document.documentElement.getAttribute(AREA)).toBe("index");
  act(() => pending[2].update());
  expect(slot(container)).toHaveAttribute("data-state", "closed");
  expect(stored()).toEqual({ manga: true });
  await act(async () => { for (const entry of pending) entry.finish(); });
  expect(document.documentElement).not.toHaveAttribute(AREA);
});

it("snaps under reduced motion", () => {
  reduceMotion(true);
  mockViewTransitions();
  const { container } = render(<Workspace />);
  fireEvent.click(screen.getByRole("button", { name: "사이드바 보이기" }));
  expect(pending).toHaveLength(0);
  expect(slot(container)).toHaveAttribute("data-state", "open");
  expect(document.documentElement).not.toHaveAttribute(AREA);
});
