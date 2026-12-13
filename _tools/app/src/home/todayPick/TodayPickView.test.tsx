import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ArchiveApi } from "../../archive/api";
import type { ArchiveItem, ArchiveRoot } from "../../archive/types";
import type { AssetSummary, CatalogGroupedWork, ClassificationEntry } from "../../library/types";
import { PrivacyProvider } from "../../privacy/PrivacyContext";
import { ChromeTarget, WorkspaceChromeProvider } from "../../layout/WorkspaceChrome";
import { TodayPickView } from "./TodayPickView";
import {
  defaultAssetClassificationIds,
  filterLongVideos,
  filterShortVideos,
  pickRandomItems,
  replaceOneSlot,
  type TodayPickVideoItem,
} from "./todayPickModel";

const gateway = vi.hoisted(() => ({
  searchCatalogGroups: vi.fn(),
  resolveOnlineCatalogWork: vi.fn(),
  getRemoteReadingProgress: vi.fn(),
  saveRemoteReadingProgress: vi.fn(),
  setOnlineCatalogBookmark: vi.fn(),
  listAssets: vi.fn(),
  setAssetFavorite: vi.fn(),
}));

vi.mock("../../library/LibraryContext", () => ({
  useLibrary: () => ({ gateway, library: { root: "fixture" } }),
  useOptionalLibrary: () => null,
}));

const classifications: ClassificationEntry[] = [
  { id: "root-etc", kind: "root", name: "기타", parentId: null, assetCount: 0, iconKey: null, colorKey: null },
  { id: "cls-live", kind: "tag", name: "실사", parentId: "root-etc", assetCount: 10, iconKey: null, colorKey: null },
  { id: "cls-anime", kind: "tag", name: "애니메이션", parentId: "root-etc", assetCount: 2, iconKey: null, colorKey: null },
  { id: "cls-meme", kind: "tag", name: "밈", parentId: "root-etc", assetCount: 15, iconKey: null, colorKey: null },
  { id: "root-game", kind: "root", name: "게임", parentId: null, assetCount: 0, iconKey: null, colorKey: null },
  { id: "cls-zzz", kind: "tag", name: "젠레스", parentId: "root-game", assetCount: 8, iconKey: null, colorKey: null },
];

function makeWork(id: string, title: string, bookmarked = false): CatalogGroupedWork {
  return {
    provider: "kHentai",
    providerWorkId: id,
    groupId: id,
    versionCount: 1,
    hasBookmarkedVersion: bookmarked,
    title,
    titleJpn: null,
    artists: ["작가"],
    series: [],
    thumbnailUrl: `https://example.com/${id}.webp`,
    bookmarked,
    fileCount: 20,
    views: 100,
    posted: 1700000000,
  };
}

function makeAssetVideo(id: string, title: string, durationMs: number): AssetSummary {
  return {
    id,
    title,
    originalName: `${title}.mp4`,
    byteSize: 1024,
    width: 1080,
    height: 1920,
    collectedAt: "2026-10-01T00:00:00Z",
    favorite: false,
    sourceUrl: null,
    sourcePublishedAt: null,
    creatorName: null,
    creatorHandle: null,
    creatorUrl: null,
    importSource: null,
    importBatchId: null,
    originalModifiedAt: null,
    media: { kind: "video", durationMs, preparationState: "ready", scrubFrameCount: 4 },
    thumbnailRevision: "1",
  };
}

function makeArchiveItem(id: string, fileName: string, durationMs: number): ArchiveItem {
  return {
    id,
    rootId: "root-fw",
    relPath: `folder/${fileName}`,
    folderRelPath: "folder",
    fileName,
    mediaKind: "video",
    extension: "mp4",
    byteSize: 4096,
    mtimeMs: 1700000000000,
    width: 1920,
    height: 1080,
    durationMs,
    favorite: false,
    lastViewedAt: null,
    resumeMs: 0,
    tags: [],
  };
}

