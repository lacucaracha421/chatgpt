// The opening itself: box, pack in hand, tear, pull, slide, peel, spotlight, keep.
'use strict';
{
const $ = id => document.getElementById(id);
const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v)), mix = (a, b, t) => a + (b - a) * t;
const smooth = t => { t = clamp(t); return t * t * (3 - 2 * t); }, outCubic = t => 1 - Math.pow(1 - clamp(t), 3);
const hex = h => [1, 3, 5].map(i => Math.pow(parseInt(h.slice(i, i + 2), 16) / 255, 1.4));
const TIERS = ['n', 'r', 'sr', 'ssr', 'ur', 'lr'], rank = c => TIERS.indexOf(c.tier);
const GLOW = [[.5, .5, .5], [.55, .7, .95], [.45, .62, 1], [.72, .45, 1], [1, .52, .22], [1, .84, .52]];
const PACK = [1.14, 2.06], CARD = [.98, .98 * 880 / 630], REST = .915, PEEK = .31, DEEP = 4.2, FOV = 32 * Math.PI / 180;
const YAW = Q.axis([0, 1, 0], Math.PI), HOME = [0, -4.1, 0];

const SAMPLE = {
  n: { id: 'n1', tier: 'n', name: '로잘린', en: 'Rosalyn', series: '항구 마을 베이커리', no: '012', set: 'LK01', level: 3, tint: '#e59a3c', first: '2026.11.02', art: 'n', was: 2 },
  r: { id: 'r1', tier: 'r', name: '숲등이', en: 'Sprout', series: '숲의 등불', no: '047', set: 'LK01', level: 1, tint: '#7fae3a', first: '2026.12.25', art: 'r' },
  sr: { id: 's1', tier: 'sr', name: '이안 로웰', en: 'Ian Lowell', series: '은화 들판', no: '083', set: 'LK01', level: 2, tint: '#3f78d8', first: '2026.12.09', art: 'sr', was: 1 },
  ssr: { id: 'x1', tier: 'ssr', name: '시안', en: 'Cyan', series: '네온 택배국', no: '128', set: 'LK01', level: 1, tint: '#7a5cff', first: '2026.12.25', art: 'ssr-bg', cut: 'ssr-cut' },
  ur: { id: 'u1', tier: 'ur', name: '벨카노스', en: 'Velkanos', series: '흑요 화산', no: '151', set: 'LK01', level: 1, tint: '#e2341d', first: '2026.12.25', art: 'ur-bg', cut: 'ur-cut' },
  lr: { id: 'l1', tier: 'lr', name: '루미엘라', en: 'Lumiella', series: '별의 서고', no: '160', set: 'LK01', level: 1, tint: '#e9c46a', first: '2026.12.25', art: 'lr-bg', cut: 'lr-cut' },
};
// `window.REAL` ({ cards, pack }) swaps in other art; without it the generated samples are used.
const REAL = window.REAL, POOL = Object.fromEntries(TIERS.map(t => [t, REAL ? REAL.cards.filter(c => c.tier === t) : [SAMPLE[t]]]));
const COVER = REAL?.pack || { scene: 'lr-bg', back: 'ur-cut', hero: 'lr-cut', left: 'ur-cut', right: 'ssr-cut' };
const DRAWS = { lr: ['n', 'r', 'sr', 'ssr', 'lr'], ur: ['n', 'r', 'sr', 'ssr', 'ur'], ssr: ['n', 'n', 'r', 'sr', 'ssr'], sr: ['n', 'n', 'r', 'r', 'sr'] };

const canvas = $('stage'), reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
let R, tex = {}, faces = {}, images = {};
let time = 0, phase = 'load', since = 0, view = 'open', best = 'lr';
const cam = { pitch: .42, dist: 9, at: [0, 0, 1.2], pos: [0, 0, 0], q: Q.id(), to: { pitch: .42, dist: 9, at: [0, 0, 1.2] }, rate: 3.2 };
const light = { dim: 1, to: 1, glow: 0, color: [1, 1, 1] };
let W = 1, H = 1, unit = .001, MID = 1; const FOOT = 104;   // the buttons keep the lower strip
                   // view-space units per CSS pixel at depth 1
let slots = [], album = null, pack = null, strip = null, cards = [], bits = [], gallery = [], zoom = -1;
const ptr = { x: 0, y: 0, nx: 0, ny: 0, down: false, sx: 0, sy: 0, vx: 0, vy: 0, t: 0, moved: 0, grab: null };

// ---------------------------------------------------------------- poses
const pose = (p = [0, 0, 0], q = Q.id(), s = 1) => ({ p, q, s });
const compose = (a, b) => pose(V.add(a.p, Q.rot(a.q, V.mul(b.p, a.s))), Q.mul(a.q, b.q), a.s * b.s);
const eye = () => pose(cam.pos, cam.q);
const toWorld = b => compose(eye(), b);
const toView = b => { const i = Q.inv(cam.q); return pose(Q.rot(i, V.sub(b.p, cam.pos)), Q.mul(i, b.q), b.s); };
const matrix = b => M.trs(b.p, b.q, b.s);
function chase(b, to, rate, dt) { const k = 1 - Math.exp(-rate * dt); b.p = V.mix(b.p, to.p, k); b.q = Q.slerp(b.q, to.q, k); b.s = mix(b.s, to.s, k); }
// Pointer in view space at a given depth.
const handAt = (depth, x = ptr.x, y = ptr.y) => [(x - W / 2) * unit * depth, -(y - MID) * unit * depth, -depth];
// Ray through the pointer against a card-like plane; returns local coordinates.
function hit(b, size, x = ptr.x, y = ptr.y) {
  const i = Q.inv(b.q), dir = Q.rot(i, V.norm(handAt(1, x, y))), from = Q.rot(i, V.mul(b.p, -1)); if (Math.abs(dir[2]) < 1e-4) return null;
  const t = -from[2] / dir[2]; if (t < 0) return null; const l = V.mul(V.add(from, V.mul(dir, t)), 1 / b.s);
  return { x: l[0], y: l[1], inside: Math.abs(l[0]) < size[0] / 2 && Math.abs(l[1]) < size[1] / 2 };
}
function screen(b, local) { const p = V.add(b.p, Q.rot(b.q, V.mul(local, b.s))); return [W / 2 + p[0] / (-p[2] * unit), MID - p[1] / (-p[2] * unit)]; }

function solveCamera() {
  const c = Math.cos(cam.pitch), s = Math.sin(cam.pitch); cam.pos = V.add(cam.at, [0, -c * cam.dist, s * cam.dist]);
  cam.q = Q.basis([1, 0, 0], [0, s, c], [0, -c, s]);
}
function aimCamera(pitch, dist, at, rate = 3.2) { cam.to = { pitch, dist, at }; cam.rate = rate; }
const fit = (w, h) => Math.max(h * H / (H - FOOT), w * H / W) / (2 * Math.tan(FOV / 2));
const depthFor = (w, h) => Math.max(DEEP, fit(w, h));

// ---------------------------------------------------------------- flow
function go(next) {
  phase = next; since = 0; ptr.grab = null; document.body.dataset.phase = next;
  const act = $('act'), hint = $('hint');
  const words = {
    box: ['팩을 위로 끌어 꺼내기', '팩 꺼내기'], hand: ['윗부분을 오른쪽으로 밀어 뜯기', '뜯기'], open: ['카드를 위로 당겨 꺼내기', '카드 꺼내기'],
    stack: ['카드를 옆으로 밀기', '다음 카드'], peel: ['끝을 잡고 천천히 넘기기', '뒤집기'], show: ['', '카드 펼치기'], done: ['', '다시 하나 뜯기'],
  }[next];
  hint.classList.toggle('on', !!(words && words[0])); hint.dataset.for = words && words[0] ? next : ''; if (words && words[0]) hint.textContent = words[0];
  act.hidden = !words; if (words) act.textContent = words[1];
  $('skip').hidden = !['hand', 'open', 'stack', 'peel'].includes(next); $('turn').hidden = next !== 'hand';
  $('choose').hidden = next !== 'result'; $('spots').hidden = next !== 'result'; $('trial').hidden = next !== 'box' || view !== 'open';
  if (next === 'result') choose();
}
const step = () => ({ box: () => lift(slots.find(s => !s.gone && s.row === 0 && s.col === 1) || slots.find(s => !s.gone)), hand: autoTear, open: () => pullOut(0), stack: () => fling(1.2), peel: () => unveil([0, 1, 0]), show: spread, done: restart }[phase]?.());

