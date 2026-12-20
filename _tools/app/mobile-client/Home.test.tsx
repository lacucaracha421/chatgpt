import {act, cleanup, fireEvent, render, screen, waitFor, within} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {CollectionSummary} from './collectionModel';
import type {ExchangeSnapshot} from './exchangeModel';
import type {Asset} from './types';
import type {Note} from '../src/notes/store';
import {ApiError} from './transport';
import {Home, type HomeProps} from './Home';
import {setOutboxConnection} from './outboxConnection';
import { HOME_RELEASE_SHELF_KEY, resetReleaseStore } from './releaseStore';
import {resetHomeSourceCache} from './homeCache';
import {PRIVACY_MODE_KEY, PRIVACY_MODE_EVENT} from './privacyMode';
import {resetTabletHomeNotes} from './homeTablet/notesStore';
import {parseLinks, serializeLinks} from '../src/home/links';
import {TabletLinksSheet} from './homeTablet/TabletLinksSheet';
import {tabletHomeNotes} from './homeTablet/notesStore';

const mocks = vi.hoisted(() => ({api: vi.fn(), native: vi.fn(), loadThumbnail: vi.fn(), mediaTicket: vi.fn()}));
vi.mock('./transport', async () => { const actual = await vi.importActual<typeof import('./transport')>('./transport'); return {...actual, api: mocks.api, native: mocks.native}; });
vi.mock('./media', () => ({loadThumbnail: mocks.loadThumbnail, mediaTicket: mocks.mediaTicket}));
// The card slot belongs to the cards worker; Home only places it and passes privacy and the album callback.
vi.mock('./cards/TabletDailyCard', () => ({TabletDailyCard: ({privacy, onOpenAlbum}: {privacy: boolean; onOpenAlbum(): void}) =>
  <section aria-label="오늘의 카드" data-privacy={String(privacy)}><button onClick={onOpenAlbum}>앨범 열기</button></section>}));

const works: CollectionSummary[] = [
  {id: 'night', name: '밤의 도서관', type: 'manga', showcase: false, releaseWatch: {enabled: true, available: true}, ownedVolumes: [{editionIndex: 0, count: 3}], releaseSchedule: {kakao: {editionIndex: 0, checkedAt: null, volumes: [{volumeNumber: 4, date: '2026-09-23', status: 'released'}, {volumeNumber: 5, date: '2026-10-08', status: null}]}, mangadex: null}},
  {id: 'sea', name: '바다의 시간', type: 'manga', showcase: false, releaseWatch: {enabled: true, available: true}, ownedVolumes: [{editionIndex: 0, count: 1}], releaseSchedule: {kakao: {editionIndex: 0, checkedAt: null, volumes: [{volumeNumber: 2, date: '2026-10-15', status: 'upcoming'}]}, mangadex: null}},
];
const item = (id: string, at = '2026-09-25T11:00:00Z'): Asset => ({id, kind: 'image', width: 600, height: 800, collected_at: at, thumbnail_available: true});
const releaseReply = {version: 1, revision: 1, counts: {unread: 2, collections: [{collectionId: 'night', unread: 2}]}, items: [
  {eventId: 'night-4', collectionId: 'night', collectionName: '밤의 도서관', provider: 'kakao', kind: 'new_volume', volumeNumber: 4, previousValue: null, currentValue: '2026-09-23', detectedAt: '2026-09-24T00:00:00Z'},
  {eventId: 'night-date', collectionId: 'night', collectionName: '밤의 도서관', provider: 'kakao', kind: 'release_date_changed', volumeNumber: 5, previousValue: null, currentValue: '2026-10-08', detectedAt: '2026-09-24T00:00:00Z'},
], nextCursor: null, hasMore: false};

const revisitReply = {bundles: [{kind: 'date', title: '과거의 이날', items: [item('d1', '2025-09-25T03:00:00Z'), item('d2', '2025-09-25T05:00:00Z')]}, {kind: 'creator', title: '다시 만난 작가', groups: [{creator_key: 'ranzu', creator_name: 'Ranzu', creator_handle: 'ranzu', asset_count: 38, items: [item('r1'), item('r2')]}]}]};
const upcomingEntry = {id: 'game-1', kind: 'game' as const, title: 'Hades II', originalTitle: 'Hades II', date: '2026-10-01', precision: 'exact', platforms: ['PC'], cover: {url: 'https://img.example/hades.jpg'}};
type Server = {savedDays?: (path: string) => unknown; upcoming: unknown; avPick: unknown; artists: unknown; summary: unknown; offline: boolean; review?: unknown};
let server: Server;
let notes: Note[];

