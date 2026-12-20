import {act, cleanup, fireEvent, render, screen, waitFor} from '@testing-library/react';
import {afterEach, beforeEach, describe, expect, it, vi} from 'vitest';
import type {Asset} from './types';
import {resetPerfEnabledForTests} from './perfEnabled';
// Radix's dialog focus/escape machinery schedules work outside `fireEvent`, so the
// environment must advertise `act` support for those updates to be flushed.
(globalThis as {IS_REACT_ACT_ENVIRONMENT?: boolean}).IS_REACT_ACT_ENVIRONMENT = true;
const mocks=vi.hoisted(()=>({ticket:vi.fn(),decode:vi.fn(),thumbnail:vi.fn(),info:vi.fn()}));
vi.mock('./media',()=>({mediaTicket:mocks.ticket,decodeImage:mocks.decode,loadThumbnail:mocks.thumbnail,invalidateTicket:vi.fn()}));
vi.mock('./AlbumMembershipEditor',()=>({AlbumMembershipEditor:({open}:{open:boolean})=>open?<div>album-editor-open</div>:null}));
vi.mock('./ClassificationAssignmentEditor',()=>({ClassificationAssignmentEditor:({open}:{open:boolean})=>open?<div>classification-editor-open</div>:null}));
vi.mock('./ViewerInfo',()=>({ViewerInfo:(props:{asset:Asset;mediaError:string;onClose():void})=>{mocks.info(props);return <div>viewer-info-open<button aria-label="정보 닫기" onClick={props.onClose}/></div>;}}));
import {Viewer} from './Viewer';
async function showOriginal(id:string) {
  let image!:HTMLImageElement;
  await waitFor(() => { image = document.querySelector<HTMLImageElement>(`.viewer-surface img[src$="original-${id}"]`)!; expect(image).toBeTruthy(); });
  await act(async () => {fireEvent.load(image); await Promise.resolve();});
}
const items:Asset[]=[{id:'a',kind:'image',preview:'https://test.invalid/thumb-a',creator_name:'A'},{id:'b',kind:'image',preview:'https://test.invalid/thumb-b',creator_name:'B'}];
it.each([['분류','classification-editor-open'],['앨범','album-editor-open']])('consumes Android Back in the %s picker before closing the viewer',(label,marker)=>{
  const backRef={current:null as (()=>boolean)|null};
  const onClose=vi.fn();
  render(<Viewer items={items} index={0} onIndex={()=>{}} onClose={onClose} backRef={backRef}/>);
  fireEvent.click(screen.getByRole('button',{name:label}));
  expect(screen.getByText(marker)).toBeTruthy();
  act(()=>{expect(backRef.current?.()).toBe(true);});
  expect(screen.queryByText(marker)).toBeNull();
  expect(onClose).not.toHaveBeenCalled();
  expect(backRef.current?.()).toBe(false);
});
afterEach(()=>{cleanup();delete window.LakomicsNative;vi.restoreAllMocks();});
beforeEach(resetPerfEnabledForTests);
// jsdom has no media playback; the viewer's own calls (resume, release) are observed instead.
beforeEach(()=>{localStorage.clear();Object.defineProperty(window,'innerWidth',{configurable:true,value:800});Object.defineProperty(window,'innerHeight',{configurable:true,value:1280});vi.spyOn(HTMLMediaElement.prototype,'play').mockResolvedValue(undefined);vi.spyOn(HTMLMediaElement.prototype,'load').mockImplementation(()=>{});vi.spyOn(HTMLMediaElement.prototype,'pause').mockImplementation(()=>{});mocks.ticket.mockReset();mocks.decode.mockReset();mocks.thumbnail.mockReset();mocks.info.mockReset();mocks.ticket.mockImplementation((asset:Asset)=>Promise.resolve({url:`https://test.invalid/original-${asset.id}`}));mocks.thumbnail.mockImplementation(async(asset:Asset)=>({...asset,preview:`https://test.invalid/thumb-loaded-${asset.id}`}));});
describe('progressive viewer',()=>{
  it('keeps one native media operation across a page append and a swipe onto a prefetch',async()=>{
    const real=await vi.importActual<typeof import('./media')>('./media');real.clearMediaCache();
    mocks.ticket.mockImplementation(real.mediaTicket);mocks.decode.mockResolvedValue(undefined);
    const requests:{id:string;assetId:string}[]=[],cancel=vi.fn();let finish!:()=>void;
    window.LakomicsNative={cancel,request:(id,op,payload)=>{
      if(op!=='media')return;
      const {assetId}=JSON.parse(payload);requests.push({id,assetId});
      const reply=()=>window.dispatchEvent(new CustomEvent('lakomics-native',{detail:{id,ok:true,data:{url:`https://test.invalid/original-${assetId}`,expires_in:240}}}));
      if(assetId==='b')finish=reply;else reply();
    }};
    const props={onIndex:()=>{},onClose:()=>{}};
    const view=render(<Viewer {...props} items={items} index={0}/>);
    try{
      await waitFor(()=>expect(requests.filter(r=>r.assetId==='b')).toHaveLength(1));
      const operation=requests.find(r=>r.assetId==='b')!.id;
      const appended=[...items,{id:'c',kind:'image'},{id:'d',kind:'image'}];
      view.rerender(<Viewer {...props} items={appended} index={0}/>);
      expect(cancel).not.toHaveBeenCalledWith(operation);
      view.rerender(<Viewer {...props} items={appended} index={1}/>);
      expect(cancel).not.toHaveBeenCalledWith(operation);
      expect(requests.filter(r=>r.assetId==='b')).toHaveLength(1);
      await act(async()=>{finish();});
      await showOriginal('b');
      await waitFor(()=>expect(screen.getByRole('img').getAttribute('src')).toContain('original-b'));
      expect(requests.filter(r=>r.assetId==='b')).toHaveLength(1);
      expect(cancel).not.toHaveBeenCalledWith(operation);
    }finally{view.unmount();real.clearMediaCache();}
  });
  it('cancels the native original request when leaving the viewer',async()=>{
    mocks.ticket.mockImplementation(()=>new Promise(()=>{}));
    const {unmount}=render(<Viewer items={[items[0]]} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
    await waitFor(()=>expect(mocks.ticket).toHaveBeenCalledOnce());
    const signal=mocks.ticket.mock.calls[0][2] as AbortSignal;expect(signal.aborted).toBe(false);
    unmount();expect(signal.aborted).toBe(true);
  });
  it('autoplays and loops videos by default',async()=>{
    render(<Viewer items={[{id:'v',kind:'video'}]} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
    await waitFor(()=>expect(document.querySelector('video')?.getAttribute('src')??'').toContain('original-v'));
    const player=document.querySelector('video')!;expect(player.autoplay).toBe(true);expect(player.loop).toBe(true);expect(player.preload).toBe('auto');
  });
  it('renews a failed video and restores its playback position',async()=>{
    render(<Viewer items={[{id:'v',kind:'video'}]} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
    await waitFor(()=>expect(document.querySelector('video')?.getAttribute('src')).toContain('original-v'));
    // The first failure renews the stream once without a message.
    const failed=document.querySelector('video')!;failed.currentTime=25;fireEvent.error(failed);
    await waitFor(()=>expect(mocks.ticket).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole('button',{name:'다시 시도'})).toBeNull();
    const renewed=document.querySelector('video')!;expect(renewed).not.toBe(failed);
    await waitFor(()=>expect(renewed.getAttribute('src')).toContain('original-v'));
    fireEvent.loadedMetadata(renewed);expect(renewed.currentTime).toBe(25);
    // A second failure is shown, and 다시 시도 renews again at the same position.
    renewed.currentTime=30;fireEvent.error(renewed);
    fireEvent.click(await screen.findByRole('button',{name:'다시 시도'}));
    await waitFor(()=>expect(mocks.ticket).toHaveBeenCalledTimes(3));
    const next=document.querySelector('video')!;expect(next).not.toBe(renewed);fireEvent.loadedMetadata(next);expect(next.currentTime).toBe(30);
  });
  it('retains the thumbnail until original decoding completes',async()=>{
    let finish!:()=>void; mocks.decode.mockImplementation(()=>new Promise<void>(resolve=>{finish=resolve;}));
    render(<Viewer items={[items[0]]} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
    expect(screen.getByRole('img').getAttribute('src')).toBe(items[0].preview);
    await waitFor(()=>expect(mocks.decode).toHaveBeenCalledOnce());
    expect(screen.getByRole('img').getAttribute('src')).toBe(items[0].preview);
    await act(async () => finish()); await showOriginal('a'); await waitFor(()=>expect(screen.getByRole('img').getAttribute('src')).toContain('original-a'));
  });
  it('does not replace B with a late original for A',async()=>{
    let finishA!:()=>void; mocks.decode.mockImplementation((url:string)=>url.endsWith('a')?new Promise<void>(resolve=>{finishA=resolve;}):Promise.resolve());
    const {rerender}=render(<Viewer items={items} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
    await waitFor(()=>expect(mocks.decode).toHaveBeenCalled());
    rerender(<Viewer items={items} index={1} onIndex={()=>{}} onClose={()=>{}}/>);
    await showOriginal('b');
    await waitFor(()=>expect(screen.getByRole('img').getAttribute('src')).toContain('original-b'));
    finishA(); expect(screen.getByRole('img').getAttribute('src')).toContain('original-b');
  });
  it('swipes across shared video content while keeping timeline gestures inside the player',async()=>{
    const change=vi.fn();render(<Viewer items={[{id:'v',kind:'video'},items[1]]} index={0} onIndex={change} onClose={()=>{}}/>);
    await waitFor(()=>expect(document.querySelector('video')?.getAttribute('src')).toContain('original-v'));
    const surface=document.querySelector('.viewer-surface')!;
    fireEvent.pointerDown(surface,{pointerId:1,button:0,clientX:600,clientY:300});fireEvent.pointerUp(surface,{pointerId:1,clientX:200,clientY:300});expect(change).toHaveBeenCalledWith(1);
    change.mockClear();
    const timeline=screen.getByRole('slider',{name:'재생 위치'});
    fireEvent.pointerDown(timeline,{pointerId:2,button:0,clientX:600,clientY:570});
    fireEvent.pointerMove(timeline,{pointerId:2,clientX:200,clientY:570});
    fireEvent.pointerUp(timeline,{pointerId:2,clientX:200,clientY:570});
    expect(change).not.toHaveBeenCalled();
  });
  it('requests the next asset page when approaching the loaded end',()=>{
    const more=vi.fn();render(<Viewer items={items} index={1} onIndex={()=>{}} onClose={()=>{}} onNearEnd={more}/>);expect(more).toHaveBeenCalledOnce();
  });
  it('resets a stale Classification picker when the Asset changes',async()=>{
    const {rerender}=render(<Viewer items={items} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
    fireEvent.click(screen.getByRole('button',{name:'분류'}));
    expect(screen.getByText('classification-editor-open')).toBeTruthy();
    rerender(<Viewer items={items} index={1} onIndex={()=>{}} onClose={()=>{}}/>);
    await waitFor(()=>expect(screen.queryByText('classification-editor-open')).toBeNull());
  });
  describe('video taps',()=>{
    const videoItems:Asset[]=[items[0],{id:'v',kind:'video'}];
    const viewer=()=>document.querySelector<HTMLElement>('.viewer')!;
    beforeEach(()=>{vi.useFakeTimers();});
    afterEach(()=>{vi.useRealTimers();});
    it('does not autoplay a video reached inside the viewer and keeps the strip up',()=>{
      const view=render(<Viewer items={videoItems} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
      view.rerender(<Viewer items={videoItems} index={1} onIndex={()=>{}} onClose={()=>{}}/>);
      expect(document.querySelector('video')!.autoplay).toBe(false);
      expect(viewer().dataset.filmstripVisible).toBe('true');
      expect(screen.getByRole('navigation',{name:'주변 자산'})).toBeTruthy();
      // Returning to a video the viewer was opened on no longer autoplays it either.
      cleanup();
      const back=render(<Viewer items={videoItems} index={1} onIndex={()=>{}} onClose={()=>{}}/>);
      expect(document.querySelector('video')!.autoplay).toBe(true);
      back.rerender(<Viewer items={videoItems} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
      back.rerender(<Viewer items={videoItems} index={1} onIndex={()=>{}} onClose={()=>{}}/>);
      expect(document.querySelector('video')!.autoplay).toBe(false);
    });
  });
  it('takes Android Back for the information panel before the viewer',async()=>{
    // `App` owns the only `lakomics-back` listener and calls this ref before closing the
    // viewer, mirroring `albumsBack`. The ref must consume Back exactly while the panel
    // is open, so the viewer's own dismissal stays reachable.
    const backRef:{current: (()=>boolean)|null} = {current:null};
    const close=vi.fn();
    render(<Viewer items={items} index={0} onIndex={()=>{}} onClose={close} backRef={backRef}/>);
    expect(backRef.current).toBeTypeOf('function');
    // Nothing to consume while no panel is open, so the viewer's Back still runs.
    let consumed = true;
    act(() => {consumed = backRef.current!();});
    expect(consumed).toBe(false);
    fireEvent.click(screen.getByRole('button',{name:'미디어 정보'}));
    expect(screen.getByText('viewer-info-open')).toBeTruthy();
    act(() => {consumed = backRef.current!();});
    expect(consumed).toBe(true);
    expect(screen.queryByText('viewer-info-open')).toBeNull();
    expect(close).not.toHaveBeenCalled();
    // The panel is gone, so the next Back belongs to the viewer again.
    act(() => {consumed = backRef.current!();});
    expect(consumed).toBe(false);
  });
});

describe('tablet immersive viewer chrome',()=>{
  it('zooms with toolbar taps, pans without switching assets, then lets a swipe advance once fitted',async()=>{
    const onIndex=vi.fn();
    render(<Viewer items={items} index={0} onIndex={onIndex} onClose={()=>{}}/>);
    await showOriginal('a');
    const surface=document.querySelector<HTMLElement>('.viewer-surface')!;
    const drag=()=>{
      fireEvent.pointerDown(surface,{pointerId:1,button:0,clientX:420,clientY:300});
      fireEvent.pointerMove(surface,{pointerId:1,clientX:180,clientY:300});
      fireEvent.pointerUp(surface,{pointerId:1,clientX:180,clientY:300});
    };
    const zoom=screen.getByRole('button',{name:'확대'});
    fireEvent.click(zoom);fireEvent.click(zoom);
    fireEvent.click(screen.getByRole('button',{name:'축소'}));
    drag();
    expect(onIndex).not.toHaveBeenCalled();
    expect(surface.querySelector('img')!.style.transform).toContain('scale(1.5)');
    fireEvent.click(screen.getByRole('button',{name:'화면에 맞추기'}));
    drag();
    expect(onIndex).toHaveBeenCalledWith(1);
  });

});
describe('viewer Library Trash action',()=>{
  it('offers 휴지통으로 without confirmation and renders the host snackbar inside the viewer',async()=>{
    const trash=vi.fn();
    render(<Viewer items={items} index={1} onIndex={()=>{}} onClose={()=>{}} onTrash={trash} trashNotice={<div role="status">휴지통으로 이동함</div>}/>);
    fireEvent.click(screen.getByRole('button',{name:'휴지통으로'}));
    expect(trash).toHaveBeenCalledWith(items[1]);
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(screen.getByText('휴지통으로 이동함')).toBeTruthy();
  });
  it('has no trash action without the capability or for a pending capture',()=>{
    const {rerender}=render(<Viewer items={items} index={0} onIndex={()=>{}} onClose={()=>{}}/>);
    expect(screen.queryByRole('button',{name:'휴지통으로'})).toBeNull();
    rerender(<Viewer items={[{id:'p',kind:'image',pending:true}]} index={0} onIndex={()=>{}} onClose={()=>{}} onTrash={()=>{}}/>);
    expect(screen.queryByRole('button',{name:'휴지통으로'})).toBeNull();
  });
});

it('closes the open asset viewer without keeping any image source in privacy mode',async()=>{
 mocks.ticket.mockImplementation(()=>new Promise(()=>{}));
 const close=vi.fn();render(<Viewer items={items} index={0} onIndex={()=>{}} onClose={close}/>);
 await waitFor(()=>expect(mocks.ticket).toHaveBeenCalled());
 const signals=mocks.ticket.mock.calls.map(call=>call[2]).filter(Boolean) as AbortSignal[];
 act(()=>{localStorage.setItem('lakomics.mobile.privacyMode','1');window.dispatchEvent(new Event('lakomics-privacy-mode'));});
 expect(document.querySelector('img[src]')).toBeNull();expect(screen.queryByRole('dialog')).toBeNull();expect(close).toHaveBeenCalledOnce();
 expect(signals.every(signal=>signal.aborted)).toBe(true);
});
it('does not request media when opened while privacy is enabled',()=>{
 localStorage.setItem('lakomics.mobile.privacyMode','1');const close=vi.fn();
 render(<Viewer items={items} index={0} onIndex={()=>{}} onClose={close}/>);
 expect(mocks.ticket).not.toHaveBeenCalled();expect(document.querySelector('img[src]')).toBeNull();expect(close).toHaveBeenCalledOnce();
});

it('keeps the actual painted slot until the next original loads and decodes',async()=>{
  const props={items,onIndex:()=>{},onClose:()=>{}};
  const view=render(<Viewer {...props} index={0}/>);
  await showOriginal('a');
  const old=screen.getByRole('img');
  view.rerender(<Viewer {...props} index={1}/>);
  await waitFor(()=>expect(document.querySelector('.viewer-surface img[src$="original-b"]')).toBeTruthy());
  expect(screen.getByRole('img')).toBe(old);
  const next=document.querySelector<HTMLImageElement>('.viewer-surface img[src$="original-b"]')!;
  let finish!:()=>void;
  Object.defineProperty(next,'decode',{value:()=>new Promise<void>(resolve=>{finish=resolve;})});
  fireEvent.load(next);
  expect(screen.getByRole('img')).toBe(old);
  await act(async()=>finish());
  expect(screen.getByRole('img')).toBe(next);
});

it('NSFW opens a masked viewer, requests no original and keeps unsafe filmstrip cells masked',()=>{
 localStorage.setItem('lakomics.mobile.nsfwFilter','1');
 const close=vi.fn(),onIndex=vi.fn();
 const {container}=render(<Viewer items={[{id:'e',kind:'image',contentRating:'e',preview:'blob:unsafe'},{id:'u',kind:'image',preview:'blob:unknown'}]} index={0} onIndex={onIndex} onClose={close}/>);
 expect(screen.getByRole('dialog')).toBeTruthy();expect(container.querySelector('img[src]')).toBeNull();
 expect(mocks.ticket).not.toHaveBeenCalled();expect(mocks.decode).not.toHaveBeenCalled();expect(mocks.thumbnail).not.toHaveBeenCalled();
 expect(close).not.toHaveBeenCalled();fireEvent.click(screen.getByRole('button',{name:'다음 자산'}));expect(onIndex).toHaveBeenCalledWith(1);
});
it('NSFW does not preload the unsafe neighbour from a safe viewer',async()=>{
 localStorage.setItem('lakomics.mobile.nsfwFilter','1');
 const items:Asset[]=[{id:'g',kind:'image',contentRating:'g',preview:'blob:safe'},{id:'e',kind:'image',contentRating:'e',preview:'blob:unsafe'}];
 render(<Viewer items={items} index={0} onIndex={vi.fn()} onClose={vi.fn()}/>);
 await waitFor(()=>expect(mocks.ticket).toHaveBeenCalled());
 expect(mocks.ticket.mock.calls.every(call=>call[0].id==='g')).toBe(true);
 expect(document.querySelector('img[src="blob:unsafe"]')).toBeNull();
});
