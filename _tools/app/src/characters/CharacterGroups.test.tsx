import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { CharacterGroups } from "./CharacterGroups";
import { fixtureTarget } from "./characterFixtures";
import type { CharacterHubApi } from "./hubApi";

afterEach(cleanup);
const members = [fixtureTarget("a", "A"), fixtureTarget("b", "B"), fixtureTarget("c", "C")];
const groups = [{ id: "group", name: "그룹 이름", revision: 1, targetIds: ["a", "b"] }];
const children = () => null;

it("preserves refreshed manual order in group member tiles and preview descriptions", () => {
  const reordered = [members[1], members[2], members[0]].map((member, folderOrder) => ({ ...member, folderOrder }));
  const renderMembers = (page: typeof members) => <>{page.map(member => <button key={member.id}>{member.displayName}</button>)}</>;
  const view = render(<CharacterGroups seriesId="series" members={reordered} groups={groups}>{renderMembers}</CharacterGroups>);
  expect(screen.getByRole("button", { name: "그룹 이름 그룹 열기" })).toHaveAttribute("aria-description", "2명 · B · A");
  view.rerender(<CharacterGroups seriesId="series" members={reordered} groups={groups} activeGroupId="group">{renderMembers}</CharacterGroups>);
  expect(within(screen.getByLabelText("그룹 이름 그룹 캐릭터")).getAllByRole("button").map(button => button.textContent)).toEqual(["B", "A"]);
});

it("starts a group view with its member tiles and no heading or back button", () => {
  render(<CharacterGroups seriesId="series" members={members} groups={groups} activeGroupId="group">{children}</CharacterGroups>);
  expect(screen.getByRole("heading", { name: "캐릭터 2" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "시리즈로" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "그룹 편집" })).not.toBeInTheDocument();
  expect(screen.getByLabelText("그룹 이름 그룹 캐릭터")).toBeInTheDocument();
  expect(screen.queryByText("캐릭터 3")).not.toBeInTheDocument();
});


it("masks group covers without requesting member images", () => {
 const withCovers=members.map(member=>({...member,thumbnailAssetId:`cover-${member.id}`}));
 const {container,rerender}=render(<CharacterGroups seriesId="series" members={withCovers} groups={groups}>{children}</CharacterGroups>);
 expect(container.querySelector("img[src]")).toBeTruthy();
 rerender(<CharacterGroups seriesId="series" members={withCovers} groups={groups} privacyMode>{children}</CharacterGroups>);
 expect(container.querySelector("img[src]")).toBeNull();
 expect(container.querySelectorAll(".privacy-mask")).toHaveLength(2);
});

it("shows the 기타 card after the characters and lists 기타 in the heading, even for a group that only has a 기타", () => {
  const { rerender } = render(<CharacterGroups seriesId="series" members={[members[0]]} groups={[]} extrasCard={<button>기타 열기</button>}>
    {page => <>{page.map(member => <button key={member.id}>{member.displayName}</button>)}</>}
  </CharacterGroups>);
  expect(screen.getByRole("heading", { name: "캐릭터 1 · 기타" })).toBeVisible();
  const shelf = screen.getByLabelText("등록 캐릭터");
  expect(within(shelf).getAllByRole("button").map(button => button.textContent)).toEqual(["A", "기타 열기"]);
  const only = { id: "only", name: "전쟁", revision: 1, targetIds: [], extrasTargetId: "extras" };
  rerender(<CharacterGroups seriesId="series" members={members} groups={[only]} activeGroupId="only" extrasCard={<button>기타 열기</button>}>{children}</CharacterGroups>);
  expect(screen.getByLabelText("전쟁 그룹 캐릭터")).toContainElement(screen.getByRole("button", { name: "기타 열기" }));
});

type BrowseApi = Pick<CharacterHubApi, "browse"> & { browse: ReturnType<typeof vi.fn> };
const extrasBrowse = (ids: string[]) => ({ browse: vi.fn(async () => ({ items: ids.map(id => ({ id, thumbnailRevision: null })), nextCursor: null })) }) as unknown as BrowseApi;
const extrasSrcs = (container: HTMLElement) => [...container.querySelectorAll(".character-group-card__mosaic img")].map(image => image.getAttribute("src") ?? "");

it("fills the free slots of a group with one member after the member's cover, and masks every slot in privacy mode", async () => {
  const one = [{ id: "one", name: "한 명", revision: 1, targetIds: ["a"], extrasTargetId: "extras" }];
  const withCover = members.map(member => ({ ...member, thumbnailAssetId: `cover-${member.id}` }));
  const api = extrasBrowse(["x1", "x2", "x3", "x4"]);
  const { container, rerender } = render(<CharacterGroups seriesId="series" members={withCover} groups={one} extrasPreviewApi={api}>{children}</CharacterGroups>);
  await waitFor(() => expect(extrasSrcs(container)).toHaveLength(4));
  expect(extrasSrcs(container).map(src => src.split("/").pop())).toEqual(["cover-a", "x1", "x2", "x3"]);
  rerender(<CharacterGroups seriesId="series" members={withCover} groups={one} extrasPreviewApi={api} privacyMode>{children}</CharacterGroups>);
  expect(container.querySelector("img[src]")).toBeNull();
  expect(container.querySelectorAll(".character-group-card__mosaic .privacy-mask")).toHaveLength(4);
});

it("ignores an edit request for a group of another series", () => {
  const handled = vi.fn();
  render(<CharacterGroups seriesId="series" members={members} groups={groups} editGroupRequest={{ groupId: "elsewhere", token: 1 }} onEditGroupRequestHandled={handled}>{children}</CharacterGroups>);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  expect(handled).not.toHaveBeenCalled();
});
