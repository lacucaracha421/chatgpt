import test, { afterEach } from 'node:test';
import assert from 'node:assert/strict';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';

const dom = new JSDOM('<!doctype html><body><button id="opener">image</button></body>', { url: 'https://example.test/' });
globalThis.window = dom.window; globalThis.document = dom.window.document;

const realNow = globalThis.performance.now.bind(globalThis.performance);
let virtualOffset = 0, frameId = 0;
const frameQueue = new Map();
Object.defineProperty(globalThis.performance, 'now', { configurable: true, value: () => realNow() + virtualOffset });
dom.window.requestAnimationFrame = callback => { const id = ++frameId; frameQueue.set(id, callback); return id; };
dom.window.cancelAnimationFrame = id => frameQueue.delete(id);
async function advanceTime(ms) {
  const target = globalThis.performance.now() + ms;
  while (frameQueue.size && globalThis.performance.now() < target) {
    const step = Math.min(16, target - globalThis.performance.now());
    virtualOffset += step;
    const callbacks = [...frameQueue.values()]; frameQueue.clear();
    for (const callback of callbacks) callback(globalThis.performance.now());
    await Promise.resolve();
  }
  const remainder = target - globalThis.performance.now();
  if (remainder > 0) virtualOffset += remainder;
  for (let i = 0; i < 4; i++) await Promise.resolve();
}

await import('../src/classification-tree.js');
await import('../src/arc-collector.js');
const entries = [
  { id: 'games', name: '게임', parentId: null },
  ...Array.from({ length: 6 }, (_, i) => ({ id: `root${i}`, name: `최상위 ${i}`, parentId: null })),
  ...Array.from({ length: 12 }, (_, i) => ({ id: `game${i}`, name: `게임 ${i}`, parentId: 'games' })),
  ...Array.from({ length: 14 }, (_, i) => ({ id: `child${i}`, name: `하위 ${i}`, parentId: 'game7' })),
];
let views = [];
afterEach(() => { for (const view of views) view.dispose(); views = []; delete dom.window.Element.prototype.animate; delete dom.window.matchMedia; });
function mount(options = {}) {
  const view = globalThis.LakomicsArcCollector.mount({ entries, profile: {}, onSave: async () => ({ ok: true }), ...options });
  views.push(view);
  return { ...view, $: selector => view.host.shadowRoot.querySelector(selector), $$: selector => [...view.host.shadowRoot.querySelectorAll(selector)] };
}
const row = (view, id) => view.$(`[data-classification-id="${id}"]`);
const currentIds = view => view.$$('.sector:not(:disabled):not([aria-hidden=true])[data-classification-id]').map(button => button.dataset.classificationId);
const tick = () => new Promise(resolve => setTimeout(resolve, 0));
const settleDial = () => advanceTime(760);
const visibleIds = view => view.$$('.sector:not(:disabled):not([aria-hidden=true])[data-classification-id]').map(button => button.dataset.classificationId);
function wheel(view, deltaY = 120, target = null) {
  const event = new dom.window.WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY });
  (target || view.$('.arc')).dispatchEvent(event);
  return event;
}
const tap = (view, id) => row(view, id).dispatchEvent(new dom.window.MouseEvent('click', { bubbles: true, detail: 1 }));
const enter = (view, id) => { tap(view, id); tap(view, id); };
const key = (view, value, options = {}) => {
  const event = new dom.window.KeyboardEvent('keydown', { key: value, bubbles: true, cancelable: true, ...options });
  (options.target || view.$('.panel')).dispatchEvent(event); return event;
};
// Back history/breadcrumb tests now use the retained keyboard action: live mode
// no longer has a lower button. Editor tests still exercise that button.
const back = view => key(view, 'Backspace');
const temporary = view => key(view, 't');
function centerPointer(view, pointerType = 'touch') {
  const button = view.$('.save-current');
  return (type, dy = 0, dx = 0, target = button, id = 81) => {
    const event = new dom.window.MouseEvent(type, { bubbles: true, cancelable: true, clientX: 100 + dx, clientY: 200 + dy, button: 0 });
    Object.defineProperties(event, { pointerId: { value: id }, pointerType: { value: pointerType } });
    target.dispatchEvent(event); return event;
  };
}
function centerDrag(view, dy, dx = 0, pointerType = 'touch') {
  const pointer = centerPointer(view, pointerType);
  pointer('pointerdown'); pointer('pointermove', dy, dx); pointer('pointerup', dy, dx);
}
const centerWheel = (view, deltaY, options = {}) => {
  const event = new dom.window.WheelEvent('wheel', { bubbles: true, cancelable: true, deltaY, ...options });
  view.$('.save-current').dispatchEvent(event); return event;
};


function mockMotion() {
  const animations = [];
  dom.window.Element.prototype.animate = function(frames, options) {
    const animation = { target: this, frames, options, cancelled: false,
      cancel() { this.cancelled = true; }, finish() { this.onfinish?.(); } };
    animations.push(animation); return animation;
  };
  return animations;
}

test('folder crossfade keeps one inert snapshot while new controls work immediately', () => {
  const animations = mockMotion();
  const view = mount();
  assert.equal(animations[0].options.duration, 140);
  enter(view, 'games');
  const outgoing = view.$('.folder-exit-host');
  assert.ok(outgoing.inert);
  assert.equal(outgoing.getAttribute('aria-hidden'), 'true');
  assert.ok(outgoing.shadowRoot.querySelector('.sector[data-classification-id="games"]'));
  assert.equal(view.$$('.sector').length, 14, 'snapshot controls stay outside live queries');
  assert.deepEqual(animations.slice(-2).map(a => a.options.duration), [140, 180]);
  row(view, 'game2').click();
  assert.equal(view.$('.destination').textContent, '게임 2');
  back(view);
  assert.equal(outgoing.isConnected, false);
  assert.equal(view.$$('.folder-exit-host').length, 1);
  view.dispose();
  assert.equal(view.host.isConnected, false);
  assert.ok(animations.every(a => a.cancelled));
});

