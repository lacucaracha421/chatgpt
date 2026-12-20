import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useRef, useState } from 'react';
import { AreaSwitch } from './AreaSwitch';
import { useFirstAppearance } from './useFirstAppearance';
import { EASE_STANDARD } from './curves';

let reduce = false;
let change: (() => void) | undefined;
const animate = vi.fn();
const transitionDescriptor = Object.getOwnPropertyDescriptor(document, 'startViewTransition');
beforeEach(() => {
  vi.useFakeTimers(); reduce = false;
  vi.stubGlobal('CSS', {supports: () => false});
  vi.stubGlobal('matchMedia', () => ({get matches() {return reduce;}, addEventListener: (_: string, listener: () => void) => {change = listener;}, removeEventListener: vi.fn()}));
  animate.mockImplementation(() => ({cancel: vi.fn(), onfinish: null}));
  Object.defineProperty(HTMLElement.prototype, 'animate', {configurable: true, value: animate});
});
afterEach(() => {
  cleanup(); delete (HTMLElement.prototype as Partial<HTMLElement>).animate;
  if (transitionDescriptor) Object.defineProperty(document, 'startViewTransition', transitionDescriptor);
  else Reflect.deleteProperty(document, 'startViewTransition');
  vi.useRealTimers(); vi.unstubAllGlobals(); vi.clearAllMocks(); change = undefined;
});
const tick = async (ms = 64) => {
  for (let remaining = ms; remaining > 0; remaining -= 16) await act(async () => { await vi.advanceTimersByTimeAsync(Math.min(16, remaining)); });
};

function mockViewTransitions() {
  const entries: {update: () => void; finish: () => void; skipTransition: ReturnType<typeof vi.fn>}[] = [];
  const start = vi.fn((update: () => void) => {
    let finish!: () => void;
    const finished = new Promise<void>(resolve => {finish = resolve;});
    const skipTransition = vi.fn();
    entries.push({update, finish, skipTransition});
    return {ready: Promise.resolve(), finished, skipTransition};
  });
  Object.defineProperty(document, 'startViewTransition', {configurable: true, value: start});
  return {start, entries};
}

it.each([false, true])('commits the browser snapshot content and shell synchronously (reduced motion: %s)', async reduced => {
  reduce = reduced;
  const {start, entries} = mockViewTransitions();
  function Shell({activeKey}: {activeKey: string}) {
    const [shown, setShown] = useState('home');
    return <div className="library-workspace">
      <aside data-testid="index" data-state={shown === 'assets' ? 'open' : 'closed'}/>
      <header data-testid="header">{shown}</header>
      <AreaSwitch viewTransitions activeKey={activeKey} onShown={setShown} incomingWidthDelta={shown === 'home' ? -208 : 0}
        views={{[activeKey]: activeKey === 'assets' ? <Tiles count={3}/> : <b>old</b>}}/>
    </div>;
  }
  const view = render(<Shell activeKey="home"/>);
  view.rerender(<Shell activeKey="assets"/>);
  await tick(32);
  expect(start).toHaveBeenCalledOnce();
  expect(screen.getByText('old')).toBeVisible();
  expect(screen.getByTestId('index')).toHaveAttribute('data-state', 'closed');
  expect(screen.getByTestId('header')).toHaveTextContent('home');
  expect(screen.getByText('old').closest<HTMLElement>('[data-motion-view]')?.style.position).toBe('');
  act(() => {
    entries[0].update();
    // Assertions inside act catch a deferred React commit before the browser's new snapshot.
    expect(view.container.querySelector('.motion-stage')).toHaveAttribute('data-motion-shown', 'assets');
    expect(screen.getByTestId('index')).toHaveAttribute('data-state', 'open');
    expect(screen.getByTestId('header')).toHaveTextContent('assets');
    expect(screen.getByText('tile 0')).toBeVisible();
    expect(screen.getByText('tile 0').closest<HTMLElement>('[data-motion-view]')?.style.width).toBe('');
  });
  expect(screen.queryByText('old')).toBeNull();
  expect(animate).not.toHaveBeenCalled();
  await act(async () => entries[0].finish());
  expect(document.documentElement).not.toHaveAttribute('data-area-view-transition');
  expect(vi.getTimerCount()).toBe(0);
});

it('keeps instant tablet swaps even when the browser API is available', async () => {
  const {start} = mockViewTransitions();
  const view = render(<AreaSwitch viewTransitions crossFade={false} activeKey="home" views={{home: <b>old</b>}}/>);
  view.rerender(<AreaSwitch viewTransitions crossFade={false} activeKey="assets" views={{assets: <b>new</b>}}/>);
  await tick(); expect(screen.getByText('new')).toBeVisible();
  expect(start).not.toHaveBeenCalled(); expect(animate).not.toHaveBeenCalled();
});

