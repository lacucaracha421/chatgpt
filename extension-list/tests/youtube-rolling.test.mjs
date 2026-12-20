import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import vm from 'node:vm';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';
const contentSource = await readFile(new URL('../src/youtube/content.js', import.meta.url), 'utf8');
const KEY = 'lakomics:youtube:settings:';
const tick = () => new Promise((resolve) => setImmediate(resolve));

// Real DOM for the content script; layout and animation are stubbed deterministically when `motion` is set.
async function mount(t, { stored = {}, reduce = false, motion = false } = {}) {
  const dom = new JSDOM('<div id="movie_player"><video></video></div>', {
    url: 'https://www.youtube.com/watch?v=v', runScripts: 'outside-only', pretendToBeVisual: true });
  t.after(() => dom.window.close());
  const w = dom.window;
  const animations = [];
  let changed = null;
  w.console.info = () => {};
  w.ResizeObserver = class { observe() {} disconnect() {} };
  w.matchMedia = () => ({ matches: reduce });
  if (motion) {
    // Overlay bottom at 500 px; every line is 40 px tall and stacked upwards from the bottom.
    w.HTMLElement.prototype.getBoundingClientRect = function rect() {
      if (this.id === 'lakomics-yt-overlay') return { top: 0, bottom: 500, width: 300 };
      const lines = [...this.parentNode.children];
      const bottom = 500 - 40 * (lines.length - 1 - lines.indexOf(this));
      const width = 300; // a line fills the 300 px wide overlay
      return { top: bottom - 40, bottom, width };
    };
    w.HTMLElement.prototype.animate = function animate(keyframes, options) {
      const record = { el: this, keyframes, options };
      animations.push(record);
      return record;
    };
  }
  w.chrome = { storage: { onChanged: { addListener(fn) { changed = fn; } }, local: { get: async () => ({ [KEY + 'rolling']: true, ...stored }) } },
    runtime: { onMessage: { addListener() {} }, sendMessage: async () => ({ ok: true }) } };
  const video = w.document.querySelector('video');
  let now = 0;
  Object.defineProperty(video, 'currentTime', { get: () => now, configurable: true });
  Object.defineProperty(video, 'paused', { get: () => true, configurable: true });
  const context = dom.getInternalVMContext();
  vm.runInContext(contentSource.split('  // ---------------------------------------------------------------- start')[0] + `
    renderButton = showToast = hideToast = () => {};
    globalThis.hook = { state, mergePartial, applyMode, sync, appearance, previousLineIndex,
      overlay: () => overlay };
  })();`, context);
  await tick(); await tick();
  const hook = w.hook;
  hook.state.videoId = 'v'; hook.state.status = 'ready';
  const lines = () => [...hook.overlay().children];
  return { w, hook, video, animations, lines,
    load: (cues) => hook.mergePartial({ startMs: 0, endMs: 60000, cues }),
    at: (seconds) => { now = seconds; hook.sync(); },
    overlay: () => hook.overlay(),
    setting: (key, value) => changed({ [KEY + key]: { newValue: value } }, 'local') };
}
const cue = (startMs, endMs, text, orig) => ({ startMs, endMs, text, ...(orig ? { orig } : {}) });
const shown = (h) => h.lines().map((node) => [node.className.split(' ')[1], node.textContent]);

test('a new cue pushes the previous one into the top slot and the old element moves up', async (t) => {
  const h = await mount(t);
  h.load([cue(0, 1000, 'first line'), cue(1080, 3000, 'second line')]);
  h.at(0.5);
  assert.deepEqual(shown(h), [['lakomics-yt-cur', 'first line']]);
  const firstElement = h.lines()[0];
  h.at(1.2);
  assert.deepEqual(shown(h), [['lakomics-yt-prev', 'first line'], ['lakomics-yt-cur', 'second line']]);
  assert.equal(h.lines()[0], firstElement, 'the same element slides up instead of being recreated');
  assert.equal(h.overlay().style.display, 'block');
});

