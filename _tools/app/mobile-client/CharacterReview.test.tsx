import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,beforeEach,describe,expect,it,vi} from 'vitest';
import {setOutboxConnection} from './outboxConnection';
const CONNECTION='https://a.example';
import type {Asset} from './types';

const mocks=vi.hoisted(()=>({api:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:vi.fn(),
  ApiError:class ApiError extends Error{status:number|null;details:unknown;constructor(message:string,status:number|null,details:unknown){super(message);this.status=status;this.details=details;}},
  errorText:(error:Error)=>error.message}));
vi.mock('./media',()=>({
  loadThumbnail:vi.fn((asset:Asset)=>Promise.resolve({...asset,preview:`thumb:${asset.id}`})),
  mediaTicket:vi.fn(()=>new Promise(()=>{})),decodeImage:vi.fn(),warmThumbnail:vi.fn(()=>Promise.resolve()),
}));
import {ApiError} from './transport';
import {warmThumbnail} from './media';
import {CharacterReview,CharacterReviewEntry} from './CharacterReview';
import {commitReviewDecision,readReviewIntents,REVIEW_OUTBOX_FULL} from './characterReviewOutbox';

(globalThis as {IS_REACT_ACT_ENVIRONMENT?:boolean}).IS_REACT_ACT_ENVIRONMENT=true;
const LIBRARY='e'.repeat(32);
const asset=(id:string):Asset=>({id,kind:'image'});
const item=(assetId:string,targetId='c',sources=['s36'])=>({targetId,assetId,sources,verdict:'recommended',knn3:0.8,basis:'b1',asset:asset(assetId)});
const feed=(over:Record<string,unknown>={})=>({version:1,ready:true,libraryId:LIBRARY,revision:'r'.repeat(64),generatedAt:'g',
  counts:{total:3,s36:2,b36:1,doubtful:0,pendingPc:0,skipped:0},
  items:[item('a1'),item('a2','c',['b36']),item('a3','d')],
  targets:{c:{name:'루미',seriesId:'s',seriesName:'시리즈',references:[asset('ref-1')]},d:{name:'둘째',seriesId:'s',seriesName:'시리즈',references:[]}},
  nextCursor:null,hasMore:false,...over});
/** GET review answers `reply`; decision sends fail as transport errors so intents stay queued. */
function install(reply:unknown){
  mocks.api.mockImplementation(async(path:string)=>{
    if(path.startsWith('/v1/library/characters/review?')){if(reply instanceof Error)throw reply;return reply;}
    throw new ApiError('offline',null,null);
  });
}
function mount(){
  const back={current:null as (()=>boolean)|null};const onClose=vi.fn();
  render(<CharacterReview libraryId={LIBRARY} backRef={back} onClose={onClose}/>);
  return {back,onClose};
}
const candidate=()=>screen.getByLabelText('확인 후보');
const swipe=(dx:number,dy=0)=>{const card=candidate();fireEvent.pointerDown(card,{pointerId:1,button:0,clientX:500,clientY:500});fireEvent.pointerMove(card,{pointerId:1,clientX:500+dx,clientY:500+dy});fireEvent.pointerUp(card,{pointerId:1,clientX:500+dx,clientY:500+dy});};

afterEach(()=>{cleanup();localStorage.clear();});
beforeEach(()=>{setOutboxConnection(CONNECTION);localStorage.clear();mocks.api.mockReset();vi.mocked(warmThumbnail).mockClear();});

const MODE_KEY='lakomics.characters.review.mode.v1',MARKED_KEY='lakomics.characters.review.marked.v1';
const marked=()=>JSON.parse(localStorage.getItem(MARKED_KEY)||'[]') as string[];

