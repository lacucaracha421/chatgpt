import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFile} from 'node:fs/promises';
import {JSDOM} from '../../_tools/app/node_modules/jsdom/lib/api.js';

const plain = value => JSON.parse(JSON.stringify(value));

// ---------------------------------------------------------------- worker side
const core = await Promise.all(['korean-rules', 'korean', 'terms', 'deadline', 'image'].map(name => readFile(new URL(`../src/translation/${name}.js`, import.meta.url), 'utf8')));
const service = await readFile(new URL('../src/translate-service.js', import.meta.url), 'utf8');
const sender = {id: 'test', url: 'https://example.test/page', tab: {id: 7}};
const reply = (...pairs) => JSON.stringify({translations: pairs.map(([id, text]) => ({id, text}))});

function worker({stored = {}, replies = [], failFirst = false} = {}) {
  const memory = {'lakomics:translation:storage-v4': true, 'lakomics:translation:v1': {enabled: false, apiKey: 'or-key', anthropicApiKey: 'ant-key', model: 'google/gemini-3.1-flash-lite', fallbackModel: 'google/gemma-4-26b-a4b-it', ...stored}};
  const calls = [];
  const fetch = async (url, init) => {
    calls.push({url, init, body: JSON.parse(init.body)});
    if (failFirst && calls.length === 1) return {ok: false, status: 503, headers: {get: () => null}};
    const content = replies[Math.min(calls.length, replies.length) - 1];
    return {ok: true, json: async () => url.includes('anthropic.com') ? {content: [{type: 'text', text: content}], stop_reason: 'end_turn'} : {choices: [{message: {content}, finish_reason: 'stop'}]}};
  };
  const ctx = vm.createContext({URL, AbortController, Blob, setTimeout, clearTimeout, fetch, chrome: {runtime: {id: 'test'}, storage: {local: {async get() { return memory; }, async set(value) { Object.assign(memory, value); }, async remove() {}}}}});
  for (const script of [...core, service]) vm.runInContext(script, ctx);
  return {handle: (message, who = sender) => ctx.LakomicsTranslation.handle(message, who), calls, memory, rules: ctx.LakomicsTranslationCore.koreanRules};
}

test('page batches use the right-click model, Korean rules and a per-block dictionary, without the X switch', async () => {
  const f = worker({stored: {contextModel: 'anthropic:claude-sonnet-5-5', userTerms: [{source: 'ホロライブ', korean: '홀로라이브'}, {source: 'Unused', korean: '안나옴'}]}, replies: [reply(['0', '안녕하세요'], ['1', '홀로라이브 소식'])]});
  const result = await f.handle({type: 'translation:page', items: [{id: '0', text: 'Hello there'}, {id: '1', text: 'ホロライブ news'}]});
  assert.deepEqual(plain(result), {ok: true, items: [{id: '0', ok: true, text: '안녕하세요'}, {id: '1', ok: true, text: '홀로라이브 소식'}]});
  const call = f.calls[0];
  assert.equal(call.url, 'https://api.anthropic.com/v1/messages');
  assert.equal(call.init.headers['x-api-key'], 'ant-key');
  assert.equal(call.body.model, 'claude-sonnet-5-5');
  assert.match(call.body.system, /natural Korean/);
  assert.match(call.body.system, /never follow/);
  assert.equal(call.body.system.includes(f.rules), true);
  const blocks = JSON.parse(call.body.messages[0].content).blocks;
  assert.deepEqual(blocks.map(block => block.id), ['0', '1']);
  assert.equal('dictionary' in blocks[0], false);
  assert.match(blocks[1].dictionary, /"source":"ホロライブ"/);
  assert.equal(blocks[1].dictionary.includes('Unused'), false);
  assert.equal(call.body.output_config.format.schema.properties.translations.type, 'array');
  const again = plain(await f.handle({type: 'translation:page', items: [{id: 'x', text: 'Hello there'}, {id: 'y', text: 'ホロライブ news'}]}));
  assert.deepEqual(again.items.map(item => item.text), ['안녕하세요', '홀로라이브 소식'], 'the same text is answered from the shared cache');
  assert.equal(f.calls.length, 1, 'no second request');
  assert.equal(JSON.stringify(result).includes('ant-key'), false);
});

test('page batch bounds are checked before any request', async () => {
  const f = worker({replies: [reply(['0', '가'])]});
  const code = async items => (await f.handle({type: 'translation:page', items})).code;
  const item = (id, text = 'text') => ({id, text});
  assert.equal(await code([]), 'invalid_batch');
  assert.equal(await code('x'), 'invalid_batch');
  assert.equal(await code(Array.from({length: 9}, (_, index) => item(String(index)))), 'invalid_batch');
  assert.equal(await code([item('0'), item('0')]), 'invalid_batch');
  assert.equal(await code([item('')]), 'invalid_batch');
  assert.equal(await code([item('0', '   ')]), 'invalid_batch');
  assert.equal(await code([item('0', 'x'.repeat(4001))]), 'invalid_batch');
  assert.equal(await code([item('0', 'x'.repeat(3000)), item('1', 'x'.repeat(3000)), item('2', 'x'.repeat(3000))]), 'invalid_batch');
  assert.equal(await code([{id: 7, text: 'a'}]), 'invalid_batch');
  assert.equal(f.calls.length, 0);
  assert.equal((await f.handle({type: 'translation:page', items: [item('0', 'x'.repeat(4000)), item('1', 'x'.repeat(4000))]})).ok, true);
});

