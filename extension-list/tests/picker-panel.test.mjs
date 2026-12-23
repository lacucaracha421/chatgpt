import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';
const names = ['model', 'insert', 'toolbar', 'panel-css', 'panel'];
const sources = await Promise.all(names.map(name => readFile(new URL(`../src/picker/${name}.js`, import.meta.url), 'utf8')));
const wait = (ms = 0) => new Promise(resolve => setTimeout(resolve, ms));
const plain = value => JSON.parse(JSON.stringify(value));
const settle = async (rounds = 12) => { for (let i = 0; i < rounds; i++) await wait(1); };

function world({ html = '', width = 1440 } = {}) {
  const dom = new JSDOM(`<!doctype html><html><body>${html}</body></html>`, { url: 'https://arca.live/b/channel/write', runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window;
  Object.defineProperty(w, 'innerWidth', { value: width, configurable: true });
  w.matchMedia = () => ({ matches: false });
  let urls = 0; w.URL.createObjectURL = () => 'blob:https://arca.live/t' + ++urls; w.URL.revokeObjectURL = () => {};
  for (const source of sources) w.eval(source);
  return w;
}
const toolbarHtml = '<form id="article_write_form"><div class="fr-toolbar"><button type="button" id="imagesMultiUpload-1" data-cmd="imagesMultiUpload" class="fr-command" style="width:36px;height:36px;margin:0 2px">이미지</button><button type="button" data-cmd="bold">B</button></div><div class="write-body"><div class="fr-element fr-view" contenteditable="true"><p>본문</p></div></div></form>';

test('the toolbar button waits for a toolbar that is built late and never appears without one', async () => {
  const w = world({ html: '<form id="article_write_form"><div class="write-body"><div class="fr-element fr-view"></div></div></form>' }), doc = w.document;
  const toolbar = w.LakomicsPickerToolbar.createToolbarButton({ doc, win: w });
  toolbar.start(); assert.equal(doc.querySelector('.lakomics-arca-pick'), null);
  doc.querySelector('#article_write_form').prepend(Object.assign(doc.createElement('div'), { innerHTML: '<button type="button" id="imagesMultiUpload-1" data-cmd="imagesMultiUpload"></button>' }));
  await wait(40);
  assert.equal(doc.querySelectorAll('.lakomics-arca-pick').length, 1);
  w.close();
});

test('tablet package tabs preserve editor focus without intercepting sticker selection', () => {
  const w = world({ html: toolbarHtml }), doc = w.document;
  Object.defineProperty(w.navigator, 'maxTouchPoints', { value: 5 });
  const toolbar = w.LakomicsPickerToolbar.createToolbarButton({ doc, win: w });
  toolbar.start();
  doc.body.insertAdjacentHTML('beforeend', '<div class="fr-popup fr-active"><div class="arcaconPicker-wysiwyg"><div class="sidebar"><div class="package-item"><div class="package-thumbnail"></div></div></div><img class="thumbnail"></div></div>');
  doc.querySelector('.fr-element').focus();
  const down = selector => doc.querySelector(selector).dispatchEvent(new w.MouseEvent('mousedown', { bubbles: true, cancelable: true }));
  assert.equal(down('.package-thumbnail'), false);
  assert.equal(down('.thumbnail'), true);
  toolbar.stop();
  assert.equal(down('.package-thumbnail'), true);
  w.close();
});

test('the picker icon has readable contrast in both themes', async () => {
  const css = await readFile(new URL('../src/picker/button.css', import.meta.url), 'utf8');
  const light = css.match(/--lk-icon:(#[0-9a-f]{6})/i)[1], dark = css.match(/\[data-lk-theme="dark"\]\{--lk-icon:(#[0-9a-f]{6})/i)[1];
  const lum = hex => { const c = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255).map(v => v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * c[0] + .7152 * c[1] + .0722 * c[2]; };
  const ratio = (a, b) => (Math.max(lum(a), lum(b)) + .05) / (Math.min(lum(a), lum(b)) + .05);
  assert.ok(ratio(light, '#ffffff') >= 4.5, 'light icon on a white toolbar');
  assert.ok(ratio(dark, '#1f2021') >= 4.5, 'dark icon on a dark toolbar');
});

// ---- panel -------------------------------------------------------------------------------
const FOLDERS = [
  { id: 'f1', parentId: null, name: '캐릭터', path: ['캐릭터'], imageCount: 0, imageCountWithDescendants: 40 },
  { id: 'f2', parentId: 'f1', name: '아로나', path: ['캐릭터', '아로나'], imageCount: 40, imageCountWithDescendants: 40 },
  { id: 'f3', parentId: null, name: '빈 폴더', path: ['빈 폴더'], imageCount: 0, imageCountWithDescendants: 6 },
];
const item = n => ({ assetId: 'a' + n, width: 1536, height: 2048, byteSize: 1_468_006, mime: 'image/webp' });

function setup({ stored = {}, folders = FOLDERS, characters = [], batches = null, width = 1440, height = 768, formRight = 900 } = {}) {
  const w = world({ html: toolbarHtml, width }), doc = w.document;
  Object.defineProperty(w, 'innerHeight', { value: height, configurable: true });
  doc.querySelector('form').getBoundingClientRect = () => ({ left: 100, right: formRight - (doc.documentElement.classList.contains('lakomics-arca-picker-push') ? parseFloat(doc.documentElement.style.getPropertyValue('--lakomics-picker-width')) || 0 : 0), top: 0, bottom: 500, width: formRight - 100, height: 500 });
  const sent = [], store = { ...stored }; let nextBatch = 0;
  const behaviour = { folders: { ok: true, entries: folders, characters }, batch: null, original: null };
  const send = async message => {
    sent.push(message);
    if (message.type === 'picker:folders') return behaviour.folders;
    if (message.type === 'picker:batch') {
      if (behaviour.batch) return behaviour.batch(message);
      const list = batches ? batches[nextBatch++ % batches.length] : Array.from({ length: 18 }, (_, i) => item(nextBatch * 18 + i + 1));
      if (!batches) nextBatch++;
      return { ok: true, items: list.map(n => typeof n === 'number' ? item(n) : n), remaining: 100 };
    }
    if (message.type === 'picker:thumb') return behaviour.thumb ? behaviour.thumb(message) : { ok: true, mime: 'image/webp', base64: 'AAEC' };
    if (message.type === 'picker:original') return behaviour.original ? behaviour.original(message) : { ok: true, mime: 'image/png', size: 3, base64: 'AAEC' };
    return { ok: true };
  };
  const storage = { async get(keys) { return Object.fromEntries(keys.filter(k => k in store).map(k => [k, store[k]])); }, async set(v) { Object.assign(store, v); } };
  const results = []; const inserted = [];
  const editor = { available: () => true, remember() { return true; }, restore() { return true; } };
  const inserter = { async insertOne(file) { inserted.push(file.name); return results.length ? results.shift() : { ok: true }; } };
  const changes = [];
  const panel = w.LakomicsPickerPanel.createPanel({ doc, win: w, css: w.LakomicsPickerCss, send, storage, editor, inserter, detectTheme: w.LakomicsPickerToolbar.detectTheme, onOpenChange: open => changes.push(open), timers: { pause: async () => {} } });
  const q = (selector, root = panel.root) => root.querySelector(selector), qa = (selector, root = panel.root) => Array.from(root.querySelectorAll(selector));
  const key = (target, name, init = {}) => { const e = new w.KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true, composed: true, ...init }); target.dispatchEvent(e); return e; };
  return { w, doc, panel, sent, store, results, inserted, changes, behaviour, q, qa, key, editor };
}

test('selection numbers follow click order, renumber on removal and survive "다른 그림"', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } } });
  await f.panel.open(); await settle();
  const tile = n => f.q(`.tile[data-id="a${n}"]`);
  tile(5).click(); tile(2).click(); tile(9).click();
  assert.deepEqual(f.qa('.tile .num').map(n => n.textContent), ['2', '1', '3'].sort((a, b) => 0));
  assert.equal(tile(5).querySelector('.num').textContent, '1'); assert.equal(tile(2).querySelector('.num').textContent, '2'); assert.equal(tile(9).querySelector('.num').textContent, '3');
  assert.equal(tile(2).getAttribute('aria-description'), '2번째'); assert.equal(tile(2).getAttribute('aria-selected'), 'true');
  assert.equal(f.q('.tray').hidden, false); assert.equal(f.qa('.tray .t').length, 3);
  assert.equal(f.q('.btn.primary').textContent, '본문에 넣기 (3장)'); assert.equal(f.q('.btn.primary').disabled, false);
  tile(5).click();
  assert.equal(tile(2).querySelector('.num').textContent, '1'); assert.equal(tile(9).querySelector('.num').textContent, '2');
  // 다른 그림: the old grid stays until the new one is ready, seen ids are excluded, the tray keeps the selection.
  f.q('.foot .cbtn').click();
  assert.equal(f.q('.grid').inert, true, 'the old grid is inert while loading, not removed');
  await settle();
  const second = f.sent.filter(m => m.type === 'picker:batch')[1];
  assert.equal(second.exclude.length, 18); assert.ok(second.exclude.includes('a1'));
  assert.equal(f.qa('.tile').length, 18); assert.equal(f.q('.tile').dataset.id, 'a19');
  assert.deepEqual(f.qa('.tray .t').map(t => t.dataset.id), ['a2', 'a9']);
  assert.equal(f.q('.btn.primary').textContent, '본문에 넣기 (2장)');
  f.panel.destroy(); f.w.close();
});

