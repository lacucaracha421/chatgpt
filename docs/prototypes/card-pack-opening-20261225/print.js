// Printed matter of the "별의 서고" set: pack, display box and play mat.
// On the pack, alpha 0 means bare holographic film and alpha 1 means ink.
'use strict';

const INK = { red: '#E8361E', deep: '#A81A0C', black: '#14110F', pearl: '#F4F1EA', gold: '#E9C46A' };
const MARK = new Path2D('M3 7h5v23H3zM13 2h5v32h-5zM23 6h5v23h-5z');

function board(w, h, draw) {
  const c = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const x = c.getContext('2d'); x.lineJoin = 'round'; draw(x, w, h); return c;
}
function mark(x, cx, cy, h, fill) { x.save(); x.translate(cx - h * .43, cy - h / 2); x.scale(h / 36, h / 36); x.fillStyle = fill; x.fill(MARK); x.restore(); }
function fitted(x, text, width, size, font) { x.font = `${size}px ${font}`; const w = x.measureText(text).width; const s = Math.min(size, size * width / w); x.font = `${s}px ${font}`; return s; }

// Heavy slanted wordmark: extrusion, ink outline, pearl rim and a split-tone face.
function wordmark(x, text, cx, base, width, size, { font = 'Anton', top = '#FF6A45', bottom = INK.red, slant = -.13, depth = 14, rim = true } = {}) {
  x.save(); x.translate(cx, base); x.transform(1, 0, slant, 1, 0, 0); x.textAlign = 'center'; x.textBaseline = 'alphabetic'; x.letterSpacing = `${size * .035}px`;
  const s = fitted(x, text, width, size, font);
  x.lineWidth = s * .20; x.strokeStyle = INK.black; for (let i = depth; i >= 0; i--) x.strokeText(text, i * .55, i);
  if (rim) { x.lineWidth = s * .085; x.strokeStyle = INK.pearl; x.strokeText(text, 0, 0); }
  const g = x.createLinearGradient(0, -s * .86, 0, 0); g.addColorStop(0, top); g.addColorStop(.47, bottom); g.addColorStop(.48, rim ? INK.deep : bottom); g.addColorStop(1, bottom);
  x.fillStyle = g; x.fillText(text, 0, 0); x.restore(); return s;
}

function burst(x, cx, cy, r0, r1, n, fill) {
  x.fillStyle = fill; x.beginPath();
  for (let i = 0; i < n; i++) { const a = i / n * Math.PI * 2, w = Math.PI / n * (.34 + .22 * Math.sin(i * 7.3)); x.moveTo(cx + Math.cos(a) * r0, cy + Math.sin(a) * r0); x.lineTo(cx + Math.cos(a - w) * r1, cy + Math.sin(a - w) * r1); x.lineTo(cx + Math.cos(a + w) * r1, cy + Math.sin(a + w) * r1); x.closePath(); }
  x.fill();
}

