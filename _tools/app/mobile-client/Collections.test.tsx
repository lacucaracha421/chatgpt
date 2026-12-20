import {render,openScreenSearch} from './screenSearchTest';
import {workImageLoads} from './workImageLoads.test-helper';
import {act, cleanup, fireEvent,  screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import { collectionPath, editionVolumes, editions } from './collectionModel';
import type {CollectionDetail, CollectionPage} from './collectionModel';
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native,errorText:(reason:unknown)=>String(reason)}));
vi.mock('./media',()=>({mediaTicket:vi.fn()}));
import {Collections} from './Collections';
import {resetReleaseStore} from './releaseStore';
import {resetMangaShelfDetails, TabletMangaShelf} from './CollectionMangaShelf';
const item:CollectionDetail={id:'manga-1',name:'밤의 도서관',type:'game',showcase:true,selectedWorkArtworkId:'cover',volumes:[{id:'v2',volumeNumber:2,editionIndex:0,displayLabel:'2권',coverArtworkId:'c2'},{id:'e1',volumeNumber:1,editionIndex:1,displayLabel:'특별판 1권',coverArtworkId:'e1'},{id:'v1',volumeNumber:1,editionIndex:0,displayLabel:'1',coverArtworkId:'c1'}],artworks:[]};
const page:CollectionPage={ready:true,filterVersion:1,revision:'r1',publishedAt:null,items:[item],nextCursor:null};
const section=()=>screen.getByLabelText('컬렉션',{selector:'section'});
const list=()=>section().querySelector('.collection-scroll') as HTMLElement;
const detailPane=()=>section().querySelector('.collection-detail') as HTMLElement;
async function finishIncomingWork() {
  await waitFor(()=>expect(document.querySelector('[data-work-pending] img')).not.toBeNull());
  await act(async()=>{document.querySelectorAll('[data-work-pending] img').forEach(image=>fireEvent.load(image));});
}
/** Finish the native rise before exercising the deferred Showcase body. */
const pressShowcase=(button:HTMLElement)=>{
  fireEvent.click(button);
  const panel=screen.getByRole('dialog',{name:'쇼케이스'});
  fireEvent(panel,Object.assign(new Event('transitionend',{bubbles:true}),{propertyName:'translate'}));
};
const pressTab=(name:string)=>fireEvent.click(screen.getByRole('radio',{name}));
/** Search lives behind the top bar's magnifier; open it once, then use the field. */
const searchBox=()=>{if(!screen.queryByRole('searchbox',{name:'컬렉션 검색'}))openScreenSearch();return screen.getByRole('searchbox',{name:'컬렉션 검색'}) as HTMLInputElement;};
/** A downward pull from the top of a scroller is the refresh gesture. */
function pull(element:HTMLElement){fireEvent.touchStart(element,{touches:[{clientX:0,clientY:0}]});fireEvent.touchMove(element,{touches:[{clientX:0,clientY:200}]});fireEvent.touchEnd(element);}
/** jsdom has no layout, so the scroller's geometry is declared before the scroll event. */
const metadataBlock=()=>screen.getByRole('region',{name:'작품 정보'}).querySelector('dl') as HTMLElement;
/** The fixture as a manga, which opens on the shared book and bookcase instead of the case. */
const mangaItem=():CollectionDetail=>({...item,type:'manga'});
const bookcaseLabels=()=>within(screen.getByRole('group',{name:'권별 책장'})).getAllByRole('button').map(button=>button.getAttribute('aria-label'));
beforeEach(()=>{vi.stubGlobal('innerWidth',674);});
beforeEach(()=>{localStorage.clear();for(const kind of ['game','manga','movie','av'])localStorage.setItem(`lakomics.mobile.collectionView.${kind}.v1`,JSON.stringify({layout:'grid',perRow:4}));resetReleaseStore();resetMangaShelfDetails();mocks.api.mockReset();mocks.native.mockReset();mocks.api.mockImplementation(async(path:string)=>path.includes('type=av')?{...page,items:[]}:path.includes('/v1/collections/')?{revision:'r1',item}:page);mocks.native.mockResolvedValue({url:'https://example.invalid/cover',expires_in:300});});
afterEach(()=>{cleanup();vi.restoreAllMocks();vi.unstubAllGlobals();});

