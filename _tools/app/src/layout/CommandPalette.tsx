import { useGraphite } from "./AppShell";
import { Skeleton } from "../shared/ui/Skeleton";
import { EmptyState } from "../shared/ui/EmptyState";
import { SectionLabel } from "../shared/ui/SectionLabel";
import { BusyLabel } from "../shared/ui/BusyLabel";
import { useMotionSurface } from "../shared/ui/useMotionSurface";
import {AssetImage, AssetStableImage} from "../privacy/AssetImage";
import {FindEntryContent} from "../shared/FindEntryContent";
import * as RadixDialog from "@radix-ui/react-dialog";
import { useEffect, useId, useLayoutEffect, useRef, useState, useDeferredValue, useMemo, type KeyboardEvent, type ReactNode } from "react";
import { useBackHandler } from "../shared/navigation/BackNavigation";
import { MagnifyingGlassIcon, PhotoIcon, XMarkIcon } from "@heroicons/react/24/outline";
import { useDelayedBusy } from "../shared/useDelayedBusy";
import { thumbnailUrl } from "../assets/mediaUrl";
import { DESCRIPTION_PREVIEW_COUNT, descriptionQueryReady, useDescriptionPreview, type DescriptionPreview, type DescriptionSearchSource } from "../assets/descriptionSearch";
import { modalDialogOpen } from "./modalDialog";
import type { ChromeSearchInfo } from "./WorkspaceChromeContext";
import { usePrivacy } from "../privacy/PrivacyContext";
import { TextInput } from "../shared/ui/TextInput";
import { FilterChip } from "../shared/ui/FilterChip";
import { FIND_SCOPES, findGroups, GROUP_LIMIT, readRecent, rememberRecent, type FindScope, type FindContext, allowsSceneSearch, findPlaceholder, nameMatchRank } from "./findModel";
import { NAVIGATION_GROUP_LABELS, type NavigationEntry, type NavigationEntryGroup } from "./navigationEntries";

export type PaletteSearch = { info: ChromeSearchInfo; apply: (query: string) => void; open: (draft: string) => void };
/** 내용 검색: where to ask, and how to open the result state for a query. */
export type PaletteDescriptionSearch = { source: DescriptionSearchSource | null; open: (query: string) => void };

/** The "이미지 내용" row: shown in 전체 once a description is typed (descriptionQueryReady) and the search is available. */
function descriptionEntries(search: PaletteDescriptionSearch | null | undefined, preview: DescriptionPreview, text: string, busy: boolean, privacy: boolean, showDetail: boolean): NavigationEntry[] {
  const typed = text.trim();
  if (!search || !preview.available || !descriptionQueryReady(typed)) return [];
  // The quiet busy status takes the meta slot: beside a full strip there is no room, and wrapping would make the row jump.
  return [{ id: "description-search", group: "content", label: `‘${typed}’ 장면 찾기`, icon: <PhotoIcon />, activity: busy ? "장면을 찾는 중…" : "Ctrl+Enter",
    detail: showDetail ? <DescriptionStrip preview={preview} privacy={privacy} /> : undefined, run: () => search.open(typed) }];
}

/** The top matches as small squares. The previous strip stays painted while the next answer loads; placeholders only before the first one. */
function DescriptionStrip({ preview, privacy }: { preview: DescriptionPreview; privacy: boolean }) {
  const ids = preview.shown?.result.assetIds.slice(0, DESCRIPTION_PREVIEW_COUNT);
  const strip = (cells: ReactNode[]) => privacy ? null : <span className="command-palette__strip" aria-hidden="true">{cells}</span>;
  return <span className="command-palette__strip-area">
    {preview.error ? <span className="command-palette__strip-status">{preview.error}</span>
      : !ids ? strip(Array.from({ length: DESCRIPTION_PREVIEW_COUNT }, (_, index) => <Skeleton key={index} className="command-palette__thumb" label={null} />))
      : ids.length === 0 ? <span className="command-palette__strip-status">검색 결과 없음</span>
      // Slots are keyed by position so each one keeps its image until the next one has decoded.
      : strip(ids.map((assetId, index) => <span key={index} className="command-palette__thumb"><AssetStableImage src={thumbnailUrl(assetId)} alt="" draggable={false} /></span>))}
  </span>;
}

