import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CharacterSuggestionsOverview } from "./CharacterSuggestions";
import { SUGGESTION_FILTERS_KEY } from "./suggestionFilters";
import { SuggestionDialog } from "./SuggestionDialog";
import { type Suggestion, type SuggestionApi, type SuggestionDetail } from "./client";
import type { CharacterTarget } from "../api";
import type { ClassificationEntry } from "../../library/types";

const suggestion: Suggestion = { tag: "isolde_(reverse:1999)", imageCount: 8, sampleAssetIds: ["a0", "a1", "a2", "a3"], seriesId: "series", seriesName: "리버스", insideCount: 7 };

const target: CharacterTarget = { id: "existing", displayName: "기존 캐릭터", seriesClassificationId: "series", linkedClassificationId: null, enabled: true, manualOnly: false, ready: false, references: [], revision: 2, fingerprint: "fingerprint" };
const detail: SuggestionDetail = { previewToken: "snapshot", referenceIds: ["a4", "a0", "a1", "a2", "a3"], images: Array.from({ length: 8 }, (_, i) => ({ assetId: `a${i}`, assetHash: `h${i}`, pixaiScore: .99 - i * .01, insideSeries: i < 7, solo: i === 4 || i === 6 })) };
const folders = [{ id: "series", parentId: null, name: "리버스", kind: "root", assetCount: 8, iconKey: null, colorKey: null }] as ClassificationEntry[];
const api = (): SuggestionApi => ({ previewRegistration: vi.fn().mockResolvedValue({ imageCount: 0, otherSeries: false }), list: vi.fn().mockResolvedValue([suggestion]), detail: vi.fn().mockResolvedValue(detail), ignored: vi.fn().mockResolvedValue([]), ignore: vi.fn().mockResolvedValue(undefined), register: vi.fn().mockResolvedValue({ target, queuedCount: 3 }), merge: vi.fn().mockResolvedValue({ target, queuedCount: 8 }), context: vi.fn().mockResolvedValue({ targets: [target], folders }), groups: vi.fn().mockResolvedValue([]) });
const dialog = (client: SuggestionApi, mode: "register" | "merge" = "register", row = suggestion, onSaved = vi.fn()) => render(<SuggestionDialog suggestion={row} mode={mode} privacyMode={false} api={client} onClose={vi.fn()} onSaved={onSaved} />);

beforeEach(() => localStorage.removeItem(SUGGESTION_FILTERS_KEY));
afterEach(() => { cleanup(); vi.useRealTimers(); });
const chooseFromMenu = async (card: string, item: string) => {
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: `${card} 더 보기` }));
  await user.click(await screen.findByRole("menuitem", { name: item }));
};

it("keeps a dismissed suggestion dismissed after a remount at the same data revision", async () => {
  const client = api();
  const tree = () => <CharacterSuggestionsOverview version={0} privacyMode={false} api={client} />;
  const first = render(tree());
  await screen.findByText("이졸데");
  vi.mocked(client.list).mockResolvedValue([]);
  vi.mocked(client.ignored).mockResolvedValue([{ tag: suggestion.tag, ignoredAt: "now" }]);
  await chooseFromMenu("이졸데", "무시");
  await screen.findByRole("button", { name: "무시 목록 1" });
  first.unmount();
  render(tree());
  expect(screen.queryByText("이졸데")).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "무시 목록 1" })).toBeInTheDocument();
  expect(client.list).toHaveBeenCalledTimes(2);
});

