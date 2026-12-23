import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';

const scripts = await Promise.all(['classification-tree', 'pc-arc'].map(name =>
  readFile(new URL('../src/' + name + '.js', import.meta.url), 'utf8')));

function fixture(t) {
  const { window: w } = new JSDOM('<body></body>', { runScripts: 'outside-only', pretendToBeVisual: true });
  t.after(() => w.close());
  let root;
  const attach = w.Element.prototype.attachShadow;
  w.Element.prototype.attachShadow = function(options) { return root = attach.call(this, options); };
  w.matchMedia = () => ({ matches: true });
  for (const script of scripts) w.eval(script);
  const saves = [];
  const entries = [{ id: 'parent', name: 'Parent' }, { id: 'pin', name: 'Shortcut', parentId: 'parent' },
    ...Array.from({ length: 8 }, (_, i) => ({ id: 'id' + i, name: 'Child ' + i, parentId: 'parent' }))];
  w.LakomicsPcArc.mount({
    entries, profile: { pinnedClassificationIds: ['pin'] }, hiddenClassificationIds: ['id0'],
    onSave(id) { saves.push(id); return { ok: true, pending: true }; },
  });
  const svg = root.querySelector('svg');
  // The test uses the right-hand SVG's own coordinates.
  svg.getScreenCTM = () => ({ inverse: () => ({}) });
  w.DOMPoint = class { constructor(x, y) { Object.assign(this, { x, y }); } matrixTransform() { return this; } };
  w.Element.prototype.setPointerCapture = () => {};
  w.Element.prototype.hasPointerCapture = () => false;
  function gesture(target, dx = 0, dy = 0) {
    for (const type of ['pointerdown', 'pointermove', 'pointerup']) {
      const moved = type !== 'pointerdown';
      const e = new w.MouseEvent(type, { bubbles: true, clientX: 195 + (moved ? dx : 0), clientY: 270 + (moved ? dy : 0) });
      Object.defineProperties(e, { isPrimary: { value: true }, pointerId: { value: 1 } });
      (moved ? target.closest('#save') || svg : target).dispatchEvent(e);
    }
  }
  return { root, saves, gesture, w };
}

test('turning a child ring cannot save, and Back restores the selected parent', t => {
  const { root, saves, gesture, w } = fixture(t);
  gesture(root.querySelector('[data-k="parent"]'));
  assert.equal(root.querySelectorAll('#children .w').length, 7, 'omit hidden and pinned children');
  gesture(root.querySelector('[data-k="id4"]'), 0, -80);
  assert.ok(root.querySelector('[data-k="id7"][aria-hidden="false"]'));
  assert.deepEqual(saves, []);
  root.querySelector('#save').dispatchEvent(new w.WheelEvent('wheel', { deltaY: 100, bubbles: true }));
  assert.equal(root.querySelector('#children .w'), null);
  gesture(root.querySelector('[data-action="store"]'));
  assert.deepEqual(saves, ['parent']);
});

test('a short pull selects without saving and an outward pull saves the pressed folder', t => {
  const { root, saves, gesture } = fixture(t);
  gesture(root.querySelector('[data-k="pin"]'), -18);
  assert.deepEqual(saves, []);
  assert.ok(root.querySelector('[data-action="store"]'));
  gesture(root.querySelector('[data-k="parent"]'), -55);
  assert.deepEqual(saves, ['parent']);
});