it('shows a cached work on immediate reopen while conditionally revalidating',async()=>{
  const props={active:true,paused:false,backRef:{current:null as (()=>boolean)|null}};
  const next=Promise.withResolvers<{revision:string;item:CollectionDetail}>();
  const refreshed=Promise.withResolvers<{revision:string;item:CollectionDetail}>();
  let reads=0;
  mocks.api.mockImplementation(async(path:string)=>{
    if(path.endsWith('/status'))return {revision:'r1'};
    if(path.startsWith('/v1/collections?'))return path.includes('showcase=true')?{...page,items:[]}:page;
    if(path==='/v1/collections/manga-1')return ++reads===1?{revision:'r1',item}:reads===2?next.promise:refreshed.promise;
    return {entries:[],wishlist:[]};
  });
  render(<Collections {...props}/>);
  fireEvent.click(await screen.findByText(item.name));
  await screen.findByRole('heading',{level:1,name:item.name});
  await act(async()=>{props.backRef.current?.();});
  fireEvent.click(screen.getByText(item.name));
  await act(async()=>{});
  // The cached destination exists immediately; the retained shelf still owns
  // the ordinary two-frame area transition while the network remains pending.
  expect(within(detailPane()).getByText(item.name,{selector:'h1'})).toBeTruthy();
  expect(reads).toBe(2);
  expect(mocks.api.mock.calls.filter(([path])=>path==='/v1/collections/manga-1').every(call=>call[4]===true)).toBe(true);
  expect(mocks.api.mock.calls.find(([path])=>path==='/v1/home/upcoming')?.[4]).toBe(true);
  await screen.findByRole('heading',{level:1,name:item.name});
  await act(async()=>next.resolve({revision:'r1',item:{...item,name:'Updated detail'}}));
  expect(screen.getByRole('heading',{level:1,name:'Updated detail'})).toBeTruthy();
  await act(async()=>{props.backRef.current?.();});
  pull(list());await act(async()=>{});
  fireEvent.click(screen.getByText(item.name));
  expect(reads).toBe(3);
  expect(detailPane().getAttribute('aria-busy')).toBe('true');
  await act(async()=>refreshed.resolve({revision:'r1',item}));
  await screen.findByRole('heading',{level:1,name:item.name});
});

describe('tab return retention',()=>{
  const listCalls=()=>mocks.api.mock.calls.filter(([path])=>path.startsWith('/v1/collections?')&&!path.includes('showcase=true'));
  const detailCalls=()=>mocks.api.mock.calls.filter(([path])=>path===`/v1/collections/${item.id}`);
  const artworkCalls=(id:string,variant='thumbnail')=>mocks.native.mock.calls.filter(([op,payload])=>op==='collectionArtwork'&&payload.artworkId===id&&payload.variant===variant);

  it.each(['inactive','paused'] as const)('retains a committed page, scroll and artwork after %s return',async(mode)=>{
    const props={active:true,paused:false,backRef:{current:null}};
    const view=render(<Collections {...props}/>);await screen.findByText(item.name);
    list().scrollTop=140;fireEvent.scroll(list());
    const image=await screen.findByRole('img',{name:item.name});fireEvent.load(image);
    expect(artworkCalls('cover')).toHaveLength(1);
    view.rerender(<Collections {...props} active={mode!=='inactive'} paused={mode==='paused'}/>);
    view.rerender(<Collections {...props}/>);
    expect(screen.queryByText('컬렉션을 불러오는 중…')).toBeNull();
    await act(async()=>{});
    expect(listCalls()).toHaveLength(1);expect(list().scrollTop).toBe(140);
    expect(screen.getByRole('img',{name:item.name})).toBe(image);
    expect(artworkCalls('cover')).toHaveLength(1);
  });

  it('restarts the list when a later page belongs to a newer publication',async()=>{
    const next=Promise.withResolvers<CollectionPage>();let firsts=0;
    mocks.api.mockImplementation(async(path:string)=>path.endsWith('/status')?{revision:'r1'}:path.includes('showcase=true')?{...page,items:[]}:path.includes('cursor=')?next.promise:++firsts===1?{...page,nextCursor:'page-2'}:{...page,revision:'r2'});
    render(<Collections active paused={false} backRef={{current:null}}/>);await screen.findByText(item.name);
    await waitFor(()=>expect(listCalls()).toHaveLength(2));
    await act(async()=>next.resolve({...page,revision:'r2',nextCursor:'page-3',items:[{...item,id:'x',name:'mixed'}]}));
    await waitFor(()=>expect(listCalls()).toHaveLength(3));
    expect(listCalls().at(-1)?.[0]).not.toContain('cursor=');expect(screen.queryByText('mixed')).toBeNull();
    expect(screen.getByText(item.name)).toBeTruthy();
  });

  it('retries failed list and detail loads on return without hiding committed detail on refresh failure',async()=>{
    const props={active:true,paused:false,backRef:{current:null}};
    let failList=true,failDetail=true;
    mocks.api.mockImplementation(async(path:string)=>{
      if(path.endsWith('/status'))return {revision:'r1'};
      if(path.startsWith('/v1/collections?')){if(failList)throw new Error('list offline');return page;}
      if(failDetail)throw new Error('detail offline');return {revision:'r1',item};
    });
    const view=render(<Collections {...props}/>);await screen.findAllByText(/list offline/);failList=false;
    view.rerender(<Collections {...props} active={false}/>);view.rerender(<Collections {...props}/>);
    fireEvent.click(await screen.findByText(item.name));await screen.findByText(/detail offline/);failDetail=false;
    view.rerender(<Collections {...props} paused/>);view.rerender(<Collections {...props}/>);
    await screen.findByRole('heading',{level:1,name:item.name});
    failDetail=true;pull(detailPane());await screen.findByText(/detail offline/);
    expect(screen.getByRole('heading',{level:1,name:item.name})).toBeTruthy();
    failDetail=false;view.rerender(<Collections {...props} active={false}/>);view.rerender(<Collections {...props}/>);
    await waitFor(()=>expect(screen.queryByText(/detail offline/)).toBeNull());
    expect(listCalls()).toHaveLength(2);expect(detailCalls()).toHaveLength(4);
  });

  it('retries interrupted artwork and ignores a late ticket from the abandoned request',async()=>{
    const old=Promise.withResolvers<{url:string}>();
    mocks.native.mockReturnValueOnce(old.promise).mockResolvedValue({url:'https://example.invalid/current'});
    const props={active:true,paused:false,backRef:{current:null}};const view=render(<Collections {...props}/>);
    await screen.findByText(item.name);await waitFor(()=>expect(artworkCalls('cover')).toHaveLength(1));
    const signal=artworkCalls('cover')[0][2] as AbortSignal;
    view.rerender(<Collections {...props} active={false}/>);expect(signal.aborted).toBe(true);
    view.rerender(<Collections {...props}/>);
    await screen.findByRole('img',{name:item.name});expect(artworkCalls('cover')).toHaveLength(2);
    await act(async()=>old.resolve({url:'https://example.invalid/stale'}));
    expect(screen.getByRole('img',{name:item.name}).getAttribute('src')).toBe('https://example.invalid/current');
    view.rerender(<Collections {...props} paused/>);view.rerender(<Collections {...props}/>);await act(async()=>{});
    expect(artworkCalls('cover')).toHaveLength(2);
  });

});

