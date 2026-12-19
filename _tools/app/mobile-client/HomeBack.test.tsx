import type {MutableRefObject, ReactNode} from 'react';
import {act, cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import type {Asset} from './types';
import type {HomeProps} from './Home';
import {savedDayRange} from '../src/home/homeMonthModel';

// App-level Back routing for screens opened from Home. The destinations are stand-ins that
// behave like their entry level: Back there calls `onReturnHome` when App passes it.
const mocks = vi.hoisted(() => ({api:vi.fn(), native:vi.fn()}));
vi.mock('./transport', () => ({api:mocks.api, native:mocks.native, errorText:() => 'connection failed',
  ApiError:class ApiError extends Error {status:number|null; details:unknown; constructor(message:string,status:number|null,details:unknown) {super(message); this.status = status; this.details = details;}}}));
vi.mock('./media', () => ({clearMediaCache:vi.fn(), loadThumbnail:vi.fn(async(a) => a), prepareAssets:() => new Promise(() => {})}));
vi.mock('./Home', () => ({Home:(props:HomeProps) => <div className="home-scroll" aria-label="홈 대시보드">
  <button onClick={props.onReleases}>home 캘린더</button>
  <button onClick={() => props.onWork('w1')}>home 작품</button>
  <button onClick={() => props.onNotes('n1')}>home 메모</button>
  <button onClick={() => props.onNotes()}>home 메모 카드</button>
  <button onClick={props.onDuplicates}>home 중복</button>
  <button onClick={props.onRecent}>home 최근</button>
  <button onClick={props.onUnclassified}>home 미분류</button>
  <button onClick={() => props.onLibrary(savedDayRange('2026-09-22'))}>home 저장한 이미지</button>
  <button onClick={props.onReview}>home 확인</button>
  <button onClick={() => props.onAlbum?.()}>home 앨범</button>
  <span aria-label="home-notes">{props.notes ? 'shared' : 'none'}</span>
</div>}));
// The review overview and the review: stand-ins that close on Back like the real ones.
vi.mock('./CharacterReviewOverview', () => ({CharacterReviewOverview:({backRef,onOpen,onClose,refreshKey}:{backRef:MutableRefObject<(() => boolean)|null>;onOpen(scope:unknown):void;onClose():void;refreshKey:unknown}) => {
  backRef.current = () => {onClose(); return true;};
  return <section aria-label="review-overview" data-refresh={String(refreshKey)}><button onClick={() => onOpen({target:{id:'lara',name:'라라'}})}>overview 라라</button></section>;
}}));
vi.mock('./CharacterReview', () => ({CharacterReview:({backRef,onClose}:{backRef:MutableRefObject<(() => boolean)|null>;onClose():void}) => {
  backRef.current = () => {onClose(); return true;};
  return <section aria-label="review-screen"/>;
}, CharacterReviewEntry:() => null, CharacterReviewChip:() => null}));
vi.mock('./Gallery', () => ({Gallery:({intro,items}:{intro?:ReactNode;items:Asset[]}) => <div aria-label="자산 목록">{intro}{items.map(a => <span key={a.id}>{`tile-${a.id}`}</span>)}</div>}));
vi.mock('./Viewer', () => ({Viewer:() => null}));
type AreaProps = {active:boolean; backRef:MutableRefObject<(() => boolean)|null>; onReturnHome?:() => void; onHomeEntryGone?:() => void};
const {area} = vi.hoisted(() => ({area:(name:string) => ({active,backRef,onReturnHome,onHomeEntryGone}:AreaProps) => {
  backRef.current = () => {if (!onReturnHome) return false; onReturnHome(); return true;};
  return active ? <section aria-label={name} data-from-home={String(!!onReturnHome)}>
    {onHomeEntryGone && <button onClick={onHomeEntryGone}>{`${name} entry gone`}</button>}
  </section> : null;
}}));
vi.mock('./Collections', () => ({Collections:area('collections-screen')}));
vi.mock('./ReleaseCalendar', () => ({ReleaseCalendar:({onClose}:{onClose():void}) => <section aria-label="calendar-screen"><button onClick={onClose}>calendar close</button></section>}));
vi.mock('./Notes', () => ({Notes:area('notes-screen')}));
// The card album: a stand-in that follows the screen contract (a backRef that closes it).
vi.mock('./cards/TabletCardAlbum', () => ({TabletCardAlbum:({backRef,onClose}:{backRef:MutableRefObject<(() => boolean)|null>;onClose():void}) => {
  backRef.current = () => {onClose(); return true;};
  return <section aria-label="card-album-screen"><button onClick={onClose}>album close</button></section>;
}}));
vi.mock('./Catalog', () => ({Catalog:area('catalog-screen')}));
import {App} from './App';

const a = [{id:'a1',kind:'image'},{id:'a2',kind:'image'}], b = [{id:'b1',kind:'image'}];
const back = () => act(() => {window.dispatchEvent(new Event('lakomics-back'));});
const nav = (name:string) => within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name,exact:true});
const onHome = () => nav('홈').getAttribute('aria-current') === 'page';
async function startHome(scroll = 300) {
  render(<App/>);
  await screen.findByRole('heading',{name:'에셋'});
  fireEvent.click(nav('홈'));
  const home = await screen.findByLabelText('홈 대시보드');
  home.scrollTop = scroll;
  return home;
}
const finished = () => mocks.native.mock.calls.some(([command]) => command === 'finish');

