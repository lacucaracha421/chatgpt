import {memo, useCallback, useLayoutEffect, useRef, useState, type ReactNode} from 'react';
import {WorkShelf} from '../src/collections/work/WorkShelf';
import {LightCase} from '../src/collections/case/LightCase';
import {workCasePlatform, type CaseData} from '../src/collections/case/CollectionCase';
import {PerRowControl} from '../src/shared/ui/PerRowControl';
import {SpineSizeRow} from '../src/collections/CollectionViewSections';
import {isSpineSize, type SpineSize} from '../src/collections/case/caseDimensions';
import {type CollectionViewSettings, hasBookcase, isCollectionGrouping} from '../src/collections/CollectionList';
import {ViewOptionsSection} from '../src/shared/ui/ViewOptionsSection';
// The shared shelf geometry (rows, planks, the picked case's title) is the PC list's stylesheet.
import '../src/collections/CollectionBrowser.css';
import '../src/collections/collectionShelfRules.css';
import {BottomSheet} from './BottomSheet';
import {useLongPress} from '../src/shared/useLongPress';
import {SegmentedControl} from './ui';
import {useCoverUrl} from './collectionArtwork';
import {collectionCover, type CollectionKind, type CollectionSummary} from './collectionModel';
import './collectionShelf.css';

export type ShelfLayout = 'grid' | 'shelf' | 'bookcase';
export type ShelfView = {layout: ShelfLayout; perRow: number; grouping?: CollectionViewSettings['grouping']; /** Bookcase spine size, saved per Collection type. */spineSize?: SpineSize};
/** Covers or cases per row. The PC offers 5–12; a portrait tablet is about half as wide. */
export const SHELF_PER_ROW = {min: 3, max: 8, fallback: 4} as const;
export const viewKey = (type: CollectionKind) => `lakomics.mobile.collectionView.${type}.v1`;
/** The stored density describes portrait tiles; rotation adds tiles without changing that choice. */
export function shelfColumns(viewportWidth: number, portraitColumns: number = SHELF_PER_ROW.fallback, gap = 12): number {
  const minimumWidth = (144 + gap) * SHELF_PER_ROW.fallback / portraitColumns - gap;
  return Math.max(portraitColumns, Math.floor((viewportWidth - 48 + gap) / (minimumWidth + gap)));
}
export function useShelfColumns(): (portraitColumns: number, gap?: number) => number {
  const [width, setWidth] = useState(() => window.innerWidth);
  useLayoutEffect(() => {
    const resize = () => setWidth(window.innerWidth);
    window.addEventListener('resize', resize);
    return () => window.removeEventListener('resize', resize);
  }, []);
  return (portraitColumns, gap) => shelfColumns(width, portraitColumns, gap);
}
/** Every type starts on the shelf; stored user choices take precedence. */
const fallbackView = (): ShelfView => ({layout: 'shelf', perRow: SHELF_PER_ROW.fallback});

/** Before 배우 묶기 the AV list had its own 작품 · 배우별 tabs; a device left on 배우별 opens grouped by performer. */
const LEGACY_AV_LIST_VIEW_KEY = 'lakomics.mobile.avListView';
function legacyPerformerView(): boolean {
  try { return localStorage.getItem(LEGACY_AV_LIST_VIEW_KEY) === 'performers'; } catch { return false; }
}

function readView(type: CollectionKind): ShelfView {
  const view = readStoredView(type);
  return type === 'av' && !view.grouping && legacyPerformerView() ? {...view, grouping: 'performer'} : view;
}

function readStoredView(type: CollectionKind): ShelfView {
  const fallback = fallbackView();
  try {
    const value = JSON.parse(localStorage.getItem(viewKey(type)) ?? 'null') as Partial<ShelfView> | null;
    if (!value) return fallback;
    return {
      layout: value.layout === 'grid' || value.layout === 'shelf' || (hasBookcase(type) && value.layout === 'bookcase') ? value.layout : fallback.layout,
      perRow: Number.isInteger(value.perRow) ? Math.max(SHELF_PER_ROW.min, Math.min(SHELF_PER_ROW.max, value.perRow!)) : fallback.perRow,
      grouping: isCollectionGrouping(type, value.grouping) ? value.grouping : undefined,
      spineSize: isSpineSize(value.spineSize) ? value.spineSize : undefined,
    };
  } catch { return fallback; }
}

/** The 보기 choice per Collection type, kept on this device. */
export function useShelfViews(): [(type: CollectionKind) => ShelfView, (type: CollectionKind, patch: Partial<ShelfView>) => void] {
  const [views, setViews] = useState(() => Object.fromEntries((['game', 'manga', 'movie', 'av'] as const).map(type => [type, readView(type)])) as Record<CollectionKind, ShelfView>);
  const update = useCallback((type: CollectionKind, patch: Partial<ShelfView>) => setViews(current => {
    const next = {...current[type], ...patch};
    try { localStorage.setItem(viewKey(type), JSON.stringify(next)); } catch { /* The session keeps the view. */ }
    return {...current, [type]: next};
  }), []);
  return [type => views[type], update];
}

