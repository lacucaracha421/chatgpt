import {act, cleanup, fireEvent, render, screen} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {AssetSummary} from '../library/types';
import {AssetGallery} from './AssetGallery';

const items: AssetSummary[] = Array.from({length:120}, (_, i) => ({
  id:`asset-${i}`, title:null, originalName:`${i}.png`, byteSize:1, width:200, height:200,
  collectedAt:i < 60 ? '2026-10-01T00:00:00Z' : '2025-09-01T00:00:00Z', favorite:false,
  sourceUrl:null, sourcePublishedAt:null, creatorName:null, creatorHandle:null, creatorUrl:null,
  importSource:null, importBatchId:null, originalModifiedAt:null, media:{kind:'image'},
}));
const rect = (top:number, height:number, width=840) => ({left:0, right:width, top, bottom:top+height, height, width, x:0, y:top, toJSON:()=>({})});
beforeEach(() => {
  vi.useFakeTimers();
  Object.defineProperties(HTMLElement.prototype, {
    clientWidth:{configurable:true, get:()=>840}, offsetWidth:{configurable:true, get:()=>840},
    clientHeight:{configurable:true, get:()=>400}, offsetHeight:{configurable:true, get:()=>400},
    scrollHeight:{configurable:true, get() { return Number.parseFloat(this.querySelector('.asset-gallery__virtual-space')?.style.height ?? '0'); }},
    setPointerCapture:{configurable:true, value:vi.fn()}, releasePointerCapture:{configurable:true, value:vi.fn()},
  });
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function(this: HTMLElement) {
    return this.classList.contains('pc-scrubber-zone') ? rect(28,384,24) : rect(20,400);
  });
});
afterEach(() => { cleanup(); localStorage.clear(); vi.useRealTimers(); vi.restoreAllMocks(); });

function mount() {
  const view=render(<AssetGallery layout="masonry" items={items} />);
  const list=view.container.querySelector('.asset-gallery__scroll') as HTMLElement;
  const zone=document.querySelector('.pc-scrubber-zone') as HTMLElement;
  return {...view,list,zone};
}
describe('AssetGallery PC scrubber', () => {
  it('seeks mounted virtual tiles by mouse drag and shows their month near the pointer', () => {
    const {list,zone}=mount();
    fireEvent.pointerDown(zone,{pointerType:'mouse',button:0,buttons:1,pointerId:7,clientY:44});
    fireEvent.pointerMove(zone,{pointerType:'mouse',buttons:1,pointerId:7,clientY:320});
    expect(list.scrollTop).toBeGreaterThan(1000);
    expect(screen.getByText('2025년 9월')).toBeInTheDocument();
    // The destination cells are rendered during drag, not an empty estimated spacer.
    expect(list.querySelector('[data-asset-id="asset-93"]')).not.toBeNull();
    fireEvent.pointerUp(zone,{pointerType:'mouse',pointerId:7,clientY:320});
    expect(zone.parentElement).toHaveAttribute('data-state','released');
    act(()=>vi.advanceTimersByTime(1000)); expect(zone.parentElement).toHaveClass('is-fading');
    act(()=>vi.advanceTimersByTime(220)); expect(zone.parentElement).not.toHaveClass('is-visible');
  });
  it('keeps the current tiles until another page is ready when seeking the loaded end', () => {
    const loadMore=vi.fn();
    const {container}=render(<AssetGallery layout="masonry" items={items} totalCount={1000} hasNextPage onLoadNextPage={loadMore} />);
    const zone=document.querySelector('.pc-scrubber-zone')!;
    fireEvent.pointerDown(zone,{pointerType:'mouse',button:0,buttons:1,pointerId:7,clientY:412});
    expect(loadMore).toHaveBeenCalled();
    expect(container.querySelector('[data-asset-id="asset-119"]')).not.toBeNull();
  });
});