test('quick insert sends only the tapped image, keeping a pending selection and the tablet sheet', async () => {
  const f = setup({ width: 674, height: 937, stored: { [VIEW]: { folderId: 'f2' } } });
  await f.panel.open();
  const [one, two] = f.qa('.tile');
  one.click();
  two.querySelector('.quick').click(); await settle();
  assert.deepEqual(f.inserted, ['lakomics-a2.png']);
  assert.deepEqual(plain(f.panel.selection.ids()), ['a1']);
  assert.equal(f.panel.state.sheetLevel, 'half');
  assert.ok(two.querySelector('.done'));
  f.results.push({ ok: false, reason: 'ignored' });
  two.querySelector('.quick').click(); await settle();
  assert.deepEqual(plain(f.panel.selection.ids()), ['a1', 'a2']);
  f.q('.jr.bad .cbtn').click(); await settle();
  assert.deepEqual(plain(f.panel.selection.ids()), ['a1']);
  assert.equal(f.q('.tray').hidden, false);
  f.panel.destroy(); f.w.close();
});

test('inserting keeps going after a failure; the failure stays selected in red and retries alone', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } }, batches: [[1, 2, 3, 4, 5, 6, 7, 8, 9]] });
  await f.panel.open(); await settle();
  for (const n of [3, 1, 2]) f.q(`.tile[data-id="a${n}"]`).click();
  f.results.push({ ok: true }, { ok: false, reason: 'editorTimeout' }, { ok: true });
  f.q('.btn.primary').click();
  assert.equal(f.q('.btn.primary').disabled, true, 'one job at a time');
  await wait(450); await settle();
  assert.deepEqual(f.inserted, ['lakomics-a3.webp'.replace('webp', 'png'), 'lakomics-a1.png', 'lakomics-a2.png']);
  assert.deepEqual(f.sent.filter(m => m.type === 'picker:original').map(m => m.assetId), ['a3', 'a1', 'a2'], 'originals are fetched one by one, only on insert');
  const rows = f.qa('.jr');
  assert.deepEqual(rows.map(r => r.className), ['jr ok', 'jr bad', 'jr ok']);
  assert.match(rows[1].textContent, /실패/); assert.match(rows[1].textContent, /시간 초과/);
  assert.equal(f.q('.slab .c').textContent, '본문에 넣기 3/3');
  assert.deepEqual(plain(f.panel.selection.ids()), ['a1'], 'only the failed picture stays selected');
  assert.equal(f.q('.tile[data-id="a1"] .num').className, 'num bad');
  assert.ok(f.q('.tile[data-id="a3"] .done')); assert.equal(f.q('.tile[data-id="a3"] .done').getAttribute('aria-label'), '넣음');
  assert.equal(f.q('.btn.primary').textContent, '본문에 넣기 (1장)');
  assert.equal(f.q('.job').hidden, false, 'the job list stays');
  assert.equal(f.panel.isOpen, true, 'the panel stays open after inserting');
  f.qa('.jr .cbtn')[0].click(); await wait(450); await settle();
  assert.deepEqual(f.inserted.slice(3), ['lakomics-a1.png']);
  assert.deepEqual(plain(f.panel.selection.ids()), []);
  assert.equal(f.q('.job').hidden, true);
  // selecting something new swaps the list for the tray
  f.q('.tile[data-id="a7"]').click();
  assert.equal(f.q('.job').hidden, true); assert.equal(f.q('.tray').hidden, false);
  f.panel.destroy(); f.w.close();
});

