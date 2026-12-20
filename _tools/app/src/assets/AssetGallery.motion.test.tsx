import { act, cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { AssetGallery } from './AssetGallery';
import type { AssetSummary } from '../library/types';
import { AreaVisible, MotionScope } from '../shared/motion/AreaSwitch';
const measure = vi.hoisted(() => vi.fn());
vi.mock('@tanstack/react-virtual', async importOriginal => {
  const actual = await importOriginal<typeof import('@tanstack/react-virtual')>();
  const observed = new WeakSet();
  return {...actual, useVirtualizer: (...args: Parameters<typeof actual.useVirtualizer>) => {
    const virtualizer = actual.useVirtualizer(...args);
    if (!observed.has(virtualizer)) {
      observed.add(virtualizer);
      const original = virtualizer.measure;
      virtualizer.measure = () => { measure(); original(); };
    }
    return virtualizer;
  }};
});

vi.mock('./galleryRows', async importOriginal => {
  const actual = await importOriginal<typeof import('./galleryRows')>();
  return {...actual, buildJustifiedGalleryRows: vi.fn(actual.buildJustifiedGalleryRows)};
});

const animate = vi.fn((_frames: Keyframe[], _options: KeyframeAnimationOptions) => ({cancel: vi.fn(), onfinish: null as (() => void) | null}));
const asset = (i: number): AssetSummary => ({id: `motion-${i}`, title: null, originalName: `motion-${i}.png`, byteSize: 1, width: 200, height: 200, collectedAt: '2026-10-02T00:00:00Z', favorite: false, sourceUrl: null, sourcePublishedAt: null, creatorName: null, creatorHandle: null, creatorUrl: null, importSource: null, importBatchId: null, originalModifiedAt: null, media: {kind: 'image'}});
beforeEach(() => {
  vi.useFakeTimers();
  Object.defineProperties(HTMLElement.prototype, {
    offsetWidth: {configurable: true, get: () => 840}, clientWidth: {configurable: true, get: () => 840},
    offsetHeight: {configurable: true, get: () => 600}, clientHeight: {configurable: true, get: () => 600},
    animate: {configurable: true, value: animate},
  });
  vi.spyOn(HTMLImageElement.prototype, 'complete', 'get').mockReturnValue(true);
  vi.spyOn(HTMLImageElement.prototype, 'naturalWidth', 'get').mockReturnValue(200);
  vi.stubGlobal('CSS', {supports: () => false});
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function(this: HTMLElement) {
    if (this instanceof HTMLImageElement) return this.closest('[data-gallery-cell]')!.getBoundingClientRect();
    const cell = this.matches('[data-gallery-cell]');
    const scroller = this.closest('.asset-gallery__scroll');
    const x = cell ? parseFloat(this.style.left) : 0;
    const y = cell ? parseFloat(this.style.top) - (scroller?.scrollTop ?? 0) : 0;
    const width = cell ? parseFloat(this.style.width) : 840;
    const height = cell ? parseFloat(this.style.height) : this.classList.contains('asset-gallery__intro') ? 80 : 600;
    return {x, y, top: y, left: x, right: x + width, bottom: y + height, width, height, toJSON() {}};
  });
});
afterEach(() => {cleanup(); delete (HTMLElement.prototype as Partial<HTMLElement>).animate; vi.unstubAllGlobals(); vi.restoreAllMocks(); vi.useRealTimers(); animate.mockClear();});
const tick = async (ms = 32) => { await act(async () => { await vi.advanceTimersByTimeAsync(ms); }); };
const scope = (folder: string, extra = {}) => JSON.stringify({classificationId: folder, sort: 'newest', mediaKind: null, ...extra});

