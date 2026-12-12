import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { afterEach, expect, it, vi } from "vitest";
import type { LibraryGateway, SimilarityReviewSummary } from "../library/types";
import { assetUrl } from "../assets/mediaUrl";
import { AppShell } from "../layout/AppShell";
import { PrivacyProvider } from "../privacy/PrivacyContext";
import { SimilarityReviewBrowser } from "./SimilarityReviewBrowser";
import { SIMILARITY_REVIEW_CHANGED_EVENT } from "./useSimilarityReviewInbound";

vi.mock("./video/VideoSimilarityPanel", () => ({
  VideoSimilarityPanel: ({ modeTabs }: { modeTabs?: ReactNode }) => <section aria-label="영상 검토 테스트">{modeTabs}</section>,
}));

afterEach(cleanup);

it("distinguishes a failed list from an empty queue and retries only the read after a saved decision", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews)
    .mockRejectedValueOnce(new Error("failed read"))
    .mockResolvedValueOnce(reviewPage([review("first")], 1))
    .mockRejectedValueOnce(new Error("failed refresh"))
    .mockResolvedValueOnce(reviewPage([], 0));
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);
  await screen.findByRole("alert");
  expect(screen.queryByText("검토할 유사 이미지 없음")).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
  await userEvent.click(await screen.findByRole("button", { name: "둘 다 보관" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("선택은 저장");
  expect(screen.queryByRole("button", { name: "둘 다 보관" })).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
  expect(await screen.findByText("검토할 유사 이미지 없음")).toBeInTheDocument();
  expect(gateway.decideSimilarityReview).toHaveBeenCalledTimes(1);
});

it("does not publish a late image decision result after switching to video", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([review("review-1")], 1));
  let complete!: () => void;
  vi.mocked(gateway.decideSimilarityReview).mockImplementation(() => new Promise((resolve) => { complete = resolve; }));
  const onCountChange = vi.fn();
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={onCountChange} onClose={vi.fn()} />);
  fireEvent.click(await screen.findByRole("button", { name: "둘 다 보관" }));
  fireEvent.click(screen.getByRole("tab", { name: "영상" }));
  await act(async () => complete());
  expect(gateway.listSimilarityReviews).toHaveBeenCalledOnce();
  expect(onCountChange).toHaveBeenCalledOnce();
  expect(screen.getByRole("region", { name: "영상 검토 테스트" })).toBeInTheDocument();
});

it("keeps keyboard focus on the Graphite media selector across panel changes", async () => {
  const user = userEvent.setup();
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([], 0));
  render(<AppShell graphite sidebar={null} content={
    <SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />
  } />);

  screen.getByRole("radio", { name: "이미지", checked: true }).focus();
  await user.keyboard("{ArrowRight}");
  expect(screen.getByRole("radio", { name: "영상", checked: true })).toHaveFocus();
  await user.keyboard("{ArrowLeft}");
  expect(screen.getByRole("radio", { name: "이미지", checked: true })).toHaveFocus();
});

it("shows both public assets and advances after a successful decision", async () => {
  const gateway = reviewGateway();
  const next = review("review-2");
  next.candidate.asset.width = 3840;
  next.clues = {account: null, posted: null, resolution: "b", bytes: null};
  next.reason = "resolution";
  next.recommendedAssetId = next.candidate.asset.id;
  vi.mocked(gateway.listSimilarityReviews)
    .mockResolvedValueOnce(reviewPage([review("review-1")], 2))
    .mockResolvedValueOnce(reviewPage([next], 1));
  const onCountChange = vi.fn();
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={onCountChange} onClose={vi.fn()} />);

  expect(await screen.findByRole("heading", { name: "유사 이미지 검토" })).toBeInTheDocument();
  expect(await screen.findByRole("img", { name: "기존 이미지" })).toHaveAttribute("src", assetUrl("existing-review-1"));
  expect(await screen.findByRole("img", { name: "새 이미지" })).toHaveAttribute("src", assetUrl("candidate-review-1"));
  expect(screen.getAllByText("1,920 × 1,080")).toHaveLength(2);

  await userEvent.click(screen.getByRole("button", { name: "둘 다 보관" }));
  expect(gateway.decideSimilarityReview).toHaveBeenCalledWith({ reviewId: "review-1", decision: "keep_both" });
  await waitFor(() => expect(document.querySelector('[data-staged]')).toBeTruthy());
  const images = document.querySelectorAll('[data-staged] img');
  await act(async () => { fireEvent.load(images[0]); });
  expect(screen.getByRole("img", {name: "새 이미지"})).toHaveAttribute("src", assetUrl("candidate-review-1"));
  expect(screen.queryByText("해상도가 더 큰 새 이미지를 권장합니다.")).not.toBeInTheDocument();
  await act(async () => { fireEvent.load(images[1]); });
  expect(screen.getByRole("img", { name: "새 이미지" })).toHaveAttribute("src", assetUrl("candidate-review-2"));
  expect(screen.getByText("해상도가 더 큰 새 이미지를 권장합니다.")).toBeInTheDocument();
  expect(screen.getByRole("button", {name: "새 이미지로 교체"})).toHaveClass("ui-button--primary");
  expect(onCountChange).toHaveBeenLastCalledWith(1);
});