function restart() {
  light.rise = 0; cards = []; timers = []; album = null; strip = null; pack = null; light.to = 1; light.glow = 0;
  if (!slots.some(s => !s.gone)) fillBox(); aimBox(); $('done').classList.remove('on'); go('box');
}
function aimBox() { aimCamera(.40, Math.max(8.6, fit(4.9, 4.45)), [0, 0, 1.62], 2.6); }
function fillBox() {
  slots = []; for (let row = 0; row < 4; row++) for (let col = 0; col < 3; col++) slots.push({ row, col, up: 0, lean: 0, sway: Math.sin(row * 5.1 + col * 2.3), gone: false });
}
function slotPose(s) {
  const lean = -.10 + s.sway * .018 + s.lean;
  return pose([(s.col - 1) * 1.20 + s.sway * .012, -.80 + s.row * .46 + .10, 1.13 + s.up], Q.mul(Q.axis([1, 0, 0], Math.PI / 2 + lean), Q.axis([0, 0, 1], s.sway * .012)));
}

let deals = 0;
function deal() {
  const list = DRAWS[best].map((t, i) => { const c = POOL[t][(deals + i) % POOL[t].length]; return { ...c, key: c.id, id: t + i }; });
  if (list[0].key === list[1].key) list[1] = { ...list[1], was: 3, level: 4 };
  deals++; cards = list.map((data, i) => ({ data, i, deal: deals, pose: pose(), state: 'pack', bend: [1, 0, 0], v: [0, 0], off: [0, 0], roll: 0, hide: 0, glow: 0, peel: null, chosen: rank(data) >= 2, shown: false, jitter: [Math.sin(i * 4.7) * .006, Math.sin(i * 2.9 + 1) * .005, Math.sin(i * 7.7) * .009] }));
  cards[4].hide = 1;
}
function lift(slot) {
  if (!slot || phase !== 'box') return; slot.gone = true; deal(); PackSound.pickup();
  pack = { pose: toView(slotPose(slot)), tear: new Array(17).fill(REST), p: 0, target: 0, start: null, open: 0, openTo: 0, pull: 0, pullTo: 0, squash: 0, spin: 0, spinTo: 0, tilt: [0, 0], crush: .2, falling: null, heat: 0, stick: .012 };
  strip = { curl: .20, max: 1.7, free: null }; aimCamera(1.40, Math.max(8.8, fit(4.5, 4.2)), HOME, 2.7); go('hand');
}
function autoTear() { if (pack.auto) return; pack.spinTo = Math.round(pack.spinTo / 2) * 2; pack.auto = { t: 0 }; $('turn').hidden = true; }
function tornOff() {
  const v = clamp(ptr.vx * unit * DEEP * 900, 1.2, 6); pack.p = pack.target = 1; pack.auto = null; PackSound.tearEnd();
  const at = compose(pack.pose, pose([0, 0, 0])); strip.free = { pose: at, v: [v + 1.4, 3.3, 1.8], w: [1.4, 3.0, -2.2], t: 0 };
  for (let i = 0; i < 26; i++) { const x = (Math.random() - .5) * PACK[0]; bit(V.add(pack.pose.p, Q.rot(pack.pose.q, [x, .86, .05])), [x * 2 + (Math.random() - .3) * 2, 1 + Math.random() * 2.2, Math.random()], 3, [.8, .82, .86], .035, .7 + Math.random() * .5, true); }
  pack.openTo = 1; go('open'); later(reduced ? 0 : .19, () => { if (phase === 'open' && pack) { pack.pullTo = Math.max(pack.pullTo, PEEK); PackSound.slide(.35); } });
}
function pullOut(speed) {
  if (phase !== 'open') return; PackSound.slide(.9);
  pack.falling = { v: [0, -1.4 - speed * .25, .3], w: [.5, .25, (ptr.x > W / 2 ? -1 : 1) * .5], t: 0 };
  cards.forEach(c => { c.pose = cardInPack(c); c.state = 'stack'; }); go('turn');
}
function stackPose(c, face) {      // face: 0 backs towards the player, 1 fronts
  const top = topIndex(), order = c.i - Math.max(0, Math.min(top, 4)), D = depthFor(1.55, 1.80);
  const tilt = phase === 'stack' || phase === 'peel' ? [ptr.ny * .16, ptr.nx * .20] : [0, 0];
  const base = pose([0, .07, -D + (cards.length > 4 ? 0 : 0)], Q.mul(Q.euler(tilt[0], tilt[1], 0), Q.axis([0, 1, 0], Math.PI * (1 - face))));
  return compose(base, pose([c.jitter[0], c.jitter[1], -order * .016 * 1], Q.axis([0, 0, 1], c.jitter[2])));
}
const topIndex = () => { const i = cards.findIndex(c => c.state === 'stack'); return i < 0 ? 5 : i; };
function sidePose(c) {             // cards already seen, fanned on the left or below
  const wide = W / H > 1.15, D = depthFor(1.55, 1.80) * 1.28, n = c.i;
  return wide ? pose([-W / 2 * unit * D + .78 + n * .20, -.10 - n * .035, -D + n * .02], Q.euler(-.05, .16, .16 - n * .075), .74) : pose([(n - 1.5) * .44, -MID * unit * D + .52, -D + n * .02], Q.euler(-.1, 0, .10 - n * .07), .48);
}
function fling(dir, speed = 0) {
  const c = cards[topIndex()]; if (!c || phase !== 'stack' || c.i === 4) return;
  c.state = 'side'; c.fly = { t: 0, from: c.pose, kick: dir * (.8 + speed * .2) }; c.shown = true; PackSound.slide(clamp(.5 + speed * .1)); later(.30, () => PackSound.land(c.i));
  const n = cards[c.i + 1]; if (n.i === 4) later(reduced ? 0 : .26, () => { if (phase === 'stack') go('peel'); }); else greet(n);
}
// A quiet answer when a better card comes to the top.
function greet(c) {
  const r = rank(c.data); c.shown = true; PackSound.reveal(r); c.glow = r >= 2 ? .75 : 0; if (r < 2 || reduced) return;
  const n = r === 2 ? 10 : 22; for (let i = 0; i < n; i++) { const a = Math.random() * 6.283, x = Math.cos(a), y = Math.sin(a); bit([x * .52, .07 + y * .72, -depthFor(1.55, 1.80) + .05], [x * (.4 + Math.random()), y * (.4 + Math.random()) + .25, .2], r > 2 ? 4 : 3, GLOW[r], .05 + Math.random() * .07, .6 + Math.random() * .7); }
}
function unveil(axis) {
  const c = cards[4]; if (phase !== 'peel' || !c) return; c.turn = { t: 0, from: Q.mul(Q.euler(0, 0, 0), YAW), axis, z: c.pose.p }; c.state = 'show'; c.shown = true;
  c.hide = 0; light.to = spot(); PackSound.flip(); go('show');
}
function spread() {
  cards.forEach((c, i) => { c.pose = toWorld(c.pose); c.state = 'mat'; c.wait = i * .075; c.hide = 0; c.peel = null; c.landed = false; c.chosen = c.chosen && true; });
  light.to = 1; light.glow = 0; const wide = W / H > 1.05; aimCamera(1.33, wide ? fit(6.05, 3.5) : fit(3.6, 4.5), V.add(HOME, [0, wide ? .28 : .10, 0]), 3.4); go('result');
}
function matPose(c) {
  const wide = W / H > 1.05, i = c.i; const x = wide ? (i - 2) * 1.13 : i < 3 ? (i - 1) * 1.13 : (i - 3.5) * 1.13, y = wide ? .16 : i < 3 ? 1.03 : -.96;
  const up = c.chosen ? .20 : 0, over = c.hover ? .10 : 0;
  return pose(V.add(HOME, [x, y + up * .55, .02 + up + over]), Q.euler((c.hover ? -ptr.ly * .22 : 0) - (c.chosen ? .05 : 0), c.hover ? ptr.lx * .26 : 0, c.jitter[2] * 1.4));
}
const pocket = i => pose([(i % 3 - 1) * 1.135, i < 3 ? .685 : -.905, .02], Q.id(), .985);
function skip() {
  if (!cards.length) return; if (pack && !pack.falling) { pack.p = pack.target = 1; pack.openTo = 1; pack.falling = { v: [0, -1.5, 0], w: [.4, .2, .5], t: 0 }; if (strip && !strip.free) strip.free = { pose: pack.pose, v: [3, 2, 1], w: [1, 3, -2], t: 0 }; }
  cards.forEach(c => { if (c.state === 'pack') c.pose = cardInPack(c); c.shown = true; c.hide = 0; }); spread();
}
function choose() {
  const box = $('spots');
  if (box.dataset.for !== String(cards.length && cards[0].deal)) {      // built once per pack, so the marks can move
    box.dataset.for = cards[0].deal; box.innerHTML = cards.map(c => `<button id="spot-${c.i}"><span class="sr">${c.data.tier.toUpperCase()} ${c.data.name}</span><i>${c.data.was ? `Lv.${c.data.was} → ${c.data.was + 1}` : '새 카드'}</i><b><svg viewBox="0 0 16 16"><path d="M3.5 8.4 6.7 11.5 12.6 4.8"/></svg></b></button>`).join('');
    for (const c of cards) { const b = $('spot-' + c.i); b.onclick = () => { c.chosen = !c.chosen; PackSound.slide(.4); choose(); }; b.onpointerenter = e => { c.hover = e.pointerType === 'mouse'; }; b.onpointerleave = () => { c.hover = false; }; }
  }
  const n = cards.filter(c => c.chosen).length, b = $('keep'); b.textContent = n === 5 ? '5장 보관' : n ? `${n}장 보관 · ${5 - n}장 건너뛰기` : '5장 모두 건너뛰기';
  b.classList.toggle('danger', !n); $('all').textContent = n === 5 ? '선택 해제' : '전체 선택'; for (const c of cards) $('spot-' + c.i).setAttribute('aria-pressed', c.chosen);
  placeSpots();
}
function placeSpots() {
  for (const c of cards) { const b = $('spot-' + c.i); if (!b) continue; const at = toView(pose(V.add(matPose({ ...c, hover: false }).p, [0, 0, 0]))), a = screen(at, [-CARD[0] / 2, CARD[1] / 2, 0]), z = screen(at, [CARD[0] / 2, -CARD[1] / 2, 0]); b.style.cssText = `left:${a[0]}px;top:${a[1]}px;width:${z[0] - a[0]}px;height:${z[1] - a[1] + 34}px`; }
}
const albumAt = () => pose([0, 0, -depthFor(3.7, 3.55)]);
function keep() {
  const n = cards.filter(c => c.chosen).length; PackSound.keep(); let k = 0; cards.forEach(c => { c.pose = toView(c.pose); c.state = c.chosen ? 'album' : 'away'; c.slot = c.chosen ? k : -1; c.wait = c.chosen ? .38 + k++ * .13 : .05 * c.i; c.t = 0; }); if (n) album = { pose: compose(albumAt(), pose([0, -4.4, 0], Q.euler(-.35, 0, 0))) };
  $('done').innerHTML = n ? `<b>${n}장</b> 앨범에 보관` : '보관하지 않음'; later(.65, () => $('done').classList.add('on')); aimCamera(1.33, -albumAt().p[2] + 3, cam.to.at, 5); go('done');
}

