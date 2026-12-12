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
  it("keeps the folder picker and toolbar search connected to sidebar navigation", async () => {
    const user = userEvent.setup();
    const api = createMockApi({ pickDirectory: vi.fn(async () => null) });
    renderArchive(api, false, true);
    const sidebar = within(await screen.findByRole("navigation", { name: "서고 탐색" }));
    await user.click(await sidebar.findByText("EventA"));
    await user.type(screen.getByRole("searchbox", { name: "서고 내 검색어" }), "photo");
    await waitFor(() => expect(api.queryListing).toHaveBeenLastCalledWith(
      expect.objectContaining({ rootId: "root-1", folderRelPath: "Sets/EventA", search: "photo" }),
    ));
    await user.click(screen.getByRole("button", { name: "서고 폴더 추가" }));
    expect(api.pickDirectory).toHaveBeenCalledOnce();
  });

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

  it("renders folder cover tiles and toggles recursive view via the shared 보기 menu", async () => {
    const user = userEvent.setup();
    const api = createMockApi();
    renderArchive(api);

    expect(await screen.findByText("EventA")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "movie.mkv 열기" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "보기" }));
    await user.click(await screen.findByRole("radio", { name: "하위 포함" }));

    await waitFor(() => {
      expect(api.queryListing).toHaveBeenLastCalledWith(
        expect.objectContaining({ recursive: true, rootId: "root-1" }),
      );
    });
    expect(await screen.findByRole("button", { name: "photo.jpg 열기" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: /^폴더/ })).not.toBeInTheDocument();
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

  it("limits the selection offer to loaded items before the last page", async () => {
    const api = createMockApi({
      queryListing: vi.fn(async () => ({ folders: [], items: SAMPLE_ITEMS, totalItems: 3, rootAccessible: true })),
    });
    renderArchive(api);
    fireEvent.click(await screen.findByRole("button", { name: "movie.mkv 열기" }), { ctrlKey: true });
    await userEvent.click(screen.getByRole("button", { name: "불러온 2개 선택" }));
    expect(screen.getByText("2개 선택됨")).toBeInTheDocument();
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

  it("closes viewer first and then navigates back to the previous folder on mouse button 4", async () => {
    const user = userEvent.setup();
    const api = createMockApi({
      queryListing: vi.fn(async (query: ArchiveQuery): Promise<ArchiveListing> => ({
        folders: query.folderRelPath ? [] : [SAMPLE_FOLDER],
        items: query.folderRelPath === "Sets/EventA" ? [SAMPLE_ITEMS[1]] : [SAMPLE_ITEMS[0]],
        totalItems: 1,
        rootAccessible: true,
      })),
    });
    renderArchive(api);

    await user.click(await screen.findByRole("button", { name: "EventA 폴더 열기" }));
    expect(await screen.findByRole("button", { name: "photo.jpg 열기" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "photo.jpg 열기" }));
    expect(await screen.findByRole("dialog", { name: "photo.jpg" })).toBeInTheDocument();

    fireEvent.mouseUp(window, { button: 3 });
    await waitFor(() => {
      expect(screen.queryByRole("dialog", { name: "photo.jpg" })).not.toBeInTheDocument();
    });
    expect(screen.getByRole("button", { name: "photo.jpg 열기" })).toBeInTheDocument();

    fireEvent.mouseUp(window, { button: 3 });
    await waitFor(() => {
      expect(api.queryListing).toHaveBeenLastCalledWith(
        expect.objectContaining({ rootId: "root-1", folderRelPath: "" }),
      );
    });
    expect(await screen.findByRole("button", { name: "movie.mkv 열기" })).toBeInTheDocument();
  });

  it("steps between items with mouse wheel and renders the shared centered filmstrip", async () => {
    const user = userEvent.setup();
    const api = createMockApi({
      queryListing: vi.fn(async (): Promise<ArchiveListing> => ({
        folders: [],
        items: SAMPLE_ITEMS,
        totalItems: SAMPLE_ITEMS.length,
        rootAccessible: true,
      })),
    });
    renderArchive(api);

    await user.click(await screen.findByRole("button", { name: "movie.mkv 열기" }));
    expect(await screen.findByRole("dialog", { name: "movie.mkv" })).toBeInTheDocument();
    expect(document.querySelector(".centered-filmstrip")).not.toBeNull();

    const stage = document.querySelector(".asset-viewer__stage")!;
    fireEvent.wheel(stage, { deltaY: 120 });
    expect(await screen.findByRole("dialog", { name: "photo.jpg" })).toBeInTheDocument();
  });

  it("matches AssetViewer chrome: drag topbar, playback bar offset on play/pause, and Left/Right video seek", async () => {
    const user = userEvent.setup();
    const api = createMockApi({
      queryListing: vi.fn(async (): Promise<ArchiveListing> => ({
        folders: [],
        items: SAMPLE_ITEMS,
        totalItems: SAMPLE_ITEMS.length,
        rootAccessible: true,
      })),
    });
    renderArchive(api);

    await user.click(await screen.findByRole("button", { name: "movie.mkv 열기" }));
    const dialog = await screen.findByRole("dialog", { name: "movie.mkv" });

    const viewer = document.querySelector<HTMLElement>(".asset-viewer")!;
    const bar = document.querySelector<HTMLElement>(".asset-viewer__topbar")!;
    expect(bar).toHaveAttribute("data-tauri-drag-region", "deep");
    // Paused video with >1 items keeps filmstrip shown and lifts playback controls above it.
    expect(viewer).toHaveAttribute("data-filmstrip-visible", "true");
    expect(viewer.style.getPropertyValue("--viewer-controls-offset")).toBe("136px");

    const video = document.querySelector("video") as HTMLVideoElement;
    Object.defineProperty(video, "duration", { configurable: true, value: 125 });
    video.currentTime = 20;

    // Playing hides filmstrip and drops playback controls to the bottom edge.
    fireEvent.play(video);
    expect(viewer).toHaveClass("asset-viewer--playing");
    expect(viewer).toHaveAttribute("data-filmstrip-visible", "false");
    expect(viewer.style.getPropertyValue("--viewer-controls-offset")).toBe("0px");

    fireEvent.pause(video);
    expect(viewer).not.toHaveClass("asset-viewer--playing");
    expect(viewer).toHaveAttribute("data-filmstrip-visible", "true");
    expect(viewer.style.getPropertyValue("--viewer-controls-offset")).toBe("136px");

    fireEvent.keyDown(dialog, { key: "ArrowRight" });
    expect(screen.getByRole("dialog", { name: "movie.mkv" })).toBeInTheDocument();
    expect(video.currentTime).toBe(25);

    // Re-rendering ArchiveViewer (hovering filmstrip, toggling favorite) must NOT reload <video> or reset currentTime to 0.
    const loadSpy = vi.spyOn(video, "load");
    fireEvent.pointerEnter(document.querySelector(".centered-filmstrip")!);
    await user.click(screen.getByRole("button", { name: "즐겨찾기" }));
    expect(loadSpy).not.toHaveBeenCalled();
    expect(video.currentTime).toBe(25);
    loadSpy.mockRestore();

    fireEvent.keyDown(dialog, { key: "ArrowLeft" });
    expect(video.currentTime).toBe(20);

    // Wheel moves to the image, where ArrowLeft returns to the previous item.
    fireEvent.wheel(document.querySelector(".asset-viewer__stage")!, { deltaY: 120 });
    expect(await screen.findByRole("dialog", { name: "photo.jpg" })).toBeInTheDocument();

    fireEvent.keyDown(screen.getByRole("dialog", { name: "photo.jpg" }), { key: "ArrowLeft" });
    expect(await screen.findByRole("dialog", { name: "movie.mkv" })).toBeInTheDocument();
  });

  it("backfills missing video durations so thumbnails show playback time instead of extension", async () => {
    const missingDurationVideo: ArchiveItem = {
      ...SAMPLE_ITEMS[0],
      id: "item-mp4",
      fileName: "clip.mp4",
      relPath: "clip.mp4",
      extension: "mp4",
      durationMs: null,
      width: null,
      height: null,
    };
    const probeVideoItems = vi.fn(async (ids: string[]) =>
      ids.map((id) => ({ id, width: 1920, height: 1080, durationMs: 320_000 })),
    );
    const api = createMockApi({
      queryListing: vi.fn(async (): Promise<ArchiveListing> => ({
        folders: [],
        items: [missingDurationVideo],
        totalItems: 1,
        rootAccessible: true,
      })),
      probeVideoItems,
    });
    renderArchive(api);

    expect(await screen.findByRole("button", { name: "clip.mp4 열기" })).toBeInTheDocument();
    await waitFor(() => {
      expect(probeVideoItems).toHaveBeenCalledWith(["item-mp4"]);
    });
    expect(await screen.findByText("▶ 5:20")).toBeInTheDocument();
  });

  it("prefetches adjacent full images via StableImage and auto-loads next page near the viewer end", async () => {
    const user = userEvent.setup();
    const img1: ArchiveItem = { ...SAMPLE_ITEMS[1], id: "img-1", fileName: "p1.jpg", relPath: "p1.jpg" };
    const img2: ArchiveItem = { ...SAMPLE_ITEMS[1], id: "img-2", fileName: "p2.jpg", relPath: "p2.jpg" };
    const img3: ArchiveItem = { ...SAMPLE_ITEMS[1], id: "img-3", fileName: "p3.jpg", relPath: "p3.jpg" };
    const queryListing = vi.fn(async (query: ArchiveQuery): Promise<ArchiveListing> => ({
      folders: [],
      items: query.offset ? [img3] : [img1, img2],
      totalItems: 3,
      rootAccessible: true,
    }));
    const api = createMockApi({ queryListing });
    renderArchive(api);

    await user.click(await screen.findByRole("button", { name: "p1.jpg 열기" }));
    expect(await screen.findByRole("dialog", { name: "p1.jpg" })).toBeInTheDocument();

    // Near-end auto-load fires immediately because 2 loaded items is within 5 of the end.
    await waitFor(() => {
      expect(queryListing).toHaveBeenCalledWith(expect.objectContaining({ offset: 2 }));
    });

    // Once the current image finishes loading, StableImage mounts a spare slot prefetching p2.jpg.
    const currentImg = document.querySelector<HTMLImageElement>('img.asset-viewer__media[alt="p1.jpg"]')!;
    fireEvent.load(currentImg);
    await waitFor(() => {
      const imgs = Array.from(document.querySelectorAll<HTMLImageElement>("img.asset-viewer__media"));
      expect(imgs.some((el) => el.getAttribute("src")?.includes("img-2"))).toBe(true);
    });
  });

  it("loads a 2560px preview for oversized archive images unzoomed and upgrades to the original on zoom", async () => {
    const user = userEvent.setup();
    const big: ArchiveItem = { ...SAMPLE_ITEMS[1], id: "img-big", fileName: "big.jpg", relPath: "big.jpg", width: 4200, height: 2800 };
    const api = createMockApi({
      queryListing: vi.fn(async () => ({ folders: [], items: [big], totalItems: 1, rootAccessible: true })),
    });
    renderArchive(api);

    await user.click(await screen.findByRole("button", { name: "big.jpg 열기" }));
    const initial = await screen.findByRole("img", { name: "big.jpg" });
    expect(initial).toHaveAttribute("src", "http://lakomics.localhost/archive-preview/img-big/2560?v=1700000000000-5000000");
    fireEvent.load(initial);

    const stage = document.querySelector(".asset-viewer__stage")!;
    fireEvent(stage, new WheelEvent("wheel", { deltaY: -200, ctrlKey: true, bubbles: true, cancelable: true }));
    await waitFor(() => {
      expect(document.querySelector('img.asset-viewer__media[src="http://lakomics.localhost/archive-media/img-big"]')).toBeInTheDocument();
    });
  });
});