describe('character review screen, deciding one card at a time',()=>{
  beforeEach(()=>{localStorage.setItem(MODE_KEY,'direct');});
  it('opens on one series: filters its candidates here and walks pages without any',async()=>{
    const other={o:{name:'남',seriesId:'x',seriesName:'다른 시리즈',references:[]}};
    mocks.api.mockImplementation(async(path:string)=>{
      const cursor=new URLSearchParams(path.split('?')[1]).get('cursor');
      if(!cursor)return feed({items:[item('o1','o')],targets:other,nextCursor:'p2',hasMore:true});
      if(cursor==='p2')return feed({items:[item('o2','o')],targets:other,nextCursor:'p3',hasMore:true});
      return feed({items:[item('a1'),item('o3','o'),item('a3','d')],nextCursor:null,hasMore:false,targets:{...feed().targets,...other}});
    });
    render(<CharacterReview libraryId={LIBRARY} series={{id:'s',name:'시리즈'}} backRef={{current:null}} onClose={vi.fn()}/>);
    expect(await screen.findByText('루미')).toBeTruthy();
    expect(screen.getByRole('heading',{name:'시리즈 확인'})).toBeTruthy();
    expect(screen.getByText('0 / 2')).toBeTruthy();
    // The series filter is local: no `target` goes to the server.
    expect(mocks.api.mock.calls.every(([path])=>!String(path).includes('target=')&&!String(path).includes('series='))).toBe(true);
    fireEvent.click(screen.getByRole('button',{name:/맞음/}));
    expect(await screen.findByText('둘째')).toBeTruthy();
    fireEvent.click(screen.getByRole('button',{name:'둘째 확인 시작'}));
    fireEvent.click(screen.getByRole('button',{name:/아님/}));
    expect(await screen.findByText('모두 확인했습니다')).toBeTruthy();
  });
  it('queues 맞음/아님 from buttons and swipes, skips locally, and hides queued pairs',async()=>{
    install(feed());mount();
    await screen.findByText('루미');
    fireEvent.click(screen.getByRole('button',{name:/맞음/}));
    expect(readReviewIntents()['c:a1']).toMatchObject({decision:'accepted',origin:'feed',basis:'b1',libraryId:LIBRARY});
    expect(await screen.findByText('루미')).toBeTruthy();
    expect(screen.getByText('1 / 3 · PC 반영 대기 1')).toBeTruthy();
    swipe(-420);
    expect(readReviewIntents()['c:a2'].decision).toBe('rejected');
    expect(await screen.findByText('둘째')).toBeTruthy();
    expect(screen.queryByLabelText('확인 후보')).toBeNull();
    fireEvent.click(screen.getByRole('button',{name:'둘째 확인 시작'}));
    swipe(0,-400);
    expect(readReviewIntents()['d:a3']).toBeUndefined();
    expect(await screen.findByText('모두 확인했습니다')).toBeTruthy();
    expect(screen.getByRole('button',{name:'건너뛴 1개 다시 보기'})).toBeTruthy();
    // A small drag snaps back instead of deciding.
    cleanup();install(feed());mount();
    // a1 and a2 are still queued; the skipped a3 is remembered and waits behind everything else.
    fireEvent.click(await screen.findByRole('button',{name:'건너뛴 1개 다시 보기'}));
    expect(await screen.findByText('둘째')).toBeTruthy();
    expect(screen.queryByText('루미')).toBeNull();
    // A slow, short drag snaps back; the same distance as a quick fling decides.
    const clock=vi.spyOn(performance,'now');
    clock.mockReturnValueOnce(0).mockReturnValueOnce(2000);
    swipe(120);
    expect(readReviewIntents()['d:a3']).toBeUndefined();
    clock.mockRestore();
    swipe(420);
    await waitFor(()=>expect(readReviewIntents()['d:a3'].decision).toBe('accepted'));
  });
  it('undoes up to five actions, removing unsent intents and bringing candidates back',async()=>{
    install(feed());mount();
    await screen.findByText('루미');
    fireEvent.click(screen.getByRole('button',{name:/맞음/}));
    await screen.findByText('루미');
    fireEvent.click(screen.getByRole('button',{name:/건너뛰기/}));
    await screen.findByText('둘째');
    fireEvent.click(screen.getByRole('button',{name:/되돌리기/}));
    expect(await screen.findByText('루미')).toBeTruthy();
    fireEvent.click(screen.getByRole('button',{name:/되돌리기/}));
    expect(await screen.findByText('루미')).toBeTruthy();
    expect(readReviewIntents()).toEqual({});
    expect(screen.getByText('0 / 3')).toBeTruthy();
    expect(screen.queryByRole('button',{name:/되돌리기/})).toBeNull();
  });
  it('undo of a decision the server already confirmed queues cleared',async()=>{
    install(feed());mount();
    await screen.findByText('루미');
    fireEvent.click(screen.getByRole('button',{name:/맞음/}));
    await screen.findByText('루미');
    localStorage.clear(); // Confirmed by the server meanwhile.
    fireEvent.click(screen.getByRole('button',{name:/되돌리기/}));
    expect(readReviewIntents()['c:a1'].decision).toBe('cleared');
    expect(await screen.findByText('루미')).toBeTruthy();
  });
});

