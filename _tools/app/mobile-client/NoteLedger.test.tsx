import {NotesStore} from '../src/notes/store';
import {act,cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {Notes,mobileNotesRequest,type MobileNote} from './Notes';
import type {Recurring} from '../src/notes/ledger/model';
const mock=vi.hoisted(()=>({native:vi.fn()}));
vi.mock('./transport',()=>({native:mock.native,errorText:(e:Error)=>e.message}));

const rec=(id:string,name:string,amount:number,start:string,change:Partial<Recurring>={}):Recurring=>({id,name,amount,every:1,unit:'month',start,trial:false,until:null,memo:'',order:id,...change});
const LEDGER_ID='11111111-2222-4333-8444-555555555555';
const monthId=(month:string)=>`${month.replace('-','')}`.padEnd(32,'a');
const base={pinned:false,deleted:false,createdAt:'2026-09-01T00:00:00Z',updatedAt:'2026-09-20T00:00:00Z',localRevision:1,pending:false,conflict:false,body:''};
const ledger:MobileNote={...base,id:LEDGER_ID,type:'ledger',title:'구독',pinned:true,income:2300000,
  recurring:[rec('rent','월세',800000,'2026-01-01'),rec('insurance','보험',98400,'2026-01-05'),rec('phone','통신',55000,'2026-01-10'),rec('netflix','넷플릭스',17000,'2026-01-03'),
    rec('millie','밀리의 서재',29700,'2026-03-12',{every:3}),rec('coupang','쿠팡 와우',7890,'2026-01-27'),rec('gpt','ChatGPT Plus',28000,'2026-01-29'),
    rec('google','Google One',24000,'2026-03-14',{unit:'year'}),rec('nintendo','닌텐도 온라인',19900,'2025-11-02',{unit:'year',until:'2026-11-02'}),rec('disney','디즈니+',9900,'2026-10-01',{trial:true})],
  planned:[]};
const text:MobileNote={...base,id:'c'.repeat(32),title:'다음에 볼 작품',body:'메모'};

let db:MobileNote[]=[];
const saves=()=>mock.native.mock.calls.filter(([op])=>op==='notesSave').map(([,p])=>p as Record<string,unknown>);
function serve(notes:MobileNote[]){
  db=notes;
  mock.native.mockImplementation(async(op:string,p:Record<string,unknown>)=>{
    if(op==='notesLedgerMonthId')return {id:monthId(String(p.month))};
    if(op==='notesSave'){const note={...base,...db.find(n=>n.id===p.id),...p,localRevision:Number(p.expectedRevision)+1,pending:true,updatedAt:new Date().toISOString()} as MobileNote;db=[note,...db.filter(n=>n.id!==note.id)];return note;}
    return {unlocked:true,notes:db};
  });
}
beforeEach(()=>{mock.native.mockReset();vi.useFakeTimers({toFake:['Date'],now:new Date(2026,8,25,12)});serve([text,ledger]);});
afterEach(()=>{cleanup();vi.useRealTimers();});
const renderNotes=(backRef:{current:(()=>boolean)|null}={current:null})=>render(<Notes active backRef={backRef}/>);
async function openLedger(){fireEvent.click(await screen.findByRole('button',{name:/^구독/}));await screen.findByRole('region',{name:'구독'});}
const sheet=async()=>within(await screen.findByRole('dialog'));
const lastSave=(id:string)=>saves().filter(s=>s.id===id).at(-1)!;

const section=(name:string)=>within(screen.getByRole('region',{name}));
const openSub=(name:string)=>fireEvent.click(section('구독').getByRole('button',{name:new RegExp(`^${name}`)}));
it('renders existing ledgers as subscription summary and upcoming timeline',async()=>{
 renderNotes();await openLedger();
 expect(screen.getByLabelText('이번 달 결제').textContent).toBe('₩1,035,990');
 expect(screen.getByLabelText('구독 중').textContent).toContain('10개');
 expect(section('이번 달 결제·만료 예정').getAllByRole('listitem')).toHaveLength(2);
 expect(screen.queryByRole('region',{name:'지출'})).toBeNull();
 expect(screen.queryByRole('region',{name:'사고 싶은 것'})).toBeNull();
 expect(saves()).toHaveLength(0);
});
it('renders lifecycle pills, trial amount, reminders and next charge',async()=>{
 serve([text,{...ledger,recurring:[rec('r','무료',17000,'2026-09-28',{trial:true,trialFrom:'2026-06-28',remindDays:3}),rec('n','연간',120000,'2026-03-01',{unit:'year'}),rec('c','분기',30000,'2026-01-01',{every:3,until:'2026-10-01'})]}]);renderNotes();await openLedger();const subs=section('구독');
 for(const pill of ['매달','1년 갱신','3달마다','처음 3달 무료','무료 D-3','해지 예약'])expect(subs.getByText(pill)).toBeTruthy();expect(subs.getByRole('button',{name:/^연간/}).textContent).toContain('2027.3.1 · ₩120,000월 ₩10,000');expect(section('이번 달 결제·만료 예정').getByText('D-3')).toBeTruthy();
});
it('changes price and reminder, preserving old price and unknown fields',async()=>{
 serve([text,{...ledger,recurring:[rec('r','구독',10000,'2026-01-01',{extraField:'keep'})]}]);renderNotes();await openLedger();openSub('구독');let s=await sheet();
 fireEvent.click(s.getByRole('button',{name:'가격 바꾸기'}));fireEvent.change(s.getByLabelText('가격'),{target:{value:'8000'}});fireEvent.change(s.getByLabelText('가격 적용일'),{target:{value:'2026-09-25'}});fireEvent.change(s.getByLabelText('알림'),{target:{value:'7'}});fireEvent.click(s.getByRole('button',{name:'저장'}));await waitFor(()=>expect(screen.queryByRole('dialog')).toBeNull());
 expect((lastSave(LEDGER_ID).recurring as Recurring[])[0]).toMatchObject({amount:8000,priceHistory:[{until:'2026-09-25',amount:10000}],remindDays:7,extraField:'keep'});expect((lastSave(LEDGER_ID).recurring as Recurring[])[0]).not.toHaveProperty('trialFrom');openSub('구독');s=await sheet();expect(s.getByText('9.25에 ₩10,000에서 내림')).toBeTruthy();
});
it.each(['scheduled','now'])('cancels %s before the trial’s first charge',async mode=>{
 serve([text,{...ledger,recurring:[rec('r','구독',10000,'2026-10-01',{trial:true})]}]);renderNotes();await openLedger();openSub('구독');const s=await sheet();fireEvent.change(s.getByLabelText('해지'),{target:{value:mode}});fireEvent.click(s.getByRole('button',{name:'저장'}));await waitFor(()=>expect(lastSave(LEDGER_ID)).toBeTruthy());expect((lastSave(LEDGER_ID).recurring as Recurring[])[0]!.until).toBe(mode==='now'?'2026-09-25':'2026-10-01');
});
it('adds a cycle and trial, leaving optional fields absent on old name-only edits',async()=>{
 renderNotes();await openLedger();openSub('월세');let s=await sheet();fireEvent.change(s.getByLabelText('이름'),{target:{value:'집세'}});fireEvent.click(s.getByRole('button',{name:'저장'}));await waitFor(()=>expect(screen.queryByRole('dialog')).toBeNull());
 const rent=(lastSave(LEDGER_ID).recurring as Recurring[]).find(r=>r.id==='rent')!;for(const key of ['trialFrom','priceHistory','remindDays'])expect(rent).not.toHaveProperty(key);
 fireEvent.click(screen.getByRole('button',{name:'구독 추가'}));s=await sheet();fireEvent.change(s.getByLabelText('이름'),{target:{value:'새 구독'}});fireEvent.change(s.getByLabelText('가격'),{target:{value:'30000'}});fireEvent.click(s.getByRole('radio',{name:'N달마다'}));fireEvent.click(s.getByRole('radio',{name:'처음 1달 무료'}));fireEvent.change(s.getByLabelText('무료 개월'),{target:{value:'2'}});fireEvent.click(s.getByRole('button',{name:'저장'}));await waitFor(()=>expect(screen.queryByRole('dialog')).toBeNull());
 expect((lastSave(LEDGER_ID).recurring as Recurring[]).find(r=>r.name==='새 구독')).toMatchObject({every:3,trial:true,trialFrom:'2026-09-25',start:'2026-11-25'});
});
it('Android Back cancels a subscription deletion before closing the editor and keeps its draft',async()=>{
 renderNotes();await openLedger();openSub('월세');
 const editor=await sheet();
 fireEvent.change(editor.getByLabelText('이름'),{target:{value:'집세'}});
 fireEvent.click(editor.getByRole('button',{name:'삭제'}));
 const prompt=within(await screen.findByRole('dialog',{name:'구독 삭제'}));
 expect(prompt.getByText(/월세.*800,000/)).toBeTruthy();
 fireEvent(window,new Event('lakomics-back'));
 expect(screen.queryByRole('dialog',{name:'구독 삭제'})).toBeNull();
 expect((await sheet()).getByDisplayValue('집세')).toBeTruthy();
 expect(saves()).toHaveLength(0);
});
it('Back closes the subscription sheet before leaving the view',async()=>{
 const backRef:{current:(()=>boolean)|null}={current:null};renderNotes(backRef);await openLedger();fireEvent.click(screen.getByRole('button',{name:'구독 추가'}));await screen.findByRole('dialog');act(()=>{expect(backRef.current?.()).toBe(true);});await waitFor(()=>expect(screen.queryByRole('dialog')).toBeNull());expect(screen.getByRole('region',{name:'구독'})).toBeTruthy();act(()=>{expect(backRef.current?.()).toBe(true);});await waitFor(()=>expect(screen.queryByRole('region',{name:'구독'})).toBeNull());
});

it('merges only edited recurring fields into the synced latest item',async()=>{
  const store=new NotesStore(mobileNotesRequest);
  render(<Notes active findStore={store} backRef={{current:null}}/>);await openLedger();
  openSub('넷플릭스');
  const s=await sheet();fireEvent.change(s.getByLabelText('이름'),{target:{value:'새 이름'}});
  const latest={...ledger,localRevision:10,recurring:ledger.recurring!.map(item=>({...item,amount:99000,memo:'synced',priceHistory:[{until:'2026-09-24',amount:17000}],extraField:'new'}))};
  db=[latest,...db.filter(n=>n.id!==LEDGER_ID)];
  await act(()=>store.refresh());
  fireEvent.click(s.getByRole('button',{name:'저장'}));
  await waitFor(()=>expect(lastSave(LEDGER_ID)).toBeTruthy());
  const saved=(lastSave(LEDGER_ID).recurring as Recurring[]).find(item=>item.name==='새 이름');
  expect(saved).toMatchObject({amount:99000,memo:'synced',priceHistory:[{until:'2026-09-24',amount:17000}],extraField:'new'});
});