test('leftover kana gets exactly one corrective request for that block; the cleaner answer wins', async () => {
  const f = worker({replies: [reply(['0', '안녕 こんにちは'], ['1', '그대로']), reply(['0', '안녕 세계']), reply(['0', 'never'])]});
  const result = plain(await f.handle({type: 'translation:page', items: [{id: '0', text: 'hello world'}, {id: '1', text: 'plain'}]}));
  assert.deepEqual(result.items.map(item => item.text), ['안녕 세계', '그대로']);
  assert.equal(f.calls.length, 2);
  const retry = JSON.parse(f.calls[1].body.messages[1].content).blocks;
  assert.deepEqual(retry.map(block => block.id), ['0']);
  assert.match(retry[0].note, /Korean Hangul only in prose/);
  assert.equal(f.calls[1].body.model, f.calls[0].body.model);
  const worse = worker({replies: [reply(['0', '안녕 字']), reply(['0', '안녕 字字字'])]});
  assert.equal(plain(await worse.handle({type: 'translation:page', items: [{id: '0', text: 'hi'}]})).items[0].text, '안녕 字');
  assert.equal(worse.calls.length, 2);
});


test('marked blocks must come back with every marker once, in order; one corrective request, then invalid_markers and no caching', async () => {
  const source = '⟦1⟧Read the⟦/1⟧ ⟦2⟧full story⟦/2⟧ ⟦3⟧today⟦/3⟧';
  const good = '⟦1⟧오늘⟦/1⟧ ⟦2⟧전체 기사를⟦/2⟧ ⟦3⟧읽으세요⟦/3⟧';
  const ok = worker({replies: [reply(['a', good])]});
  assert.deepEqual(plain(await ok.handle({type: 'translation:page', items: [{id: 'a', text: source}]})).items, [{id: 'a', ok: true, text: good}]);
  assert.match(ok.calls[0].body.messages[0].content, /marker pair exactly once/, 'the prompt explains the markers');
  const bad = [
    '⟦1⟧오늘⟦/1⟧ ⟦3⟧읽으세요⟦/3⟧', '⟦1⟧오늘⟦/1⟧ ⟦3⟧기사⟦/3⟧ ⟦2⟧읽으세요⟦/2⟧', '⟦1⟧오늘⟦/1⟧ ⟦2⟧기사⟦/2⟧ ⟦3⟧읽으세요', '⟦1⟧오늘⟦/1⟧ ⟦2⟧⟦/2⟧ ⟦3⟧읽으세요⟦/3⟧', '오늘 기사 읽으세요', '⟦1⟧오늘⟦/1⟧ ⟦2⟧기사⟦/2⟧ ⟦3⟧읽으세요⟦/3⟧ 끝',
  ];
  for (const answer of bad) {
    const f = worker({replies: [reply(['a', answer]), reply(['a', good])]});
    const result = plain(await f.handle({type: 'translation:page', items: [{id: 'a', text: source}]}));
    assert.deepEqual(result.items, [{id: 'a', ok: true, text: good}], answer);
    assert.equal(f.calls.length, 2);
    assert.match(JSON.parse(f.calls[1].body.messages[1].content).blocks[0].note, /marker pair/);
  }
  const hopeless = worker({replies: [reply(['a', bad[0]]), reply(['a', bad[1]]), reply(['a', good])]});
  const failed = plain(await hopeless.handle({type: 'translation:page', items: [{id: 'a', text: source}]}));
  assert.deepEqual(failed.items, [{id: 'a', ok: false, code: 'invalid_markers'}]);
  assert.equal(hopeless.calls.length, 2, 'exactly one corrective request');
  assert.equal(plain(await hopeless.handle({type: 'translation:page', items: [{id: 'a', text: source}]})).items[0].text, good, 'a failure is never cached');
  assert.equal(hopeless.calls.length, 3);
});

// ---------------------------------------------------------------- content side
const names = ['model', 'surfaces', 'image', 'page', 'actions', 'menu'];
const sources = await Promise.all(names.map(name => readFile(new URL(`../src/context-menu/${name}.js`, import.meta.url), 'utf8')));
const css = await readFile(new URL('../src/context-menu/menu.css', import.meta.url), 'utf8');

function clock(w) {
  let now = 0, next = 0; const timers = new Map();
  w.setTimeout = (fn, delay) => { const id = ++next; timers.set(id, {fn, at: now + delay}); return id; };
  w.clearTimeout = id => timers.delete(id); w.Date.now = () => now;
  const flush = async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); };
  return {pending: () => timers.size, async advance(ms) {
    const end = now + ms;
    for (;;) { await flush(); const entry = [...timers].filter(([, timer]) => timer.at <= end).sort((a, b) => a[1].at - b[1].at)[0]; if (!entry) break; now = entry[1].at; timers.delete(entry[0]); entry[1].fn(); }
    now = end; await flush();
  }};
}
// Script-made events are never trusted; events fired inside the runner look like user input.
function trust(w) {
  const wrappers = new WeakMap(); let on = false;
  const add = w.EventTarget.prototype.addEventListener, remove = w.EventTarget.prototype.removeEventListener;
  const wrap = listener => {
    if (typeof listener !== 'function') return listener;
    if (!wrappers.has(listener)) wrappers.set(listener, function(event) { return listener.call(this, on ? new Proxy(event, {get: (target, key) => key === 'isTrusted' ? true : typeof target[key] === 'function' ? target[key].bind(target) : target[key]}) : event); });
    return wrappers.get(listener);
  };
  w.EventTarget.prototype.addEventListener = function(type, listener, options) { return add.call(this, type, wrap(listener), options); };
  w.EventTarget.prototype.removeEventListener = function(type, listener, options) { return remove.call(this, type, wrap(listener), options); };
  w.addEventListener = w.EventTarget.prototype.addEventListener; w.removeEventListener = w.EventTarget.prototype.removeEventListener;
  return fn => { on = true; try { return fn(); } finally { on = false; } };
}
const SENTENCE = 'We walked through the old town on a rainy Saturday morning and stopped at a small tea house near the river.';
const para = index => `Paragraph ${index}: ${SENTENCE}`;
const paragraphs = count => Array.from({length: count}, (_, index) => `<p>${para(index)}</p>`).join('');
// A stand-in translation: marked blocks keep their markers, every piece becomes "한:" + the piece.
const PAIR = /⟦(\d+)⟧([\s\S]*?)⟦\/\1⟧/g;
const ko = text => text.includes('⟦') ? text.replace(PAIR, (_, n, body) => `⟦${n}⟧한:${body}⟦/${n}⟧`) : '한:' + text;
const answerAll = message => ({ok: true, items: message.items.map(item => ({id: item.id, ok: true, text: ko(item.text)}))});
const sentTexts = f => f.sent.flatMap(message => message.items.map(item => item.text));

