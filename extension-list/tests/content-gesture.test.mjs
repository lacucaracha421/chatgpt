import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';

const source = await readFile(new URL('../src/content.js', import.meta.url), 'utf8');
const forumSource = await readFile(new URL('../src/forum-source.js', import.meta.url), 'utf8');
const xSource = await readFile(new URL('../src/x-source.js', import.meta.url), 'utf8');

test('X mobile photo overlays open the current slide collector with translation and suppress the native menu', async () => {
  for (const layer of ['role="dialog"', 'aria-modal="true"', '']) {
    const translated = [], menus = [];
    const f = fixture({canTranslateTouch: () => true, openTouch: event => { menus.push(event); return true; },
      translateImage: image => { translated.push(image); return true; }}, 'https://x.com/artist/status/222/photo/2');
    try {
      f.w.eval(forumSource);
      f.w.eval(xSource);
      f.w.document.body.innerHTML = `<article><a href="https://x.com/behind/status/111/photo/1"><img id="behind" src="https://pbs.twimg.com/media/behind"></a></article>
        <div ${layer}><div id="carousel"><img id="first" src="https://pbs.twimg.com/media/first">
          <img id="second" style="opacity:0;pointer-events:none" src="https://pbs.twimg.com/media/second">
          <a href="https://x.com/artist/status/222"><div><div><div><div><div><div><div id="overlay" title="Photo"></div></div></div></div></div></div></div></a>
        </div></div>`;
      const doc = f.w.document, overlay = doc.querySelector('#overlay');
      const first = doc.querySelector('#first'), second = doc.querySelector('#second');
      // X's swipe transform leaves neighboring slides mounted, but off the touch point.
      first.getBoundingClientRect = () => ({left: -400, right: 0, top: 0, bottom: 400});
      second.getBoundingClientRect = () => ({left: 0, right: 400, top: 0, bottom: 400});
      doc.elementsFromPoint = () => [overlay, doc.querySelector('#carousel'), doc.body];
      function fire(type, input = 'touch') {
        const event = new f.w.MouseEvent(type, {bubbles: true, cancelable: true, clientX: 40, clientY: 40, button: 0});
        Object.defineProperties(event, {pointerId: {value: 7}, pointerType: {value: input}});
        overlay.dispatchEvent(event); return event;
      }
      fire('pointerdown', 'mouse'); await f.advance(600); fire('pointerup', 'mouse');
      assert.equal(f.mounts.length, 0, 'desktop overlay presses keep their existing behavior');
      fire('pointerdown');
      assert.equal(fire('contextmenu').defaultPrevented, true, 'claim the touch before Android opens its menu');
      assert.equal(overlay.hasAttribute('title'), false, 'ownership includes the actual touch target');
      await f.advance(501);
      assert.equal(f.mounts.length, 1);
      assert.equal(menus.length, 0, 'the photo uses the collector rather than the text/link menu');
      assert.equal(fire('contextmenu').defaultPrevented, true);
      assert.equal(f.mounts[0].onTranslate({}), true);
      assert.deepEqual(translated, [second]);
      await f.mounts[0].onSave('games');
      const candidate = f.requests.find(request => request.type === 'collector:save').payload.candidate;
      assert.equal(candidate.mediaIndex, 2);
      assert.equal(candidate.sourceUrl, 'https://x.com/artist/status/222/photo/2');
      assert.equal(candidate.mediaUrl, 'https://pbs.twimg.com/media/second?format=jpg&name=orig');
      fire('pointerup');
      assert.equal(overlay.title, 'Photo');
    } finally { f.close(); }
  }
});
test('HTTP and inherited frame image candidates retain the local image picker context', () => {
  for(const url of ['http://example.test/page','about:blank']) {
    const dom=new JSDOM('<base href="https://example.test/page"><img src="https://media.test/image.png">',{url,runScripts:'outside-only'});
    dom.window.eval(forumSource);const image=dom.window.document.querySelector('img');
    const candidate=dom.window.LakomicsForumSource.findGenericCandidate(image);
    assert.equal(candidate.type,'image');assert.equal(candidate.element,image);
    assert.equal(candidate.sourceUrl,url==='about:blank'?'https://example.test/page':url);dom.window.close();
  }
});

