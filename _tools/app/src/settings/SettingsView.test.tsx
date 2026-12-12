import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { LibraryProvider } from "../library/LibraryContext";
import { libraryGateway } from "../library/client";
import type { LibraryGateway } from "../library/types";
import { SettingsView } from "./SettingsView";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async (command: string) => command === "character_incremental_status" ? { automationEnabled: false, broadFolderEnabled: false } : undefined) }));

afterEach(() => { cleanup(); localStorage.clear(); vi.clearAllMocks(); });
beforeEach(() => { vi.mocked(open).mockResolvedValue(null); });

function createGateway(overrides: Partial<LibraryGateway> = {}) {
  return {
    ...libraryGateway,
    autoJobsStatus: vi.fn().mockResolvedValue([]),
    getOnlineCatalogStatus: vi.fn().mockResolvedValue({ installed: true, workCount: 12, updateEnabled: true, updateIntervalSeconds: 21600, lastAttemptAt: "2026-09-29T06:00:00Z", lastSuccessAt: "2026-09-29T06:00:00Z", lastAdded: 2, lastError: null, streams: [] }),
    getCloudCaptureSettings: vi.fn().mockResolvedValue({ enabled: true, captureEnabled: true, apiBaseUrl: "https://cloud.test", tokenConfigured: true }),
    cloudPublisherTokenStatus: vi.fn().mockResolvedValue({ configured: true }),
    setCloudPublisherToken: vi.fn().mockResolvedValue({ configured: true }),
    deleteCloudPublisherToken: vi.fn().mockResolvedValue({ configured: false }),
    getKakaoCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    getIgdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    getTmdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    cloudBackfillProgress: vi.fn().mockResolvedValue({ controlState: "idle", totalAssets: 10, queued: 0, preparing: 0, uploading: 0, committing: 0, completed: 10, failed: 0, activeWorkers: 0, lastError: null, activity: [] }),
    getExtensionConnection: vi.fn().mockResolvedValue({ baseUrl: "http://127.0.0.1:47631", token: "extension-token", status: "ready" }),
    releaseCalendar: { calendar: vi.fn().mockResolvedValue({ rangeStart: "", rangeEnd: "", entries: [], sources: [{ provider: "igdb", fetchedAt: "2026-09-29T03:00:00Z", attemptedAt: null, errorCode: null, due: false }, { provider: "tmdb", fetchedAt: "2026-09-29T03:00:00Z", attemptedAt: null, errorCode: null, due: false }, { provider: "tmdb_tv", fetchedAt: "2026-09-29T03:00:00Z", attemptedAt: null, errorCode: null, due: false }] }), refreshNow: vi.fn() },
    listMetadataBackups: vi.fn().mockResolvedValue([{ id: "backup-1", kind: "daily", createdAt: "2026-09-28T00:00:00Z", byteSize: 128 }]),
    ...overrides,
  } as unknown as LibraryGateway;
}

function renderSettings(gateway: LibraryGateway, props: Partial<React.ComponentProps<typeof SettingsView>> = {}) {
  return render(<LibraryProvider gateway={gateway}><SettingsView restoring={false} onRestore={vi.fn()} onExit={vi.fn()} {...props} /></LibraryProvider>);
}

it("shows the current workspace theme in display settings and applies a change immediately", async () => {
  const root = document.documentElement;
  const originalTheme = root.dataset.theme;
  try {
    root.dataset.theme = "dark";
    renderSettings(createGateway(), { initialSection: "display" });
    const theme = screen.getByRole("combobox", { name: "테마" });
    expect(theme).toHaveDisplayValue("다크 모드");
    await userEvent.selectOptions(theme, "라이트 모드");
    expect(root.dataset.theme).toBe("light");
  } finally {
    if (originalTheme === undefined) delete root.dataset.theme;
    else root.dataset.theme = originalTheme;
  }
});

it("includes the animation setting in the display group and saves it", async () => {
  vi.mocked(invoke).mockResolvedValueOnce({ selected: "system", active: "system" });
  renderSettings(createGateway(), { initialSection: "display" });
  const select = screen.getByRole("combobox", { name: "애니메이션" });
  await waitFor(() => expect(select).toBeEnabled());
  vi.mocked(invoke).mockResolvedValueOnce({ selected: "always", active: "system" });
  await userEvent.selectOptions(select, "always");
  expect(invoke).toHaveBeenCalledWith("motion_preference", { preference: "always" });
  expect(await screen.findByText("재시작 후 적용")).toBeVisible();
});

