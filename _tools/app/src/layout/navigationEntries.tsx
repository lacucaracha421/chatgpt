import {MORE_KEYWORDS, MORE_LABELS, SETTINGS_SECTION_LABELS} from '../shared/findEntries';
import { REVIEW_TITLE } from "../similarity/reviewLabels";
import { createEntryMatcher } from "../shared/findModel";
import { matchesKoreanSearch } from "../shared/koreanSearch";
import { nativeWorkload, updateWorkloadSettings, useWorkloadProfile } from "../app/workloadProfile";
import type { AlbumEntry, AssetView, ClassificationEntry } from "../library/types";
import { useExchangeSnapshot } from "../exchange/exchangeStore";
import { ChartBarIcon, FolderIcon, InboxIcon, LinkIcon, RectangleStackIcon, Square2StackIcon, TrashIcon, UserGroupIcon, UserIcon } from "@heroicons/react/24/outline";
import { AREA_ICONS } from "../shared/ui/areaIcons";
import { useSyncExternalStore } from "react";
import { useOptionalLibrary } from "../library/LibraryContext";
import { notesStore } from "../notes/store";
import { deletedTrashNotes } from "../safety/trashSections";
import { collectionTrashCount, subscribeTrashCounts } from "../safety/trashCounts";

import { type NavigationEntry } from "../shared/findEntries";
export { NAVIGATION_GROUP_LABELS, type NavigationEntry, type NavigationEntryGroup } from "../shared/findEntries";

type SettingsSection = NonNullable<Extract<AssetView, { kind: "settings" }>["section"]>;
const SETTINGS_SECTIONS = ["frequent", "autoJobs", "display", "pet", "library", "connection", "catalog", "advanced"] as const satisfies readonly SettingsSection[];

const ARTIST_KINDS: AssetView["kind"][] = ["artists", "creator"];
const noSubscription = () => () => {};

export type NavigationEntryOptions = {
  view: AssetView;
  onNavigate: (view: AssetView) => void;
  reviewCount: number;
  /** Null while the count has not been read. */
  unsortedCount: number | null;
  trashCount: number;
};

/**
 * Destinations and commands shared by the 더보기 panel and the 찾기 palette (rail items such as 메모 are filtered out of 더보기).
 * Review queues are listed first only while they have a count; otherwise they stay reachable as plain destinations.
 */