test('non-image touch holds leave links to the browser', async () => {
  const opens=[], f=fixture({canTranslateTouch:()=>true,openTouch:event=>{opens.push(event);return true;}});
  await f.advance(0);
  const link=f.w.document.createElement('a');link.href='https://example.test/link';link.textContent='Link';f.w.document.body.append(link);
  function pointer(type,x=40,id=11) {
    const event=new f.w.MouseEvent(type,{bubbles:true,cancelable:true,clientX:x,clientY:40});
    Object.defineProperties(event,{pointerType:{value:'touch'},pointerId:{value:id}});link.dispatchEvent(event);return event;
  }
  assert.equal(pointer('pointerdown').defaultPrevented,false);
  await f.advance(501);
  assert.equal(pointer('pointerup').defaultPrevented,false);
  assert.equal(opens.length,0);
  assert.equal(f.mounts.length,0);
  f.close();
});
test('existing text selection stays native while image hold opens the save picker', async () => {
  const opens=[], f=fixture({canTranslateTouch:()=>true,openTouch:event=>{opens.push(event);return true;}});
  await f.advance(0);
  const p=f.w.document.createElement('p');p.textContent='Selected text';f.w.document.body.append(p);
  const range=f.w.document.createRange();range.selectNodeContents(p);f.w.getSelection().addRange(range);
  function pointer(type) { const event=new f.w.MouseEvent(type,{bubbles:true,cancelable:true,clientX:40,clientY:40});Object.defineProperties(event,{pointerType:{value:'touch'},pointerId:{value:12}});p.dispatchEvent(event); }
  pointer('pointerdown');await f.advance(500);assert.equal(opens.length,0);assert.equal(f.w.getSelection().toString(),'Selected text');pointer('pointerup');
  f.pointer('pointerdown','touch');await f.advance(501);assert.equal(f.mounts.length,1);assert.equal(opens.length,0);f.pointer('pointerup','touch');f.close();
});
test('Shift right-click bypasses capture suppression while the collector is active',async()=>{
  const f=fixture();f.pointer('pointerdown','touch');await f.advance(501);
  for(const shiftKey of [false,true]) { const event=new f.w.MouseEvent('contextmenu',{bubbles:true,cancelable:true,button:2,shiftKey});f.w.document.querySelector('img').dispatchEvent(event);assert.equal(event.defaultPrevented,!shiftKey); }
  f.pointer('pointerup','touch');f.close();
});
test('repeated bundle injection installs only one picker gesture handler', async()=>{
  const f=fixture();f.w.eval(source);f.pointer('pointerdown','touch');await f.advance(501);assert.equal(f.mounts.length,1);f.pointer('pointerup','touch');f.close();
});

test('YouTube subtitle buttons and overlay bypass collector capture handlers, even under its click guard', async () => {
  const f = fixture();
  // Deliberately broad candidate finder catches accidental collector ownership.
  f.w.LakomicsForumSource.findCandidate = target => ({ element: target, type: 'image', mediaUrl: 'https://example.test/image.jpg' });
  for (const id of ['lakomics-yt-button', 'lakomics-yt-overlay', 'lakomics-yt-toast', 'ytsf-button']) {
    const host = f.w.document.createElement('div'); host.id = id;
    const child = f.w.document.createElement('span'); host.append(child); f.w.document.body.append(host);
    for (const type of ['pointerdown', 'pointermove', 'pointerup', 'click']) {
      const event = new f.w.MouseEvent(type, { bubbles: true, cancelable: true, clientX: type === 'pointerdown' ? 40 : 70, clientY: 40, button: 0 });
      Object.defineProperties(event, { pointerId: { value: 7 }, pointerType: { value: 'mouse' } });
      child.dispatchEvent(event); assert.equal(event.defaultPrevented, false);
    }
  }
  await f.advance(600);
  assert.equal(f.mounts.length, 0); assert.equal(f.requests.length, 0);
  f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60); await f.advance(251);
  assert.equal(f.mounts.length, 1, 'ordinary collection still works');
  f.pointer('pointerup', 'mouse', 60);
  const event = new f.w.MouseEvent('click', { bubbles: true, cancelable: true });
  f.w.document.querySelector('#lakomics-yt-button span').dispatchEvent(event);
  assert.equal(event.defaultPrevented, false, 'collector release click guard leaves AI button alone');
  f.close();
});
function fixture(menuController = {}, url = 'https://example.test/') {
  const dom = new JSDOM('<img id="image">', { url, runScripts: 'outside-only' });
  const w = dom.window, timers = new Map(), mounts = [], requests = [], pings = [];
  let now = 0, counter = 0;
  w.setTimeout = (callback, delay = 0) => { const id = ++counter; timers.set(id, { callback, at: now + delay }); return id; };
  w.clearTimeout = id => timers.delete(id);
  w.LakomicsForumSource = { findGenericCandidate:()=>null, findCandidate: target => target.id === 'image' ? { element: target, type: 'image', mediaUrl: 'https://example.test/image.jpg' } : null };
  w.document.elementFromPoint = () => null;
  w.chrome = { runtime: { sendMessage(message, callback) {
    if (message.type === 'worker:ping') { pings.push(message); callback?.({ ok: true }); return; }
    requests.push(message);
    // The real worker answers across an async boundary; resolve on a macrotask so
    // a same-task departure is still observable by the session watcher.
    w.setTimeout(() => callback?.({ ok: true, state: { classifications: { entries: [{ id: 'games', name: '게임', parentId: null }] }, profile: { preferences: {} } } }), 0);
  } } };
  // Tests that queue their own worker answers replace this with a `w.setTimeout`
  // based mock so the fixture clock still drives every pending callback.
  w.lakomicsStateReply = candidate => ({ ok: true, state: { classifications: { entries: [{ id: 'games', name: '게임', parentId: null }] }, profile: { preferences: candidate?.preferences ?? {} } } });
  // The mount path reads the classification model via this global, exactly as the
  // injected classification-tree script provides it on a real page.
  w.LakomicsClassificationTree = { createModel: () => ({ path: () => [{ name: '게임' }] }) };
  w.LakomicsArcCollector = { mount(options) {
    mounts.push(options);
    const host = w.document.createElement('div'); w.document.body.append(host);
    const view = { host, unlocked: 0, disposed: 0, closeResult: 'unset', unlockInput() { view.unlocked++; }, dispose() { view.disposed++; host.remove(); } };
    options._view = view;
    return view;
  } };
  let contextCollector;
  w.LakomicsContextModel = {SETTINGS: 'context'};
  w.LakomicsContextMenu = {createController(options) { contextCollector = options.collector; return menuController; }};
  w.fetch = async () => ({ok: true, text: async () => ''});
  w.chrome.storage = {local: {get: async () => ({})}, onChanged: {addListener() {}}};
  w.chrome.runtime.getURL = path => path;
  w.eval(source);
  function pointer(type, input = 'mouse', x = 40) {
    const event = new w.MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: 40, button: 0 });
    Object.defineProperties(event, { pointerId: { value: 7 }, pointerType: { value: input } });
    w.document.querySelector('img').dispatchEvent(event);
    return event;
  }
  async function advance(ms) {
    // Deliver the earliest due timer, then let its callback and the microtasks it
    // schedules settle before choosing the next one. The deadline bounds what is
    // delivered, so a session that keeps re-arming its liveness poll cannot run
    // the clock away from the caller's intent.
    const end = now + ms;
    let delivered = 0;
    for (;;) {
      const next = [...timers.entries()].filter(([, timer]) => timer.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
      if (!next || delivered >= 500) break;
      const at = next[1].at;
      timers.delete(next[0]);
      now = Math.max(now, at);
      delivered += 1;
      next[1].callback();
      for (let i = 0; i < 4; i++) await Promise.resolve();
    }
    now = Math.max(now, end);
    for (let i = 0; i < 8; i++) await Promise.resolve();
  }
  function fireNextTimer() {
    // Callback-style chrome.runtime.sendMessage can resolve in the same task, so a
    // caller may need to act between a timer and the microtasks that follow it.
    const first = [...timers.entries()].sort((a, b) => a[1].at - b[1].at)[0];
    if (!first) return false;
    now = Math.max(now, first[1].at); timers.delete(first[0]); first[1].callback();
    return true;
  }
  return { w, contextCollector: () => contextCollector, pointer, advance, fireNextTimer, mounts, requests, pings, close: () => w.close(), timers: () => timers.size };
}

