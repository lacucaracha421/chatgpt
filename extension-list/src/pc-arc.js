(() => {
  "use strict";
  const CSS = `
:host{all:initial!important;position:fixed!important;inset:0!important;display:block!important;z-index:2147483646!important}
.panel{position:absolute;inset:0;font:14px/1.4 system-ui,"Malgun Gothic",sans-serif;direction:ltr;user-select:none;outline:none;
  color-scheme:dark;
  --bg:#1d1d20;
  --panel:#242428;
  --surface:#2a2a2e;
  --raised:#333338;
  --hover:#343439;
  --control:#35353a;
  --control-hover:#414146;
  --control-pressed:#4b4b52;
  --selected:#424248;
  --ink:#f5f5f7;
  --secondary:#d6d6dc;
  --muted:#b0b0b8;
  --accent:#d4d4da;
  --on-accent:#1c1c20;
  --accent-hover:#eaeaef;
  --strong:#44444a;
  --violet:#bf93ff;
  --success:#5acc9d;
}

#svg{position:absolute;right:0;top:50%;transform:translateY(-50%);width:min(430px,100vw,67.6vh);height:auto;overflow:visible;touch-action:none;filter:drop-shadow(0 2px 2px #0003) drop-shadow(0 9px 18px #0003)}
.left #svg{left:0;right:auto}
#note{position:absolute;right:12px;top:max(4px,50% - 314px);max-width:min(390px,90vw);padding:6px 11px;border-radius:7px;background:var(--raised);color:var(--ink);pointer-events:none;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;box-shadow:0 2px 10px #0003}
.left #note{right:auto;left:12px}
#note.good{color:var(--success)}
.w{outline:none;cursor:grab;--face:var(--panel);--fg:var(--ink);--hint:var(--muted)}
.w:hover{--face:var(--hover);--hint:var(--ink)}
.w.has,.w.path{--face:var(--control);--hint:var(--secondary)}
.w.on{--face:var(--selected);--hint:var(--ink)}
.w.pull{--face:var(--accent);--fg:var(--on-accent);--hint:var(--on-accent)}
.w.ready{--face:var(--success);--fg:var(--on-accent)}
#children .w:not(.on,.path,.has,:hover,.pull){--face:var(--surface)}
.s,.plate,.charge{fill:var(--face);stroke:var(--face);stroke-width:14;stroke-linejoin:round}
.s{transition:fill 125ms,stroke 125ms}
.plate{--face:var(--bg);pointer-events:none}
.hit{fill:transparent;pointer-events:all}
.w text{fill:var(--fg);font-size:15px;font-weight:500;text-anchor:middle;dominant-baseline:central;pointer-events:none}
.w text.long{font-size:14px}
.w.on text,.w.path text,.w.pull text{font-weight:600}
.w:focus-visible .s{stroke:var(--accent);stroke-width:10px}
.pin,.v,.more{pointer-events:none;fill:none;stroke:var(--hint);stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.more{stroke:var(--secondary);stroke-width:2.2}
.w.pull .v{opacity:0}
.rim{fill:none;pointer-events:none;stroke:var(--accent);stroke-width:2.7;stroke-linecap:round;
 stroke-dasharray:0 100;stroke-dashoffset:-50;opacity:0;
 transition:stroke-dasharray 165ms ease-out,stroke-dashoffset 165ms ease-out,opacity 130ms}
.w[aria-expanded=false]:hover .rim,.w[aria-expanded=false]:focus-visible .rim{
 opacity:.72;stroke-dasharray:20 100;stroke-dashoffset:-40}
.w.path .rim{opacity:1;stroke-dasharray:100 100;stroke-dashoffset:0;
 transition:stroke-dasharray 280ms cubic-bezier(.26,.42,.23,1),stroke-dashoffset 280ms cubic-bezier(.26,.42,.23,1),opacity 115ms}
.w.pull .rim{opacity:0;transition:none}
.new{animation:openFan 205ms cubic-bezier(.2,.7,.3,1)}
.new.switch{animation-name:replaceFan}
@keyframes openFan{from{opacity:0}}
@keyframes replaceFan{from{opacity:.7}}
.new .w:not(.pull) text{animation:revealLabel 210ms cubic-bezier(.2,.7,.3,1)}
@keyframes revealLabel{from{opacity:.3;transform:translateX(var(--inset,5px))}}
.left{--inset:-5px}
.w.pull .s{transition:none}
.charge{--face:color-mix(in srgb,var(--success) 65%,var(--accent));pointer-events:none}
.w:not(.pull) .charge,.w.ready .charge{display:none}
.gate{pointer-events:none}
.gate .arc{stroke:var(--ink);fill:none;stroke-width:3;stroke-linecap:round;stroke-dasharray:2 7}
.gate circle{fill:var(--panel);stroke:var(--strong)}
.gate .go,.gate .ck{fill:none;stroke:var(--ink);stroke-linecap:round;stroke-linejoin:round;stroke-width:2.3}
.gate .ck,.gate.ready .go{display:none}
.gate.ready .ck{display:inline;stroke:var(--on-accent)}
.gate.ready .arc{stroke:var(--success);stroke-dasharray:none}
.gate.ready circle{fill:var(--success);stroke:var(--success)}
#svg.busy,#svg.busy *{cursor:grabbing}
#svg.busy .w:not(.pull),#svg.busy .plate,#svg.busy .more,#svg.busy .c{opacity:.6}
.w.pull{filter:drop-shadow(0 2px 5px #0004)}
.guide,.aim{fill:none;stroke:var(--panel);stroke-width:4}
.aim{stroke:var(--accent);stroke-linecap:round;opacity:0;transition:opacity 120ms}
.pad{fill:var(--panel);transition:fill 120ms}
[data-action]{cursor:pointer;outline:none}
[data-action]:hover .pad{fill:var(--control-hover)}
[data-action]:active .pad{fill:var(--control-pressed)}
[data-action]:focus-visible .pad{stroke:var(--accent);stroke-width:2}
[data-action=store] .pad{fill:var(--accent)}
[data-action=store]:hover .pad{fill:var(--accent-hover)}
[data-action=store] .symbol{color:var(--on-accent)}
.symbol{pointer-events:none;color:var(--ink)}
.symbol path{fill:none;stroke:currentColor;stroke-width:1.8;stroke-linejoin:round;stroke-linecap:round}
.symbol text{fill:currentColor;text-anchor:middle;font-size:12px;font-weight:550}
#save .aim{opacity:1}
#reveal{pointer-events:none}
#signal{opacity:0}
#wash{fill:var(--selected);clip-path:inset(100% 0 0 0);transform-box:fill-box}
#reveal[data-kind=translate] #wash{fill:var(--violet)}
#reveal[data-kind=download] #wash{fill:var(--success)}
#reveal:not([data-kind=back]) .symbol{color:var(--on-accent)}
#roots .w{cursor:pointer}
@media(prefers-reduced-motion:reduce){*,*::before,*::after{transition:none!important;animation:none!important}}
.w.partial{cursor:pointer}
.w.partial .rim,.turning .rim{opacity:0;transition:none}
.turning .w:hover:not(.on,.path){--face:var(--panel);--hint:var(--muted)}
#children.turning .w:hover:not(.on,.path){--face:var(--surface)}
.caption,.more{pointer-events:none}
#svg.spinning,#svg.spinning *{cursor:grabbing}
.w{opacity:var(--alpha,1)}
#svg.busy .w:not(.pull){opacity:calc(var(--alpha,1)*.58)}
#svg .w.pull .v{opacity:0!important}
.w.partial:hover{filter:brightness(1.15)}
`;
  const CX = 340, CY = 270, RAD = Math.PI / 180;
  const safe = t => t.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;');
  const xy = (r, a) => [CX - r * Math.cos(a * RAD), CY + r * Math.sin(a * RAD)];
  const P = (r, a) => xy(r, a).map(v => v.toFixed(1)).join(' ');
  function shape(a, h, r0, r1) {
    const i = r0 + 9, o = r1 - 9, e = r => h - 9.5 / r / RAD;
    return `M${P(i, a - e(i))}L${P(o, a - e(o))}A${o} ${o} 0 0 0 ${P(o, a + e(o))}L${P(i, a + e(i))}A${i} ${i} 0 0 1 ${P(i, a - e(i))}Z`;
  }
  function sector(a, h, r0, r1) {
    return `M${P(r0, a - h)}L${P(r1, a - h)}A${r1} ${r1} 0 0 0 ${P(r1, a + h)}L${P(r0, a + h)}A${r0} ${r0} 0 0 1 ${P(r0, a - h)}Z`;
  }
  function arc(r, a, h) {
    return `M${P(r, a - h)}A${r} ${r} 0 0 0 ${P(r, a + h)}`;
  }
  const glyph = {
    translate: 'M3 5h12M9 2v3M5 9c2 4 4 6 7 7M13 5c-1 5-5 10-10 12M13 21l4.5-12L22 21M14.5 17h6',
    download: 'M12 3v12m-5-5 5 5 5-5M4 15v4q0 2 2 2h12q2 0 2-2v-4',
    back: 'M9 5 2 12l7 7M3 12h11q6 0 6 6v1',
    store: 'M4 3h12l5 5v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1M8 3v6h8V3M7 21v-7h10v7'
  };
  const names = { translate: '번역', download: '다운로드', back: '뒤로', store: '저장' };
  const disc = 'M340 184A86 86 0 0 0 340 356Z';

  // Only mounted for the desktop runtime. Touch and the settings editor use arc-collector.
  function mount({ entries, profile, arcLayout, hiddenClassificationIds = [], origin, onSave, onClose, onTemporary, onTranslate, inputKind }) {
    const model = globalThis.LakomicsClassificationTree;
    const tree = model.createModel(model.visibleEntries(entries, hiddenClassificationIds), profile);
    const layout = model.reconcileArcLayout(entries, profile, arcLayout);
    const pinned = new Set(tree.profile.pinnedClassificationIds);
    const lists = new Map();
    function items(parent) {
      if (!lists.has(parent)) {
        const ids = layout[parent ?? '__root__']?.slots || [];
        lists.set(parent, ids.filter(id => tree.byId.has(id) && (!parent || !pinned.has(id))));
      }
      return lists.get(parent);
    }
    const label = id => tree.path(id).map(entry => entry.name).join(' / ');
    const previousFocus = document.activeElement;
    const viewport = window.visualViewport;
    const left = origin?.x < (viewport?.offsetLeft || 0) + (viewport?.width || innerWidth) / 2;
    const quiet = window.matchMedia?.('(prefers-reduced-motion: reduce)') ?? { matches: false };
    const host = document.createElement('div');
    host.id = 'lakomics-arc-collector';
    const shadow = host.attachShadow({ mode: 'closed' });
    const $ = id => shadow.getElementById(id);
    shadow.innerHTML = `<style>${CSS}</style>
 <section class="panel ${left ? 'left' : ''}" role="dialog" aria-modal="true" aria-label="분류 선택" tabindex="-1">
 <svg id="svg" viewBox="${left ? 340 : -90} -48 430 636" role="group" aria-label="폴더 선택과 저장">
 <g id="roots"></g><g id="children"></g><g id="third"></g>
 <g class="c" id="save" role="group" aria-label="중앙 동작"></g>
 </svg><div id="note" role="status" hidden></div></section>`;
    const svg = $('svg'), save = $('save'), note = $('note'), panel = shadow.querySelector('.panel');
    const rings = [$('roots'), $('children'), $('third')];
    const listeners = new AbortController();
    const { signal } = listeners;
    const levels = [{ parent: null, pos: 0 }];
    const positions = new Map();
    const bound = (v, hi) => Math.max(0, Math.min(hi, v));
    const inFolder = () => levels.length > 1;
    const focus = element => element?.focus({ preventScroll: true });
    let sel = '', drag = null, press = null, wheel = null, wheelEnd, hold = 0, closed = false, busy = false;
    let timer, hover = '', anchor = null, sideHeld = false;
    const blocked = () => closed || busy || hold;
    const idle = () => !blocked() && !press && !drag;
    function flip() {
      return left ? 'transform="translate(680 0) scale(-1 1)"' : '';
    }

    function wedge(id, step, r0, r1) {
      const item = tree.byId.get(id), branch = items(id).length > 0, pin = pinned.has(id);
      const a = 0, h = step / 2 - .1;
      const [x, y] = xy((r0 + r1) / 2 - (branch ? 5 : 0), a);
      const mx = left ? 680 - x : x;
      const title = safe(label(id)), desc = (pin ? ', 고정' : '') + (branch ? ', 하위 폴더 있음' : '');
      const chars = Array.from(item.name);
      const tail = chars.slice(4).join('').trimStart();
      const lines = chars.length <= 5 ? [item.name] : [
        chars.slice(0, 4).join('').trimEnd(),
        Array.from(tail).length <= 5 ? tail : Array.from(tail).slice(0, 4).join('') + '…',
      ];
      const caption = lines.map((line, i) => {
        const width = line.length >= 5 ? 'textLength="60" lengthAdjust="spacingAndGlyphs"' : '';
        return `<tspan x="${mx}" y="${y + (pin ? 10 : 0) + (i - (lines.length - 1) / 2) * 16}" ${width}>${safe(line)}</tspan>`;
      }).join('');
      return `<g class="w" data-k="${safe(id)}" data-a="${a}" data-h="${h}" data-i="${r0}" data-r="${r1}" role="button" aria-label="${title}${desc}" tabindex="0">
  <g ${flip()}>
   <path class="hit" d="${sector(a, h, r0, r1)}"/>
   <path class="s" d="${shape(a, h, r0, r1)}"/>
   <path class="charge"/>
   ${branch ? chev(r1 - 15, a) : ''}
   ${branch ? `<path class="rim" pathLength="100" d="${arc(r1 - 4, a, h - 3)}"/>` : ''}
  </g>
  ${pin ? `<path class="pin" transform="translate(${mx} ${y - (lines.length === 1 ? 11 : 17)}) rotate(32) scale(.85)" d="M-5 -7H5L3 -5V0L6 3H-6L-3 0V-5ZM0 3V8"/>` : ''}

 <text class="${chars.length >= 4 ? 'long' : ''}" x="${mx}" y="${y + (pin ? 10 : 0)}">${caption}</text>
 </g>`;
    }

    function aim() {
      const indicator = save.querySelector('.aim');
      const path = sel && tree.path(sel).map(node => node.id);
      const root = rings[0].dial;
      const chosen = path && (root?.nodes.find(node => node.g.dataset.k === sel)
        || root?.nodes.find(node => path.includes(node.g.dataset.k)));
      indicator.style.visibility = chosen && !chosen.g.classList.contains('partial') ? 'visible' : 'hidden';
      if (chosen) indicator.setAttribute('transform', `rotate(${-Number(chosen.g.dataset.a)} ${CX} ${CY})`);
    }
    function freeze(d) {
      if (!d) return;
      cancelAnimationFrame(d.frame); clearTimeout(d.wait);
      d.frame = 0; d.wait = 0; d.target = null; d.pad = null;
      d.host.classList.remove('turning');
    }

    // Rotate only the sector geometry. Labels stay horizontal and fade out at the two peeks.
    function mountDial(host, level, index) {
      const ids = items(level.parent), capacity = index ? 6 : 7;
      const size = Math.min(capacity, ids.length), max = ids.length - size;
      const step = index === 0 ? 180 / (max ? 8 : 7) : index === 1 ? 18.6 : 13;
      const r0 = [96, 200, 288][index], r1 = [200, 288, 382][index];
      const edge = (size + (max ? 1 : 0)) * step / 2;
      const limit = [90, 66, 46][index] - edge;
      const offset = Math.max(-limit, Math.min(limit, level.angle || 0));
      const pos = bound(level.pos, max);
      const dial = { host, level, size, max, pos, step, r0, r1, offset, frame: 0, wait: 0, target: null, pad: null };
      const id = host.id + 'Limit';
      const plate = index === 1 ? `<g ${flip()}><path class="plate"/></g>` : '';
      host.innerHTML = `<defs><clipPath id="${id}"><path ${flip()} d="${sector(offset, edge, r0 - 1, r1 + 1)}"/></clipPath></defs>` + plate +
        '<g clip-path="url(#' + id + ')">' + ids.map(id => wedge(id, step, r0, r1)).join('') + '</g>';
      dial.plate = host.querySelector('.plate');
      dial.nodes = Array.from(host.querySelectorAll('.w'), g => {
        const face = g.firstElementChild, text = g.querySelector('text'), pin = g.querySelector('.pin');
        const x = Number(text.getAttribute('x')), y = Number(text.getAttribute('y')) - (pin ? 10 : 0);
        const group = document.createElementNS(svg.namespaceURI, 'g'); group.setAttribute('class', 'caption');
        if (pin) group.append(pin);
        group.append(text); g.append(group);
        const dots = document.createElementNS(svg.namespaceURI, 'path');
        dots.setAttribute('class', 'more'); dots.setAttribute('d', 'M-5 0h.5 M0 0h.5 M5 0h.5'); g.append(dots);
        return { g, face, group, dots, x, y, r: Math.abs(x - CX), v: face.querySelector('.v') };
      });
      renderDial(dial, pos);
      return dial;
    }
    function renderDial(d, pos) {
      d.pos = pos;
      if (d.plate) {
        const above = Math.min(d.size / 2 + .5, d.size / 2 + pos), below = Math.min(d.size / 2 + .5, d.size / 2 + d.max - pos);
        d.plate.setAttribute('d', shape(d.offset + (below - above) * d.step / 2, (above + below) * d.step / 2 + .75, 198, 294));
      }
      d.nodes.forEach(({ g, face, group, dots, x, y, r, v }, i) => {
        const slot = i - pos - (d.size - 1) / 2, a = d.offset + slot * d.step, edge = Math.abs(slot), peek = edge > d.size / 2;
        const fade = d.max ? bound((edge - d.size / 2 + .45) / .8, 1) : 0;
        const hidden = edge >= d.size / 2 + 1;
        // Exclude off-dial hit paths too, even when their angles wrap around.
        if (hidden && g.style.display === 'none') return;
        g.dataset.a = a;
        g.style.display = hidden ? 'none' : '';
        g.classList.toggle('partial', peek);
        g.setAttribute('tabindex', peek ? '-1' : '0');
        g.setAttribute('aria-hidden', String(peek));
        if (hidden) return;
        g.style.setProperty('--alpha', 1 - .38 * fade);
        face.setAttribute('transform', `rotate(${left ? a : -a} ${CX} ${CY})` + (left ? ' translate(680 0) scale(-1 1)' : ''));
        const [tx, ty] = xy(r, a);
        group.setAttribute('transform', `translate(${(left ? 680 - tx : tx) - x} ${ty - y})`);
        group.style.opacity = 1 - fade;
        if (v) v.style.opacity = 1 - fade;
        const [px, py] = xy((d.r0 + d.r1) / 2, d.offset + Math.sign(slot) * Math.min(edge, d.size / 2 + .23) * d.step);
        dots.setAttribute('transform', `translate(${left ? 680 - px : px} ${py})`);
        dots.style.opacity = fade;
      });
      if (d.host === rings[0]) aim();

    }
    function dialAt(g) {
      return rings.find(ring => ring.contains(g))?.dial;
    }
    function prepare(d) {
      clearHover();
      const depth = levels.indexOf(d.level);
      if (depth < levels.length - 1) {
        while (levels.length > depth + 1) sel = levels.pop().previous;
        paint();
      }
      d.host.classList.add('turning');
    }
    function rest(d, target) {
      freeze(d);
      d.level.pos = target;
      positions.set(d.level.parent, target);
      renderDial(d, target);
      const active = shadow.activeElement;
      if (d.host.contains(active) && active.closest('.partial')) {
        const index = d.nodes.findIndex(node => node.g === active);
        focus(d.nodes[bound(index - target, d.size - 1) + target].g);
      }
    }
    function glide(d, target, v = 0, ms = 248) {
      const from = d.pos, delta = target - from;
      freeze(d);
      if (quiet.matches || Math.abs(delta) < .0001) { rest(d, target); return; }
      d.target = target; d.host.classList.add('turning');
      const t0 = performance.now(), slope = bound(v * ms / delta, 2.8);
      function animate(time) {
        const t = bound((time - t0) / ms, 1), r = 1 - t;
        if (t >= 1) { rest(d, target); return; }
        renderDial(d, from + delta * (1 - (1 + (3 - slope) * t) * r * r * r));
        d.frame = requestAnimationFrame(animate);
      }
      d.frame = requestAnimationFrame(animate);
    }
    function turn(d, step) {
      if (!d || !d.max || !idle()) return;
      const target = bound((d.target ?? Math.round(d.pos)) + step, d.max);
      if (target === d.target || target === d.pos && !d.frame && !d.wait) return;
      prepare(d);
      glide(d, target, (target - d.pos) * .006, 225);
    }
    function rubber(d, p) {
      const limit = bound(p, d.max), off = p - limit;
      return limit + (quiet.matches ? 0 : off * .46 / (1 + Math.abs(off) * 1.25));
    }
    svg.addEventListener('wheel', e => {
      if (e.ctrlKey || !e.deltaY || Math.abs(e.deltaY) < Math.abs(e.deltaX)) return;
      if (!idle()) { e.preventDefault(); return; }
      const d = dialAt(e.target.closest('.w'));
      if (!d) return;
      e.preventDefault(); if (!d.max) return;
      const now = performance.now(), direction = Math.sign(e.deltaY);
      if (e.deltaMode !== 0 || Math.abs(e.deltaY) >= 40) {
        if (d.notch === direction && now - d.when < 105) return;
        d.when = now; d.notch = direction; turn(d, direction); return;
      }
      if (d.pad === null) { freeze(d); prepare(d); d.pad = d.pos; }
      clearTimeout(d.wait);
      d.pad += e.deltaY / (d.step * RAD * (d.r0 + d.r1) / 2);
      d.pad = Math.max(-.65, Math.min(d.max + .65, d.pad));
      renderDial(d, rubber(d, d.pad));
      d.wait = setTimeout(() => glide(d, bound(Math.round(d.pos), d.max)), 125);
    }, { passive: false });
    function angleAt(e) {
      const q = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.getScreenCTM().inverse());
      return Math.atan2(q.y - CY, (left ? 1 : -1) * (q.x - CX)) / RAD;
    }
    function startDrag(e) {
      const g = e.target.closest('.w');
      if (e.button !== 0 || !e.isPrimary || !g || !idle()) return;
      const dial = dialAt(g);
      e.preventDefault(); clearHover(); clearCenter(); svg.setPointerCapture(e.pointerId);
      const a = angleAt(e);
      drag = {
        id: e.pointerId, k: g.dataset.k, g, dial, x: e.clientX, y: e.clientY, a, ux: (left ? 1 : -1) * Math.cos(a * RAD), uy: Math.sin(a * RAD), limit: 36,
        mode: 'pending', peek: g.classList.contains('partial'), prior: dial.target ?? Math.round(dial.pos)
      };
      freeze(dial);
      drag.base = dial.pos;
      drag.samples = [{ t: performance.now(), p: dial.pos }];
    }
    function slide(e, d) {
      const now = performance.now();
      let delta = angleAt(e) - d.a;
      if (delta > 180) delta -= 360; if (delta < -180) delta += 360;
      const p = d.base - delta / d.dial.step;
      if (d.samples.at(-1).p !== p) d.updated = now;
      d.samples.push({ t: now, p });
      d.samples = d.samples.filter(x => now - x.t <= 100);
      renderDial(d.dial, rubber(d.dial, p));
    }
    function dropDial(d, cancel) {
      const dial = d.dial; svg.classList.remove('spinning');
      if (cancel) { glide(dial, d.prior); return; }
      const a = d.samples[0], b = d.samples.at(-1);
      const v = performance.now() - d.updated <= 60 ? (b.p - a.p) / Math.max(14, b.t - a.t) : 0;
      const projected = bound(dial.pos + Math.max(-1, Math.min(1, v * 115)), dial.max);
      const target = bound(Math.round(projected), dial.max);
      glide(dial, target, v, dial.pos < 0 || dial.pos > dial.max ? 300 : 235);
    }
    function track(e) {
      const d = drag;
      if (!d || e.pointerId !== d.id) return;
      if (d.mode === 'pending') {
        const dx = e.clientX - d.x, dy = e.clientY - d.y, dist = Math.hypot(dx, dy);
        if (dist < 7) return;
        const outward = dx * d.ux + dy * d.uy, tangent = Math.abs(dy * d.ux - dx * d.uy);
        if (!d.dial.max && tangent > Math.abs(outward)) { d.mode = 'cancel'; return; }
        if (d.peek || tangent > Math.abs(outward)) {
          d.mode = 'dial'; prepare(d.dial); svg.classList.add('spinning');
        } else if (outward > 0) {
          d.mode = 'save'; beginPull(d);
        } else d.mode = 'cancel';
      }
      if (d.mode === 'dial') slide(e, d);
      if (d.mode === 'save') move(e);
    }

    function bubble(text, good = false) {
      note.hidden = !text;
      note.textContent = text;
      note.classList.toggle('good', good);
    }
    function showPath() {
      bubble(sel ? label(sel) : inFolder() ? label(levels.at(-1).parent) : '');
    }
    // Keep the parent DOM in place for the expanding rim. Beyond three levels
    // start another fan, retaining the previous fan's positions for Back.
    function paint() {
      const first = Math.floor((levels.length - 1) / rings.length) * rings.length;
      rings.forEach((ring, i) => {
        const level = levels[first + i];
        if (level === ring.dial?.level) return;
        const swapping = Boolean(ring.dial);
        freeze(ring.dial);
        ring.replaceChildren();
        ring.dial = null;
        if (level) {
          ring.dial = mountDial(ring, level, i);
          ring.setAttribute('class', swapping ? 'new switch' : 'new');
        }
      });
      const ancestors = new Set(tree.path(sel).map(entry => entry.id));
      svg.querySelectorAll('.w').forEach(g => {
        const k = g.dataset.k, on = k === sel, open = levels.some(level => level.parent === k);
        g.classList.toggle('on', on);
        g.classList.toggle('path', open);
        g.classList.toggle('has', !on && ancestors.has(k));
        g.setAttribute('aria-pressed', on);
        if (items(k).length) g.setAttribute('aria-expanded', open);
      });
      aim(); refreshCenter(); showPath();
      if (!shadow.activeElement && host.isConnected) focus(panel);
    }
    function expand(g, select = false) {
      clearHover();
      const id = g.dataset.k, d = dialAt(g);
      const depth = levels.indexOf(d.level);
      if (depth < 0) return;
      if (levels[depth + 1]?.parent === id) {
        if (select) {
          sel = id;
          levels[depth + 1].previous = id;
          levels.length = depth + 2;
        }
      } else {
        while (levels.length > depth + 1) sel = levels.pop().previous;
        if (select) sel = id;
        if (items(id).length && !levels.some(level => level.parent === id)) {
          levels.push({ parent: id, previous: sel, pos: positions.get(id) || 0, angle: +g.dataset.a });
        }
      }
      paint();
    }
    function back() {
      if (!idle() || !inFolder()) return;
      clearHover();
      const { previous, parent } = levels.pop();
      sel = previous;
      const restore = shadow.activeElement?.closest('.w');
      paint();
      if (restore) focus(rings.find(ring => ring.dial?.level === levels.at(-1))?.dial.nodes.find(node => node.g.dataset.k === parent)?.g);
    }
    function clearHover() { clearTimeout(timer); hover = ''; anchor = null; }
    function over(e) {
      if (!idle() || e.buttons || e.pointerType === 'touch') return;
      const g = e.target.closest('.w');
      if (!g || g.closest('.partial,.turning') || g.classList.contains('path')) { clearHover(); return; }
      const id = g.dataset.k;
      if (!items(id).length && dialAt(g).level === levels.at(-1)) { clearHover(); return; }
      // Crossing siblings on the way to an outer ring should not switch branches.
      if (hover === id && (!inFolder() || Math.hypot(e.clientX - anchor.x, e.clientY - anchor.y) < 7)) return;
      clearHover(); hover = id; anchor = { x: e.clientX, y: e.clientY };
      timer = setTimeout(() => {
        if (idle() && hover === id && g.isConnected) expand(g);
      }, 200);
    }
    svg.addEventListener('pointermove', over);
    svg.addEventListener('pointerleave', clearHover);
    function setupCenter() {
      save.innerHTML = `<g class="hub"><path class="guide" d="${arc(91, 0, 90)}"/><path class="aim" d="${arc(91, 0, 9)}"/></g>
 <g id="actions"></g><g id="reveal" aria-hidden="true"><path id="wash"/><g id="signal"></g></g>`;
    }
    function iconAndText(kind, x, y) {
      return `<g class="symbol" transform="translate(${x} ${y})"><path transform="translate(-12 -20)" d="${glyph[kind]}"/><text y="20">${names[kind]}</text></g>`;
    }
    function centerButton(kind, shape, y) {
      if ((kind === 'translate' && !onTranslate) || (kind === 'download' && !onTemporary)) {
        return `<path class="pad" ${flip()} d="${shape}"/>`;
      }
      const title = kind === 'store' ? safe(label(sel)) + '에 저장' : names[kind];
      return `<g data-action="${kind}" role="button" tabindex="0" aria-label="${title}"><path class="pad" ${flip()} d="${shape}"/>${iconAndText(kind, CX + (left ? 1 : -1) * (kind === 'store' ? 38 : 33), y)}</g>`;
    }
    function refreshCenter() {
      const mode = sel ? 'store' : inFolder() ? 'back' : 'download', signature = [mode, left, sel].join(':');
      if ($('actions').dataset.signature !== signature) {
        const focused = save.contains(shadow.activeElement);
        $('actions').dataset.signature = signature;
        $('actions').innerHTML = sel ? centerButton('store', disc, CY) :
          centerButton('translate', 'M340 184 A86 86 0 0 0 254 269 H340 Z', CY - 34) +
          centerButton(mode, 'M254 271 A86 86 0 0 0 340 356 V271 Z', CY + 32);
        if (focused) $('actions').querySelector('[data-action]')?.focus({ preventScroll: true });
      }
    }
    function showProgress(kind = '', p = 0, sign = 1, duration = 0) {
      const top = $('reveal'), wash = $('wash'), signal = $('signal');
      const time = quiet.matches ? 0 : duration;
      if (kind && (top.dataset.kind !== kind || top.dataset.side !== String(left))) {
        top.dataset.kind = kind; top.dataset.side = String(left);
        wash.setAttribute('d', left ? 'M340 184A86 86 0 0 1 340 356Z' : disc);
        signal.innerHTML = iconAndText(kind, CX + (left ? 38 : -38), CY);
      }
      const hidden = (1 - p) * 100, move = quiet.matches ? 0 : (1 - p) * 18;
      const style = wash.style;
      style.transition = 'clip-path ' + time + 'ms ease-out';
      if (kind) top.dataset.direction = String(sign); else sign = Number(top.dataset.direction) || 1;
      const direction = top.dataset.kind === 'translate' ? 'x' : 'y';
      if (direction === 'x') style.clipPath = left ? `inset(0 ${hidden}% 0 0)` : `inset(0 0 0 ${hidden}%)`;
      else style.clipPath = sign > 0 ? `inset(${hidden}% 0 0 0)` : `inset(0 0 ${hidden}% 0)`;
      for (const element of [signal, $('actions')]) element.style.transition = 'opacity ' + time + 'ms ease-out, transform ' + time + 'ms ease-out';
      $('actions').style.opacity = 1 - p; signal.style.opacity = p;
      signal.style.transform = direction === 'x' ? `translateX(${(left ? -1 : 1) * move}px)` : `translateY(${sign * move}px)`;
    }
    function clearCenter() {
      clearTimeout(hold); hold = 0; clearTimeout(wheelEnd); wheel = null;
      const last = press; press = null;
      if (last && save.hasPointerCapture(last.id)) save.releasePointerCapture(last.id);
      showProgress();
    }

    async function perform(kind, event, id = sel) {
      if (!idle()) return;
      clearHover();
      if (kind === 'back') { back(); return; }
      if (kind === 'store' && !id) return;
      busy = true;
      try {
        if (kind === 'translate') {
          if (onTranslate?.(event)) close();
          return;
        }
        const result = kind === 'store' ? await onSave(id) : await onTemporary?.();
        if (closed) return;
        if (result === true || result?.ok) close(result === true ? undefined : result);
        else if (result?.message || kind === 'store') bubble(result?.message || '저장 실패');
      } catch {
        if (!closed) bubble('작업 실패 · 다시 시도');
      } finally {
        busy = false;
      }
    }
    function confirmCenter(kind, extra = 0, event = null) {
      hold = setTimeout(() => {
        hold = 0;
        showProgress('', 0, 1, 140);
        void perform(kind, event);
      }, 120 + (quiet.matches ? 0 : extra));
    }
    function centerMove(e) {
      if (!press || press.id !== e.pointerId) return;
      const dx = e.clientX - press.x, dy = e.clientY - press.y;
      if (!press.axis && Math.hypot(dx, dy) >= 10) press.axis = Math.abs(dy) > Math.abs(dx) ? 'y' : Math.abs(dx) > Math.abs(dy) ? 'x' : 'cancel';
      if (!press.axis) return;
      const amount = press.axis === 'x' ? dx * (left ? -1 : 1) : press.axis === 'y' ? dy : 0;
      const kind = press.axis === 'x' ? (amount > 0 && onTranslate ? 'translate' : '') : inFolder() ? 'back' : amount > 0 && onTemporary ? 'download' : '';
      const p = kind ? Math.min(1, Math.abs(amount) / 48) : 0;
      press.action = p === 1 ? kind : ''; press.sign = Math.sign(amount); press.kind = kind;
      showProgress(kind, p, press.sign);
    }
    save.addEventListener('pointerdown', e => {
      if (e.button || !e.isPrimary || !idle()) return;
      const item = e.target.closest('[data-action]');
      e.preventDefault(); clearHover(); clearCenter();
      press = { id: e.pointerId, x: e.clientX, y: e.clientY, tap: item?.dataset.action }; save.setPointerCapture(e.pointerId);
    });
    save.addEventListener('pointermove', centerMove);
    save.addEventListener('pointerup', e => {
      if (!press || e.pointerId !== press.id || e.button !== 0) return;
      centerMove(e); const d = press; press = null;
      if (save.hasPointerCapture(d.id)) save.releasePointerCapture(d.id);
      if (!d.axis && d.tap) void perform(d.tap, e);
      else if (d.action) confirmCenter(d.action, 0, e);
      else showProgress(d.kind, 0, d.sign, 150);
    });
    for (const type of ['lostpointercapture', 'pointercancel']) save.addEventListener(type, e => {
      if (press?.id === e.pointerId) clearCenter();
    });
    save.addEventListener('wheel', e => {
      if (e.ctrlKey || !e.deltaY || Math.abs(e.deltaX) >= Math.abs(e.deltaY)) return;
      e.preventDefault(); e.stopPropagation();
      if (press || drag || closed || busy || (!inFolder() && !onTemporary)) return;
      clearHover();
      const w = wheel ??= { dist: 0, until: 0 }, now = performance.now(), dir = Math.sign(e.deltaY);
      clearTimeout(wheelEnd);
      if (!hold && !w.committed) {
        const notch = e.deltaMode !== 0 || Math.abs(e.deltaY) >= 40;
        if (notch) {
          if (w.direction !== dir || now >= w.until) {
            w.direction = dir; w.until = now + 110;
            if (inFolder()) { w.dist = 0; w.committed = dir > 0; showProgress(); back(); }
            else if (dir < 0) { w.dist = 0; showProgress('', 0, 1, 150); }
            else {
              w.dist = Math.max(0, w.dist) + 50; showProgress('download', Math.min(1, w.dist / 150), 1, 120);
              if (w.dist >= 150) { w.committed = w.down = true; confirmCenter('download', 120); }
            }
          }
        } else {
          w.dist += e.deltaY;
          const kind = inFolder() ? 'back' : w.dist > 0 ? 'download' : '', limit = inFolder() ? 48 : 150;
          const p = kind ? Math.min(1, Math.abs(w.dist) / limit) : 0;
          showProgress(kind, p, Math.sign(w.dist));
          if (p === 1) { w.committed = true; w.down = kind === 'download'; confirmCenter(kind); }
        }
      }
      wheelEnd = setTimeout(() => { wheel = null; if (!hold) showProgress('', 0, 1, 150); }, w.committed ? (w.down ? 300 : 200) : 600);
    }, { passive: false });
    function beginPull(d) {
      const g = d.g;
      const deg = +g.dataset.a, h = +g.dataset.h, r0 = +g.dataset.i, r1 = +g.dataset.r;
      const a = deg * RAD, ux = (left ? 1 : -1) * Math.cos(a), uy = Math.sin(a);
      const [bx, by] = xy(r1 + 34, deg), cx = left ? 680 - bx : bx;
      const slot = document.createComment('pressed'); g.before(slot);
      const bar = document.createElementNS('http://www.w3.org/2000/svg', 'g');
      bar.setAttribute('class', 'gate');
      bar.innerHTML = `<g ${flip()}><path class="arc" d="${arc(r1 + 19, deg, h - 2)}"/><circle cx="${bx}" cy="${by}" r="11"/><path class="go" d="M2-5L-3 0L2 5" transform="translate(${bx} ${by}) rotate(${-deg})"/></g><path class="ck" d="M-5 0L-1.5 3.5L5-3.5" transform="translate(${cx} ${by})"/>`;
      svg.append(bar, g);
      Object.assign(d, { slot, ux, uy, deg, h, r0, r1, bar, meter: g.querySelector('.charge') });
      g.classList.add('pull'); svg.classList.add('busy');
    }
    function move(e) {
      if (!drag || e.pointerId !== drag.id) return;
      const d = drag, dx = e.clientX - d.x, dy = e.clientY - d.y, len = Math.hypot(dx, dy);
      const forward = dx * d.ux + dy * d.uy;
      // The chord must point out of the pressed wedge. A sideways sweep cannot save.
      const valid = forward >= len * .62;
      const px = valid ? len : 0, progress = Math.min(1, px / d.limit), nd = progress * 18;
      d.ready = px >= d.limit;
      d.g.setAttribute('transform', `translate(${d.ux * nd} ${d.uy * nd})`);
      d.g.classList.toggle('ready', d.ready); d.bar.classList.toggle('ready', d.ready);
      d.meter.setAttribute('d', progress > .02 ? shape(0, d.h, d.r0, d.r0 + 18 + (d.r1 - d.r0 - 18) * progress) : '');
      bubble(d.ready ? label(d.k) + '  ·  놓으면 저장' : '', d.ready);
    }
    function chev(r, a) { return `<path class="v" d="M4-7L-3 0L4 7" transform="translate(${P(r, a)}) rotate(${-a})"/>`; }
    function finish(cancel = false) {
      const d = drag; if (!d) return;
      drag = null;
      if (svg.hasPointerCapture(d.id)) svg.releasePointerCapture(d.id);
      if (d.mode === 'dial') { dropDial(d, cancel); return; }
      if (d.mode !== 'save') {
        if (d.dial.pos !== d.prior) rest(d.dial, d.prior);
        if (cancel || d.mode === 'cancel') return;
        if (d.peek) { turn(d.dial, +d.g.dataset.a < 0 ? -1 : 1); return; }
        expand(d.g, true); return;
      }
      d.g.removeAttribute('transform'); d.g.classList.remove('pull', 'ready'); d.bar.remove();
      d.slot.replaceWith(d.g); svg.classList.remove('busy'); bubble('');
      if (d.dial.pos !== d.prior) rest(d.dial, d.prior);
      if (cancel) { showPath(); return; }
      if (d.ready) void perform('store', null, d.k);
      else {
        // Commit the reinserted wedge's closed rim before starting a click-open transition.
        const edge = d.g.querySelector('.rim');
        if (edge && !d.g.classList.contains('path')) void getComputedStyle(edge).strokeDashoffset;
        expand(d.g, true);
      }
    }
    svg.addEventListener('pointerdown', startDrag);
    svg.addEventListener('pointermove', track);
    svg.addEventListener('pointerup', e => {
      if (!drag || drag.id !== e.pointerId || e.button !== 0) return;
      track(e); finish();
    });
    for (const evt of ['pointercancel', 'lostpointercapture']) svg.addEventListener(evt, e => { if (drag?.id === e.pointerId) finish(true); });

    function keydown(e) {
      if (e.altKey || e.metaKey || (e.ctrlKey && e.key !== 'Enter')) return;
      const key = e.key;
      const g = e.target.closest('.w');
      const button = e.target.closest('[data-action]');
      const d = dialAt(g) || rings.filter(ring => ring.dial).at(-1)?.dial;
      if (!['Escape', 'Backspace', 'PageUp', 'PageDown', 'Tab', 'ArrowUp', 'ArrowDown', 'ArrowRight', 'Enter', ' ', 't', 'T'].includes(key)) return;
      e.preventDefault(); e.stopPropagation();
      if (key === 'Escape' && !busy) { close(); return; }
      if (!idle()) return;
      clearHover();
      if (key === 'Tab' || key === 'ArrowUp' || key === 'ArrowDown') {
        const buttons = [...svg.querySelectorAll(key === 'Tab' ? '[tabindex="0"]' : '.w[tabindex="0"]')];
        const i = buttons.indexOf(shadow.activeElement);
        const direction = (key === 'Tab' ? e.shiftKey : key === 'ArrowUp') ? -1 : 1;
        focus(buttons[i < 0 ? (direction > 0 ? 0 : buttons.length - 1) : (i + direction + buttons.length) % buttons.length]);
        return;
      }
      if (key === 'PageDown' || key === 'PageUp') { turn(d, key === 'PageDown' ? 1 : -1); return; }
      if (e.repeat) return;
      clearCenter();
      if (key === 'Backspace') { back(); return; }
      if (key.toLowerCase() === 't') {
        if (!inFolder() && onTemporary && !e.shiftKey) void perform('download', e);
      } else if (e.ctrlKey) void perform('store', e);
      else if (g && !g.classList.contains('partial')) {
        expand(g, key !== 'ArrowRight');
        if (items(g.dataset.k).length) {
          const child = rings.find(ring => ring.dial?.level.parent === g.dataset.k);
          focus(child?.querySelector('.w[tabindex="0"]'));
        }
      } else if (button && key !== 'ArrowRight') void perform(button.dataset.action, e);
    }
    panel.addEventListener('keydown', keydown);
    panel.addEventListener('pointerdown', e => {
      if (e.button === 0 && idle() && !e.target.closest('.w,#save')) close();
    });
    // Swallow the entire mouse Back sequence, including the release after dismissal.
    const backEvents = ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'auxclick'];
    function removeBack() {
      for (const type of backEvents) window.removeEventListener(type, mouseBack, true);
    }
    function mouseBack(e) {
      if (e.button !== 3) return;
      e.preventDefault(); e.stopImmediatePropagation();
      if (e.type === 'pointerdown' || e.type === 'mousedown') {
        if (sideHeld) return;
        sideHeld = true;
        if (!idle()) return;
        clearCenter();
        if (inFolder()) back(); else close();
      } else if (closed) {
        if (e.type === 'auxclick') removeBack();
        else if (e.type === 'pointerup') setTimeout(removeBack, 150);
      } else sideHeld = false;
    }
    function dispose() {
      if (closed) return;
      closed = true;
      listeners.abort();
      if (!sideHeld) removeBack();
      else setTimeout(removeBack, 1500);
      clearHover();
      clearCenter();
      for (const ring of rings) freeze(ring.dial);
      drag = null;
      host.remove();
    }
    function close(result) {
      if (closed) return;
      dispose();
      if (previousFocus?.isConnected) focus(previousFocus);
      onClose?.(result);
    }
    const openScrollY = window.scrollY || 0;
    window.addEventListener('scroll', () => {
      if (idle() && Math.abs(window.scrollY - openScrollY) >= Math.max(120, innerHeight * .25)) close();
    }, { passive: true, signal });
    window.addEventListener('blur', () => {
      sideHeld = false; clearHover(); clearCenter(); finish(true);
    }, { signal });
    window.addEventListener('pagehide', dispose, { signal });
    for (const type of backEvents) window.addEventListener(type, mouseBack, true);
    setupCenter();
    paint();
    document.documentElement.append(host);
    focus(inputKind === 'keyboard' ? svg.querySelector('[tabindex="0"]') || panel : panel);
    return { host, dispose, close };
  }
  globalThis.LakomicsPcArc = { mount };
})();