describe('background collection pages',()=>{
  const second={...item,id:'second',name:'Second page'};
  const props={active:true,paused:false,backRef:{current:null}};
  const calls=(showcase=false)=>mocks.api.mock.calls.filter(([path])=>path.startsWith('/v1/collections?')&&path.includes('showcase=true')===showcase);
  const serve=(reply:(url:URL,signal:AbortSignal)=>CollectionPage|Promise<CollectionPage>)=>mocks.api.mockImplementation(async(path:string,signal:AbortSignal)=>{
    if(path.startsWith('/v1/collections?'))return reply(new URL(path,'https://example.invalid'),signal);
    return path.endsWith('/status')?{revision:'r1'}:page;
  });

  it('aborts on a key change and ignores an abandoned response without blanking the shown list',async()=>{
    const next=Promise.withResolvers<CollectionPage>(),manga=Promise.withResolvers<CollectionPage>();
    serve(url=>(url.searchParams.get('showcase')==='true')?{...page,items:[]}:url.searchParams.get('type')==='manga'?manga.promise:url.searchParams.has('cursor')?next.promise:{...page,nextCursor:'page-2'});
    render(<Collections {...props}/>);
    await waitFor(()=>expect(calls()).toHaveLength(2));
    const signal=calls()[1][1] as AbortSignal;
    pressTab('만화');expect(signal.aborted).toBe(true);
    expect(screen.getByText(item.name)).toBeTruthy();
    await act(async()=>next.resolve({...page,items:[second],nextCursor:'page-3'}));
    expect(screen.queryByText(second.name)).toBeNull();
    expect(calls().some(([path])=>path.includes('page-3'))).toBe(false);
    await act(async()=>manga.resolve({...page,items:[{...item,type:'manga',name:'New type'}]}));
    await screen.findByText('New type');
  });

});