test('dispose is unconditional, silent and blocks late save completion', async () => {
  let complete, closes = 0;
  const opener = document.querySelector('#opener'); opener.focus();
  const view = mount({ onSave: () => new Promise(resolve => { complete = resolve; }), onClose: () => closes++ });
  row(view, 'root0').click(); view.$('.save-current').click();
  view.lockInput(); view.close(); assert.equal(view.host.isConnected, true);
  const focus = document.createElement('button'); document.body.append(focus); focus.focus();
  view.dispose(); view.dispose();
  complete({ ok: true }); await tick();
  assert.equal(closes, 0); assert.equal(document.activeElement, focus);
  assert.equal(view.host.isConnected, false); focus.remove();
});

test('success releases ownership immediately and its exit cannot remove a new menu', async () => {
  const animations = mockMotion(); let complete, closes = 0;
  const first = mount({ onSave: () => new Promise(resolve => { complete = resolve; }), onClose: () => closes++ });
  row(first, 'root0').click(); first.$('.save-current').click();
  assert.equal(animations.some(a => a.options.duration === 100), false);
  complete({ ok: true }); await tick();
  assert.equal(closes, 1); assert.equal(first.host.inert, true);
  const exit = animations.find(a => a.target === first.$('.panel') && a.options.duration === 100);
  assert.ok(exit);
  const second = mount(); exit.finish();
  assert.equal(first.host.isConnected, false); assert.equal(second.host.isConnected, true);
});

test('reduced motion skips entrance and folder fades and wheel coasting', () => {
  const animations = mockMotion();
  dom.window.matchMedia = () => ({ matches: true });
  const view = mount(); enter(view, 'games'); wheel(view);
  assert.equal(animations.length, 0); assert.equal(view.$('.folder-exit-host'), null);
  assert.equal(view.$('.panel').dataset.dialIndex, '1');
  assert.equal(frameQueue.size, 0);
});

test('long child lists mount every label once instead of recycling the sector pool', () => {
  const longEntries = [
    { id: 'long-parent', name: '리버스', parentId: null },
    ...Array.from({ length: 24 }, (_, i) => ({ id: `long${i}`, name: `긴 하위 ${i}`, parentId: 'long-parent' })),
  ];
  const view = mount({ entries: longEntries }); enter(view, 'long-parent');
  assert.equal(view.$$('.dial-label[data-classification-id]').length, 24);
  assert.ok(view.$('.dial-label[data-classification-id="long23"]'));
});


test('back restores the parent dial position instead of resetting the ring', async () => {
  const view = mount(); enter(view, 'games');
  wheel(view, 53); await settleDial();
  wheel(view, 53); await settleDial();
  assert.equal(view.$('.panel').dataset.dialIndex, '2');
  enter(view, 'game7');
  assert.equal(view.$('.panel').dataset.depth, '2');
  back(view);
  assert.equal(view.$('.panel').dataset.depth, '1');
  assert.equal(view.$('.panel').dataset.dialIndex, '2');
  assert.ok(row(view, 'game7'));
  back(view);
  assert.equal(view.$('.panel').dataset.depth, '0');
});

test('pinned nested folders return straight to the root page they came from', () => {
  const view = mount({ profile: { pinnedClassificationIds: ['game7'] } });
  enter(view, 'game7'); assert.match(view.$('.path').textContent, /게임 \/ 게임 7/);
  back(view); assert.equal(view.$('.panel').dataset.depth, '0');
  assert.equal(view.$('.save-current').disabled, false);
  assert.equal(view.$('.destination').textContent, '게임 7');
  assert.equal(row(view, 'game7').dataset.slot, '0');
});

test('leaf taps only select and central save sends exactly that destination', async () => {
  const saved = []; const view = mount({ onSave: async id => { saved.push(id); return { ok: true }; } });
  enter(view, 'games'); row(view, 'game2').click();
  assert.deepEqual(saved, []);
  assert.match(view.$('.save-current').getAttribute('aria-label'), /게임 \/ 게임 2에 저장/);
  view.$('.save-current').click(); await tick();
  assert.deepEqual(saved, ['game2']); assert.equal(view.host.isConnected, false);
});

test('branch destinations remain saveable and failures retain selection and prevent duplicate requests', async () => {
  let complete, calls = 0;
  const view = mount({ onSave: () => { calls++; return new Promise(resolve => { complete = resolve; }); } });
  enter(view, 'games'); wheel(view); await settleDial();
  view.$('.save-current').click(); view.$('.save-current').click();
  assert.equal(calls, 1); assert.equal(view.$('.save-current').getAttribute('aria-disabled'), 'true');
  view.host.shadowRoot.querySelector('.backdrop').click();
  assert.equal(view.host.isConnected, true);
  complete({ ok: false, message: 'offline' }); await tick();
  assert.equal(view.host.isConnected, true); assert.equal(view.$('.notice').textContent, 'offline');
  assert.equal(view.$('.panel').dataset.dialIndex, '1'); assert.equal(view.$('.destination').textContent, '게임');
  view.$('.save-current').click(); assert.equal(calls, 2);
  complete({ ok: true }); await tick(); assert.equal(view.host.isConnected, false);
});

test('opening finger lock blocks navigation, saving, temporary action and dismissal until release', () => {
  let calls = 0;
  const view = mount({ inputLocked: true, onTemporary: () => { calls++; } });
  enter(view, 'games'); temporary(view); view.host.shadowRoot.querySelector('.backdrop').click();
  assert.equal(view.$('.panel').dataset.depth, '0'); assert.equal(calls, 0); assert.equal(view.host.isConnected, true);
  view.unlockInput(); enter(view, 'games'); assert.equal(view.$('.panel').dataset.depth, '1');
});

// The old root-only lower button and 400 ms mode-switch guard are gone.
// Temporary must work immediately after Back and inside a folder.
test('temporary key works only at the root and immediately after Back without a guard', async () => {
  let calls = 0;
  const view = mount({ onTemporary: () => { calls++; return false; } });
  enter(view, 'games'); temporary(view); await tick();
  assert.equal(calls, 0, 'no temporary save from inside a folder'); assert.equal(view.$('.panel').dataset.depth, '1');
  back(view); temporary(view); await tick();
  assert.equal(calls, 1); assert.equal(view.$('.panel').dataset.depth, '0');
  assert.equal(view.$('.back'), null); assert.equal(view.host.isConnected, true);
});

