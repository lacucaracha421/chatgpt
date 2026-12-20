import { render } from './screenSearchTest';
import {act, cleanup, fireEvent,  screen, waitFor} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {MutableRefObject} from 'react';
import {Artists} from './Artists';
import {matchesArtist, matchedPositions, type LibraryArtist} from './artistsModel';
import type {SparseGallerySource} from './assetToc';
import { readArtistEdits } from './artistEditOutbox';

const mocks = vi.hoisted(() => ({api: vi.fn(), native: vi.fn(), loadThumbnail: vi.fn()}));
vi.mock('./transport', () => ({api: mocks.api, native: mocks.native, errorText:(e:Error)=>e.message}));
vi.mock('./media', () => ({loadThumbnail: mocks.loadThumbnail}));
vi.mock('./Gallery', () => ({Gallery: ({intro, items, onOpen, onNearEnd, sparse, stale, onRefresh, likesRevision}: {intro?: React.ReactNode; items: {id: string}[]; onOpen(index: number): void; onNearEnd():void; sparse?:SparseGallerySource; stale?:boolean;onRefresh?():void;likesRevision?:unknown}) => <div aria-label="자산 목록" data-likes-revision={String(likesRevision)} data-toc={sparse?.toc.totalCount} data-stale={stale}>{intro}<button onClick={onRefresh}>refresh gallery</button>{items.map((item, index) => <button key={item.id} onClick={() => onOpen(index)}>asset-{item.id}</button>)}<button onClick={onNearEnd}>more</button>{sparse&&<button onClick={()=>void sparse.load(2,1,new AbortController().signal)}>seek</button>}</div>}));

const artist = (id: string, label: string, overrides: Partial<LibraryArtist> = {}): LibraryArtist => ({
  id, label, displayName: label, sourceName: label, keys: [`@${id}`], assetCount: 74, recentCount: 2,
  firstSavedAt: '2025-03-02T00:00:00Z', lastSavedAt: '2026-09-22T00:00:00Z', lastOpenedAt: '2026-01-19T00:00:00Z',
  pinned: false, hidden: false, main: false, coverAssetIds: [`${id}-1`, `${id}-2`, `${id}-3`, `${id}-4`, `${id}-5`], ...overrides,
});
const primary = artist('haneul', '하늘빛', {main: true});
const other = artist('honoka', '호노카', {assetCount: 66, keys: ['@honoka_p'], coverAssetIds: ['honoka-1', 'honoka-2']});
const cat = artist('hannat', '한낮고양이', {assetCount: 29, recentCount: 0, keys: ['@hannat_cat']});
const reply = {version: 1, revision: 4, publishedAt: '2026-09-27T00:00:00Z', generatedAt: '2026-09-27T00:00:00Z', settings: {mainMinCount: 5, recentMinCount: 2, recentDays: 30}, unknown: {none: 0, source: 0}, artists: [primary, other, cat], assignments: [{assetId: 'haneul-1', artistId: 'haneul', source: 'source_url' as const}]};
const detail = {...primary};
let backRef: MutableRefObject<(() => boolean) | null>;

function renderArtists() {
  backRef = {current: null};
  return render(<Artists endpoint="https://example.invalid" backRef={backRef} onOpenViewer={vi.fn()} />);
}

beforeEach(() => {
  localStorage.clear(); mocks.api.mockReset(); mocks.native.mockReset(); mocks.loadThumbnail.mockReset();
  mocks.api.mockImplementation(async (path: string) => {
    if (path === '/v1/library/artists') return reply;
    if (path.startsWith('/v1/library/artists/')) return {version: 1, revision: 4, artist: detail, assignedAssetCount: 1};
    if (path.startsWith('/v1/library/assets?')) return {items: [{id: 'haneul-1', kind: 'image', width: 600, height: 800}], has_more: false, next_cursor: null, filterVersion:1};
    throw new Error(`unexpected path ${path}`);
  });
  mocks.native.mockResolvedValue({});
  mocks.loadThumbnail.mockImplementation(async (asset: {id: string}) => ({...asset, preview: `blob:${asset.id}`}));
});
afterEach(() => {cleanup(); vi.restoreAllMocks();});

describe('artist model', () => {
  it('matches Korean initials and underlines the matched syllables', () => {
    expect(matchesArtist(primary, 'ㅎㄴ')).toBe(true);
    expect(matchedPositions('하늘빛', 'ㅎㄴ')).toEqual(new Set([0, 1]));
  });
});

