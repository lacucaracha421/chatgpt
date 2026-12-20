import { cleanup, render, screen } from '@testing-library/react';
import {afterEach,beforeEach,describe,expect,it,vi} from 'vitest';
import type {Asset} from './types';
import type {CharacterIndex} from './characterModel';

const mocks=vi.hoisted(()=>({api:vi.fn()}));
vi.mock('./transport',()=>({api:mocks.api,native:vi.fn(),
  ApiError:class ApiError extends Error{status:number|null;details:unknown;constructor(message:string,status:number|null,details:unknown){super(message);this.status=status;this.details=details;}},
  errorText:(error:Error)=>error.message}));
vi.mock('./media',()=>({loadThumbnail:vi.fn((asset:Asset)=>Promise.resolve({...asset,preview:`thumb:${asset.id}`}))}));
import {ApiError} from './transport';
import {CharacterReviewOverview} from './CharacterReviewOverview';
import { groupReviewItems } from './useCharacterReview';
import {setOutboxConnection} from './outboxConnection';
import {clockLabel} from './homeDashboard';

(globalThis as {IS_REACT_ACT_ENVIRONMENT?:boolean}).IS_REACT_ACT_ENVIRONMENT=true;
const LIBRARY='e'.repeat(32);
const node=(kind:'series'|'character',sourceId:string,seriesId:string,name:string,thumbnailAssetId:string|null=null)=>({id:`${kind}:${sourceId}`,kind,sourceId,seriesId,parentId:null,name,description:'',thumbnailAssetId,manualOnly:false,excluded:false});
const index={version:1,authority:'pc',authorityEpoch:0,capabilities:{read:true,write:false,characterReview:true},libraryId:LIBRARY,ready:true,revision:'a'.repeat(64),publishedAt:null,scopes:[],
  nodes:[node('series','yuri','yuri','백합','cover-yuri'),node('character','lara','yuri','라라','p-lara'),node('character','mari','yuri','마리'),node('series','wuwa','wuwa','명조'),node('character','rover','wuwa','방랑자')]} as CharacterIndex;
const targets={lara:{name:'라라',seriesId:'yuri',seriesName:'백합',references:[]},mari:{name:'마리',seriesId:'yuri',seriesName:'백합',references:[]},rover:{name:'방랑자',seriesId:'wuwa',seriesName:'명조',references:[]}};
const candidates=(spec:[string,number][],from=0)=>spec.flatMap(([targetId,count])=>Array.from({length:count},(_,i)=>({targetId,assetId:`${targetId}-${from+i}`,sources:['s36'],verdict:'recommended',knn3:null,basis:'b',asset:{id:`${targetId}-${from+i}`,kind:'image'}})));
const head=(total:number,extra:Record<string,unknown>={})=>({version:1,ready:true,counts:{total},items:[],targets:{},nextCursor:null,hasMore:false,...extra});
function mount(refreshKey:unknown=0){
  const onOpen=vi.fn(),onClose=vi.fn(),back={current:null as (()=>boolean)|null};
  const view=render(<CharacterReviewOverview libraryId={LIBRARY} characters={index} refreshKey={refreshKey} paused={false} backRef={back} onOpen={onOpen} onClose={onClose}/>);
  return {onOpen,onClose,back,rerender:(key:unknown)=>view.rerender(<CharacterReviewOverview libraryId={LIBRARY} characters={index} refreshKey={key} paused={false} backRef={back} onOpen={onOpen} onClose={onClose}/>)};
}
beforeEach(()=>{setOutboxConnection('https://a.example');localStorage.clear();mocks.api.mockReset();});
afterEach(()=>{cleanup();localStorage.clear();});

describe('character review overview',()=>{
  it('groups candidates by series and character, busiest first, leaving queued pairs out',()=>{
    const groups=groupReviewItems(candidates([['lara',5],['rover',1],['mari',2]]) as never,targets,new Set(['lara:lara-0']));
    expect(groups).toEqual([
      {seriesId:'yuri',seriesName:'백합',count:6,characters:[{id:'lara',name:'라라',count:4},{id:'mari',name:'마리',count:2}]},
      {seriesId:'wuwa',seriesName:'명조',count:1,characters:[{id:'rover',name:'방랑자',count:1}]},
    ]);
  });

  it('offline: shows the last overview with its time, or a clear offline state',async()=>{
    mocks.api.mockRejectedValue(new ApiError('offline',null,null));
    mount();
    expect(await screen.findByRole('heading',{name:'오프라인입니다'})).toBeTruthy();
    cleanup();
    mocks.api.mockReset();
    mocks.api.mockResolvedValue(head(3,{countsByTarget:[{targetId:'lara',seriesId:'yuri',pending:3}]}));
    mount();
    await screen.findByRole('region',{name:'백합 3건'});
    const at=JSON.parse(localStorage.getItem('lakomics.characters.review.overview.v1')!).value.at;
    cleanup();
    mocks.api.mockReset();
    mocks.api.mockRejectedValue(new ApiError('offline',null,null));
    mount();
    expect(await screen.findByText(`${clockLabel(at)} 기준`)).toBeTruthy();
    expect(screen.getByRole('button',{name:'라라 확인 3건'})).toBeTruthy();
  });

});

it('masks review overview portraits without loading thumbnails',async()=>{
  const {loadThumbnail}=await import('./media');vi.mocked(loadThumbnail).mockClear();
  localStorage.setItem('lakomics.mobile.privacyMode','1');
  mocks.api.mockResolvedValue(head(2,{countsByTarget:[{targetId:'lara',seriesId:'yuri',pending:2}]}));
  mount();await screen.findByRole('region',{name:'백합 2건'});
  expect(loadThumbnail).not.toHaveBeenCalled();
  expect(document.querySelector('img[src]')).toBeNull();
  expect(document.querySelector('.privacy-mask')).toBeTruthy();
});
