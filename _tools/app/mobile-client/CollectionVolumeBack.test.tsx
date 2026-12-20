import {useMemo} from 'react';
import { cleanup } from '@testing-library/react';
import {afterEach, expect, it, vi} from 'vitest';
import { sharedVolume } from './CollectionWork';
import type { CollectionVolume } from './collectionModel';

vi.mock('./collectionArtwork', () => ({
  usePortraitUrl: () => ({url: null, failed: false}),
  useArtworkSet: () => useMemo(() => ({ready: true, urls: {}}), []),
}));
vi.mock('../src/collections/case/caseSounds', () => ({playCaseSound: vi.fn(), preloadCaseSounds: vi.fn()}));
afterEach(cleanup);

const base: CollectionVolume = {id: 'v1', volumeNumber: 1, editionIndex: 0, displayLabel: '1권'};
const details = {isbn13: '9780306406157', contents: 'Volume synopsis', price: 12000, publisher: 'Volume publisher', localReleaseDate: '2026-01-01'};
it('preserves all per-volume print data through the tablet adapter', () => {
  const volume = sharedVolume({...base, ...details, releaseStatus: 'released'}, '2026-10-10');
  expect(volume).toMatchObject({...details, releaseStatus: 'released'});
  expect(sharedVolume(base, '2026-10-10')).toMatchObject({isbn13: null, localReleaseDate: null, releaseStatus: null});
  expect(sharedVolume({...base, localReleaseDate: '2999-01-01'}, '2026-10-10').releaseStatus).toBe('upcoming');
});