const exchange = (): ExchangeSnapshot => ({configured: true, tokenConfigured: true, receiveSupported: true, deviceId: 'tablet', deviceName: '태블릿', code: '', devices: [{deviceId: 'pc', name: '작업실 PC', kind: 'pc', lastSeenAt: '2026-09-25T11:29:00Z'}], incoming: [{transferId: 'rx1', batchId: 'b', fileName: '받은 표지.jpg', sizeBytes: 100, bytes: 100, peer: 'pc', peerId: 'pc', state: 'saved', code: '', createdAt: '2026-09-25T11:00:00Z'}], unseen: 1, outgoing: []});
const note = (id: string, values: Partial<Note>): Note => ({id, title: '', body: '', pinned: true, deleted: false, createdAt: '2026-09-01T00:00:00Z', updatedAt: '2026-09-01T00:00:00Z', localRevision: 1, pending: false, conflict: false, ...values});
const pinnedNotes = (): Note[] => [note('shop', {type: 'checklist', title: 'Todo', items: [{id: '1', text: '**우유**', checked: true, order: 'a'}, {id: '2', text: '계란', checked: false, order: 'b'}, {id: '3', text: '두부', checked: true, order: 'c'}]}), note('ledger', {type: 'ledger', title: '가계부', income: 1000000, recurring: [], planned: []}), note('month', {type: 'ledger-month', pinned: false, archived: true, ledger: 'ledger', month: '2026-09', income: null, entries: [{id: 'e1', date: '2026-09-10', amount: 250000, name: '마트', createdAt: '2026-09-10T00:00:00Z'}]})];
/** The month grid's cell of a date, and the day sheet a double tap on it opens. */
const cell = (date: string) => document.querySelector<HTMLElement>(`[data-day="${date}"]`)!;
const monthRegion = () => screen.findByRole('region', {name: '달력'});
async function openDay(date: string) {
  await monthRegion();
  fireEvent.click(cell(date)); fireEvent.click(cell(date));
  return screen.findByRole('dialog', {name: new RegExp(`^${Number(date.slice(5, 7))}월 ${Number(date.slice(8))}일`)});
}
const props = (overrides: Partial<HomeProps> = {}): HomeProps => ({items: [item('recent')], hasMore: false, captures: [], busy: false, paused: false, secondaryError: '', scope: 'https://a.example', exchange: exchange(), characters: null, review: {enabled: false, refreshKey: 0}, similarityKey: 0, onPending: vi.fn(), onReview: vi.fn(), onSimilarity: vi.fn(), onDuplicates: vi.fn(), onExchange: vi.fn(), onReleases: vi.fn(), onWork: vi.fn(), onSettings: vi.fn(), onRecent: vi.fn(), onLibrary: vi.fn(), onUnclassified: vi.fn(), onNotes: vi.fn(), onRefresh: vi.fn(), ...overrides});

