import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import type {ReactNode} from 'react';
import type {CharacterIndex,CharacterNode} from '../characterModel';
import type {FavoriteCharacters as Document} from '../../src/library/types';
const mocks=vi.hoisted(()=>({api:vi.fn()}));
vi.mock('../transport',()=>({api:mocks.api,native:vi.fn(),errorText:(reason:unknown)=>String(reason)}));
vi.mock('../media',()=>({loadThumbnail:vi.fn(async(asset:unknown)=>asset),prepareAssets:vi.fn(async(assets:unknown)=>assets)}));
vi.mock('../Overlay',()=>({Overlay:({open,covered,preparing,title,onClose,headerActions,children}:{open:boolean;covered:boolean;preparing?:boolean;title:string;onClose():void;headerActions:ReactNode;children:ReactNode})=>open&&!covered?<section className="mobile-overlay__panel" role="dialog" aria-label={title} style={{visibility:preparing?'hidden':undefined}}><button onClick={onClose}>뒤로</button>{headerActions}{children}</section>:null}));
vi.mock('../BottomSheet',()=>({BottomSheet:({title,heading,children,onClose}:{title:string;heading:ReactNode;children:ReactNode;onClose():void})=><section role="dialog" aria-label={title}>{heading}{children}<button onClick={onClose}>닫기</button></section>}));
vi.mock('../Gallery',()=>({Gallery:({intro}:{intro:ReactNode})=><div className="gallery-scroll">{intro}</div>}));
vi.mock('../Viewer',()=>({Viewer:()=>null}));
import {FavoriteCharacters} from './FavoriteCharacters';

const node=(id:string,seriesId='series'):CharacterNode=>({id:`character:${id}`,sourceId:id,kind:'character',seriesId,parentId:`series:${seriesId}`,name:id,description:'',thumbnailAssetId:null,manualOnly:false});
const index:CharacterIndex={version:1,authority:'pc',authorityEpoch:0,ready:true,revision:'a'.repeat(64),publishedAt:null,capabilities:{read:true,write:false},nodes:[node('a'),node('b'),node('other','second'),{...node('series'),kind:'series',id:'series:series',name:'작품'}],scopes:[]};
const entry=(id:string)=>({characterId:id,coverAssetId:null,coverY:50,profile:{originalName:`original ${id}`},workIds:[],extraWorks:[]});
let document:Document;
beforeEach(()=>{
  document={version:1,revision:1,entries:[entry('a'),entry('other'),entry('deleted'),entry('b')]};
  mocks.api.mockReset();
  mocks.api.mockImplementation(async(path:string,_signal:unknown,body?:unknown)=>{
    if(path==='/v1/library/favorite-characters')return body?{...document,revision:2}:document;
    if(path==='/v1/library/characters')return index;
    if(path.startsWith('/v1/library/classifications'))return {items:[{id:'box',name:'분류함1',parent_id:null,kind:'root',asset_count:0},{id:'series',name:'작품',parent_id:'box',kind:'work',asset_count:0},{id:'box2',name:'분류함2',parent_id:null,kind:'root',asset_count:0},{id:'second',name:'다른 작품',parent_id:'box2',kind:'work',asset_count:0}]};
    if(path.startsWith('/v1/library/characters/assets'))return {items:[{id:'art1',kind:'image'},{id:'art2',kind:'image'}],has_more:false,next_cursor:null,totalCount:2};
    throw new Error(path);
  });
});
afterEach(cleanup);
const mount=()=>{
  const backRef={current:null as (()=>boolean)|null},onOpenFolder=vi.fn();
  render(<FavoriteCharacters open active covered={false} onClose={vi.fn()} backRef={backRef} onOpenFolder={onOpenFolder} onOpenWork={vi.fn()} cover={()=>null}/>);
  return {backRef,onOpenFolder};
};
const posts=()=>mocks.api.mock.calls.filter(([, , body])=>body).map(([, , body])=>body);

it('adds several indexed characters in one command, leaving already-added rows disabled',async()=>{
  document={version:1,revision:1,entries:[entry('a')]};
  mount();
  await screen.findByRole('button',{name:'a · 작품'});
  fireEvent.click(screen.getByRole('button',{name:'캐릭터 추가'}));
  const sheet=await screen.findByRole('dialog',{name:'캐릭터 추가'});
  expect((within(sheet).getByRole('checkbox',{name:'a'}) as HTMLInputElement).disabled).toBe(true);
  fireEvent.click(within(sheet).getByRole('checkbox',{name:'b'}));
  fireEvent.click(within(sheet).getByRole('checkbox',{name:'other'}));
  fireEvent.click(within(sheet).getByRole('button',{name:'2명 추가'}));
  await waitFor(()=>expect(posts()).toEqual([{commands:[{op:'add',ids:['b','other']}]}]));
});

