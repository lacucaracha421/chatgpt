import { act, cleanup, fireEvent, render } from '@testing-library/react';
import {afterEach, expect, it, vi} from 'vitest';
import {WorkStrip} from './WorkStage';

afterEach(cleanup);
// A lone artwork has no strip, so a second tile (without a thumbnail) keeps it on screen.
const props = {av: false, mode: 'case', artworks: [{id: 'art'}, {id: 'more'}], privacy: false, thumbnailUrl: (id: string) => id === 'more' ? null : `/thumb/${id}`, onPick: vi.fn()};
const only = (src: string) => (id: string) => id === 'art' ? src : null;

it('ignores cancelled thumbnail decodes when a pending work changes away and back to the same source', async () => {
  const onReady = vi.fn();
  const {container, rerender} = render(<WorkStrip {...props} thumbnailUrl={only('/a')} onReady={onReady}/>);
  const image = container.querySelector<HTMLImageElement>('img')!;
  const pending: (() => void)[] = [];
  Object.defineProperty(image, 'decode', {value: () => new Promise<void>(resolve => pending.push(resolve))});
  fireEvent.load(image);
  rerender(<WorkStrip {...props} thumbnailUrl={only('/b')} onReady={onReady}/>);
  fireEvent.load(image);
  rerender(<WorkStrip {...props} thumbnailUrl={only('/a')} onReady={onReady}/>);
  await act(async () => {pending[0](); pending[1]();});
  expect(onReady).not.toHaveBeenCalled();
  fireEvent.load(image);
  await act(async () => pending[2]());
  expect(onReady).toHaveBeenCalled();
});

it('settles failed strip images so the work can switch to its available faces', async () => {
  const onReady = vi.fn();
  const {container} = render(<WorkStrip {...props} av frontThumbnailUrl="/front" onReady={onReady}/>);
  await act(async () => fireEvent.load(container.querySelector('img[src="/front"]')!));
  expect(onReady).not.toHaveBeenCalled();
  await act(async () => fireEvent.error(container.querySelector('img[src="/thumb/art"]')!));
  expect(onReady).toHaveBeenCalled();
});