function createArchiveApi(items: ArchiveItem[]): ArchiveApi {
  const roots: ArchiveRoot[] = [
    {
      id: "root-fw",
      name: "FW",
      rootPath: "E:/Video_Streaming/FW",
      sortOrder: 0,
      createdAt: "2026-01-01",
      lastScannedAt: "2026-10-01",
      accessible: true,
      itemCount: items.length,
      folderCount: 1,
      totalBytes: 4096 * items.length,
    },
  ];
  return {
    pickDirectory: vi.fn(),
    listRoots: vi.fn().mockResolvedValue(roots),
    addRoot: vi.fn(),
    renameRoot: vi.fn(),
    removeRoot: vi.fn(),
    scanRoot: vi.fn(),
    listRootFolders: vi.fn().mockResolvedValue([]),
    listTags: vi.fn().mockResolvedValue([]),
    queryListing: vi.fn().mockResolvedValue({ folders: [], items, totalItems: items.length, rootAccessible: true }),
    probeVideoItems: vi.fn().mockResolvedValue([]),
    setItemsFavorite: vi.fn().mockResolvedValue(undefined),
    setFolderFavorite: vi.fn(),
    updateItemPlayback: vi.fn().mockResolvedValue(undefined),
    setItemsTags: vi.fn(),
    setFolderTags: vi.fn(),
    trashEntries: vi.fn(),
    importToLibrary: vi.fn(),
    openExternal: vi.fn().mockResolvedValue(undefined),
    revealItem: vi.fn().mockResolvedValue(undefined),
    revealFolder: vi.fn(),
  };
}

beforeEach(() => {
  localStorage.clear();
  vi.clearAllMocks();
  gateway.getRemoteReadingProgress.mockResolvedValue(null);
  gateway.saveRemoteReadingProgress.mockResolvedValue(undefined);
  gateway.setOnlineCatalogBookmark.mockResolvedValue(undefined);
  gateway.setAssetFavorite.mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
});

describe("todayPickModel", () => {
  it("selects 기타 > 실사 and 애니메이션 by default without matching unrelated folders", () => {
    expect(defaultAssetClassificationIds(classifications)).toEqual(["cls-live", "cls-anime"]);
  });

  it("prefers unseen items over recent keys and swaps a single slot without replacing kept cards", () => {
    const pool = ["a", "b", "c", "d", "e"];
    const picked = pickRandomItems(pool, 3, (x) => x, ["a", "b"], new Set(), new Set(), () => 0.5);
    expect(picked.sort()).toEqual(["c", "d", "e"]);

    const { next, replacedWith } = replaceOneSlot(["c", "d", "e"], 1, pool, (x) => x, [], new Set(["a"]), () => 0);
    expect(replacedWith).toBe("b");
    expect(next).toEqual(["c", "b", "e"]);
  });

  it("splits long (>1m) and short (<=1m) videos accurately", () => {
    const base = makeAssetVideo("v1", "sample", 90_000);
    const items: TodayPickVideoItem[] = [
      { key: "asset:s", source: "assets", title: "short", folderLabel: "실사", durationMs: 25_000, thumbUrl: "", mediaUrl: "", favorite: false, width: null, height: null, asset: base },
      { key: "asset:l", source: "assets", title: "long", folderLabel: "실사", durationMs: 120_000, thumbUrl: "", mediaUrl: "", favorite: false, width: null, height: null, asset: base },
      { key: "asset:u", source: "assets", title: "unknown", folderLabel: "실사", durationMs: null, thumbUrl: "", mediaUrl: "", favorite: false, width: null, height: null, asset: base },
    ];
    expect(filterLongVideos(items, "all", 60_000, new Set()).map((x) => x.key)).toEqual(["asset:l"]);
    expect(filterShortVideos(items, "all", 60_000, new Set()).map((x) => x.key)).toEqual(["asset:s"]);
  });
});