// `images.at` can move a cover picture: [left, top, width] in atlas pixels.
const put = (x, images, k, left, top, w) => { const im = images[k]; if (!im) return; [left, top, w] = images.at?.[k] || [left, top, w]; x.drawImage(im, left, top, w, w * im.naturalHeight / im.naturalWidth); };
function packPrint(images) {
  return board(1440, 1301, (x, W, H) => {
    const w = W / 2;
    // Front -------------------------------------------------------------
    x.save(); x.beginPath(); x.rect(0, 0, w, H); x.clip();
    burst(x, w * .5, H * .40, 60, 1100, 30, 'rgba(20,17,15,.10)');
    // A tilted window into the set's world, over bare film.
    x.save(); x.beginPath(); x.moveTo(0, H * .165); x.lineTo(w, H * .075); x.lineTo(w, H * .735); x.lineTo(0, H * .80); x.closePath();
    x.fillStyle = INK.black; x.fill(); x.clip();
    put(x, images, 'scene', -40, H * .02, w + 80);
    let g = x.createRadialGradient(w * .5, H * .37, 20, w * .5, H * .37, w * .95); g.addColorStop(0, 'rgba(255,214,150,.30)'); g.addColorStop(.35, 'rgba(232,54,30,.42)'); g.addColorStop(1, 'rgba(120,14,6,.88)');
    x.globalCompositeOperation = 'hard-light'; x.fillStyle = g; x.fillRect(0, 0, w, H); x.globalCompositeOperation = 'source-over';
    x.restore();
    // The dragon behind, the queen in front; both leave the window.
    x.save(); x.beginPath(); x.rect(0, 0, w, H * .80); x.clip(); x.shadowColor = 'rgba(20,10,8,.55)'; x.shadowBlur = 26;
    put(x, images, 'back', -w * .24, -H * .150, w * 1.30);
    x.shadowBlur = 34; put(x, images, 'hero', w * .065, H * .165, w * 1.05); x.restore();
    // Name block.
    x.beginPath(); x.moveTo(0, H * .700); x.lineTo(w, H * .640); x.lineTo(w, H * .875); x.lineTo(0, H * .905); x.closePath(); x.fillStyle = INK.black; x.fill();
    x.beginPath(); x.moveTo(0, H * .862); x.lineTo(w, H * .827); x.lineTo(w, H * .895); x.lineTo(0, H * .915); x.closePath(); x.fillStyle = INK.red; x.fill();
    x.save(); x.translate(w * .5, H * .792); x.rotate(-.052); wordmark(x, 'LAKOMICS', 0, 0, w * .84, 236);
    x.restore();
    x.save(); x.translate(w * .5, H * .877); x.rotate(-.040); x.textAlign = 'center'; x.fillStyle = INK.pearl; x.font = '900 58px Pretendard'; x.letterSpacing = '14px'; x.fillText('별의 서고', 7, 12); x.restore();
    x.fillStyle = INK.black; x.textAlign = 'left'; x.font = '800 25px Pretendard'; x.fillText('부스터 팩  LK01', 36, H * .934);
    x.textAlign = 'right'; x.fillText('카드 5장', w - 36, H * .934);
    // Top line, printed straight on the film.
    x.fillStyle = INK.black; x.beginPath(); x.moveTo(0, H * .0935); x.lineTo(w * .47, H * .0935); x.lineTo(w * .43, H * .146); x.lineTo(0, H * .146); x.fill();
    mark(x, 60, H * .1195, 48, INK.red); x.textAlign = 'left'; x.fillStyle = INK.pearl; x.font = '900 34px Pretendard'; x.fillText('라코믹스', 98, H * .1185); x.font = '800 23px Pretendard'; x.fillText('카드 컬렉션', 99, H * .1385);
    x.restore();
    // Back --------------------------------------------------------------
    x.save(); x.translate(w, 0); x.beginPath(); x.rect(0, 0, w, H); x.clip();
    x.fillStyle = INK.red; x.fillRect(0, H * .098, w, H * .84);
    burst(x, w / 2, H * .39, 120, 1000, 36, 'rgba(120,14,6,.42)');
    x.globalCompositeOperation = 'destination-out'; x.beginPath(); x.arc(w / 2, H * .39, 214, 0, 7); x.lineWidth = 16; x.stroke(); burst(x, w / 2, H * .39, 226, 262, 60, '#000'); x.globalCompositeOperation = 'source-over';
    x.beginPath(); x.arc(w / 2, H * .39, 196, 0, 7); x.fillStyle = INK.black; x.fill(); mark(x, w / 2, H * .39, 210, INK.pearl);
    wordmark(x, 'LAKOMICS', w / 2, H * .205, w * .74, 140, { depth: 8 });
    x.textAlign = 'center'; x.fillStyle = INK.pearl; x.font = '900 46px Pretendard'; x.letterSpacing = '10px'; x.fillText('별의 서고', w / 2 + 5, H * .632); x.letterSpacing = '0px';
    x.font = '700 24px Pretendard'; x.fillText('내 서재의 그림으로 만든 카드 5장', w / 2, H * .666);
    const tiers = ['N', 'R', 'SR', 'SSR', 'UR', 'LR']; x.font = '400 40px Anton';
    tiers.forEach((t, i) => { const cx = w * (.13 + i * .148); x.beginPath(); x.moveTo(cx - 40, H * .765); x.lineTo(cx - 30, H * .715); x.lineTo(cx + 46, H * .715); x.lineTo(cx + 36, H * .765); x.closePath(); x.fillStyle = i < 3 ? INK.black : INK.pearl; x.fill(); x.fillStyle = i < 3 ? INK.pearl : INK.red; x.fillText(t, cx + 3, H * .753); });
    x.fillStyle = INK.black; x.fillRect(0, H * .835, w, H * .075); x.fillStyle = INK.pearl; x.font = '700 21px Pretendard'; x.fillText('개인 수집용 · 판매용 아님 · LK01', w / 2, H * .879);
    // Fin seal down the middle.
    let f = x.createLinearGradient(w / 2 - 34, 0, w / 2 + 34, 0); f.addColorStop(0, 'rgba(0,0,0,.42)'); f.addColorStop(.12, 'rgba(255,255,255,.20)'); f.addColorStop(.85, 'rgba(255,255,255,.05)'); f.addColorStop(1, 'rgba(0,0,0,.34)');
    x.fillStyle = f; x.fillRect(w / 2 - 34, H * .060, 68, H * .05); x.fillRect(w / 2 - 34, H * .890, 68, H * .05);
    x.restore();
  });
}

