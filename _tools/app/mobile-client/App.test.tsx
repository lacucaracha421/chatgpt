import {openScreenSearch} from './screenSearchTest';
import type {ReactNode} from 'react';
import {act, cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {Asset} from './types';
import type {SparseGallerySource} from './assetToc';
import type {HomeProps} from './Home';
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native,errorText:()=> 'connection failed',
  ApiError:class ApiError extends Error{status:number|null;details:unknown;constructor(message:string,status:number|null,details:unknown){super(message);this.status=status;this.details=details;}}}));
vi.mock('./media',()=>({clearMediaCache:vi.fn(),loadThumbnail:vi.fn(async(a)=>a),prepareAssets:()=>new Promise(()=>{})}));
vi.mock('./Home',()=>({Home:({items,onRecent,onArtists}:HomeProps)=><div><button onClick={onRecent}>전체 보기</button><button onClick={onArtists}>작가 전체</button>{items.slice(0,12).map(a=><span key={a.id}>{`tile-${a.id}`}</span>)}</div>}));
vi.mock('./Gallery',()=>({Gallery:({intro,items,onOpen,onNearEnd,restoreScroll,onScroll,sparse,onSelectAsset}:{onSelectAsset?(id:string):void;sparse?:SparseGallerySource;intro?:ReactNode;items:Asset[];onOpen(i:number):void;onNearEnd():void;restoreScroll?:number;onScroll?(top:number):void})=><div aria-label="자산 목록" data-restore-scroll={restoreScroll} data-toc-total={sparse?.toc.totalCount} onScroll={()=>{onNearEnd();onScroll?.(420);}}>{intro}{items.map((a,i)=><button key={a.id} onContextMenu={event=>{event.preventDefault();onSelectAsset?.(a.id);}} onClick={()=>onOpen(i)}>{`tile-${a.id}`}</button>)}{sparse&&<button onClick={()=>void sparse.load(2,2,new AbortController().signal)}>seek bucket</button>}</div>}));
vi.mock('./Viewer',()=>({Viewer:({items,index,onIndex,onClose,totalCount}:{items:Asset[];index:number;totalCount?:number;onIndex(i:number):void;onClose():void})=><div data-testid="viewer" data-total={totalCount}><span>{`viewer-${items[index].id}`}</span><button onClick={()=>onIndex(1)}>viewer next</button><button onClick={onClose}>viewer close</button></div>}));
import {App} from './App';
/** The folder list is requested with the subtree counts and list version the tablet asks for. */
const CLASSIFICATIONS='/v1/library/classifications?subtree_counts=1';
import {viewerEditEvent} from './listGeneration';
import {ApiError} from './transport';
import {outboxConnection,setOutboxConnection} from './outboxConnection';
const a=[{id:'a1',kind:'image'},{id:'a2',kind:'image'}],b=[{id:'b1',kind:'image'},{id:'b2',kind:'image'}];
async function openFolder(name:string){
  if(!screen.queryByRole('button',{name})){
    // From another tab Library first returns to its last place; reselecting it goes to the root.
    fireEvent.click(within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name:'에셋',exact:true}));
    await waitFor(()=>expect(within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name:'에셋',exact:true}).getAttribute('aria-current')).toBe('page'));
    if(!screen.queryByRole('heading',{name:'에셋'}))fireEvent.click(within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name:'에셋',exact:true}));
    await screen.findByRole('heading',{name:'에셋'});
  }
  fireEvent.click(await screen.findByRole('button',{name}));
}
beforeEach(()=>{
  vi.stubGlobal('ResizeObserver',class{observe(){}disconnect(){}});
  localStorage.clear(); mocks.api.mockReset(); mocks.native.mockReset();
  mocks.native.mockResolvedValue({configured:true,endpoint:'https://example.invalid'});
  mocks.api.mockImplementation(async(path:string)=>{
    if(path==='/v1/library/list-generation')return {generation:'a'.repeat(64)};
    if(path.includes('classifications'))return{items:[{id:'b',name:'분류 B',asset_count:2,parent_id:null}]};
    if(path.includes('revisit'))return{bundles:[]}; if(path.includes('captures'))return{captures:[]};
    return{items:path.includes('classification_id=b')?b:a,has_more:false,next_cursor:null};
  });
});
afterEach(()=>{cleanup();vi.unstubAllGlobals();delete window.LakomicsNative;delete (HTMLElement.prototype as unknown as {animate?:unknown}).animate;});
it('drops startup reads when the authoritative status changes the connection',async()=>{
  window.LakomicsNative={localStatus:()=>JSON.stringify({configured:true,endpoint:'https://old.example'}),request:vi.fn(),cancel:vi.fn()};
  let confirm!:(value:unknown)=>void;
  mocks.native.mockImplementation(op=>op==='status'?new Promise(resolve=>{confirm=resolve;}):Promise.resolve({}));
  const reads:{path:string;signal:AbortSignal}[]=[];
  mocks.api.mockImplementation((path:string,signal:AbortSignal)=>{reads.push({path,signal});return new Promise(()=>{});});
  render(<App/>);
  const old=reads.filter(read=>['/v1/library/list-generation',CLASSIFICATIONS,'/v1/library/characters','/v1/captures/pending?limit=40'].includes(read.path));
  expect(old).toHaveLength(4);
  await act(async()=>confirm({configured:true,endpoint:'https://new.example'}));
  expect(old.every(read=>read.signal.aborted)).toBe(true);
  for(const read of old)expect(reads.filter(next=>next.path===read.path&&!next.signal.aborted)).toHaveLength(1);
});
it('drops old index reads on an explicit reconfiguration even when the endpoint stays the same',async()=>{
  const status={configured:true,endpoint:'https://example.invalid'};
  window.LakomicsNative={localStatus:()=>JSON.stringify(status),request:vi.fn(),cancel:vi.fn()};
  const reads:{path:string;signal:AbortSignal}[]=[];
  mocks.api.mockImplementation((path:string,signal:AbortSignal)=>{reads.push({path,signal});return new Promise(()=>{});});
  render(<App/>);await act(async()=>{});
  const paths=['/v1/library/list-generation',CLASSIFICATIONS,'/v1/library/characters'];
  const old=reads.filter(read=>paths.includes(read.path));expect(old).toHaveLength(3);
  fireEvent.click(screen.getByRole('button',{name:'더보기'}));
  fireEvent.click(screen.getByRole('button',{name:'설정',exact:true}));
  fireEvent.click(screen.getByRole('button',{name:'연결 변경'}));
  await act(async()=>fireEvent.submit(screen.getByRole('button',{name:'연결 확인하고 저장'}).closest('form')!));
  await act(async()=>fireEvent.click(within(screen.getByRole('dialog')).getByRole('button',{name:'연결 변경'})));
  expect(mocks.native.mock.calls.some(([op])=>op==='configure')).toBe(true);
  expect(old.every(read=>read.signal.aborted)).toBe(true);
  for(const path of paths)expect(reads.filter(read=>read.path===path&&!read.signal.aborted)).toHaveLength(1);
});
describe('asset TOC list wiring',()=>{
  const G='a'.repeat(64),G2='b'.repeat(64);
  it('does not bless an optimistic legacy page with a generation observed only after it was read',async()=>{
    const original=mocks.api.getMockImplementation()!;let generation=G,opening=false,pageReads=0;
    mocks.api.mockImplementation((path:string)=>{
      if(path==='/v1/library/list-generation')return Promise.resolve({generation});
      const url=new URL(path,'https://test');
      if(url.pathname==='/v1/library/assets'&&url.searchParams.has('toc')){opening=true;return Promise.reject(new ApiError('old server',400,null));}
      if(url.pathname==='/v1/library/assets'&&opening){
        pageReads++;generation=G2;
        return Promise.resolve({items:pageReads===1?a:b,has_more:false,next_cursor:null});
      }
      return original(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));
    await screen.findByText('tile-b1');expect(screen.queryByText('tile-a1')).toBeNull();expect(pageReads).toBe(2);
  });
});
it('renders Home from a saved native connection while the async status read is pending', async()=>{
  let resolveStatus!: (value: unknown) => void;
  window.LakomicsNative={localStatus:()=>JSON.stringify({configured:true,endpoint:'https://example.invalid'}),request:vi.fn(),cancel:vi.fn()};
  mocks.native.mockImplementation((op:string)=>op==='status' ? new Promise(resolve=>{resolveStatus=resolve;}) : Promise.resolve({configured:true,endpoint:'https://example.invalid'}));
  render(<App/>);
  expect(screen.getByRole('button',{name:'전체 보기'})).toBeTruthy();
  expect(screen.queryByText('어디서든,')).toBeNull();
  await act(async()=>{resolveStatus({configured:false,endpoint:''});});
  expect(await screen.findByRole('button',{name:'라이브러리 연결'})).toBeTruthy();
  expect(screen.queryByRole('button',{name:'전체 보기'})).toBeNull();
});
it('points the durable outboxes at the configured connection as soon as the status arrives',async()=>{
  setOutboxConnection(null);
  render(<App/>);
  await waitFor(()=>expect(outboxConnection()).toBe('https://example.invalid'));
});
it('opens the unified trash from More and returns to the unchanged Home on Back', async () => {
  const original=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation((path:string,...args:unknown[])=>path.startsWith('/v1/library/trash')?Promise.resolve({active:true,items:[],total_count:0,total_bytes:0,next_cursor:null,has_more:false}):original(path,...args));
  render(<App/>);await screen.findByRole('heading',{name:'에셋'});
  fireEvent.click(screen.getByRole('button',{name:'홈'}));await screen.findByRole('button',{name:'전체 보기'});
  const header=document.querySelector('.app-header')!;
  expect(within(header as HTMLElement).getByRole('button',{name:'더보기'})).toBeTruthy();
  expect(within(header as HTMLElement).getByRole('button',{name:'찾기'})).toBeTruthy();
  expect(within(header as HTMLElement).queryByRole('button',{name:/연결 및 설정|전송|비밀 보관함/})).toBeNull();
  const opener=screen.getByRole('button',{name:'더보기'});
  fireEvent.click(opener);
  fireEvent.click(screen.getByRole('button',{name:'휴지통'}));
  const layer=await screen.findByRole('dialog',{name:'휴지통'});
  await waitFor(()=>expect(layer.contains(document.activeElement)).toBe(true));
  expect(within(layer).getAllByRole('tab').map(tab=>tab.textContent)).toEqual(['에셋','컬렉션','메모']);
  act(()=>window.dispatchEvent(new Event('lakomics-back')));
  await waitFor(()=>expect(screen.queryByRole('dialog',{name:'휴지통'})).toBeNull());
  await waitFor(()=>expect(document.activeElement).toBe(opener));
  expect(screen.getByRole('button',{name:'전체 보기'})).toBeTruthy();
  expect(screen.getByRole('button',{name:'홈'}).getAttribute('aria-current')).toBe('page');
});

it('opens character browsing inside Library and uses Android back for its parent',async()=>{
  const original=mocks.api.getMockImplementation()!;
  const revision='a'.repeat(64);
  mocks.api.mockImplementation((path:string)=>{
    if(path==='/v1/library/characters')return Promise.resolve({version:1,authority:'pc',authorityEpoch:0,capabilities:{read:true,write:false},ready:true,revision,nodes:[{id:'series:s',sourceId:'s',seriesId:'s',kind:'series',parentId:null,name:'Series',description:'',thumbnailAssetId:null,manualOnly:false,excluded:false},{id:'group:g',sourceId:'g',seriesId:'s',kind:'group',parentId:'series:s',name:'Group',description:'',thumbnailAssetId:null,manualOnly:false,excluded:false}],scopes:[{nodeId:'series:s',filter:'all',totalCount:2,sourceCount:2},{nodeId:'group:g',filter:'all',totalCount:2,sourceCount:2}]});
    if(path.startsWith('/v1/library/characters/assets'))return Promise.resolve({revision,items:b,totalCount:2,sourceCount:2,has_more:false,next_cursor:null});
    return original(path);
  });
  render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
  await openFolder('Series, 2개');
  await screen.findByText('tile-b1');
  // A directly opened folder is a top-level entry, so Back returns to Library instead
  // of consuming the press for a bare Series overview. All is the Library default, so the
  // restore target is the canonical All heading rather than the removed Recent tab.
  act(()=>window.dispatchEvent(new Event('lakomics-back')));
  await screen.findByRole('heading',{name:'에셋'});
  expect(screen.queryByRole('region',{name:'시리즈·캐릭터'})).toBeNull();
});

it('keeps the original context when another character folder is selected before leaving',async()=>{
  const original=mocks.api.getMockImplementation()!;
  const revision='a'.repeat(64);
  mocks.api.mockImplementation((path:string)=>{
    if(path==='/v1/library/characters')return Promise.resolve({version:1,authority:'pc',authorityEpoch:0,capabilities:{read:true,write:false},ready:true,revision,nodes:[{id:'series:s',sourceId:'s',seriesId:'s',kind:'series',parentId:null,name:'Series',description:'',thumbnailAssetId:null,manualOnly:false,excluded:false},{id:'series:t',sourceId:'t',seriesId:'t',kind:'series',parentId:null,name:'Other series',description:'',thumbnailAssetId:null,manualOnly:false,excluded:false}],scopes:[{nodeId:'series:s',filter:'all',totalCount:2,sourceCount:2},{nodeId:'series:t',filter:'all',totalCount:2,sourceCount:2}]});
    if(path.startsWith('/v1/library/characters/assets'))return Promise.resolve({revision,items:b,totalCount:2,sourceCount:2,has_more:false,next_cursor:null});
    return original(path);
  });
  render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
  await openFolder('Series, 2개');
  await screen.findByText('tile-b1');
  // Selecting another folder inside the boundary must not stack a synthetic character parent.
  await openFolder('Other series, 2개');
  await screen.findByRole('heading',{name:'Other series'});
  act(()=>window.dispatchEvent(new Event('lakomics-back')));
  await screen.findByRole('heading',{name:'에셋'});
  expect(screen.queryByRole('heading',{name:'Series'})).toBeNull();
});

describe('committed view and browsing',()=>{
  it('rejects a late appended page after changing classification',async()=>{
    const original=mocks.api.getMockImplementation()!; let resolveMore!:(value:unknown)=>void;
    mocks.api.mockImplementation((path:string)=>{
      if(path.includes('cursor=next')) return new Promise(resolve=>{resolveMore=resolve;});
      if(path.startsWith('/v1/library/assets?') && !path.includes('classification_id')) return Promise.resolve({items:a,has_more:true,next_cursor:'next'});
      return original(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/})); await screen.findByText('tile-a1');
    await screen.findByLabelText('자산 목록');
    fireEvent.scroll(screen.getByLabelText('자산 목록'));
    await openFolder('분류 B, 2개'); await screen.findByText('tile-b1');
    await act(async()=>{resolveMore({items:[{id:'late',kind:'image'}],has_more:false,next_cursor:null});});
    expect(screen.queryByText('tile-late')).toBeNull(); expect(screen.getByText('tile-b1')).toBeTruthy();
  });
  it('retains loaded items on append failure and deduplicates the retry',async()=>{
    const original=mocks.api.getMockImplementation()!; let fail=true;
    mocks.api.mockImplementation((path:string)=>{
      if(path.includes('cursor=next')) return fail ? Promise.reject(new Error('offline')) : Promise.resolve({items:[a[1],...b],has_more:false,next_cursor:null});
      if(path.startsWith('/v1/library/assets?')) return Promise.resolve({items:a,has_more:true,next_cursor:'next'});
      return original(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/})); await screen.findByText('tile-a1');
    await screen.findByLabelText('자산 목록');
    fireEvent.scroll(screen.getByLabelText('자산 목록')); await screen.findByText('connection failed');
    expect(screen.getByText('tile-a1')).toBeTruthy(); fail=false;
    fireEvent.click(screen.getByRole('button',{name:'다시 시도'})); await screen.findByText('tile-b1');
    expect(screen.getAllByText('tile-a2')).toHaveLength(1);
  });
  it.each(['홈','에셋'])('refreshes retained %s on area return when generation checks are unavailable',async(tab)=>{
    const original=mocks.api.getMockImplementation()!; let changed=false;
    mocks.api.mockImplementation((path:string)=>{
      if(path==='/v1/library/list-generation')return Promise.reject(new ApiError('missing',404,null));
      if(changed&&path.startsWith('/v1/library/assets?'))return Promise.resolve({items:[{id:'updated',kind:'image'}],has_more:false,next_cursor:null});
      return original(path);
    });
    render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/})); await screen.findByText('tile-a1');
    if(tab==='홈'){
      fireEvent.click(screen.getByRole('button',{name:'홈',exact:true}));await screen.findByRole('button',{name:'전체 보기'});
    }else{
      await openFolder('분류 B, 2개');await screen.findByText('tile-b1');
      fireEvent.scroll(screen.getByLabelText('자산 목록'));
    }
    fireEvent.click(screen.getByRole('button',{name:'컬렉션',exact:true}));changed=true;
    fireEvent.click(screen.getByRole('button',{name:tab,exact:true}));
    await screen.findByText('tile-updated');
    expect(screen.queryByText('tile-a1')).toBeNull();expect(screen.queryByText('tile-b1')).toBeNull();
    if(tab==='에셋'){
      expect(screen.getByRole('heading',{name:'분류 B'})).toBeTruthy();
      await waitFor(()=>expect(screen.getAllByLabelText('자산 목록').find(element=>!element.closest('[style="display: none;"]'))?.getAttribute('data-restore-scroll')).toBe('420'));
    }
  });
});

