import {cleanup,fireEvent,render,screen} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {Gallery} from './Gallery';
const measured=vi.hoisted(()=>({sizes:[] as number[],overscan:0}));
vi.mock('@tanstack/react-virtual',()=>({useVirtualizer:({count,estimateSize,overscan}:{count:number;estimateSize(i:number):number;overscan:number})=>{
 measured.overscan=overscan;
 measured.sizes=Array.from({length:count},(_,i)=>estimateSize(i));
 return {measure(){},getTotalSize:()=>measured.sizes.reduce((a,b)=>a+b,0),getVirtualItems:()=>measured.sizes.map((_size,index)=>({key:index,index,start:measured.sizes.slice(0,index).reduce((a,b)=>a+b,0)}))};
}}));
afterEach(()=>{cleanup();vi.useRealTimers();vi.unstubAllGlobals();vi.restoreAllMocks();});
it('keeps a bounded row cushion and paints a placeholder before a thumbnail resolves',()=>{
 vi.stubGlobal('ResizeObserver',class{observe(){}disconnect(){}});
 render(<Gallery items={[{id:'waiting',kind:'image'}]} density={1} identity="waiting" restoreScroll={0} onScroll={()=>{}} onOpen={()=>{}} onReady={()=>{}} onNearEnd={()=>{}} paused/>);
 expect(screen.getByRole('button').querySelector('.missing-media')).toBeTruthy();
 expect(measured.overscan).toBe(8);
});
it('enters selection on long press, suppresses the follow-up click, and toggles on selection taps',()=>{
 vi.stubGlobal('ResizeObserver',class{observe(){}disconnect(){}});
 vi.useFakeTimers();
 const onSelect=vi.fn(),onToggle=vi.fn(),onOpen=vi.fn();
 const asset={id:'selectable',kind:'image',preview:'data:image/png;base64,AA',width:600,height:600};
 const view=render(<Gallery items={[asset]} density={1} identity="selection" restoreScroll={0} onScroll={()=>{}} onOpen={onOpen} onReady={()=>{}} onNearEnd={()=>{}} paused={false} selectedIds={new Set()} onSelectAsset={onSelect} onToggleSelection={onToggle}/>);
 const tile=screen.getByRole('button');
 fireEvent.pointerDown(tile,{pointerType:'touch',clientX:10,clientY:10});
 vi.advanceTimersByTime(449);
 expect(onSelect).not.toHaveBeenCalled();
 vi.advanceTimersByTime(1);
 expect(onSelect).toHaveBeenCalledWith('selectable');
 fireEvent.pointerUp(tile);
 fireEvent.click(tile);
 expect(onToggle).not.toHaveBeenCalled();
 expect(onOpen).not.toHaveBeenCalled();

 view.rerender(<Gallery items={[asset]} density={1} identity="selection" restoreScroll={0} onScroll={()=>{}} onOpen={onOpen} onReady={()=>{}} onNearEnd={()=>{}} paused={false} selectedIds={new Set(['selectable'])} onSelectAsset={onSelect} onToggleSelection={onToggle}/>);
 expect(tile.getAttribute('aria-selected')).toBe('true');
 expect(tile.querySelector('.ui-selection-check')).toBeTruthy();
 fireEvent.click(tile);
 expect(onToggle).toHaveBeenCalledWith('selectable');
 expect(onOpen).not.toHaveBeenCalled();
});

it('cancels a long press after movement or gallery scroll',()=>{
 vi.stubGlobal('ResizeObserver',class{observe(){}disconnect(){}});
 vi.useFakeTimers();
 const onSelect=vi.fn();
 const asset={id:'cancelled',kind:'image',preview:'data:image/png;base64,AA',width:600,height:600};
 const view=render(<Gallery items={[asset]} density={1} identity="cancel" restoreScroll={0} onScroll={()=>{}} onOpen={()=>{}} onReady={()=>{}} onNearEnd={()=>{}} paused={false} selectedIds={new Set()} onSelectAsset={onSelect} onToggleSelection={()=>{}}/>);
 const tile=screen.getByRole('button');
 fireEvent.pointerDown(tile,{pointerType:'touch',clientX:10,clientY:10});
 fireEvent.pointerMove(tile,{clientX:21,clientY:10});
 vi.advanceTimersByTime(500);
 expect(onSelect).not.toHaveBeenCalled();
 fireEvent.pointerDown(tile,{pointerType:'touch',clientX:10,clientY:10});
 fireEvent.scroll(screen.getByLabelText('자산 목록'));
 vi.advanceTimersByTime(500);
 expect(onSelect).not.toHaveBeenCalled();
 view.unmount();
});