/** A work's case for the shared shelf and work case: a game's case follows its owned 기기 first. Without a spine image the case prints its title. */
export function workCaseData(item: CollectionSummary, urls: {front?: string | null; spine?: string | null; back?: string | null}, privacy: boolean): CaseData {
  const cover = collectionCover(item);
  const volume = item.type === 'manga' && cover ? item.volumes?.find(volume => volume.coverArtworkId === cover) : null;
  const focus = volume?.coverFocusX;
  return {title: item.name, author: item.author ?? null, coverFocus: typeof focus === 'number' && focus >= 0 && focus <= 1 ? focus : null,
    volumeNumber: volume?.volumeNumber === 1 ? 1 : null, publisher: item.publisher ?? null, developer: item.developer ?? null, platform: workCasePlatform(item.type, item.platforms, item.ownedPlatform), front: urls.front ?? null, spine: urls.spine ?? null, back: urls.back ?? null, privacy};
}

// Case data is all scalar. Parent picking/count updates must not redraw unchanged 3D faces.
const ShelfObject = memo(LightCase, (before, after) => before.selected === after.selected &&
  before.frontPending === after.frontPending && before.spinePending === after.spinePending &&
  Object.keys(before.data).length === Object.keys(after.data).length &&
  Object.entries(before.data).every(([key, value]) => value === after.data[key as keyof CaseData]));

/**
 * One work on the shelf: the shared light case with its title under the plank. A first tap
 * turns the case to the front (picks it); a tap on the picked case opens the work.
 */
export function ShelfTile({item, revision, active, privacy, picked, extra, onTap, onActions}: {item: CollectionSummary; revision: string; active: boolean; privacy: boolean; picked: boolean;
  /** More meta under the title (the performer page's date and 이 작품). */extra?: ReactNode; onTap(id: string): void;
  /** Long press opens the work's action sheet. */onActions?(id: string): void}) {
  const press = useLongPress({enabled: !!onActions, onLongPress: () => onActions?.(item.id)});
  return <button type="button" className="collection-card collection-cover-cell" data-collection-id={item.id} aria-selected={picked} aria-label={item.name} {...press.bind} onClick={press.click(() => onTap(item.id))}>
    <TabletCase item={item} revision={revision} active={active} privacy={privacy} picked={picked} className="collection-card__light"/>
    <span className="collection-card__meta"><span className="collection-card__name">{item.name}</span>{extra && <span className="collection-card__extra">{extra}</span>}</span>
  </button>;
}

export function TabletWorkShelf({items, order, currentId, label, revision, active, privacy, onChoose}: {
  items: readonly CollectionSummary[]; order: readonly string[]; currentId: string; label: string;
  revision: string; active: boolean; privacy: boolean; onChoose(id: string): void;
}) {
  const byId = new Map(items.map(item => [item.id, item]));
  const works = order.map(id => byId.get(id)).filter((item): item is CollectionSummary => !!item);
  if (works.length < 2 || !byId.has(currentId)) return null;
  return <WorkShelf items={works} currentId={currentId} label={label} privacy={privacy} onChoose={onChoose}
    renderCase={(item, picked) => <TabletCase item={item} revision={revision} active={active} privacy={privacy} picked={picked}/>}/>;
}

function TabletCase({item, revision, active, privacy, picked, className}: {
  item: CollectionSummary; revision: string; active: boolean; privacy: boolean; picked: boolean; className?: string;
}) {
  const host = useRef<HTMLSpanElement>(null);
  const cover = collectionCover(item);
  const front = useCoverUrl(item, cover, revision, active && !privacy, host);
  // Keep front tickets first; the shared case holds both faces until the spine
  // is ready too (or the readiness cap admits a neutral missing face).
  const spineId = item.type === 'manga' ? null : item.spineArtworkId;
  const spine = useCoverUrl(item, spineId, revision, active && !privacy && !!spineId && (front !== null || (!cover && !item.coverAssetId)), host);
  return <span ref={host} className={className ?? "tablet-miniature"}><ShelfObject data={workCaseData(item, {front, spine: spineId ? spine : null}, privacy)} selected={picked}
      frontPending={!privacy && !!(cover || item.coverAssetId) && !front} spinePending={!privacy && !!spineId && !spine}/></span>;
}

/** 보기: the same choices as the PC menu (배치, 한 줄에 N개), as a bottom sheet. */
export function ShelfViewSheet({type, view, onChange, onClose}: {type: CollectionKind; view: ShelfView; onChange(patch: Partial<ShelfView>): void; onClose(): void}) {
  return <BottomSheet title="보기" onClose={onClose}><div className="ui-view-options__content shelf-view-sheet"><ShelfViewSection type={type} view={view} onChange={onChange}/></div></BottomSheet>;
}
export function ShelfViewSection({type, view, onChange}: {type: CollectionKind; view: ShelfView; onChange(patch: Partial<ShelfView>): void}) {
  const options: {value: ShelfLayout; label: string}[] = [{value: 'grid', label: '격자'}, {value: 'shelf', label: '선반'}, ...(hasBookcase(type) ? [{value: 'bookcase' as const, label: '책장'}] : [])];
  const spineBookcase = view.layout === 'bookcase' && hasBookcase(type);
  return <ViewOptionsSection title="배치">
      <SegmentedControl label="배치" options={options} value={view.layout} onChange={layout => onChange({layout})} fullWidth/>
      {spineBookcase ? <SpineSizeRow value={view.spineSize ?? 'normal'} av={type === 'av' || type === 'movie'} onChange={spineSize => onChange({spineSize})}/>
        : <PerRowControl value={view.perRow} min={SHELF_PER_ROW.min} max={SHELF_PER_ROW.max} onChange={perRow => onChange({perRow})}/>}
    </ViewOptionsSection>;
}
