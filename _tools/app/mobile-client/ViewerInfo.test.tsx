import {cleanup, fireEvent, render, screen, waitFor} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {Asset} from './types';
const mocks = vi.hoisted(() => ({native: vi.fn(), classification: vi.fn(), artistIndex: {allArtists: [] as import('./artistsModel').LibraryArtist[], assignments: [] as import('./artistsModel').ArtistAssignment[]}}));
vi.mock('./useLibraryArtists', () => ({useLibraryArtists: () => mocks.artistIndex}));
vi.mock('./transport', () => ({
  native: (command: string, ...rest: unknown[]) => command === 'classificationAssignmentState' ? mocks.classification(command, ...rest) : mocks.native(command, ...rest),
  errorText: (reason: unknown) => reason instanceof Error ? reason.message.slice(0, 180) : '연결을 확인한 뒤 다시 시도해 주세요.',
}));
import { ViewerInfo, infoFields, sourceOpenUrl, summaryText } from './ViewerInfo';

/** A complete Asset, so a test states only the fields it is actually about. */
const asset = (overrides: Partial<Asset> = {}): Asset => ({
  id: 'a', kind: 'image', content_type: 'image/webp', size_bytes: 483217,
  width: 1200, height: 800, collected_at: '2026-09-06T12:00:00Z',
  creator_name: '서유진', creator_handle: 'bluealex1203', source_url: 'https://example.com/posts/42',
  ...overrides,
});
const clipboard = {writeText: vi.fn()};
const NOW = new Date('2026-09-29T12:00:00+09:00');

beforeEach(() => {
  mocks.artistIndex = {allArtists: [], assignments: []};
  mocks.native.mockReset();
  mocks.classification.mockReset().mockResolvedValue({adopted: false});
  clipboard.writeText.mockReset();
  mocks.native.mockResolvedValue({});
  clipboard.writeText.mockResolvedValue(undefined);
  Object.defineProperty(window, 'LakomicsNative', {configurable: true, value: undefined});
  Object.defineProperty(navigator, 'clipboard', {configurable: true, value: clipboard});
});
afterEach(cleanup);

it('opens the assigned artist internally, including a hidden artist',()=>{
  const artist={id:'artist:a',label:'Assigned artist',keys:['HoundShou'],hidden:true,pinned:false,main:false,assetCount:1,recentCount:1,coverAssetIds:[]};
  mocks.artistIndex={allArtists:[artist],assignments:[{assetId:'a',artistId:artist.id}]};
  const open=vi.fn();render(<ViewerInfo asset={asset()} onArtist={open}/>);
  fireEvent.click(screen.getByRole('button',{name:'작가 페이지'}));
  expect(open).toHaveBeenCalledWith(artist);
});

it('uses the live assignment and replica tree instead of a stale published path',async()=>{
  mocks.classification.mockResolvedValue({adopted:true,classificationId:'new',classifications:[{id:'new',name:'새 분류',parentId:null}]});
  render(<ViewerInfo asset={asset({classification_ids:['old']})} classifications={[{id:'old',name:'이전 분류',parent_id:null,asset_count:1}]}/>);
  await screen.findByText('새 분류');expect(screen.queryByText('이전 분류')).toBeNull();
});

it('shows a published assignment before missing or conflicting creator metadata and copies it', async () => {
  mocks.artistIndex = {allArtists: [{id: 'artist:a', label: 'Assigned artist', keys: ['HoundShou'], hidden: true, pinned: false, main: false, assetCount: 1, recentCount: 1, coverAssetIds: []}], assignments: [{assetId: 'a', artistId: 'artist:a'}]};
  const {rerender} = render(<ViewerInfo asset={asset({creator_name: undefined, creator_handle: undefined})}/>);
  expect(screen.getByRole('heading', {name: 'Assigned artist'})).toBeTruthy();
  expect(screen.getByText('@HoundShou')).toBeTruthy();
  rerender(<ViewerInfo asset={asset({creator_name: 'Reposter', creator_handle: 'Reposter'})}/>);
  expect(screen.getByRole('heading', {name: 'Assigned artist'})).toBeTruthy();
  fireEvent.click(screen.getByRole('button', {name: '작가 복사'}));
  await waitFor(() => expect(clipboard.writeText).toHaveBeenCalledWith('Assigned artist\n@HoundShou'));
});

describe('ViewerInfo field projection', () => {
  it('opens an X or Twitter post instead of its media page', () => {
    expect(sourceOpenUrl('https://x.com/user/status/123/photo/1')).toBe('https://x.com/user/status/123');
    expect(sourceOpenUrl('https://twitter.com/user/status/123/video/2?x=1')).toBe('https://twitter.com/user/status/123?x=1');
    expect(sourceOpenUrl('https://example.com/user/status/123/photo/1')).toBe('https://example.com/user/status/123/photo/1');
  });
  it('never presents a storage time as the publication time', () => {
    // `created_at`/`collected_at` are this library's own storage times, not publication
    // dates, so without `source_published_at` the row must be absent rather than wrong.
    for (const candidate of [
      {created_at: '2026-08-01T00:00:00Z'},
      {collected_at: '2026-08-01T00:00:00Z'},
      {created_at: '2026-08-01T00:00:00Z', collected_at: '2026-08-02T00:00:00Z'},
      {source_published_at: ''},
      {source_published_at: null},
    ]) {
      const {rows} = infoFields(asset(candidate));
      expect(rows.map(row => row.label)).not.toContain('게시');
    }
    const {rows} = infoFields(asset({created_at: '2026-08-01T00:00:00Z', source_published_at: '2026-07-01T00:00:00Z'}), NOW);
    expect(rows.filter(row => row.label === '게시')).toHaveLength(1);
  });
});