it.each([false,true])('swaps bottom tabs atomically after readiness and retains visited screens (reduced=%s)',async(reduced)=>{
  vi.stubGlobal('matchMedia',()=>({matches:reduced,addEventListener:vi.fn(),removeEventListener:vi.fn()}));
  const api=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation((path:string)=>path.startsWith('/v1/collections?')?Promise.resolve({ready:true,revision:'m1',items:[],nextCursor:null}):path.startsWith('/v1/mobile-catalog')?Promise.resolve({ready:true,publicationRevision:'p1',items:[],totalCount:0,countStatus:'ready',context:'c',nextCursor:null}):api(path));
  let releaseNotes!:()=>void;
  const notes=new Promise(resolve=>{releaseNotes=()=>resolve({unlocked:true,notes:[]});});
  mocks.native.mockImplementation(async(op:string)=>op.startsWith('notes')?notes:{configured:true,endpoint:'https://example.invalid'});
  let observer:MutationObserver|undefined;
  const animate=vi.fn(function(this:HTMLElement,_frames:Keyframe[],_options:KeyframeAnimationOptions){return {cancel(){}};});
  const descriptor=Object.getOwnPropertyDescriptor(HTMLElement.prototype,'animate');
  Object.defineProperty(HTMLElement.prototype,'animate',{configurable:true,value:animate});
  try {
    render(<App/>);
    await screen.findByRole('heading',{name:'에셋'});
    const body=document.querySelector('.app-body')!;
    await waitFor(()=>expect(body.querySelector('.motion-stage')?.getAttribute('data-motion-shown')).toBe('library'));
    const stage=body.querySelector<HTMLElement>('.motion-stage')!;
    const visibleViews=()=>[...stage.children].filter((view)=>{
      const style=(view as HTMLElement).style;
      return style.display!=='none'&&style.visibility!=='hidden'&&style.opacity!=='0';
    }).map(view=>view.getAttribute('data-motion-view'));
    const visibilitySnapshots:ReturnType<typeof visibleViews>[]=[];
    observer=new MutationObserver(()=>visibilitySnapshots.push(visibleViews()));
    observer.observe(stage,{subtree:true,attributes:true,childList:true});
    const retained=new Map<string,Element>();
    const tabs=[['홈','home','[data-motion-view=home] .library-main'],['에셋','library','.library-root'],['컬렉션','collections','.mobile-collections'],['카탈로그','catalog','.mobile-catalog'],['메모','notes','.mobile-notes']] as const;
    for(const [label,key,selector] of [...tabs,...tabs]){
      animate.mockClear();
      await act(async()=>{fireEvent.click(within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name:label,exact:true}));});
      expect(body.getAttribute('data-active-tab')).toBe(key);
      const shown=body.querySelector(selector)!;
      expect(shown).toBeTruthy();
      if(key==='notes'&&!retained.has(key)){
        expect(stage.getAttribute('data-motion-shown')).toBe('catalog');
        expect(visibleViews()).toEqual(['catalog']);
        expect(stage.querySelector('[data-motion-view=catalog]')?.hasAttribute('inert')).toBe(true);
        expect(stage.querySelector('[data-motion-view=notes]')?.getAttribute('aria-hidden')).toBe('true');
        await act(async()=>releaseNotes());
      }
      await waitFor(()=>expect(body.querySelector(`[data-motion-view=${key}]`)?.getAttribute('aria-hidden')).toBeNull());
      // Tablet bottom tabs swap instantly once ready (user 2026-10-04): no stage cross-fade.
      expect((animate.mock.contexts as HTMLElement[]).filter(element=>element.classList.contains('motion-stage__view'))).toHaveLength(0);
      await waitFor(()=>expect(body.querySelector('.motion-stage')?.getAttribute('data-motion-shown')).toBe(key));
      // Instant swap: the outgoing view is gone in the same commit that shows the incoming one.
      expect(visibleViews()).toEqual([key]);
      if(key!=='home'){
        if(retained.has(key))expect(shown).toBe(retained.get(key));
        else retained.set(key,shown);
      }
    }
    observer.disconnect();
    expect(visibilitySnapshots.length).toBeGreaterThan(0);
    expect(visibilitySnapshots.every(views=>views.length===1)).toBe(true);
  } finally {
    observer?.disconnect();
    if(descriptor)Object.defineProperty(HTMLElement.prototype,'animate',descriptor);
    else delete (HTMLElement.prototype as unknown as {animate?:unknown}).animate;
  }
});
it('walks root, parent, child, Back, Back, root, finish and supports breadcrumb jumps',async()=>{
  const original=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation((path:string)=>path.includes('classifications')?Promise.resolve({items:[{id:'p',name:'Parent',asset_count:2,parent_id:null},{id:'b',name:'Child',asset_count:2,parent_id:'p'},{id:'g',name:'Grandchild',asset_count:2,parent_id:'b'}]}):original(path));
  render(<App/>);await screen.findByRole('heading',{name:'에셋'});
  fireEvent.click(await screen.findByRole('button',{name:'Parent, 2개'}));await screen.findByRole('heading',{name:'Parent'});
  fireEvent.scroll(screen.getByLabelText('자산 목록'));
  fireEvent.click(screen.getByRole('button',{name:'Child, 2장'}));await screen.findByRole('heading',{name:'Child'});
  act(()=>window.dispatchEvent(new Event('lakomics-back')));await screen.findByRole('heading',{name:'Parent'});
  await waitFor(()=>expect(screen.getAllByLabelText('자산 목록').find(element=>!element.closest('[style="display: none;"]'))?.getAttribute('data-restore-scroll')).toBe('420'));
  act(()=>window.dispatchEvent(new Event('lakomics-back')));await screen.findByRole('heading',{name:'에셋'});
  act(()=>window.dispatchEvent(new Event('lakomics-back')));await waitFor(()=>expect(mocks.native).toHaveBeenCalledWith('finish'));
  fireEvent.click(screen.getByRole('button',{name:'Parent, 2개'}));await screen.findByRole('heading',{name:'Parent'});
  fireEvent.click(screen.getByRole('button',{name:'Child, 2장'}));await screen.findByRole('heading',{name:'Child'});
  fireEvent.click(screen.getByRole('button',{name:'Grandchild, 2장'}));await screen.findByRole('heading',{name:'Grandchild'});
  fireEvent.click(within(screen.getByRole('navigation',{name:'현재 위치'})).getByRole('button',{name:'Parent'}));await screen.findByRole('heading',{name:'Parent'});
  fireEvent.click(within(screen.getByRole('navigation',{name:'현재 위치'})).getByRole('button',{name:'에셋',exact:true}));await screen.findByRole('heading',{name:'에셋'});
});

