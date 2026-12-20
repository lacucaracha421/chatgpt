import {act, cleanup, fireEvent, render, screen, within} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {TabletCardAlbum} from './TabletCardAlbum';
import type {AlbumPage, ServerCard, TabletCardsApi} from './cardsClient';

const serverCard = (changes: Partial<ServerCard> = {}): ServerCard => ({
  slot: null, characterId: 'c1', characterName: '루나', seriesName: '별자리', tier: 'sr', artAssetId: 'a1', artWidth: 1000, artHeight: 1400,
  cutout: null, count: 2, level: 3, serial: null, isNew: false, firstDrawnAt: '2026-10-15T01:00:00Z', ...changes,
});
const page = (cards: ServerCard[], nextCursor: string | null = null, revision = 1): AlbumPage => ({version: 1, revision, cards, nextCursor});
function apiFixture(pages: AlbumPage[]) {
  let call = 0;
  const api: TabletCardsApi = {
    state: vi.fn(), open: vi.fn(), keep: vi.fn(), pack: vi.fn(),
    setTrashed: vi.fn(async () => ({})),
    album: vi.fn(async () => pages[Math.min(call++, pages.length - 1)]),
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

const luna = (tier: ServerCard['tier'], count = 1) => serverCard({tier, count, characterId: 'c1', characterName: '루나', artAssetId: `a-${tier}`});
const mika = serverCard({characterId: 'c2', characterName: '미카', seriesName: '가을', tier: 'n', artAssetId: 'a2'});

it('filters by tier and series', async () => {
  const api = apiFixture([page([luna('n'), luna('ssr'), mika])]);
  render(<TabletCardAlbum api={api} onClose={vi.fn()}/>); await settle(500);
  fireEvent.click(within(screen.getByRole('group', {name: '카드 등급'})).getByRole('button', {name: 'N'}));
  expect(screen.getByRole('button', {name: '루나 · N'})).toBeTruthy();
  expect(screen.getByRole('button', {name: '미카 · N'})).toBeTruthy();
  fireEvent.click(within(screen.getByRole('group', {name: '시리즈'})).getByRole('button', {name: '가을 · 1명'}));
  expect(screen.queryByRole('button', {name: '루나 · N'})).toBeNull();
  expect(screen.getByRole('button', {name: '미카 · N'})).toBeTruthy();
  fireEvent.click(within(screen.getByRole('group', {name: '카드 등급'})).getByRole('button', {name: 'LR'}));
  expect(screen.getByText('이 등급의 카드가 없습니다')).toBeTruthy();
});

it('loads the next page from its cursor with 더 보기 and merges it', async () => {
  const api = apiFixture([page([luna('n')], 'cursor-1'), page([mika], null)]);
  render(<TabletCardAlbum api={api} onClose={vi.fn()}/>); await settle(500);
  expect(screen.queryByRole('button', {name: '미카 · N'})).toBeNull();
  fireEvent.click(screen.getByRole('button', {name: '더 보기'})); await settle(500);
  expect(vi.mocked(api.album).mock.calls[1][0]).toBe('cursor-1');
  expect(screen.getByRole('button', {name: '루나 · N'})).toBeTruthy();
  expect(screen.getByRole('button', {name: '미카 · N'})).toBeTruthy();
  expect(screen.queryByRole('button', {name: '더 보기'})).toBeNull();
});

it('shows an error without dropping the cards and retries', async () => {
  const api = apiFixture([page([luna('n')], 'cursor-1')]);
  render(<TabletCardAlbum api={api} onClose={vi.fn()}/>); await settle(500);
  vi.mocked(api.album).mockRejectedValueOnce(new Error('offline'));
  fireEvent.click(screen.getByRole('button', {name: '더 보기'})); await settle(500);
  expect(screen.getByRole('alert').textContent).toContain('카드 앨범을 불러오지 못했습니다');
  expect(screen.getByRole('button', {name: '루나 · N'})).toBeTruthy();
  fireEvent.click(screen.getByRole('button', {name: '다시 시도'})); await settle(500);
  expect(screen.queryByRole('alert')).toBeNull();
});

it('hardware Back closes only the viewer', async () => {
  const api = apiFixture([page([luna('ssr')])]), onClose = vi.fn();
  render(<TabletCardAlbum api={api} onClose={onClose}/>); await settle(500);
  fireEvent.click(screen.getByRole('button', {name: '루나 · SSR'})); await settle(500);
  expect(screen.getByRole('dialog')).toBeTruthy();
  act(() => { window.dispatchEvent(new Event('lakomics-back')); }); await settle(500);
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(onClose).not.toHaveBeenCalled();
});

it('confirms trash with Android Back cancelling first, restores cards and shows no NEW', async () => {
  const api = apiFixture([page([])]);
  let trashed = false;
  vi.mocked(api.album).mockImplementation(async (_after, _signal, trash = false) => page(trash === trashed ? [serverCard({isNew: true})] : []));
  vi.mocked(api.setTrashed).mockImplementation(async (_character, _tier, value) => { trashed = value; });
  render(<TabletCardAlbum api={api} onClose={vi.fn()}/>); await settle(2500);
  expect(screen.queryByText('NEW')).toBeNull();
  fireEvent.click(screen.getByRole('button', {name: '루나 · SR'})); await settle(2500);
  expect(screen.queryByText('NEW')).toBeNull();
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', {name: '카드 삭제'}));
  expect(api.setTrashed).not.toHaveBeenCalled();
  act(() => { window.dispatchEvent(new Event('lakomics-back')); }); await settle();
  expect(screen.queryByRole('dialog', {name: '카드를 휴지통으로 옮길까요?'})).toBeNull();
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', {name: '카드 삭제'}));
  fireEvent.click(screen.getByRole('button', {name: '휴지통으로 이동'})); await settle(2500);
  expect(api.setTrashed).toHaveBeenCalledWith('c1', 'sr', true);
  expect(screen.queryByRole('button', {name: '루나 · SR'})).toBeNull();
  fireEvent.click(screen.getByRole('button', {name: '휴지통'})); await settle(2500);
  fireEvent.click(screen.getByRole('button', {name: '루나 · SR'})); await settle(2500);
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', {name: '복원'})); await settle(2500);
  expect(api.setTrashed).toHaveBeenCalledWith('c1', 'sr', false);
  expect(screen.getByText('카드 휴지통이 비어 있습니다')).toBeTruthy();
  fireEvent.click(screen.getByRole('button', {name: '보유 카드'})); await settle(2500);
  expect(screen.getByRole('button', {name: '루나 · SR'}).textContent).toContain('×2');
});
