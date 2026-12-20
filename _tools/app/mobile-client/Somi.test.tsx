import {act,cleanup,fireEvent,screen,waitFor,within} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {render,openScreenSearch} from './screenSearchTest';
import {forgetCatalogCovers} from './CatalogCover';
import {Somi} from './Somi';
import type {SomiPost,SomiStatus} from '../src/library/types';

const mocks=vi.hoisted(()=>({native:vi.fn(),api:vi.fn()}));
vi.mock('./transport',()=>({native:mocks.native,api:mocks.api,errorText:(e:Error)=>e.message}));
vi.mock('./media',()=>({decodeImage:async()=>({naturalWidth:600,naturalHeight:900})}));
const post:SomiPost={id:'aaaaaaaaaaaaaaaaaaaaab',title:'소미의 책',writerHandle:'writer',writerName:'작가',seconds:1792422015,nanos:0,votes:4,views:20,comments:2,coverKey:'',cover:null,pages:null,bookmarked:false};
const loggedIn:SomiStatus={loggedIn:true,handle:'reader',displayName:'독자',collected:1,total:1,complete:true,syncing:false};
let status=loggedIn,bookmarked=false;
const props={active:true,paused:false,backRef:{current:null},onSourceChange:vi.fn()};
beforeEach(()=>{
  localStorage.clear();status={...loggedIn};bookmarked=false;mocks.native.mockReset();mocks.api.mockReset();
  mocks.native.mockImplementation(async(op:string,p:Record<string,unknown>)=>{
    if(op==='somiStatus')return status;
    if(op==='somiSearch')return {items:[{...post,bookmarked}],total:1};
    if(op==='somiBookmark'){bookmarked=!bookmarked;return {bookmarked};}
    if(op==='somiFillCovers')return [];
    return {};
  });
});
afterEach(()=>{cleanup();forgetCatalogCovers();vi.restoreAllMocks();vi.unstubAllGlobals();});
const requests=(op:string)=>mocks.native.mock.calls.filter(([name])=>name===op);

it('shows the login empty state and launches login without searching or opening a post',async()=>{
  status={...loggedIn,loggedIn:false,handle:null,displayName:null};render(<Somi {...props}/>);
  fireEvent.click(await screen.findByRole('button',{name:'코네 로그인'}));
  expect(requests('somiLogin')).toHaveLength(1);expect(requests('somiSearch')).toHaveLength(0);expect(requests('somiOpen')).toHaveLength(0);
});

it('keeps the old list until the newest search completes and ignores an older reply',async()=>{
  render(<Somi {...props}/>);await screen.findByText(post.title);openScreenSearch();
  // The shared search opens Somi's immediate local field.
  await screen.findByRole('textbox',{name:'제목·작가 검색'});
  const pending=new Map<string,(v:unknown)=>void>();mocks.native.mockImplementation((op:string,p:Record<string,unknown>)=>op==='somiSearch'?new Promise(resolve=>pending.set(String(p.query),resolve)):Promise.resolve(status));
  const field=screen.getByRole('textbox',{name:'제목·작가 검색'});fireEvent.change(field,{target:{value:'먼저'}});fireEvent.change(field,{target:{value:'나중'}});
  expect(screen.getAllByText(post.title).length).toBeGreaterThan(0);
  await act(async()=>pending.get('나중')?.({items:[{...post,title:'마지막 결과'}],total:1}));await screen.findByText('마지막 결과');
  await act(async()=>pending.get('먼저')?.({items:[{...post,title:'뒤늦은 결과'}],total:1}));expect(screen.queryByText('뒤늦은 결과')).toBeNull();
});

it('ignores a bookmark reply after returning to the mounted board before it is ready',async()=>{
  const view=render(<Somi {...props}/>);
  const board=await screen.findByRole('button',{name:new RegExp(post.title)});
  const base=mocks.native.getMockImplementation()!;let finish!:(value:unknown)=>void;
  mocks.native.mockImplementation((op:string,p:Record<string,unknown>)=>op==='somiSearch'?new Promise(resolve=>{finish=resolve;}):base(op,p));
  view.rerender(<Somi {...props} bookmarked/>);
  await waitFor(()=>expect(requests('somiSearch').at(-1)?.[1]).toMatchObject({bookmarked:true,sort:'added'}));
  expect(board.disabled).toBe(true);
  view.rerender(<Somi {...props}/>);
  expect(board.disabled).toBe(false);
  await act(async()=>finish({items:[{...post,title:'늦은 북마크'}],total:1}));
  expect(screen.getByRole('button',{name:new RegExp(post.title)})).toBe(board);
  expect(screen.queryByText('늦은 북마크')).toBeNull();
});

it('resumes the saved page and bookmarks in the reader without another article request',async()=>{
  vi.stubGlobal('innerWidth',800);vi.stubGlobal('innerHeight',1280);const base=mocks.native.getMockImplementation()!;
  mocks.native.mockImplementation((op:string,p:Record<string,unknown>)=>{
    if(op==='somiOpen')return Promise.resolve({title:post.title,writer:'작가',initialPage:4,manifest:{provider:'somi',providerWorkId:post.id,publicationRevision:'1',manifestExpiresAt:null,pages:Array.from({length:10},(_,index)=>({index,url:'',name:null,width:600,height:900,expiresAt:null}))}});
    if(op==='somiImage')return Promise.resolve({url:`https://app.lakomics.local/media-cache/somi-${p.index}`});
    return base(op,p);
  });
  render(<Somi {...props} bookmarked/>);fireEvent.click(await screen.findByRole('button',{name:new RegExp(post.title)}));
  const reader=await screen.findByRole('dialog',{name:'만화 읽기'});await within(reader).findByRole('img',{name:'4페이지'});
  expect(requests('somiOpen')).toHaveLength(1);expect(requests('somiPage')).toHaveLength(0);
  fireEvent.click(within(reader).getByRole('button',{name:'북마크'}));
  await waitFor(()=>expect(requests('somiBookmark')).toHaveLength(1));expect(requests('somiOpen')).toHaveLength(1);
  fireEvent.click(within(reader).getByRole('button',{name:'다음 페이지'}));
  await waitFor(()=>expect(requests('somiPage').at(-1)?.[1]).toMatchObject({id:post.id,page:5}));
});

it('removes gone posts from the board in place and marks gone bookmarks without filling covers',async()=>{
  const other:SomiPost={...post,id:'aaaaaaaaaaaaaaaaaaaaac',title:'남은 책'};
  const base=mocks.native.getMockImplementation()!;
  mocks.native.mockImplementation((op:string,p:Record<string,unknown>)=>{
    if(op==='somiSearch')return Promise.resolve(p.bookmarked?{items:[{...post,bookmarked:true,gone:true,coverKey:'ab'.repeat(32)}],total:1}:{items:[post,other],total:2});
    if(op==='somiOpen')return Promise.reject(new Error('SOMI_POST_GONE'));
    return base(op,p);
  });
  const view=render(<Somi {...props}/>);
  fireEvent.click(await screen.findByRole('button',{name:new RegExp(post.title)}));
  await waitFor(()=>expect(screen.queryByText(post.title)).toBeNull());
  expect(screen.getByText(other.title)).toBeTruthy();

  view.rerender(<Somi {...props} bookmarked/>);
  await screen.findByText('삭제됨');
  expect(screen.getByText('× '+post.title)).toBeTruthy();
  expect(requests('somiImage')).toHaveLength(0);
  expect(requests('somiFillCovers')).toHaveLength(0);
});