test('drag or cancelled touch never selects or saves a sector', () => {
  const view = mount(), button = row(view, 'games');
  function pointer(type, x) {
    const e = new dom.window.MouseEvent(type, { bubbles: true, clientX: x, clientY: 20 });
    Object.defineProperty(e, 'pointerId', { value: 1 }); button.dispatchEvent(e);
  }
  pointer('pointerdown', 10); pointer('pointermove', 60); pointer('pointerup', 60); button.click();
  assert.equal(view.$('.panel').dataset.depth, '0');
  pointer('pointerdown', 10); pointer('pointercancel', 10); button.click();
  assert.equal(view.$('.panel').dataset.depth, '0');
});

test('arc drag rotates the runtime dial and settles on the next visible group', async () => {
  const view = mount(), arc = view.$('.arc');
  arc.getBoundingClientRect = () => ({ left: 700, right: 924, top: 100, bottom: 548, width: 224, height: 448 });
  const point = degrees => {
    const radians = degrees * Math.PI / 180, r = 180;
    return { x: 924 - r * Math.cos(radians), y: 324 + r * Math.sin(radians) };
  };
  function pointer(type, degrees) {
    const { x, y } = point(degrees);
    const event = new dom.window.MouseEvent(type, { bubbles: true, clientX: x, clientY: y });
    Object.defineProperty(event, 'pointerId', { value: 7 }); arc.dispatchEvent(event);
  }
  pointer('pointerdown', 32); pointer('pointermove', -12); pointer('pointerup', -12);
  await settleDial();
  assert.equal(view.$('.panel').dataset.dialIndex, '1');
  assert.deepEqual(visibleIds(view), ['root0', 'root1', 'root2', 'root3', 'root4', 'root5']);
  assert.equal(view.$('.save-current').getAttribute('aria-disabled'), 'true');
});

test('a Chromium-sized mouse wheel notch advances one dial slot', async () => {
  const view = mount();
  const event = wheel(view, 53);
  assert.equal(event.defaultPrevented, true);
  await settleDial();
  assert.equal(view.$('.panel').dataset.dialIndex, '1');
  assert.deepEqual(visibleIds(view), ['root0', 'root1', 'root2', 'root3', 'root4', 'root5']);
});

test('wheel over the fixed center is prevented without rotating the dial', async () => {
  const view = mount();
  const event = wheel(view, 120, view.$('.center'));
  // The center now consumes vertical wheel input even when Temporary is unavailable.
  assert.equal(event.defaultPrevented, true);
  await advanceTime(100);
  assert.equal(view.$('.panel').dataset.dialIndex, '0');
  assert.deepEqual(visibleIds(view), ['games', 'root0', 'root1', 'root2', 'root3', 'root4']);
});

