import { useState } from "react";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { CharacterRegistry, characterDraft } from "./CharacterRegistry";
import type { CharacterApi, CharacterTarget, ReferenceInspection, ReinforcementGhost } from "./api";
import type { ReferenceReinforcementState } from "./useReferenceReinforcement";

afterEach(cleanup);

it("distinguishes a saved manual region from an unsaved replacement", async () => {
  const bounds: [number, number, number, number] = [0, 0, 100, 300];
  const region = { contentHash: "hash", baselineFingerprint: "baseline", bounds };
  const target: CharacterTarget = {
    id: "character", displayName: "라라", seriesClassificationId: "series", linkedClassificationId: null,
    enabled: true, manualOnly: false, revision: 1, ready: false, fingerprint: "fingerprint",
    references: [{ slot: 0, assetId: "ref", assetHash: "hash", status: "ready", region }],
  };
  const inspect = vi.fn<NonNullable<CharacterApi["inspectReferenceRegions"]>>(async (_series, _target, _ids, regions = {}) => [{
    assetId: "ref", contentHash: "hash", baselineFingerprint: "baseline", width: 200, height: 300,
    boxes: [bounds, [100, 0, 200, 300]], state: "selected",
    selectedIndex: regions.ref.bounds[0] === 0 ? 0 : 1, automaticIndex: null, suggestedIndex: null,
  }]);
  const saved = vi.fn();
  function Editor() {
    const [draft, setDraft] = useState(() => characterDraft(target));
    return <><CharacterRegistry target={target} draft={draft} seriesId="series" api={{ inspectReferenceRegions: inspect }}
      privacyMode={false} busy={false} error={null} onChange={setDraft} onPick={() => {}} />
      <button type="button" onClick={() => saved(draft)}>저장</button></>;
  }
  const user = userEvent.setup();
  render(<Editor />);
  await user.click(await screen.findByRole("button", { name: "인물 영역" }));
  expect(screen.getByText("직접 지정 · 저장됨")).toBeVisible();
  await user.click(screen.getByRole("button", { name: "레퍼런스 1 인물 영역 변경" }));
  await user.click(screen.getByRole("button", { name: "인물 영역 2 선택" }));
  expect(await screen.findByText("직접 지정 · 저장 전")).toBeVisible();
  expect(saved).not.toHaveBeenCalled();
  await user.click(screen.getByRole("button", { name: "저장" }));
  expect(saved).toHaveBeenCalledWith(expect.objectContaining({
    referenceRegions: { ref: { ...region, bounds: [100, 0, 200, 300] } },
  }));
});

it("edits both reference sources in one list without saving inactive images or losing active additions", async () => {
  const target: CharacterTarget = {
    id: "character", displayName: "Character", seriesClassificationId: "series", linkedClassificationId: null,
    enabled: true, manualOnly: false, revision: 1, ready: true, fingerprint: "fingerprint",
    references: [{ slot: 0, assetId: "base", assetHash: "a", status: "ready" }, { slot: 1, assetId: "trash", assetHash: "b", status: "ineligible" }],
    learnedReferences: [{ slot: 0, assetId: "added", assetHash: "c", status: "ready" }],
  };
  const saved = vi.fn();
  function Editor() {
    const [draft, setDraft] = useState(() => characterDraft(target));
    return <><CharacterRegistry target={target} draft={draft} onChange={setDraft} privacyMode={false} busy={false} error={null}
      onPick={() => {}} onOpenReference={() => {}} />
      <button type="button" onClick={() => saved(draft.references)}>저장</button></>;
  }
  render(<Editor />);
  const user = userEvent.setup();
  const list = screen.getByRole("region", { name: "레퍼런스 목록" });
  expect(within(list).getAllByRole("button", { name: /레퍼런스 \d 원본 보기/ })).toHaveLength(2);
  await user.click(screen.getByRole("button", { name: "저장" }));
  expect(saved).toHaveBeenLastCalledWith(["base", "added"]);
  await user.click(within(list).getByRole("button", { name: "레퍼런스 1 제거" }));
  await user.click(screen.getByRole("button", { name: "저장" }));
  expect(saved).toHaveBeenLastCalledWith(["added"]);
  await user.click(within(list).getByRole("button", { name: "레퍼런스 1 제거" }));
  await user.click(screen.getByRole("button", { name: "저장" }));
  expect(saved).toHaveBeenLastCalledWith([]);
});

const readyTarget = (count: number): CharacterTarget => ({
  id: "character", displayName: "아스나", seriesClassificationId: "series", linkedClassificationId: null,
  enabled: true, manualOnly: false, revision: 1, ready: true, fingerprint: "fingerprint",
  references: Array.from({ length: count }, (_, slot) => ({ slot, assetId: `ref-${slot}`, assetHash: `hash-${slot}`, status: "ready" })),
});
const row = (assetId: string, extra: Partial<ReferenceInspection> = {}): ReferenceInspection => ({
  assetId, contentHash: `hash-${assetId.slice(4)}`, baselineFingerprint: "baseline", width: 200, height: 300,
  boxes: [[0, 0, 200, 300]], state: "single", selectedIndex: 0, automaticIndex: null, suggestedIndex: null, ...extra });
const two: [number, number, number, number][] = [[0, 0, 100, 300], [100, 0, 200, 300]];