describe('visible artwork retries',()=>{
  const coverCalls=()=>mocks.native.mock.calls.filter(([op,payload])=>op==='collectionArtwork'&&payload.artworkId==='cover');
  const advance=(ms=0)=>act(async()=>{await vi.advanceTimersByTimeAsync(ms);});
  const broken=()=>screen.queryAllByText('이미지를 불러오지 못했습니다')[0]??null;
  const cover=()=>screen.queryByRole('img',{name:item.name});
  /** The native reply for a full media queue: the request never started. */
  const busy=()=>Object.assign(new Error('요청이 많습니다. 잠시 후 다시 시도해 주세요.'),{status:null,details:{code:'media_busy'}});
  const props={active:true,paused:false,backRef:{current:null}};
  beforeEach(()=>{vi.useFakeTimers();});
  afterEach(()=>{cleanup();vi.useRealTimers();});

  it('retries a full native queue without showing the cover as broken',async()=>{
    mocks.native.mockRejectedValueOnce(busy()).mockRejectedValueOnce(busy());
    render(<Collections {...props}/>);await advance();
    expect(coverCalls()).toHaveLength(1);expect(broken()).toBeNull();
    await advance(2000);expect(coverCalls()).toHaveLength(2);expect(broken()).toBeNull();
    await advance(2000);expect(coverCalls()).toHaveLength(3);
    expect(cover()).not.toBeNull();expect(broken()).toBeNull();
  });

});

it('combines sort, personal rating and view groups and applies the selected sort to the visible list',async()=>{
  const older={...item,id:'older',name:'오래된 작품'},newer={...item,id:'newer',name:'최근 작품'};
  mocks.api.mockImplementation(async(path:string)=>{
    if(!path.startsWith('/v1/collections?'))return page;
    const params=new URL(path,'https://test').searchParams;
    return {...page,items:params.get('sort')==='recent'&&params.get('direction')==='asc'?[older,newer]:[newer,older],nextCursor:null};
  });
  render(<Collections active paused={false} backRef={{current:null}}/>);await screen.findByText('최근 작품');
  const titles=()=>[...list().querySelectorAll('.collection-title')].map(node=>node.textContent);
  expect(titles()).toEqual(['최근 작품','오래된 작품']);
  fireEvent.click(screen.getByRole('button',{name:'보기'}));const sheet=screen.getByRole('dialog',{name:'보기'});
  expect([...sheet.querySelectorAll('.ui-view-options__section .ui-section-label__title')].map(node=>node.textContent)).toEqual(['내 별점','배치','정렬']);
  expect(within(sheet).getByRole('slider',{name:'내 별점'})).toBeTruthy();
  // 정렬 is the same 묶기 / 기준 / 순서 rows as the PC menu (묶기 for games only).
  expect(within(sheet).getAllByRole('radiogroup').map(group=>group.getAttribute('aria-label'))).toEqual(['배치','묶기','정렬 기준','정렬 순서']);
  expect(within(within(sheet).getByRole('radiogroup',{name:'정렬 기준'})).getAllByRole('radio').map(radio=>radio.getAttribute('aria-label'))).toEqual(['발매일','추가일','제목']);
  expect(within(within(sheet).getByRole('radiogroup',{name:'정렬 순서'})).getAllByRole('radio').map(radio=>radio.getAttribute('aria-label'))).toEqual(['최신순','오래된순']);
  fireEvent.click(within(sheet).getByRole('radio',{name:'추가일'}));fireEvent.click(within(sheet).getByRole('radio',{name:'오래된순'}));
  await waitFor(()=>expect(titles()).toEqual(['오래된 작품','최근 작품']));
});

