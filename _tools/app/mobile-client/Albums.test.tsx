import type {ReactNode} from 'react';
import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,beforeEach,describe,expect,it,vi} from 'vitest';
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:mocks.native,errorText:String,ApiError:class extends Error{status=404;}}));
vi.mock('./media',()=>({clearMediaCache:vi.fn(),loadThumbnail:vi.fn(async(a)=>a)}));
vi.mock('./Gallery',()=>({Gallery:({intro,items,onNearEnd,onOpen,onScroll,restoreScroll,identity,onRefresh}:{intro?:ReactNode;items:{id:string}[];onNearEnd():void;onOpen(i:number):void;onScroll(n:number):void;restoreScroll:number;identity:string;onRefresh():void})=><div className="gallery-scroll" data-identity={identity} data-restore={restoreScroll} onScroll={()=>onScroll(420)}>{intro}{items.map((item,i)=><button key={item.id} onClick={()=>onOpen(i)}>{item.id}</button>)}<button onClick={onNearEnd}>near end</button><button onClick={onRefresh}>refresh</button></div>}));
vi.mock('./Viewer',()=>({Viewer:({items,onClose,onNearEnd}:{items:{id:string}[];onClose():void;onNearEnd():void})=><div data-testid="viewer">{items.map(item=><span key={item.id}>{`viewer:${item.id}`}</span>)}<button onClick={onClose}>viewer close</button><button onClick={onNearEnd}>viewer more</button></div>}));
import {App} from './App';
import { useAlbumTree } from './Albums';
import { type AlbumTree, type NativeAlbum } from './albumModel';
const albums:NativeAlbum[]=[{id:'root',name:'업로드용',parentId:null,iconKey:null,colorKey:null,assetCount:5},{id:'child',name:'임시',parentId:'root',iconKey:null,colorKey:null},{id:'other',name:'Other',parentId:null,iconKey:null,colorKey:null}];
const tree:AlbumTree={adopted:true,libraryId:'a'.repeat(32),epoch:1,code:'',albums};
const asset=(id:string)=>({id,kind:'image',preview:'data:image/png;base64,AA'});
const page=(id='a1',more=false)=>({filterVersion:1,items:[asset(id)],hasMore:more,nextCursor:more?'c1':null});
const albumReads=()=>mocks.api.mock.calls.filter(([path])=>String(path).includes('/v1/albums/assets')&&!String(path).includes('limit=3'));
function baseApi(path:string) {
 if(path==='/v1/library/list-generation')return {generation:'b'.repeat(64),filterVersion:1};
 if(path.includes('/v1/albums/assets'))return page(path.includes('albumId=child')?'child-asset':path.includes('albumId=other')?'other-asset':'a1');
 return {items:[],has_more:false,next_cursor:null};
}
async function openRootAlbum(){render(<App/>);fireEvent.click(await screen.findByRole('radio',{name:'앨범'}));fireEvent.click(await screen.findByRole('button',{name:'업로드용, 5개'}));await screen.findByRole('heading',{name:'업로드용'});}
/** Kind, aspect and duration are all persistent in the top bar. */
async function choose(group='종류',choice='영상'){
 if(group==='종류'||group==='미디어'){fireEvent.click(within(screen.getByRole('radiogroup',{name:'종류'})).getByRole('radio',{name:choice}));return;}
 fireEvent.click(screen.getByRole('button',{name:group}));fireEvent.click(screen.getByRole('radio',{name:choice}));
}
/** Reads the compact filter labels from the top bar. */
function chipLabels(){return [...document.querySelectorAll('.ui-section-bar__trailing button')].map(b=>b.getAttribute('aria-label'));}
const chipShown=(label:string)=>waitFor(async()=>{
 if(label==='종류')expect(screen.getByRole('radiogroup',{name:'종류'})).toBeTruthy();
 else if(label==='영상'||label==='이미지')expect(within(screen.getByRole('radiogroup',{name:'종류'})).getByRole('radio',{name:label}).getAttribute('aria-checked')).toBe('true');
 else expect(chipLabels()).toContain(label);
});
function back(){act(()=>window.dispatchEvent(new Event('lakomics-back')));}
beforeEach(()=>{
 localStorage.clear();vi.stubGlobal('ResizeObserver',class{observe(){}disconnect(){}});vi.stubGlobal('matchMedia',()=>({matches:false,addEventListener(){},removeEventListener(){}}));
 mocks.api.mockReset();mocks.native.mockReset();mocks.api.mockImplementation(async(path:string)=>baseApi(path));
 mocks.native.mockImplementation(async(op:string)=>op==='albumTree'?tree:{configured:true,endpoint:'https://example.invalid'});
});
afterEach(()=>{cleanup();vi.unstubAllGlobals();});
describe('album Library scopes',()=>{
 it('walks inner sheet, filters, parent album, then root with Albums selected',async()=>{
  await openRootAlbum();fireEvent.click(screen.getByRole('button',{name:'임시'}));await screen.findByText('child-asset');
  expect(screen.getByRole('navigation',{name:'현재 위치'}).textContent).toBe('에셋›앨범›업로드용');
  await choose();await chipShown('영상');fireEvent.click(screen.getByRole('button',{name:'보기'}));const ratioSheet=await screen.findByRole('dialog',{name:'보기'});fireEvent.click(within(within(ratioSheet).getByRole('radiogroup',{name:'비율'})).getByRole('radio',{name:'전체'}));
  back();await waitFor(()=>expect(screen.queryByRole('dialog')).toBeNull());await chipShown('영상');
  back();await waitFor(()=>expect(within(screen.getByRole('radiogroup',{name:'종류'})).getByRole('radio',{name:'전체'}).getAttribute('aria-checked')).toBe('true'));
  back();await screen.findByRole('heading',{name:'업로드용'});back();await screen.findByRole('heading',{name:'에셋'});
  expect(screen.getByRole('radio',{name:'앨범'}).getAttribute('aria-checked')).toBe('true');expect(screen.getByRole('button',{name:'찾기'})).toBeTruthy();
 });
 it('keeps failed filters uncommitted, blocks append and retries the attempted query',async()=>{
  let fail=true;
  mocks.api.mockImplementation(async(path:string)=>{if(path.includes('/v1/albums/assets')){if(path.includes('media_kind')){if(fail)throw new Error('narrowing failed');return page('filtered');}return page('a1',true);}return baseApi(path);});
  await openRootAlbum();await choose();await screen.findAllByText(/narrowing failed/);
  expect(screen.getByText('a1')).toBeTruthy();expect(document.querySelector('.gallery-scroll')?.getAttribute('data-identity')).not.toContain('media_kind');
  const reads=albumReads().length;fireEvent.click(screen.getByRole('button',{name:'near end'}));await act(async()=>{});expect(albumReads()).toHaveLength(reads);
  fail=false;fireEvent.click(screen.getAllByRole('button',{name:'다시 시도'})[0]);await screen.findByText('filtered');await chipShown('영상');
 });
 it('aborts a late continuation when filters change',async()=>{
  let release:(value:unknown)=>void=()=>{};let signal:AbortSignal|undefined;
  mocks.api.mockImplementation((path:string,nextSignal?:AbortSignal)=>{
   if(path.includes('cursor=')){signal=nextSignal;return new Promise(resolve=>{release=resolve;});}
   if(path.includes('/v1/albums/assets'))return Promise.resolve(page(path.includes('media_kind')?'filtered':'a1',!path.includes('media_kind')));return Promise.resolve(baseApi(path));
  });
  await openRootAlbum();fireEvent.click(screen.getByRole('button',{name:'near end'}));await waitFor(()=>expect(signal).toBeDefined());
  await choose();await screen.findByText('filtered');expect(signal?.aborted).toBe(true);await act(async()=>release(page('late')));expect(screen.queryByText('late')).toBeNull();
 });
 it('opens the normal viewer, appends there, then refreshes the same album',async()=>{
  mocks.api.mockImplementation(async(path:string)=>path.includes('/v1/albums/assets')?page(path.includes('cursor=')?'a2':'a1',!path.includes('cursor=')):baseApi(path));
  await openRootAlbum();fireEvent.click(screen.getByRole('button',{name:'a1'}));expect(screen.getByTestId('viewer')).toBeTruthy();
  fireEvent.click(screen.getByRole('button',{name:'viewer more'}));await screen.findByText('viewer:a2');back();await waitFor(()=>expect(screen.queryByTestId('viewer')).toBeNull());
  const count=albumReads().length;fireEvent.click(screen.getByRole('button',{name:'refresh'}));await waitFor(()=>expect(albumReads().length).toBeGreaterThan(count));expect(screen.getByRole('heading',{name:'업로드용'})).toBeTruthy();
 });
 it('keeps the root on an authority error and retries the actual album intent',async()=>{
  let fail=true;mocks.api.mockImplementation(async(path:string)=>{if(path.includes('/v1/albums/assets')&&fail)throw new Error('authority unavailable');return baseApi(path);});
  render(<App/>);fireEvent.click(await screen.findByRole('radio',{name:'앨범'}));fireEvent.click(await screen.findByRole('button',{name:'업로드용, 5개'}));await screen.findByText(/authority unavailable/);
  expect(screen.getByRole('heading',{name:'에셋'})).toBeTruthy();fail=false;fireEvent.click(screen.getByRole('button',{name:'다시 시도'}));await screen.findByRole('heading',{name:'업로드용'});
 });
});

