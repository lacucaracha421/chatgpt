import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { AuthoritySyncHealth, CloudBackfillProgress } from "../library/types";
const workload = vi.hoisted(() => ({
  native: false,
  update: vi.fn().mockResolvedValue(undefined),
  profile: { lightweight: false, restricted: false, hidden: false, autoEnterMinutes: null, closeToTray: true, trayAvailable: true, ready: true, error: null },
}));
vi.mock("../app/workloadProfile", () => ({
  nativeWorkload: () => workload.native,
  useWorkloadProfile: () => workload.profile,
  updateWorkloadSettings: workload.update,
}));

import { dismissPublication } from "../library/publicationJobs";
import { StatusCenter, authoritySyncSummary } from "./StatusCenter";
import { resetActivityFold } from "./ActivityList";
afterEach(() => {
  cleanup();
  resetActivityFold();
  dismissPublication("catalog");
  dismissPublication("characters");
  workload.native = false;
  vi.clearAllMocks();
});

const idleCharacterAutomation = {
  revision: 0,
  persistentError: null,
  historyRefreshActive: false,
  paused: false,
  dismissError: vi.fn(),
  pauseHistoryRefresh: vi.fn(),
  resumeHistoryRefresh: vi.fn(),
  setupRuntime: vi.fn(),
} as any;

const syncedProgress = { controlState: "idle", replicationEnabled: true, totalAssets: 10, queued: 0, preparing: 0, uploading: 0, committing: 0, completed: 10, failed: 0, activeWorkers: 0, lastError: null, activity: [] } as CloudBackfillProgress;

it("pauses every character row from any character pause control", async () => {
  const pause = vi.fn();
  render(<StatusCenter characterAutomation={{ ...idleCharacterAutomation, pauseHistoryRefresh: pause,
    activeWork: { active: false, seriesName: null, targetName: null, cause: null, freshRemaining: 8, reconsiderationRemaining: 12 },
  }} progress={null} onNavigate={vi.fn()} />);
  await userEvent.click(screen.getByRole("button", { name: /^상태/ }));
  await userEvent.click(screen.getByRole("button", { name: "새 이미지 분석 일시 정지" }));
  expect(pause).toHaveBeenCalledTimes(1);
  const waiting = screen.getByRole("group", { name: "대기" });
  expect(waiting).toHaveTextContent("새 이미지 분석8개 남음 · 일시 정지됨");
  expect(waiting).toHaveTextContent("캐릭터 재검토12개 남음 · 일시 정지됨");
  expect(within(waiting).getByRole("button", { name: "캐릭터 재검토 재개" })).toBeVisible();
});

it("shows sync problems as the indicator's problem state and opens cloud settings", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  const { rerender } = render(<StatusCenter characterAutomation={idleCharacterAutomation} progress={null}
    cloud={{ problemCount: 0, progress: syncedProgress }} onNavigate={onNavigate} />);
  await user.click(screen.getByRole("button", { name: "상태" }));
  expect(screen.queryByRole("region", { name: "동기화" })).not.toBeInTheDocument();
  await user.keyboard("{Escape}");

  rerender(<StatusCenter characterAutomation={idleCharacterAutomation} progress={null}
    cloud={{ problemCount: 3, progress: { ...syncedProgress, failed: 3 } }} onNavigate={onNavigate} />);
  const trigger = screen.getByRole("button", { name: "상태 · 문제 3개" });
  expect(trigger).toHaveAttribute("data-state-tone", "attention");
  await user.click(trigger);
  expect(screen.getByRole("alert")).toHaveTextContent("동기화 문제 3개");
  await user.click(screen.getByRole("button", { name: "동기화 설정 열기" }));
  expect(onNavigate).toHaveBeenLastCalledWith({ kind: "settings", section: "connection" });
});