describe('server list generation',()=>{
  function fixture(){
    let revision=0;let items=a;
    const original=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation(async(path:string)=>{
      if(path==='/v1/library/list-generation')return {generation:revision.toString(16).padStart(64,'0')};
      if(path.startsWith('/v1/library/assets'))return {items,has_more:false,next_cursor:null};
      return original(path);
    });
    return {change(next:typeof a){revision++;items=next;},generation(){return revision.toString(16).padStart(64,'0');}};
  }
  it.each(['mobile assignment','remote assignment','remote trash','remote tombstone'])('%s removes an Asset from cached A on foreground',async()=>{
    const server=fixture();render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    await screen.findByLabelText('자산 목록');
    server.change([]);act(()=>window.dispatchEvent(new CustomEvent('lakomics-list-generation',{detail:{generation:server.generation()}})));
    await waitFor(()=>expect(screen.queryByText('tile-a1')).toBeNull());
    fireEvent.click(screen.getByRole('button',{name:'홈',exact:true}));
    await waitFor(()=>expect(screen.queryByText('tile-a1')).toBeNull());
  });
  it('keeps the viewer open after a like or classification made from it, but closes it for other moves',async()=>{
    const server=fixture();render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));
    fireEvent.click(await screen.findByText('tile-a1'));await screen.findByText('viewer-a1');
    server.change(a);act(()=>window.dispatchEvent(viewerEditEvent()));
    await waitFor(()=>expect(mocks.api.mock.calls.filter(([path])=>path==='/v1/library/list-generation').length).toBeGreaterThan(0));
    await act(async()=>{await new Promise(resolve=>setTimeout(resolve,50));});
    expect(screen.getByText('viewer-a1')).toBeTruthy();
    vi.spyOn(Date,'now').mockReturnValue(Date.now()+60_000);
    server.change(a);act(()=>window.dispatchEvent(new CustomEvent('lakomics-list-generation',{detail:{generation:server.generation()}})));
    await waitFor(()=>expect(screen.queryByText('viewer-a1')).toBeNull());
    vi.restoreAllMocks();
  });
  it('remote restore returns the same ID and new canonical Assets appear without restart',async()=>{
    const server=fixture();render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    server.change([]);act(()=>window.dispatchEvent(new CustomEvent('lakomics-list-generation',{detail:{generation:server.generation()}})));
    await waitFor(()=>expect(screen.queryByText('tile-a1')).toBeNull());
    server.change(a);act(()=>window.dispatchEvent(new CustomEvent('lakomics-list-generation',{detail:{generation:server.generation()}})));
    await screen.findByText('tile-a1');
    server.change([...a,...b]);act(()=>window.dispatchEvent(new CustomEvent('lakomics-list-generation',{detail:{generation:server.generation()}})));
    await screen.findByText('tile-b1');
  });
});
it('closes an open search on Back before leaving the Library root',async()=>{
  render(<App/>);
  await screen.findByRole('button',{name:/^분류 B, /});
  openScreenSearch();
  fireEvent.change(screen.getByRole('searchbox',{name:'에셋 찾기'}),{target:{value:'분류'}});
  mocks.native.mockClear();
  act(()=>window.dispatchEvent(new Event('lakomics-back')));
  expect(screen.queryByRole('searchbox',{name:'에셋 찾기'})).toBeNull();
  expect(mocks.native.mock.calls.some(([op])=>op==='finish')).toBe(false);
});
describe('pages that carry their own list generation',()=>{
  const G=(n:number)=>n.toString(16).padStart(64,'0');
  // `carries` switches between a server that puts `listGeneration` on each page and one
  // that predates the field (the endpoint alone is available there).
  function fixture(carries:boolean){
    let revision=0;
    const original=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation(async(path:string)=>{
      if(path==='/v1/library/list-generation')return {generation:G(revision),filterVersion:1};
      if(path.startsWith('/v1/library/assets')){
        const page=path.includes('cursor=c1')?{items:b,has_more:false,next_cursor:null}
          :{items:path.includes('classification_id=b')?b:a,has_more:!path.includes('classification_id=b'),next_cursor:path.includes('classification_id=b')?null:'c1'};
        return carries?{...page,listGeneration:G(revision)}:page;
      }
      return original(path);
    });
    return {bump(){revision++;}};
  }
  const pageReads=()=>mocks.api.mock.calls.filter(([path])=>String(path).startsWith('/v1/library/assets?')&&!String(path).includes('toc=1')).length;
  const generationReads=()=>mocks.api.mock.calls.filter(([path])=>path==='/v1/library/list-generation').length;
  async function settle(){await act(async()=>{await new Promise(resolve=>setTimeout(resolve,0));});}

  it('reloads instead of splicing a continuation read under another generation',async()=>{
    fixture(true);const served=mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation(async(path:string)=>{
      const reply=await served(path);
      return path.includes('cursor=c1')?{...reply,listGeneration:G(9)}:reply;
    });
    render(<App/>);
    fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    await openFolder('분류 B, 2개');await screen.findByText('tile-b1');
    fireEvent.click(screen.getByRole('button',{name:'홈',exact:true}));await screen.findByRole('button',{name:'전체 보기'});
    fireEvent.click(screen.getByRole('button',{name:'전체 보기'}));await screen.findByText('tile-a1');await settle();
    const firstPages=()=>mocks.api.mock.calls.filter(([path])=>path==='/v1/library/assets?limit=40').length;
    const before=firstPages();
    fireEvent.scroll(screen.getAllByLabelText('자산 목록').find(element=>!element.closest('[style="display: none;"]'))!);
    await waitFor(()=>expect(firstPages()).toBe(before+1));await settle();
    expect(screen.queryByText('tile-b1')).toBeNull();
  });
  it('keeps the bracketed generation reads against a server whose pages lack the field',async()=>{
    fixture(false);render(<App/>);
    fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));await screen.findByText('tile-a1');
    fireEvent.click(within(screen.getByRole('navigation',{name:'주요 탐색'})).getByRole('button',{name:'에셋',exact:true}));await screen.findByRole('heading',{name:'에셋'});await settle();
    const [pages,generations]=[pageReads(),generationReads()];
    fireEvent.click(await screen.findByRole('button',{name:'분류 B, 2개'}));await screen.findByText('tile-b1');await settle();
    expect(pageReads()-pages).toBe(1);
    expect(generationReads()-generations).toBe(2);
  });
});

