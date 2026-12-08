import { assetQueryBase } from "../assets/AssetBrowser";
import { assetFolderFilters, prefetchRead } from "../assets/folderPrefetch";
import { getAutoTagFilter, hasAutoTagFilter } from "../autotags/autoTagFilter";
import { opensAsSeries } from "../characters/CharacterFolderContent";
import type { CharacterGroup, CharacterSeries } from "../characters/hubApi";
import { prefetchCharacterBrowse, prefetchSeriesOverview, seriesFolderBrowseView } from "../characters/SeriesBrowser";
import { seriesDataRevision } from "../characters/seriesMountCache";
import type { AssetSort, AssetView, ClassificationEntry, LibraryGateway } from "../library/types";

/**
 * The first-page reads a switch from `current` to the folder `target` would make, started now
 * (read-only). Null when the target is the open folder or its request cannot be known exactly.
 */
export function planFolderPrefetch(target: AssetView, { current, gateway, series, classifications, sort, groups = [], privacyMode = false }: {
  current: AssetView; gateway: LibraryGateway; series: CharacterSeries[]; classifications: ClassificationEntry[]; sort: AssetSort; groups?: CharacterGroup[]; privacyMode?: boolean;
}): Promise<unknown>[] | null {
  if (target.kind !== "classification" || !target.classificationId) return null;
  const id = target.classificationId;
  if (target.characterId || target.characterGroupId) {
    if (current.kind === "classification" && current.classificationId === id
      && (current.characterId ?? null) === (target.characterId ?? null)
      && (current.characterGroupId ?? null) === (target.characterGroupId ?? null)) return null;
    if (!opensAsSeries(id, series, classifications)) return null;
    const view = seriesFolderBrowseView(sort);
    if (target.characterId) {
      return prefetchCharacterBrowse(id, { targetId: target.characterId, groupId: null, view, privacyMode });
    }
    const group = groups.find(item => item.id === target.characterGroupId && item.seriesId === id);
    // An extras-only group (no member characters) opens directly as its 기타 target.
    if (group && group.targetIds.length === 0 && group.extrasTargetId) {
      return prefetchCharacterBrowse(id, { targetId: group.extrasTargetId, groupId: null, view, privacyMode });
    }
    return prefetchCharacterBrowse(id, { targetId: null, groupId: target.characterGroupId ?? null, view, privacyMode });
  }
  if (current.kind === "classification" && current.classificationId === id && !current.characterId && !current.characterGroupId) return null;
  if (opensAsSeries(id, series, classifications)) {
    const revision = seriesDataRevision(gateway);
    // The mounted hub owns the same refreshVersion + hub.revision passed to SeriesBrowser.
    // Without it, do not guess a revision and start reads the switch cannot consume.
    if (!revision) return null;
    return prefetchSeriesOverview(id, undefined, undefined, { ...revision, gateway, view: seriesFolderBrowseView(sort), privacyMode });
  }
  // A plain folder: the mounted browser keeps its filters across folders; a fresh one starts unfiltered.
  const filters = assetFolderFilters() ?? { mediaFilter: "all" as const, aspectFilter: "all" as const, randomPivot: null };
  if (sort === "random" && !filters.randomPivot) return null;
  const autoTags = getAutoTagFilter();
  const request = { ...assetQueryBase(target, { directOnly: true, ...filters, sort, autoTags: hasAutoTagFilter(autoTags) ? autoTags : null }), after: null, aroundDate: null };
  return [prefetchRead(gateway, "listAssets", request, () => gateway.listAssets(request))];
}