test('only desktop mouse input switches to the PC arc, including when a tablet has a mouse', async () => {
  for (const [input, platform, pc] of [['mouse', 'Windows', true], ['touch', 'Windows', false], ['mouse', 'Android', false]]) {
    const f = fixture();
    try {
      Object.defineProperty(f.w.navigator, 'userAgentData', { value: { platform } });
      const desktop = [];
      f.w.LakomicsPcArc = { mount(options) { desktop.push(options); return f.w.LakomicsArcCollector.mount(options); } };
      f.pointer('pointerdown', input);
      if (input === 'mouse') f.pointer('pointermove', input, 60);
      await f.advance(510);
      assert.equal(f.mounts.length, 1);
      assert.equal(desktop.length, Number(pc), platform + ' ' + input);
    } finally { f.close(); }
  }
});

test('short clicks and early drag releases never request or open a collector later', async () => {
  for (const input of ['mouse', 'touch']) {
    const f = fixture();
    f.pointer('pointerdown', input);
    if (input === 'mouse') f.pointer('pointermove', input, 60);
    await f.advance(200); f.pointer('pointerup', input); await f.advance(1000);
    assert.equal(f.requests.length, 0); assert.equal(f.mounts.length, 0); f.close();
  }
});

test('mouse waits for both 250 ms and deliberate movement, while a stationary hold does not open', async () => {
  const f = fixture(); f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60);
  await f.advance(249); assert.equal(f.mounts.length, 0);
  await f.advance(1); assert.equal(f.mounts.length, 1); assert.equal(f.mounts[0].origin.x, 40); f.close();
  const still = fixture(); still.pointer('pointerdown'); await still.advance(1000);
  assert.equal(still.mounts.length, 0);
  still.pointer('pointermove', 'mouse', 60); await still.advance(1);
  assert.equal(still.mounts.length, 1); still.close();
});

test('touch waits 500 ms and opens locked until the opening finger releases', async () => {
  const f = fixture(); f.pointer('pointerdown', 'touch');
  await f.advance(499); assert.equal(f.mounts.length, 0);
  await f.advance(1); assert.equal(f.mounts.length, 1); assert.equal(f.mounts[0].inputLocked, true);
  // The release must actually unlock the mounted list, not just leave the lock set.
  f.pointer('pointerup', 'touch'); await f.advance(1);
  assert.equal(f.mounts.length, 1);
  assert.equal(f.mounts[0]._view.unlocked, 1, 'the opening finger release unlocks the list'); f.close();
});

test('a cancelled opening finger still delivers the release-time unlock', async () => {
  const f = fixture(); f.pointer('pointerdown', 'touch');
  await f.advance(500);
  assert.equal(f.mounts[0].inputLocked, true);
  f.pointer('pointercancel', 'touch'); await f.advance(1);
  assert.equal(f.mounts[0]._view.unlocked, 1); f.close();
});

