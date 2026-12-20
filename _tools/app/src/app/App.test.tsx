import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DropSubscriber } from "../ingestion/useFileDrop";
import type { AssetSummary, ClassificationEntry, LibraryGateway, MetadataBackup } from "../library/types";
import { UI_PREFERENCES_KEY } from "../preferences/uiPreferences";
import * as characters from "../characters/api";
import { fixtureTarget } from "../characters/characterFixtures";
import { App } from "./App";
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
const { nativeInvoke } = vi.hoisted(() => ({
  nativeInvoke: vi.fn(async (command: string) => {
    if (command === "character_incremental_status") return {
      running: true,
      paused: false,
      pending: 0,
      completed: 0,
      confirmed: 0,
      activeAssetId: null,
      activeSeriesName: null,
      activeTargetName: null,
      activeTargetIndex: 0,
      activeReconsideration: false,
      total: 0,
      compared: 0,
      error: null,
    };
    if (command === "list_character_targets" || command === "character_series" || command === "all_character_groups") return [];
    if (command === "character_review_pending_map") return {};
    if (command === "browse_character_assets") return { items: [], nextCursor: null, totalCount: 0 };
    return undefined;
  }),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: nativeInvoke,
  isTauri: () => false,
  convertFileSrc: (path: string) => path,
}));
import { open } from "@tauri-apps/plugin-dialog";

const summary = { root: "C:\\Lakomics" };
const games: ClassificationEntry = {
  id: "root-games",
  kind: "root",
  name: "게임",
  parentId: null,
  iconKey: null,
  colorKey: null,
};
const blueArchive: ClassificationEntry = {
  id: "work-blue-archive",
  kind: "work",
  name: "블루 아카이브",
  parentId: "root-games",
  iconKey: null,
  colorKey: null,
};
const arona: ClassificationEntry = {
  id: "tag-arona",
  kind: "tag",
  name: "아로나",
  parentId: "work-blue-archive",
  iconKey: null,
  colorKey: null,
};
const images: ClassificationEntry = {
  id: "root-images",
  kind: "root",
  name: "이미지",
  parentId: null,
  iconKey: null,
  colorKey: null,
};
const asset: AssetSummary = {
  id: "asset-arona",
  title: null,
  originalName: "arona.png",
  byteSize: 123,
  width: 8,
  height: 6,
  collectedAt: "2026-07-31T00:00:00Z",
  favorite: false,
  sourceUrl: null,
  sourcePublishedAt: null,
  creatorName: null,
  creatorHandle: null,
  creatorUrl: null,
  importSource: null,
  importBatchId: null,
  originalModifiedAt: null,
  media: { kind: "image" },
};
const noDrops: DropSubscriber = async () => () => undefined;
const metadataBackup: MetadataBackup = {
  id: "backup-1",
  kind: "daily",
  createdAt: "2026-08-01T12:00:00Z",
  byteSize: 2048,
};

