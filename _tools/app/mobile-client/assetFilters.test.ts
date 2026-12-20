import {describe, expect, it} from 'vitest';
import { EMPTY_FILTERS, assertAppliedQuery, filterKey, filterParams, filterVersionOf, seedOf, sortOf, withSort, withSubtree } from './assetFilters';
import type {AssetFiltersValue} from './types';

const filters = (over: Partial<AssetFiltersValue> = {}): AssetFiltersValue => ({...EMPTY_FILTERS, ...over});
/** The parameter names the backend agent agreed, spelled once so a rename fails here. */
const params = (value: AssetFiltersValue) => [...filterParams(value)].map(([key, entry]) => [key, entry]);

describe('asset filter parameters', () => {
  it('uses the agreed wire names and values for media and aspect', () => {
    expect(params(filters({media:'images'}))).toEqual([['media_kind', 'images']]);
    expect(params(filters({media:'videos'}))).toEqual([['media_kind', 'videos']]);
    expect(params(filters({aspect:'square'}))).toEqual([['aspect_ratio', 'square']]);
    expect(params(filters({aspect:'landscape'}))).toEqual([['aspect_ratio', 'landscape']]);
    expect(params(filters({aspect:'portrait'}))).toEqual([['aspect_ratio', 'portrait']]);
  });
  it('never emits a min that reaches or exceeds its own max', () => {
    for (const bucket of ['under_30s','30s_1m','1m_5m','over_5m'] as const) {
      const entries = Object.fromEntries(params(filters({duration:bucket})));
      if (entries.duration_ms_min === undefined || entries.duration_ms_max === undefined) continue;
      expect(Number(entries.duration_ms_min)).toBeLessThan(Number(entries.duration_ms_max));
    }
  });
  it('keys the cache on exactly the request fields, order-stably', () => {
    expect(filterKey(filters({media:'images', aspect:'square'}))).toBe(filterKey(filters({aspect:'square', media:'images'})));
    expect(filterKey(filters({media:'images'}))).not.toBe(filterKey(filters({media:'videos'})));
    expect(filterKey(filters({aspect:'portrait'}))).toBe('aspect_ratio=portrait');
  });
});

/**
 * The contract version is the single normalization point, so it is tested directly here:
 * every scope's guard reads this function, and a wrong answer would silently disable the
 * protection against presenting an unfiltered page as a filtered one.
 */
describe('filter contract normalization', () => {
  it('refuses an undeclared, alternative or future contract', () => {
    // The only agreed wire name is `filterVersion`. Guessing a snake_case variant would let a
    // server that never agreed the contract pass the guard it exists to satisfy.
    expect(filterVersionOf({filter_version:1})).toBeNull();
    expect(filterVersionOf({})).toBeNull();
    expect(filterVersionOf({filterVersion:2})).toBeNull();
    expect(filterVersionOf({filterVersion:0})).toBeNull();
    expect(filterVersionOf({filterVersion:'1'})).toBeNull();
    expect(filterVersionOf({filterVersion:1.5})).toBeNull();
    expect(filterVersionOf(null)).toBeNull();
    expect(filterVersionOf('filterVersion:1')).toBeNull();
  });
});

describe('sort, shuffle seed and folder subtree', () => {
  const SEED = 'a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6';
  it('puts the sort, the seed and the mode in the request identity, so no cache or cursor is shared across them', () => {
    const keys = [EMPTY_FILTERS, withSort(EMPTY_FILTERS, 'oldest'), withSort(EMPTY_FILTERS, 'favorites'),
      withSort(EMPTY_FILTERS, 'random', SEED), withSort(EMPTY_FILTERS, 'random', 'ffffffffffffffffffffffffffffffff'),
      withSubtree(EMPTY_FILTERS, true), withSubtree(withSort(EMPTY_FILTERS, 'favorites'), true)].map(filterKey);
    expect(new Set(keys).size).toBe(keys.length);
  });
  it('drops the seed when leaving a shuffle and treats a shuffle without a usable seed as newest', () => {
    const shuffled = withSort(EMPTY_FILTERS, 'random', SEED);
    expect(seedOf(shuffled)).toBe(SEED);
    expect(seedOf(withSort(shuffled, 'oldest'))).toBeUndefined();
    expect((withSort(shuffled, 'oldest') as {seed?: string}).seed).toBeUndefined();
    expect(sortOf({...EMPTY_FILTERS, sort: 'random'} as never)).toBe('newest');
    expect(sortOf({...EMPTY_FILTERS, sort: 'random', seed: 'short'} as never)).toBe('newest');
    expect(sortOf({...EMPTY_FILTERS, sort: 'bogus'} as never)).toBe('newest');
    expect(params({...EMPTY_FILTERS, sort: 'random'} as never)).toEqual([]);
  });
});

describe('refusing a page the server did not answer under the requested query', () => {
  const SEED = 'a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6';
  it('requires the echo for a subtree page and a ranked page', () => {
    expect(() => assertAppliedQuery({searchFilters: {}}, withSubtree(EMPTY_FILTERS, true))).toThrow(/하위 폴더/);
    expect(() => assertAppliedQuery({searchFilters: {subtree: 1}}, withSubtree(EMPTY_FILTERS, true))).not.toThrow();
    expect(() => assertAppliedQuery({}, withSort(EMPTY_FILTERS, 'favorites'))).toThrow(/정렬/);
    expect(() => assertAppliedQuery({searchFilters: {sort: 'favorites'}}, withSort(EMPTY_FILTERS, 'favorites'))).not.toThrow();
    expect(() => assertAppliedQuery({searchFilters: {sort: 'favorites'}}, withSort(EMPTY_FILTERS, 'random', SEED))).toThrow(/정렬/);
    expect(() => assertAppliedQuery({searchFilters: {sort: 'random'}}, withSort(EMPTY_FILTERS, 'random', SEED))).not.toThrow();
    expect(() => assertAppliedQuery(null, withSort(withSubtree(EMPTY_FILTERS, true), 'random', SEED))).toThrow();
  });
});
