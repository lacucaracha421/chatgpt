import { act, cleanup, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, vi } from "vitest";
import { useCallback, useState, type ComponentProps } from "react";
import { ReferenceCheckSlot, ReferenceRegionChoices, usableReferenceCount, useReferenceRegionInspection, withDraftChoices, type ReferenceRegionInspection, type ReferenceRequest, type ReferenceWorkflow } from "./ReferenceRegionChoices";
import type { CharacterApi, ReferenceInspection, ReferenceRegions } from "./api";
import { fixtureTarget } from "./characterFixtures";

afterEach(cleanup);

const multi = [[10, 20, 110, 220], [200, 40, 380, 520]] as [number, number, number, number][];

const inspection = (assetId: string, state: string, boxes: [number, number, number, number][] = [[10, 20, 110, 220]], automaticIndex: number | null = state === "automatic" ? 0 : null): ReferenceInspection =>
  ({ assetId, contentHash: `hash-${assetId}`, baselineFingerprint: "baseline", width: 400, height: 600, boxes,
    selectedIndex: null, suggestedIndex: null, automaticIndex, state });

const box = (assetId: string, bounds: [number, number, number, number]) => ({ contentHash: `hash-${assetId}`, baselineFingerprint: "baseline", bounds });

const needed = /^인물 선택 \d+$/;

/** The status slot and the chooser it opens, wired the way the character panel wires them. */
function Panel({ inspection, ...props }: Omit<ComponentProps<typeof ReferenceRegionChoices>, "request" | "inspection"> & { inspection: ReferenceRegionInspection }) {
  const [request, setRequest] = useState<ReferenceRequest | null>(null);
  const [workflow, setWorkflow] = useState<ReferenceWorkflow>(null);
  return <>
    <ReferenceCheckSlot inspection={inspection} active assetIds={props.assetIds} draftRegions={props.draftRegions} busy={false} expanded={workflow}
      onRequest={kind => setRequest(old => ({ kind, key: (old?.key ?? 0) + 1 }))} />
    <ReferenceRegionChoices {...props} inspection={inspection} request={request} onModeChange={setWorkflow} />
  </>;
}

/** Renders the slot and the section and exposes the draft they own. */
function Harness({ initial = {}, assetIds, respond, decisionApi }: {
  initial?: ReferenceRegions; assetIds: string[];
  respond: (ids: string[], regions: ReferenceRegions) => Promise<ReferenceInspection[]>;
  decisionApi?: Pick<CharacterApi, "targets" | "decide">;
  /** Both ways of owning the inspection reach the same section now; kept for the parametrised tests. */
  shared?: boolean;
}) {
  const [draft, setDraft] = useState<ReferenceRegions>(initial);
  const inspect = useCallback<NonNullable<CharacterApi["inspectReferenceRegions"]>>(
    (_series, _target, ids, regions) => respond(ids, regions ?? {}), [respond]);
  const inspection = useReferenceRegionInspection({ seriesId: "series", targetId: "hina", assetIds, draftRegions: draft, api: inspect });
  return <>
    <Panel assetIds={assetIds} draftRegions={draft} privacyMode={false} busy={false}
      inspection={inspection} decisionApi={decisionApi} onChange={setDraft} />
    <output aria-label="초안">{JSON.stringify(draft)}</output>
  </>;
}

/** Opens the crop list: from the slot when nothing is asked, otherwise through the opened shortfall workflow. */
async function openCorrection(user: ReturnType<typeof userEvent.setup>) {
  const entry = await screen.findByRole("button", { name: /^(인물 영역|인물 선택 \d+)$/ });
  const asked = needed.test(entry.textContent ?? "");
  await user.click(entry);
  if (asked) await user.click(await screen.findByRole("button", { name: "인물 영역 조정" }));
}

const draft = () => JSON.parse(screen.getByLabelText("초안").textContent ?? "{}") as ReferenceRegions;
const boxButtons = () => screen.queryAllByRole("button", { name: /인물 영역 \d+ 선택/ });
const six = ["a", "b", "c", "d", "e", "f"];

