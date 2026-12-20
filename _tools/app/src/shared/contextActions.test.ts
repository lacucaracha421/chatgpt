import { expect, it, vi } from "vitest";
import { bindMenuItems, bindSheetItems, collectionActionDefs, imageActionDefs, treeActionDefs } from "./contextActions";
const all = (defs: { id: string }[]) => Object.fromEntries(defs.map(def => [def.id, vi.fn()]));

it("protects the 오리지널 root and the 마음에 들어요 album, and blocks deleting a place that has children", () => {
  expect(treeActionDefs({ kind: "folder", originalsRoot: true, hasChildren: true }).map(def => def.id)).toEqual(["pin", "create-child", "appearance"]);
  expect(treeActionDefs({ kind: "album", likesAlbum: true, hasChildren: false }).map(def => def.id)).toEqual(["create-child", "rename", "appearance", "move"]);
  const folder = treeActionDefs({ kind: "folder", hasChildren: true }).find(def => def.id === "delete")!;
  expect(folder).toMatchObject({ label: "삭제 — 하위 폴더 있음", disabled: true, danger: true });
  expect(treeActionDefs({ kind: "album", hasChildren: true }).find(def => def.id === "delete")!.label).toBe("삭제 — 하위 앨범 있음");
});

it("offers the album delete on the tablet but not the folder delete", () => {
  const album = treeActionDefs({ kind: "album", hasChildren: false });
  expect(bindSheetItems(album, all(album)).map(item => item.id)).toEqual(["create-child", "rename", "appearance", "delete"]);
});

it("words a collection's delete as 휴지통으로 and flips the showcase item", () => {
  expect(collectionActionDefs({ showcase: false }).map(def => def.label)).toEqual(["편집", "쇼케이스에 추가", "휴지통으로"]);
  expect(collectionActionDefs({ showcase: true })[1]!.label).toBe("쇼케이스에서 빼기");
  expect(collectionActionDefs({ showcase: true }).find(def => def.id === "delete")!.danger).toBe(true);
});

it("switches image items off when there is nothing to act on and keeps the count a heading", () => {
  const idle = imageActionDefs({ count: 3, busy: false, sourceCount: 0, albumCount: 2 });
  expect(idle.find(def => def.id === "copy-source")!.disabled).toBe(true);
  expect(idle.find(def => def.id === "album")!.disabled).toBe(false);
  expect(imageActionDefs({ count: 3, busy: true, sourceCount: 2, albumCount: 2 }).filter(def => def.disabled).map(def => def.id)).toEqual(["copy-source", "album", "trash"]);
  const handlers = all(idle);
  const menu = bindMenuItems(idle, handlers);
  expect(menu[0]).toMatchObject({ id: "count", label: "3개 선택", disabled: true });
  expect(menu[menu.length - 1]).toMatchObject({ id: "trash", label: "휴지통으로", destructive: true });
  expect(bindSheetItems(idle, handlers).map(item => item.id)).toEqual(["copy-source", "album", "info", "trash"]);
});

it("adds the album and collection removals only where the images are listed", () => {
  const inAlbum = imageActionDefs({ count: 1, busy: false, sourceCount: 1, albumCount: 1, inAlbum: true }).map(def => def.id);
  expect(inAlbum).toContain("remove-album");
  const inCollection = imageActionDefs({ count: 1, busy: false, sourceCount: 1, albumCount: 1, inCollection: true }).map(def => def.id);
  expect(inCollection).toEqual(expect.arrayContaining(["remove", "cover"]));
  expect(imageActionDefs({ count: 2, busy: false, sourceCount: 1, albumCount: 1, inCollection: true }).map(def => def.id)).not.toContain("cover");
});
