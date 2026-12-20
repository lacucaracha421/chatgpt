import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { AssetSort, AssetView } from "../library/types";
import { ChromeSettingsDock, ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { AssetToolbar } from "./AssetToolbar";

vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ minimize: vi.fn(), toggleMaximize: vi.fn(), close: vi.fn() }) }));

const baseProps = {
  view: { kind: "classification", classificationId: null } as AssetView,
  classifications: [{ id: "game", kind: "root" as const, name: "게임", parentId: null, iconKey: null, colorKey: null }],
  albums: [{ id: "covers", name: "표지", parentId: null, iconKey: null, colorKey: null }],
  collections: [], sort: "newest" as AssetSort, mediaFilter: "all" as const, aspectFilter: "all" as const,
  metadataVisible: true, privacyMode: false, thumbnailRowHeight: 180,
  onPrivacyModeChange: vi.fn(), onSortChange: vi.fn(), onMediaFilterChange: vi.fn(), onAspectFilterChange: vi.fn(),
  onMetadataVisibleChange: vi.fn(), onThumbnailRowHeightChange: vi.fn(), onReshuffle: vi.fn(),
};

afterEach(() => { cleanup(); localStorage.clear(); });

function renderChrome(ui: React.ReactElement) {
  return render(<WorkspaceChromeProvider scope="assets-test"><aside aria-label="index"><ChromeTarget name="header" /><ChromeTarget name="actions" /><ChromeSettingsDock /></aside>{ui}</WorkspaceChromeProvider>);
}

it("changes media kind directly from the toolbar segmented control", async () => {
  const user = userEvent.setup();
  const onMediaFilterChange = vi.fn();
  renderChrome(<AssetToolbar {...baseProps} onMediaFilterChange={onMediaFilterChange} />);
  await user.click(within(screen.getByRole("radiogroup", { name: "종류" })).getByRole("radio", { name: "영상" }));
  expect(onMediaFilterChange).toHaveBeenCalledWith("videos");
});

it("keeps the folder scope choice out of the 보기 menu", async () => {
  const user = userEvent.setup();
  renderChrome(<AssetToolbar {...baseProps} view={{ kind: "classification", classificationId: "game" }} />);
  await user.click(screen.getByRole("button", { name: "보기" }));
  expect(screen.queryByRole("switch", { name: "하위 폴더 포함" })).not.toBeInTheDocument();
});