test('the stop button leaves the queued pictures selected', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } } });
  await f.panel.open(); await settle();
  for (const n of [1, 2, 3]) f.q(`.tile[data-id="a${n}"]`).click();
  f.behaviour.original = async () => { f.panel.jobs.stop(); return { ok: true, mime: 'image/png', size: 3, base64: 'AAEC' }; };
  f.q('.btn.primary').click(); await wait(450); await settle();
  assert.deepEqual(f.inserted, ['lakomics-a1.png']);
  assert.deepEqual(plain(f.panel.selection.ids()), ['a2', 'a3']);
  f.panel.destroy(); f.w.close();
});

test('a failed refresh keeps the old grid and offers 다시 시도', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } } });
  await f.panel.open(); await settle();
  // Consume the successful prefetch; the next prefetch fails silently.
  f.behaviour.batch = async () => ({ ok: false, kind: 'offline' });
  await f.panel.refresh(); await settle();
  const before = f.q('.tile').dataset.id;
  f.behaviour.batch = async () => ({ ok: false, kind: 'offline' });
  f.q('.foot .cbtn').click(); await settle();
  assert.equal(f.q('.tile').dataset.id, before); assert.equal(f.qa('.tile').length, 18);
  assert.equal(f.q('.note').hidden, false); assert.match(f.q('.note').textContent, /그림을 불러오지 못함/);
  assert.equal(f.q('.grid').inert, false);
  f.panel.destroy(); f.w.close();
});

test('keyboard: roving tile focus, space selects, reorder the tray, Esc closes innermost first', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } } });
  await f.panel.open(); await settle();
  const tiles = f.qa('.tile');
  assert.equal(tiles.filter(t => t.getAttribute('tabindex') === '0').length, 1);
  f.key(tiles[0], 'ArrowRight'); assert.equal(tiles[1].getAttribute('tabindex'), '0'); assert.equal(tiles[0].getAttribute('tabindex'), '-1');
  f.key(tiles[1], 'ArrowDown'); assert.equal(tiles[4].getAttribute('tabindex'), '0');
  f.key(tiles[4], 'End'); assert.equal(tiles[17].getAttribute('tabindex'), '0');
  f.key(tiles[17], 'Home');
  f.key(tiles[0], ' '); assert.equal(f.panel.selection.ids().length, 1);
  assert.equal(f.q('.tile .num').textContent, '1');
  f.key(f.q('.tray .t'), 'Delete'); assert.equal(f.panel.selection.size, 0);
  tiles[1].click(); tiles[2].click();
  f.key(f.q('.tray .t'), 'ArrowRight', { altKey: true });
  assert.deepEqual(plain(f.panel.selection.ids()), ['a3', 'a2']);
  assert.equal(tiles[2].querySelector('.num').textContent, '1');
  // popover
  f.q('.folder').click(); assert.ok(f.q('.pop'));
  f.key(f.q('.pop input'), 'Escape'); assert.equal(f.q('.pop'), null); assert.equal(f.panel.isOpen, true);
  f.key(tiles[0], 'Escape'); assert.equal(f.panel.isOpen, false);
  assert.deepEqual(f.changes, [true, false]);
  f.panel.destroy(); f.w.close();
});

test('page keys are not handled outside the panel and handled keys do not leak to the page', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } } });
  await f.panel.open(); await settle();
  let leaked = 0; f.doc.addEventListener('keydown', () => { leaked++; });
  f.key(f.qa('.tile')[0], ' '); assert.equal(leaked, 0);
  f.key(f.qa('.tile')[0], 'x'); assert.equal(leaked, 1, 'unhandled keys pass through untouched');
  f.panel.destroy(); f.w.close();
});

test('a missing editor disables inserting with a notice', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } } });
  await f.panel.open(); await settle();
  f.editor.available = () => false;
  f.q('.tile').click(); f.q('.btn.primary').click(); await settle();
  assert.match(f.q('.note').textContent, /본문 편집기를 찾지 못함/); assert.equal(f.inserted.length, 0);
  f.panel.destroy(); f.w.close();
});

test('the manifest wires the Arca page, the bridge, the shortcut and the loopback permission', async () => {
  const manifest = JSON.parse(await readFile(new URL('../manifest.json', import.meta.url), 'utf8'));
  const pages = manifest.content_scripts.filter(entry => entry.js?.some(path => path.startsWith('src/picker/')));
  assert.equal(pages.length, 2);
  for (const entry of pages) assert.deepEqual(entry.matches, ['https://arca.live/b/*/write*']);
  const bridge = pages.find(entry => entry.world === 'MAIN');
  assert.deepEqual(bridge.js, ['src/picker/page-bridge.js']);
  const isolated = pages.find(entry => entry.world !== 'MAIN');
  assert.deepEqual(isolated.js, ['src/picker/model.js', 'src/picker/insert.js', 'src/picker/toolbar.js', 'src/picker/panel-css.js', 'src/picker/panel.js', 'src/picker/content.js']);
  assert.deepEqual(isolated.css, ['src/picker/button.css']);
  assert.equal(manifest.commands['toggle-arca-picker'].suggested_key.default, 'Alt+Shift+L');
  assert.ok(manifest.host_permissions.includes('http://127.0.0.1:32145/*'));
  for (const entry of pages) for (const path of [...entry.js, ...(entry.css || [])]) await readFile(new URL('../' + path, import.meta.url));
  const background = await readFile(new URL('../src/background.js', import.meta.url), 'utf8');
  assert.match(background, /importScripts\("picker\/model\.js", "picker\/background\.js"\)/);
  assert.match(background, /startsWith\("picker:"\)\) return globalThis\.LakomicsPickerBackground\.handle/);
});

test('a remembered folder that disappeared on the PC sends the user back to the folder picker', async () => {
  const f = setup({ stored: { 'lakomics:picker:view:v1': { folderId: 'f2', includeDescendants: true } } });
  f.behaviour.batch = async () => ({ ok: false, kind: 'folderGone' });
  await f.panel.open(); await settle();
  assert.equal(f.q('.empty b').textContent, '폴더·캐릭터 선택'); assert.ok(f.q('.pop'));
  assert.equal(f.panel.state.folderId, null);
  f.panel.destroy(); f.w.close();
});

