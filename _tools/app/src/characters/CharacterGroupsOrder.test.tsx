import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import * as tauriCore from "@tauri-apps/api/core";
import { ContextMenu } from "../shared/ui/ContextMenu";
import { CharacterGroups } from "./CharacterGroups";
import { fixtureTarget } from "./characterFixtures";
import type { CharacterTarget } from "./api";

vi.mock("@tauri-apps/api/core", { spy: true });

// A finished carry swallows the next click for 100 ms (cleared by a timer that fake timers never run): spend it here.
afterEach(() => { window.dispatchEvent(new MouseEvent("click")); cleanup(); vi.mocked(tauriCore.invoke).mockReset(); vi.restoreAllMocks(); });
beforeEach(() => { vi.mocked(tauriCore.invoke).mockResolvedValue(undefined); });

const people = (...ids: string[]) => ids.map(id => fixtureTarget(id, id.toUpperCase()));
const groups = [
  { id: "g1", name: "그룹 이름", revision: 3, targetIds: ["a", "b"] },
  { id: "g2", name: "둘째", revision: 1, targetIds: ["c"] },
];

type Overrides = Partial<React.ComponentProps<typeof CharacterGroups>>;
function setup(overrides: Overrides = {}, members: CharacterTarget[] = people("a", "b", "c", "d", "e")) {
  const reorderGroups = vi.fn().mockResolvedValue(undefined);
  const reorderCharacters = vi.fn().mockResolvedValue(undefined);
  const changed = vi.fn(), openGroup = vi.fn();
  const ui = (list: CharacterTarget[], extra: Overrides = {}) => <CharacterGroups seriesId="series" members={list} groups={groups} onReorderGroups={reorderGroups} onReorderCharacters={reorderCharacters} onGroupsChanged={changed} onOpenGroup={openGroup} {...overrides} {...extra}>
    {(visible, shelf) => <>{visible.map(target => <ContextMenu key={target.id} items={shelf.menuItems(target, false)}>
      <article className="series-character folder-shelf__card" {...shelf.cardProps(target.id)}><button className="series-character__open" aria-label={`${target.displayName} 열기`}>{target.displayName}</button></article>
    </ContextMenu>)}</>}
  </CharacterGroups>;
  const view = render(ui(members));
  return { ...view, reorderGroups, reorderCharacters, changed, openGroup, ui };
}
const labels = () => screen.getAllByRole("menuitem").map(item => item.textContent);

it("puts a character into a chosen group as its last member and offers 되돌리기 once", async () => {
  const { reorderCharacters, changed } = setup();
  const user = userEvent.setup();
  fireEvent.contextMenu(screen.getByRole("button", { name: "D 열기" }));
  await user.click(screen.getByRole("menuitem", { name: /그룹에 넣기/ }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "그룹 이름" }));
  await waitFor(() => expect(reorderCharacters).toHaveBeenCalledWith("series", "g1", ["a", "b", "d"]));
  expect(tauriCore.invoke).toHaveBeenCalledWith("save_character_group", { request: { id: "g1", seriesId: "series", expectedRevision: 3, name: "그룹 이름", targetIds: ["a", "b", "d"], delete: false } });
  expect(changed).toHaveBeenCalled();
  expect(await screen.findByText("그룹 이름에 넣음")).toBeVisible();
  vi.mocked(tauriCore.invoke).mockClear();
  reorderCharacters.mockClear();
  await user.click(screen.getByRole("button", { name: "되돌리기" }));
  await waitFor(() => expect(reorderCharacters).toHaveBeenCalledWith("series", null, ["d", "e"]));
  expect(tauriCore.invoke).toHaveBeenCalledWith("save_character_group", { request: expect.objectContaining({ id: "g1", targetIds: ["a", "b"] }) });
  expect(reorderCharacters).toHaveBeenCalledWith("series", "g1", ["a", "b"]);
  expect(screen.queryByText("그룹 이름에 넣음")).not.toBeInTheDocument();
});

it("takes a character out of the group view's menu and offers 되돌리기", async () => {
  const { reorderCharacters, changed } = setup({ activeGroupId: "g1" });
  const user = userEvent.setup();
  fireEvent.contextMenu(screen.getByRole("button", { name: "A 열기" }));
  expect(labels()).toEqual(["앞으로Alt+←", "뒤로Alt+→", "맨 앞으로", "맨 뒤로", "그룹 이름에서 빼기"]);
  await user.click(screen.getByRole("menuitem", { name: "그룹 이름에서 빼기" }));
  await waitFor(() => expect(reorderCharacters).toHaveBeenCalledWith("series", null, ["d", "e", "a"]));
  expect(tauriCore.invoke).toHaveBeenCalledWith("save_character_group", { request: expect.objectContaining({ id: "g1", targetIds: ["b"], expectedRevision: 3 }) });
  expect(changed).toHaveBeenCalled();
  expect(await screen.findByText("그룹 이름에서 뺌")).toBeVisible();
  reorderCharacters.mockClear();
  await user.click(screen.getByRole("button", { name: "되돌리기" }));
  await waitFor(() => expect(reorderCharacters).toHaveBeenCalledWith("series", null, ["d", "e"]));
  expect(reorderCharacters).toHaveBeenCalledWith("series", "g1", ["a", "b"]);
});