beforeEach(() => {
  vi.useFakeTimers({toFake: ['Date']}); vi.setSystemTime(new Date(2026, 8, 25, 14, 32));
  window.dispatchEvent(new CustomEvent('lakomics-sync-signals', {detail: {live: false}}));
  localStorage.clear(); resetHomeSourceCache(); resetTabletHomeNotes(); setOutboxConnection('https://a.example'); resetReleaseStore(); mocks.api.mockReset(); mocks.native.mockReset(); mocks.loadThumbnail.mockReset();
  notes = pinnedNotes(); server = {offline: false, summary: {total: 1500, images: 1200, videos: 300, collections: {game: 10, manga: 20, movie: 30, av: 40}, addedToday: 12, addedThisWeek: 80, unclassified: 7, todayStart: '2026-09-25T00:00:00Z', weekStart: '2026-09-22T00:00:00Z', listGeneration: 'a'.repeat(64)}, upcoming: {version: 1, revision: 2, entries: [upcomingEntry], wishlist: [upcomingEntry], pending: []}, avPick: {version: 1, pick: {personId: 'p1', name: '라라', workCount: 12, cover: null, latestWork: {code: 'LW-1', title: '최근 작품', date: '2026-09-24'}}}, artists: {artists: [{id: 'ranzu', label: 'Ranzu', main: true, assetCount: 38, coverAssetIds: ['r1']}]}};
  mocks.loadThumbnail.mockImplementation(async (asset: Asset) => ({...asset, preview: `blob:${asset.id}`}));
  mocks.mediaTicket.mockImplementation(async (asset: Asset, variant: string) => ({url: `https://img.example/${asset.id}/${variant}`}));
  mocks.native.mockImplementation(async (op: string) => op === 'notesState' ? {unlocked: true, notes, lastSyncedAt: null} : {url: 'https://example.invalid/cover', expires_in: 300});
  mocks.api.mockImplementation(async (path: string, _signal?: AbortSignal, body?: unknown, method?: string) => {
    if (server.offline) throw new ApiError('서버에 연결할 수 없습니다. 주소와 네트워크를 확인해 주세요.', null, null);
    if (path.startsWith('/v1/library/similarity/review')) return {ready: true, counts: {open: 6}};
    if (path.startsWith('/v1/library/characters/review?')) return server.review;
    if (path.startsWith('/v1/mobile-catalog/duplicates')) return {counts: {undecided: 2}};
    if (path.startsWith('/v1/collections/releases')) return releaseReply;
    if (path === '/v1/collections/status') return {revision: 'r1'};
    if (path === '/v1/mobile-catalog/refresh') return {job: null};
    if (path.startsWith('/v1/library/summary?')) { if (server.summary === 404) throw new ApiError('not found', 404, null); return server.summary; }
    if (path.startsWith('/v1/library/revisit?')) return revisitReply;
    if (path === '/v1/home/upcoming') { if (server.upcoming === 404) throw new ApiError('not found', 404, null); return server.upcoming; }
    if (path === '/v1/home/av-pick') { if (server.avPick === 404) throw new ApiError('not found', 404, null); return server.avPick; }
    if (path === '/v1/library/artists') return server.artists;
    if (path === '/v1/home/upcoming/wishlist') return {version: 1, operationId: (body as {operationId: string}).operationId, sequence: 1, revision: 3};
    if (path.startsWith('/v1/collections?')) return {ready: true, filterVersion: 1, revision: 'r1', items: works, nextCursor: null};
    if (path.startsWith('/v1/library/saved-days?') && server.savedDays) return server.savedDays(path);
    throw new Error(`unexpected ${path} ${method ?? ''}`);
  });
});
afterEach(() => {cleanup(); vi.useRealTimers(); setOutboxConnection(null); delete window.LakomicsNative;});