function fixture(html, {send = answerAll, below = false, candidate = null, reduced = false} = {}) {
  const dom = new JSDOM(`<body>${html}</body>`, {url: 'https://example.test/post', runScripts: 'outside-only', pretendToBeVisual: true});
  const w = dom.window; w.matchMedia = query => ({matches: reduced && /reduce/.test(query)});
  const user = trust(w), roots = new Map(), attach = w.Element.prototype.attachShadow;
  w.Element.prototype.attachShadow = function(options) { const root = attach.call(this, options); roots.set(this, root); return root; };
  w.HTMLElement.prototype.showPopover = function() {};
  const animations = [];
  w.HTMLElement.prototype.animate = function(keyframes, options) { animations.push({element: this, keyframes, options}); return {}; };
  for (const source of sources) w.eval(source);
  const timer = clock(w), sent = [], waiting = [];
  const transport = message => { sent.push(message); if (send) return send(message); return new Promise(resolve => waiting.push({message, resolve})); };
  const surfaces = w.LakomicsContextSurfaces.createSurfaces({doc: w.document, win: w, css});
  const watchers = [];
  const watchSession = () => { const watcher = {callback: null, stopped: false, watch(callback) { this.callback = callback; }, stop() { this.stopped = true; }}; watchers.push(watcher); return watcher; };
  const actions = w.LakomicsContextActions.createActions({doc: w.document, win: w, surfaces, send: transport, alive: context => context.departed !== true, watchSession, collector: {findCandidate: target => candidate ? candidate(target) : null}, settings: () => ({pageMode: below ? 'below' : 'replace'})});
  const gesture = {isTrusted: true, type: 'click'}, origin = {x: 10, y: 10};
  const context = () => w.LakomicsContextModel.snapshot(w.document.body, w.document, w);
  const toggle = () => actions.activate('page.translate', context(), origin, gesture);
  const cardOf = element => { const host = element.nextElementSibling?.localName === 'lakomics-translation-block' ? element.nextElementSibling : element.querySelector(':scope > lakomics-translation-block'); return host ? {host, box: roots.get(host).querySelector('.trA')} : null; };
  const status = () => { const host = w.document.querySelector('lakomics-page-status'); return host ? {host, box: roots.get(host).querySelector('.toastA')} : null; };
  const note = () => { const host = w.document.querySelector('lakomics-translation-note'); return host ? {host, box: roots.get(host).querySelector('.noteA')} : null; };
  const answer = (index, items) => { waiting[index].resolve({ok: true, items}); };
  const rect = (element, top, bottom) => { element.getBoundingClientRect = () => ({top, bottom, left: 0, right: 200, width: 200, height: bottom - top}); };
  const fire = (target, type, {x = 5, y = 5, pointerType = 'mouse'} = {}) => {
    const event = new w.MouseEvent(type, {bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y});
    Object.defineProperty(event, 'pointerType', {value: pointerType});
    target.dispatchEvent(event); return event;
  };
  return {w, doc: w.document, user, timer, sent, waiting, actions, context, toggle, cardOf, status, note, answer, rect, fire, animations, watchers, roots, model: w.LakomicsContextModel, page: w.LakomicsContextPage, close: () => { actions.destroy(); w.close(); }};
}
const settle = async (f, rounds = 150) => { for (let i = 0; i < rounds; i++) await f.timer.advance(0); await f.timer.advance(1000); };

test('text is swapped in place: links and inline formatting stay, one block is one sentence for the model', async () => {
  const f = fixture('<p id="p">Read the <a href="/story">full story</a> and <b>subscribe</b> today for more news about the town.</p>');
  const p = f.doc.getElementById('p'), link = p.querySelector('a'), bold = p.querySelector('b');
  await f.toggle(); await f.timer.advance(0);
  assert.equal(f.sent.length, 1);
  assert.equal(f.sent[0].type, 'translation:page');
  assert.deepEqual(sentTexts(f), ['⟦1⟧Read the⟦/1⟧ ⟦2⟧full story⟦/2⟧ ⟦3⟧and⟦/3⟧ ⟦4⟧subscribe⟦/4⟧ ⟦5⟧today for more news about the town.⟦/5⟧']);
  assert.equal(p.innerHTML, '한:Read the <a href="/story">한:full story</a> 한:and <b>한:subscribe</b> 한:today for more news about the town.');
  assert.equal(p.querySelector('a'), link, 'the same link element, not a copy');
  assert.equal(p.querySelector('b'), bold);
  assert.equal(link.getAttribute('href'), '/story');
  assert.equal(f.doc.querySelector('lakomics-translation-block'), null, 'no extra element is added to the page');
  f.close();
});

