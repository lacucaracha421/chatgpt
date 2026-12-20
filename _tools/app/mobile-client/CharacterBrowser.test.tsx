import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import type {Asset} from './types';
import { CharacterBrowser } from './CharacterBrowser';
import type {CharacterIndex,CharacterPage} from './characterModel';
import type {SparseGallerySource} from './assetToc';

const mocks=vi.hoisted(()=>({api:vi.fn(),loadThumbnail:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,errorText:(e:Error)=>e.message}));
vi.mock('./media',()=>({loadThumbnail:mocks.loadThumbnail}));
vi.mock('./Gallery',()=>({Gallery:({items,onOpen,onNearEnd,restoreScroll,intro,stale,sparse,privacy,likesRevision,onRefresh,selectedIds,onSelectAsset}:{intro?:import('react').ReactNode;items:Asset[];onOpen(i:number):void;onNearEnd():void;restoreScroll:number;stale?:boolean;privacy?:boolean;likesRevision?:unknown;onRefresh?():void;sparse?:SparseGallerySource;selectedIds?:ReadonlySet<string>;onSelectAsset?(id:string):void})=><div aria-label="character gallery" data-likes-revision={String(likesRevision)} data-privacy={String(privacy)} data-scroll={restoreScroll} data-toc={sparse?.toc.totalCount} data-stale={stale?'true':undefined}>{intro}<button onClick={onRefresh}>refresh gallery</button>{items.map((a,i)=><span key={a.id}><button aria-selected={selectedIds?.has(a.id)?true:undefined} onClick={()=>onOpen(i)}>{a.id}</button>{onSelectAsset&&<button onClick={()=>onSelectAsset(a.id)}>select {a.id}</button>}</span>)}<button onClick={onNearEnd}>more</button>{sparse&&<button onClick={()=>void sparse.load(2,1,new AbortController().signal)}>seek</button>}</div>}));
const revision='a'.repeat(64);
const node=(kind:'series'|'group'|'character'|'folder',id:string,name:string,parentId:string|null)=>({id:`${kind}:${id}`,kind,sourceId:id,seriesId:'s',parentId,name,description:'',thumbnailAssetId:null,manualOnly:false,excluded:false});
const index:CharacterIndex={version:1,authority:'pc',authorityEpoch:0,capabilities:{read:true,write:false},ready:true,revision,publishedAt:'2026',nodes:[node('series','s','Series',null),node('group','g','Group','series:s'),node('character','c','Character','group:g')],scopes:[{nodeId:'series:s',filter:'all',totalCount:2,sourceCount:2},{nodeId:'series:s',filter:'unclassified',totalCount:0,sourceCount:0},{nodeId:'series:s',filter:'needs_review',totalCount:0,sourceCount:0},{nodeId:'group:g',filter:'all',totalCount:2,sourceCount:2},{nodeId:'character:c',filter:'all',totalCount:2,sourceCount:3}]};
const page=(ids=['asset-1','asset-2'],cursor:string|null=null):CharacterPage=>({revision,items:ids.map(id=>({id,kind:'image'})),totalCount:2,sourceCount:3,has_more:!!cursor,next_cursor:cursor});
const backRef:{current:(()=>boolean)|null}={current:null};
const onOpen=vi.fn();
const onExit=vi.fn();
const props={active:true,paused:false,density:1,refreshKey:1,onOpen,backRef,onExit};
beforeEach(()=>{
  vi.stubGlobal('ResizeObserver',class{observe(){}disconnect(){}});
  mocks.api.mockReset();mocks.loadThumbnail.mockReset();mocks.loadThumbnail.mockImplementation(async(a:Asset)=>({...a,preview:'data:image/png;base64,AA=='}));onOpen.mockReset();onExit.mockReset();backRef.current=null;
  mocks.api.mockImplementation(async(path:string)=>path.endsWith('/characters')?structuredClone(index):page());
});
afterEach(()=>{cleanup();vi.unstubAllGlobals();});

it.each(['refreshKey','retry'] as const)('keeps the old page until an identical-index %s finishes',async trigger=>{
  const view=render(<CharacterBrowser {...props} initialNode="character:c"/>);
  await screen.findByText('asset-1');
  const pending=Promise.withResolvers<CharacterPage>();
  mocks.api.mockImplementation(path=>path==='/v1/library/characters'?Promise.resolve(structuredClone(index)):pending.promise);
  if(trigger==='refreshKey')view.rerender(<CharacterBrowser {...props} initialNode="character:c" refreshKey={2}/>);
  else fireEvent.click(screen.getByRole('button',{name:'refresh gallery'}));
  await act(async()=>{});
  expect(screen.getByText('asset-1')).toBeTruthy();
  expect(screen.queryByText('updated')).toBeNull();
  await act(async()=>pending.resolve(page(['updated'])));
  await screen.findByText('updated');
  expect(screen.queryByText('asset-1')).toBeNull();
});