it('keeps the old folder until the decode cap, then swaps in one step without animation', async () => {
  Object.defineProperty(HTMLImageElement.prototype, 'decode', {configurable: true, value: () => new Promise(() => {})});
  try {
    const tree = (folder: string, id: number) => <AssetGallery layout="masonry" items={[asset(id)]} scopeKey={scope(folder)}/>;
    const view = render(tree('old', 0)); animate.mockClear();
    view.rerender(tree('new', 1)); await tick(16 + 249);
    expect(view.container.querySelector('.asset-gallery__folder-snapshot')).not.toBeNull();
    expect(view.container.querySelector('.asset-gallery__scroll')).toHaveAttribute('data-folder-move', 'pending');
    await tick(17);
    expect(view.container.querySelector('.asset-gallery__folder-snapshot')).toBeNull();
    expect(view.container.querySelector('.asset-gallery__scroll')).not.toHaveAttribute('data-folder-move');
    await tick(500);
    expect(animate).not.toHaveBeenCalled();
  } finally { delete (HTMLImageElement.prototype as Partial<HTMLImageElement>).decode; }
});

it('swaps a reduced-motion folder move in one step too', async () => {
  vi.stubGlobal('matchMedia', () => ({matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn()}));
  const tree = (folder: string, id: number) => <AssetGallery layout="masonry" groupDates={false} items={[asset(id)]} scopeKey={scope(folder)}/>;
  const view = render(tree('old', 0)); view.rerender(tree('new', 1));
  expect(view.container.querySelector('.asset-gallery__folder-snapshot')).not.toBeNull();
  await tick();
  expect(view.container.querySelector('.asset-gallery__folder-snapshot')).toBeNull();
  expect(animate).not.toHaveBeenCalled();
});

it('keeps old decoded tiles while new media decodes and cancels a superseded folder before it can swap', async () => {
  let decode!: () => void;
  Object.defineProperty(HTMLImageElement.prototype, 'decode', {configurable: true, value: vi.fn(() => new Promise<void>(resolve => {decode = resolve;}))});
  try {
    const tree = (folder: string, id: number, privacyMode = false) => <AssetGallery layout="masonry" items={[asset(id)]} scopeKey={scope(folder)} privacyMode={privacyMode}/>;
    const view = render(tree('old', 0)); animate.mockClear(); view.rerender(tree('new', 1)); await tick();
    expect(view.container.querySelector('.asset-gallery__scroll')).toHaveAttribute('data-folder-move', 'pending');
    expect(view.container.querySelector('.asset-gallery__folder-snapshot img')).toHaveAttribute('alt', 'motion-0.png');
    const staleDecode = decode;
    view.rerender(tree('third', 2)); await tick();
    await act(async () => staleDecode());
    expect(view.container.querySelector('.asset-gallery__scroll')).toHaveAttribute('data-folder-move', 'pending');
    await act(async () => decode());
    expect(view.container.querySelector('.asset-gallery__folder-snapshot')).toBeNull();
    expect(view.container.querySelector('.asset-gallery__scroll')).not.toHaveAttribute('data-folder-move');
    expect(animate).not.toHaveBeenCalled();
    view.rerender(tree('third', 2, true));
    expect(view.container.querySelector('.asset-gallery__folder-snapshot')).toBeNull();
    view.unmount(); expect(vi.getTimerCount()).toBe(0);
  } finally { delete (HTMLImageElement.prototype as Partial<HTMLImageElement>).decode; }
});

describe('tiles that arrive after a refresh fade in (user 2026-10-13)', () => {
  const first = Array.from({length: 6}, (_, i) => asset(i));
  const gallery = (items: AssetSummary[], scopeKey = scope('arrivals'), extra: Partial<React.ComponentProps<typeof AssetGallery>> = {}, visible = true) =>
    <MotionScope><AreaVisible.Provider value={visible}><AssetGallery layout="masonry" groupDates={false} items={items} scopeKey={scopeKey} {...extra}/></AreaVisible.Provider></MotionScope>;
  const arriving = (view: ReturnType<typeof render>) => [...view.container.querySelectorAll<HTMLElement>('[data-asset-id][data-arrival]')].map(tile => tile.dataset.assetId);
  const shown = (view: ReturnType<typeof render>) => [...view.container.querySelectorAll<HTMLElement>('[data-asset-id]')].map(tile => tile.dataset.assetId);

  it('shows arrivals at once with reduced motion', async () => {
    vi.stubGlobal('matchMedia', () => ({matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn()}));
    const view = render(gallery(first)); await tick();
    view.rerender(gallery([asset(100), ...first]));
    expect(shown(view)).toContain('motion-100');
    expect(arriving(view)).toEqual([]);
  });
});
