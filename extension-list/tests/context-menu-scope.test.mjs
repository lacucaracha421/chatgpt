import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';

const source = await readFile(new URL('../src/context-menu/menu.js', import.meta.url), 'utf8');
const model = await readFile(new URL('../src/context-menu/model.js', import.meta.url), 'utf8');
function fixture(t, html = '<p>Page</p>', initialSettings = {}) {
  const dom = new JSDOM(html, { url: 'https://sub.example.test/', runScripts: 'outside-only', pretendToBeVisual: true });
  const w = dom.window, doc = w.document;
  t.after(() => w.close());
  w.matchMedia = () => ({ matches: false });
  let receive;
  const translated = [];
  w.chrome = {runtime:{id:'test',onMessage:{addListener(listener){receive=listener;}}}};
  w.LakomicsContextSurfaces = { createSurfaces: () => ({ toast: () => ({ show() {} }) }) };
  w.LakomicsContextImage = { create: () => ({ translate(context) { translated.push(context.image); }, close() {} }) };
  w.eval(model); w.eval(source);
  // jsdom cannot produce trusted browser input. Only the controller listener
  // receives the facade; propagation/cancellation still use the real DOM event.
  const add = w.addEventListener.bind(w);
  w.addEventListener = (type, listener, options) => add(type, event => listener(new Proxy(event, {
    get(target, key) {
      if (key === 'isTrusted') return true;
      const value = Reflect.get(target, key, target);
      return typeof value === 'function' ? value.bind(target) : value;
    }
  })), options);
  const controller = w.LakomicsContextMenu.createController({ doc, win: w, initialSettings, send: async () => ({ ok: true, hasImageApiKey:true }) });
  const click = (target = doc.querySelector('p'), extra = {}) => {
    const event = new w.MouseEvent('contextmenu', { bubbles: true, composed: true, cancelable: true, button: 2, clientX: 20, clientY: 30, ...extra });
    target.dispatchEvent(event); return event;
  };
  async function choose(srcUrl) {
    receive({type:'image:translate',srcUrl}, {id:'test'}, () => {});
    await new Promise(resolve => setImmediate(resolve));
  }
  return { doc, controller, click, translated, choose };
}

test('a former priority host keeps native actions and only the explicitly chosen image is translated', async t => {
  const f = fixture(t, '<p>Text</p><img src="/a.jpg"><img src="/a.jpg">', {enabled:false, priorityHosts:['example.test']});
  const image = f.doc.images[1];
  assert.equal(f.click().defaultPrevented, false);
  assert.equal(f.click(image).defaultPrevented, false);
  assert.equal(f.translated.length, 0);
  await f.choose(image.src);
  assert.deepEqual(f.translated, [image]);
});

test('a changed image and an excluded site never send the wrong picture', async t => {
  const f = fixture(t, '<img src="/before.jpg">');
  const image = f.doc.images[0], previous = image.src;
  f.click(image);
  image.src = '/after.jpg';
  await f.choose(previous);
  f.controller.update({excludedHosts:['example.test']});
  f.click(image);
  await f.choose(image.src);
  assert.deepEqual(f.translated, []);
});
