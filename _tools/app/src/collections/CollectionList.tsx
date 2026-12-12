import { SectionLabel } from "../shared/ui/SectionLabel";
import "./collectionShelfRules.css";
import { useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { flushSync } from "react-dom";
import type { CollectionSummary, CollectionType } from "../library/types";
import { casePlatform } from "./case/CollectionCase";
import { CASE_MM, isSpineSize, workCaseSize, type SpineSize } from "./case/caseDimensions";
import { collectionReleaseYear } from "./collectionFormat";

/** 격자 is flat front covers, 선반 the turned cases on planks, 책장 the bookcase (manga volumes; for games and AV the spine-only shelf). */
export type CollectionViewSettings = { layout: "grid" | "shelf" | "bookcase"; perRow: number; grouping: "device" | "year" | "sort" | "decade" | "director" | "performer"; /** Bookcase spine size, saved per Collection type. */ spineSize?: SpineSize };
/** Which types have a 책장 in their 보기 menu. */
export const hasBookcase = (type: CollectionType) => type === "manga" || type === "game" || type === "av" || type === "movie";
export function isCollectionGrouping(type: CollectionType, value: unknown): value is CollectionViewSettings["grouping"] {
  return (type === "movie" ? ["sort", "decade", "director"] : type === "av" ? ["sort", "performer"] : ["device", "year", "sort"]).includes(value as string);
}
/**
 * Groups a caller builds itself (AV by performer): `key` identifies the group, `heading` replaces the plain section
 * label. One work may stand in several groups; its cells are keyed per group.
 */
export type CollectionListGroup<T> = { key: string; label: string; items: T[]; heading?: ReactNode };
type ShelfItem = Pick<CollectionSummary, "id" | "type"> & Partial<Pick<CollectionSummary, "platforms" | "year" | "releaseDate" | "director">>;
function initialViews(): Record<CollectionType, CollectionViewSettings> {
  return Object.fromEntries((["game", "manga", "movie", "av"] as const).map(type => {
    const fallback: CollectionViewSettings = { layout: "shelf", perRow: 8, grouping: type === "movie" || type === "av" ? "sort" : "device", spineSize: "normal" };
    try {
      const value = JSON.parse(localStorage.getItem(`lakomics.collections.view.${type}.v1`) ?? "null");
      if (value) return [type, { layout: value.layout === "grid" || value.layout === "shelf" || (hasBookcase(type) && value.layout === "bookcase") ? value.layout : fallback.layout, perRow: Number.isInteger(value.perRow) ? Math.max(5, Math.min(12, value.perRow)) : 8, grouping: isCollectionGrouping(type, value.grouping) ? value.grouping : fallback.grouping, spineSize: isSpineSize(value.spineSize) ? value.spineSize : "normal" }];
    } catch { /* Use the approved start state when storage is unavailable. */ }
    return [type, fallback];
  })) as Record<CollectionType, CollectionViewSettings>;
}
export function useCollectionView(type: CollectionType) {
  const [views, setViews] = useState(initialViews);
  function update(patch: Partial<CollectionViewSettings>) {
    const next = { ...views[type], ...patch };
    try { localStorage.setItem(`lakomics.collections.view.${type}.v1`, JSON.stringify(next)); } catch { /* The current session keeps the view. */ }
    setViews(current => ({ ...current, [type]: next }));
  }
  return [views[type], update] as const;
}
export function shelfGroups<T extends ShelfItem>(items: T[], grouping: CollectionViewSettings["grouping"]): { label: string; items: T[] }[] {
  if (items[0]?.type === "movie" && (grouping === "decade" || grouping === "director")) {
    const groups = new Map<string, T[]>();
    for (const item of items) {
      const year = collectionReleaseYear(item);
      const label = grouping === "director" ? item.director?.trim() || "" : year ? `${Math.floor(year / 10) * 10}년대` : "개봉일 없음";
      const group = groups.get(label) ?? []; group.push(item); groups.set(label, group);
    }
    if (grouping === "decade") return [...groups].map(([label, items]) => ({ label, items }));
    const repeated = [...groups].filter(([label, works]) => label && works.length >= 2);
    const directors = new Set(repeated.map(([label]) => label));
    const rest = items.filter(item => !directors.has(item.director?.trim() || ""));
    return [...repeated.map(([label, items]) => ({ label, items })), ...(rest.length ? [{ label: "그 밖의 감독", items: rest }] : [])];
  }
  if (items[0]?.type !== "game" || grouping === "sort" || grouping === "decade" || grouping === "director") return [{ label: "", items }];
  if (grouping === "device") {
    const nintendo = (item: T) => ["sw", "sw2"].includes(casePlatform(item.platforms ?? null)) || /nintendo|닌텐도|wii|gamecube/i.test(item.platforms ?? "");
    return [{ label: "닌텐도", items: items.filter(nintendo) }, { label: "PS · Xbox · PC", items: items.filter(item => !nintendo(item)) }].filter(group => group.items.length);
  }
  const groups = new Map<string, T[]>();
  for (const item of items) {
    const label = item.releaseDate?.slice(0, 4) ?? (item.year ? String(item.year) : "발매일 없음");
    const group = groups.get(label) ?? []; group.push(item); groups.set(label, group);
  }
  return [...groups].map(([label, works]) => ({ label, items: works }));
}
/**
 * The front ratio a type's shelf cases are known to stand at, from its package size rather than loaded artwork: an AV
 * jacket is a DVD case, a film its 2:3 poster board. A row then reserves only the height that front reaches at the cell
 * width (`--row-ratio`, fitted in collectionShelfRules.css and per client like the case face), so a single case has no
 * empty band above it. Games and manga vary by device or edition and keep the approved 2:3 turned-cover reservation.
 */
export function shelfRowRatio(type: CollectionType | undefined): number | null {
  const size = type === "av" ? CASE_MM.av : type === "movie" ? workCaseSize("film") : null;
  return size ? size.width / size.height : null;
}
// Half a viewport keeps scrolling prepared without decoding a second screen on entry;
// a wider exit band prevents unmount/remount thrashing on small scroll reversals.
const SHELF_OVERSCAN_VIEWPORTS = .5;
const SHELF_EXIT_OVERSCAN_VIEWPORTS = 1;

// Give the front of each case room to turn, then balance short exhibitions across rows.
function galleryColumns(count: number, width: number, gap: number) {
  const capacity = Math.max(1, Math.min(8, Math.floor((width + gap) / (124 + gap))));
  const rows = Math.max(1, Math.ceil(count / capacity));
  return Math.max(1, Math.ceil(count / rows));
}

/** Flat, keyed cells retain shelf geometry even while their cases are outside the window. */
export function CollectionList<T extends ShelfItem>({ items, view, render, label, onPick, showcase = false, windowRows = false, pickedId, restoredFocusId, groups: customGroups }: {
  items: T[]; view: CollectionViewSettings; render(item: T): ReactNode; label: string;
  /** Replaces the type's own grouping, on the shelf and the grid alike (not with `showcase`). */
  groups?: CollectionListGroup<T>[];
  onPick(id: string): void;
  /** A horizontal rail (true), or a full exhibition with automatic or user-selected columns. */
  showcase?: boolean | "auto" | "fixed";
  /** Opt in to vertical rows, or visible columns for a single-plank showcase. */
  windowRows?: boolean; pickedId?: string | null; restoredFocusId?: string | null;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const measureWindow = useRef<(() => void) | null>(null);
  const [nearRows, setNearRows] = useState<Set<number>>(() => new Set([1, 2]));
  const [focusedId, setFocusedId] = useState<string | null>(null);
  const [metrics, setMetrics] = useState({ width: 960, gap: 16, padding: 48 });
  useLayoutEffect(() => {
    const element = ref.current; if (!element) return;
    const measure = () => {
      if (element.clientWidth <= 0) return;
      const style = getComputedStyle(element);
      const next = { width: element.clientWidth, gap: Number.parseFloat(style.columnGap) || 16,
        padding: (Number.parseFloat(style.paddingLeft) || 24) + (Number.parseFloat(style.paddingRight) || 24) };
      setMetrics(current => current.width === next.width && current.gap === next.gap && current.padding === next.padding ? current : next);
    };
    measure();
    // Changing columns changes the observed height. Keep the initial layout synchronous,
    // then coalesce resize notifications outside the observer's own delivery cycle.
    let frame = 0;
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => {
      if (!frame) frame = requestAnimationFrame(() => { frame = 0; measure(); });
    });
    observer?.observe(element);
    return () => { observer?.disconnect(); if (frame) cancelAnimationFrame(frame); };
  }, []);
  const shelf = view.layout === "shelf";
  const gallery = showcase === "auto" || showcase === "fixed";
  const singleRow = showcase === true;
  // Preserve the chosen density at a 1280px window (including the 64px area rail).
  const referenceWidth = 1280 - 64 - metrics.padding;
  const available = metrics.width - metrics.padding;
  const perRow = showcase === "auto" ? galleryColumns(items.length, available, metrics.gap)
    : showcase === "fixed" ? view.perRow
    : shelf ? Math.max(view.perRow, Math.floor((available + metrics.gap) / ((referenceWidth + metrics.gap) / view.perRow))) : view.perRow;
  const trackWidth = Math.max(1, (available - metrics.gap * (perRow - 1)) / perRow);
  const cellWidth = gallery ? Math.min(256, trackWidth) : trackWidth;
  // Approved shelf geometry reserves the turned cover and the 22px spine.
  const height = gallery ? Math.min(344, cellWidth / .76) : Math.min(300, Math.max(1, (cellWidth - 13) / (.8 * (2 / 3))));
  const rowRatio = shelf ? shelfRowRatio(items[0]?.type) : null;
  const grouping = view.grouping;
  const windowed = windowRows && shelf;
  const { groups, positions, ordered, rowStarts } = useMemo(() => {
    const groups: CollectionListGroup<T>[] = customGroups && !showcase ? customGroups
      : (shelf && !showcase ? shelfGroups(items, grouping) : [{ label: "", items }]).map(group => ({ ...group, key: group.label }));
    const ordered = groups.flatMap(group => group.items);
    const positions: { row: number; column: number }[] = [];
    const rowStarts: { row: number; index: number }[] = [];
    let row = 1;
    for (const group of groups) {
      if (group.label) row++;
      group.items.forEach((_, index) => {
        const itemRow = singleRow ? row : row + Math.floor(index / perRow);
        if (index % perRow === 0 && (!singleRow || index === 0)) rowStarts.push({ row: itemRow, index: positions.length });
        const remaining = group.items.length - (index - index % perRow);
        const offset = gallery ? Math.max(0, perRow - remaining) / 2 : 0;
        positions.push({ row: itemRow, column: singleRow ? index : index % perRow + offset });
      });
      row += Math.ceil(group.items.length / perRow);
    }
    return { groups, positions, ordered, rowStarts };
  }, [items, shelf, showcase, grouping, perRow, customGroups, singleRow, gallery]);

  useLayoutEffect(() => {
    if (!windowed) return;
    const element = ref.current;
    const root = element?.closest<HTMLElement>(".collection-browser__list-scroll, .collection-scroll");
    if (!element || !root) return;
    // Empty cell wrappers have exactly the card height. Read actual grid positions so group
    // headings, padding, resize and a folded Showcase need no estimated offsets.
    const cells = (singleRow ? positions.map((_, index) => ({ row: index + 1, index })) : rowStarts).map(({ row, index }) => ({ row,
      cell: element.querySelector<HTMLElement>(`[data-list-index="${index}"]`)! }));
    let lastGeometry: number[] | null = null;
    let cachedLayout: number[] | null = null;
    let cachedRects: { row: number; top: number; bottom: number; left: number; right: number }[] = [];
    let currentNear = new Set<number>();
    const measure = () => {
      if (root.clientHeight <= 0) return;
      const scrollTop = root.scrollTop, scrollLeft = element.scrollLeft;
      const top = root.getBoundingClientRect().top + root.clientTop;
      const bounds = element.getBoundingClientRect();
      // Cell shells have fixed track heights. Parent updates often leave all geometry unchanged;
      // avoid rereading every row then, while still noticing a moved list or restored scroll.
      const geometry = [top, scrollTop, root.clientHeight, bounds.top, bounds.left, bounds.width, bounds.height, scrollLeft];
      if (lastGeometry && geometry.every((value, index) => value === lastGeometry![index])) return;
      lastGeometry = geometry;
      // Row positions relative to scroll origin stay constant while the list's own layout is unchanged,
      // so scrolling computes visible rows without per-row getBoundingClientRect() reflows.
      const layout = [bounds.top + scrollTop, bounds.left + scrollLeft, bounds.width, bounds.height];
      if (!cachedLayout || !layout.every((value, index) => value === cachedLayout![index])) {
        cachedLayout = layout;
        cachedRects = cells.map(({ row, cell }) => {
          const rect = cell.getBoundingClientRect();
          return { row, top: rect.top + scrollTop, bottom: rect.bottom + scrollTop, left: rect.left + scrollLeft, right: rect.right + scrollLeft };
        });
      }
      const enterOverscan = root.clientHeight * SHELF_OVERSCAN_VIEWPORTS;
      const exitOverscan = root.clientHeight * SHELF_EXIT_OVERSCAN_VIEWPORTS;
      const enterHorizontal = element.clientWidth * SHELF_OVERSCAN_VIEWPORTS;
      const exitHorizontal = element.clientWidth * SHELF_EXIT_OVERSCAN_VIEWPORTS;
      const next = new Set<number>();
      for (const rect of cachedRects) {
        const held = currentNear.has(rect.row);
        const overscan = held ? exitOverscan : enterOverscan;
        const rectTop = rect.top - scrollTop, rectBottom = rect.bottom - scrollTop;
        const verticallyNear = rectBottom >= top - overscan && rectTop <= top + root.clientHeight + overscan;
        if (!verticallyNear) continue;
        if (singleRow) {
          const horizontalMargin = held ? exitHorizontal : enterHorizontal;
          const rectLeft = rect.left - scrollLeft, rectRight = rect.right - scrollLeft;
          if (rectRight < bounds.left - horizontalMargin || rectLeft > bounds.right + horizontalMargin) continue;
        }
        next.add(rect.row);
      }
      currentNear = next;
      setNearRows(current => current.size === next.size && [...next].every(row => current.has(row)) ? current : next);
    };
    measureWindow.current = measure;
    // The browser restores scroll in its parent layout effect, after this first measurement.
    const frame = requestAnimationFrame(() => flushSync(measure));
    const onScroll = () => flushSync(measure);
    root.addEventListener("scroll", onScroll, { passive: true });
    if (singleRow) element.addEventListener("scroll", onScroll, { passive: true });
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => flushSync(measure));
    observer?.observe(root); observer?.observe(element);
    return () => { measureWindow.current = null; cancelAnimationFrame(frame); root.removeEventListener("scroll", onScroll); element.removeEventListener("scroll", onScroll); observer?.disconnect(); };
  }, [windowed, rowStarts, positions, singleRow, height]);
  // Also measure after parent renders that move the list without resizing it (Showcase fold).
  useLayoutEffect(() => { measureWindow.current?.(); });

  const pinnedRows = useMemo(() => new Set(windowed ? ordered.flatMap((item, index) =>
    item.id === pickedId || item.id === focusedId || item.id === restoredFocusId ? [singleRow ? index + 1 : positions[index].row] : []) : []),
  [windowed, ordered, positions, singleRow, pickedId, focusedId, restoredFocusId]);
  // Width-only measurements update the CSS geometry without drawing every case again.
  const children = useMemo(() => {
    const children: ReactNode[] = [];
    let row = 1, itemIndex = 0;
    for (const group of groups) {
      if (group.label) children.push(<div key={`group:${group.key}`} className="collection-list__group" style={{ gridRow: row++, gridColumn: "1 / -1" }}>{group.heading ?? <SectionLabel title={group.label} count={group.items.length} />}</div>);
      group.items.forEach(item => {
        const position = positions[itemIndex];
        const windowKey = singleRow ? itemIndex + 1 : position.row;
        children.push(<div key={customGroups ? `${group.key}/${item.id}` : item.id} className="collection-list__cell" data-list-index={itemIndex++}
          style={{ gridRow: position.row, gridColumn: Math.floor(position.column) + 1,
            insetInlineStart: position.column % 1 ? "calc((100% + var(--gallery-gap)) / 2)" : undefined,
            height: windowed ? "calc(var(--case-height) + 80px)" : undefined }}>
          {!windowed || nearRows.has(windowKey) || pinnedRows.has(windowKey) ? render(item) : null}
        </div>);
      });
      for (let index = 0; index < (singleRow ? Math.min(1, group.items.length) : Math.ceil(group.items.length / perRow)); index++) {
        children.push(<div key={`plank:${group.key}:${index}`} className="collection-list__plank" aria-hidden="true" style={{ gridRow: row + index, gridColumn: singleRow ? `1 / ${Math.max(perRow, group.items.length) + 1}` : "1 / -1" }} />);
      }
      row += Math.ceil(group.items.length / perRow);
    }
    return children;
  }, [groups, positions, perRow, singleRow, render, windowed, nearRows, pinnedRows, customGroups]);
  return <div ref={ref} className={`collection-list collection-list--${shelf ? "shelf" : "grid"}${singleRow ? " collection-list--showcase" : ""}${gallery ? " collection-list--gallery" : ""}${rowRatio ? " collection-list--fitted" : ""}`} role="group" aria-label={label}
    data-per-row={perRow} style={{ "--columns": perRow, "--cell-width": `${cellWidth}px`, "--case-reserve": `${height}px`, ...(rowRatio ? { "--row-ratio": rowRatio.toFixed(4) } : {}) } as CSSProperties}
    onFocusCapture={event => {
      const card = (event.target as HTMLElement).closest<HTMLElement>("[data-collection-id]");
      if (windowed && card) setFocusedId(card.dataset.collectionId ?? null);
    }}
    onBlurCapture={event => { if (windowed && !event.currentTarget.contains(event.relatedTarget as Node | null)) setFocusedId(null); }}
    onKeyDown={event => {
      const cell = (event.target as HTMLElement).closest<HTMLElement>("[data-list-index]"); if (!cell || event.altKey || event.metaKey || event.ctrlKey) return;
      let index = Number(cell.dataset.listIndex);
      if (event.key === "ArrowRight") index++; else if (event.key === "ArrowLeft") index--;
      else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        const current = positions[index], direction = event.key === "ArrowDown" ? 1 : -1;
        const nextRows = positions.filter(position => (position.row - current.row) * direction > 0).map(position => position.row);
        const nextRow = direction === 1 ? Math.min(...nextRows) : Math.max(...nextRows);
        let distance = Infinity;
        positions.forEach((position, candidate) => {
          if (position.row === nextRow && Math.abs(position.column - current.column) < distance) { distance = Math.abs(position.column - current.column); index = candidate; }
        });
      } else return;
      event.preventDefault(); index = Math.max(0, Math.min(ordered.length - 1, index));
      if (ordered[index]) {
        // Commit the target row before querying/focusing its previously unmounted button.
        if (windowed) flushSync(() => setFocusedId(ordered[index].id));
        onPick(ordered[index].id);
      }
      ref.current?.querySelector<HTMLElement>(`[data-list-index="${index}"] [data-collection-id]`)?.focus();
    }}>{children}</div>;
}