test('a release for a departed session never unlocks the list mounted after it', async () => {
  const f = fixture();
  f.pointer('pointerdown', 'touch');
  await f.advance(500);
  const stale = f.mounts[0];
  assert.equal(stale.inputLocked, true);
  // The page navigates while the opening finger is still down.
  f.w.dispatchEvent(new f.w.Event('popstate'));
  await f.advance(1);
  assert.equal(stale._view.disposed, 1);
  assert.equal(stale._view.unlocked, 0);

  // A fresh session opens with a mouse press, which never leaves a pending
  // release-time unlock of its own, so any later unlock can only be the stale one.
  f.pointer('pointerdown', 'mouse'); f.pointer('pointermove', 'mouse', 60);
  await f.advance(251);
  assert.equal(f.mounts.length, 2);
  const fresh = f.mounts[1];
  assert.equal(fresh._view.disposed, 0);
  assert.equal(fresh._view.unlocked, 0);

  // The stale touch release arrives now, after the new list is already up. It must
  // be discarded rather than unlocking a list it does not own.
  f.pointer('pointerup', 'touch');
  await f.advance(2);
  assert.equal(stale._view.unlocked, 0);
  assert.equal(fresh._view.unlocked, 0, 'the stale release must not unlock the new session');
  assert.equal(fresh._view.disposed, 0);
  f.close();
});

test('scroll, cancelled pointers, focus loss, and touch movement cancel the pending opening', async () => {
  for (const cancel of ['scroll', 'wheel', 'pointercancel', 'blur', 'movement']) {
    const f = fixture(); f.pointer('pointerdown', 'touch'); await f.advance(300);
    if (cancel === 'pointercancel') f.pointer('pointercancel', 'touch');
    else if (cancel === 'movement') f.pointer('pointermove', 'touch', 80);
    else (cancel === 'blur' ? f.w : f.w.document).dispatchEvent(new f.w.Event(cancel));
    await f.advance(1000);
    assert.equal(f.mounts.length, 0, cancel); assert.equal(f.requests.length, 0, cancel); f.close();
  }
});


test('reusing the mouse pointer after release does not swallow subsequent menu clicks', async () => {
  const f = fixture(); f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60); await f.advance(250);
  assert.equal(f.pointer('pointerup').defaultPrevented, true);
  await f.advance(400);
  f.pointer('pointerdown');
  assert.equal(f.pointer('pointerup').defaultPrevented, false);
  const click = new f.w.MouseEvent('click', { bubbles: true, cancelable: true });
  f.w.document.body.dispatchEvent(click);
  assert.equal(click.defaultPrevented, false); f.close();
});

function deliverNavigation(f, kind) {
  // The long-press timer opens and requests state, so delivering it by hand lets
  // the departure be dispatched in the same task the worker reply resolves in.
  for (let i = 0; i < 4 && !f.requests.some(request => request.type === 'collector:state'); i++) f.fireNextTimer();
  assert.equal(f.requests.filter(request => request.type === 'collector:state').length, 1);
  if (kind === 'popstate') f.w.dispatchEvent(new f.w.Event('popstate'));
  else if (kind === 'hashchange') { f.w.location.hash = '#other'; f.w.dispatchEvent(new f.w.Event('hashchange')); }
  else if (kind === 'pagehide') f.w.dispatchEvent(new f.w.Event('pagehide'));
  else if (kind === 'push') f.w.history.pushState({}, '', '/spa-route');
  else throw new Error(`unknown navigation kind ${kind}`);

  f.fireNextTimer(); // worker state reply, delivered after the departure
}

for (const kind of ['popstate', 'hashchange', 'pagehide']) {
  test(`a ${kind} commit invalidation releases a pending opening during the state load`, async () => {
    const f = fixture();
    f.pointer('pointerdown', 'touch');
    deliverNavigation(f, kind);
    await f.advance(2000);
    assert.equal(f.mounts.length, 0, kind);
    // The cancelled request must not resurface as a later one either.
    assert.equal(f.requests.filter(request => request.type === 'collector:state').length, 1, kind);
    f.close();
  });
}

test('a pushed URL with no popstate is caught by the session liveness poll', async () => {
  const f = fixture();
  f.pointer('pointerdown', 'touch');
  // Isolated worlds do not observe the page's own history.pushState, so the only
  // remaining signal is the session-scoped location.href poll.
  deliverNavigation(f, 'push');
  // The push itself was never observed, so the poll is what must tear the session down.
  assert.equal(f.mounts.length, 0);
  await f.advance(1000);
  assert.equal(f.mounts.length, 0);
  assert.equal(f.requests.filter(request => request.type === 'collector:state').length, 1);
  f.close();
});

test('a press that may become a hold wakes the worker once, not on every press', async () => {
  const f = fixture();
  f.pointer('pointerdown'); f.pointer('pointerup'); f.pointer('pointerdown'); f.pointer('pointerup');
  assert.equal(f.pings.length, 1);
  f.close();
});

