import { useCallback, useEffect, useState } from "react";
import { characterApi, type CharacterTarget } from "../../characters/api";
import { characterHubApi, type CharacterBrowsePage } from "../../characters/hubApi";
import type { ClassificationEntry, FavoriteEntry, LibraryGateway } from "../../library/types";
import { commandErrorMessage } from "../../library/errorMessage";
import { subscribeWindowFocus } from "../../app/windowFocus";
import { isManualFavorite } from "./model";

type Catalog = { targets: CharacterTarget[]; classifications: ClassificationEntry[]; counts: Record<string, number>; firstAssets: Record<string, string>; unavailableAssets: Set<string> };
const cache = new WeakMap<LibraryGateway, Map<string, Catalog>>();

export function browseFavoriteAssets(target: CharacterTarget, after: string | null = null): Promise<CharacterBrowsePage> {
  return characterHubApi.browse({ seriesId: target.seriesClassificationId!, targetId: target.id, after, limit: 100, all: true });
}

function existingTargets(targets: CharacterTarget[], classifications: ClassificationEntry[]) {
  const folders = new Set(classifications.map(folder => folder.id));
  return targets.filter(target => target.role !== "extras" && target.seriesClassificationId && folders.has(target.seriesClassificationId));
}

function includesFavorites(ids: ReadonlySet<string>, targets: CharacterTarget[]) {
  const linked = new Set(targets.map(target => target.id));
  return Array.from(ids).every(id => isManualFavorite(id) || linked.has(id));
}

export function useFavoriteCatalog(gateway: LibraryGateway, root: string, entries: FavoriteEntry[] | undefined, enabled = true,
  workspaceTargets?: CharacterTarget[], workspaceClassifications?: ClassificationEntry[]) {
  const [snapshot, setSnapshot] = useState(() => ({ gateway, root, data: cache.get(gateway)?.get(root) ?? null }));
  const data = snapshot.gateway === gateway && snapshot.root === root ? snapshot.data : cache.get(gateway)?.get(root) ?? null;
  const [error, setError] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);
  const coverKey = entries && JSON.stringify(entries.map(entry => [entry.characterId, entry.coverAssetId]));
  const load = useCallback(async (coverKey: string, initial: boolean) => {
    const favoriteCovers = JSON.parse(coverKey) as [string, string | null][];
    const favoriteIds = new Set(favoriteCovers.map(([id]) => id));
    // The workspace already loads both lists. Only use them for a cold open with complete folder data.
    let classifications = workspaceClassifications;
    let targets = initial && workspaceTargets && classifications ? existingTargets(workspaceTargets, classifications) : null;
    if (!classifications || !targets?.length || !includesFavorites(favoriteIds, targets)) {
      const [freshTargets, freshFolders] = await Promise.all([characterApi.targets(), gateway.listClassifications()]);
      classifications = freshFolders;
      targets = existingTargets(freshTargets, freshFolders);
    }
    const imageIds = [...new Set([...favoriteCovers.flatMap(([, id]) => id ? [id] : []), ...targets.flatMap(target => favoriteIds.has(target.id) && target.thumbnailAssetId ? [target.thumbnailAssetId] : [])])];
    const unavailableAssets = new Set<string>();
    if (imageIds.length && gateway.refreshAssets) {
      const activeIds = new Set<string>();
      for (let offset = 0; offset < imageIds.length; offset += 500) {
        const found = await gateway.refreshAssets({ classificationId: null, albumId: null, collectionId: null, directOnly: false, unclassifiedOnly: false, mediaKind: null, aspectRatio: null, sort: "newest", randomPivot: null, after: null, limit: 500 }, imageIds.slice(offset, offset + 500));
        found.forEach(asset => activeIds.add(asset.id));
      }
      imageIds.filter(id => !activeIds.has(id)).forEach(id => unavailableAssets.add(id));
    }
    const available = targets.map(target => unavailableAssets.has(target.thumbnailAssetId ?? "") ? { ...target, thumbnailAssetId: null } : target);
    const firstAssets: Record<string, string> = {};
    // Only displayed favourites without a thumbnail need a first-asset read.
    const missing = available.filter(target => favoriteIds.has(target.id) && !target.thumbnailAssetId);
    let index = 0;
    await Promise.all(Array.from({ length: Math.min(4, missing.length) }, async () => {
      while (index < missing.length) {
        const target = missing[index++];
        const page = await characterHubApi.browse({ seriesId: target.seriesClassificationId!, targetId: target.id, after: null, limit: 1, all: true });
        if (page.items[0]) firstAssets[target.id] = page.items[0].id;
      }
    }));
    return { targets: available, classifications, firstAssets, unavailableAssets };
  }, [gateway, workspaceTargets, workspaceClassifications]);
  useEffect(() => {
    // Collections mounts this for the 캐릭터 button; the catalog is read only while that view is open.
    if (!root || !enabled || !coverKey) return;
    let active = true, running = false;
    const refresh = (initial = false) => {
      if (running) return;
      running = true;
      void Promise.all([load(coverKey, initial), gateway.characterSidebarCounts?.()]).then(([catalog, counts]) => {
        if (!active) return;
        const next = { ...catalog, counts: counts?.targets ?? {} };
        let byRoot = cache.get(gateway);
        if (!byRoot) { byRoot = new Map(); cache.set(gateway, byRoot); }
        byRoot.set(root, next); setSnapshot({ gateway, root, data: next }); setError(null);
      }, reason => { if (active) setError(commandErrorMessage(reason, "캐릭터 폴더를 불러오지 못했습니다.")); }).finally(() => { running = false; });
    };
    refresh(revision === 0 && !cache.get(gateway)?.has(root));
    const stop = subscribeWindowFocus(() => { if (document.hasFocus()) refresh(); });
    const timer = setInterval(refresh, 60_000);
    return () => { active = false; stop(); clearInterval(timer); };
  }, [gateway, root, load, coverKey, revision, enabled]);
  return { data, error, refresh: () => setRevision(value => value + 1) };
}

export type FavoriteCatalog = Catalog;
