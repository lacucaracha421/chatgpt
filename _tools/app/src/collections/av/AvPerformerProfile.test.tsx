import userEvent from "@testing-library/user-event";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { openUrl } from "@tauri-apps/plugin-opener";
import { PrivacyProvider } from "../../privacy/PrivacyContext";
import type { AvGateway, AvPerformerProfile as Profile } from "../avTypes";
import { AvPerformerProfile, ProfileLinks } from "./AvPerformerProfile";
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn().mockResolvedValue(undefined) }));
afterEach(() => { cleanup(); vi.clearAllMocks(); });
function profile(overrides: Partial<Profile> = {}): Profile {
  return { personId: "p", source: "stashdb", status: "matched", stashdbId: "stash-1", name: "Name", aliases: ["Alias A", "Alias B", "Alias C", "Alias D"], birthDate: "2001-12-08", heightCm: 156, bandIn: 34, waistIn: 23, hipIn: 33, cup: "E", breastType: "NATURAL", careerStart: 2021, careerEnd: null, urls: [], images: [], candidates: [], fetchedAt: new Date().toISOString(), ...overrides };
}
function gateway(overrides: Partial<AvGateway> = {}): AvGateway {
  return { getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: true }), getPerformerProfile: vi.fn().mockResolvedValue(profile()), refreshPerformerProfile: vi.fn().mockResolvedValue(profile()), searchPerformerProfile: vi.fn(), choosePerformerProfile: vi.fn(), dismissPerformerProfile: vi.fn(), getPerformer: vi.fn().mockImplementation(async (personId: string) => ({ person: { id: personId, displayName: personId, nameJa: "日本名", wikidataId: null, fanzaActressId: null, memo: null, portrait: null }, stats: { workCount: 0, firstRelease: null, lastRelease: null, averageScore: null }, works: [], coPerformers: [], labels: [] })), ...overrides } as unknown as AvGateway;
}
function panel(api: AvGateway, personId = "p", privacy = false) {
  return <PrivacyProvider privacyMode={privacy} setPrivacyMode={vi.fn()}><AvPerformerProfile personId={personId} api={api} /></PrivacyProvider>;
}
function deferred<T>() { let resolve!: (value: T) => void; let reject!: (reason: unknown) => void; const promise = new Promise<T>((r, fail) => { resolve = r; reject = fail; }); return { promise, resolve, reject }; }