let timers = [], clock = 0; function later(wait, run) { timers.push({ at: clock + wait, run }); }
function bit(p, v, kind, color, size, life, foil = false) { if (bits.length < 260) bits.push({ p, v, kind, color, size, life, t: 0, a: Math.random() * 6.3, w: (Math.random() - .5) * 9, foil }); }

// ---------------------------------------------------------------- frame
function cardInPack(c) {
  const order = 2 - c.i; // the best card lies nearest to the player, its back outwards
  return compose(pack.pose, pose([c.jitter[0] * .4, -.12 + pack.pull, -order * (.003 + clamp(pack.pull) * .009)], YAW));
}
function update(dt) {
  time += dt; const k = 1 - Math.exp(-cam.rate * dt); cam.pitch = mix(cam.pitch, cam.to.pitch, k); cam.dist = mix(cam.dist, cam.to.dist, k); cam.at = V.mix(cam.at, cam.to.at, k); solveCamera();
  light.dim = mix(light.dim, light.to, 1 - Math.exp(-4 * dt)); ptr.nx = clamp((ptr.x / W - .5) * 2, -1, 1); ptr.ny = clamp((ptr.y - MID) / (H / 2), -1, 1);
  if (view === 'cards') { tickGallery(dt); return; }              // the opening waits where it was
  clock += dt; since += dt; const due = timers.filter(t => t.at <= clock); if (due.length) { timers = timers.filter(t => t.at > clock); due.forEach(t => t.run()); }

  if (phase === 'box' && view === 'open') {
    let over = null; for (const s of slots) if (!s.gone && !over) { const h = hit(toView(slotPose(s)), PACK); if (h && h.inside && h.y > -.55) over = s; }
    if (ptr.grab?.slot) over = ptr.grab.slot; canvas.style.cursor = over ? 'grab' : '';
    ptr.over = over;
    for (const s of slots) { let up = s === over ? .13 : 0, lean = 0; if (over && s.row === over.row && Math.abs(s.col - over.col) === 1) lean = 0; if (over && s.col === over.col) lean = s.row < over.row ? .07 : s.row > over.row ? -.05 : 0;
      if (ptr.grab?.slot === s) { const d = (ptr.sy - ptr.y) * unit * cam.dist; up = .10 + Math.max(0, d < .5 ? d * .68 : .34 + (d - .5)); if (up > .92 || (ptr.vy < -1.0 && up > .4)) { ptr.grab = null; lift(s); break; } if (ptr.down && Math.abs(ptr.vy) > .02) PackSound.slide(clamp(Math.abs(ptr.vy) * .4)); }
      s.up = mix(s.up, up, 1 - Math.exp(-14 * dt)); s.lean = mix(s.lean, lean, 1 - Math.exp(-10 * dt)); }
  }

  if (pack) {
    const D = phase === 'open' || pack.falling ? depthFor(1.7, 3.35) : depthFor(1.6, 2.62);
    if (pack.falling) { const f = pack.falling; f.t += dt; f.v[1] -= 6.4 * dt; pack.pose.p = V.add(pack.pose.p, V.mul(f.v, dt)); pack.pose.q = Q.mul(Q.euler(f.w[0] * dt, f.w[1] * dt, f.w[2] * dt), pack.pose.q); if (f.t > 1.4) pack = null; }
    else {
      const calm = phase === 'open' ? .45 : 1, tilt = [ptr.ny * .30 * calm, ptr.nx * .42 * calm]; pack.tilt = pack.tilt.map((v, i) => mix(v, tilt[i], 1 - Math.exp(-9 * dt)));
      const speed = Math.hypot(ptr.vx, ptr.vy); if (phase === 'hand' && speed > .15) PackSound.crinkle(clamp(speed * .35)); pack.crush = mix(pack.crush, ptr.grab ? .9 : .25, 1 - Math.exp(-8 * dt));
      pack.spin = mix(pack.spin, pack.spinTo, 1 - Math.exp(-8 * dt));
      const drop = phase === 'open' ? -.55 : 0, follow = phase === 'open' ? Math.min(.10, pack.pull * .06) : 0, sway = Math.sin(time * 1.1) * .012;
      const to = pose([ptr.grab?.tear ? -.02 : 0, .02 + drop + follow + sway, -D], Q.euler(pack.tilt[0] + (phase === 'open' ? .30 : 0), pack.tilt[1] + pack.spin * Math.PI, ptr.grab?.tear ? -.02 : 0));
      chase(pack.pose, to, since < 1 && phase === 'hand' ? 4.6 : 13, dt);
    }
  }
  if (pack && phase === 'hand') {
    if (pack.auto) { pack.auto.t += dt; if (Math.abs(pack.spin - pack.spinTo) < .05) pack.target = Math.min(1, pack.target + dt * (1.1 + Math.sin(pack.auto.t * 21) * .5)); }
    const was = pack.p, need = pack.target - pack.p;                         // stick, then slip
    if (need > pack.stick) { pack.p += need * (1 - Math.exp(-26 * dt)); if (Math.random() < .3) pack.stick = Math.random() * .022; }
    const moved = (pack.p - was) / Math.max(dt, .001); if (moved > .02) {
      PackSound.tear(clamp(moved * .4), pack.p); const at = Math.round(pack.p * 16); for (let i = at; i < 17; i++) pack.tear[i] = mix(pack.tear[i], pack.height ?? REST, i === at ? .8 : .5);
      if (Math.random() < .55) bit(V.add(pack.pose.p, Q.rot(pack.pose.q, [(pack.p - .5) * PACK[0], (REST - .5) * PACK[1], .06])), [.3 + Math.random(), .2 + Math.random() * .9, .5], 3, [.75, .78, .84], .022, .45, true);
    }
    strip.curl = mix(strip.curl, .21 + pack.p * .08, 1 - Math.exp(-6 * dt)); strip.max = 1.65 + pack.p * .95 + Math.sin(time * 9) * .02;
    if (pack.p > .955 || (pack.p > .88 && !ptr.down)) tornOff();
  }
  if (pack) { pack.open = mix(pack.open, pack.openTo, 1 - Math.exp(-9 * dt)); pack.pull = mix(pack.pull, pack.pullTo, 1 - Math.exp(-(ptr.grab?.pull ? 24 : 9) * dt)); pack.heat = mix(pack.heat, pack.openTo ? .55 : pack.p * .35, 1 - Math.exp(-5 * dt)); if (phase === 'open' && pack.pull > 1.26) pullOut(2); }
  if (strip?.free) { const f = strip.free; f.t += dt; f.v[1] -= 7.5 * dt; f.pose = pose(V.add(f.pose.p, V.mul(f.v, dt)), Q.mul(Q.euler(f.w[0] * dt, f.w[1] * dt, f.w[2] * dt), f.pose.q)); strip.max = mix(strip.max, 2.5, 1 - Math.exp(-4 * dt)); if (f.t > 1.6) strip = null; }

  const top = topIndex();
  for (const c of cards) {
    c.glow = Math.max(0, c.glow - dt * .8);
    if (c.state === 'pack' && pack) c.pose = cardInPack(c);
    else if (c.state === 'stack') {
      const face = phase === 'turn' ? smooth((since - .42) / .46) : 1, to = stackPose(c, face); let rate = phase === 'turn' ? (since < .42 ? 9 : 40) : 20;
      if (phase === 'turn' && since >= .42 && since < .88) { to.p[2] += Math.sin(face * Math.PI) * .25; const fan = Math.sin(face * Math.PI) * .05; to.q = Q.mul(to.q, Q.axis([0, 0, 1], (c.i - 2) * fan)); }
      if (c.i === top && phase === 'stack') {
        const g = ptr.grab?.card === c, want = g ? [(ptr.x - ptr.sx) * unit * -c.pose.p[2], -(ptr.y - ptr.sy) * unit * -c.pose.p[2]] : [0, 0]; if (g) { const d = Math.hypot(...want), soft = d < .30 ? .72 : 1 - .084 / Math.max(d, .3); want[0] *= soft; want[1] *= soft; }
        const f = g ? 30 : 15, old = c.off; c.off = old.map((v, i) => mix(v, want[i], 1 - Math.exp(-f * dt))); const vx = (c.off[0] - old[0]) / Math.max(dt, .001);
        c.bend = [1, .25, mix(c.bend[2], clamp(Math.abs(vx) * .035 + Math.abs(c.off[0]) * .10, 0, .32), 1 - Math.exp(-12 * dt))]; c.roll = mix(c.roll, -c.off[0] * .16, 1 - Math.exp(-14 * dt));
        to.p = V.add(to.p, [c.off[0], c.off[1], .05 + Math.min(.16, Math.abs(c.off[0]) * .2)]); to.q = Q.mul(Q.axis([0, 0, 1], c.roll), Q.mul(Q.axis([0, 1, 0], c.off[0] * .20), to.q)); rate = 40; if (g && Math.abs(vx) > .1) PackSound.slide(clamp(Math.abs(vx) * .12));
        const n = cards[c.i + 1]; if (n) n.glow = Math.max(n.glow, rank(n.data) >= 3 && n.i !== 4 ? clamp(Math.hypot(...c.off) * 1.3) * .55 : 0);
      }
      if (c.down) to.q = Q.mul(to.q, YAW);
      if (c.i === 4 && phase === 'peel') { to.p[1] += Math.sin(time * 1.3) * .008; peel(c, dt); }
      chase(c.pose, to, rate, dt);
    } else if (c.state === 'side') {
      if (c.fly) { c.fly.t += dt; const t = outCubic(c.fly.t / .46), to = sidePose(c), side = c.fly.kick; c.pose = pose(V.add(V.mix(c.fly.from.p, to.p, t), [Math.sin(t * Math.PI) * side * .55, Math.sin(t * Math.PI) * .10, Math.sin(t * Math.PI) * .45]), Q.mul(Q.axis([0, 0, 1], -Math.sin(t * Math.PI) * side * .30), Q.slerp(c.fly.from.q, to.q, t)), mix(c.fly.from.s, to.s, t)); c.bend[2] = (1 - t) * .2; if (c.fly.t > .46) c.fly = null; }
      else { const to = sidePose(c); if (phase === 'show') to.p = V.add(to.p, W / H > 1.15 ? [-.25, 0, -.3] : [0, -.3, -.3]); chase(c.pose, to, 8, dt); }
    } else if (c.state === 'show') {
      const u = c.turn, r = rank(c.data); u.t += dt; const t = smooth(u.t / .52), D = depthFor(1.45, 1.66) * mix(1, .93, smooth(u.t / 1.1));
      if (c.peel) { c.peel.k = mix(c.peel.k, 0, 1 - Math.exp(-13 * dt)); if (c.peel.k < .012) c.peel = null; else fold(c); }
      const spun = Q.mul(Q.axis(u.axis, Math.PI * t), u.from), sweep = r >= 4 && !reduced ? smooth((u.t - .55) / .3) * Math.sin(clamp((u.t - .55) / 1.5) * Math.PI * 2) * .30 : 0;
      const free = smooth((u.t - 1.6) / .6), rest = Q.euler(ptr.ny * .28 * free, ptr.nx * .36 * free + sweep, 0); const q = Q.slerp(spun, rest, smooth((u.t - .40) / .35));
      c.pose = pose([0, mix(u.z[1], .10, t), mix(u.z[2], -D, t) + Math.sin(t * Math.PI) * .30], q); c.bend = [1, 0, Math.sin(t * Math.PI) * .16];
      if (!u.hit && u.t > .30) { u.hit = true; PackSound.reveal(r); light.color = GLOW[r]; light.rise = .9; if (!reduced) for (let i = 0; i < [0, 4, 14, 26, 44, 70][r]; i++) { const a = i * 2.39996, x = Math.cos(a), y = Math.sin(a), s = .5 + Math.random() * 1.5; bit([x * .5, .1 + y * .7, -D - .05], [x * s, y * s + .3, .35], r > 3 ? 4 : 3, i % 3 ? GLOW[r] : [1, 1, 1], .05 + Math.random() * .10, .9 + Math.random() * 1.3); } }
      if (r === 5 && !reduced && u.t > .6 && Math.random() < dt * 11) bit([(Math.random() - .5) * 2.2, -1.1, -D + (Math.random() - .5)], [(Math.random() - .5) * .1, .28 + Math.random() * .3, 0], 4, GLOW[5], .03 + Math.random() * .06, 3.2);
    } else if (c.state === 'mat') {
      if (c.wait > 0) c.wait -= dt; const to = matPose(c); if (c.wait <= 0) { const far = V.len(V.sub(c.pose.p, to.p)); if (far > .8) to.p = V.add(to.p, [0, 0, Math.min(1.2, far * .32)]); chase(c.pose, to, far > .8 ? 6.5 : 12, dt); c.bend = [1, 0, clamp(far * .05, 0, .12)]; if (!c.landed && far < .12) { c.landed = true; PackSound.land(c.i); } }
    } else if (c.state === 'album' || c.state === 'away') {
      c.t += dt; if (c.t > c.wait) { const D = 6, gone = c.state === 'away'; const to = gone ? pose([c.pose.p[0] * 1.02, -4.6, -D], Q.euler(.4, 0, .3 * (c.i - 2))) : compose(album.pose, pocket(c.slot)); if (!gone && !c.landed2 && V.len(V.sub(c.pose.p, to.p)) < .06) { c.landed2 = true; PackSound.land(c.slot); } chase(c.pose, to, gone ? 3.4 : 8.5, dt); }
    }
  }
  if (album) chase(album.pose, albumAt(), 6.5, dt);
  if (light.rise > 0) { const add = Math.min(light.rise, dt * 6); light.rise -= add; light.glow += add; } else light.glow = Math.max(phase === 'show' && light.glow >= .42 ? .42 : 0, light.glow - dt * .55);
  bits = bits.filter(b => { b.t += dt; b.p = V.add(b.p, V.mul(b.v, dt)); if (b.foil) b.v[1] -= 5.5 * dt; else b.v = V.mul(b.v, Math.exp(-1.7 * dt)); b.a += b.w * dt * (b.foil ? 1 : .15); return b.t < b.life; });
  if (phase === 'turn' && since > 1.02) { const c = cards[4]; c.hide = 0; c.down = true; c.pose.q = Q.mul(c.pose.q, YAW); go('stack'); greet(cards[0]); }   // the last card, still covered on both sides, turns its back up
  if (phase === 'result') placeSpots();
  ptr.vx *= Math.exp(-14 * dt); ptr.vy *= Math.exp(-14 * dt);
}

