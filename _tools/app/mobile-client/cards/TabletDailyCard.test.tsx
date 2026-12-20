import {act, cleanup, fireEvent, render, screen, within} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {TabletDailyCard} from './TabletDailyCard';
import {operationId, saveResult, type CardState, type OpenResult, type ServerCard, type TabletCardsApi} from './cardsClient';

const serverCard = (changes: Partial<ServerCard> = {}): ServerCard => ({
  slot: 0, characterId: 'c1', characterName: '루나', seriesName: '별자리', tier: 'sr', artAssetId: 'a1', artWidth: 1000, artHeight: 1400,
  cutout: null, count: 1, level: 1, serial: null, isNew: true, firstDrawnAt: '2026-10-15T01:00:00Z', ...changes,
});
const state = (changes: Partial<CardState> = {}): CardState => ({
  version: 1, revision: 1, day: '2026-10-15', nextResetAt: '2026-10-15T20:00:00Z', unopened: [{id: 'd-20261015', kind: 'daily', day: '2026-10-15'}],
  pendingKeep: [], prefetch: [], savedToday: 0, bonusThreshold: 50, bonusGranted: false, cover: {day: '2026-10-15', assetIds: ['cover1']},
  albumSummary: {cards: 1, total: 3}, ...changes,
});
const result = (alreadyOpened = false): OpenResult => ({
  packId: 'd-20261015', openedAt: '2026-10-15T01:00:00Z', alreadyOpened,
  cards: Array.from({length: 5}, (_, slot) => serverCard({slot, tier: slot === 4 ? 'lr' : 'n', characterName: `서버 카드 ${slot}`, characterId: `c${slot}`, artAssetId: `art${slot}`})),
});
const decided = (slots: number[], packId = 'd-20261015'): OpenResult => ({
  ...result(true), packId, keptAt: '2026-10-15T02:00:00Z', alreadyKept: false,
  cards: result().cards.map(card => ({...card, kept: slots.includes(card.slot!)})),
});
function apiFixture(snapshot = state()) {
  const api: TabletCardsApi = {
    state: vi.fn(async () => snapshot), open: vi.fn(async () => result()),
    keep: vi.fn(async (packId: string, _operation: string, slots: number[]) => decided(slots, packId)),
    pack: vi.fn(async (packId: string) => ({...result(true), packId})),
    setTrashed: vi.fn(async () => ({})),
    album: vi.fn(async () => ({version: 1, revision: 1, cards: [serverCard()], nextCursor: null})),
    art: vi.fn(async id => `https://art.test/${id}.jpg`), cutout: vi.fn(async id => `https://cut.test/${id}.png`),
  };
  return api;
}
const settle = async (ms = 0) => { await act(async () => { await vi.advanceTimersByTimeAsync(ms); }); };
beforeEach(() => {
  vi.useFakeTimers(); vi.setSystemTime(new Date('2026-10-15T02:00:00Z')); localStorage.clear();
  vi.stubGlobal('matchMedia', vi.fn(() => ({matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn()})));
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
});
afterEach(() => { cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const show = (api: TabletCardsApi, props: Partial<Parameters<typeof TabletDailyCard>[0]> = {}) =>
  render(<TabletDailyCard api={api} root="tablet" privacy={false} onOpenAlbum={vi.fn()} {...props}/>);
/** Opens the pending pack from Home, with the cards already dealt (reduced motion). */
async function openPack(api: TabletCardsApi) {
  show(api); await settle();
  fireEvent.click(screen.getByRole('button', {name: '오늘의 카드 팩 열기'})); await settle(500);
}

it('tears, draws once with a stored retry key, and reuses that key after a failed tear', async () => {
  const api = apiFixture(); vi.mocked(api.open).mockRejectedValueOnce(new Error('offline'));
  await openPack(api);
  expect(screen.getByRole('alert').textContent).toContain('팩을 열지 못했습니다');
  const firstId = vi.mocked(api.open).mock.calls[0][1];
  expect(firstId).toBe(operationId('tablet', 'd-20261015'));
  fireEvent.keyDown(screen.getByRole('button', {name: /팩 뜯기/}), {key: 'Enter'}); await settle(500);
  expect(vi.mocked(api.open).mock.calls[1][1]).toBe(firstId);
  expect(within(screen.getByRole('dialog')).getAllByRole('img', {name: /서버 카드/})).toHaveLength(5);
  expect(document.querySelector('.pack-opening')?.getAttribute('data-phase')).toBe('results');
});

it('keeps the keep step open with an error and the same key after a failed keep', async () => {
  const api = apiFixture(); vi.mocked(api.keep).mockRejectedValueOnce(new Error('offline'));
  await openPack(api);
  fireEvent.click(document.querySelectorAll<HTMLElement>('.pack-opening__slot')[1]);
  fireEvent.click(screen.getByRole('button', {name: '앨범에 넣기 (1장)'})); await settle(1000);
  expect(screen.getByRole('alert').textContent).toContain('앨범에 넣지 못했습니다');
  const firstKey = vi.mocked(api.keep).mock.calls[0][1];
  fireEvent.click(screen.getByRole('button', {name: '앨범에 넣기 (1장)'})); await settle(1000);
  expect(vi.mocked(api.keep).mock.calls[1][1]).toBe(firstKey);
  expect(screen.getByText('앨범에 1장을 넣었습니다')).toBeTruthy();
});

it('shows a pack another device already decided instead of asking to retry the keep', async () => {
  const api = apiFixture(); vi.mocked(api.keep).mockRejectedValueOnce(new Error('alreadyKept'));
  vi.mocked(api.pack).mockResolvedValueOnce(decided([3]));
  await openPack(api);
  fireEvent.click(document.querySelectorAll<HTMLElement>('.pack-opening__slot')[1]);
  fireEvent.click(screen.getByRole('button', {name: '앨범에 넣기 (1장)'})); await settle(1000);
  expect(screen.queryByRole('alert')).toBeNull();
  expect(screen.getByText('이미 정리된 팩입니다 · 앨범에 1장')).toBeTruthy();
  expect(screen.queryByRole('button', {name: /앨범에 넣기/})).toBeNull();
});

it('recovers a pack opened on another device and shows it as already opened', async () => {
  const api = apiFixture(state({unopened: []}));
  vi.mocked(api.open).mockResolvedValue(result(true));
  show(api); await settle();
  expect(screen.queryByRole('img', {name: /서버 카드/})).toBeNull();
  expect(api.open).toHaveBeenCalledOnce();
  fireEvent.click(screen.getByRole('button', {name: '오늘의 결과 보기'})); await settle();
  expect(document.querySelector('.pack-opening')?.getAttribute('data-phase')).toBe('results');
  expect(screen.queryByRole('button', {name: '카드 뒤집기'})).toBeNull();
});

it('keeps an older undecided pack reachable once no sealed pack is left', async () => {
  saveResult('tablet', result());
  const pendingKeep = [{packId: 'd-20261014', openedAt: '2026-10-14T01:00:00Z', expiresAt: '2026-10-21T01:00:00Z'}, {packId: 'd-20261015', openedAt: '2026-10-15T01:00:00Z', expiresAt: '2026-10-22T01:00:00Z'}];
  const api = apiFixture(state({unopened: [], pendingKeep}));
  show(api); await settle();
  fireEvent.click(screen.getByRole('button', {name: '정리할 팩 2개'})); await settle();
  expect(api.pack).toHaveBeenCalledWith('d-20261014');
  expect(screen.getAllByRole('checkbox')).toHaveLength(5);
});

it('hides the pack cover and the cards in private mode', async () => {
  saveResult('tablet', result()); const api = apiFixture(state({unopened: []}));
  show(api, {privacy: true}); await settle();
  expect(document.querySelector('.daily-card-pack .pk-col.privacy-mask')).toBeTruthy();
  fireEvent.click(screen.getByRole('button', {name: '오늘의 결과 보기'})); await settle();
  expect(document.querySelector('.trading-card .f-bg.privacy-mask')).toBeTruthy();
  expect(document.querySelector('.trading-card img.f-bg')).toBeNull();
});