export function useNavigationEntries({ view, onNavigate, reviewCount, unsortedCount, trashCount }: NavigationEntryOptions): NavigationEntry[] {
  const workload = useWorkloadProfile();
  const received = useExchangeSnapshot().unseen;
  const root = useOptionalLibrary()?.library?.root;
  const store = root ? notesStore(root) : null;
  const notesCount = useSyncExternalStore(store?.subscribe ?? noSubscription, () => deletedTrashNotes(store?.snapshot().notes ?? []).length);
  const collections = useSyncExternalStore(subscribeTrashCounts, () => root ? collectionTrashCount(root) : 0);
  // Only use already-cached counts; opening 더보기 must never fetch the trash.
  const totalTrashCount = trashCount + collections + notesCount;
  const go = (next: AssetView) => () => onNavigate(next);
  const queued = (count: number | null) => (count ?? 0) > 0;
  const entries: NavigationEntry[] = [
    { id: "review", group: queued(reviewCount) ? "queue" : "go", label: MORE_LABELS.review, keywords: [...MORE_KEYWORDS.review ?? [], REVIEW_TITLE, "유사 영상 검토"], icon: <Square2StackIcon />, count: queued(reviewCount) ? reviewCount : undefined, selected: view.kind === "similarity_review", run: go({ kind: "similarity_review" }) },
    { id: "unsorted", group: queued(unsortedCount) ? "queue" : "go", label: MORE_LABELS.unsorted, icon: <InboxIcon />, count: queued(unsortedCount) ? unsortedCount ?? undefined : undefined, selected: view.kind === "unsorted", run: go({ kind: "unsorted" }) },
    { id: "notes", group: "go", label: "메모", icon: <AREA_ICONS.notes />, selected: view.kind === "notes", run: go({ kind: "notes" }) },
    // Utility outside the Library: listed as a queue only while received files are unseen.
    // 링크 보관 left Home (HOME-CAL-001); this and 찾기 open its full screen.
    { id: "links", group: "go", label: "링크 보관", keywords: MORE_KEYWORDS.links, icon: <LinkIcon />, selected: view.kind === "home" && Boolean(view.links), run: go({ kind: "home", links: true }) },
    { id: "exchange", group: queued(received) ? "queue" : "go", label: MORE_LABELS.exchange, keywords: [...MORE_KEYWORDS.exchange ?? [], "태블릿"], icon: <AREA_ICONS.exchange />, count: queued(received) ? received : undefined, selected: view.kind === "exchange", run: go({ kind: "exchange" }) },
    { id: "artists", group: "go", label: MORE_LABELS.artists, keywords: MORE_KEYWORDS.artists, icon: <AREA_ICONS.artists />, selected: ARTIST_KINDS.includes(view.kind), run: go({ kind: "artists" }) },
    { id: "trash", group: "go", label: MORE_LABELS.trash, icon: <TrashIcon />, count: totalTrashCount > 0 ? totalTrashCount : undefined, selected: view.kind === "trash", run: go({ kind: "trash" }) },
    { id: "settings", group: "go", label: MORE_LABELS.settings, icon: <AREA_ICONS.settings />, selected: view.kind === "settings", run: go({ kind: "settings" }) },
  ];
  const queues = entries.filter((entry) => entry.group === "queue");
  const destinations = entries.filter((entry) => entry.group === "go");
  const actions: NavigationEntry[] = [
    ...(nativeWorkload() && workload.ready ? [{
      id: "lightweight", group: "action" as const, label: workload.lightweight ? "절약 모드 끄기" : "절약 모드 켜기", keywords: ["절약 모드"], icon: <ChartBarIcon />,
      run: () => { void updateWorkloadSettings({ lightweight: !workload.lightweight }); },
    }] : []),
  ];
  const settings: NavigationEntry[] = SETTINGS_SECTIONS.map((section) => ({
    id: `settings-${section}`, group: "settings", label: `설정 › ${SETTINGS_SECTION_LABELS[section]}`, icon: <AREA_ICONS.settings />, run: go({ kind: "settings", section }),
  }));
  return [...queues, ...destinations, ...actions, ...settings];
}

/** Korean-aware name and keyword match, shared with the palette. */
export function matchesEntry(entry: NavigationEntry, query: string) {
  return matchesKoreanSearch([entry.label, ...(entry.keywords ?? [])], query);
}

/** Named places the palette can jump to: the folder tree, albums and characters already loaded by the app. */
export type PlaceSources = {
  classifications: ClassificationEntry[];
  albums: AlbumEntry[];
  series?: { classificationId: string }[];
  extras?: { id: string; seriesClassificationId: string | null; extrasGroupId?: string | null }[];
  characters?: { id: string; displayName: string; seriesClassificationId: string | null }[];
  /** Group members are hidden from the folder tree, so the palette shows the group in their path. */
  characterGroups?: { id: string; name: string; seriesId: string; targetIds: string[]; extrasTargetId?: string | null }[];
};

function ancestorNames<T extends { id: string; name: string; parentId: string | null }>(byId: Map<string, T>, parentId: string | null): string[] {
  const names: string[] = [];
  const seen = new Set<string>();
  let current = parentId ? byId.get(parentId) : undefined;
  while (current && !seen.has(current.id)) {
    seen.add(current.id);
    names.unshift(current.name);
    current = current.parentId ? byId.get(current.parentId) : undefined;
  }
  return names;
}

/**
 * Folder, album and character rows whose name matches the typed text, with their path
 * ("게임 › 젠레스") as context. Names starting with the text come first; the palette limits and expands each group.
 */