it("asks for the TMDB read access token and preserves it after a save failure", async () => {
  const gateway = createGateway({ setTmdbToken: vi.fn().mockRejectedValue(null) });
  renderSettings(gateway, { initialSection: "connection" });
  await userEvent.click(await screen.findByRole("button", { name: "TMDB API 읽기 액세스 토큰 입력" }));
  const input = screen.getByLabelText("TMDB API 읽기 액세스 토큰 입력");
  expect(input).toHaveAttribute("placeholder", "API 읽기 액세스 토큰 (eyJ…)");
  expect(screen.getByText("TMDB API 읽기 액세스 토큰 입력 (32자리 v3 API 키 아님)")).toBeVisible();
  await userEvent.type(input, "eyJ.test-token");
  await userEvent.click(screen.getByRole("button", { name: "저장" }));
  expect(await screen.findByText("TMDB API 읽기 액세스 토큰을 저장하지 못했습니다.")).toBeVisible();
  expect(gateway.setTmdbToken).toHaveBeenCalledWith("eyJ.test-token");
  expect(input).toHaveValue("eyJ.test-token");
});

function verificationResult(verdict: "lossless" | "differences" | "blocked" = "lossless") {
  return { reportPath: "C:/app-data/collection-authority/verify-fixture.json", report: {
    version: 1 as const, verdict, checkedAt: "2026-10-04T00:00:00Z", validation: null,
    bindings: { personalEdits: { staged: 0, last: 0, applied: 0, ok: verdict !== "blocked" } }, counts: {},
    works: { live: 2, staged: 2, matched: 2, missing: [] as string[], unknown: [] as string[], typeMismatch: [] as string[] },
    diffs: { total: verdict === "differences" ? 3 : 0, byPath: {}, samples: [] },
    people: { live: 0, staged: 0, diffs: 0, samples: [] }, artworks: { originalMissing: 0, unconfirmedBlobs: 0, samples: [] },
  } };
}

it.each([
  ["lossless", "잃는 항목 없음"], ["differences", "차이 3건"], ["blocked", "확인 불가: 개인 편집을 아직 모두 받지 못했습니다"],
] as const)("checks Collection migration and opens the saved %s report", async (verdict, message) => {
  const result = verificationResult(verdict);
  const gateway = createGateway({ verifyCollectionAuthorityBaseline: vi.fn().mockResolvedValue(result), openCollectionAuthorityReport: vi.fn().mockResolvedValue(undefined) });
  renderSettings(gateway, { initialSection: "connection" });
  const row = screen.getByText("컬렉션 서버 이전 점검").closest("dl")!;
  const button = within(row).getByRole("button", { name: "점검하기" });
  await waitFor(() => expect(button).toBeEnabled());
  await userEvent.click(button);
  expect(await within(row).findByText(message)).toBeInTheDocument();
  expect(gateway.verifyCollectionAuthorityBaseline).toHaveBeenCalledWith(expect.any(Function));
  await userEvent.click(within(row).getByRole("button", { name: "보고서 열기" }));
  expect(gateway.openCollectionAuthorityReport).toHaveBeenCalledWith(result.reportPath);
});

it("keeps a running check disabled and reports failure without a report link", async () => {
  let reject!: (error: unknown) => void;
  const gateway = createGateway({ verifyCollectionAuthorityBaseline: vi.fn().mockImplementation(() => new Promise((_, fail) => { reject = fail; })) });
  renderSettings(gateway, { initialSection: "connection" });
  const row = screen.getByText("컬렉션 서버 이전 점검").closest("dl")!;
  const button = within(row).getByRole("button", { name: "점검하기" });
  await waitFor(() => expect(button).toBeEnabled());
  await userEvent.click(button);
  expect(within(row).getByRole("button", { name: "점검하기" })).toBeDisabled();
  expect(within(row).queryByText("점검 중…")).not.toBeInTheDocument();
  reject({ code: "collection_authority_verify_unsupported", message: "서버가 점검을 지원하지 않습니다." });
  expect(await within(row).findByText("확인 불가: 서버가 점검을 지원하지 않습니다.")).toBeInTheDocument();
  expect(within(row).queryByRole("button", { name: "보고서 열기" })).not.toBeInTheDocument();
});

