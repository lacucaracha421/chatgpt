import { displayDate } from "../../shared/displayDate";
import { isEnded, localToday, nextCharge } from "./cycle";
import { monthNotesOf, monthSummary } from "./summary";
import { won } from "./model";
import type { Note } from "../store";

const monthNumber = (month: string) => Number(month.slice(5, 7));

/** Board card of a subscription note: this month's total and soonest renewal or expiration. */
export function ledgerCard(ledger: Note, notes: Note[], today = localToday()) {
  const month = today.slice(0, 7);
  const summary = monthSummary(ledger, monthNotesOf(notes, ledger.id), month, today);
  const now = new Date(`${today}T12:00:00`);
  const active = (ledger.recurring ?? []).filter(r => !isEnded(r, today));
  const upcoming = active.flatMap(r => {
    const next = nextCharge(r, today);
    if (next) return [{ date: next.date, text: `${r.trial && next.date === r.start ? "무료 끝" : "다음 결제"} ${displayDate(next.date, now)} · ${r.name}` }];
    if (r.until) return [{ date: r.until, text: `${displayDate(r.until, now)}까지 · ${r.name}` }];
    return [];
  }).sort((a, b) => a.date.localeCompare(b.date))[0];
  return {
    label: `${monthNumber(month)}월 구독`,
    amount: won(summary.recurringThisMonth),
    over: false,
    spentRatio: null as number | null,
    next: upcoming?.text ?? null,
  };
}
