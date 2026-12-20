import {act, cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {setOutboxConnection} from './outboxConnection';
import type {CollectionDetail, CollectionPage, CollectionSummary, ReleaseSchedule} from './collectionModel';
import type {ReleaseEvent} from './collectionReleasesModel';

const mocks=vi.hoisted(()=>({api:vi.fn(),native:vi.fn()}));
vi.mock('./transport',async()=>{
  const actual=await vi.importActual<typeof import('./transport')>('./transport');
  return {...actual,api:mocks.api,native:mocks.native};
});
vi.mock('./media',()=>({mediaTicket:vi.fn()}));
const swaps=vi.hoisted(()=>({calls:[] as {forward:boolean;target?:unknown;still?:unknown}[]}));
// The real shared swap (jsdom has no View Transitions, so it commits at once); calls are recorded.
vi.mock('../src/shared/motion/viewSwap',async()=>{
  const actual=await vi.importActual<typeof import('../src/shared/motion/viewSwap')>('../src/shared/motion/viewSwap');
  return {...actual,swapSegment:(owner:object,options:Parameters<typeof actual.swapSegment>[1])=>{swaps.calls.push({forward:options.forward,target:options.target,still:options.still});return actual.swapSegment(owner,options);}};
});
import {ApiError} from './transport';
import {Collections} from './Collections';
import { commitReleases, confirmReleaseEvents, releaseStore, resetReleaseStore } from './releaseStore';
import { koreanReleases, releaseBoardEntry, releaseCounts, releaseInboxItem } from './collectionReleasesModel';
import {groupInbox, koreanVolumeLine, releaseLine} from '../src/collections/releaseCaption';
import {japanReleaseLedger, koreanReleaseLedger} from '../src/collections/releaseLedger';
import type {CollectionSummary as SharedSummary} from '../src/library/types';

const LIBRARY='e'.repeat(32);
const kakao=(editionIndex:number,volumes:[number,string|null,'upcoming'|'released'|null][]):ReleaseSchedule['kakao']=>({editionIndex,checkedAt:'2026-09-25T00:00:00Z',volumes:volumes.map(([volumeNumber,date,status])=>({volumeNumber,date,status}))});
const mangadex=(latestVolume:number):ReleaseSchedule['mangadex']=>({checkedAt:null,latestVolume,volumes:Array.from({length:latestVolume},(_,i)=>({volumeNumber:i+1,editionIndex:null}))});
const initialWorks=():CollectionSummary[]=>[
  // 3 owned; 4 out, 5 pre-registered with a future date (no status), 6 announced without a date.
  {id:'night',name:'밤의 도서관',type:'manga',showcase:false,releaseWatch:{enabled:true,available:true},ownedVolumes:[{editionIndex:0,count:3}],
    releaseSchedule:{kakao:kakao(0,[[1,'2025-01-01','released'],[2,'2025-05-01','released'],[3,'2026-01-10','released'],[4,'2026-09-16','released'],[5,'2026-10-10',null],[6,null,'upcoming']]),mangadex:mangadex(9)}},
  // Never tracked: every Korean volume is unowned.
  {id:'sea',name:'바다의 시간',type:'manga',showcase:false,releaseWatch:{enabled:true,available:true},ownedVolumes:[],
    releaseSchedule:{kakao:kakao(0,[[1,'2026-08-01','released'],[2,'2026-09-20','released']]),mangadex:null}},
  // 신간 알림 off: never listed, even with unowned volumes.
  {id:'quiet',name:'조용한 숲',type:'manga',showcase:false,releaseWatch:{enabled:false,available:true},ownedVolumes:[{editionIndex:0,count:0}],
    releaseSchedule:{kakao:kakao(0,[[1,'2026-09-01','released']]),mangadex:mangadex(3)}},
  // Everything Korean owned: only on the 일본 tab.
  {id:'full',name:'가득 찬 서가',type:'manga',showcase:false,releaseWatch:{enabled:true,available:true},ownedVolumes:[{editionIndex:0,count:2}],
    releaseSchedule:{kakao:kakao(0,[[1,'2026-01-01','released'],[2,'2026-05-01','released']]),mangadex:mangadex(4)}},
];
let works:CollectionSummary[];
const event=(eventId:string,collectionId:string,provider:ReleaseEvent['provider'],kind:ReleaseEvent['kind'],volumeNumber:number,previousValue:string|null,currentValue:string|null):ReleaseEvent=>
  ({eventId,collectionId,collectionName:initialWorks().find(work=>work.id===collectionId)!.name,provider,kind,volumeNumber,previousValue,currentValue,detectedAt:new Date().toISOString(),read:false,readAt:null});
let events:ReleaseEvent[], offline:boolean, editsOffline:boolean, publication:string;
const acks=()=>mocks.api.mock.calls.filter(([path])=>path==='/v1/collections/releases/acknowledge').map(([, ,body])=>body as Record<string,unknown>);
const releaseReads=()=>mocks.api.mock.calls.map(([path])=>String(path)).filter(path=>path.startsWith('/v1/collections/releases?'));
const listReply=()=>{
  const counts:Record<string,number>={};
  for(const item of events)counts[item.collectionId]=(counts[item.collectionId]??0)+1;
  return {version:1,revision:1,generation:'g',publishedAt:null,counts:{unread:events.length,collections:Object.entries(counts).sort().map(([collectionId,unread])=>({collectionId,unread}))},items:events,nextCursor:null,hasMore:false};
};

beforeEach(()=>{setOutboxConnection('https://a.example');resetReleaseStore();
  vi.useFakeTimers({toFake:['Date']});vi.setSystemTime(new Date(2026,8,25,12));
  localStorage.clear();for(const kind of ['game','manga','movie','av'])localStorage.setItem(`lakomics.mobile.collectionView.${kind}.v1`,JSON.stringify({layout:'grid',perRow:4}));mocks.api.mockReset();mocks.native.mockReset();offline=false;editsOffline=false;publication='r1';works=initialWorks();
  events=[
    event('e1','night','kakao','new_volume',5,null,'2026-10-10'),
    event('e2','sea','kakao','release_status_changed',2,'upcoming','released'),
    event('e3','full','mangadex','new_volume',4,null,null),
    event('e4','quiet','kakao','new_volume',2,null,'2026-10-01'),
  ];
  mocks.api.mockImplementation(async(path:string,_signal:unknown,body?:Record<string,unknown>)=>{
    if(path==='/v1/collections/status')return {revision:publication,capabilities:{collectionPersonalEdit:true,collectionTrackingEdit:true},libraryId:LIBRARY};
    if(path==='/v1/collections/personal-edits'){if(editsOffline)throw new ApiError('연결을 확인한 뒤 다시 시도해 주세요.',null,null);return {version:1,operationId:body!.operationId,changed:true};}
    if(path.startsWith('/v1/collections/releases?')){if(offline&&new URLSearchParams(path.split('?')[1]).get('limit')==='100')throw new ApiError('연결을 확인한 뒤 다시 시도해 주세요.',null,null);return listReply();}
    if(path==='/v1/collections/releases/acknowledge'){
      const ids=body!.eventIds as string[]|undefined;
      const hit=events.filter(item=>ids?ids.includes(item.eventId):item.collectionId===body!.collectionId&&(body!.kinds as string[]).includes(item.kind));
      events=events.filter(item=>!hit.includes(item));
      return {version:1,operationId:body!.operationId,acknowledged:hit.map(item=>item.eventId),alreadyRead:[],missing:[],revision:2,lastSequence:hit.length};
    }
    if(path.startsWith('/v1/collections?')){const type=new URLSearchParams(path.split('?')[1]).get('type');return {ready:true,filterVersion:1,revision:publication,publishedAt:null,items:works.filter(work=>work.type===type),nextCursor:null} satisfies CollectionPage;}
    const id=path.split('/')[3];
    return {revision:'r1',item:{...works.find(work=>work.id===id)!,volumes:[],artworks:[]} satisfies CollectionDetail};
  });
  mocks.native.mockResolvedValue({url:'https://example.invalid/cover',expires_in:300});
});
afterEach(()=>{cleanup();vi.useRealTimers();vi.restoreAllMocks();});

const renderTab=(backRef:{current:(()=>boolean)|null}={current:null})=>render(<Collections active paused={false} backRef={backRef}/>);
const type=(name:string)=>screen.getByRole('radio',{name});
const selectManga=()=>fireEvent.click(type('만화'));
const shortcuts=()=>screen.getByRole('group',{name:'컬렉션 바로가기'});
const waitForEntry=async(unread?:string)=>{
  const button=await within(shortcuts()).findByRole('button',{name:unread===undefined?/^신간(?: \d+)?$/:`신간 ${unread}`});
  return button;
};
const workRow=(name:string)=>screen.findByRole('row',{name});
async function openReleases(backRef?:{current:(()=>boolean)|null}){
  const view=renderTab(backRef);
  selectManga();
  fireEvent.click(await waitForEntry('3'));
  await workRow('밤의 도서관');
  return view;
}
const workOrder=()=>screen.getAllByRole('row').map(row=>row.getAttribute('aria-label')).filter(Boolean);

it('computes unowned Korean volumes, including a future pre-registered one, nearest date first',()=>{
  const today='2026-09-25';
  const owned=(work:CollectionSummary,edition:number)=>work.ownedVolumes?.find(entry=>entry.editionIndex===edition)?.count??null;
  const rows=koreanReleases(works.filter(work=>work.releaseWatch!.enabled),owned,events,today);
  expect(rows.map(row=>row.work.id)).toEqual(['night','sea']);
  expect(rows[0].owned).toBe(3);
  expect(rows[0].volumes.map(volume=>koreanVolumeLine(volume,today))).toEqual(['4권 · 9월 16일 발매됨','5권 · 10월 10일 발매 예정','6권 · 발매일 미정']);
  expect(rows[0].volumes.map(volume=>volume.fresh)).toEqual([false,true,false]);
  expect(rows[1].owned).toBeNull();
  expect(rows[1].volumes.map(volume=>koreanVolumeLine(volume,today))).toEqual(['1권 · 8월 1일 발매됨','2권 · 9월 20일 발매됨']);
  // One more owned volume drops it from the list at once.
  expect(koreanReleases(works.slice(0,1),()=>5,[],today)[0].volumes.map(volume=>volume.volumeNumber)).toEqual([6]);
  expect(koreanReleases(works.slice(0,1),()=>6,[],today)).toEqual([]);
  // A date decides against today, whatever the PC's older status says; status only fills in for no date.
  const stale={...works[0],releaseSchedule:{kakao:kakao(0,[[1,'2026-09-20','upcoming'],[2,'2026-10-01','released'],[3,null,'released']]),mangadex:null}};
  expect(koreanReleases([stale],()=>0,[],today)[0].volumes.map(volume=>koreanVolumeLine(volume,today))).toEqual(['1권 · 9월 20일 발매됨','2권 · 10월 1일 발매 예정','3권 · 발매됨']);
  // A binding with no rows yet lists nothing; duplicated MangaDex volume numbers (other editions) do not inflate anything.
  expect(koreanReleases([{...stale,releaseSchedule:{kakao:kakao(0,[]),mangadex:null}}],()=>null,[],today)).toEqual([]);
  expect(koreanVolumeLine({volumeNumber:9,date:'2027-01-05',upcoming:true,released:false,fresh:false},today)).toBe('9권 · 2027년 1월 5일 발매 예정');
  // The published schedule in the PC's board shape feeds the shared ledger rules unchanged.
  const watching=(work:CollectionSummary)=>!!work.releaseWatch?.enabled;
  const board=new Map(works.map(work=>[work.id,releaseBoardEntry(work,owned,watching)]));
  const inbox=groupInbox(events.map(releaseInboxItem));
  const korean=koreanReleaseLedger(works as unknown as SharedSummary[],board,inbox,today);
  expect(korean.map(row=>[row.work.id,row.owned,row.chips.map(chip=>chip.label),row.status])).toEqual([['night',3,['4권','5권 10.10','6권 미정'],'NEW'],['sea',null,['1권','2권'],'NEW']]);
  // A queued owned count is what the board carries.
  expect(releaseBoardEntry(works[0],()=>5,watching).ownedVolumes).toEqual([{editionIndex:0,count:5}]);
  const japan=japanReleaseLedger(works as unknown as SharedSummary[],board,inbox,today);
  expect(japan.map(row=>[row.work.id,row.ahead])).toEqual([['full','한국보다 2권 앞섬'],['night','한국보다 3권 앞섬']]);
  expect(releaseLine(releaseInboxItem(events[1]))).toBe('2권 출간 예정 → 출간됨');
  expect(releaseCounts(listReply())).toEqual({unread:4,byCollection:{full:1,night:1,quiet:1,sea:1}});
});

it('clears the unread mark immediately, keeps other buttons and row positions, and masks stale re-reads',async()=>{
  await openReleases();
  const original=mocks.api.getMockImplementation()!;
  let finish!: (value: unknown)=>void;
  mocks.api.mockImplementation((path,...args)=>path==='/v1/collections/releases/acknowledge'
    ? new Promise(resolve=>{finish=resolve;}) : original(path,...args));
  const before=workOrder(), reads=releaseReads().length;
  const old=releaseStore.current;
  fireEvent.click(screen.getByRole('button',{name:'밤의 도서관 확인'}));
  expect(screen.queryByRole('button',{name:'밤의 도서관 확인'})).toBeNull();
  expect((screen.getByRole('button',{name:'바다의 시간 확인'}) as HTMLButtonElement).disabled).toBe(false);
  expect(workOrder()).toEqual(before);
  expect(within(await workRow('밤의 도서관')).queryByLabelText(/새 알림/)).toBeNull();
  act(()=>commitReleases({...old,events:[...old.events,{...events[0],eventId:'later'}]}));
  expect(releaseStore.current.events.map(item=>item.eventId)).toEqual(['e2','e3','e4','later']);
  await act(async()=>finish({acknowledged:['e1'],alreadyRead:[],missing:[],revision:2}));
  expect(acks()[0].eventIds).toEqual(['e1']);
  expect(releaseReads()).toHaveLength(reads);
  act(()=>commitReleases({...old,events:[...old.events,{...events[0],eventId:'later'}]}));
  expect(releaseStore.current.events.map(item=>item.eventId)).toEqual(['e2','e3','e4','later']);
});

it('restores only failed confirmations while another work succeeds',async()=>{
  await openReleases();
  let fail!: (reason: Error)=>void;
  const original=mocks.api.getMockImplementation()!;
  mocks.api.mockImplementation((path,...args)=>path==='/v1/collections/releases/acknowledge' && (args[1] as {eventIds:string[]}).eventIds.includes('e1')
    ? new Promise((_resolve,reject)=>{fail=reject;}) : original(path,...args));
  let pending!: Promise<unknown>;
  act(()=>{pending=confirmReleaseEvents([events[0]]).catch(error=>error);});
  fireEvent.click(screen.getByRole('button',{name:'바다의 시간 확인'}));
  await waitFor(()=>expect(acks()).toHaveLength(2));
  await act(async()=>{fail(new Error('offline'));await pending;});
  expect(screen.getByRole('button',{name:'밤의 도서관 확인'})).toBeTruthy();
  expect(screen.queryByRole('button',{name:'바다의 시간 확인'})).toBeNull();
});

it('opens a work, and a queued owned-count change updates the list when Back returns',async()=>{
  const backRef:{current:(()=>boolean)|null}={current:null};
  await openReleases(backRef);
  editsOffline=true;
  fireEvent.click(within(await workRow('밤의 도서관')).getByRole('button',{name:'밤의 도서관'}));
  await screen.findByRole('heading',{level:1,name:'밤의 도서관'});
  fireEvent.click(await screen.findByRole('button',{name:'소장 3권까지, 바꾸기'}));
  const dialog=await screen.findByRole('dialog',{name:'소장 권수'});
  fireEvent.change(within(dialog).getByRole('textbox',{name:'소장 권수'}),{target:{value:'5'}});
  fireEvent.click(within(dialog).getByRole('button',{name:'저장'}));
  await screen.findByRole('button',{name:/소장 5권까지, 전송 대기/});
  act(()=>{expect(backRef.current!()).toBe(true);});
  const night=await workRow('밤의 도서관');
  expect(screen.getByRole('dialog',{name:'신간'})).toBeTruthy();
  expect(night.textContent).toContain('5권까지 소장');
  expect(within(night).getByText('6권')).toBeTruthy();
  expect(night.textContent).toContain('발매일 미정');
  expect(night.textContent).not.toContain('10월 10일 발매 예정');
  expect(acks()).toEqual([]);
});

it('keeps Collections Back inside the tab when the screen was not opened from Home',async()=>{
  const backRef:{current:(()=>boolean)|null}={current:null};
  await openReleases(backRef);
  act(()=>{expect(backRef.current!()).toBe(true);});
  await waitForEntry('3');
  expect(backRef.current!()).toBe(false);
});
