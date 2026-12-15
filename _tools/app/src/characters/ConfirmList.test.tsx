import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, it, onTestFinished, vi } from "vitest";
import type { AssetSummary, ClassificationEntry } from "../library/types";
import type { CharacterTarget } from "./api";
import { BackNavigationProvider } from "../shared/navigation/BackNavigation";
import { ConfirmList, previewEdge } from "./ConfirmList";
import { PrivacyProvider } from "../privacy/PrivacyContext";
import { confirmSourceFor, shadowItem } from "./confirmTestKit";
import { readConfirmItems, type ConfirmScope } from "./confirmClient";
import type { TaggerDecisionApi, TaggerReviewItem } from "./taggerReviewClient";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

const classifications = [
  { id: "series", parentId: null, name: "백합" },
  { id: "child", parentId: "series", name: "캐릭터 자료" },
  { id: "other", parentId: null, name: "다른 폴더" },
] as ClassificationEntry[];
const target = (id: string, name: string, references: string[] = []) => ({ id, seriesClassificationId: "series", displayName: name, thumbnailAssetId: null, enabled: true, manualOnly: false,
  references: references.map((assetId, slot) => ({ slot, assetId, assetHash: `h-${assetId}`, status: "ready" })) }) as unknown as CharacterTarget;
const targets = [target("hina", "히나", ["r1", "r2"]), target("kisaki", "키사키")];

/** The asset id of a `/preview/<id>/<edge>` image. */
const previewId = (image: HTMLImageElement) => image.src.split("/").slice(-2)[0];

function mockDecode() {
  const descriptor = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, "decode");
  const decode = vi.fn<() => Promise<void>>().mockResolvedValue();
  Object.defineProperty(HTMLImageElement.prototype, "decode", { configurable: true, value: decode });
  onTestFinished(() => {
    if (descriptor) Object.defineProperty(HTMLImageElement.prototype, "decode", descriptor);
    else delete (HTMLImageElement.prototype as { decode?: unknown }).decode;
  });
  return decode;
}

function asset(id: string): AssetSummary {
  return { id, originalName: `${id}.png`, title: null, byteSize: 1, width: 100, height: 120, collectedAt: "2026-09-27T00:00:00Z",
    favorite: false, sourceUrl: null, sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null,
    importBatchId: null, originalModifiedAt: null, media: { kind: "image" } as never };
}
function tagItem(id: string, reason: "recommendation" | "veto" = "recommendation", targetId = "hina", scores: [number, number] = [0.91, 0.94]): TaggerReviewItem {
  return { asset: asset(id), seriesId: "series", targetId, targetName: targetId === "hina" ? "히나" : "키사키", targetFingerprint: `fp-${targetId}`,
    evidence: { source: "tagger", reason, pixaiScore: scores[0], canaryScore: scores[1] } };
}

function singleFixture(lists: { tags?: TaggerReviewItem[]; candidates?: ReturnType<typeof shadowItem>[]; doubtful?: ReturnType<typeof shadowItem>[]; folders?: Record<string, string[]> } = {}, scope?: ConfirmScope,
  shared?: { sources: ReturnType<typeof confirmSourceFor>; targets: CharacterTarget[] }) {
  const sources = shared?.sources ?? confirmSourceFor({ tagger: async () => lists.tags ?? [], candidates: lists.candidates, doubtful: lists.doubtful });
  const decisions: TaggerDecisionApi = {
    decide: vi.fn(async () => 1), decideBatch: vi.fn(async () => 1), move: vi.fn(async () => 1),
    classifications: vi.fn(async (id: string) => lists.folders?.[id] ?? ["child"]),
  };
  const onClose = vi.fn(), onChanged = vi.fn();
  render(<BackNavigationProvider><ConfirmList sources={sources} decisions={decisions} targets={shared?.targets ?? targets} classifications={classifications} scope={scope} onClose={onClose} onChanged={onChanged} /></BackNavigationProvider>);
  return { sources, decisions, onClose, onChanged };
}
const request = (targetId: string, assetId: string, decision: string) => ({ targetId, expectedFingerprint: `fp-${targetId}`, assetIds: [assetId], decision, baselineFingerprint: null, scanId: null });
const withBox = (id: string, targetId = "hina") => { const row = tagItem(id, "recommendation", targetId); row.crop = { box: [0.1, 0.2, 0.6, 0.8], distance: 0.3 }; return row; };
/** One-at-a-time judgments are stored in the background, after a short idle (about a second) or when enough have piled up. */
const stored = (assertion: () => void) => waitFor(assertion, { timeout: 3000 });
it("decodes the next three review copies in retained elements and advances without remounting them", async () => {
  const decode = mockDecode();
  singleFixture({ tags: ["t1", "t2", "t3", "t4", "t5"].map(id => tagItem(id)) });
  await screen.findByLabelText("확인 정보");
  const originals = () => [...document.querySelectorAll<HTMLImageElement>('.confirm-list__stage img[src*="/preview/"]')];
  expect(originals().map(image => previewId(image))).toEqual(["t1", "t2", "t3", "t4"]);
  const next = originals()[1]!;
  await act(async () => { for (const image of originals()) fireEvent.load(image); });
  expect(decode).toHaveBeenCalledTimes(4);
  expect(next).not.toHaveClass("confirm-list__image--pending");
  expect(next.closest("figure")).toHaveAttribute("aria-hidden", "true");
  await userEvent.setup().click(screen.getByRole("button", { name: /^맞음/ }));
  expect(screen.getByRole("img", { name: /^t2\.png/ })).toBeInTheDocument();
  expect(originals()[0]).toBe(next);
  expect(next.closest("figure")).not.toHaveAttribute("aria-hidden");
  expect(originals().map(image => previewId(image))).toEqual(["t2", "t3", "t4", "t5"]);
});