// The held corner follows the pointer; the fold runs halfway between the two.
function peel(c, dt) {
  const g = ptr.grab?.peel ? ptr.grab : null; if (!g) { if (c.peel) { c.peel.k = mix(c.peel.k, 0, 1 - Math.exp(-9 * dt)); if (c.peel.k < .012) c.peel = null; else fold(c); } return; }
  const h = hit(c.pose, [9, 9]); if (!h) return; c.peel ||= { r: .20, from: g.from, to: g.from, k: 1 }; c.peel.from = g.from; c.peel.k = 1;
  const old = c.peel.to, e = 1 - Math.exp(-16 * dt); let goal = [g.from[0] + h.x - g.at[0], g.from[1] + h.y - g.at[1]];
  for (const i of [0, 1]) if (Math.abs(g.from[i]) > CARD[i] / 2 - .001 && Math.sign(goal[i] - g.from[i]) === Math.sign(g.from[i])) goal[i] = g.from[i];   // an edge only folds inwards
  c.peel.to = [mix(old[0], goal[0], e), mix(old[1], goal[1], e)]; fold(c); PackSound.peek(clamp(c.peel.d / 1.2));
  if (c.peel.d > 1.18) { ptr.grab = null; unveil([0, c.peel.n[0] < 0 ? -1 : 1, 0]); }
}
function fold(c) {
  const p = c.peel, to = [mix(p.from[0], p.to[0], p.k), mix(p.from[1], p.to[1], p.k)], d = Math.hypot(p.from[0] - to[0], p.from[1] - to[1]); p.d = d; if (d < .004) { p.m = null; return; }
  p.n = [(p.from[0] - to[0]) / d, (p.from[1] - to[1]) / d]; // Length of card past the fold that puts the held corner under the pointer.
  let lo = d * .5, hi = d + 1.2; for (let i = 0; i < 22; i++) { const L = (lo + hi) / 2, a = Math.min(L / p.r, 2.75), land = Math.sin(a) * p.r + Math.cos(a) * (L - a * p.r); if (L - land < d) lo = L; else hi = L; }
  p.m = [p.from[0] - p.n[0] * lo, p.from[1] - p.n[1] * lo];
}

