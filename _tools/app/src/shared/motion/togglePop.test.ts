import { afterEach, beforeEach, expect, it, vi, type Mock } from "vitest";
import { popToggle } from "./togglePop";

type FakeAnimation = { target: Element; keyframes: Keyframe[]; options: KeyframeAnimationOptions; cancel: Mock<() => void>; onfinish: (() => void) | null; oncancel: (() => void) | null };
let animations: FakeAnimation[];
const animateDescriptor = Object.getOwnPropertyDescriptor(Element.prototype, "animate");

function installAnimate() {
  Object.defineProperty(Element.prototype, "animate", {
    configurable: true, writable: true,
    value(this: Element, keyframes: Keyframe[], options: KeyframeAnimationOptions) {
      const animation: FakeAnimation = { target: this, keyframes, options, onfinish: null, oncancel: null, cancel: vi.fn(() => animation.oncancel?.()) };
      animations.push(animation);
      return animation as unknown as Animation;
    },
  });
}

function toggleButton(pressed: boolean | null = false) {
  const button = document.createElement("button");
  if (pressed !== null) button.setAttribute("aria-pressed", String(pressed));
  button.innerHTML = '<svg aria-hidden="true"></svg>';
  document.body.append(button);
  return button;
}

beforeEach(() => {
  animations = [];
  installAnimate();
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
});

afterEach(() => {
  document.body.replaceChildren();
  if (animateDescriptor) Object.defineProperty(Element.prototype, "animate", animateDescriptor);
  else Reflect.deleteProperty(Element.prototype, "animate");
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it("a new pop cancels the running one on the same button", () => {
  const button = toggleButton(null);
  popToggle(button, true);
  const first = [...animations];
  popToggle(button, true);
  expect(first.every(animation => animation.cancel.mock.calls.length === 1)).toBe(true);
  expect(button.querySelectorAll(".toggle-pop-burst")).toHaveLength(1);
});

it("does nothing with reduced motion, without Web Animations or for a detached button", () => {
  vi.stubGlobal("matchMedia", () => ({ matches: true, addEventListener() {}, removeEventListener() {} }));
  const button = toggleButton(null);
  popToggle(button, true);
  expect(animations).toHaveLength(0);
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));

  popToggle(document.createElement("button"), true);
  expect(animations).toHaveLength(0);

  Reflect.deleteProperty(Element.prototype, "animate");
  expect(() => popToggle(button, true)).not.toThrow();
  expect(button.querySelector(".toggle-pop-burst")).toBeNull();
});