it('keeps the exact old DOM until both opacity fades finish together', async () => {
  const tree = (loading: boolean) => <AreaSwitch activeKey="assets" views={{assets: loading ? <span className="asset-browser__skeleton" style={{visibility: 'visible'}}>waiting</span> : <button>new</button>}} />;
  const view = render(<AreaSwitch activeKey="home" views={{home: <button>old</button>}} />);
  const old = screen.getByText('old');
  view.rerender(tree(true)); await tick();
  expect(old.isConnected).toBe(true); expect(old.closest('[inert]')).not.toBeNull();
  expect(old.closest<HTMLElement>('[data-motion-view]')?.style.visibility).toBe('');
  expect(screen.getByText('waiting').closest<HTMLElement>('[data-motion-view]')?.style.visibility).toBe('hidden');
  expect(screen.getByText('waiting').style.visibility).toBe('visible');
  expect(screen.getByText('waiting').closest<HTMLElement>('[data-motion-view]')?.style.opacity).toBe('0');
  expect(screen.getByText('waiting').closest<HTMLElement>('[data-motion-view]')?.style.display).toBe('');
  expect(old).toBeVisible();
  expect(screen.getByText('waiting')).not.toBeVisible();
  expect(animate).not.toHaveBeenCalled();
  view.rerender(tree(false)); await tick(16);
  expect(old).toBeVisible();
  expect(screen.getByText('new')).not.toBeVisible();
  expect(screen.getByText('new').closest('[inert]')).not.toBeNull();
  await tick(48);
  expect(old).toBeVisible();
  expect(old.closest('[inert][aria-hidden="true"]')).not.toBeNull();
  expect(old.closest<HTMLElement>('[data-motion-view]')?.style.zIndex).toBe('0');
  expect(screen.getByRole('button', {name: 'new'})).toBeVisible();
  expect(screen.getByText('new').closest<HTMLElement>('[data-motion-view]')?.style.opacity).toBe('');
  expect(view.container.querySelectorAll('[data-motion-view]')).toHaveLength(2);
  expect(screen.getByText('new').closest<HTMLElement>('[data-motion-view]')?.style.zIndex).toBe('1');
  expect(animate).toHaveBeenCalledTimes(2);
  expect(animate.mock.contexts[0]).toBe(screen.getByText('new').closest('[data-motion-view]'));
  expect(animate.mock.calls[0]).toEqual([
    [{opacity: 0}, {opacity: 1}],
    {duration: 150, easing: EASE_STANDARD},
  ]);
  expect(animate.mock.contexts[1]).toBe(old.closest('[data-motion-view]'));
  expect(animate.mock.calls[1]).toEqual([
    [{opacity: 1}, {opacity: 0}], {duration: 150, easing: EASE_STANDARD, fill: 'forwards'},
  ]);
  view.rerender(tree(false)); await tick(149);
  expect(old).toBeVisible();
  await tick(1);
  expect(old.isConnected).toBe(false);
  expect(view.container.querySelectorAll('[data-motion-view]')).toHaveLength(1);
  expect(animate).toHaveBeenCalledTimes(2);
});

it('cancels superseded transitions and never shows the abandoned pending view', async () => {
  const view = render(<AreaSwitch activeKey="home" views={{home: <b>old</b>}} />);
  view.rerender(<AreaSwitch activeKey="assets" views={{assets: <b className="asset-browser__skeleton">pending</b>}} />); await tick();
  view.rerender(<AreaSwitch activeKey="notes" views={{notes: <b>notes</b>}} />); await tick();
  expect(screen.queryByText('pending')).toBeNull(); expect(screen.getByText('old')).toBeVisible();
  await tick(180); expect(screen.queryByText('old')).toBeNull();
  expect(screen.getByText('notes')).toBeVisible();
});