it("keeps the current pair and disables decisions while a decision is pending", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([review("review-1")], 1));
  let reject!: (reason: unknown) => void;
  vi.mocked(gateway.decideSimilarityReview).mockReturnValue(new Promise((_resolve, fail) => { reject = fail; }));
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);
  await screen.findByRole("img", { name: "새 이미지" });

  await userEvent.click(screen.getByRole("button", { name: "새 이미지로 교체" }));
  expect(screen.getByRole("button", { name: "기존 이미지 유지" })).toBeDisabled();
  reject(new Error("conflict"));
  expect(await screen.findByRole("status")).toBeInTheDocument();
  expect(screen.getByRole("img", { name: "새 이미지" })).toHaveAttribute("src", assetUrl("candidate-review-1"));
});

it("reloads when a phone decision was applied underneath the screen", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews)
    .mockResolvedValueOnce(reviewPage([review("review-1")], 2))
    .mockResolvedValueOnce(reviewPage([review("review-2")], 1));
  const onCountChange = vi.fn();
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={onCountChange} onClose={vi.fn()} />);
  await screen.findByRole("img", { name: "새 이미지" });

  act(() => { window.dispatchEvent(new Event(SIMILARITY_REVIEW_CHANGED_EVENT)); });

  await waitFor(() => expect(document.querySelector('[data-staged]')).toBeTruthy());
  await act(async () => { for (const img of document.querySelectorAll('[data-staged] img')) fireEvent.load(img); });
  expect(screen.getByRole("img", { name: "새 이미지" })).toHaveAttribute("src", assetUrl("candidate-review-2"));
  expect(gateway.decideSimilarityReview).not.toHaveBeenCalled();
  expect(onCountChange).toHaveBeenLastCalledWith(1);
});

it("hides the position counter after the last review is resolved", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews)
    .mockResolvedValueOnce(reviewPage([review("review-1")], 1))
    .mockResolvedValueOnce(reviewPage([], 0));
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);
  await screen.findByRole("img", { name: "새 이미지" });

  await userEvent.click(screen.getByRole("button", { name: "기존 이미지 유지" }));

  expect(await screen.findByRole("heading", { name: "검토할 유사 이미지 없음" })).toBeInTheDocument();
  expect(screen.queryByText(/\d+ \/ \d+/)).not.toBeInTheDocument();
});

it("closes with Escape without deciding and shows an empty queue", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([], 0));
  const onClose = vi.fn();
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={onClose} />);
  expect(await screen.findByRole("heading", { name: "검토할 유사 이미지 없음" })).toBeInTheDocument();
  fireEvent.keyDown(window, { key: "Escape" });
  expect(onClose).toHaveBeenCalledOnce();
  expect(gateway.decideSimilarityReview).not.toHaveBeenCalled();
});

it("uses the shared view toolbar with window controls", async () => {
  const gateway = reviewGateway();
  const { container } = render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);
  expect(await screen.findByRole("toolbar")).toBeInTheDocument();
  expect(container.querySelector(".view-toolbar")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "창 닫기" })).toBeInTheDocument();
});

it("masks both previews with skeletons in privacy mode", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([review("review-1")], 1));
  render(<PrivacyProvider privacyMode setPrivacyMode={vi.fn()}>
    <SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />
  </PrivacyProvider>);

  expect(await screen.findByRole("table", {name: "단서 비교"})).toBeInTheDocument();
  expect(screen.queryByRole("img", { name: "기존 이미지" })).not.toBeInTheDocument();
  expect(screen.queryByRole("img", { name: "새 이미지" })).not.toBeInTheDocument();
  expect(screen.getAllByRole("status", { name: "비공개 모드" })).toHaveLength(2);
});

