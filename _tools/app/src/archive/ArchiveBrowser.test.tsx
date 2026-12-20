import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useDesktopInteractions } from "../app/useDesktopInteractions";
import { ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { PrivacyProvider } from "../privacy/PrivacyContext";
import { BackNavigationProvider, useBackRequest } from "../shared/navigation/BackNavigation";
import { ArchiveBrowser } from "./ArchiveBrowser";
import type { ArchiveApi } from "./api";
import type { ArchiveFolder, ArchiveItem, ArchiveListing, ArchiveQuery, ArchiveRoot } from "./types";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.removeItem("lakomics.archive.viewPrefs.v1");
});

const SAMPLE_ROOT: ArchiveRoot = {
  id: "root-1",
  name: "Video_Streaming",
  rootPath: "E:\\Video_Streaming",
  sortOrder: 0,
  createdAt: "2026-12-01T00:00:00Z",
  lastScannedAt: "2026-12-01T00:00:00Z",
  accessible: true,
  itemCount: 2,
  folderCount: 1,
  totalBytes: 300_000_000,
};

const SAMPLE_FOLDER: ArchiveFolder = {
  id: "folder-1",
  rootId: "root-1",
  relPath: "Sets/EventA",
  parentRelPath: null,
  name: "EventA",
  directItemCount: 1,
  recursiveItemCount: 1,
  totalBytes: 5_000_000,
  coverItemId: "item-img",
  favorite: false,
  tags: ["행사"],
};

const SAMPLE_ITEMS: ArchiveItem[] = [
  {
    id: "item-vid",
    rootId: "root-1",
    relPath: "movie.mkv",
    folderRelPath: "",
    fileName: "movie.mkv",
    extension: "mkv",
    mediaKind: "video",
    byteSize: 295_000_000,
    mtimeMs: 1_700_000_000_000,
    width: 1920,
    height: 1080,
    durationMs: 320_000,
    favorite: false,
    resumeMs: 45_000,
    lastViewedAt: null,
    tags: [],
  },
  {
    id: "item-img",
    rootId: "root-1",
    relPath: "Sets/EventA/photo.jpg",
    folderRelPath: "Sets/EventA",
    fileName: "photo.jpg",
    extension: "jpg",
    mediaKind: "image",
    byteSize: 5_000_000,
    mtimeMs: 1_700_000_000_000,
    width: 1200,
    height: 1800,
    durationMs: null,
    favorite: true,
    resumeMs: 0,
    lastViewedAt: null,
    tags: ["베스트"],
  },
];

function createMockApi(overrides: Partial<ArchiveApi> = {}): ArchiveApi {
  return {
    pickDirectory: vi.fn(async () => "E:\\Video_Streaming"),
    listRoots: vi.fn(async () => [SAMPLE_ROOT]),
    addRoot: vi.fn(async () => SAMPLE_ROOT),
    renameRoot: vi.fn(async (_id, name) => ({ ...SAMPLE_ROOT, name })),
    removeRoot: vi.fn(async () => undefined),
    scanRoot: vi.fn(async (rootId) => ({
      rootId,
      accessible: true,
      scannedFiles: 2,
      added: 0,
      updated: 0,
      relinked: 0,
      removed: 0,
      folders: 1,
    })),
    listRootFolders: vi.fn(async () => [SAMPLE_FOLDER]),
    listTags: vi.fn(async () => [{ name: "베스트", itemCount: 1, folderCount: 0 }]),
    queryListing: vi.fn(async (query: ArchiveQuery): Promise<ArchiveListing> => ({
      folders: query.recursive ? [] : [SAMPLE_FOLDER],
      items: query.recursive ? SAMPLE_ITEMS : [SAMPLE_ITEMS[0]],
      totalItems: query.recursive ? SAMPLE_ITEMS.length : 1,
      rootAccessible: true,
    })),
    setItemsFavorite: vi.fn(async () => undefined),
    setFolderFavorite: vi.fn(async () => undefined),
    updateItemPlayback: vi.fn(async () => undefined),
    setItemsTags: vi.fn(async () => undefined),
    setFolderTags: vi.fn(async () => undefined),
    trashEntries: vi.fn(async () => ({ trashedItems: 1, trashedFolders: 0, failures: [] })),
    importToLibrary: vi.fn(async () => []),
    openExternal: vi.fn(async () => undefined),
    revealItem: vi.fn(async () => undefined),
    revealFolder: vi.fn(async () => undefined),
    ...overrides,
  };
}

function DesktopBackBridge() {
  useDesktopInteractions(useBackRequest());
  return null;
}

