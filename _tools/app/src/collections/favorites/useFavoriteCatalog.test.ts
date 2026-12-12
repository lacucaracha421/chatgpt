import { renderHook, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { characterApi } from "../../characters/api";
import { fixtureAssets, fixtureClassifications, fixtureTarget } from "../../characters/characterFixtures";
import { characterHubApi } from "../../characters/hubApi";
import type { FavoriteEntry, LibraryGateway } from "../../library/types";
import { useFavoriteCatalog } from "./useFavoriteCatalog";

afterEach(() => { vi.restoreAllMocks(); });

const entry: FavoriteEntry = { characterId: "hina", coverAssetId: null, coverY: 50, profile: {}, workIds: [], extraWorks: [] };

it("uses the workspace once the favourite list arrives and still checks portraits and refreshes on re-entry", async () => {
  const targets = [{ ...fixtureTarget(), thumbnailAssetId: "removed" }];
  const folders = vi.fn().mockResolvedValue(fixtureClassifications);
  const counts = vi.fn().mockResolvedValue({ targets: { hina: 1 } });
  const images = vi.fn().mockResolvedValue([fixtureAssets[0]]);
  const gateway = { listClassifications: folders, characterSidebarCounts: counts, refreshAssets: images } as unknown as LibraryGateway;
  const readTargets = vi.spyOn(characterApi, "targets").mockResolvedValue([{ ...fixtureTarget(), thumbnailAssetId: fixtureAssets[0].id }]);
  const browse = vi.spyOn(characterHubApi, "browse").mockResolvedValue({ items: [fixtureAssets[0]], nextCursor: null, totalCount: 1 });
  const entries = [entry, { ...entry, characterId: "manual-new", name: "New", coverAssetId: fixtureAssets[0].id }];
  const { result, rerender } = renderHook(({ ready, open }) => useFavoriteCatalog(gateway, "library", ready ? entries : undefined,
    open, targets, fixtureClassifications), { initialProps: { ready: false, open: true } });
  rerender({ ready: true, open: true });
  await waitFor(() => expect(result.current.data?.firstAssets.hina).toBe(fixtureAssets[0].id));
  expect(readTargets).not.toHaveBeenCalled();
  expect(folders).not.toHaveBeenCalled();
  expect(counts).toHaveBeenCalledTimes(1);
  expect(images).toHaveBeenCalledTimes(1);
  expect(images.mock.calls[0][1]).toEqual(expect.arrayContaining(["removed", fixtureAssets[0].id]));
  expect(result.current.data?.targets[0].thumbnailAssetId).toBeNull();
  expect(browse).toHaveBeenCalledTimes(1);

  rerender({ ready: true, open: false });
  rerender({ ready: true, open: true });
  expect(result.current.data?.firstAssets.hina).toBe(fixtureAssets[0].id);
  await waitFor(() => expect(result.current.data?.targets[0].thumbnailAssetId).toBe(fixtureAssets[0].id));
  expect(readTargets).toHaveBeenCalledTimes(1);
  expect(folders).toHaveBeenCalledTimes(1);
});

it("looks up a linked character missing from the workspace before publishing the first grid", async () => {
  const targets = [fixtureTarget("other")];
  vi.spyOn(characterApi, "targets").mockResolvedValue([{ ...fixtureTarget(), thumbnailAssetId: fixtureAssets[0].id }]);
  const gateway = { listClassifications: async () => fixtureClassifications } as unknown as LibraryGateway;
  const { result } = renderHook(() => useFavoriteCatalog(gateway, "library", [entry], true, targets, fixtureClassifications));
  await waitFor(() => expect(result.current.data?.targets[0].id).toBe("hina"));
});