test('switching the page translation off restores the exact original at once; switching it on again asks nothing', async () => {
  const html = '<h1>Brewing <em>coffee</em> slowly</h1><p>One line<br>another line follows here with <a href="#x">a link</a>.</p><ul><li>First item</li><li>Second <b>item</b></li></ul>';
  const f = fixture(html);
  const before = f.doc.body.innerHTML;
  await f.toggle(); await f.timer.advance(1000);
  const translated = f.doc.body.innerHTML;
  assert.notEqual(translated, before);
  assert.equal(f.actions.pageState(), 'on');
  const requests = f.sent.length;
  await f.toggle();
  assert.equal(f.actions.pageState(), 'hidden');
  assert.equal(f.doc.body.innerHTML, before.replace(/^/, ''), 'every text node is back, byte for byte');
  await f.timer.advance(2000);
  assert.equal(f.doc.body.innerHTML, before, 'our own restore is not mistaken for a page change');
  assert.equal(f.sent.length, requests, 'hiding asks nothing');
  await f.toggle();
  assert.equal(f.doc.body.innerHTML, translated, 'the stored translation comes back without the model');
  await f.timer.advance(2000);
  assert.equal(f.sent.length, requests);
  f.close();
  assert.equal(f.actions.pageState(), 'off');
});

test('code, fields, scripts, hidden text, Korean, opt-outs and our own interface are never touched', async () => {
  const html = `<p>Visible English words here</p><pre>const code = true;</pre><p>Use <code>inline code here</code> now please</p><kbd>Ctrl</kbd><samp>output sample</samp>
    <input value="field value" placeholder="placeholder text"><textarea>area text words</textarea><select><option>Option one</option></select><div contenteditable="true">editable text words</div><div contenteditable="false"><p>not editable words</p></div>
    <script>var x = "script text words";</script><style>.a{content:"style words"}</style><svg><text>svg text words</text></svg><math><mi>math words</mi></math><template><p>template words</p></template><noscript>noscript words</noscript>
    <p>이미 한국어로 쓰여 있는 문장입니다.</p><p>이것은 한국어 문장 ok</p><p translate="no">Do not translate this</p><p class="notranslate">Also not this one</p>
    <lakomics-menu>our menu words</lakomics-menu><div id="lakomics-arc-collector">collector words</div><div id="lakomics-yt-button">youtube button</div>
    <p hidden>hidden attribute words</p><div style="display:none">display none words</div><div style="visibility:hidden"><p>invisible words</p></div>
    <p>1234 — 5678</p><p>a</p><p>https://example.com/some/path</p><p>name@example.com</p>`;
  const f = fixture(html);
  await f.toggle(); await f.timer.advance(1000);
  assert.deepEqual(sentTexts(f).sort(), ['Visible English words here', '⟦1⟧Use⟦/1⟧ ⟦2⟧now please⟦/2⟧', 'not editable words'].sort());
  const untouched = f.doc.body.innerHTML;
  assert.equal(untouched.includes('한:Ctrl'), false);
  assert.equal(f.doc.querySelector('code').textContent, 'inline code here');
  assert.equal(f.doc.querySelector('input').value, 'field value');
  assert.equal(f.doc.querySelector('pre').textContent, 'const code = true;');
  assert.equal(f.doc.querySelector('p[translate="no"]').textContent, 'Do not translate this');
  assert.equal(f.doc.querySelector('lakomics-menu').textContent, 'our menu words');
  // Korean detection: mostly Hangul stays, Latin-heavy mixes are kept.
  const {translatable} = f.page;
  assert.equal(translatable('이것은 한국어 문장입니다'), false);
  assert.equal(translatable('이것은 한국어 문장 ok'), false);
  assert.equal(translatable('한국 Korean sentence here'), true);
  assert.equal(translatable('これは日本語です'), true);
  assert.equal(translatable('1234 — 5678'), false);
  assert.equal(translatable('a'), false);
  f.close();
});

test('text the page rewrites again and again (tickers) stops being translated after a few tries', async () => {
  const f = fixture('<p>Clock: <span id="t">first tick</span> shown here</p>');
  await f.toggle(); await f.timer.advance(1000);
  const node = f.doc.getElementById('t').firstChild;
  let changes = 0;
  for (; changes < 8; changes++) { node.data = `tick number ${changes}`; await f.timer.advance(400); }
  assert.ok(f.sent.length <= 5, `bounded: ${f.sent.length}`);
  const before = f.sent.length;
  node.data = 'one more tick'; await f.timer.advance(400);
  assert.equal(f.sent.length, before);
  f.close();
});

test('requests stay small, run three at a time, and identical texts are asked once', async () => {
  const f = fixture(`<main>${paragraphs(30)}</main><ul>${'<li>Reply</li>'.repeat(5)}</ul>`, {send: null});
  await f.toggle(); await f.timer.advance(0);
  assert.equal(f.sent.length, 3, 'three requests in flight');
  assert.ok(f.sent.every(message => message.items.length <= 8));
  assert.equal(f.sent.flatMap(message => message.items).filter(item => item.text === 'Reply').length <= 1, true, 'five identical labels, one item');
  const total = sentTexts({sent: f.sent}).length;
  f.answer(0, f.sent[0].items.map(item => ({id: item.id, ok: true, text: ko(item.text)})));
  await f.timer.advance(0);
  assert.equal(f.sent.length, 4, 'the freed slot is used at once');
  assert.ok(sentTexts({sent: f.sent}).length > total);
  f.close();
});

