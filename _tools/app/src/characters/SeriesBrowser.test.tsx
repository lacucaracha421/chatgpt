vi.mock("./RegistrationScope", async importOriginal => ({ ...(await importOriginal<typeof import("./RegistrationScope")>()), registrationPreview: vi.fn().mockResolvedValue({ imageCount: 0, otherSeries: false }) }));
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { cloneElement } from "react";
import * as tauriCore from "@tauri-apps/api/core";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { SeriesBrowser } from "./SeriesBrowser";
import { CHARACTER_ASSIGN_RECENT_KEY } from "./CharacterAssignPicker";
import { draftReferenceRegions, type ReferenceRegion, type CharacterTarget } from "./api";
import { createCharacterFixture, fixtureAssets, fixtureClassifications } from "./characterFixtures";
import { LibraryProvider } from "../library/LibraryContext";
import type { AssetSort, LibraryGateway } from "../library/types";
import { type CharacterGroup, type CharacterHubApi, type SeriesFolder } from "./hubApi";
import { ChromeSettingsDock, WorkspaceChromeProvider } from "../layout/WorkspaceChrome";
import { confirmSourceFor, shadowItem } from "./confirmTestKit";
import { suggestionApi } from "./suggestions/client";
vi.mock("./suggestions/client", async importOriginal => {
  const actual = await importOriginal<typeof import("./suggestions/client")>();
  return { ...actual, suggestionApi: { ...actual.suggestionApi, list: async () => [], ignored: async () => [] } };
});

vi.mock("@tauri-apps/api/core", { spy: true });

async function openReferencePicker(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole("button", { name: "캐릭터 편집" }));
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  await user.click(within(panel).getByRole("button", { name: "레퍼런스 추가" }));
}

/** Ctrl+click selects; a plain click only focuses (DESIGN §6, the plain-folder behaviour). */
async function selectTile(name: string) { fireEvent.click(await screen.findByRole("option", { name }), { ctrlKey: true }); }

beforeEach(() => { Object.defineProperties(HTMLElement.prototype, { clientWidth: { configurable:true,get:()=>850 },clientHeight:{configurable:true,get:()=>650} }); });
afterEach(() => { cleanup(); localStorage.removeItem(CHARACTER_ASSIGN_RECENT_KEY); vi.mocked(tauriCore.invoke).mockReset(); vi.restoreAllMocks(); });

it("shows a failed order save as a message with a retry, without publishing a shared refresh", async () => {
  const { changed } = await mount();
  vi.mocked(tauriCore.invoke).mockRejectedValue(new Error("순서 저장 실패"));
  fireEvent.contextMenu(await screen.findByRole("button", { name: "키사키 열기" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "앞으로" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("순서를 바꾸지 못했습니다");
  expect(screen.getByRole("button", { name: "다시 시도" })).toBeVisible();
  expect(changed).not.toHaveBeenCalled();
});

it("blocks a missing original before reference inspection while allowing an available addition", async () => {
  const { api, browse } = await mount("hina");
  const save = vi.spyOn(api, "saveSettings");
  browse.mockResolvedValue({ items: fixtureAssets.slice(5), nextCursor: null, totalCount: 13,
    unavailableReferenceIds: [fixtureAssets[5].id] });
  const user = userEvent.setup();
  await openReferencePicker(user);
  const missing = await screen.findByRole("option", { name: "이미지 5.webp" });
  await user.click(missing);
  expect(missing).toHaveAttribute("aria-selected", "false");
  expect(screen.getByRole("alert")).toHaveTextContent("이미지 5.webp");
  expect(screen.getByRole("alert")).toHaveTextContent("원본 파일이 없어");
  missing.focus();
  await user.keyboard("{Enter}");
  expect(missing).toHaveAttribute("aria-selected", "false");
  await user.click(screen.getByRole("option", { name: "이미지 6.webp" }));
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "완료" }));
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  await user.click(within(panel).getByRole("button", { name: "저장" }));
  await waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({
    referenceIds: [...fixtureAssets.slice(0, 5).map(asset => asset.id), fixtureAssets[6].id],
  }), true));
});

