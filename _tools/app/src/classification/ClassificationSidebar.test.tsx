import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState, type ComponentProps, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { AssetView, ClassificationEntry, LibraryGateway } from "../library/types";
import { ClassificationSidebar } from "./ClassificationSidebar";
import { fixtureTarget } from "../characters/characterFixtures";
import { buildTree } from "./buildTree";
import { FOLDER_PREFETCH_DWELL_MS, FolderPrefetchContext, resetFolderPrefetch, type FolderPrefetchPlan } from "../assets/folderPrefetch";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

beforeEach(() => {
  vi.stubGlobal("matchMedia", vi.fn().mockReturnValue({ matches: false }));
});
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

const entries: ClassificationEntry[] = [
  { id: "root", kind: "root", name: "Games", parentId: null, iconKey: null, colorKey: null },
  { id: "work", kind: "work", name: "Blue Archive", parentId: "root", iconKey: null, colorKey: null },
  { id: "tag", kind: "tag", name: "Arona", parentId: "work", iconKey: null, colorKey: null },
];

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
    getIgdbConnection: vi.fn(),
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
    getTmdbConnection: vi.fn(),
    replaceTmdbMovieArtwork: vi.fn(),
    openLibrary: vi.fn(),
    importVckCatalog: vi.fn(), getOnlineCatalogStatus: vi.fn(), searchCatalogGroups: vi.fn(), getCatalogGroupEditions: vi.fn(), setCatalogGroupRepresentative: vi.fn(), listCatalogReview: vi.fn(), generateCatalogReview: vi.fn(), decideCatalogReview: vi.fn(), searchOnlineCatalog: vi.fn(), suggestOnlineCatalog: vi.fn(), updateOnlineCatalog: vi.fn(), setOnlineCatalogUpdateSettings: vi.fn(), runDueOnlineCatalogUpdate: vi.fn(), getCloudCaptureSettings: vi.fn().mockResolvedValue({ enabled: false, apiBaseUrl: null, tokenConfigured: false }), setCloudCaptureSettings: vi.fn(), setCloudApiToken: vi.fn(), deleteCloudApiToken: vi.fn(), testCloudCaptureConnection: vi.fn().mockResolvedValue({ pendingCount: 0 }), runDueCloudCaptureSync: vi.fn().mockResolvedValue({ attempted: 0, acknowledged: 0, failed: 0, reviewPending: 0, added: 0, videoAdded: 0, classificationChanged: 0 }), cloudBackfillPreflight: vi.fn(), cloudBackfillSeed: vi.fn(), cloudBackfillRunCycle: vi.fn(), cloudBackfillProgress: vi.fn(), cloudBackfillRetryFailed: vi.fn(), getOnlineCatalogWorkDetail: vi.fn(), setOnlineCatalogBookmark: vi.fn(), resolveOnlineCatalogWork: vi.fn(), getRemoteReadingProgress: vi.fn(), saveRemoteReadingProgress: vi.fn(), clearRemoteMangaCache: vi.fn(),
    getExtensionConnection: vi.fn(),
    listClassifications: vi.fn(),
    listAlbums: vi.fn().mockResolvedValue([]),
    createAlbum: vi.fn(),
    renameAlbum: vi.fn(),
    moveAlbum: vi.fn(),
    updateAlbumAppearance: vi.fn(),
    deleteAlbum: vi.fn(),
    createClassification: vi.fn().mockResolvedValue(entries[1]),
    renameClassification: vi.fn().mockResolvedValue(undefined),
    moveClassification: vi.fn().mockResolvedValue(undefined),
    updateClassificationAppearance: vi.fn().mockResolvedValue(undefined),
    deleteClassification: vi.fn().mockResolvedValue(undefined),
    listAssets: vi.fn(),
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
    listSimilarityReviews: vi.fn(),
    decideSimilarityReview: vi.fn(),
    getAsset: vi.fn(),
    updateAssetMetadata: vi.fn(),
    trashAssets: vi.fn(),
    restoreAsset: vi.fn(),
    restoreAssets: vi.fn(),
    listTrash: vi.fn(),
    emptyTrash: vi.fn(),
    getTrashPolicy: vi.fn(),
    setTrashPolicy: vi.fn(),
    ensureDailyBackup: vi.fn(),
    listMetadataBackups: vi.fn(),
    restoreMetadataBackup: vi.fn(),
    purgeExpiredTrash: vi.fn(),
    setAssetFavorite: vi.fn(),
    setAssetsFavorite: vi.fn(),
    getAssetClassifications: vi.fn(),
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
    setMangaRoot: vi.fn().mockResolvedValue(undefined),
    scanManga: vi.fn().mockResolvedValue(0),
    listMangaSeries: vi.fn().mockResolvedValue([]),
    ingestMedia: vi.fn(),
    preparePendingVideos: vi.fn(),
    retryVideoPreparation: vi.fn(), inspectBookImport: vi.fn(), importBookCollections: vi.fn(), getCollectionSourceRoot: vi.fn(), setCollectionSourceRoot: vi.fn(), importCollectionArtworks: vi.fn().mockResolvedValue(0),
  listCollectionWorkArtworks: vi.fn().mockResolvedValue([]), listCollectionCovers: vi.fn(), listCollectionVolumes: vi.fn(), syncMangaDexVolumeCovers: vi.fn(), inspectLegacyPackageMigration: vi.fn(), executeLegacyPackageMigration: vi.fn(), getKakaoCredentialStatus: vi.fn(), setKakaoApiKey: vi.fn(), deleteKakaoApiKey: vi.fn(), searchKakao: vi.fn(), applyKakao: vi.fn(), refreshKakao: vi.fn(), getBookConnection: vi.fn(), getReleaseWatchStatus: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), setReleaseWatchEnabled: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), takeUnreadReleaseChanges: vi.fn().mockResolvedValue([]), listUnreadReleaseChanges: vi.fn().mockResolvedValue([]), runDueReleaseWatch: vi.fn().mockResolvedValue({ checked: 0, changedCollections: 0, skipped: 0, stopReason: null }),
  };
}

function renderSidebar(
  libraryGateway = gateway(),
  props: Partial<ComponentProps<typeof ClassificationSidebar>> = {},
  wrapper?: (props: { children: ReactNode }) => ReactNode,
) {
  const onViewChange = vi.fn();
  const onExpandedIdsChange = vi.fn();
  const onSidebarWidthChange = vi.fn();
  const onChanged = vi.fn();
  const onClearAssetSelection = vi.fn();

  function Fixture() {
    const [view, setView] = useState<AssetView>(props.view ?? { kind: "classification", classificationId: null });
    const [expandedIds, setExpandedIds] = useState(props.expandedIds ?? ["root", "work"]);
    const [expandedAlbumIds, setExpandedAlbumIds] = useState(props.expandedAlbumIds ?? []);
    const [pinnedIds, setPinnedIds] = useState(props.pinnedIds ?? []);
    const [sidebarWidth, setSidebarWidth] = useState(props.sidebarWidth ?? 232);
    return (
      <LibraryProvider gateway={libraryGateway}>
        <ClassificationSidebar
          entries={props.entries ?? entries}
          characters={props.characters}
          characterGroups={props.characterGroups}
          albums={props.albums}
          collectionType={props.collectionType ?? "manga"}
          view={view}
          expandedIds={expandedIds}
          expandedAlbumIds={expandedAlbumIds}
          onExpandedAlbumIdsChange={setExpandedAlbumIds}
          pinnedIds={pinnedIds}
          onPinnedIdsChange={setPinnedIds}
          sidebarWidth={sidebarWidth}
          reviewCount={props.reviewCount ?? 0}
          trashCount={props.trashCount}
          embedded={props.embedded}
          dragTarget={props.dragTarget}
          onViewChange={(nextView) => {
            setView(nextView);
            onViewChange(nextView);
          }}
          onExpandedIdsChange={(ids) => {
            setExpandedIds(ids);
            onExpandedIdsChange(ids);
          }}
          onSidebarWidthChange={(width) => {
            setSidebarWidth(width);
            onSidebarWidthChange(width);
          }}
          onChanged={onChanged}
          onClearAssetSelection={props.onClearAssetSelection ?? onClearAssetSelection}
          onEditGroup={props.onEditGroup}
          onReorderGroups={props.onReorderGroups}
          onPointerDragStart={props.onPointerDragStart}
        />
      </LibraryProvider>
    );
  }

  render(<Fixture />, { wrapper });
  return { libraryGateway, onChanged, onExpandedIdsChange, onSidebarWidthChange, onViewChange, onClearAssetSelection };
}