it("runs an explicit historical scan in resumable batches", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.getImageSimilarityScan!).mockResolvedValue(null);
  vi.mocked(gateway.startImageSimilarityScan!).mockResolvedValue({
    id: "scan-1", totalAssets: 3, skippedAssets: 1, comparedPairs: 0,
    totalPairs: 3, reviewsCreated: 0, completed: false,
  });
  vi.mocked(gateway.runImageSimilarityScanBatch!).mockResolvedValue({
    id: "scan-1", totalAssets: 3, skippedAssets: 1, comparedPairs: 3,
    totalPairs: 3, reviewsCreated: 1, completed: true,
  });
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([], 0));
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);

  await userEvent.click(await screen.findByRole("button", { name: "기존 보관함 검사" }));

  expect(gateway.startImageSimilarityScan).toHaveBeenCalledOnce();
  expect(gateway.runImageSimilarityScanBatch).toHaveBeenCalledWith("scan-1");
  expect(await screen.findByText("검사 완료 · 검토 1건 발견")).toBeInTheDocument();
});

it("uses non-destructive historical review labels and recommendations", async () => {
  const gateway = reviewGateway();
  const historical = review("review-1");
  historical.historical = true;
  historical.recommendedAssetId = historical.existing.asset.id;
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([historical], 1));
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);

  expect(await screen.findByRole("img", { name: "A" })).toBeInTheDocument();
  expect(screen.getByRole("button", {name: "A 유지 · B 휴지통"})).toHaveClass("ui-button--primary");
  expect(screen.queryByText(/권장합니다/)).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "B 유지 · A 휴지통" }));
  expect(gateway.decideSimilarityReview).toHaveBeenCalledWith({
    reviewId: "review-1", decision: "replace_existing",
  });
});

it.each([true, false])("renders Rust clues and uses a primary decision only with a recommendation (%s)", async (recommended) => {
  const gateway = reviewGateway();
  const item = review("clues");
  item.clues = {account: recommended ? "b" : null, posted: null, resolution: "b", bytes: null};
  item.reason = recommended ? "account" : null;
  item.recommendedAssetId = recommended ? item.candidate.asset.id : null;
  item.candidate.accountRole = "artist";
  item.candidate.asset.creatorHandle = "author";
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([item], 1));
  const {container} = render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);
  expect(await screen.findByRole("table", {name: "단서 비교"})).toBeInTheDocument();
  expect(screen.getByText("@author")).toBeInTheDocument();
  expect(container.querySelectorAll('.similarity-review__buttons .ui-button--primary')).toHaveLength(recommended ? 1 : 0);
  expect(container.querySelectorAll('tr[data-deciding]')).toHaveLength(recommended ? 1 : 0);
  if (recommended) {
    expect(screen.getByRole("button", {name: "새 이미지로 교체"})).toHaveAttribute("aria-description", "권장");
    expect(screen.getByText("작가 계정에 올라온 새 이미지를 권장합니다.")).toBeInTheDocument();
  }
});

it("compares the pair in one pane with mouse and keyboard without reloading the images", async () => {
  const gateway = reviewGateway();
  vi.mocked(gateway.listSimilarityReviews).mockResolvedValue(reviewPage([review("review-1")], 1));
  render(<SimilarityReviewBrowser gateway={gateway} onCountChange={vi.fn()} onClose={vi.fn()} />);
  const existing = await screen.findByRole("img", { name: "기존 이미지" });
  const candidate = screen.getByRole("img", { name: "새 이미지" });

  await userEvent.click(screen.getByRole("radio", { name: "깜빡임" }));
  const stage = screen.getByRole("region", { name: "비교 화면" });
  expect(stage.dataset.showing).toBe("A");
  const hold = screen.getByRole("button", { name: "누르는 동안 새 이미지 보기" });
  fireEvent.keyDown(hold, { key: " " });
  expect(stage.dataset.showing).toBe("B");
  fireEvent.keyUp(hold, { key: " " });
  expect(stage.dataset.showing).toBe("A");

  // Keyboard zoom on the focused stage moves both images together; Esc returns to the fit.
  fireEvent.keyDown(stage, { key: "+" });
  expect(existing.style.transform).toContain("scale(1.5)");
  expect(candidate.style.transform).toContain("scale(1.5)");
  fireEvent.keyDown(stage, { key: "Escape" });
  expect(existing.style.transform).toContain("scale(1)");

  await userEvent.click(screen.getByRole("radio", { name: "와이프" }));
  const divider = screen.getByRole("slider", { name: "와이프 위치" });
  fireEvent.keyDown(divider, { key: "End" });
  expect(divider).toHaveAttribute("aria-valuenow", "100");
  expect((candidate.parentElement as HTMLElement).style.clipPath).toBe("inset(0 0 0 100%)");

  await userEvent.click(screen.getByRole("radio", { name: "나란히" }));
  expect(screen.queryByRole("region", { name: "비교 화면" })).not.toBeInTheDocument();
  expect(screen.getByRole("img", { name: "기존 이미지" })).toBe(existing);
  expect(screen.getByRole("img", { name: "새 이미지" })).toBe(candidate);
});