describe('ViewerInfo panel', () => {
  it('copies creator, source and metadata summary through the native bridge', async () => {
    // The bridge must be present, otherwise the panel correctly prefers the browser API.
    Object.defineProperty(window, 'LakomicsNative', {configurable: true, value: {request: vi.fn(), cancel: vi.fn()}});
    render(<ViewerInfo asset={asset()} onClose={() => {}}/>);
    fireEvent.click(screen.getByRole('button', {name: '작가 복사'}));
    // The first argument is the operation name and the payload the caller asked for.
    await waitFor(() => expect(mocks.native.mock.calls[0]?.[1]).toEqual({text: '서유진\n@bluealex1203'}));
    expect(mocks.native.mock.calls[0]?.[0]).toBe('copyText');
    expect(clipboard.writeText).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', {name: '출처 복사'}));
    await waitFor(() => expect(mocks.native.mock.calls[1]?.[1]).toEqual({text: 'https://example.com/posts/42'}));
    fireEvent.click(screen.getByRole('button', {name: '파일 정보 복사'}));
    await waitFor(() => expect(mocks.native.mock.calls[2]?.[1]).toEqual({text: summaryText(asset())}));
    expect(await screen.findByText('파일 정보를 클립보드에 복사했습니다.')).toBeTruthy();
  });
  it('offers no copy or open action for a field the Asset does not have', () => {
    render(<ViewerInfo asset={{id: 'a', kind: 'image'}} onClose={() => {}}/>);
    expect(screen.queryByRole('button', {name: '작가 복사'})).toBeNull();
    expect(screen.queryByRole('button', {name: '출처 복사'})).toBeNull();
    expect(screen.queryByRole('button', {name: '출처 열기'})).toBeNull();
    // The metadata summary is always available because the file rows always exist.
    expect(screen.getByRole('button', {name: '파일 정보 복사'})).toBeTruthy();
  });
  it('falls back to the browser clipboard and surfaces its rejection', async () => {
    clipboard.writeText.mockRejectedValue(new Error('브라우저가 복사를 허용하지 않았습니다.'));
    render(<ViewerInfo asset={asset()} onClose={() => {}}/>);
    fireEvent.click(screen.getByRole('button', {name: '파일 정보 복사'}));
    await waitFor(() => expect(clipboard.writeText).toHaveBeenCalledWith(summaryText(asset())));
    expect((await screen.findByRole('alert')).textContent).toBe('브라우저가 복사를 허용하지 않았습니다.');
    expect(mocks.native).not.toHaveBeenCalled();
  });
  it('does not let a late copy reply report success for a different Asset', async () => {
    // The bridge is what is being awaited here, so it must be the selected provider.
    Object.defineProperty(window, 'LakomicsNative', {configurable: true, value: {request: vi.fn(), cancel: vi.fn()}});
    let finish!: (value: unknown) => void;
    mocks.native.mockImplementation(() => new Promise(resolve => {finish = resolve;}));
    const {rerender} = render(<ViewerInfo asset={asset()} onClose={() => {}}/>);
    fireEvent.click(screen.getByRole('button', {name: '파일 정보 복사'}));
    await waitFor(() => expect(mocks.native).toHaveBeenCalledOnce());
    rerender(<ViewerInfo asset={asset({id: 'b', creator_name: '다른 작가'})} onClose={() => {}}/>);
    finish({});
    await waitFor(() => expect(screen.getByRole('heading', {level: 2}).textContent).toBe('다른 작가'));
    expect(screen.queryByText(/복사했습니다/)).toBeNull();
    expect(document.querySelector('.viewer-info-copy')).toBeNull();
  });
  it('reports a failed 출처 열기 instead of swallowing it', async () => {
    Object.defineProperty(window, 'LakomicsNative', {configurable: true, value: {request: vi.fn(), cancel: vi.fn()}});
    mocks.native.mockRejectedValue(new Error('연결을 확인한 뒤 다시 시도해 주세요.'));
    render(<ViewerInfo asset={asset()} onClose={() => {}}/>);
    fireEvent.click(screen.getByRole('button', {name: '출처 열기'}));
    await waitFor(() => expect(mocks.native.mock.calls[0]?.[1]).toEqual({url: 'https://example.com/posts/42'}));
    expect(mocks.native.mock.calls[0]?.[0]).toBe('openExternal');
    const alert = await waitFor(() => {
      const node = document.querySelector('.viewer-info-copy.failed');
      if (!node) throw new Error('open failure is not reported yet');
      return node;
    });
    expect(alert.textContent).toBe('연결을 확인한 뒤 다시 시도해 주세요.');
  });
});
