import {act, cleanup, fireEvent, render, screen, within} from '@testing-library/react';
import {afterEach, expect, it, vi} from 'vitest';
import { MoreSheet, type MoreOptions } from './MoreSheet';
afterEach(cleanup);
it('reserves the trash count slot and shows only the fresh complete read on each opening',async()=>{
  let finish!:(count:number|null)=>void;
  const readTrashCount=vi.fn((_signal:AbortSignal)=>new Promise<number|null>(resolve=>{finish=resolve;}));
  const props=options({trashCount:8,readTrashCount});
  const view=render(<MoreSheet {...props} onClose={vi.fn()}/>);
  const row=screen.getByRole('button',{name:'휴지통'}),slot=row.querySelector('.more-panel__count--trash');
  expect(slot?.textContent).toBe('');expect(row.textContent).toBe('휴지통');
  await act(async()=>finish(12));
  expect(screen.getByRole('button',{name:'휴지통 12개'})).toBe(row);
  expect(row.querySelector('.more-panel__count--trash')).toBe(slot);
  view.unmount();render(<MoreSheet {...props} onClose={vi.fn()}/>);
  expect(screen.getByRole('button',{name:'휴지통'}).textContent).toBe('휴지통');
  await act(async()=>finish(null));expect(screen.getByRole('button',{name:'휴지통'}).textContent).toBe('휴지통');
  expect(readTrashCount).toHaveBeenCalledTimes(2);
  expect(readTrashCount.mock.calls[0]![0].aborted).toBe(true);
});
function options(overrides: Partial<MoreOptions> = {}): MoreOptions {
  return {reviewCount:3, unsortedCount:1200, unseen:2, trashCount:8,
    onReview:vi.fn(), onUnsorted:vi.fn(), onExchange:vi.fn(), onArtists:vi.fn(), onTrash:vi.fn(), onSettings:vi.fn(), ...overrides};
}
it('shows PC queue grouping and only tablet destinations', () => {
  render(<MoreSheet {...options()} onClose={vi.fn()}/>);
  expect(within(screen.getByRole('navigation',{name:'확인할 것'})).getAllByRole('button').map(button=>button.textContent)).toEqual(['유사 이미지 검토3','미분류1,200','전송2']);
  expect(within(screen.getByRole('navigation',{name:'이동'})).getAllByRole('button').map(button=>button.textContent)).toEqual(['작가','휴지통8','설정']);
  for (const label of ['통계','홈','에셋','컬렉션','카탈로그','메모']) expect(screen.queryByRole('button',{name:label})).toBeNull();
});
it.each([['유사 이미지 검토 3개','onReview'],['미분류 1,200개','onUnsorted'],['전송 2개','onExchange'],['작가','onArtists'],['휴지통 8개','onTrash'],['설정','onSettings']] as const)('closes More and runs %s', (label, action) => {
  const props=options(), close=vi.fn();
  render(<MoreSheet {...props} onClose={close}/>);
  fireEvent.click(screen.getByRole('button',{name:label}));
  expect(close).toHaveBeenCalledOnce(); expect(props[action]).toHaveBeenCalledOnce();
  expect(close.mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(props[action]).mock.invocationCallOrder[0]);
});