it('reorders only visible slots and returns from a character detail before closing the grid',async()=>{
  const {backRef}=mount();
  const card=await screen.findByRole('button',{name:'b · 작품'});
  expect(screen.queryByRole('button',{name:/deleted/})).toBeNull();
  fireEvent.click(screen.getByRole('radio',{name:/분류함1/}));
  fireEvent.keyDown(card,{key:'F10',shiftKey:true});
  fireEvent.click(screen.getByRole('button',{name:'맨 앞으로'}));
  await waitFor(()=>expect(posts()).toEqual([{commands:[{op:'order',ids:['b','other','deleted','a']}]}]));
  fireEvent.click(screen.getByRole('button',{name:'a · 작품'}));
  await screen.findByRole('dialog',{name:'a'});
  act(()=>{expect(backRef.current?.()).toBe(true);});
  expect(screen.getByRole('dialog',{name:'캐릭터'})).toBeTruthy();
});

it('narrows the grid by series and opens a birthday without losing the filter',async()=>{
  const today=new Date();
  document.entries[0]!.profile={birthMonth:today.getMonth()+1,birthDay:today.getDate()};
  const {backRef}=mount();
  const series=await screen.findByRole('group',{name:'시리즈'});
  fireEvent.click(within(series).getByRole('button',{name:'작품 2명'}));
  expect(screen.queryByRole('button',{name:'other · 다른 작품'})).toBeNull();
  fireEvent.click(screen.getByRole('button',{name:'a 오늘'}));
  await screen.findByRole('dialog',{name:'a'});
  act(()=>{backRef.current?.();});
  const filter=screen.getByRole('button',{name:'작품 2명'});
  expect(filter.getAttribute('aria-pressed')).toBe('true');
  fireEvent.click(filter);
  expect(screen.getByRole('button',{name:'other · 다른 작품'})).toBeTruthy();
});

it('holds the chosen portrait and crop until 바꾸기 sends one update',async()=>{
  mount();
  const card=await screen.findByRole('button',{name:'a · 작품'});
  fireEvent.keyDown(card,{key:'F10',shiftKey:true});
  fireEvent.click(screen.getByRole('button',{name:'대표 이미지 바꾸기'}));
  const sheet=screen.getByRole('dialog',{name:'대표 이미지 바꾸기'});
  await waitFor(()=>expect(within(sheet).getAllByRole('button',{name:'대표 이미지 선택'})).toHaveLength(2));
  fireEvent.click(within(sheet).getAllByRole('button',{name:'대표 이미지 선택'})[1]);
  fireEvent.change(within(sheet).getByRole('slider'),{target:{value:'73'}});
  expect(posts()).toEqual([]);
  fireEvent.click(within(sheet).getByRole('button',{name:'바꾸기'}));
  await waitFor(()=>expect(posts()).toEqual([{commands:[{op:'update',id:'a',set:{coverAssetId:'art2',coverY:73}}]}]));
});

it('shows manual name cards only in 전체 and hides PC-owned cover and folder actions',async()=>{
  document.entries.push({...entry('manual-new'),name:'새 캐릭터',seriesName:'새 작품'});
  mount();
  const card=await screen.findByRole('button',{name:'새 캐릭터 · 새 작품'});
  expect(within(card).getAllByText('새 캐릭터')).toHaveLength(2);
  expect(screen.getByRole('radio',{name:'전체 4'})).toBeTruthy();
  expect(screen.getByRole('radio',{name:'분류함1 2'})).toBeTruthy();
  fireEvent.keyDown(card,{key:'F10',shiftKey:true});
  const actions=screen.getByRole('dialog',{name:'새 캐릭터'});
  expect(within(actions).queryByRole('button',{name:'대표 이미지 바꾸기'})).toBeNull();
  expect(within(actions).queryByRole('button',{name:'에셋 폴더 열기'})).toBeNull();
  fireEvent.click(within(actions).getByRole('button',{name:'닫기'}));
  fireEvent.click(screen.getByRole('radio',{name:'분류함1 2'}));
  expect(screen.queryByRole('button',{name:'새 캐릭터 · 새 작품'})).toBeNull();
});

it('creates a manual entry from the trimmed search and closes the add sheet',async()=>{
  mount();
  fireEvent.click(await screen.findByRole('button',{name:'캐릭터 추가'}));
  const sheet=screen.getByRole('dialog',{name:'캐릭터 추가'});
  fireEvent.change(within(sheet).getByRole('textbox'),{target:{value:'  새 캐릭터  '}});
  fireEvent.click(within(sheet).getByRole('button',{name:"'새 캐릭터' 이름으로 추가"}));
  await waitFor(()=>expect(posts()).toEqual([{commands:[{op:'create',id:expect.stringMatching(/^manual-/),name:'새 캐릭터'}]}]));
  await waitFor(()=>expect(screen.queryByRole('dialog',{name:'캐릭터 추가'})).toBeNull());
});

