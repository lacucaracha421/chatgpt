import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { PrivacyProvider } from "../../privacy/PrivacyContext";
import type { AvGateway, AvPerformerPage as PerformerData, AvPerformerProfile } from "../avTypes";
import { AvPerformerPage } from "./AvPerformerPage";

vi.mock("../../library/client", () => ({ libraryGateway: { listAvFavorites: vi.fn().mockResolvedValue([]), setAvFavorite: vi.fn().mockResolvedValue(undefined) } }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn().mockResolvedValue(undefined) }));
afterEach(() => { cleanup(); localStorage.clear(); vi.clearAllMocks(); });
const profile: AvPerformerProfile = {
  personId: "p", source: "stashdb", status: "matched", stashdbId: "stash-p", name: "배우", aliases: [], birthDate: "2000-04-12", heightCm: 158, bandIn: null, waistIn: null, hipIn: null, cup: null, breastType: "NATURAL", careerStart: 2024, careerEnd: null, urls: [], images: [], candidates: [], fetchedAt: "2026-09-30T00:00:00Z",
};
function performer(id = "p"): PerformerData {
  return {
    person: { id, displayName: id === "p" ? "배우" : "다음 배우", nameJa: "日本名", portrait: null, memo: "기존 메모", fanzaActressId: "123", wikidataId: "Q123" },
    stats: { workCount: 14, firstRelease: "2024-01-01", lastRelease: "2026-09-30", averageScore: 4 },
    works: Array.from({ length: 14 }, (_, index) => ({ collectionId: `work-${index}`, name: `작품 ${index}`, productCode: `CODE-${index}`, releaseDate: `2026-09-${String(30 - index).padStart(2, "0")}`, frontArtworkId: `front-${index}`, spineArtworkId: `spine-${index}`, backArtworkId: null, coverRevision: "r1", role: "performer", solo: index % 2 === 0 })),
    coPerformers: [{ id: "co", displayName: "함께 나온 배우", count: 3, portrait: null }], labels: [{ name: "레이블 이름", count: 5 }],
  };
}
function gateway(overrides: Partial<AvGateway> = {}): AvGateway {
  return {
    getPerformer: vi.fn().mockResolvedValue(performer()), getPerformerProfile: vi.fn().mockResolvedValue(profile), getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    savePersonMemo: vi.fn().mockImplementation(async (_id, memo) => ({ ...performer(), person: { ...performer().person, memo } })), ...overrides,
  } as unknown as AvGateway;
}
function page(api: AvGateway, props: Partial<Parameters<typeof AvPerformerPage>[0]> = {}) {
  return <PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}><AvPerformerPage personId="p" currentCollectionId="work-0" api={api} onBack={vi.fn()} {...props} /></PrivacyProvider>;
}
it('confirms the removed performer and sends both revisions while keeping this page', async () => {
  const merge = vi.fn().mockResolvedValue('operation');
  const api = gateway({mergePeople:merge,
    listPerformerCredits:vi.fn().mockResolvedValue({people:[{id:'p',displayName:'배우',nameJa:'日本名'},{id:'other',displayName:'다른 배우',nameJa:'日本名'}],credits:[]}),
    getPersonProfileState:vi.fn().mockResolvedValue({entityRevision:4,mergeSupported:true}),
    refreshPersonProfileState:vi.fn().mockImplementation(async id => ({entityRevision:id==='p'?4:7,creditWorkCount:id==='p'?14:3,mergeSupported:true})),
  });
  const back=vi.fn();render(page(api,{onBack:back}));
  await screen.findByRole('heading',{name:'배우',level:1});
  const user=userEvent.setup();
  await user.click(screen.getByRole('button',{name:'배우 관리'}));
  await user.click(await screen.findByRole('menuitem',{name:'다른 배우와 합치기'}));
  await user.click(await screen.findByRole('option',{name:/다른 배우/}));
  expect(await screen.findByText('다른 배우를 배우로 합칩니다. 다른 배우의 작품 3편이 옮겨지고 다른 배우는 사라집니다.')).toBeVisible();
  await user.click(screen.getByRole('button',{name:'합치기'}));
  await waitFor(()=>expect(merge).toHaveBeenCalledWith({commandType:'mergePeople',personId:'p',removePersonId:'other',expectedRevision:4,expectedRemoveRevision:7}));
  expect(back).not.toHaveBeenCalled();
  expect(screen.getByRole('heading',{name:'배우',level:1})).toBeVisible();
});
it("holds the previous performer inert until the next response", async () => {
  let resolveNext!: (value: PerformerData) => void;
  const pending = new Promise<PerformerData>(resolve => { resolveNext = resolve; });
  const api = gateway({ getPerformer: vi.fn().mockImplementation(id => id === "p" ? Promise.resolve(performer()) : pending) });
  const { rerender } = render(page(api)); const shelf = await screen.findByRole("group", { name: "배우 작품 선반" });
  rerender(page(api, { personId: "q" }));
  expect(screen.getByRole("heading", { name: "배우", level: 1 })).toBeVisible(); expect(shelf.closest("[inert]")).not.toBeNull();
  await act(async () => resolveNext(performer("q")));
  expect(screen.getByRole("heading", { name: "다음 배우", level: 1 })).toBeVisible(); expect(shelf.closest("[inert]")).toBeNull();
});