// ---------------------------------------------------------------- drawing
function drawPack(b, s, mesh, far = false) {
  const base = { uModel: matrix(b), uSize: PACK, uFoil: tex.foil, uPrint: tex.pack, uTear: s.tear, uP: s.p, uOpen: s.open, uPuff: .098, uSquash: s.squash || 0, uCrush: s.crush || .2, uDim: s.dim ?? light.dim, uHover: s.hover || 0, uHeat: s.heat || 0, uHeatColor: [1, .86, .66], uCurl: .2, uCurlMax: 1.6 };
  for (const side of [-1, 1]) R.use(R.pack, mesh, { ...base, uSide: side, uStrip: 0 });
  if (!s.noStrip) for (const side of [-1, 1]) R.use(R.pack, mesh, { ...base, uModel: matrix(s.strip || b), uSide: side, uStrip: 1, uOpen: 0, uCurl: s.curl || .2, uCurlMax: s.max || 1.6 });
}
function drawCard(c, b, dim = light.dim, glow = 0) {
  const f = faces[c.key], p = c.peelNow;
  R.use(R.card, R.grids.card, { uModel: matrix(b), uSize: CARD, uBend: c.bendNow || [1, 0, 0], uPeel: p ? [...p.m, ...p.n] : [0, 0, 1, 0], uPeelR: p ? p.r : .2, uPeelOn: p ? 1 : 0, uTier: rank(c), uHide: c.hideNow || 0, uHasSubject: f.subject ? 1 : 0, uBg: f.bg, uFrame: f.frame, uSubject: f.subject, uFront: f.front, uMask: f.mask, uBack: tex.back, uBackMask: tex.backMask, uTexel: [1 / 945, 1 / 1320], uDim: dim, uGlow: glow, uTint: GLOW[rank(c)], uAlpha: 1 });
}
function shadow(b, size, strength = .6) {          // cast on the mat, light from the upper left
  const w = toWorld(b), h = Math.max(0, w.p[2]); if (h > 7) return; const blur = .05 + h * .20;
  const q = toView(pose([w.p[0] + h * .16, w.p[1] - h * .20, .006 + size[0] * .001], Q.id(), 1)); const x = Q.rot(w.q, [1, 0, 0]);
  q.q = Q.mul(Q.inv(cam.q), Q.axis([0, 0, 1], Math.atan2(x[1], Math.abs(x[0]) < .001 ? .001 : x[0])));
  const s = [size[0] * b.s + blur * 4, size[1] * b.s + blur * 4]; R.use(R.flat, R.grids.quad, { uModel: matrix(q), uSize: s, uKind: 1, uSoft: blur * 1.6, uRect: [size[0] * b.s / 2 - blur * .5, size[1] * b.s / 2 - blur * .5, 0, 0], uAlpha: strength / (1 + h * .55) * (.4 + .6 * light.dim) });
}
function plate(world, size, rect, dim = 1) { R.use(R.flat, R.grids.quad, { uModel: matrix(toView(world)), uSize: size, uKind: 2, uPrint: tex.box, uRect: rect, uAlpha: 1, uDim: dim * light.dim, uTint: [0, 0, 0], uGlow: 0 }); }
function drawBox() {
  const X = Q.axis([1, 0, 0], Math.PI / 2), w = 3.92, d = 2.06, y0 = -1.10, cy = y0 + d / 2, side = Q.mul(Q.axis([0, 0, 1], Math.PI / 2), X), atlas = (y, h) => [0, 1 - (y + h) / 1024, 1, h / 1024];
  R.depth(true, false); R.use(R.flat, R.grids.quad, { uModel: matrix(toView(pose([.25, cy - .22, .004]))), uSize: [w + 2.2, d + 2.2], uKind: 1, uSoft: .55, uRect: [w / 2, d / 2, 0, 0], uAlpha: .85 }); R.depth(true, true);
  plate(pose([0, y0 + d, 1.70], X), [w, 3.40 * .97], atlas(0, 560), 1); plate(pose([0, cy, .03]), [w, d], atlas(980, 20), .25);
  for (const s of [-1, 1]) plate(pose([s * w / 2, cy, .62], side), [d, 1.24], atlas(800, 224), s < 0 ? .75 : .60);
  const order = slots.filter(s => !s.gone).sort((a, b) => b.row - a.row); for (const s of order) drawPack(toView(slotPose(s)), { tear: FLAT, p: 0, open: 0, hover: s === ptr.over ? 1 : 0, dim: light.dim * (1.02 - s.row * .14) }, s === ptr.over || s.row === 0 ? R.grids.pack : R.packFar);
  plate(pose([0, y0, .47], X), [w, .94], atlas(560, 240), 1); plate(pose([0, y0 - .012, .945]), [w, .03], [.4, .02, .1, .02], 1.5);
}
const FLAT = new Array(17).fill(REST);

