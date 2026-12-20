import '@testing-library/jest-dom/vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {setOutboxConnection} from './outboxConnection';
const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',async()=>({...await vi.importActual<typeof import('./transport')>('./transport'),...mocks}));
import { AvInbox } from './AvInbox';
import {AvInboxChooser} from './AvInboxChooser';
import {inboxAuthority,inboxFixture,inboxIdentity,inboxWork} from './avInboxFixtures';
import {PRIVACY_MODE_KEY} from './privacyMode';
import { createInboxPlan, initialChoices, readInboxPlans } from './avInboxApply';
import type {InboxDetail,InboxItem} from './avInboxModel';
import type {useCollectionAuthority} from './useCollectionAuthority';
let list:InboxItem[],details:Record<string,InboxDetail>,offline:boolean;
const authority={identity:inboxIdentity,flush:vi.fn()} as unknown as ReturnType<typeof useCollectionAuthority>;
const second={...inboxFixture.inbox,id:'22222222-2222-4222-8222-222222222222',sequence:2,productCode:'ABW-100',normalizedCode:'ABW-100'};
beforeEach(()=>{
  vi.stubGlobal('Image',class {onload:(()=>void)|null=null;set src(value:string){if(value)queueMicrotask(()=>this.onload?.());}});
  vi.spyOn(HTMLCanvasElement.prototype,'getContext').mockReturnValue({drawImage:vi.fn()} as unknown as CanvasRenderingContext2D);
  vi.spyOn(HTMLCanvasElement.prototype,'toDataURL').mockReturnValue('data:image/webp;base64,cropped');
  localStorage.clear();setOutboxConnection('https://test.example');mocks.api.mockReset();mocks.native.mockReset();offline=false;
  list=[inboxFixture.inbox];details={[inboxFixture.inbox.id]:inboxFixture,[second.id]:{...inboxFixture,inbox:second}};
  mocks.native.mockResolvedValue({url:'data:image/jpeg;base64,YQ=='});
  mocks.api.mockImplementation(async(path:string,_signal:unknown,body?:Record<string,unknown>)=>{
    if(offline)throw new Error('offline');
    if(path.startsWith('/v1/av-inbox?'))return {items:list,hasMore:false,nextBefore:null};
    if(path.endsWith('/dismiss')){list=list.filter(item=>!path.includes(item.id));return {};}
    if(path.endsWith('/fix-code')){list=list.map(item=>path.includes(item.id)?{...item,normalizedCode:body!.productCode as string,status:'queued'}:item);return {};}
    if(path.endsWith('/retry'))return {};
    if(path.startsWith('/v1/av-inbox/'))return details[path.split('/')[3]!];
    if(path.includes('/baseline'))return {...inboxIdentity,snapshotCursor:1,items:[],hasMore:false,nextAfter:null};
    if(path==='/v1/av-lookups')return {};
    throw new Error(path);
  });
});
afterEach(()=>{cleanup();document.querySelectorAll('[data-motion-ghost]').forEach(n=>n.remove());vi.restoreAllMocks();vi.unstubAllGlobals();});
const view=(open=true)=>render(<AvInbox active authority={authority} items={[]} open={open} onOpen={vi.fn()} onClose={vi.fn()}/>);
it('keeps cached rows offline and disables actions',async()=>{
  const rendered=view();await screen.findByRole('button',{name:'후보 보기'});rendered.unmount();offline=true;view();
  expect(await screen.findByText('서버에 연결되지 않음 · 마지막으로 받은 목록')).toBeTruthy();
  expect(screen.getByRole('button',{name:'후보 보기'})).toBeDisabled();expect(screen.getByRole('button',{name:'SSIS-001 버리기'})).toBeDisabled();
});
const chooser=(detail=inboxFixture,state=inboxAuthority)=>render(<AvInboxChooser detail={detail} authority={state} items={[]} disabled={false} onClose={vi.fn()} onLater={vi.fn()} onApplied={vi.fn()} onReject={vi.fn()}/>);
const details_=()=>{fireEvent.click(screen.getByRole('button',{name:'자세히'}));};
it('keeps manual cover/nonempty fields and shows already linked people without controls',()=>{
  const work={...inboxWork,avCredits:[{personId:'person',role:'performer' as const,order:0,creditName:null}]};const state={...inboxAuthority,works:[work],artworks:[{workId:'work',artworkId:'manual',kind:'cover',provider:'local-manual',providerImageId:null}],people:[{personId:'person',nameJa:'女優',displayName:'기존 배우'}]};
  chooser({...inboxFixture,matches:[{libraryId:inboxIdentity.libraryId,workId:'work',name:'내 컬렉션',entityRevision:4}]},state);
  expect(screen.getByRole('button',{name:'앞표지: 지금 것 유지'})).toBeTruthy();
  fireEvent.click(screen.getByRole('button',{name:'앞표지: 지금 것 유지'}));
  const keep=screen.getByRole('radio',{name:/지금 것 유지/});expect(keep).toHaveAttribute('aria-checked','true');expect(keep).toHaveTextContent('직접 고름');
  fireEvent.click(screen.getByRole('button',{name:'닫기'}));
  details_();
  expect(screen.getByRole('checkbox',{name:'발매일 적용'})).not.toBeChecked();expect(screen.getAllByText('다름').length).toBeGreaterThan(0);expect(screen.getByText(/이미 연결됨/)).toBeTruthy();expect(screen.queryByRole('checkbox',{name:'女優 넣기'})).toBeNull();
});
it('requires explicit target for several matches and offers a new work',()=>{
  chooser({...inboxFixture,matches:[{libraryId:inboxIdentity.libraryId,workId:'a',name:'첫 컬렉션',entityRevision:1},{libraryId:inboxIdentity.libraryId,workId:'b',name:'둘째 컬렉션',entityRevision:1}]});
  expect(screen.getByRole('button',{name:'적용'})).toBeDisabled();expect(screen.getByText('넣을 곳을 고르세요')).toBeTruthy();
  fireEvent.click(screen.getByRole('radio',{name:/새 컬렉션/}));expect(screen.getByRole('button',{name:'만들기'})).not.toBeDisabled();
});
it('starts a spine the server did not find as none, and privacy requests no jackets/covers',async()=>{
  localStorage.setItem(PRIVACY_MODE_KEY,'1');chooser({...inboxFixture,candidate:{...inboxFixture.candidate!,defaultSplit:{...inboxFixture.candidate!.defaultSplit,useSpine:false}}});
  const spine=screen.getByRole('button',{name:'책등: 비움'});fireEvent.click(spine);
  expect(screen.getByRole('radio',{name:/비우기/})).toHaveAttribute('aria-checked','true');
  await waitFor(()=>expect(mocks.native).not.toHaveBeenCalled());expect(screen.queryByAltText(/펼친 재킷/)).toBeNull();
});
it('moves a cut line on the tablet and applies with those lines',()=>{
  chooser();const line=screen.getByRole('slider',{name:'뒤표지와 책등 사이 선'});
  fireEvent.keyDown(line,{key:'ArrowLeft',shiftKey:true});expect(line).toHaveAttribute('aria-valuenow','368');
  fireEvent.click(screen.getByRole('button',{name:'만들기'}));
  expect(readInboxPlans()[0].choices.split).toEqual({x1:368,x2:422});
});
it('links an existing same-name person deterministically when their credit counts tie',()=>{
  chooser(inboxFixture,{...inboxAuthority,people:[{personId:'p1',displayName:'첫 배우',nameJa:'女優'},{personId:'p2',displayName:'둘째 배우',nameJa:'女優'}]});
  details_();
  expect(screen.getByRole('button',{name:'女優 인물 연결'})).toHaveTextContent('기존 인물');
  fireEvent.click(screen.getByRole('button',{name:'만들기'}));
  expect(readInboxPlans()[0].choices.people[0]).toMatchObject({action:'link',personId:'p1'});
});
it('keeps a durable pending acknowledgement visible when the server list no longer has the item',async()=>{
  const plan=createInboxPlan(inboxFixture,inboxAuthority,initialChoices(inboxFixture,null));plan.state='waiting';
  const key=Object.keys(localStorage).find(k=>k.startsWith('lakomics.av-inbox.apply.v1.'))!;localStorage.setItem(key,JSON.stringify([plan]));
  list=[];view();expect(await screen.findByText('확인 기다리는 중',{selector:'.ui-badge'})).toBeTruthy();
  expect(screen.getByRole('button',{name:'받은 품번 1',hidden:true})).toBeTruthy();
});