async function mount(targetId?: string, pendingOnly = false, groups: CharacterGroup[] = [], groupId?: string, withChrome = false, legacy?: { sort?: AssetSort; onSortChange?: (sort: AssetSort) => void; targetOverrides?: Partial<CharacterTarget>; seriesAutoClassify?: boolean; excludedCount?: number; targetEnabled?: boolean; folders?: SeriesFolder[];  privacyMode?: boolean; sourceUrl?: string; candidates?: number; shadowItems?: string[]; gateway?: Partial<LibraryGateway>; inspect?: (seriesId: string, targetId: string | null, assetIds: string[], regions?: Record<string, unknown>) => Promise<unknown[]> }) {
  const api=createCharacterFixture(), sourceTargets=await api.targets();
  const targets = sourceTargets.map(target => target.id === (targetId ?? "hina") ? {
    ...target,
    ...(legacy?.targetEnabled === undefined ? {} : { enabled: legacy.targetEnabled, ready: legacy.targetEnabled && target.ready }),
    ...legacy?.targetOverrides,
  } : target);
  if (legacy?.inspect) api.inspectReferenceRegions = vi.fn(legacy.inspect) as unknown as typeof api.inspectReferenceRegions;
  if (pendingOnly) { api.reviewPending = vi.fn(async () => true); vi.spyOn(api, "review"); }
  const browse=vi.fn().mockResolvedValue({ items:fixtureAssets.slice(5).map(asset => ({ ...asset, sourceUrl: legacy?.sourceUrl ?? asset.sourceUrl })),nextCursor:null,totalCount:13 });
  const hubApi={seriesFolders:vi.fn().mockResolvedValue(legacy?.folders ?? []),browse,saveSeries:vi.fn(),series:vi.fn(),createManualCharacter:vi.fn(),completeReview:vi.fn().mockResolvedValue(1),setSeriesAssetExcluded:vi.fn(),excludedAssets:vi.fn().mockResolvedValue({items:[],nextCursor:null,totalCount:legacy?.excludedCount ?? 0}),
    referenceCandidates:vi.fn(async(targetId:string)=>{ const target=targets.find(item=>item.id===targetId)!; return {targetId,targetRevision:target.revision,referenceSetHash:`set-${targetId}`,confirmationMode:target.manualOnly?"initialize":"add_learned",minimumSelection:target.manualOnly?5:1,items:fixtureAssets.slice(5,7),suggestedAssetIds:fixtureAssets.slice(5,7).map(item=>item.id)}; }),
    confirmReferenceBatch:vi.fn(async()=>targets[0]),
    requestReferenceRefresh:vi.fn(async(targetId:string)=>({targetId,requestRevision:1,state:"pending" as const,eligibleCount:12})),
  } as CharacterHubApi;
  const confirmSource=confirmSourceFor({counts:{recognition:legacy?.candidates ?? 0},candidates:(legacy?.shadowItems ?? []).map(assetId=>shadowItem(assetId,"hina","히나"))});
  const navigate=vi.fn(),changed=vi.fn();
  const onGalleryLayoutChange=vi.fn(),onMetadataVisibleChange=vi.fn(),onPrivacyModeChange=vi.fn(),onThumbnailRowHeightChange=vi.fn();
  const gateway={listAssets:vi.fn().mockResolvedValue({items:fixtureAssets,nextCursor:null}),openLibrary:vi.fn(),...legacy?.gateway} as unknown as LibraryGateway;
  const browser=<SeriesBrowser targetId={targetId} groupId={groupId} series={{classificationId:"series",heroAssetId:null,autoClassify:legacy?.seriesAutoClassify ?? true}} targets={targets} groups={groups} classifications={[...fixtureClassifications, {id:"machines",name:"기체",kind:"tag",parentId:"series",iconKey:null,colorKey:null}]} galleryLayout="masonry" onGalleryLayoutChange={onGalleryLayoutChange} sort={legacy?.sort} onSortChange={legacy?.onSortChange} privacyMode={legacy?.privacyMode ?? false} onPrivacyModeChange={onPrivacyModeChange} metadataVisible onMetadataVisibleChange={onMetadataVisibleChange} thumbnailRowHeight={180} onThumbnailRowHeightChange={onThumbnailRowHeightChange} refreshVersion={0} onNavigate={navigate} onChanged={changed} api={api} hubApi={hubApi} confirmSource={confirmSource} />;
  const content = withChrome ? <WorkspaceChromeProvider scope="series"><div className="workspace-navigation"><aside className="workspace-index"><ChromeSettingsDock /></aside>{browser}</div></WorkspaceChromeProvider> : browser;
  const rendered = render(<LibraryProvider gateway={gateway}>{content}</LibraryProvider>);
  const navigateToCharacter = (id?: string) => rendered.rerender(<LibraryProvider gateway={gateway}>{cloneElement(browser, { targetId: id })}</LibraryProvider>);
  const navigateToGroup = (id: string) => rendered.rerender(<LibraryProvider gateway={gateway}>{cloneElement(browser, { groupId: id })}</LibraryProvider>);
  const showTargets = (next: CharacterTarget[]) => rendered.rerender(<LibraryProvider gateway={gateway}>{cloneElement(browser, { targets: next })}</LibraryProvider>);
  return {api,targets,showTargets,browse,confirmSource,navigate,changed,hubApi,onGalleryLayoutChange,onMetadataVisibleChange,onPrivacyModeChange,onThumbnailRowHeightChange,navigateToCharacter,navigateToGroup};
}

