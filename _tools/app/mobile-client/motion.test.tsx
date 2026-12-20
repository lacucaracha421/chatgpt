import {useRef,type CSSProperties} from 'react';
import {afterEach,beforeEach,describe,expect,it,vi} from 'vitest';
import {cleanup,render} from '@testing-library/react';
import {act} from 'react';
import { PROGRESS_DELAY_MS, PROGRESS_MIN_MS, useDelayedPresence, useLevelMotion, useTabIndicator } from './motion';
function Level({levelKey,depth}:{levelKey:string|null;depth:number}){const host=useRef<HTMLDivElement>(null);useLevelMotion(host,levelKey,depth);return <div ref={host} data-testid="level"/>;}
let animate:ReturnType<typeof vi.fn>;
function reduced(value:boolean){vi.stubGlobal('matchMedia',(query:string)=>({matches:value&&query.includes('reduce'),media:query,addEventListener(){},removeEventListener(){}}));}
beforeEach(()=>{animate=vi.fn(function(this:HTMLElement){return {cancel(){}};});(HTMLElement.prototype as unknown as {animate:unknown}).animate=animate;reduced(false);});
afterEach(()=>{cleanup();vi.unstubAllGlobals();delete (HTMLElement.prototype as unknown as {animate?:unknown}).animate;});
it('cancels an unfinished level entrance when its tab is hidden, before showing it again',()=>{
  const cancel=vi.fn();
  animate.mockReturnValue({cancel});
  const view=render(<Level levelKey="root" depth={0}/>);
  view.rerender(<Level levelKey="folder" depth={1}/>);
  expect(animate).toHaveBeenCalledTimes(1);
  view.rerender(<Level levelKey={null} depth={1}/>);
  expect(cancel).toHaveBeenCalledTimes(1);
  view.rerender(<Level levelKey="folder" depth={1}/>);
  expect(animate).toHaveBeenCalledTimes(1);
});

function Indicator({index}:{index:number}){const list=useRef<HTMLDivElement>(null),bar=useRef<HTMLSpanElement>(null);useTabIndicator(list,bar,index);return <div ref={list} style={{'--tab-inset':'4px'} as CSSProperties}>{[0,1,2].map(i=><button key={i} role="tab" ref={tab=>{if(tab){Object.defineProperty(tab,'offsetLeft',{configurable:true,value:i*60});Object.defineProperty(tab,'offsetWidth',{configurable:true,value:50});}}}/>)}<span ref={bar} data-testid="bar"/></div>;}
describe('tab underline',()=>{
  it('jumps without a transition under reduced motion',()=>{
    reduced(true);
    const view=render(<Indicator index={0}/>);const bar=view.getByTestId('bar');
    view.rerender(<Indicator index={1}/>);
    expect(bar.style.transform).toBe('translateX(64px) scaleX(42)');
    expect(bar.style.transition).toBe('none');
  });
});

function Presence({active}:{active:boolean}){return <span data-testid="presence">{useDelayedPresence(active)}</span>;}
describe('delayed loading presence',()=>{
  beforeEach(()=>{vi.useFakeTimers();});
  afterEach(()=>{vi.useRealTimers();});
  const state=(view:ReturnType<typeof render>)=>view.getByTestId('presence').textContent;
  it('comes back without blinking when a new load starts during the fade',()=>{
    const view=render(<Presence active/>);
    act(()=>{vi.advanceTimersByTime(PROGRESS_DELAY_MS+PROGRESS_MIN_MS);});
    view.rerender(<Presence active={false}/>);
    expect(state(view)).toBe('leaving');
    view.rerender(<Presence active/>);
    expect(state(view)).toBe('shown');
  });
});