it('reads the native replica on activation, refresh and resume, and cancels stale responses',async()=>{
 const reads:{signal:AbortSignal;resolve:(value:AlbumTree)=>void}[]=[];
 mocks.native.mockImplementation((_op,_args,signal)=>new Promise(resolve=>reads.push({signal,resolve})));
 function Replica({active=true,revision=1}:{active?:boolean;revision?:number}){const {tree,error}=useAlbumTree(active,revision,'endpoint');return <div>{tree?.albums[0]?.name}{error}</div>;}
 const view=render(<Replica active={false}/>);expect(mocks.native).not.toHaveBeenCalled();
 view.rerender(<Replica/>);expect(mocks.native).toHaveBeenCalledWith('albumTree',{},expect.any(AbortSignal));
 act(()=>window.dispatchEvent(new Event('lakomics-resume')));expect(reads[0].signal.aborted).toBe(true);
 await act(async()=>reads[1].resolve(tree));expect(screen.getByText('업로드용')).toBeTruthy();
 await act(async()=>reads[0].resolve({...tree,albums:[{...albums[0],name:'stale'}]}));expect(screen.queryByText('stale')).toBeNull();
 act(()=>window.dispatchEvent(new Event('lakomics-resume')));expect(reads).toHaveLength(3);
 const old=screen.getByText('업로드용');expect(old.isConnected).toBe(true);
 await act(async()=>reads[2].resolve({...tree,albums:[{...albums[0],name:'Updated album'}]}));expect(screen.getByText('Updated album')).toBeTruthy();
 view.rerender(<Replica revision={2}/>);expect(reads).toHaveLength(4);view.rerender(<Replica active={false} revision={2}/>);expect(reads[3].signal.aborted).toBe(true);
});