it("offers 다른 시리즈로 이동… for a character, lists nested series, and opens the character in its new series once the hub lists it", async () => {
  const { targets, showTargets, navigate, changed, browse } = await mount("hina");
  const hina = targets.find(target => target.id === "hina")!;
  const invoke = vi.mocked(tauriCore.invoke).mockImplementation((async (command: string) => {
    if (command === "character_series") return ["series", "machines"].map(classificationId => ({ classificationId, autoClassify: true, heroAssetId: null }));
    if (command === "character_series_move_preview") return { targetId: "hina", destinationId: "machines", assetCount: 4, relocationCount: 4, sharedCount: 0, groupName: null, token: "t" };
    if (command === "move_character_to_series") return { ...hina, seriesClassificationId: "machines" };
    return undefined;
  }) as typeof tauriCore.invoke);
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "캐릭터 더보기" }));
  await user.click(screen.getByRole("menuitem", { name: "다른 시리즈로 이동…" }));
  const dialog = await screen.findByRole("dialog", { name: "히나 · 다른 시리즈로 이동" });
  const select = within(dialog).getByRole("combobox", { name: "대상 시리즈" });
  await waitFor(() => expect(select).toBeEnabled());
  // The open series is excluded; the nested registered series is offered.
  expect(within(select).getAllByRole("option").map(option => option.textContent)).toEqual(["시리즈 선택", "블루 아카이브 / 기체"]);
  await user.selectOptions(select, "machines");
  await user.click(await within(dialog).findByRole("button", { name: "이동" }));
  await waitFor(() => expect(changed).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("move_character_to_series", { targetId: "hina", destinationId: "machines", token: "t" });
  expect(screen.queryByRole("dialog", { name: "히나 · 다른 시리즈로 이동" })).toBeNull();
  // Until the hub lists the character in the new series, this view stays as it is: no reload, no navigation.
  const loads = browse.mock.calls.length;
  expect(navigate).not.toHaveBeenCalled();
  showTargets(targets.map(target => target.id === "hina" ? { ...target, seriesClassificationId: "machines" } : target));
  await waitFor(() => expect(navigate).toHaveBeenCalledWith({ kind: "classification", classificationId: "machines", characterId: "hina" }));
  expect(browse.mock.calls.length).toBe(loads);
});

it("renders characters, suggestions, and folders in one shelf with the label actions nearby", async () => {
  vi.spyOn(suggestionApi, "list").mockResolvedValue([{
    tag: "new_character", imageCount: 16,
    sampleAssetIds: [], seriesId: "series", seriesName: "블루 아카이브", insideCount: 16,
  }]);
  await mount(undefined, false, [], undefined, false, { folders: [{ classificationId: "machines", thumbnailAssetId: "asset-5" }] });
  const shelf = await screen.findByRole("region", { name: "캐릭터와 일반 폴더" });
  expect(within(shelf).getByRole("button", { name: "히나 열기" })).toBeInTheDocument();
  expect(within(shelf).getByRole("button", { name: "기체 폴더 열기" })).toBeInTheDocument();
  expect(within(shelf).queryByRole("button", { name: /제안 16장/ })).toBeNull();
  await userEvent.click(screen.getByRole("button", { name: "정리하기" }));
  await userEvent.click(await screen.findByRole("menuitem", { name: "미정리 이미지 보기" }));
  expect(await screen.findByRole("button", { name: /제안 16장/ })).toBeInTheDocument();
  expect(within(shelf).getByText("제안")).toBeInTheDocument();
  expect(within(shelf).queryByRole("navigation", { name: "캐릭터·폴더 페이지" })).not.toBeInTheDocument();
  expect(screen.getByRole("radiogroup", { name: "시리즈 이미지 필터" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "제안 숨기기" })).toBeInTheDocument();
});

it("shows legacy series recovery only when legacy state exists", async () => {
  await mount(undefined, false, [], undefined, false, { seriesAutoClassify: false, excludedCount: 2 });
  expect(await screen.findByRole("button", { name: "자동 인식 켜기" })).toBeInTheDocument();
  const filters = screen.getByRole("radiogroup", { name: "시리즈 이미지 필터" });
  expect(within(filters).getByRole("radio", { name: "제외한 이미지" })).toBeInTheDocument();
});