// Atlas: header 0-560, front lip 560-800, side 800-1024.
function boxPrint(images) {
  return board(1024, 1024, (x, W) => {
    x.save(); x.beginPath(); x.moveTo(26, 0); x.lineTo(W - 26, 0); x.quadraticCurveTo(W, 0, W, 26); x.lineTo(W, 560); x.lineTo(0, 560); x.lineTo(0, 26); x.quadraticCurveTo(0, 0, 26, 0); x.clip();
    x.fillStyle = INK.red; x.fillRect(0, 0, W, 560); burst(x, W * .5, 300, 60, 900, 44, 'rgba(120,14,6,.50)');
    x.save(); x.shadowColor = 'rgba(30,6,2,.6)'; x.shadowBlur = 22; put(x, images, 'left', -40, -112, 500);
    put(x, images, 'right', W - 420, -20, 520); x.restore();
    x.save(); x.translate(W / 2, 168); x.rotate(-.05); wordmark(x, 'LAKOMICS', 0, 0, W * .52, 172, { top: '#FFFFFF', bottom: '#F1E9DC', depth: 12, rim: false }); x.restore();
    x.restore();
    x.fillStyle = INK.black; x.fillRect(0, 560, W, 240); x.fillStyle = INK.red; x.beginPath(); x.moveTo(0, 740); x.lineTo(W, 716); x.lineTo(W, 800); x.lineTo(0, 800); x.closePath(); x.fill();
    x.fillStyle = INK.pearl; x.textAlign = 'center'; x.font = '900 92px Pretendard'; x.letterSpacing = '26px'; x.fillText('별의 서고', W / 2 + 13, 676); x.letterSpacing = '0px';
    x.font = '800 32px Pretendard'; x.fillText('부스터 팩  LK01', W / 2, 772); mark(x, 86, 640, 92, INK.red); mark(x, W - 86, 640, 92, INK.red);
    x.fillStyle = INK.deep; x.fillRect(0, 800, W, 224); x.fillStyle = INK.red; x.fillRect(0, 800, W, 160); 
  });
}

// One page of the card album: six clear pockets on dark board.
function albumPrint() {
  return board(1110, 1050, (x, W, H) => {
    x.beginPath(); x.roundRect(0, 0, W, H, 26); x.fillStyle = '#242326'; x.fill(); x.save(); x.clip();
    x.fillStyle = '#1b1a1c'; x.fillRect(0, 0, W, 70); mark(x, 48, 36, 34, '#c9c5bc'); x.fillStyle = '#e9e5dc'; x.font = '700 26px Pretendard'; x.textAlign = 'left'; x.fillText('별의 서고', 82, 45); x.textAlign = 'right'; x.fillStyle = '#a5a29b'; x.font = '600 22px Pretendard'; x.fillText('LK01', W - 36, 44);
    for (let i = 0; i < 6; i++) { const cx = W / 2 + (i % 3 - 1) * 350, cy = 70 + (H - 70) * (i < 3 ? .255 : .745); x.beginPath(); x.roundRect(cx - 163, cy - 226, 326, 452, 10); x.fillStyle = '#151416'; x.fill(); x.strokeStyle = 'rgba(255,255,255,.13)'; x.lineWidth = 2; x.stroke(); mark(x, cx, cy, 74, '#232226'); }
    x.restore();
  });
}

function matPrint() {
  return board(1650, 1110, (x, W, H) => {
    x.strokeStyle = '#fff'; x.fillStyle = '#fff'; x.lineWidth = 2.2; x.globalAlpha = .55;
    x.strokeRect(46, 46, W - 92, H - 92); x.lineWidth = 1.2; x.strokeRect(60, 60, W - 120, H - 120);
    x.globalAlpha = .38; for (let i = 0; i < 5; i++) { x.beginPath(); x.arc(W / 2, H / 2, 200 + i * 62, 0, 7); x.stroke(); }
    for (let i = 0; i < 120; i++) { const a = i / 120 * Math.PI * 2, r = i % 10 ? 452 : 466; x.beginPath(); x.moveTo(W / 2 + Math.cos(a) * 440, H / 2 + Math.sin(a) * 440); x.lineTo(W / 2 + Math.cos(a) * r, H / 2 + Math.sin(a) * r); x.stroke(); }
    x.globalAlpha = .30; mark(x, W / 2, H / 2, 220, '#fff'); x.globalAlpha = .5; x.textAlign = 'center'; x.font = '400 34px Anton'; x.letterSpacing = '12px'; x.fillText('LAKOMICS', W / 2, H - 82);
  });
}