it("holds the thumbnail in the same frame until the review copy finishes decoding; a refused copy falls back to the original", async () => {
  let finish!: () => void;
  mockDecode().mockImplementation(() => new Promise<void>(resolve => { finish = resolve; }));
  singleFixture({ tags: [tagItem("t1")] });
  await screen.findByLabelText("확인 정보");
  const frame = document.querySelector(".confirm-list__frame")!;
  const thumbnail = frame.querySelector('img[src*="/thumbnail/"]')!;
  const original = frame.querySelector('img[src*="/preview/"]')!;
  fireEvent.load(original);
  expect(original).toHaveClass("confirm-list__image--pending");
  expect(thumbnail).toBeInTheDocument();
  await act(async () => finish());
  expect(original).not.toHaveClass("confirm-list__image--pending");
  expect(frame.querySelector('img[src*="/thumbnail/"]')).toBe(thumbnail);
  fireEvent.error(original);
  const asset = frame.querySelector('img[src*="/asset/"]')!;
  expect(asset).toBeInTheDocument();
  expect(asset).toBe(original);
  fireEvent.error(asset);
  expect(frame.querySelector('img[src*="/asset/"]')).toBeNull();
  expect(thumbnail).toBeInTheDocument();
  expect(screen.getByRole("status")).toHaveTextContent("축소 이미지 표시");
});

it("asks for a review-size copy by stage size and loads the original only on a click or F", async () => {
  mockDecode();
  singleFixture({ tags: ["t1", "t2"].map(id => tagItem(id)) });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  const urls = () => [...document.querySelectorAll<HTMLImageElement>('.confirm-list__stage img[src*="/preview/"]')].map(image => image.src);
  expect(urls().every(url => url.endsWith("/1600"))).toBe(true);
  expect(document.querySelectorAll('.confirm-list__stage img[src*="/asset/"]')).toHaveLength(0);
  // A click on the current image loads its original in place, above the review copy.
  await user.click(document.querySelector(".confirm-list__figure:not(.confirm-list__figure--preload) .confirm-list__frame")!);
  const originals = () => [...document.querySelectorAll<HTMLImageElement>('.confirm-list__stage img[src*="/asset/"]')];
  expect(originals().map(image => image.src.split("/").pop())).toEqual(["t1"]);
  expect(originals()[0]).toHaveClass("confirm-list__image--pending");
  expect(document.querySelector('.confirm-list__figure:not(.confirm-list__figure--preload) img[src*="/preview/"]')).not.toBeNull();
  // The next image is back to its review copy; F loads that one's original.
  await user.click(screen.getByRole("button", { name: /^맞음/ }));
  expect(originals()).toHaveLength(0);
  await user.keyboard("f");
  expect(originals().map(image => image.src.split("/").pop())).toEqual(["t2"]);
});

it("picks the review-copy size bucket from the stage size and pixel ratio", () => {
  expect(previewEdge(1100, 1)).toBe(1280);
  expect(previewEdge(1500, 1)).toBe(1600);
  expect(previewEdge(1200, 1.5)).toBe(2048);
  expect(previewEdge(5000, 2)).toBe(2048);
  expect(previewEdge(800, 0)).toBe(1280);
});

it("does not prepare images or person boxes when privacy masks the images", async () => {
  const sources = confirmSourceFor({ tagger: async () => [withBox("t1"), withBox("t2")] });
  const tree = (privacyMode: boolean) => <ConfirmList sources={sources} targets={targets} classifications={classifications} privacyMode={privacyMode} onClose={vi.fn()} />;
  const view = render(tree(true));
  await screen.findByLabelText("확인 정보");
  expect(document.querySelectorAll('.confirm-list__stage img[src*="/preview/"]')).toHaveLength(0);
  expect(screen.queryByRole("img", { name: "히나 감지 영역" })).toBeNull();
  view.rerender(tree(false));
  expect(document.querySelectorAll('.confirm-list__stage img[src*="/preview/"]')).toHaveLength(2);
  view.rerender(tree(true));
  expect(document.querySelectorAll('.confirm-list__stage img[src*="/preview/"]')).toHaveLength(0);
});

it("does not prepare images with unknown or filtered ratings", async () => {
  const sources = confirmSourceFor({ tagger: async () => [tagItem("t1"), tagItem("t2")] });
  render(<PrivacyProvider privacyMode={false} setPrivacyMode={vi.fn()} nsfwFilter>
    <ConfirmList sources={sources} targets={targets} classifications={classifications} onClose={vi.fn()} />
  </PrivacyProvider>);
  await screen.findByLabelText("확인 정보");
  expect(document.querySelectorAll('.confirm-list__stage img[src*="/preview/"]')).toHaveLength(0);
});