it("marks a reference that needs a person with a person badge and an unusable one with a dimmed eye-slash badge", async () => {
  const target = readyTarget(5);
  const other = { otherCharacters: ["유이"], state: "needs_region", selectedIndex: null };
  const inspect = vi.fn(async (): Promise<ReferenceInspection[]> => [
    row("ref-0"),
    row("ref-1", { ...other, boxes: two }),
    row("ref-2", { ...other, boxes: [], state: "no_region" }),
    row("ref-3", { ...other, boxes: two, takenBoxes: two.map((_, index) => ({ index, character: "유이", targetId: "yui", source: "reference" as const })) }),
    row("ref-4"),
  ]);
  const view = render(<CharacterRegistry target={target} draft={characterDraft(target)} seriesId="series" api={{ inspectReferenceRegions: inspect }}
    privacyMode={false} busy={false} error={null} onChange={vi.fn()} onPick={vi.fn()} />);
  const tileOf = async (number: number) => (await screen.findByRole("button", { name: new RegExp(`레퍼런스 ${number} (크롭 확인|원본 보기)`) })).parentElement!;
  await screen.findByRole("button", { name: /^인물 선택 \d+$/ });
  const mark = (tile: HTMLElement) => tile.querySelector(".character-reference-tile__mark");
  expect(mark(await tileOf(1))).toBeNull();
  expect(mark(await tileOf(5))).toBeNull();
  // A person to choose: person icon; the full status stays in the tile's description.
  const person = await tileOf(2);
  expect(mark(person)).toHaveClass("ui-badge", "ui-badge--icon", "ui-badge--scrim");
  expect(person).not.toHaveClass("character-reference-tile--unusable");
  expect(within(person).getByRole("button", { name: "레퍼런스 2 크롭 확인" })).toHaveAttribute("aria-description", "다른 캐릭터(유이) 이미지 · 인물 지정 필요");
  // Nobody to choose (no person found, or every person belongs to another character): dimmed with an eye-slash badge.
  for (const number of [3, 4]) {
    const tile = await tileOf(number);
    expect(mark(tile)).toHaveClass("ui-badge--scrim");
    expect(tile).toHaveClass("character-reference-tile--unusable");
  }
  expect(view.container.querySelectorAll(".character-reference-tile__mark")).toHaveLength(3);
  expect(view.container.querySelector(".character-reference-tile__mark")?.textContent).toBe("");
});

/** Hosts the draft the way the series screen does, so a click on a suggestion shows up in the strip. */
function ReinforcedEditor({ target, reinforcement, onUndo = vi.fn(), onDraft }: {
  target: CharacterTarget; reinforcement: ReferenceReinforcementState; onUndo?: () => void; onDraft?: (draft: ReturnType<typeof characterDraft>) => void;
}) {
  const [draft, setDraft] = useState(() => characterDraft(target));
  onDraft?.(draft);
  return <CharacterRegistry target={target} draft={draft} privacyMode={false} busy={false} error={null}
    onChange={setDraft} onPick={vi.fn()} reinforcement={reinforcement} onUndoReinforcement={onUndo} />;
}
const reinforced = (extra: Partial<ReferenceReinforcementState> = {}): ReferenceReinforcementState =>
  ({ run: null, ghosts: [], dismissRun: vi.fn(), ...extra });
const ghost = (assetId: string, extra: Partial<ReinforcementGhost> = {}): ReinforcementGhost => ({ assetId, hash: `hash-${assetId}`, persons: 1, safe: false, ...extra });

it("adds every suggestion from the line, keeps the person choice for ones without a region, and never repeats a reference", async () => {
  const target = readyTarget(2);
  let latest!: ReturnType<typeof characterDraft>;
  render(<ReinforcedEditor target={target} onDraft={draft => { latest = draft; }}
    reinforcement={reinforced({ ghosts: [ghost("sug-1"), ghost("sug-2", { persons: 2 }), ghost("ref-0"), ghost("sug-3", { persons: null })] })} />);
  expect(screen.getByText("추천 3장")).toBeVisible();
  await userEvent.setup().click(screen.getByRole("button", { name: "모두 추가" }));
  expect(latest.references).toEqual(["ref-0", "ref-1", "sug-1", "sug-2", "sug-3"]);
  expect(latest.referenceRegions).toEqual({});
  expect(screen.queryByText(/추천 \d+장/)).not.toBeInTheDocument();
});

it("leaves safe suggestions to automatic reinforcement and adds only unsafe ghosts by hand", async () => {
  let latest!: ReturnType<typeof characterDraft>;
  render(<ReinforcedEditor target={readyTarget(5)} onDraft={draft => { latest = draft; }}
    reinforcement={reinforced({ ghosts: [ghost("safe", { safe: true }), ghost("multiple", { persons: 2 }), ghost("unknown", { persons: null }), ghost("near-duplicate")] })} />);
  expect(screen.getByText("추천 3장")).toBeVisible();
  await userEvent.setup().click(screen.getByRole("button", { name: "모두 추가" }));
  expect(latest.references).toEqual(["ref-0", "ref-1", "ref-2", "ref-3", "ref-4", "multiple", "unknown", "near-duplicate"]);
  expect(screen.queryByRole("button", { name: /추천 레퍼런스/ })).not.toBeInTheDocument();
});