test('navigation while a touch is still armed cancels its delayed opening', async () => {
  const f = fixture();
  f.pointer('pointerdown', 'touch');
  await f.advance(100);
  f.w.dispatchEvent(new f.w.Event('pagehide'));
  await f.advance(1000);
  assert.equal(f.requests.length, 0);
  assert.equal(f.mounts.length, 0);
  assert.equal(f.timers(), 0);
  f.close();
});

test('temporary download feedback survives normal session teardown', async () => {
  const f = fixture();
  f.pointer('pointerdown', 'touch'); await f.advance(500);
  f.pointer('pointerup', 'touch'); await f.advance(1);
  const resultPromise = f.mounts[0].onTemporary(); await f.advance(1);
  const result = await resultPromise;
  assert.equal(result.ok, true);
  f.mounts[0].onClose(result);
  assert.equal(f.w.document.querySelector('.lakomics-list-toast').textContent, '임시 다운로드 시작됨');
  f.close();
});

test('permanent and PC temporary video saves use page-resolved media before messaging the worker', async () => {
  for (const action of ['onSave', 'onTemporary']) {
    const f = fixture();
    const mediaUrl = 'https://video.twimg.com/amplify_video/123/vid/clip.mp4';
    f.w.LakomicsForumSource.findCandidate = target => target.id === 'image' ? {
      element: target, source: 'x', type: 'video', mediaUrl: null,
      postId: '2101939591297294668', mediaIndex: 1, overallMediaIndex: 1,
      sourceUrl: 'https://x.com/AniGodoyG/status/2101939591297294668/video/1',
    } : null;
    let resolutions = 0;
    f.w.LakomicsXVideo = { resolve: async candidate => { resolutions++; return { ...candidate, mediaUrl }; } };
    f.pointer('pointerdown', 'touch'); await f.advance(500);
    f.pointer('pointerup', 'touch'); await f.advance(1);
    assert.equal(resolutions, 0, 'opening the menu must not request a save or resolve media');
    const pending = f.mounts[0][action]('games');
    for (let i = 0; i < 4; i++) await Promise.resolve();
    await f.advance(1);
    const result = await pending;
    assert.equal(result.ok, true);
    const type = action === 'onSave' ? 'collector:save' : 'collector:temporary';
    const request = f.requests.find(message => message.type === type);
    assert.equal((request.payload?.candidate || request.candidate).mediaUrl, mediaUrl);
    assert.equal(resolutions, 1);
    f.close();
  }
});

test('navigation during page-video lookup cannot submit a stale save or download', async () => {
  for (const action of ['onSave', 'onTemporary']) {
    const f = fixture(); let finish;
    f.w.LakomicsForumSource.findCandidate = target => target.id === 'image' ? {
      element: target, source: 'x', type: 'video', mediaUrl: null,
      postId: '2101939591297294668', overallMediaIndex: 1,
      sourceUrl: 'https://x.com/AniGodoyG/status/2101939591297294668/video/1',
    } : null;
    f.w.LakomicsXVideo = { resolve: candidate => new Promise(resolve => { finish = () => resolve({ ...candidate, mediaUrl: 'https://video.twimg.com/clip.mp4' }); }) };
    f.pointer('pointerdown', 'touch'); await f.advance(500);
    f.pointer('pointerup', 'touch'); await f.advance(1);
    const pending = f.mounts[0][action]('games');
    f.w.dispatchEvent(new f.w.Event('popstate'));
    finish(); await pending; await f.advance(1);
    assert.equal(f.requests.some(message => ['collector:save', 'collector:temporary'].includes(message.type)), false);
    f.close();
  }
});

test('an idle page runs no session watch, so a URL change alone tears nothing down', async () => {
  const f = fixture();
  await f.advance(5000);
  assert.equal(f.timers(), 0);
  f.w.history.pushState({}, '', '/idle-route');
  await f.advance(5000);
  assert.equal(f.timers(), 0);
  f.pointer('pointerdown', 'touch');
  await f.advance(500); f.pointer('pointerup', 'touch');
  await f.advance(1);
  assert.equal(f.mounts.length, 1);
  const view = f.mounts[0]._view;
  // The list dismisses itself; the watcher must stop with the session and leave
  // no permanent idle timer behind.
  f.mounts[0].onClose({});
  await f.advance(5000);
  assert.equal(view.disposed, 1);
  assert.equal(f.timers(), 0);
  f.close();
});

test('navigation bypasses the busy and input locks the guarded dismissal respects', async () => {
  const locked = fixture();
  locked.pointer('pointerdown', 'touch');
  await locked.advance(500);
  const held = locked.mounts[0];
  const view = held._view;
  assert.equal(held.inputLocked, true);
  // The controller disposes unconditionally; it never calls the ordinary guarded
  // dismissal, so the list's lock cannot block navigation.
  assert.equal(view.closeResult, 'unset');
  locked.w.dispatchEvent(new locked.w.Event('popstate'));
  await locked.advance(1);
  assert.equal(view.disposed, 1);
  assert.equal(view.closeResult, 'unset');
  assert.equal(locked.w.document.querySelector('div[id]'), null);
  assert.equal(locked.timers(), 0);
  // The pending release-time unlock must not run after the list is gone.
  locked.pointer('pointerup', 'touch');
  await locked.advance(500);
  assert.equal(view.unlocked, 0);
  locked.close();

  const saving = fixture();
  saving.pointer('pointerdown', 'touch');
  await saving.advance(500);
  const busy = saving.mounts[0];
  const busyView = busy._view;
  busy.onSave('games');
  assert.equal(busyView.disposed, 0);
  saving.w.dispatchEvent(new saving.w.Event('popstate'));
  await saving.advance(1);
  assert.equal(busyView.disposed, 1);
  // Disposal reports no save outcome through the menu, and no menu success toast
  // is raised for a departed session; only the page-level save status remains.
  assert.equal(saving.w.document.querySelector('.lakomics-list-toast:not(.save)'), null);
  saving.close();
});

