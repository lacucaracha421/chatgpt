import {render,openScreenSearch} from './screenSearchTest';
import {afterEach,beforeEach,describe,it,expect,vi} from 'vitest';
import {act,cleanup,fireEvent,screen,waitFor,within} from '@testing-library/react';
import {Catalog} from './Catalog';
import {forgetCatalogCovers} from './CatalogCover';
import { type CatalogItem, type CatalogPage } from './catalogModel';
import {LONG_PRESS_MS} from '../src/shared/useLongPress';
import {readCatalogPreferences} from './catalogPreferences';
/** Search lives behind the top bar's magnifier; open it once, then use the field. */
function catalogSearch(role:'textbox'|'combobox'){if(!screen.queryByRole(role,{name:'카탈로그 검색'}))openScreenSearch();return screen.getByRole(role,{name:'카탈로그 검색'});}
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn(),decode:vi.fn()}));
vi.mock('./media',()=>({decodeImage:mocks.decode}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native,errorText:(e:Error)=>e.message}));
const item:CatalogItem={provider:'kHentai',providerWorkId:'42',groupId:'group',title:'밤의 도서관',titleJpn:null,thumbnailUrl:null,artists:['작가'],series:[],fileCount:40,views:1200,posted:1000,bookmarked:true,versionCount:2,hasBookmarkedVersion:true};
const page:CatalogPage={ready:true,publicationRevision:'p1',publishedAt:null,items:[item],nextCursor:null,context:'context',countToken:'count',totalCount:null,countStatus:'pending'};
/** A `/status` reply that advertises the device display-preference contract. */
const capableStatus={publicationRevision:'p1',capabilities:{bookmarkWrite:false,displayPreferencesVersion:1}};
const legacyStatus={publicationRevision:'p1',capabilities:{bookmarkWrite:false}};
const searchParams=(path:string)=>new URL(path,'https://example.invalid').searchParams;
const lastSearch=()=>mocks.api.mock.calls.filter(([path])=>(path as string).includes('/search?')).at(-1)![0] as string;
beforeEach(()=>{Object.defineProperty(window,'innerWidth',{configurable:true,value:800});Object.defineProperty(window,'innerHeight',{configurable:true,value:1280});mocks.decode.mockReset();mocks.decode.mockResolvedValue({naturalWidth:600,naturalHeight:900});localStorage.clear();mocks.api.mockReset();mocks.native.mockReset();mocks.native.mockResolvedValue({url:'data:image/gif;base64,R0lGODlhAQABAAAAACw=',expires_in:240});mocks.api.mockImplementation(async(path:string)=>{
  if(path.includes('/count?'))return {publicationRevision:'p1',totalCount:1};
  if(path.includes('/reader?'))return {publicationRevision:'p1',provider:'kHentai',providerWorkId:'42',manifestExpiresAt:1800000000,pages:[0,1,2,3,4].map(index=>({index,url:`https://a.siam-cdn.net/${index}.webp?expires=1800000000`,name:`${index}.webp`,width:1200,height:1800,expiresAt:1800000000}))};
  if(path.includes('/status'))return capableStatus;
  if(path.includes('/works/'))return {publicationRevision:'p1',item:{...item,tagGroups:[{namespace:'artist',values:['작가']}],uploader:null,category:1,updated:null,fileSize:null,rating:null}};
  if(path.includes('/editions?'))return {publicationRevision:'p1',groupId:'group',selectedProviderWorkId:null,items:[item],nextCursor:null,totalCount:1};
  return page;
});});
const CHOICES:Record<string,string>={korean:'한국어',japanese:'일본어',all:'전체 언어',latest:'최신순',views:'조회순',hotDay:'오늘 인기',hotWeek:'이번 주 인기',hotMonth:'이번 달 인기'};
const viewSheet=()=>screen.getByRole('dialog',{name:'보기'});
function openView(host?:HTMLElement){fireEvent.click((host?within(host):screen).getByRole('button',{name:'보기'}));return viewSheet();}
function closeView(){fireEvent.click(within(viewSheet()).getByRole('button',{name:'닫기'}));}
/** Open the 보기 sheet, pick one option and close it again, as a user does. */
function choose(group:'카탈로그 언어'|'카탈로그 정렬',value:string){const sheet=openView();fireEvent.click(within(within(sheet).getByRole('radiogroup',{name:group})).getByRole('radio',{name:CHOICES[value]}));closeView();}
/** The sort the 보기 sheet shows as chosen. */
function shownSort(){const sheet=openView();const radio=within(within(sheet).getByRole('radiogroup',{name:'카탈로그 정렬'})).getAllByRole('radio').find(item=>item.getAttribute('aria-checked')==='true');closeView();return radio?.textContent;}
/** Whether the 보기 sheet's sort rows can be chosen. */
function sortEnabled(){const sheet=openView();const enabled=within(within(sheet).getByRole('radiogroup',{name:'카탈로그 정렬'})).getAllByRole('radio').every(item=>!(item as HTMLButtonElement).disabled);closeView();return enabled;}
afterEach(()=>{cleanup();forgetCatalogCovers();vi.unstubAllGlobals();});
describe('detail tag device exclusions',()=>{
  async function hold(tag:HTMLElement){
    vi.useFakeTimers();
    try{
      fireEvent.pointerDown(tag,{pointerId:1,pointerType:'touch',clientX:10,clientY:10});
      await act(async()=>{vi.advanceTimersByTime(LONG_PRESS_MS);});
      fireEvent.pointerUp(tag,{pointerId:1,pointerType:'touch'});
    }finally{vi.useRealTimers();}
    fireEvent.click(tag);
  }
  async function openDetail(){
    const backRef={current:null as (()=>boolean)|null};
    render(<Catalog active paused={false} endpoint="https://tablet.invalid" backRef={backRef}/>);
    fireEvent.click(await screen.findByText(item.title));
    await screen.findByRole('region',{name:'태그'});
    return backRef;
  }
  it('adds and removes a device exclusion in subsequent requests without hiding the open detail',async()=>{
    const original=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation(async(path:string,...args:unknown[])=>{
      if(path.includes('/search?')&&searchParams(path).has('excludedTags'))return {...page,items:[],context:'excluded-context'};
      return original(path,...args);
    });
    const backRef=await openDetail();
    const tag=screen.getByRole('button',{name:'작가'});
    const detailRequests=()=>mocks.api.mock.calls.filter(([path])=>path.includes('/works/')).length;
    const requests=detailRequests(),missing:string[]=[];
    const watch=new MutationObserver(()=>{
      if(!screen.queryByRole('heading',{name:item.title})||!screen.queryByRole('button',{name:/^작가/}))missing.push('detail disappeared');
    });
    watch.observe(document.body,{subtree:true,childList:true});
    try{
      await hold(tag);
      await waitFor(()=>expect(JSON.parse(searchParams(lastSearch()).get('excludedTags')!)).toEqual([{namespace:'artist',value:'작가'}]));
      expect(readCatalogPreferences('https://tablet.invalid').excludedTags).toEqual([{namespace:'artist',value:'작가'}]);
      expect(screen.getByRole('button',{name:'작가 (회피 중)'})).toBe(tag);
      await hold(tag);
      await waitFor(()=>expect(searchParams(lastSearch()).has('excludedTags')).toBe(false));
      expect(readCatalogPreferences('https://tablet.invalid').excludedTags).toEqual([]);
      expect(screen.getByRole('button',{name:'작가'})).toBe(tag);
      expect(detailRequests()).toBe(requests);
      expect(missing).toEqual([]);
    }finally{watch.disconnect();}
    await hold(tag);
    act(()=>{backRef.current?.();});
    fireEvent.click(screen.getByRole('button',{name:/^필터/}));
    expect(await screen.findByRole('button',{name:'artist:작가 숨김 해제'})).toBeTruthy();
  });
});
describe('catalog cover retention',()=>{
  const preview='https://app.lakomics.local/media-cache/cover';
  const props={active:true,paused:false,backRef:{current:null}};
  const image=()=>document.querySelector<HTMLImageElement>('.catalog-grid .catalog-cover-image img');
  const requests=()=>mocks.native.mock.calls.filter(([op,payload])=>op==='catalogImage'&&payload.kind==='cover');
  let work:CatalogItem,revision:string,observers:((visible:boolean)=>void)[];
  beforeEach(()=>{
    work={...item,thumbnailUrl:'https://example.invalid/cover.jpg'};revision='p1';observers=[];
    vi.stubGlobal('IntersectionObserver',class {
      constructor(private callback:IntersectionObserverCallback){}
      observe(target:Element){observers.push(visible=>this.callback([{target,isIntersecting:visible} as IntersectionObserverEntry],this as unknown as IntersectionObserver));}
      unobserve(){} disconnect(){}
    });
    mocks.native.mockResolvedValue({url:preview});
    mocks.api.mockImplementation(async(path:string)=>path.includes('/status')?{...capableStatus,publicationRevision:revision}:{...page,items:[work],publicationRevision:revision,countToken:null,countStatus:'ready',totalCount:1});
  });
  afterEach(()=>vi.unstubAllGlobals());
  async function open(){
    const view=render(<Catalog {...props}/>);await screen.findByText(item.title);
    act(()=>observers.forEach(notify=>notify(true)));return view;
  }
  async function loaded(){await waitFor(()=>expect(image()).not.toBeNull());fireEvent.load(image()!);return image()!;}

  it('retries a failed ticket and an image error on return, then reuses the recovered image',async()=>{
    mocks.native.mockRejectedValueOnce(new Error('offline'));
    const view=await open();await act(async()=>{});expect(image()).toBeNull();expect(requests()).toHaveLength(1);
    view.rerender(<Catalog {...props} active={false}/>);view.rerender(<Catalog {...props}/>);
    await loaded();expect(requests()).toHaveLength(2);
    fireEvent.error(image()!);expect(image()).toBeNull();
    act(()=>observers.forEach(notify=>notify(false)));act(()=>observers.forEach(notify=>notify(true)));
    const recovered=await loaded();expect(requests()).toHaveLength(3);
    view.rerender(<Catalog {...props} paused/>);view.rerender(<Catalog {...props}/>);await act(async()=>{});
    expect(requests()).toHaveLength(3);expect(image()).toBe(recovered);
  });

  it('ignores an old source reply after the same mounted card changes source',async()=>{
    const old=Promise.withResolvers<{url:string}>();mocks.native.mockReturnValueOnce(old.promise);
    await open();await waitFor(()=>expect(requests()).toHaveLength(1));
    const signal=requests()[0][2] as AbortSignal;
    work={...work,thumbnailUrl:'https://example.invalid/new.jpg'};
    choose('카탈로그 언어','japanese');
    const current=await loaded();expect(signal.aborted).toBe(true);expect(requests()).toHaveLength(2);
    await act(async()=>old.resolve({url:`${preview}-stale`}));expect(image()).toBe(current);expect(image()?.src).toBe(preview);
  });

});

