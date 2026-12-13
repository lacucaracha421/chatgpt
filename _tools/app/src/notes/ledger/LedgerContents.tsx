import { EmptyState } from "../../shared/ui/EmptyState";
import { useHorizontalWheel } from "../../shared/ui/useHorizontalWheel";
import { Badge } from '../../shared/ui/Badge';
import { DDay } from '../../shared/ui/DDay';
import { Button } from '../../shared/ui/Button';
import { SectionLabel } from '../../shared/ui/SectionLabel';
import { chargeAmount, inTrial, isEnded, monthlyEquivalent, nextCharge } from './cycle';
import { displayDate } from '../../shared/displayDate';
import { forkedIds, sortRecurring, won, type LedgerEntry, type Recurring } from './model';
import { type LedgerLike, type MonthSummary } from './summary';
import { monthlyEvents, subscriptionPills } from './presentation';

/** Accepted subscription screen pieces; each host owns the frame, editor and storage writes. */
export function LedgerContents({ ledger, summary, all, today, onRecurring, onKeepRecurring }: {
  ledger: LedgerLike; summary: MonthSummary; all: LedgerEntry[]; today: string;
  onRecurring(item: Recurring | null): void;
  onKeepRecurring(id: string): void;
}) {
  const stripWheel = useHorizontalWheel();
  const recurring = sortRecurring(ledger.recurring ?? []);
  const active = recurring.filter(r => !isEnded(r, today));
  const ended = recurring.filter(r => isEnded(r, today));
  const forksRec = forkedIds(recurring);
  const events = monthlyEvents(ledger, summary.month, today, all);
  const monthlyTotal = active.reduce((sum, r) => {
    const next = nextCharge(r, today);
    if (r.until && !next) return sum;
    return sum + monthlyEquivalent({ ...r, amount: next?.amount ?? chargeAmount(r, today) });
  }, 0);
  const trialCount = active.filter(r => inTrial(r, today)).length;
  const cancelCount = active.filter(r => Boolean(r.until)).length;
  const statusDetail = [trialCount ? `무료 ${trialCount}` : '', cancelCount ? `해지 예약 ${cancelCount}` : ''].filter(Boolean).join(' · ');
  const row = (r: Recurring) => {
    const next = nextCharge(r, today), free = inTrial(r, today) && !isEnded(r, today);
    return <li key={r.id}>
      <button type="button" className="ledger-subscription" onClick={() => onRecurring(r)}>
        <strong>{r.name}</strong><span className="ledger-value">{free ? '무료' : won(chargeAmount(r, today))}</span>
        <span className="ledger-pills">{subscriptionPills(r, today).map(pill => <Badge key={pill}>{pill}</Badge>)}</span>
        <span className="ledger-next">{next ? <>{displayDate(next.date)} · {won(next.amount)}</> : r.until ? <>{displayDate(r.until)}까지 사용</> : '결제 없음'}
          {(r.unit !== 'month' || r.every !== 1) && <small>월 {won(monthlyEquivalent({ ...r, amount: next?.amount ?? r.amount }))}</small>}
        </span>
      </button>
      {forksRec.has(r.id) && <div className="ledger-conflict">두 기기에서 다르게 고침 <Button size="sm" variant="quiet" onClick={() => onKeepRecurring(r.id)}>이것만 남기기</Button></div>}
    </li>;
  };
  return <div className="ledger-content">
    <dl className="ledger-budget" aria-label="구독 요약">
      <div><dt>이번 달 결제</dt><dd aria-label="이번 달 결제">{won(summary.recurringThisMonth)}</dd></div>
      <div><dt>월 환산</dt><dd aria-label="월 환산">{won(monthlyTotal)}</dd></div>
      <div>
        <dt>구독 중</dt>
        <dd aria-label="구독 중">{active.length.toLocaleString()}개{statusDetail && <small>{statusDetail}</small>}</dd>
      </div>
    </dl>
    <section aria-label="이번 달 결제·만료 예정"><SectionLabel as="h3" title="이번 달 결제·만료 예정" count={events.length || undefined} />
      {events.length ? <ul ref={stripWheel} className="ledger-timeline">{events.map(e => <li key={`${e.recurring.id}:${e.kind}:${e.date}`}>
        <button type="button" onClick={() => onRecurring(e.recurring)}><span>{displayDate(e.date)}<DDay days={e.days} /></span><strong>{e.recurring.name}{e.kind === 'trialEnd' ? ' · 무료 끝' : e.kind === 'cancellationEnd' ? ' · 끝남' : ''}</strong><span>{e.kind === 'cancellationEnd' ? '해지 예약' : won(e.amount)}</span></button>
      </li>)}</ul> : <EmptyState inline className="ledger-empty" title="예정된 결제·만료 없음" />}
    </section>
    <section aria-label="구독"><SectionLabel as="h3" title="구독" count={active.length || undefined} />
      <ul className="ledger-items">{active.sort((a, b) => (nextCharge(a, today)?.date ?? a.until ?? '9999').localeCompare(nextCharge(b, today)?.date ?? b.until ?? '9999')).map(row)}</ul>
      {!active.length && !ended.length && <EmptyState inline className="ledger-empty" title="구독 없음" />}
      {ended.length > 0 && <details className="ledger-ended"><summary>종료됨 {ended.length}</summary><ul className="ledger-items">{ended.map(row)}</ul></details>}
    </section>
  </div>;
}