describe('read-only collections',()=>{
  it('does not present unfiltered results from an older server as filtered results',async()=>{
    mocks.api.mockResolvedValue({...page,filterVersion:undefined});
    render(<Collections active paused={false} backRef={{current:null}}/>);
    await screen.findByText('별점 필터와 정렬을 사용하려면 서버 업데이트가 필요합니다.',{exact:false});
    expect(screen.queryByText('밤의 도서관')).toBeNull();
  });
  it('keeps identity and edition order and encodes bounded queries',()=>{
    expect(editions(item.volumes)).toEqual([0,1]);expect(editionVolumes(item.volumes,0).map(v=>v.id)).toEqual(['v1','v2']);expect(item.volumes[0].id).toBe('v2');
    const path=new URL(collectionPath('manga','a & b',true,'opaque/+'),'https://example.invalid');expect(path.searchParams.get('q')).toBe('a & b');expect(path.searchParams.get('cursor')).toBe('opaque/+');expect(path.searchParams.get('limit')).toBe('16');expect(path.searchParams.get('kakaoReview')).toBe('true');
  });
  it('hides AV from the type switch in privacy mode',async()=>{
    localStorage.setItem('lakomics.mobile.privacyMode','1');
    render(<Collections active paused={false} backRef={{current:null}}/>);
    await screen.findByText(item.name);
    const types=within(screen.getByRole('radiogroup',{name:'컬렉션 유형'}));
    expect(types.queryByRole('radio',{name:'AV'})).toBeNull();
    expect(types.getAllByRole('radio').map(radio=>radio.getAttribute('aria-label'))).toEqual(['게임','만화','영화']);
  });
  it('closes sheets on Back before leaving the work, and keeps the detail free of list controls',async()=>{
    const backRef:{current:(()=>boolean)|null}={current:null};render(<Collections active paused={false} backRef={backRef}/>);await screen.findByText('밤의 도서관');
    fireEvent.click(screen.getByRole('button',{name:'보기'}));
    act(()=>{expect(backRef.current?.()).toBe(true);});expect(screen.queryByRole('dialog')).toBeNull();
    fireEvent.click(screen.getByText('밤의 도서관'));
    await screen.findByRole('heading',{level:1,name:'밤의 도서관'});
    expect(screen.queryByRole('radio',{name:'게임'})).toBeNull();
    expect(screen.getByRole('button',{name:'뒤로'})).toBeTruthy();
    expect(within(screen.getByRole('button',{name:'뒤로'}).closest('header')!).getByText('컬렉션 › 게임')).toBeTruthy();
    // The shared work screen: the case on its stage, the strip of views, the information below.
    expect(screen.getByRole('article',{name:'게임 작품 화면'})).toBeTruthy();
    expect(screen.getByRole('group',{name:'케이스'})).toBeTruthy();
    expect(screen.queryByLabelText('작품 보기')).toBeNull();
    // Work information is shown, not hidden behind a disclosure.
    expect(metadataBlock().tagName).toBe('DL');
    act(()=>{expect(backRef.current?.()).toBe(true);});
    expect(screen.queryAllByRole('article',{name:'게임 작품 화면'})).toHaveLength(0);
    expect(screen.getByRole('radio',{name:'게임'})).toBeTruthy();
    act(()=>{expect(backRef.current?.()).toBe(false);});
  });
  it('opens the edition on the bookcase, requests only the shown volume\'s original, and backs out one level',async()=>{
    mocks.api.mockImplementation(async(path:string)=>path.includes('type=av')?{...page,items:[]}:path.includes('/v1/collections/')?{revision:'r1',item:mangaItem()}:{...page,items:[mangaItem()]});
    const backRef:{current:(()=>boolean)|null}={current:null};render(<Collections active paused={false} backRef={backRef}/>);
    fireEvent.click(await screen.findByText('밤의 도서관'));
    await screen.findByRole('radio',{name:'기본판'});
    expect(bookcaseLabels()).toEqual(['1권 보기','2권 보기']);
    // The book shows the first volume's full cover; no other volume's original is read.
    await waitFor(()=>expect(mocks.native).toHaveBeenCalledWith('collectionArtwork',expect.objectContaining({artworkId:'c1',variant:'original',revision:'r1'}),expect.any(AbortSignal)));
    expect(mocks.native.mock.calls.filter(([,payload])=>payload.variant==='original').map(([,payload])=>payload.artworkId)).toEqual(['c1']);
    // A double tap on the picked volume opens the cover viewer.
    await waitFor(()=>expect(screen.getByRole('button',{name:'1권 보기'}).getAttribute('aria-pressed')).toBe('true'));
    fireEvent.doubleClick(screen.getByRole('button',{name:'1권 보기'}));
    expect(within(await screen.findByRole('dialog')).getByText('2 / 3')).toBeTruthy();
    act(()=>{expect(backRef.current?.()).toBe(true);});expect(screen.queryByRole('dialog')).toBeNull();
    fireEvent.click(screen.getByRole('radio',{name:'판본 2'}));
    await finishIncomingWork();
    await waitFor(()=>expect(bookcaseLabels()).toEqual(['특별판 1권 보기']));
    act(()=>{expect(backRef.current?.()).toBe(true);});expect(screen.queryAllByRole('article',{name:'만화 작품 화면'})).toHaveLength(0);expect(mocks.api.mock.calls.every(([, ,body])=>body===undefined)).toBe(true);
    expect(screen.queryAllByRole('button',{name:/편집|삭제|가져오기|게시/})).toHaveLength(0);
  });
});

/**
 * jsdom does not lay text out, so the caption rules are asserted on the elements that own them.
 * A long title plus a missing creator is the case that used to change the card's height: the
 * reserved two-line title area is what keeps every card the same size.
 */
