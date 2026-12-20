import { within } from "@testing-library/react";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { LibraryProvider } from "../library/LibraryContext";
import type { LibraryGateway } from "../library/types";
import { CharacterGroups } from "./CharacterGroups";
import { CharacterConversion } from "./CharacterConversion";
import { CharacterFolderContent } from "./CharacterFolderContent";
import { FolderRegistrationContext } from "./FolderRegistrationContext";
import { fixtureClassifications, fixtureTarget } from "./characterFixtures";
vi.mock("@tauri-apps/api/core",()=>({invoke:vi.fn(),isTauri:()=>false,convertFileSrc:vi.fn()}));
afterEach(()=>{cleanup();vi.resetAllMocks();});
it("creates a display group and keeps its characters accessible",async()=>{
  const groups:any[]=[];
  vi.mocked(invoke).mockImplementation(async(command,args:any)=>{
    if(command==="character_groups")return [...groups];
    if(command==="save_character_group")groups.push({id:"g",name:args.request.name,revision:1,targetIds:args.request.targetIds});
  });
  const card=(members:ReturnType<typeof fixtureTarget>[])=><div>{members.map(target=><span key={target.id}>{target.displayName} 카드</span>)}</div>;
  // 그룹 만들기 lives in the owner's series overflow, which bumps groupCreateRequest.
  const view=render(<CharacterGroups seriesId="series" members={[fixtureTarget()]}>{card}</CharacterGroups>);
  const user=userEvent.setup();
  view.rerender(<CharacterGroups seriesId="series" members={[fixtureTarget()]} groupCreateRequest={1}>{card}</CharacterGroups>);
  await user.type(screen.getByRole("textbox",{name:"그룹 이름"}),"학생회");
  // Without a member the group is a 기타-only group; with one it is an ordinary save.
  expect(screen.getByRole("button", { name: "기타만 있는 그룹 만들기" })).toBeEnabled();
  expect(screen.queryByRole("button", { name: "저장" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("checkbox",{name:"히나"}));
  await user.click(screen.getByRole("button",{name:"저장"}));
  expect(await screen.findByRole("button",{name:"학생회 그룹 열기"})).toBeInTheDocument();
  expect(screen.queryByText("히나 카드")).not.toBeInTheDocument();
  expect(invoke).toHaveBeenCalledWith("save_character_group",{request:expect.objectContaining({seriesId:"series",targetIds:["hina"],name:"학생회"})});
  cleanup();
  render(<CharacterGroups seriesId="series" members={[fixtureTarget()]} groups={[{id:"g",name:"학생회",revision:1,targetIds:["hina"]}]} activeGroupId="g">{members=><div>{members.map(target=><span key={target.id}>{target.displayName} 카드</span>)}</div>}</CharacterGroups>);
  expect(screen.getByText("히나 카드")).toBeInTheDocument();
});

it("dissolves an active group after its last member is unchecked and returns to the series", async () => {
  const onOpenGroup = vi.fn(), onGroupsChanged = vi.fn();
  vi.mocked(invoke).mockResolvedValue(undefined);
  const props = { seriesId: "series", members: [fixtureTarget()], groups: [{ id: "g", name: "학생회", revision: 2, targetIds: ["hina"] }], activeGroupId: "g", onOpenGroup, onGroupsChanged };
  const { rerender } = render(<CharacterGroups {...props}>{() => null}</CharacterGroups>);
  const user = userEvent.setup();
  // The titlebar 그룹 더보기 › 그룹 편집 item sends an edit request.
  rerender(<CharacterGroups {...props} groupEditRequest={1}>{() => null}</CharacterGroups>);
  await user.click(screen.getByRole("checkbox", { name: "히나" }));
  await user.click(screen.getByRole("button", { name: "빈 그룹 해제" }));
  await waitFor(() => expect(onOpenGroup).toHaveBeenCalledWith(null));
  expect(onGroupsChanged).toHaveBeenCalledOnce();
  expect(invoke).toHaveBeenCalledWith("save_character_group", { request: { id: "g", seriesId: "series", expectedRevision: 2, name: "학생회", targetIds: [], delete: false } });
});

it("keeps Originals as storage-only without series or character registration tools",()=>{
  const classifications=[
    {id:"originals",name:"오리지널",kind:"root" as const,parentId:null,iconKey:"sparkles",colorKey:null},
    {id:"oc",name:"내 캐릭터",kind:"tag" as const,parentId:"originals",iconKey:null,colorKey:null},
  ];
  const hub={targets:[],series:[],groups:[],error:null,refresh:vi.fn(),revision:0} as any;
  render(<CharacterFolderContent view={{kind:"classification",classificationId:"oc"}} hub={hub} classifications={classifications} galleryLayout="masonry" onGalleryLayoutChange={()=>{}} privacyMode={false} onPrivacyModeChange={()=>{}} metadataVisible onMetadataVisibleChange={()=>{}} thumbnailRowHeight={180} onThumbnailRowHeightChange={()=>{}} refreshVersion={0} onNavigate={()=>{}} onAssetsChanged={()=>{}}>
    <FolderRegistrationContext.Consumer>{tools=><span>{tools ? "분류 도구 있음" : "오리지널 보관"}</span>}</FolderRegistrationContext.Consumer>
  </CharacterFolderContent>);
  expect(screen.getByText("오리지널 보관")).toBeInTheDocument();
});

it("keeps child-folder conversion and registration reachable from one menu",async()=>{
  const gateway={listAssets:vi.fn().mockResolvedValue({items:[],nextCursor:null})} as unknown as LibraryGateway;
  vi.mocked(invoke).mockImplementation(async command => command === "character_folder_asset_snapshot" ? {count:5,fingerprint:"snapshot"} : undefined);
  const refresh=vi.fn();
  const hub={targets:[],series:[],groups:[],error:null,refresh,revision:0} as any;
  render(<LibraryProvider gateway={gateway}><CharacterFolderContent view={{kind:"classification",classificationId:"child"}} hub={hub} classifications={fixtureClassifications} galleryLayout="masonry" onGalleryLayoutChange={()=>{}} privacyMode={false} onPrivacyModeChange={()=>{}} metadataVisible onMetadataVisibleChange={()=>{}} thumbnailRowHeight={180} onThumbnailRowHeightChange={()=>{}} refreshVersion={0} onNavigate={()=>{}} onAssetsChanged={()=>{}}>
    <FolderRegistrationContext.Consumer>{tools=><div>{tools}</div>}</FolderRegistrationContext.Consumer>
  </CharacterFolderContent></LibraryProvider>);
  const user=userEvent.setup();
  expect(screen.queryByRole("button",{name:"시리즈로 등록"})).not.toBeInTheDocument();
  expect(screen.queryByRole("button",{name:"캐릭터로 만들기"})).not.toBeInTheDocument();
  await user.click(screen.getByRole("button",{name:"폴더 더보기"}));
  await user.click(screen.getByRole("menuitem",{name:"캐릭터로 만들기"}));
  expect(await screen.findByRole("dialog",{name:"한 캐릭터 폴더 정리"})).toBeVisible();
  await user.click(screen.getByRole("button",{name:"취소"}));
  await user.click(screen.getByRole("button",{name:"폴더 더보기"}));
  await user.click(screen.getByRole("menuitem",{name:"시리즈로 등록"}));
  await waitFor(()=>expect(invoke).toHaveBeenCalledWith("save_character_series",{request:{classificationId:"child",heroAssetId:null,autoClassify:true}}));
  expect(refresh).toHaveBeenCalled();
});

it("requires the preview and exact character name before merging folders",async()=>{
  vi.mocked(invoke).mockImplementation(async(command)=>command==="character_conversion_preview"?{targetId:"hina",name:"히나",seriesId:"series",destinationId:"folder",assetCount:6,sharedCount:1,unavailableCount:0,token:"preview-token"}:"folder");
  const converted=vi.fn();
  render(<CharacterConversion targetId="hina" onClose={()=>{}} onConverted={converted}/>);
  const user=userEvent.setup();
  await user.click(await screen.findByRole("button",{name:"내용 확인 · 계속"}));
  const submit=screen.getByRole("button",{name:"확인한 내용으로 전환"});
  expect(submit).toBeDisabled();
  await user.type(screen.getByRole("textbox",{name:"확인: 히나 입력"}),"히나");
  await user.click(submit);
  await waitFor(()=>expect(converted).toHaveBeenCalledWith("folder"));
  expect(invoke).toHaveBeenCalledWith("convert_character_to_folder",{targetId:"hina",token:"preview-token",confirmation:"히나"});
});

it("keeps groups, characters and folders in one shelf without page controls", () => {
  const members = Array.from({ length: 7 }, (_, index) => fixtureTarget(`pilot-${index}`, `파일럿 ${index}`));
  const group = { id: "group", name: "파일럿 그룹", revision: 1, targetIds: [members[0].id] };
  const view = render(<CharacterGroups seriesId="series" members={members} groups={[group]} folderCards={[
    <button key="machines">기체 폴더</button>, <button key="scenery">배경 폴더</button>,
  ]}>{pageMembers => <>{pageMembers.map(member => <button key={member.id}>{member.displayName}</button>)}</>}</CharacterGroups>);
  const shelf = view.container.querySelector<HTMLElement>(".series-characters")!;
  expect(screen.getByRole("button", { name: "파일럿 그룹 그룹 열기" })).toBeInTheDocument();
  expect(within(shelf).getByRole("button", { name: "파일럿 6" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "기체 폴더" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "배경 폴더" })).toBeInTheDocument();
  expect(screen.queryByRole("navigation", { name: "캐릭터·폴더 페이지" })).not.toBeInTheDocument();
});