function renderArchive(api: ArchiveApi, privacyMode = false, withSidebar = false) {
  return render(
    <PrivacyProvider privacyMode={privacyMode} setPrivacyMode={vi.fn()} nsfwFilter={false} setNsfwFilter={vi.fn()}>
      <BackNavigationProvider>
        <DesktopBackBridge />
        <WorkspaceChromeProvider scope="archive">
          <ChromeTarget name="header" />
          {withSidebar && <><ChromeTarget name="navigation" /><ChromeTarget name="actions" /></>}
          <ArchiveBrowser api={api} privacyMode={privacyMode} />
        </WorkspaceChromeProvider>
      </BackNavigationProvider>
    </PrivacyProvider>,
  );
}

describe("ArchiveBrowser", () => {
  it("retires stale file actions after a failed folder change and retries the requested folder", async () => {
    const user = userEvent.setup();
    const api = createMockApi();
    renderArchive(api);
    await screen.findByRole("button", { name: "movie.mkv 열기" });
    vi.mocked(api.queryListing)
      .mockRejectedValueOnce(new Error("목록을 불러오지 못했습니다."))
      .mockResolvedValueOnce({ folders: [], items: [SAMPLE_ITEMS[1]], totalItems: 1, rootAccessible: true });
    await user.click(screen.getByRole("button", { name: "EventA 폴더 열기" }));
    await screen.findByRole("alert");
    expect(screen.queryByRole("button", { name: "movie.mkv 열기" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(api.queryListing).toHaveBeenLastCalledWith(expect.objectContaining({ folderRelPath: "Sets/EventA", offset: 0 }));
    expect(await screen.findByRole("button", { name: "photo.jpg 열기" })).toBeInTheDocument();
  });

  it("masks thumbnails and viewer media in privacy mode", async () => {
    const user = userEvent.setup();
    const api = createMockApi();
    const { container } = renderArchive(api, true);

    const openBtn = await screen.findByRole("button", { name: "movie.mkv 열기" });
    expect(container.querySelectorAll("img").length).toBe(0);

    await user.click(openBtn);
    expect(await screen.findByText(/프라이버시 모드가 켜져 있어/)).toBeInTheDocument();
  });

  it("keeps batch actions limited to selected files still listed after a favorites refresh", async () => {
    const user = userEvent.setup();
    const api = createMockApi({
      queryListing: vi.fn(async ({ offset }: ArchiveQuery) => ({
        folders: [], items: [SAMPLE_ITEMS[offset ? 1 : 0]], totalItems: 2, rootAccessible: true,
      })),
    });
    renderArchive(api);
    fireEvent.click(await screen.findByRole("button", { name: "movie.mkv 열기" }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: /더 보기/ }));
    await user.click(await screen.findByRole("button", { name: "photo.jpg 열기" }));
    const actions = within(screen.getByRole("region", { name: "선택된 항목 작업" }));
    await user.click(actions.getByRole("button", { name: "즐겨찾기" }));
    expect(api.setItemsFavorite).toHaveBeenCalledWith(["item-vid", "item-img"], true);
    await screen.findByText("1개 선택됨");
    await user.click(actions.getByRole("button", { name: "에셋으로 복사" }));
    expect(api.importToLibrary).toHaveBeenCalledWith(["item-vid"]);
  });

  it("selects with Ctrl+click and confirms before moving items to OS Recycle Bin", async () => {
    const user = userEvent.setup();
    const api = createMockApi();
    renderArchive(api);

    const openBtn = await screen.findByRole("button", { name: "movie.mkv 열기" });
    fireEvent.click(openBtn, { ctrlKey: true });
    await user.click(await screen.findByRole("button", { name: "휴지통" }));

    expect(await screen.findByText(/OS 휴지통으로 이동할까요/)).toBeInTheDocument();
    expect(api.trashEntries).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "휴지통으로" }));
    await waitFor(() => {
      expect(api.trashEntries).toHaveBeenCalledWith(["item-vid"], []);
    });
  });

  it("opens external player when built-in video playback fails", async () => {
    const user = userEvent.setup();
    const api = createMockApi();
    renderArchive(api);

    await user.click(await screen.findByRole("button", { name: "movie.mkv 열기" }));

    const video = document.querySelector("video");
    expect(video).not.toBeNull();
    fireEvent.error(video!);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(".mkv");
    await user.click(screen.getAllByRole("button", { name: "외부 플레이어로 열기" })[0]);
    expect(api.openExternal).toHaveBeenCalledWith("item-vid");
  });

});
