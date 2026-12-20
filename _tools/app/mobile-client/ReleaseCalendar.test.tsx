import {cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import {ReleaseCalendar} from './ReleaseCalendar';
import { filterReleaseEntries, groupReleaseEntries, type ReleaseCalendarEntry } from './releaseCalendarModel';
import {setOutboxConnection} from './outboxConnection';

const mocks = vi.hoisted(() => ({api: vi.fn(), native: vi.fn()}));
vi.mock('./transport', async () => { const actual = await vi.importActual<typeof import('./transport')>('./transport'); return {...actual, api: mocks.api, native: mocks.native}; });
const swaps = vi.hoisted(() => ({calls: [] as {forward: boolean; target?: unknown}[]}));
// The real shared swap (jsdom has no View Transitions, so it commits at once); calls are recorded.
vi.mock('../src/shared/motion/viewSwap', async () => {
  const actual = await vi.importActual<typeof import('../src/shared/motion/viewSwap')>('../src/shared/motion/viewSwap');
  return {...actual, swapSegment: (owner: object, options: Parameters<typeof actual.swapSegment>[1]) => { swaps.calls.push({forward: options.forward, target: options.target}); return actual.swapSegment(owner, options); }};
});

const entry = (id: string, kind: ReleaseCalendarEntry['kind'], date: string | null, precision: ReleaseCalendarEntry['precision'], extra: Partial<ReleaseCalendarEntry> & {events?: unknown[]} = {}): ReleaseCalendarEntry => ({
  id, kind, title: id, originalTitle: null, date, precision, region: kind === 'movie' ? 'korea' : null, platforms: kind === 'game' ? ['PC'] : [], releaseType: null, cover: {url: `https://img.example/${id}.jpg`}, unread: [], ...extra,
});

const movieEvent = {id: 'event-one', itemId: 'movie-one', kind: 'date_changed', previousValue: '2026-09-20', currentValue: '2026-10-01', detectedAt: '2026-09-28T00:00:00Z', readAt: null};

const reply = {
  version: 1,
  publishedAt: '2026-09-27T00:00:00Z',
  rangeStart: '2026-09-27',
  rangeEnd: '2027-03-27',
  entries: [entry('game-one', 'game', '2026-10-01', 'exact', {platforms: ['PC', 'PS5'], port: true}), entry('movie-one', 'movie', '2026-10-01', 'month'), entry('anime-one', 'anime', '2026-12-01', 'quarter'), entry('year-one', 'movie', '2027-01-01', 'year'), entry('unknown-one', 'game', null, 'tbd')],
  wishlist: [entry('movie-one', 'movie', '2026-10-01', 'month', {events: [movieEvent]})],
  pending: [],
};

beforeEach(() => {
  vi.useFakeTimers({toFake: ['Date']});
  vi.setSystemTime(new Date(2026, 8, 27, 12));
  localStorage.clear();
  setOutboxConnection('https://example.invalid');
  mocks.api.mockReset(); mocks.native.mockReset();
  mocks.api.mockImplementation(async (path: string) => {
    if (path === '/v1/home/upcoming') return reply;
    if (path === '/v1/home/upcoming/wishlist') return {version: 1, operationId: 'op', sequence: 1, revision: 2};
    throw new Error(`unexpected path ${path}`);
  });
});

afterEach(() => { cleanup(); vi.useRealTimers(); setOutboxConnection(null); delete window.LakomicsNative; });

describe('release calendar model', () => {
  it('uses the local date and drops today minus eight from entries and interest filters', () => {
    const now = new Date(2026, 9, 3, 0, 30);
    const entries = [entry('old', 'game', '2026-09-25', 'exact'), entry('week', 'game', '2026-09-26', 'exact'), entry('yesterday', 'game', '2026-10-02', 'exact'), entry('today', 'game', '2026-10-03', 'exact')];
    const visible = filterReleaseEntries(entries, 'all', true, new Set(['old', 'week', 'yesterday', 'today']), now);
    expect(visible.map(item => item.id)).toEqual(['week', 'yesterday', 'today']);
    const groups = groupReleaseEntries(visible, now);
    expect(groups[0]?.label).toBe('지난 7일');
    expect(groups[0]?.days.flatMap(day => day.items.map(item => item.id))).toEqual(['week', 'yesterday']);
    expect(groups[1]?.days.flatMap(day => day.items.map(item => item.id))).toEqual(['today']);
  });
});

describe('ReleaseCalendar', () => {
  it('writes an add intent and marks the title as pending immediately', async () => {
    render(<ReleaseCalendar onClose={vi.fn()} />);
    const card = await screen.findByText('game-one');
    const item = card.closest('li');
    expect(item).toBeTruthy();
    const bookmark = within(item!).getByRole('button', {name: /관심 목록에 추가/});
    expect(bookmark.closest('.release-calendar-cover')).toBeTruthy();
    fireEvent.click(bookmark);
    expect(bookmark.getAttribute('aria-pressed')).toBe('true');
    expect(within(item!).getByText('동기화 대기')).toBeTruthy();
    const call = mocks.api.mock.calls.find(([path, , body]) => path === '/v1/home/upcoming/wishlist' && body);
    expect(call?.[2]).toMatchObject({version: 1, action: 'add', itemId: 'game-one'});
    expect(typeof (call?.[2] as {operationId?: unknown}).operationId).toBe('string');
  });

  it('acknowledges one unread calendar event without keeping the event line', async () => {
    render(<ReleaseCalendar onClose={vi.fn()} />);
    const movie = (await screen.findByText('movie-one')).closest('li')!;
    const eventLine = '발매일 변경 · 9.20 → 10.1';
    expect(within(movie).getByText(eventLine)).toBeTruthy();
    fireEvent.click(within(movie).getByRole('button', {name: 'movie-one 알림 확인'}));
    await waitFor(() => expect(mocks.api.mock.calls.some(([path, , body]) => path === '/v1/home/upcoming/wishlist' && (body as {action?: string})?.action === 'acknowledge')).toBe(true));
    const call = mocks.api.mock.calls.find(([path, , body]) => path === '/v1/home/upcoming/wishlist' && (body as {action?: string})?.action === 'acknowledge');
    expect(call?.[2]).toMatchObject({version: 1, action: 'acknowledge', itemId: 'movie-one', eventIds: ['event-one']});
    expect(screen.queryByText(eventLine)).toBeNull();
    expect(screen.queryByText('NEW 1')).toBeNull();
  });

  it('keeps covers neutral in privacy mode', async () => {
    localStorage.setItem('lakomics.mobile.privacyMode', '1');
    render(<ReleaseCalendar onClose={vi.fn()} />);
    await screen.findByText('game-one');
    expect(document.querySelectorAll('img')).toHaveLength(0);
    expect(screen.getAllByLabelText('비공개 모드로 이미지 숨김').length).toBeGreaterThan(0);
  });

});
