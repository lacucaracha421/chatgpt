import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CommandPalette } from "./CommandPalette";
import { artistEntries, noteTitleEntries, workEntries } from "./findData";
import { findGroups, matchedSpans, readRecent } from "./findModel";
import { placeEntries, type NavigationEntry } from "./navigationEntries";
import type { CollectionSummary } from "../library/types";
import type { ArtistSummary } from "../artists/types";
import { PrivacyProvider } from "../privacy/PrivacyContext";

let testNumber = 0;
const nextKey = () => `find-test-${testNumber++}`;
afterEach(() => { cleanup(); vi.restoreAllMocks(); });
const row = (id: string, group: NavigationEntry["group"], label = "별과 " + id): NavigationEntry => ({ id, group, label, icon: null, run: vi.fn() });
function data(onNavigate = vi.fn()) {
  return [
    ...workEntries(["game", "manga", "movie", "av"].map(type => ({ id: type, name: "별과 " + type, type, originalTitle: null, coverAssetId: "cover" } as CollectionSummary)), onNavigate),
    ...artistEntries([{ id: "artist:a", label: "별과 작가", keys: [], assetCount: 10, hidden: false, coverAssetIds: ["avatar"] } as unknown as ArtistSummary], onNavigate),
    ...noteTitleEntries([{ id: "n", title: "별과 메모", type: "secret", deleted: false }], onNavigate),
    ...placeEntries({ classifications: [{ id: "f", name: "별과 폴더", kind: "root", parentId: null, colorKey: null, iconKey: null }],
      albums: [{ id: "a", name: "별과 앨범", parentId: null, colorKey: null, iconKey: null }] }, "", { kind: "home" }, onNavigate),
    row("screen", "go"), row("command", "action"),
  ];
}

describe("device name search", () => {
  it("groups every kind in order, filters scopes, and matches Korean initials", () => {
    const entries = data();
    expect(findGroups(entries, "ㅂㄱ", "전체", []).map(group => group.group)).toEqual(["best", "work", "place", "artist", "note", "menu"]);
    for (const [scope, group] of [["작품", "work"], ["작가", "artist"], ["메모", "note"], ["폴더·캐릭터", "place"], ["메뉴", "menu"]] as const) {
      expect(findGroups(entries, "별과", scope, []).every(result => result.group === "best" || result.group === group)).toBe(true);
    }
    expect(matchedSpans("은하 별과 바다", "ㅂㄱ").filter(span => span.matched).map(span => span.text)).toEqual(["별과"]);
  });
  it("projects titles only, including protected notes, excluding deleted and internal month notes", () => {
    const notes = [
      { id: "text", title: "ordinary", body: "body-only", deleted: false },
      { id: "secret", title: "protected", fields: [{ value: "password" }], type: "secret", deleted: false },
      { id: "concealed", title: "hidden title", body: "hidden body", concealed: true, deleted: false },
      { id: "deleted", title: "deleted", deleted: true },
      { id: "month", title: "month", type: "ledger-month", deleted: false },
      { id: "day-memos", title: "달력 메모 2026-10", type: "checklist", deleted: false },
    ];
    const entries = noteTitleEntries(notes, vi.fn());
    expect(entries.map(entry => entry.id)).toEqual(["note-text", "note-secret", "note-concealed"]);
    for (const query of ["body-only", "password", "hidden body"]) expect(findGroups(entries, query, "전체", [])).toEqual([]);
    expect(JSON.stringify(entries)).not.toMatch(/body-only|password|hidden body/);
  });
  it.each([
    ["work-game", { kind: "collection", collectionId: "game" }],
    ["work-manga", { kind: "collection", collectionId: "manga" }],
    ["work-movie", { kind: "collection", collectionId: "movie" }],
    ["work-av", { kind: "collection", collectionId: "av" }],
    ["artist-artist:a", { kind: "creator", creatorKey: "artist:a" }],
    ["note-n", { kind: "notes", noteId: "n" }],
    ["place-folder-f", { kind: "classification", classificationId: "f" }],
    ["place-album-a", { kind: "album", albumId: "a" }],
  ])("opens %s with Enter and records a recent ID", async (id, destination) => {
    const user = userEvent.setup();
    const navigate = vi.fn(); const close = vi.fn(); const key = nextKey();
    const entries = data(navigate).filter(entry => entry.id === id);
    render(<CommandPalette open onClose={close} entries={entries} recentKey={key} />);
    await user.type(screen.getByRole("combobox"), "ㅂㄱ");
    await user.keyboard("{Enter}");
    expect(navigate).toHaveBeenCalledWith(destination);
    expect(close).toHaveBeenCalledOnce();
    expect(readRecent(key)).toEqual([id]);
  });
  it("runs commands, preserves Escape and ignores composing keys", async () => {
    const user = userEvent.setup(); const command = row("cmd", "action"); const close = vi.fn();
    render(<CommandPalette open onClose={close} entries={[command]} recentKey={nextKey()} />);
    await user.type(screen.getByRole("combobox"), "별과");
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Enter", keyCode: 229 });
    expect(command.run).not.toHaveBeenCalled();
    await user.keyboard("{Enter}"); expect(command.run).toHaveBeenCalledOnce();
    await user.keyboard("{Escape}"); expect(close).toHaveBeenCalledTimes(2);
  });
  it("shows a truthful empty state and keeps thumbnails out of privacy mode", async () => {
    const user = userEvent.setup();
    const tree = (privacy: boolean) => <PrivacyProvider privacyMode={privacy} setPrivacyMode={vi.fn()}><CommandPalette open onClose={vi.fn()} entries={data()} recentKey="privacy-test" /></PrivacyProvider>;
    const { rerender } = render(tree(false));
    expect(screen.getByText("최근 항목 없음")).toBeVisible();
    await user.type(screen.getByRole("combobox"), "별과");
    expect(document.querySelector(".command-palette img")).not.toBeNull();
    rerender(tree(true));
    expect(document.querySelector(".command-palette img")).toBeNull();
    await user.clear(screen.getByRole("combobox")); await user.type(screen.getByRole("combobox"), "없는이름");
    expect(screen.getByText("검색 결과 없음")).toBeVisible();
  });
});
