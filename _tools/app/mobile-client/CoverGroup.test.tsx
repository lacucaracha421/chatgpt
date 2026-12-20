import {act, cleanup, fireEvent, render} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import type {Asset} from './types';
const mocks = vi.hoisted(() => ({loadThumbnail:vi.fn()}));
vi.mock('./media',() => ({loadThumbnail:mocks.loadThumbnail}));
import {Cover} from './CoverGroup';

const asset:Asset = {id:'cover',kind:'image'};
const advance = (ms = 0) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
const image = () => document.querySelector('.home-cover img');
// A failed thumbnail resolves without a preview (prepareAssets swallows the error).
const failed = async (item:Asset) => ({...item,ratio:1});
const ready = async (item:Asset) => ({...item,preview:`https://example.invalid/${item.id}`});
beforeEach(() => { vi.useFakeTimers(); mocks.loadThumbnail.mockReset(); });
afterEach(() => { cleanup(); vi.useRealTimers(); });

it('retries a rejected thumbnail request and fades the decoded late cover',async()=>{
  const animate=vi.fn(()=>({cancel:vi.fn()}));
  mocks.loadThumbnail.mockRejectedValueOnce(new Error('offline')).mockImplementation(ready);
  render(<Cover asset={asset} paused={false}/>);await advance(1000);
  expect(mocks.loadThumbnail).toHaveBeenCalledTimes(2);
  const img=image() as HTMLImageElement;
  Object.defineProperty(img,'animate',{value:animate});
  Object.defineProperty(img,'decode',{value:()=>Promise.resolve()});
  // Only a cover whose pixels arrive after the first frame is "late"; an earlier load belongs to the page.
  await advance(20);
  await act(async()=>fireEvent.load(img));
  expect(animate).toHaveBeenCalledWith([{opacity:0},{opacity:1}],expect.objectContaining({duration:150}));
});

it('never retries assets that have no thumbnail, and cancels a pending retry on pause or unmount', async () => {
  mocks.loadThumbnail.mockImplementation(failed);
  render(<Cover asset={{...asset,id:'none',thumbnail_available:false}} paused={false}/>);
  render(<Cover asset={{...asset,id:'pending',pending:true}} paused={false}/>);
  await advance(60_000); expect(mocks.loadThumbnail).toHaveBeenCalledTimes(2);
  cleanup(); mocks.loadThumbnail.mockClear();
  const view = render(<Cover asset={asset} paused={false}/>); await advance();
  view.rerender(<Cover asset={asset} paused/>); await advance(60_000);
  expect(mocks.loadThumbnail).toHaveBeenCalledTimes(1);
  view.rerender(<Cover asset={asset} paused={false}/>); await advance();
  expect(mocks.loadThumbnail).toHaveBeenCalledTimes(2);
  view.unmount(); await advance(60_000);
  expect(mocks.loadThumbnail).toHaveBeenCalledTimes(2);
});

it('holds a loaded cover when a refreshed preview waits to decode',async()=>{
  const view=render(<Cover asset={{...asset,preview:'https://example.invalid/old'}} paused={false}/>);
  const old=image() as HTMLImageElement;
  await act(async()=>fireEvent.load(old));
  view.rerender(<Cover asset={{...asset,preview:'https://example.invalid/new'}} paused={false}/>);
  const next=document.querySelector<HTMLImageElement>('[data-stable-image-loading]')!;
  let decoded!:()=>void;
  Object.defineProperty(next,'decode',{value:()=>new Promise<void>(resolve=>{decoded=resolve;})});
  await act(async()=>fireEvent.load(next));
  expect(old.src).toBe('https://example.invalid/old');expect(old.style.visibility).toBe('');
  expect(next.style.visibility).toBe('hidden');
  await act(async()=>decoded());
  expect(next.style.visibility).toBe('');expect(old.style.visibility).toBe('hidden');
});
