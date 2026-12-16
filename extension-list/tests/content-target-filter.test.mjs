import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';

const forumSource = await readFile(new URL('../src/forum-source.js', import.meta.url), 'utf8');
const xSource = await readFile(new URL('../src/x-source.js', import.meta.url), 'utf8');
const contentSource = await readFile(new URL('../src/content.js', import.meta.url), 'utf8');

function page(url, html, { includeX = false } = {}) {
  const dom = new JSDOM(`<!doctype html><body>${html}</body>`, { url, runScripts: 'outside-only' });
  const w = dom.window;
  w.eval(forumSource);
  if (includeX) w.eval(xSource);
  const find = (selector, touchPoint = null) => {
    const target = w.document.querySelector(selector);
    assert.ok(target, `missing test element: ${selector}`);
    return w.LakomicsForumSource.findCandidate(target)
      ?? w.LakomicsXSource?.findCandidate(target, touchPoint)
      ?? w.LakomicsForumSource.findGenericCandidate(target)
      ?? null;
  };
  return { w, doc: w.document, find, close: () => w.close() };
}

function setSize(node, width, height) {
  node.getBoundingClientRect = () => ({ left: 0, top: 0, right: width, bottom: height, width, height });
}

test('X: dragging tweet text, blank areas, headers, avatars, or timeline gutter never hijacks a nearby video', () => {
  const f = page('https://x.com/home', `
    <header role="banner"><a href="/home"><img id="nav-img" src="https://pbs.twimg.com/media/nav.jpg"></a></header>
    <div id="timeline-gutter">
      <div id="feed-wrapper">
        <article data-testid="tweet">
          <div id="tweet-padding">
            <div data-testid="UserAvatar-Container-alice"><img id="avatar" src="https://pbs.twimg.com/profile_images/1/a.jpg"></div>
            <div data-testid="User-Name"><span id="author-name">Alice</span></div>
            <div data-testid="tweetText"><span id="tweet-text">Check out this clip</span><img id="emoji" src="https://abs.twimg.com/emoji/v2/svg/1f600.svg"></div>
            <div data-testid="tweetPhoto"><a href="/alice/status/100/photo/1"><img id="real-photo" src="https://pbs.twimg.com/media/REALPHOTO?format=jpg&name=small"></a></div>
            <div data-testid="videoComponent">
              <div data-testid="videoPlayer">
                <video id="real-video" src="https://video.twimg.com/tweet_video/CLIP.mp4"></video>
                <div id="video-overlay"></div>
              </div>
            </div>
            <div id="action-bar"><span id="blank-footer">12:00 PM</span></div>
            <a href="/alice/status/100"><time datetime="2026-12-17T00:00:00Z"></time></a>
          </div>
        </article>
      </div>
    </div>
    <div data-testid="sidebarColumn">
      <article><a href="/trend/status/999/photo/1"><img id="sidebar-img" src="https://pbs.twimg.com/media/TREND.jpg"></a></article>
    </div>
  `, { includeX: true });
  try {
    // Non-content areas MUST return null
    for (const sel of ['#timeline-gutter', '#feed-wrapper', '#tweet-padding', '#avatar', '#author-name', '#tweet-text', '#emoji', '#blank-footer', '#nav-img', '#sidebar-img']) {
      assert.equal(f.find(sel), null, `X non-content ${sel} must not trigger collector`);
    }
    // Real tweet photo and video player surface MUST still work
    const photo = f.find('#real-photo');
    assert.equal(photo?.source, 'x');
    assert.equal(photo?.type, 'image');
    assert.equal(photo?.mediaUrl, 'https://pbs.twimg.com/media/REALPHOTO?format=jpg&name=orig');

    for (const sel of ['#real-video', '#video-overlay']) {
      const video = f.find(sel);
      assert.equal(video?.source, 'x', sel);
      assert.equal(video?.type, 'video', sel);
      assert.equal(video?.mediaUrl, 'https://video.twimg.com/tweet_video/CLIP.mp4', sel);
    }
  } finally { f.close(); }
});

test('mobile.x.com never falls through to generic web candidate matching', () => {
  const f = page('https://mobile.x.com/home', `
    <article><img id="avatar" src="https://pbs.twimg.com/profile_images/1/a.jpg"></article>
  `, { includeX: true });
  try {
    assert.equal(f.find('#avatar'), null);
  } finally { f.close(); }
});

