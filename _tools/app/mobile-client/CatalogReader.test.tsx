import {act,cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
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

it('keeps a keyboard-focused header visible through idle and zooms the spread without a pinch',async()=>{
  await open();
  vi.useFakeTimers({shouldAdvanceTime:true});
  const user=userEvent.setup();
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button',{name:'읽기 닫기'}));
  act(()=>{vi.advanceTimersByTime(4000);});
  expect(document.querySelector('.catalog-reader')?.classList.contains('chrome-visible')).toBe(true);
  await user.tab();
  expect(document.activeElement).toBe(screen.getByRole('button',{name:'확대'}));
  await user.keyboard('{Enter}');
  const spread=document.querySelector<HTMLElement>('.catalog-reader-spread')!;
  expect(spread.style.transform).toContain('scale(1.5)');
  await user.tab({shift:true});
  expect(document.activeElement).toBe(screen.getByRole('button',{name:'화면에 맞추기'}));
  await user.keyboard(' ');
  expect(spread.style.transform).toContain('scale(1)');
  expect(visiblePages()).toEqual([0]);
});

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

it('previews 25 / 40 throughout a long drag, then loads only the destination neighborhood and waits for decoding',async()=>{
  let finish!:()=>void;
  mocks.decode.mockImplementation((url:string)=>url.endsWith('-24')?new Promise(resolve=>{finish=()=>resolve({naturalWidth:600,naturalHeight:900});}):Promise.resolve({naturalWidth:600,naturalHeight:900}));
  const slider=await open();expect(requested()).toEqual([0,1,2]);
  fireEvent.pointerDown(slider,{pointerId:1});
  fireEvent.change(slider,{target:{value:'10'}});fireEvent.change(slider,{target:{value:'25'}});
  expect(screen.getByText('25 / 40')).toBeTruthy();expect(slider.getAttribute('aria-valuetext')).toBe('25 / 40페이지');
  vi.useFakeTimers();act(()=>vi.advanceTimersByTime(5000));vi.useRealTimers();
  expect(document.querySelector('.catalog-reader')?.classList.contains('chrome-visible')).toBe(true);
  expect(requested()).toEqual([0,1,2]);expect(visiblePages()).toEqual([0]);
  fireEvent.pointerUp(slider,{pointerId:1});
  await waitFor(()=>expect(finish).toBeTypeOf('function'));
  expect(screen.queryByText('25페이지 준비 중…')).toBeNull();
  expect((await screen.findByRole('status')).textContent).toBe('25페이지 준비 중…');
  // The requested page number shows at once and never flips back to the page still on screen.
  expect(screen.getAllByText('25 / 40')).toHaveLength(1);expect(screen.queryByText('1 / 40')).toBeNull();
  expect(requested()).toEqual([0,1,2,22,23,24,25,26]);expect(visiblePages()).toEqual([0]);
  await act(async()=>finish());
  await waitFor(()=>expect(visiblePages()).toEqual([24]));
  expect(screen.getAllByText('25 / 40')).toHaveLength(1);
  expect(document.querySelectorAll('.catalog-reader-leaf')).toHaveLength(5);
});

it('cancels scrubbing without loading pages and can jump to both endpoints',async()=>{
  const slider=await open();
  fireEvent.pointerDown(slider,{pointerId:1});fireEvent.change(slider,{target:{value:'25'}});fireEvent.pointerCancel(slider,{pointerId:1});
  expect((slider as HTMLInputElement).value).toBe('1');expect(requested()).toEqual([0,1,2]);
  fireEvent.pointerDown(slider,{pointerId:2});fireEvent.change(slider,{target:{value:'40'}});fireEvent.pointerUp(slider,{pointerId:2});
  await waitFor(()=>expect(visiblePages()).toEqual([39]));
  expect(requested()).toEqual([0,1,2,37,38,39]);
  expect((screen.getByRole('button',{name:'다음 페이지'}) as HTMLButtonElement).disabled).toBe(true);
  fireEvent.change(slider,{target:{value:'1'}});
  await waitFor(()=>expect(visiblePages()).toEqual([0]));
  expect((screen.getByRole('button',{name:'이전 페이지'}) as HTMLButtonElement).disabled).toBe(true);
});

it('leaves range arrow keys to the native control and commits keyboard or accessibility changes',async()=>{
  const slider=await open();
  expect(fireEvent.keyDown(slider,{key:'ArrowLeft'})).toBe(true);
  expect(fireEvent.keyDown(slider,{key:'ArrowRight'})).toBe(true);
  expect(requested()).toEqual([0,1,2]);
  fireEvent.change(slider,{target:{value:'25'}});
  await waitFor(()=>expect(visiblePages()).toEqual([24]));
});

it('jumps to the spread containing the selected page in landscape',async()=>{
  vi.stubGlobal('innerWidth',1280);vi.stubGlobal('innerHeight',800);
  const slider=await open();fireEvent.change(slider,{target:{value:'25'}});
  await waitFor(()=>expect(visiblePages()).toEqual([23,24]));
  expect(screen.getAllByText('24–25 / 40')).toHaveLength(1);
  expect(requested().every(index=>index<=2||(index>=21&&index<=26))).toBe(true);
});

it('keeps counting from the requested page when next is tapped again while a page loads',async()=>{
  const pending:Array<()=>void>=[];
  mocks.decode.mockImplementation((url:string)=>/-(1|2|3)$/.test(url)&&!url.endsWith('-1')||url.endsWith('-1')?new Promise(resolve=>{pending.push(()=>resolve({naturalWidth:600,naturalHeight:900}));}):Promise.resolve({naturalWidth:600,naturalHeight:900}));
  await open();
  fireEvent.click(screen.getByRole('button',{name:'다음 페이지'}));
  expect(screen.getAllByText('2 / 40')).toHaveLength(1);
  fireEvent.click(screen.getByRole('button',{name:'다음 페이지'}));
  expect(screen.getAllByText('3 / 40')).toHaveLength(1);
  expect(screen.queryByText('1 / 40')).toBeNull();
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
it('runs the page scrubber right to left like the book',async()=>{
  const slider=await open();
  expect(slider.getAttribute('dir')).toBe('rtl');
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
