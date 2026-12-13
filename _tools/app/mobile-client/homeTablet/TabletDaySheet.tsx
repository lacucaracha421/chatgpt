import {ChevronRightIcon, PhotoIcon} from '@heroicons/react/24/outline';
import type {Note, NotesStore} from '../../src/notes/store';
import type {LedgerEntry} from '../../src/notes/ledger/model';
import {DayChargeRow, DayLedgerLists, DayMemo, DayReleases, DAY_MEMO_SAVE_DELAY} from '../../src/home/HomeDay';
import {useDayFolds} from '../../src/home/homeDayFolds';
import {holidayOn} from '../../src/home/koreanHolidays';
import {Money} from '../../src/home/HomeMonth';
import type {PaymentEvent} from '../../src/home/homeCalendarModel';
import type {MonthRelease} from '../../src/home/homeMonthModel';
import {BottomSheet} from '../BottomSheet';
import {Badge, SectionLabel} from '../ui';

import '../../src/notes/ledger/ledger.css';
import '../ledger.css';

const SHORT_WEEKDAYS = '일월화수목금토';

export type TabletDaySheetProps = {
  date: string;
  today: string;
  releases: MonthRelease[];
  /** Images saved on this day; the row shows only above zero. */
  savedCount: number;
  hideAmounts: boolean;
  store: NotesStore | null;
  /** The subscription note Home reads from; null when the notes have none. */
  ledger: Note | null;
  /** The notes cannot be written now (not read yet, locked or without the keyring). */
  notesUnavailable: boolean;
  syncing: boolean;
  memo: string;
  memoNote: Note | null;
  entries: LedgerEntry[];
  allEntries: LedgerEntry[];
  payments: PaymentEvent[];
  memoDelay?: number;
  onOpenNotes(): void;
  /** Opens the library (the tablet has no date filter yet, so all Assets, as on the PC). */
  onOpenSaved(): void;
  onClose(): void;
};

/** The day's scheduled subscription charges and trial endings on the tablet. */
function TabletDaySubscriptions({payments, hideAmounts}: {payments: PaymentEvent[]; hideAmounts: boolean}) {
  if (!payments.length) return null;
  const total = payments.filter(payment => payment.kind === 'charge').reduce((sum, payment) => sum + payment.amount, 0);
  return <section className="home-attention-section" aria-label="구독">
    <SectionLabel title="구독" actions={total > 0 ? <span className="home-day__sum" aria-label="구독 합계"><Money amount={total} hidden={hideAmounts} symbol /></span> : undefined} />
    <div className="ledger-items home-day__rows">
      {payments.map(payment => <DayChargeRow key={payment.key} payment={payment} hideAmounts={hideAmounts} />)}
    </div>
  </section>;
}

/**
 * The tablet's day view (HOME-CAL-001): the PC day panel's sections in the existing bottom sheet. It is keyed by the
 * date by its host, so the memo of one day is saved when the sheet closes and never mixes with another day.
 */
export function TabletDaySheet({date, today, releases, savedCount, hideAmounts, store, ledger, notesUnavailable, syncing, memo, memoNote, allEntries, payments, memoDelay = DAY_MEMO_SAVE_DELAY, onOpenNotes, onOpenSaved, onClose}: TabletDaySheetProps) {
  const [folds, toggleFold] = useDayFolds();
  const month = Number(date.slice(5, 7)), day = Number(date.slice(8));
  const weekday = SHORT_WEEKDAYS[new Date(`${date}T12:00:00`).getDay()];
  const holiday = holidayOn(date);
  return <BottomSheet title={`${month}월 ${day}일 (${weekday})${holiday ? ` ${holiday}` : ''}`} onClose={onClose}
    heading={<span className="home-day-sheet__title">{month}월 {day}일 <span>({weekday}){holiday && ` ${holiday}`}</span>{date === today && <Badge variant="accent">오늘</Badge>}</span>}>
    <div className="home-day home-day-sheet">
      {savedCount > 0 && <button type="button" className="home-attention-row home-day__saved" onClick={onOpenSaved}>
        <span className="home-attention-mark" aria-hidden="true"><PhotoIcon /></span>
        <span className="home-attention-copy"><span>저장한 이미지</span></span>
        <span className="home-attention-value numeric">{savedCount.toLocaleString()}장</span>
        <ChevronRightIcon aria-hidden="true" />
      </button>}
      <DayReleases releases={releases} today={today} />
      <DayMemo date={date} store={store} saved={memo} conflict={memoNote?.conflict ? memoNote : null} unavailable={notesUnavailable} syncing={syncing} onOpenNotes={onOpenNotes} delay={memoDelay} />
      <TabletDaySubscriptions payments={payments} hideAmounts={hideAmounts} />
      {ledger && !notesUnavailable && <DayLedgerLists store={store} ledger={ledger} allEntries={allEntries} today={today} hideAmounts={hideAmounts} folds={folds} onToggle={toggleFold} />}
    </div>
  </BottomSheet>;
}