function gateway(): LibraryGateway {
  return {
    resetJapaneseCatalogCheckpoint: vi.fn(),
    getCatalogVisibilityPolicy: vi.fn().mockResolvedValue({ hiddenCategories: [], blockedTags: [] }),
    setCatalogCategoryHidden: vi.fn(),
    setCatalogTagBlocked: vi.fn(),
    getIgdbCredentialStatus: vi.fn(),
    setIgdbCredentials: vi.fn(),
    deleteIgdbCredentials: vi.fn(),
    searchIgdbGames: vi.fn(),
    previewIgdbGame: vi.fn(),
    applyIgdbGame: vi.fn(),
    refreshIgdbGame: vi.fn(),
    getIgdbConnection: vi.fn().mockResolvedValue(null),
    replaceIgdbGameArtwork: vi.fn(),
    getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    setStashdbCredentials: vi.fn(),
    deleteStashdbCredentials: vi.fn(),
    getTmdbCredentialStatus: vi.fn(),
    setTmdbToken: vi.fn(),
    deleteTmdbToken: vi.fn(),
    searchTmdbMovies: vi.fn(),
    previewTmdbMovie: vi.fn(),
    applyTmdbMovie: vi.fn(),
    refreshTmdbMovie: vi.fn(),
    getTmdbConnection: vi.fn().mockResolvedValue(null),
    replaceTmdbMovieArtwork: vi.fn(),
    openLibrary: vi.fn().mockResolvedValue(summary),
    importVckCatalog: vi.fn(), getOnlineCatalogStatus: vi.fn().mockResolvedValue({ installed: false, workCount: 0, updateEnabled: true, updateIntervalSeconds: 3600, lastAttemptAt: null, lastSuccessAt: null, lastAdded: 0, lastError: null }), searchCatalogGroups: vi.fn(), getCatalogGroupEditions: vi.fn(), setCatalogGroupRepresentative: vi.fn(), listCatalogReview: vi.fn(), generateCatalogReview: vi.fn(), decideCatalogReview: vi.fn(), searchOnlineCatalog: vi.fn(), suggestOnlineCatalog: vi.fn(), updateOnlineCatalog: vi.fn(), setOnlineCatalogUpdateSettings: vi.fn(), runDueOnlineCatalogUpdate: vi.fn(), getCloudCaptureSettings: vi.fn().mockResolvedValue({ enabled: false, apiBaseUrl: null, tokenConfigured: false }), setCloudCaptureSettings: vi.fn(), setCloudApiToken: vi.fn(), deleteCloudApiToken: vi.fn(), testCloudCaptureConnection: vi.fn().mockResolvedValue({ pendingCount: 0 }), runDueCloudCaptureSync: vi.fn().mockResolvedValue({ attempted: 0, acknowledged: 0, failed: 0, reviewPending: 0, added: 0, videoAdded: 0, classificationChanged: 0 }), cloudBackfillPreflight: vi.fn(), cloudBackfillSeed: vi.fn(), cloudBackfillRunCycle: vi.fn(), cloudBackfillProgress: vi.fn().mockResolvedValue({ controlState: "idle", replicationEnabled: false, totalAssets: 0, queued: 0, preparing: 0, uploading: 0, committing: 0, completed: 0, failed: 0, activeWorkers: 0, lastError: null, activity: [] }), cloudBackfillRetryFailed: vi.fn(), getOnlineCatalogWorkDetail: vi.fn(), setOnlineCatalogBookmark: vi.fn(), resolveOnlineCatalogWork: vi.fn(), getRemoteReadingProgress: vi.fn(), saveRemoteReadingProgress: vi.fn(), clearRemoteMangaCache: vi.fn(),
    getExtensionConnection: vi.fn(),
    listClassifications: vi.fn().mockResolvedValue([]),
    listAlbums: vi.fn().mockResolvedValue([]),
    createAlbum: vi.fn(),
    renameAlbum: vi.fn(),
    moveAlbum: vi.fn(),
    updateAlbumAppearance: vi.fn(),
    deleteAlbum: vi.fn(),
    createClassification: vi.fn(),
    renameClassification: vi.fn(),
    moveClassification: vi.fn(),
    updateClassificationAppearance: vi.fn(),
    deleteClassification: vi.fn(),
    listAssets: vi.fn().mockResolvedValue({ items: [], nextCursor: null }),
    listAssetDateBuckets: vi.fn().mockResolvedValue([]),
    listAssetCreators: vi.fn().mockResolvedValue([]),
    getRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    prepareRevisitColorBundle: vi.fn().mockResolvedValue(null),
    reshuffleRevisitBundle: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    reshuffleRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    recordAssetOpened: vi.fn().mockResolvedValue(undefined),
    recordAssetsExposed: vi.fn().mockResolvedValue(undefined),
    setRevisitPreference: vi.fn().mockResolvedValue(undefined),
    indexMissingSimilarityHashes: vi.fn(),
    listSimilarityReviews: vi.fn().mockResolvedValue({ items: [], nextCursor: null, totalCount: 0 }),
    decideSimilarityReview: vi.fn(),
    getAsset: vi.fn(),
    updateAssetMetadata: vi.fn(),
    trashAssets: vi.fn(),
    restoreAsset: vi.fn(),
    restoreAssets: vi.fn(),
    listTrash: vi.fn().mockResolvedValue({ items: [], nextCursor: null, totalCount: 0, totalBytes: 0 }),
    emptyTrash: vi.fn(),
    getTrashPolicy: vi.fn().mockResolvedValue({ retentionDays: 30 }),
    setTrashPolicy: vi.fn(),
    ensureDailyBackup: vi.fn().mockResolvedValue(null),
    listMetadataBackups: vi.fn().mockResolvedValue([]),
    restoreMetadataBackup: vi.fn(),
    purgeExpiredTrash: vi.fn().mockResolvedValue({ deletedCount: 0, failedAssetIds: [] }),
    setAssetFavorite: vi.fn(),
    setAssetsFavorite: vi.fn(),
    getAssetClassifications: vi.fn().mockResolvedValue([]),
    setAssetClassification: vi.fn(),
    patchAssetAlbums: vi.fn(),
    getAssetAlbums: vi.fn().mockResolvedValue([]),
    listCollections: vi.fn().mockResolvedValue([]),
    searchMangaDex: vi.fn(), previewMangaDex: vi.fn(), applyMangaDex: vi.fn(), refreshMangaDex: vi.fn(), getMangaDexConnection: vi.fn().mockResolvedValue(null),
    createCollection: vi.fn(),
    updateCollection: vi.fn(),
    deleteCollection: vi.fn(),
    setCollectionCover: vi.fn(),
    setCollectionShowcase: vi.fn(),
    getAssetCollections: vi.fn().mockResolvedValue([]),
    patchAssetCollections: vi.fn(),
    getMangaRoot: vi.fn().mockResolvedValue(null),
    getCollectionSourceRoot: vi.fn().mockResolvedValue(null),
    setMangaRoot: vi.fn().mockResolvedValue(undefined),
    scanManga: vi.fn().mockResolvedValue(0),
    listMangaSeries: vi.fn().mockResolvedValue([]),
    ingestMedia: vi.fn(),
    preparePendingVideos: vi.fn().mockResolvedValue({ processed: 0, remaining: 0, failed: 0, changedAssetIds: [] }),
    retryVideoPreparation: vi.fn().mockResolvedValue(undefined), inspectBookImport: vi.fn(), importBookCollections: vi.fn(), setCollectionSourceRoot: vi.fn(), importCollectionArtworks: vi.fn().mockResolvedValue(0),
  listCollectionWorkArtworks: vi.fn().mockResolvedValue([]), listCollectionCovers: vi.fn(), listCollectionVolumes: vi.fn(), syncMangaDexVolumeCovers: vi.fn(), inspectLegacyPackageMigration: vi.fn(), executeLegacyPackageMigration: vi.fn(), getKakaoCredentialStatus: vi.fn(), setKakaoApiKey: vi.fn(), deleteKakaoApiKey: vi.fn(), searchKakao: vi.fn(), applyKakao: vi.fn(), refreshKakao: vi.fn(), getBookConnection: vi.fn(), getReleaseWatchStatus: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), setReleaseWatchEnabled: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), takeUnreadReleaseChanges: vi.fn().mockResolvedValue([]), listUnreadReleaseChanges: vi.fn().mockResolvedValue([]), runDueReleaseWatch: vi.fn().mockResolvedValue({ checked: 0, changedCollections: 0, skipped: 0, stopReason: null }),
  };
}

async function openStatusPanel(user: ReturnType<typeof userEvent.setup>, gateway: LibraryGateway) {
  await user.click(screen.getByRole("button", { name: /^상태/ }));
  await waitFor(() => expect(gateway.listAssets).toHaveBeenCalledWith(expect.objectContaining({ unclassifiedOnly: true, limit: 1 })));
  await act(async () => { await Promise.resolve(); });
}

/** A finished job sits folded under 최근 끝남; open the fold and the job's result. */
async function openRecentResult(label: string) {
  const fold = await screen.findByRole("button", { name: /^최근 끝남/ }, { timeout: 3000 });
  if (fold.getAttribute("aria-expanded") !== "true") await userEvent.click(fold);
  await userEvent.click(await screen.findByRole("button", { name: `${label} 결과 열기` }));
}

/** The app opens on Home; tests of the library screens enter 에셋 from the rail first. */
async function openAssets() {
  const rail = await screen.findByRole("navigation", { name: "주요 영역" });
  await userEvent.click(await within(rail).findByRole("button", { name: "에셋" }));
  await waitFor(() => expect(within(rail).getByRole("button", { name: "에셋" })).toHaveAttribute("aria-current", "page"));
}

async function openManagementItem(name: string) {
  await userEvent.click(await screen.findByRole("button", { name: /^더보기/ }));
  const panel = await screen.findByRole("dialog", { name: "더보기" });
  await userEvent.click(within(panel).getByRole("button", { name }));
}