test('Escape restores focus and a single-page child has no paging sector', () => {
  document.getElementById('opener').focus();
  const view = mount({ entries: entries.slice(0, 9) }); enter(view, 'games');
  assert.equal(view.$('.next'), null); assert.deepEqual(currentIds(view), ['game0', 'game1']);
  view.$('.panel').dispatchEvent(new dom.window.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  assert.equal(view.host.isConnected, false); assert.equal(document.activeElement.id, 'opener');
});

test('hiding a parent removes its entire subtree including pinned shortcuts and restoration preserves positions', () => {
  const profile = { pinnedClassificationIds: ['game7'] };
  const arcLayout = LakomicsClassificationTree.reconcileArcLayout(entries, profile);
  const view = mount({ profile, arcLayout, hiddenClassificationIds: ['games'] });
  assert.equal(row(view, 'games'), null);
  assert.equal(row(view, 'game7'), null);
  assert.deepEqual(currentIds(view), ['root0', 'root1', 'root2', 'root3', 'root4', 'root5']);
  view.update({ hiddenClassificationIds: [] });
  assert.equal(row(view, 'game7').dataset.slot, '0');
  assert.equal(row(view, 'games').dataset.slot, '1');
});

function editor(options = {}) {
  const container = document.createElement('div'); document.body.append(container);
  const state = { classifications: { entries }, profile: {}, hiddenClassificationIds: [], ...options.state };
  state.arcLayout = LakomicsClassificationTree.reconcileArcLayout(entries, state.profile);
  const changes = [];
  const view = mount({ ...state, container,
    onReorder: async (parentId, ids) => {
      changes.push({ parentId, ids });
      state.profile = { ...state.profile, listOrder: { ...state.profile.listOrder, [parentId ?? '__root__']: ids } };
      state.arcLayout = LakomicsClassificationTree.reconcileArcLayout(entries, state.profile, state.arcLayout);
      return { ok: true, state };
    },
    onHide: async id => { state.hiddenClassificationIds.push(id); return { ok: true, state }; },
    ...options,
  });
  return { ...view, changes, state };
}

test('embedded editor selects branches first, opens explicitly, moves across pages, and never saves media', async () => {
  let saves = 0;
  const view = editor({ onSave: () => { saves++; } });
  assert.equal(view.$('.panel').getAttribute('aria-modal'), null);
  assert.equal(view.host.parentElement.tagName, 'DIV');
  row(view, 'games').click();
  assert.equal(view.$('.panel').dataset.depth, '0');
  view.$('.save-current').click();
  assert.equal(view.$('.panel').dataset.depth, '1');
  row(view, 'game4').click();
  assert.equal(view.$('.save-current').disabled, true);
  view.$('.move-after').click(); await tick();
  assert.equal(view.$('.panel').dataset.page, '2');
  assert.equal(row(view, 'game4').dataset.slot, '0');
  assert.equal(view.changes[0].ids[4], 'game5');
  view.$('.panel').dispatchEvent(new dom.window.KeyboardEvent('keydown', { key: 'Enter', ctrlKey: true, bubbles: true }));
  assert.equal(saves, 0);
  view.$('.back').click();
  assert.equal(view.$('.panel').dataset.depth, '0');
  assert.equal(row(view, 'games').getAttribute('aria-pressed'), 'true');
});

test('failed editor changes retain order and selection and reject repeated changes while pending', async () => {
  let finish, calls = 0;
  const view = editor({ onReorder: () => { calls++; return new Promise(resolve => { finish = resolve; }); } });
  row(view, 'root0').click(); view.$('.move-before').click(); view.$('.move-before').click();
  assert.equal(calls, 1); assert.equal(view.$('.hide-folder').disabled, true);
  finish({ ok: false }); await tick();
  assert.equal(row(view, 'root0').dataset.slot, '1');
  assert.equal(row(view, 'root0').getAttribute('aria-pressed'), 'true');
  assert.match(view.$('.notice').textContent, /변경하지 못했습니다/);
});


test('single tap selects any branch for saving and only a double tap enters its children', async () => {
  const saved = [], view = mount({ onSave: async id => { saved.push(id); return { ok: true }; } });
  tap(view, 'games');
  assert.equal(view.$('.panel').dataset.depth, '0');
  assert.equal(view.$('.destination').textContent, '게임');
  view.$('.save-current').click(); await tick();
  assert.deepEqual(saved, ['games']);
  const other = mount();
  tap(other, 'games'); tap(other, 'games');
  assert.equal(other.$('.panel').dataset.depth, '1');
  assert.equal(other.$('.destination').textContent, '게임');
});


test('pinned shortcuts disappear from the child dial and return to canonical order when unpinned', async () => {
  const profile = { pinnedClassificationIds: ['game1', 'game7'] };
  const arcLayout = LakomicsClassificationTree.reconcileArcLayout(entries, profile);
  const view = mount({ profile, arcLayout });
  assert.ok(row(view, 'game1')); assert.ok(row(view, 'game7'));
  enter(view, 'games');
  assert.deepEqual(currentIds(view), ['game0', 'game2', 'game3', 'game4', 'game5', 'game6']);
  wheel(view); await settleDial();
  assert.deepEqual(currentIds(view), ['game2', 'game3', 'game4', 'game5', 'game6', 'game8']);
  view.update({ profile: { pinnedClassificationIds: [] } });
  wheel(view, -120); await settleDial();
  assert.equal(row(view, 'game1').dataset.slot, '1');
  assert.equal(view.tree.path('game7')[0].id, 'games');
});

test('temporary download waits for the result, prevents duplicate actions and allows retry on failure', async () => {
  let finish, calls = 0;
  const view = mount({ onTemporary: () => { calls++; return new Promise(resolve => { finish = resolve; }); } });
  temporary(view); temporary(view);
  assert.equal(calls, 1); assert.equal(view.host.isConnected, true); assert.equal(view.$('.save-current').getAttribute('aria-disabled'), 'true');
  finish(false); await tick(); assert.equal(view.host.isConnected, true); assert.equal(view.$('.save-current').disabled, false);
  temporary(view); finish(true); await tick(); assert.equal(view.host.isConnected, false);
});

test('peek taps move exactly one wheel notch without selecting, and drags beginning on peeks rotate the dial', () => dialClock(advance => {
  for (const x of [10, 900]) {
    const view = mount({ origin: { x } }); enter(view, 'games'); row(view, 'game2').click();
    const pointer = dialPointer(view), incoming = row(view, 'game6');
    pointer('pointerdown', 0, incoming); pointer('pointerup', 0, incoming); incoming.click();
    assert.equal(dialPosition(view), 0);
    advance(112); assert.ok(dialPosition(view) > 0 && dialPosition(view) < 1);
    advance(108); assert.equal(dialPosition(view), 1);
    assert.equal(view.$('.destination').textContent, '게임 2');
    row(view, 'game0').click(); advance(220);
    assert.equal(dialPosition(view), 0);
    assert.equal(view.$('.destination').textContent, '게임 2');
    pointer('pointerdown', 0, incoming); advance(40); pointer('pointermove', .7, incoming);
    assert.ok(Math.abs(dialPosition(view) - .7) < .001);
    pointer('pointerup', .7, incoming); incoming.click(); advance(700);
    assert.equal(view.$('.destination').textContent, '게임 2');
    view.dispose();
  }
}));

test('only keyboard navigation highlights the focused wedge', () => {
  const view = mount({ origin: { x: 10 }, inputKind: 'touch' });
  assert.equal(view.host.shadowRoot.activeElement, row(view, 'games'));
  assert.equal(view.$('.panel').classList.contains('keyboard-focus'), false);
  view.$('.panel').dispatchEvent(new dom.window.KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  assert.equal(view.$('.panel').classList.contains('keyboard-focus'), true);
  assert.equal(view.host.shadowRoot.activeElement, row(view, 'root0'));
  row(view, 'games').dispatchEvent(new dom.window.MouseEvent('pointerdown', { bubbles: true }));
  assert.equal(view.$('.panel').classList.contains('keyboard-focus'), false);
  const keyboard = mount({ inputKind: 'keyboard' });
  assert.equal(keyboard.$('.panel').classList.contains('keyboard-focus'), true);
  assert.equal(keyboard.host.shadowRoot.activeElement, row(keyboard, 'games'));
});

// Exact event/frame times make the release projection independently predictable.
function dialClock(run) {
  const now = performance.now, timeout = globalThis.setTimeout, clear = globalThis.clearTimeout;
  let time = 0; const timers = new Map();
  Object.defineProperty(performance, 'now', { configurable: true, value: () => time });
  globalThis.setTimeout = (callback, delay, ...args) => {
    if (![120, 200, 240, 300, 600].includes(delay)) return timeout(callback, delay, ...args);
    const id = {}; timers.set(id, { at: time + delay, callback }); return id;
  };
  globalThis.clearTimeout = id => { if (!timers.delete(id)) clear(id); };
  const advance = ms => {
    const end = time + ms;
    while (time < end) {
      time = Math.min(end, time + 4);
      for (const [id, timer] of timers) if (timer.at <= time) { timers.delete(id); timer.callback(); }
      const callbacks = [...frameQueue.values()]; frameQueue.clear();
      for (const callback of callbacks) callback(time);
    }
  };
  const restore = () => {
    Object.defineProperty(performance, 'now', { configurable: true, value: now });
    globalThis.setTimeout = timeout; globalThis.clearTimeout = clear;
  };
  try {
    const result = run(advance);
    if (result?.then) return result.finally(restore);
    restore(); return result;
  } catch (error) { restore(); throw error; }
}
function dialPointer(view) {
  const arc = view.$('.arc'), radius = parseFloat(view.$('.panel').style.getPropertyValue('--radius'));
  const left = view.$('.panel').dataset.side === 'left';
  arc.getBoundingClientRect = () => ({ left: left ? 0 : 800, right: left ? radius : 800 + radius, top: 0, height: radius * 2, width: radius });
  return (type, slots, target = arc) => {
    const angle = (40 - slots * 360 / 14) * Math.PI / 180;
    const clientX = left ? radius * .75 * Math.cos(angle) : 800 + radius - radius * .75 * Math.cos(angle);
    const event = new dom.window.MouseEvent(type, { bubbles: true, clientX, clientY: radius + radius * .75 * Math.sin(angle) });
    Object.defineProperty(event, 'pointerId', { value: 71 }); target.dispatchEvent(event);
  };
}
const dialPosition = view => Number(view.$('.panel').dataset.dialPosition);

test('fling projects recent velocity to the predicted slot and never overshoots that target', () => dialClock(advance => {
  const view = mount(); enter(view, 'games'); const pointer = dialPointer(view);
  pointer('pointerdown', 0); advance(40); pointer('pointermove', .2); advance(40); pointer('pointermove', .4); pointer('pointerup', .4);
  const expected = Math.round(.4 + (.4 / 80) * .998 / (1 - .998));
  assert.equal(expected, 3);
  let previous = dialPosition(view);
  for (let i = 0; i < 175; i++) {
    advance(4); const current = dialPosition(view);
    assert.ok(current <= expected && current >= previous); previous = current;
  }
  assert.equal(dialPosition(view), expected); assert.equal(view.$('.arc').classList.contains('dial-moving'), false);
}));


test('queued keyboard steps never put the target more than three slots ahead', () => dialClock(advance => {
  const view = mount(); enter(view, 'games');
  for (let i = 0; i < 12; i++) view.$('.panel').dispatchEvent(new dom.window.KeyboardEvent('keydown', { key: 'PageDown', bubbles: true }));
  advance(220); assert.equal(dialPosition(view), 3);
}));

test('center taps save the selection for touch, pen and mouse on either edge', async () => {
  for (const x of [10, 900]) for (const kind of ['touch', 'pen', 'mouse']) {
    const saved = [], view = mount({ origin: { x }, onSave: async id => { saved.push(id); return { ok: false }; } });
    row(view, 'root0').click();
    const pointer = centerPointer(view, kind);
    pointer('pointerdown'); pointer('pointermove', 5, 3); pointer('pointerup', 5, 3);
    view.$('.save-current').click(); await tick();
    assert.deepEqual(saved, ['root0']); view.dispose();
  }
});

test('center up drag restores one visited level, selection and dial position on either edge', () => dialClock(advance => {
  for (const x of [10, 900]) {
    const view = mount({ origin: { x } }); enter(view, 'games');
    wheel(view); advance(220); wheel(view); advance(220); enter(view, 'game7');
    centerDrag(view, -60); advance(120);
    assert.equal(view.$('.panel').dataset.depth, '1');
    assert.equal(dialPosition(view), 2);
    assert.equal(view.$('.destination').textContent, '게임 7');
    assert.equal(row(view, 'game7').getAttribute('aria-pressed'), 'true');
    view.dispose();
  }
}));

test('center down drag is Temporary at the root and Back inside a folder, without a selected destination', () => dialClock(async advance => {
  for (const inside of [false, true]) for (const x of [10, 900]) {
    let calls = 0, saves = 0;
    const view = mount({ origin: { x }, onTemporary: () => { calls++; return false; }, onSave: () => saves++ });
    if (inside) enter(view, 'games');
    else {
      assert.equal(view.$('.save-current').disabled, false);
      assert.equal(view.$('.save-current').getAttribute('aria-disabled'), 'true');
      view.$('.save-current').click(); assert.equal(saves, 0);
    }
    // Down at the root is Temporary; down inside a folder is Back and never Temporary.
    centerDrag(view, 48); advance(120); await tick(); view.$('.save-current').click();
    assert.equal(calls, inside ? 0 : 1); assert.equal(saves, 0);
    assert.equal(view.$('.panel').dataset.depth, '0');
    assert.equal(view.host.isConnected, true); view.dispose();
  }
}));

test('below-threshold, horizontal, cancelled and returned drags never invoke any action or trailing Save', () => {
  let saves = 0, temps = 0;
  const view = mount({ onSave: () => saves++, onTemporary: () => temps++ }); enter(view, 'games');
  const pointer = centerPointer(view);
  for (const [dy, dx, end] of [[47, 0, 'pointerup'], [-47, 0, 'pointerup'], [20, 70, 'pointerup'], [70, 0, 'pointercancel']]) {
    pointer('pointerdown'); pointer('pointermove', dy, dx); pointer(end, dy, dx); view.$('.save-current').click();
  }
  pointer('pointerdown'); pointer('pointermove', 0, 20); pointer('pointermove', 100, 20); pointer('pointerup', 100, 20);
  view.$('.save-current').click(); // Horizontal axis stays cancelled even after vertical movement.
  pointer('pointerdown'); pointer('pointermove', 80); pointer('pointermove', 0); pointer('pointerup'); view.$('.save-current').click();
  assert.equal(saves, 0); assert.equal(temps, 0); assert.equal(view.$('.panel').dataset.depth, '1');
});

test('cancelled center drag returns in 150 ms; reduced motion removes movement and animation', () => dialClock(advance => {
  const animations = mockMotion(), view = mount({ onTemporary: () => false }), pointer = centerPointer(view);
  pointer('pointerdown'); pointer('pointermove', 30); pointer('pointercancel', 30);
  const animation = animations.findLast(a => a.target === view.$('.save-current .action-icon'));
  assert.equal(animation.options.duration, 150);
  assert.deepEqual(animation.frames, [{ transform: 'translateY(-15px)', opacity: '0.375' }, { transform: 'translateY(0px)', opacity: '1' }]);
  dom.window.matchMedia = () => ({ matches: true });
  let temps = 0; const reduced = mount({ onTemporary: () => { temps++; return false; } }), p = centerPointer(reduced), count = animations.length;
  p('pointerdown'); p('pointermove', 60);
  assert.equal(reduced.$('.save-current .action-icon').style.transform, 'translateY(0px)');
  p('pointerup', 60); advance(120); assert.equal(temps, 1); assert.equal(animations.length, count);
}));

test('opening lock, a mid-drag lock and busy Save block center actions and preview', async () => {
  let temps = 0, saves = 0, finish;
  const view = mount({ inputLocked: true, onTemporary: () => { temps++; return false; }, onSave: () => { saves++; return new Promise(resolve => { finish = resolve; }); } });
  centerDrag(view, 60); view.$('.save-current').click(); centerWheel(view, 120); temporary(view);
  assert.equal(temps, 0); assert.equal(view.$('.save-current').className, 'save-current');
  view.unlockInput(); enter(view, 'games');
  const pointer = centerPointer(view); pointer('pointerdown'); pointer('pointermove', -60); view.lockInput();
  pointer('pointerup', -60); view.unlockInput(); view.$('.save-current').click();
  assert.equal(saves, 0); assert.equal(view.$('.panel').dataset.depth, '1');
  view.$('.save-current').click(); assert.equal(saves, 1);
  centerDrag(view, -60); centerDrag(view, 60); centerWheel(view, -120); centerWheel(view, 120); temporary(view);
  assert.equal(temps, 0); assert.equal(view.$('.panel').dataset.depth, '1');
  finish({ ok: false }); await tick();
});

test('t and T trigger Temporary without modifiers, but input-like focus and unsupported menus do not', async () => {
  let calls = 0; const view = mount({ onTemporary: () => { calls++; return false; } });
  for (const value of ['t', 'T']) { assert.equal(key(view, value).defaultPrevented, true); await tick(); }
  assert.equal(calls, 2);
  for (const modifier of ['ctrlKey', 'altKey', 'metaKey', 'shiftKey']) key(view, 't', { [modifier]: true });
  for (const tag of ['input', 'textarea', 'select', 'div']) {
    const input = document.createElement(tag);
    if (tag === 'div') { input.setAttribute('contenteditable', 'true'); input.tabIndex = 0; }
    view.$('.panel').append(input); input.focus();
    key(view, 't', { target: input }); input.remove();
  }
  assert.equal(calls, 2);
  const unsupported = mount(); assert.equal(temporary(unsupported).defaultPrevented, false);
});

test('leaf double-tap saves exactly its id once, while keyboard and single taps only select', async () => {
  const ids = [], view = mount({ onSave: async id => { ids.push(id); return { ok: false }; } });
  tap(view, 'root0'); assert.deepEqual(ids, []);
  tap(view, 'root0'); tap(view, 'root0'); await tick(); assert.deepEqual(ids, ['root0']);
  assert.equal(view.$('.destination').textContent, '최상위 0');
  row(view, 'root1').click(); row(view, 'root1').click(); // Keyboard-generated clicks have detail 0.
  assert.deepEqual(ids, ['root0']);
  key(view, 'Enter', { ctrlKey: true }); await tick(); assert.deepEqual(ids, ['root0', 'root1']);
});

test('leaf double-tap expires after 350 ms and branch double-tap enters without saving', () => dialClock(advance => {
  const ids = [], view = mount({ onSave: id => ids.push(id) });
  tap(view, 'root0'); advance(352); tap(view, 'root0'); assert.deepEqual(ids, []);
  enter(view, 'games'); assert.equal(view.$('.panel').dataset.depth, '1'); assert.deepEqual(ids, []);
}));

test('center notches go Back one level, dedupe bursts, and allow spaced notches across two levels', () => dialClock(advance => {
  const view = mount({ profile: { pinnedClassificationIds: ['game7'] } });
  // Use a simple nested tree so both levels are fully visible.
  view.update({ classifications: { entries: [
    { id: 'a', name: 'A', parentId: null }, { id: 'b', name: 'B', parentId: 'a' }, { id: 'c', name: 'C', parentId: 'b' },
  ] }, profile: {} });
  enter(view, 'a'); enter(view, 'b');
  assert.equal(centerWheel(view, -53).defaultPrevented, true);
  assert.equal(view.$('.panel').dataset.depth, '1');
  advance(40); centerWheel(view, -53); advance(40); centerWheel(view, -53);
  assert.equal(view.$('.panel').dataset.depth, '1');
  advance(32); centerWheel(view, -1, { deltaMode: 1 }); assert.equal(view.$('.panel').dataset.depth, '0');
  advance(112); centerWheel(view, -1, { deltaMode: 2 }); assert.equal(view.$('.panel').dataset.depth, '0');
  assert.equal(dialPosition(view), 0);
}));

test('one and two down notches only preview; the third reveals, holds and commits once per gesture', () => dialClock(async advance => {
  const animations = mockMotion(); let calls = 0;
  const view = mount({ onTemporary: () => { calls++; return false; } }), face = view.$('.center-face');
  centerWheel(view, 53); assert.equal(calls, 0);
  assert.ok(Math.abs(parseFloat(face.style.clipPath.slice(6)) - 200 / 3) < 1e-9);
  assert.equal(view.$('.center-preview').style.transform, 'translateY(16px)');
  const step = animations.findLast(a => a.target === face);
  assert.equal(step.options.duration, 120); assert.equal(step.options.easing, 'ease-out');
  advance(40); centerWheel(view, 53); advance(40); centerWheel(view, 53);
  assert.equal(view.$('.center-preview').style.opacity, String(1 / 3));
  advance(32); centerWheel(view, 1, { deltaMode: 1 }); assert.equal(calls, 0);
  assert.equal(view.$('.center-preview').style.opacity, String(2 / 3));
  advance(112); centerWheel(view, 1, { deltaMode: 2 }); assert.equal(calls, 0);
  assert.equal(face.style.clipPath, 'inset(0% 0 0 0)');
  advance(120); assert.equal(calls, 0); // Finish the step before holding the full face.
  centerWheel(view, 53); temporary(view); view.$('.save-current').click();
  advance(116); assert.equal(calls, 0); advance(4); assert.equal(calls, 1);
  await Promise.resolve(); assert.equal(view.host.isConnected, true);
  assert.equal(face.style.clipPath, 'inset(100% 0 0 0)');
  centerWheel(view, 53); advance(296); centerWheel(view, 53); assert.equal(calls, 1);
  advance(300); centerWheel(view, 53); advance(112); centerWheel(view, 53); advance(112); centerWheel(view, 53);
  advance(240); await Promise.resolve(); assert.equal(calls, 2);
}));

test('up notch cancels down-progress without Back, while an up notch at zero goes Back immediately', () => dialClock(advance => {
  let calls = 0; const view = mount({ onTemporary: () => calls++ });
  centerWheel(view, 53); centerWheel(view, -53);
  assert.equal(view.$('.panel').dataset.depth, '0'); assert.equal(view.$('.center-preview').style.opacity, '0');
  enter(view, 'games'); advance(120); centerWheel(view, -53);
  assert.equal(view.$('.panel').dataset.depth, '0');
  assert.equal(calls, 0);
}));

test('busy Temporary extends wheel idle so inertia cannot retry as soon as its promise fails', () => dialClock(async advance => {
  let calls = 0, finish;
  const view = mount({ onTemporary: () => { calls++; return new Promise(resolve => { finish = resolve; }); } });
  const commit = () => { centerWheel(view, 120); advance(112); centerWheel(view, 120); advance(112); centerWheel(view, 120); advance(240); };
  commit(); assert.equal(calls, 1); advance(40); centerWheel(view, 120);
  finish(false); await Promise.resolve(); advance(100); centerWheel(view, 120);
  assert.equal(calls, 1); advance(300); commit(); assert.equal(calls, 2);
  finish(false); await Promise.resolve();
}));

test('trackpad Temporary requires 150 px on either edge and reduced motion commits without sliding', () => dialClock(async advance => {
  for (const x of [10, 900]) for (const reduced of [false, true]) {
    dom.window.matchMedia = () => ({ matches: reduced });
    const animations = mockMotion(); let calls = 0, finish;
    const view = mount({ origin: { x }, onTemporary: () => { calls++; return new Promise(resolve => { finish = resolve; }); } });
    for (let i = 0; i < 4; i++) centerWheel(view, 30);
    centerWheel(view, 29); assert.equal(calls, 0); assert.equal(view.$('.save-current').classList.contains('commit-temporary'), false);
    centerWheel(view, 1); assert.equal(view.$('.save-current').classList.contains('commit-temporary'), true);
    advance(116); assert.equal(calls, 0); advance(4); assert.equal(calls, 1);
    if (reduced) {
      assert.equal(view.$('.save-current .action-icon').style.transform, 'translateY(0px)');
      assert.equal(view.$('.center-preview').style.transform, 'translateY(0px)'); assert.equal(animations.length, 0);
    }
    finish(false); await Promise.resolve(); advance(100); centerWheel(view, 30);
    assert.equal(calls, 1); view.dispose();
  }
}));

test('Temporary failures retain the menu and notice; successful feedback uses the single center icon', () => dialClock(async advance => {
  let closed;
  const animations = mockMotion(), view = mount({ onTemporary: async () => ({ ok: true, message: 'started' }), onClose: result => { closed = result; } });
  centerDrag(view, 48); advance(120); await tick();
  assert.deepEqual(closed, { ok: true, message: 'started' });
  assert.ok(animations.some(a => a.target === view.$('.center-preview') && a.options.duration === 100));
  const failed = mount({ onTemporary: async () => { throw new Error('offline'); } });
  temporary(failed); await tick();
  assert.equal(failed.host.isConnected, true); assert.equal(failed.$('.notice').textContent, '임시 저장을 열지 못했습니다.');
}));

test('lost center capture cancels and lets the next press work without an accidental save', async () => {
  const saved = [], view = mount({ onSave: async id => { saved.push(id); return { ok: false }; } });
  enter(view, 'games'); const pointer = centerPointer(view);
  pointer('pointerdown'); pointer('pointermove', -60); pointer('lostpointercapture', -60);
  view.$('.save-current').click();
  assert.equal(view.$('.panel').dataset.depth, '1'); assert.deepEqual(saved, []);
  assert.equal(view.$('.save-current').className, 'save-current');
  pointer('pointerdown'); pointer('pointerup'); view.$('.save-current').click(); await tick();
  assert.deepEqual(saved, ['games']);
});


test('a lock or disposal during the full-face hold cancels the reserved action', () => dialClock(advance => {
  for (const kind of ['drag', 'notch', 'trackpad']) for (const end of ['lock', 'dispose']) {
    let calls = 0; const view = mount({ onTemporary: () => { calls++; return false; } });
    if (kind === 'drag') centerDrag(view, 48);
    else if (kind === 'notch') { centerWheel(view, 53); advance(112); centerWheel(view, 53); advance(112); centerWheel(view, 53); }
    else for (let i = 0; i < 5; i++) centerWheel(view, 30);
    assert.equal(view.$('.center-preview').style.opacity, '1'); assert.equal(calls, 0);
    if (end === 'lock') { view.lockInput(); view.unlockInput(); } else view.dispose();
    advance(600); assert.equal(calls, 0); view.dispose();
  }
}));

test('unsupported Temporary wheel input does not create progress that swallows Back', () => dialClock(() => {
  for (const delta of [30, 53]) {
    const view = mount(); centerWheel(view, delta);
    assert.equal(view.$('.center-preview').style.opacity, '0');
    view.dispose();
  }
}));

test('a downward wheel inside a folder goes Back once and never reaches Temporary at the root', () => dialClock(advance => {
  let calls = 0; const view = mount({ onTemporary: () => { calls++; return false; } }); enter(view, 'games');
  centerWheel(view, 53); assert.equal(view.$('.panel').dataset.depth, '0');
  advance(112); centerWheel(view, 53); advance(112); centerWheel(view, 53); advance(112); centerWheel(view, 53);
  assert.equal(view.$('.center-preview').style.opacity, '0'); advance(400); assert.equal(calls, 0);
  const smooth = mount({ onTemporary: () => { calls++; return false; } }); enter(smooth, 'games');
  centerWheel(smooth, 30); assert.equal(smooth.$('.panel').dataset.depth, '1');
  centerWheel(smooth, 20); advance(120); assert.equal(smooth.$('.panel').dataset.depth, '0'); advance(400); assert.equal(calls, 0);
}));

test('dragging the centre outward past the threshold translates and closes; short, inward and unsupported drags do nothing', () => dialClock(async advance => {
  for (const x of [10, 900]) {
    const out = x === 10 ? -1 : 1, fill = pct => x === 10 ? `inset(0 ${pct}% 0 0)` : `inset(0 0 0 ${pct}%)`;
    let calls = 0, closed = 0;
    const view = mount({ origin: { x }, onTranslate: event => { calls++; return event?.type === 'pointerup'; }, onClose: () => closed++ });
    const button = view.$('.save-current'), face = view.$('.center-face'), pointer = centerPointer(view);
    assert.match(button.getAttribute('aria-description'), /바깥쪽으로 끌어 번역/);
    pointer('pointerdown'); pointer('pointermove', 0, out * 24);
    assert.equal(face.style.clipPath, fill(50)); assert.equal(face.style.background, 'rgb(107, 79, 196)');
    assert.equal(view.$('.center-preview').style.opacity, '0.5');
    pointer('pointermove', 0, out * 48); assert.equal(button.classList.contains('commit-translate'), true);
    pointer('pointermove', 0, out * 47); assert.equal(button.classList.contains('commit-translate'), false);
    pointer('pointerup', 0, out * 47); advance(200);
    assert.equal(calls, 0); assert.equal(view.host.isConnected, true); assert.equal(face.style.clipPath, fill(100));
    pointer('pointerdown'); pointer('pointermove', 0, out * 48); pointer('pointerup', 0, out * 60);
    assert.equal(calls, 0); advance(120);
    assert.equal(calls, 1); assert.equal(closed, 1); assert.equal(view.host.isConnected, false);
    const inward = mount({ origin: { x }, onTranslate: () => { calls++; return true; } }), inwardPointer = centerPointer(inward);
    inwardPointer('pointerdown'); inwardPointer('pointermove', 0, -out * 100);
    assert.equal(inward.$('.center-preview').style.opacity, '0'); inwardPointer('pointerup', 0, -out * 100); advance(300);
    assert.equal(calls, 1); assert.equal(inward.host.isConnected, true); inward.dispose();
    const none = mount({ origin: { x } }), nonePointer = centerPointer(none);
    assert.doesNotMatch(none.$('.save-current').getAttribute('aria-description'), /번역/);
    nonePointer('pointerdown'); nonePointer('pointermove', 0, out * 100); nonePointer('pointerup', 0, out * 100); advance(300);
    assert.equal(none.host.isConnected, true); none.dispose();
  }
}));

test('a reported Temporary failure retains its message and drains the full face', () => dialClock(async advance => {
  const animations = mockMotion();
  const view = mount({ onTemporary: async () => ({ ok: false, message: 'download failed' }) });
  centerDrag(view, 48); advance(120); await Promise.resolve();
  assert.equal(view.host.isConnected, true); assert.equal(view.$('.notice').textContent, 'download failed');
  assert.equal(view.$('.center-face').style.clipPath, 'inset(100% 0 0 0)');
  assert.equal(animations.findLast(a => a.target === view.$('.center-face')).options.duration, 150);
}));

test('scrolling the page well away from where the menu opened closes it; a small scroll does not', () => {
  let closes = 0;
  Object.defineProperty(dom.window, 'scrollY', { configurable: true, value: 0 });
  const view = mount({ onClose: () => closes++ });
  const scrollTo = y => { Object.defineProperty(dom.window, 'scrollY', { configurable: true, value: y }); dom.window.dispatchEvent(new dom.window.Event('scroll')); };
  scrollTo(100);
  assert.equal(closes, 0); assert.ok(view.host.isConnected);
  scrollTo(Math.max(120, dom.window.innerHeight * .25) + 1);
  assert.equal(closes, 1); assert.equal(view.host.isConnected, false);
  scrollTo(2000);
  assert.equal(closes, 1, 'a closed menu ignores later scrolls');
  Object.defineProperty(dom.window, 'scrollY', { configurable: true, value: 0 });
});

test('an outside tap still closes the menu after a dial gesture was cancelled without a click', () => {
  let closes = 0;
  const view = mount({ onClose: () => closes++ });
  const press = (type, target, x = 150, id = 91) => {
    const event = new dom.window.MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: 200, button: 0 });
    Object.defineProperties(event, { pointerId: { value: id }, pointerType: { value: 'touch' } });
    target.dispatchEvent(event);
  };
  // The browser takes the touch over (e.g. for scrolling): pointercancel, no click.
  press('pointerdown', view.$('.arc')); press('pointercancel', view.$('.arc'));
  assert.equal(closes, 0);
  const backdrop = view.$('.backdrop');
  press('pointerdown', backdrop, 5, 92);
  backdrop.dispatchEvent(new dom.window.MouseEvent('click', { bubbles: true, cancelable: true, clientX: 5, clientY: 200 }));
  assert.equal(closes, 1);
});