describe("TodayPickView", () => {
  it("renders 3 manga picks from weekly popular + bookmarks and swaps a single card", async () => {
    const works = [
      makeWork("1", "작품 하나"),
      makeWork("2", "작품 둘"),
      makeWork("3", "작품 셋"),
      makeWork("4", "작품 넷", true),
    ];
    gateway.searchCatalogGroups.mockImplementation(async (query, onEvent) => {
      const pageWorks = query.page === 0
        ? (query.scope === "bookmarked" ? [works[3]!] : works.slice(0, 3))
        : [];
      onEvent({ type: "page", page: { works: pageWorks, page: query.page, pageSize: query.pageSize } });
      onEvent({ type: "end", cancelled: false });
    });

    render(
      <PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}>
        <WorkspaceChromeProvider scope="home">
          <ChromeTarget name="header" />
          <TodayPickView initialMode="manga" classifications={classifications} onBack={vi.fn()} archiveApi={createArchiveApi([])} />
        </WorkspaceChromeProvider>
      </PrivacyProvider>,
    );

    await waitFor(() => expect(screen.getAllByRole("article")).toHaveLength(3));
    const initialTitles = screen.getAllByRole("article").map((el) => el.querySelector(".tp-card__title")?.textContent);

    fireEvent.click(screen.getAllByRole("button", { name: "이 카드만 다시 뽑기" })[0]!);
    const swappedTitles = screen.getAllByRole("article").map((el) => el.querySelector(".tp-card__title")?.textContent);
    expect(swappedTitles[1]).toBe(initialTitles[1]);
    expect(swappedTitles[2]).toBe(initialTitles[2]);
    expect(swappedTitles[0]).not.toBe(initialTitles[0]);
  });

  it("queries only 기타 > 실사/애니메이션 for Asset videos, mixes Archive videos, and opens & closes AssetViewer in place", async () => {
    gateway.listAssets.mockImplementation(async (query) => {
      if (query.classificationId === "cls-live") {
        return {
          items: [
            makeAssetVideo("a-long", "실사 긴 영상", 140_000),
            makeAssetVideo("a-short", "실사 짧은 영상", 22_000),
          ],
          nextCursor: null,
        };
      }
      return { items: [], nextCursor: null };
    });
    const archiveApi = createArchiveApi([
      makeArchiveItem("arc-long", "서고 긴 영상.mp4", 420_000),
      makeArchiveItem("arc-short", "서고 짧은 영상.mp4", 18_000),
    ]);

    render(
      <PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}>
        <WorkspaceChromeProvider scope="home">
          <ChromeTarget name="header" />
          <TodayPickView
            initialMode="video"
            classifications={classifications}
            onBack={vi.fn()}
            archiveApi={archiveApi}
          />
        </WorkspaceChromeProvider>
      </PrivacyProvider>,
    );

    await waitFor(() => expect(screen.getAllByRole("article")).toHaveLength(2));
    const queriedIds = gateway.listAssets.mock.calls.map((call) => call[0].classificationId).sort();
    expect(queriedIds).toEqual(["cls-anime", "cls-live"]);
    for (const call of gateway.listAssets.mock.calls) {
      expect(call[0].limit).toBeGreaterThanOrEqual(1);
      expect(call[0].limit).toBeLessThanOrEqual(200);
    }

    fireEvent.click(screen.getByRole("button", { name: "실사 긴 영상 재생" }));
    await waitFor(() => expect(screen.getByRole("dialog", { name: "실사 긴 영상" })).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "감상 화면 닫기" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "실사 긴 영상" })).toBeNull());
    expect(document.body.style.pointerEvents).not.toBe("none");

    // Switch to Shorts mode and confirm short videos render in the feed.
    fireEvent.click(screen.getByRole("tab", { name: "쇼츠" }));
    await waitFor(() => expect(screen.getByLabelText("쇼츠 피드")).toBeTruthy());
  });

  it("masks content when privacyMode is active", () => {
    render(
      <PrivacyProvider privacyMode={true} setPrivacyMode={vi.fn()}>
        <WorkspaceChromeProvider scope="home">
          <ChromeTarget name="header" />
          <TodayPickView initialMode="manga" classifications={classifications} onBack={vi.fn()} archiveApi={createArchiveApi([])} />
        </WorkspaceChromeProvider>
      </PrivacyProvider>,
    );
    expect(screen.getByText("비공개 모드가 켜져 있습니다")).toBeTruthy();
    expect(gateway.searchCatalogGroups).not.toHaveBeenCalled();
  });
});