describe("character suggestions", () => {
  it("ignores permanently through the API and restores from the undo list", async () => {
    const client = api();
    render(<CharacterSuggestionsOverview version={0} privacyMode={false} api={client} />);
    await screen.findByText("이졸데");
    vi.mocked(client.list).mockResolvedValue([]);
    vi.mocked(client.ignored).mockResolvedValue([{ tag: suggestion.tag, ignoredAt: "now" }]);
    await chooseFromMenu("이졸데", "무시");
    await waitFor(() => expect(client.ignore).toHaveBeenCalledWith(suggestion.tag, true));
    fireEvent.click(await screen.findByRole("button", { name: "무시 목록 1" }));
    vi.mocked(client.list).mockResolvedValue([suggestion]); vi.mocked(client.ignored).mockResolvedValue([]);
    fireEvent.click(screen.getByRole("button", { name: "되돌리기" }));
    await waitFor(() => expect(client.ignore).toHaveBeenCalledWith(suggestion.tag, false));
    expect(await screen.findByText("무시한 제안 없음")).toBeInTheDocument();
  });
  it("opens the shared registration dialog from the overview", async () => {
    render(<CharacterSuggestionsOverview version={0} privacyMode={false} api={api()} />);
    fireEvent.click(await screen.findByRole("button", { name: "캐릭터로 등록" }));
    expect(await screen.findByRole("dialog", { name: "새 캐릭터 등록" })).toBeInTheDocument();
    expect(await screen.findByDisplayValue("이졸데")).toBeInTheDocument();
  });
  it("requires a folder before preselecting references for a folderless suggestion", async () => {
    const client = api(); dialog(client, "register", { ...suggestion, seriesId: null });
    expect(screen.getByRole("button", { name: "캐릭터 만들기" })).toBeDisabled();
    await waitFor(() => expect(screen.getByRole("combobox", { name: "시리즈 폴더" })).not.toBeDisabled());
    expect(client.detail).not.toHaveBeenCalled();
    fireEvent.change(screen.getByRole("combobox", { name: "시리즈 폴더" }), { target: { value: "series" } });
    expect(await screen.findByRole("button", { name: "a4 크게 보기" })).toBeInTheDocument();
    expect(client.detail).toHaveBeenCalledWith(suggestion.tag, "series");
  });
  it("keeps slots and previews private", async () => {
    render(<SuggestionDialog suggestion={suggestion} mode="register" privacyMode api={api()} onClose={vi.fn()} onSaved={vi.fn()} />);
    fireEvent.click(await screen.findByRole("button", { name: "a4 크게 보기" }));
    expect(screen.getByText("프라이버시 모드")).toBeInTheDocument();
    expect(document.querySelector(".character-suggestion-dialog img")).toBeNull();
  });
  it("merges with the chosen target fingerprint and tag linking enabled", async () => {
    const client = api(); dialog(client, "merge");
    fireEvent.click(await screen.findByRole("radio"));
    await waitFor(() => expect(screen.getByRole("button", { name: "선택한 캐릭터에 합치기" })).not.toBeDisabled());
    fireEvent.click(screen.getByRole("button", { name: "선택한 캐릭터에 합치기" }));
    await waitFor(() => expect(client.merge).toHaveBeenCalledWith({ tag: suggestion.tag, targetId: target.id, expectedFingerprint: "fingerprint", previewToken: "snapshot", linkTag: true }));
  });
  it("keeps a failed save open with a preview reload action", async () => {
    const client = api(); vi.mocked(client.register).mockRejectedValue(new Error("stale")); dialog(client);
    await screen.findByRole("button", { name: "a0 크게 보기" });
    await waitFor(() => expect(screen.getByRole("button", { name: "캐릭터 만들기" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "캐릭터 만들기" }));
    expect(await screen.findByRole("alert")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "다시 시도" })).toBeEnabled());
    fireEvent.click(screen.getByRole("button", { name: "다시 시도" }));
    await waitFor(() => expect(client.detail).toHaveBeenCalledTimes(2), { timeout: 5000 });
  }, 15000);
  it("does not render private thumbnails", async () => {
    render(<CharacterSuggestionsOverview version={0} privacyMode api={api()} />);
    await screen.findByText("이졸데");
    expect(document.querySelector(".character-suggestions img")).toBeNull();
  });
});