test('a save that completed before departure keeps its side effects and is not resubmitted', async () => {
  const f = fixture();
  let release = null;
  const saved = [];
  f.w.LakomicsXGalleryRuntime = { markSaved: (url, info) => saved.push([url, info]) };
  f.w.chrome.runtime.sendMessage = (message, callback) => {
    f.requests.push(message);
    if (message.type === 'collector:save') { release = () => callback({ ok: true, status: 'captured', captureStatus: 'pending' }); return; }
    f.w.setTimeout(() => callback(f.w.lakomicsStateReply({ preferences: { autoLikeOnSave: false } })), 0);
  };
  f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60);
  await f.advance(251); // long-press delay, then the queued worker state reply
  assert.equal(f.mounts.length, 1);
  const options = f.mounts[0];
  const pending = options.onSave('games');
  assert.equal(f.requests.filter(request => request.type === 'collector:save').length, 1);
  // The worker accepted the capture, but the page navigated before the list could
  // receive that result.
  f.w.dispatchEvent(new f.w.Event('popstate'));
  await f.advance(1);
  assert.equal(options._view.disposed, 1);
  // The menu returned as soon as the request was sent; the already-accepted result
  // still lands afterwards with its side effects and is never resubmitted.
  { const early = await pending; assert.equal(early.ok, true); assert.equal(early.pending, true); }
  assert.match(f.w.document.querySelector('.lakomics-list-toast.save.pending').textContent, /저장 중/);
  release();
  await f.advance(1);
  const done = f.w.document.querySelector('.lakomics-list-toast.save.success');
  assert.match(done.getAttribute('aria-label'), /서버 저장됨/);
  assert.match(done.textContent, /서버 저장됨.*PC 수신 대기.*게임/);
  assert.deepEqual(saved.map(([url]) => url), ['https://example.test/image.jpg']);
  assert.equal(f.requests.filter(request => request.type === 'collector:save').length, 1);
  assert.equal(f.mounts[0]._view.disposed, 1);
  f.close();
});

test('the visible capture receipt distinguishes new, pending duplicate and imported duplicate', async () => {
  const f = fixture();
  try {
    let result;
    f.w.chrome.runtime.sendMessage = (message, callback) => {
      if (message.type === 'collector:save') callback(result);
      else f.w.setTimeout(() => callback(f.w.lakomicsStateReply({})), 0);
    };
    for (const [status, captureStatus, wording] of [
      ['captured', 'pending', /저장됨.*PC 수신 대기/],
      ['duplicate', 'pending', /이미 있음.*PC 수신 대기/],
      ['duplicate', 'imported', /이미 있음.*PC 반영 완료/],
    ]) {
      result = {ok:true, status, captureStatus};
      f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60); await f.advance(251);
      f.pointer('pointerup');
      const menu = f.mounts.at(-1);
      menu.onClose(await menu.onSave('games')); await f.advance(400);
      assert.match(f.w.document.querySelector('.save.success').textContent, wording);
    }
  } finally { f.close(); }
});

test('a delayed save callback cannot report into a reopened session', async () => {
  const f = fixture();
  let release = null;
  f.w.chrome.runtime.sendMessage = (message, callback) => {
    f.requests.push(message);
    if (message.type === 'collector:save') { release = () => callback({ ok: false, code: 'offline' }); return; }
    f.w.setTimeout(() => callback(f.w.lakomicsStateReply({})), 0);
  };
  f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60);
  await f.advance(251); // long-press delay, then the queued worker state reply
  const stale = f.mounts[0];
  const pending = stale.onSave('games');
  f.w.dispatchEvent(new f.w.Event('popstate'));
  await f.advance(1);
  // The menu is released immediately; the late failure is reported only by the
  // page-level save status (with a retry), never into a menu session.
  { const early = await pending; assert.equal(early.ok, true); assert.equal(early.pending, true); }
  release();
  await f.advance(1);
  const failure = f.w.document.querySelector('.lakomics-list-toast.save.error');
  assert.equal(failure.textContent.startsWith('서버 연결 실패 · 게임'), true);
  assert.equal(failure.querySelector('button').getAttribute('aria-label'), '다시 시도');

  f.pointer('pointerup'); await f.advance(400);
  f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60);
  await f.advance(251); // the reopened session loads its own state
  assert.equal(f.mounts.length, 2);
  const fresh = f.mounts[1];
  assert.equal(fresh._view.disposed, 0);
  await f.advance(1);
  // The failure belongs to the departed session: no menu toast and no error state
  // on the freshly mounted list; only the page-level save status keeps its retry.
  assert.equal(f.w.document.querySelector('.lakomics-list-toast:not(.save)'), null);
  assert.ok(f.w.document.querySelector('.lakomics-list-toast.save.error button'));
  assert.equal(fresh._view.disposed, 0);
  assert.equal(stale._view.disposed, 1);
  f.close();
});