/** The work information names each type's own maker role (the shared fact rows), so the grid caption never has to. */
it('opens a list volume from the held book, then switches work-screen volumes on a single tap',async()=>{
  localStorage.setItem('lakomics.mobile.collectionView.manga.v1',JSON.stringify({layout:'bookcase',perRow:4}));
  const manga:CollectionDetail={...mangaItem(),showcase:false,ownedVolumes:[{editionIndex:0,count:1}]};
  mocks.api.mockImplementation(async(path:string)=>path.includes('?')?{...page,items:path.includes('type=manga')&&!path.includes('showcase=true')?[manga]:[]}:{revision:'r1',item:manga});
  render(<Collections active paused={false} backRef={{current:null}}/>);
  pressTab('만화');
  const shelf=await screen.findByRole('group',{name:`${item.name} 책장`});
  expect(within(shelf).getAllByRole('button').map(button=>button.getAttribute('aria-label'))).toEqual(['1권 보기','2권 보기']);
  const second=within(shelf).getByRole('button',{name:'2권 보기'});
  expect(second.classList.contains('manga-spine--missing')).toBe(true);
  expect(screen.getByLabelText('보유 1권 / 전체 2권').textContent).toBe('1 / 2권');
  within(shelf).getAllByRole('button').forEach((spine,index)=>{
    spine.getBoundingClientRect=()=>({left:index*32,width:30,right:index*32+30,top:16,bottom:136,height:120,x:index*32,y:16,toJSON:()=>null});
  });
  const track=shelf.querySelector<HTMLElement>('.home-shelf__track')!;
  const tapGap=()=>{
    for(const type of ['pointerdown','pointerup']){
      const event=new MouseEvent(type,{bubbles:true,clientX:31.5,clientY:8,button:0});
      Object.defineProperties(event,{pointerId:{value:1},pointerType:{value:'touch'},isPrimary:{value:true}});
      fireEvent(track,event);
    }
    fireEvent.click(track,{detail:1});
  };
  tapGap();
  expect(second.getAttribute('aria-pressed')).toBe('true');
  expect(detailPane()?.style.display??'none').toBe('none');
  for(const type of ['pointerdown','pointermove','pointerup']){
    const event=new MouseEvent(type,{bubbles:true,clientX:type==='pointerdown'?20:100,clientY:20,button:0});
    Object.defineProperties(event,{pointerId:{value:1},pointerType:{value:'touch'},isPrimary:{value:true}});fireEvent(track,event);
  }
  fireEvent.click(track,{detail:1});expect(second.getAttribute('aria-pressed')).toBe('true');
  // The retained slot does not open the work; the held book does.
  tapGap();
  expect(detailPane()?.style.display??'none').toBe('none');
  const held=await screen.findByRole('group',{name:'2권 꺼낸 책'});
  fireEvent.click(within(held).getByRole('group',{name:'책'}));
  const bookcase=await screen.findByRole('group',{name:'권별 책장'});
  await waitFor(()=>expect(within(bookcase).getByRole('button',{name:'2권 보기'}).getAttribute('aria-pressed')).toBe('true'));
  within(bookcase).getAllByRole('button').forEach((spine,index)=>{
    spine.getBoundingClientRect=()=>({left:index*32,width:30,right:index*32+30,top:16,bottom:136,height:120,x:index*32,y:16,toJSON:()=>null});
  });
  const workTrack=bookcase.querySelector<HTMLElement>('.home-shelf__track')!;
  for(const type of ['pointerdown','pointerup']){
    const event=new MouseEvent(type,{bubbles:true,clientX:30.5,clientY:150,button:0});
    Object.defineProperties(event,{pointerId:{value:1},pointerType:{value:'touch'},isPrimary:{value:true}});
    fireEvent(workTrack,event);
  }
  expect(within(bookcase).getByRole('button',{name:'2권 보기'}).getAttribute('aria-pressed')).toBe('true');
  expect(document.querySelector('.manga-shelf-out')).toBeNull();
  await finishIncomingWork();
  const nextBookcase=screen.getByRole('group',{name:'권별 책장'});
  expect(within(nextBookcase).getByRole('button',{name:'1권 보기'}).getAttribute('aria-pressed')).toBe('true');
});

describe('type switch continuity',()=>{
  const game=item,manga:CollectionDetail={...item,id:'manga-2',type:'manga',name:'새 만화',selectedWorkArtworkId:'manga-cover'};
  const coverCalls=(id:string)=>mocks.native.mock.calls.filter(([op,payload])=>op==='collectionArtwork'&&payload.artworkId===id);
  const grid=()=>list().querySelector('.collection-grid') as HTMLElement;
  const serve=(pages:Record<string,CollectionPage|Promise<CollectionPage>>)=>mocks.api.mockImplementation(async(path:string)=>{
    const type=/type=(\w+)/.exec(path)?.[1];
    return path.startsWith('/v1/collections?')&&type&&pages[type]?pages[type]:path.endsWith('/status')?{revision:'r1'}:page;
  });

  it('keeps the previous type on screen until the new page commits, never an empty or placeholder grid',async()=>{
    let resolveManga!:(value:CollectionPage)=>void;
    serve({game:page,manga:new Promise<CollectionPage>(resolve=>{resolveManga=resolve;})});
    render(<Collections active paused={false} backRef={{current:null}}/>);await screen.findByText(game.name);
    const seen:{tiles:number;placeholders:number;type:string}[]=[];
    const observer=new MutationObserver(()=>{const node=grid();seen.push({tiles:node.querySelectorAll('.collection-tile').length,placeholders:node.querySelectorAll('.collection-art-placeholder').length,type:node.className});});
    observer.observe(list(),{subtree:true,childList:true,attributes:true});
    pressTab('만화');await act(async()=>{});
    // Loading: the game cards stay, laid out as the game grid they are.
    expect(screen.getByText(game.name)).toBeTruthy();
    expect(grid().className).toContain('collection-grid-game');
    await act(async()=>resolveManga({...page,items:[manga]}));
    await screen.findByText(manga.name);
    observer.disconnect();
    expect(grid().className).toContain('collection-grid-manga');
    expect(seen.length).toBeGreaterThan(0);
    expect(seen.every(frame=>frame.tiles>0)).toBe(true);
    // The first screen's covers were readied before the swap: they are there in the commit.
    expect(seen.every(frame=>frame.placeholders===0)).toBe(true);
    expect(screen.getByRole('img',{name:manga.name}).classList.contains('collection-art-arrive')).toBe(false);
    expect(coverCalls('manga-cover')).toHaveLength(1);
  });

});