async function openSettings() {
  await openManagementItem("설정");
}

describe("App", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.mocked(open).mockReset();
    vi.spyOn(characters.characterApi, "reviewPending").mockResolvedValue(false);
    Object.defineProperty(window, "__TAURI_INTERNALS__", {
      configurable: true,
      value: { invoke: nativeInvoke },
    });
  });
  afterEach(cleanup);

  it("opens the selected library and persists it", async () => {
    const user = userEvent.setup();
    const selectFolder = vi.fn().mockResolvedValue("C:\\Lakomics");
    const libraryGateway = gateway();

    render(<App gateway={libraryGateway} selectFolder={selectFolder} />);

    await user.click(screen.getByRole("button", { name: "라이브러리 선택" }));

    await waitFor(() =>
      expect(libraryGateway.openLibrary).toHaveBeenCalledWith("C:\\Lakomics"),
    );
    expect(screen.getByRole("main", { name: "라이브러리 작업 공간" })).toBeInTheDocument();
    expect(localStorage.getItem("lakomics.libraryPath")).toBe("C:\\Lakomics");
  });

  it("leaves bookmark receive and delivery to the native authority pass after opening a library", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const reconcile = vi.fn().mockResolvedValue({ appliedChanges: 1, adoptedBaseline: false });
    const flush = vi.fn().mockResolvedValue({ sent: 0, alreadyCurrent: 0, pending: 0, rebased: false, authorityUnavailable: false });
    const libraryGateway = Object.assign(gateway(), {
      reconcileCatalogBookmarks: reconcile,
      flushCatalogBookmarkOutbox: flush,
    });

    render(<App gateway={libraryGateway} subscribeDrops={noDrops} />);

    await waitFor(() => expect(libraryGateway.openLibrary).toHaveBeenCalled());
    await screen.findByRole("main", { name: "라이브러리 작업 공간" });
    // One native pass shares a conditional status read across every domain; a React
    // loop here would add its own status and feed requests every few seconds.
    expect(reconcile).not.toHaveBeenCalled();
    expect(flush).not.toHaveBeenCalled();
  });

  it("remounts and reloads the workspace after switching library roots", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Current");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.openLibrary).mockImplementation(async (path) => ({ root: path }));
    vi.mocked(libraryGateway.listClassifications)
      .mockResolvedValueOnce([{ ...games, id: "old-root", name: "Old library" }])
      .mockResolvedValue([{ ...games, id: "new-root", name: "New library" }]);
    vi.mocked(open).mockResolvedValue("D:\\Next");
    render(<App gateway={libraryGateway} subscribeDrops={noDrops} />);
    await openAssets();

    expect(await screen.findByRole("treeitem", { name: "Old library" })).toBeVisible();
    await openSettings();
    await userEvent.click(await screen.findByRole("button", { name: "라이브러리" }));
    await userEvent.click(await screen.findByRole("button", { name: "다른 저장소 열기" }));

    // The new library's workspace starts over on Home.
    expect(await screen.findByRole("region", { name: /^오늘 할 것/ }, { timeout: 5000 })).toBeInTheDocument();
    await openAssets();
    expect(await screen.findByRole("treeitem", { name: "New library" })).toBeVisible();
    expect(screen.queryByRole("treeitem", { name: "Old library" })).not.toBeInTheDocument();
  });

  it("starts on Home and opens the library from 에셋", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    const rail = await screen.findByRole("navigation", { name: "주요 영역" });
    expect(await screen.findByRole("region", { name: /^오늘 할 것/ }, { timeout: 5000 })).toBeInTheDocument();
    expect(within(rail).getByRole("button", { name: "홈" })).toHaveAttribute("aria-current", "page");
    expect(screen.queryByRole("toolbar", { name: "자산 도구" })).not.toBeInTheDocument();

    await openAssets();
    await waitFor(() => expect(libraryGateway.listAssets).toHaveBeenCalledWith(expect.objectContaining({ classificationId: null, unclassifiedOnly: false })));
    expect(screen.getByRole("button", { name: "전체" })).toHaveAttribute("aria-current", "page");
    await userEvent.click(within(rail).getByRole("button", { name: "홈" }));
    expect(await screen.findByRole("region", { name: /^오늘 할 것/ })).toBeInTheDocument();
  });

  it("renders the trash workspace without loading an asset page", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    await openManagementItem("휴지통");

    await waitFor(() => expect(libraryGateway.listTrash).toHaveBeenCalledWith({ after: null, limit: 100 }));
  });

  it("does not ingest drops while trash is active", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    let drop: ((paths: string[]) => void) | undefined;
    const subscribeDrops: DropSubscriber = async (handler) => {
      drop = (paths) => handler({ type: "drop", paths, position: { x: 0, y: 0 } });
      return () => undefined;
    };
    const libraryGateway = gateway();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={subscribeDrops} />);
    await openManagementItem("휴지통");
    await waitFor(() => expect(drop).toBeDefined());
    act(() => drop?.(["C:\\images\\ignored.png"]));

    await Promise.resolve();
    expect(libraryGateway.ingestMedia).not.toHaveBeenCalled();
  });

  it("restores the saved library path when the app starts", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);

    await waitFor(() =>
      expect(libraryGateway.openLibrary).toHaveBeenCalledWith("C:\\Lakomics"),
    );
    expect(screen.getByRole("main", { name: "라이브러리 작업 공간" })).toBeInTheDocument();
  });

  it("runs daily backup once and then purges expired trash after opening a library", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);

    await waitFor(() => expect(libraryGateway.ensureDailyBackup).toHaveBeenCalledOnce());
    await waitFor(() => expect(libraryGateway.purgeExpiredTrash).toHaveBeenCalledOnce());
    expect(vi.mocked(libraryGateway.ensureDailyBackup).mock.invocationCallOrder[0])
      .toBeLessThan(vi.mocked(libraryGateway.purgeExpiredTrash).mock.invocationCallOrder[0]);
  });

  it("keeps the workspace and runs trash maintenance when daily backup fails", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.ensureDailyBackup).mockRejectedValue(new Error("자동 백업에 실패했습니다."));

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);

    expect(await screen.findByText("자동 백업에 실패했습니다.")).toBeVisible();
    expect(screen.getByRole("main", { name: "라이브러리 작업 공간" })).toBeInTheDocument();
    await waitFor(() => expect(libraryGateway.purgeExpiredTrash).toHaveBeenCalledOnce());
  });

  it("reports only the count of assets that automatic trash purge could not delete", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.purgeExpiredTrash).mockResolvedValue({
      deletedCount: 3,
      failedAssetIds: ["private-asset-1", "private-asset-2"],
    });

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);

    expect(await screen.findByText("자동 삭제하지 못한 자산이 2개 있습니다.")).toBeVisible();
    expect(screen.queryByText(/private-asset/)).not.toBeInTheDocument();
  });

  it("keeps both startup warnings when backup and automatic purge have problems", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.ensureDailyBackup).mockRejectedValue(new Error("자동 백업 오류"));
    vi.mocked(libraryGateway.purgeExpiredTrash).mockResolvedValue({
      deletedCount: 0,
      failedAssetIds: ["private-asset"],
    });

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);

    expect(await screen.findByText(/자동 백업 오류.*자동 삭제하지 못한 자산이 1개 있습니다/)).toBeVisible();
    expect(screen.queryByText(/private-asset/)).not.toBeInTheDocument();
  });

  it("restores a backup and refreshes classifications and the current asset page", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listMetadataBackups).mockResolvedValue([metadataBackup]);
    const user = userEvent.setup();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    await openAssets();
    await screen.findByRole("main", { name: "라이브러리 작업 공간" });
    await waitFor(() => expect(libraryGateway.listAssets).toHaveBeenCalled());
    const classificationCalls = vi.mocked(libraryGateway.listClassifications).mock.calls.length;
    // One-row queue and index-count reads are not asset-page refreshes.
    const pageCalls = () => vi.mocked(libraryGateway.listAssets).mock.calls.filter(([query]) => query.limit !== 1).length;
    const assetCalls = pageCalls();

    await openSettings();
    await user.click(await screen.findByRole("button", { name: "고급" }));
    await user.click(await screen.findByRole("button", { name: "이 시점으로 복구" }));
    await user.click(screen.getByRole("button", { name: "복구 시작" }));

    await waitFor(() => expect(libraryGateway.restoreMetadataBackup).toHaveBeenCalledWith("backup-1"));
    expect(await screen.findByText("복구가 완료되었습니다.")).toBeVisible();
    await waitFor(() => expect(screen.getByRole("button", { name: "이 시점으로 복구" })).toBeEnabled());
    await user.keyboard("{Escape}");
    await waitFor(() => expect(libraryGateway.listClassifications).toHaveBeenCalledTimes(classificationCalls + 1));
    await waitFor(() => expect(pageCalls()).toBe(assetCalls + 1));
  });

  it("makes the workspace inert while backup restore is pending", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listMetadataBackups).mockResolvedValue([metadataBackup]);
    let finishRestore!: () => void;
    vi.mocked(libraryGateway.restoreMetadataBackup).mockReturnValue(new Promise<void>((resolve) => { finishRestore = resolve; }));
    const user = userEvent.setup();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    await openSettings();
    await user.click(await screen.findByRole("button", { name: "고급" }));
    await user.click(await screen.findByRole("button", { name: "이 시점으로 복구" }));
    await user.click(screen.getByRole("button", { name: "복구 시작" }));

    await waitFor(() => expect(document.querySelector(".library-workspace")).toHaveAttribute("inert"));
    await user.keyboard("{Escape}");
    expect(screen.getByRole("region", { name: "설정" })).toBeVisible();
    finishRestore();
    await waitFor(() => expect(document.querySelector(".library-workspace")).not.toHaveAttribute("inert"));
  });

  it("keeps mouse back and Escape inside the current application tab", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    const user = userEvent.setup();
    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);

    for (const name of ["컬렉션", "망가", "미분류", "컬렉션"]) {
      if (name === "미분류") await openManagementItem(name);
      else await user.click(await screen.findByRole("button", { name }));
      const currentName = name === "미분류" ? "에셋" : name;
      fireEvent.mouseUp(window, { button: 3 });
      expect(screen.getByRole("button", { name: currentName })).toHaveAttribute("aria-current", "page");
      await user.keyboard("{Escape}");
      expect(screen.getByRole("button", { name: currentName })).toHaveAttribute("aria-current", "page");
    }
  });

  it("opens the 찾기 palette with Ctrl+Q and keeps the existing quick-view shortcuts", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    const user = userEvent.setup();
    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    await screen.findByRole("main", { name: "라이브러리 작업 공간" });

    await user.keyboard("{Control>}q{/Control}");
    const palette = await screen.findByRole("dialog", { name: "찾기" });
    await user.type(within(palette).getByRole("combobox"), "휴지");
    // Assets have no text search, so the palette offers names only.
    expect(within(palette).queryByRole("option", { name: /에서 검색/ })).not.toBeInTheDocument();
    await user.keyboard("{Enter}");
    await waitFor(() => expect(libraryGateway.listTrash).toHaveBeenCalledWith({ after: null, limit: 100 }));
    expect(screen.queryByRole("dialog", { name: "찾기" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "더보기" })).toHaveAttribute("aria-current", "page");

    await user.keyboard("{Control>}2{/Control}");
    // The painted index reads its total after the incoming list is ready.
    await waitFor(() => expect(libraryGateway.listAssets).toHaveBeenCalledWith(expect.objectContaining({ unclassifiedOnly: true, limit: 100 })));
    expect(screen.getByRole("button", { name: "에셋" })).toHaveAttribute("aria-current", "page");

    await user.keyboard("{Control>}q{/Control}");
    await user.type(within(await screen.findByRole("dialog", { name: "찾기" })).getByRole("combobox"), "고급");
    await user.keyboard("{Enter}");
    // The workspace toolbar titles the section alone ("고급"); the full "설정 · 고급" is its description.
    expect((await screen.findAllByRole("heading", { name: "고급" })).length).toBeGreaterThan(0);
  });

  it("stores drops from broad views in the unclassified destination", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    let drop: ((paths: string[]) => void) | undefined;
    const subscribeDrops: DropSubscriber = async (handler) => {
      drop = (paths) => handler({ type: "drop", paths, position: { x: 0, y: 0 } });
      return () => undefined;
    };
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.ingestMedia).mockResolvedValue({ status: "added", asset });
    const user = userEvent.setup();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={subscribeDrops} />);

    await openManagementItem("미분류");
    await waitFor(() => expect(drop).toBeDefined());
    act(() => drop?.(["C:\\images\\a.png"]));
    await waitFor(() => expect(libraryGateway.ingestMedia).toHaveBeenCalledWith({
      sourcePath: "C:\\images\\a.png",
      classificationId: null,
      sourceUrl: null,
      importSource: "direct",
      importBatchId: expect.any(String),
    }));

    await user.click(screen.getByRole("button", { name: "작가" }));
    act(() => drop?.(["C:\\images\\recent.png"]));
    await user.click(screen.getByRole("button", { name: "에셋" }));
    act(() => drop?.(["C:\\images\\all-assets.png"]));

    await waitFor(() => expect(libraryGateway.ingestMedia).toHaveBeenCalledTimes(3));
    expect(libraryGateway.ingestMedia).toHaveBeenNthCalledWith(2, { sourcePath: "C:\\images\\recent.png", classificationId: null, sourceUrl: null, importSource: "direct", importBatchId: expect.any(String) });
    expect(libraryGateway.ingestMedia).toHaveBeenNthCalledWith(3, { sourcePath: "C:\\images\\all-assets.png", classificationId: null, sourceUrl: null, importSource: "direct", importBatchId: expect.any(String) });
  });

  it("loads and saves the complete validated UI preference object", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({
      metadataVisible: false,
      sidebarWidth: 264,
      expandedClassificationIds: ["root-games"],
      assetSort: "oldest",
    }));
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listClassifications).mockResolvedValue([games, blueArchive]);
    const user = userEvent.setup();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} />);
    await openAssets();

    await user.click(screen.getByRole("button", { name: "보기" }));
    expect(screen.getByRole("radio", { name: "오래된순" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("complementary", { name: "탐색 인덱스" }).style.getPropertyValue("--workspace-index-width")).toBe("264px");

    await user.click(screen.getByRole("radio", { name: "랜덤" }));
    await user.keyboard("{Escape}");
    await user.click(screen.getByRole("button", { name: "게임 접기" }));
    const resizeHandle = screen.getByRole("separator", { name: "사이드바 너비 조절" });
    Object.defineProperties(resizeHandle, {
      setPointerCapture: { configurable: true, value: vi.fn() },
      releasePointerCapture: { configurable: true, value: vi.fn() },
    });
    fireEvent.pointerDown(resizeHandle, { button: 0, pointerId: 1, clientX: 100 });
    fireEvent.pointerMove(resizeHandle, { pointerId: 1, clientX: 108 });
    fireEvent.pointerUp(resizeHandle, { pointerId: 1 });

    await waitFor(() =>
      expect(JSON.parse(localStorage.getItem(UI_PREFERENCES_KEY) ?? "{}")).toEqual({
        appZoom: 100,
        galleryLayout: "masonry",
        metadataVisible: false,
        privacyMode: false,
        nsfwFilter: false,
        sidebarWidth: 272,
        expandedClassificationIds: [],
        pinnedClassificationIds: [],
        classificationOrderIds: [],
        expandedAlbumIds: [],
        assetSort: "random",
        assetDurationFilter: "all",
        thumbnailRowHeight: 180,
        creatorCardSize: 200,
        collectionType: "manga",
        mangaReadingDirection: "rtl",
        mangaPageMode: "single",
        mangaCoverSingle: true,
        mangaViewerMargin: "compact",
        mangaViewerGap: "narrow",
      }),
    );
  });

  it("shows setup and an error when restoring the saved library fails", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.openLibrary).mockRejectedValue(
      new Error("라이브러리를 열 수 없습니다."),
    );

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} />);

    expect(
      await screen.findByText("라이브러리를 열 수 없습니다."),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "라이브러리 선택" }),
    ).toBeInTheDocument();
  });

  it("ingests with the selected classification and refreshes the first asset page", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    let drop: ((paths: string[]) => void) | undefined;
    const subscribeDrops: DropSubscriber = async (handler) => {
      drop = (paths) => handler({ type: "drop", paths, position: { x: 0, y: 0 } });
      return () => undefined;
    };
    let resolveIngest!: (value: {
      status: "added";
      asset: AssetSummary;
    }) => void;
    const pendingIngest = new Promise<{
      status: "added";
      asset: AssetSummary;
    }>((resolve) => {
      resolveIngest = resolve;
    });
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listClassifications).mockResolvedValue([
      games,
      blueArchive,
      arona,
    ]);
    vi.mocked(libraryGateway.ingestMedia).mockReturnValue(pendingIngest);
    const user = userEvent.setup();

    render(
      <App
        gateway={libraryGateway}
        selectFolder={vi.fn()}
        subscribeDrops={subscribeDrops}
      />,
    );
    await openAssets();

    await user.click(await screen.findByRole("button", { name: "게임 펼치기" }));
    await user.click(await screen.findByRole("button", { name: "블루 아카이브 펼치기" }));
    await user.click(await screen.findByRole("treeitem", { name: "아로나" }));
    await waitFor(() =>
      expect(libraryGateway.listAssets).toHaveBeenLastCalledWith({
        classificationId: "tag-arona",
        albumId: null,
        collectionId: null,
        creatorKey: null,
        directOnly: true,
        unclassifiedOnly: false,
        mediaKind: null,
        aspectRatio: null,
        sort: "newest",
        randomPivot: null,
        collectedRange: null,
        after: null,
        aroundDate: null,
        limit: 100,
      }),
    );
    await waitFor(() => expect(drop).toBeDefined());
    await openStatusPanel(user, libraryGateway);
    const callsBeforeDrop = vi.mocked(libraryGateway.listAssets).mock.calls
      .length;

    act(() => drop?.(["C:\\images\\arona.png"]));

    // A job shows under 진행 중 only after it has run for a second.
    expect(
      await screen.findByRole("group", { name: "진행 중" }, { timeout: 3000 }),
    ).toHaveTextContent(/파일 가져오기\d \/ 1/);
    expect(libraryGateway.ingestMedia).toHaveBeenCalledWith({
      sourcePath: "C:\\images\\arona.png",
      classificationId: "tag-arona",
      sourceUrl: null,
      importSource: "direct",
      importBatchId: expect.any(String),
    });

    act(() => resolveIngest({ status: "added", asset }));

    await openRecentResult("파일 가져오기");
    expect(screen.getByRole("group", { name: "최근 끝남" })).toHaveTextContent(/추가 1 · 중복 0/);
    await waitFor(() =>
      expect(libraryGateway.listAssets).toHaveBeenCalledTimes(
        callsBeforeDrop + 1,
      ),
    );
    expect(libraryGateway.listAssets).toHaveBeenLastCalledWith({
      classificationId: "tag-arona",
      albumId: null,
      directOnly: true,
      unclassifiedOnly: false,
      collectionId: null,
      creatorKey: null,
      mediaKind: null,
      aspectRatio: null,
      sort: "newest",
      randomPivot: null,
      collectedRange: null,
      after: null,
      aroundDate: null,
      limit: 100,
    });
  });

  it("shows an exact duplicate without refreshing or adding a classification", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    let drop: ((paths: string[]) => void) | undefined;
    const subscribeDrops: DropSubscriber = async (handler) => {
      drop = (paths) => handler({ type: "drop", paths, position: { x: 0, y: 0 } });
      return () => undefined;
    };
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listClassifications).mockResolvedValue([games]);
    vi.mocked(libraryGateway.ingestMedia).mockResolvedValue({
      status: "exact_duplicate",
      existingAssetId: "asset-existing",
      classificationChanged: false,
    });
    vi.mocked(libraryGateway.getAsset).mockResolvedValue({
      ...asset,
      id: "asset-existing",
      originalName: "existing.png",
    });

    const user = userEvent.setup();
    render(
      <App
        gateway={libraryGateway}
        selectFolder={vi.fn()}
        subscribeDrops={subscribeDrops}
      />,
    );
    await openAssets();

    await user.click(await screen.findByRole("treeitem", { name: "게임" }));
    await waitFor(() => expect(drop).toBeDefined());
    await waitFor(() =>
      expect(libraryGateway.listAssets).toHaveBeenCalledWith({
        classificationId: "root-games",
        albumId: null,
        collectionId: null,
        creatorKey: null,
        directOnly: true,
        unclassifiedOnly: false,
        mediaKind: null,
        aspectRatio: null,
        sort: "newest",
        randomPivot: null,
        collectedRange: null,
        after: null,
        aroundDate: null,
        limit: 100,
      }),
    );
    await openStatusPanel(user, libraryGateway);
    const callsBeforeDrop = vi.mocked(libraryGateway.listAssets).mock.calls
      .length;

    act(() => drop?.(["C:\\images\\duplicate.png"]));

    await openRecentResult("파일 가져오기");
    expect(screen.getByRole("group", { name: "최근 끝남" })).toHaveTextContent(/추가 0 · 중복 1/);
    expect(libraryGateway.ingestMedia).toHaveBeenCalledWith({
      sourcePath: "C:\\images\\duplicate.png",
      classificationId: "root-games",
      sourceUrl: null,
      importSource: "direct",
      importBatchId: expect.any(String),
    });
    expect(libraryGateway.listAssets).toHaveBeenCalledTimes(callsBeforeDrop);
    await user.click(screen.getByRole("button", { name: /duplicate.png 기존 자산 열기/ }));
    expect(libraryGateway.getAsset).toHaveBeenCalledWith("asset-existing");
    expect(await screen.findByRole("img", { name: "existing.png" })).toBeInTheDocument();
  });

  it("refreshes assets when exact-duplicate ingestion moved its folder", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    let drop: ((paths: string[]) => void) | undefined;
    const subscribeDrops: DropSubscriber = async (handler) => {
      drop = (paths) => handler({ type: "drop", paths, position: { x: 0, y: 0 } });
      return () => undefined;
    };
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.ingestMedia).mockResolvedValue({
      status: "exact_duplicate",
      existingAssetId: "asset-existing",
      classificationChanged: true,
    });
    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={subscribeDrops} />);
    await openAssets();

    await waitFor(() => expect(drop).toBeDefined());
    await waitFor(() => expect(libraryGateway.listAssets).toHaveBeenCalled());
    const callsBeforeDrop = vi.mocked(libraryGateway.listAssets).mock.calls.length;
    act(() => drop?.(["C:\\images\\duplicate-moved.png"]));

    await waitFor(() => expect(libraryGateway.listAssets).toHaveBeenCalledTimes(callsBeforeDrop + 1));
  });

  it("moves only the selected assets when dropped onto a series card", async () => {
    Object.defineProperties(HTMLElement.prototype, {
      offsetWidth: { configurable: true, get: () => 900 },
      clientWidth: { configurable: true, get: () => 840 },
      offsetHeight: { configurable: true, get: () => 600 },
      clientHeight: { configurable: true, get: () => 600 },
    });
    localStorage.setItem("lakomics.libraryPath", summary.root);
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listClassifications).mockResolvedValue([{ ...games, isContainer: true, assetCount: 3 }, blueArchive]);
    vi.mocked(libraryGateway.listAssets).mockResolvedValue({ items: [
      asset, { ...asset, id: "second", originalName: "second.png" }, { ...asset, id: "other", originalName: "other.png" },
    ], nextCursor: null });
    const previous = nativeInvoke.getMockImplementation()!;
    nativeInvoke.mockImplementation(async command => command === "character_series"
      ? [{ classificationId: blueArchive.id, heroAssetId: null, autoClassify: true }] as never : previous(command));
    try {
      render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
      await openAssets();
      await userEvent.click(await screen.findByRole("treeitem", { name: games.name }));
      const card = await screen.findByRole("button", { name: "블루 아카이브 시리즈 열기" });
      const tile = await screen.findByRole("option", { name: "arona.png" });
      fireEvent.click(tile, { ctrlKey: true });
      fireEvent.click(screen.getByRole("option", { name: "second.png" }), { ctrlKey: true });
      Object.defineProperty(document, "elementFromPoint", { configurable: true, value: () => card });
      fireEvent.pointerDown(tile, { button: 0, pointerId: 3, clientX: 50, clientY: 300 });
      fireEvent.pointerMove(tile, { pointerId: 3, clientX: 50, clientY: 100 });
      fireEvent.pointerUp(tile, { pointerId: 3, clientX: 50, clientY: 100 });
      // Complete the browser's release sequence so the drag guard consumes this click.
      fireEvent.click(card);
      await waitFor(() => expect(libraryGateway.setAssetClassification).toHaveBeenCalledWith({
        assetIds: [asset.id, "second"], classificationId: blueArchive.id,
      }));
      expect(await screen.findByText("2개 자산을 ‘블루 아카이브’ 시리즈로 이동했어요.")).toBeVisible();
    } finally { nativeInvoke.mockImplementation(previous); }
  });

  it("assigns a gallery selection through the character picker and offers to open it", async () => {
    Object.defineProperties(HTMLElement.prototype, {
      offsetWidth: { configurable: true, get: () => 900 },
      clientWidth: { configurable: true, get: () => 840 },
      offsetHeight: { configurable: true, get: () => 600 },
      clientHeight: { configurable: true, get: () => 600 },
    });
    localStorage.setItem("lakomics.libraryPath", summary.root);
    const character = { ...fixtureTarget("marcus", "마커스"), seriesClassificationId: games.id };
    const targets = vi.spyOn(characters.characterApi, "targets").mockResolvedValue([character]);
    const suggestions = vi.spyOn(characters, "characterAssignSuggestions").mockResolvedValue([{ targetId: character.id, matched: 1, total: 1 }]);
    const move = vi.spyOn(characters, "moveAssetsToCharacters").mockResolvedValue(1);
    try {
      const libraryGateway = gateway();
      vi.mocked(libraryGateway.listClassifications).mockResolvedValue([games]);
      vi.mocked(libraryGateway.listAssets).mockResolvedValue({ items: [asset], nextCursor: null });
      libraryGateway.characterSidebarCounts = vi.fn().mockResolvedValue({ targets: { [character.id]: 12 }, groups: {} });
      render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
      await openAssets();
      const tile = await screen.findByRole("option", { name: "arona.png" });
      // A plain click opens 정보; Ctrl-click selects.
      fireEvent.click(tile, { ctrlKey: true });
      await userEvent.click(screen.getByRole("button", { name: /캐릭터/ }));
      await userEvent.click(
        await screen.findByRole("option", { name: "마커스 · 게임 · 1장 중 1장" }),
      );
      await waitFor(() => expect(move).toHaveBeenCalledWith([{ targetId: character.id, expectedFingerprint: character.fingerprint }], [asset.id]));
      expect(await screen.findByText((_content, element) =>
        element?.classList.contains("character-assign-notice") === true
        && element.textContent === "1장 → 마커스",
      )).toBeVisible();
      expect(document.querySelector(".asset-gallery__character-assigned")).toHaveTextContent("✓ 마커스");
      expect(screen.getByRole("button", { name: "열기" })).toBeVisible();
      expect(screen.queryByRole("button", { name: "되돌리기" })).not.toBeInTheDocument();
      expect(libraryGateway.setAssetClassification).not.toHaveBeenCalled();
    } finally {
      cleanup();
      targets.mockRestore(); suggestions.mockRestore(); move.mockRestore();
    }
  });

  it("drops an asset selection on an album without moving its folder", async () => {
    Object.defineProperties(HTMLElement.prototype, {
      offsetWidth: { configurable: true, get: () => 900 },
      clientWidth: { configurable: true, get: () => 840 },
      offsetHeight: { configurable: true, get: () => 600 },
      clientHeight: { configurable: true, get: () => 600 },
    });
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listAlbums).mockResolvedValue([
      { id: "album-covers", name: "표지", parentId: null, iconKey: null, colorKey: null },
    ]);
    vi.mocked(libraryGateway.listAssets).mockResolvedValue({ items: [asset], nextCursor: null });
    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    await openAssets();

    await userEvent.click(screen.getByRole("button", { name: /^앨범(?: \d+개)?$/ }));
    const target = await screen.findByRole("treeitem", { name: "표지" });
    await userEvent.click(target);
    const tile = await screen.findByRole("option", { name: "arona.png" });
    Object.defineProperties(tile, {
      setPointerCapture: { configurable: true, value: vi.fn() },
      releasePointerCapture: { configurable: true, value: vi.fn() },
    });
    Object.defineProperty(document, "elementFromPoint", { configurable: true, value: vi.fn().mockReturnValue(target) });

    fireEvent.pointerDown(tile, { button: 0, pointerId: 4, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(tile, { pointerId: 4, clientX: 20, clientY: 1 });
    await waitFor(() => expect(target).toHaveAttribute("data-drop-state", "valid"));
    fireEvent.pointerUp(tile, { pointerId: 4, clientX: 20, clientY: 1 });

    await waitFor(() => expect(libraryGateway.patchAssetAlbums).toHaveBeenCalledWith({
      assetIds: ["asset-arona"],
      addAlbumIds: ["album-covers"],
      removeAlbumIds: [],
    }));
    expect(libraryGateway.setAssetClassification).not.toHaveBeenCalled();
    expect(await screen.findByText("1개 자산을 앨범에 추가했습니다.")).toBeVisible();
  });

  it("moves a classification inside a folder, expands it, and rejects invalid targets", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({
      metadataVisible: true,
      sidebarWidth: 232,
      expandedClassificationIds: [games.id, blueArchive.id],
      assetSort: "newest",
      thumbnailRowHeight: 180,
    }));
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listClassifications).mockResolvedValue([games, blueArchive, arona, images]);
    vi.mocked(libraryGateway.moveClassification).mockResolvedValue(undefined);
    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    await openAssets();

    const rootRow = await screen.findByRole("treeitem", { name: games.name });
    const workRow = await screen.findByRole("treeitem", { name: blueArchive.name });
    const tagRow = await screen.findByRole("treeitem", { name: arona.name });
    const imagesRow = await screen.findByRole("treeitem", { name: images.name });
    for (const row of [rootRow, workRow, tagRow, imagesRow]) Object.defineProperties(row, {
      setPointerCapture: { configurable: true, value: vi.fn() },
      releasePointerCapture: { configurable: true, value: vi.fn() },
    });
    const elementFromPoint = vi.fn().mockReturnValue(workRow);
    Object.defineProperty(document, "elementFromPoint", { configurable: true, value: elementFromPoint });

    fireEvent.pointerDown(tagRow, { button: 0, pointerId: 4, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(tagRow, { pointerId: 4, clientX: 20, clientY: 10 });
    expect(workRow).toHaveAttribute("data-drop-state", "invalid");
    fireEvent.pointerCancel(tagRow, { pointerId: 4 });

    elementFromPoint.mockReturnValue(imagesRow);
    fireEvent.pointerDown(tagRow, { button: 0, pointerId: 5, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(tagRow, { pointerId: 5, clientX: 20, clientY: 10 });
    expect(imagesRow).toHaveAttribute("data-drop-state", "valid");
    expect(imagesRow).toHaveAttribute("data-drop-position", "inside");
    fireEvent.pointerUp(tagRow, { pointerId: 5, clientX: 20, clientY: 10 });
    await waitFor(() => expect(libraryGateway.moveClassification).toHaveBeenCalledWith(arona.id, images.id));
    await waitFor(() => expect(JSON.parse(localStorage.getItem(UI_PREFERENCES_KEY) ?? "{}").expandedClassificationIds).toEqual([games.id, blueArchive.id, images.id]));

    elementFromPoint.mockReturnValue(tagRow);
    fireEvent.pointerDown(rootRow, { button: 0, pointerId: 6, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(rootRow, { pointerId: 6, clientX: 20, clientY: 10 });
    expect(tagRow).toHaveAttribute("data-drop-state", "invalid");
    fireEvent.pointerUp(rootRow, { pointerId: 6, clientX: 20, clientY: 10 });
    expect(libraryGateway.moveClassification).toHaveBeenCalledTimes(1);
  });

  it("rejects moving a folder into a destination with the same child name", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({
      metadataVisible: true,
      sidebarWidth: 232,
      expandedClassificationIds: [games.id, blueArchive.id],
      assetSort: "newest",
      thumbnailRowHeight: 180,
    }));
    const duplicate = { ...arona, id: "tag-arona-copy", parentId: images.id } satisfies ClassificationEntry;
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listClassifications).mockResolvedValue([games, blueArchive, arona, images, duplicate]);
    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} />);
    await openAssets();

    const tagRow = await screen.findByRole("treeitem", { name: arona.name });
    const imagesRow = await screen.findByRole("treeitem", { name: images.name });
    Object.defineProperties(tagRow, {
      setPointerCapture: { configurable: true, value: vi.fn() },
      releasePointerCapture: { configurable: true, value: vi.fn() },
    });
    Object.defineProperty(document, "elementFromPoint", { configurable: true, value: vi.fn().mockReturnValue(imagesRow) });

    fireEvent.pointerDown(tagRow, { button: 0, pointerId: 7, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(tagRow, { pointerId: 7, clientX: 20, clientY: 10 });

    expect(imagesRow).toHaveAttribute("data-drop-state", "invalid");
    fireEvent.pointerUp(tagRow, { pointerId: 7, clientX: 20, clientY: 10 });
    expect(libraryGateway.moveClassification).not.toHaveBeenCalled();
  });

  it("does not start native drag after Escape and reports native failures in the work tray", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    // The gallery only renders tiles with a measured size; do not rely on an earlier test having left one (HOME-OPT-001).
    Object.defineProperties(HTMLElement.prototype, {
      offsetWidth: { configurable: true, get: () => 900 }, clientWidth: { configurable: true, get: () => 840 },
      offsetHeight: { configurable: true, get: () => 600 }, clientHeight: { configurable: true, get: () => 600 },
    });
    Object.defineProperties(window, { innerWidth: { configurable: true, value: 1000 }, innerHeight: { configurable: true, value: 700 } });
    const libraryGateway = gateway();
    vi.mocked(libraryGateway.listAssets).mockResolvedValue({ items: [asset], nextCursor: null });
    const startAssetDrag = vi.fn().mockRejectedValue(new Error("탐색기 복사 실패"));
    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={noDrops} startAssetDrag={startAssetDrag} />);
    await openAssets();
    const tile = await screen.findByRole("option", { name: "arona.png" });
    Object.defineProperties(tile, { setPointerCapture: { configurable: true, value: vi.fn() }, releasePointerCapture: { configurable: true, value: vi.fn() } });

    fireEvent.pointerDown(tile, { button: 0, pointerId: 10, clientX: 100, clientY: 100 });
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.pointerMove(tile, { pointerId: 10, clientX: 1001, clientY: 100 });
    expect(startAssetDrag).not.toHaveBeenCalled();

    fireEvent.pointerDown(tile, { button: 0, pointerId: 11, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(tile, { pointerId: 11, clientX: 1001, clientY: 100 });
    await waitFor(() => expect(screen.getByRole("button", { name: /^상태 · 문제/ })).toBeInTheDocument());
    fireEvent.click(screen.getByRole("button", { name: /^상태 · 문제/ }));
    expect(await screen.findByRole("button", { name: "탐색기로 복사 다시 시도" })).toBeVisible();
    expect(screen.getByRole("group", { name: "문제" })).toHaveTextContent("탐색기 복사 실패");
  });

  it("does not ingest drops while the manga view is active", async () => {
    localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics");
    let drop: ((paths: string[]) => void) | undefined;
    const subscribeDrops: DropSubscriber = async (handler) => {
      drop = (paths) => handler({ type: "drop", paths, position: { x: 0, y: 0 } });
      return () => undefined;
    };
    const libraryGateway = gateway();
    const user = userEvent.setup();

    render(<App gateway={libraryGateway} selectFolder={vi.fn()} subscribeDrops={subscribeDrops} />);
    await user.click(await screen.findByRole("button", { name: "망가" }));
    await waitFor(() => expect(drop).toBeDefined());
    act(() => drop?.(["C:\\images\\ignored.png"]));

    await Promise.resolve();
    expect(libraryGateway.ingestMedia).not.toHaveBeenCalled();
  });

});