/** Rows for the current view's own search. None when the view has no search (pc-design-reference §5). */
function searchEntries(search: PaletteSearch | null | undefined, text: string): NavigationEntry[] {
  if (!search) return [];
  const { info } = search;
  const typed = text.trim();
  const rows: NavigationEntry[] = [];
  if (info.kind === "query" && typed) {
    rows.push({ id: "search-apply", group: "search", label: `${info.scope}에서 ‘${typed}’ 검색`, icon: <MagnifyingGlassIcon />, run: () => search.apply(typed) });
  } else if (info.kind === "surface") {
    rows.push({ id: "search-open", group: "search", label: typed ? `${info.scope}에서 ‘${typed}’ 검색` : `${info.scope} 검색 열기`, icon: <MagnifyingGlassIcon />, run: () => search.open(typed) });
  }
  if (info.query.trim()) {
    rows.push({ id: "search-clear", group: "search", label: "검색 해제", icon: <XMarkIcon />, activity: `‘${info.query.trim()}’`, run: () => search.apply("") });
  }
  return rows;
}

/** Device-local names and the current screen's existing search contract. */
export function CommandPalette({ context = { tab: "home" }, open, onClose, entries, search, descriptionSearch, findPlaces, findTags, fallbackFocus, recentKey = "workspace", loading = false, error }: {
  context?: FindContext; open: boolean; onClose: () => void; entries: NavigationEntry[]; search?: PaletteSearch | null; descriptionSearch?: PaletteDescriptionSearch | null;
  findPlaces?: (query: string) => NavigationEntry[]; findTags?: (query: string) => NavigationEntry[];
  fallbackFocus?: () => HTMLElement | null; recentKey?: string; loading?: boolean; error?: string | null;
}) {
  const { privacyMode } = usePrivacy();
  const surfaceRef = useMotionSurface("dialog");
  const scrimRef = useMotionSurface("scrim");
  const [scope, setScope] = useState<FindScope>("전체");
  const [expanded, setExpanded] = useState<NavigationEntryGroup[]>([]);
  const [recentIds, setRecentIds] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const design = useGraphite() ? "graphite" : undefined;
  // Hangul composition in progress: the 내용 검색 preview waits for the syllable to finish.
  const [composing, setComposing] = useState(false);
  // Tracked by id: when a queue count arrives an entry can move between groups, and the highlight must follow it.
  const [activeId, setActiveId] = useState<string | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const id = useId();
  useBackHandler(() => onClose(), 100, open);
  useLayoutEffect(() => {
    if (!open) return;
    openerRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setQuery("");
    setComposing(false);
    setScope("전체");
    setExpanded([]);
    setRecentIds(readRecent(recentKey));
    setActiveId(null);
  }, [open, recentKey]);

  // Deferred filtering leaves the last complete list painted while typing stays immediate.
  const filteredQuery = useDeferredValue(query);
  const sceneAllowed = allowsSceneSearch(context.tab);
  const nameGroups = useMemo(() => findGroups([
    ...searchEntries(search, filteredQuery), ...(findTags?.(filteredQuery) ?? []),
    ...(findPlaces?.(filteredQuery) ?? []), ...entries,
  ], filteredQuery, scope, recentIds, context), [entries, search, findTags, findPlaces, filteredQuery, scope, recentIds, context.tab, context.workType]);
  const bestName = nameGroups[0]?.group === "best" ? nameGroups[0].items[0] : null;
  const sceneTop = scope === "전체" && sceneAllowed && !!descriptionSearch && descriptionQueryReady(filteredQuery)
    && !nameGroups.some(group => group.items.some(entry => entry.group === "search"))
    && (!bestName || nameMatchRank(bestName, filteredQuery) >= 3);
  const showPreview = scope === "전체" && sceneAllowed && (activeId === "description-search" || sceneTop);
  const preview = useDescriptionPreview({ source: sceneAllowed ? descriptionSearch?.source : null, open, query: filteredQuery, composing, enabled: showPreview });
  const previewBusy = useDelayedBusy(preview.busy);
  const groups = useMemo(() => findGroups([
    ...descriptionEntries(sceneAllowed ? descriptionSearch : null, preview, filteredQuery, previewBusy, privacyMode, showPreview),
    ...searchEntries(search, filteredQuery), ...(findTags?.(filteredQuery) ?? []),
    ...(findPlaces?.(filteredQuery) ?? []), ...entries,
  ], filteredQuery, scope, recentIds, context), [context.tab, context.workType, sceneAllowed, showPreview, entries, search, descriptionSearch, preview, previewBusy, privacyMode, findTags, findPlaces, filteredQuery, scope, recentIds]);
  const displayed = groups.map(({ group, items }, groupIndex) => ({ group, items: [
    ...(expanded.includes(group) ? items : items.slice(0, GROUP_LIMIT)),
    ...(items.length > GROUP_LIMIT ? [{ id: `find-expand-${group}-${groupIndex}`, group,
      label: expanded.includes(group) ? "접기" : `${NAVIGATION_GROUP_LABELS[group]} ${items.length - GROUP_LIMIT}개 더 보기`, icon: null,
      run: () => setExpanded(previous => previous.includes(group) ? previous.filter(value => value !== group) : [...previous, group]),
    }] : []),
  ] }));
  const ordered = displayed.flatMap(({ items }) => items);
  const found = ordered.findIndex((entry) => entry.id === activeId);
  const current = found >= 0 ? found : 0;
  const setActive = (index: number) => setActiveId(ordered[index]?.id ?? null);
  const optionId = (index: number) => `${id}-option-${index}`;

  useEffect(() => {
    listRef.current?.querySelector(`[id="${optionId(current)}"]`)?.scrollIntoView?.({ block: "nearest" });
  }, [current]);

  const run = (entry: NavigationEntry | undefined, alternate = false) => {
    if (!entry || query !== filteredQuery) return;
    if (entry.id.startsWith("find-expand-")) { entry.run(); return; }
    if (entry.group !== "search" && entry.group !== "action" && entry.group !== "tag" && entry.group !== "content") setRecentIds(rememberRecent(recentKey, entry.id));
    onClose();
    (alternate && entry.runAlternate ? entry.runAlternate : entry.run)();
  };
  const hasAlternate = ordered.some((entry) => entry.runAlternate);
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    // Korean IME: Enter or arrows that confirm a composition must not run a command.
    if (composing || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
    if (event.key === "Tab") {
      event.preventDefault();
      setScope(FIND_SCOPES[(FIND_SCOPES.indexOf(scope) + (event.shiftKey ? FIND_SCOPES.length - 1 : 1)) % FIND_SCOPES.length]);
      setExpanded([]);
      setActiveId(null);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!ordered.length) return;
      const step = event.key === "ArrowDown" ? 1 : -1;
      setActive((current + step + ordered.length) % ordered.length);
    } else if (event.key === "Home" && event.ctrlKey) {
      event.preventDefault(); setActive(0);
    } else if (event.key === "End" && event.ctrlKey) {
      event.preventDefault(); setActive(Math.max(0, ordered.length - 1));
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (event.ctrlKey && sceneAllowed && descriptionSearch && descriptionQueryReady(query)) {
        if (query !== filteredQuery) return;
        onClose(); descriptionSearch.open(query.trim());
      } else run(ordered[current], event.shiftKey);
    }
  };

  let index = -1;
  return <RadixDialog.Root open={open} onOpenChange={(next) => { if (!next) onClose(); }}>
    <RadixDialog.Portal>
      <RadixDialog.Overlay data-design={design} ref={scrimRef} className="ui-dialog__overlay command-palette__overlay" />
      <RadixDialog.Content data-design={design} ref={surfaceRef} className="command-palette" aria-describedby={`${id}-hint`}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          // A row may have opened another dialog (the view's search editor); leave focus there.
          if (modalDialogOpen()) return;
          (openerRef.current?.isConnected ? openerRef.current : fallbackFocus?.())?.focus();
        }}
        onEscapeKeyDown={(event) => { event.preventDefault(); if (event.isComposing || event.keyCode === 229) return; onClose(); }}>
        <RadixDialog.Title className="command-palette__title">찾기</RadixDialog.Title>
        <div className="command-palette__field">
          <TextInput icon={MagnifyingGlassIcon} autoFocus type="text" role="combobox" aria-label="작품, 폴더·캐릭터, 태그, 작가, 메모 또는 메뉴 이름" aria-expanded="true"
            aria-controls={`${id}-list`} aria-autocomplete="list" aria-activedescendant={ordered.length ? optionId(current) : undefined}
            placeholder={findPlaceholder(context.tab)} value={query} spellCheck={false} autoComplete="off"
            onChange={(event) => { setQuery(event.target.value); setExpanded([]); setActiveId(null); }} onKeyDown={onKeyDown}
            onCompositionStart={() => setComposing(true)} onCompositionEnd={() => setComposing(false)} />
        </div>
        <div className="command-palette__scopes" role="group" aria-label="찾기 범위">
          {FIND_SCOPES.map(name => <FilterChip key={name} aria-pressed={scope === name}
            onMouseDown={event => event.preventDefault()} onClick={() => { setScope(name); setExpanded([]); setActiveId(null); }}>{name}</FilterChip>)}
        </div>
        <div ref={listRef} id={`${id}-list`} className="command-palette__list" role="listbox" aria-label="찾기 결과" aria-busy={loading || query !== filteredQuery}>
          <BusyLabel busy={loading && ordered.length === 0} idle={!loading && ordered.length === 0 && <EmptyState inline className="command-palette__empty" title={query.trim() ? "검색 결과 없음" : "최근 항목 없음"} />}><p className="command-palette__empty">이름을 불러오는 중…</p></BusyLabel>
          {displayed.map(({ group, items }, groupIndex) => {
            return <div key={`${group}-${groupIndex}`} role={group === "best" ? undefined : "group"} aria-labelledby={group === "best" ? undefined : `${id}-${group}-${groupIndex}`} className={`command-palette__group${group === "best" ? " command-palette__best" : ""}`}>
              {group !== "best" && <SectionLabel id={`${id}-${group}-${groupIndex}`} className="command-palette__heading" title={NAVIGATION_GROUP_LABELS[group]} />}
              {items.map((entry) => {
                index += 1;
                const own = index;
                return <div key={entry.id} id={optionId(own)} role="option" aria-selected={own === current}
                  aria-label={entry.count === undefined ? (entry.context ? `${entry.label} · ${entry.context}` : undefined) : `${entry.label} ${entry.count.toLocaleString("ko-KR")}개`}
                  aria-current={entry.selected ? "page" : undefined}
                  className={`command-palette__option${entry.detail ? " command-palette__option--detail" : ""}`} onPointerMove={() => { if (own !== current) setActive(own); }}
                  onMouseDown={(event) => event.preventDefault()} onClick={(event) => run(entry, event.shiftKey)}>
                  <FindEntryContent entry={entry} query={filteredQuery} privacy={privacyMode} media={entry.thumbnail && entry.group !== "work" ? <AssetImage src={entry.thumbnail} alt=""/> : undefined}/>
                </div>;
              })}
            </div>;
          })}
        </div>
        {error && <p role="status" className="command-palette__empty">{error}</p>}
        <div id={`${id}-hint`} className="command-palette__foot">
          <span><kbd>↑↓</kbd> 선택 <kbd>Enter</kbd> 열기{hasAlternate && <> <kbd>Shift</kbd>+<kbd>Enter</kbd> 태그 제외</>} <kbd>Esc</kbd> 닫기</span>
          <span>{sceneAllowed && descriptionSearch && <><kbd>Ctrl</kbd>+<kbd>Enter</kbd> 장면 찾기 · </>}<kbd>Tab</kbd> 범위 바꾸기</span>
        </div>
      </RadixDialog.Content>
    </RadixDialog.Portal>
  </RadixDialog.Root>;
}