describe('shelf view',()=>{
  const second:CollectionDetail={...item,id:'second',name:'두 번째 게임',selectedWorkArtworkId:'cover-2'};
  beforeEach(()=>{
    localStorage.setItem('lakomics.mobile.collectionView.game.v1',JSON.stringify({layout:'shelf',perRow:4}));
    mocks.api.mockImplementation(async(path:string)=>path.includes('type=av')?{...page,items:[]}:path==='/v1/collections/second'?{revision:'r1',item:second}:path.includes('/v1/collections/')?{revision:'r1',item}:{...page,items:[item,second]});
  });
  it('picks then opens a game, keeps it on swipe and steps via the edge and miniature shelf',async()=>{
    // The horizontal shelf virtualizes its cases using the measured tablet width.
    vi.spyOn(HTMLElement.prototype,'offsetWidth','get').mockReturnValue(674);
    render(<Collections active paused={false} backRef={{current:null}}/>);
    const shelf=await screen.findByRole('group',{name:'게임 작품 목록'});
    // The list group is there before its first page commits; wait for the cases.
    await waitFor(()=>expect(shelf.querySelectorAll('.collection-light-case')).toHaveLength(2));
    expect(shelf.getAttribute('data-per-row')).toBe('4');
    const tile=shelf.querySelector('[data-collection-id="manga-1"]') as HTMLElement;
    fireEvent.click(tile);
    expect(tile.getAttribute('aria-selected')).toBe('true');
    expect(screen.queryByRole('article',{name:'게임 작품 화면'})).toBeNull();
    fireEvent.click(tile);
    await screen.findByRole('heading',{level:1,name:item.name});
    // A horizontal stage swipe keeps the work; the explicit edge button steps through the list.
    const stage=document.querySelector('.tablet-work__stage') as HTMLElement;
    fireEvent.pointerDown(stage,{pointerId:1,clientX:400,clientY:200});
    fireEvent.pointerUp(stage,{pointerId:1,clientX:200,clientY:210});
    expect(screen.getByRole('heading',{level:1,name:item.name})).toBeTruthy();
    expect(screen.queryByRole('heading',{level:1,name:second.name})).toBeNull();
    expect(document.querySelector('.tablet-work__identity')?.textContent).not.toMatch(/\d+\s*\/\s*\d+/);
    fireEvent.click(screen.getByRole('button',{name:'다음 작품'}));
    await waitFor(()=>expect(document.querySelector('[data-work-pending] .k-front img')).not.toBeNull());
    expect(screen.getByRole('heading',{level:1,name:item.name})).toBeTruthy();
    await act(async()=>{document.querySelectorAll('[data-work-pending] img').forEach(image=>fireEvent.load(image));});
    expect(await screen.findByRole('heading',{level:1,name:second.name})).toBeTruthy();
    expect(document.querySelector('.tablet-work__identity')?.textContent).not.toMatch(/\d+\s*\/\s*\d+/);
    const miniatures=screen.getByRole('region',{name:'게임 선반'});
    fireEvent.click(within(miniatures).getByRole('button',{name:item.name}));
    await finishIncomingWork();
    expect(await screen.findByRole('heading',{level:1,name:item.name})).toBeTruthy();
  });
});