describe('shared Home attention on tablet', () => {
  it('acknowledges unread wishlist notices when a Home title is opened', async () => {
    const released = {...upcomingEntry, date: '2026-09-24', released: true, events: [{id: 'release-event', kind: 'released', previousValue: null, currentValue: '2026-09-24', detectedAt: '2026-09-25T00:00:00Z', readAt: null}]};
    server.upcoming = {version: 1, revision: 3, entries: [released], wishlist: [released], pending: []};
    render(<Home {...props()}/>);
    fireEvent.click(await within(await openDay('2026-09-24')).findByRole('button', {name: /Hades II/}));
    await waitFor(() => expect(mocks.api).toHaveBeenCalledWith('/v1/home/upcoming/wishlist', expect.anything(), expect.objectContaining({action: 'acknowledge', itemId: released.id, eventIds: ['release-event']}), 'POST', false, props().scope));
  });
  it('shows failed notice acknowledgement inside the open title sheet', async () => {
    const released = {...upcomingEntry, date: '2026-09-24', released: true, events: [{id: 'release-event', kind: 'released', previousValue: null, currentValue: '2026-09-24', detectedAt: '2026-09-25T00:00:00Z', readAt: null}]};
    server.upcoming = {version: 1, revision: 3, entries: [released], wishlist: [released], pending: []};
    const read = mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation((path: string, ...args: unknown[]) => path === '/v1/home/upcoming/wishlist' ? Promise.reject(new Error('offline')) : read(path, ...args));
    render(<Home {...props()}/>);
    fireEvent.click(await within(await openDay('2026-09-24')).findByRole('button', {name: /Hades II/}));
    expect((await screen.findByRole('alert')).textContent).toContain('발매 캘린더에서 다시 확인');
  });
  it.each(['other-server', 'other-library', 'invalid'])('does not use a shelf belonging to %s', async kind => {
    localStorage.setItem(HOME_RELEASE_SHELF_KEY, JSON.stringify({scope: kind === 'other-server' ? 'https://other.example' : props().scope, libraryId: 'old-library',
      value: {ready: true, revision: 'r0', works: kind === 'invalid' ? {} : works}}));
    const read = mocks.api.getMockImplementation()!;
    mocks.api.mockImplementation((path, ...args) => {
      if (path === '/v1/collections/status') return Promise.resolve({revision: 'r1', libraryId: 'current-library'});
      if (path.startsWith('/v1/collections?')) return new Promise(() => {});
      return read(path, ...args);
    });
    render(<Home {...props()}/>);
    await act(async () => {});
    expect(screen.queryByRole('region', {name: '달력'})).toBeNull();
    expect(screen.getByRole('status', {name: '홈 미디어'})).toBeTruthy();
  });

  it('hands the card slot privacy and the album callback', async () => {
    const p = props({onAlbum: vi.fn()}); render(<Home {...p}/>);
    const card = await screen.findByRole('region', {name:'오늘의 카드'});
    expect(card.getAttribute('data-privacy')).toBe('false');
    fireEvent.click(within(card).getByRole('button', {name:'앨범 열기'})); expect(p.onAlbum).toHaveBeenCalledOnce();
    await act(async () => {localStorage.setItem(PRIVACY_MODE_KEY, '1'); window.dispatchEvent(new Event(PRIVACY_MODE_EVENT));});
    expect(screen.getByRole('region', {name:'오늘의 카드'}).getAttribute('data-privacy')).toBe('true');
  });
  it('routes the review and pinned task rows', async () => {
    const p = props({captures:[item('pending')]}); render(<Home {...p}/>);
    fireEvent.click(await screen.findByRole('button',{name:/미분류 에셋7/})); expect(p.onUnclassified).toHaveBeenCalled(); expect(p.onLibrary).not.toHaveBeenCalled();
    fireEvent.click(await screen.findByRole('button',{name:/유사 이미지 검토6쌍/})); expect(p.onSimilarity).toHaveBeenCalled();
    fireEvent.click(await screen.findByRole('button',{name:/처리 대기1/})); expect(p.onPending).toHaveBeenCalled();
    fireEvent.click(await screen.findByRole('button',{name:/Todo남은 항목/})); expect(p.onNotes).toHaveBeenCalledWith('shop');
  });
  it('keeps NEW across tab visits, then clears it only when the item is opened', async () => {
    const p = props(); const view = render(<Home {...p}/>);
    const fresh = await monthRegion();
    expect(fresh.querySelector('[data-new]')).toBeTruthy();
    view.unmount(); const next = render(<Home {...p}/>);
    const card = await within(await openDay('2026-09-23')).findByRole('button',{name:/밤의 도서관.*4권/});
    expect(within(card).getByText('NEW')).toBeTruthy();
    fireEvent.click(card); expect(p.onWork).toHaveBeenCalledWith('night');
    await waitFor(() => expect(screen.queryByText('NEW')).toBeNull());
    next.unmount(); render(<Home {...p}/>);
    await monthRegion();
    expect(screen.queryByText('NEW')).toBeNull();
  });
});