it("holds the selected image during reload, keeps it if present, otherwise selects the first", async () => {
  const { sources } = singleFixture({ tags: [tagItem("t1"), tagItem("t2")] });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("s");
  let finish!: (rows: TaggerReviewItem[]) => void;
  sources.tagger.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  fireEvent.focus(window);
  expect(screen.getByRole("img", { name: /^t2\.png/ })).toBeInTheDocument();
  await act(async () => finish([tagItem("t1"), tagItem("t2")]));
  expect(screen.getByRole("img", { name: /^t2\.png/ })).toBeInTheDocument();
  sources.tagger.mockResolvedValueOnce([tagItem("t1")]);
  fireEvent.focus(window);
  await waitFor(() => expect(screen.getByRole("img", { name: /^t1\.png/ })).toBeInTheDocument());
});

it("pauses repeated decisions at a character change until Enter starts the next character", async () => {
  const { decisions, onChanged } = singleFixture({ candidates: [shadowItem("c1", "hina", "히나"), shadowItem("c2", "kisaki", "키사키", { verdict: "recommended" })] });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await screen.findByRole("heading", { level: 3, name: "히나?" });
  await user.keyboard("{ArrowRight}");
  const start = await screen.findByRole("button", { name: /키사키 확인 시작/ });
  await user.keyboard("dasx");
  expect(start).toHaveFocus();
  expect(screen.queryByLabelText("확인 정보")).toBeNull();
  await user.keyboard("{Enter}");
  fireEvent.keyDown(document.activeElement!, { key: "ArrowRight", repeat: true });
  expect(await screen.findByRole("heading", { level: 3, name: "키사키?" })).toBeInTheDocument();
  await stored(() => expect(decisions.decide).toHaveBeenCalledWith(request("hina", "c1", "accepted")));
  await stored(() => expect(onChanged).toHaveBeenCalledTimes(1));
  await user.keyboard("a");
  await stored(() => expect(decisions.decide).toHaveBeenLastCalledWith(request("kisaki", "c2", "rejected")));
  expect(await screen.findByRole("heading", { name: "확인할 항목이 없습니다" })).toBeInTheDocument();
  expect(decisions.move).not.toHaveBeenCalled();
});

it("keeps 맞음 · 위치 틀림 for images that carry a person box, and stores it as membership only", async () => {
  const { decisions } = singleFixture({ tags: [withBox("w1"), tagItem("w2")] });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  expect(await screen.findByRole("img", { name: "히나 감지 영역" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /맞음 · 위치 틀림/ })).toBeInTheDocument();
  await user.keyboard("{ArrowUp}");
  await stored(() => expect(decisions.decide).toHaveBeenCalledWith(request("hina", "w1", "accepted_wrong_region")));
  // The next image has no box: the action is not offered.
  expect(await screen.findByRole("img", { name: /^w2\.png/ })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: /^맞음 · 위치 틀림/ })).not.toBeInTheDocument();
});

it("moves a tag-listed image outside the series in when judged 맞음 alone, and cannot undo that", async () => {
  const { decisions } = singleFixture({ tags: [tagItem("o1")], folders: { o1: ["other"] } });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  expect(await screen.findByText(/폴더 밖/)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /^맞음/ }));
  await waitFor(() => expect(decisions.move).toHaveBeenCalledWith("hina", "fp-hina", ["o1"], true));
  expect(decisions.decide).not.toHaveBeenCalled();
  expect(await screen.findByRole("heading", { name: "확인할 항목이 없습니다" })).toBeInTheDocument();
  await waitFor(() => expect(screen.queryByRole("button", { name: /되돌리기/ })).not.toBeInTheDocument());
});

it("rejects alone without moving, even outside the series", async () => {
  const { decisions } = singleFixture({ tags: [tagItem("o2")], folders: { o2: ["other"] } });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.click(await screen.findByRole("button", { name: /^아님/ }));
  await waitFor(() => expect(decisions.decide).toHaveBeenCalledWith(request("hina", "o2", "rejected")));
  expect(decisions.move).not.toHaveBeenCalled();
});

it("excludes a correct cameo without moving the file or counting it as wrong, and supports undo", async () => {
  const { decisions } = singleFixture({ tags: [tagItem("cameo")], folders: { cameo: ["other"] } }, hinaScope);
  const user = userEvent.setup();
  await user.click(await screen.findByRole("button", { name: /맞지만 분류 제외/ }));
  await stored(() => expect(decisions.decide).toHaveBeenCalledWith(request("hina", "cameo", "classification_excluded")));
  expect(decisions.move).not.toHaveBeenCalled();
  expect(await screen.findByText("맞음 0 · 아님 0 · 분류 제외 1")).toBeInTheDocument();
  await user.keyboard("z");
  await stored(() => expect(decisions.decide).toHaveBeenLastCalledWith(request("hina", "cameo", "cleared")));
  expect(await screen.findByRole("heading", { level: 3, name: "히나?" })).toBeInTheDocument();
});