describe('mobile catalog reads',()=>{
  it('ignores a reader response after the catalog becomes inactive even if transport ignores abort',async()=>{
    const original=mocks.api.getMockImplementation()!;
    const deferred=Promise.withResolvers<unknown>();
    let reads=0;
    mocks.api.mockImplementation((path,...args)=>{
      if(!path.includes('/reader?'))return original(path,...args);
      if(++reads===1)return deferred.promise;
      return original(path,...args);
    });
    const backRef={current:null};
    const {rerender}=render(<Catalog active paused={false} backRef={backRef}/>);
    fireEvent.click(await screen.findByText('밤의 도서관'));
    // The settled detail page has already started the one background manifest request.
    fireEvent.click(await screen.findByRole('button',{name:'읽기'}));
    await waitFor(()=>expect(reads).toBe(1));
    rerender(<Catalog active={false} paused={false} backRef={backRef}/>);
    await act(async()=>deferred.resolve({publicationRevision:'p1',provider:'kHentai',providerWorkId:'42',manifestExpiresAt:1800000000,pages:[]}));
    rerender(<Catalog active paused={false} backRef={backRef}/>);
    expect(screen.queryByRole('button',{name:'읽기 닫기'})).toBeNull();
    // The abandoned response was never cached, so the next read asks again and shows real pages.
    fireEvent.click(await screen.findByRole('button',{name:'읽기'}));
    await screen.findByRole('img',{name:'1페이지'});
    expect(mocks.api.mock.calls.filter(([path])=>path.includes('/reader?'))).toHaveLength(2);
  });
  it('never caches a prefetched manifest that belongs to another work',async()=>{
    const original=mocks.api.getMockImplementation()!;
    const deferred=Promise.withResolvers<unknown>();
    let reads=0;
    mocks.api.mockImplementation((path,...args)=>{
      if(!path.includes('/reader?'))return original(path,...args);
      return ++reads===1?deferred.promise:original(path,...args);
    });
    render(<Catalog active paused={false} backRef={{current:null}}/>);
    fireEvent.click(await screen.findByText('밤의 도서관'));await screen.findByText('40페이지 · 조회 1,200');
    await waitFor(()=>expect(reads).toBe(1));
    // The background response names a different work, so it must not become the cached manifest.
    await act(async()=>deferred.resolve({publicationRevision:'p1',provider:'kHentai',providerWorkId:'77',manifestExpiresAt:1800000000,pages:[]}));
    fireEvent.click(screen.getByRole('button',{name:'읽기'}));
    await screen.findByRole('img',{name:'1페이지'});
    expect(reads).toBe(2);
  });
  it('ignores an old query and never sends a bookmark write',async()=>{
    let resolve!:(p:CatalogPage)=>void;
    // One read is held in flight and then superseded by a later language change,
    // so its late response must not be able to replace the current list.
    const original=mocks.api.getMockImplementation()!;let searches=0;
    mocks.api.mockImplementation((path,...args)=>{
      if(!(path as string).includes('/search?'))return original(path,...args);
      if(searches++===1)return new Promise<CatalogPage>(r=>{resolve=r;});
      return original(path,...args);
    });
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    choose('카탈로그 언어','japanese');await waitFor(()=>expect(searches).toBe(2));
    choose('카탈로그 언어','all');await screen.findByText('밤의 도서관');
    await act(async()=>resolve({...page,items:[{...item,title:'오래된 결과'}]}));expect(screen.queryByText('오래된 결과')).toBeNull();
    fireEvent.click(within(screen.getByRole('radiogroup',{name:'카탈로그 출처'})).getByRole('radio',{name:'북마크'}));await waitFor(()=>expect(mocks.api.mock.calls.some(([path])=>path.includes('scope=bookmarked'))).toBe(true));
    expect(mocks.api.mock.calls.every(([, ,body])=>body===undefined)).toBe(true);
  });
  it('opens detail and editions, keeps list state, and backs out one level',async()=>{
    const backRef:{current:(()=>boolean)|null}={current:null};render(<Catalog active paused={false} backRef={backRef}/>);
    fireEvent.click(await screen.findByText('밤의 도서관'));await screen.findByText('40페이지 · 조회 1,200');
    await screen.findByRole('region',{name:'카탈로그 판본'});expect(mocks.api.mock.calls.some(([p])=>p.includes('/works/kHentai/42?context=context'))).toBe(true);
    act(()=>{expect(backRef.current?.()).toBe(true);});expect(screen.queryByText('40페이지 · 조회 1,200')).toBeNull();expect(screen.getByText('밤의 도서관')).toBeTruthy();
    expect(screen.queryByRole('button',{name:/편집|삭제|게시|다운로드/})).toBeNull();
  });
  it('keeps the current page until the next decoded page is ready and reuses its preloaded element',async()=>{
    const pending=new Map<string,()=>void>();
    mocks.native.mockImplementation(async(_op,payload)=>({url:`https://app.lakomics.local/media-cache/page-${payload.index}`,expires_in:240}));
    mocks.decode.mockImplementation((url:string)=>url.endsWith('-0')?Promise.resolve({naturalWidth:600,naturalHeight:1200}):new Promise(resolve=>pending.set(url,()=>resolve({naturalWidth:600,naturalHeight:1200}))));
    render(<Catalog active paused={false} backRef={{current:null}}/>);fireEvent.click(await screen.findByText('밤의 도서관'));fireEvent.click(await screen.findByRole('button',{name:'읽기'}));
    await screen.findByRole('img',{name:'1페이지'});await waitFor(()=>expect(pending.size).toBeGreaterThan(0));
    const preloaded=document.querySelector('[data-page="1"]');
    expect((document.querySelector('.catalog-reader-leaf') as HTMLElement).style.flexBasis).toBe('100%');
    fireEvent.click(screen.getByRole('button',{name:'다음 페이지'}));expect(screen.getByRole('img',{name:'1페이지'})).toBeTruthy();expect(screen.getAllByText('2 / 5')).toHaveLength(1);
    await act(async()=>pending.get('https://app.lakomics.local/media-cache/page-1')?.());
    await screen.findByRole('img',{name:'2페이지'});expect(document.querySelector('[data-page="1"]')).toBe(preloaded);
    expect(mocks.native.mock.calls.filter(([op,payload])=>op==='catalogImage'&&payload.index===1)).toHaveLength(1);
    fireEvent.click(screen.getByRole('button',{name:'이전 페이지'}));await screen.findByRole('img',{name:'1페이지'});expect(mocks.native.mock.calls.filter(([op,payload])=>op==='catalogImage'&&payload.index===0)).toHaveLength(1);
  });
  it('refreshes an expired reader manifest only once when nearby pages fail together',async()=>{
    const failure=Promise.withResolvers<never>();
    mocks.native.mockReturnValue(failure.promise);
    render(<Catalog active paused={false} backRef={{current:null}}/>);fireEvent.click(await screen.findByText('밤의 도서관'));await screen.findByRole('button',{name:'읽기'});fireEvent.click(screen.getByRole('button',{name:'읽기'}));
    await screen.findByRole('button',{name:'읽기 닫기'});
    const readerRequests=()=>mocks.api.mock.calls.filter(([path])=>path.includes('/reader?'));
    // Start page failures after opening: canceled detail prefetches are not reader refreshes.
    const opened=readerRequests().length;
    await act(async()=>failure.reject(new Error('expired')));
    await waitFor(()=>expect(readerRequests()).toHaveLength(opened+1));
    await new Promise(resolve=>setTimeout(resolve,20));expect(readerRequests()).toHaveLength(opened+1);
  });
  it('defaults bookmarks to newest-added and offers both bookmark orders',async()=>{
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    choose('카탈로그 정렬','views');await waitFor(()=>expect(shownSort()).toBe(CHOICES['views']));
    fireEvent.click(within(screen.getByRole('radiogroup',{name:'카탈로그 출처'})).getByRole('radio',{name:'북마크'}));await waitFor(()=>expect(shownSort()).toBe('최근 추가순'));
    expect(mocks.api.mock.calls.some(([path])=>path.includes('scope=bookmarked')&&path.includes('sort=bookmarkAdded'))).toBe(true);
    expect(sortEnabled()).toBe(true);
    fireEvent.click(within(screen.getByRole('radiogroup',{name:'북마크 출처'})).getByRole('radio',{name:'카탈로그'}));
    const list=document.querySelector('.catalog-scroll') as HTMLElement;
    fireEvent.scroll(list,{target:{scrollTop:300}});
    fireEvent.click(screen.getByRole('button',{name:'카탈로그 · 북마크'}));
    const shade=document.querySelector('.section-shade') as HTMLElement;
    openView(shade);
    expect(screen.getByRole('radio',{name:'최신순'})).toBeTruthy();
    expect(screen.queryByRole('radio',{name:'조회순'})).toBeNull();
    fireEvent.click(screen.getByRole('radio',{name:'최신순'}));
    await waitFor(()=>expect(searchParams(lastSearch()).get('sort')).toBe('latest'));
    cleanup();
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    fireEvent.click(within(screen.getByRole('radiogroup',{name:'카탈로그 출처'})).getByRole('radio',{name:'북마크'}));
    await waitFor(()=>expect(searchParams(lastSearch()).get('sort')).toBe('latest'));
    openView();
    fireEvent.click(screen.getByRole('radio',{name:'최근 추가순'}));
    await waitFor(()=>expect(searchParams(lastSearch()).get('sort')).toBe('bookmarkAdded'));
  });
  it('adds one namespaced avoidance tag, rejects a duplicate, and removes it again',async()=>{
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    fireEvent.click(screen.getByRole('button',{name:/^필터/}));await screen.findByRole('dialog',{name:'필터'});
    // The user enters one string, not a namespace and value in separate fields.
    fireEvent.change(screen.getByLabelText('숨긴 태그'),{target:{value:'female:scat'}});
    fireEvent.click(screen.getByRole('button',{name:'추가'}));
    expect(screen.getByText('female:scat')).toBeTruthy();
    fireEvent.change(screen.getByLabelText('숨긴 태그'),{target:{value:'female:scat'}});
    fireEvent.click(screen.getByRole('button',{name:'추가'}));
    expect(screen.getByText('이미 숨긴 태그')).toBeTruthy();
    fireEvent.click(screen.getByRole('button',{name:'적용'}));
    await waitFor(()=>expect(JSON.parse(searchParams(lastSearch()).get('excludedTags')!)).toEqual([{namespace:'female',value:'scat'}]));
    // A tag value is never sent as the search text.
    expect(searchParams(lastSearch()).get('text')).toBe('');
    fireEvent.click(screen.getByRole('button',{name:/^필터/}));await screen.findByRole('dialog',{name:'필터'});
    expect(screen.getByText('female:scat')).toBeTruthy();
    fireEvent.click(screen.getByRole('button',{name:'female:scat 숨김 해제'}));
    fireEvent.click(screen.getByRole('button',{name:'적용'}));
    // Removing the only tag returns to the unfiltered identity.
    await waitFor(()=>expect(mocks.api.mock.calls.filter(([path])=>(path as string).includes('/search?')).at(-1)![0]).not.toContain('excludedTags='));
  });
  it('refuses a tag set that would exceed the combined encoded filter budget',async()=>{
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    fireEvent.click(screen.getByRole('button',{name:/^필터/}));await screen.findByRole('dialog',{name:'필터'});
    const entry=screen.getByLabelText('숨긴 태그');
    const value='x'.repeat(60);
    for(let index=0;index<40;index++){
      fireEvent.change(entry,{target:{value:`artist:${value}${index}`}});
      fireEvent.click(screen.getByRole('button',{name:'추가'}));
    }
    // The over-budget add is refused, so the stored set stays inside the budget.
    await waitFor(()=>expect(screen.getAllByText(/숨긴 태그 저장 한도 초과/).length).toBeGreaterThan(0));
    fireEvent.click(screen.getByRole('button',{name:'적용'}));
    await waitFor(()=>expect(searchParams(lastSearch()).has('excludedTags')).toBe(true));
    const encoded=searchParams(lastSearch()).get('excludedTags')!;
    expect(encoded.length).toBeLessThanOrEqual(2048);
    expect(JSON.parse(encoded).length).toBeLessThan(40);
  });
  it('keeps the old parameters against a server without the capability',async()=>{
    mocks.api.mockImplementation(async(path:string)=>path.includes('/status')?legacyStatus:path.includes('/count?')?{publicationRevision:'p1',totalCount:1}:page);
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    expect(searchParams(lastSearch()).has('searchMode')).toBe(false);
    expect([...searchParams(lastSearch()).keys()]).toEqual(['provider','language','text','sort','scope','revealBlocked','limit']);
  });
  it('preserves the unsent draft when the settings panel is applied',async()=>{
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    const search=catalogSearch('textbox') as HTMLInputElement;
    fireEvent.change(search,{target:{value:'artist:"작가" AND tag:"밤"'}});
    fireEvent.click(screen.getByRole('button',{name:/^필터/}));await screen.findByRole('dialog',{name:'필터'});
    for(const label of ['동인지','아티스트 CG','게임 CG','서양','이미지 세트','비성인','코스프레','아시아 포르노','기타','비공개'])fireEvent.click(screen.getByLabelText(label));
    fireEvent.click(screen.getByRole('button',{name:'적용'}));
    await waitFor(()=>expect(searchParams(lastSearch()).get('categories')).toBe('[2]'));
    // The draft is neither discarded nor quietly committed by the filter apply.
    expect((catalogSearch('textbox') as HTMLInputElement).value).toBe('artist:"작가" AND tag:"밤"');
    expect(searchParams(lastSearch()).get('text')).toBe('');
    fireEvent.submit(screen.getByRole('search'));
    await waitFor(()=>expect(searchParams(lastSearch()).get('text')).toBe('artist:"작가" AND tag:"밤"'));
    expect(searchParams(lastSearch()).get('categories')).toBe('[2]');
  });
  it('persists the device filter per endpoint and restores it after re-entering',async()=>{
    mocks.api.mockImplementation(async(path:string)=>path.includes('/status')?capableStatus:path.includes('/count?')?{publicationRevision:'p1',totalCount:1}:path.includes('/works/')?{publicationRevision:'p1',item:{...item,tagGroups:[],uploader:null,category:1,updated:null,fileSize:null,rating:null}}:page);
    const backRef={current:null};const view=render(<Catalog active paused={false} backRef={backRef} endpoint="https://a.invalid"/>);await screen.findByText('밤의 도서관');
    fireEvent.click(screen.getByRole('button',{name:/^필터/}));await screen.findByRole('dialog',{name:'필터'});
    fireEvent.click(screen.getByLabelText('만화'));fireEvent.click(screen.getByRole('button',{name:'적용'}));
    await waitFor(()=>expect(searchParams(lastSearch()).get('categories')).toBe('[1,3,4,5,6,7,8,9,10,11]'));
    expect(localStorage.getItem('lakomics.catalog.preferences.https://a.invalid')).toBeTruthy();
    view.rerender(<Catalog active={false} paused={false} backRef={backRef} endpoint="https://a.invalid"/>);
    view.rerender(<Catalog active paused={false} backRef={backRef} endpoint="https://a.invalid"/>);
    await waitFor(()=>expect(searchParams(lastSearch()).get('categories')).toBe('[1,3,4,5,6,7,8,9,10,11]'));
    // Another server never inherits the first server's filters.
    view.rerender(<Catalog active={false} paused={false} backRef={backRef} endpoint="https://b.invalid"/>);
    view.rerender(<Catalog active paused={false} backRef={backRef} endpoint="https://b.invalid"/>);
    await screen.findByText('밤의 도서관');
    await waitFor(()=>expect(searchParams(lastSearch()).has('categories')).toBe(false));
  });
  it('clears stored settings only when the user asks, and then browses unfiltered',async()=>{
    localStorage.setItem('lakomics.catalog.preferences.https://a.invalid',JSON.stringify({categories:[1],excludedTags:[]}));
    mocks.api.mockImplementation(async(path:string)=>path.includes('/status')?legacyStatus:path.includes('/count?')?{publicationRevision:'p1',totalCount:1}:page);
    render(<Catalog active paused={false} backRef={{current:null}} endpoint="https://a.invalid"/>);
    await screen.findByText('기기 설정 사용 불가');
    // The stored setting is neither discarded nor bypassed before the user decides.
    expect(screen.queryByText('밤의 도서관')).toBeNull();
    expect(localStorage.getItem('lakomics.catalog.preferences.https://a.invalid')).toBeTruthy();
    expect(mocks.api.mock.calls.filter(([path])=>(path as string).includes('/search?'))).toHaveLength(0);
    fireEvent.click(screen.getByRole('button',{name:'설정 지우고 계속'}));
    await screen.findByText('밤의 도서관');
    expect(localStorage.getItem('lakomics.catalog.preferences.https://a.invalid')).toBeNull();
    expect(searchParams(lastSearch()).has('categories')).toBe(false);
  });
});
describe('mobile catalog layout',()=>{
  const second:CatalogItem={...item,providerWorkId:'43',groupId:'group-2',title:'계절의 기록',versionCount:1,bookmarked:false,hasBookmarkedVersion:false};
  it('appends the next cursor page while scrolling and restarts when the publication changes',async()=>{
    mocks.api.mockImplementation(async(path:string)=>{
      if(path.includes('/status'))return capableStatus;
      if(path.includes('/count?'))return {publicationRevision:'p1',totalCount:2};
      if(path.includes('cursor=c2'))return {...page,items:[second],nextCursor:null};
      if(path.includes('cursor=j2'))return {...page,publicationRevision:'p2',items:[{...second,title:'다른 게시본'}],nextCursor:null};
      // Real cursors are opaque and carry the query, so each language has its own.
      return {...page,nextCursor:searchParams(path).get('language')==='japanese'?'j2':'c2'};
    });
    render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');
    // jsdom has no layout, so the short first page already counts as scrolled to the end.
    await screen.findByText('계절의 기록');expect(screen.getByText('밤의 도서관')).toBeTruthy();
    expect(screen.getByText('마지막 작품입니다')).toBeTruthy();
    expect(screen.queryByRole('button',{name:'이전'})).toBeNull();expect(screen.queryByRole('button',{name:'다음'})).toBeNull();
    // A page from another publication is never mixed into the list; the list starts over.
    mocks.api.mockClear();
    choose('카탈로그 언어','japanese');
    await waitFor(()=>expect(mocks.api.mock.calls.some(([path])=>(path as string).includes('cursor=j2'))).toBe(true));
    await waitFor(()=>expect(mocks.api.mock.calls.filter(([path])=>(path as string).includes('/search?')&&!(path as string).includes('cursor=')).length).toBeGreaterThanOrEqual(2));
    expect(screen.queryByText('다른 게시본')).toBeNull();
    // The stale first page is not reloaded in a loop.
    await screen.findByText('목록이 갱신되었습니다. 당겨서 새로고침해 주세요.');
  });
});
describe('mobile catalog tag autocomplete',()=>{
  const suggestStatus={...capableStatus,capabilities:{...capableStatus.capabilities,suggestions:true}};
  const suggestionCalls=()=>mocks.api.mock.calls.map(([path])=>path as string).filter(path=>path.includes('/suggestions?'));
  const options=[{value:'artist:asanagi',label:null,count:1234},{value:'female:big breasts',label:'큰 가슴',count:88}];
  function serve(status:object,suggest:(path:string)=>unknown=()=>({ready:true,publicationRevision:'p1',items:options})){
    const fallback=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation(async(path:string,signal?:AbortSignal)=>path.includes('/status')?status:path.includes('/suggestions?')?suggest(path):fallback(path,signal));
  }
  async function open(){render(<Catalog active paused={false} backRef={{current:null}}/>);await screen.findByText('밤의 도서관');}
  const type=(role:'textbox'|'combobox',text:string)=>fireEvent.change(catalogSearch(role),{target:{value:text}});

  it('drops a reply that arrives after a newer request',async()=>{
    const replies:Record<string,PromiseWithResolvers<unknown>>={};
    serve(suggestStatus,path=>{const text=searchParams(path).get('text')!;replies[text]=Promise.withResolvers();return replies[text].promise;});
    await open();
    type('combobox','fo');await waitFor(()=>expect(suggestionCalls()).toHaveLength(1));
    type('combobox','foo');await waitFor(()=>expect(suggestionCalls()).toHaveLength(2));
    await act(async()=>replies['foo'].resolve({items:[{value:'artist:foo',label:null,count:2}]}));
    await act(async()=>replies['fo'].resolve({items:[{value:'artist:fox',label:null,count:9}]}));
    expect(screen.getAllByRole('option').map(option=>option.textContent)).toEqual(['artist:foo2']);
  });
});
it('keeps catalog list prewarm from starting while only the NSFW filter is enabled',async()=>{
  localStorage.setItem('lakomics.mobile.nsfwFilter','1');
  const view=render(<Catalog active={false} prefetch paused={false} backRef={{current:null}}/>);
  await act(async()=>{});
  expect(mocks.api.mock.calls.some(([path])=>path.includes('/search?'))).toBe(false);
  expect(mocks.api.mock.calls.some(([path])=>path.includes('/reader?'))).toBe(false);
  expect(mocks.native.mock.calls.some(([op])=>op==='catalogImage')).toBe(false);
  expect(view.container.querySelector('img')).toBeNull();
});