it('preserves the visit after a failed release read and advances after a successful retry', async () => {
  const key='lakomics.home.visit.v1:https://a.example';
  const previous=new Date(2026,8,23).toISOString();
  localStorage.setItem(key,JSON.stringify({lastVisit:previous,pending:[],opened:[]}));
  const original=mocks.api.getMockImplementation()!;
  let fail=true;
  mocks.api.mockImplementation((path,...args)=>path.startsWith('/v1/collections/releases')&&fail
    ? Promise.reject(new ApiError('failed',500,null)) : original(path,...args));
  render(<Home {...props()}/>);
  await screen.findByRole('button',{name:/서버요청을 처리할 수 없음/});
  expect(JSON.parse(localStorage.getItem(key)!).lastVisit).toBe(previous);
  fail=false;
  const home=screen.getByLabelText('홈');
  fireEvent.touchStart(home,{touches:[{clientX:0,clientY:0}]});
  fireEvent.touchMove(home,{touches:[{clientX:0,clientY:150}]});
  fireEvent.touchEnd(home);
  await waitFor(()=>expect(document.querySelector('[data-new]')).toBeTruthy());
  await waitFor(()=>expect(JSON.parse(localStorage.getItem(key)!).lastVisit).not.toBe(previous));
});

/** The on-device notes backend: saves land in `notes`, so the next state read returns them. */
function notesBackend() {
  const saves: Note[] = [];
  const read = mocks.native.getMockImplementation()!;
  mocks.native.mockImplementation(async (op: string, input?: unknown) => {
    if (op === 'notesSave') {
      const draft = input as Note, previous = notes.find(entry => entry.id === draft.id);
      const saved = {...previous, ...draft, createdAt: previous?.createdAt ?? '2026-09-25T00:00:00Z', localRevision: (previous?.localRevision ?? 0) + 1, pending: false, conflict: false} as Note;
      notes = [saved, ...notes.filter(entry => entry.id !== draft.id)]; saves.push(saved);
      return saved;
    }
    if (op === 'notesSync') return {unlocked: true, notes, lastSyncedAt: '2026-09-25T05:00:00Z'};
    if (op === 'notesLedgerMonthId') { const {ledger, month} = input as {ledger: string; month: string}; return {id: notes.find(entry => entry.type === 'ledger-month' && entry.ledger === ledger && entry.month === month)?.id ?? `month-${month}`}; }
    return read(op, input);
  });
  return saves;
}
const savedBodies = (saves: Note[], title: string) => saves.filter(entry => entry.title === title).map(entry => entry.body);

describe('tablet Home month calendar', () => {
  it('places ledger payments on their day and keeps them read-only in the day sheet', async () => {
    notes = [note('ledger', {type: 'ledger', title: '가계부', pinned: false, income: null, recurring: [{id: 'r', name: '넷플릭스', amount: 17000, every: 1, unit: 'month', start: '2026-08-27', trial: false, until: null, remindDays: 0, memo: '', order: 'a'}], planned: []})];
    render(<Home {...props()}/>);
    await monthRegion();
    await waitFor(() => expect(cell('2026-09-27').textContent).toContain('넷플릭스'));
    expect(cell('2026-09-27').textContent).not.toContain('17,000');
    const sheet = within(await openDay('2026-09-27'));
    const charge = sheet.getByRole('group', {name: '넷플릭스 결제 예정'});
    expect(charge.textContent).toContain('고정·구독 자동');
    expect(sheet.getByLabelText('구독 합계').textContent).toBe('₩17,000');
    expect(sheet.queryByRole('button', {name: /넷플릭스/})).toBeNull();
  });
});

/** The saved-days reply for the 42 days of `path`: `counts` by date, zero elsewhere. */
describe('tablet Home day opening', () => {
  it('selects a day on one tap without opening it, and opens it on a second tap on the same day', async () => {
    render(<Home {...props()}/>);
    await monthRegion();
    fireEvent.click(cell('2026-09-24'));
    expect(cell('2026-09-24').getAttribute('aria-selected')).toBe('true');
    expect(screen.queryByRole('dialog')).toBeNull();
    fireEvent.click(cell('2026-09-24'));
    expect(await screen.findByRole('dialog', {name: /^9월 24일/})).toBeTruthy();
  });
});