test('Arca Live: only real post/comment/viewer media is collectable; chrome, lists, previews, banners, emoticons, and write editor are ignored', () => {
  const f = page('https://arca.live/b/art/123456', `
    <header class="navbar"><a href="/"><img id="site-logo" src="https://arca.live/static/logo.png"></a></header>
    <div class="board-title">
      <img id="channel-icon" src="https://ac.namu.la/icon.png">
      <img id="channel-banner" src="https://ac.namu.la/banner.jpg">
    </div>
    <aside class="sidebar">
      <div class="ad-wrapper"><img id="ad-img" src="https://ac.namu.la/ad.jpg"></div>
      <img id="sidebar-thumb" src="https://ac.namu.la/side.jpg">
    </aside>
    <div class="article-body">
      <div class="user-info"><img id="user-badge" src="https://ac.namu.la/badge.png"></div>
      <div class="fr-view article-content">
        <p id="post-text">본문 텍스트</p>
        <p><a href="https://ac-o.arca.live/20261217/art1.png"><img id="post-img" src="https://ac-o.arca.live/20261217/art1.png" width="1000" height="1200"></a></p>
        <p><img id="post-jpg" src="https://ac-o.arca.live/20261217/small.jpg" width="900" height="900"></p>
        <p><video id="post-video" src="https://ac-o.arca.live/20261217/anim.mp4" width="600" height="600"></video></p>
        <p><img id="post-emoticon" class="emoticon" src="https://ac.namu.la/emo1.png" width="100" height="100"></p>
        <p><video id="post-video-emoticon" class="emoticon" src="https://ac.namu.la/emo2.mp4" width="100" height="100"></video></p>
        <p><a id="post-zip" href="https://arca.live/files/pack.zip">pack.zip</a></p>
        <p><a id="post-normal-link" href="https://arca.live/b/art/999999">다른 글</a></p>
      </div>
    </div>
    <div class="comment-wrapper">
      <div class="comment-item">
        <div class="user-info"><img id="cmt-avatar" src="https://ac.namu.la/avatar.png"></div>
        <div class="message">
          <img id="cmt-emoticon" class="emoticon" src="https://ac.namu.la/emo3.png" width="100" height="100">
          <img id="cmt-upload" src="https://ac-o.arca.live/20261217/cmt_art.webp" width="800" height="600">
        </div>
      </div>
    </div>
    <div class="article-list list-table">
      <a class="vrow" href="/b/art/123455">
        <div class="vrow-preview"><img id="list-preview" src="https://ac.namu.la/thumb.jpg" width="300" height="200"></div>
      </a>
    </div>
    <div role="dialog" class="modal">
      <img id="viewer-img" src="https://ac-o.arca.live/20261217/full.png" width="1600" height="1200">
    </div>
  `);
  try {
    for (const sel of ['#site-logo', '#channel-icon', '#channel-banner', '#ad-img', '#sidebar-thumb', '#user-badge', '#post-text', '#post-emoticon', '#post-video-emoticon', '#post-normal-link', '#cmt-avatar', '#cmt-emoticon', '#list-preview']) {
      assert.equal(f.find(sel), null, `Arca Live non-content ${sel} must be ignored`);
    }

    const postImg = f.find('#post-img');
    assert.equal(postImg?.source, 'arca');
    assert.equal(postImg?.type, 'image');
    assert.equal(postImg?.mediaUrl, 'https://ac-o.arca.live/20261217/art1.png?type=orig');

    // Fast JPEG optimization for <=1280px stays intact
    const postJpg = f.find('#post-jpg');
    assert.equal(postJpg?.mediaUrl, 'https://ac-o.arca.live/20261217/small.jpg');

    assert.equal(f.find('#post-video')?.type, 'video');
    assert.equal(f.find('#post-zip')?.type, 'file');
    assert.equal(f.find('#cmt-upload')?.mediaUrl, 'https://ac-o.arca.live/20261217/cmt_art.webp?type=orig');
    assert.equal(f.find('#viewer-img')?.mediaUrl, 'https://ac-o.arca.live/20261217/full.png?type=orig');
  } finally { f.close(); }
});

