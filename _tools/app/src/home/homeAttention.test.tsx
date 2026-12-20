import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Note } from '../notes/store';
import type { Recurring } from '../notes/ledger/model';
import { attentionRows, HOME_VISIT_KEY, newHomeArrivals, readHomeVisit, writeHomeVisit } from './homeAttentionModel';
import { useHomeVisit } from './useHomeVisit';
const today = '2026-10-30';
const note = (id: string, fields: Partial<Note> = {}): Note => ({ id, title:id, body:'', pinned:true, deleted:false, updatedAt:today, createdAt:today, localRevision:1, conflict:false, pending:false, ...fields });
const recurring = (fields: Partial<Recurring> = {}): Recurring => ({ id:'sub',name:'구독',amount:10000,every:1,unit:'month',start:'2026-11-01',trial:false,until:null,memo:'',order:'a',remindDays:2,...fields });
beforeEach(() => localStorage.clear());
afterEach(() => {cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals();});
describe('shared attention rows', () => {
  it('uses actual monthly charges including price history and yearly renewals', () => {
    const rows=attentionRows([note('ledger',{type:'ledger',recurring:[recurring({start:'2026-10-31',amount:20000,priceHistory:[{until:'2026-11-01',amount:10000}]}),recurring({id:'year',start:'2026-10-01',unit:'year',amount:120000,remindDays:null})]})],[],[],today);
    expect(rows[0]?.label).toBe('구독 이번 달 ₩130,000');
    expect(rows[0]?.secondary).toBe('다음 결제 D-1 · 구독');
  });
  it('deduplicates trial end and first charge, including D-day zero', () => {
    const rows = attentionRows([note('ledger',{type:'ledger',recurring:[recurring({trial:true})]})],[],[],'2026-11-01');
    expect(rows.filter(r=>r.days!==undefined)).toHaveLength(1);
    expect(rows[1]).toMatchObject({label:'구독 무료 끝남',days:0});
  });
  it('has no subscription row without subscriptions; excludes done, unpinned, archived, concealed and deleted notes', () => {
    expect(attentionRows([note('ledger',{type:'ledger',recurring:[]}),note('done',{body:'- [x] 끝'}),note('unpinned',{pinned:false,body:'- [ ] 남음'}),note('archive',{archived:true,body:'- [ ] 남음'}),note('hidden',{concealed:true,body:'- [ ] 남음'}),note('trash',{deleted:true,body:'- [ ] 남음'})],[],[],today)).toEqual([]);
  });
});
describe('device visit and NEW', () => {
  const item={key:'work',token:'work:2026-11-01',date:'2026-11-01',fresh:false};
  it('discovers passed dates after the previous visit and retains them on the next visit', () => {
    writeHomeVisit('pc',{lastVisit:new Date(2026,9,30,23,59).toISOString(),pending:[],opened:[]});
    const first=renderHook(()=>useHomeVisit('pc',[item],'2026-11-02',true,new Date(2026,10,2).toISOString()));
    expect(first.result.current.arrivals).toHaveLength(1); first.unmount();
    const next=renderHook(()=>useHomeVisit('pc',[item],'2026-11-03',true,new Date(2026,10,3).toISOString()));
    expect(next.result.current.arrivals).toHaveLength(1);
    act(()=>next.result.current.opened(item.token)); expect(next.result.current.arrivals).toEqual([]);
    expect(readHomeVisit('pc').opened).toContain(item.token);
  });
  it('does not resurrect an opened old release on consecutive daily reads with unread source data', () => {
    const unread = {...item, date: '2026-06-10', token: 'manga:work:2026-06-10:12', fresh: true};
    const first = renderHook(() => useHomeVisit('pc', [unread], '2026-10-09', true, '2026-10-09T12:00:00Z'));
    expect(first.result.current.arrivals).toEqual([unread]);
    act(() => first.result.current.opened(unread.token));
    first.unmount();
    for (const day of ['2026-10-10', '2026-10-11']) {
      const next = renderHook(() => useHomeVisit('pc', [unread], day, true, `${day}T12:00:00Z`));
      expect(next.result.current.arrivals).toEqual([]);
      expect(readHomeVisit('pc').opened).toContain(unread.token);
      next.unmount();
    }
  });
  it('acknowledges a successful empty first read without announcing old history', () => {
    const entered = new Date(2026, 10, 2).toISOString();
    const hook = renderHook(({ ready }) => useHomeVisit('pc', [], '2026-11-02', true, entered, ready), { initialProps: { ready: false } });
    expect(readHomeVisit('pc').lastVisit).toBeNull();
    hook.rerender({ ready: true });
    expect(readHomeVisit('pc').lastVisit).toBe(entered);
    hook.unmount();
    const next = renderHook(() => useHomeVisit('pc', [item], '2026-11-03', true, new Date(2026, 10, 3).toISOString(), true));
    expect(next.result.current.arrivals).toEqual([]);
  });
  it('uses the local date boundary, not the UTC date of a late-night visit', () => {
    const visit={lastVisit:new Date(2026,10,1,0,30).toISOString(),pending:[],opened:[]};
    expect(newHomeArrivals([item],visit,'2026-11-01')).toEqual([]);
  });
  it('keeps scopes separate and tolerates malformed or unavailable localStorage', () => {
    localStorage.setItem(HOME_VISIT_KEY+'pc','broken'); expect(readHomeVisit('pc').lastVisit).toBeNull();
    writeHomeVisit('pc',{lastVisit:'2026-10-30T12:00:00Z',pending:[item.token],opened:[]}); expect(readHomeVisit('tablet').pending).toEqual([]);
    vi.spyOn(Storage.prototype,'getItem').mockImplementation(()=>{throw new Error('disabled');});
    vi.spyOn(Storage.prototype,'setItem').mockImplementation(()=>{throw new Error('disabled');});
    expect(readHomeVisit('pc').pending).toEqual([]); expect(()=>writeHomeVisit('pc',{lastVisit:null,pending:[],opened:[]})).not.toThrow();
  });
});