describe('tablet Home day sheet', () => {
  it('writes the day memo into the hidden per-month note and shows the memo another device wrote', async () => {
    notes = [...pinnedNotes(), note('memo-0924', {type: 'checklist', title: '달력 메모 2026-09', pinned: false, archived: true, items: [{id: '2026-09-24', text: 'PC에서 쓴 메모', checked: false, order: 'V'}]})];
    const saves = notesBackend();
    render(<Home {...props()}/>);
    await monthRegion();
    await waitFor(() => expect(cell('2026-09-24').getAttribute('aria-label')).toContain('메모 있음'));
    const other = within(await openDay('2026-09-24')).getByRole('textbox', {name: '9월 24일 메모'}) as HTMLTextAreaElement;
    expect(other.value).toBe('PC에서 쓴 메모');
    fireEvent.click(screen.getByRole('button', {name: '닫기'}));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const memo = within(await openDay('2026-09-25')).getByRole('textbox', {name: '9월 25일 메모'});
    fireEvent.change(memo, {target: {value: '엣지러너 정주행'}});
    await waitFor(() => expect(saves.at(-1)).toMatchObject({id: 'memo-0924', archived: true}), {timeout: 3000});
    expect(saves.at(-1)!.items).toEqual([{id: '2026-09-24', text: 'PC에서 쓴 메모', checked: false, order: 'V'}, {id: '2026-09-25', text: '엣지러너 정주행', checked: false, order: 'V'}]);
    expect(cell('2026-09-25').getAttribute('aria-label')).toContain('메모 있음');
  });
  it('pulls a day memo the PC wrote while Home shows, without opening Notes', async () => {
    const pcMemo = note('memo-1119', {type: 'checklist', title: '달력 메모 2026-09', pinned: false, archived: true, items: [{id: '2026-09-24', text: 'PC에서 쓴 메모', checked: false, order: 'V'}]});
    const read = mocks.native.getMockImplementation()!;
    mocks.native.mockImplementation(async (op: string, input?: unknown) => op === 'notesSync' ? {unlocked: true, notes: [...notes, pcMemo], lastSyncedAt: '2026-09-25T05:00:00Z'} : read(op, input));
    render(<Home {...props()}/>);
    await monthRegion();
    await waitFor(() => expect(within(cell('2026-09-24')).getByText('PC에서 쓴 메모', {ignore: false})).toBeTruthy());
    expect(mocks.native).toHaveBeenCalledWith('notesSync', expect.anything());
  });
  it('hides subscription amounts in privacy mode while keeping names and the memo', async () => {
    notes = [note('ledger', {type: 'ledger', title: '구독', pinned: true, income: null, recurring: [{id: 'r', name: '넷플릭스', amount: 17000, every: 1, unit: 'month', start: '2026-08-27', trial: false, until: null, remindDays: 0, memo: '', order: 'a'}], planned: []})];
    localStorage.setItem(PRIVACY_MODE_KEY, '1');
    render(<Home {...props()}/>);
    await monthRegion();
    const sheet = within(await openDay('2026-09-27'));
    const row = await sheet.findByRole('group', {name: '넷플릭스 결제 예정'});
    expect(row.textContent).toContain('넷플릭스');
    expect(row.textContent).not.toContain('17,000');
    expect(within(row).getByLabelText('금액 숨김')).toBeTruthy();
    expect(sheet.getByRole('textbox', {name: '9월 27일 메모'})).toBeTruthy();
  });
});