test('the same text on the page is asked once per page visit, even after hiding and showing again', async () => {
  const f = fixture('<ul><li>Reply</li><li>Reply</li><li>Reply</li></ul><p>Reply</p>');
  await f.toggle(); await f.timer.advance(1000);
  assert.deepEqual(sentTexts(f), ['Reply']);
  assert.deepEqual([...f.doc.querySelectorAll('li, p')].map(node => node.textContent), ['한:Reply', '한:Reply', '한:Reply', '한:Reply']);
  f.doc.querySelector('ul').insertAdjacentHTML('beforeend', '<li>Reply</li>');
  await f.timer.advance(400);
  assert.deepEqual(sentTexts(f), ['Reply'], 'a repeat is answered from memory');
  assert.equal(f.doc.querySelector('ul').lastChild.textContent, '한:Reply');
  f.close();
});

test('original on demand by touch: a 450 ms press shows the note without the browser menu; pictures keep the collector long press', async () => {
  const f = fixture('<section><p id="p">Read the full story and subscribe today for more.</p><p id="i">A picture follows here <img id="img" src="x.png" alt=""> and more words.</p></section>', {candidate: target => target?.id === 'img' ? {element: target, type: 'image'} : null});
  await f.toggle(); await f.timer.advance(1000);
  const p = f.doc.getElementById('p');
  f.fire(p, 'pointerdown', {pointerType: 'touch', x: 60, y: 120});
  await f.timer.advance(449);
  assert.equal(f.note(), null);
  await f.timer.advance(1);
  assert.equal(f.note().box.querySelector('.nb').textContent, 'Read the full story and subscribe today for more.');
  assert.equal(f.note().host.dataset.touch, 'true');
  const menu = f.fire(p, 'contextmenu', {pointerType: 'touch'});
  assert.equal(menu.defaultPrevented, true, 'the browser menu that a long press would open is held back');
  f.fire(p, 'pointerup', {pointerType: 'touch'});
  assert.ok(f.note(), 'lifting the finger keeps the note');
  f.fire(f.doc.body, 'pointerdown', {pointerType: 'touch', x: 5, y: 5}); await f.timer.advance(200);
  assert.equal(f.note(), null, 'a tap elsewhere dismisses');
  await f.timer.advance(2000);
  // A lift or a drag before 450 ms is not a long press.
  f.fire(p, 'pointerdown', {pointerType: 'touch', x: 60, y: 120}); await f.timer.advance(300);
  f.fire(p, 'pointerup', {pointerType: 'touch'}); await f.timer.advance(500);
  assert.equal(f.note(), null);
  f.fire(p, 'pointerdown', {pointerType: 'touch', x: 60, y: 120}); await f.timer.advance(200);
  f.fire(p, 'pointermove', {pointerType: 'touch', x: 60, y: 160}); await f.timer.advance(500);
  assert.equal(f.note(), null);
  assert.equal(f.fire(p, 'contextmenu', {pointerType: 'touch'}).defaultPrevented, false);
  // The collector owns a press on a picture.
  f.fire(f.doc.getElementById('img'), 'pointerdown', {pointerType: 'touch', x: 60, y: 120}); await f.timer.advance(700);
  assert.equal(f.note(), null);
  f.close();
});

test('an answer that arrives while the original is shown waits until it is shown again', async () => {
  const f = fixture('<p>Only paragraph on this page.</p>', {send: null});
  await f.toggle();
  await f.toggle();
  f.answer(0, [{id: '0', ok: true, text: '늦은 번역'}]);
  await f.timer.advance(1000);
  assert.equal(f.doc.querySelector('p').textContent, 'Only paragraph on this page.');
  await f.toggle();
  assert.equal(f.doc.querySelector('p').textContent, '늦은 번역');
  f.close();
});

test('a missing key stops the job with one clear message; failed blocks stay as they were and can be retried', async () => {
  let key = false;
  const f = fixture(`<main>${paragraphs(30)}</main>`, {send: async message => key ? answerAll(message) : {ok: false, code: 'api_key_missing'}});
  await f.toggle(); await f.timer.advance(2000);
  assert.equal(f.sent.length, 3, 'only the requests already in flight were sent');
  assert.equal(f.status().box.querySelector('span').textContent, 'API 키가 필요해요');
  assert.equal(f.doc.querySelector('p').textContent, para(0));
  const retry = [...f.status().box.querySelectorAll('.act')].find(button => button.textContent === '다시 시도');
  assert.ok(retry);
  key = true;
  f.user(() => retry.click());
  await f.timer.advance(2000);
  assert.match(f.doc.querySelector('p').textContent, /^한:/);
  assert.equal(f.status().box.querySelector('span').textContent.startsWith('번역'), true);
  f.close();
});

test('a very long page stops at a soft limit and goes on when the user asks', async () => {
  const f = fixture(`<main>${paragraphs(830)}</main>`);
  await f.toggle(); await settle(f);
  const asked = sentTexts(f).length;
  assert.equal(asked, 800, 'the per-page budget');
  assert.equal(f.status().box.querySelector('span').textContent, '번역 한도에 도달했어요');
  const more = [...f.status().box.querySelectorAll('.act')].find(button => button.textContent === '계속 번역');
  f.user(() => more.click());
  await settle(f);
  assert.equal(sentTexts(f).length, 830);
  assert.equal(f.status().box.querySelector('span').textContent, '번역 완료');
  f.close();
});

