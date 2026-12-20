import { act, cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { AreaSwitch, VIEW_HERO_ATTRIBUTE } from './AreaSwitch';
import { collectionHero } from '../../collections/collectionHero';

let reduce = false;
const descriptor = Object.getOwnPropertyDescriptor(document, 'startViewTransition');
type Entry = {update: () => void; finish: () => void};
let entries: Entry[];
const onScreenBox = {left: 100, top: 100, right: 220, bottom: 260, width: 120, height: 160, x: 100, y: 100, toJSON: () => ({})} as DOMRect;
let shelfBox = onScreenBox;
beforeEach(() => {
  vi.useFakeTimers(); reduce = false; shelfBox = onScreenBox; entries = [];
  vi.stubGlobal('matchMedia', () => ({get matches() { return reduce; }, addEventListener() {}, removeEventListener() {}}));
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function(this: HTMLElement) {
    return this.classList.contains('collection-light-case') ? shelfBox : onScreenBox;
  });
  Object.defineProperty(document, 'startViewTransition', {configurable: true, value: (update: () => void) => {
    let finish!: () => void; const finished = new Promise<void>(resolve => { finish = resolve; });
    entries.push({update, finish});
    return {ready: Promise.resolve(), finished, updateCallbackDone: Promise.resolve(), skipTransition: vi.fn()};
  }});
});
afterEach(() => {
  cleanup(); vi.restoreAllMocks(); vi.useRealTimers(); vi.unstubAllGlobals();
  if (descriptor) Object.defineProperty(document, 'startViewTransition', descriptor); else Reflect.deleteProperty(document, 'startViewTransition');
  document.documentElement.removeAttribute('data-area-view-transition');
});
const tick = async (ms = 64) => { for (let left = ms; left > 0; left -= 16) await act(async () => { await vi.advanceTimersByTimeAsync(16); }); };

// The shelf (a lifted case among others) and the work screen (the stage case) of collection "w1".
const shelf = <div className="collection-list">
  <button className="collection-card" data-collection-id="w0" aria-selected="false"><span className="collection-card__light"><span className="collection-light-case" data-testid="other-case"><span className="cs-box"><span className="cs-front"/></span></span></span></button>
  <button className="collection-card" data-collection-id="w1" aria-selected="true"><span className="collection-card__light"><span className="collection-light-case" data-testid="shelf-case"><span className="cs-box"><span className="cs-front" data-testid="shelf-front"/><span className="cs-spine"/><span className="cs-top"/></span></span></span></button>
</div>;
const work = <div className="work-stage"><div className="work-case-slot"><div className="collection-case-object" data-testid="stage-case"><div className="kase"><span className="k-floor"/><span className="k-hinge"><span className="k-spine"/><span className="k-lid"><span className="k-front" data-testid="stage-front"/><span className="k-inner"/></span></span></div></div></div></div>;
const views = (key: string) => ({[key]: key === 'collections' ? shelf : key === 'collection-work' ? work : <b>notes</b>});
const tree = (key: string, hero = true) => <AreaSwitch viewTransitions activeKey={key} views={views(key)}
  hero={hero ? (area, host) => collectionHero(area, host, 'w1') : undefined}/>;
const named = () => Array.from(document.querySelectorAll(`[${VIEW_HERO_ATTRIBUTE}]`)).map(element => element.getAttribute('data-testid'));

it('has no morph under reduced motion', async () => {
  reduce = true;
  const view = render(tree('collections'));
  view.rerender(tree('collection-work'));
  await tick();
  expect(entries).toHaveLength(1);
  expect(named()).toEqual([]);
  expect(document.documentElement.getAttribute('data-area-view-transition')).toBe('');
  act(() => entries[0].update());
  expect(named()).toEqual([]);
  await act(async () => entries[0].finish());
});