it('masks active catalog covers and blocks reader prefetch under only the NSFW filter',async()=>{
  localStorage.setItem('lakomics.mobile.nsfwFilter','1');
  const fallback=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation(async(path:string,...args:unknown[])=>{
    const reply=await fallback(path,...args);
    if(path.includes('/search?'))return {...reply,items:[{...item,thumbnailUrl:'https://example.invalid/cover.jpg'}]};
    if(path.includes('/works/'))return {...reply,item:{...reply.item,thumbnailUrl:'https://example.invalid/cover.jpg'}};
    return reply;
  });
  const view=render(<Catalog active paused={false} backRef={{current:null}}/>);
  fireEvent.click(await screen.findByText(item.title));
  await screen.findByRole('button',{name:'읽기'});
  expect((screen.getByRole('button',{name:'읽기'}) as HTMLButtonElement).disabled).toBe(true);
  expect(view.container.querySelector('.privacy-mask')).toBeTruthy();
  expect(view.container.querySelector('img')).toBeNull();
  expect(mocks.native.mock.calls.some(([op])=>op==='catalogImage')).toBe(false);
  expect(mocks.api.mock.calls.some(([path])=>path.includes('/reader?'))).toBe(false);
});
describe('representative edition (parity U23)',()=>{
  it('picks the open edition as representative and shows PC 반영 대기 until the PC applies it',async()=>{
    const other={...item,providerWorkId:'43',title:'밤의 도서관 2판',fileCount:44};
    mocks.api.mockImplementation(async(path:string,_signal?:AbortSignal,body?:unknown)=>{
      if(path==='/v1/mobile-catalog/representatives')return {publicationRevision:'p2',selectedProviderWorkId:(body as {selectedProviderWorkId:string|null}).selectedProviderWorkId,pending:true};
      if(path.includes('/count?'))return {publicationRevision:'p1',totalCount:1};
      if(path.includes('/status'))return {...capableStatus,capabilities:{...capableStatus.capabilities,representativeWrite:true}};
      if(path.includes('/works/'))return {publicationRevision:'p1',item:{...item,tagGroups:[],uploader:null,category:1,updated:null,fileSize:null,rating:null}};
      if(path.includes('/editions?'))return {publicationRevision:'p1',groupId:'group',selectedProviderWorkId:'43',representativePending:false,items:[item,other],nextCursor:null,totalCount:2};
      return page;
    });
    render(<Catalog active paused={false} backRef={{current:null}}/>);
    fireEvent.click(await screen.findByText('밤의 도서관'));
    const editions=await screen.findByRole('region',{name:'카탈로그 판본'});
    const pick=await within(editions).findByRole('button',{name:'대표로 지정'});
    expect(within(editions).getByLabelText('44p · 대표 · 북마크')).toBeTruthy();
    fireEvent.click(pick);
    await within(editions).findByText('PC 반영 대기');
    const post=mocks.api.mock.calls.find(([path])=>path==='/v1/mobile-catalog/representatives')!;
    expect(post[2]).toMatchObject({version:1,groupId:'group',selectedProviderWorkId:'42'});
    expect(post[3]).toBe('POST');
    expect(within(editions).getByLabelText('40p · 대표 · 북마크')).toBeTruthy();
    expect(within(editions).getByRole('button',{name:'대표로 지정'}).getAttribute('aria-pressed')).toBe('true');
  });
});