it("skips to the next image in the single view and undoes the last judgment", async () => {
  const { decisions } = singleFixture({ candidates: [shadowItem("c1", "hina", "히나"), shadowItem("c2", "hina", "히나")] });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.click(await screen.findByRole("button", { name: /건너뛰기/ }));
  expect(decisions.decide).not.toHaveBeenCalled();
  expect(screen.getByRole("img", { name: /^c2\.png/ })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /^맞음/ }));
  await stored(() => expect(decisions.decide).toHaveBeenCalledWith(request("hina", "c2", "accepted")));
  await user.click(await screen.findByRole("button", { name: /되돌리기: 히나 맞음/ }));
  await waitFor(() => expect(decisions.decide).toHaveBeenLastCalledWith(request("hina", "c2", "cleared")));
  expect(await screen.findByRole("img", { name: /^c2\.png/ })).toBeInTheDocument();
});

it("keeps the item and shows the native error when a single judgment is refused", async () => {
  const { decisions } = singleFixture({ candidates: [shadowItem("c1", "hina", "히나")] });
  vi.mocked(decisions.decide).mockRejectedValueOnce({ code: "invalid_character_request", message: "시리즈 폴더 안의 지원되는 자산을 선택해 주세요." });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.click(await screen.findByRole("button", { name: /^맞음/ }));
  expect(await screen.findByRole("alert")).toHaveTextContent("시리즈 폴더 안의 지원되는 자산을 선택해 주세요.");
  expect(screen.getByRole("img", { name: /^c1\.png/ })).toBeInTheDocument();
});

const hinaRows = (count: number) => Array.from({ length: count }, (_, index) => shadowItem(`c${index + 1}`, "hina", "히나"));


it("advances at once on every judgment and stores three in a row as one batch", async () => {
  const { decisions, onChanged } = singleFixture({ candidates: hinaRows(4) });
  const user = userEvent.setup();
  expect(await screen.findByRole("img", { name: /^c1\.png/ })).toBeInTheDocument();
  await user.keyboard("ddd");
  expect(screen.getByRole("img", { name: /^c4\.png/ })).toBeInTheDocument();
  expect(screen.getByRole("dialog", { name: "확인" })).toHaveTextContent(/남은 항목\s*1/);
  expect(decisions.decide).not.toHaveBeenCalled();
  expect(decisions.decideBatch).not.toHaveBeenCalled();
  expect(onChanged).not.toHaveBeenCalled();
  await stored(() => expect(decisions.decideBatch).toHaveBeenCalledTimes(1));
  expect(vi.mocked(decisions.decideBatch).mock.calls[0]![0]).toEqual([request("hina", "c1", "accepted"), request("hina", "c2", "accepted"), request("hina", "c3", "accepted")]);
  expect(decisions.decide).not.toHaveBeenCalled();
  await stored(() => expect(onChanged).toHaveBeenCalledTimes(1));
  expect(screen.getByRole("img", { name: /^c4\.png/ })).toBeInTheDocument();
});

it("keeps advancing while an earlier batch is still being stored", async () => {
  const { decisions } = singleFixture({ candidates: hinaRows(8) });
  let release: () => void = () => undefined;
  vi.mocked(decisions.decideBatch).mockImplementation(() => new Promise<number>(resolve => { release = () => resolve(1); }));
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("ddddd");
  await waitFor(() => expect(decisions.decideBatch).toHaveBeenCalledTimes(1));
  expect(vi.mocked(decisions.decideBatch).mock.calls[0]![0]).toHaveLength(5);
  await user.keyboard("dd");
  expect(screen.getByRole("img", { name: /^c8\.png/ })).toBeInTheDocument();
  await act(async () => release());
});

it("does not wait for the folder lookup of a tag-listed image before showing the next one", async () => {
  const { decisions } = singleFixture({ tags: Array.from({ length: 7 }, (_, index) => tagItem(`o${index + 1}`)) });
  vi.mocked(decisions.classifications).mockImplementation(() => new Promise<string[]>(() => undefined));
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("dddddd");
  expect(screen.getByRole("img", { name: /^o7\.png/ })).toBeInTheDocument();
  expect(decisions.move).not.toHaveBeenCalled();
});

it("takes a judgment still waiting out of the queue on undo, without any server call", async () => {
  const { decisions, onClose } = singleFixture({ candidates: hinaRows(3) });
  const user = userEvent.setup();
  expect(await screen.findByRole("img", { name: /^c1\.png/ })).toBeInTheDocument();
  await user.keyboard("d");
  expect(screen.getByRole("img", { name: /^c2\.png/ })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /되돌리기: 히나 맞음/ }));
  expect(screen.getByRole("img", { name: /^c1\.png/ })).toBeInTheDocument();
  expect(screen.getByRole("dialog", { name: "확인" })).toHaveTextContent(/남은 항목\s*3/);
  // Closing sends nothing: the undone judgment is gone from the queue.
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(decisions.decide).not.toHaveBeenCalled();
  expect(decisions.decideBatch).not.toHaveBeenCalled();
});