function draw() {
  const iv = Q.inv(cam.q), viewM = M.trs([0, 0, 0], Q.id()), proj = M.persp(FOV, W / H, .1, 60); proj[9] = -(1 - 2 * MID / H); void iv; R.begin(viewM, proj);
  R.depth(true, true); R.use(R.flat, R.grids.quad, { uModel: matrix(toView(pose(HOME))), uSize: [34, 26], uKind: 0, uPrint: tex.mat, uDim: light.dim, uTint: light.color, uGlow: view === 'open' ? light.glow : 0, uAlpha: 1, uRect: [0, 0, 1, 1] });
  if (view === 'cards') { drawGallery(); R.flushLights(); return; }
  if (cam.pitch < 1.30) drawBox();
  R.depth(true, false); if (pack && !pack.falling) shadow(pack.pose, PACK, .5); for (const c of cards) if (c.state !== 'pack' && !(c.state === 'stack' && c.i !== topIndex() && c.i !== 4)) { const b = c.state === 'mat' ? toView(c.pose) : c.pose; shadow(b, CARD, c.state === 'mat' ? .85 : .5); } R.depth(true, true);

  const D = depthFor(1.45, 1.66), last = cards[4], r = last ? rank(last.data) : 0;
  if (phase === 'show' && last?.turn) { const t = last.turn.t, on = smooth((t - .25) / .35), c = GLOW[r], z = -D - .6;
    if (r >= 3) { R.light(0, [0, .1, z], 5.4, c, .34 * on); } if (r >= 4) { R.light(1, [0, .1, z], 7.2, c, .20 * on, time * .05, 1, 3); R.light(1, [0, .1, z], 6.0, [1, .95, .86], .12 * on, -time * .035, 1, 8); }
    if (r >= 2) { const p = clamp((t - .30) / .75); R.light(2, [0, .1, z + .1], 1.4 + outCubic(p) * 4.6, c, (1 - p) * .55 * smooth(p / .15)); } R.flushLights(true); }
  if (phase === 'peel' && last?.peel?.m && r >= 3) { R.light(0, [0, .07, last.pose.p[2] - .25], 3.4, GLOW[r], clamp(last.peel.d) * .42); R.flushLights(true); }
  const top = cards[topIndex()], next = top && cards[top.i + 1]; if (phase === 'stack' && next && next.glow > .02 && rank(next.data) >= 3) { R.light(0, [0, .07, next.pose.p[2] - .2], 2.8, GLOW[rank(next.data)], next.glow * .5); R.flushLights(true); }

  if (album) R.use(R.flat, R.grids.quad, { uModel: matrix(album.pose), uSize: [3.6, 3.405], uKind: 2, uPrint: tex.album, uRect: [0, 0, 1, 1], uAlpha: 1, uDim: 1, uTint: [0, 0, 0], uGlow: 0 });
  const drawOne = c => { const b = c.state === 'mat' ? toView(c.pose) : c.pose; drawCard({ ...c.data, bendNow: c.bend, hideNow: c.hide, peelNow: c.peel?.m ? c.peel : null }, b, c.state === 'show' ? 1.04 : c.state === 'side' && phase === 'show' ? light.dim * .9 : Math.max(light.dim, .3), c.glow); };
  const far = c => (c.state === 'mat' ? toView(c.pose) : c.pose).p[2];
  if (pack) {
    const s = { ...pack, strip: strip?.free?.pose, curl: strip?.curl, max: strip?.max, noStrip: !strip, dim: 1 };
    const inPack = cards.filter(c => c.state === 'pack'); if (pack.p > .02) [...inPack].sort((a, b) => far(a) - far(b)).forEach(drawOne); drawPack(pack.pose, s, R.grids.pack);
  }
  // The top card shades the one below while it moves.
  const under = c => { if (phase !== 'stack' || !top || c.i !== top.i + 1) return; const d = Math.hypot(...top.off); if (d < .01) return; const q = compose(c.pose, pose([top.off[0] + .03, top.off[1] - .05, .006], Q.axis([0, 0, 1], top.roll))); R.depth(true, false); R.use(R.flat, R.grids.quad, { uModel: matrix(q), uSize: [CARD[0] + .4, CARD[1] + .4], uKind: 1, uSoft: .09, uRect: [CARD[0] / 2, CARD[1] / 2, 0, 0], uAlpha: .62 * Math.min(1, d * 6) }); R.depth(true, true); };
  cards.filter(c => c.state !== 'pack').sort((a, b) => (a.state === 'show') - (b.state === 'show') || far(a) - far(b)).forEach(c => { drawOne(c); under(c); });
  for (const b of bits) { const f = b.t / b.life, a = Math.min(1, f * 8) * (1 - f); R.light(b.kind, b.p, b.size * (b.kind === 4 ? 1.6 + .7 * Math.sin(b.t * 9 + b.a) : 1), b.color, a * (b.kind === 4 ? 1.5 : 1.1), b.kind === 4 ? 0 : b.a, b.kind === 3 ? .35 : 1); }
  R.flushLights(true);
}

// ---------------------------------------------------------------- six tiers side by side
function spread6() { const [cols, D] = [6, 3, 2].map(n => [n, fit(n * 1.12 + .3, 6 / n * 1.50 + .3)]).sort((a, b) => a[1] - b[1])[0]; return { cols, D }; }
function galleryPose(g, i) {
  const { cols, D } = spread6(), rows = 6 / cols, col = i % cols, row = Math.floor(i / cols), on = zoom === i;
  if (on) return pose([0, 0, -depthFor(1.5, 1.72)], Q.euler(ptr.ny * .42, ptr.nx * .55 + g.spin * Math.PI, 0));
  const p = [(col - (cols - 1) / 2) * 1.12, ((rows - 1) / 2 - row) * 1.50, -D - (zoom >= 0 ? 1.2 : 0)];
  return pose(p, Q.euler(g.hover ? -g.ly * .34 : Math.sin(time * .8 + i) * .05, g.hover ? g.lx * .46 : Math.sin(time * .6 + i * .7) * .14, 0));
}
function tickGallery(dt) {
  gallery.forEach((g, i) => { const h = zoom < 0 ? hit(g.pose, CARD) : null; g.hover = !!(h && h.inside); if (g.hover) { g.lx = h.x * 2; g.ly = h.y * 1.4; } g.spin = mix(g.spin, g.spinTo, 1 - Math.exp(-8 * dt)); chase(g.pose, galleryPose(g, i), 11, dt); });
  canvas.style.cursor = gallery.some(g => g.hover) || zoom >= 0 ? 'pointer' : '';
}
function drawGallery() { const dim = zoom >= 0 ? .28 : 1; gallery.map((g, i) => [g, i]).sort((a, b) => a[0].pose.p[2] - b[0].pose.p[2]).forEach(([g, i]) => { shadowFlat(g.pose); drawCard(g.data, g.pose, i === zoom ? 1.03 : dim, 0); }); }
function shadowFlat(b) { R.depth(true, false); const s = pose(V.add(b.p, [.06 * b.s, -.10 * b.s, -.16]), b.q, b.s); R.use(R.flat, R.grids.quad, { uModel: matrix(s), uSize: [CARD[0] + .6, CARD[1] + .6], uKind: 1, uSoft: .17, uRect: [CARD[0] / 2 - .06, CARD[1] / 2 - .06, 0, 0], uAlpha: .6 }); R.depth(true, true); }
function setView(v) {
  if (v === view && document.body.dataset.view) return; view = v; zoom = -1; for (const b of document.querySelectorAll('[data-view]')) b.setAttribute('aria-pressed', b.dataset.view === v); document.body.dataset.view = v;
  if (v === 'cards') { light.to = 1; $('hint').classList.remove('on'); for (const id of ['act', 'skip', 'turn', 'choose', 'spots', 'trial']) $(id).hidden = true; $('done').classList.remove('on'); aimCamera(1.40, spread6().D + 3.5, HOME, 4); }
  else { const at = since; if (cards.length && phase !== 'done') { go(phase); since = at; frame(); } else restart(); light.to = phase === 'show' ? spot() : 1; }
}
const spot = () => rank(cards[4].data) >= 4 ? .20 : .55;
function frame(rate = 4) {              // camera for the current scene and window size
  if (view === 'cards') aimCamera(1.40, spread6().D + 3.5, HOME, rate); else if (phase === 'box') aimBox(); else if (phase === 'result') aimResult();
  else if (phase === 'done') aimCamera(1.33, -albumAt().p[2] + 3, cam.to.at, rate); else aimCamera(1.40, Math.max(8.8, fit(4.5, 4.2)), HOME, rate);
}
function aimResult() { const wide = W / H > 1.05; aimCamera(1.33, wide ? fit(6.05, 3.5) : fit(3.6, 4.5), V.add(HOME, [0, wide ? .28 : .10, 0]), 3.4); }

