import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { NotesStore, type Note, type NotesRequest } from "../store";
import { LedgerView, ledgerCard, ledgerPreview } from "./LedgerView";
import type { LedgerEntry, Planned, Recurring } from "./model";

vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn() }));
afterEach(() => cleanup());

const T = "2026-09-20T00:00:00Z";
const TODAY = "2026-09-25";
const base = (id: string, change: Partial<Note> = {}): Note => ({ id, title: id, body: "", pinned: false, deleted: false, createdAt: T, updatedAt: T, localRevision: 1, pending: false, conflict: false, ...change });
const rec = (id: string, name: string, amount: number, start: string, change: Partial<Recurring> = {}): Recurring =>
  ({ id, name, amount, every: 1, unit: "month", start, trial: false, until: null, memo: "", order: id, ...change });
const plan = (id: string, name: string, amount: number, month: string | null, change: Partial<Planned> = {}): Planned =>
  ({ id, name, amount, month, memo: "", dropped: false, order: id, ...change });
const entry = (id: string, date: string, amount: number, name: string, change: Partial<LedgerEntry> = {}): LedgerEntry =>
  ({ id, date, amount, name, createdAt: `${date}T12:00:00Z`, ...change });

const recurring = [
  rec("rent", "월세", 800000, "2026-01-01"), rec("insurance", "보험", 98400, "2026-01-05"), rec("phone", "통신", 55000, "2026-01-10"),
  rec("netflix", "넷플릭스", 17000, "2026-01-03"), rec("millie", "밀리의 서재", 29700, "2026-03-12", { every: 3 }),
  rec("coupang", "쿠팡 와우", 7890, "2026-01-27"), rec("gpt", "ChatGPT Plus", 28000, "2026-01-29"),
  rec("google", "Google One", 24000, "2026-03-14", { unit: "year" }),
  rec("nintendo", "닌텐도 온라인", 19900, "2025-11-02", { unit: "year", until: "2026-11-02" }),
  rec("disney", "디즈니+", 9900, "2026-10-01", { trial: true }),
];
const planned = [plan("shoes", "러닝화", 89000, "2026-09")];
const ledgerNote = (change: Partial<Note> = {}) => base("L", { type: "ledger", title: "구독", pinned: true, income: 2300000, recurring, planned, ...change });
const monthNote = (month: string, entries: LedgerEntry[], change: Partial<Note> = {}) =>
  base(`m-${month}`, { type: "ledger-month", title: `가계부 ${month}`, ledger: "L", month, income: null, entries, archived: true, ...change });

/** In-memory stand-in for the Rust backend: saves merge the draft; month ids are `m-YYYY-MM`. */
function backend(initial: Note[]) {
  let notes = initial;
  const calls: { op: string; input: any }[] = [];
  const request = (async (op: string, input: any) => {
    calls.push({ op, input });
    if (op === "ledgerMonthId") return { id: `m-${input.month}` };
    if (op === "save") {
      const { expectedRevision, ...draft } = input;
      const old = notes.find((n) => n.id === draft.id) ?? base(draft.id, { title: "", localRevision: 0 });
      const saved: Note = { ...old, ...draft, localRevision: expectedRevision + 1, pending: true };
      notes = [saved, ...notes.filter((n) => n.id !== saved.id)];
      return saved;
    }
    return { unlocked: true, notes, lastSyncedAt: null };
  }) as NotesRequest;
  return { request, saves: () => calls.filter((c) => c.op === "save").map((c) => c.input) };
}
const last = <T,>(list: T[]) => list[list.length - 1]!;
const settle = (store: NotesStore) => waitFor(() => expect(store.snapshot().saving).toBe(false));
async function openLedger(notes: Note[]) {
  const fake = backend(notes);
  const store = new NotesStore(fake.request);
  await store.load();
  render(<LedgerView store={store} ledgerId="L" today={TODAY} />);
  return { fake, store };
}

const section = (name: string) => within(screen.getByRole('region', { name }));
const details = () => within(screen.getByRole('dialog'));
const openSub = (name: string) => fireEvent.click(section('구독').getByRole('button', { name: new RegExp(`^${name}`) }));