it("puts a judgment that could not be stored back in the list with the count and the reason", async () => {
  const { decisions, onChanged } = singleFixture({ candidates: hinaRows(3) });
  vi.mocked(decisions.decideBatch).mockRejectedValueOnce(new Error("batch down"));
  vi.mocked(decisions.decide).mockImplementation(async request => {
    if (request.assetIds[0] === "c2") throw { code: "invalid_character_request", message: "시리즈 폴더 안의 지원되는 자산을 선택해 주세요." };
    return 1;
  });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("ddd");
  const alert = await screen.findByRole("alert");
  expect(alert).toHaveTextContent("시리즈 폴더 안의 지원되는 자산을 선택해 주세요.");
  expect(alert).toHaveTextContent("1장은 저장하지 못해 목록에 남겼습니다");
  expect(screen.getByRole("img", { name: /^c2\.png/ })).toBeInTheDocument();
  expect(screen.getByRole("dialog", { name: "확인" })).toHaveTextContent(/남은 항목\s*1/);
  expect(decisions.decide).toHaveBeenCalledTimes(3);
  expect(onChanged).toHaveBeenCalledTimes(1);
  // Judging it again stores it and clears the error line.
  vi.mocked(decisions.decide).mockResolvedValue(1);
  await user.keyboard("d");
  await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
  expect(decisions.decide).toHaveBeenLastCalledWith(request("hina", "c2", "accepted"));
});

it("stores what is still queued before closing, and closes after", async () => {
  const { decisions, onClose } = singleFixture({ candidates: hinaRows(3) });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("d");
  await user.keyboard("{Escape}");
  await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
  expect(decisions.decide).toHaveBeenCalledWith(request("hina", "c1", "accepted"));
  expect(vi.mocked(decisions.decide).mock.invocationCallOrder[0]).toBeLessThan(onClose.mock.invocationCallOrder[0]!);
});

it("stays open with the failed image in the list when closing cannot store a judgment", async () => {
  const { decisions, onClose } = singleFixture({ candidates: hinaRows(3) });
  vi.mocked(decisions.decide).mockRejectedValue(new Error("offline"));
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("d");
  await user.keyboard("{Escape}");
  expect(await screen.findByRole("alert")).toHaveTextContent("1장은 저장하지 못해 목록에 남겼습니다");
  expect(onClose).not.toHaveBeenCalled();
  expect(screen.getByRole("dialog", { name: "확인" })).toHaveTextContent(/남은 항목\s*3/);
});

it("stores what is still queued when the screen is removed without closing", async () => {
  const { decisions } = singleFixture({ candidates: hinaRows(3) });
  await screen.findByLabelText("확인 정보");
  await userEvent.setup().keyboard("d");
  cleanup();
  await waitFor(() => expect(decisions.decide).toHaveBeenCalledWith(request("hina", "c1", "accepted")));
});

it("limits both the list and its reads to the scope", async () => {
  const { sources } = singleFixture({
    tags: [tagItem("t1"), tagItem("t2", "recommendation", "kisaki")],
    candidates: [shadowItem("c1", "hina", "히나"), shadowItem("c2", "kisaki", "키사키")],
  }, { series: { id: "series", name: "백합" }, target: { id: "kisaki", name: "키사키" } });
  await screen.findByRole("heading", { name: "키사키?" });
  expect(screen.getByRole("dialog")).toHaveTextContent(/남은 항목\s*2/);
  expect(screen.getByText("백합 › 키사키")).toHaveClass("confirm-list__scope");
  expect(sources.shadow.page).toHaveBeenCalledWith(expect.objectContaining({ seriesId: "series" }));
});

it("lists what could be read and says which list could not", async () => {
  const sources = confirmSourceFor({ candidates: [shadowItem("c1", "hina", "히나")] });
  sources.tagger.mockRejectedValue(new Error("down"));
  render(<ConfirmList sources={sources} targets={targets} classifications={classifications} onClose={vi.fn()} />);
  await screen.findByLabelText("확인 정보");
  expect(screen.getByText(/태그 추천 목록을 읽지 못했습니다/)).toBeInTheDocument();
});

it("shows the empty state, without an apply button, when nothing waits", async () => {
  singleFixture();
  expect(await screen.findByRole("heading", { name: "확인할 항목이 없습니다" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "모두 맞음" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "새로고침" }).closest(".confirm-list__empty-block")).not.toBeNull();
});

const hinaScope: ConfirmScope = { series: { id: "series", name: "백합" }, target: { id: "hina", name: "히나" } };

it("continues within deferred review and saves its judgment in the background", async () => {
  const { decisions } = await completionFixture([shadowItem("h1", "hina", "히나", { folded: true }), shadowItem("f1", "kisaki", "키사키", { folded: true })], { ...hinaScope, deferred: true });
  await screen.findByLabelText("확인 정보");
  const user = userEvent.setup();
  await user.keyboard("d");
  await user.click(await screen.findByRole("button", { name: /다음: 키사키/ }));
  expect(screen.getByRole("img", { name: /^f1\.png/ })).toBeInTheDocument();
  await user.keyboard("d");
  await stored(() => expect(decisions.decide).toHaveBeenCalledWith(request("kisaki", "f1", "accepted")));
});