// ---------------------------------------------------------------- input
function nudge() { if (view === 'open' && $('hint').dataset.for === phase) $('hint').classList.add('on'); }
function moveTo(e) {
  if (ptr.down && e.pointerId !== ptr.id) return;
  const r = canvas.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top, now = performance.now(), d = Math.max(8, now - ptr.t);
  if (ptr.t) { ptr.vx = mix(ptr.vx, (x - ptr.x) / d, .5); ptr.vy = mix(ptr.vy, (y - ptr.y) / d, .5); } ptr.x = x; ptr.y = y; ptr.t = now; ptr.lx = 0; ptr.ly = 0;
  if (phase === 'result') for (const c of cards) if (c.hover) { const h = hit(toView(matPose({ ...c, hover: false })), CARD); if (h) { ptr.lx = clamp(h.x * 2, -1, 1); ptr.ly = clamp(h.y * 1.4, -1, 1); } }
  if (!ptr.down) { if (phase === 'hand' && pack) { const h = hit(pack.pose, PACK); canvas.style.cursor = h && h.inside ? 'grab' : ''; } else if (['open', 'stack', 'peel', 'show'].includes(phase)) canvas.style.cursor = 'grab'; else if (phase !== 'box' && view === 'open') canvas.style.cursor = ''; return; }
  canvas.style.cursor = 'grabbing'; ptr.moved = Math.max(ptr.moved, Math.hypot(x - ptr.sx, y - ptr.sy)); const g = ptr.grab; if (!g) return;
  if (g.tear) { const h = hit(pack.pose, [9, 9]); if (h) { const u = h.x / PACK[0] + .5; let p = Math.max(0, u - g.u) / Math.max(.50, .985 - g.u); p = p < .12 ? p * .6 : .072 + (p - .12) * 1.055; pack.target = Math.max(pack.target, clamp(g.base + p * (1 - g.base))); pack.height = clamp(REST + (h.y / PACK[1] + .5 - g.v) * .5, .885, .940); } }
  if (g.spin) { pack.spinTo = g.base + (x - ptr.sx) / Math.max(260, W * .28); }
  if (g.pull) { const dy = (ptr.sy - y) * unit * -pack.pose.p[2]; pack.pullTo = clamp(g.base + (dy < .7 ? dy * .82 : .574 + (dy - .7)), PEEK - .1, 1.8); if (Math.abs(ptr.vy) > .05) PackSound.slide(clamp(Math.abs(ptr.vy) * .5)); }
}
function press(e) {
  if (!e.isPrimary || e.button || ptr.down) return; ptr.id = e.pointerId; PackSound.resume(); moveTo(e); ptr.down = true; $('hint').classList.remove('on'); ptr.sx = ptr.x; ptr.sy = ptr.y; ptr.moved = 0; ptr.vx = ptr.vy = 0; canvas.setPointerCapture?.(e.pointerId);
  if (view === 'cards') return;
  if (phase === 'box') { for (let i = 0; i < 1; i++) update(.0001); if (ptr.over) ptr.grab = { slot: ptr.over }; }
  else if (phase === 'hand' && pack && !pack.auto) { const h = hit(pack.pose, [PACK[0] * 1.25, PACK[1] * 1.12]); if (!h || !h.inside) return; const front = Math.round(pack.spinTo) % 2 === 0; ptr.grab = front && h.y > PACK[1] * .29 ? { tear: true, u: h.x / PACK[0] + .5, v: h.y / PACK[1] + .5, base: pack.p } : { spin: true, base: pack.spinTo }; PackSound.crinkle(.5); }
  else if (phase === 'open') ptr.grab = { pull: true, base: Math.max(pack.pull, PEEK) };
  else if (phase === 'stack') { const c = cards[topIndex()], h = c && hit(c.pose, CARD); if (h?.inside) ptr.grab = { card: c }; }
  else if (phase === 'peel') { const h = hit(cards[4].pose, [CARD[0] * 1.2, CARD[1] * 1.15]); if (h?.inside) { const x = h.x / (CARD[0] / 2), y = h.y / (CARD[1] / 2); // take the nearest edge or corner
    const ex = Math.abs(x) > Math.abs(y) * .55 ? Math.sign(x) * CARD[0] / 2 : h.x, ey = Math.abs(y) > Math.abs(x) * .55 ? Math.sign(y) * CARD[1] / 2 : h.y; ptr.grab = { peel: true, from: [ex, ey], at: [h.x, h.y] }; } }
}
function drop() { if (!ptr.down) return; ptr.down = false; ptr.grab = null; canvas.style.cursor = ''; nudge(); if (pack && phase === 'hand') pack.spinTo = Math.round(pack.spinTo); if (pack && phase === 'open') pack.pullTo = PEEK; }
function release(e) {
  if (!ptr.down || (e && e.pointerId !== ptr.id)) return; nudge(); ptr.down = false; const g = ptr.grab, tap = ptr.moved < 6; ptr.grab = null; canvas.style.cursor = '';
  if (view === 'cards') { if (!tap) return; if (zoom >= 0) { const h = hit(gallery[zoom].pose, CARD); if (h?.inside) { gallery[zoom].spinTo++; PackSound.flip(); } else zoom = -1; } else { const i = gallery.findIndex(c => c.hover); if (i >= 0) { zoom = i; gallery[i].spin = gallery[i].spinTo = 0; PackSound.slide(.5); } } return; }
  if (g?.slot && tap) lift(g.slot);
  if (g?.spin) { if (tap) return; pack.spinTo = Math.round(pack.spinTo + clamp(ptr.vx * .5, -.5, .5)); }
  if (g?.pull) { if (tap || pack.pullTo > .96 || (ptr.vy < -.9 && pack.pullTo > .60)) pullOut(Math.abs(ptr.vy)); else pack.pullTo = PEEK; }
  if (g?.card) { const [x, y] = g.card.off, v = Math.hypot(ptr.vx, ptr.vy); if (tap) fling(1.0); else if (Math.hypot(x, y) > .47 || v > .85) fling(Math.sign(x || 1) * 1.1, v); }
  if (g?.peel && tap) unveil([0, 1, 0]);
  if (phase === 'show' && tap && cards[4].turn?.t > 1.1) spread();
}

