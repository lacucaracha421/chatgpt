import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ActivityList, resetActivityFold, useActivitySections } from "./ActivityList";
import type { ActivityItem, ActivitySections } from "./activityTimeline";
const job = (id: string, state: ActivityItem["state"] = "running"): ActivityItem => ({ id, kind: "import", label: id, state, done: 2 });
const sections = (overrides: Partial<ActivitySections> = {}): ActivitySections => ({ problems: [], running: [], waiting: [], recent: [], ...overrides });
afterEach(() => { cleanup(); resetActivityFold(); vi.useRealTimers(); vi.unstubAllGlobals(); });

it("orders problems, running, waiting and recent results in one list", () => {
  const { container } = render(<ActivityList sections={sections({ problems: [job("problem", "failed")], running: [job("active")], waiting: [job("queued", "queued")], recent: [job("finished", "done")] })} />);
  expect([...container.querySelectorAll('[role="group"]')].map(node => node.getAttribute("aria-label"))).toEqual(["문제", "진행 중", "대기"]);
  expect(screen.queryByText("finished")).not.toBeInTheDocument();
  act(() => screen.getByRole("button", { name: /최근 끝남/ }).click());
  expect(screen.getByRole("group", { name: "최근 끝남" })).toHaveTextContent("finished");
});

it("keeps an import result after eight seconds and expires it after one hour", () => {
  vi.useFakeTimers(); vi.setSystemTime(0);
  function Harness() { return <ActivityList sections={useActivitySections([job("import-result", "done")])} />; }
  render(<Harness />);
  act(() => screen.getByRole("button", { name: /최근 끝남/ }).click());
  act(() => vi.advanceTimersByTime(9000));
  expect(screen.getByText("import-result")).toBeVisible();
  act(() => vi.advanceTimersByTime(3_600_000));
  expect(screen.queryByRole("group", { name: "최근 끝남" })).not.toBeInTheDocument();
});