test('after a silence longer than 1.2 s the new cue starts alone; a gap of exactly 1.2 s still rolls', async (t) => {
  const h = await mount(t);
  h.load([cue(0, 1000, 'a'), cue(2300, 4000, '길이가 충분히 긴 문장입니다 길이가 충분히 긴 문장입니다 하나 둘 셋'), cue(5200, 8000, 'after exactly 1.2 s')]);
  h.at(2.4); assert.deepEqual(shown(h).map(([role]) => role), ['lakomics-yt-cur'], 'a 1.3 s silence before the cue');
  h.at(5.3); assert.deepEqual(shown(h).map(([role]) => role), ['lakomics-yt-prev', 'lakomics-yt-cur']);
});

test('switching the setting live redraws the overlay without leftovers', async (t) => {
  const h = await mount(t);
  h.load([cue(0, 1000, 'first line'), cue(1080, 3000, 'second line')]);
  h.at(1.2);
  assert.equal(h.lines().length, 2);
  h.setting('rolling', false);
  assert.deepEqual([...h.overlay().children].map((node) => node.tagName), ['SPAN']);
  assert.equal(h.overlay().textContent, 'second line');
  h.setting('rolling', true);
  assert.deepEqual(shown(h), [['lakomics-yt-prev', 'first line'], ['lakomics-yt-cur', 'second line']]);
});

test('original text shows on the current line only', async (t) => {
  const h = await mount(t, { stored: { [KEY + 'showOriginal']: true } });
  h.load([cue(0, 1000, 'first', 'primero'), cue(1080, 3000, 'second', 'segundo')]);
  h.at(1.2);
  const [top, bottom] = h.lines();
  assert.equal(top.querySelector('.lakomics-yt-orig'), null);
  assert.equal(top.textContent, 'first');
  assert.equal(bottom.querySelector('.lakomics-yt-orig').textContent, 'segundo');
});

test('time sweep at 30 fps: empty frames occur only outside cue intervals, in both display modes', async (t) => {
  for (const rolling of [true, false]) {
    const h = await mount(t, { stored: { [KEY + 'rolling']: rolling } });
    // 1080 ms-spaced cues with 80 ms gaps, a 250 ms gap, then a real 2 s silence, then a cue after 1.2 s.
    const cues = [cue(0, 1000, 'a'), cue(1080, 2000, 'b'), cue(2080, 3000, 'c'), cue(3250, 4000, 'd'),
      cue(6000, 7000, 'e'), cue(7500, 8000, 'f'), cue(9200, 10000, 'g')];
    h.load(cues);
    const bottoms = new Set();
    let empty = [];
    for (let ms = 0; ms < 10300; ms += 33) {
      h.at(ms / 1000);
      const visible = h.overlay().style.display === 'block' ? h.overlay().textContent : '';
      if (visible) { bottoms.add(h.lines().at(-1)); continue; }
      empty.push(ms);
    }
    const inGap = (ms) => cues.some((c, k) => k && ms >= cues[k - 1].endMs && ms < c.startMs);
    assert.ok(empty.length > 0, 'the real silences are empty');
    assert.deepEqual(empty.filter((ms) => !inGap(ms) && ms < 10000), [], `rolling=${rolling}: no empty frame between close cues`);
    for (const ms of empty) assert.ok(inGap(ms) || ms >= 10000, `empty frame at ${ms} ms`);
  }
});

test('identical adjacent translations never appear twice in the rolling overlay', async (t) => {
  const h = await mount(t);
  h.load([cue(0, 1000, '같은 번역', 'first source'), cue(1000, 3000, '같은 번역', 'second source')]);
  h.at(1.2);
  assert.deepEqual(shown(h), [['lakomics-yt-cur', '같은 번역']]);
  assert.equal(h.hook.previousLineIndex([cue(0, 1000, '같은 번역'), cue(1000, 3000, '같은 번역')], 1), -1);
});