// ---- characters and groups ------------------------------------------------------------------
const SERIES_PATH = ['캐릭터', '아로나'];
const PEOPLE = [
  { kind: 'group', id: 'g1', name: '라플라스', seriesId: 'f2', seriesPath: SERIES_PATH, groupId: null, imageCount: 30 },
  { kind: 'character', id: 'c1', name: '라플라스 A', seriesId: 'f2', seriesPath: SERIES_PATH, groupId: 'g1', imageCount: 20 },
  { kind: 'character', id: 'c2', name: '호시노', seriesId: 'f2', seriesPath: SERIES_PATH, groupId: null, imageCount: 8 },
];
const VIEW = 'lakomics:picker:view:v1';
const batchesOf = f => f.sent.filter(m => m.type === 'picker:batch').map(plain);

test('search matches characters and groups by name and shows the series path as secondary text', async () => {
  const f = setup({ characters: PEOPLE });
  await f.panel.open(); await settle();
  const input = f.q('.pop input');
  input.value = '라플라스'; input.dispatchEvent(new f.w.Event('input'));
  assert.deepEqual(f.qa('.trow').map(r => `${r.dataset.kind}:${r.dataset.id}`), ['group:g1', 'character:c1']);
  assert.deepEqual(f.qa('.trow mark').map(m => m.textContent), ['라플라스', '라플라스']);
  assert.equal(f.q('.trow[data-id="g1"] .sec').textContent, '캐릭터 › 아로나');
  assert.equal(f.q('.trow[data-id="c1"] .sec').textContent, '캐릭터 › 아로나');
  assert.ok(f.qa('.trow').every(row => row.getAttribute('aria-level') === '1' && !row.hasAttribute('aria-expanded')));
  assert.equal(f.q('.trow .tw'), null);
  input.value = '호시노'; input.dispatchEvent(new f.w.Event('input'));
  assert.deepEqual(f.qa('.trow').map(r => r.dataset.id), ['c2']);
  input.value = '없는'; input.dispatchEvent(new f.w.Event('input'));
  assert.equal(f.q('.pop .none').textContent, '찾는 폴더·캐릭터가 없음');
  f.panel.destroy(); f.w.close();
});

for (const width of [1440, 800]) test(`search keyboard selection and reset at width ${width}`, async () => {
  const f = setup({ characters: PEOPLE, width, height: width === 800 ? 1200 : 768 });
  try {
    await f.panel.open(); await settle();
    const input = f.q('.pop input'), revealed = [];
    input.focus();
    f.w.HTMLElement.prototype.scrollIntoView = function () { revealed.push(this.dataset.id); };
    const search = value => { input.value = value; input.dispatchEvent(new f.w.Event('input')); };
    const cursor = () => f.q('.trow.kf')?.dataset.id;
    f.q('.trow[data-id="f1"] .tw').click();
    const treeBefore = f.qa('.trow').map(row => row.dataset.id);
    search('라플라스');
    assert.equal(cursor(), 'g1', 'first match starts highlighted');
    assert.equal(revealed.at(-1), 'g1', 'typing reveals the first result');
    f.key(input, 'ArrowUp'); assert.equal(cursor(), 'g1');
    assert.equal(f.key(input, 'ArrowDown').defaultPrevented, true);
    assert.equal(cursor(), 'c1'); assert.equal(revealed.at(-1), 'c1');
    const active = f.panel.root.getElementById(input.getAttribute('aria-activedescendant'));
    assert.equal(active.dataset.id, 'c1');
    assert.equal(active.getAttribute('aria-selected'), 'false');
    assert.ok(f.panel.root.getElementById(input.getAttribute('aria-controls')).contains(active));
    f.key(input, 'ArrowDown'); assert.equal(cursor(), 'c1');
    f.key(input, 'ArrowUp'); assert.equal(cursor(), 'g1');
    assert.equal(f.panel.root.activeElement, input, 'typing focus stays in the search box');
    search('');
    assert.deepEqual(f.qa('.trow').map(row => row.dataset.id), treeBefore, 'clearing restores the expanded tree');
    search('없는');
    assert.equal(input.hasAttribute('aria-activedescendant'), false);
    f.key(input, 'ArrowDown'); f.key(input, 'Enter');
    assert.ok(f.q('.pop')); assert.equal(batchesOf(f).length, 0);
    search('라플라스');
    f.key(input, 'Enter', { isComposing: true });
    assert.ok(f.q('.pop'), 'IME confirmation does not choose a result');
    f.key(input, 'Escape');
    assert.equal(f.q('.pop'), null); assert.equal(f.panel.isOpen, true);
    f.q('.folder').click();
    const nextInput = f.q('.pop input');
    nextInput.focus(); nextInput.value = '라플라스'; nextInput.dispatchEvent(new f.w.Event('input'));
    f.key(nextInput, 'Enter');
    assert.equal(f.panel.root.activeElement, f.q('.folder'), 'Enter returns focus before the batch resolves');
    await settle();
    assert.equal(f.panel.root.activeElement, f.q('.folder'));
    assert.equal(f.q('.pop'), null);
    assert.deepEqual(batchesOf(f)[0].scope, { kind: 'group', id: 'g1' }, 'Enter chooses the first match');
    f.q('.folder').click();
    const lastInput = f.q('.pop input');
    lastInput.focus(); lastInput.value = '라플라스'; lastInput.dispatchEvent(new f.w.Event('input'));
    f.key(lastInput, 'Process', { code: 'ArrowDown', keyCode: 229, isComposing: true });
    assert.ok(f.q('.trow.kf[data-id="c1"]'), 'an arrow pressed while Korean input is composing still moves the cursor');
    f.key(lastInput, 'ArrowUp'); f.key(lastInput, 'ArrowDown'); f.key(lastInput, 'Enter'); await settle();
    const keyboardRequest = batchesOf(f).at(-1);
    assert.deepEqual(keyboardRequest.scope, { kind: 'character', id: 'c1' });
    f.q('.folder').click();
    const clickInput = f.q('.pop input');
    clickInput.value = '라플라스'; clickInput.dispatchEvent(new f.w.Event('input'));
    f.q('.trow[data-id="c1"]').click(); await settle();
    const clickRequest = batchesOf(f).at(-1);
    assert.deepEqual(clickRequest.scope, keyboardRequest.scope, 'click and Enter choose the same scope');
    assert.equal(clickRequest.limit, keyboardRequest.limit);
    assert.equal(f.panel.state.scopeKind, 'character');
    assert.equal(f.q('.folder .leaf').textContent, '라플라스 A');
  } finally { f.panel.destroy(); f.w.close(); }
});