describe('character review screen, marking only the wrong ones',()=>{
  const press=(name:string|RegExp)=>fireEvent.click(screen.getByRole('button',{name}));
  const confirmSave=async()=>fireEvent.click(within(await screen.findByRole('dialog',{name:'저장할까요?'})).getByRole('button',{name:'저장'}));
  it('marks 아님 on a left swipe and moves on without deciding; the rest is saved after a confirmation',async()=>{
    install(feed());mount();
    await screen.findByText('루미');
    swipe(-420);
    expect(readReviewIntents()).toEqual({});
    expect(marked()).toEqual(['c:a1']);
    expect(await screen.findByText('0 / 3 · 본 1장 · 아님 1장')).toBeTruthy();
    expect(screen.getByRole('button',{name:'아님 1장 저장'})).toBeTruthy();
    // 다음 moves on without any decision either.
    press('다음');
    expect(await screen.findByText('둘째')).toBeTruthy();
    expect(readReviewIntents()).toEqual({});
    press('아님 1장 빼고 나머지 맞음');
    const dialog=await screen.findByRole('dialog',{name:'저장할까요?'});
    expect(dialog.textContent).toContain('본 2장 중 아님 1장, 맞음 1장');
    fireEvent.click(within(dialog).getByRole('button',{name:'저장'}));
    await waitFor(()=>expect(readReviewIntents()['c:a1']).toMatchObject({decision:'rejected',origin:'feed',basis:'b1',libraryId:LIBRARY}));
    expect(readReviewIntents()['c:a2']).toMatchObject({decision:'accepted',origin:'feed'});
    // The card still on screen was not seen yet: it is left alone.
    expect(readReviewIntents()['d:a3']).toBeUndefined();
    expect(marked()).toEqual([]);
    expect(await screen.findByText('2 / 3 · PC 반영 대기 2')).toBeTruthy();
    expect(screen.getByText('둘째')).toBeTruthy();
    expect(screen.queryByRole('button',{name:/나머지 맞음|모두 맞음|저장$/})).toBeNull();
  });
  it('undoes a mark, a move on and a whole save',async()=>{
    install(feed());mount();
    await screen.findByText('루미');
    swipe(-420);
    press(/되돌리기/);
    expect(await screen.findByText('0 / 3')).toBeTruthy();
    expect(marked()).toEqual([]);
    expect(screen.queryByRole('button',{name:/나머지 맞음|모두 맞음|저장$/})).toBeNull();
    swipe(-420);
    press('다음');
    await screen.findByText('0 / 3 · 본 2장 · 아님 1장');
    press('아님 1장 빼고 나머지 맞음');
    await confirmSave();
    await waitFor(()=>expect(Object.keys(readReviewIntents())).toHaveLength(2));
    expect(await screen.findByText('맞음 1장 · 아님 1장 저장')).toBeTruthy();
    press(/되돌리기/);
    await waitFor(()=>expect(readReviewIntents()).toEqual({}));
    expect(await screen.findByText('0 / 3 · 본 2장 · 아님 1장')).toBeTruthy();
    expect(marked()).toEqual(['c:a1']);
  });
  it('keeps what could not be saved marked and seen, and says why',async()=>{
    for(let i=0;i<499;i+=1)commitReviewDecision({libraryId:LIBRARY,targetId:'x',assetId:`z${i}`,decision:'accepted',origin:'feed',basis:null});
    install(feed());mount();
    await screen.findByText('루미');
    swipe(-420);
    press('다음');
    press('둘째 확인 시작');
    press('다음');
    await screen.findByText('끝까지 봤습니다');
    press('아님 1장 빼고 나머지 맞음');
    await confirmSave();
    const alert=await screen.findByRole('alert');
    expect(alert.textContent).toContain(REVIEW_OUTBOX_FULL);
    expect(alert.textContent).toContain('나머지 2장은 그대로 남겨 두었습니다.');
    // The first one went through; the other two are still seen and wait for another try.
    expect(readReviewIntents()['c:a1']).toMatchObject({decision:'rejected'});
    expect(readReviewIntents()['c:a2']).toBeUndefined();
    expect(screen.getByRole('button',{name:'본 2장 모두 맞음'})).toBeTruthy();
  });
  it('Back closes the confirmation and the list of marks before the screen',async()=>{
    install(feed());const {back,onClose}=mount();
    await screen.findByText('루미');
    swipe(-420);
    fireEvent.click(await screen.findByRole('button',{name:'표시한 1장'}));
    await screen.findByRole('dialog',{name:'표시한 1장'});
    act(()=>{expect(back.current?.()).toBe(true);});
    await waitFor(()=>expect(screen.queryByRole('dialog',{name:'표시한 1장'})).toBeNull());
    press('아님 1장 저장');
    await screen.findByRole('dialog',{name:'저장할까요?'});
    act(()=>{expect(back.current?.()).toBe(true);});
    await waitFor(()=>expect(screen.queryByRole('dialog',{name:'저장할까요?'})).toBeNull());
    expect(onClose).not.toHaveBeenCalled();
  });
});

