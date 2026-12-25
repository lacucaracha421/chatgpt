// Three card face directions to compare with cards.js. Each tier has its own composition, lettering
// and material, so N and LR differ at a glance without extra ornament.
// Mask channels: red = holographic foil, green = height (128 flat), blue = metal leaf.
'use strict';
window.CardFaces = (() => {
const W = 630, H = 880, INK = '#17161a', PAPER = '#f4f2ed', GOLD = '#d9b261', SILVER = '#c3c8d0';
const RANK = { n: 0, r: 1, sr: 2, ssr: 3, ur: 4, lr: 5 };
const F = (w, s) => `${w} ${s}px Pretendard`;

function hsl(hex, l, s = 1) {              // the attribute colour at another lightness
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255), a = Math.max(r, g, b), z = Math.min(r, g, b), d = a - z, L = (a + z) / 2;
  const h = !d ? 0 : a === r ? ((g - b) / d + 6) % 6 : a === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return `hsl(${Math.round(h * 60)} ${Math.round((d ? d / (1 - Math.abs(2 * L - 1)) : 0) * s * 100)}% ${l}%)`;
}
function layers(k) {
  const make = () => { const c = document.createElement('canvas'); c.width = W * k; c.height = H * k; const x = c.getContext('2d'); x.scale(k, k); x.textBaseline = 'alphabetic'; return x; };
  const o = { bg: make(), frame: make(), subject: null, front: make(), mask: make(), make }; o.mask.fillStyle = 'rgb(0,128,0)'; o.mask.fillRect(0, 0, W, H); return o;
}
const done = o => Object.fromEntries(['bg', 'frame', 'subject', 'front', 'mask'].map(n => [n, o[n] && o[n].canvas]));
function cover(x, im, l, t, w, h, ay = .1) { const iw = im.naturalWidth, ih = im.naturalHeight, s = Math.max(w / iw, h / ih); x.save(); x.beginPath(); x.rect(l, t, w, h); x.clip(); x.drawImage(im, l + (w - iw * s) / 2, t + (h - ih * s) * ay, iw * s, ih * s); x.restore(); }
function ring(x, p, r, fill, bottom = p) { x.beginPath(); x.rect(0, 0, W, H); x.roundRect(p, p, W - p * 2, H - p - bottom, r); x.fillStyle = fill; x.fill('evenodd'); }
// Flat text; with `m` the same shape goes into the mask as raised leaf or foil.
function text(o, s, x, y, font, fill, { align = 'left', m, track = 0, fit = 0 } = {}) {
  for (const c of m ? [o.front, o.mask] : [o.front]) {
    c.save(); c.font = font; c.letterSpacing = track + 'px'; c.textAlign = align; const w = c.measureText(s).width; c.translate(x, y); if (fit && w > fit) c.scale(fit / w, fit / w);
    c.fillStyle = c === o.mask ? m : fill; c.fillText(s, 0, 0); c.restore();
  }
}
// Foil fades out where faces usually are, so the drawing stays readable.
function foil(o, strong, soft, l = 0, t = 0, w = W, h = H) { const g = o.mask.createRadialGradient(W / 2, 300, 60, W / 2, 330, 470); g.addColorStop(0, `rgb(${soft},128,0)`); g.addColorStop(1, `rgb(${strong},128,0)`); o.mask.fillStyle = g; o.mask.fillRect(l, t, w, h); }
function shade(x, from, to, a, rgb = '12,11,15') { const g = x.createLinearGradient(0, from, 0, to); for (let i = 0; i <= 8; i++) { const t = i / 8; g.addColorStop(t, `rgba(${rgb},${(a * t * t * (3 - 2 * t)).toFixed(3)})`); } x.fillStyle = g; x.fillRect(0, Math.min(from, to), W, Math.abs(to - from)); }
function subject(o, im, l, bottom) {       // only the head may cross the top edge
  if (!im) return; o.subject = o.make(); const x = o.subject, h = H + 14, w = h * im.naturalWidth / im.naturalHeight; x.beginPath(); x.rect(l, 0, W - l * 2, H - bottom); x.clip(); x.drawImage(im, (W - w) / 2, H - h, w, h);
}
const LEAF = 'rgb(40,176,120)', METAL = 'rgb(60,176,255)', FOIL = 'rgb(255,170,120)', GILT = '#f3d58c', DARK = '#121115';
const code = c => `${c.set}-${c.no}`, up = c => c.tier.toUpperCase();
const rgb = v => { const x = document.createElement('canvas').getContext('2d'); x.fillStyle = v; x.fillRect(0, 0, 1, 1); return x.getImageData(0, 0, 1, 1).data; };

// How the big lettering is set. `word` picks what it says, `tone` how loud it is.
const HANGUL = { font: '900 200px Pretendard', track: '-6px', word: c => c.name };
const TYPES = {
  gothic: HANGUL,
  serif: { font: '900 200px "Noto Serif KR"', track: '-14px', word: c => c.name, tall: 1.9, serif: true },
  latin: { font: '400 200px Anton', track: '0px', word: c => (c.en || c.name).toUpperCase(), latin: true, tall: 1.5, serif: true },
  quiet: { ...HANGUL, quiet: true },
};
// Korean-only names. `bold` thickens a hairline face so it holds up behind a figure.
const KOREAN = {
  partial: { font: '400 200px "Partial Sans KR", "Noto Serif KR"', track: '0px', word: c => c.name, tall: 1.3 },
  gasoek: { font: '400 200px "Gasoek One", "Noto Serif KR"', track: '0px', word: c => c.name, tall: 1.3 },
  goje: { font: '400 200px "Baekrokdang Goje", "Noto Serif KR"', track: '0px', word: c => c.name, tall: 1.4, bold: 7 },
};
// Mixed: solid blocks for the low tiers, cut letters above, gold line work for UR.
const BY_TIER = { n: 'gasoek', r: 'gasoek', sr: 'partial', ssr: 'partial', ur: 'goje', lr: 'partial' };
let TYPE = HANGUL;
const small = (w, s) => TYPE.serif ? `900 ${s}px "Noto Serif KR"` : F(w, s);   // the name in reading size

// Letters stretched to fill a box by their real ink bounds. `max` limits the distortion.
function fill(xs, s, [l, t, w, h], { max = 1.5, line = 0, align = 0, base = 1 } = {}) {
  const m = xs[0][0]; m.save(); m.font = TYPE.font; m.letterSpacing = TYPE.track; m.textAlign = 'left'; const b = m.measureText(s), bw = b.actualBoundingBoxLeft + b.actualBoundingBoxRight, bh = b.actualBoundingBoxAscent + b.actualBoundingBoxDescent; m.restore();
  let sx = w / bw, sy = h / bh; if (sy > sx * max) sy = sx * max; if (sx > sy * 1.12) sx = sy * 1.12;
  const x0 = l + (w - bw * sx) * align, y0 = t + (h - bh * sy) * base;
  if (line) {                                // outer contour only: variable fonts overlap their strokes inside
    for (const [x, style] of xs) {
      const c = document.createElement('canvas'), q = c.getContext('2d'), z = 1.5; c.width = Math.ceil((bw * sx + line * 4) * z); c.height = Math.ceil((bh * sy + line * 4) * z); q.scale(z, z); q.translate(line * 2 + b.actualBoundingBoxLeft * sx, line * 2 + b.actualBoundingBoxAscent * sy); q.scale(sx, sy);
      q.font = TYPE.font; q.letterSpacing = TYPE.track; q.strokeStyle = style; q.fillStyle = '#000'; q.lineJoin = 'round'; q.lineWidth = line * 2 / Math.sqrt(sx * sy); q.strokeText(s, 0, 0); q.globalCompositeOperation = 'destination-out'; q.fillText(s, 0, 0); x.drawImage(c, x0 - line * 2, y0 - line * 2, c.width / z, c.height / z);
    }
    return [x0, y0, bw * sx, bh * sy];
  }
  for (const [x, style] of xs) { x.save(); x.font = TYPE.font; x.letterSpacing = TYPE.track; x.textAlign = 'left'; x.translate(x0 + b.actualBoundingBoxLeft * sx, y0 + b.actualBoundingBoxAscent * sy); x.scale(sx, sy); x.fillStyle = style; if (TYPE.bold) { x.strokeStyle = style; x.lineWidth = TYPE.bold; x.strokeText(s, 0, 0); } x.fillText(s, 0, 0); x.restore(); }
  return [x0, y0, bw * sx, bh * sy];
}
// One character per row, filling a column.
function column(xs, s, [l, t, w, h], opt = {}) { const list = Array.from(s.replace(/\s/g, '')), gap = 12, each = Math.min((h - gap * (list.length - 1)) / list.length, w * 1.5); list.forEach((ch, i) => fill(xs, ch, [l, t + i * (each + gap), w, each], { max: 1.6, align: .5, base: 0, ...opt })); return list.length * (each + gap) - gap; }
// The name repeated down the card like a wall of posters.
function wall(xs, s, from, to, { line = 0, gap = 14, rows = 4 } = {}) {
  if (TYPE.latin || TYPE.tall) { const m = xs[0][0]; m.save(); m.font = TYPE.font; m.letterSpacing = TYPE.track; const b = m.measureText(s); m.restore(); const h = (W - 32) * (b.actualBoundingBoxAscent + b.actualBoundingBoxDescent) / (b.actualBoundingBoxLeft + b.actualBoundingBoxRight) * Math.min(1.3, TYPE.tall); rows = Math.max(2, Math.min(7, Math.round((to - from + gap) / (h + gap)))); }
  const h = (to - from - gap * (rows - 1)) / rows; for (let i = 0; i < rows; i++) fill(xs, s, [16, from + i * (h + gap), W - 32, h], { max: 2.2, line, base: 0 });
}
const lines = s => s.includes(' ') ? s.split(' ') : [s];
// Reprint the picture in two inks. `keep(x, y)` gives the share of original colour left.
function inks(x, k, dark, light, { gain = 1.15, keep, mid } = {}) {
  const w = W * k, h = H * k, d = x.getImageData(0, 0, w, h), a = d.data, D = rgb(dark), E = rgb(light), M = rgb(mid || dark); let A, B;
  for (let i = 0, p = 0; i < a.length; i += 4, p++) { const l = Math.min(1, Math.max(0, ((a[i] * .3 + a[i + 1] * .59 + a[i + 2] * .11) / 255 - .5) * gain + .5)), q = keep ? keep((p % w) / k, Math.floor(p / w) / k) : 0, t = !mid ? l : l < .5 ? l * 2 : l * 2 - 1; A = mid && l >= .5 ? M : D; B = mid && l < .5 ? M : E; for (let n = 0; n < 3; n++) a[i + n] = (A[n] + (B[n] - A[n]) * t) * (1 - q) + a[i + n] * q; }
  x.putImageData(d, 0, 0);
}
// The picture itself becomes the relief of the metal.
function engrave(o, k, red, blue, depth = 150) { const w = W * k, h = H * k, s = o.bg.getImageData(0, 0, w, h).data, d = o.mask.createImageData(w, h), a = d.data; for (let i = 0; i < a.length; i += 4) { const l = (s[i] * .3 + s[i + 1] * .59 + s[i + 2] * .11) / 255; a[i] = red; a[i + 1] = 128 + (l - .5) * depth; a[i + 2] = blue; a[i + 3] = 255; } o.mask.putImageData(d, 0, 0); }
// Stock around a window. The figure may cross the top edge when `over` is set.
function stock(o, [l, t, w, h], r, style, mask, over) {
  const cut = x => { x.beginPath(); x.rect(0, 0, W, H); x.roundRect(l, t, w, h, r); };
  for (const [x, from, to] of over ? [[o.frame, 0, t + 112], [o.front, t + 100, H]] : [[o.frame, 0, H]]) { x.save(); x.beginPath(); x.rect(0, from, W, to - from); x.clip(); cut(x); x.fillStyle = style; x.fill('evenodd'); x.restore(); }
  cut(o.mask); o.mask.fillStyle = mask; o.mask.fill('evenodd');
}
const meta = (o, c, x, y, w, ink, align = 'left') => text(o, [c.series, `Lv.${c.level}`, code(c), c.first].filter(Boolean).join('   '), x, y, F(500, 20), ink, { fit: w, align });

// A. Lettering. The name grows with the tier until it is the scenery the figure stands in.
const lettering = {
  n(c, im, k, o) {
    const p = 56, big = TYPE.word(c); cover(o.bg, im[c.art], p - 10, p - 10, W - p * 2 + 20, 560, .05); stock(o, [p, p, W - p * 2, 540], 3, PAPER, 'rgb(0,128,0)');
    text(o, big, p - 3, 706, TYPE.font.replace('200px', TYPE.latin ? '84px' : '78px'), TYPE.quiet ? 'rgba(23,22,26,.72)' : INK, { track: TYPE.latin ? 0 : -3, fit: 430 }); text(o, 'N', W - p, 706, F(500, 62), 'rgba(23,22,26,.45)', { align: 'right' });
    if (TYPE.latin) text(o, c.name, p, 758, small(600, 27), INK); meta(o, c, p, 812, W - p * 2, 'rgba(23,22,26,.6)');
  },
  r(c, im, k, o) {
    const s = 158, ink = TYPE.quiet ? '#7d828b' : INK, xs = [[o.front, ink], [o.mask, TYPE.quiet ? 'rgb(30,60,235)' : 'rgb(0,60,0)']]; cover(o.bg, im[c.art], s - 12, -10, W - s + 22, H + 20, .05); o.frame.fillStyle = SILVER; o.frame.fillRect(0, 0, s, H); o.mask.fillStyle = 'rgb(30,128,235)'; o.mask.fillRect(0, 0, s, H);
    shade(o.front, 700, H, .78); o.front.clearRect(0, 700, s, 180);
    if (TYPE.latin) { for (const [x, f] of xs) { x.save(); x.translate(s, 28); x.rotate(Math.PI / 2); fill([[x, f]], TYPE.word(c), [0, 26, 690, s - 52], { max: 1.4, base: .5 }); x.restore(); } } else column(xs, TYPE.word(c), [24, 28, s - 48, 640], { max: 1.35 });
    text(o, 'R', s / 2, 850, F(900, 84), INK, { align: 'center' }); if (TYPE.word(c) !== c.name || TYPE.quiet) text(o, c.name, W - 28, 812, small(800, 34), '#fff', { align: 'right' });
    text(o, `${c.series}   Lv.${c.level}   ${c.first}`, W - 28, 846, F(600, 21), '#fff', { align: 'right' });
  },
  sr(c, im, k, o) {
    const y = 640, col = hsl(c.tint, 48, .95), quiet = TYPE.quiet; cover(o.bg, im[c.art], 0, 0, W, y + 20, .04); foil(o, 190, 60); o.frame.fillStyle = col; o.frame.fillRect(0, y, W, H - y); o.mask.fillStyle = 'rgb(215,128,160)'; o.mask.fillRect(0, y, W, H - y);
    fill([[o.front, quiet ? hsl(c.tint, 38, .95) : '#fff'], [o.mask, 'rgb(60,200,0)']], TYPE.word(c), quiet ? [24, y + 18, W - 48, 150] : TYPE.latin ? [24, y - 64, W - 48, 202] : [24, y - 52, W - 48, 218], { max: TYPE.tall || 1.55 });
    text(o, 'SR', W - 28, 852, F(900, 54), '#fff', { align: 'right', track: -1 }); if (TYPE.latin || quiet) text(o, c.name, 28, quiet ? 812 : 816, small(800, quiet ? 46 : 32), '#fff', { track: -.5, fit: 380 }); meta(o, c, 28, 848, 430, 'rgba(255,255,255,.86)');
  },
  ssr(c, im, k, o) {
    const cut = im[c.cut], big = TYPE.word(c), quiet = TYPE.quiet; cover(o.bg, im[c.art], 0, 0, W, H); foil(o, 225, 100); subject(o, cut, 0, 0);
    if (cut) { o.bg.fillStyle = 'rgba(14,14,20,.42)'; o.bg.fillRect(0, 0, W, H); wall([[o.frame, quiet ? 'rgba(255,255,255,.20)' : '#fff'], [o.mask, 'rgb(255,190,150)']], big, 20, 860, { rows: big.length > 3 ? 5 : 4 }); }
    else if (TYPE.latin) for (const [x, f] of [[o.front, '#fff'], [o.mask, 'rgb(255,200,120)']]) { x.save(); x.translate(W - 20, 26); x.rotate(Math.PI / 2); const rows = lines(big), h = rows.length > 1 ? 112 : 190; rows.forEach((r, i) => fill([[x, f]], r, [0, i * (h + 14), 700, h], { max: 1.5, line: rows.length > 1 ? 4 : 5, base: 0 })); x.restore(); }
    else { const n = big.replace(/\s/g, '').length, w = Math.min(230, 900 / n); column([[o.front, quiet ? 'rgba(255,255,255,.42)' : '#fff'], [o.mask, 'rgb(255,200,120)']], big, [W - w - 22, 26, w, 690], { line: quiet ? 3 : 5 }); }
    shade(o.front, 640, H, .82); text(o, c.name, 28, 818, small(800, 40), '#fff', { track: -.6, fit: 380 }); meta(o, c, 30, 850, 400, 'rgba(255,255,255,.8)'); text(o, 'SSR', W - 26, 850, F(900, 76), '#fff', { align: 'right', track: -3, m: FOIL });
  },
  ur(c, im, k, o) {
    const cut = im[c.cut], big = TYPE.word(c), rows = lines(big), quiet = TYPE.quiet, own = cut || TYPE.latin || quiet; cover(o.bg, im[c.art], 0, 0, W, H); foil(o, 225, 70);
    if (cut) { inks(o.bg, k, '#08080a', '#3a3638'); subject(o, cut, 0, 0); wall([[o.frame, quiet ? 'rgba(217,178,97,.34)' : GOLD], [o.mask, METAL]], big, 20, 860, { rows: 4 }); shade(o.front, 560, H, .96, '10,9,12'); }
    else {
      shade(o.front, 330, 720, .97, '10,9,12'); o.front.fillStyle = 'rgba(10,9,12,.97)'; o.front.fillRect(0, 720, W, 160); const top = own ? 545 : 580, h = (own ? 212 : 244) / rows.length - (rows.length > 1 ? 0 : 8);
      rows.forEach((r, i) => fill([[o.front, quiet ? 'rgba(217,178,97,.34)' : GOLD], [o.mask, METAL]], r, [24, top + i * (h + 6), W - 48, h - 8], { max: TYPE.tall || 1.6 }));
    }
    if (own) text(o, c.name, 28, 812, small(800, 46), GILT, { track: -.8, fit: 380, m: LEAF });
    meta(o, c, 30, 850, 400, 'rgba(243,213,140,.78)'); text(o, 'UR', W - 26, 852, F(900, cut ? 100 : 40), GOLD, { align: 'right', track: -3, m: METAL });
  },
  lr(c, im, k, o) {
    const cut = im[c.cut], quiet = TYPE.quiet; cover(o.bg, im[c.art], 0, 0, W, H); inks(o.bg, k, '#7d5412', '#ffeec0', { gain: 1.35, keep: cut ? null : (x, y) => Math.min(1, Math.max(0, 1.7 - Math.hypot(x - W / 2, y - 380) / 230)) });
    engrave(o, k, 50, 235); subject(o, cut, 0, 0); if (cut) wall([[o.frame, quiet ? 'rgba(122,74,10,.42)' : '#8c1512'], [o.mask, quiet ? 'rgb(40,190,235)' : 'rgb(0,200,0)']], TYPE.word(c), 20, 860, { rows: 3 });
    shade(o.front, 640, H, .72, '44,20,4'); text(o, c.name, W / 2, 808, small(900, 72), '#ffe9b0', { align: 'center', track: 6, fit: 480, m: LEAF }); meta(o, c, 30, 850, 400, 'rgba(255,233,176,.86)'); text(o, 'LR', W - 28, 850, F(900, 46), '#ffe9b0', { align: 'right', m: LEAF });
  },
};

// B. Frame. The window opens tier by tier and the figure finally steps out of it.
function micro(o, s, a, mask, line = 21) { for (const [x, f] of [[o.frame, a], [o.mask, mask]]) { x.save(); x.font = F(800, 15); x.letterSpacing = '2px'; x.fillStyle = f; const t = `${s}  `, w = x.measureText(t).width; for (let y = 16, r = 0; y < H + 20; y += line, r++) for (let q = -(r % 2) * w / 2 - 4; q < W; q += w) x.fillText(t, q, y); x.restore(); } }
function window_(o, [l, t, w, h], r) { o.frame.save(); o.frame.globalCompositeOperation = 'destination-out'; o.frame.beginPath(); o.frame.roundRect(l, t, w, h, r); o.frame.fill(); o.frame.restore(); }
function framed(o, box, r, style, mask, name, ink, inkMask) { o.frame.fillStyle = style; o.frame.fillRect(0, 0, W, H); o.mask.fillStyle = mask; o.mask.fillRect(0, 0, W, H); if (name) micro(o, name, ink, inkMask); window_(o, box, r); o.mask.fillStyle = 'rgb(0,128,0)'; o.mask.beginPath(); o.mask.roundRect(...box, r); o.mask.fill(); }
function hole(o, [l, t, w, h], r, strong, soft) { o.mask.save(); o.mask.beginPath(); o.mask.roundRect(l, t, w, h, r); o.mask.clip(); foil(o, strong, soft); o.mask.restore(); }
function stepOut(o, im, top) { if (!im) return; subject(o, im, 0, 0); const x = o.subject; x.save(); x.globalCompositeOperation = 'destination-out'; x.fillStyle = '#000'; x.fillRect(0, top, W, H - top); x.restore(); }
const frame = {
  n(c, im, k, o) {
    const b = [40, 40, W - 80, 440], col = hsl(c.tint, 88, .6), ink = hsl(c.tint, 24, .8); cover(o.bg, im[c.art], 30, 30, W - 60, 460, .06); framed(o, b, 4, col, 'rgb(0,128,0)');
    text(o, c.name, 38, 580, F(800, 70), ink, { track: -2, fit: 420 }); text(o, 'N', W - 40, 580, F(800, 70), ink, { align: 'right' });
    [['시리즈', c.series], ['레벨', String(c.level)], ['번호', code(c)], ['첫 만남', c.first]].forEach(([a, b], i) => { const y = 668 + i * 46; text(o, a, 40, y, F(500, 22), hsl(c.tint, 38, .5)); text(o, b, 170, y, F(600, 22), ink, { fit: 420 }); });
  },
  r(c, im, k, o) {
    const b = [36, 118, W - 72, 604]; cover(o.bg, im[c.art], 26, 108, W - 52, 624, .05); framed(o, b, 4, SILVER, 'rgb(30,128,235)', c.name, 'rgba(23,22,26,.10)', 'rgb(30,165,235)');
    for (const [y, h] of [[0, 118], [722, 158]]) { o.frame.fillStyle = SILVER; o.frame.fillRect(36, y + 14, W - 72, h - 28); o.mask.fillStyle = 'rgb(30,128,235)'; o.mask.fillRect(36, y + 14, W - 72, h - 28); }
    text(o, c.name, 38, 90, F(800, 58), INK, { track: -1.5, fit: 420, m: 'rgb(0,90,0)' }); text(o, 'R', W - 38, 90, F(900, 66), INK, { align: 'right', m: 'rgb(0,90,0)' }); text(o, c.series, 38, 786, F(700, 32), INK, { m: 'rgb(0,90,0)' }); meta(o, { ...c, series: '' }, 38, 828, 500, 'rgba(23,22,26,.72)');
  },
  sr(c, im, k, o) {
    const b = [34, 34, W - 68, 690], col = hsl(c.tint, 46, .95); cover(o.bg, im[c.art], 24, 24, W - 48, 710, .05); framed(o, b, 4, col, 'rgb(170,128,150)', c.name, 'rgba(255,255,255,.26)', 'rgb(255,170,120)'); hole(o, b, 4, 195, 60);
    o.frame.fillStyle = col; o.frame.fillRect(34, 742, W - 68, 108); o.mask.fillStyle = 'rgb(170,128,150)'; o.mask.fillRect(34, 742, W - 68, 108);
    text(o, c.name, 36, 806, F(900, 68), '#fff', { track: -2, fit: 400, m: 'rgb(80,185,0)' }); meta(o, c, 38, 842, 400, 'rgba(255,255,255,.86)'); text(o, 'SR', W - 36, 836, F(900, 96), '#fff', { align: 'right', track: -4, m: 'rgb(80,185,0)' });
  },
  ssr(c, im, k, o) {
    cover(o.bg, im[c.art], 0, 0, W, H); foil(o, 150, 60); subject(o, im[c.cut], 0, 0); const t = document.createElement('canvas'); t.width = W * k; t.height = H * k; const x = t.getContext('2d'); x.scale(k, k);
    micro({ frame: x, mask: o.mask }, c.name, 'rgba(255,255,255,.17)', 'rgb(255,165,110)', 25); x.globalCompositeOperation = 'destination-out'; const g = x.createRadialGradient(W / 2, 330, 120, W / 2, 380, 440); g.addColorStop(0, '#000'); g.addColorStop(1, 'rgba(0,0,0,0)'); x.fillStyle = g; x.fillRect(0, 0, W, H); o.frame.drawImage(t, 0, 0, W, H);
    shade(o.front, 560, H, .85); text(o, c.name, 34, 800, F(900, 92), '#fff', { track: -3, fit: 380, m: FOIL }); meta(o, c, 38, 844, 390, 'rgba(255,255,255,.82)'); text(o, 'SSR', W - 32, 844, F(900, 116), '#fff', { align: 'right', track: -6, fit: 180, m: FOIL });
  },
  ur(c, im, k, o) {
    const b = [44, 92, W - 88, 586], cut = im[c.cut]; cover(o.bg, im[c.art], 0, 0, W, H); framed(o, b, 0, DARK, 'rgb(0,128,0)', c.name, 'rgba(217,178,97,.20)', 'rgb(40,165,130)'); hole(o, b, 0, 225, 70); stepOut(o, cut, b[1] + b[3]);
    o.frame.strokeStyle = GOLD; o.frame.lineWidth = 5; o.frame.strokeRect(b[0], b[1], b[2], b[3]); o.mask.strokeStyle = METAL; o.mask.lineWidth = 5; o.mask.strokeRect(b[0], b[1], b[2], b[3]);
    o.front.fillStyle = DARK; o.front.fillRect(0, 694, W, 186); o.mask.fillStyle = 'rgb(0,128,0)'; o.mask.fillRect(0, 694, W, 186);
    fill([[o.front, GOLD], [o.mask, METAL]], c.name, [42, 704, 392, 108], { max: 1.4, base: .5 }); fill([[o.front, GOLD], [o.mask, METAL]], 'UR', [478, 712, 108, 92], { max: 1.3, align: 1, base: .5, line: 4 }); meta(o, c, 44, 852, W - 88, 'rgba(243,213,140,.72)');
  },
  lr(c, im, k, o) {
    const b = [84, 104, W - 168, 540], cut = im[c.cut]; cover(o.bg, im[c.art], 0, 0, W, H); framed(o, b, 230, '#e0b862', 'rgb(40,128,255)', c.name, 'rgba(90,52,4,.24)', 'rgb(40,215,255)'); hole(o, b, 230, 235, 100); stepOut(o, cut, 700);
    const g = o.front.createLinearGradient(0, 560, 0, 700); g.addColorStop(0, 'rgba(120,16,14,0)'); g.addColorStop(1, '#78100e'); o.front.fillStyle = g; o.front.fillRect(0, 560, W, 140); o.front.fillStyle = '#78100e'; o.front.fillRect(0, 700, W, 180); o.mask.fillStyle = 'rgb(20,128,0)'; o.mask.fillRect(0, 690, W, 190);
    fill([[o.front, GILT], [o.mask, METAL]], c.name, [60, 672, W - 120, 136], { max: 1.2, align: .5, base: .5 }); meta(o, c, 34, 852, 440, 'rgba(255,233,176,.82)'); text(o, 'LR', W - 34, 854, F(900, 44), GILT, { align: 'right', m: LEAF });
  },
};

// C. Ink. Each tier earns another printing process: one ink, two inks, full colour, foil, gold on black, engraved gold.
const ink = {
  n(c, im, k, o) {
    const p = 36, d = hsl(c.tint, 26, .9); cover(o.bg, im[c.art], p - 10, p - 10, W - p * 2 + 20, 690, .05); inks(o.bg, k, d, PAPER); stock(o, [p, p, W - p * 2, 670], 2, PAPER, 'rgb(0,128,0)');
    text(o, c.name, p - 2, 788, F(800, 66), d, { track: -2, fit: 430 }); text(o, 'N', W - p, 788, F(800, 66), d, { align: 'right' }); meta(o, c, p, 836, W - p * 2, d);
  },
  r(c, im, k, o) {
    const p = 26, d = hsl(c.tint, 20, .95), warm = hsl(c.tint, 58, .95); cover(o.bg, im[c.art], 0, 0, W, 750, .05); inks(o.bg, k, d, '#e9ecf1', { gain: 1.25, mid: warm });
    o.mask.fillStyle = 'rgb(20,128,110)'; o.mask.fillRect(0, 0, W, 730);
    o.frame.fillStyle = SILVER; o.frame.fillRect(0, 730, W, 150); o.mask.fillStyle = 'rgb(30,128,235)'; o.mask.fillRect(0, 730, W, 150); text(o, c.name, p, 810, F(900, 72), d, { track: -2, fit: 440 }); text(o, 'R', W - p, 810, F(900, 72), warm, { align: 'right' }); meta(o, c, p + 2, 852, W - p * 2, d);
  },
  sr(c, im, k, o) {
    const l = 30, t = 30, w = W - 82, h = 700, a = hsl(c.tint, 50, 1); cover(o.bg, im[c.art], l - 10, t - 10, w + 20, h + 20, .05); foil(o, 190, 60); stock(o, [l, t, w, h], 2, PAPER, 'rgb(0,128,0)');
    for (const [x, f] of [[o.frame, a], [o.mask, 'rgb(230,150,190)']]) { x.fillStyle = f; x.fillRect(l + w, t + 22, 22, h); x.fillRect(l + 22, t + h, w, 22); }
    for (const [dx, dy, f, m] of [[5, 5, a, 'rgb(230,150,190)'], [0, 0, INK, 'rgb(0,128,0)']]) { fill([[o.front, f], [o.mask, m]], c.name, [30 + dx, 770 + dy, 390, 66], { max: 1.1 }); fill([[o.front, f], [o.mask, m]], 'SR', [W - 160 + dx, 770 + dy, 126, 66], { max: 1.1, align: 1 }); }
    meta(o, c, 32, 862, W - 64, 'rgba(23,22,26,.62)');
  },
  ssr(c, im, k, o) {
    cover(o.bg, im[c.art], 0, 0, W, H); foil(o, 255, 120); subject(o, im[c.cut], 0, 0); const a = hsl(c.tint, 52, 1), y = 700;
    for (const [d, f, m] of [[8, a, 'rgb(255,150,190)'], [0, '#fff', 'rgb(255,190,60)']]) fill([[o.front, f], [o.mask, m]], c.name, [30 + d, y - 40 + d, W - 68, 140], { max: 1.25 });
    const f = o.front; f.save(); f.globalCompositeOperation = 'destination-over'; shade(f, 480, H, .86); f.restore(); text(o, 'SSR', W - 30, 856, F(900, 52), '#fff', { align: 'right', track: -1, m: FOIL }); meta(o, c, 32, 852, 400, 'rgba(255,255,255,.84)');
  },
  ur(c, im, k, o) {
    const cut = im[c.cut]; cover(o.bg, im[c.art], 0, 0, W, H); inks(o.bg, k, '#07070a', cut ? '#8c6c2f' : '#dcb35c', { gain: 1.25, keep: cut ? null : (x, y) => Math.min(1, Math.max(0, 1.9 - Math.hypot((x - W / 2) / 1.0, (y - 300) / 1.25) / 175)) }); engrave(o, k, 40, 165, 90); if (!cut) { o.mask.save(); o.mask.globalAlpha = .9; const g = o.mask.createRadialGradient(W / 2, 300, 120, W / 2, 300, 340); g.addColorStop(0, 'rgb(80,128,0)'); g.addColorStop(1, 'rgba(80,128,0,0)'); o.mask.fillStyle = g; o.mask.fillRect(0, 0, W, H); o.mask.restore(); }
    subject(o, cut, 0, 0); shade(o.front, 520, 800, .98, '7,7,10'); o.front.fillStyle = 'rgba(7,7,10,.98)'; o.front.fillRect(0, 800, W, 80); o.mask.fillStyle = 'rgb(0,128,0)'; o.mask.fillRect(0, 700, W, 180);
    fill([[o.front, GOLD], [o.mask, METAL]], c.name, [30, 670, W - 60, 130], { max: 1.4 }); text(o, 'UR', W - 30, 854, F(900, 54), GOLD, { align: 'right', track: -1, m: METAL }); meta(o, c, 32, 852, 440, 'rgba(243,213,140,.75)');
  },
  lr(c, im, k, o) {
    const cut = im[c.cut]; cover(o.bg, im[c.art], 0, 0, W, H); inks(o.bg, k, '#6d4508', '#fff0c4', { gain: 1.4, keep: cut ? null : (x, y) => Math.min(1, Math.max(0, 1.7 - Math.hypot(x - W / 2, y - 380) / 230)) }); engrave(o, k, 60, 245, 210); subject(o, cut, 0, 0);
    const p = 30; for (const x of [o.frame, o.mask]) { x.strokeStyle = x === o.mask ? 'rgb(120,230,255)' : '#fff3cf'; x.lineWidth = 4; x.strokeRect(p, p, W - p * 2, H - p * 2); }
    shade(o.front, 540, 800, .86, '58,28,2'); o.front.fillStyle = 'rgba(58,28,2,.86)'; o.front.fillRect(0, 800, W, 80); fill([[o.front, '#fff4d6'], [o.mask, 'rgb(150,210,90)']], c.name, [70, 672, W - 140, 130], { max: 1.2, align: .5, base: .5 }); meta(o, c, 50, 834, 420, 'rgba(255,244,214,.9)'); text(o, 'LR', W - 48, 836, F(900, 46), '#fff4d6', { align: 'right', m: LEAF });
  },
};
const named = pick => { const by = Object.fromEntries(Object.entries({ latin: TYPES.latin, ...KOREAN }).map(([k, t]) => [k, set(lettering, t)])); return (c, im, k) => by[c.en ? 'latin' : pick(c)](c, im, k); };
const set = (by, type = HANGUL) => (c, im, k) => { TYPE = type.latin && !c.en ? TYPES.serif : type; const o = layers(k); by[c.tier](c, im, k, o); return done(o); };
return { type: set(lettering), serif: set(lettering, TYPES.serif), latin: set(lettering, TYPES.latin),
  mixed: named(c => BY_TIER[c.tier]), partial: named(() => 'partial'), gasoek: named(() => 'gasoek'), goje: named(() => 'goje'),
  hangul: (family, weight = 400, tall = 1.3, track = 0) => set(lettering, { font: `${weight} 200px "${family}"`, track: `${track}px`, word: c => c.name, tall }),
  quiet: set(lettering, TYPES.quiet), frame: set(frame), ink: set(ink) };
})();