it("sorts and deduplicates safe links, expands and collapses after five, and opens the chosen URL", async () => {
  const urls = [
    ["Other", "https://other.example"], ["Wikipedia", "https://en.wikipedia.org/wiki/Name"], ["Wikipedia", "https://ja.wikipedia.org/wiki/Name"], ["Studio Profile", "https://studio.example"], ["DMM / FANZA", "https://dmm.example"], ["Instagram", "https://instagram.com/name"], ["Twitter", "https://x.com/name"], ["Twitter", "https://x.com/name"], ["Unsafe", "javascript:alert(1)"],
  ].map(([name, url]) => ({ url, site: { name } }));
  render(<ProfileLinks profile={profile({ urls })} />);
  const links = screen.getByLabelText("배우 링크");
  expect(within(links).getAllByRole("button").map(b => b.textContent)).toEqual(["X", "Instagram", "FANZA", "제작사", "위키", "+2"]);
  fireEvent.click(screen.getByRole("button", { name: "X" })); expect(openUrl).toHaveBeenCalledWith("https://x.com/name");
  fireEvent.click(screen.getByRole("button", { name: "링크 2개 더 보기" }));
  expect(within(links).getAllByRole("button")).toHaveLength(8); expect(screen.queryByText("Unsafe")).toBeNull();
  const collapse = within(links).getByRole("button", { name: "접기" });
  expect(collapse).toHaveAttribute("aria-expanded", "true");
  expect(within(links).getAllByRole("button")[7]).toBe(collapse);
  fireEvent.click(collapse);
  expect(within(links).getAllByRole("button").map(b => b.textContent)).toEqual(["X", "Instagram", "FANZA", "제작사", "위키", "+2"]);
  expect(within(links).getByRole("button", { name: "링크 2개 더 보기" })).toHaveAttribute("aria-expanded", "false");
});
it("ignores background results after changing person and after unmount", async () => {
  const old = deferred<Profile>(); const api = gateway({ refreshPerformerProfile: vi.fn().mockImplementation(id => id === "p" ? old.promise : Promise.resolve(profile({ personId: "q", heightCm: 170 }))) });
  const { rerender, unmount } = render(panel(api));
  await waitFor(() => expect(api.refreshPerformerProfile).toHaveBeenCalledWith("p", false));
  rerender(panel(api, "q")); expect(await screen.findByText("170 cm")).toBeVisible();
  await act(async () => old.resolve(profile({ heightCm: 199 })));
  expect(screen.queryByText("199 cm")).toBeNull(); expect(screen.getByText("170 cm")).toBeVisible(); unmount();
});
const candidates = [{ stashdbId: "a", name: "Candidate", aliases: ["Alias"], birthDate: "2000-01", imageUrl: "https://stashdb.org/images/a" }];
it("hides candidate photos in privacy mode and stores none", async () => {
  const ambiguous = profile({ status: "ambiguous", candidates }); const api = gateway({ getPerformerProfile: vi.fn().mockResolvedValue(ambiguous), refreshPerformerProfile: vi.fn().mockResolvedValue(ambiguous), dismissPerformerProfile: vi.fn().mockResolvedValue(profile({ status: "none" })) });
  render(panel(api,"p",true)); await waitFor(() => expect(screen.getByRole("button", { name: "고르기" })).toBeEnabled()); fireEvent.click(screen.getByRole("button", { name: "고르기" }));
  expect(screen.getByRole("dialog").querySelector("img")).toBeNull(); fireEvent.click(screen.getByRole("button", { name: "아무도 아님" }));
  expect(await screen.findByText(/StashDB에서 못 찾았어요/)).toBeVisible(); expect(api.dismissPerformerProfile).toHaveBeenCalledWith("p");
});
it("shows the server-transfer fence message for an explicit refresh", async () => {
  const fenced = { code: "collection_authority_operation_unavailable", message: "서버 이전 후 다음 단계에서 다시 지원합니다." };
  const refresh = vi.fn().mockResolvedValueOnce(profile()).mockRejectedValueOnce(fenced);
  render(panel(gateway({ refreshPerformerProfile: refresh })));
  await waitFor(() => expect(screen.getByRole("button", { name: "StashDB 새로고침" })).toBeEnabled()); fireEvent.click(screen.getByRole("button", { name: "StashDB 새로고침" }));
  expect(await screen.findByText(/서버 이전 후 다음 단계에서 다시 지원합니다/)).toBeVisible(); expect(screen.getByText("156 cm")).toBeVisible();
});

it("requires a search choice for a staged profile without identity",async()=>{
  const api=gateway({getStashdbCredentialStatus:vi.fn().mockResolvedValue({configured:true,routed:true,supported:true}),getPerformerProfile:vi.fn().mockResolvedValue(profile({stashdbId:null}))});render(panel(api));
  expect(await screen.findByText("StashDB 배우를 검색에서 다시 선택해 주세요.")).toBeVisible();expect(screen.getByRole("button",{name:"StashDB 새로고침"})).toBeDisabled();expect(screen.getByRole("button",{name:"다른 사람으로 바꾸기"})).toBeEnabled();
});