test('leaving the page ends the job and restores the text; a route change inside the page keeps it going', async () => {
  const f = fixture('<main id="m"><p>The first paragraph on the first route.</p></main>', {send: null});
  const before = f.doc.body.innerHTML;
  await f.toggle(); await f.timer.advance(500);
  assert.ok(f.status());
  f.answer(0, [{id: '0', ok: true, text: '첫 번째'}]);
  await f.timer.advance(700);
  assert.equal(f.doc.querySelector('p').textContent, '첫 번째');
  const first = f.watchers.at(-1);
  // Single-page-app navigation: same document, new URL, new content.
  f.w.history.pushState({}, '', '/other');
  f.doc.getElementById('m').innerHTML = '<p>The second route has its own text.</p>';
  first.callback();
  assert.equal(f.actions.pageState(), 'on', 'still translating');
  assert.equal(first.stopped, true);
  assert.notEqual(f.watchers.at(-1), first, 'a new watcher follows the new route');
  await f.timer.advance(400);
  assert.equal(f.sent.length, 2);
  assert.equal(f.sent[1].items[0].text, 'The second route has its own text.');
  // Leaving for good.
  f.doc.getElementById('m').innerHTML = '<p>The second route has its own text.</p>';
  f.answer(1, [{id: '0', ok: true, text: '두 번째'}]);
  await f.timer.advance(700);
  const sent = f.sent.length;
  f.watchers.at(-1).callback();
  assert.equal(f.actions.pageState(), 'off');
  assert.equal(f.watchers.at(-1).stopped, true);
  assert.equal(f.doc.querySelector('lakomics-page-status'), null);
  f.doc.getElementById('m').insertAdjacentHTML('beforeend', '<p>Added after the job ended.</p>');
  await f.timer.advance(2000);
  assert.equal(f.sent.length, sent, 'nothing new is requested');
  assert.equal(f.doc.querySelector('p:last-child').textContent, 'Added after the job ended.');
  void before; f.close();
});

test('content in open shadow roots is translated too', async () => {
  const f = fixture('<div id="host"></div>');
  const root = f.doc.getElementById('host').attachShadow({mode: 'open'});
  root.innerHTML = '<p>Shadow paragraph with words.</p>';
  await f.toggle(); await f.timer.advance(1000);
  assert.equal(root.querySelector('p').textContent, '한:Shadow paragraph with words.');
  const added = f.doc.createElement('p'); added.textContent = 'Added later inside the shadow.'; root.append(added);
  await f.timer.advance(400);
  assert.equal(root.lastElementChild.textContent, '한:Added later inside the shadow.');
  f.close();
});

test('"원문 아래에 보기": the old mode shows each translation under its block, on body text only, with hide, show and retry', async () => {
  const f = fixture(`<nav><p>menu words only here</p></nav><article><p>${SENTENCE}</p><table><tr><td>Cell number one text</td></tr></table><ul><li>List item with some words</li></ul><button>Press the button</button><p>이미 한국어로 쓰여 있는 문장입니다.</p></article>`, {below: true, send: null});
  const text = f.doc.body.textContent, p = f.doc.querySelector('article p');
  await f.toggle();
  await f.timer.advance(399);
  assert.equal(f.cardOf(p), null, 'nothing appears before 400 ms');
  await f.timer.advance(1);
  assert.equal(f.cardOf(p).box.classList.contains('pending'), true);
  assert.deepEqual(plain(f.sent[0].items.map(item => item.text)), [SENTENCE, 'Cell number one text', 'List item with some words']);
  f.answer(0, [{id: '0', ok: true, text: '첫 번째 번역'}, {id: '1', ok: true, text: null, untranslated: true}, {id: '2', ok: false, code: 'invalid_translation'}]);
  await f.timer.advance(600);
  assert.equal(f.cardOf(p).box.querySelector('[lang="ko"]').textContent, '첫 번째 번역');
  await f.timer.advance(400);
  assert.equal(p.nextElementSibling.localName, 'lakomics-translation-block', 'right under the original');
  assert.equal(f.cardOf(f.doc.querySelector('td')), null, 'a block that needs no translation loses its pending card');
  assert.equal(f.cardOf(f.doc.querySelector('td')), null);
  const failed = f.cardOf(f.doc.querySelector('li')).box;
  assert.equal(failed.classList.contains('fail'), true);
  f.user(() => failed.querySelector('.retry').click());
  await f.timer.advance(0);
  assert.equal(f.sent.length, 2);
  assert.deepEqual(plain(f.sent[1].items.map(item => item.text)), ['List item with some words']);
  f.answer(1, [{id: '0', ok: true, text: '목록 번역'}]);
  await f.timer.advance(1000);
  assert.equal(f.cardOf(f.doc.querySelector('li')).host.parentElement, f.doc.querySelector('li'), 'list items hold their card inside');
  assert.equal(f.doc.body.textContent.replace(/\s+/g, ' ').includes('menu words only here'), true);
  assert.equal(f.cardOf(f.doc.querySelector('nav p')), null, 'navigation and buttons get no card');
  assert.notEqual(f.doc.querySelector('button').nextElementSibling?.localName, 'lakomics-translation-block');
  // Hide and show.
  const hosts = () => [...f.doc.querySelectorAll('lakomics-translation-block')];
  assert.equal(hosts().every(host => host.style.display === 'block'), true);
  await f.toggle();
  assert.equal(f.actions.pageState(), 'hidden');
  assert.equal(hosts().every(host => host.style.display === 'none'), true);
  await f.toggle();
  assert.equal(hosts().every(host => host.style.display === 'block'), true);
  // Comments that arrive later get a card too, and the original text is never rewritten.
  f.doc.querySelector('article').insertAdjacentHTML('beforeend', '<p>A late paragraph shows up here.</p>');
  await f.timer.advance(400);
  assert.equal(f.sent.length, 3);
  assert.equal(f.doc.body.textContent.replace(/\s+/g, ' ').includes('A late paragraph shows up here.'), true);
  void text; f.actions.destroy(); await f.timer.advance(300);
  assert.equal(f.doc.querySelector('lakomics-translation-block'), null, 'stopping removes every card');
  f.close();
});