test('background saves count concurrently, retry resubmits once, and permanent failures offer no retry', async () => {
  const f = fixture();
  const replies = [];
  f.w.chrome.runtime.sendMessage = (message, callback) => {
    f.requests.push(message);
    if (message.type === 'collector:save') { replies.push(callback); return; }
    f.w.setTimeout(() => callback(f.w.lakomicsStateReply({ preferences: { autoLikeOnSave: false } })), 0);
  };
  f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60);
  await f.advance(251);
  const options = f.mounts[0];
  await options.onSave('games'); await options.onSave('games');
  const status = () => f.w.document.querySelector('.lakomics-list-toast.save');
  const failure = () => f.w.document.querySelector('.lakomics-list-toast.save.error');
  assert.equal(status().querySelector('.lakomics-save-chip').textContent, '2');
  replies[0]({ ok: false, code: 'offline' }); await f.advance(1);
  assert.equal(failure().querySelector('button').getAttribute('aria-label'), '다시 시도');
  failure().querySelector('button').click(); await f.advance(1);
  assert.equal(f.requests.filter(request => request.type === 'collector:save').length, 3);
  assert.deepEqual(f.requests.filter(request => request.type === 'collector:save').map(request => request.payload.classificationId), ['games', 'games', 'games']);
  replies[1]({ ok: true, status: 'captured', captureStatus: 'pending' }); await f.advance(1);
  assert.match(status().getAttribute('aria-label'), /서버 저장됨 · PC 수신 대기 · 게임 · 남은 저장 1개/);
  assert.match(status().querySelector('.lakomics-save-text').textContent, /PC 수신 대기.*게임/);
  assert.equal(status().querySelector('.lakomics-save-chip').textContent, '1');
  replies[2]({ ok: false, code: 'revoked' }); await f.advance(1);
  assert.match(status().textContent, /다시 연결 필요 · 게임/);
  assert.equal(failure().querySelector('[aria-label="다시 시도"]'), null);
  failure().querySelector('[aria-label="닫기"]').click();
  assert.equal(failure(), null);
  f.close();
});

test('a later save cannot erase a failure or change its original destination on retry', async () => {
  const f = fixture(), jobs = [];
  try {
    f.w.LakomicsClassificationTree.createModel = () => ({ path: id => [{ name: id === 'games' ? '게임' : '영화' }] });
    f.w.chrome.runtime.sendMessage = (message, callback) => {
      if (message.type === 'collector:save') jobs.push({ payload: message.payload, callback });
      else f.w.setTimeout(() => callback(f.w.lakomicsStateReply({})), 0);
    };
    for (const folder of ['games', 'films']) {
      f.pointer('pointerdown'); f.pointer('pointermove', 'mouse', 60); await f.advance(251);
      f.pointer('pointerup');
      const menu = f.mounts.at(-1);
      menu.onClose(await menu.onSave(folder)); await f.advance(400);
    }
    jobs[0].callback({ok:false, code:'offline'}); await f.advance(100);
    jobs[1].callback({ok:true, status:'captured', captureStatus:'pending'}); await f.advance(1);
    assert.match(f.w.document.querySelector('.save.success').textContent, /영화/);
    await f.advance(10000);
    const failure = f.w.document.querySelector('.save.error');
    assert.match(failure.textContent, /게임/);
    failure.querySelector('[aria-label="다시 시도"]').click();
    assert.deepEqual(jobs[2].payload, jobs[0].payload);
    assert.equal(failure.isConnected, false);
  } finally { f.close(); }
});

// Drives a press on an arbitrary element, with a candidate finder that, like the
// real one, resolves any <video> or <img> ancestor of the target.
function playerFixture(html) {
  const f = fixture();
  const holder = f.w.document.createElement('div'); holder.innerHTML = html; f.w.document.body.append(holder);
  // Like the X and video.js sources, a press anywhere inside a player (control bar
  // included) resolves to that player's media, so only the control check can stop it.
  f.w.LakomicsForumSource.findGenericCandidate = () => null;
  f.w.LakomicsForumSource.findCandidate = target => {
    for (let node = target; node && node !== f.w.document.body; node = node.parentElement) {
      const media = node.matches('img, video, audio') ? node : node.querySelector('img, video, audio');
      if (media) return { element: media, type: media.tagName === 'IMG' ? 'image' : 'video', mediaUrl: 'https://example.test/media.bin' };
    }
    return null;
  };
  const press = async (selector, { input = 'mouse', y = 40, hold = 600 } = {}) => {
    const target = f.w.document.querySelector(selector);
    const fire = (type, x) => {
      const event = new f.w.MouseEvent(type, { bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y, button: 0 });
      Object.defineProperties(event, { pointerId: { value: 7 }, pointerType: { value: input } });
      target.dispatchEvent(event);
    };
    fire('pointerdown', 40);
    if (input === 'mouse') fire('pointermove', 70);
    await f.advance(hold);
    fire('pointerup', 70);
    await f.advance(1);
    return f.mounts.length;
  };
  return { f, press };
}

