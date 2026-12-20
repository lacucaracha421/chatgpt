import { act, cleanup, render, screen } from '@testing-library/react';
import {afterEach, describe, expect, it, vi} from 'vitest';
import {useMotionSurface} from '../src/shared/ui/useMotionSurface';
import { motionDefaults } from '../src/shared/motion/curves';
import {Fold} from './Fold';
import { flyOff } from './CharacterReview';

afterEach(() => {
  cleanup();
  document.querySelectorAll('[data-motion-ghost], [data-review-ghost]').forEach(node => node.remove());
  vi.useRealTimers(); vi.restoreAllMocks(); vi.unstubAllGlobals();
});

function reducedMotion(reduced: boolean) {
  vi.stubGlobal('matchMedia', vi.fn(() => ({matches: reduced, addEventListener: vi.fn(), removeEventListener: vi.fn()})));
}

/** The App pattern: a conditional full-screen layer whose motion hook lives in the parent. */
function Layered({open, onPage}: {open: boolean; onPage?: () => void}) {
  const layer = useMotionSurface('layer');
  return <div>
    <button onClick={onPage}>page</button>
    {open && <div className="settings-layer" ref={layer}><button>inside</button><iframe className="embedded-frame" title="game" src="about:blank"/></div>}
  </div>;
}

describe('full-screen layers', () => {
  it('turns back from the leaving copy when reopened mid-exit', () => {
    reducedMotion(false); vi.useFakeTimers();
    const view = render(<Layered open/>);
    act(() => vi.advanceTimersToNextFrame());
    vi.spyOn(document.querySelector<HTMLElement>('.settings-layer')!, 'getBoundingClientRect').mockReturnValue({width: 800} as DOMRect);
    view.rerender(<Layered open={false}/>);
    act(() => vi.advanceTimersToNextFrame());
    const ghost = document.querySelector('.settings-layer[data-motion-ghost]')!;
    view.rerender(<Layered open/>);
    expect(ghost.isConnected).toBe(false);
    const layer = document.querySelector<HTMLElement>('.settings-layer')!;
    // It continues from the copy's painted position instead of restarting from the edge.
    expect(layer.hasAttribute('data-motion-entering')).toBe(false);
    expect(screen.getByRole('button', {name: 'inside'})).toBeTruthy();
  });

});

describe('fold contents', () => {
  it.each([false, true])('stay mounted and out of reach while folding, then leave (reduced=%s)', reduced => {
    reducedMotion(reduced); vi.useFakeTimers();
    const view = render(<Fold open={false}><button>row</button></Fold>);
    expect(document.querySelector('.tablet-fold')).toBeNull();
    view.rerender(<Fold open><button>row</button></Fold>);
    const fold = document.querySelector<HTMLElement>('.tablet-fold')!;
    expect(fold.hasAttribute('data-entering')).toBe(true);
    act(() => vi.advanceTimersToNextFrame());
    expect(fold.hasAttribute('data-entering')).toBe(false);
    expect(fold.dataset.open).toBe('true');
    view.rerender(<Fold open={false}><button>row</button></Fold>);
    expect(fold.isConnected).toBe(true);
    expect(fold.dataset.open).toBe('false');
    expect(fold.hasAttribute('inert')).toBe(true);
    expect(screen.queryByRole('button', {name: 'row'})).toBeNull();
    const exit = reduced ? motionDefaults.micro : motionDefaults.medium * .7;
    act(() => vi.advanceTimersByTime(exit - 1));
    expect(fold.isConnected).toBe(true);
    act(() => vi.advanceTimersByTime(1));
    expect(fold.isConnected).toBe(false);
  });

});

describe('swipe review card', () => {
  type Recorded = {element: Element; frames: Keyframe[]; options: KeyframeAnimationOptions; listeners: Map<string, () => void>};
  function recordAnimations() {
    const calls: Recorded[] = [];
    vi.spyOn(HTMLElement.prototype, 'animate').mockImplementation(function (this: HTMLElement, frames, options) {
      const listeners = new Map<string, () => void>();
      calls.push({element: this, frames: frames as Keyframe[], options: options as KeyframeAnimationOptions, listeners});
      return {addEventListener: (type: string, listener: () => void) => listeners.set(type, listener), cancel: vi.fn()} as unknown as Animation;
    });
    return calls;
  }
  function card() {
    const body = document.createElement('div');
    body.className = 'review-body';
    body.innerHTML = '<div class="review-card" aria-label="검토 후보" style="transform: translate(120px, 0px) rotate(3deg)"><img alt="후보" src="x"/><span role="status">맞음</span></div>';
    document.body.append(body);
    return body.firstElementChild as HTMLElement;
  }
  if (typeof HTMLElement.prototype.animate !== 'function') HTMLElement.prototype.animate = (() => undefined) as unknown as HTMLElement['animate'];

  it.each([['accepted', 1], ['rejected', -1]] as const)('flies a %s card off to its side from where it was thrown, as an inert copy', (action, side) => {
    reducedMotion(false);
    const calls = recordAnimations();
    const element = card();
    flyOff(element, action);
    const ghost = element.parentElement!.querySelector<HTMLElement>('[data-review-ghost]')!;
    expect(ghost).not.toBeNull();
    expect(ghost.inert).toBe(true);
    expect(ghost.getAttribute('aria-hidden')).toBe('true');
    expect(ghost.querySelector('[role], [aria-label]')).toBeNull();
    const [flight] = calls;
    expect(flight!.element).toBe(ghost);
    const to = String(flight!.frames.at(-1)!.transform);
    expect(Math.sign(Number(/translate\((-?[\d.]+)px/.exec(to)![1]))).toBe(side);
    expect(flight!.frames.at(-1)!.opacity).toBe(0);
    expect(flight!.options.duration).toBe(motionDefaults.small);
    flight!.listeners.get('finish')!();
    expect(ghost.isConnected).toBe(false);
    expect(element.isConnected).toBe(true);
  });

});