describe('combined asset search chips',()=>{
 const revision='c'.repeat(64);
 const artist={id:'artist:one',label:'검색 작가',keys:['one'],assetCount:2,recentCount:0,pinned:false,hidden:false,main:true,coverAssetIds:[]};
 beforeEach(()=>{
  vi.stubGlobal('matchMedia',()=>({matches:false,addEventListener(){},removeEventListener(){}}));
  mocks.native.mockImplementation(async(op:string)=>op==='albumTree'?{adopted:true,libraryId:'library',epoch:3,code:'',albums:[{id:'album',name:'검색 앨범',parentId:null,iconKey:null,colorKey:null,assetCount:2}]}:{configured:true,endpoint:'https://example.invalid'});
  const original=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation(async(path:string)=>{
   const url=new URL(path,'https://test');
   if(url.pathname==='/v1/library/search/suggestions')return{items:[{kind:'tag',id:'long_hair',label:'긴 머리',count:2},{kind:'tag',id:'glasses',label:'안경',count:1}]};
   if(path==='/v1/library/artists')return{artists:[artist]};
   if(path==='/v1/library/characters')return{version:1,authority:'pc',authorityEpoch:0,capabilities:{read:true,write:false},ready:true,revision,nodes:[{id:'character:c',sourceId:'c',seriesId:'s',kind:'character',parentId:null,name:'검색 캐릭터',description:'',thumbnailAssetId:null,manualOnly:false,excluded:false}],scopes:[{nodeId:'character:c',filter:'all',totalCount:2,sourceCount:2}]};
   if(url.pathname==='/v1/library/characters/assets')return{revision,items:b,totalCount:2,sourceCount:2,has_more:false,next_cursor:null};
   if(url.pathname==='/v1/library/assets'||url.pathname==='/v1/albums/assets'){
    if(url.searchParams.has('toc'))return{tocVersion:1,listGeneration:revision,totalCount:2,sort:'newest',buckets:[{key:'2026-10',startIndex:0,count:2,startCursor:null}]};
    return{items:b,has_more:false,next_cursor:null,hasMore:false,nextCursor:null,listGeneration:revision};
   }
   return original(path);
  });
 });
 async function choose(query:string,name:RegExp){
  if(!screen.queryByRole('searchbox')){await screen.findByRole('button',{name:'찾기'});openScreenSearch();}
  fireEvent.change(screen.getByRole('searchbox'),{target:{value:query}});
  fireEvent.click(await screen.findByRole('button',{name}));
 }
 it('drops a stale folder id while retaining an already selected artist',async()=>{
  const original=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation((path:string)=>new URL(path,'https://test').searchParams.getAll('classification_id').includes('b')?Promise.reject(new ApiError('invalid folder',422,null)):original(path));
  render(<App/>);await screen.findByRole('heading',{name:'에셋'});
  await choose('검색 작가',/^검색 작가/);await screen.findByRole('button',{name:'검색 작가 범위 빼기'});
  await choose('분류 B',/^분류 B/);await screen.findByText('사용할 수 없는 검색 조건을 지웠습니다.');
  await waitFor(()=>expect(screen.queryByRole('button',{name:'분류 B 범위 빼기'})).toBeNull());
  expect(screen.getByRole('button',{name:'검색 작가 범위 빼기'})).toBeTruthy();expect(screen.getByText('tile-b1')).toBeTruthy();expect(screen.queryByRole('alert')).toBeNull();
 });
 it('keeps the previous gallery and committed chips during a delayed replacement, then swaps without fading the list',async()=>{
  const fades:Keyframe[][]=[];
  Object.defineProperty(HTMLElement.prototype,'animate',{configurable:true,writable:true,value:function(this:HTMLElement,frames:Keyframe[]){if(this.getAttribute('aria-label')==='자산 목록')fades.push(frames);return {cancel(){},onfinish:null};}});
  render(<App/>);await screen.findByRole('heading',{name:'에셋'});
  await choose('분류 B',/^분류 B/);await screen.findByText('tile-b1');
  const fadeCount=fades.length;
  const original=mocks.api.getMockImplementation()!;let finish!:(reply:unknown)=>void;
  mocks.api.mockImplementation((path:string)=>new URL(path,'https://test').searchParams.has('tag')&&!path.includes('toc=1')?new Promise(resolve=>{finish=resolve;}):original(path));
  await choose('긴',/^긴 머리/);
  await waitFor(()=>expect(finish).toBeDefined());expect(screen.getByText('tile-b1')).toBeTruthy();expect(screen.queryByRole('button',{name:'긴 머리 범위 빼기'})).toBeNull();
  await act(async()=>finish({items:b,has_more:false,next_cursor:null,listGeneration:revision}));
  await screen.findByRole('button',{name:'긴 머리 범위 빼기'});expect(screen.getByText('tile-b1')).toBeTruthy();
  expect(fades).toHaveLength(fadeCount);
  fireEvent.click(screen.getByRole('button',{name:'모두 지우기'}));await waitFor(()=>expect(screen.queryByRole('button',{name:'긴 머리 범위 빼기'})).toBeNull());expect(fades).toHaveLength(fadeCount);
 });
});