it("requires the publisher credential before checking Collection migration", async () => {
  const gateway = createGateway({ cloudPublisherTokenStatus: vi.fn().mockResolvedValue({ configured: false }) });
  renderSettings(gateway, { initialSection: "connection" });
  await waitFor(() => expect(gateway.cloudPublisherTokenStatus).toHaveBeenCalled());
  expect(screen.getByRole("button", { name: "점검하기" })).toBeDisabled();
});

it("includes people and image differences and labels capped work samples as a minimum", async () => {
  const result = verificationResult("differences");
  result.report.people.diffs = 2;
  result.report.artworks.originalMissing = 1;
  result.report.works.missing = Array.from({ length: 20 }, (_, i) => `work-${i}`);
  const gateway = createGateway({ verifyCollectionAuthorityBaseline: vi.fn().mockResolvedValue(result) });
  renderSettings(gateway, { initialSection: "connection" });
  const button = screen.getByRole("button", { name: "점검하기" });
  await waitFor(() => expect(button).toBeEnabled());
  await userEvent.click(button);
  expect(await screen.findByText("차이 26건 이상")).toBeInTheDocument();
});

it("opens automatic jobs from frequent settings", async () => {
  const gateway = createGateway();
  renderSettings(gateway);
  expect(await within(screen.getByRole("toolbar")).findByRole("heading", { name: "자주 쓰는 것" })).toBeInTheDocument();
  expect(screen.queryByPlaceholderText("설정 찾기")).not.toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "자동 작업 ›" }));
  expect(await within(screen.getByRole("toolbar")).findByRole("heading", { name: "자동 작업" })).toBeVisible();
  expect(screen.queryByText("일반")).not.toBeInTheDocument();
  expect(screen.queryByText("정보·도움말")).not.toBeInTheDocument();
});

it("re-applies a repeated section request and exits on Esc", async () => {
  const gateway = createGateway();
  const onExit = vi.fn();
  const view = renderSettings(gateway, { initialSection: "display", sectionRequest: 1, onExit });
  expect(await within(screen.getByRole("toolbar")).findByRole("heading", { name: "화면" })).toBeInTheDocument();
  view.rerender(<LibraryProvider gateway={gateway}><SettingsView restoring={false} onRestore={vi.fn()} onExit={onExit} initialSection="catalog" sectionRequest={2} /></LibraryProvider>);
  expect(await within(screen.getByRole("toolbar")).findByRole("heading", { name: "카탈로그" })).toBeInTheDocument();
  await userEvent.keyboard("{Escape}");
  expect(onExit).toHaveBeenCalledTimes(1);
});

it("saves and confirms deletion of connection credentials", async () => {
  const gateway = createGateway({
    getKakaoCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    setKakaoApiKey: vi.fn().mockResolvedValue({ configured: true }),
    deleteKakaoApiKey: vi.fn().mockResolvedValue({ configured: false }),
    getIgdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    getTmdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
    getStashdbCredentialStatus: vi.fn().mockResolvedValue({ configured: false }),
  });
  renderSettings(gateway, { initialSection: "connection" });
  await userEvent.click(await screen.findByRole("button", { name: "카카오 책 검색 입력" }));
  await userEvent.type(screen.getByLabelText("카카오 책 검색 입력"), "kakao-key");
  await userEvent.click(screen.getByRole("button", { name: "저장" }));
  await waitFor(() => expect(gateway.setKakaoApiKey).toHaveBeenCalledWith("kakao-key"));
  expect(screen.getAllByText("설정됨").length).toBeGreaterThan(0);
  await userEvent.click(screen.getByRole("button", { name: "카카오 책 검색 삭제" }));
  expect(screen.getByText("카카오 책 검색 설정을 삭제할까요?")).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "삭제 확인" }));
  await waitFor(() => expect(gateway.deleteKakaoApiKey).toHaveBeenCalledTimes(1));
});