it("selects in the existing gallery and preserves the editor draft",async()=>{
  const {api,browse,navigate}=await mount(); const saveSettings=vi.spyOn(api,"saveSettings"); const user=userEvent.setup();
  await user.click(await screen.findByRole("button",{name:"히나 편집"}));
  let panel=await screen.findByRole("dialog",{name:"히나 · 캐릭터 정보"});
  await user.click(within(panel).getByText("관리"));
  await user.type(within(panel).getByLabelText("설명"),"기준 설명");
  await user.click(within(panel).getByRole("button",{name:"레퍼런스 추가"}));
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  await waitFor(()=>expect(browse).toHaveBeenCalledWith(expect.objectContaining({seriesId:"series",referenceTargetId:"hina",targetId:"hina",all:true})));
  await user.click(screen.getByRole("button",{name:"선택 이미지 1 해제"}));
  await user.click(await screen.findByRole("option",{name:"이미지 5.webp"}));
  await user.click(screen.getByRole("button",{name:"완료"}));
  panel=await screen.findByRole("dialog",{name:"히나 · 캐릭터 정보"});
  expect(within(panel).getByLabelText("설명")).toHaveValue("기준 설명");
  await user.click(within(panel).getByRole("button",{name:"저장"}));
  await waitFor(()=>expect(saveSettings).toHaveBeenCalledWith(expect.objectContaining({description:"기준 설명",referenceIds:expect.any(Array)}),true));
  expect(navigate).not.toHaveBeenCalled();
});

it("removes only the chosen person's link from the focused image in the series inspector", async () => {
  vi.mocked(tauriCore.invoke).mockImplementation((async (command: string) =>
    command === "character_relations_for_asset" ? ["hina", "kisaki"] : []) as typeof tauriCore.invoke);
  const { api } = await mount();
  const decide = vi.spyOn(api, "decide");
  const user = userEvent.setup();
  await user.click(await screen.findByRole("option", { name: "이미지 5.webp" }));
  if (!screen.queryByRole("region", { name: "이미지 분류" })) {
    fireEvent.keyDown(screen.getByRole("option", { name: "이미지 5.webp" }), { key: "i" });
  }
  const panel = within(await screen.findByRole("region", { name: "이미지 분류" }));
  const row = await panel.findByRole("group", { name: "키사키" });
  await user.click(within(row).getByRole("button", { name: "지정 해제" }));
  await waitFor(() => expect(decide).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
    targetId: "kisaki", decision: "classification_excluded", assetIds: ["image-5"],
  })));
  await user.click(screen.getByRole("button", { name: "정보 닫기" }));
});

it("previews a correction before replacing just the current character", async () => {
  const user = userEvent.setup();
  const invoke = vi.mocked(tauriCore.invoke).mockResolvedValue(undefined);
  await mount("hina");
  await selectTile("이미지 5.webp");
  await user.click(screen.getByRole("button", { name: "오분류 수정" }));
  await user.click((await screen.findAllByRole("option", { name: /키사키/ }))[0]);
  expect(invoke.mock.calls.some(([command]) => command === "move_assets_to_characters")).toBe(false);
  await user.click(screen.getByRole("button", { name: "옮기기" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("move_assets_to_characters", {
    replace: expect.objectContaining({ targetId: "hina" }),
    targets: [expect.objectContaining({ targetId: "kisaki" })],
    assetIds: ["image-5"],
  }));
});

it("assigns multiple checked characters in one batch and clears only on success", async () => {
  const { api } = await mount();
  const user = userEvent.setup();
  const batch = vi.spyOn(api, "decideBatch").mockRejectedValueOnce(new Error("저장 실패"));
  await selectTile("이미지 5.webp");
  const selectionBar = screen.getByRole("toolbar", { name: "선택 작업" });
  await user.click(within(selectionBar).getByRole("button", { name: "캐릭터 지정" }));
  const picker = await screen.findByRole("listbox", { name: "캐릭터에 넣기" });
  fireEvent.click(within(picker).getByRole("option", { name: /히나/ }), { ctrlKey: true });
  fireEvent.click(within(picker).getByRole("option", { name: /키사키/ }), { ctrlKey: true });
  await user.click(screen.getByRole("button", { name: "2명에게 넣기" }));
  await screen.findByText("저장 실패");
  expect(within(picker).getByRole("option", { name: /히나/ })).toHaveAttribute("aria-selected", "true");
  expect(within(selectionBar).getByText("1개 선택")).toBeInTheDocument();
  batch.mockResolvedValueOnce(2);
  await user.click(screen.getByRole("button", { name: "2명에게 넣기" }));
  await waitFor(() => expect(screen.queryByRole("listbox", { name: "캐릭터에 넣기" })).not.toBeInTheDocument());
  expect(batch).toHaveBeenLastCalledWith([
    expect.objectContaining({ targetId: "hina", assetIds: ["image-5"], decision: "accepted" }),
    expect.objectContaining({ targetId: "kisaki", assetIds: ["image-5"], decision: "accepted" }),
  ]);
});

it("offers recovery when a legacy character is disabled", async () => {
  await mount("hina", false, [], undefined, false, { targetEnabled: false }); const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "캐릭터 편집" }));
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  await user.click(within(panel).getByRole("button", { name: "자동 인식 켜기" }));
  expect(within(panel).queryByRole("button", { name: "자동 인식 켜기" })).not.toBeInTheDocument();
});

