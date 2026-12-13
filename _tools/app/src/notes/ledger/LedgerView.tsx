/** PC frame and persistence for the shared subscription screen. */
import { useMemo, useState, useSyncExternalStore, type ReactNode } from "react";
import { ChevronLeftIcon, ChevronRightIcon } from "@heroicons/react/24/outline";
import { Button } from "../../shared/ui/Button";
import type { Note, NotesStore } from "../store";
import { addMonths, localToday } from "./cycle";
import { keepOnly, monthLabel, won, type Recurring } from "./model";
import { ledgerEntries, monthNotesOf, monthSummary } from "./summary";
import { ledgerSaveProblem, orderAfter } from "./entryWrites";
import { Dialog } from "../../shared/ui/Dialog";
import { LedgerContents } from "./LedgerContents";
import { RecurringEditor, type RecurringChanges } from "./LedgerEditors";
import "./ledger.css";
export { ledgerCard } from "./card";

const monthNumber = (month: string) => Number(month.slice(5, 7));

/** Notes list preview of a subscription note: this month's subscription total. */
export function ledgerPreview(ledger: Note, notes: Note[], today = localToday()): string {
  const month = today.slice(0, 7);
  const s = monthSummary(ledger, monthNotesOf(notes, ledger.id), month, today);
  return `${monthNumber(month)}월 구독 ${won(s.recurringThisMonth)}`;
}

export function LedgerView({ store, ledgerId, today, actions, children }: { store: NotesStore; ledgerId: string; today?: string; actions?: ReactNode; children?: ReactNode }) {
  const state = useSyncExternalStore(store.subscribe, store.snapshot);
  const ledger = state.notes.find((n) => n.id === ledgerId);
  return ledger ? <LedgerScreen store={store} ledger={ledger} notes={state.notes} today={today ?? localToday()} actions={actions}>{children}</LedgerScreen> : null;
}

function upsert<T extends { id: string }>(list: T[], item: T): T[] {
  return list.some((x) => x.id === item.id) ? list.map((x) => (x.id === item.id ? item : x)) : [...list, item];
}

function LedgerScreen({ store, ledger, notes, today, actions, children }: { store: NotesStore; ledger: Note; notes: Note[]; today: string; actions?: ReactNode; children?: ReactNode }) {
  const currentMonth = today.slice(0, 7);
  const [month, setMonth] = useState(currentMonth);
  const [editingRec, setEditingRec] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const monthNotes = useMemo(() => monthNotesOf(notes, ledger.id), [notes, ledger.id]);
  const entries = useMemo(() => ledgerEntries(monthNotes), [monthNotes]);
  const summary = useMemo(() => monthSummary(ledger, monthNotes, month, today, entries), [ledger, monthNotes, month, today, entries]);
  const recurring = ledger.recurring ?? [];

  function saveLedger(change: (current: Note) => Partial<Note>): boolean {
    const current = store.snapshot().notes.find((n) => n.id === ledger.id) ?? ledger;
    const next = { ...current, ...change(current) };
    const problem = ledgerSaveProblem(next);
    setError(problem);
    if (problem) return false;
    store.edit(next);
    return true;
  }

  function saveRecurring(id: string | null, draft: RecurringChanges) {
    return saveLedger((current) => {
      const list = current.recurring ?? [];
      const old = id ? list.find((r) => r.id === id) : undefined;
      return { recurring: upsert(list, { ...(old ?? { id: crypto.randomUUID(), order: orderAfter(list) }), ...draft } as Recurring) };
    });
  }

  return <div className="ledger" onKeyDown={e => {
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') { e.preventDefault(); e.stopPropagation(); setError(null); setEditingRec('new'); }
    else if (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { e.preventDefault(); setMonth(m => addMonths(m, e.key === 'ArrowLeft' ? -1 : 1)); }
  }}>
    {children}
    <div className="ledger-page">
      <div className="ledger-monthrow">
        <Button size="icon" variant="ghost" aria-label="이전 달" onClick={() => setMonth(addMonths(month, -1))}><ChevronLeftIcon /></Button>
        <h2>{monthLabel(month)}</h2>
        <Button size="icon" variant="ghost" aria-label="다음 달" onClick={() => setMonth(addMonths(month, 1))}><ChevronRightIcon /></Button>
        {month !== currentMonth && <Button size="sm" variant="quiet" onClick={() => setMonth(currentMonth)}>이번 달로</Button>}
        <span className="ledger-spacer" />
        <Button size="sm" variant="secondary" onClick={() => { setError(null); setEditingRec('new'); }}>구독 추가</Button>
        {actions}
      </div>
      {error && !editingRec && <p className="ledger-problem" role="alert">{error}</p>}
      <LedgerContents ledger={ledger} summary={summary} all={entries} today={today}
        onRecurring={r => { setError(null); setEditingRec(r?.id ?? 'new'); }}
        onKeepRecurring={id => saveLedger(c => ({ recurring: keepOnly(c.recurring ?? [], id) }))} />
    </div>
    {editingRec && <Dialog open title={recurring.find(r => r.id === editingRec)?.name ?? '구독 추가'} onClose={() => setEditingRec(null)}>
      <RecurringEditor key={editingRec} initial={recurring.find(r => r.id === editingRec)} today={today} error={error} onClose={() => setEditingRec(null)} onSave={d => saveRecurring(editingRec === 'new' ? null : editingRec, d)}
        onDelete={editingRec === 'new' ? undefined : () => saveLedger(c => ({ recurring: (c.recurring ?? []).filter(r => r.id !== editingRec) }))} />
    </Dialog>}
  </div>;
}