it.each([true, false])("shows the publisher credential status when configured is %s", async configured => {
  const gateway = createGateway({ cloudPublisherTokenStatus: vi.fn().mockResolvedValue({ configured }) });
  renderSettings(gateway, { initialSection: "connection" });
  const row = screen.getByText("송신 키").closest("dl")!;
  await waitFor(() => expect(within(row).getAllByText(configured ? "설정됨" : "없음")).toHaveLength(2));
  expect(within(row).getByRole("button", { name: configured ? "바꾸기" : "입력" })).toBeInTheDocument();
  expect(gateway.cloudPublisherTokenStatus).toHaveBeenCalledTimes(1);
});

it("saves a trimmed publisher credential and clears its input", async () => {
  const gateway = createGateway({ cloudPublisherTokenStatus: vi.fn().mockResolvedValue({ configured: false }) });
  renderSettings(gateway, { initialSection: "connection" });
  const row = screen.getByText("송신 키").closest("dl")!;
  await userEvent.click(within(row).getByRole("button", { name: "입력" }));
  const input = screen.getByLabelText("서버 송신 키");
  expect(input).toHaveAttribute("type", "password");
  expect(input).toHaveAttribute("autocomplete", "off");
  await userEvent.type(input, "  test-publisher-key  ");
  await userEvent.click(screen.getByRole("button", { name: "저장" }));
  await waitFor(() => expect(gateway.setCloudPublisherToken).toHaveBeenCalledWith("test-publisher-key"));
  expect(screen.queryByLabelText("서버 송신 키")).not.toBeInTheDocument();
  expect(screen.getByText("송신 키를 저장했습니다")).toBeInTheDocument();
  await userEvent.click(within(row).getByRole("button", { name: "바꾸기" }));
  expect(screen.getByLabelText("서버 송신 키")).toHaveValue("");
});

it("confirms deletion of the publisher credential", async () => {
  const gateway = createGateway();
  renderSettings(gateway, { initialSection: "connection" });
  const row = screen.getByText("송신 키").closest("dl")!;
  await userEvent.click(await within(row).findByRole("button", { name: "삭제" }));
  expect(screen.getByText("저장된 송신 키를 삭제할까요?")).toBeInTheDocument();
  expect(gateway.deleteCloudPublisherToken).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole("button", { name: "확인" }));
  await waitFor(() => expect(gateway.deleteCloudPublisherToken).toHaveBeenCalledTimes(1));
  expect(within(row).getAllByText("없음")).toHaveLength(2);
  expect(screen.queryByText("저장된 송신 키를 삭제할까요?")).not.toBeInTheDocument();
  expect(screen.getByText("송신 키를 삭제했습니다")).toBeInTheDocument();
});

it("keeps publisher status unknown on failure and clears cancelled input", async () => {
  const gateway = createGateway({ cloudPublisherTokenStatus: vi.fn().mockRejectedValue(new Error("unavailable")) });
  renderSettings(gateway, { initialSection: "connection" });
  const row = screen.getByText("송신 키").closest("dl")!;
  await userEvent.click(within(row).getByRole("button", { name: "입력" }));
  expect(within(row).queryAllByText("확인 중…")).toHaveLength(0);
  expect(await within(row).findAllByText("확인 중…")).toHaveLength(2);
  expect(screen.queryByText("연결 설정을 처리하지 못했습니다.")).not.toBeInTheDocument();
  await userEvent.type(screen.getByLabelText("서버 송신 키"), "cancelled-test-key");
  await userEvent.click(screen.getByRole("button", { name: "취소" }));
  await userEvent.click(within(row).getByRole("button", { name: "입력" }));
  expect(screen.getByLabelText("서버 송신 키")).toHaveValue("");
  expect(gateway.setCloudPublisherToken).not.toHaveBeenCalled();
});

it("hides the publisher credential when the gateway cannot set it", () => {
  renderSettings(createGateway({ setCloudPublisherToken: undefined }), { initialSection: "connection" });
  expect(screen.queryByText("송신 키")).not.toBeInTheDocument();
});

it("keeps the local backup restore confirmation flow", async () => {
  const onRestore = vi.fn().mockResolvedValue(undefined);
  const gateway = createGateway();
  renderSettings(gateway, { initialSection: "advanced", onRestore });
  const button = await screen.findByRole("button", { name: "이 시점으로 복구" });
  await userEvent.click(button);
  expect(screen.getByText("현재 상태 보존 후 선택한 시점으로 복구")).toBeInTheDocument();
  await userEvent.click(screen.getByRole("button", { name: "복구 시작" }));
  await waitFor(() => expect(onRestore).toHaveBeenCalledWith("backup-1"));
});