it("starts historical refresh only after explicit confirmation", async () => {
  const { hubApi } = await mount("hina"); const user = userEvent.setup();
  const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
  await user.click(await screen.findByRole("button", { name: "캐릭터 더보기" }));
  const refresh = await screen.findByRole("menuitem", { name: "과거 미분류 이미지 갱신" });
  await user.click(refresh);
  expect(hubApi.requestReferenceRefresh).not.toHaveBeenCalled();
  confirm.mockReturnValue(true);
  await user.click(await screen.findByRole("button", { name: "캐릭터 더보기" }));
  await user.click(await screen.findByRole("menuitem", { name: "과거 미분류 이미지 갱신" }));
  await waitFor(() => expect(hubApi.requestReferenceRefresh).toHaveBeenCalledWith("hina", 1));
  expect(confirm).toHaveBeenLastCalledWith(expect.stringContaining("미분류 이미지 전체"));
  expect(await screen.findByText("미분류 이미지 12개 갱신을 예약했습니다. 작업 센터에서 진행 상황을 확인할 수 있습니다.")).toBeVisible();
});

// Region inspection is optional and draft-only: it never saves, and it never
// blocks the ordinary character settings flow.
function inspection(assetId: string, state: string, boxes: [number, number, number, number][] = [[10, 20, 110, 220]]) {
  return { assetId, contentHash: `hash-${assetId}`, baselineFingerprint: "baseline", width: 400, height: 600, boxes,
    selectedIndex: null, suggestedIndex: null, automaticIndex: state === "automatic" ? 0 : null, state };
}

async function openReferences(inspect?: (seriesId: string, targetId: string | null, assetIds: string[], regions?: Record<string, unknown>) => Promise<unknown[]>) {
  const user = userEvent.setup();
  const mounted = await mount(undefined, false, [], undefined, false, inspect ? { inspect } : {});
  await user.click(await screen.findByRole("button", { name: "히나 편집" }));
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  return { ...mounted, user, panel };
}

it("marks required person confirmation before opening info, shares inspection, and restores the mark when edits are discarded", async () => {
  const inspect = vi.fn(async (_series: string, _target: string | null, ids: string[], regions?: Record<string, unknown>) =>
    ids.map((id, index) => index === 0 && !regions?.[id]
      ? inspection(id, "needs_region", [[0, 0, 100, 200], [100, 0, 200, 200]]) : inspection(id, "single")));
  await mount("hina", false, [], undefined, false, { inspect });
  const user = userEvent.setup();
  const info = await screen.findByRole("button", { name: "캐릭터 편집" });
  // A neutral count on the pencil, not a red mark.
  await waitFor(() => expect(within(info).getByText("1")).toBeInTheDocument());
  expect(info.querySelector(".character-info-count")).toHaveClass("ui-badge--corner");
  expect(info).toHaveAttribute("aria-description", "필요한 인물 확인이 있습니다.");
  expect(screen.queryByRole("dialog", { name: "히나 · 캐릭터 정보" })).not.toBeInTheDocument();
  expect(inspect).toHaveBeenCalledTimes(1);
  await user.click(info);
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  await user.click(await within(panel).findByRole("button", { name: "인물 선택 1" }));
  expect(inspect).toHaveBeenCalledTimes(1);
  await user.click(within(panel).getByRole("button", { name: "인물 영역 1 선택" }));
  await waitFor(() => expect(info.querySelector(".character-info-count")).toBeNull());
  expect(inspect).toHaveBeenCalledTimes(2);
  await user.click(within(panel).getByRole("button", { name: "히나 · 캐릭터 정보 닫기" }));
  await waitFor(() => expect(within(info).getByText("1")).toBeInTheDocument());
});

