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
import {SCHEDULE_ABSENT_NOTE} from './CollectionReleases';
import {commitReleases, confirmReleaseEvents, loadShelf, releaseStore, resetReleaseStore} from './releaseStore';
import {actionableReleases, countsForEvents, koreanReleases, passiveReleases, releaseBoardEntry, releaseCaption, releaseCounts, releaseInboxItem} from './collectionReleasesModel';
import {groupInbox, koreanVolumeLine, releaseLine} from '../src/collections/releaseCaption';
import {japanReleaseLedger, koreanReleaseLedger} from '../src/collections/releaseLedger';
import type {CollectionSummary as SharedSummary} from '../src/library/types';

const LIBRARY='e'.repeat(32);
const KINDS=['new_volume','release_date_changed','release_status_changed'];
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
const emptyEntry=()=>within(shortcuts()).findByRole('button',{name:'신간'});
const workRow=(name:string)=>screen.findByRole('row',{name});
async function openReleases(backRef?:{current:(()=>boolean)|null}){
  const view=renderTab(backRef);
  selectManga();
  fireEvent.click(await waitForEntry('3'));
  await workRow('밤의 도서관');
  return view;
}
const tab=(name:string)=>screen.getByRole('radio',{name:new RegExp(`^${name}`)});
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

it('always shows the 신간 entry, with a count only while something is unread',async()=>{
  events=[];
  renderTab();
  selectManga();
  const button=await emptyEntry();
  await waitFor(()=>expect(releaseReads().length).toBeGreaterThan(0));
  expect(button.textContent).toBe('신간');
  expect(button.querySelector('.collection-shortcuts__count')).toBeNull();
  // Status changes count too: every read names all three kinds.
  expect(releaseReads().every(path=>new URLSearchParams(path.split('?')[1]).get('kinds')===KINDS.join(','))).toBe(true);
  cleanup(); resetReleaseStore();
  events=[event('e2','sea','kakao','release_status_changed',2,'upcoming','released')];
  renderTab();
  selectManga();
  await waitFor(()=>expect(releaseReads().length).toBeGreaterThan(0));
  await waitForEntry('1');
});

it('lists watched works as ledger rows with their unowned Korean volumes, new ones first',async()=>{
  await openReleases();
  expect(screen.getByRole('dialog',{name:'신간'})).toBeTruthy();
  expect(tab('한국 정발').getAttribute('aria-checked')).toBe('true');
  const counts=screen.getByLabelText('권별 집계');
  expect(counts.textContent).toMatch(/미소장\s*3권/);
  expect(counts.textContent).toMatch(/발매 예정\s*2권/);
  const night=await workRow('밤의 도서관');
  expect(night.textContent).toContain('3권까지 소장');
  expect(within(night).getByLabelText('새 알림 1개')).toBeTruthy();
  expect(within(night).getByText('4권')).toBeTruthy();
  expect(within(night).getByText('5권')).toBeTruthy();
  expect(night.textContent).toContain('10월 10일 발매 예정');
  expect(night.textContent).toContain('D-15');
  expect(within(night).getByText('6권')).toBeTruthy();
  expect(night.textContent).toContain('발매일 미정');
  const sea=await workRow('바다의 시간');
  expect(sea.textContent).toContain('소장 기록 없음');
  expect(sea.querySelector('[data-chip-kind="new"]')?.textContent).toContain('2권');
  // Unread first, by date; fully owned and watch-off works are not rows.
  expect(workOrder()).toEqual(['밤의 도서관','바다의 시간']);
  // The watch-off work's unread event still has a place, as a plain notification.
  const passive = screen.getByRole('region',{name:'조용한 숲'});
  expect(passive.textContent).toContain('2권 새로 나옴 · 10.1');
  expect(passive.textContent).toContain('한국 정발');
  expect(within(passive).queryByLabelText(/새 알림/)).toBeNull();
  expect(within(passive).queryByRole('button',{name:'조용한 숲 확인'})).toBeNull();
});