it("keeps confirmed text while a routed clear waits and reports a profile conflict",async()=>{
  let changed:()=>void=()=>{};
  const api=gateway({getStashdbCredentialStatus:vi.fn().mockResolvedValue({configured:true,routed:true,supported:true}),clearPerformerProfile:vi.fn().mockResolvedValue(undefined),subscribeProfilesChanged:handler=>{changed=handler;return()=>{};}});
  render(panel(api));await screen.findByText("156 cm");
  vi.mocked(api.getPerformerProfile).mockResolvedValue(profile({pending:true}));fireEvent.click(screen.getByRole("button",{name:"StashDB 연결 해제"}));
  expect(api.clearPerformerProfile).not.toHaveBeenCalled();
  fireEvent.click(within(screen.getByRole("dialog", {name:"StashDB 연결 해제"})).getByRole("button", {name:"연결 해제"}));
  expect(await screen.findByText("StashDB 변경을 서버에 반영할 예정입니다.")).toBeVisible();expect(screen.getByText("156 cm")).toBeVisible();
  vi.mocked(api.getPerformerProfile).mockResolvedValue(profile({syncIssue:true}));await act(async()=>changed());expect(await screen.findByText("StashDB 변경을 반영하지 못했습니다. 동기화 상태에서 충돌 또는 실패를 확인해 주세요.")).toBeVisible();expect(screen.getByText("156 cm")).toBeVisible();
  vi.mocked(api.getPerformerProfile).mockResolvedValue(null);await act(async()=>changed());await waitFor(()=>expect(screen.queryByText("156 cm")).toBeNull());expect(screen.getByRole("button",{name:"StashDB 배우 찾기"})).toBeEnabled();
});

it("removes the previous person's profile when the new person's load fails", async () => {
  const next = deferred<Profile | null>();
  const api = gateway({
    getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: true, routed: true, supported: true }),
    getPerformerProfile: vi.fn().mockImplementation(id => id === "p" ? Promise.resolve(profile()) : next.promise),
  });
  const { rerender } = render(panel(api));
  await screen.findByText("156 cm");
  rerender(panel(api, "q"));
  expect(screen.getByText("156 cm")).toBeVisible();
  await act(async () => next.reject(new Error("local read failed")));
  expect(screen.getByText("StashDB 프로필을 불러오지 못했습니다.")).toBeVisible();
  expect(screen.queryByText("156 cm")).toBeNull();
  expect(screen.queryByRole("button", { name: "다른 사람으로 바꾸기" })).toBeNull();
  expect(screen.getByRole("button", { name: "다시 시도" })).toBeEnabled();
});

it.each([false, true])("confirms routed clear, allows cancellation, and closes confirmation on person change (compact=%s)", async compact => {
  const api = gateway({
    getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: true, routed: true, supported: true }),
    getPerformerProfile: vi.fn().mockImplementation(id => Promise.resolve(profile({ personId: id }))),
    clearPerformerProfile: vi.fn().mockResolvedValue(undefined),
  });
  const view = (personId: string) => <PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()}><AvPerformerProfile personId={personId} api={api} compact={compact} /></PrivacyProvider>;
  const { rerender } = render(view("p"));
  await screen.findByText("156 cm");
  const requestClear = async () => {
    if (compact) {
      await userEvent.setup().click(screen.getByRole("button", { name: "StashDB 프로필" }));
      fireEvent.click(screen.getByRole("menuitem", { name: "StashDB 연결 해제" }));
    } else fireEvent.click(screen.getByRole("button", { name: "StashDB 연결 해제" }));
  };
  await requestClear();
  expect(api.clearPerformerProfile).not.toHaveBeenCalled();
  fireEvent.click(within(screen.getByRole("dialog", { name: "StashDB 연결 해제" })).getByRole("button", { name: "취소" }));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(api.clearPerformerProfile).not.toHaveBeenCalled();
  await requestClear();
  rerender(view("q"));
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(api.clearPerformerProfile).not.toHaveBeenCalled();
  await requestClear();
  fireEvent.click(within(screen.getByRole("dialog", { name: "StashDB 연결 해제" })).getByRole("button", { name: "연결 해제" }));
  await waitFor(() => expect(api.clearPerformerProfile).toHaveBeenCalledExactlyOnceWith("q"));
});