beforeEach(() => {
  vi.stubGlobal('ResizeObserver',class {observe() {} disconnect() {}});
  localStorage.clear(); mocks.api.mockReset(); mocks.native.mockReset();
  mocks.native.mockResolvedValue({configured:true,endpoint:'https://example.invalid'});
  mocks.api.mockImplementation(async(path:string) => {
    if (path === '/v1/library/list-generation') return {generation:'a'.repeat(64)};
    if (path === '/v1/library/characters') return {version:1,authority:'pc',authorityEpoch:0,ready:false,revision:null,libraryId:'e'.repeat(32),capabilities:{read:true,characterReview:true},nodes:[],scopes:[],contentRatings:{}};
    if (path.includes('classifications')) return {items:[{id:'b',name:'분류 B',asset_count:1,parent_id:null}]};
    if (path.includes('revisit')) return {bundles:[]}; if (path.includes('captures')) return {captures:[]};
    const savedDay = new URL(path,'https://example.invalid').searchParams.get('saved_day');
    if (savedDay) return {items:[a[0]],has_more:false,next_cursor:null,searchFilters:{saved_day:savedDay}};
    return {items:path.includes('classification_id=b') ? b : a,has_more:false,next_cursor:null};
  });
});
afterEach(() => {cleanup(); vi.unstubAllGlobals();});

it.each([
  ['home 작품','collections-screen'],
  ['home 메모','notes-screen'],
  ['home 중복','catalog-screen'],
])('Back from %s returns to the same Home at its scroll position',async(button,screenName) => {
  const home = await startHome();
  fireEvent.click(screen.getByRole('button',{name:button}));
  expect((await screen.findByRole('region',{name:screenName})).getAttribute('data-from-home')).toBe('true');
  back();
  await waitFor(() => expect(onHome()).toBe(true));
  expect(screen.queryByRole('region',{name:screenName})).toBeNull();
  expect(screen.getByLabelText('홈 대시보드')).toBe(home);
  expect(home.scrollTop).toBe(300);
});

it('opens the Notes list from the 메모 card header without a Home origin (the list is the tab root)',async() => {
  await startHome();
  fireEvent.click(screen.getByRole('button',{name:'home 메모 카드'}));
  expect((await screen.findByRole('region',{name:'notes-screen'})).getAttribute('data-from-home')).toBe('false');
});

it('forgets the Home origin when the bottom navigation switches tabs',async() => {
  await startHome();
  fireEvent.click(screen.getByRole('button',{name:'home 작품'}));
  await screen.findByRole('region',{name:'collections-screen'});
  fireEvent.click(nav('카탈로그'));
  fireEvent.click(nav('컬렉션'));
  expect(screen.getByRole('region',{name:'collections-screen'}).getAttribute('data-from-home')).toBe('false');
  // Library opened from Home, then reselected from the bottom nav: its root Back exits as before.
  fireEvent.click(nav('홈'));
  await waitFor(() => expect(onHome()).toBe(true));
  fireEvent.click(screen.getByRole('button',{name:'home 최근'}));
  await screen.findByText('tile-a1');
  fireEvent.click(nav('에셋'));
  await screen.findByRole('heading',{name:'에셋'});
  back();
  await waitFor(() => expect(finished()).toBe(true));
  expect(onHome()).toBe(false);
});

it('returns from the recent saves opened from Home to Home, restoring its scroll',async() => {
  await startHome(260);
  fireEvent.click(screen.getByRole('button',{name:'home 최근'}));
  await waitFor(() => expect(screen.queryByLabelText('홈 대시보드')).toBeNull());
  await screen.findByText('tile-a1');
  back();
  const home = await screen.findByLabelText('홈 대시보드');
  expect(onHome()).toBe(true);
  expect(home.scrollTop).toBe(260);
  expect(finished()).toBe(false);
});