/** The overview already made this full read before opening the scoped dialog. */
async function completionFixture(candidates = [shadowItem("h1", "hina", "히나")], scope: ConfirmScope = hinaScope,
  configure?: (sources: ReturnType<typeof confirmSourceFor>) => void) {
  const reviewTargets = [...targets, target("azusa", "아즈사"), { ...target("other-character", "다른 캐릭터"), seriesClassificationId: "other" }];
  const sources = confirmSourceFor({ candidates });
  const originalPage = sources.shadow.page.getMockImplementation()!;
  sources.shadow.page.mockImplementation(async query => {
    const page = await originalPage(query);
    const seriesId = (query as typeof query & { seriesId?: string }).seriesId;
    return { ...page, items: page.items.filter(item => !seriesId || reviewTargets.find(target => target.id === item.targetId)?.seriesClassificationId === seriesId) };
  });
  await readConfirmItems(sources, {}, reviewTargets);
  sources.shadow.page.mockClear();
  sources.tagger.mockClear();
  configure?.(sources);
  return singleFixture({}, scope, { sources, targets: reviewTargets });
}

it("shows a compact scoped done block with this session's tally and Enter to close when all are done", async () => {
  const { onClose } = await completionFixture([shadowItem("h1", "hina", "히나"), shadowItem("h2", "hina", "히나")]);
  await screen.findByLabelText("확인 정보");
  const user = userEvent.setup();
  await user.keyboard("da");
  expect(await screen.findByRole("heading", { name: "히나 확인 끝" })).toBeInTheDocument();
  const block = document.querySelector(".confirm-list__empty-block")! as HTMLElement;
  expect(within(block).getByText("맞음 1 · 아님 1")).toBeInTheDocument();
  expect(within(block).getByText("모두 확인했습니다")).toBeInTheDocument();
  expect(within(block).getByRole("button", { name: /닫기 Enter/ })).toBeInTheDocument();
  expect(within(block).getByRole("button", { name: /되돌리기: 히나 아님 Z/ })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "새로고침" })).not.toBeInTheDocument();
  await user.keyboard("{Enter}");
  expect(onClose).toHaveBeenCalledTimes(1);
});

it("prefetches at three remaining and shows the next character synchronously with the same decoded preview elements and no click-time read", async () => {
  mockDecode();
  const { sources } = await completionFixture([
    ...[1, 2, 3, 4].map(id => shadowItem(`h${id}`, "hina", "히나")),
    ...[1, 2, 3, 4].map(id => shadowItem(`k${id}`, "kisaki", "키사키")),
  ]);
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  expect(sources.tagger).toHaveBeenCalledTimes(1);
  await user.keyboard("d");
  const previews = () => [...document.querySelectorAll<HTMLImageElement>('.confirm-list__stage img[src*="/preview/"]')]
    .filter(image => previewId(image)?.startsWith("k"));
  await waitFor(() => expect(previews()).toHaveLength(3));
  const first = previews()[0]!;
  expect(previews().map(previewId)).toEqual(["k1", "k2", "k3"]);
  expect(previews().every(image => image.src.endsWith("/1600"))).toBe(true);
  await act(async () => { for (const image of previews()) fireEvent.load(image); });
  expect(first).not.toHaveClass("confirm-list__image--pending");
  await user.keyboard("ddd");
  expect(screen.getByRole("heading", { name: "히나 확인 끝" })).toBeInTheDocument();
  expect(first).toBeInTheDocument();
  const reads = sources.tagger.mock.calls.length;
  const pages = sources.shadow.page.mock.calls.length;
  fireEvent.click(screen.getByRole("button", { name: /다음: 키사키/ }));
  expect(screen.getByRole("img", { name: /^k1\.png/ })).toBeInTheDocument();
  expect(previews()[0]).toBe(first);
  expect(first.closest("figure")).not.toHaveAttribute("aria-hidden");
  expect(first).not.toHaveClass("confirm-list__image--pending");
  expect(sources.tagger).toHaveBeenCalledTimes(reads);
  expect(sources.shadow.page).toHaveBeenCalledTimes(pages);
  await act(async () => {});
  expect(sources.tagger).toHaveBeenCalledTimes(reads);
});

it("shows an older prefetched list immediately while refreshing silently and retaining it on a failed refresh", async () => {
  const { sources } = await completionFixture([shadowItem("h1", "hina", "히나"), shadowItem("k1", "kisaki", "키사키")]);
  await screen.findByLabelText("확인 정보");
  await userEvent.setup().keyboard("d");
  const now = Date.now();
  vi.spyOn(Date, "now").mockReturnValue(now + 6000);
  let release!: () => void;
  sources.tagger.mockImplementationOnce(() => new Promise(resolve => { release = () => resolve([]); }));
  sources.shadow.page.mockRejectedValueOnce(new Error("offline"));
  const reads = sources.tagger.mock.calls.length;
  fireEvent.click(screen.getByRole("button", { name: /다음: 키사키/ }));
  expect(screen.getByRole("img", { name: /^k1\.png/ })).toBeInTheDocument();
  expect(sources.tagger).toHaveBeenCalledTimes(reads + 1);
  expect(screen.queryByText("불러오는 중…")).not.toBeInTheDocument();
  await act(async () => release());
  expect(screen.getByRole("img", { name: /^k1\.png/ })).toBeInTheDocument();
});