it('requests a date TOC and seeks with its bucket cursor without extending the loaded-page scale',async()=>{
  mocks.api.mockImplementation(async(path:string)=>{
    if(path.endsWith('/characters'))return structuredClone(index);
    const params=new URL(path,'https://test').searchParams;
    expect(params.get('node')).toBe('character:c');
    expect(params.get('sort')).toBe('newest');
    if(params.has('toc')){
      expect(params.has('utcOffsetMinutes')).toBe(true);
      return {tocVersion:1,listGeneration:'g1',sort:'newest',totalCount:3,buckets:[{key:'2026-10',startIndex:0,count:2,startCursor:null},{key:'2025-01',startIndex:2,count:1,startCursor:'bucket'}]};
    }
    return {...page([params.has('cursor')?'destination':'first']),listGeneration:'g1',has_more:!params.has('cursor'),next_cursor:params.has('cursor')?null:'next'};
  });
  render(<CharacterBrowser {...props} initialNode="character:c"/>);
  await screen.findByText('first');
  expect(screen.getByLabelText('character gallery').getAttribute('data-toc')).toBe('3');
  fireEvent.click(screen.getByText('seek'));
  await screen.findByText('destination');
  expect(mocks.api.mock.calls.some(([path])=>path.includes('cursor=bucket'))).toBe(true);
  expect(screen.getByLabelText('character gallery').getAttribute('data-toc')).toBe('3');
  fireEvent.click(screen.getByText('destination'));
  expect(onOpen.mock.calls.at(-1)?.[0].map((asset:Asset)=>asset.id)).toEqual(['first','destination']);
});

it('navigates series, groups and characters, opens shared assets and returns to parents',async()=>{
  render(<CharacterBrowser {...props}/>);
  fireEvent.click(await screen.findByRole('button',{name:'Series · 2장'}));
  fireEvent.click(await screen.findByRole('button',{name:'Group · 2장'}));
  fireEvent.click(await screen.findByRole('button',{name:'Character · 2장'}));
  fireEvent.click(await screen.findByText('asset-2'));
  // The third argument is the character origin this gallery hands its viewer. This node is a
  // character, whose published index here advertises no manual-exclusion capability, so the
  // context is legitimately absent rather than an invented target.
  expect(onOpen).toHaveBeenCalledWith(page().items,1,null);
  expect(screen.getByText(/아직 공유되지 않은 자산 1개/)).toBeTruthy();
  act(()=>{expect(backRef.current?.()).toBe(true);});
  expect(await screen.findByRole('heading',{name:'Group'})).toBeTruthy();
  act(()=>{backRef.current?.();});
  expect(await screen.findByRole('heading',{name:'Series'})).toBeTruthy();
  expect(mocks.api.mock.calls.some(([p])=>p.includes('node=character%3Ac')&&p.includes(`revision=${revision}`))).toBe(true);
});

it('rejects a late page after changing the series filter',async()=>{
  let finish!:(p:CharacterPage)=>void;
  mocks.api.mockImplementation((path:string)=>{
    if(path.endsWith('/characters'))return Promise.resolve(structuredClone(index));
    // A series opens on its default 전체, whose page is held back here.
    if(path.includes('filter=all'))return new Promise(resolve=>{finish=resolve;});
    return Promise.resolve(page([]));
  });
  render(<CharacterBrowser {...props}/>);
  fireEvent.click(await screen.findByRole('button',{name:'Series · 2장'}));
  await waitFor(()=>expect(finish).toBeDefined());
  expect(within(screen.getByRole('radiogroup',{name:'이미지 범위'})).getByRole('radio',{name:/전체/}).getAttribute('aria-checked')).toBe('true');
  fireEvent.click(within(screen.getByRole('radiogroup',{name:'이미지 범위'})).getByRole('radio',{name:/미정리/}));
  await screen.findByText('미정리 이미지가 없습니다');
  await act(async()=>finish(page(['late'])));
  expect(screen.queryByText('late')).toBeNull();
});

it('refreshes a changed revision and returns to root if the selected character disappears',async()=>{
  const result=render(<CharacterBrowser {...props}/>);
  fireEvent.click(await screen.findByRole('button',{name:'Series · 2장'}));
  await screen.findByText('asset-1');
  mocks.api.mockResolvedValue({...index,revision:'b'.repeat(64),nodes:[],scopes:[]});
  result.rerender(<CharacterBrowser {...props} refreshKey={2}/>);
  await screen.findByText('등록된 시리즈가 없습니다');
  expect(screen.queryByText('asset-1')).toBeNull();
});

it('distinguishes an older server from an unpublished character view',async()=>{
  mocks.api.mockRejectedValue(Object.assign(new Error('missing'),{status:404}));
  render(<CharacterBrowser {...props}/>);
  await screen.findByText('서버에 캐릭터 보기 업데이트가 필요합니다.');
  mocks.api.mockResolvedValue({...index,ready:false,revision:null,nodes:[],scopes:[]});
  fireEvent.click(screen.getByRole('button',{name:'다시 시도'}));
  await screen.findByText('캐릭터 보기가 아직 공유되지 않았습니다');
});