it("shows an error with 다시 시도 when the backup list does not answer", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    const listMetadataBackups = vi.fn().mockReturnValueOnce(new Promise(() => {})).mockResolvedValue([{ id: "backup-1", kind: "daily", createdAt: "2026-09-28T00:00:00Z", byteSize: 128 }]);
    renderSettings(createGateway({ listMetadataBackups }), { initialSection: "advanced" });
    await act(async () => { vi.advanceTimersByTime(15_000); });
    expect(screen.getByRole("alert")).toHaveTextContent("백업 목록을 불러오지 못했습니다.");
    vi.useRealTimers();
    await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
    expect(await screen.findByRole("button", { name: "이 시점으로 복구" })).toBeInTheDocument();
  } finally { vi.useRealTimers(); }
});

it("retries a failed QR connection from Frequent without switching settings sections", async () => {
  const createExtensionPairing = vi.fn().mockRejectedValueOnce(new Error("offline"))
    .mockResolvedValueOnce({ pairingUrl: "https://cloud.test/pair#token", expiresAt: "2099-01-01T00:00:00Z" });
  renderSettings(createGateway({ createExtensionPairing }), { initialSection: "frequent" });
  await userEvent.click(await screen.findByRole("button", { name: "QR 연결" }));
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("태블릿 연결 QR");
  await userEvent.click(within(alert).getByRole("button", { name: "다시 시도" }));
  expect(await screen.findByRole("region", { name: "확장 연결 QR" })).toBeInTheDocument();
  expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  expect(createExtensionPairing).toHaveBeenCalledTimes(2);
});

it("reports sync results in the Frequent section that launched the request", async () => {
  const runDueCloudCaptureSync = vi.fn().mockResolvedValue({ added: 2, reviewPending: 1, failed: 0 });
  renderSettings(createGateway({ runDueCloudCaptureSync }), { initialSection: "frequent" });
  const sync = await screen.findByRole("button", { name: "지금 동기화" });
  await waitFor(() => expect(sync).toBeEnabled());
  await userEvent.click(sync);
  expect(await screen.findByText(/추가 2 · 검토 1 · 실패 0/)).toBeInTheDocument();
});

it("opens the existing pairing card in QR mode", async () => {
  const gateway = createGateway({ createExtensionPairing: vi.fn().mockResolvedValue({ pairingUrl: "https://cloud.test/pair#token", expiresAt: "2099-01-01T00:00:00Z" }) });
  renderSettings(gateway, { initialSection: "connection" });
  await userEvent.click(await screen.findByRole("button", { name: "QR 연결" }));
  expect(await screen.findByRole("region", { name: /QR|태블릿/ })).toBeInTheDocument();
  expect(gateway.createExtensionPairing).toHaveBeenCalledTimes(1);
});

it("uses the shared fetched timestamp and backup date", async () => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 9, 1, 16));
  try {
    const gateway = createGateway();
    gateway.releaseCalendar!.calendar = vi.fn().mockResolvedValue({ generatedAt: "", rangeStart: "", rangeEnd: "", entries: [], sources: [{ provider: "igdb", fetchedAt: "2026-09-30T15:07:40", attemptedAt: null, errorCode: null, due: false }] });
    renderSettings(gateway, { initialSection: "connection" });
    expect(await screen.findByText(/어제 15:07/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "고급" }));
    expect(await screen.findByText("9.28")).toBeInTheDocument();
  } finally { vi.useRealTimers(); }
});

it("keeps the case sound switch under 화면, on by default and stored for the device", async () => {
  renderSettings(createGateway(), { initialSection: "display" });
  const toggle = await screen.findByRole("switch", { name: "케이스 소리" });
  expect(toggle).toBeChecked();
  await userEvent.click(toggle);
  expect(toggle).not.toBeChecked();
  expect(localStorage.getItem("lakomics.caseSounds")).toBe("0");
  await userEvent.click(toggle);
  expect(localStorage.getItem("lakomics.caseSounds")).toBe("1");
});
