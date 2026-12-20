import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import type {MutableRefObject} from 'react';
import {Artists} from './Artists';
import type {LibraryArtist} from './artistsModel';

// Parity U14 (PC hub buckets and sorts) and U15 (artist page 다시보기).
const mocks = vi.hoisted(() => ({api: vi.fn(), native: vi.fn(), loadThumbnail: vi.fn()}));
vi.mock('./transport', () => ({api: mocks.api, native: mocks.native, errorText: (e: Error) => e.message}));
vi.mock('./media', () => ({loadThumbnail: mocks.loadThumbnail}));
vi.mock('./Gallery', () => ({Gallery: ({intro, items}: {intro?: React.ReactNode; items: {id: string}[]}) => <div aria-label="자산 목록">{intro}{items.map(item => <span key={item.id}>asset-{item.id}</span>)}</div>}));

const artist = (id: string, label: string, overrides: Partial<LibraryArtist> = {}): LibraryArtist => ({
  id, label, displayName: null, sourceName: label, keys: [id], assetCount: 12, recentCount: 0,
  firstSavedAt: '2024-01-01T00:00:00Z', lastSavedAt: '2026-09-01T00:00:00Z', lastOpenedAt: null,
  pinned: false, hidden: false, main: false, coverAssetIds: [`${id}-1`], ...overrides,
});
const artists = [artist('main', '주연', {main: true, assetCount: 80}), artist('two', '둘째', {assetCount: 3}),
  artist('one', '외톨이', {assetCount: 1}), artist('repost', '퍼옴', {reposter: true, main: true})];
const page = {items: [{id: 'p-1', kind: 'image', width: 600, height: 800}], has_more: false, next_cursor: null, filterVersion: 1};

beforeEach(() => {
  localStorage.clear(); mocks.api.mockReset(); mocks.native.mockResolvedValue({}); mocks.loadThumbnail.mockReset();
  mocks.loadThumbnail.mockImplementation(async (asset: {id: string}) => ({...asset, preview: `blob:${asset.id}`}));
  mocks.api.mockImplementation(async (path: string) => {
    if (path.startsWith('/v1/library/assets?')) return page;
    if (path.startsWith('/v1/library/artists/')) return {version: 1, artist: artists[0]};
    if (path.startsWith('/v1/library/artist-rediscovery?')) return {
      onThisDay: {total: 5, yearsAgo: 2, localDate: '2024-10-22', items: [{id: 'old-1', kind: 'image'}, {id: 'old-2', kind: 'image'}]},
      longUnseen: null, longUnseenKnown: false};
    throw new Error(`unexpected path ${path}`);
  });
});
afterEach(cleanup);

it('lists a 작가 미상 scope without the artist read, rename menu or 다시보기', async () => {
  const backRef: MutableRefObject<(() => boolean) | null> = {current: null};
  const unknown = {...artist('unknown:none', '작가 미상 · 출처 없음'), keys: [], coverAssetIds: []};
  render(<Artists endpoint="e" backRef={backRef} onOpenViewer={vi.fn()} initialArtist={unknown}/>);
  await screen.findByText('asset-p-1');
  const paths = mocks.api.mock.calls.map(([path]) => String(path));
  expect(paths.some(path => path.startsWith('/v1/library/artists/') || path.startsWith('/v1/library/artist-rediscovery'))).toBe(false);
  fireEvent.click(screen.getByRole('button', {name: '더보기'}));
  expect(screen.queryByRole('button', {name: '이름 바꾸기'})).toBeNull();
});