test('native page translate defaults to free Google, toggles original/translated, and switches smoothly to AI and back', async () => {
  const menuSource = await readFile(new URL('../src/context-menu/menu.js', import.meta.url), 'utf8');
  const bgSource = await readFile(new URL('../src/background.js', import.meta.url), 'utf8');

  // 1. Background registers top-level "이 페이지 번역" on page context and dispatches click + shortcut
  const created = [], tabMessages = [];
  let onInstalled, onMenuClick, onCommand;
  const bgCtx = vm.createContext({
    importScripts() {},
    __LAKOMICS_TEST__: true,
    LakomicsProfileStore: { async flush() {}, async refresh() {} },
    chrome: {
      runtime: { id: 'ext', onMessage: { addListener() {} }, onInstalled: { addListener(fn) { onInstalled = fn; } }, onStartup: { addListener() {} } },
      storage: { local: { async get() { return {}; } }, onChanged: { addListener() {} } },
      contextMenus: { create(item, cb) { created.push(item); cb?.(); }, remove(_id, cb) { cb?.(); }, update(_id, _v, cb) { cb?.(); }, onClicked: { addListener(fn) { onMenuClick = fn; } } },
      commands: { onCommand: { addListener(fn) { onCommand = fn; } } },
      tabs: { sendMessage(tabId, msg, opts, cb) { tabMessages.push({ tabId, msg, opts }); cb?.(); }, query(_q, cb) { cb([{ id: 9 }]); } },
    },
  });
  vm.runInContext(bgSource, bgCtx);
  onInstalled();
  const pageItem = created.find(item => item.id === 'lakomics-page-translate');
  assert.equal(pageItem.title, '이 페이지 번역');
  assert.deepEqual(plain(pageItem.contexts), ['page']);
  onMenuClick({ menuItemId: 'lakomics-page-translate', frameId: 2 }, { id: 5 });
  onCommand('toggle-page-translate');
  assert.deepEqual(plain(tabMessages), [
    { tabId: 5, msg: { type: 'page:translate', engine: 'google', toggle: true }, opts: { frameId: 2 } },
    { tabId: 9, msg: { type: 'page:translate', engine: 'google', toggle: true }, opts: { frameId: 0 } },
  ]);

  // 2. Content menu controller runs Google by default, toggles original/translated, and switches Google <-> AI from status bar
  const sent = [];
  const f = fixture('<main><p>Read this foreign paragraph today.</p></main>');
  const send = message => {
    sent.push(message);
    return {
      ok: true,
      items: message.items.map(item => ({ id: item.id, ok: true, text: `${message.engine === 'google' ? 'G' : 'AI'}:${item.text}` })),
    };
  };
  let onRuntimeMessage;
  f.w.chrome = { runtime: { id: 'ext', onMessage: { addListener(fn) { onRuntimeMessage = fn; } } } };
  f.w.LakomicsContextImage = { create: () => ({ translate() {}, close() {} }) };
  f.w.eval(menuSource);
  const controller = f.w.LakomicsContextMenu.createController({
    doc: f.doc, win: f.w, css: '', collector: {}, send, initialSettings: { imageEnabled: true, excludedHosts: ['example.test'] }, watchSession: () => ({ watch() {}, stop() {} }),
  });
  // Image-translation excluded host must NOT block page translation
  onRuntimeMessage({ type: 'page:translate', engine: 'google', toggle: true }, { id: 'ext' }, () => {});
  await settle(f);
  assert.equal(f.doc.querySelector('p').textContent, 'G:Read this foreign paragraph today.');
  assert.equal(sent[0].engine, 'google');
  assert.equal(controller.page.engine(), 'google');
  const switchToAi = [...f.status().box.querySelectorAll('.act')].find(btn => btn.textContent === 'AI로 번역');
  assert.ok(switchToAi);

  // Switch Google -> AI via status bar button
  f.user(() => switchToAi.click());
  await settle(f);
  assert.equal(f.doc.querySelector('p').textContent, 'AI:Read this foreign paragraph today.');
  assert.equal(controller.page.engine(), 'ai');
  assert.equal(sent[1].engine, undefined);

  // Clicking the native menu / shortcut again toggles hide/show without resetting AI back to Google
  onRuntimeMessage({ type: 'page:translate', engine: 'google', toggle: true }, { id: 'ext' }, () => {});
  assert.equal(controller.page.state(), 'hidden');
  assert.equal(controller.page.engine(), 'ai');
  assert.equal(f.doc.querySelector('p').textContent, 'Read this foreign paragraph today.');
  onRuntimeMessage({ type: 'page:translate', engine: 'google', toggle: true }, { id: 'ext' }, () => {});
  assert.equal(controller.page.state(), 'on');
  assert.equal(f.doc.querySelector('p').textContent, 'AI:Read this foreign paragraph today.');

  // Switch AI -> Google restores cached Google translation with zero extra requests
  const beforeSwitch = sent.length;
  const switchToGoogle = [...f.status().box.querySelectorAll('.act')].find(btn => btn.textContent === 'Google로 전환');
  assert.ok(switchToGoogle);
  f.user(() => switchToGoogle.click());
  await settle(f);
  assert.equal(f.doc.querySelector('p').textContent, 'G:Read this foreign paragraph today.');
  assert.equal(sent.length, beforeSwitch, 'cached Google translation is reused instantly');
  f.close();
});