function review(id: string): SimilarityReviewSummary {
  return {
    id,
    distance: 2,
    historical: false,
    recommendedAssetId: null,
    existing: reviewAsset(`existing-${id}`, `existing-${id}.png`),
    candidate: reviewAsset(`candidate-${id}`, `candidate-${id}.png`),
  };
}

function reviewAsset(id: string, originalName: string) {
  return {
    asset: {
      id, title: null, originalName, byteSize: 2_048, width: 1920, height: 1080,
      collectedAt: "2026-08-09T00:00:00Z", favorite: false, sourceUrl: "https://x.com/user/status/1",
      sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null,
      importSource: null, importBatchId: null, originalModifiedAt: null,
      media: { kind: "image" as const },
    },
    format: "PNG",
    classifications: [{ id: "tag", kind: "tag" as const, name: "아로나", parentId: "work", iconKey: null, colorKey: null }],
  };
}

function reviewPage(items: SimilarityReviewSummary[], totalCount: number) {
  return { items, totalCount, nextCursor: null };
}

function reviewGateway(): LibraryGateway {
  return {
    resetJapaneseCatalogCheckpoint: vi.fn(),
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
    openLibrary: vi.fn(), importVckCatalog: vi.fn(), getOnlineCatalogStatus: vi.fn(), getCatalogVisibilityPolicy: vi.fn().mockResolvedValue({ hiddenCategories: [], blockedTags: [] }), setCatalogCategoryHidden: vi.fn(), setCatalogTagBlocked: vi.fn(), searchCatalogGroups: vi.fn(), getCatalogGroupEditions: vi.fn(), setCatalogGroupRepresentative: vi.fn(), listCatalogReview: vi.fn(), generateCatalogReview: vi.fn(), decideCatalogReview: vi.fn(), searchOnlineCatalog: vi.fn(), suggestOnlineCatalog: vi.fn(), updateOnlineCatalog: vi.fn(), setOnlineCatalogUpdateSettings: vi.fn(), runDueOnlineCatalogUpdate: vi.fn(), getCloudCaptureSettings: vi.fn().mockResolvedValue({ enabled: false, apiBaseUrl: null, tokenConfigured: false }), setCloudCaptureSettings: vi.fn(), setCloudApiToken: vi.fn(), deleteCloudApiToken: vi.fn(), testCloudCaptureConnection: vi.fn().mockResolvedValue({ pendingCount: 0 }), runDueCloudCaptureSync: vi.fn().mockResolvedValue({ attempted: 0, acknowledged: 0, failed: 0, reviewPending: 0, added: 0, videoAdded: 0, classificationChanged: 0 }), cloudBackfillPreflight: vi.fn(), cloudBackfillSeed: vi.fn(), cloudBackfillRunCycle: vi.fn(), cloudBackfillProgress: vi.fn(), cloudBackfillRetryFailed: vi.fn(), getOnlineCatalogWorkDetail: vi.fn(), setOnlineCatalogBookmark: vi.fn(), resolveOnlineCatalogWork: vi.fn(), getRemoteReadingProgress: vi.fn(), saveRemoteReadingProgress: vi.fn(), clearRemoteMangaCache: vi.fn(), getExtensionConnection: vi.fn(), listClassifications: vi.fn(),
    listAlbums: vi.fn().mockResolvedValue([]), createAlbum: vi.fn(), renameAlbum: vi.fn(), moveAlbum: vi.fn(), updateAlbumAppearance: vi.fn(), deleteAlbum: vi.fn(),
    createClassification: vi.fn(), renameClassification: vi.fn(), moveClassification: vi.fn(), updateClassificationAppearance: vi.fn(), deleteClassification: vi.fn(),
    listAssets: vi.fn(), listAssetDateBuckets: vi.fn().mockResolvedValue([]), indexMissingSimilarityHashes: vi.fn(),
    listAssetCreators: vi.fn().mockResolvedValue([]),
    getRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    prepareRevisitColorBundle: vi.fn().mockResolvedValue(null),
    reshuffleRevisitBundle: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    reshuffleRevisitSlate: vi.fn().mockResolvedValue({ localDate: "", createdAt: "", revision: 0, bundles: [] }),
    recordAssetOpened: vi.fn().mockResolvedValue(undefined),
    recordAssetsExposed: vi.fn().mockResolvedValue(undefined),
    setRevisitPreference: vi.fn().mockResolvedValue(undefined),
    listSimilarityReviews: vi.fn(),
    decideSimilarityReview: vi.fn().mockResolvedValue(undefined),
    getImageSimilarityScan: vi.fn().mockResolvedValue(null),
    startImageSimilarityScan: vi.fn(),
    runImageSimilarityScanBatch: vi.fn(),
    getAsset: vi.fn(), updateAssetMetadata: vi.fn(), trashAssets: vi.fn(), restoreAsset: vi.fn(), restoreAssets: vi.fn(),
    listTrash: vi.fn(), emptyTrash: vi.fn(), getTrashPolicy: vi.fn(), setTrashPolicy: vi.fn(),
    ensureDailyBackup: vi.fn(), listMetadataBackups: vi.fn(), restoreMetadataBackup: vi.fn(), purgeExpiredTrash: vi.fn(),
    setAssetFavorite: vi.fn(), setAssetsFavorite: vi.fn(),
    getAssetClassifications: vi.fn(), setAssetClassification: vi.fn(), patchAssetAlbums: vi.fn(), getAssetAlbums: vi.fn().mockResolvedValue([]), ingestMedia: vi.fn(),
    listCollections: vi.fn().mockResolvedValue([]), searchMangaDex: vi.fn(), previewMangaDex: vi.fn(), applyMangaDex: vi.fn(), refreshMangaDex: vi.fn(), getMangaDexConnection: vi.fn().mockResolvedValue(null), createCollection: vi.fn(), updateCollection: vi.fn(), deleteCollection: vi.fn(), setCollectionCover: vi.fn(), setCollectionShowcase: vi.fn(), getAssetCollections: vi.fn().mockResolvedValue([]), patchAssetCollections: vi.fn(),
    preparePendingVideos: vi.fn(), retryVideoPreparation: vi.fn(), inspectBookImport: vi.fn(), importBookCollections: vi.fn(), getCollectionSourceRoot: vi.fn(), setCollectionSourceRoot: vi.fn(), importCollectionArtworks: vi.fn().mockResolvedValue(0),
  listCollectionWorkArtworks: vi.fn().mockResolvedValue([]), listCollectionCovers: vi.fn(), listCollectionVolumes: vi.fn(), syncMangaDexVolumeCovers: vi.fn(), inspectLegacyPackageMigration: vi.fn(), executeLegacyPackageMigration: vi.fn(), getKakaoCredentialStatus: vi.fn(), setKakaoApiKey: vi.fn(), deleteKakaoApiKey: vi.fn(), searchKakao: vi.fn(), applyKakao: vi.fn(), refreshKakao: vi.fn(), getBookConnection: vi.fn(), getReleaseWatchStatus: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), setReleaseWatchEnabled: vi.fn().mockResolvedValue({ enabled: false, lastCheckedAt: null }), takeUnreadReleaseChanges: vi.fn().mockResolvedValue([]), listUnreadReleaseChanges: vi.fn().mockResolvedValue([]), runDueReleaseWatch: vi.fn().mockResolvedValue({ checked: 0, changedCollections: 0, skipped: 0, stopReason: null }),
    getMangaRoot: vi.fn().mockResolvedValue(null), setMangaRoot: vi.fn().mockResolvedValue(undefined), scanManga: vi.fn().mockResolvedValue(0), listMangaSeries: vi.fn().mockResolvedValue([]),
  };
}