it('renders subscription summary and upcoming timeline from an existing ledger without budget or expense sections', async () => {
  const { fake, store } = await openLedger([ledgerNote()]);
  expect(screen.getByLabelText('이번 달 결제')).toHaveTextContent('₩1,035,990');
  expect(screen.getByLabelText('구독 중')).toHaveTextContent('10개');
  expect(screen.queryByRole('region', { name: '지출' })).toBeNull();
  expect(screen.queryByRole('region', { name: '사고 싶은 것' })).toBeNull();
  const strip = section('이번 달 결제·만료 예정');
  expect(strip.getAllByRole('listitem')).toHaveLength(2);
  expect(strip.getByText('쿠팡 와우')).toBeInTheDocument();
  expect(strip.queryByText('디즈니+')).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: '다음 달' }));
  expect(section('이번 달 결제·만료 예정').getByText('디즈니+ · 무료 끝')).toBeInTheDocument();
  await settle(store);
  expect(fake.saves()).toHaveLength(0);
});

it('shows empty subscriptions cleanly without migrating old optional fields', async () => {
  const { fake, store } = await openLedger([ledgerNote({ income: null, recurring: [], planned: [] })]);
  expect(screen.getByLabelText('이번 달 결제')).toHaveTextContent('₩0');
  expect(screen.getByLabelText('월 환산')).toHaveTextContent('₩0');
  expect(screen.getByLabelText('구독 중')).toHaveTextContent('0개');
  expect(section('구독').getByText('구독 없음')).toBeInTheDocument();
  await settle(store);
  expect(fake.saves()).toHaveLength(0);
});

it('shows lifecycle pills, trial amount and the real next date and amount', async () => {
  await openLedger([ledgerNote({ recurring: [
    rec('a', '매월', 10000, '2026-01-01'), rec('b', '분기', 30000, '2026-01-12', { every: 3 }),
    rec('c', '연간', 120000, '2026-03-01', { unit: 'year' }),
    rec('d', '무료구독', 17000, '2026-10-02', { trial: true, trialFrom: '2026-07-02', remindDays: 7 }),
    rec('e', '해지구독', 29000, '2026-01-28', { until: '2026-09-28', remindDays: 3 }),
    rec('f', '종료구독', 10000, '2026-01-01', { until: '2026-09-01' }),
  ], planned: [] })]);
  const subs = section('구독');
  for (const pill of ['매달', '3달마다', '1년 갱신', '처음 3달 무료', '무료 D-7', '해지 예약', '종료됨']) expect(subs.getAllByText(pill).length).toBeGreaterThan(0);
  expect(subs.getByRole('button', { name: /^무료구독/ })).toHaveTextContent('무료');
  expect(subs.getByRole('button', { name: /^연간/ })).toHaveTextContent('2027.3.1 · ₩120,000월 ₩10,000');
  expect(section('이번 달 결제·만료 예정').getByText('D-3')).toBeInTheDocument();
  expect(screen.getByLabelText('구독 중')).toHaveTextContent('5개');
  expect(screen.getByLabelText('구독 중')).toHaveTextContent('무료 1 · 해지 예약 1');
});

it('changes the price with an effective date, records the old price and preserves unknown and legacy fields', async () => {
  const { fake, store } = await openLedger([ledgerNote({ recurring: [rec('r', '구독', 10000, '2026-01-01', { extraField: 'keep' })] })]);
  openSub('구독'); const d = details();
  fireEvent.click(d.getByRole('button', { name: '가격 바꾸기' }));
  fireEvent.change(d.getByLabelText('가격'), { target: { value: '12000' } });
  fireEvent.change(d.getByLabelText('가격 적용일'), { target: { value: '2026-10-01' } });
  fireEvent.change(d.getByLabelText('알림'), { target: { value: '3' } });
  fireEvent.click(d.getByRole('button', { name: '저장' })); await settle(store);
  const saved = last(fake.saves());
  expect(saved.recurring[0]).toMatchObject({ amount: 12000, priceHistory: [{ until: '2026-10-01', amount: 10000 }], remindDays: 3, extraField: 'keep' });
  expect(saved.recurring[0]).not.toHaveProperty('trialFrom');
  expect(saved.income).toBe(2300000);
  expect(saved.planned).toEqual(planned);
  openSub('구독'); expect(details().getByText('10.1에 ₩10,000에서 올림')).toBeInTheDocument();
});

