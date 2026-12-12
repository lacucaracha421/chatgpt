import {useRef} from 'react';
import {act,cleanup,fireEvent,render,screen} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {usePullToRefresh} from './usePullToRefresh';
afterEach(()=>{cleanup();vi.useRealTimers();});
function Harness({refresh,busy=false,paused=false}:{refresh():void;busy?:boolean;paused?:boolean}){const host=useRef<HTMLDivElement>(null);const indicator=usePullToRefresh(host,refresh,busy,paused);return <div ref={host} data-testid="scroll">{indicator}</div>;}
function pull(element:HTMLElement,x=0,y=140){fireEvent.touchStart(element,{touches:[{clientX:0,clientY:0}]});fireEvent.touchMove(element,{touches:[{clientX:x,clientY:y}]});}
it('refreshes exactly once on release after a downward pull at the top',()=>{
 vi.useFakeTimers();
 const refresh=vi.fn();const view=render(<Harness refresh={refresh}/>);const host=screen.getByTestId('scroll');
 pull(host);expect(screen.getByText('놓으면 새로고침')).toBeTruthy();expect(refresh).not.toHaveBeenCalled();fireEvent.touchEnd(host);expect(refresh).toHaveBeenCalledOnce();
 view.rerender(<Harness refresh={refresh} busy/>);act(()=>vi.advanceTimersByTime(599));expect(screen.queryByText('새로고침 중')).toBeNull();
 act(()=>vi.advanceTimersByTime(1));expect(screen.getByText('새로고침 중')).toBeTruthy();pull(host);fireEvent.touchEnd(host);expect(refresh).toHaveBeenCalledOnce();
 view.rerender(<Harness refresh={refresh}/>);act(()=>vi.advanceTimersByTime(399));expect(screen.getByText('새로고침 중')).toBeTruthy();
 act(()=>vi.advanceTimersByTime(1));expect(screen.queryByText('새로고침 중')).toBeNull();
});
it('never announces a quick pull refresh',()=>{
 vi.useFakeTimers();const refresh=vi.fn();const view=render(<Harness refresh={refresh}/>);const host=screen.getByTestId('scroll');
 pull(host);fireEvent.touchEnd(host);view.rerender(<Harness refresh={refresh} busy/>);
 act(()=>vi.advanceTimersByTime(500));view.rerender(<Harness refresh={refresh}/>);act(()=>vi.advanceTimersByTime(1000));
 expect(screen.queryByText('새로고침 중')).toBeNull();expect(host.querySelector('.pull-refresh__pill')).toBeNull();
});
it('leaves scrolling, horizontal swipes, mouse input, short pulls and cancelled touches alone',()=>{
 const refresh=vi.fn();render(<Harness refresh={refresh}/>);const host=screen.getByTestId('scroll');
 host.scrollTop=20;pull(host);fireEvent.touchEnd(host);host.scrollTop=0;
 const info=host.appendChild(document.createElement('section'));info.scrollTop=45;
 const text=info.appendChild(document.createElement('p'));pull(text);fireEvent.touchEnd(text);
 pull(host,140,20);fireEvent.touchEnd(host);pull(host,0,50);fireEvent.touchEnd(host);
 pull(host);fireEvent.touchCancel(host);fireEvent.touchEnd(host);
 fireEvent.mouseDown(host,{clientY:0});fireEvent.mouseMove(host,{clientY:200});fireEvent.mouseUp(host);
 expect(refresh).not.toHaveBeenCalled();
});
it('does not pull when hidden or when two fingers are used',()=>{
 const refresh=vi.fn();const view=render(<Harness refresh={refresh} paused/>);const host=screen.getByTestId('scroll');pull(host);fireEvent.touchEnd(host);
 view.rerender(<Harness refresh={refresh}/>);fireEvent.touchStart(host,{touches:[{clientX:0,clientY:0},{clientX:20,clientY:0}]});fireEvent.touchMove(host,{touches:[{clientX:0,clientY:200}]});fireEvent.touchEnd(host);
 expect(refresh).not.toHaveBeenCalled();
});
it('floats the indicator without taking space, and does not announce loads it did not start',()=>{
 const refresh=vi.fn();const view=render(<Harness refresh={refresh}/>);const host=screen.getByTestId('scroll');
 const anchor=host.querySelector<HTMLElement>('.pull-refresh')!;
 view.rerender(<Harness refresh={refresh} busy/>);
 // Opening a folder or a background re-read is busy too, but it is not a pull-started refresh.
 expect(screen.queryByText('새로고침 중')).toBeNull();expect(anchor.style.height).toBe('');
 view.rerender(<Harness refresh={refresh}/>);pull(host);
 expect(anchor.style.height).toBe('');expect(anchor.querySelector('.pull-refresh__pill')).not.toBeNull();
});