function mouseBack(type, button = 3) {
  const event = new dom.window.MouseEvent(type, { bubbles: true, cancelable: true, button });
  dom.window.dispatchEvent(event); return event;
}
function pressBack(button = 3) { return ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'auxclick'].map(type => mouseBack(type, button)); }

test('mouse Back button steps up one folder per press, closes at the root, and is left alone when the menu is not open', () => {
  let closed = 0;
  const view = mount({ onClose: () => closed++ });
  enter(view, 'games'); assert.equal(view.$('.panel').dataset.depth, '1');
  const first = pressBack();
  assert.ok(first.every(event => event.defaultPrevented), 'every event of the press is swallowed so the browser does not navigate');
  assert.equal(view.$('.panel').dataset.depth, '0'); assert.equal(closed, 0, 'one press is one step, not a step per event');
  pressBack(); assert.equal(closed, 1); assert.equal(view.host.isConnected, false);
  for (const event of pressBack()) assert.equal(event.defaultPrevented, false, 'untouched once the menu is gone');
  assert.equal(closed, 1);
});

test('mouse Back release after the menu closed on that press is swallowed; other buttons and editing mode are untouched', async () => {
  const view = mount();
  assert.equal(mouseBack('pointerdown').defaultPrevented, true); assert.equal(view.host.isConnected, false);
  assert.equal(mouseBack('pointerup').defaultPrevented, true);
  assert.equal(mouseBack('mouseup').defaultPrevented, true);
  assert.equal(mouseBack('auxclick').defaultPrevented, true);
  assert.equal(mouseBack('mousedown').defaultPrevented, false, 'a new press after the release is not ours');
  const other = mount();
  for (const type of ['pointerdown', 'mousedown', 'mouseup']) assert.equal(mouseBack(type, 4).defaultPrevented, false);
  assert.equal(other.host.isConnected, true);
});