it("distinguishes saved choices, unsaved choices, automatic crops and unresolved or stale references", async () => {
  const manual = box("a", multi[1]);
  const unsaved = box("b", multi[0]);
  const stale = box("e", multi[0]);
  const rows = [
    { ...inspection("a", "selected", multi), selectedIndex: 1 },
    { ...inspection("b", "selected", multi), selectedIndex: 0 },
    inspection("c", "automatic", multi, 1),
    inspection("d", "needs_region", multi),
    inspection("e", "stale_region", multi),
  ];
  const onChange = vi.fn();
  render(<Panel assetIds={["a", "b", "c", "d", "e"]}
    draftRegions={{ a: manual, b: unsaved, e: stale }} savedRegions={{ a: manual, e: stale }}
    privacyMode={false} busy={false} inspection={{ inspections: rows, error: null }} onChange={onChange} />);
  const user = userEvent.setup();
  await openCorrection(user);
  expect(within(screen.getByRole("region", { name: "인물 영역 목록" })).getAllByRole("group")
    .map(card => card.getAttribute("aria-label")?.split(" · ")[0]))
    .toEqual(["레퍼런스 1", "레퍼런스 2", "레퍼런스 3", "레퍼런스 4", "레퍼런스 5"]);
  const savedCard = screen.getByRole("group", { name: "레퍼런스 1 · 직접 지정 · 저장됨" });
  expect(within(savedCard).getByText("직접 지정 · 저장됨")).toBeVisible();
  expect(savedCard.querySelector("rect")).toHaveAttribute("x", "200");
  expect(savedCard.querySelector("rect")).toHaveAttribute("width", "180");
  expect(screen.getByRole("group", { name: "레퍼런스 2 · 직접 지정 · 저장 전" })).toBeVisible();
  expect(screen.getByRole("group", { name: "레퍼런스 3 · 자동 확인" })).toBeVisible();
  const unresolved = screen.getByRole("group", { name: "레퍼런스 4 · 인물 확인 필요 · 미사용" });
  expect(unresolved.querySelector("rect")).toBeNull();
  expect(within(unresolved).getByText("인물 선택")).toBeVisible();
  const staleCard = screen.getByRole("group", { name: "레퍼런스 5 · 직접 지정 · 재확인 필요" });
  expect(staleCard.querySelector("rect")).toBeNull();
  expect(onChange).not.toHaveBeenCalled();

  await user.click(within(savedCard).getByRole("button"));
  expect(screen.getByRole("button", { name: "인물 영역 1 선택" })).toHaveAttribute("aria-pressed", "false");
  expect(screen.getByRole("button", { name: "인물 영역 2 선택" })).toHaveAttribute("aria-pressed", "true");
  expect(screen.getByText("직접 지정한 인물")).toBeVisible();
});

it("advances through every unresolved reference instead of alternating two", async () => {
  const ids = ["a", "b", "c", "d"];
  const api = vi.fn(async () => ids.map(id => inspection(id, "needs_region", multi)));
  const user = userEvent.setup();
  render(<Harness assetIds={ids} respond={api} />);
  await user.click(await screen.findByRole("button", { name: needed }));
  const current = () => screen.getByText(/^\d+\/\d+$/).textContent;
  const seen: (string | null)[] = [];
  for (let step = 0; step < 4; step += 1) {
    seen.push(current());
    await user.click(screen.getByRole("button", { name: "다음 이미지" }));
  }
  expect(new Set(seen).size).toBe(4);
  expect(current()).toBe(seen[0]);
});

it("reopens a stale saved binding for re-choice instead of replacing it silently", async () => {
  // The stored binding no longer matches the image and detector, so the native side reports
  // it stale. The user must re-choose; the region is never swapped behind their back.
  const api = vi.fn(async () => [inspection("a", "stale_region", multi), inspection("b", "single")]);
  const user = userEvent.setup();
  render(<Harness assetIds={["a", "b"]} initial={{ a: box("a", [10, 20, 110, 220]) }} respond={api} />);
  // A stale binding is unresolved even though the draft still holds an entry.
  const prompt = await screen.findByRole("button", { name: needed });
  expect(draft()).toEqual({ a: box("a", [10, 20, 110, 220]) });
  await user.click(prompt);
  await user.click(await screen.findByRole("button", { name: "인물 영역 2 선택" }));
  // Only the explicit choice replaces the stale binding.
  expect(draft()).toEqual({ a: box("a", [200, 40, 380, 520]) });
});