test('choosing a character loads its pictures by scope, names it in the header and hides the sub-folder switch', async () => {
  const f = setup({ characters: PEOPLE });
  await f.panel.open(); await settle();
  const input = f.q('.pop input');
  input.value = '호시노'; input.dispatchEvent(new f.w.Event('input'));
  f.q('.trow[data-id="c2"]').click(); await settle();
  assert.equal(f.q('.pop'), null);
  const request = batchesOf(f)[0];
  assert.deepEqual({ ...request, exclude: [...request.exclude] }, { type: 'picker:batch', scope: { kind: 'character', id: 'c2' }, exclude: [], limit: 18 });
  assert.equal('folderId' in request || 'includeDescendants' in request, false);
  assert.equal(f.qa('.tile').length, 18);
  assert.equal(f.q('.folder .par').textContent, '캐릭터 › 아로나 › '); assert.equal(f.q('.folder .leaf').textContent, '호시노');
  assert.equal(f.q('.folder .cnt').textContent, '8장', 'the character count, not a folder count');
  assert.equal(f.q('.lk-sub .scope').hidden, true, 'the sub-folder switch is hidden, not shown disabled');
  assert.equal(f.q('.folder .ic').firstElementChild.getAttribute('d'), f.w.LakomicsPickerPanel.icon(f.doc, 'character').firstElementChild.getAttribute('d'), 'the header icon is the character icon');
  assert.deepEqual(plain(f.store[VIEW]), { folderId: null, includeDescendants: true, order: 'random', panelWidth: 400, folded: false, scope: { kind: 'character', id: 'c2' } });
  assert.equal(f.panel.state.folderId, null);
  // the next "다른 그림" keeps asking for the same scope
  f.q('.foot .cbtn').click(); await settle();
  assert.deepEqual(batchesOf(f)[1].scope, { kind: 'character', id: 'c2' });
  assert.equal(batchesOf(f)[1].exclude.length, 18);
  // a group, then back to a folder: the switch returns and the request has the folder shape
  f.q('.folder').click();
  f.q('.pop input').value = '라플라스'; f.q('.pop input').dispatchEvent(new f.w.Event('input'));
  f.q('.trow[data-id="g1"]').click(); await settle();
  assert.deepEqual(batchesOf(f).find(m => m.scope?.kind === 'group').scope, { kind: 'group', id: 'g1' });
  assert.equal(f.q('.folder .leaf').textContent, '라플라스'); assert.equal(f.q('.folder .cnt').textContent, '30장'); assert.equal(f.q('.lk-sub .scope').hidden, true);
  f.q('.folder').click();
  f.q('.pop input').value = '아로나'; f.q('.pop input').dispatchEvent(new f.w.Event('input'));
  f.q('.trow[data-id="f2"]').click(); await settle();
  const folderRequest = batchesOf(f).find(m => m.folderId === "f2");
  assert.equal(folderRequest.folderId, 'f2'); assert.equal(folderRequest.includeDescendants, true); assert.equal('scope' in folderRequest, false);
  assert.equal(f.q('.lk-sub .scope').hidden, false); assert.equal(f.q('.folder .cnt').textContent, '40장');
  assert.deepEqual(plain(f.store[VIEW]), { folderId: 'f2', includeDescendants: true, order: 'random', panelWidth: 400, folded: false });
  f.panel.destroy(); f.w.close();
});

test('a remembered character that is gone on the PC sends the user back to the picker', async () => {
  const missing = setup({ characters: PEOPLE, stored: { [VIEW]: { scope: { kind: 'character', id: 'zz' }, includeDescendants: true } } });
  await missing.panel.open(); await settle();
  assert.equal(batchesOf(missing).length, 1, 'remembered scope starts in parallel; its result is discarded when absent from folders');
  assert.equal(missing.q('.empty b').textContent, '폴더·캐릭터 선택'); assert.ok(missing.q('.pop'));
  missing.panel.destroy(); missing.w.close();
  const f = setup({ characters: PEOPLE, stored: { [VIEW]: { scope: { kind: 'character', id: 'c2' }, includeDescendants: true } } });
  f.behaviour.batch = async () => ({ ok: false, kind: 'scopeGone' });
  await f.panel.open(); await settle();
  assert.equal(f.q('.empty b').textContent, '폴더·캐릭터 선택'); assert.match(f.q('.empty small').textContent, /캐릭터·그룹/);
  assert.ok(f.q('.pop')); assert.equal(f.panel.state.scopeId, null); assert.equal(f.panel.state.folderId, null);
  assert.equal(f.q('.lk-sub .scope').hidden, false, 'with nothing chosen the switch is back');
  f.panel.destroy(); f.w.close();
});



test('newest uses inline thumbnails, reuses prefetch and appends without replacing tiles until end', async () => {
  const f = setup({ stored: { [VIEW]: { folderId: 'f2', order: 'newest' } } });
  f.behaviour.batch = async request => ({ ok: true, nextOffset: request.offset === 0 ? 18 : null,
    items: Array.from({ length: request.offset === 0 ? 18 : 2 }, (_, i) => ({ ...item(request.offset + i + 1), thumbMime: 'image/webp', thumbBase64: 'AAEC' })) });
  await f.panel.open(); await settle();
  assert.equal(f.sent.filter(m => m.type === 'picker:thumb').length, 0);
  assert.deepEqual(batchesOf(f).map(m => m.offset), [0, 18]);
  assert.equal(f.panel.seen.size, 18, 'prefetch is not seen before display');
  const first = f.q('.tile'); first.click(); first.focus();
  assert.match(f.q('.foot .cbtn').textContent, /새로고침/);
  const grid = f.q('.grid');
  Object.defineProperties(grid, { clientHeight: { value: 400 }, scrollHeight: { value: 700 } });
  grid.scrollTop = 250; grid.dispatchEvent(new f.w.Event('scroll')); await settle();
  assert.equal(f.qa('.tile').length, 20); assert.equal(f.q('.tile'), first);
  assert.equal(f.panel.root.activeElement, first); assert.equal(first.getAttribute('aria-selected'), 'true');
  assert.equal(batchesOf(f).length, 2, 'prepared next page is reused');
  assert.equal(f.q('.foot .cbtn').disabled, false); assert.match(f.q('.cnt').textContent, / · 끝$/);
  assert.equal(f.panel.state.batch.length, 20);
  f.panel.destroy(); f.w.close();
});

