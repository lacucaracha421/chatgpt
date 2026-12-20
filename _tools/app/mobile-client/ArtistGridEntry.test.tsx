import {useState} from 'react';
import {act, cleanup, fireEvent, render, screen} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {ArtistGrid} from './ArtistGrid';
import {Artists} from './Artists';
import type {LibraryArtist} from './artistsModel';
import type {Asset} from './types';
const mocks=vi.hoisted(()=>({api:vi.fn(),ready:vi.fn(),gallery:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:vi.fn(),errorText:(reason:Error)=>reason.message}));
vi.mock('./firstScreen',()=>({readyFirstScreen:mocks.ready}));
vi.mock('./media',()=>({loadThumbnail:async(asset:Asset)=>({...asset,preview:`blob:${asset.id}`})}));
vi.mock('./Gallery',()=>({Gallery:(props:{items:Asset[];intro?:React.ReactNode})=>{
  mocks.gallery(props.items);
  return <div aria-label="자산 목록">{props.intro}{props.items.map(asset=><span key={asset.id}>{asset.id}</span>)}</div>;
}}));

const artist:LibraryArtist={id:'ing',label:'ing',displayName:'ing',sourceName:'ing',keys:[],assetCount:82,recentCount:82,
  firstSavedAt:null,lastSavedAt:null,lastOpenedAt:null,pinned:false,hidden:false,main:true,
  coverAssetIds:Array.from({length:8},(_,index)=>`cover-${index}`)};
const items:Asset[]=Array.from({length:82},(_,index)=>({id:`real-${index}`,kind:index<80?'image':'video',
  width:index%2?600:1200,height:800,collected_at:index<40?'2026-09-28T00:00:00Z':'2026-09-24T00:00:00Z'}));
const wire={items,has_more:false,next_cursor:null,listGeneration:'g1'};
const list={version:1,revision:1,artists:[artist],assignments:[]};
function deferred<T>() {let resolve!:(value:T)=>void;const promise=new Promise<T>(done=>{resolve=done;});return {promise,resolve};}
function Entry() {
  const [selected,setSelected]=useState<LibraryArtist>();
  return selected?<Artists endpoint="test" initialArtist={selected} backRef={{current:null}} onOpenViewer={vi.fn()}/>
    :<ArtistGrid artists={[artist]} state="ready" paused={false} onOpenArtist={setSelected}/>;
}
beforeEach(()=>{
  localStorage.clear();mocks.api.mockReset();mocks.ready.mockReset();mocks.gallery.mockReset();
  mocks.ready.mockImplementation(async(assets:Asset[])=>assets);
  mocks.api.mockImplementation(async(path:string)=>{
    if(path==='/v1/library/artists')return list;
    if(path.startsWith('/v1/library/artists/'))return {artist};
    if(path.includes('toc=1'))return {tocVersion:1,listGeneration:'g1',totalCount:82,sort:'newest',buckets:[{key:'2026-09',count:82,startIndex:0,startCursor:null}]};
    return wire;
  });
});
afterEach(()=>{cleanup();vi.restoreAllMocks();vi.unstubAllGlobals();vi.useRealTimers();});

it('leaves the list painted after a failed read and allows another tap to retry',async()=>{
  const original=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation((path:string)=>path.startsWith('/v1/library/assets?')?Promise.reject(new Error('offline')):original(path));
  render(<Entry/>);
  const card=await screen.findByRole('button',{name:'ing, 82장'});
  fireEvent.click(card);
  expect((await screen.findByRole('alert')).textContent).toBe('offline');
  expect(card.closest('[inert]')).toBeNull();
  expect(mocks.gallery).not.toHaveBeenCalled();
  mocks.api.mockImplementation(original);
  fireEvent.click(card);
  await screen.findByLabelText('자산 목록');
});

it('cancels pending navigation when the artist list is paused and ignores a late response',async()=>{
  const page=deferred<typeof wire>();let signal!:AbortSignal;
  mocks.api.mockImplementation((path:string,request:AbortSignal)=>{signal=request;return page.promise;});
  const open=vi.fn();
  const view=render(<ArtistGrid artists={[artist]} state="ready" paused={false} onOpenArtist={open}/>);
  fireEvent.click(await screen.findByRole('button',{name:'ing, 82장'}));
  view.rerender(<ArtistGrid artists={[artist]} state="ready" paused onOpenArtist={open}/>);
  expect(signal.aborted).toBe(true);
  await act(async()=>page.resolve(wire));
  expect(open).not.toHaveBeenCalled();
});

it('opens masked detail in privacy mode without reading asset pages or TOCs',async()=>{
  localStorage.setItem('lakomics.mobile.privacyMode','1');
  render(<Entry/>);
  fireEvent.click(await screen.findByRole('button',{name:'ing, 82장'}));
  await screen.findByRole('heading',{level:2,name:'ing'});
  expect(mocks.api.mock.calls.some(([path])=>path.startsWith('/v1/library/assets?'))).toBe(false);
});