function stoppedPlan(){
  const plan=createInboxPlan(inboxFixture,inboxAuthority,initialChoices(inboxFixture,null));plan.state='blocked';plan.error='다른 기기의 변경과 겹침';
  const key=Object.keys(localStorage).find(k=>k.startsWith('lakomics.av-inbox.apply.v1.'))!;
  localStorage.setItem(key,JSON.stringify([plan]));return plan;
}
it('shows apply cancellation, disables discard and returns a stopped row to candidate available',async()=>{
  stoppedPlan();view();fireEvent.click(await screen.findByRole('button',{name:'적용 취소'}));
  expect(readInboxPlans()).toEqual([]);expect(await screen.findByRole('button',{name:'후보 보기'})).toBeTruthy();
  expect(screen.getByText('후보 있음',{selector:'.ui-badge'})).toBeTruthy();
});
it('disables rejection while rechecking a stopped plan',()=>{
  stoppedPlan();chooser();expect(screen.getByRole('button',{name:'거절'})).toBeDisabled();expect(screen.getByRole('status')).toHaveTextContent('다시 확인함 · 바뀐 항목 없음');
});
it('turns a candidate lost during recheck into cancellation only',async()=>{
  stoppedPlan();view();const recheck=await screen.findByRole('button',{name:'다시 확인'});
  details[inboxFixture.inbox.id]={...inboxFixture,candidate:null};fireEvent.click(recheck);
  await waitFor(()=>expect(screen.queryByRole('button',{name:'다시 확인'})).toBeNull());expect(screen.getByRole('button',{name:'적용 취소'})).toBeTruthy();
});
it('requires a target when multiple local pending works match',()=>{
  const plan=createInboxPlan(inboxFixture,inboxAuthority,initialChoices(inboxFixture,null));
  const key=Object.keys(localStorage).find(k=>k.startsWith('lakomics.av-inbox.apply.v1.'))!;
  localStorage.setItem(key,JSON.stringify([plan,{...plan,id:'another-plan',workId:'another-work'}]));
  chooser({...inboxFixture,inbox:{...inboxFixture.inbox,id:'pending-target'}});
  expect(screen.getByRole('button',{name:'적용'})).toBeDisabled();expect(screen.getAllByRole('radio').length).toBe(3);expect(screen.getByText('넣을 곳을 고르세요')).toBeTruthy();
});
it('shows a refreshed manual cover and filled field as keep instead of restoring the old overwrite choice',()=>{
  const state={...inboxAuthority,works:[inboxWork]};const plan=createInboxPlan(inboxFixture,state,initialChoices(inboxFixture,inboxWork));
  plan.state='blocked';plan.choices.surfaces.front='candidate';plan.choices.fields.releaseDate='2025-01-01';
  const key=Object.keys(localStorage).find(k=>k.startsWith('lakomics.av-inbox.apply.v1.'))!;localStorage.setItem(key,JSON.stringify([plan]));
  chooser(inboxFixture,{...state,works:[{...inboxWork,selection:{work:'new-manual'},details:{av:{...inboxWork.details.av,releaseDate:'2026-01-01'}}}]});
  expect(screen.getByRole('button',{name:'앞표지: 지금 것 유지'})).toBeTruthy();
  details_();expect(screen.getByRole('checkbox',{name:'발매일 적용'})).not.toBeChecked();expect(screen.getByRole('status')).toHaveTextContent('앞표지의 현재 선택 · 출시일 바뀜');
});