function Tiles({count}: {count: number}) {
  const host = useRef<HTMLDivElement>(null); useFirstAppearance(host, count);
  return <div ref={host}>{Array.from({length: count}, (_, i) => <b data-asset-id={i} key={i}>tile {i}</b>)}</div>;
}
it('merges the first tile batch into the area entrance, including a retained revisit', async () => {
  const tree = (activeKey: string, count = 2) => <AreaSwitch activeKey={activeKey} retained={['assets']} views={{assets: <Tiles count={count}/>, home: <b>home</b>}}/>;
  const view = render(tree('home'));
  expect(animate).not.toHaveBeenCalled();
  view.rerender(tree('assets')); expect(animate).not.toHaveBeenCalled();
  await tick();
  const tiles = () => animate.mock.contexts.filter(host => (host as HTMLElement).matches('[data-asset-id]'));
  expect(tiles()).toHaveLength(0);
  view.rerender(tree('assets', 3)); expect(tiles()).toHaveLength(0);
  view.rerender(tree('home', 3)); await tick();
  view.rerender(tree('home', 4)); expect(tiles()).toHaveLength(0);
  view.rerender(tree('assets', 4));
  expect(tiles()).toHaveLength(0);
});
it('keeps the old view visible through incoming layout before replacing it in one frame', async () => {
  const view = render(<AreaSwitch activeKey="home" views={{home: <b>old</b>}} />);
  const tree = (ready: boolean) => <AreaSwitch activeKey="catalog" views={{catalog: <button>catalog</button>}} ready={() => ready}/>;
  view.rerender(tree(false)); await tick(0);
  view.rerender(tree(true));
  expect(animate).not.toHaveBeenCalled();
  await tick(16); expect(animate).not.toHaveBeenCalled();
  expect(screen.getByText('old').closest<HTMLElement>('[data-motion-view]')?.style.visibility).toBe('');
  expect(screen.getByText('catalog').closest<HTMLElement>('[data-motion-view]')?.style.visibility).toBe('hidden');
  await tick(16); expect(animate).not.toHaveBeenCalled();
  await tick(32); expect(animate).toHaveBeenCalledTimes(2);
  expect(screen.getByText('old')).toBeVisible();
  await tick(180);
  expect(screen.queryByText('old')).toBeNull();
  expect(screen.getByRole('button', {name: 'catalog'})).toBeTruthy();
});

it('does not reveal an abandoned tab when a switch interrupts its image preparation', async () => {
  const shown = vi.fn();
  const view = render(<AreaSwitch activeKey="home" onShown={shown} views={{home: <b>old</b>}}/>);
  view.rerender(<AreaSwitch activeKey="assets" onShown={shown} views={{assets: <img src="/slow" alt="abandoned"/>}}/>);
  const incoming = view.container.querySelector<HTMLElement>('[data-motion-view="assets"]')!;
  const image = incoming.querySelector('img')!;
  const rect = () => ({top: 0, bottom: 100, left: 0, right: 100, width: 100, height: 100, x: 0, y: 0, toJSON() {}});
  incoming.getBoundingClientRect = rect; image.getBoundingClientRect = rect;
  let finish!: () => void; image.decode = () => new Promise<void>(resolve => {finish = resolve;});
  await tick();
  expect(shown).not.toHaveBeenCalled();
  view.rerender(<AreaSwitch activeKey="notes" onShown={shown} views={{notes: <b aria-busy="true">pending</b>}}/>);
  expect(screen.getByText('old')).toBeVisible();
  expect(screen.getByText('old').closest<HTMLElement>('[data-motion-view]')?.style.opacity).toBe('');
  expect(screen.queryByAltText('abandoned')).toBeNull();
  // The abandoned destination never changed the painted shell.
  expect(shown).not.toHaveBeenCalled();
  await act(async () => finish()); await tick(300);
  expect(animate).not.toHaveBeenCalled(); expect(screen.getByText('old')).toBeVisible();
});

it('cleans up pending observers, frames and the cap on unmount', async () => {
  const disconnect = vi.spyOn(MutationObserver.prototype, 'disconnect');
  const view = render(<AreaSwitch activeKey="home" views={{home: <b>home</b>}} />);
  view.rerender(<AreaSwitch activeKey="assets" views={{assets: <b>assets</b>}} />);
  view.unmount();
  expect(disconnect).toHaveBeenCalled();
  expect(vi.getTimerCount()).toBe(0);
  await tick(1200);
  expect(animate).not.toHaveBeenCalled();
  disconnect.mockRestore();
});

it('cancels an area entrance when reduced motion turns on or the stage unmounts', async () => {
  const view = render(<AreaSwitch activeKey="home" views={{home: <b>home</b>}}/>);
  view.rerender(<AreaSwitch activeKey="assets" views={{assets: <b>assets</b>}}/>); await tick();
  expect(animate).toHaveBeenCalledTimes(2);
  const entrance = animate.mock.results[0].value;
  reduce = true; act(() => change?.());
  expect(entrance.cancel).toHaveBeenCalledOnce();
  expect(screen.getByText('assets')).toBeVisible();
  expect(screen.queryByText('home')).toBeNull();
  view.unmount();
  expect(entrance.cancel).toHaveBeenCalledTimes(2);
});