it("sends only changed manual regions so unchanged settings do not require detector validation", () => {
  const original: ReferenceRegion = { contentHash: "hash", baselineFingerprint: "baseline", bounds: [0, 0, 40, 50] };
  const saved = { a: original };
  expect(draftReferenceRegions({ a: { ...original, bounds: [...original.bounds] } }, ["a"], saved)).toEqual({});
  const changed: ReferenceRegion = { ...original, bounds: [40, 0, 80, 50] };
  expect(draftReferenceRegions({ a: changed, removed: original }, ["a"], saved)).toEqual({ a: changed });
  expect(draftReferenceRegions({ a: { ...original, baselineFingerprint: "new" } }, ["a"], saved)).toHaveProperty("a");
  expect(draftReferenceRegions({ a: { ...original, contentHash: "new" } }, ["a"], saved)).toHaveProperty("a");
});

it("asks for one unresolved reference and stores the choice in the draft only", async () => {
  // A multi-person image keeps its boxes after a choice, so the region stays replaceable.
  const inspect = vi.fn(async (_seriesId: string, _targetId: string | null, assetIds: string[]) =>
    assetIds.map(id => id === "image-0"
      ? inspection(id, "needs_region", [[10, 20, 110, 220], [200, 40, 380, 520]])
      : inspection(id, "single")));
  const mounted = await mount(undefined, false, [], undefined, false, { inspect });
  const saveSettings = vi.spyOn(mounted.api, "saveSettings");
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "히나 편집" }));
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  await user.click(await within(panel).findByRole("button", { name: "인물 선택 1" }));
  await user.click(await within(panel).findByRole("button", { name: "인물 영역 2 선택" }));
  // The correction list is reached only through the optional adjustment action.
  await user.click(await within(panel).findByRole("button", { name: "인물 영역 조정" }));
  const regions = await within(panel).findByRole("region", { name: "인물 영역 목록" });
  expect(within(regions).getByRole("button", { name: "레퍼런스 1 인물 영역 변경" })).toBeInTheDocument();
  // Choosing a region changes the draft only; nothing is written until save.
  expect(saveSettings).not.toHaveBeenCalled();
  expect(mounted.changed).not.toHaveBeenCalled();
  await user.click(within(panel).getByRole("button", { name: "저장" }));
  await waitFor(() => expect(saveSettings).toHaveBeenCalledWith(expect.objectContaining({ referenceRegions: { "image-0": { contentHash: "hash-image-0", baselineFingerprint: "baseline", bounds: [200, 40, 380, 520] } } }), true));
});

const sharedFirst = (two: [number, number, number, number][]) => async (_seriesId: string, _targetId: string | null, assetIds: string[], regions?: Record<string, unknown>) =>
  assetIds.map(id => id !== "image-0" ? inspection(id, "single")
    : regions?.[id] ? { ...inspection(id, "selected", two), selectedIndex: 1, otherCharacters: ["자오"] }
    : { ...inspection(id, "needs_region", two), suggestedIndex: 0, otherCharacters: ["자오"] });

it("names a save blocked on a shared image's person before saving, and opens that chooser instead of failing", async () => {
  const two: [number, number, number, number][] = [[10, 20, 110, 220], [200, 40, 380, 520]];
  const inspect = vi.fn(sharedFirst(two));
  const { api, user, panel } = await openReferences(inspect);
  const save = vi.spyOn(api, "saveSettings");
  await within(panel).findByRole("button", { name: "인물 선택 1" });
  // Before anything is pressed: the footer says what the save waits for, in normal text, with no alert.
  const status = await within(panel).findByText("레퍼런스 1 · 인물 선택 후 저장");
  expect(status).toHaveAttribute("role", "status");
  expect(status).toHaveClass("character-foot-status--blocking");
  const registry = within(within(panel).getByRole("region", { name: "캐릭터 설정" }));
  expect(registry.queryByRole("alert")).not.toBeInTheDocument();
  // 저장 stays enabled; pressing it opens that reference's chooser and writes nothing.
  expect(within(panel).getByRole("button", { name: "저장" })).toBeEnabled();
  await user.click(within(panel).getByRole("button", { name: "저장" }));
  expect(save).not.toHaveBeenCalled();
  expect(await within(panel).findByRole("region", { name: "인물 영역 확인" })).toBeVisible();
  expect(registry.queryByRole("alert")).not.toBeInTheDocument();
  // The right person (not 자오's) is chosen: the footer line and the mark go, and the save goes through.
  await user.click(within(panel).getByRole("button", { name: "인물 영역 2 선택" }));
  await waitFor(() => expect(within(panel).queryByText(/인물 선택 후 저장/)).not.toBeInTheDocument());
  await waitFor(() => expect(within(panel).getByRole("button", { name: /레퍼런스 1 크롭 확인/ }).parentElement!.querySelector(".character-reference-tile__mark")).toBeNull());
  expect(within(panel).getByText(/사용 가능 5장/)).toBeInTheDocument();
  await user.click(within(panel).getByRole("button", { name: "저장" }));
  await waitFor(() => expect(save).toHaveBeenCalledTimes(1));
});