describe('tablet Home tools and the 링크 보관 sheet', () => {
  it('saves 빠른 메모 by itself into one plain note titled 빠른 메모, and keeps editing the same note', async () => {
    notes = []; const saves = notesBackend();
    render(<Home {...props()}/>);
    const memo = await screen.findByRole('textbox', {name: '빠른 메모'});
    await waitFor(() => expect((memo as HTMLTextAreaElement).disabled).toBe(false));
    fireEvent.change(memo, {target: {value: '우유 사기'}});
    await waitFor(() => expect(savedBodies(saves, '빠른 메모')).toContain('우유 사기'), {timeout: 3000});
    expect(saves[0]).toMatchObject({title: '빠른 메모', pinned: false});
    fireEvent.change(memo, {target: {value: '우유 사기 / 계란'}});
    await waitFor(() => expect(savedBodies(saves, '빠른 메모')).toContain('우유 사기 / 계란'), {timeout: 3000});
    expect(new Set(saves.filter(entry => entry.title === '빠른 메모').map(entry => entry.id)).size).toBe(1);
  });
  it('keeps a pasted link in the shared 링크 보관 note format, without a preview, and ignores a repeat', async () => {
    notes = []; const saves = notesBackend();
    render(<TabletLinksSheet store={tabletHomeNotes(props().scope)} root={props().scope} privacy={false} onOpenNotes={vi.fn()} onClose={vi.fn()}/>);
    const input = await screen.findByRole('textbox', {name: 'URL 붙여넣기'});
    await waitFor(() => expect((input as HTMLInputElement).disabled).toBe(false));
    fireEvent.paste(input, {clipboardData: {getData: () => 'https://www.example.org/a'}});
    await waitFor(() => expect(savedBodies(saves, '링크 보관')).toHaveLength(1));
    const rows = parseLinks(savedBodies(saves, '링크 보관')[0]);
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({url: 'https://www.example.org/a', title: 'example.org'});
    expect(rows[0].imageUrl).toBeUndefined();
    expect(saves[0].body.startsWith('링크 보관\n\n```json')).toBe(true);
    expect(await screen.findByRole('button', {name: /example\.org.*example\.org/})).toBeTruthy();
    fireEvent.change(input, {target: {value: 'https://www.example.org/a'}});
    fireEvent.click(screen.getByRole('button', {name: '보관'}));
    await act(async () => {await Promise.resolve();});
    for (const body of savedBodies(saves, '링크 보관')) expect(parseLinks(body)).toHaveLength(1);
    fireEvent.change(input, {target: {value: 'not a url'}});
    fireEvent.click(screen.getByRole('button', {name: '보관'}));
    expect((await screen.findAllByRole('status')).some(status => status.textContent?.includes('http 또는 https'))).toBe(true);
  });
  it('shows PC-filled previews, loads only https thumbnails and masks them in privacy mode', async () => {
    const kept = [
      {url: 'https://a.example/1', title: '첫 글', siteName: 'A 사이트', imageUrl: 'https://img.example/1.png', savedAt: '2026-09-25T09:00:00Z'},
      {url: 'https://b.example/2', title: 'b.example', savedAt: '2026-09-24T09:00:00Z'},
      {url: 'https://c.example/3', title: '평문 이미지', imageUrl: 'http://img.example/3.png', savedAt: '2026-09-23T09:00:00Z'},
    ];
    notes = [{...note('links', {title: '링크 보관', pinned: false}), body: serializeLinks(kept)}];
    const view = render(<TabletLinksSheet store={tabletHomeNotes(props().scope)} root={props().scope} privacy={false} onOpenNotes={vi.fn()} onClose={vi.fn()}/>);
    const first = await screen.findByRole('button', {name: /첫 글.*A 사이트/});
    await waitFor(() => expect(first.querySelector('img')?.getAttribute('src')).toBe('https://img.example/1.png'));
    expect(screen.getByRole('button', {name: /b\.example.*b\.example/})).toBeTruthy();
    expect(screen.getByRole('button', {name: /평문 이미지(?! (복사|삭제))/}).querySelector('img')).toBeNull();
    view.rerender(<TabletLinksSheet store={tabletHomeNotes(props().scope)} root={props().scope} privacy onOpenNotes={vi.fn()} onClose={vi.fn()}/>);
    const section = screen.getByRole('region', {name: '링크 보관'});
    expect(section.querySelectorAll('img')).toHaveLength(0);
    // Only the link with a usable https image keeps a (masked) thumbnail; the others show text only.
    expect(section.querySelectorAll('.home-cover-placeholder.is-private')).toHaveLength(1);
    expect(section.querySelectorAll('.home-tab-link__thumb')).toHaveLength(1);
    view.unmount();
  });
  it('opens a kept link outside the app', async () => {
    notes = [{...note('links', {title: '링크 보관', pinned: false}), body: serializeLinks([{url: 'https://a.example/1', title: '첫 글', savedAt: '2026-09-25T09:00:00Z'}])}];
    render(<TabletLinksSheet store={tabletHomeNotes(props().scope)} root={props().scope} privacy={false} onOpenNotes={vi.fn()} onClose={vi.fn()}/>);
    fireEvent.click(await screen.findByRole('button', {name: /첫 글(?!.*(복사|삭제)$)/}));
    await waitFor(() => expect(mocks.native).toHaveBeenCalledWith('openExternal', {url: 'https://a.example/1'}));
  });
});