it("refreshes a fresh cached next scope when the mobile inbound counter has moved", async () => {
  const inboundStatus = vi.fn(async () => ({ applied: 0 }));
  const { sources } = await completionFixture([shadowItem("h1", "hina", "히나"), shadowItem("k1", "kisaki", "키사키")], hinaScope,
    sources => { Object.assign(sources.shadow, { inboundStatus }); });
  await screen.findByLabelText("확인 정보");
  await userEvent.setup().keyboard("d");
  inboundStatus.mockResolvedValue({ applied: 1 });
  await waitFor(() => expect(inboundStatus).toHaveBeenCalledTimes(2), { timeout: 2000 });
  await waitFor(() => expect(screen.getByRole("button", { name: /다음: 키사키/ })).toBeEnabled());
  const reads = sources.tagger.mock.calls.length;
  fireEvent.click(screen.getByRole("button", { name: /다음: 키사키/ }));
  expect(screen.getByRole("img", { name: /^k1\.png/ })).toBeInTheDocument();
  expect(sources.tagger).toHaveBeenCalledTimes(reads + 1);
});

it("keeps prefetched next-character previews masked under privacy mode", async () => {
  const sources = confirmSourceFor({ candidates: [shadowItem("h1", "hina", "히나"), shadowItem("k1", "kisaki", "키사키")] });
  await readConfirmItems(sources, {}, targets);
  render(<ConfirmList sources={sources} scope={hinaScope} targets={targets} classifications={classifications} privacyMode onClose={vi.fn()}
    decisions={{ decide: vi.fn(async () => 1) } as unknown as TaggerDecisionApi} />);
  await screen.findByLabelText("확인 정보");
  await waitFor(() => expect(document.querySelectorAll('.confirm-list__stage figure')).toHaveLength(2));
  expect(document.querySelectorAll('.confirm-list__stage img[src*="/preview/"]')).toHaveLength(0);
  await userEvent.setup().keyboard("d{Enter}");
  expect(screen.getByRole("heading", { name: "키사키?" })).toBeInTheDocument();
  expect(document.querySelectorAll('.confirm-list__stage img[src*="/preview/"]')).toHaveLength(0);
});

it("continues in place in overview order, same series first and then other series, using Enter", async () => {
  const releases: (() => void)[] = [];
  let page!: ReturnType<ReturnType<typeof confirmSourceFor>["shadow"]["page"]["getMockImplementation"]>;
  const { sources, onClose } = await completionFixture([
    shadowItem("h1", "hina", "히나"), shadowItem("a1", "azusa", "아즈사"),
    shadowItem("k1", "kisaki", "키사키"), shadowItem("k2", "kisaki", "키사키"),
    ...[1, 2, 3].map(id => shadowItem(`o${id}`, "other-character", "다른 캐릭터")),
  ], hinaScope, sources => {
    page = sources.shadow.page.getMockImplementation()!;
    sources.shadow.page.mockImplementation(query => sources.shadow.page.mock.calls.length <= 2
      ? page!(query) : new Promise(resolve => { releases.push(() => { void page!(query).then(resolve); }); }));
  });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("d");
  expect(await screen.findByRole("button", { name: "다음: 키사키 · 2장 Enter" })).toBeInTheDocument();
  const dialog = screen.getByRole("dialog", { name: "확인" });
  // Hold both shadow lists; the completed content must remain until both arrive.
  await user.keyboard("{Enter}");
  expect(screen.getByRole("heading", { name: "히나 확인 끝" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /다음: 키사키/ })).toBeDisabled();
  expect(screen.queryByText("불러오는 중…")).not.toBeInTheDocument();
  expect(sources.shadow.page).toHaveBeenCalledTimes(4);
  sources.shadow.page.mockImplementation(page!);
  await act(async () => { for (const finish of releases) finish(); });
  expect(await screen.findByRole("img", { name: /^k1\.png/ })).toBeInTheDocument();
  expect(screen.getByRole("dialog", { name: "확인" })).toBe(dialog);
  expect(onClose).not.toHaveBeenCalled();
  // The unfinished prefetch is shared by the fallback instead of reading it twice.
  expect(sources.shadow.page.mock.calls.filter(query => !(query[0] as { seriesId?: string }).seriesId)).toHaveLength(0);
  await user.keyboard("dd");
  expect(await screen.findByRole("heading", { name: "키사키 확인 끝" })).toBeInTheDocument();
  expect(screen.getByText("맞음 2 · 아님 0")).toBeInTheDocument(); // This character only, not the earlier 히나 judgment.
  await user.click(screen.getByRole("button", { name: "다음: 아즈사 · 1장 Enter" }));
  expect(await screen.findByRole("img", { name: /^a1\.png/ })).toBeInTheDocument();
  await user.keyboard("d");
  await screen.findByRole("heading", { name: "아즈사 확인 끝" });
  await user.click(screen.getByRole("button", { name: "다음: 다른 캐릭터 · 3장 Enter" }));
  expect(await screen.findByRole("img", { name: /^o1\.png/ })).toBeInTheDocument();
  expect(screen.getByText("다른 폴더 › 다른 캐릭터")).toBeInTheDocument();
  expect(sources.shadow.page).toHaveBeenLastCalledWith(expect.objectContaining({ seriesId: "other" }));
  expect(sources.counts).not.toHaveBeenCalled();
});