const pendingRun = { runId: "run-1", assetIds: ["image-3", "image-4"], at: "2026-10-13T00:00:00Z" };

async function openReinforced(ghosts: unknown[] = []) {
  const mounted = await mount("hina");
  const reinforcement = vi.fn(async () => ({ pendingRun, ghosts }));
  const acknowledge = vi.fn(async () => null);
  const undo = vi.fn(async (_targetId: string, _runId: string) => ({ ...mounted.targets.find(t => t.id === "hina")!, revision: 2, fingerprint: "after-undo",
    references: mounted.targets.find(t => t.id === "hina")!.references.slice(0, 3) }));
  Object.assign(mounted.api, { referenceReinforcement: reinforcement, acknowledgeReferenceReinforcement: acknowledge, undoReferenceReinforcement: undo });
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "캐릭터 편집" }));
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  return { ...mounted, user, panel, reinforcement, acknowledge, undo };
}

it("shows the reinforcement line, undoes it without a blank frame, and does not acknowledge an undone run", async () => {
  const { user, panel, undo, acknowledge, changed, reinforcement } = await openReinforced();
  expect(await within(panel).findByText("2장 보강됨")).toBeVisible();
  expect(reinforcement).toHaveBeenCalledWith("hina");
  const strip = within(panel).getByRole("region", { name: "레퍼런스 목록" });
  expect(strip.querySelectorAll(".character-reference-tile")).toHaveLength(5);
  await user.click(within(panel).getByRole("button", { name: "되돌리기" }));
  expect(undo).toHaveBeenCalledWith("hina", "run-1");
  // The strip lost exactly the run's tiles and the line left, with the panel still open and clean.
  await waitFor(() => expect(within(panel).queryByText(/보강됨/)).not.toBeInTheDocument());
  expect(strip.querySelectorAll(".character-reference-tile")).toHaveLength(3);
  expect(within(panel).queryByText("저장하지 않은 변경")).not.toBeInTheDocument();
  expect(changed).toHaveBeenCalled();
  await user.click(within(panel).getByRole("button", { name: "히나 · 캐릭터 정보 닫기" }));
  await waitFor(() => expect(screen.queryByRole("dialog", { name: "히나 · 캐릭터 정보" })).not.toBeInTheDocument());
  expect(acknowledge).not.toHaveBeenCalled();
});

it("adds a suggested reference to the draft with its region and writes it only with the panel's own 저장", async () => {
  const region = { contentHash: "hash-image-8", baselineFingerprint: "baseline", bounds: [5, 6, 70, 80] as [number, number, number, number] };
  const { user, panel, api } = await openReinforced([{ assetId: "image-8", hash: "hash-image-8", persons: 2, safe: false, region }]);
  const save = vi.spyOn(api, "saveSettings");
  await user.click(await within(panel).findByRole("button", { name: "추천 레퍼런스 1 추가" }));
  expect(within(panel).getByText("저장하지 않은 변경")).toBeVisible();
  expect(save).not.toHaveBeenCalled();
  await user.click(within(panel).getByRole("button", { name: "저장" }));
  await waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({
    referenceIds: ["image-0", "image-1", "image-2", "image-3", "image-4", "image-8"],
    referenceRegions: { "image-8": region },
  }), true));
});