describe("Chrome 03b app integration", () => {
  beforeEach(() => { localStorage.clear(); localStorage.setItem("lakomics.libraryPath", "C:\\Lakomics"); vi.mocked(open).mockReset(); });
  afterEach(cleanup);
  it("does not reload, unselect or remount assets when opening and closing the view menu", async () => {
    Object.defineProperties(HTMLElement.prototype, {
      offsetWidth: { configurable: true, get: () => 900 }, clientWidth: { configurable: true, get: () => 840 },
      offsetHeight: { configurable: true, get: () => 600 }, clientHeight: { configurable: true, get: () => 600 },
    });
    const user = userEvent.setup(); const libraryGateway = gateway();
    vi.mocked(libraryGateway.listAssets).mockResolvedValue({ items: [asset], nextCursor: null });
    render(<App gateway={libraryGateway} subscribeDrops={noDrops} />);
    await openAssets();
    const tile = await screen.findByRole("option", { name: "arona.png" });
    fireEvent.click(tile, { ctrlKey: true });
    const gallery = document.querySelector(".asset-gallery");
    const calls = vi.mocked(libraryGateway.listAssets).mock.calls.length;
    await user.click(screen.getByRole("button", { name: "보기" }));
    await screen.findByRole("menu");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(document.querySelector(".asset-gallery")).toBe(gallery);
    expect(screen.getByRole("option", { name: "arona.png" })).toHaveAttribute("aria-selected", "true");
    expect(libraryGateway.listAssets).toHaveBeenCalledTimes(calls);
  });
});

// Exercise the retained feature while the shipped default remains paused.
vi.mock("../../nl-search-runtime/enabled.json", () => ({ default: true }));