test('order radios persist arrow-key changes and keep the old grid until ready', async () => {
  const f = setup({ stored: { [VIEW]: { folderId: 'f2' } } });
  await f.panel.open(); await settle();
  const first = f.q('.tile'); let answer;
  f.behaviour.batch = () => new Promise(resolve => { answer = resolve; });
  f.key(f.q('[data-order="random"]'), 'ArrowRight');
  assert.equal(f.q('.tile'), first); assert.equal(f.q('[data-order="newest"]').getAttribute('aria-checked'), 'true');
  assert.equal(f.store[VIEW].order, 'newest');
  answer({ ok: true, items: [{ ...item(99), thumbBase64: 'AAEC' }], nextOffset: null }); await settle();
  assert.equal(f.qa('.tile').length, 1); assert.equal(f.q('.tile').dataset.id, 'a99');
  f.panel.destroy(); f.w.close();
});



test('discarding an in-flight prefetch preserves thumbnails of the replacement scope', async () => {
  const f = setup({ stored: { [VIEW]: { folderId: 'f2' } } });
  const pending = new Map(), revoked = new Set();
  f.w.URL.revokeObjectURL = url => revoked.add(url);
  f.behaviour.thumb = async request => {
    if (['a19', 'a37'].includes(request.assetId)) await new Promise(resolve => pending.set(request.assetId, resolve));
    return { ok: true, mime: 'image/webp', base64: 'AAEC' };
  };
  await f.panel.open(); await settle();
  assert.ok(pending.has('a19'));
  f.q('.folder').click(); f.q('.trow[data-id="f3"]').click(); await settle();
  assert.ok(pending.has('a37'));
  pending.get('a19')(); await settle();
  pending.get('a37')(); await settle();
  assert.equal(f.q('.tile').dataset.id, 'a37');
  assert.ok(f.qa('.tile img').every(img => !revoked.has(img.src)));
  f.panel.destroy(); f.w.close();
});

// jsdom has no layout. Model only the scroller's available height and rendered rows;
// the panel still owns column selection, paging, request sizes and focus behavior.
function gridGeometry(f, initialHeight) {
  let height = initialHeight;
  const proto = f.w.HTMLElement.prototype;
  const originalHeight = Object.getOwnPropertyDescriptor(f.w.Element.prototype, 'clientHeight').get;
  const originalScroll = Object.getOwnPropertyDescriptor(f.w.Element.prototype, 'scrollHeight').get;
  Object.defineProperty(proto, 'clientHeight', { configurable: true, get() {
    return this.matches('.grid,.body') ? height : originalHeight.call(this);
  } });
  Object.defineProperty(proto, 'scrollHeight', { configurable: true, get() {
    if (!this.matches('.grid')) return originalScroll.call(this);
    const { width, columns } = f.panel.state;
    return Math.ceil(this.querySelectorAll('.tile').length / columns) * ((width - 2 * (columns - 1)) / columns + 2);
  } });
  return value => { height = value; f.w.dispatchEvent(new f.w.Event('resize')); };
}

test('fold preserves picks, rail thumbs unfold and focus, and the folded state is remembered', async () => {
  const f = setup({ stored: { [VIEW]: { folderId: 'f2', panelWidth: 420 } } });
  Object.defineProperty(f.w, 'innerHeight', { value: 300, configurable: true });
  await f.panel.open();
  f.qa('.tile').slice(0, 7).forEach(tile => tile.click());
  f.q('.lk-head [aria-label="접기"]').click();
  assert.equal(f.panel.state.folded, true); assert.equal(f.q('.lk').inert, true);
  assert.equal(f.q('.rail-count').textContent, '7장');
  assert.equal(f.qa('.rail-thumb').length, 2); assert.equal(f.q('.rail-more').textContent, '+5');
  assert.equal(f.q('.rail .primary').disabled, false);
  f.qa('.rail-thumb')[1].click();
  assert.equal(f.panel.state.folded, false); assert.equal(f.panel.root.activeElement.dataset.id, 'a2');
  assert.equal(f.panel.selection.size, 7);
  f.q('.lk-head [aria-label="접기"]').click(); f.panel.close({ animate: false });
  await f.panel.open(); assert.equal(f.panel.state.folded, true);
  const g = setup({ stored: plain(f.store) }); await g.panel.open();
  assert.equal(g.panel.state.folded, true); assert.equal(g.panel.state.panelWidth, 420);
  assert.equal(g.q('.rail .primary').disabled, true);
  f.q('.rail-thumb').click();
  assert.equal(f.panel.state.folded, false);
  f.panel.destroy(); g.panel.destroy(); f.w.close(); g.w.close();
});

test('content routes the shortcut to folding while the pressed toolbar button closes the rail', async () => {
  const w = world({ html: toolbarHtml }); w.__LAKOMICS_TEST__ = true;
  w.eval(await readFile(new URL('../src/picker/content.js', import.meta.url), 'utf8'));
  let command;
  const runtime = {
    onMessage: { addListener(listener) { command = listener; } },
    sendMessage(message, reply) {
      if (message.type === 'picker:folders') reply({ ok: true, entries: FOLDERS });
      else if (message.type === 'picker:batch') reply({ ok: true, items: [{ ...item(1), thumbBase64: 'AAEC' }] });
      else reply({ ok: true });
    },
  };
  const storage = { async get() { return { [VIEW]: { folderId: 'f2' } }; } };
  const app = w.LakomicsPickerContent.start({ doc: w.document, win: w, runtime, storage });
  command({ type: 'picker:toggle' }); await settle();
  assert.equal(app.panel.isOpen, true); assert.equal(app.toolbar.button.getAttribute('aria-pressed'), 'true');
  command({ type: 'picker:toggle' }); assert.equal(app.panel.state.folded, true);
  assert.equal(app.toolbar.button.getAttribute('aria-pressed'), 'true');
  app.toolbar.button.click();
  assert.equal(app.panel.isOpen, false); assert.equal(app.toolbar.button.getAttribute('aria-pressed'), 'false');
  app.panel.destroy(); app.toolbar.stop(); w.close();
});

