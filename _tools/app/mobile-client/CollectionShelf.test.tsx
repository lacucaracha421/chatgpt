import { act, fireEvent, cleanup, render } from '@testing-library/react';
import {afterEach, expect, it, vi} from 'vitest';
import type {CollectionSummary} from './collectionModel';
const mocks = vi.hoisted(() => ({native: vi.fn()}));
vi.mock('./transport', () => ({native: mocks.native}));
import { ShelfTile } from './CollectionShelf';
const item: CollectionSummary = {id: 'manga', name: '만화 제목', author: '작가 이름', type: 'manga', showcase: false,
  selectedWorkArtworkId: 'first', volumes: [
    {id: 'v1', volumeNumber: 1, editionIndex: 0, displayLabel: '1', coverArtworkId: 'first', coverFocusX: .25},
    {id: 'v2', volumeNumber: 2, editionIndex: 0, displayLabel: '2', coverArtworkId: 'second', coverFocusX: .75},
  ]};
afterEach(() => {cleanup(); vi.useRealTimers(); vi.clearAllMocks();});

it('does not retry a definitive artwork 404 and retries when the publication changes', async () => {
  vi.useFakeTimers();
  mocks.native.mockRejectedValue(Object.assign(new Error('Artwork variant unavailable'), {status: 404}));
  const work:CollectionSummary={id:'zelda',name:'The Legend of Zelda',type:'game',showcase:false,selectedWorkArtworkId:'cover'};
  const tile=(revision:string)=><ShelfTile item={work} revision={revision} active privacy={false} picked={false} onTap={()=>{}}/>;
  const view=render(tile('r1'));
  await act(async()=>{await vi.advanceTimersByTimeAsync(30_000);});
  expect(mocks.native.mock.calls.filter(([op])=>op==='collectionArtwork')).toHaveLength(1);
  view.rerender(tile('r2'));
  await act(async()=>{await vi.advanceTimersByTimeAsync(0);});
  expect(mocks.native.mock.calls.filter(([op])=>op==='collectionArtwork')).toHaveLength(2);
});

it('holds a tablet item while front and spine tickets arrive separately, then reveals together', async () => {
  vi.useFakeTimers({toFake: ['setTimeout', 'clearTimeout']});
  let resolveFront!: (ticket: {url: string}) => void, resolveSpine!: (ticket: {url: string}) => void;
  mocks.native.mockImplementation((_command, args) => new Promise(resolve => {
    if (args.artworkId === 'spine') resolveSpine = resolve; else resolveFront = resolve;
  }));
  const game = {...item, id: 'ticket-game', type: 'game' as const, spineArtworkId: 'spine'};
  const {container} = render(<ShelfTile item={game} revision="r1" active privacy={false} picked={false} onTap={() => undefined}/>);
  const frame = container.querySelector('.collection-light-case')!;
  expect(frame.getAttribute('data-revealed')).toBe('false');
  expect(container.querySelector('.spine-title')).toBeNull();
  await act(async () => resolveFront({url: 'https://example.invalid/tablet-front'}));
  const front = container.querySelector<HTMLImageElement>('.cs-front img')!;
  fireEvent.load(front);
  expect(front.style.visibility).toBe('hidden');
  await act(async () => resolveSpine({url: 'https://example.invalid/tablet-spine'}));
  const spine = container.querySelector<HTMLImageElement>('.cs-spine img')!;
  fireEvent.load(spine);
  expect(frame.getAttribute('data-ready')).toBe('true');
  expect(front.style.visibility).toBe('');
  expect(spine.style.visibility).toBe('');
  expect(vi.getTimerCount()).toBe(0);
});