it("lets a chosen region be replaced through correction without offering to remove it", async () => {
  const api = vi.fn(async () => [inspection("a", "needs_region", multi), inspection("b", "single")]);
  const user = userEvent.setup();
  render(<Harness assetIds={["a", "b"]} initial={{ a: box("a", [10, 20, 110, 220]) }} respond={api} />);
  // The correction list appears only inside the correction workflow.
  await openCorrection(user);
  const summary = await screen.findByRole("region", { name: "인물 영역 목록" });
  expect(within(summary).queryByRole("button", { name: /해제/ })).not.toBeInTheDocument();
  await user.click(within(summary).getByRole("button", { name: "레퍼런스 1 인물 영역 변경" }));
  await user.click(await screen.findByRole("button", { name: "인물 영역 2 선택" }));
  expect(draft()).toEqual({ a: box("a", [200, 40, 380, 520]) });
});

it("does not reuse another character's inspection when references have the same IDs", async () => {
  const resolvers: ((rows: ReferenceInspection[]) => void)[] = [];
  const api = vi.fn(() => new Promise<ReferenceInspection[]>(resolve => { resolvers.push(resolve); }));
  const { result, rerender } = renderHook(({ targetId, revision }) => useReferenceRegionInspection({
    seriesId: "series", targetId, revision, assetIds: ["shared"], draftRegions: {}, api,
  }), { initialProps: { targetId: "first", revision: "1" } });
  rerender({ targetId: "second", revision: "1" });
  expect(result.current.inspections).toBeNull();
  await act(async () => { resolvers[1]!([inspection("shared", "single")]); });
  await act(async () => { resolvers[0]!([inspection("shared", "needs_region", multi)]); });
  expect(result.current.inspections?.[0]?.state).toBe("single");
  rerender({ targetId: "second", revision: "1" });
  expect(api).toHaveBeenCalledTimes(2);
  rerender({ targetId: "second", revision: "2" });
  expect(result.current.inspections).toBeNull();
  expect(api).toHaveBeenCalledTimes(3);
});

it("asks for a person on an image shared with another character even with six usable references", async () => {
  // The native inspection reports a detected person in a shared image as needs_region with a suggestion.
  const shared = (regions: ReferenceRegions) => regions.g ? { ...inspection("g", "selected", multi), selectedIndex: 1, otherCharacters: ["모모카"] }
    : { ...inspection("g", "needs_region", multi), suggestedIndex: 1, otherCharacters: ["모모카"] };
  const api = vi.fn(async (_ids: string[], regions: ReferenceRegions) => [...six.map(id => inspection(id, "single")), shared(regions)]);
  const user = userEvent.setup();
  render(<Harness assetIds={[...six, "g"]} respond={api} />);
  await user.click(await screen.findByRole("button", { name: needed }));
  expect(screen.getByText("다른 캐릭터(모모카) 이미지 · 인물 지정 필요")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "추천 영역 사용" }));
  await waitFor(() => expect(draft()).toEqual({ g: box("g", [200, 40, 380, 520]) }));
  // Once the chosen person is honoured nothing is required any more.
  await waitFor(() => expect(boxButtons()).toHaveLength(0));
  expect(screen.queryByRole("button", { name: needed })).not.toBeInTheDocument();
});

/** 다이아린 · 자오 (asset 6729c4fa): a 1482x2048 frame whose detection list ends with the whole frame. */
const frame = [[1014, 55, 1470, 972], [0, 0, 1482, 2048]] as [number, number, number, number][];
const sharedFrame = (state: string, extra: Partial<ReferenceInspection> = {}): ReferenceInspection =>
  ({ ...inspection("g", state, frame), width: 1482, height: 2048, suggestedIndex: 1, otherCharacters: ["자오"], ...extra });

it("never counts a whole-frame choice on another character's image as a usable person", () => {
  const row = sharedFrame("needs_region");
  const whole = box("g", frame[1]);
  // The draft the "추천 영역 사용" button would have made is refused by the save, so it is no choice.
  expect(withDraftChoices([row], { g: whole })[0]).toBe(row);
  expect(usableReferenceCount(withDraftChoices([row], { g: whole }))).toBe(0);
  // A real person box on the same image is a choice.
  expect(withDraftChoices([row], { g: box("g", frame[0]) })[0]).toMatchObject({ state: "selected", selectedIndex: 0 });
  // A native answer that still carries the whole frame as the chosen crop is not usable either.
  expect(usableReferenceCount([sharedFrame("selected", { selectedIndex: 1 })])).toBe(0);
  // An image nobody else owns may still use the whole frame.
  const own = { ...sharedFrame("selected", { selectedIndex: 1 }), otherCharacters: undefined };
  expect(usableReferenceCount([own])).toBe(1);
  expect(withDraftChoices([{ ...row, otherCharacters: undefined }], { g: whole })[0]).toMatchObject({ state: "selected", selectedIndex: 1 });
});