it('trashes the selected assets and offers a batch undo in the tablet gallery',async()=>{
 mocks.native.mockImplementation(async(op:string,body:{assetId:string;command:string})=>{
   if(op==='assetLifecycleState')return {available:true,items:[]};
   if(op==='assetLifecycleSet')return {available:true,items:[{assetId:body.assetId,command:body.command,state:'pending'}]};
   return {configured:true,endpoint:'https://example.invalid'};
 });
 render(<App/>);fireEvent.click(await screen.findByRole('button',{name:/모든 에셋/}));
 fireEvent.contextMenu(await screen.findByText('tile-a1'));fireEvent.contextMenu(screen.getByText('tile-a2'));
 fireEvent.click(await screen.findByRole('button',{name:'휴지통으로',exact:true}));
 const undo=await screen.findByRole('button',{name:'되돌리기'});
 expect(screen.queryByText('tile-a1')).toBeNull();expect(screen.queryByText('tile-a2')).toBeNull();
 fireEvent.click(undo);await screen.findByText('tile-a1');expect(screen.getByText('tile-a2')).toBeTruthy();
 expect(mocks.native.mock.calls.filter(([op,payload])=>op==='assetLifecycleSet'&&payload.command==='restore')).toHaveLength(2);
});

it('keeps queued album removals hidden across refresh and opens the correct remaining asset',async()=>{
 const original=mocks.api.getMockImplementation()!;
 let blocked=false;
 mocks.native.mockImplementation(async(op:string,payload:Record<string,unknown>={})=>{
   if(op==='albumTree')return {adopted:true,libraryId:'a'.repeat(32),epoch:1,albums:[{id:'trip',name:'여행',parentId:null,iconKey:null,colorKey:null,assetCount:2}]};
   if(op==='albumMembershipSetMany')return {adopted:true,results:(payload.assetIds as string[]).map(assetId=>({assetId,ok:true,pending:true,blocked:false,conflictCode:null,message:''}))};
   if(op==='albumMembershipSet'||op==='albumMemberships')return {adopted:true,albums:[{id:'trip',desiredState:false,pending:!blocked,blocked}]};
   return {configured:true,endpoint:'https://example.invalid'};
 });
 mocks.api.mockImplementation(async(path:string,signal:AbortSignal)=>path.includes('/v1/albums/assets')?{items:a,hasMore:false,nextCursor:null,filterVersion:1}:original(path,signal));
 render(<App/>);fireEvent.click(await screen.findByRole('radio',{name:'앨범'}));fireEvent.click(await screen.findByRole('button',{name:'여행, 2개'}));
 fireEvent.contextMenu(await screen.findByText('tile-a1'));fireEvent.click(screen.getByRole('button',{name:'이 앨범에서 빼기'}));
 await waitFor(()=>expect(screen.queryByText('tile-a1')).toBeNull());expect(screen.getByText('tile-a2')).toBeTruthy();
 fireEvent.click(screen.getByText('tile-a2'));expect(await screen.findByText('viewer-a2')).toBeTruthy();fireEvent.click(screen.getByText('viewer close'));
 act(()=>window.dispatchEvent(viewerEditEvent()));
 await waitFor(()=>expect(mocks.api.mock.calls.filter(([path])=>String(path).includes('albumId=trip')).length).toBeGreaterThan(1));
 expect(screen.queryByText('tile-a1')).toBeNull();
 blocked=true;act(()=>window.dispatchEvent(new Event('lakomics-resume')));
 expect(await screen.findByText('tile-a1')).toBeTruthy();expect(await screen.findByText(/앨범에서 빼기 전송에 실패/)).toBeTruthy();
});
