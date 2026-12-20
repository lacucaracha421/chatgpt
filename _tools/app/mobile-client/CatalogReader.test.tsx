import {act,cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {CatalogReader} from './CatalogReader';
import type {CatalogReaderManifest} from './catalogModel';

const mocks=vi.hoisted(()=>({ticket:vi.fn(),decode:vi.fn()}));
vi.mock('./catalogMedia',()=>({catalogImageTicket:mocks.ticket}));
vi.mock('./media',()=>({decodeImage:mocks.decode}));
const manifest:CatalogReaderManifest={provider:'kHentai',providerWorkId:'42',publicationRevision:'p1',manifestExpiresAt:1800000000,
  pages:Array.from({length:40},(_,index)=>({index,url:`https://example.invalid/${index}`,name:`${index}`,width:600,height:900,expiresAt:1800000000}))};
const requested=()=>mocks.ticket.mock.calls.map(([page])=>page.index as number);
const visiblePages=()=>[...document.querySelectorAll<HTMLElement>('.catalog-reader-leaf')].filter(node=>node.style.display!=='none').map(node=>Number(node.querySelector('[data-page]')?.getAttribute('data-page')));
async function open(){
  render(<CatalogReader manifest={manifest} title="만화" onClose={()=>{}} onRefresh={()=>{}} refreshing={false}/>);
  await screen.findByRole('img',{name:'1페이지'});
  return screen.getByRole('slider',{name:'페이지 이동'});
}
beforeEach(()=>{localStorage.clear();
  vi.stubGlobal('innerWidth',800);vi.stubGlobal('innerHeight',1280);
  mocks.ticket.mockReset();mocks.decode.mockReset();
  mocks.ticket.mockImplementation(async page=>({url:`https://app.lakomics.local/media-cache/page-${page.index}`}));
  mocks.decode.mockResolvedValue({naturalWidth:600,naturalHeight:900});
});
afterEach(()=>{cleanup();vi.useRealTimers();vi.unstubAllGlobals();});

it('toggles the shared bookmark without leaving the reader or changing its page',async()=>{
  const toggle=vi.fn(),close=vi.fn();
  const props={manifest,title:'만화',onClose:close,onRefresh:vi.fn(),refreshing:false};
  const view=render(<CatalogReader {...props} bookmark={{desired:false,pending:false,disabled:false,failure:'',toggle}}/>);
  await screen.findByRole('img',{name:'1페이지'});
  fireEvent.click(screen.getByRole('button',{name:'북마크'}));expect(toggle).toHaveBeenCalledOnce();expect(close).not.toHaveBeenCalled();
  view.rerender(<CatalogReader {...props} bookmark={{desired:true,pending:true,disabled:false,failure:'',toggle}}/>);
  expect(screen.getByRole('button',{name:'북마크 해제'}).getAttribute('aria-busy')).toBe('true');
  view.rerender(<CatalogReader {...props} bookmark={{desired:true,pending:false,disabled:false,failure:'연결 실패',toggle}}/>);
  expect(screen.getByRole('alert').textContent).toBe('연결 실패');
  expect(visiblePages()).toEqual([0]);
});

it('jumps to the spread containing the selected page in landscape',async()=>{
  vi.stubGlobal('innerWidth',1280);vi.stubGlobal('innerHeight',800);
  const slider=await open();fireEvent.change(slider,{target:{value:'25'}});
  await waitFor(()=>expect(visiblePages()).toEqual([23,24]));
  expect(screen.getAllByText('24–25 / 40')).toHaveLength(1);
  expect(requested().every(index=>index<=2||(index>=21&&index<=26))).toBe(true);
});


it('blocks opening a reader in privacy mode without page tickets or image sources',()=>{
 localStorage.setItem('lakomics.mobile.privacyMode','1');const close=vi.fn();
 render(<CatalogReader manifest={manifest} title="만화" onClose={close} onRefresh={()=>{}} refreshing={false}/>);
 expect(document.querySelector('img[src]')).toBeNull();expect(mocks.ticket).not.toHaveBeenCalled();
 expect(screen.getByLabelText('비공개 모드')).toBeTruthy();expect(close).toHaveBeenCalledOnce();
});
it('closes the open reader and aborts page work when privacy turns on',async()=>{
 const close=vi.fn();render(<CatalogReader manifest={manifest} title="만화" onClose={close} onRefresh={()=>{}} refreshing={false}/>);
 await screen.findByRole('img',{name:'1페이지'});
 const signal=mocks.ticket.mock.calls[0][1] as AbortSignal;
 act(()=>{localStorage.setItem('lakomics.mobile.privacyMode','1');window.dispatchEvent(new Event('lakomics-privacy-mode'));});
 expect(document.querySelector('img[src]')).toBeNull();expect(screen.queryByRole('dialog')).toBeNull();
 expect(signal.aborted).toBe(true);expect(close).toHaveBeenCalledOnce();
});
it('turns pages with side taps (left = next, right = previous) and shows the bars from the middle',async()=>{
  await open();
  const stage=screen.getByLabelText('만화 페이지');
  vi.spyOn(stage,'getBoundingClientRect').mockReturnValue({left:0,top:0,right:1000,bottom:1280,width:1000,height:1280,x:0,y:0,toJSON:()=>({})});
  const tap=(x:number)=>{fireEvent.pointerDown(stage,{pointerId:7,clientX:x,clientY:600,button:0});fireEvent.pointerUp(stage,{pointerId:7,clientX:x,clientY:600});};
  tap(100);
  await screen.findByRole('img',{name:'2페이지'});
  await waitFor(()=>expect(visiblePages()).toEqual([1]));
  expect(document.querySelector('.catalog-reader')?.classList.contains('chrome-visible')).toBe(false);
  tap(900);
  await waitFor(()=>expect(visiblePages()).toEqual([0]));
  tap(500);
  expect(document.querySelector('.catalog-reader')?.classList.contains('chrome-visible')).toBe(true);
  expect(visiblePages()).toEqual([0]);
});
it('blocks reader pages under only the NSFW filter without tickets or sources',()=>{
  localStorage.setItem('lakomics.mobile.nsfwFilter','1');const close=vi.fn();
  const view=render(<CatalogReader manifest={manifest} title="만화" onClose={close} onRefresh={()=>{}} refreshing={false}/>);
  expect(mocks.ticket).not.toHaveBeenCalled();
  expect(view.container.querySelector('img')).toBeNull();
  expect(view.container.querySelector('[src]')).toBeNull();
  expect(view.container.querySelector('.privacy-mask')).toBeTruthy();
  expect(close).toHaveBeenCalledOnce();
});
it('closes the reader and cancels page work when only the NSFW filter turns on',async()=>{
  const close=vi.fn();render(<CatalogReader manifest={manifest} title="만화" onClose={close} onRefresh={()=>{}} refreshing={false}/>);
  await screen.findByRole('img',{name:'1페이지'});
  const signals=mocks.ticket.mock.calls.map(([,signal])=>signal as AbortSignal);
  const calls=mocks.ticket.mock.calls.length;
  act(()=>{localStorage.setItem('lakomics.mobile.nsfwFilter','1');window.dispatchEvent(new Event('lakomics-privacy-mode'));});
  expect(signals.every(signal=>signal.aborted)).toBe(true);
  expect(document.querySelector('img')).toBeNull();
  expect(mocks.ticket).toHaveBeenCalledTimes(calls);
  expect(close).toHaveBeenCalledOnce();
});