it("shows a failed put-in as a message and leaves no 되돌리기", async () => {
  const { changed } = setup();
  vi.mocked(tauriCore.invoke).mockRejectedValue(new Error("그룹이 바뀌었습니다."));
  fireEvent.contextMenu(screen.getByRole("button", { name: "D 열기" }));
  await userEvent.click(screen.getByRole("menuitem", { name: /그룹에 넣기/ }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "둘째" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("그룹이 바뀌었습니다.");
  expect(screen.queryByRole("button", { name: "되돌리기" })).not.toBeInTheDocument();
  expect(changed).toHaveBeenCalled();
});

it("offers a retry when storing the order fails", async () => {
  const { reorderCharacters } = setup();
  reorderCharacters.mockRejectedValueOnce(new Error("저장 실패"));
  fireEvent.contextMenu(screen.getByRole("button", { name: "D 열기" }));
  await userEvent.click(screen.getByRole("menuitem", { name: "뒤로" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("순서를 바꾸지 못했습니다");
  await userEvent.click(screen.getByRole("button", { name: "다시 시도" }));
  await waitFor(() => expect(reorderCharacters).toHaveBeenCalledTimes(2));
  expect(reorderCharacters).toHaveBeenLastCalledWith("series", null, ["e", "d"]);
  await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
});

// ---- The sub-folder band (registered series and plain folders) ----
const folderNames: Record<string, string> = { f1: "백합", f2: "레트로", f3: "기타 만화" };
function folderSetup(overrides: Overrides = {}) {
  const reorderFolders = vi.fn().mockResolvedValue(undefined);
  const result = setup({
    folderCards: ["f1", "f2", "f3"].map(id => <article key={id} className="series-character folder-shelf__card" data-order-id={id} data-order-kind="folder"><button className="series-character__open" aria-label={`${folderNames[id]} 폴더 열기`}>{folderNames[id]}</button></article>),
    folderOrder: { ids: ["f1", "f2", "f3"], names: folderNames, onReorder: reorderFolders },
    ...overrides,
  });
  return { ...result, reorderFolders };
}

/** Cards sit side by side, 100px apart, in a 800px shelf: groups, loose characters, then the three folders. */
function mockShelfBoxes() {
  const cards = [...document.querySelectorAll<HTMLElement>("[data-order-id]")];
  cards.forEach((card, index) => { card.getBoundingClientRect = () => new DOMRect(index * 100, 0, 100, 170); });
  cards[0]!.parentElement!.getBoundingClientRect = () => new DOMRect(0, 0, 800, 200);
  return cards;
}
function carryFolder(name: string, id: string, to: number) {
  const cards = mockShelfBoxes();
  const from = cards.findIndex(card => card.dataset.orderId === id) * 100 + 50;
  act(() => { screen.getByRole("button", { name }).dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, pointerType: "mouse", button: 0, clientX: from, clientY: 50 })); });
  act(() => { vi.advanceTimersByTime(250); });
  act(() => { document.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, pointerType: "mouse", clientX: to, clientY: 50 })); });
  return () => act(() => { document.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, pointerType: "mouse", clientX: to, clientY: 50 })); });
}

it("a sub-folder dropped over a group or the characters stays inside its own band", () => {
  vi.useFakeTimers();
  try {
    const { reorderFolders, reorderGroups, reorderCharacters } = folderSetup();
    // x=50 is the middle of the first group card: a character would be put in there, a folder never is.
    const drop = carryFolder("기타 만화 폴더 열기", "f3", 50);
    expect(screen.queryByText("그룹에 넣기")).not.toBeInTheDocument();
    drop();
    expect(reorderFolders).toHaveBeenCalledWith(["f3", "f1", "f2"]);
    expect(reorderGroups).not.toHaveBeenCalled();
    expect(reorderCharacters).not.toHaveBeenCalled();
    expect(tauriCore.invoke).not.toHaveBeenCalledWith("save_character_group", expect.anything());
  } finally { vi.useRealTimers(); }
});
