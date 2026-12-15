import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, expect, it, vi } from "vitest";
import { BackNavigationProvider } from "../shared/navigation/BackNavigation";
import type { CharacterTarget } from "./api";
import { ConfirmList } from "./ConfirmList";
import { ConfirmOverview } from "./ConfirmOverview";
import type { ConfirmScope } from "./confirmClient";
import { confirmSourceFor, shadowItem } from "./confirmTestKit";
import { suggestionApi, type Suggestion } from "./suggestions/client";
import type { TaggerDecisionApi } from "./taggerReviewClient";

vi.mock("@tauri-apps/api/core", async importOriginal => ({
  ...await importOriginal<typeof import("@tauri-apps/api/core")>(),
  invoke: vi.fn(async (command: string) => {
    if (command === "discovery_inbox") return { seeds: [], targets: [], decided: [] };
    if (command === "discover_characters") return { groups: [] };
    throw new Error(command);
  }),
}));

afterEach(() => { cleanup(); vi.restoreAllMocks(); vi.useRealTimers(); });

it("keeps the suggestion section intact while returning from a completed review", async () => {
  const list = vi.spyOn(suggestionApi, "list").mockResolvedValue([]);
  vi.spyOn(suggestionApi, "ignored").mockResolvedValue([]);
  const sources = confirmSourceFor({ candidates: [shadowItem("c1", "hina", "히나")] });
  const targets = [{ id: "hina", displayName: "히나", seriesClassificationId: "series", references: [] }] as unknown as CharacterTarget[];
  const decisions: TaggerDecisionApi = {
    decide: vi.fn().mockResolvedValue(1), decideBatch: vi.fn().mockResolvedValue(1),
    move: vi.fn().mockResolvedValue(1), classifications: vi.fn().mockResolvedValue(["series"]),
  };
  // Home keeps the overview mounted and increments its read version when the dialog closes.
  function ReviewScreen() {
    const [version, setVersion] = useState(0);
    const [saved, setSaved] = useState<ReadonlySet<string>>();
    const [scope, setScope] = useState<ConfirmScope | null>(null);
    return <BackNavigationProvider>
      <ConfirmOverview targets={targets} seriesName={() => "시리즈"} version={version} saved={saved} restricted={false} privacyMode={false}
        sources={sources} onBack={() => undefined} onOpen={setScope} />
      {scope && <ConfirmList scope={scope} targets={targets} classifications={[]} sources={sources} decisions={decisions}
        onClose={keys => { setSaved(keys); setScope(null); setVersion(value => value + 1); }} />}
    </BackNavigationProvider>;
  }
  render(<ReviewScreen />);
  const user = userEvent.setup();
  await user.click(screen.getByRole("radio", { name: /새 캐릭터 제안/ }));
  const empty = await screen.findByText("추천을 모두 확인했어요.");
  const section = screen.getByRole("region", { name: "새 캐릭터 제안" });
  await user.click(screen.getByRole("radio", { name: /분류 대기/ }));
  await user.click(await screen.findByRole("button", { name: "전체 확인" }));
  await screen.findByLabelText("확인 정보");
  let finish!: (rows: Suggestion[]) => void;
  list.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  let finishTags!: () => void;
  sources.tagger.mockImplementationOnce(() => new Promise(resolve => { finishTags = () => resolve([]); }));
  await user.click(screen.getByRole("button", { name: /^맞음/ }));
  await user.click(screen.getByRole("button", { name: "확인 닫기" }));
  expect(screen.queryByRole("dialog", { name: "확인" })).toBeNull();
  expect(decisions.decide).toHaveBeenCalled();
  expect(screen.getByText("확인할 항목이 없습니다.")).toBeInTheDocument();
  await act(async () => finishTags());
  expect(list).toHaveBeenCalledTimes(2);
  await user.click(screen.getByRole("radio", { name: /새 캐릭터 제안/ }));
  vi.useFakeTimers();
  await act(async () => { vi.advanceTimersByTime(1200); });
  expect(screen.getByRole("region", { name: "새 캐릭터 제안" })).toBe(section);
  expect(empty).toBeInTheDocument();
  expect(within(section).getByRole("status")).toBeEmptyDOMElement();
  await act(async () => finish([]));
  expect(empty).toBeInTheDocument();
  expect(within(section).getByRole("status")).toBeEmptyDOMElement();
});
