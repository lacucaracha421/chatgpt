import { PrivacyProvider } from "../privacy/PrivacyContext";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AssetBrowser } from "../assets/AssetBrowser";
import { ChromeSettingsDock, ChromeTarget, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { LibraryProvider } from "../library/LibraryContext";
import type { AssetSummary, AssetView, LibraryGateway } from "../library/types";
import { ArtistCollage } from "./ArtistCollage";
import { ArtistHub } from "./ArtistHub";
import { ArtistIndex } from "./ArtistIndex";
import { UnknownStyleSuggestions } from "./ArtistPage";
import type { ArtistDetail, ArtistExcludedFolder, ArtistGateway, ArtistMergeSuggestion, ArtistOverview, ArtistStyleGroup, ArtistSummary, SourceFillPreview } from "./types";

afterEach(() => { vi.useRealTimers(); cleanup(); });
beforeEach(() => Object.defineProperties(HTMLElement.prototype, {
  offsetWidth: { configurable: true, get: () => 900 },
  clientWidth: { configurable: true, get: () => 840 },
  offsetHeight: { configurable: true, get: () => 600 },
  clientHeight: { configurable: true, get: () => 600 },
}));

const artist = (id: string, label: string, overrides: Partial<ArtistSummary> = {}): ArtistSummary => ({
  id, label, displayName: null, sourceName: label, keys: [id.replace(/^artist:/, "")], assetCount: 12, recentCount: 0,
  firstSavedAt: "2024-01-01T00:00:00Z", lastSavedAt: "2026-09-12T00:00:00Z", lastOpenedAt: null,
  pinned: false, hidden: false, reposter: false, main: true, coverAssetIds: ["a1", "a2"], ...overrides,
});

const overview: ArtistOverview = {
  settings: { mainMinCount: 5, recentMinCount: 2, recentDays: 30 },
  total: 4, main: 2, other: 2, twoToFour: 1, single: 1, hidden: 0, reposter: 0, styleSuggestionCount: 0, unknownNone: 7, unknownSource: 3,
  mergeSuggestions: 1, sourceFillable: 2, pinned: [artist("artist:moon", "달그림자", { pinned: true })],
};

const suggestion: ArtistMergeSuggestion = {
  keyA: "Kiri_Draws", keyB: "kiri_draws", kind: "handle", uncertain: false,
  left: artist("kiri_draws", "Kiri", { assetCount: 41 }), right: artist("Kiri_Draws", "키리 커미션OPEN", { assetCount: 14 }),
};

const fill: SourceFillPreview = {
  total: 5, fillable: 2, withoutHandle: 1, existingArtists: 1, newArtists: 1,
  sites: [{ host: "x.com", assetCount: 3, method: "auto", fillable: 2 }, { host: "arca.live", assetCount: 2, method: "manual", fillable: 0 }],
  groups: [{ handle: "kiri_draws", assetCount: 1, sampleAssetIds: ["s1"], targetId: "kiri_draws", targetLabel: "Kiri" }, { handle: "glass_owl", assetCount: 1, sampleAssetIds: ["s2"], targetId: null, targetLabel: null }],
};

const styleGroup: ArtistStyleGroup = {
  artist: artist("artist:tunoboku", "tunoboku", { assetCount: 38, coverAssetIds: ["ref-avatar"] }),
  candidates: [{ assetId: "candidate-1", score: 0.71 }, { assetId: "candidate-2", score: 0.63 }],
  referenceAssetIds: ["ref-1", "ref-2", "ref-3", "ref-4"],
};

const detail: ArtistDetail = {
  summary: artist("artist:moon", "달그림자", { displayName: "달그림자", sourceName: "Moonshade", keys: ["moonshade_art", "48213377"], assetCount: 486, pinned: true }),
  members: [{ key: "moonshade_art", name: "Moonshade", host: "x.com", assetCount: 402 }, { key: "48213377", name: "月影", host: "pixiv", assetCount: 72 }],
  assignments: [{ source: "manual", assetCount: 12, latestAt: "2026-09-20T00:00:00Z" }],
  sources: [{ host: "x.com", count: 402 }, { host: "pixiv", count: 72 }, { host: "manual", count: 12 }],
  onThisDay: { total: 7, assetIds: ["d1", "d2"], yearsAgo: 3, localDate: "2023-09-26" },
  longUnseen: { total: 58, assetIds: ["u1"], yearsAgo: null, localDate: null },
  mergeSuggestions: [],
};

function artistGateway(initialExcluded: ArtistExcludedFolder[] = []): ArtistGateway {
  let excluded = initialExcluded;
  return {
    overview: vi.fn().mockResolvedValue(overview),
    styleSuggestions: vi.fn().mockResolvedValue({ totalImages: 0, totalArtists: 0, groups: [] }),
    styleSuggestion: vi.fn().mockResolvedValue(null),
    dismissStyleSuggestion: vi.fn().mockResolvedValue(undefined),
    importStyleFeatures: vi.fn().mockResolvedValue({ imported: 0, skipped: 0 }),
    styleStatus: vi.fn().mockResolvedValue({ features: 0, model: null, suggestions: 0, computing: false }),
    list: vi.fn().mockImplementation(async (query) => ({ total: 2, artists: query.bucket === "main" ? [artist("rin", "Rin Kagura"), artist("sky", "하늘고래", { recentCount: 3 })] : [artist("seori", "서리", { main: false, assetCount: 4 })] })),
    detail: vi.fn().mockResolvedValue(detail),
    today: vi.fn().mockResolvedValue([{ artist: artist("yun", "윤슬"), kind: "anniversary", reason: "3년 전 오늘 저장", assetIds: ["t1", "t2", "t3", "t4", "t5", "t6"] }]),
    mergeSuggestions: vi.fn().mockResolvedValue([suggestion]),
    sourceFillPreview: vi.fn().mockResolvedValue(fill),
    applySourceFill: vi.fn().mockResolvedValue({ assigned: 2, createdArtists: 1 }),
    captionLabels: vi.fn().mockResolvedValue({ byKey: { moonshade_art: "달그림자" }, byAsset: {} }),
    setDisplayName: vi.fn().mockResolvedValue("artist:moon"),
    setFlags: vi.fn().mockResolvedValue("artist:moon"),
    merge: vi.fn().mockResolvedValue("artist:kiri"),
    detachMember: vi.fn().mockResolvedValue("artist:moon"),
    detachAssignments: vi.fn().mockResolvedValue("artist:moon"),
    dismissSuggestion: vi.fn().mockResolvedValue(undefined),
    assignAssets: vi.fn().mockResolvedValue("artist:new"),
    setSettings: vi.fn().mockImplementation(async (settings) => settings),
    listExcludedFolders: vi.fn().mockImplementation(async () => excluded),
    setExcludedFolders: vi.fn().mockImplementation(async (ids: string[]) => {
      excluded = ids.map((id) => ({ id, breadcrumb: id === "ai" ? "기타 › ai" : id, imageCount: 3 }));
    }),
  };
}

const asset = (index: number, creator: Partial<AssetSummary> = {}): AssetSummary => ({
  id: `asset-${index}`, title: null, originalName: `asset-${index}.png`, byteSize: 1, width: 200, height: 200,
  collectedAt: "2026-07-30T00:00:00Z", favorite: false, sourceUrl: null, sourcePublishedAt: null,
  creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null, importBatchId: null, originalModifiedAt: null,
  media: { kind: "image" }, ...creator,
});

/** A gateway whose unlisted methods resolve to empty results. */
function libraryGateway(artists: ArtistGateway, items: AssetSummary[] = []): LibraryGateway {
  const known: Record<string, unknown> = {
    artists,
    // No auto-tag service in these views; a proxy function here would look like a broken gateway.
    autoTags: undefined,
    subscribeArtistsChanged: undefined,
    listAssets: vi.fn().mockResolvedValue({ items, nextCursor: null, totalCount: items.length }),
    listAssetDateBuckets: vi.fn().mockResolvedValue([]),
    getAsset: vi.fn().mockImplementation(async (id: string) => asset(Number(id.replace(/\D/g, "")) || 0)),
    listClassifications: vi.fn().mockResolvedValue([
      { id: "other", kind: "root", name: "기타", parentId: null, iconKey: null, colorKey: null, totalAssetCount: 4 },
      { id: "ai", kind: "tag", name: "ai", parentId: "other", iconKey: null, colorKey: null, totalAssetCount: 3 },
    ]),
  };
  return new Proxy(known, { get: (target, key: string) => (key in target ? target[key] : (target[key] = vi.fn().mockResolvedValue([]))) }) as unknown as LibraryGateway;
}

function chrome(child: ReactNode) {
  return <WorkspaceChromeProvider scope="artist-test">
    <aside aria-label="인덱스"><ChromeTarget name="navigation" /><ChromeSettingsDock /></aside>
    <div data-testid="titlebar"><ChromeTarget name="header" /></div>
    {child}
  </WorkspaceChromeProvider>;
}

describe("style recommendation rows", () => {
  const renderSuggestions = (gateway = artistGateway()) => {
    const onNavigate = vi.fn();
    gateway.styleSuggestions = vi.fn().mockResolvedValue({ totalImages: 2, totalArtists: 1, groups: [styleGroup] });
    render(<LibraryProvider gateway={libraryGateway(gateway)}><UnknownStyleSuggestions privacyMode={false} onNavigate={onNavigate} /></LibraryProvider>);
    return gateway;
  };

  it("assigns only checked candidate images", async () => {
    const user = userEvent.setup();
    const gateway = renderSuggestions();
    await screen.findByRole("article", { name: "tunoboku 닮은 작가 추천" });
    await user.click(screen.getByRole("checkbox", { name: "tunoboku 0.71 이미지 지정" }));
    await user.click(screen.getByRole("button", { name: "선택한 이미지 지정 1" }));
    expect(gateway.assignAssets).toHaveBeenCalledWith(["candidate-2"], { artistId: "artist:tunoboku" });
  });

  it("confirms before marking an artist as a reposter", async () => {
    const user = userEvent.setup();
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    const gateway = renderSuggestions();
    await screen.findByRole("article", { name: "tunoboku 닮은 작가 추천" });
    await user.click(screen.getByRole("button", { name: "퍼온 계정으로 표시" }));
    expect(confirm).toHaveBeenCalledWith(expect.stringContaining("모든 추천 대상"));
    expect(gateway.setFlags).toHaveBeenCalledWith("artist:tunoboku", { reposter: true });
    confirm.mockRestore();
  });

});

describe("ArtistHub", () => {
  const renderHub = (view: Extract<AssetView, { kind: "artists" }>, gateway = artistGateway()) => {
    const onNavigate = vi.fn();
    render(<LibraryProvider gateway={libraryGateway(gateway)}>{chrome(<ArtistHub view={view} onNavigate={onNavigate} privacyMode={false} />)}</LibraryProvider>);
    return { gateway, onNavigate };
  };

  it("adds and removes an artist excluded folder from the rule settings", async () => {
    const user = userEvent.setup();
    const { gateway } = renderHub({ kind: "artists" });
    await screen.findByRole("list", { name: "주요 작가" });
    await user.click(screen.getByRole("button", { name: /^주요 작가 기준 바꾸기/ }));
    const dialog = await screen.findByRole("dialog", { name: "주요 작가 기준" });
    await user.click(within(dialog).getByRole("button", { name: "폴더 추가" }));
    await user.click(within(dialog).getByRole("option", { name: /기타 › ai/ }));
    await waitFor(() => expect(gateway.setExcludedFolders).toHaveBeenLastCalledWith(["ai"]));
    expect(within(dialog).getByText("기타 › ai")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "기타 › ai 제외 해제" }));
    await waitFor(() => expect(gateway.setExcludedFolders).toHaveBeenLastCalledWith([]));
  });

  it("merges a suggestion under the chosen name or keeps the pair apart", async () => {
    const user = userEvent.setup();
    const { gateway } = renderHub({ kind: "artists", section: "merge" });
    const card = await screen.findByRole("article", { name: "Kiri와 키리 커미션OPEN" });
    await user.click(within(card).getByRole("radio", { name: "키리 커미션OPEN" }));
    await user.click(within(card).getByRole("button", { name: "합치기" }));
    expect(gateway.merge).toHaveBeenCalledWith("kiri_draws", ["Kiri_Draws"], "키리 커미션OPEN");
    await user.click(within(card).getByRole("button", { name: "따로 두기" }));
    expect(gateway.dismissSuggestion).toHaveBeenCalledWith("Kiri_Draws", "kiri_draws");
  });

});