it('uses the series unclassified empty state',async()=>{
  mocks.api.mockImplementation(async(path:string)=>path.endsWith('/characters')?structuredClone(index):page([]));
  render(<CharacterBrowser {...props} initialNode="series:s"/>);
  fireEvent.click(await screen.findByRole('radio',{name:/미정리/}));
  expect(await screen.findByText('미정리 이미지가 없습니다')).toBeTruthy();
});
it('passes privacy to the gallery opened directly from Find',async()=>{
  localStorage.setItem('lakomics.mobile.privacyMode','1');
  try {
    render(<CharacterBrowser {...props} initialNode="character:c"/>);
    await screen.findByText('asset-1');
    expect(screen.getByLabelText('character gallery').getAttribute('data-privacy')).toBe('true');
  } finally {localStorage.removeItem('lakomics.mobile.privacyMode');}
});

it('shows a role:"extras" node as a 기타 card last among the character cards, in series and group screens',async()=>{
  const withExtras=structuredClone(index);
  // The stored name is "<group or series> 기타"; the cards say just 기타. Server order puts it first on purpose.
  withExtras.nodes.unshift({...node('character','x-s','Series 기타','series:s'),role:'extras' as const},{...node('character','x-g','Group 기타','group:g'),role:'extras' as const});
  withExtras.nodes.push(node('character','plain','Plain','series:s'),node('series','inner','Inner',null));
  withExtras.scopes.push({nodeId:'character:x-s',filter:'all',totalCount:42,sourceCount:42},{nodeId:'character:x-g',filter:'all',totalCount:7,sourceCount:7});
  const classifications=[{id:'s',name:'Series',parent_id:null,asset_count:0},{id:'inner',name:'Inner',parent_id:'s',asset_count:0}];
  mocks.api.mockImplementation(async(path:string)=>path.endsWith('/characters')?withExtras:page());
  const view=render(<CharacterBrowser {...props} classifications={classifications} initialNode="series:s"/>);
  const extras=await screen.findByRole('button',{name:'기타 · 42장'});
  const track=extras.closest('.home-shelf__track')!;
  // 그룹 → 그룹 밖 캐릭터 → 기타 → 안쪽 시리즈.
  expect([...track.querySelectorAll('.character-card')].map(card=>card.getAttribute('aria-label'))).toEqual(['Group · 2장','Plain','기타 · 42장','Inner']);
  expect(screen.queryByText('Series 기타')).toBeNull();
  expect(track.querySelector('.character-card-image--extras')).toBeTruthy();
  fireEvent.click(screen.getByRole('button',{name:'Group · 2장'}));
  const groupExtras=await screen.findByRole('button',{name:'기타 · 7장'});
  const members=[...groupExtras.closest('.home-shelf__track')!.querySelectorAll('.character-card')].map(card=>card.getAttribute('aria-label'));
  expect(members).toEqual(['Character · 2장','기타 · 7장']);
  fireEvent.click(groupExtras);
  // Opening shows its images under the title 기타, with the group in the path.
  await screen.findByRole('heading',{name:'기타'});
  expect(mocks.api.mock.calls.some(([p])=>p.includes('node=character%3Ax-g'))).toBe(true);
  expect(screen.getByRole('button',{name:'Group'})).toBeTruthy();
  view.unmount();
});

it('opens a group whose only child is its 기타 straight to the 기타 images under the group name',async()=>{
  const soloGroup=structuredClone(index);
  soloGroup.nodes=[node('series','s','Series',null),node('group','solo','Solo group','series:s'),{...node('character','x-solo','Solo group 기타','group:solo'),role:'extras' as const}];
  soloGroup.scopes.push({nodeId:'group:solo',filter:'all',totalCount:5,sourceCount:5},{nodeId:'character:x-solo',filter:'all',totalCount:5,sourceCount:5});
  mocks.api.mockImplementation(async(path:string)=>path.endsWith('/characters')?structuredClone(soloGroup):page(['solo-1','solo-2']));
  render(<CharacterBrowser {...props} initialNode="series:s"/>);
  fireEvent.click(await screen.findByRole('button',{name:'Solo group · 5장'}));
  await screen.findByText('solo-1');
  expect(screen.getByRole('heading',{name:'Solo group'})).toBeTruthy();
  // The images are the 기타's own; no 기타 title, no 기타 card.
  expect(screen.queryByRole('heading',{name:'기타'})).toBeNull();
  expect(screen.queryByRole('button',{name:/^기타/})).toBeNull();
  expect(mocks.api.mock.calls.some(([p])=>p.includes('node=character%3Ax-solo'))).toBe(true);
  expect(mocks.api.mock.calls.some(([p])=>p.includes('node=group%3Asolo'))).toBe(false);
  // Back leaves the group for its series as for any group.
  act(()=>{expect(backRef.current?.()).toBe(true);});
  expect(await screen.findByRole('heading',{name:'Series'})).toBeTruthy();
});