it("orders joint, current and private metadata on the date line without crowding the code", async () => {
  render(<PrivacyProvider privacyMode={true} setPrivacyMode={vi.fn()}><AvPerformerPage personId="p" currentCollectionId="work-1" api={gateway()} onBack={vi.fn()} /></PrivacyProvider>);
  const work = await screen.findByRole("button", { name: "작품 1 CODE-1" });
  expect(work.querySelector(".av-performer-page__code")).toHaveTextContent(/^CODE-1$/);
  expect(work.querySelector(".av-performer-page__date")).toHaveTextContent(/^9.29 · 공동 출연 · 이 작품 · 비공개$/);
  const other = screen.getByRole("button", { name: "작품 0 CODE-0" });
  expect(other.querySelector(".av-performer-page__date")).toHaveTextContent(/^9.30 · 비공개$/);
});

it('keeps the pencil hidden for an old server and disables it for an unresolved person conflict',async()=>{
  const state={...performer().person,stashdbProfile:null,profileOverrides:{},profileFieldsSupported:false};
  const api=gateway({getPersonProfileState:vi.fn().mockResolvedValue(state),setPersonProfileFields:vi.fn()});
  const view=render(page(api));await screen.findByRole('heading',{name:'배우'});expect(screen.queryByRole('button',{name:'프로필 편집'})).toBeNull();view.unmount();
  render(page(gateway({getPersonProfileState:vi.fn().mockResolvedValue({...state,profileFieldsSupported:true,profileConflicts:[{operationId:'op',code:'revisionConflict'}]}),setPersonProfileFields:vi.fn()})));
  expect(await screen.findByRole('button',{name:'프로필 편집'})).toBeDisabled();expect(screen.getByRole('button',{name:'덮어쓰기'})).toBeVisible();
});

it('sends the editor opening tokens after a profile change notification',async()=>{
 let changed=()=>{};
 const initial={...performer().person,profile:{heightCm:160},stashdbProfile:{heightCm:160},profileOverrides:{},profileFieldsSupported:true};
 const read=vi.fn().mockResolvedValue(initial),save=vi.fn().mockResolvedValue(initial);
 const api=gateway({getPersonProfileState:read,setPersonProfileFields:save,subscribeProfilesChanged:handler=>{changed=handler;return()=>{};}});
 render(page(api));fireEvent.click(await screen.findByRole('button',{name:'프로필 편집'}));fireEvent.change(screen.getByLabelText('키 (cm)'),{target:{value:'170'}});
 read.mockResolvedValue({...initial,profile:{heightCm:180},profileOverrides:{heightCm:180}});await act(async()=>changed());
 await screen.findByText(/다른 기기에서 바뀌었어요/);fireEvent.click(screen.getByRole('button',{name:'저장'}));
 await waitFor(()=>expect(save).toHaveBeenCalledWith('p',{heightCm:170},{heightCm:{value:160,overridden:false}}));
});