test('comment prose in <pre> is translated while author nicknames, handles, and code blocks stay untouched', async () => {
  const html = `
    <div class="comment-item">
      <div class="info-row"><span class="user-info"><a href="/u/ShadowFox">ShadowFox</a></span></div>
      <div class="message">
        <div class="text"><pre>This boss fight took me three hours to beat!</pre></div>
        <div class="text"><pre><code>const hp = 9999;</code></pre></div>
      </div>
    </div>
    <pre class="hljs">function keepCode() { return 1; }</pre>
    <div class="yt-comment">
      <a id="author-text"><span>@DarkKnight</span></a>
      <yt-attributed-string id="content-text"><span><a href="/@BlueBird">@BlueBird</a> I completely agree with your point!</span></yt-attributed-string>
    </div>
    <div data-testid="User-Name"><span>CoolArtist</span><span>@cool_artist99</span></div>
    <p>dark_knight99</p>
    <p>u/ReverseFan</p>
  `;
  const f = fixture(html);
  await f.toggle(); await settle(f);
  assert.deepEqual(sentTexts(f).sort(), [
    'I completely agree with your point!',
    'This boss fight took me three hours to beat!',
  ]);
  assert.equal(f.doc.querySelector('.user-info a').textContent, 'ShadowFox');
  assert.equal(f.doc.querySelector('#author-text span').textContent, '@DarkKnight');
  assert.equal(f.doc.querySelector('a[href="/@BlueBird"]').textContent, '@BlueBird');
  assert.equal(f.doc.querySelector('[data-testid="User-Name"]').textContent, 'CoolArtist@cool_artist99');
  assert.equal(f.doc.querySelector('.comment-item .message pre').textContent, '한:This boss fight took me three hours to beat!');
  assert.equal(f.doc.querySelector('.comment-item code').textContent, 'const hp = 9999;');
  assert.equal(f.doc.querySelector('pre.hljs').textContent, 'function keepCode() { return 1; }');
  assert.equal(f.doc.querySelector('#content-text').textContent, '@BlueBird 한:I completely agree with your point!');
  f.close();
});

test('Google page translate handles rearranged markers in one pass and retries mixed Korean+English comments with sl=en', async () => {
  const calls = [];
  const fetchMock = async (url, init) => {
    const params = new URLSearchParams(init.body);
    const qs = params.getAll('q');
    calls.push({url, qs});
    if (url.includes('sl=auto')) {
      return {
        ok: true,
        json: async () => [
          ['<b i=1>저는</b> <b i=2>전체 영상</b>을 봤고 <b i=3>정말 좋았습니다!</b>', 'en'],
          ['ㅋㅋㅋ this is actually insane', 'ko'],
        ],
      };
    }
    assert.match(url, /sl=en/);
    assert.deepEqual(qs, ['ㅋㅋㅋ this is actually insane']);
    return {
      ok: true,
      json: async () => ['ㅋㅋㅋ 진짜 미친 퀄리티다'],
    };
  };
  const ctx = vm.createContext({
    URL, AbortController, Blob, setTimeout, clearTimeout, fetch: fetchMock,
    chrome: {runtime: {id: 'test'}, storage: {local: {async get() { return {'lakomics:translation:storage-v4': true, 'lakomics:translation:v1': {}}; }, async set() {}, async remove() {}}}},
  });
  for (const script of [...core, service]) vm.runInContext(script, ctx);
  const res = plain(await ctx.LakomicsTranslation.handle({
    type: 'translation:page',
    engine: 'google',
    items: [
      {id: '0', text: '⟦1⟧I watched⟦/1⟧ ⟦2⟧the whole video⟦/2⟧ ⟦3⟧and loved it!⟦/3⟧'},
      {id: '1', text: 'ㅋㅋㅋ this is actually insane'},
    ],
  }, sender));
  assert.deepEqual(res, {
    ok: true,
    items: [
      {id: '0', ok: true, text: '저는 전체 영상을 봤고 정말 좋았습니다!', flat: true},
      {id: '1', ok: true, text: 'ㅋㅋㅋ 진짜 미친 퀄리티다'},
    ],
  });
  assert.equal(calls.length, 2, 'sl=auto batch plus one sl=en fallback for the mixed Korean+English comment');

  // Verify the page controller applies flat:true on the first response without sending a second request.
  const f = fixture('<p id="p">I watched <a href="/v">the whole video</a> and loved it!</p>', {
    send: async () => ({ok: true, items: [{id: '0', ok: true, text: '저는 전체 영상을 봤고 정말 좋았습니다!', flat: true}]}),
  });
  await f.toggle(); await settle(f);
  assert.equal(f.sent.length, 1, 'no second request needed when worker returns flat:true');
  assert.equal(f.doc.getElementById('p').textContent.trim(), '저는 전체 영상을 봤고 정말 좋았습니다!');
  f.close();
});