describe("ArtistCollage", () => {
  it("uses the 1, 2, and 3 image split rules and keeps privacy cells empty", () => {
    const { container } = render(<>
      <ArtistCollage assetIds={["a1"]} privacyMode={false} />
      <ArtistCollage assetIds={["a1", "a2"]} privacyMode={false} />
      <ArtistCollage assetIds={["a1", "a2", "a3", "a4"]} privacyMode={true} />
    </>);
    const collages = container.querySelectorAll(".artist-collage");
    expect(collages[0]).toHaveClass("artist-collage--n1");
    expect(collages[0]?.querySelectorAll(".artist-collage__cell")).toHaveLength(1);
    expect(collages[1]).toHaveClass("artist-collage--n2");
    expect(collages[1]?.querySelectorAll(".artist-collage__cell")).toHaveLength(2);
    expect(collages[2]).toHaveClass("artist-collage--n3");
    expect(collages[2]?.querySelectorAll(".artist-collage__cell")).toHaveLength(3);
    expect(collages[2]?.querySelectorAll("img")).toHaveLength(0);
  });
});

describe("artist pages in the gallery", () => {
  const renderPage = (view: AssetView, gateway: LibraryGateway) => {
    const onViewChange = vi.fn();
    render(<LibraryProvider gateway={gateway}>{chrome(<AssetBrowser galleryLayout="justified" view={view} onViewChange={onViewChange} classifications={[]} sort="newest"
      metadataVisible privacyMode={false} onPrivacyModeChange={vi.fn()} refreshVersion={0} onSortChange={vi.fn()} onMetadataVisibleChange={vi.fn()} onStatusChange={vi.fn()} />)}</LibraryProvider>);
    return onViewChange;
  };

  it("assigns selected 작가 미상 images to a new artist without touching their creator fields", async () => {
    const user = userEvent.setup();
    const artists = artistGateway();
    const gateway = libraryGateway(artists, [asset(0), asset(1)]);
    renderPage({ kind: "creator", creatorKey: "unknown:none" }, gateway);
    expect(await screen.findByRole("button", { name: "출처 없음 7" })).toHaveAttribute("aria-pressed", "true");
    // A plain click opens 정보; Ctrl-click selects.
    fireEvent.click(await screen.findByRole("option", { name: /asset-0.png/ }), { ctrlKey: true });
    fireEvent.click(screen.getByRole("option", { name: /asset-1.png/ }), { ctrlKey: true });
    await user.click(screen.getByRole("button", { name: "작가 지정" }));
    const dialog = await screen.findByRole("dialog", { name: "작가 지정 · 2장" });
    await user.type(within(dialog).getByRole("searchbox", { name: "작가 찾기" }), "하늘빛");
    await user.click(await within(dialog).findByRole("button", { name: /'하늘빛' 이름으로 새 작가 만들기/ }));
    await act(async () => { await user.click(within(dialog).getByRole("button", { name: "하늘빛에 붙이기" })); });
    expect(artists.assignAssets).toHaveBeenCalledWith(["asset-0", "asset-1"], { newName: "하늘빛" });
    expect(await screen.findByText("2장을 하늘빛에 붙였어요")).toBeInTheDocument();
    expect(gateway.updateAssetMetadata).not.toHaveBeenCalled();
  });

  it("saves the reposter flag from the artist edit panel", async () => {
    const user = userEvent.setup();
    const artists = artistGateway();
    renderPage({ kind: "creator", creatorKey: "artist:moon" }, libraryGateway(artists, [asset(0)]));
    await user.click(await screen.findByRole("button", { name: "작가 편집" }));
    const panel = screen.getByRole("complementary", { name: "작가 편집" });
    await user.click(within(panel).getByRole("checkbox", { name: "퍼온 계정 — 작가가 아님" }));
    await user.click(within(panel).getByRole("button", { name: "저장" }));
    expect(artists.setFlags).toHaveBeenCalledWith("artist:moon", { reposter: true });
  });
});

it("masks every artist index cover without image sources when privacy is enabled", async () => {
 const {container}=render(<PrivacyProvider privacyMode setPrivacyMode={vi.fn()}><LibraryProvider gateway={libraryGateway(artistGateway())}>
   <ArtistIndex view={{kind:"artists"}} onNavigate={vi.fn()}/>
 </LibraryProvider></PrivacyProvider>);
 await screen.findByRole("button",{name:"달그림자 12장"});
 await waitFor(()=>expect(container.querySelectorAll(".privacy-mask").length).toBeGreaterThan(0));
 expect(container.querySelector("img[src]")).toBeNull();
});
