import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import type { CharacterTarget } from "./api";
import { ConfirmOverview } from "./ConfirmOverview";
import { confirmSourceFor, shadowItem } from "./confirmTestKit";
// A stand-in for the suggestion cards: its button is the moment a registration or merge has been stored.
vi.mock("./suggestions/CharacterSuggestions", () => ({
  CharacterSuggestionsOverview: ({ onSaved }: { onSaved?: (result: unknown) => void }) => <button type="button" onClick={() => onSaved?.({})}>제안 저장됨</button>,
}));
afterEach(() => { cleanup(); vi.useRealTimers(); });

const targets = [
  { id: "hina", seriesClassificationId: "series", displayName: "히나", thumbnailAssetId: null, references: [] },
  { id: "kisaki", seriesClassificationId: "series", displayName: "키사키", thumbnailAssetId: null, references: [] },
] as unknown as CharacterTarget[];

function mount(over: { restricted?: boolean } = {}) {
  const sources = confirmSourceFor({
    tagger: async () => [{ asset: { id: "t1", originalName: "t1.png", width: 1, height: 1 }, seriesId: "series", targetId: "kisaki", targetName: "키사키", targetFingerprint: "fp",
      evidence: { source: "tagger", reason: "veto", pixaiScore: 0.1, canaryScore: 0.1 } }] as never,
    candidates: [shadowItem("c1", "hina", "히나"), shadowItem("c2", "hina", "히나"), shadowItem("c3", "kisaki", "키사키")],
    doubtful: [shadowItem("d1", "hina", "히나", { verdict: "none" })],
  });
  const onOpen = vi.fn(), onBack = vi.fn();
  render(<ConfirmOverview sources={sources} targets={targets} seriesName={id => id === "series" ? "백합" : undefined} version={0} restricted={over.restricted ?? false} privacyMode={false} onBack={onBack} onOpen={onOpen} />);
  return { sources, onOpen, onBack };
}

it("counts candidates per series and character and opens the list for each scope", async () => {
  const { onOpen } = mount();
  const user = userEvent.setup();
  const series = await screen.findByRole("region", { name: "백합" });
  expect(series).toHaveTextContent("5건");
  const hina = within(series).getByRole("button", { name: "백합 › 히나 확인 3건" });
  expect(hina).toHaveTextContent("3건");
  expect(within(series).getByRole("button", { name: "백합 › 키사키 확인 2건" })).toHaveTextContent("2건");
  await user.click(hina);
  expect(onOpen).toHaveBeenLastCalledWith({ series: { id: "series", name: "백합" }, target: { id: "hina", name: "히나" } });
  await user.click(within(series).getByRole("button", { name: "백합 전체 확인 5건" }));
  expect(onOpen).toHaveBeenLastCalledWith({ series: { id: "series", name: "백합" } });
  await user.click(screen.getByRole("button", { name: "전체 확인" }));
  expect(onOpen).toHaveBeenLastCalledWith({});
  await user.click(screen.getByRole("button", { name: /우선 확인/ }));
  expect(onOpen).toHaveBeenLastCalledWith({ verification: true });
});

it("moves folded characters to one bottom section, keeps counted totals, and toggles and opens their rows", async () => {
  const sources = confirmSourceFor({
    candidates: [shadowItem("c1", "hina", "히나"), shadowItem("f1", "kisaki", "키사키", { folded: true }), shadowItem("f2", "kisaki", "키사키", { folded: true })],
    doubtful: [],
  });
  const onOpen = vi.fn();
  render(<ConfirmOverview sources={sources} targets={targets} seriesName={id => id === "series" ? "백합" : undefined} version={0} restricted={false} privacyMode={false} onBack={vi.fn()} onOpen={onOpen} />);
  const user = userEvent.setup();
  const series = await screen.findByRole("region", { name: "백합" });
  expect(series).toHaveTextContent("1건");
  expect(within(series).queryByRole("button", { name: /키사키/ })).toBeNull();
  expect(within(series).queryByRole("button", { name: /더 보기/ })).toBeNull();
  expect(screen.queryByText("확인할 항목이 없습니다.")).toBeNull();
  const learning = screen.getByRole("region", { name: "보류 후보" });
  expect(learning).toBe(learning.parentElement?.lastElementChild);
  const toggle = within(learning).getByRole("button", { name: "보류 후보 1명" });
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(within(learning).queryByRole("button", { name: /키사키/ })).toBeNull();
  await user.click(toggle);
  expect(toggle).toHaveAttribute("aria-expanded", "true");
  const folded = within(learning).getByRole("button", { name: "백합 › 키사키 확인 2건" });
  await user.click(folded);
  expect(onOpen).toHaveBeenLastCalledWith({ series: { id: "series", name: "백합" }, target: { id: "kisaki", name: "키사키" }, deferred: true });
  // Rows stay grouped at the bottom; the main series header already offers whole-series review.
  expect(screen.getAllByRole("button", { name: "백합 전체 확인 1건" })).toHaveLength(1);
  await user.click(toggle);
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(within(learning).queryByRole("button", { name: /키사키/ })).toBeNull();
  expect(learning.querySelector(".ui-fold")).toHaveAttribute("inert");
});