it("undoes from done with Z, opens the restored item alone and removes its judgment from the tally", async () => {
  const { decisions, onClose } = await completionFixture();
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("d");
  await screen.findByRole("heading", { name: "히나 확인 끝" });
  await user.keyboard("z");
  expect(await screen.findByRole("img", { name: /^h1\.png/ })).toBeInTheDocument();
  expect(decisions.decide).toHaveBeenLastCalledWith(request("hina", "h1", "cleared"));
  await user.keyboard("a");
  expect(await screen.findByText("맞음 0 · 아님 1")).toBeInTheDocument();
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledTimes(1);
});

it("names a completed series and keeps Esc and secondary close when another series waits", async () => {
  const { onClose } = await completionFixture([shadowItem("h1", "hina", "히나"), shadowItem("o1", "other-character", "다른 캐릭터")], { series: hinaScope.series });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("d");
  expect(await screen.findByRole("heading", { name: "백합 확인 끝" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "닫기 Esc" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "다음: 다른 캐릭터 · 1장 Enter" })).toBeInTheDocument();
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledTimes(1);
});

it("keeps the done block and its undo after a next-scope read fails, and can retry", async () => {
  const { sources } = await completionFixture([shadowItem("h1", "hina", "히나"), shadowItem("k1", "kisaki", "키사키")], hinaScope, sources => {
    const page = sources.shadow.page.getMockImplementation()!;
    sources.shadow.page.mockImplementation(query => sources.shadow.page.mock.calls.length === 3
      ? Promise.reject(new Error("prefetch offline")) : page(query));
  });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("d");
  const next = await screen.findByRole("button", { name: /다음: 키사키/ });
  sources.shadow.page.mockRejectedValueOnce(new Error("offline"));
  await user.click(next);
  expect(await screen.findByRole("alert")).toHaveTextContent("다음 확인 목록을 읽지 못했습니다");
  expect(screen.getByRole("heading", { name: "히나 확인 끝" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /되돌리기: 히나 맞음/ })).toBeInTheDocument();
  await waitFor(() => expect(next).toBeEnabled());
  await user.click(next);
  expect(await screen.findByRole("img", { name: /^k1\.png/ })).toBeInTheDocument();
});

it("lets Enter activate a focused secondary close button instead of continuing", async () => {
  const { onClose } = await completionFixture([shadowItem("h1", "hina", "히나"), shadowItem("k1", "kisaki", "키사키")]);
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  await user.keyboard("d");
  const close = await screen.findByRole("button", { name: "닫기 Esc" });
  close.focus();
  await user.keyboard("{Enter}");
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(screen.getByRole("heading", { name: "히나 확인 끝" })).toBeInTheDocument();
});

it("does not claim global completion without an overview read", async () => {
  singleFixture({ candidates: [shadowItem("h1", "hina", "히나")] }, hinaScope);
  await screen.findByLabelText("확인 정보");
  await userEvent.setup().keyboard("d");
  expect(await screen.findByRole("heading", { name: "히나 확인 끝" })).toBeInTheDocument();
  expect(screen.getByText("이 범위의 확인을 마쳤습니다")).toBeInTheDocument();
  expect(screen.queryByText("모두 확인했습니다")).not.toBeInTheDocument();
});

it("keeps extra matches separate, shows the person and saves only the user's judgments", async () => {
  const sources = confirmSourceFor({
    candidates: [shadowItem("ordinary", "hina", "히나")],
    verification: [
      shadowItem("extra", "hina", "히나", { verdict: "recommended", localHint: "bothChecks", verificationBox: [0.1, 0.2, 0.7, 0.9] }),
      shadowItem("next", "kisaki", "키사키", { verdict: "recommended", localHint: "personal" }),
      shadowItem("head", "kisaki", "키사키", { verdict: "recommended", localHint: "headAgreement", verificationBox: [0.1, 0.2, 0.7, 0.9] }),
    ],
  });
  const { decisions } = singleFixture({}, { verification: true }, { sources, targets });
  const user = userEvent.setup();
  await screen.findByLabelText("확인 정보");
  expect(screen.getByLabelText("히나 감지 영역")).toBeInTheDocument();
  expect(sources.tagger).not.toHaveBeenCalled();
  expect(decisions.decideBatch).not.toHaveBeenCalled();
  await user.keyboard("{ArrowRight}");
  await user.click(await screen.findByRole("button", { name: /키사키 확인 시작/ }));
  expect(screen.getByRole("heading", { name: "키사키?" })).toBeInTheDocument();
  await user.keyboard("{ArrowLeft}");
  expect(screen.getByLabelText("키사키 감지 영역")).toBeInTheDocument();
  await user.keyboard("{ArrowRight}");
  expect(await screen.findByText("우선 확인 완료")).toBeInTheDocument();
  await waitFor(() => expect(decisions.decideBatch).toHaveBeenCalledWith([
    request("hina", "extra", "accepted"), request("kisaki", "next", "rejected"),
    request("kisaki", "head", "accepted"),
  ]));
});