it('downloads no row thumbnails while privacy mode is enabled',async()=>{
  localStorage.setItem(PRIVACY_MODE_KEY,'1');view();await screen.findByRole('button',{name:'후보 보기'});
  await waitFor(()=>expect(mocks.native).not.toHaveBeenCalled());expect(screen.queryByRole('img')).toBeNull();
});
it('keeps a pending performer linked instead of creating another person for a second inbox candidate',()=>{
  createInboxPlan(inboxFixture,inboxAuthority,initialChoices(inboxFixture,null));
  chooser({...inboxFixture,inbox:{...inboxFixture.inbox,id:'second-with-person'}});
  details_();expect(screen.getByText(/이미 연결됨/)).toBeTruthy();expect(screen.queryByRole('checkbox',{name:'女優 넣기'})).toBeNull();
  fireEvent.click(screen.getByRole('button',{name:'적용'}));expect(readInboxPlans().find(p=>p.id==='second-with-person')?.choices.people[0].action).toBe('link');
});

it('reuses an exact Japanese-name identity even when its previous credit was a director',()=>{
  chooser(inboxFixture,{...inboxAuthority,people:[{personId:'director',displayName:'감독',nameJa:'女優'}],works:[{...inboxWork,details:{av:{productCode:'OTHER-1',genres:[]}},avCredits:[{personId:'director',role:'director',order:0}]}]});
  details_();
  expect(screen.getByRole('button',{name:'女優 인물 연결'})).toHaveTextContent('기존 인물');
  expect(screen.getByRole('textbox',{name:'女優 한국어 이름'})).toBeDisabled();
  fireEvent.click(screen.getByRole('button',{name:'만들기'}));
  expect(readInboxPlans()[0].choices.people[0]).toMatchObject({action:'link',personId:'director'});
});