test('rail insert uses the same jobs, reports progress and unfolds on any failure', async () => {
  const f = setup({ stored: { [VIEW]: { folderId: 'f2' } } });
  await f.panel.open();
  f.qa('.tile').slice(0, 2).forEach(tile => tile.click()); f.q('.lk-head [aria-label="접기"]').click();
  const replies = [];
  f.behaviour.original = () => new Promise(resolve => replies.push(resolve));
  f.q('.rail .primary').click();
  assert.equal(f.q('.rail .primary').disabled, true); assert.equal(f.q('.rail-count').textContent, '0/2');
  replies.shift()({ ok: true, mime: 'image/png', base64: 'AAEC' }); await settle();
  assert.equal(f.q('.rail-count').textContent, '1/2'); assert.equal(f.panel.state.folded, true);
  replies.shift()({ ok: false, kind: 'missing' }); await settle();
  assert.equal(f.panel.state.folded, false); assert.equal(f.q('.job').hidden, false);
  assert.equal(f.qa('.jr.bad').length, 1); assert.equal(f.inserted.length, 1);
  assert.deepEqual(plain(f.panel.selection.ids()), ['a2']);
  f.panel.destroy(); f.w.close();
});

test('newest automatic fill stops at the end or 240 items', async () => {
  for (const end of [20, 1000]) {
    const f = setup({ stored: { [VIEW]: { folderId: 'f2', order: 'newest', panelWidth: 300 } } }); gridGeometry(f, 10000);
    f.behaviour.batch = async request => {
      const count = Math.min(18, end - request.offset);
      return { ok: true, nextOffset: request.offset + count < end ? request.offset + count : null,
        items: Array.from({ length: count }, (_, i) => ({ ...item(request.offset + i + 1), thumbBase64: 'AAEC' })) };
    };
    await f.panel.open(); await wait(150); await settle();
    assert.equal(f.panel.state.batch.length, Math.min(end, 240));
    assert.equal(f.q('.foot .cbtn').disabled, false, 'refresh stays available at the end');
    f.panel.destroy(); f.w.close();
  }
});

test('newest refresh and R restart at offset zero, jump to top and retain the old grid until ready', async () => {
  const f = setup({ stored: { [VIEW]: { folderId: 'f2', order: 'newest' } } });
  f.behaviour.batch = async request => ({ ok: true, nextOffset: 18,
    items: Array.from({ length: 18 }, (_, i) => ({ ...item(request.offset + i + 1), thumbBase64: 'AAEC' })) });
  await f.panel.open(); await settle();
  const grid = f.q('.grid'), first = f.q('.tile'); grid.scrollTop = 300;
  let reply; f.behaviour.batch = () => new Promise(resolve => { reply = resolve; });
  f.q('.foot .cbtn').click(); await settle();
  assert.equal(grid.scrollTop, 0); assert.equal(f.q('.tile'), first); assert.equal(grid.inert, true);
  assert.equal(batchesOf(f).at(-1).offset, 0);
  reply({ ok: true, items: [{ ...item(99), thumbBase64: 'AAEC' }], nextOffset: null }); await settle();
  assert.equal(f.q('.tile').dataset.id, 'a99');
  f.key(f.q('.tile'), 'R'); await settle(); assert.equal(batchesOf(f).at(-1).offset, 0);
  reply({ ok: true, items: [{ ...item(100), thumbBase64: 'AAEC' }], nextOffset: null }); await settle();
  assert.equal(f.q('.tile').dataset.id, 'a100'); assert.match(f.q('.foot .cbtn').textContent, /새로고침/);
  f.panel.destroy(); f.w.close();
});

function rotate(f, width, height) {
  Object.defineProperties(f.w, { innerWidth: { value: width, configurable: true }, innerHeight: { value: height, configurable: true } });
  f.w.dispatchEvent(new f.w.Event('resize'));
}
function touch(f, target, type, x, y, time) {
  const event = new f.w.Event(type, { bubbles: true, cancelable: true });
  Object.defineProperties(event, { touches: { value: type === 'touchend' ? [] : [{ clientX: x, clientY: y }] }, timeStamp: { value: time } });
  target.dispatchEvent(event);
}
function dragSheet(f, delta, duration = 1000) {
  const handle = f.q('.sheet-handle');
  touch(f, handle, 'touchstart', 200, 200, 0);
  touch(f, handle, 'touchmove', 200, 200 - delta, duration);
  touch(f, handle, 'touchend', 200, 200 - delta, duration + 1);
}

test('sheet handle snaps, scrim returns full to half, bar drag closes keeping picks', async () => {
  const f = setup({ width: 674, height: 1078, stored: { [VIEW]: { folderId: 'f2' } } }); await f.panel.open();
  f.q('.tile').click(); dragSheet(f, 400); await wait(1);
  assert.equal(f.panel.state.sheetLevel, 'full');
  f.q('.sheet-scrim').click(); assert.equal(f.panel.state.sheetLevel, 'half');
  f.q('.sheet-handle').click(); assert.equal(f.panel.state.sheetLevel, 'bar');
  assert.equal(f.store[VIEW].folded, true);
  dragSheet(f, -60); assert.equal(f.panel.isOpen, false); assert.equal(f.panel.selection.size, 1);
  await f.panel.open(); assert.equal(f.panel.state.sheetLevel, 'bar');
  f.q('.rail').click(); assert.equal(f.panel.state.sheetLevel, 'half');
  f.panel.destroy(); f.w.close();
});