it('shows how far the Japanese edition is ahead, newly found volumes marked',async()=>{
  await openReleases();
  expect(screen.getByRole('radio',{name:'한국 정발 2'})).toBeTruthy();
  fireEvent.click(screen.getByRole('radio',{name:'일본 2'}));
  const full=await workRow('가득 찬 서가');
  expect(full.textContent).toContain('한국보다 2권 앞섬');
  expect(full.querySelector('[data-chip-kind="new"]')?.textContent).toContain('4권');
  const night=await workRow('밤의 도서관');
  expect(night.textContent).toContain('9권까지 발매');
  expect(night.textContent).toContain('한국보다 3권 앞섬');
  expect(workOrder()).toEqual(['가득 찬 서가','밤의 도서관']);
});

it('keeps passive events only for 30 days, without counting unknown works or retired providers',()=>{
  const recent=events[3];
  const samples=[recent,
    {...recent,eventId:'edge',detectedAt:new Date(Date.now()-30*86400000).toISOString()},
    {...recent,eventId:'old',detectedAt:new Date(Date.now()-31*86400000).toISOString()},
    {...recent,eventId:'future',detectedAt:new Date(Date.now()+86400000).toISOString()},
    {...recent,eventId:'invalid',detectedAt:'invalid'},
    {...recent,eventId:'unknown',collectionId:'unknown'},
    {...recent,eventId:'retired',provider:'aladin' as const}];
  expect(passiveReleases(samples,works).map(item=>item.eventId)).toEqual(['e4','edge']);
  expect(countsForEvents(actionableReleases([...events,...samples],works))).toEqual({unread:3,byCollection:{night:1,sea:1,full:1}});
  expect(acks()).toEqual([]);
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

it('confirms one work and keeps its released volumes visible',async()=>{
  await openReleases();
  fireEvent.click(screen.getByRole('button',{name:'바다의 시간 확인'}));
  await waitFor(()=>expect(acks()).toHaveLength(1));
  expect(acks()).toEqual([{version:1,operationId:expect.any(String),eventIds:['e2']}]);
  const sea=await workRow('바다의 시간');
  expect(sea.textContent).toContain('1–2권');
  expect(sea.querySelector('[data-chip-kind="new"]')).toBeNull();
  expect(screen.queryByRole('button',{name:'바다의 시간 확인'})).toBeNull();
  fireEvent.click(screen.getByRole('button',{name:'신간 닫기'}));
  await waitForEntry('2');
});

it('confirms only watched events by exact ID, the passive information staying',async()=>{
  await openReleases();
  fireEvent.click(screen.getByRole('button',{name:'모두 확인'}));
  const dialog=await screen.findByRole('dialog',{name:'모두 확인할까요?'});
  expect(dialog.textContent).toContain('한국 정발과 일본의 새 알림 3개');
  fireEvent.click(within(dialog).getByRole('button',{name:'모두 확인'}));
  await waitFor(()=>expect((screen.getByRole('button',{name:'모두 확인'}) as HTMLButtonElement).disabled).toBe(true));
  expect(acks()).toEqual([{version:1,operationId:expect.any(String),eventIds:['e1','e2','e3']}]);
  expect(events.map(item=>item.eventId)).toEqual(['e4']);
  expect((await workRow('밤의 도서관')).textContent).toContain('10월 10일 발매 예정');
  expect(screen.queryByLabelText(/새 알림 \d+개/)).toBeNull();
  expect(screen.getByRole('region',{name:'조용한 숲'})).toBeTruthy();
  fireEvent.click(screen.getByRole('button',{name:'신간 닫기'}));
  expect((await emptyEntry()).querySelector('.collection-shortcuts__count')).toBeNull();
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

it('says the PC needs an update when no release schedule is published, still listing notifications',async()=>{
  works=initialWorks().map(({releaseSchedule:_schedule,...work})=>work);
  renderTab();
  selectManga();
  fireEvent.click(await waitForEntry('3'));
  expect((await screen.findByRole('note')).textContent).toBe(SCHEDULE_ABSENT_NOTE);
  const notice=await screen.findByRole('region',{name:'밤의 도서관'});
  expect(notice.textContent).toContain('5권 새로 나옴 · 10.10');
  expect(screen.queryByRole('table')).toBeNull();
  expect(screen.queryByText('신간 알림을 켠 만화가 없습니다')).toBeNull();
});

it('offers a retry when the release information cannot be read',async()=>{
  renderTab();
  await waitFor(()=>expect(releaseReads().length).toBeGreaterThan(0));
  offline=true;
  selectManga();
  const button=await waitForEntry();
  fireEvent.click(button);
  const alert=await screen.findByRole('alert');
  expect(alert.textContent).toContain('연결을 확인한 뒤 다시 시도해 주세요.');
  offline=false;
  fireEvent.click(within(alert).getByRole('button',{name:'다시 시도'}));
  await workRow('밤의 도서관');
  // The only release routes are the client read and 확인; publisher routes are never touched.
  expect(mocks.api.mock.calls.every(([path])=>!String(path).includes('/releases/reads')&&!String(path).includes('/releases/unread'))).toBe(true);
});

it('words the grid 신간 marker from the unread count and the schedule, in priority',()=>{
  const today='2026-09-25';
  const [night,sea,quiet,full]=works;
  // (a) Unread: the unowned Korean volumes already out, and the latest of their dates.
  expect(releaseCaption(night,1,3,true,today)).toEqual({kind:'new',text:'신간 4권',date:'9.16'});
  expect(releaseCaption(night,2,1,true,today)).toEqual({kind:'new',text:'신간 2–4권',date:'9.16'});
  // No owned count: only the newest volume is named.
  expect(releaseCaption(sea,1,null,true,today)).toEqual({kind:'new',text:'신간 2권',date:'9.20'});
  expect(releaseCaption(quiet,1,0,false,today)).toBeNull();
  // Unread news the schedule cannot name (a MangaDex volume): the count.
  expect(releaseCaption(full,1,2,true,today)).toEqual({kind:'new',text:'신간 알림 1',date:null});
  // (b) Nothing unread, watched: Korean volumes out but not owned, as on the 신간 screen.
  expect(releaseCaption(night,0,3,true,today)).toEqual({kind:'out',text:'신간 4권',date:'9.16'});
  expect(releaseCaption(sea,0,null,true,today)).toEqual({kind:'out',text:'신간 2권',date:'9.20'});
  const screenRow=koreanReleases([night],()=>3,[],today)[0];
  expect(screenRow.volumes.filter(volume=>volume.released).map(volume=>volume.volumeNumber)).toEqual([4]);
  // (c) Nothing out: the soonest dated pre-registered volume, with the year when it differs.
  expect(releaseCaption(night,0,4,true,today)).toEqual({kind:'ahead',text:'5권 예약',date:'10.10'});
  expect(releaseCaption(night,0,3,true,'2025-12-30')).toEqual({kind:'ahead',text:'4권 예약',date:'2026.9.16'});
  // 신간 알림 off, or nothing unowned: no marker.
  expect(releaseCaption(night,0,3,false,today)).toBeNull();
  expect(releaseCaption(full,0,2,true,today)).toBeNull();
  // Games and movies: only unread notices, as a count.
  expect(releaseCaption({...night,type:'game'},3,0,true,today)).toEqual({kind:'new',text:'신간 알림 3',date:null});
  expect(releaseCaption({...night,type:'movie'},0,0,true,today)).toBeNull();
});

it('shows the 신간 marker after the year and stars in the manga grid, with nothing on the cover',async()=>{
  works=works.map(work=>({...work,year:2020,myScore:work.id==='night'?4.5:null}));
  renderTab();
  selectManga();
  await waitForEntry('3');
  const tile=(name:string)=>screen.getByText(name,{selector:'.collection-grid .collection-title'}).closest('button')!;
  await waitFor(()=>expect(tile('밤의 도서관').querySelector('.collection-release-line.is-new')?.textContent).toBe('신간 4권 · 9.16'));
  // One meta line: the year, the stars, then the marker (DOM reversed for the narrow-tile drop).
  const meta=tile('밤의 도서관').querySelector('.collection-card-meta')!;
  expect(meta.querySelector('.collection-date')!.textContent).toBe('2020');
  expect(meta.querySelector('.collection-card-meta__tail .collection-score')!.getAttribute('aria-label')).toBe('내 별점 4.5점');
  expect(meta.querySelector('.collection-card-meta__tail')!.textContent).toBe('4.5·신간 4권 · 9.16');
  expect(tile('밤의 도서관').querySelector('.collection-art .collection-release-badge,.collection-release-badge')).toBeNull();
  expect(tile('가득 찬 서가').querySelector('.collection-release-line')!.textContent).toBe('신간 알림 1');
  cleanup(); resetReleaseStore();
  // Everything read: a watched work shows its unowned Korean volume out, or the next pre-registered one.
  events=[];
  works=works.map(work=>work.id==='sea'?{...work,ownedVolumes:[{editionIndex:0,count:2}],releaseSchedule:{kakao:kakao(0,[[1,'2026-08-01','released'],[2,'2026-09-20','released'],[3,'2026-11-02',null]]),mangadex:null}}:work);
  renderTab();
  selectManga();
  await emptyEntry();
  await waitFor(()=>expect(tile('밤의 도서관').querySelector('.collection-release-line.is-out')?.textContent).toBe('신간 4권 · 9.16'));
  expect(tile('바다의 시간').querySelector('.collection-release-line.is-ahead')!.textContent).toBe('3권 예약 · 11.2');
  expect(tile('바다의 시간').querySelector('.collection-card-meta')!.textContent).toBe('3권 예약 · 11.22020');
  expect(tile('가득 찬 서가').querySelector('.collection-release-line')).toBeNull();
  expect(tile('조용한 숲').querySelector('.collection-release-line')).toBeNull();
  expect(tile('조용한 숲').querySelector('.collection-card-meta')!.textContent).toBe('2020');
});

it('reopens the 신간 screen from what it read, reading again only after the publication moved',async()=>{
  const shelfReads=()=>mocks.api.mock.calls.map(([path])=>String(path)).filter(path=>path.startsWith('/v1/collections?')&&path.includes('type=manga')&&path.includes('sort=name&direction=asc')).length;
  const eventReads=()=>releaseReads().filter(path=>new URLSearchParams(path.split('?')[1]).get('limit')==='100').length;
  const backRef:{current:(()=>boolean)|null}={current:null};
  const view=await openReleases(backRef);
  await waitFor(()=>expect([shelfReads(),eventReads()]).toEqual([1,1]));
  const reopen=async()=>{
    act(()=>{expect(backRef.current!()).toBe(true);});
    await waitFor(()=>expect(screen.queryByRole('row',{name:'밤의 도서관'})).toBeNull());
    fireEvent.click(await waitForEntry('3'));
    return workRow('밤의 도서관');
  };
  const calls=mocks.api.mock.calls.length;
  // Shown at once from the kept copy, without a single request.
  expect((await reopen()).textContent).toContain('10월 10일 발매 예정');
  expect(mocks.api.mock.calls.length).toBe(calls);
  // The PC publishes: the status check sees a new revision, and the next show reads once.
  const gridReads=()=>mocks.api.mock.calls.filter(([path])=>String(path).startsWith('/v1/collections?')&&String(path).includes('type=manga')&&String(path).includes('showcase=false')&&String(path).includes('sort=media_date')).length,grid=gridReads();
  expect(view.container.querySelector('.collection-grid .collection-title')?.textContent).toBeTruthy();
  expect(screen.queryByRole('group',{name:'컬렉션 바로가기'})).toBeNull();
  await waitFor(()=>expect(mocks.api.mock.calls.some(([path])=>path==='/v1/collections/status')).toBe(true));
  act(()=>{expect(backRef.current!()).toBe(true);});
  publication='r2';
  // Returning refreshes the shared shelf and inbox for the shortcut and card counts.
  view.rerender(<Collections active={false} paused={false} backRef={backRef}/>);
  view.rerender(<Collections active paused={false} backRef={backRef}/>);
  await waitFor(()=>expect(gridReads()).toBeGreaterThan(grid));
  await waitFor(()=>expect([shelfReads(),eventReads()]).toEqual([2,2]));
  fireEvent.click(await waitForEntry('3'));
  await workRow('밤의 도서관');
  await waitFor(()=>expect([shelfReads(),eventReads()]).toEqual([2,2]));
});

it('uses a shelf Home already read for this publication, reading only the unread events',async()=>{
  const shelfReads=()=>mocks.api.mock.calls.map(([path])=>String(path)).filter(path=>path.startsWith('/v1/collections?')&&path.includes('type=manga')&&path.includes('sort=name&direction=asc')).length;
  await loadShelf(new AbortController().signal);
  expect(shelfReads()).toBe(1);
  const view=render(<Collections active paused={false} backRef={{current:null}} request={{kind:'releases',key:1}}/>);
  // Home's 신간 tile opens the screen directly.
  expect((await workRow('밤의 도서관')).textContent).toContain('10월 10일 발매 예정');
  expect(shelfReads()).toBe(1);
  expect(releaseReads().filter(path=>new URLSearchParams(path.split('?')[1]).get('limit')==='100')).toHaveLength(1);
  // Home's 발매 예정 row opens one work's detail.
  view.rerender(<Collections active paused={false} backRef={{current:null}} request={{kind:'work',id:'sea',key:2}}/>);
  await waitFor(()=>expect(mocks.api.mock.calls.some(([path])=>path==='/v1/collections/sea')).toBe(true));
});

it('returns to Home from the entry level Home opened, after closing deeper levels first',async()=>{
  const backRef:{current:(()=>boolean)|null}={current:null},home=vi.fn();
  const view=render(<Collections active paused={false} backRef={backRef} request={{kind:'releases',key:1}} onReturnHome={home}/>);
  // 신간 → a work: Back closes the work back to 신간 and stays inside.
  fireEvent.click(within(await workRow('밤의 도서관')).getByRole('button',{name:'밤의 도서관'}));
  await screen.findByRole('heading',{level:1,name:'밤의 도서관'});
  act(()=>{expect(backRef.current!()).toBe(true);});
  await workRow('밤의 도서관');
  expect(home).not.toHaveBeenCalled();
  // The inbox opened from Home returns there when its overlay closes.
  fireEvent.click(screen.getByRole('button',{name:'신간 닫기'}));
  expect(home).toHaveBeenCalledTimes(1);
  // A work opened directly from Home returns Home from the detail (Android Back).
  view.rerender(<Collections active paused={false} backRef={backRef} request={{kind:'work',id:'sea',key:2}} onReturnHome={home}/>);
  await screen.findByRole('heading',{level:1,name:'바다의 시간'});
  act(()=>{expect(backRef.current!()).toBe(true);});
  expect(home).toHaveBeenCalledTimes(2);
});

it('keeps Collections Back inside the tab when the screen was not opened from Home',async()=>{
  const backRef:{current:(()=>boolean)|null}={current:null};
  await openReleases(backRef);
  act(()=>{expect(backRef.current!()).toBe(true);});
  await waitForEntry('3');
  expect(backRef.current!()).toBe(false);
});

it('switches regions through the shared category swap after the first covers, the region bar still',async()=>{
  await openReleases();
  swaps.calls.length=0;
  fireEvent.click(tab('일본'));
  // The Korean ledger stays until the swap commits the Japanese one.
  expect(screen.getByRole('table',{name:'한국 정발 신간'})).toBeTruthy();
  await screen.findByRole('table',{name:'일본 신간'});
  const releases=document.querySelector('.collection-releases');
  expect(swaps.calls).toEqual([{forward:true,target:releases,still:releases!.querySelector('.release-ledger__bar')}]);
  fireEvent.click(tab('한국 정발'));
  await screen.findByRole('table',{name:'한국 정발 신간'});
  expect(swaps.calls.at(-1)?.forward).toBe(false);
});

it('gives the ledger rows the first-batch entrance on each visit, not on a region switch',async()=>{
  const animate=vi.fn(()=>({cancel:vi.fn()}));
  vi.stubGlobal('CSS',{supports:()=>false});
  Object.defineProperty(HTMLElement.prototype,'animate',{configurable:true,value:animate});
  try{
    await openReleases();
    const rises=()=>animate.mock.calls.filter((call,i)=>(animate.mock.contexts[i] as unknown as HTMLElement).tagName==='TR'&&(call as unknown as Keyframe[][])[0][0].transform==='translateY(8px) scale(.98)').length;
    await waitFor(()=>expect(rises()).toBe(2));
    fireEvent.click(tab('일본'));
    await screen.findByRole('table',{name:'일본 신간'});
    expect(rises()).toBe(2);
  }finally{delete (HTMLElement.prototype as Partial<HTMLElement>).animate;vi.unstubAllGlobals();}
});