const domain = { blockedCount: 0, waitingCount: 0, droppedCount: 0, lastDropReason: null, lastDroppedAt: null };
it("shows Collection authority conflicts as a non-blocking server-state note", () => {
  const summary = authoritySyncSummary({
    ...healthy,
    collections: { ...domain, droppedCount: 1, lastDropReason: "revisionConflict", lastDroppedAt: "2026-10-06T00:00:00Z" },
  });
  expect(summary.problemCount).toBe(0);
  expect(summary.notes).toContain("취소된 변경 1개 · 다른 기기에서 먼저 바뀜");
});
const healthy: AuthoritySyncHealth = {
  albums: domain, classifications: domain,
  assets: { rejectedCount: 0, rejectedReason: null, stopped: false },
  characterExclusions: { skippedCount: 0, lastSkipReason: null, lastSkippedAt: null },
  authorityPassFailure: null, assetLaneFailure: null,
};

it("identifies rejected lifecycle assets and pending download failures in the existing status block", async () => {
  const user = userEvent.setup();
  render(<StatusCenter characterAutomation={idleCharacterAutomation} progress={null} onNavigate={vi.fn()} authorityHealth={{
    ...healthy,
    assets: { ...healthy.assets, rejectedCount: 1, rejectedReason: "lifecycleTransitionRefused",
      rejectedAssets: [{ assetId: "asset-1", name: "photo.jpg", reason: "lifecycleTransitionRefused" }],
      materializationFailures: 2 },
  }} />);
  await user.click(screen.getByRole("button", { name: "상태 · 문제 2개" }));
  const block = screen.getByRole("region", { name: "서버 동기화" });
  expect(block).toHaveTextContent("휴지통·복원 취소됨 · photo.jpg · 서버에서 허용하지 않는 변경");
  expect(block).toHaveTextContent("서버에서 받지 못한 파일 2개");
});

it("counts blocked changes, a stopped Asset queue and a failing lane as problems", async () => {
  const user = userEvent.setup();
  render(<StatusCenter characterAutomation={idleCharacterAutomation} progress={null} onNavigate={vi.fn()} authorityHealth={{
    ...healthy,
    albums: { ...domain, blockedCount: 2 },
    classifications: { ...domain, blockedCount: 1 },
    assets: { rejectedCount: 0, rejectedReason: null, stopped: true },
    authorityPassFailure: { code: "credential_store_locked", at: "2026-09-25T00:00:00Z" },
    assetLaneFailure: { code: "credential_store_locked", at: "2026-09-25T00:00:00Z" },
  }} />);
  const trigger = screen.getByRole("button", { name: "상태 · 문제 5개" });
  expect(trigger).toHaveAttribute("data-state-tone", "attention");
  await user.click(trigger);
  const block = screen.getByRole("region", { name: "서버 동기화" });
  expect(block).toHaveTextContent("서버가 거절해 멈춘 변경 3개");
  expect(block).toHaveTextContent("휴지통·복원 변경을 보내지 못함 · 자동 재시도");
  expect(within(block).getAllByText("비밀번호 보관함이 잠겨 동기화하지 못함")).toHaveLength(1);
});

it("reports held lanes and missing tablet targets as waiting, retaining receive failures", () => {
  const summary = authoritySyncSummary({ ...healthy, authorityHeld: true,
    assets: { ...healthy.assets, held: true },
    syncHold: { held: true, releaseAfterRestart: false, tabletWait: { count: 2, targetIds: ["asset-a", "collection-b"] } },
    assetLaneFailure: { code: "unauthorized", at: "2026-10-04" },
  });
  expect(summary.problemCount).toBe(1);
  expect(summary.problems).toEqual(["서버가 연결 키를 거부함 · 설정에서 키 확인"]);
  expect(summary.notes).toEqual(["보내기 보류 중 · 이 PC의 변경은 보류를 풀면 보냄", "태블릿 변경 2개 · 이 PC에 아직 없는 항목을 기다림"]);
});
