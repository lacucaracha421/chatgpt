import {assetSearchParams,assetSearchSelectionKey} from '../src/assets/assetSearch';
import {displayDate} from '../src/shared/displayDate';
import type {Asset, AssetFiltersValue, Page, PageWire, View} from './types';
import {EMPTY_FILTERS, filterKey, filterVersionOf, savedDayKey, withFilters} from './assetFilters';
import {formatDuration} from '../src/assets/assetMetadata';
import {descriptionPath} from './descriptionSearch';
export const PAGE_SIZE = 40;
/** Thumbnail size: 0 (크게) … 2 (촘촘하게) in half steps; 1 (균형) is the default. */
export const DENSITIES = ['크게', '조금 크게', '균형', '조금 촘촘하게', '촘촘하게'] as const;
export const DEFAULT_DENSITY = 1;
export const densityIndex = (density: number) => Math.round(density * 2);
export const densityOf = (index: number) => index / 2;
/** Stored before the slider as 0, 1 or 2; half steps are new. Anything else falls back to 균형. */
export function validDensity(value: unknown) { return typeof value === 'number' && value >= 0 && value <= 2 && Number.isInteger(value * 2) ? value : DEFAULT_DENSITY; }
/** 290px at 크게, 220px at 균형, 150px at 촘촘하게, straight in between. */
export function rowHeight(density: number, width: number) { return Math.min(290 - 70 * validDensity(density), width * .78); }
/**
 * The navigation identity of one view, including its filters.
 *
 * Filters belong to the committed query, not to a decoration on top of it, so two
 * filter sets are two different views. Leaving them out of this key would let a
 * restored position or a cached page from one filter set be reused for another.
 */