describe('Artists', () => {
  it('renames offline through the shared sheet and retains the edit on remount', async () => {
    const original = mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation((path: string, ...args: unknown[]) => path.endsWith('/intents')
      ? Promise.reject(new Error('offline')) : original(path, ...args));
    const view = renderArtists();
    await screen.findByRole('button', {name: /하늘빛, 74장/});
    fireEvent.click(screen.getByRole('button', {name: /하늘빛, 74장/}));
    await screen.findByLabelText('자산 목록');fireEvent.click(screen.getByRole('button',{name:'더보기'}));
    fireEvent.click(screen.getByRole('button', {name: '이름 바꾸기'}));
    fireEvent.change(screen.getByRole('textbox', {name: '작가 이름'}), {target: {value: '새 이름'}});
    fireEvent.click(screen.getByRole('button', {name: '저장'}));
    await screen.findByRole('heading', {level: 2, name: '새 이름'});
    await waitFor(() => expect(mocks.api.mock.calls.some(call => call[0].endsWith('/intents'))).toBe(true));
    expect(readArtistEdits('https://example.invalid')[0]).toMatchObject({artistId: 'haneul', action: 'rename', displayName: '새 이름'});
    view.unmount();
    renderArtists();
    expect(await screen.findByRole('button', {name: /새 이름, 74장/})).toBeTruthy();
  });

  it('keeps content during refresh and resolves the open bare key to the new artist id', async () => {
    let refresh!: (value: unknown) => void;
    let refreshing = false;
    const original = mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation((path: string, ...args: unknown[]) => refreshing && path === '/v1/library/artists'
      ? new Promise(resolve => { refresh = resolve; }) : original(path, ...args));
    renderArtists();
    fireEvent.click(await screen.findByRole('button', {name: /하늘빛, 74장/}));
    await screen.findByText('asset-haneul-1');
    refreshing = true;
    act(() => window.dispatchEvent(new Event('online')));
    await waitFor(() => expect(refresh).toBeDefined());
    expect(screen.getByRole('heading', {level: 2, name: '하늘빛'})).toBeTruthy();
    expect(screen.getByText('asset-haneul-1')).toBeTruthy();
    await act(async () => refresh({...reply, revision: 5, artists: [{...primary, id: 'artist:uuid', label: '새 이름', displayName: '새 이름'}, other, cat]}));
    await screen.findByRole('heading', {level: 2, name: '새 이름'});
    expect(mocks.api.mock.calls.some(([path]) => path.includes('artist=artist%3Auuid'))).toBe(true);
  });

  it('uses the published artist id and TOC seek, including artists without creator keys', async () => {
    const original=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation((path:string)=>{
      if(!path.startsWith('/v1/library/assets?'))return original(path);
      const params=new URL(path,'https://test').searchParams;
      expect(params.get('artist')).toBe(primary.id);
      expect(params.get('sort')).toBe('newest');
      if(params.has('toc'))return Promise.resolve({tocVersion:1,listGeneration:'g1',totalCount:3,sort:'newest',buckets:[{key:'2026-10',count:2,startIndex:0,startCursor:null},{key:'2025-01',count:1,startIndex:2,startCursor:'old-month'}]});
      return Promise.resolve({items:[{id:params.has('cursor')?'manual':'merged-key',kind:'image'}],has_more:!params.has('cursor'),next_cursor:params.has('cursor')?null:'next',listGeneration:'g1'});
    });
    render(<Artists endpoint="test" backRef={{current:null}} initialArtist={{...primary,keys:[]}} onOpenViewer={vi.fn()}/>);
    await screen.findByText('asset-merged-key');
    expect(screen.getByLabelText('자산 목록').getAttribute('data-toc')).toBe('3');
    fireEvent.click(screen.getByText('seek'));
    await screen.findByText('asset-manual');
    const tocPath=mocks.api.mock.calls.find(([path])=>path.includes('toc=1'))![0];
    expect(new URL(tocPath,'https://test').searchParams.has('utcOffsetMinutes')).toBe(true);
    expect(mocks.api.mock.calls.some(([path])=>path.includes('cursor=old-month'))).toBe(true);
    expect(mocks.api.mock.calls.some(([path])=>path.includes('/revisit/'))).toBe(false);
  });

  it('ignores a next page that completes after the sort changes', async () => {
    let resolveMore!:(value:unknown)=>void;
    let moreSignal!:AbortSignal;
    const original=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation((path:string,signal:AbortSignal)=>{
      if(!path.startsWith('/v1/library/assets?'))return original(path);
      const params=new URL(path,'https://test').searchParams;
      if(params.has('toc'))return Promise.reject(new Error('old server'));
      if(params.has('cursor')){moreSignal=signal;return new Promise(resolve=>{resolveMore=resolve;});}
      return Promise.resolve({items:[{id:params.get('sort')==='oldest'?'old-first':'new-first',kind:'image'}],has_more:true,next_cursor:'next'});
    });
    render(<Artists endpoint="test" backRef={{current:null}} initialArtist={primary} onOpenViewer={vi.fn()}/>);
    await screen.findByText('asset-new-first');
    fireEvent.click(screen.getByText('more'));
    fireEvent.click(screen.getByRole('button',{name:'최근 저장 순'}));
    await screen.findByText('asset-old-first');
    expect(moreSignal.aborted).toBe(true);
    await act(async()=>resolveMore({items:[{id:'stale-new-page',kind:'image'}],has_more:false,next_cursor:null}));
    expect(screen.queryByText('asset-stale-new-page')).toBeNull();
    expect(screen.queryByText('asset-new-first')).toBeNull();
  });

  it('opens detail and consumes Back before leaving the artist hub', async () => {
    renderArtists();
    await screen.findByRole('region', {name: '오늘'});
    fireEvent.click(screen.getByRole('button', {name: /하늘빛, 74장/}));
    expect(await screen.findByRole('heading', {level: 2, name: '하늘빛'})).toBeTruthy();
    expect(mocks.api).toHaveBeenCalledWith('/v1/library/artists/haneul', expect.anything());
    act(() => { expect(backRef.current?.()).toBe(true); });
    expect(await screen.findByRole('region', {name: '오늘'})).toBeTruthy();
  });

  it('keeps all artist artwork as neutral placeholders in privacy mode', async () => {
    localStorage.setItem('lakomics.mobile.privacyMode', '1');
    renderArtists();
    await screen.findByRole('region', {name: '오늘'});
    expect(document.querySelectorAll('img')).toHaveLength(0);
    expect(screen.getAllByLabelText('비공개 모드로 이미지 숨김').length).toBeGreaterThan(0);
  });
});