for (const shrinkWindow of [false, true]) for (const level of ['half', 'full']) test(`sheet search keeps focus through keyboard resize (${level}, window shrink: ${shrinkWindow})`, async () => {
  const f = setup({ width: 674, height: 1078, stored: { [VIEW]: { folderId: 'f2' } } });
  const vv = new f.w.EventTarget(); Object.assign(vv, { height: 1078, offsetTop: 0 });
  Object.defineProperty(f.w, 'visualViewport', { value: vv });
  const resize = async height => {
    if (shrinkWindow) rotate(f, 674, height);
    vv.height = height; vv.dispatchEvent(new f.w.Event('resize'));
    await wait(40);
  };
  try {
    await f.panel.open();
    if (level === 'full') dragSheet(f, 400);
    const normalHeight = f.panel.state.sheetHeight;
    f.q('.folder').click();
    const popover = f.q('.pop'), input = f.q('.pop input');
    assert.notEqual(f.panel.root.activeElement, input, 'browsing folders does not summon the keyboard');
    input.focus();
    for (let cycle = 0; cycle < 2; cycle++) {
      await resize(500);
      assert.equal(f.panel.state.keyboard, true);
      assert.equal(f.panel.state.sheet, true);
      assert.equal(f.panel.state.sheetLevel, level);
      assert.equal(f.panel.state.folded, false);
      assert.equal(f.q('.lk').inert, false);
      assert.equal(f.q('.pop'), popover);
      assert.equal(f.panel.root.activeElement, input);
      assert.ok(f.panel.state.sheetHeight <= vv.height, 'sheet fits above the keyboard');
      input.value = '아로'; input.dispatchEvent(new f.w.Event('input'));
      assert.deepEqual(f.qa('.trow').map(row => row.dataset.id), ['f2']);
      await resize(1078);
      assert.equal(f.panel.state.keyboard, false);
      assert.equal(f.panel.state.sheetHeight, normalHeight);
      assert.equal(f.q('.pop'), popover, 'dismissing the keyboard keeps search open');
      assert.equal(f.panel.root.activeElement, input);
    }
    await resize(500);
    input.value = '빈'; input.dispatchEvent(new f.w.Event('input'));
    f.q('.trow[data-id="f3"]').click(); await settle();
    assert.equal(f.q('.pop'), null);
    assert.equal(f.panel.state.folderId, 'f3');
    await resize(1078);
    assert.equal(f.panel.state.sheetLevel, level);
    assert.equal(f.panel.state.sheetHeight, normalHeight);
    f.q('.folder').click(); f.q('.pop input').focus();
    await resize(500);
    f.q('.sheet-handle').click();
    assert.equal(f.q('.pop'), null, 'explicit sheet changes still close search');
    assert.equal(f.panel.state.sheetLevel, 'bar');
    await resize(1078);
    assert.equal(f.panel.state.sheetLevel, 'bar');
  } finally { f.panel.destroy(); f.w.close(); }
});

test('portrait insert drops to bar on complete success and raises job rows on failure', async () => {
  for (const failed of [false, true]) {
    const f = setup({ width: 674, height: 1078, stored: { [VIEW]: { folderId: 'f2' } } }); await f.panel.open();
    f.qa('.tile').slice(0, 2).forEach(tile => tile.click());
    if (failed) f.results.push({ ok: true }, { ok: false, reason: 'ignored' });
    await f.panel.insert();
    assert.equal(f.panel.state.sheetLevel, failed ? 'half' : 'bar');
    assert.equal(f.panel.selection.size, failed ? 1 : 0);
    if (failed) assert.equal(f.qa('.jr.bad').length, 1);
    f.panel.destroy(); f.w.close();
  }
});

test('portrait remembers caret, scrolls by its overlap and draws marker only while unfocused', async () => {
  const f = setup({ width: 674, height: 1078, stored: { [VIEW]: { folderId: 'f2' } } });
  const field = f.doc.querySelector('.fr-element'); field.tabIndex = 0;
  let scroll = 0; Object.defineProperty(f.w, 'scrollY', { get: () => scroll });
  f.w.scrollTo = ({ top }) => { scroll = top; };
  f.editor.find = () => field;
  f.editor.caretRect = () => ({ left: 100, top: 580 - scroll, bottom: 600 - scroll, height: 20 });
  field.focus(); await f.panel.open({ focus: false }); await wait(250);
  assert.equal(scroll, 139); assert.equal(f.q('.remembered-caret').hidden, true);
  field.blur(); await wait(5); assert.equal(f.q('.remembered-caret').hidden, false);
  const before = scroll; dragSheet(f, 400); await wait(240); assert.equal(scroll, before, 'full height does not scroll');
  f.panel.destroy(); f.w.close();
});

test('bar insert retains editor focus above the keyboard and reports progress', async () => {
  const f = setup({ width: 674, height: 1078, stored: { [VIEW]: { folderId: 'f2' } } });
  const vv = new f.w.EventTarget(); Object.assign(vv, { height: 1078, offsetTop: 0 });
  Object.defineProperty(f.w, 'visualViewport', { value: vv });
  await f.panel.open(); f.qa('.tile').slice(0, 2).forEach(tile => tile.click());
  const field = f.doc.querySelector('.fr-element'); field.tabIndex = 0; field.focus();
  let scroll = 0; Object.defineProperty(f.w, 'scrollY', { get: () => scroll });
  f.w.scrollTo = ({ top }) => { scroll = top; };
  f.editor.caretRect = () => ({ left: 100, top: 580 - scroll, bottom: 600 - scroll, height: 20 });
  vv.height = 650; vv.offsetTop = 20; vv.dispatchEvent(new f.w.Event('resize'));
  assert.equal(Number.parseFloat(f.panel.host.style.bottom), 408);
  const down = new f.w.MouseEvent('mousedown', { bubbles: true, cancelable: true }); f.q('.rail .primary').dispatchEvent(down);
  assert.equal(down.defaultPrevented, true); assert.equal(f.doc.activeElement, field);
  const replies = []; f.behaviour.original = () => new Promise(resolve => replies.push(resolve));
  const pending = f.panel.insert(); assert.equal(f.q('.rail-count').textContent, '0/2');
  replies.shift()({ ok: true, mime: 'image/png', base64: 'AAEC' }); await settle();
  assert.equal(f.q('.rail-count').textContent, '1/2');
  replies.shift()({ ok: true, mime: 'image/png', base64: 'AAEC' }); await pending;
  assert.equal(f.panel.state.sheetLevel, 'bar'); assert.equal(f.panel.state.keyboard, true); assert.equal(f.doc.activeElement, field);
  await wait(240); assert.equal(scroll, 26, 'caret is revealed above the bar and keyboard together');
  vv.height = 1078; vv.offsetTop = 0; vv.dispatchEvent(new f.w.Event('resize'));
  assert.equal(f.panel.state.sheetLevel, 'bar', 'successful insert cancels keyboard restore');
  f.panel.destroy(); f.w.close();
});