export function viewKey(view: View, filters: AssetFiltersValue = EMPTY_FILTERS) {
  const base = `${view.tab}:${view.savedDay ? savedDayKey(view.savedDay) + ":" : ""}${view.root?'root':''}:${view.characters?`characters:${view.characterNode??''}`:''}:${view.classification ?? ''}:${view.revisit ?? ''}${view.description?`:description:${view.description.force?'force':'gated'}:${view.description.query}`:''}`;
  const unsorted = view.unclassified ? `${base}:unclassified` : base;
  const scope = view.album ? `${base}:album:${JSON.stringify(view.album)}` : unsorted;
  const key = [filterKey(filters),assetSearchSelectionKey(view.search)].filter(Boolean).join(':');
  return key ? `${scope}:${key}` : scope;
}
export function pagePath(view: View, cursor: string | null, filters: AssetFiltersValue = EMPTY_FILTERS, limit = PAGE_SIZE) {
  // A 내용 검색 view is one ranked list (no cursor, no filters): the server answers the top 200 at once.
  if (view.description) return descriptionPath(view.description);
  const params = assetSearchParams(new URLSearchParams({limit: String(limit)}),view.search,!view.album);
  if (cursor) params.set('cursor', cursor);
  if (view.savedDay) {
    params.set('saved_day',savedDayKey(view.savedDay));
    params.set('media_kind','images');
    return `/v1/library/assets?${params}`;
  }
  if (view.unclassified) params.set('unclassified', '1');
  if (view.album) {
    params.set('libraryId',view.album.libraryId);params.set('epoch',String(view.album.epoch));params.set('albumId',view.album.id);
    return withFilters(`/v1/albums/assets?${params}`,filters);
  }
  if (view.classification&&!params.getAll('classification_id').includes(view.classification)) params.append('classification_id', view.classification);
  const path = view.revisit === 'date' ? '/v1/library/revisit/date' : view.revisit
    ? `/v1/library/revisit/creator/${encodeURIComponent(view.revisit)}/assets` : '/v1/library/assets';
  // Revisit views are a different question from a filtered gallery, so the controls are
  // not offered there and the filters are not sent. Passing them anyway would silently
  // narrow a Revisit list the user did not ask to filter.
  const query = `${path}?${params}`;
  return path === '/v1/library/assets' ? withFilters(query, filters) : query;
}
export function ratio(asset: Asset) {
  const r = asset.ratio ?? (Number(asset.width) / Number(asset.height));
  return Number.isFinite(r) && r > 0 ? r : 1;
}
export interface Row { items: {asset: Asset; width: number; index: number}[]; height: number }
export function justifiedRows(assets: Asset[], width: number, target: number, gap = 10): Row[] {
  if (!(width > 0) || !(target > 0)) return [];
  const rows: Row[] = [];
  let current: {asset: Asset; index: number}[] = [], sum = 0;
  const flush = (last: boolean) => {
    const height = Math.max(1, Math.min(last ? target : Infinity, (width - gap * (current.length - 1)) / sum));
    rows.push({height, items: current.map(item => ({...item, width: ratio(item.asset) * height}))});
    current = []; sum = 0;
  };
  assets.forEach((asset, index) => {
    current.push({asset, index}); sum += ratio(asset);
    if (sum * target + gap * (current.length - 1) >= width) flush(false);
  });
  if (current.length) flush(true);
  return rows;
}
/** Only the current generation may publish, including after failures or cancellation. */
export class RequestGate {
  private generation = 0;
  private controller?: AbortController;
  begin() { this.controller?.abort(); this.controller = new AbortController(); return {id: ++this.generation, signal: this.controller.signal}; }
  current(id: number) { return id === this.generation && !this.controller?.signal.aborted; }
  cancel() { this.generation++; this.controller?.abort(); }
}
export function normalizePage(page: PageWire): Page {
  const seen = new Set<string>();
  const declared = filterVersionOf(page);
  return {items: (Array.isArray(page.items) ? page.items : []).filter(item => item?.id && !seen.has(item.id) && !!seen.add(item.id)),
    has_more: !!page.has_more && typeof page.next_cursor === 'string' && !!page.next_cursor,
    next_cursor: typeof page.next_cursor === 'string' ? page.next_cursor : null,
    // Normalized from the single agreed wire name, and left absent when the server declared
    // nothing so the guards can refuse it rather than treat it as satisfied.
    ...(declared === null ? {} : {filter_version: declared})};
}
export async function mapBounded<T, R>(items: T[], limit: number, work: (item: T) => Promise<R>, signal?: AbortSignal): Promise<R[]> {
  const results: R[] = new Array(items.length); let next = 0;
  await Promise.all(Array.from({length: Math.min(limit, items.length)}, async () => {
    while (next < items.length) {
      if (signal?.aborted) throw new DOMException('Cancelled', 'AbortError');
      const index = next++; results[index] = await work(items[index]);
    }
  }));
  return results;
}
export function imageNeighbours(items: Asset[], index: number) { return [items[index - 1], items[index + 1]].filter((a): a is Asset => !!a && a.kind !== 'video' && !a.pending); }
export function fitTransform(scale: number, x: number, y: number, width: number, height: number, aspect: number) {
  const fitW = Math.min(width,height * aspect), fitH = Math.min(height,width / aspect);
  const boundX = Math.max(0,(fitW * scale - width)/2), boundY = Math.max(0,(fitH * scale - height)/2);
  return {scale,x:Math.max(-boundX,Math.min(boundX,x)),y:Math.max(-boundY,Math.min(boundY,y))};
}
export function dateLabel(asset: Asset) {
  const value = asset.collected_at ?? asset.created_at;
  const date = value ? new Date(value) : null;
  return date && Number.isFinite(date.getTime()) ? displayDate(value) : '날짜 없음';
}
/**
 * A video's playtime as `m:ss` / `h:mm:ss`, or an empty string when the server did
 * not send a usable duration. Zero is a legal duration and is rendered as `0:00`
 * rather than treated as missing.
 */
export function durationLabel(asset: Asset) {
  return formatDuration(asset.duration_ms);
}