it('keeps a manual detail and link picker on conflict, then adopts the linked character',async()=>{
  document.entries.push({...entry('manual-new'),name:'새 캐릭터'});
  const handler=mocks.api.getMockImplementation()!;
  let conflict=true;
  mocks.api.mockImplementation(async(path:string,signal:unknown,body?:{commands:{op:string;id:string;characterId:string}[]})=>{
    if(body?.commands[0].op==='link'){
      if(conflict)throw Object.assign(new Error('conflict'),{status:409,details:{code:'favoriteCharacterExists'}});
      return {...document,revision:2,entries:document.entries.map(item=>item.characterId==='manual-new'?{...item,characterId:'b',name:undefined}:item)};
    }
    return handler(path,signal,body);
  });
  document.entries=document.entries.filter(item=>item.characterId!=='b');
  mount();
  fireEvent.click(await screen.findByRole('button',{name:'새 캐릭터'}));
  const detail=await screen.findByRole('dialog',{name:'새 캐릭터'});
  expect(within(detail).getByText('에셋에 없는 캐릭터')).toBeTruthy();
  fireEvent.click(within(detail).getByRole('button',{name:'에셋 캐릭터와 연결'}));
  const picker=screen.getByRole('dialog',{name:'에셋 캐릭터와 연결'});
  expect((within(picker).getByRole('button',{name:'a 추가됨'}) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.click(within(picker).getByRole('button',{name:'b'}));
  await within(picker).findByText('이미 추가된 캐릭터입니다. 다른 캐릭터를 선택하세요.');
  expect(screen.getByRole('dialog',{name:'새 캐릭터'})).toBeTruthy();
  conflict=false;
  fireEvent.click(within(picker).getByRole('button',{name:'b'}));
  await screen.findByRole('dialog',{name:'b'});
  await waitFor(()=>expect(screen.queryByRole('dialog',{name:'에셋 캐릭터와 연결'})).toBeNull());
  expect(posts()).toEqual([{commands:[{op:'link',id:'manual-new',characterId:'b'}]},{commands:[{op:'link',id:'manual-new',characterId:'b'}]}]);
});

it('edits an Asset character profile and its works with the update command, without renaming it',async()=>{
  const handler=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation(async(path:string,signal:unknown,body?:unknown)=>path.startsWith('/v1/collections?')
    ?{ready:true,revision:'r1',publishedAt:null,nextCursor:null,items:[{id:'w1',name:'작품 하나',type:'manga',showcase:false}]}
    :path.startsWith('/v1/collections/')?{revision:'r1',item:{id:'w1',name:'작품 하나',type:'manga',showcase:false}}:handler(path,signal,body));
  mount();
  fireEvent.click(await screen.findByRole('button',{name:'a · 작품'}));
  const detail=await screen.findByRole('dialog',{name:'a'});
  fireEvent.click(within(detail).getByRole('button',{name:'정보 편집'}));
  const sheet=screen.getByRole('dialog',{name:'정보 편집'});
  expect(within(sheet).getByLabelText('이름')).toHaveProperty('readOnly',true);
  fireEvent.change(within(sheet).getByLabelText('생일 · 월'),{target:{value:'4'}});
  fireEvent.change(within(sheet).getByLabelText('일'),{target:{value:'31'}});
  expect(within(sheet).getByRole('alert').textContent).toBe('생일의 월과 일을 확인하세요.');
  expect((within(sheet).getByRole('button',{name:'완료'}) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(within(sheet).getByLabelText('일'),{target:{value:'12'}});
  fireEvent.change(within(sheet).getByLabelText('키 · cm'),{target:{value:'158'}});
  fireEvent.click(within(sheet).getByRole('button',{name:'작품 연결'}));
  const picker=screen.getByRole('dialog',{name:'작품 연결'});
  fireEvent.click(await within(picker).findByRole('button',{name:'작품 하나'}));
  expect(within(sheet).getByText('작품 하나')).toBeTruthy();
  expect(posts()).toEqual([]);
  fireEvent.click(within(sheet).getByRole('button',{name:'완료'}));
  await waitFor(()=>expect(posts()).toEqual([{commands:[{op:'update',id:'a',set:{profile:{originalName:'original a',birthMonth:4,birthDay:12,heightCm:158},workIds:['w1'],extraWorks:[]}}]}]));
  await waitFor(()=>expect(screen.queryByRole('dialog',{name:'정보 편집'})).toBeNull());
});

it('renames a character added by name from 정보 편집',async()=>{
  document.entries.push({...entry('manual-new'),name:'새 캐릭터',seriesName:'새 작품'});
  mount();
  const card=await screen.findByRole('button',{name:'새 캐릭터 · 새 작품'});
  fireEvent.keyDown(card,{key:'F10',shiftKey:true});
  fireEvent.click(within(screen.getByRole('dialog',{name:'새 캐릭터'})).getByRole('button',{name:'정보 편집'}));
  const sheet=screen.getByRole('dialog',{name:'정보 편집'});
  fireEvent.change(within(sheet).getByLabelText('이름'),{target:{value:'  고친 이름 '}});
  fireEvent.change(within(sheet).getByLabelText('컬렉션에 없는 작품 이름'),{target:{value:'극장판'}});
  fireEvent.click(within(sheet).getByRole('button',{name:'추가'}));
  fireEvent.click(within(sheet).getByRole('button',{name:'완료'}));
  await waitFor(()=>expect(posts()).toEqual([{commands:[{op:'update',id:'manual-new',set:{profile:{originalName:'original manual-new'},workIds:[],extraWorks:['극장판'],name:'고친 이름',seriesName:'새 작품'}}]}]));
});