test('Arca Live write editor images never trigger drag-to-save', () => {
  const f = page('https://arca.live/b/art/write', `
    <form id="article_write_form">
      <div class="write-body">
        <div class="fr-element fr-view" contenteditable="true">
          <p><img id="draft-img" src="https://ac-o.arca.live/20261217/draft.png" width="800" height="600"></p>
        </div>
      </div>
    </form>
  `);
  try {
    assert.equal(f.find('#draft-img'), null);
  } finally { f.close(); }
});

test('Generic web: real content images work while navbar logos, tiny icons, SVG icons, avatars, and generic /download page links are ignored', () => {
  const f = page('https://blog.example.test/post/1', `
    <header><a href="/"><img id="header-logo" src="https://blog.example.test/logo.png"></a><a id="nav-download" href="https://blog.example.test/download">Download App</a></header>
    <main>
      <img id="tiny-icon" src="https://blog.example.test/icon.png">
      <img id="svg-icon" src="https://blog.example.test/star.svg">
      <img id="avatar-img" class="user-avatar avatar" src="https://blog.example.test/u.jpg">
      <button type="button"><img id="btn-icon" src="https://blog.example.test/share.png"></button>
      <a id="page-download" href="https://blog.example.test/download">Get App</a>
      <a id="real-zip" href="https://blog.example.test/files/art.zip">art.zip</a>
      <img id="real-art" src="https://blog.example.test/art/piece.png">
    </main>
  `);
  try {
    setSize(f.doc.querySelector('#header-logo'), 200, 60);
    setSize(f.doc.querySelector('#tiny-icon'), 32, 32);
    setSize(f.doc.querySelector('#svg-icon'), 240, 240);
    setSize(f.doc.querySelector('#avatar-img'), 120, 120);
    setSize(f.doc.querySelector('#btn-icon'), 40, 40);
    setSize(f.doc.querySelector('#real-art'), 800, 600);

    for (const sel of ['#header-logo', '#nav-download', '#tiny-icon', '#svg-icon', '#avatar-img', '#btn-icon', '#page-download']) {
      assert.equal(f.find(sel), null, `generic web non-content ${sel} must be ignored`);
    }
    assert.equal(f.find('#real-art')?.mediaUrl, 'https://blog.example.test/art/piece.png');
    assert.equal(f.find('#real-zip')?.type, 'file');
  } finally { f.close(); }
});

test('content.js ignores drags inside editable editors and Lakomics translation cards', async () => {
  const dom = new JSDOM(`<!doctype html><body>
    <div contenteditable="true"><img id="editable-img" src="https://example.test/a.png"></div>
    <div class="lakomics-translation"><span id="tr-text">번역된 텍스트</span></div>
  </body>`, { url: 'https://example.test/', runScripts: 'outside-only' });
  const w = dom.window;
  let mounts = 0, timerId = 0;
  const timers = new Map();
  w.setTimeout = (fn, ms) => { const id = ++timerId; timers.set(id, { fn, ms }); return id; };
  w.clearTimeout = id => timers.delete(id);
  // Deliberately permissive finder to prove content.js itself blocks editable & extension UI targets.
  w.LakomicsForumSource = {
    findCandidate: target => ({ element: target, type: 'image', mediaUrl: 'https://example.test/a.png' }),
    findGenericCandidate: () => null,
  };
  w.LakomicsArcCollector = { mount() { mounts += 1; return { host: w.document.createElement('div'), dispose() {} }; } };
  w.chrome = { runtime: { sendMessage(_m, cb) { cb?.({ ok: true, state: { classifications: { entries: [{ id: 'g', name: 'G', parentId: null }] }, profile: { preferences: {} } } }); } } };
  w.eval(contentSource);

  for (const sel of ['#editable-img', '#tr-text']) {
    const el = w.document.querySelector(sel);
    for (const [type, x] of [['pointerdown', 10], ['pointermove', 60]]) {
      const ev = new w.MouseEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: 10, button: 0 });
      Object.defineProperties(ev, { pointerId: { value: 1 }, pointerType: { value: 'mouse' } });
      el.dispatchEvent(ev);
    }
    for (const [, t] of [...timers]) t.fn();
    timers.clear();
  }
  assert.equal(mounts, 0);
  w.close();
});
