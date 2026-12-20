import {act,cleanup,fireEvent,render,waitFor} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {CatalogCover,forgetCatalogCovers} from './CatalogCover';
const mocks=vi.hoisted(()=>({ticket:vi.fn()}));
vi.mock('./catalogMedia',()=>({catalogImageTicket:mocks.ticket}));
const item={provider:'kHentai' as const,providerWorkId:'42',thumbnailUrl:'https://ehgt.org/42.jpg'};
type Observer={callback:IntersectionObserverCallback;options:IntersectionObserverInit;target?:Element;targets:Set<Element>;unobserve:ReturnType<typeof vi.fn>;disconnect:ReturnType<typeof vi.fn>};
let observers:Observer[];
let sizing:{callback:ResizeObserverCallback;observe:ReturnType<typeof vi.fn>;unobserve:ReturnType<typeof vi.fn>;disconnect:ReturnType<typeof vi.fn>}[];
function intersect(observer:Observer,yes:boolean){act(()=>observer.callback([{isIntersecting:yes,target:observer.target} as IntersectionObserverEntry],{} as IntersectionObserver));}
function cover(active=true){return <div className="catalog-scroll"><div className="catalog-grid" style={{rowGap:'22px'}}><div className="catalog-card"><CatalogCover item={item} revision="p1" active={active}/></div></div></div>;}
beforeEach(()=>{
  localStorage.clear();observers=[];sizing=[];mocks.ticket.mockReset();
  vi.spyOn(HTMLElement.prototype,'getBoundingClientRect').mockReturnValue({height:300,width:200,top:0,bottom:300,left:0,right:200} as DOMRect);
  vi.stubGlobal('IntersectionObserver',class{
    observer:Observer;
    constructor(callback:IntersectionObserverCallback,options:IntersectionObserverInit){this.observer={callback,options,targets:new Set(),unobserve:vi.fn(),disconnect:vi.fn()};observers.push(this.observer);}
    observe(target:Element){this.observer.target=target;this.observer.targets.add(target);}
    unobserve(target:Element){this.observer.unobserve(target);this.observer.targets.delete(target);}
    disconnect(){this.observer.disconnect();this.observer.targets.clear();}
  });
  vi.stubGlobal('ResizeObserver',class{
    record;
    constructor(callback:ResizeObserverCallback){this.record={callback,observe:vi.fn(),unobserve:vi.fn(),disconnect:vi.fn()};sizing.push(this.record);}
    observe(target:Element){this.record.observe(target);}
    unobserve(target:Element){this.record.unobserve(target);}
    disconnect(){this.record.disconnect();}
  });
});
afterEach(()=>{cleanup();forgetCatalogCovers();vi.restoreAllMocks();vi.unstubAllGlobals();delete (HTMLElement.prototype as unknown as {animate?:unknown}).animate;});
it('preloads within two measured rows but leaves far covers unrequested',()=>{
  mocks.ticket.mockReturnValue(new Promise(()=>{}));render(cover());
  expect(observers[1].options).toMatchObject({rootMargin:'644px 0px',root:document.querySelector('.catalog-scroll')});
  expect(mocks.ticket).not.toHaveBeenCalled();
  intersect(observers[1],true);expect(mocks.ticket).toHaveBeenCalledTimes(1);
  expect(mocks.ticket.mock.calls[0][2]()).toBe(false);
  intersect(observers[0],true);expect(mocks.ticket.mock.calls[0][2]()).toBe(true);
});
it('retains a shown image through scrolling and pause without fading or fetching again',async()=>{
  const animate=vi.fn();vi.stubGlobal('Animation',class{});
  Object.defineProperty(HTMLElement.prototype,'animate',{configurable:true,value:animate});
  mocks.ticket.mockResolvedValue({url:'https://app.lakomics.local/media-cache/test'});
  const view=render(cover());intersect(observers[1],true);
  await waitFor(()=>expect(view.container.querySelector('img')).not.toBeNull());
  const image=view.container.querySelector('img')!;fireEvent.load(image);await act(async()=>{});
  intersect(observers[0],false);intersect(observers[1],false);view.rerender(cover(false));
  expect(view.container.querySelector('img')).toBe(image);expect(image.style.opacity).toBe('');expect(animate).not.toHaveBeenCalled();
  view.rerender(cover());intersect(observers[1],true);expect(mocks.ticket).toHaveBeenCalledTimes(1);
});
it('aborts a pending cover when its screen deactivates',()=>{
  mocks.ticket.mockReturnValue(new Promise(()=>{}));const view=render(cover());intersect(observers[1],true);
  const signal=mocks.ticket.mock.calls[0][1] as AbortSignal;view.rerender(cover(false));expect(signal.aborted).toBe(true);
});
it('masks nearby covers under only the NSFW filter without a ticket or source',()=>{
  localStorage.setItem('lakomics.mobile.nsfwFilter','1');
  const view=render(cover());
  intersect(observers[1],true);
  expect(mocks.ticket).not.toHaveBeenCalled();
  expect(view.container.querySelector('img')).toBeNull();
  expect(view.container.querySelector('[src]')).toBeNull();
  expect(view.container.querySelector('.privacy-mask')).toBeTruthy();
});
it('removes a loaded cover and aborts its work when the NSFW filter turns on',async()=>{
  mocks.ticket.mockResolvedValue({url:'https://app.lakomics.local/media-cache/test'});
  const view=render(cover());intersect(observers[1],true);
  await waitFor(()=>expect(view.container.querySelector('img')).not.toBeNull());
  const signal=mocks.ticket.mock.calls[0][1] as AbortSignal;
  act(()=>{localStorage.setItem('lakomics.mobile.nsfwFilter','1');window.dispatchEvent(new Event('lakomics-privacy-mode'));});
  expect(signal.aborted).toBe(true);
  expect(view.container.querySelector('img')).toBeNull();
  expect(mocks.ticket).toHaveBeenCalledTimes(1);
});