it("keeps a manual region choice for replacement and drops it when its reference is removed", async () => {
  const inspect = vi.fn(async (_seriesId: string, _targetId: string | null, assetIds: string[]) =>
    assetIds.map(id => id === "image-0" ? inspection(id, "needs_region", [[10, 20, 110, 220], [200, 40, 380, 520]]) : inspection(id, "single")));
  const mounted = await mount(undefined, false, [], undefined, false, { inspect });
  const saveSettings = vi.spyOn(mounted.api, "saveSettings");
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "히나 편집" }));
  const panel = await screen.findByRole("dialog", { name: "히나 · 캐릭터 정보" });
  await user.click(await within(panel).findByRole("button", { name: "인물 선택 1" }));
  await user.click(await within(panel).findByRole("button", { name: "인물 영역 2 선택" }));
  await user.click(await within(panel).findByRole("button", { name: "인물 영역 조정" }));
  const regions = await within(panel).findByRole("region", { name: "인물 영역 목록" });
  expect(within(regions).getByRole("button", { name: "레퍼런스 1 인물 영역 변경" })).toBeInTheDocument();
  // Removing the reference also drops the region that belonged to it.
  await user.click(within(panel).getByRole("button", { name: "레퍼런스 1 제거" }));
  await waitFor(() => expect(within(panel).queryByRole("region", { name: "인물 영역 목록" })).not.toBeInTheDocument());
  await user.click(within(panel).getByRole("button", { name: "저장" }));
  // The removed reference's region is never saved back.
  await waitFor(() => expect(saveSettings).toHaveBeenCalled());
  expect(saveSettings).not.toHaveBeenCalledWith(expect.objectContaining({ referenceRegions: expect.objectContaining({ "image-0": expect.anything() }) }), true);
});

it("turns a character's automatic recognition off from 캐릭터 더보기 and nothing else changes", async () => {
  const { api } = await mount("hina");
  const save = vi.spyOn(api, "saveSettings");
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: "캐릭터 더보기" }));
  await user.click(await screen.findByRole("menuitemcheckbox", { name: "자동 인식 끄기" }));
  await waitFor(() => expect(save).toHaveBeenCalledWith(expect.objectContaining({ id: "hina", expectedRevision: 1, enabled: false, displayName: "히나" }), true));
  expect(screen.queryByRole("menuitem", { name: "학습 인식 설정" })).not.toBeInTheDocument();
});

it("trashes from the series in place and puts the tile back on 되돌리기", async () => {
  const trashAssets = vi.fn().mockResolvedValue(undefined), restoreAssets = vi.fn().mockResolvedValue(undefined);
  const { browse, changed } = await mount(undefined, false, [], undefined, false, { gateway: { trashAssets, restoreAssets } });
  await screen.findByRole("option", { name: "이미지 5.webp" });
  const reads = browse.mock.calls.length;
  await selectTile("이미지 6.webp");
  await userEvent.click(within(screen.getByRole("toolbar", { name: "선택 작업" })).getByRole("button", { name: "휴지통으로" }));
  await waitFor(() => expect(screen.queryByRole("option", { name: "이미지 6.webp" })).toBeNull());
  expect(trashAssets).toHaveBeenCalledWith(["image-6"]);
  await userEvent.click(screen.getByRole("button", { name: "되돌리기" }));
  await waitFor(() => expect(screen.getByRole("option", { name: "이미지 6.webp" })).toBeInTheDocument());
  expect(restoreAssets).toHaveBeenCalledWith(["image-6"]);
  expect([...document.querySelectorAll("[data-asset-id]")].map(node => node.getAttribute("data-asset-id")).slice(0, 3)).toEqual(["image-5", "image-6", "image-7"]);
  expect(browse.mock.calls.length).toBe(reads);
  expect(changed).not.toHaveBeenCalled();
});

it("offers 이 캐릭터에서 빼기 in the viewer opened from a character, but not on its references", async () => {
  const { api } = await mount("hina");
  const decide = vi.spyOn(api, "decide");
  await userEvent.dblClick(await screen.findByRole("option", { name: "이미지 5.webp" }));
  const exclude = await screen.findByRole("button", { name: "이 캐릭터에서 빼기" });
  for (const name of ["캐릭터", "앨범", "이동"]) {
    expect(screen.queryByRole("button", { name })).not.toBeInTheDocument();
  }
  expect(screen.getByRole("button", { name: "정보" })).toBeInTheDocument();
  await userEvent.click(exclude);
  await waitFor(() => expect(decide).toHaveBeenCalledWith(expect.objectContaining({ targetId: "hina", assetIds: ["image-5"], decision: "classification_excluded" })));
  cleanup();
  await mount("hina", false, [], undefined, false, { targetOverrides: { references: [{ slot: 0, assetId: "image-5", assetHash: "hash-image-5", status: "ready" }] } });
  await userEvent.dblClick(await screen.findByRole("option", { name: "이미지 5.webp" }));
  await screen.findByRole("button", { name: "정보" });
  expect(screen.queryByRole("button", { name: "이 캐릭터에서 빼기" })).toBeNull();
});
