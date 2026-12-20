import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState, type ComponentProps, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LibraryProvider } from "../library/LibraryContext";
import type { AssetView, ClassificationEntry, LibraryGateway } from "../library/types";
import { ClassificationSidebar } from "./ClassificationSidebar";
import { fixtureTarget } from "../characters/characterFixtures";
import { buildTree } from "./buildTree";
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

});

describe("ClassificationSidebar", () => {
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

    it("keeps the group row out of folder-only actions", () => {
      renderSidebar(countedGateway(), { ...options, onEditGroup: vi.fn() });
      const row = screen.getByRole("treeitem", { name: "가방팟" });
      expect(row).not.toHaveAttribute("data-classification-id");
      fireEvent.contextMenu(row);
      expect(screen.getAllByRole("menuitem").map(item => item.textContent)).toEqual(["그룹 열기", "그룹 편집"]);
    });

    describe("reordering", () => {
      const second = { ...group, id: "g2", name: "하나", targetIds: [], extrasTargetId: "g2-extras" };
      const third = { ...group, id: "g3", name: "셋", targetIds: [], extrasTargetId: "g3-extras" };
      const three = { ...options, characterGroups: [group, second, third] };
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

  beforeEach(() => {
  });

  afterEach(() => { vi.useRealTimers(); cleanup(); });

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

  it("opens trash from the shared quick-view navigation", async () => {
    const user = userEvent.setup();
    const { onViewChange } = renderSidebar();

    await user.click(screen.getByRole("button", { name: "휴지통" }));

    expect(onViewChange).toHaveBeenCalledWith({ kind: "trash" });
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

});