export function placeEntries(sources: PlaceSources | undefined, query: string, view: AssetView, onNavigate: (view: AssetView) => void): NavigationEntry[] {
  const needle = query.trim().toLocaleLowerCase().replace(/\s+/g, "");
  if (!sources) return [];
  const folders = new Map(sources.classifications.map((entry) => [entry.id, entry]));
  const albums = new Map(sources.albums.map((entry) => [entry.id, entry]));
  const matches = createEntryMatcher(query);
  const seriesIds = new Set(sources.series?.map(series => series.classificationId));
  const current = view.kind === "classification" ? view.classificationId : null;
  const groups = sources.characterGroups ?? [];
  const memberGroups = new Map(groups.flatMap(group => group.targetIds.map(id => [id, group] as const)));
  type Candidate = { entry: NavigationEntry; name: string };
  const candidates: Candidate[] = [];
  const add = (name: string, entry: NavigationEntry) => {
    if (matches(entry)) candidates.push({ name, entry });
  };
  for (const folder of sources.classifications) {
    const isSeries = seriesIds.has(folder.id);
    const path = ancestorNames(folders, folder.parentId);
    add(folder.name, {
      placePath: path, keywords: isSeries ? ["시리즈 " + folder.name] : undefined,
      id: `place-folder-${folder.id}`, group: "place", count: isSeries ? folder.totalAssetCount ?? folder.assetCount : folder.assetCount, label: folder.name, icon: isSeries ? <UserGroupIcon /> : <FolderIcon />,
      context: [...path, ...(isSeries ? ["시리즈"] : [])].join(" › ") || "폴더",
      selected: view.kind === "classification" && view.classificationId === folder.id && !view.characterId && !view.characterGroupId,
      run: () => onNavigate({ kind: "classification", classificationId: folder.id }),
    });
  }
  for (const album of sources.albums) {
    add(album.name, {
      id: `place-album-${album.id}`, group: "place", count: album.assetCount, label: album.name, icon: <RectangleStackIcon />,
      context: ["앨범", ...ancestorNames(albums, album.parentId)].join(" › "),
      selected: view.kind === "album" && view.albumId === album.id,
      run: () => onNavigate({ kind: "album", albumId: album.id }),
    });
  }
  for (const group of groups) {
    const series = folders.get(group.seriesId);
    if (!series) continue;
    const path = [...ancestorNames(folders, series.parentId), series.name];
    add(group.name, {
      id: `place-group-${group.id}`, group: "place", label: group.name, icon: <UserGroupIcon />,
      placePath: path, inCurrentSeries: current === series.id, keywords: ["그룹 " + group.name],
      context: [...path, "그룹"].join(" › "),
      selected: view.kind === "classification" && view.characterGroupId === group.id,
      run: () => onNavigate({ kind: "classification", classificationId: series.id, characterGroupId: group.id }),
    });
  }
  for (const extra of sources.extras ?? []) {
    const series = extra.seriesClassificationId && folders.get(extra.seriesClassificationId);
    if (!series) continue;
    const group = groups.find(item => item.seriesId === series.id && (item.id === extra.extrasGroupId || item.extrasTargetId === extra.id));
    if (extra.extrasGroupId && !group) continue;
    const solo = group && !group.targetIds.length;
    const path = [...ancestorNames(folders, series.parentId), series.name, ...(group ? [group.name] : [])];
    add("기타", {
      id: `place-character-${extra.id}`, group: "place", label: "기타", icon: <FolderIcon />,
      placePath: path, inCurrentSeries: current === series.id, context: path.join(" › "),
      selected: view.kind === "classification" && (view.characterId === extra.id || !!solo && view.characterGroupId === group.id),
      run: () => onNavigate({ kind: "classification", classificationId: series.id,
        ...(solo ? { characterGroupId: group.id } : { characterId: extra.id }) }),
    });
  }
  for (const character of sources.characters ?? []) {
    const seriesId = character.seriesClassificationId;
    const series = seriesId ? folders.get(seriesId) : undefined;
    if (!seriesId || !series) continue;
    const group = memberGroups.get(character.id);
    const path = [...ancestorNames(folders, series.parentId), series.name, ...(group?.seriesId === seriesId ? [group.name] : [])];
    add(character.displayName, {
      id: `place-character-${character.id}`, group: "place", label: character.displayName, icon: <UserIcon />,
      placePath: path, inCurrentSeries: current === seriesId, context: path.join(" › "), keywords: ["캐릭터 " + character.displayName],
      selected: view.kind === "classification" && view.characterId === character.id,
      run: () => onNavigate({ kind: "classification", classificationId: seriesId, characterId: character.id }),
    });
  }
  const starts = (candidate: Candidate) => candidate.name.toLocaleLowerCase().replace(/\s+/g, "").startsWith(needle) ? 0 : 1;
  return candidates
    .sort((a, b) => starts(a) - starts(b) || a.name.length - b.name.length || a.name.localeCompare(b.name, "ko"))
    .map((candidate) => candidate.entry);
}
