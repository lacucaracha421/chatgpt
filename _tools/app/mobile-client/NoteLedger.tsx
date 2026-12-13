import { useEffect, useMemo, useState, type MutableRefObject } from 'react';
import { ChevronLeftIcon, ChevronRightIcon } from '@heroicons/react/24/outline';
import {TopBar} from './TopBar';
import { PinIcon, PinSolidIcon } from '../src/shared/ui/PinIcon';
import {Button, IconButton} from './ui';
import { keyBetween } from '../src/notes/model';
import type { Note, NotesStore } from '../src/notes/store';
import { addMonths, localToday } from '../src/notes/ledger/cycle';
import { keepOnly, ledgerLimitProblem, ledgerSizeProblem, monthLabel, type Recurring } from '../src/notes/ledger/model';
import { ledgerEntries, monthNotesOf, monthSummary } from '../src/notes/ledger/summary';
import { LedgerContents } from '../src/notes/ledger/LedgerContents';
import { RecurringSheet, type LedgerItemPatch } from './NoteLedgerSheets';
import '../src/notes/ledger/ledger.css';
import './ledger.css';

type LedgerSheet = { kind: 'recurring'; item: Recurring | null } | null;
const nextOrder = (list: { order: string }[]) => keyBetween(list.reduce<string | null>((max, item) => max === null || item.order > max ? item.order : max, null), null);

export function NoteLedger({ store, ledger, notes, loading, onLeave, onMore, backRef }: { store: NotesStore; ledger: Note; notes: Note[]; loading?: string | false; onLeave(): void; onMore(): void; backRef: MutableRefObject<(() => boolean) | null> }) {
  const today = localToday(), current = today.slice(0, 7);
  const [month, setMonth] = useState(current), [sheet, setSheet] = useState<LedgerSheet>(null), [problem, setProblem] = useState<string | null>(null);
  useEffect(() => { backRef.current = () => { if (sheet) { setSheet(null); return true; } return false; }; return () => { backRef.current = null; }; });
  const monthNotes = useMemo(() => monthNotesOf(notes, ledger.id), [notes, ledger.id]);
  const all = useMemo(() => ledgerEntries(monthNotes), [monthNotes]);
  const summary = monthSummary(ledger, monthNotes, month, today, all);
  const recurring = ledger.recurring ?? [];
  const openSheet = (next: LedgerSheet) => { setProblem(null); setSheet(next); };
  // ---- Writes. The latest store copy is edited, so several quick writes never drop one another.
  const latest=(id:string)=>store.snapshot().notes.find(n=>n.id===id);
  const fail=(reason:unknown)=>{setProblem(typeof reason==='string'?reason:'구독을 저장하지 못했습니다.');return false;};
  function write(note:Note|undefined,change:Partial<Note>):boolean {
    if(!note)return fail(null);
    const next={...note,...change};const limit=ledgerLimitProblem(next)??ledgerSizeProblem(next);
    if(limit)return fail(limit);
    setProblem(null);store.edit(next);return true;
  }
  const editLedger=(change:(ledger:Note)=>Partial<Note>)=>{const note=latest(ledger.id);return !!note&&write(note,change(note));};
  function saveRecurring(patch:LedgerItemPatch<Recurring>) {
    const note=latest(ledger.id);if(!note)return fail(null);
    const list=note.recurring??[],item=list.find(r=>r.id===patch.id);
    if(!item&&!patch.order)return fail('다른 기기에서 삭제된 구독입니다.');
    return write(note,{recurring:item?list.map(r=>r.id===patch.id?{...r,...patch}:r):[...list,patch as Recurring]});
  }

  return <div className="ledger-view">
    <TopBar back={{label:'메모 목록',onClick:onLeave}} crumbs={<button className="top-bar__crumbs" onClick={onLeave}>메모 ›</button>} title={ledger.title.trim()||'구독'} itemAction={<IconButton label={ledger.pinned?'고정 해제':'고정'} icon={PinIcon} activeIcon={PinSolidIcon} active={ledger.pinned} onClick={()=>editLedger(l=>({pinned:!l.pinned}))}/>} onMenu={onMore} loading={loading}/>

    <div className="ledger-page">
      <div className="ledger-monthrow"><IconButton label="이전 달" icon={ChevronLeftIcon} onClick={() => setMonth(addMonths(month, -1))} /><h2>{monthLabel(month)}</h2><IconButton label="다음 달" icon={ChevronRightIcon} onClick={() => setMonth(addMonths(month, 1))} />{month !== current && <Button size="sm" variant="quiet" onClick={() => setMonth(current)}>이번 달로</Button>}<span className="ledger-spacer" /><Button size="sm" variant="secondary" onClick={() => openSheet({ kind: 'recurring', item: null })}>구독 추가</Button></div>
      {problem && !sheet && <p className="ledger-problem" role="alert">{problem}</p>}
      <LedgerContents ledger={ledger} summary={summary} all={all} today={today}
        onRecurring={item => openSheet({ kind: 'recurring', item })}
        onKeepRecurring={id => editLedger(l => ({ recurring: keepOnly(l.recurring ?? [], id) }))} />
    </div>
    {sheet?.kind === 'recurring' && <RecurringSheet initial={sheet.item} order={nextOrder(recurring)} error={problem} onSave={saveRecurring} onClose={() => setSheet(null)} onDelete={sheet.item ? () => editLedger(l => ({ recurring: (l.recurring ?? []).filter(r => r.id !== sheet.item!.id) })) : undefined} />}
  </div>;
}