it('re-reads only the manga row whose scan availability changed', async()=>{
  const works=[{...mangaItem(),scanRevision:'s1'},{...mangaItem(),id:'other',name:'Other',scanRevision:'s1'}];
  mocks.api.mockImplementation(async(path:string)=>({revision:'r1',item:{...works.find(work=>path.endsWith(work.id))!,volumes:item.volumes}}));
  const props={items:works,label:'만화 작품 목록',revision:'r1',active:true,privacy:false,owned:()=>null,pick:null,onPick:vi.fn(),onOpen:vi.fn()};
  const view=render(<TabletMangaShelf {...props}/>);
  await screen.findByRole('group',{name:'Other 책장'});
  const shared=screen.getByRole('group',{name:'1번째 선반'});
  expect(within(shared).getByRole('button',{name:works[0].name})).toBeTruthy();
  expect(within(shared).getByRole('button',{name:'Other'})).toBeTruthy();
  expect(within(shared).queryByRole('button',{name:'책장 오른쪽 보기'})).toBeNull();
  expect(mocks.api).toHaveBeenCalledTimes(2);
  view.rerender(<TabletMangaShelf {...props} items={[{...works[0],scanRevision:'s2'},works[1]]}/>);
  await waitFor(()=>expect(mocks.api).toHaveBeenCalledTimes(3));
  expect(mocks.api.mock.calls.filter(call=>call[0].endsWith('/other'))).toHaveLength(1);
});

// The accepted tablet shortcuts replace fold previews; all content opens above a retained list.
describe('collection shortcut overlays',()=>{
  const event=(id:string)=>({id,kind:'date_set',currentValue:'2099-01-01',readAt:null});
  const game={id:'game-calendar',kind:'game',title:'게임 발매',date:'2099-01-01',precision:'exact',events:[event('g1'),event('g2')]};
  const movie={id:'movie-calendar',kind:'movie',title:'영화 발매',date:'2099-02-01',precision:'exact',events:[event('m1')]};
  const upcoming={publishedAt:'2026-10-01',entries:[game,movie],wishlist:[game,movie]};
  const serve=()=>mocks.api.mockImplementation(async(path:string)=>{
    if(path==='/v1/home/upcoming')return upcoming;
    if(path.endsWith('/status'))return {revision:'r1'};
    if(path.startsWith('/v1/collections/releases'))return {revision:1,counts:{unread:3,collections:[{collectionId:item.id,unread:3}]},items:[1,2,3].map(volumeNumber=>({eventId:`release-${volumeNumber}`,collectionId:item.id,collectionName:item.name,provider:'kakao',kind:'new_volume',volumeNumber,detectedAt:new Date().toISOString()})),nextCursor:null,hasMore:false};
    if(path.startsWith('/v1/collections?')){
      const type=new URL(path,'https://example.invalid').searchParams.get('type') as CollectionDetail['type'];
      return {...page,totalCount:path.includes('showcase=true')?12:1,items:[{...item,type,releaseWatch:{enabled:true,available:true}}]};
    }
    return {revision:'r1',item};
  });
  it('closes the overlay before a retained top-bar search can consume Back',async()=>{
    serve();const backRef:{current:(()=>boolean)|null}={current:null};
    render(<Collections active paused={false} backRef={backRef}/>);await screen.findByRole('button',{name:'쇼케이스'});
    fireEvent.change(searchBox(),{target:{value:'밤'}});fireEvent.submit(searchBox().closest('form')!);
    pressShowcase(screen.getByRole('button',{name:'쇼케이스'}));expect(screen.queryByRole('searchbox')).toBeNull();
    act(()=>{expect(backRef.current?.()).toBe(true);});expect(screen.getByRole('searchbox').getAttribute('value')).toBe('밤');
  });
});

it('blocks spine double-tap during privacy and closes an already open original cover viewer',async()=>{
 mocks.api.mockImplementation(async(path:string)=>path.includes('type=av')?{...page,items:[]}:path.includes('/v1/collections/')?{revision:'r1',item:mangaItem()}:{...page,items:[mangaItem()]});
 render(<Collections active paused={false} backRef={{current:null}}/>);
 fireEvent.click(await screen.findByText(item.name));
 const spine=await screen.findByRole('button',{name:'1권 보기'});
 await waitFor(()=>expect(spine.getAttribute('aria-pressed')).toBe('true'));
 fireEvent.doubleClick(spine);await screen.findByRole('dialog');
 act(()=>{localStorage.setItem('lakomics.mobile.privacyMode','1');window.dispatchEvent(new Event('lakomics-privacy-mode'));});
 expect(screen.queryByRole('dialog')).toBeNull();expect(document.querySelector('img[src]')).toBeNull();
 const requests=mocks.native.mock.calls.length;
 fireEvent.doubleClick(screen.getByRole('button',{name:'1권 보기'}));
 expect(screen.queryByRole('dialog')).toBeNull();expect(mocks.native.mock.calls.length).toBe(requests);
});

let stopWorkImages: (() => void) | undefined;
beforeEach(() => { stopWorkImages = workImageLoads(); });
afterEach(() => { stopWorkImages?.(); });