it('returns from a folder to the selected day of saved images before going back Home',async() => {
  await startHome();
  fireEvent.click(screen.getByRole('button',{name:'home 저장한 이미지'}));
  await screen.findByText('tile-a1');
  fireEvent.click(screen.getByRole('button',{name:'폴더 서랍'}));
  const drawer=await screen.findByRole('dialog',{name:'폴더 서랍'});
  fireEvent.click(within(drawer).getByRole('button',{name:'분류 B',exact:true}));
  await screen.findByText('tile-b1');
  back();
  await screen.findByText('tile-a1');
  expect(screen.queryByText('tile-a2')).toBeNull();
  expect(onHome()).toBe(false);
  back();
  expect((await screen.findByLabelText('홈 대시보드')).scrollTop).toBe(300);
  expect(onHome()).toBe(true);
  expect(finished()).toBe(false);
});

it('keeps Back unchanged for screens reached without Home',async() => {
  render(<App/>);
  fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/})); await screen.findByText('tile-a1');
  fireEvent.click(nav('컬렉션'));
  expect((await screen.findByRole('region',{name:'collections-screen'})).getAttribute('data-from-home')).toBe('false');
  // The tab root falls back to the assets area it was opened over (the Library folder), not Home.
  back();
  await waitFor(() => expect(screen.queryByRole('region',{name:'collections-screen'})).toBeNull());
  expect(nav('에셋').getAttribute('aria-current')).toBe('page');
  expect(onHome()).toBe(false);
});

it('forgets the Notes Home origin once the note opened from Home is trashed (Back then leaves like a tab visit)',async() => {
  await startHome();
  fireEvent.click(screen.getByRole('button',{name:'home 메모'}));
  const notes = await screen.findByRole('region',{name:'notes-screen'});
  expect(notes.getAttribute('data-from-home')).toBe('true');
  fireEvent.click(screen.getByRole('button',{name:'notes-screen entry gone'}));
  await waitFor(() => expect(screen.getByRole('region',{name:'notes-screen'}).getAttribute('data-from-home')).toBe('false'));
  expect(screen.queryByRole('button',{name:'notes-screen entry gone'})).toBeNull();
  // The list root falls back to the assets area it was opened over, which is Home here.
  back();
  await waitFor(() => expect(onHome()).toBe(true));
  expect(finished()).toBe(false);
});

it('opens the 확인 overview from Home; a list opened from it returns to it, then Back returns to the same Home',async() => {
  const home = await startHome();
  fireEvent.click(screen.getByRole('button',{name:'home 확인'}));
  await screen.findByRole('region',{name:'review-overview'});
  fireEvent.click(screen.getByRole('button',{name:'overview 라라'}));
  await screen.findByRole('region',{name:'review-screen'});
  back();
  await waitFor(() => expect(screen.queryByRole('region',{name:'review-screen'})).toBeNull());
  expect(screen.getByRole('region',{name:'review-overview'})).toBeTruthy();
  back();
  await waitFor(() => expect(screen.queryByRole('region',{name:'review-overview'})).toBeNull());
  expect(onHome()).toBe(true);
  expect(screen.getByLabelText('홈 대시보드')).toBe(home);
  expect(home.scrollTop).toBe(300);
  expect(finished()).toBe(false);
});

it('opens the 발매 캘린더 from the Home shelf over Home, and Back returns to Home',async() => {
  const home = await startHome();
  fireEvent.click(screen.getByRole('button',{name:'home 캘린더'}));
  await screen.findByRole('region',{name:'calendar-screen'});
  back();
  await waitFor(() => expect(screen.queryByRole('region',{name:'calendar-screen'})).toBeNull());
  expect(onHome()).toBe(true);
  expect(screen.getByLabelText('홈 대시보드')).toBe(home);
});

it('opens unsorted from Home rather than restoring the last Library folder, then returns Home', async () => {
  await startHome(240);
  fireEvent.click(screen.getByRole('button', {name:'home 미분류'}));
  await screen.findByRole('heading', {name:'미분류'});
  await waitFor(() => expect(mocks.api.mock.calls.some(([path]) => path.startsWith('/v1/library/assets?') && path.includes('unclassified=1'))).toBe(true));
  expect(mocks.api.mock.calls.some(([path]) => path.includes('toc=1') && path.includes('unclassified=1'))).toBe(true);
  back();
  expect((await screen.findByLabelText('홈 대시보드')).scrollTop).toBe(240);
});

it('opens the card album from Home as a layer, and Back returns to the same Home', async () => {
  const home = await startHome();
  fireEvent.click(screen.getByRole('button',{name:'home 앨범'}));
  await screen.findByRole('region',{name:'card-album-screen'});
  back();
  await waitFor(() => expect(screen.queryByRole('region',{name:'card-album-screen'})).toBeNull());
  expect(onHome()).toBe(true);
  expect(screen.getByLabelText('홈 대시보드')).toBe(home);
  expect(home.scrollTop).toBe(300);
  expect(finished()).toBe(false);
});

it('hands Home the notes store the 메모 tab uses', async () => {
  await startHome();
  expect(screen.getByLabelText('home-notes').textContent).toBe('shared');
});
