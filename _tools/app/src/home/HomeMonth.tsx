import { useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { ArrowPathRoundedSquareIcon, ChevronDownIcon, ChevronLeftIcon, ChevronRightIcon, DocumentTextIcon } from "@heroicons/react/24/outline";
import { AnchoredPanel } from "../shared/ui/AnchoredPanel";
import { TextInput } from "../shared/ui/TextInput";
import { Button } from "../shared/ui/Button";
import { Menu } from "../shared/ui/Menu";
import { displayCount, displayDate } from "../shared/displayDate";
import { releaseDisplayTitle } from "./HomeReleaseGrid";
import { volumeDetail } from "./ReleaseKindMark";
import { monthOf, monthTitle, movedSelection, savedHeat, shiftMonth, type MonthDay, type MonthRelease } from "./homeMonthModel";
import "./homeCalendar.css";
import "./homeMonth.css";

const WEEKDAYS = ["일", "월", "화", "수", "목", "금", "토"];
const WEEKDAY_NAMES = ["일요일", "월요일", "화요일", "수요일", "목요일", "금요일", "토요일"];

/** An amount, or the secret-note dots while privacy mode hides amounts. */
export function Money({ amount, hidden, symbol = false }: { amount: number; hidden: boolean; symbol?: boolean }) {
  if (hidden) return <span className="home-mask" aria-label="금액 숨김">••••</span>;
  return <span className="numeric">{symbol ? `₩${amount.toLocaleString("ko-KR")}` : displayCount(amount, "원")}</span>;
}

/** 215,000 → 21.5만, 3,990 → 3,990: what a narrow calendar cell can hold (the cell's mark says it is money). */
const shortWon = (amount: number) => amount < 10_000 ? amount.toLocaleString("ko-KR") : `${Number((amount / 10_000).toFixed(amount < 1_000_000 ? 1 : 0))}만`;

/** A cell amount: the full one, and the short one a narrow calendar shows instead (homeMonth.css). */
function CellMoney({ amount, hidden }: { amount: number; hidden: boolean }) {
  if (hidden) return <Money amount={amount} hidden />;
  return <><span className="home-cal__money-full numeric">{displayCount(amount, "원")}</span><span className="home-cal__money-short numeric">{shortWon(amount)}</span></>;
}

export const weekdayName = (date: string) => WEEKDAY_NAMES[new Date(`${date}T12:00:00`).getDay()]!;

type Props = {
  month: string;
  today: string;
  at: Date;
  selected: string;
  days: MonthDay<MonthRelease>[];
  /** The tablet's month header shows planned charges when its ledger is available. */
  totals?: { spent: number; planned: number } | null;
  hideAmounts: boolean;
  /** False on the tablet: charge amounts stay in the day sheet, the cell shows the name only. */
  chargeAmounts?: boolean;
  /** The desktop workspace hosts the navigation in its title bar. */
  renderToolbar?: (navigation: ReactNode, heading: (label: string) => ReactNode) => ReactNode;
  pickerBack?: (close: () => void) => ReactNode;
  agenda?: boolean;
  /** NEW releases the shown grid cannot place (undated or outside the six weeks). */
  earlier: MonthRelease[];
  onMonth(month: string): void;
  onSelect(date: string): void;
  onToday(): void;
  onOpenCalendar?: () => void;
  /** Enter on a day moves focus into the day panel (the tablet opens that day instead). */
  onEnterPanel(date: string): void;
};

/** Every chip when three fit; otherwise two chips and +N for the rest. */
function fitChips(chips: ReactNode[]) {
  if (chips.length <= 3) return chips;
  return <>{chips.slice(0, 2)}<span className="home-cal__more numeric">+{chips.length - 2}</span></>;
}

function Cell({ day, heat, selected, tabbable, hideAmounts, chargeAmounts, desktop, agenda }: { day: MonthDay<MonthRelease>; heat: number; selected: boolean; tabbable: boolean; hideAmounts: boolean; chargeAmounts: boolean; desktop: boolean; agenda: boolean }) {
  // A charge is a release-shaped chip: name, then the amount (or 무료 끝남) on the same line.
  const chargeDetail = (payment: MonthDay<MonthRelease>["payments"][number]) => chargeAmounts || payment.kind === "trialEnd";
  const chips = [
    // The day memo comes first: it is the user's own plan for that day.
    ...(day.memo ? [<span key="memo" className="home-cal__chip home-cal__chip--memo">
      <DocumentTextIcon />
      <span className="home-cal__chip-title">{day.memo}</span>
    </span>] : []),
    ...day.releases.map((release, index) => <span key={`release:${release.key}`} className="home-cal__chip home-cal__chip--release" data-new={release.fresh ? "" : undefined}>
      {desktop && release.cover && (agenda || (index === 0 && day.releases.length + day.payments.length <= 2))
        && <span className="home-cal__cover">{release.cover}</span>}
      <span className="home-cal__chip-title">{releaseDisplayTitle(release.name)}</span>
      {volumeDetail(release.detail) && <span className="home-cal__chip-detail">{volumeDetail(release.detail)}</span>}
    </span>),
    ...day.payments.map(payment => <span key={`payment:${payment.key}`} className="home-cal__chip home-cal__chip--pay" data-trial={payment.kind === "trialEnd" ? "" : undefined}>
      <ArrowPathRoundedSquareIcon />
      <span className="home-cal__chip-title">{payment.name}</span>
      {chargeDetail(payment) && <span className="home-cal__chip-detail">{payment.kind === "trialEnd" ? "무료 끝남" : <CellMoney amount={payment.amount} hidden={hideAmounts} />}</span>}
    </span>),
  ];
  const label = [
    `${Number(day.date.slice(5, 7))}월 ${day.day}일 ${weekdayName(day.date)}`,
    day.holiday,
    day.releases.length ? `발매 ${day.releases.length}개` : "",
    day.releases.some(release => release.fresh) ? `NEW ${day.releases.filter(release => release.fresh).length}개` : "",
    day.savedCount ? `저장 ${day.savedCount.toLocaleString()}장` : "",
    day.payments.length ? `결제 예정 ${day.payments.length}개` : "",
    day.hasMemo ? "메모 있음" : "",
    ...(agenda ? [day.memo, ...day.releases.map(release => release.name), ...day.payments.map(payment => payment.name)] : []),
  ].filter(Boolean).join(", ");
  // Each first of a month carries the month; the rest only the day.
  const head = agenda ? `${day.day}일 ${weekdayName(day.date)}` : !desktop && day.day === 1 ? `${Number(day.date.slice(5, 7))}.1` : String(day.day);
  return <button type="button" role={agenda ? undefined : "gridcell"} className="home-cal__day" data-day={day.date} data-tense={day.tense} data-heat={heat || undefined}
    data-dow={new Date(`${day.date}T12:00:00Z`).getUTCDay()} data-holiday={day.holiday ? "" : undefined}
    data-outside={day.inMonth ? undefined : ""} aria-selected={agenda ? undefined : selected} aria-pressed={agenda ? selected : undefined} aria-label={label} tabIndex={agenda || tabbable ? 0 : -1}>
    <span className="home-cal__head" aria-hidden="true">
      {desktop && !agenda && !day.inMonth && day.day === 1 && <span className="home-cal__outside-month">{Number(day.date.slice(5, 7))}월</span>}
      <span className="home-cal__date numeric" aria-hidden="true">{head}</span>
      {day.holiday && <span className="home-cal__holiday">{day.holiday}</span>}
    </span>
    <span className="home-cal__chips" aria-hidden="true">
      {agenda ? chips : fitChips(chips)}
    </span>
  </button>;
}

function MonthPicker({ month, label, onJump, pickerBack }: { month: string; label: string; onJump(month: string): void; pickerBack?: Props["pickerBack"] }) {
  const [open, setOpen] = useState(false);
  const [year, setYear] = useState(month.slice(0, 4));
  const valid = /^[1-9]\d{3}$/.test(year);
  const step = (delta: number) => setYear(String((valid ? Number(year) : Number(month.slice(0, 4))) + delta));
  return <AnchoredPanel open={open} onOpenChange={next => { if (next) setYear(month.slice(0, 4)); setOpen(next); }}
    anchor="below" title="연도와 월 선택" showHeader={false}
    trigger={<button className="home-month-jump" type="button">{label}<ChevronDownIcon aria-hidden="true" /></button>}>
    <div className="home-month-picker">
      {pickerBack?.(() => setOpen(false))}
      <div className="home-month-picker__year">
        <Button size="icon" variant="ghost" aria-label="이전 해" disabled={year === "1000"} onClick={() => step(-1)}><ChevronLeftIcon aria-hidden="true" /></Button>
        <label><TextInput aria-label="연도" inputMode="numeric" maxLength={4} value={year} onFocus={event => event.target.select()}
          onChange={event => setYear(event.target.value.replace(/\D/g, ""))} />년</label>
        <Button size="icon" variant="ghost" aria-label="다음 해" disabled={year === "9999"} onClick={() => step(1)}><ChevronRightIcon aria-hidden="true" /></Button>
      </div>
      {Array.from({ length: 12 }, (_, i) => {
        const value = `${year}-${String(i + 1).padStart(2, "0")}`;
        return <Button key={i} variant="quiet" disabled={!valid} aria-pressed={month === value}
          onClick={() => { setOpen(false); onJump(value); }}>{i + 1}월</Button>;
      })}
    </div>
  </AnchoredPanel>;
}

export function HomeMonth({ month, today, at, selected, days, totals, hideAmounts, chargeAmounts = true, earlier, onMonth, onSelect, onToday, onOpenCalendar, onEnterPanel, renderToolbar, pickerBack, agenda = false }: Props) {
  const grid = useRef<HTMLDivElement>(null);
  const focusAfterMove = useRef(false);
  const title = monthTitle(month, today);
  const heading = (label: string) => <MonthPicker month={month} label={label} pickerBack={pickerBack} onJump={next => {
    const lastDay = new Date(Number(next.slice(0, 4)), Number(next.slice(5)), 0).getDate();
    const day = Math.min(Number(selected.slice(8)), lastDay);
    onMonth(next);
    onSelect(`${next}-${String(day).padStart(2, "0")}`);
  }} />;
  const atToday = month === monthOf(today) && selected === today;
  const selectedInGrid = days.some(day => day.date === selected);
  const tabbableDate = selectedInGrid ? selected : days.find(day => day.inMonth)?.date;

  // A keyboard move follows the selection with focus once the new cell is drawn.
  useEffect(() => {
    if (!focusAfterMove.current) return;
    focusAfterMove.current = false;
    grid.current?.querySelector<HTMLElement>(`[data-day="${selected}"]`)?.focus();
  }, [selected, month]);

  const keys = (event: KeyboardEvent<HTMLDivElement>) => {
    const date = (event.target as HTMLElement).closest<HTMLElement>("[data-day]")?.dataset.day;
    if (!date || event.nativeEvent.isComposing) return;
    if (event.key === "Enter") { event.preventDefault(); onEnterPanel(date); return; }
    const next = movedSelection(date, event.key, today);
    if (!next) return;
    event.preventDefault();
    focusAfterMove.current = true;
    if (monthOf(next) !== month) onMonth(monthOf(next));
    onSelect(next);
  };

  const heatOf = useMemo(() => savedHeat(days.map(day => day.savedCount)), [days]);
  const rows = Array.from({ length: days.length / 7 }, (_, index) => days.slice(index * 7, index * 7 + 7));
  const navigation = <span className="home-month__nav">
    <Button size="icon" variant="ghost" aria-label="이전 달" onClick={() => onMonth(shiftMonth(month, -1))}><ChevronLeftIcon aria-hidden="true" /></Button>
    <Button variant="quiet" disabled={atToday} onClick={onToday}>오늘</Button>
    <Button size="icon" variant="ghost" aria-label="다음 달" onClick={() => onMonth(shiftMonth(month, 1))}><ChevronRightIcon aria-hidden="true" /></Button>
  </span>;
  const events = agenda ? days.filter(day => day.inMonth && (day.releases.length || day.memo || day.payments.length || day.holiday)) : [];
  const cell = (day: MonthDay<MonthRelease>) => <Cell key={day.date} day={day} heat={heatOf(day.savedCount)} selected={day.date === selected}
    tabbable={day.date === tabbableDate} hideAmounts={hideAmounts} chargeAmounts={chargeAmounts} desktop={!!renderToolbar} agenda={agenda} />;
  const links = <>
    {earlier.length > 0 && <Menu label={`지난 NEW ${earlier.length}개`} triggerClassName="home-link" align="end"
      items={earlier.map(entry => ({ id: entry.key, label: [releaseDisplayTitle(entry.name), entry.date ? displayDate(entry.date, at) : "", entry.detail].filter(Boolean).join(" · "), onSelect: entry.onOpen }))}
      trigger={<>지난 NEW <span className="numeric">{earlier.length}개</span></>} />}
    {onOpenCalendar && <button type="button" className="home-link" onClick={onOpenCalendar}>발매 캘린더<ChevronRightIcon aria-hidden="true" /></button>}
  </>;
  return <section className="home-month" aria-label="달력">
    {renderToolbar ? renderToolbar(<>{links}{navigation}</>, heading) : <div className="home-month__head">
      <h2 className="home-month__title numeric">{heading(title)}</h2>{navigation}<span className="home-month__spacer" />
      {totals && <dl className="home-month__totals" aria-label={`${title} 구독`}>
        <div><dt>구독 예정</dt><dd><Money amount={totals.planned} hidden={hideAmounts} symbol /></dd></div>
      </dl>}
      {links}
    </div>}
    <div ref={grid} className={agenda ? "home-cal--agenda" : "home-cal home-cal--month"} role={agenda ? "group" : "grid"} aria-label={title} onKeyDown={agenda ? undefined : keys} onClick={event => {
      const date = (event.target as HTMLElement).closest<HTMLElement>("[data-day]")?.dataset.day;
      if (date) onSelect(date);
    }}>
      {agenda ? (events.length ? events.map(cell) : <p role="status">이달에 표시할 일정이 없어요.</p>) : <><div role="row" className="home-cal__row">
        {WEEKDAYS.map((weekday, index) => <span key={weekday} role="columnheader" className="home-cal__weekday" data-dow={index}>{weekday}</span>)}
      </div>
      {rows.map(row => <div key={row[0]!.date} role="row" className="home-cal__row">
        {row.map(cell)}
      </div>)}</>}
    </div>
  </section>;
}