it.each(['scheduled', 'now'])('cancels %s and allows cancellation before the first charge', async mode => {
  const { fake, store } = await openLedger([ledgerNote({ recurring: [rec('r', '무료구독', 17000, '2026-10-02', { trial: true })] })]);
  openSub('무료구독'); fireEvent.change(details().getByLabelText('해지'), { target: { value: mode } });
  fireEvent.click(details().getByRole('button', { name: '저장' })); await settle(store);
  expect(last(fake.saves()).recurring[0].until).toBe(mode === 'now' ? TODAY : '2026-10-02');
  expect(last(fake.saves()).recurring[0]).not.toHaveProperty('trialFrom');
});

it('edits cycle and free period without inventing unchanged optional fields', async () => {
  const { fake, store } = await openLedger([ledgerNote({ recurring: [rec('r', '구독', 10000, '2026-01-01')] })]);
  openSub('구독'); let d = details();
  fireEvent.change(d.getByLabelText('이름'), { target: { value: '이름만' } });
  fireEvent.click(d.getByRole('button', { name: '저장' })); await settle(store);
  const old = last(fake.saves()).recurring[0];
  for (const field of ['priceHistory', 'trialFrom', 'remindDays']) expect(old).not.toHaveProperty(field);
  openSub('이름만'); d = details();
  fireEvent.click(d.getByRole('radio', { name: 'N달마다' }));
  fireEvent.change(d.getByLabelText('주기 간격'), { target: { value: '2' } });
  fireEvent.click(d.getByRole('radio', { name: '처음 1달 무료' }));
  fireEvent.change(d.getByLabelText('무료 시작일'), { target: { value: '2026-09-01' } });
  fireEvent.change(d.getByLabelText('무료 개월'), { target: { value: '3' } });
  fireEvent.click(d.getByRole('button', { name: '저장' })); await settle(store);
  expect(last(fake.saves()).recurring[0]).toMatchObject({ every: 2, unit: 'month', trial: true, trialFrom: '2026-09-01', start: '2026-12-01' });
});

it('shows the effective current price separately from the next charge amount', async () => {
  await openLedger([ledgerNote({ recurring: [rec('r', '가격구독', 12000, '2026-01-01', { priceHistory: [{ until: '2026-10-01', amount: 10000 }] })] })]);
  const row = section('구독').getByRole('button', { name: /^가격구독/ });
  expect(row.querySelector('.ledger-value')).toHaveTextContent('₩10,000');
  expect(row.querySelector('.ledger-next')).toHaveTextContent('10.1 · ₩12,000');
});

it.each([0, 9000])('hides a resolved charge (%s won) from the shared upcoming strip', async amount => {
  await openLedger([ledgerNote({ recurring: [rec('r', '구독', 10000, TODAY, { remindDays: 3 })], planned: [] }), monthNote('2026-09', [entry('e', TODAY, amount, '구독', { recurring: { id: 'r', date: TODAY } })])]);
  expect(section('이번 달 결제·만료 예정').getByText('예정된 결제·만료 없음')).toBeInTheDocument();
});

it('summarizes subscription card and preview using monthly subscription total and next event', () => {
  const note = ledgerNote({ recurring: [rec('a', '서비스A', 12900, '2026-01-28'), rec('b', '해지B', 5000, '2026-01-01', { until: '2026-09-26' })] });
  expect(ledgerPreview(note, [note], TODAY)).toBe('9월 구독 ₩17,900');
  expect(ledgerCard(note, [note], TODAY)).toEqual({
    label: '9월 구독',
    amount: '₩17,900',
    over: false,
    spentRatio: null,
    next: '9.26까지 · 해지B',
  });
});