describe("buildTree", () => {
  it("orders roots and children alphabetically without losing their kinds", () => {
    const tree = buildTree([...entries].reverse());

    expect(tree.map((node) => node.entry.name)).toEqual(["Games"]);
    expect(tree[0].children[0].entry.kind).toBe("work");
    expect(tree[0].children[0].children[0].entry).toMatchObject({ name: "Arona", kind: "tag" });
  });

  it("reports whether disconnected entries were omitted", () => {
    const tree = buildTree([...entries, { id: "lost", kind: "tag", name: "Lost", parentId: "missing", iconKey: null, colorKey: null }]);

    expect(tree.hasOrphans).toBe(true);
  });
});

describe("ClassificationSidebar", () => {
  it("prefetches a folder row only after a mouse pointer rests on it", () => {
    const plan = vi.fn<FolderPrefetchPlan>(() => null);
    renderSidebar(gateway(), {}, ({ children }) => <FolderPrefetchContext.Provider value={{ current: plan }}>{children}</FolderPrefetchContext.Provider>);
    const row = screen.getByRole("treeitem", { name: "Blue Archive" });
    vi.useFakeTimers();
    try {
      fireEvent.pointerEnter(row, { pointerType: "touch" });
      vi.advanceTimersByTime(1000);
      expect(plan).not.toHaveBeenCalled();
      fireEvent.pointerEnter(row, { pointerType: "mouse" });
      vi.advanceTimersByTime(FOLDER_PREFETCH_DWELL_MS - 1);
      expect(plan).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(plan).toHaveBeenCalledExactlyOnceWith({ kind: "classification", classificationId: "work" });
    } finally { resetFolderPrefetch(); vi.useRealTimers(); }
  });

  it("keeps series folders as ordinary rows without virtual character rows", () => {
    renderSidebar(gateway(), {
      characters: [
        { ...fixtureTarget("z", "Zulu"), seriesClassificationId: "work", folderOrder: 1 },
        { ...fixtureTarget("a", "Alpha"), seriesClassificationId: "work", folderOrder: 2 },
      ],
      expandedIds: ["root", "work"],
    });
    expect(screen.getByRole("treeitem", { name: "Blue Archive" })).toBeVisible();
    expect(screen.queryByRole("treeitem", { name: "Zulu" })).not.toBeInTheDocument();
    expect(screen.queryByRole("treeitem", { name: "Alpha" })).not.toBeInTheDocument();
    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Blue Archive" }));
    expect(screen.queryByRole("menuitem", { name: "캐릭터 열기" })).not.toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: /다른 시리즈로 이동/ })).not.toBeInTheDocument();
  });

  it("keeps the series folder selected for a character view", () => {
    renderSidebar(gateway(), {
      characters: [{ ...fixtureTarget("z", "Zulu"), seriesClassificationId: "work" }],
      expandedIds: ["root", "work"],
      view: { kind: "classification", classificationId: "work", characterId: "z" },
    });
    expect(screen.getByRole("treeitem", { name: "Blue Archive" })).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByRole("treeitem", { name: "Zulu" })).not.toBeInTheDocument();
  });

  describe("character group rows", () => {
    const hina = { ...fixtureTarget("hina", "히나"), seriesClassificationId: "work", linkedClassificationId: null };
    const kisaki = { ...fixtureTarget("kisaki", "키사키"), seriesClassificationId: "work", linkedClassificationId: null };
    const group = { id: "g1", seriesId: "work", name: "가방팟", revision: 1, targetIds: ["hina", "kisaki"], extrasTargetId: "g1-extras" };
    const countedGateway = () => ({ ...gateway(), characterSidebarCounts: vi.fn().mockResolvedValue({ targets: { hina: 5, kisaki: 7, "g1-extras": 3 }, groups: {} }) });
    const options = { characters: [hina, kisaki], characterGroups: [group], expandedIds: ["root", "work"] };

    it("lists groups under their series before its folders, with the card's count and no rows for characters or 기타", async () => {
      renderSidebar(countedGateway(), options);
      expect(screen.getAllByRole("treeitem").map(row => row.getAttribute("aria-label"))).toEqual(["Games", "Blue Archive", "가방팟", "Arona"]);
      expect(screen.queryByRole("treeitem", { name: "히나" })).not.toBeInTheDocument();
      expect(screen.queryByRole("treeitem", { name: "기타" })).not.toBeInTheDocument();
      const row = screen.getByRole("treeitem", { name: "가방팟" });
      expect(row).not.toHaveAttribute("aria-expanded");
      expect(row.querySelector(".classification-sidebar__tree-folder")).not.toBeNull();
      await waitFor(() => expect(row).toHaveTextContent("15"));
    });

    it("keeps several groups in the order the group cards have, not alphabetical", () => {
      renderSidebar(countedGateway(), { ...options, characterGroups: [{ ...group, id: "g2", name: "하나", targetIds: [] }, group] });
      expect(screen.getAllByRole("treeitem").map(row => row.getAttribute("aria-label"))).toEqual(["Games", "Blue Archive", "하나", "가방팟", "Arona"]);
    });

    it("keeps the group row out of folder-only actions", () => {
      renderSidebar(countedGateway(), { ...options, onEditGroup: vi.fn() });
      const row = screen.getByRole("treeitem", { name: "가방팟" });
      expect(row).not.toHaveAttribute("data-classification-id");
      fireEvent.contextMenu(row);
      expect(screen.getAllByRole("menuitem").map(item => item.textContent)).toEqual(["그룹 열기", "그룹 편집"]);
    });

    it("opens the group screen when the row is clicked", async () => {
      const user = userEvent.setup();
      const { onViewChange } = renderSidebar(countedGateway(), options);
      await user.click(screen.getByRole("treeitem", { name: "가방팟" }));
      expect(onViewChange).toHaveBeenCalledWith({ kind: "classification", classificationId: "work", characterGroupId: "g1" });
      expect(screen.getByRole("treeitem", { name: "가방팟" })).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("treeitem", { name: "Blue Archive" })).toHaveAttribute("aria-selected", "false");
    });

    it.each([
      ["the group", { characterGroupId: "g1" }],
      ["one of its characters", { characterId: "kisaki" }],
      ["the group's 기타", { characterId: "g1-extras" }],
    ])("keeps the group row selected while %s is open", (_label, extra) => {
      renderSidebar(countedGateway(), { ...options, view: { kind: "classification", classificationId: "work", ...extra } });
      expect(screen.getByRole("treeitem", { name: "가방팟" })).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("treeitem", { name: "Blue Archive" })).toHaveAttribute("aria-selected", "false");
    });

    it("keeps the series selected for a character outside every group", () => {
      const ako = { ...fixtureTarget("ako", "아코"), seriesClassificationId: "work", linkedClassificationId: null };
      renderSidebar(countedGateway(), { ...options, characters: [hina, kisaki, ako], view: { kind: "classification", classificationId: "work", characterId: "ako" } });
      expect(screen.getByRole("treeitem", { name: "Blue Archive" })).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("treeitem", { name: "가방팟" })).toHaveAttribute("aria-selected", "false");
    });

    it("reveals the series when a group is opened from outside the tree and asks the owner to edit it", async () => {
      const user = userEvent.setup();
      const onEditGroup = vi.fn();
      renderSidebar(countedGateway(), { ...options, expandedIds: [], view: { kind: "classification", classificationId: "work", characterGroupId: "g1" }, onEditGroup });
      await waitFor(() => expect(screen.getByRole("treeitem", { name: "가방팟" })).toBeVisible());
      fireEvent.contextMenu(screen.getByRole("treeitem", { name: "가방팟" }));
      await user.click(screen.getByRole("menuitem", { name: "그룹 편집" }));
      expect(onEditGroup).toHaveBeenCalledWith(group);
    });

    describe("reordering", () => {
      const second = { ...group, id: "g2", name: "하나", targetIds: [], extrasTargetId: "g2-extras" };
      const third = { ...group, id: "g3", name: "셋", targetIds: [], extrasTargetId: "g3-extras" };
      const three = { ...options, characterGroups: [group, second, third] };
      const labels = () => screen.getAllByRole("menuitem").map(item => item.textContent);

      it("offers moving a group up or down only where there is room, among its own series' groups", async () => {
        const user = userEvent.setup();
        const onReorderGroups = vi.fn();
        renderSidebar(countedGateway(), { ...three, onReorderGroups });
        fireEvent.contextMenu(screen.getByRole("treeitem", { name: "가방팟" }));
        expect(labels()).toEqual(["그룹 열기", "아래로 이동"]);
        await user.keyboard("{Escape}");
        fireEvent.contextMenu(screen.getByRole("treeitem", { name: "하나" }));
        expect(labels()).toEqual(["그룹 열기", "위로 이동", "아래로 이동"]);
        await user.click(screen.getByRole("menuitem", { name: "위로 이동" }));
        expect(onReorderGroups).toHaveBeenCalledWith("work", ["g2", "g1", "g3"]);
      });

      it("moves the focused group row with Alt+arrow keys and leaves the other arrows alone", () => {
        const onReorderGroups = vi.fn();
        renderSidebar(countedGateway(), { ...three, onReorderGroups });
        const row = screen.getByRole("treeitem", { name: "하나" });
        fireEvent.keyDown(row, { key: "ArrowDown", altKey: true });
        expect(onReorderGroups).toHaveBeenLastCalledWith("work", ["g1", "g3", "g2"]);
        fireEvent.keyDown(row, { key: "ArrowUp", altKey: true });
        expect(onReorderGroups).toHaveBeenLastCalledWith("work", ["g2", "g1", "g3"]);
        onReorderGroups.mockClear();
        fireEvent.keyDown(screen.getByRole("treeitem", { name: "셋" }), { key: "ArrowDown", altKey: true });
        fireEvent.keyDown(row, { key: "ArrowDown" });
        expect(onReorderGroups).not.toHaveBeenCalled();
      });

      it("starts a group drag from the row, but only when the owner can store an order", () => {
        const onPointerDragStart = vi.fn();
        renderSidebar(countedGateway(), { ...three, onPointerDragStart });
        fireEvent.pointerDown(screen.getByRole("treeitem", { name: "하나" }), { button: 0 });
        expect(onPointerDragStart).not.toHaveBeenCalled();
        cleanup();
        renderSidebar(countedGateway(), { ...three, onPointerDragStart, onReorderGroups: vi.fn() });
        fireEvent.pointerDown(screen.getByRole("treeitem", { name: "하나" }), { button: 0 });
        expect(onPointerDragStart).toHaveBeenCalledWith({ kind: "character-group", groupId: "g2", seriesId: "work" }, expect.anything());
        // A folder row still drags as a folder.
        fireEvent.pointerDown(screen.getByRole("treeitem", { name: "Arona" }), { button: 0 });
        expect(onPointerDragStart).toHaveBeenLastCalledWith({ kind: "classification", entryId: "tag" }, expect.anything());
      });

      it("marks the drop place on the group row only for a group drop target, as folder rows do", () => {
        renderSidebar(countedGateway(), { ...three, dragTarget: { kind: "character-group", entryId: "g2", position: "after", valid: true } });
        const row = screen.getByRole("treeitem", { name: "하나" });
        expect(row).toHaveAttribute("data-drop-state", "valid");
        expect(row).toHaveAttribute("data-drop-position", "after");
        expect(row).toHaveAttribute("data-series-id", "work");
        expect(screen.getByRole("treeitem", { name: "가방팟" })).not.toHaveAttribute("data-drop-state");
      });
    });

    it("leaves out a group whose series is not in the tree", () => {
      renderSidebar(countedGateway(), { ...options, characterGroups: [{ ...group, seriesId: "elsewhere" }] });
      expect(screen.queryByRole("treeitem", { name: "가방팟" })).not.toBeInTheDocument();
    });
  });

  it("keeps the Originals root visible but protects its storage-only identity", async () => {
    const originals = [...entries, { id: "lakomics-originals", kind: "root" as const, name: "오리지널", parentId: null, iconKey: "sparkles", colorKey: null }];
    renderSidebar(gateway(), { entries: originals });
    const row = screen.getByRole("treeitem", { name: "오리지널" });
    expect(row.querySelector("[data-icon-key='sparkles']")).toBeInTheDocument();
    fireEvent.contextMenu(row, { clientX: 20, clientY: 20 });
    const labels = screen.getAllByRole("menuitem").map(item => item.textContent);
    expect(labels).toContain("하위 폴더 만들기");
    expect(labels).toContain("아이콘 및 색상");
    expect(labels).not.toContain("이름 바꾸기");
    expect(labels).not.toContain("폴더 이동");
    expect(labels).not.toContain("삭제");
  });

  it("pins nested folders and opens their ancestors after collapsing the tree", async () => {
    const user = userEvent.setup();
    const { onExpandedIdsChange, onViewChange } = renderSidebar();
    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }));
    await user.click(screen.getByRole("menuitem", { name: "고정" }));
    const pins = screen.getByRole("navigation", { name: "고정 폴더" });
    // Tree view commands live in the heading's ⋯ menu; only ＋ stays on the heading.
    expect(screen.queryByRole("button", { name: "모든 폴더 접기" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "폴더 보기 옵션" }));
    await user.click(await screen.findByRole("menuitem", { name: "모든 폴더 접기" }));
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith([]);
    await user.click(within(pins).getByRole("button", { name: "Arona" }));
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith(["root", "work"]);
    expect(onViewChange).toHaveBeenLastCalledWith({ kind: "classification", classificationId: "tag" });
    fireEvent.contextMenu(within(pins).getByRole("button", { name: "Arona" }));
    await user.click(screen.getByRole("menuitem", { name: "고정 해제" }));
    expect(screen.queryByRole("navigation", { name: "고정 폴더" })).not.toBeInTheDocument();
  });

  it("shows the visible branch ancestry while scrolling and clears it at the top", () => {
    renderSidebar();
    const sidebar = screen.getByRole("complementary", { name: "분류" });
    vi.spyOn(sidebar, "getBoundingClientRect").mockReturnValue({ top: 0 } as DOMRect);
    for (const [name, top] of [["Games", -70], ["Blue Archive", -35], ["Arona", 28]] as const) {
      vi.spyOn(screen.getByRole("treeitem", { name }), "getBoundingClientRect").mockReturnValue({ top, bottom: top + 30, height: 30 } as DOMRect);
    }
    fireEvent.scroll(sidebar, { target: { scrollTop: 100 } });
    const path = screen.getByRole("navigation", { name: "스크롤 위치 경로" });
    expect(within(path).getAllByRole("button").map((item) => item.textContent)).toEqual(["Games", "Blue Archive"]);
    fireEvent.scroll(sidebar, { target: { scrollTop: 0 } });
    expect(screen.queryByRole("navigation", { name: "스크롤 위치 경로" })).not.toBeInTheDocument();
  });

  it("offers a single quiet row to create the first album", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    renderSidebar(fixtureGateway, { albums: [], embedded: true, view: { kind: "albums" } });

    expect(screen.getByRole("tree", { name: "앨범" })).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "폴더 탐색" })).not.toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "고정 폴더" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "새 앨범" }));
    await user.type(screen.getByRole("textbox", { name: "폴더 이름" }), "표지");
    await user.keyboard("{Enter}");

    expect(fixtureGateway.createAlbum).toHaveBeenCalledWith({ name: "표지", parentId: null });
  });

  it("hides delete and ignores Delete for the designated album even after renaming", () => {
    const fixtureGateway = gateway();
    renderSidebar(fixtureGateway, {albums: [{id: "likes", name: "Renamed likes", parentId: null, iconKey: null, colorKey: null, isLikesAlbum: true}], view: {kind: "albums"}});
    const row = screen.getByRole("treeitem", {name: "Renamed likes"});
    fireEvent.contextMenu(row);
    expect(screen.queryByRole("menuitem", {name: "삭제"})).not.toBeInTheDocument();
    fireEvent.keyDown(row, {key: "Escape"});
    row.focus();
    fireEvent.keyDown(row, {key: "Delete"});
    expect(screen.queryByRole("dialog", {name: "앨범 삭제"})).not.toBeInTheDocument();
    expect(fixtureGateway.deleteAlbum).not.toHaveBeenCalled();
  });

  it("shows a nested album section and selects an album", async () => {
    const user = userEvent.setup();
    const onViewChange = vi.fn();
    const fixtureGateway = gateway();
    render(
      <LibraryProvider gateway={fixtureGateway}>
        <ClassificationSidebar
          entries={entries}
          collectionType="manga"
          albums={[
            { id: "album-root", name: "표지", parentId: null, iconKey: null, colorKey: null },
            { id: "album-child", name: "게임 표지", parentId: "album-root", iconKey: null, colorKey: null },
          ]}
          view={{ kind: "albums" }}
          expandedIds={[]}
          expandedAlbumIds={["album-root"]}
          sidebarWidth={232}
          reviewCount={0}
          onViewChange={onViewChange}
          onExpandedIdsChange={vi.fn()}
          onExpandedAlbumIdsChange={vi.fn()}
          onSidebarWidthChange={vi.fn()}
          onChanged={vi.fn()}
          onAlbumsChanged={vi.fn()}
        />
      </LibraryProvider>,
    );

    expect(screen.getByRole("button", { name: "앨범 접기" })).toHaveTextContent(/^앨범$/);
    await user.click(screen.getByRole("button", { name: "앨범 접기" }));
    expect(screen.queryByRole("treeitem", { name: "표지" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "앨범 펼치기" }));
    await user.click(screen.getByRole("treeitem", { name: "게임 표지" }));
    expect(onViewChange).toHaveBeenCalledWith({ kind: "album", albumId: "album-child" });
    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "표지" }));
    await user.click(screen.getByRole("menuitem", { name: "하위 앨범 만들기" }));
    await user.type(screen.getByRole("textbox", { name: "폴더 이름" }), "캐릭터");
    await user.keyboard("{Enter}");
    expect(fixtureGateway.createAlbum).toHaveBeenCalledWith({ name: "캐릭터", parentId: "album-root" });
  });
  beforeEach(() => {
  });

  afterEach(() => { vi.useRealTimers(); cleanup(); });

  it("changes all-assets and quick views without fake classification IDs", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar();

    const quickViews = screen.getByRole("navigation", { name: "빠른 보기" });
    expect(within(quickViews).getAllByRole("button").map((button) => button.textContent)).toEqual([
      "전체",
      "정리함",
      "작가",
      "망가",
      "컬렉션",
    ]);

    await user.click(within(quickViews).getByRole("button", { name: "정리함" }));
    await user.click(screen.getByRole("button", { name: "작가" }));
    await user.click(screen.getByRole("button", { name: "전체" }));

    expect(onViewChange).toHaveBeenNthCalledWith(1, { kind: "unsorted" });
    expect(onViewChange).toHaveBeenNthCalledWith(2, { kind: "artists" });
    expect(onViewChange).toHaveBeenNthCalledWith(3, { kind: "classification", classificationId: null });
  });

  it.skip("offers 작가 as an asset index quick view next to 전체 in the embedded index", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar(gateway(), { embedded: true });
    expect(screen.queryByRole("navigation", { name: "빠른 보기" })).not.toBeInTheDocument();
    const revisit = screen.getByRole("button", { name: "작가" });
    expect(screen.getByRole("button", { name: "전체" }).nextElementSibling).toBe(revisit);
    await user.click(revisit);
    expect(onViewChange).toHaveBeenLastCalledWith({ kind: "artists" });
    expect(revisit).toHaveAttribute("aria-current", "page");
  });

  it("keeps trash and settings in the sidebar footer", () => {
    renderSidebar(gateway());

    const trash = screen.getByRole("button", { name: "휴지통" });
    const settings = screen.getByRole("button", { name: "설정" });
    expect(trash.closest(".classification-sidebar__footer")).not.toBeNull();
    expect(settings.closest(".classification-sidebar__footer")).not.toBeNull();
  });

  it("keeps compact selection surfaces inside full interaction rows", () => {
    renderSidebar();

    const storage = screen.getByRole("button", { name: "전체" });
    expect(storage).toHaveAttribute("aria-current", "page");
    expect(storage.querySelector(":scope > .classification-sidebar__quick-view-surface")).not.toBeNull();

    const games = screen.getByRole("treeitem", { name: "Games" });
    expect(games).toHaveAttribute("aria-expanded", "true");
    expect(games.querySelector(":scope > .classification-sidebar__tree-toggle")).not.toBeNull();
    expect(games.querySelector(":scope > .classification-sidebar__tree-surface")).not.toBeNull();
    expect(games.querySelector(".classification-sidebar__tree-toggle-mark")).toHaveAttribute("data-state", "expanded");
  });

  it("marks only tree items that have a following sibling", () => {
    const siblingEntries = [
      ...entries,
      { id: "root-2", kind: "root", name: "Images", parentId: null, iconKey: null, colorKey: null },
    ] satisfies ClassificationEntry[];
    renderSidebar(gateway(), { entries: siblingEntries });

    const gamesItem = screen.getByRole("treeitem", { name: "Games" }).closest("li");
    const imagesItem = screen.getByRole("treeitem", { name: "Images" }).closest("li");
    expect(gamesItem).toHaveAttribute("data-has-next-sibling", "true");
    expect(imagesItem).not.toHaveAttribute("data-has-next-sibling");
  });

  it("opens settings from the sidebar footer", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar();

    await user.click(screen.getByRole("button", { name: "설정" }));

    expect(onViewChange).toHaveBeenCalledWith({ kind: "settings" });
  });

  it("opens a top-level inline folder editor when the global create request increments", async () => {
    const fixtureGateway = gateway();
    function Fixture() {
      const [request, setRequest] = useState(0);
      return <>
        <button onClick={() => setRequest((current) => current + 1)}>request</button>
        <LibraryProvider gateway={fixtureGateway}>
          <ClassificationSidebar entries={entries} collectionType="manga" view={{ kind: "classification", classificationId: null }} expandedIds={["root", "work"]} sidebarWidth={232} reviewCount={0} createClassificationRequest={request} onViewChange={vi.fn()} onExpandedIdsChange={vi.fn()} onSidebarWidthChange={vi.fn()} onChanged={vi.fn()} />
        </LibraryProvider>
      </>;
    }
    render(<Fixture />);
    await userEvent.click(screen.getByRole("button", { name: "request" }));
    expect(screen.getByRole("textbox", { name: "폴더 이름" })).toHaveFocus();
  });

  it("opens trash from the shared quick-view navigation", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar();

    await user.click(screen.getByRole("button", { name: "휴지통" }));

    expect(onViewChange).toHaveBeenCalledWith({ kind: "trash" });
  });

  it("shows direct asset counts next to folder and album names", () => {
    const countedEntries = [
      { ...entries[0], assetCount: 3 },
      { ...entries[1], assetCount: 0 },
      entries[2],
    ] satisfies ClassificationEntry[];
    renderSidebar(gateway(), {
      entries: countedEntries,
      albums: [{ id: "album-root", name: "표지", parentId: null, iconKey: null, colorKey: null, assetCount: 2 }],
      view: { kind: "albums" },
    });

    expect(screen.getByRole("treeitem", { name: "표지" }).querySelector(".classification-sidebar__badge")?.textContent).toBe("2");
  });

  it("counts each folder with its descendants and formats thousands", () => {
    renderSidebar(gateway(), {
      entries: [
        { ...entries[0], assetCount: 0, totalAssetCount: 12345 },
        { ...entries[1], assetCount: 7, totalAssetCount: 12345 },
        { ...entries[2], assetCount: 0, totalAssetCount: 0 },
      ],
      expandedIds: ["root", "work"],
    });

    expect(screen.getByRole("treeitem", { name: "Games" }).querySelector(".classification-sidebar__badge")?.textContent).toBe("12,345");
    expect(screen.getByRole("treeitem", { name: "Arona" }).querySelector(".classification-sidebar__badge")).toBeNull();
  });

  it("lists pinned folders before the folder tree in the all-assets mode", async () => {
    renderSidebar(gateway(), { pinnedIds: ["tag", "work"] });
    const pins = screen.getByRole("navigation", { name: "고정 폴더" });
    const folders = screen.getByRole("region", { name: "폴더 탐색" });
    expect(pins.compareDocumentPosition(folders) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(pins).getAllByRole("button").map((chip) => chip.textContent)).toEqual(["Arona", "Blue Archive"]);
    expect(within(pins).getByRole("button", { name: "Arona" })).toHaveAttribute("title", "Games › Blue Archive › Arona");
  });

  it("reveals a folder opened from outside the tree by expanding its collapsed ancestors", () => {
    const onExpandedIdsChange = vi.fn();
    const props = { entries, collectionType: "manga" as const, expandedIds: [] as string[], sidebarWidth: 232, reviewCount: 0,
      onViewChange: vi.fn(), onExpandedIdsChange, onSidebarWidthChange: vi.fn(), onChanged: vi.fn() };
    const { rerender } = render(<LibraryProvider gateway={gateway()}><ClassificationSidebar {...props} view={{ kind: "classification", classificationId: null }} /></LibraryProvider>);
    expect(onExpandedIdsChange).not.toHaveBeenCalled();
    rerender(<LibraryProvider gateway={gateway()}><ClassificationSidebar {...props} view={{ kind: "classification", classificationId: "tag" }} /></LibraryProvider>);
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith(["root", "work"]);
  });

  it("exposes the trash count in the footer quick view", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar(gateway(), { trashCount: 4 });

    await user.click(screen.getByRole("button", { name: "휴지통 4개" }));

    expect(onViewChange).toHaveBeenCalledWith({ kind: "trash" });
  });

  it("expands and collapses without changing the selected view", async () => {
    const user = userEvent.setup();
    const { onExpandedIdsChange, onViewChange } = renderSidebar();

    await user.click(screen.getByRole("button", { name: "Games 접기" }));
    expect(onExpandedIdsChange).toHaveBeenCalledWith([]);
    expect(onViewChange).not.toHaveBeenCalled();
    expect(screen.queryByRole("treeitem", { name: /Blue Archive/ })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Games 펼치기" }));
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith(["root"]);
  });

  it("opens a classification row with exactly its path expanded", async () => {
    const user = userEvent.setup();
    const { onExpandedIdsChange, onViewChange } = renderSidebar();

    await user.click(screen.getByRole("treeitem", { name: /Blue Archive/ }));

    expect(onViewChange).toHaveBeenCalledWith({ kind: "classification", classificationId: "work" });
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith(["root", "work"]);
  });

  it("counts top-level folders and renders custom icon and connector colors", () => {
    const styledEntries = [
      { ...entries[0], iconKey: "photo", colorKey: "pink" },
      entries[1],
      entries[2],
      { id: "root-2", kind: "root", name: "Images", parentId: null, iconKey: null, colorKey: null },
    ] satisfies ClassificationEntry[];
    renderSidebar(gateway(), { entries: styledEntries });

    expect(screen.getByRole("button", { name: "폴더 접기" })).toHaveTextContent(/^폴더$/);
    const games = screen.getByRole("treeitem", { name: "Games" });
    expect(games.querySelector("[data-icon-key='photo']")).toHaveStyle({ color: "#df6fa7" });
    expect(games.querySelector(".classification-sidebar__tree-label")).not.toHaveAttribute("style");
    const group = games.closest("li")?.querySelector(":scope > .classification-sidebar__reveal > [role='group']") as HTMLElement;
    expect(group.style.getPropertyValue("--classification-branch-color")).toBe("#df6fa7");
    expect(screen.getByRole("treeitem", { name: "Blue Archive" }).querySelector("[data-icon-key='book']")).toBeInTheDocument();
    const defaultGroup = screen.getByRole("treeitem", { name: "Blue Archive" }).closest("li")?.querySelector(":scope > .classification-sidebar__reveal > [role='group']") as HTMLElement;
    expect(defaultGroup.style.getPropertyValue("--classification-branch-color")).toBe("var(--color-sidebar-connector)");
  });

  it("opens the row context menu from both keyboard menu shortcuts", async () => {
    const user = userEvent.setup();
    renderSidebar();
    const row = screen.getByRole("treeitem", { name: "Games" });
    row.focus();

    fireEvent.keyDown(row, { key: "F10", shiftKey: true });
    expect(screen.getByRole("menuitem", { name: "아이콘 및 색상" })).toBeVisible();
    await user.keyboard("{Escape}");

    fireEvent.keyDown(row, { key: "ContextMenu" });
    expect(screen.getByRole("menuitem", { name: "아이콘 및 색상" })).toBeVisible();
  });

  it("updates appearance from the folder context menu", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    const { onChanged } = renderSidebar(fixtureGateway);

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "아이콘 및 색상" }));
    await user.click(screen.getByRole("radio", { name: "사진" }));
    await user.click(screen.getByRole("radio", { name: "분홍" }));
    await user.click(screen.getByRole("button", { name: "저장" }));

    await waitFor(() => expect(fixtureGateway.updateClassificationAppearance).toHaveBeenCalledWith("tag", "photo", "pink"));
    expect(onChanged).toHaveBeenCalledOnce();
  });

  it("creates top-level and child folders inline from context menus", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    renderSidebar(fixtureGateway);

    fireEvent.contextMenu(screen.getByRole("tree", { name: "폴더" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "새 폴더" }));
    await user.type(screen.getByRole("textbox", { name: "폴더 이름" }), "Comics{Enter}");
    await waitFor(() => expect(fixtureGateway.createClassification).toHaveBeenCalledWith({ kind: "root", name: "Comics", parentId: null }));

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Games" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "하위 폴더 만들기" }));
    await user.type(screen.getByRole("textbox", { name: "폴더 이름" }), "Characters{Enter}");
    await waitFor(() => expect(fixtureGateway.createClassification).toHaveBeenLastCalledWith({ kind: "tag", name: "Characters", parentId: "root" }));
  });

  it("saves an inline folder rename with Enter", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    renderSidebar(fixtureGateway);

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Blue Archive" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "이름 바꾸기" }));
    const input = screen.getByRole("textbox", { name: "폴더 이름" });
    await user.clear(input);
    await user.type(input, "Archive{Enter}");

    await waitFor(() => expect(fixtureGateway.renameClassification).toHaveBeenCalledWith("work", "Archive"));
  });

  it("keeps the inline editor open when a folder name is blank or creation fails", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    vi.mocked(fixtureGateway.createClassification).mockRejectedValue(new Error("같은 위치에 같은 이름의 폴더가 있습니다."));
    renderSidebar(fixtureGateway);

    await user.click(screen.getByRole("button", { name: "새 폴더" }));
    const input = screen.getByRole("textbox", { name: "폴더 이름" });
    await user.type(input, "   {Enter}");
    expect(screen.getByText("폴더 이름을 입력해 주세요.")).toBeVisible();
    expect(fixtureGateway.createClassification).not.toHaveBeenCalled();

    await user.clear(input);
    await user.type(input, "Games{Enter}");
    expect(await screen.findByText("같은 위치에 같은 이름의 폴더가 있습니다.")).toBeVisible();
    expect(input).toBeInTheDocument();
  });

  it("uses right-click-only folder actions in the approved order", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    renderSidebar(fixtureGateway);
    const row = screen.getByRole("treeitem", { name: /Blue Archive/ });

    expect(screen.queryByRole("button", { name: /추가 작업/ })).not.toBeInTheDocument();
    fireEvent.contextMenu(row, { clientX: 20, clientY: 20 });
    expect(screen.getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["고정", "하위 폴더 만들기", "이름 바꾸기", "아이콘 및 색상", "폴더 이동", "삭제 — 하위 폴더 있음"]);
    await user.click(screen.getByRole("menuitem", { name: "이름 바꾸기" }));
    const rename = screen.getByRole("textbox", { name: "폴더 이름" });
    await user.clear(rename);
    await user.type(rename, "Archive{Escape}");
    expect(fixtureGateway.renameClassification).not.toHaveBeenCalled();

    fireEvent.contextMenu(row, { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "폴더 이동" }));
    expect(screen.getByRole("dialog", { name: "폴더 이동" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "취소" }));

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "삭제" }));
    await user.click(screen.getByRole("button", { name: "삭제" }));
    await waitFor(() => expect(fixtureGateway.deleteClassification).toHaveBeenCalledWith("tag"));
  });

  it("routes folder shortcuts through the same create, rename, and delete flows", async () => {
    const user = userEvent.setup();
    renderSidebar();
    const games = screen.getByRole("treeitem", { name: "Games" });

    fireEvent.keyDown(games, { key: "N", ctrlKey: true, shiftKey: true });
    expect(screen.getByRole("textbox", { name: "폴더 이름" })).toHaveFocus();
    await user.keyboard("{Escape}");

    await user.click(games);
    fireEvent.keyDown(games, { key: "n", altKey: true });
    expect(screen.getByRole("textbox", { name: "폴더 이름" })).toHaveFocus();
    await user.keyboard("{Escape}");

    fireEvent.keyDown(games, { key: "F2" });
    expect(screen.getByRole("textbox", { name: "폴더 이름" })).toHaveValue("Games");
    await user.keyboard("{Escape}");

    fireEvent.keyDown(games, { key: "Delete" });
    expect(screen.getByRole("status")).toHaveTextContent("하위 폴더가 있어 삭제할 수 없습니다.");
    expect(screen.queryByRole("dialog", { name: "폴더 삭제" })).not.toBeInTheDocument();
  });

  it("disables deletion for folders with children and explains why", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    renderSidebar(fixtureGateway);

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Games" }), { clientX: 20, clientY: 20 });

    const deleteItem = screen.getByRole("menuitem", { name: "삭제 — 하위 폴더 있음" });
    expect(deleteItem).toHaveAttribute("data-disabled");
    await user.click(deleteItem);
    expect(fixtureGateway.deleteClassification).not.toHaveBeenCalled();
  });

  it("explains asset promotion before deleting a child folder", async () => {
    const user = userEvent.setup();
    renderSidebar();

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "삭제" }));

    expect(screen.getByText("이 폴더의 자산은 Blue Archive 폴더로 이동합니다.")).toBeVisible();
  });

  it("explains that deleting a root preserves assets and removes its folder link", async () => {
    const user = userEvent.setup();
    const rootEntries = [...entries, { id: "empty", kind: "root", name: "Unused", parentId: null, iconKey: null, colorKey: null }] satisfies ClassificationEntry[];
    renderSidebar(gateway(), { entries: rootEntries });

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Unused" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "삭제" }));

    expect(screen.getByText("자산은 보존되고 이 폴더 연결만 제거됩니다.")).toBeVisible();
  });

  it("selects the parent when the deleted child was the current view", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    const { onChanged, onExpandedIdsChange, onViewChange } = renderSidebar(fixtureGateway, {
      expandedIds: ["root", "work", "tag"],
      view: { kind: "classification", classificationId: "tag" },
    });

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "삭제" }));
    await user.click(screen.getByRole("button", { name: "삭제" }));

    await waitFor(() => expect(fixtureGateway.deleteClassification).toHaveBeenCalledWith("tag"));
    expect(onExpandedIdsChange).toHaveBeenCalledWith(["root", "work"]);
    expect(onViewChange).toHaveBeenCalledWith({ kind: "classification", classificationId: "work" });
    expect(onChanged).toHaveBeenCalledOnce();
  });

  it("selects all assets after deleting an empty root", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    const rootEntries = [...entries, { id: "empty", kind: "root", name: "Unused", parentId: null, iconKey: null, colorKey: null }] satisfies ClassificationEntry[];
    const { onViewChange } = renderSidebar(fixtureGateway, { entries: rootEntries, view: { kind: "classification", classificationId: "empty" } });

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Unused" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "삭제" }));
    await user.click(screen.getByRole("button", { name: "삭제" }));

    await waitFor(() => expect(fixtureGateway.deleteClassification).toHaveBeenCalledWith("empty"));
    expect(onViewChange).toHaveBeenCalledWith({ kind: "classification", classificationId: null });
  });

  it("keeps the current view when deleting an unrelated folder", async () => {
    const user = userEvent.setup();
    const { libraryGateway, onViewChange } = renderSidebar(gateway(), {
      view: { kind: "classification", classificationId: "work" },
      entries: [
        ...entries,
        { id: "sibling", kind: "root", name: "Unused", parentId: null, iconKey: null, colorKey: null },
      ],
    });

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Unused" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "삭제" }));
    await user.click(screen.getByRole("button", { name: "삭제" }));

    await waitFor(() => expect(libraryGateway.deleteClassification).toHaveBeenCalledWith("sibling"));
    expect(onViewChange).not.toHaveBeenCalled();
  });

  it("omits the moving folder and its descendants from move targets", async () => {
    const user = userEvent.setup();
    const nestedEntries = [
      ...entries,
      { id: "child", kind: "tag", name: "School Uniform", parentId: "tag", iconKey: null, colorKey: null },
    ] satisfies ClassificationEntry[];
    renderSidebar(gateway(), { entries: nestedEntries, expandedIds: ["root", "work", "tag"] });

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "폴더 이동" }));

    const options = screen.getAllByRole("option").map((option) => option.textContent);
    expect(options).toContain("Games");
    expect(options).toContain("Blue Archive");
    expect(options).not.toContain("Arona");
    expect(options).not.toContain("School Uniform");
  });

  it("offers other folders when moving a root folder", async () => {
    const user = userEvent.setup();
    const rootEntries = [...entries, { id: "root-2", kind: "root", name: "Images", parentId: null, iconKey: null, colorKey: null }] satisfies ClassificationEntry[];
    renderSidebar(gateway(), { entries: rootEntries });
    expect(screen.getByRole("treeitem", { name: "Blue Archive" }).querySelector("[data-icon-key='book']")).toBeInTheDocument();

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Games" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "폴더 이동" }));

    expect(screen.getAllByRole("option").map((option) => option.textContent)).toContain("Images");
  });

  it("offers the top level when moving a tag folder", async () => {
    const user = userEvent.setup();
    renderSidebar();

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "폴더 이동" }));

    expect(screen.getAllByRole("option").map((option) => option.textContent)).toContain("최상위");
  });

  it("offers only root folders when moving a work folder", async () => {
    const user = userEvent.setup();
    const rootEntries = [...entries, { id: "root-2", kind: "root", name: "Images", parentId: null, iconKey: null, colorKey: null }] satisfies ClassificationEntry[];
    renderSidebar(gateway(), { entries: rootEntries });

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Blue Archive" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "폴더 이동" }));

    expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual(["Games", "Images"]);
  });

  it("expands the destination after moving from the dialog", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    const rootEntries = [...entries, { id: "root-2", kind: "root", name: "Images", parentId: null, iconKey: null, colorKey: null }] satisfies ClassificationEntry[];
    const { onExpandedIdsChange } = renderSidebar(fixtureGateway, { entries: rootEntries, expandedIds: ["root", "work"] });

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "폴더 이동" }));
    await user.selectOptions(screen.getByRole("combobox", { name: "상위 폴더" }), "root-2");
    await user.click(screen.getByRole("button", { name: "이동" }));

    await waitFor(() => expect(fixtureGateway.moveClassification).toHaveBeenCalledWith("tag", "root-2"));
    expect(onExpandedIdsChange).toHaveBeenCalledWith(["root", "work", "root-2"]);
  });

  it("keeps delete confirmation open and shows the reason when deletion fails", async () => {
    const user = userEvent.setup();
    const fixtureGateway = gateway();
    vi.mocked(fixtureGateway.deleteClassification).mockRejectedValue(new Error("하위 폴더나 자산이 있어 삭제할 수 없습니다."));
    renderSidebar(fixtureGateway);

    fireEvent.contextMenu(screen.getByRole("treeitem", { name: "Arona" }), { clientX: 20, clientY: 20 });
    await user.click(screen.getByRole("menuitem", { name: "삭제" }));
    await user.click(screen.getByRole("button", { name: "삭제" }));

    expect(await screen.findByText("하위 폴더나 자산이 있어 삭제할 수 없습니다.")).toBeVisible();
    expect(screen.getByRole("dialog", { name: "폴더 삭제" })).toBeInTheDocument();
  });

  it("honors controlled expanded IDs", () => {
    renderSidebar(gateway(), { expandedIds: [] });

    expect(screen.queryByRole("treeitem", { name: /Blue Archive/ })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Games 펼치기" })).toBeInTheDocument();
  });

  it("uses one roving tab stop for visible rows and moves it vertically", () => {
    renderSidebar();
    const games = screen.getByRole("treeitem", { name: "Games" });
    const blueArchive = screen.getByRole("treeitem", { name: "Blue Archive" });
    const arona = screen.getByRole("treeitem", { name: "Arona" });

    expect([games, blueArchive, arona].map((row) => row.tabIndex)).toEqual([0, -1, -1]);
    games.focus();
    fireEvent.keyDown(games, { key: "ArrowDown" });
    expect(blueArchive).toHaveFocus();
    fireEvent.keyDown(blueArchive, { key: "End" });
    expect(arona).toHaveFocus();
    fireEvent.keyDown(arona, { key: "Home" });
    expect(games).toHaveFocus();
    fireEvent.keyDown(games, { key: "ArrowUp" });
    expect(games).toHaveFocus();
  });

  it.skip("exposes one tab stop per tree and keeps arrows scoped", () => {
    renderSidebar(gateway(), {
      albums: [{ id: "album-root", name: "표지", parentId: null, iconKey: null, colorKey: null }],
      view: { kind: "albums" },
    });
    const games = screen.getByRole("treeitem", { name: "Games" });
    const blueArchive = screen.getByRole("treeitem", { name: "Blue Archive" });
    const album = screen.getByRole("treeitem", { name: "표지" });

    expect([games, blueArchive, album].map((row) => row.tabIndex)).toEqual([0, -1, 0]);

    games.focus();
    fireEvent.keyDown(games, { key: "ArrowDown" });
    expect(blueArchive).toHaveFocus();
    fireEvent.keyDown(blueArchive, { key: "ArrowDown" });
    expect(screen.getByRole("treeitem", { name: "Arona" })).toHaveFocus();

    album.focus();
    fireEvent.keyDown(album, { key: "ArrowDown" });
    expect(album).toHaveFocus();
    fireEvent.keyDown(album, { key: "ArrowUp" });
    expect(album).toHaveFocus();
  });

  it("uses Left and Right for visible hierarchy without selecting rows", () => {
    const { onExpandedIdsChange, onViewChange } = renderSidebar(gateway(), { expandedIds: [] });
    const games = screen.getByRole("treeitem", { name: "Games" });

    games.focus();
    fireEvent.keyDown(games, { key: "ArrowRight" });
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith(["root"]);
    fireEvent.keyDown(games, { key: "ArrowRight" });
    expect(screen.getByRole("treeitem", { name: "Blue Archive" })).toHaveFocus();
    fireEvent.keyDown(screen.getByRole("treeitem", { name: "Blue Archive" }), { key: "ArrowLeft" });
    expect(games).toHaveFocus();
    fireEvent.keyDown(games, { key: "ArrowLeft" });
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith([]);
    expect(onViewChange).not.toHaveBeenCalled();
  });

  it("recovers focus to the nearest visible ancestor after a controlled collapse", () => {
    const fixtureGateway = gateway();
    const onViewChange = vi.fn();
    const onExpandedIdsChange = vi.fn();
    const onSidebarWidthChange = vi.fn();
    const onChanged = vi.fn();
    const sidebar = (expandedIds: string[]) => (
      <LibraryProvider gateway={fixtureGateway}>
        <ClassificationSidebar
          entries={entries}
          collectionType="manga"
          view={{ kind: "classification", classificationId: null }}
          expandedIds={expandedIds}
          sidebarWidth={232}
          reviewCount={0}
          onViewChange={onViewChange}
          onExpandedIdsChange={onExpandedIdsChange}
          onSidebarWidthChange={onSidebarWidthChange}
          onChanged={onChanged}
        />
      </LibraryProvider>
    );
    const { rerender } = render(sidebar(["root", "work"]));
    const arona = screen.getByRole("treeitem", { name: "Arona" });

    arona.focus();
    rerender(sidebar([]));

    const games = screen.getByRole("treeitem", { name: "Games" });
    expect(games).toHaveFocus();
    expect(games.tabIndex).toBe(0);
    expect(onViewChange).not.toHaveBeenCalled();
  });

  it("keeps expand-button keyboard events out of tree-row navigation", async () => {
    const user = userEvent.setup();
    const { onExpandedIdsChange, onViewChange } = renderSidebar();
    const expand = screen.getByRole("button", { name: "Games 접기" });

    expand.focus();
    fireEvent.keyDown(expand, { key: "ArrowDown" });
    expect(expand).toHaveFocus();
    expect(onViewChange).not.toHaveBeenCalled();
    expect(onExpandedIdsChange).not.toHaveBeenCalled();

    await user.keyboard("{Enter}");
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith([]);
    await user.keyboard(" ");
    expect(onExpandedIdsChange).toHaveBeenLastCalledWith(["root"]);
    expect(onViewChange).not.toHaveBeenCalled();
  });

  it("emits integer sidebar widths clamped to 176 and 320", () => {
    const { onSidebarWidthChange } = renderSidebar(gateway(), { sidebarWidth: 232 });
    const handle = screen.getByRole("separator", { name: "사이드바 너비 조절" });
    Object.defineProperties(handle, {
      setPointerCapture: { configurable: true, value: vi.fn() },
      releasePointerCapture: { configurable: true, value: vi.fn() },
    });
    vi.spyOn(handle, "setPointerCapture");
    vi.spyOn(handle, "releasePointerCapture");

    fireEvent.pointerDown(handle, { pointerId: 1, clientX: 100 });
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: -100.4 });
    fireEvent.pointerMove(handle, { pointerId: 1, clientX: 400.4 });
    fireEvent.pointerUp(handle, { pointerId: 1 });

    expect(onSidebarWidthChange).toHaveBeenNthCalledWith(1, 176);
    expect(onSidebarWidthChange).toHaveBeenNthCalledWith(2, 320);
    expect(handle.setPointerCapture).toHaveBeenCalledWith(1);
    expect(handle.releasePointerCapture).toHaveBeenCalledWith(1);
  });

  it("makes the sidebar heading a window drag region", () => {
    renderSidebar();

    expect(document.querySelector(".classification-sidebar__heading")).toHaveAttribute("data-tauri-drag-region");
  });

  it("opens the stable review queue entry and exposes its count", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar(gateway(), { reviewCount: 12 });

    const button = screen.getByRole("button", { name: "유사 이미지 검토 12개" });
    await user.click(button);
    expect(onViewChange).toHaveBeenCalledWith({ kind: "similarity_review" });
  });

  it("places Similarity Review with management actions and clears selection only from empty sidebar space", async () => {
    const user = userEvent.setup();
    const { onClearAssetSelection } = renderSidebar(gateway(), { reviewCount: 12 });
    const sidebar = screen.getByRole("complementary", { name: "분류" });
    const footer = sidebar.querySelector(".classification-sidebar__footer") as HTMLElement;

    expect(within(footer).getAllByRole("button").map((button) => button.textContent)).toEqual(["유사 이미지 검토12", "휴지통", "설정"]);
    await user.click(screen.getByRole("button", { name: "전체" }));
    expect(onClearAssetSelection).not.toHaveBeenCalled();

    fireEvent.click(sidebar);
    expect(onClearAssetSelection).toHaveBeenCalledOnce();

    Object.defineProperties(sidebar, {
      clientWidth: { configurable: true, value: 200 },
      offsetWidth: { configurable: true, value: 208 },
    });
    vi.spyOn(sidebar, "getBoundingClientRect").mockReturnValue({ left: 0, right: 208, top: 0, bottom: 600, width: 208, height: 600, x: 0, y: 0, toJSON: () => ({}) });
    fireEvent.click(sidebar, { clientX: 204 });
    expect(onClearAssetSelection).toHaveBeenCalledOnce();
  });

  it("opens the manga quick view", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar();

    await user.click(screen.getByRole("button", { name: "망가" }));

    expect(onViewChange).toHaveBeenCalledWith({ kind: "manga" });
  });

  it("opens the collections quick view", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar(undefined, { collectionType: "movie" });

    await user.click(screen.getByRole("button", { name: "컬렉션" }));

    expect(onViewChange).toHaveBeenCalledWith({ kind: "collections", typeFilter: "movie", showcase: false });
  });
});