// ---------------------------------------------------------------- set-up
function resize() {
  const r = canvas.getBoundingClientRect(), d = Math.min(devicePixelRatio || 1, 2); W = Math.max(1, r.width); H = Math.max(1, r.height); canvas.width = Math.round(W * d); canvas.height = Math.round(H * d); unit = 2 * Math.tan(FOV / 2) / H; MID = (H - FOOT) / 2;
  if (R && slots.length) { frame(12); if (phase === 'done') cam.dist = cam.to.dist; }
}
const marks = window.marks = {}, mark_ = n => { marks[n] = Math.round(performance.now()); };
// Card face directions. The old faces stay up until the whole new set is ready.
const FACES = { now: (c, im, k) => CardPrint.compose(c, im, k), ...window.CardFaces }; let facing = 0;
async function reface(name) {
  if (!FACES[name]) name = 'mixed'; const turn = ++facing, next = {}; for (const b of $('face').children) b.setAttribute('aria-pressed', b.dataset.face === name);
  for (const d of TIERS.flatMap(t => POOL[t])) { const c = FACES[name](d, images, 1.5); next[d.id] = Object.fromEntries(['bg', 'frame', 'subject', 'front', 'mask'].map(k => [k, c[k] ? R.texture(c[k]) : null])); await new Promise(r => setTimeout(r)); if (turn !== facing) return wipe(next); }
  const old = faces; faces = next; wipe(old); if (frozen) draw();
}
const wipe = set => { for (const f of Object.values(set)) for (const t of Object.values(f)) if (t) R.gl.deleteTexture(t.tex || t); };
$('face').onclick = e => { const b = e.target.closest('button'); if (b && R) reface(b.dataset.face); };
window.showFace = reface;
async function start() {
  const deck = TIERS.flatMap(t => POOL[t]), names = [...new Set([...deck.flatMap(c => [c.art, c.cut]), ...['scene', 'back', 'hero', 'left', 'right'].map(k => COVER[k])])].filter(Boolean);
  await Promise.all([...names.map(async n => { const im = new Image(); im.src = window.ART?.[n] || `img/${n}.webp`; await im.decode(); images[n] = im; }), ...['900 40px Pretendard', '700 40px Pretendard', '400 40px Pretendard', '400 40px Anton', '700 40px Cinzel', '700 40px "Noto Sans KR"', '900 40px "Noto Serif KR"'].map(f => document.fonts.load(f, '라코믹스 LAKOMICS 0123').catch(() => 0)),
    ...['Partial Sans KR', 'Gasoek One', 'Baekrokdang Goje'].map(f => Promise.race([document.fonts.load(`40px "${f}"`, '라코믹스').catch(() => 0), new Promise(r => setTimeout(r, 6000))]))]);   // web fonts: serif stands in offline
  for (const k of ['scene', 'back', 'hero', 'left', 'right']) images[k] = images[COVER[k]]; images.at = COVER.at; mark_('decode'); R = new Renderer(canvas); mark_('gl'); const f = foilTexture(); tex.foil = R.texture(f, { straight: true }); tex.pack = R.texture(packPrint(images), { straight: true }); tex.box = R.texture(boxPrint(images)); tex.mat = R.texture(matPrint()); tex.album = R.texture(albumPrint());
  mark_('print'); const back = CardPrint.back(1.5); tex.back = R.texture(back.color); tex.backMask = R.texture(back.mask);
  await reface(new URLSearchParams(location.search).get('face') || 'mixed');
  mark_('cards'); gallery = TIERS.map(t => ({ data: { ...POOL[t][0], key: POOL[t][0].id }, pose: pose([0, 0, -9]), hover: false, lx: 0, ly: 0, spin: 0, spinTo: 0 }));
  resize(); fillBox(); ptr.x = W * .5; ptr.y = MID; restart(); cam.pitch = cam.to.pitch; cam.dist = cam.to.dist; cam.at = cam.to.at; solveCamera();
  preset(location.hash.slice(1)); draw(); $('loading').classList.add('gone'); document.title = document.title.replace(/ …$/, '');
  if (!frozen) requestAnimationFrame(loop); document.body.dataset.ready = '1'; mark_('ready');
}
let lastT = 0, frozen = false;
function loop(t) { const dt = clamp((t - lastT) / 1000, .001, .034); lastT = t; if (!document.hidden) { update(dt); draw(); } if (!frozen) requestAnimationFrame(loop); }
window.redraw = () => draw();
window.showState = s => { if (view === 'cards') setView('open'); restart(); fillBox(); light.dim = 1; cam.pitch = cam.to.pitch; cam.dist = cam.to.dist; cam.at = cam.to.at; bits = []; preset(s); };
const run = s => { for (let i = 0; i < s * 60; i++) update(1 / 60); };

// Named states for review and screenshots: #tear, #peel-lr and so on.
function preset(name) {
  if (!name) return; const [state, extra] = name.split('-'); if (DRAWS[extra]) { best = extra; $('best').value = extra; } const still = new URLSearchParams(location.search).has('still');
  if (state === 'cards') { setView('cards'); run(1.2); if (TIERS.includes(extra)) { zoom = TIERS.indexOf(extra); ptr.x = W * .36; ptr.y = H * .40; run(1); } }
  else if (state !== 'box') {
    lift(slots[1]); run(1.6); ptr.x = W * .42; ptr.y = H * .42; run(.6);
    const seq = ['hand', 'back', 'tear', 'open', 'pull', 'stack', 'slide', 'peel', 'show', 'result', 'done'], n = state === 'last' ? 7 : seq.indexOf(state); ptr.x = W * .5; ptr.y = MID;
    if (state === 'back') { pack.spinTo = 1; run(1.2); }
    if (n >= 2) { if (n === 2) { pack.target = .60; ptr.down = true; run(.8); ptr.down = false; } else { pack.target = pack.p = .97; run(.05); run(n === 3 ? .12 : .9); } }
    if (n >= 3 && pack) { pack.pullTo = PEEK; run(.6); } if (n === 4) { pack.pullTo = 1.0; ptr.grab = { pull: true }; run(.6); }
    if (n >= 5) { pullOut(0); run(1.5); } if (n >= 6) { fling(1); run(.8); fling(1); run(.8); } if (n === 6) { const c = cards[2]; ptr.down = true; ptr.sx = W * .5; ptr.x = W * .5 - .42 / (unit * DEEP); ptr.sy = ptr.y; ptr.grab = { card: c }; run(.5); }
    if (n >= 7) { fling(1); run(1); fling(1); run(1.2); } if (state === 'peel') { cards[4].peel = { r: .20, from: [CARD[0] / 2, -CARD[1] / 2], to: [-.12, -.02], k: 1 }; fold(cards[4]); frozen = still; }
    if (n >= 8) { unveil([0, 1, 0]); run(n === 8 ? 1.75 : 2.4); } if (n >= 9) { spread(); run(2.6); } if (n >= 10) { keep(); run(1.4); }
  }
  if (still) { frozen = true; draw(); }
}

canvas.addEventListener('pointermove', moveTo); canvas.addEventListener('pointerdown', press); addEventListener('pointerup', release); addEventListener('pointercancel', drop); addEventListener('blur', drop); canvas.addEventListener('contextmenu', e => ptr.down && e.preventDefault());
$('spots').addEventListener('pointermove', moveTo); addEventListener('resize', () => R && resize());
$('act').onclick = () => { PackSound.resume(); step(); }; $('skip').onclick = skip; $('turn').onclick = () => { if (!pack || pack.auto) return; PackSound.resume(); pack.spinTo = Math.round(pack.spinTo) + 1; PackSound.crinkle(.9); };
$('all').onclick = () => { const on = !cards.every(c => c.chosen); cards.forEach(c => { c.chosen = on; }); choose(); }; $('keep').onclick = keep; $('best').onchange = e => { best = e.target.value; };
$('sound').onclick = () => { const m = !PackSound.muted; PackSound.resume(); PackSound.setMuted(m); $('sound').setAttribute('aria-pressed', !m); $('sound').title = m ? '소리 켜기' : '소리 끄기'; };
for (const b of document.querySelectorAll('[data-view]')) b.onclick = () => { PackSound.resume(); setView(b.dataset.view); };
addEventListener('keydown', e => {
  if (e.target.closest?.('select')) return;
  if (e.key === 'Escape') { if (zoom >= 0) zoom = -1; else if (view === 'open') restart(); return; }
  const side = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (view === 'cards' && side) { e.preventDefault(); zoom = zoom < 0 ? (side > 0 ? 0 : 5) : (zoom + side + 6) % 6; gallery[zoom].spin = gallery[zoom].spinTo = 0; PackSound.slide(.4); return; }
  if ((e.key !== 'Enter' && e.key !== ' ') || e.repeat) return; if (view === 'cards' && zoom >= 0) { e.preventDefault(); gallery[zoom].spinTo++; PackSound.flip(); return; }
  if (!e.target.closest?.('button') && view === 'open') { e.preventDefault(); step(); }
});
start().catch(e => { $('loading').textContent = '이 브라우저에서는 3D 화면을 열 수 없습니다.'; console.error(e); });
}