test('time sweep, roll-up: the previous line stays until the next cue starts and goes with the current one in silence', async (t) => {
  const h = await mount(t);
  const cues = [cue(0, 1000, 'a'), cue(1080, 5000, 'b'), cue(5080, 6000, 'c'), cue(8000, 9000, 'd'), cue(9300, 10000, 'e')];
  h.load(cues);
  const seen = [];
  for (let ms = 0; ms < 10300; ms += 33) {
    h.at(ms / 1000);
    seen.push([ms, h.overlay().style.display === 'block' ? h.lines().map((node) => node.textContent).join('|') : '']);
  }
  const at = (ms) => seen.find(([t0]) => t0 >= ms)[1];
  assert.equal(at(1200), 'a|b');
  assert.equal(at(4900), 'a|b', 'a long current cue does not expire the top line');
  assert.equal(at(5200), 'b|c');
  assert.equal(at(5900), 'b|c');
  assert.equal(at(7000), '', 'silence after c: both lines leave together');
  assert.equal(at(8100), 'd', 'after a 2 s silence the cue starts alone');
  assert.equal(at(9400), 'd|e', 'a 300 ms gap still rolls');
  const bottomNode = [];
  const g = await mount(t);
  g.load(cues);
  for (let ms = 5100; ms < 5900; ms += 33) { g.at(ms / 1000); bottomNode.push(g.lines().at(-1)); }
  assert.equal(new Set(bottomNode).size, 1, 'the bottom element is reused while the same cue shows');
});

test('empty cues never draw an empty slot, span or original line', async (t) => {
  const h = await mount(t, { stored: { [KEY + 'showOriginal']: true } });
  const empties = () => [...h.overlay().querySelectorAll('.lakomics-yt-line, .lakomics-yt-orig-line, span')]
    .filter((node) => node.textContent === '');
  h.load([cue(0, 1000, ''), cue(1080, 2000, 'two', '   '), cue(2080, 3000, '  ', 'orig only'), cue(3080, 4000, 'four')]);
  h.at(0.5); // the current cue has no text: nothing is drawn
  assert.equal(h.overlay().style.display, 'none');
  h.at(1.2); // the top cue is empty, so the current line stands alone; a blank original adds no line
  assert.deepEqual(shown(h), [['lakomics-yt-cur', 'two']]);
  assert.equal(h.overlay().querySelector('.lakomics-yt-orig-line'), null);
  assert.deepEqual(empties(), []);
  h.at(2.2); // blank translation, even with an original: not drawn
  assert.equal(h.overlay().style.display, 'none');
  h.at(3.2); // the previous cue is blank
  assert.deepEqual(shown(h), [['lakomics-yt-cur', 'four']]);
  assert.deepEqual(empties(), []);
  assert.equal(h.hook.previousLineIndex([cue(0, 100, ''), cue(150, 400, 'b')], 1, 200), -1);
});

test('reduced motion: no animation calls, no entrance fade', async (t) => {
  const h = await mount(t, { motion: true, reduce: true });
  h.load([cue(0, 1000, 'one'), cue(1080, 9000, 'two')]);
  h.at(0.5); h.at(1.2);
  assert.equal(h.animations.length, 0);
  assert.doesNotMatch(h.lines()[1].className, /lakomics-yt-in/);
  h.at(2.4);
  assert.deepEqual(h.lines().map((node) => node.textContent), ['one', 'two']);
  h.at(9.5);
  assert.equal(h.overlay().style.display, 'none');
  assert.equal(h.animations.length, 0);
});

test('replacing a cue in a partial result redraws that line', async (t) => {
  const h = await mount(t);
  h.load([cue(0, 3000, 'old')]);
  h.at(1);
  h.load([cue(0, 3000, 'new')]);
  assert.equal(h.overlay().textContent, 'new');
});