/** 다이아린 · 자오: 자오 is already registered on the first person of this image. */
const taken = (state: string, extra: Partial<ReferenceInspection> = {}): ReferenceInspection =>
  ({ ...inspection("g", state, multi), otherCharacters: ["자오"], takenBoxes: [{ index: 0, character: "자오", targetId: "zhao", source: "reference" }], ...extra });

it("never offers a taken box as the suggestion and never counts it as a chosen person", () => {
  const row = taken("needs_region", { suggestedIndex: 0 });
  expect(withDraftChoices([row], { g: box("g", multi[0]) })[0]).toBe(row);
  expect(withDraftChoices([row], { g: box("g", multi[1]) })[0]).toMatchObject({ state: "selected", selectedIndex: 1 });
  // A native answer whose chosen crop is the taken one is not usable either.
  expect(usableReferenceCount([taken("selected", { selectedIndex: 0 })])).toBe(0);
  expect(usableReferenceCount([taken("selected", { selectedIndex: 1 })])).toBe(1);
});

const acceptedHolder = () => taken("needs_region", {
  takenBoxes: [
    { index: 0, character: "자오", targetId: "zhao", source: "accepted" },
    { index: 1, character: "모모카", targetId: "momoka", source: "reference" },
  ],
});

it.each([false, true])("rejects an accepted holder and keeps the chooser while refreshing (shared inspection: %s)", async shared => {
  let finishDecision!: (count: number) => void;
  let finishInspection!: (rows: ReferenceInspection[]) => void;
  const api = vi.fn().mockResolvedValueOnce([acceptedHolder()])
    .mockImplementationOnce(() => new Promise<ReferenceInspection[]>(resolve => { finishInspection = resolve; }))
    .mockResolvedValue([taken("needs_region", { takenBoxes: [] })]);
  const decisionApi = {
    targets: vi.fn(async () => [fixtureTarget("zhao", "자오")]),
    decide: vi.fn(() => new Promise<number>(resolve => { finishDecision = resolve; })),
  };
  const user = userEvent.setup();
  render(<Harness assetIds={["g"]} respond={api} decisionApi={decisionApi} shared={shared} />);
  await user.click(await screen.findByRole("button", { name: needed }));
  expect(screen.queryByRole("button", { name: "모모카 아님" })).not.toBeInTheDocument();
  expect(screen.getByText("이미지의 인물이 모두 다른 캐릭터(자오, 모모카)로 등록돼 있어 사용할 수 없음")).toBeVisible();
  const reject = screen.getByRole("button", { name: "자오 아님" });
  const crop = screen.getByRole("button", { name: "인물 영역 1 · 자오 인물" });
  await user.click(reject);
  expect(reject).toBeDisabled();
  expect(reject).toHaveTextContent("자오 아님");
  await waitFor(() => expect(decisionApi.decide).toHaveBeenCalledWith({
    targetId: "zhao", expectedFingerprint: "fingerprint-zhao", assetIds: ["g"],
    decision: "rejected", baselineFingerprint: null, scanId: null,
  }));
  expect(api).toHaveBeenCalledTimes(1);
  await act(async () => finishDecision(1));
  await waitFor(() => expect(api).toHaveBeenCalledTimes(2));
  expect(screen.getByRole("button", { name: "인물 영역 1 · 자오 인물" })).toBe(crop);
  expect(screen.getByText("사용할 인물을 한 명 선택하세요")).toBeVisible();
  expect(reject).toBeDisabled();
  await act(async () => finishInspection([taken("needs_region", { takenBoxes: [
    { index: 1, character: "모모카", targetId: "momoka", source: "reference" },
  ] })]));
  await user.click(await screen.findByRole("button", { name: "인물 영역 1 선택" }));
  expect(draft()).toEqual({ g: box("g", multi[0]) });
  expect(decisionApi.decide).toHaveBeenCalledTimes(1);
});
