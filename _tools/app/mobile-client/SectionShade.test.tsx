import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import {useState,type ReactNode} from 'react';
import {afterEach,expect,it,vi} from 'vitest';
import { useSectionShade } from './SectionShade';
import {TopBar} from './TopBar';

afterEach(cleanup);

type Kind='game'|'manga'|'movie';
const OPTIONS=[{value:'game' as const,label:'게임'},{value:'manga' as const,label:'만화'},{value:'movie' as const,label:'영화'}];

function Screen({onPick,onOutside,extra}:{extra?:ReactNode;onPick?(value:Kind):void;onOutside?():void}) {
  const [value,setValue]=useState<Kind>('game');
  const sections=useSectionShade<Kind>({label:'컬렉션 유형',options:OPTIONS,value,extra,onChange:next=>{setValue(next);onPick?.(next);}});
  return <section>
    <TopBar barRef={sections.barRef} title={sections.title('컬렉션')}/>
    {sections.shade}
    <div data-testid="list">{sections.inline}<p>작품</p></div>
    <button type="button" onClick={onOutside}>바깥</button>
  </section>;
}
const list=()=>screen.getByTestId('list');
const topBar=()=>document.querySelector('header.top-bar') as HTMLElement;
const shade=()=>document.querySelector('.section-shade') as HTMLElement|null;
/** jsdom has no layout: a list scrolled past its first row is away, one at the top is not. */
const scrollTo=(top:number)=>{list().scrollTop=top;fireEvent.scroll(list());};
const shadeRadio=(name:string)=>within(shade()!).getByRole('radio',{name,hidden:true});

it('opens the shade from the title and keeps it open for repeated section picks',()=>{
  const onPick=vi.fn();
  render(<Screen onPick={onPick}/>);
  scrollTo(300);
  fireEvent.click(screen.getByRole('button',{name:'컬렉션 · 게임'}));
  expect(shade()!.classList.contains('is-open')).toBe(true);
  expect(shade()!.hasAttribute('aria-hidden')).toBe(false);
  expect(screen.getByRole('button',{name:'컬렉션 · 게임'}).getAttribute('aria-expanded')).toBe('true');
  fireEvent.click(shadeRadio('만화'));
  expect(onPick).toHaveBeenCalledWith('manga');
  expect(shade()!.classList.contains('is-open')).toBe(true);
  expect(screen.getByRole('button',{name:'컬렉션 · 만화'})).toBeTruthy();
  scrollTo(0); // The new section resets the list without a user gesture.
  expect(shade()!.classList.contains('is-open')).toBe(true);
  fireEvent.click(shadeRadio('영화'));
  expect(onPick).toHaveBeenLastCalledWith('movie');
  expect(shade()!.classList.contains('is-open')).toBe(true);
  // Both copies show the same section.
  expect(within(list()).getByRole('radio',{name:'영화'}).getAttribute('aria-checked')).toBe('true');
});

it('follows a pull down the top bar and opens only past half its height',()=>{
  render(<Screen/>);
  scrollTo(300);
  Object.defineProperty(shade()!,'offsetHeight',{configurable:true,value:40});
  const pull=(dy:number,pointerId:number)=>{
    fireEvent.pointerDown(topBar(),{pointerId,isPrimary:true,button:0,clientX:200,clientY:10});
    fireEvent.pointerMove(topBar(),{pointerId,clientX:200,clientY:10+dy});
  };
  // A short pull follows the finger, then springs back.
  pull(15,1);
  expect(shade()!.classList.contains('is-dragging')).toBe(true);
  expect(shade()!.style.transform).toBe('translateY(-25px)');
  fireEvent.pointerUp(topBar(),{pointerId:1,clientX:200,clientY:25});
  expect(shade()!.classList.contains('is-dragging')).toBe(false);
  expect(shade()!.classList.contains('is-open')).toBe(false);
  expect(shade()!.style.transform).toBe('');
  // Past half its height it opens; the finger never drags it below its full height.
  pull(90,2);
  expect(shade()!.style.transform).toBe('translateY(0px)');
  fireEvent.pointerUp(topBar(),{pointerId:2,clientX:200,clientY:100});
  expect(shade()!.classList.contains('is-open')).toBe(true);
});

it('leaves a sideways drag and a pull at the top alone',()=>{
  render(<Screen/>);
  // At the top the bar is in view: nothing to pull.
  fireEvent.pointerDown(topBar(),{pointerId:1,isPrimary:true,button:0,clientX:200,clientY:10});
  fireEvent.pointerMove(topBar(),{pointerId:1,clientX:200,clientY:90});
  fireEvent.pointerUp(topBar(),{pointerId:1,clientX:200,clientY:90});
  expect(shade()).toBeNull();
  scrollTo(300);
  fireEvent.pointerDown(topBar(),{pointerId:2,isPrimary:true,button:0,clientX:200,clientY:10});
  fireEvent.pointerMove(topBar(),{pointerId:2,clientX:290,clientY:20});
  fireEvent.pointerMove(topBar(),{pointerId:2,clientX:290,clientY:90});
  fireEvent.pointerUp(topBar(),{pointerId:2,clientX:290,clientY:90});
  expect(shade()!.classList.contains('is-dragging')).toBe(false);
  expect(shade()!.classList.contains('is-open')).toBe(false);
});

it('allows keyboard title activation after a pull that produces no click',()=>{
  render(<Screen/>);
  scrollTo(300);
  Object.defineProperty(shade()!,'offsetHeight',{configurable:true,value:40});
  fireEvent.pointerDown(topBar(),{pointerId:1,isPrimary:true,button:0,clientX:200,clientY:10});
  fireEvent.pointerMove(topBar(),{pointerId:1,clientX:200,clientY:40});
  fireEvent.pointerUp(topBar(),{pointerId:1,clientX:200,clientY:40});
  const title=screen.getByRole('button',{name:'컬렉션 · 게임'});
  fireEvent.click(title,{detail:0});
  expect(shade()!.classList.contains('is-open')).toBe(false);
  fireEvent.click(title,{detail:0});
  expect(document.activeElement).toBe(shadeRadio('게임'));
  fireEvent.keyDown(document,{key:'Escape'});
  expect(document.activeElement).toBe(title);
});

it('distinguishes a list tap from a touch scroll and counts its momentum',()=>{
  render(<Screen/>);scrollTo(300);
  const open=()=>fireEvent.click(screen.getByRole('button',{name:/컬렉션 · /}));
  open();
  fireEvent.pointerDown(list(),{pointerId:1,clientX:100,clientY:200});
  expect(shade()!.classList.contains('is-open')).toBe(true);
  fireEvent.pointerMove(list(),{pointerId:1,clientX:100,clientY:160});scrollTo(340);
  fireEvent.pointerUp(list(),{pointerId:1,clientX:100,clientY:160});
  expect(shade()!.classList.contains('is-open')).toBe(true);
  scrollTo(364); // Inertial continuation of that gesture.
  expect(shade()!.classList.contains('is-open')).toBe(false);
  open();fireEvent.pointerDown(list(),{pointerId:2,clientX:100,clientY:100});
  fireEvent.pointerUp(list(),{pointerId:2,clientX:100,clientY:100});
  expect(shade()!.classList.contains('is-open')).toBe(false);
  fireEvent.click(list()); // Consume the closing tap before the next test.
});