test('a drag that starts on a player control never opens the picker', async () => {
  const cases = {
    'range input over a video': '<div><video id="v"></video><input id="c" type="range"></div>',
    'YouTube progress bar container': '<div class="html5-video-player"><video id="v"></video><div class="ytp-chrome-bottom"><div class="ytp-progress-bar-container"><div id="c"></div></div></div></div>',
    'X scrubber': '<div data-testid="videoPlayer"><video id="v"></video><div data-testid="videoPlayerControls"><div data-testid="scrubber"><div id="c"></div></div></div></div>',
    'role slider': '<div><video id="v"></video><div id="c" role="slider"></div></div>',
    'player button': '<div class="video-js"><video id="v"></video><div class="vjs-control-bar"><button id="c"><span></span></button></div></div>',
    'generic progress class in a player': '<div class="my-player"><video id="v"></video><div class="seek-progress-bar"><i id="c"></i></div></div>',
  };
  for (const [name, html] of Object.entries(cases)) {
    const { f, press } = playerFixture(html);
    assert.equal(await press('#c'), 0, name);
    assert.equal(f.requests.length, 0, name);
    f.close();
  }
});

test('the same drag on the media itself or on an image still opens the picker', async () => {
  for (const html of ['<img id="c">', '<div class="html5-video-player"><video id="c"></video><div class="ytp-chrome-bottom"></div></div>', '<div data-testid="videoPlayer"><video></video><div id="c"></div></div>']) {
    const { f, press } = playerFixture(html);
    assert.equal(await press('#c'), 1, html);
    f.close();
  }
});

test('native video controls: the bottom 50 px is ignored, the rest opens', async () => {
  for (const [y, expected] of [[395, 0], [350, 0], [349, 1], [100, 1]]) {
    const { f, press } = playerFixture('<video id="c" controls></video>');
    f.w.document.querySelector('#c').getBoundingClientRect = () => ({ top: 0, bottom: 400, left: 0, right: 600, width: 600, height: 400 });
    assert.equal(await press('#c', { y }), expected, `y=${y}`);
    f.close();
  }
  // Without the controls attribute the whole element stays collectable.
  const { f, press } = playerFixture('<video id="c"></video>');
  f.w.document.querySelector('#c').getBoundingClientRect = () => ({ top: 0, bottom: 400 });
  assert.equal(await press('#c', { y: 395 }), 1);
  f.close();
});

test('a touch long-press on a slider never opens the picker, but on the media it does', async () => {
  const slider = playerFixture('<div><video id="v"></video><input id="c" type="range"></div>');
  assert.equal(await slider.press('#c', { input: 'touch' }), 0);
  assert.equal(slider.f.requests.length, 0);
  slider.f.close();
  const media = playerFixture('<video id="c"></video>');
  assert.equal(await media.press('#c', { input: 'touch' }), 1);
  media.f.close();
});

test('unlabeled custom video controls (e.g. X volume) are caught by value attributes or volume names', async () => {
  const cases = {
    'aria value slider without role': '<div data-testid="videoPlayer"><video id="v"></video><div aria-valuenow="40" aria-valuemax="100"><div id="c"></div></div></div>',
    'volume test id': '<div data-testid="videoPlayer"><video id="v"></video><div data-testid="volumeControl"><div id="c"></div></div></div>',
    'Korean volume label': '<div data-testid="videoPlayer"><video id="v"></video><div aria-label="볼륨"><div id="c"></div></div></div>',
  };
  for (const [name, html] of Object.entries(cases)) {
    const { f, press } = playerFixture(html);
    assert.equal(await press('#c'), 0, name);
    f.close();
  }
  // Image carousels are often called "slider"; images inside them stay collectable.
  const { f, press } = playerFixture('<div class="image-slider"><img id="c"></div>');
  assert.equal(await press('#c'), 1);
  f.close();
});

for (const translated of [false, true]) test(`collector bridge carries popover text only: ${translated}`, async () => {
  const f = fixture();
  await f.advance(0);
  const lines = [{original: 'hello', korean: '안녕'}];
  const candidate = f.w.LakomicsForumSource.findCandidate(f.w.document.querySelector('img'));
  const opening = f.contextCollector().open(candidate, {x: 40, y: 40}, 'mouse', translated ? {imageText: lines} : {});
  await f.advance(0); await opening;
  assert.equal(f.mounts.length, 1);
  await f.mounts[0].onSave('games');
  await f.advance(0);
  const saved = f.requests.find(message => message.type === 'collector:save');
  assert.ok(saved);
  if (translated) assert.deepEqual(JSON.parse(JSON.stringify(saved.payload.imageText)), lines);
  else assert.equal('imageText' in saved.payload, false);
  assert.equal('imageText' in saved.payload.candidate, false);
  f.close();
});