describe("tree motion", () => {
  afterEach(cleanup);

  it.each(["folders", "albums"])("retains disclosed %s rows through collapse and rapid reopen without exposing closed rows", kind => {
    renderSidebar(gateway(), { expandedIds: [], ...(kind === "albums" ? { view: { kind: "albums" }, albums: entries.map(({ id, name, parentId, iconKey, colorKey }) => ({ id, name, parentId, iconKey, colorKey })) } : {}) });
    expect(screen.queryByRole("treeitem", { name: "Blue Archive", hidden: true })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Games 펼치기" }));
    const child = screen.getByRole("treeitem", { name: "Blue Archive" });
    const reveal = child.closest(".classification-sidebar__reveal")!;
    expect(reveal).toHaveAttribute("data-open", "true");
    fireEvent.click(screen.getByRole("button", { name: "Games 접기" }));
    expect(screen.queryByRole("treeitem", { name: "Blue Archive" })).toBeNull();
    expect(child).toBeInTheDocument();
    expect(reveal).toHaveAttribute("inert");
    fireEvent.click(screen.getByRole("button", { name: "Games 펼치기" }));
    expect(screen.getByRole("treeitem", { name: "Blue Archive" })).toBe(child);
    expect(reveal).not.toHaveAttribute("inert");
  });

  it.each(["folders", "albums"])("retains the %s section during fold and restores the same tree", kind => {
    const albums = kind === "albums";
    renderSidebar(gateway(), { view: albums ? { kind: "albums" } : { kind: "classification", classificationId: null } });
    const label = albums ? "앨범" : "폴더";
    const tree = screen.getByRole("tree", { name: label });
    fireEvent.click(screen.getByRole("button", { name: `${label} 접기` }));
    expect(screen.queryByRole("tree", { name: label })).toBeNull();
    expect(tree).toBeInTheDocument();
    expect(tree.parentElement).toHaveAttribute("data-open", "false");
    expect(tree.parentElement).toHaveAttribute("inert");
    fireEvent.click(screen.getByRole("button", { name: `${label} 펼치기` }));
    expect(screen.getByRole("tree", { name: label })).toBe(tree);
  });
});

it("keeps counts quiet but available for the selected, hovered or focused row", async () => {
  renderSidebar(gateway(), { embedded: true, entries: entries.map(entry => ({ ...entry, assetCount: 23 })), view: { kind: "classification", classificationId: "work" } });
  const selected = screen.getByRole("treeitem", { name: "Blue Archive" });
  const other = screen.getByRole("treeitem", { name: "Games" });
  expect(selected).toHaveAttribute("aria-selected", "true");
  expect(selected.querySelector(".classification-sidebar__hover-count")).toHaveTextContent("23");
  expect(other.querySelector(".classification-sidebar__hover-count")).toHaveTextContent("23");
  expect(screen.getByRole("button", { name: "새 폴더" }).closest(".classification-sidebar__folder-section")).not.toBeNull();
  const menu = screen.getByRole("button", { name: "폴더 보기 옵션" });
  expect(menu).toHaveClass("classification-sidebar__heading-menu");
  menu.focus();
  await userEvent.keyboard("{Enter}");
  expect(screen.getByRole("menuitem", { name: "모든 폴더 접기" })).toBeInTheDocument();
});


describe("folder navigation accordion", () => {
  afterEach(cleanup);
  const branches: ClassificationEntry[] = [
    { id: "a", parentId: null, kind: "root", name: "A", iconKey: null, colorKey: null },
    { id: "a1", parentId: "a", kind: "tag", name: "A1", iconKey: null, colorKey: null },
    { id: "a2", parentId: "a1", kind: "tag", name: "A2", iconKey: null, colorKey: null },
    { id: "b", parentId: null, kind: "root", name: "B", iconKey: null, colorKey: null },
    { id: "b1", parentId: "b", kind: "tag", name: "B1", iconKey: null, colorKey: null },
  ];

  it.each(["classification", "album"] as const)("folds sibling subtrees in the %s tree, with Ctrl and * escape hatches", kind => {
    renderSidebar(gateway(), kind === "album" ? {
      albums: branches, expandedAlbumIds: ["a", "a1"], view: { kind: "albums" },
    } : { entries: branches, expandedIds: ["a", "a1"] });
    fireEvent.click(screen.getByRole("button", { name: "B 펼치기" }));
    expect(screen.getByRole("treeitem", { name: "A" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("treeitem", { name: "A2" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "A 펼치기" }), { ctrlKey: true });
    expect(screen.getByRole("treeitem", { name: "B" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("treeitem", { name: "A1" })).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(screen.getByRole("button", { name: "A 접기" }));
    fireEvent.keyDown(screen.getByRole("treeitem", { name: "A" }), { key: "*" });
    expect(screen.getByRole("treeitem", { name: "A" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("treeitem", { name: "B" })).toHaveAttribute("aria-expanded", "true");
    fireEvent.keyDown(screen.getByRole("treeitem", { name: "A1" }), { key: "Enter" });
    expect(screen.getByRole("treeitem", { name: "A1" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("treeitem", { name: "B" })).toHaveAttribute("aria-expanded", "false");
  });

  it("marks the nearest visible ancestor when the current folder is folded away and leaves the tree alone for 전체", () => {
    renderSidebar(gateway(), { entries: branches, expandedIds: ["a", "a1"], view: { kind: "classification", classificationId: "a2" } });
    fireEvent.click(screen.getByRole("button", { name: "A1 접기" }));
    expect(screen.getByRole("treeitem", { name: "A1" })).toHaveAttribute("data-holds-current", "true");
    expect(screen.getByRole("treeitem", { name: "A1" })).toHaveAttribute("aria-selected", "false");
    fireEvent.click(screen.getByRole("button", { name: "A 접기" }));
    expect(screen.getByRole("treeitem", { name: "A" })).toHaveAttribute("data-holds-current", "true");
    fireEvent.click(screen.getByRole("button", { name: "전체" }));
    expect(screen.getByRole("treeitem", { name: "A" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("treeitem", { name: "A" })).not.toHaveAttribute("data-holds-current");
  });

  it("defers folds above a clicked row when scrolling cannot keep it under the pointer", () => {
    renderSidebar(gateway(), { entries: branches, expandedIds: ["a", "a1"] });
    const sidebar = screen.getByRole("complementary", { name: "분류" });
    const a = screen.getByRole("treeitem", { name: "A" });
    const b = screen.getByRole("treeitem", { name: "B" });
    const bounds = (top: number, height: number) => ({ top, bottom: top + height, height, left: 0, right: 200, width: 200, x: 0, y: top, toJSON: () => ({}) });
    vi.spyOn(b, "getBoundingClientRect").mockReturnValue(bounds(100, 30));
    vi.spyOn(a.closest("li")!.querySelector(":scope > .classification-sidebar__reveal")!, "getBoundingClientRect").mockReturnValue(bounds(30, 60));
    fireEvent.click(screen.getByRole("button", { name: "B 펼치기" }), { detail: 1 });
    expect(a).toHaveAttribute("aria-expanded", "true");
    expect(b).toHaveAttribute("aria-expanded", "true");
    fireEvent.pointerLeave(sidebar);
    expect(a).toHaveAttribute("aria-expanded", "false");
    expect(b).toHaveAttribute("aria-expanded", "true");
  });

  it.each([true, false])("follows a pin's final path and scrolls only when needed (already visible: %s)", visible => {
    vi.mocked(window.matchMedia).mockReturnValue({ matches: true } as MediaQueryList);
    renderSidebar(gateway(), { entries: branches, expandedIds: ["a", "a1"], pinnedIds: ["b1"] });
    const sidebar = screen.getByRole("complementary", { name: "분류" });
    Object.defineProperties(sidebar, {
      clientHeight: { configurable: true, value: 100 },
      scrollHeight: { configurable: true, value: 600 },
    });
    sidebar.scrollTop = 30;
    const original = HTMLElement.prototype.getBoundingClientRect;
    let measuredFinalPath = false;
    const geometry = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      if (this.getAttribute("role") === "treeitem" && this.getAttribute("aria-label") === "B1") {
        measuredFinalPath ||= sidebar.dataset.measuring === "true"
          && screen.getByRole("treeitem", { name: "A" }).getAttribute("aria-expanded") === "false"
          && screen.getByRole("treeitem", { name: "B" }).getAttribute("aria-expanded") === "true";
        const top = visible ? 40 : 400;
        return { top, bottom: top + 30, height: 30, left: 0, right: 200, width: 200, x: 0, y: top, toJSON: () => ({}) };
      }
      return original.call(this);
    });
    fireEvent.click(within(screen.getByRole("navigation", { name: "고정 폴더" })).getByRole("button", { name: "B1" }));
    expect(measuredFinalPath).toBe(true);
    expect(screen.getByRole("treeitem", { name: "B1" })).toHaveAttribute("aria-selected", "true");
    if (visible) expect(sidebar.scrollTop).toBe(30);
    else expect(sidebar.scrollTop).toBeGreaterThan(30);
    geometry.mockRestore();
  });
});