it('masks review images and does not request current or prefetched media in privacy mode',async()=>{
  const media=await import('./media');
  vi.mocked(media.loadThumbnail).mockClear();vi.mocked(media.mediaTicket).mockClear();vi.mocked(media.warmThumbnail).mockClear();
  localStorage.setItem('lakomics.mobile.privacyMode','1');
  install(feed());mount();
  await screen.findByLabelText('확인 후보');
  expect(document.querySelector('img[src]')).toBeNull();
  expect(document.querySelector('.privacy-mask')).toBeTruthy();
  expect(media.loadThumbnail).not.toHaveBeenCalled();expect(media.mediaTicket).not.toHaveBeenCalled();expect(media.warmThumbnail).not.toHaveBeenCalled();
});

it('removes already visible review images and cancels media work when privacy is enabled',async()=>{
  const media=await import('./media');
  vi.mocked(media.loadThumbnail).mockClear();vi.mocked(media.mediaTicket).mockClear();vi.mocked(media.warmThumbnail).mockClear();
  install(feed());mount();
  await waitFor(()=>expect(document.querySelector('img[src]')).toBeTruthy());
  const pending=[...vi.mocked(media.loadThumbnail).mock.calls.map(call=>call[1]),...vi.mocked(media.warmThumbnail).mock.calls.map(call=>call[1])];
  const count=vi.mocked(media.loadThumbnail).mock.calls.length+vi.mocked(media.mediaTicket).mock.calls.length+vi.mocked(media.warmThumbnail).mock.calls.length;
  act(()=>{localStorage.setItem('lakomics.mobile.privacyMode','1');window.dispatchEvent(new Event('lakomics-privacy-mode'));});
  expect(document.querySelector('img[src]')).toBeNull();
  expect(pending.every(signal=>signal?.aborted)).toBe(true);
  expect(vi.mocked(media.loadThumbnail).mock.calls.length+vi.mocked(media.mediaTicket).mock.calls.length+vi.mocked(media.warmThumbnail).mock.calls.length).toBe(count);
});
