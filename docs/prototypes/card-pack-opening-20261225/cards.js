(() => {
  "use strict";

  const W = 630;
  const H = 880;

  const BRAND = {
    vermilion: "#E8361E",
    vermilionDark: "#AD1F0D",
    vermilionLight: "#FF5E47",
    ink: "#14110F",
    inkSoft: "#26211E",
    pearl: "#F1EEE8",
    pearlWarm: "#E5DFD3",
    pearlBright: "#FAF8F3",
    word: "LAKOMICS"
  };

  // --- Deterministic PRNG ---
  function mulberry32(seed) {
    let a = seed >>> 0;
    return function () {
      a |= 0;
      a = (a + 0x6D2B79F5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  // --- Color Utilities (derives full harmonious shade ramp from ANY hex tint) ---
  function clamp(v, lo, hi) {
    return v < lo ? lo : v > hi ? hi : v;
  }

  function parseHex(hex) {
    if (typeof hex !== "string") return { r: 232, g: 54, b: 30 };
    let h = hex.trim().replace(/^#/, "");
    if (h.length === 3) h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2];
    if (!/^[0-9a-fA-F]{6}$/.test(h)) return { r: 232, g: 54, b: 30 };
    return {
      r: parseInt(h.slice(0, 2), 16),
      g: parseInt(h.slice(2, 4), 16),
      b: parseInt(h.slice(4, 6), 16)
    };
  }

  function rgbToHsl(r, g, b) {
    r /= 255; g /= 255; b /= 255;
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    let h = 0, s = 0;
    const l = (max + min) / 2;
    if (max !== min) {
      const d = max - min;
      s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
      switch (max) {
        case r: h = (g - b) / d + (g < b ? 6 : 0); break;
        case g: h = (b - r) / d + 2; break;
        case b: h = (r - g) / d + 4; break;
      }
      h *= 60;
    }
    return { h, s, l };
  }

  function hslToRgb(h, s, l) {
    h = ((h % 360) + 360) % 360;
    s = clamp(s, 0, 1);
    l = clamp(l, 0, 1);
    const c = (1 - Math.abs(2 * l - 1)) * s;
    const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
    const m = l - c / 2;
    let r = 0, g = 0, b = 0;
    if (h < 60) { r = c; g = x; }
    else if (h < 120) { r = x; g = c; }
    else if (h < 180) { g = c; b = x; }
    else if (h < 240) { g = x; b = c; }
    else if (h < 300) { r = x; b = c; }
    else { r = c; b = x; }
    return {
      r: Math.round((r + m) * 255),
      g: Math.round((g + m) * 255),
      b: Math.round((b + m) * 255)
    };
  }

  function rgbCss(c, a) {
    if (a === undefined) return `rgb(${c.r},${c.g},${c.b})`;
    return `rgba(${c.r},${c.g},${c.b},${a})`;
  }

  function hslCss(h, s, l, a) {
    return rgbCss(hslToRgb(h, s, l), a);
  }

  function derivePalette(tintHex) {
    const rgb = parseHex(tintHex);
    const { h, s, l } = rgbToHsl(rgb.r, rgb.g, rgb.b);
    const sat = s < 0.08 ? s : clamp(s, 0.42, 0.88);
    const vividSat = s < 0.08 ? s : clamp(s * 1.12, 0.56, 0.94);

    return {
      h, s, l, rgb,
      raw: rgbCss(rgb),
      frameSolid: hslCss(h, clamp(sat, 0.36, 0.78), clamp(l, 0.39, 0.55)),
      frameSolidLight: hslCss(h, clamp(sat, 0.34, 0.72), clamp(l + 0.11, 0.51, 0.69)),
      frameSolidDark: hslCss(h, clamp(sat * 0.96, 0.30, 0.78), clamp(l - 0.14, 0.22, 0.37)),
      deep: hslCss(h, clamp(sat * 0.9, 0.25, 0.78), 0.23),
      darker: hslCss(h, clamp(sat * 0.8, 0.20, 0.72), 0.13),
      inkTint: hslCss(h, clamp(sat * 0.6, 0.12, 0.55), 0.09),
      vivid: hslCss(h, vividSat, clamp(l, 0.45, 0.57)),
      bright: hslCss(h, clamp(vividSat * 0.9, 0.35, 0.90), 0.75),
      pale: hslCss(h, clamp(sat * 0.65, 0.20, 0.75), 0.92),
      foilHi: hslCss(h - 10, clamp(vividSat * 0.88, 0.30, 0.90), 0.83),
      foilMid: hslCss(h, clamp(vividSat, 0.38, 0.90), 0.50),
      foilLo: hslCss(h + 14, clamp(vividSat * 0.95, 0.32, 0.86), 0.25),
      foilAccent: hslCss(h - 22, clamp(vividSat, 0.40, 0.92), 0.65),
      alpha: (a, ll, ss) => hslCss(h, ss !== undefined ? ss : vividSat, ll !== undefined ? ll : clamp(l, 0.45, 0.58), a)
    };
  }

  // --- Canvas & RGB Mask Builder ---
  function makeCanvas(scale) {
    const s = scale || 1.5;
    const c = document.createElement("canvas");
    c.width = Math.round(W * s);
    c.height = Math.round(H * s);
    const ctx = c.getContext("2d");
    ctx.scale(s, s);
    return { canvas: c, ctx, scale: s };
  }

  class MaskBuilder {
    constructor(scale) {
      this.scale = scale || 1.5;
      this.pw = Math.round(W * this.scale);
      this.ph = Math.round(H * this.scale);
      this.r = this._chan("#000000");
      this.g = this._chan("#808080");
      this.b = this._chan("#000000");
    }
    _chan(fill) {
      const c = document.createElement("canvas");
      c.width = this.pw;
      c.height = this.ph;
      const ctx = c.getContext("2d");
      ctx.fillStyle = fill;
      ctx.fillRect(0, 0, this.pw, this.ph);
      ctx.scale(this.scale, this.scale);
      return { canvas: c, ctx };
    }
    finish() {
      const out = document.createElement("canvas");
      out.width = this.pw;
      out.height = this.ph;
      const octx = out.getContext("2d");
      const rD = this.r.ctx.getImageData(0, 0, this.pw, this.ph).data;
      const gD = this.g.ctx.getImageData(0, 0, this.pw, this.ph).data;
      const bD = this.b.ctx.getImageData(0, 0, this.pw, this.ph).data;
      const img = octx.createImageData(this.pw, this.ph);
      const d = img.data;
      for (let i = 0, n = d.length; i < n; i += 4) {
        d[i] = rD[i];
        d[i + 1] = gD[i + 1];
        d[i + 2] = bD[i + 2];
        d[i + 3] = 255;
      }
      octx.putImageData(img, 0, 0);
      return out;
    }
  }

  function gray(v, a) {
    const n = clamp(Math.round(v), 0, 255);
    return a === undefined ? `rgb(${n},${n},${n})` : `rgba(${n},${n},${n},${a})`;
  }

  // --- Geometry & Path Helpers ---
  // *Subpath variants never call beginPath() so they compose safely with clip("evenodd").
  function chamferSubpath(ctx, x, y, w, h, tl, tr, br, bl) {
    const a = tl || 0;
    const b = tr !== undefined ? tr : a;
    const c = br !== undefined ? br : a;
    const d = bl !== undefined ? bl : b;
    ctx.moveTo(x + a, y);
    ctx.lineTo(x + w - b, y);
    if (b) ctx.lineTo(x + w, y + b);
    ctx.lineTo(x + w, y + h - c);
    if (c) ctx.lineTo(x + w - c, y + h);
    ctx.lineTo(x + d, y + h);
    if (d) ctx.lineTo(x, y + h - d);
    ctx.lineTo(x, y + a);
    ctx.closePath();
  }

  function chamferRect(ctx, x, y, w, h, tl, tr, br, bl) {
    ctx.beginPath();
    chamferSubpath(ctx, x, y, w, h, tl, tr, br, bl);
  }

  function slantedChamfer(ctx, x, y, w, h, slant, tl, tr, br, bl) {
    const a = tl || 0;
    const b = tr !== undefined ? tr : a;
    const c = br !== undefined ? br : a;
    const d = bl !== undefined ? bl : b;
    const xTL = x + slant, xTR = x + w + slant;
    const xBL = x, xBR = x + w;
    const k = slant / h;
    ctx.beginPath();
    ctx.moveTo(xTL + a, y);
    ctx.lineTo(xTR - b, y);
    if (b) ctx.lineTo(xTR - b * k, y + b);
    ctx.lineTo(xBR + c * k, y + h - c);
    if (c) ctx.lineTo(xBR - c, y + h);
    ctx.lineTo(xBL + d, y + h);
    if (d) ctx.lineTo(xBL + d * k, y + h - d);
    ctx.lineTo(xTL - a * k, y + a);
    ctx.closePath();
  }

  function polyPath(ctx, pts) {
    ctx.beginPath();
    for (let i = 0; i < pts.length; i++) {
      if (i === 0) ctx.moveTo(pts[i][0], pts[i][1]);
      else ctx.lineTo(pts[i][0], pts[i][1]);
    }
    ctx.closePath();
  }

  function regularPoly(ctx, cx, cy, rx, ry, sides, startAng) {
    ctx.beginPath();
    for (let i = 0; i < sides; i++) {
      const a = startAng + (i / sides) * Math.PI * 2;
      const px = cx + Math.cos(a) * rx;
      const py = cy + Math.sin(a) * ry;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
  }

  // Brand mark: three book spines, viewBox 0 0 32 36, 180-deg symmetric around (15.5, 18)
  function brandMarkPath(ctx, cx, cy, hSize) {
    const k = hSize / 36;
    const ox = cx - 15.5 * k;
    const oy = cy - 18 * k;
    ctx.beginPath();
    ctx.rect(ox + 3 * k, oy + 7 * k, 5 * k, 23 * k);
    ctx.rect(ox + 13 * k, oy + 2 * k, 5 * k, 32 * k);
    ctx.rect(ox + 23 * k, oy + 6 * k, 5 * k, 23 * k);
  }

  function drawBrandMark(ctx, cx, cy, hSize, fill, stroke, strokeW) {
    ctx.save();
    brandMarkPath(ctx, cx, cy, hSize);
    if (stroke && strokeW) {
      ctx.strokeStyle = stroke;
      ctx.lineWidth = strokeW;
      ctx.lineJoin = "miter";
      ctx.stroke();
    }
    if (fill) {
      ctx.fillStyle = fill;
      ctx.fill();
    }
    ctx.restore();
  }

  function star4Path(ctx, cx, cy, rOuter, rInner) {
    ctx.beginPath();
    for (let i = 0; i < 8; i++) {
      const ang = (i * Math.PI) / 4 - Math.PI / 2;
      const r = i % 2 === 0 ? rOuter : rInner;
      const px = cx + Math.cos(ang) * r;
      const py = cy + Math.sin(ang) * r;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.closePath();
  }

  function drawFacetedStar(ctx, cx, cy, r, lightFill, darkFill, stroke, strokeW) {
    const ri = r * 0.37;
    ctx.save();
    star4Path(ctx, cx, cy, r, ri);
    if (stroke) {
      ctx.strokeStyle = stroke;
      ctx.lineWidth = strokeW || 2.5;
      ctx.lineJoin = "round";
      ctx.stroke();
    }
    ctx.fillStyle = lightFill;
    ctx.fill();
    if (darkFill) {
      ctx.fillStyle = darkFill;
      const pts = [];
      for (let i = 0; i < 8; i++) {
        const ang = (i * Math.PI) / 4 - Math.PI / 2;
        const rad = i % 2 === 0 ? r : ri;
        pts.push([cx + Math.cos(ang) * rad, cy + Math.sin(ang) * rad]);
      }
      for (const idx of [1, 3, 5, 7]) {
        const prev = pts[(idx + 7) % 8];
        const curr = pts[idx];
        ctx.beginPath();
        ctx.moveTo(cx, cy);
        ctx.lineTo(prev[0], prev[1]);
        ctx.lineTo(curr[0], curr[1]);
        ctx.closePath();
        ctx.fill();
      }
    }
    ctx.restore();
  }

  // --- Image Placement Helpers ---
  function drawImageCover(ctx, img, x, y, w, h, anchorX = 0.5, anchorY = 0.5) {
    if (!img) return;
    const iw = img.naturalWidth || img.width;
    const ih = img.naturalHeight || img.height;
    if (!iw || !ih) return;
    const s = Math.max(w / iw, h / ih);
    const dw = iw * s;
    const dh = ih * s;
    const dx = x + (w - dw) * anchorX;
    const dy = y + (h - dh) * anchorY;
    ctx.drawImage(img, dx, dy, dw, dh);
  }

  function drawSubjectPlacement(img, tier) {
    if (!img) return null;
    const iw = img.naturalWidth || img.width;
    const ih = img.naturalHeight || img.height;
    if (!iw || !ih) return null;
    const topPad = tier === "lr" ? 40 : 26;
    const targetH = H - topPad;
    let s = targetH / ih;
    if (iw * s > W * 1.04) s = (W * 1.04) / iw;
    const dw = iw * s;
    const dh = ih * s;
    const dx = (W - dw) * 0.5;
    const dy = H - dh;
    return { dx, dy, dw, dh };
  }

  function drawSubjectLayer(ctx, img, tier) {
    const p = drawSubjectPlacement(img, tier);
    if (!p) return null;
    ctx.drawImage(img, p.dx, p.dy, p.dw, p.dh);
    return p;
  }

  function maskSubjectAttenuation(rCtx, img, tier, strength) {
    const p = drawSubjectPlacement(img, tier);
    if (!p) return;
    const tmp = document.createElement("canvas");
    tmp.width = W;
    tmp.height = H;
    const tctx = tmp.getContext("2d");
    tctx.drawImage(img, p.dx, p.dy, p.dw, p.dh);
    tctx.globalCompositeOperation = "source-in";
    const grad = tctx.createLinearGradient(0, p.dy, 0, H);
    grad.addColorStop(0.00, `rgba(0,0,0,${strength})`);
    grad.addColorStop(0.42, `rgba(0,0,0,${strength * 0.90})`);
    grad.addColorStop(0.74, `rgba(0,0,0,${strength * 0.50})`);
    grad.addColorStop(1.00, `rgba(0,0,0,${strength * 0.22})`);
    tctx.fillStyle = grad;
    tctx.fillRect(0, 0, W, H);

    rCtx.save();
    rCtx.filter = "blur(14px)";
    rCtx.drawImage(tmp, 0, 0, W, H);
    rCtx.filter = "none";
    rCtx.restore();
  }

  // --- Typography Helpers ---
  const FONT_KO_DISPLAY = '"Pretendard", "Noto Sans KR", sans-serif';
  const FONT_KO_SUB = '"Pretendard", "Noto Sans KR", sans-serif';
  const FONT_LATIN_BOLD = '"Anton", "Pretendard", sans-serif';
  const FONT_SERIF = '"Cinzel", "Pretendard", serif';

  function makeFont(weight, size, family) {
    return `${weight} ${size}px ${family}`;
  }

  function measureSpaced(ctx, text, letterSpacing) {
    if (!letterSpacing) return ctx.measureText(text).width;
    const chars = Array.from(text);
    let total = 0;
    for (let i = 0; i < chars.length; i++) total += ctx.measureText(chars[i]).width;
    return total + letterSpacing * Math.max(0, chars.length - 1);
  }

  function fitText(ctx, text, maxWidth, weight, maxSize, minSize, family, letterSpacing = 0) {
    let sz = maxSize;
    while (sz > minSize) {
      ctx.font = makeFont(weight, sz, family);
      if (measureSpaced(ctx, text, letterSpacing) <= maxWidth) break;
      sz -= 1;
    }
    ctx.font = makeFont(weight, sz, family);
    const measured = measureSpaced(ctx, text, letterSpacing);
    const scaleX = measured > maxWidth ? maxWidth / measured : 1;
    return { size: sz, scaleX, width: Math.min(measured, maxWidth) };
  }

  function drawStyledText(ctx, text, x, y, opts) {
    const {
      font, align = "left", baseline = "alphabetic",
      skew = 0, scaleX = 1,
      fill, stroke, strokeW = 0,
      innerStroke, innerStrokeW = 0,
      shadowColor, shadowDx = 0, shadowDy = 0,
      letterSpacing = 0
    } = opts;

    ctx.save();
    ctx.translate(x, y);
    if (skew) ctx.transform(1, 0, -skew, 1, 0, 0);
    if (scaleX !== 1) ctx.scale(scaleX, 1);
    ctx.font = font;
    ctx.textAlign = align;
    ctx.textBaseline = baseline;
    ctx.lineJoin = "round";
    ctx.miterLimit = 2;

    const renderPass = (mode) => {
      if (!letterSpacing) {
        if (mode === "stroke") ctx.strokeText(text, 0, 0);
        else ctx.fillText(text, 0, 0);
        return;
      }
      const chars = Array.from(text);
      const widths = chars.map((ch) => ctx.measureText(ch).width);
      const total = widths.reduce((a, b) => a + b, 0) + letterSpacing * Math.max(0, chars.length - 1);
      let cx = align === "center" ? -total / 2 : align === "right" ? -total : 0;
      ctx.textAlign = "left";
      for (let i = 0; i < chars.length; i++) {
        if (mode === "stroke") ctx.strokeText(chars[i], cx, 0);
        else ctx.fillText(chars[i], cx, 0);
        cx += widths[i] + letterSpacing;
      }
    };

    if (shadowColor && (shadowDx || shadowDy)) {
      ctx.save();
      ctx.translate(shadowDx, shadowDy);
      if (strokeW > 0) {
        ctx.strokeStyle = shadowColor;
        ctx.lineWidth = strokeW;
        renderPass("stroke");
      }
      ctx.fillStyle = shadowColor;
      renderPass("fill");
      ctx.restore();
    }

    if (stroke && strokeW > 0) {
      ctx.strokeStyle = stroke;
      ctx.lineWidth = strokeW;
      renderPass("stroke");
    }

    if (innerStroke && innerStrokeW > 0) {
      ctx.strokeStyle = innerStroke;
      ctx.lineWidth = innerStrokeW;
      renderPass("stroke");
    }

    if (fill) {
      ctx.fillStyle = fill;
      renderPass("fill");
    }
    ctx.restore();
  }

  // --- Shared Textures, Gradients & Layout Helpers ---
  function makeGoldGrad(ctx, x0, y0, x1, y1) {
    const g = ctx.createLinearGradient(x0, y0, x1, y1);
    g.addColorStop(0.00, "#FFF7CF");
    g.addColorStop(0.24, "#ECC45C");
    g.addColorStop(0.48, "#A6711C");
    g.addColorStop(0.73, "#FDE490");
    g.addColorStop(1.00, "#8B5B12");
    return g;
  }

  function drawPaperGrain(ctx, w, h, seed, alpha) {
    const rng = mulberry32(seed);
    ctx.save();
    for (let i = 0; i < 4200; i++) {
      const x = rng() * w;
      const y = rng() * h;
      const sz = 0.8 + rng() * 1.7;
      ctx.fillStyle = rng() > 0.5
        ? `rgba(255,252,245,${alpha})`
        : `rgba(20,17,15,${alpha * 0.85})`;
      ctx.fillRect(x, y, sz, sz);
    }
    ctx.lineWidth = 0.7;
    for (let i = 0; i < 400; i++) {
      const x = rng() * w;
      const y = rng() * h;
      const len = 4 + rng() * 11;
      const ang = rng() * Math.PI * 2;
      ctx.strokeStyle = rng() > 0.5
        ? `rgba(255,252,245,${alpha * 0.7})`
        : `rgba(20,17,15,${alpha * 0.55})`;
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x + Math.cos(ang) * len, y + Math.sin(ang) * len);
      ctx.stroke();
    }
    ctx.restore();
  }

  function drawBrushedMetal(ctx, w, h, seed, angleRad, strength) {
    const rng = mulberry32(seed);
    ctx.save();
    ctx.translate(w / 2, h / 2);
    ctx.rotate(angleRad);
    const span = Math.hypot(w, h);
    for (let i = 0; i < 950; i++) {
      const y = (rng() - 0.5) * span;
      const x = (rng() - 0.5) * span;
      const len = 55 + rng() * 250;
      const bright = rng() > 0.45;
      ctx.strokeStyle = bright
        ? `rgba(255,255,255,${strength * (0.4 + rng() * 0.6)})`
        : `rgba(28,34,44,${strength * (0.35 + rng() * 0.5)})`;
      ctx.lineWidth = 0.6 + rng() * 1.1;
      ctx.beginPath();
      ctx.moveTo(x, y);
      ctx.lineTo(x + len, y);
      ctx.stroke();
    }
    ctx.restore();
  }

  // Exact centered level-star strip geometry (works cleanly for any level 1..8)
  function levelLayout(level, compact) {
    const count = clamp(Math.round(Number(level) || 1), 1, 8);
    const spacing = compact
      ? (count > 5 ? 20 : 24)
      : (count > 6 ? 24 : 29);
    const radius = compact
      ? (count > 5 ? 8.5 : 10)
      : (count > 6 ? 10 : 12);
    const span = (count - 1) * spacing;
    const padX = compact ? 18 : 22;
    const boxW = Math.max(compact ? 54 : 64, span + padX * 2);
    return { count, spacing, radius, span, boxW };
  }

  function levelStartX(boxX, lv, slant = 0) {
    // Centers the row of stars symmetrically inside the slanted box
    return boxX + slant * 0.5 + (lv.boxW - lv.span) * 0.5;
  }

  function drawLevelMarks(ctx, startX, y, lv, opts) {
    for (let i = 0; i < lv.count; i++) {
      const cx = startX + i * lv.spacing;
      drawFacetedStar(ctx, cx, y, lv.radius, opts.light, opts.dark, opts.stroke, opts.strokeW);
    }
  }

  function drawLevelMask(mask, startX, y, lv, opts) {
    for (let i = 0; i < lv.count; i++) {
      const cx = startX + i * lv.spacing;
      if (opts.g) {
        star4Path(mask.g.ctx, cx, y, lv.radius, lv.radius * 0.37);
        mask.g.ctx.fillStyle = gray(opts.g);
        mask.g.ctx.fill();
      }
      if (opts.b) {
        star4Path(mask.b.ctx, cx, y, lv.radius, lv.radius * 0.37);
        mask.b.ctx.fillStyle = gray(opts.b);
        mask.b.ctx.fill();
      }
      if (opts.r) {
        star4Path(mask.r.ctx, cx, y, lv.radius, lv.radius * 0.37);
        mask.r.ctx.fillStyle = gray(opts.r);
        mask.r.ctx.fill();
      }
    }
  }

  function formatCardNumber(card) {
    const set = card.set ? String(card.set).trim() : "";
    const no = card.no !== undefined && card.no !== null ? String(card.no).trim() : "";
    if (set && no) return `${set}-${no}`;
    return set || no || "";
  }

  function formatSerial(card) {
    if (card.serial) return String(card.serial).trim();
    const num = formatCardNumber(card);
    return num ? `NO. ${num}` : "";
  }

  function drawWindowedBg(bgCtx, img, win, pal) {
    bgCtx.fillStyle = pal.darker;
    bgCtx.fillRect(0, 0, W, H);
    if (!img) return;
    drawImageCover(bgCtx, img, 0, 0, W, H, 0.5, 0.28);
    // Cover window + 22 units spare on all 4 sides (> 14 required for parallax)
    const pad = 22;
    drawImageCover(
      bgCtx, img,
      win.x - pad, win.y - pad,
      win.w + pad * 2, win.h + pad * 2,
      0.5, 0.24
    );
  }

  function drawFooterLine(ctx, card, y, cfg) {
    const numStr = formatCardNumber(card);
    const firstStr = card.first ? String(card.first).trim() : "";
    const leftX = cfg.leftX !== undefined ? cfg.leftX : 42;
    const rightX = cfg.rightX !== undefined ? cfg.rightX : W - 42;
    const size = cfg.size || 20;

    ctx.save();
    if (numStr) {
      drawStyledText(ctx, numStr, leftX, y, {
        font: makeFont(700, size, FONT_KO_SUB),
        align: "left",
        baseline: "middle",
        fill: cfg.numFill || cfg.fill,
        letterSpacing: 1.0
      });
    }
    if (firstStr) {
      drawStyledText(ctx, firstStr, W / 2, y, {
        font: makeFont(600, size - 1, FONT_KO_SUB),
        align: "center",
        baseline: "middle",
        fill: cfg.dateFill || cfg.fill,
        letterSpacing: 0.7
      });
    }
    if (!cfg.hideBrand) {
      drawStyledText(ctx, BRAND.word, rightX, y, {
        font: makeFont(800, size - 1, FONT_SERIF),
        align: "right",
        baseline: "middle",
        fill: cfg.brandFill || cfg.fill,
        letterSpacing: 2.2
      });
    }
    ctx.restore();
  }

  function computeSeriesTab(ctx, series, maxTabW, fontSize) {
    const text = series || "";
    const fit = fitText(ctx, text, maxTabW - 44, 700, fontSize, 22, FONT_KO_SUB);
    const tabW = clamp(Math.ceil(fit.width) + 48, 148, maxTabW);
    return { fit, tabW };
  }

  // =========================================================================
  // TIER 1: N — Matte Uncoated Paper, Solid Attribute-Colour Frame, Plain Print
  // =========================================================================
  function composeN(card, images, scale) {
    const pal = derivePalette(card.tint);
    const bgL = makeCanvas(scale);
    const frL = makeCanvas(scale);
    const fnL = makeCanvas(scale);
    const mask = new MaskBuilder(scale);

    const win = { x: 34, y: 82, w: 562, h: 562, c: 12 };
    drawWindowedBg(bgL.ctx, images[card.art], win, pal);

    // --- FRAME ---
    const f = frL.ctx;
    const bodyGrad = f.createLinearGradient(0, 0, W, H);
    bodyGrad.addColorStop(0.0, pal.frameSolidLight);
    bodyGrad.addColorStop(0.45, pal.frameSolid);
    bodyGrad.addColorStop(1.0, pal.frameSolidDark);
    f.fillStyle = bodyGrad;
    f.fillRect(0, 0, W, H);

    chamferRect(f, 16, 16, W - 32, H - 32, 16);
    f.strokeStyle = BRAND.pearl;
    f.lineWidth = 3.5;
    f.stroke();

    chamferRect(f, 22, 22, W - 44, H - 44, 12);
    f.strokeStyle = BRAND.ink;
    f.lineWidth = 2.2;
    f.stroke();

    for (const [cx, cy, sx, sy] of [
      [26, 26, 1, 1], [W - 26, 26, -1, 1],
      [26, H - 26, 1, -1], [W - 26, H - 26, -1, -1]
    ]) {
      f.save();
      f.translate(cx, cy); f.scale(sx, sy);
      f.strokeStyle = "rgba(20,17,15,0.28)";
      f.lineWidth = 2;
      f.beginPath(); f.moveTo(0, 26); f.lineTo(0, 0); f.lineTo(26, 0); f.stroke();
      f.restore();
    }

    // Top Header: tightly centered slanted Level housing + rule + right brand tag
    const lv = levelLayout(card.level, false);
    const lvX = 34, lvSlant = 8;
    slantedChamfer(f, lvX, 28, lv.boxW, 42, lvSlant, 8, 14, 8, 10);
    f.fillStyle = BRAND.ink;
    f.fill();
    f.strokeStyle = BRAND.pearl;
    f.lineWidth = 2.2;
    f.stroke();

    f.strokeStyle = "rgba(241,238,232,0.55)";
    f.lineWidth = 2;
    f.beginPath();
    f.moveTo(lvX + lv.boxW + 22, 49);
    f.lineTo(W - 104, 49);
    f.stroke();

    slantedChamfer(f, W - 92, 28, 54, 42, 8, 12, 8, 8, 12);
    f.fillStyle = BRAND.pearl;
    f.fill();
    f.strokeStyle = BRAND.ink;
    f.lineWidth = 2.5;
    f.stroke();
    drawBrandMark(f, W - 61, 49, 27, BRAND.ink);

    // Punch out art window
    f.save();
    f.globalCompositeOperation = "destination-out";
    chamferRect(f, win.x, win.y, win.w, win.h, win.c);
    f.fill();
    f.restore();

    chamferRect(f, win.x - 4, win.y - 4, win.w + 8, win.h + 8, win.c + 3);
    f.strokeStyle = BRAND.pearl;
    f.lineWidth = 4;
    f.stroke();
    chamferRect(f, win.x, win.y, win.w, win.h, win.c);
    f.strokeStyle = BRAND.ink;
    f.lineWidth = 4.5;
    f.stroke();

    f.save();
    f.globalCompositeOperation = "source-atop";
    drawPaperGrain(f, W, H, 101, 0.055);
    f.restore();

    // --- FRONT ---
    const fn = fnL.ctx;
    drawLevelMarks(fn, levelStartX(lvX, lv, lvSlant), 49, lv, {
      light: BRAND.pearlBright,
      dark: pal.frameSolidLight,
      stroke: BRAND.ink,
      strokeW: 2
    });

    // Stepped Series Shoulder Tab
    const serTab = computeSeriesTab(fn, card.series, 412, 27);
    const tabX = 44, tabY = 632, tabW = serTab.tabW, tabH = 42;
    slantedChamfer(fn, tabX + 4, tabY + 4, tabW, tabH, 10, 10, 14, 0, 0);
    fn.fillStyle = BRAND.ink;
    fn.fill();
    slantedChamfer(fn, tabX, tabY, tabW, tabH, 10, 10, 14, 0, 0);
    fn.fillStyle = pal.deep;
    fn.fill();
    fn.strokeStyle = BRAND.ink;
    fn.lineWidth = 3.5;
    fn.stroke();


    drawStyledText(fn, card.series || "", tabX + 24, tabY + 21, {
      font: makeFont(700, serTab.fit.size, FONT_KO_SUB),
      scaleX: serTab.fit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.10,
      fill: BRAND.pearlBright
    });

    // Main Bold Slanted Pearl Nameplate (clean 14u breather before N badge!)
    const npX = 32, npY = 670, npW = 440, npH = 128, npSlant = 14;
    slantedChamfer(fn, npX + 6, npY + 7, npW, npH, npSlant, 8, 22, 12, 18);
    fn.fillStyle = BRAND.ink;
    fn.fill();

    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    fn.fillStyle = BRAND.pearl;
    fn.fill();
    fn.save();
    fn.clip();
    drawPaperGrain(fn, W, H, 102, 0.038);
    fn.fillStyle = pal.alpha(0.16, 0.45);
    fn.fillRect(npX - 10, npY + npH - 18, npW + 40, 18);
    fn.restore();
    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    fn.strokeStyle = BRAND.ink;
    fn.lineWidth = 4.2;
    fn.stroke();

    const nameStr = card.name || "";
    const targetNameSize = Array.from(nameStr).length <= 3 ? 68 : 62;
    const nameFit = fitText(fn, nameStr, npW - 52, 900, targetNameSize, 38, FONT_KO_DISPLAY);
    drawStyledText(fn, nameStr, npX + 34, npY + 65, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.11,
      fill: BRAND.ink,
      stroke: BRAND.pearlBright,
      strokeW: 5,
      shadowColor: pal.frameSolidDark,
      shadowDx: 4,
      shadowDy: 4.5
    });

    // Compact Octagonal N Stamp (clean separation from nameplate!)
    const tmCx = 550, tmCy = 735;
    chamferRect(fn, tmCx - 46 + 4, tmCy - 56 + 5, 92, 112, 18);
    fn.fillStyle = "rgba(20,17,15,0.52)";
    fn.fill();
    chamferRect(fn, tmCx - 46, tmCy - 56, 92, 112, 18);
    fn.fillStyle = BRAND.ink;
    fn.fill();
    fn.strokeStyle = BRAND.pearl;
    fn.lineWidth = 3.5;
    fn.stroke();
    drawStyledText(fn, "N", tmCx, tmCy + 3, {
      font: makeFont(400, 66, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: BRAND.pearl
    });

    // Footer bar (>= 19u)
    chamferRect(fn, 32, 814, W - 64, 40, 8);
    fn.fillStyle = BRAND.ink;
    fn.fill();
    drawFooterLine(fn, card, 834, {
      leftX: 48,
      rightX: W - 48,
      size: 20,
      numFill: BRAND.pearlBright,
      dateFill: BRAND.pearlWarm,
      brandFill: BRAND.pearl
    });

    // --- MASK (Plain print: R=0, B=0, gentle cardstock tooth + subtle window deboss on G) ---
    const g = mask.g.ctx;
    const rng = mulberry32(109);
    for (let i = 0; i < 2400; i++) {
      g.fillStyle = gray(128 + (rng() > 0.5 ? 6 : -6));
      g.fillRect(rng() * W, rng() * H, 1.5, 1.5);
    }
    chamferRect(g, win.x - 2, win.y - 2, win.w + 4, win.h + 4, win.c + 2);
    g.strokeStyle = gray(110);
    g.lineWidth = 3;
    g.stroke();

    return {
      bg: bgL.canvas,
      frame: frL.canvas,
      subject: null,
      front: fnL.canvas,
      mask: mask.finish()
    };
  }

  // =========================================================================
  // TIER 2: R — Brushed Silver Frame, Attribute-Colour Name Block, Metal Name
  // =========================================================================
  function composeR(card, images, scale) {
    const pal = derivePalette(card.tint);
    const bgL = makeCanvas(scale);
    const frL = makeCanvas(scale);
    const fnL = makeCanvas(scale);
    const mask = new MaskBuilder(scale);

    const win = { x: 36, y: 84, w: 558, h: 556, c: 16 };
    drawWindowedBg(bgL.ctx, images[card.art], win, pal);

    // --- FRAME (Brushed Silver Plate) ---
    const f = frL.ctx;
    const silGrad = f.createLinearGradient(0, 0, W, H);
    silGrad.addColorStop(0.00, "#E3E8F0");
    silGrad.addColorStop(0.22, "#B2BBC9");
    silGrad.addColorStop(0.48, "#F5F8FC");
    silGrad.addColorStop(0.75, "#98A2B2");
    silGrad.addColorStop(1.00, "#DCE2EC");
    f.fillStyle = silGrad;
    f.fillRect(0, 0, W, H);

    drawBrushedMetal(f, W, H, 201, -0.18, 0.15);

    chamferRect(f, 16, 16, W - 32, H - 32, 16);
    f.strokeStyle = "#555E6D";
    f.lineWidth = 3;
    f.stroke();
    chamferRect(f, 21, 21, W - 42, H - 42, 14);
    f.strokeStyle = "#FFFFFF";
    f.lineWidth = 2.2;
    f.stroke();
    chamferRect(f, 27, 27, W - 54, H - 54, 12);
    f.strokeStyle = pal.deep;
    f.lineWidth = 2;
    f.stroke();

    for (const [cx, cy, sx, sy] of [
      [25, 25, 1, 1], [W - 25, 25, -1, 1],
      [25, H - 25, 1, -1], [W - 25, H - 25, -1, -1]
    ]) {
      f.save();
      f.translate(cx, cy); f.scale(sx, sy);
      polyPath(f, [[0, 0], [44, 0], [34, 10], [10, 10], [10, 34], [0, 44]]);
      f.fillStyle = "#626C7C";
      f.fill();
      f.restore();
    }

    const lv = levelLayout(card.level, false);
    const lvX = 36, lvSlant = 8;
    slantedChamfer(f, lvX, 28, lv.boxW, 44, lvSlant, 10, 16, 10, 10);
    f.fillStyle = BRAND.ink;
    f.fill();
    f.strokeStyle = "#F7FAFF";
    f.lineWidth = 2.5;
    f.stroke();

    f.strokeStyle = "#5B6473";
    f.lineWidth = 2;
    f.beginPath(); f.moveTo(lvX + lv.boxW + 22, 50); f.lineTo(W - 106, 50); f.stroke();
    f.strokeStyle = "#FFFFFF";
    f.lineWidth = 1.2;
    f.beginPath(); f.moveTo(lvX + lv.boxW + 22, 52); f.lineTo(W - 106, 52); f.stroke();

    slantedChamfer(f, W - 96, 28, 56, 44, 8, 14, 10, 10, 14);
    f.fillStyle = BRAND.ink;
    f.fill();
    f.strokeStyle = "#EEF3FA";
    f.lineWidth = 2.5;
    f.stroke();
    drawBrandMark(f, W - 64, 50, 27, "#F2F6FC");

    f.save();
    f.globalCompositeOperation = "destination-out";
    chamferRect(f, win.x, win.y, win.w, win.h, win.c);
    f.fill();
    f.restore();

    chamferRect(f, win.x - 7, win.y - 7, win.w + 14, win.h + 14, win.c + 4);
    f.strokeStyle = "#5B6473";
    f.lineWidth = 4;
    f.stroke();
    chamferRect(f, win.x - 3, win.y - 3, win.w + 6, win.h + 6, win.c + 2);
    f.strokeStyle = "#FFFFFF";
    f.lineWidth = 3.5;
    f.stroke();
    chamferRect(f, win.x, win.y, win.w, win.h, win.c);
    f.strokeStyle = BRAND.ink;
    f.lineWidth = 3;
    f.stroke();

    // --- FRONT ---
    const fn = fnL.ctx;
    const lvStartX = levelStartX(lvX, lv, lvSlant);
    drawLevelMarks(fn, lvStartX, 50, lv, {
      light: "#FFFFFF",
      dark: pal.bright,
      stroke: BRAND.ink,
      strokeW: 2
    });

    const serTab = computeSeriesTab(fn, card.series, 412, 27);
    const tabX = 44, tabY = 630, tabW = serTab.tabW, tabH = 42;
    slantedChamfer(fn, tabX + 4, tabY + 4, tabW, tabH, 10, 10, 16, 0, 0);
    fn.fillStyle = "rgba(14,16,22,0.72)";
    fn.fill();
    slantedChamfer(fn, tabX, tabY, tabW, tabH, 10, 10, 16, 0, 0);
    fn.fillStyle = BRAND.ink;
    fn.fill();
    fn.strokeStyle = "#F0F4FA";
    fn.lineWidth = 3;
    fn.stroke();

    drawStyledText(fn, card.series || "", tabX + 28, tabY + 21, {
      font: makeFont(700, serTab.fit.size, FONT_KO_SUB),
      scaleX: serTab.fit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.10,
      fill: "#F5F8FD"
    });

    const npX = 32, npY = 668, npW = 440, npH = 130, npSlant = 14;
    slantedChamfer(fn, npX + 6, npY + 7, npW, npH, npSlant, 8, 22, 12, 18);
    fn.fillStyle = "rgba(18,16,15,0.68)";
    fn.fill();

    const npGrad = fn.createLinearGradient(npX, npY, npX + npW, npY + npH);
    npGrad.addColorStop(0.00, pal.deep);
    npGrad.addColorStop(0.38, pal.frameSolid);
    npGrad.addColorStop(0.76, pal.frameSolidDark);
    npGrad.addColorStop(1.00, pal.darker);
    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    fn.fillStyle = npGrad;
    fn.fill();

    fn.save();
    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    fn.clip();
    fn.fillStyle = "rgba(255,255,255,0.14)";
    polyPath(fn, [[npX + 120, npY - 10], [npX + 215, npY - 10], [npX + 135, npY + npH + 10], [npX + 40, npY + npH + 10]]);
    fn.fill();
    fn.restore();

    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    fn.strokeStyle = "#F5F8FC";
    fn.lineWidth = 4.5;
    fn.stroke();
    slantedChamfer(fn, npX + 4, npY + 4, npW - 8, npH - 8, npSlant - 0.8, 6, 19, 10, 15);
    fn.strokeStyle = "rgba(255,255,255,0.32)";
    fn.lineWidth = 1.4;
    fn.stroke();

    const nameStr = card.name || "";
    const targetNameSize = Array.from(nameStr).length <= 3 ? 68 : 62;
    const nameFit = fitText(fn, nameStr, npW - 52, 900, targetNameSize, 38, FONT_KO_DISPLAY);
    const nameGrad = fn.createLinearGradient(0, npY + 22, 0, npY + 112);
    nameGrad.addColorStop(0.00, "#FFFFFF");
    nameGrad.addColorStop(0.32, "#E4EBF5");
    nameGrad.addColorStop(0.55, "#B0BBCB");
    nameGrad.addColorStop(0.78, "#F8FBFF");
    nameGrad.addColorStop(1.00, "#97A3B5");
    drawStyledText(fn, nameStr, npX + 34, npY + 66, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.11,
      fill: nameGrad,
      stroke: BRAND.ink,
      strokeW: 8.5,
      innerStroke: "#FFFFFF",
      innerStrokeW: 1.2,
      shadowColor: "rgba(10,12,16,0.88)",
      shadowDx: 4,
      shadowDy: 5
    });

    // Sculpted Silver Diamond-Shield R Emblem (clean separation from nameplate!)
    const tmCx = 550, tmCy = 734;
    chamferRect(fn, tmCx - 47 + 4, tmCy - 58 + 5, 94, 116, 22, 12, 22, 12);
    fn.fillStyle = "rgba(16,18,22,0.62)";
    fn.fill();

    const tmGrad = fn.createLinearGradient(tmCx - 47, tmCy - 58, tmCx + 47, tmCy + 58);
    tmGrad.addColorStop(0, "#F7FAFF");
    tmGrad.addColorStop(0.5, "#AAB4C4");
    tmGrad.addColorStop(1, "#E8EEF6");
    chamferRect(fn, tmCx - 47, tmCy - 58, 94, 116, 22, 12, 22, 12);
    fn.fillStyle = tmGrad;
    fn.fill();
    fn.strokeStyle = BRAND.ink;
    fn.lineWidth = 3.8;
    fn.stroke();

    chamferRect(fn, tmCx - 39, tmCy - 50, 78, 100, 16, 8, 16, 8);
    fn.fillStyle = BRAND.ink;
    fn.fill();

    fn.fillStyle = BRAND.vermilion;
    polyPath(fn, [[tmCx, tmCy - 43], [tmCx + 8, tmCy - 35], [tmCx, tmCy - 27], [tmCx - 8, tmCy - 35]]);
    fn.fill();

    const rTextGrad = fn.createLinearGradient(0, tmCy - 26, 0, tmCy + 42);
    rTextGrad.addColorStop(0, "#FFFFFF");
    rTextGrad.addColorStop(0.5, "#C3CDDB");
    rTextGrad.addColorStop(1, "#F7FAFF");
    drawStyledText(fn, "R", tmCx, tmCy + 12, {
      font: makeFont(400, 66, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: rTextGrad
    });

    chamferRect(fn, 32, 814, W - 64, 40, 8);
    fn.fillStyle = BRAND.ink;
    fn.fill();
    fn.strokeStyle = "#DCE2EC";
    fn.lineWidth = 2;
    fn.stroke();
    drawFooterLine(fn, card, 834, {
      leftX: 48,
      rightX: W - 48,
      size: 20,
      numFill: "#FFFFFF",
      dateFill: "#CFD6E0",
      brandFill: "#ECEFF5"
    });

    // --- MASK ---
    mask.r.ctx.fillStyle = gray(34);
    mask.r.ctx.fillRect(0, 0, W, H);
    chamferRect(mask.r.ctx, win.x, win.y, win.w, win.h, win.c);
    mask.r.ctx.fillStyle = gray(0);
    mask.r.ctx.fill();
    slantedChamfer(mask.r.ctx, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    mask.r.ctx.fillStyle = gray(14);
    mask.r.ctx.fill();

    const b = mask.b.ctx;
    b.fillStyle = gray(240);
    b.fillRect(0, 0, W, H);
    chamferRect(b, win.x, win.y, win.w, win.h, win.c);
    b.fillStyle = gray(0);
    b.fill();
    slantedChamfer(b, lvX, 28, lv.boxW, 44, lvSlant, 10, 16, 10, 10);
    b.fillStyle = gray(0);
    b.fill();
    slantedChamfer(b, W - 96, 28, 56, 44, 8, 14, 10, 10, 14);
    b.fillStyle = gray(0);
    b.fill();
    drawBrandMark(b, W - 64, 50, 27, gray(255));
    slantedChamfer(b, tabX, tabY, tabW, tabH, 10, 10, 16, 0, 0);
    b.fillStyle = gray(0);
    b.fill();
    b.strokeStyle = gray(255);
    b.lineWidth = 3.5;
    b.stroke();
    slantedChamfer(b, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    b.fillStyle = gray(35);
    b.fill();
    b.strokeStyle = gray(255);
    b.lineWidth = 5;
    b.stroke();
    drawStyledText(b, nameStr, npX + 34, npY + 66, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.11,
      fill: gray(255)
    });
    chamferRect(b, tmCx - 47, tmCy - 58, 94, 116, 22, 12, 22, 12);
    b.fillStyle = gray(255);
    b.fill();
    chamferRect(b, tmCx - 39, tmCy - 50, 78, 100, 16, 8, 16, 8);
    b.fillStyle = gray(0);
    b.fill();
    drawStyledText(b, "R", tmCx, tmCy + 12, {
      font: makeFont(400, 66, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: gray(255)
    });
    chamferRect(b, 32, 814, W - 64, 40, 8);
    b.fillStyle = gray(0);
    b.fill();

    const g = mask.g.ctx;
    g.save();
    g.beginPath();
    g.rect(0, 0, W, H);
    chamferSubpath(g, win.x, win.y, win.w, win.h, win.c);
    g.clip("evenodd");
    const rng = mulberry32(209);
    for (let i = 0; i < 480; i++) {
      const y = rng() * H;
      g.strokeStyle = gray(rng() > 0.5 ? 156 : 100);
      g.lineWidth = 1.8;
      g.beginPath(); g.moveTo(0, y); g.lineTo(W, y - 90); g.stroke();
    }
    g.restore();

    chamferRect(g, win.x - 5, win.y - 5, win.w + 10, win.h + 10, win.c + 3);
    g.strokeStyle = gray(202); g.lineWidth = 4.5; g.stroke();
    chamferRect(g, win.x, win.y, win.w, win.h, win.c);
    g.strokeStyle = gray(70); g.lineWidth = 3; g.stroke();

    slantedChamfer(g, tabX, tabY, tabW, tabH, 10, 10, 16, 0, 0);
    g.strokeStyle = gray(208); g.lineWidth = 3.5; g.stroke();
    slantedChamfer(g, npX, npY, npW, npH, npSlant, 8, 22, 12, 18);
    g.fillStyle = gray(142); g.fill();
    g.strokeStyle = gray(216); g.lineWidth = 5; g.stroke();

    drawStyledText(g, nameStr, npX + 34, npY + 66, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.11,
      fill: gray(218),
      stroke: gray(72),
      strokeW: 6
    });
    chamferRect(g, tmCx - 47, tmCy - 58, 94, 116, 22, 12, 22, 12);
    g.strokeStyle = gray(218); g.lineWidth = 6; g.stroke();
    drawStyledText(g, "R", tmCx, tmCy + 12, {
      font: makeFont(400, 66, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: gray(222)
    });

    drawLevelMask(mask, lvStartX, 50, lv, { g: 210, b: 255 });

    return {
      bg: bgL.canvas,
      frame: frL.canvas,
      subject: null,
      front: fnL.canvas,
      mask: mask.finish()
    };
  }

  // =========================================================================
  // TIER 3: SR — Attribute-Colour Foil Frame w/ Faceted Corners, Holo Window
  // =========================================================================
  function composeSR(card, images, scale) {
    const pal = derivePalette(card.tint);
    const bgL = makeCanvas(scale);
    const frL = makeCanvas(scale);
    const fnL = makeCanvas(scale);
    const mask = new MaskBuilder(scale);

    const win = { x: 38, y: 86, w: 554, h: 550, c: 36 };
    drawWindowedBg(bgL.ctx, images[card.art], win, pal);

    // --- FRAME ---
    const f = frL.ctx;
    const foilGrad = f.createLinearGradient(0, 0, W, H);
    foilGrad.addColorStop(0.00, pal.foilHi);
    foilGrad.addColorStop(0.22, pal.foilMid);
    foilGrad.addColorStop(0.45, pal.foilLo);
    foilGrad.addColorStop(0.68, pal.foilHi);
    foilGrad.addColorStop(0.88, pal.foilMid);
    foilGrad.addColorStop(1.00, pal.foilLo);
    f.fillStyle = foilGrad;
    f.fillRect(0, 0, W, H);

    f.save();
    f.globalAlpha = 0.24;
    for (let x = -H; x < W + H; x += 44) {
      f.fillStyle = (Math.floor(x / 44) % 2 === 0) ? "#FFFFFF" : pal.darker;
      polyPath(f, [[x, 0], [x + 18, 0], [x + 18 - H * 0.45, H], [x - H * 0.45, H]]);
      f.fill();
    }
    f.restore();

    const bThick = 24;
    f.fillStyle = pal.foilHi;
    polyPath(f, [[0, 0], [W, 0], [W - bThick, bThick], [bThick, bThick]]); f.fill();
    f.fillStyle = pal.foilAccent;
    polyPath(f, [[0, 0], [bThick, bThick], [bThick, H - bThick], [0, H]]); f.fill();
    f.fillStyle = pal.foilLo;
    polyPath(f, [[W, 0], [W, H], [W - bThick, H - bThick], [W - bThick, bThick]]); f.fill();
    f.fillStyle = pal.darker;
    polyPath(f, [[0, H], [bThick, H - bThick], [W - bThick, H - bThick], [W, H]]); f.fill();

    chamferRect(f, 22, 22, W - 44, H - 44, 24);
    f.strokeStyle = BRAND.ink; f.lineWidth = 3; f.stroke();
    chamferRect(f, 26, 26, W - 52, H - 52, 22);
    f.strokeStyle = pal.pale; f.lineWidth = 2; f.stroke();

    // Multi-plane Faceted Corner Jewels (rendered into color AND G relief!)
    const drawCornerFacet = (ctx, cx, cy, sx, sy, isMaskG) => {
      ctx.save();
      ctx.translate(cx, cy); ctx.scale(sx, sy);
      polyPath(ctx, [[-14, -14], [62, -14], [48, 6], [6, 48], [-14, 62]]);
      ctx.fillStyle = isMaskG ? gray(72) : pal.darker;
      ctx.fill();
      polyPath(ctx, [[-10, -10], [52, -10], [38, 4], [15, 15]]);
      ctx.fillStyle = isMaskG ? gray(232) : pal.pale;
      ctx.fill();
      polyPath(ctx, [[-10, -10], [15, 15], [4, 38], [-10, 52]]);
      ctx.fillStyle = isMaskG ? gray(172) : pal.foilMid;
      ctx.fill();
      ctx.strokeStyle = isMaskG ? gray(245) : "#FFFFFF";
      ctx.lineWidth = 2.0;
      ctx.beginPath(); ctx.moveTo(-10, -10); ctx.lineTo(15, 15); ctx.stroke();
      ctx.restore();
    };
    const srCorners = [
      [win.x, win.y, 1, 1], [win.x + win.w, win.y, -1, 1],
      [win.x, win.y + win.h, 1, -1], [win.x + win.w, win.y + win.h, -1, -1]
    ];
    for (const [cx, cy, sx, sy] of srCorners) drawCornerFacet(f, cx, cy, sx, sy, false);

    const lv = levelLayout(card.level, false);
    const lvX = 36, lvSlant = 10;
    slantedChamfer(f, lvX, 28, lv.boxW, 44, lvSlant, 10, 18, 10, 10);
    f.fillStyle = BRAND.ink; f.fill();
    f.strokeStyle = pal.pale; f.lineWidth = 2.5; f.stroke();

    f.strokeStyle = pal.pale; f.lineWidth = 2;
    f.beginPath(); f.moveTo(lvX + lv.boxW + 24, 50); f.lineTo(W - 110, 50); f.stroke();

    slantedChamfer(f, W - 98, 28, 58, 44, 10, 16, 10, 10, 16);
    f.fillStyle = BRAND.ink; f.fill();
    f.strokeStyle = pal.pale; f.lineWidth = 2.5; f.stroke();
    drawBrandMark(f, W - 65, 50, 27, pal.pale);

    f.save();
    f.globalCompositeOperation = "destination-out";
    chamferRect(f, win.x, win.y, win.w, win.h, win.c);
    f.fill();
    f.restore();

    chamferRect(f, win.x - 5, win.y - 5, win.w + 10, win.h + 10, win.c + 3);
    f.strokeStyle = pal.pale; f.lineWidth = 3.5; f.stroke();
    chamferRect(f, win.x, win.y, win.w, win.h, win.c);
    f.strokeStyle = BRAND.ink; f.lineWidth = 4; f.stroke();

    // --- FRONT ---
    const fn = fnL.ctx;
    const lvStartX = levelStartX(lvX, lv, lvSlant);
    drawLevelMarks(fn, lvStartX, 50, lv, {
      light: "#FFFFFF",
      dark: pal.foilHi,
      stroke: BRAND.ink,
      strokeW: 2
    });

    const serTab = computeSeriesTab(fn, card.series, 412, 27);
    const tabX = 44, tabY = 626, tabW = serTab.tabW, tabH = 42;
    slantedChamfer(fn, tabX + 4, tabY + 4, tabW, tabH, 12, 12, 16, 0, 0);
    fn.fillStyle = "rgba(8,10,18,0.78)"; fn.fill();
    const tabGrad = fn.createLinearGradient(tabX, tabY, tabX + tabW, tabY + tabH);
    tabGrad.addColorStop(0, pal.deep);
    tabGrad.addColorStop(0.55, pal.foilMid);
    tabGrad.addColorStop(1, pal.deep);
    slantedChamfer(fn, tabX, tabY, tabW, tabH, 12, 12, 16, 0, 0);
    fn.fillStyle = tabGrad; fn.fill();
    fn.strokeStyle = pal.pale; fn.lineWidth = 3; fn.stroke();

    drawStyledText(fn, card.series || "", tabX + 28, tabY + 21, {
      font: makeFont(700, serTab.fit.size, FONT_KO_SUB),
      scaleX: serTab.fit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.11,
      fill: "#FFFFFF",
      stroke: BRAND.ink,
      strokeW: 4
    });

    const npX = 32, npY = 664, npW = 436, npH = 134, npSlant = 16;
    slantedChamfer(fn, npX + 6, npY + 7, npW, npH, npSlant, 10, 26, 14, 22);
    fn.fillStyle = "rgba(10,10,18,0.78)"; fn.fill();

    const npRimGrad = fn.createLinearGradient(npX, npY, npX + npW, npY + npH);
    npRimGrad.addColorStop(0, pal.pale);
    npRimGrad.addColorStop(0.5, pal.foilMid);
    npRimGrad.addColorStop(1, pal.pale);
    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 10, 26, 14, 22);
    fn.fillStyle = npRimGrad; fn.fill();
    fn.strokeStyle = BRAND.ink; fn.lineWidth = 3.5; fn.stroke();

    slantedChamfer(fn, npX + 7, npY + 7, npW - 14, npH - 14, npSlant - 1.5, 8, 22, 10, 18);
    const coreGrad = fn.createLinearGradient(npX, npY, npX, npY + npH);
    coreGrad.addColorStop(0, pal.inkTint);
    coreGrad.addColorStop(0.38, BRAND.ink);
    coreGrad.addColorStop(1, pal.darker);
    fn.fillStyle = coreGrad; fn.fill();

    fn.save();
    slantedChamfer(fn, npX + 7, npY + 7, npW - 14, npH - 14, npSlant - 1.5, 8, 22, 10, 18);
    fn.clip();
    fn.fillStyle = pal.alpha(0.24, 0.56);
    polyPath(fn, [[npX + npW - 86, npY], [npX + npW + 30, npY], [npX + npW - 28, npY + npH], [npX + npW - 144, npY + npH]]);
    fn.fill();
    fn.restore();

    const nameStr = card.name || "";
    const targetNameSize = Array.from(nameStr).length <= 3 ? 68 : 62;
    const nameFit = fitText(fn, nameStr, npW - 52, 900, targetNameSize, 38, FONT_KO_DISPLAY);
    const nameGrad = fn.createLinearGradient(0, npY + 24, 0, npY + 112);
    nameGrad.addColorStop(0.00, "#FFFFFF");
    nameGrad.addColorStop(0.45, pal.pale);
    nameGrad.addColorStop(0.75, pal.foilHi);
    nameGrad.addColorStop(1.00, "#FFFFFF");
    drawStyledText(fn, nameStr, npX + 32, npY + 69, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.12,
      fill: nameGrad,
      stroke: BRAND.ink,
      strokeW: 8.5,
      shadowColor: pal.foilLo,
      shadowDx: 4,
      shadowDy: 4.5
    });

    // Faceted Hexagonal SR Emblem (clean separation from nameplate!)
    const tmCx = 550, tmCy = 732;
    regularPoly(fn, tmCx + 4, tmCy + 5, 54, 62, 6, Math.PI / 6);
    fn.fillStyle = "rgba(10,10,18,0.75)"; fn.fill();

    const tmGrad = fn.createLinearGradient(tmCx - 54, tmCy - 60, tmCx + 54, tmCy + 60);
    tmGrad.addColorStop(0, pal.pale);
    tmGrad.addColorStop(0.48, pal.foilMid);
    tmGrad.addColorStop(1, pal.foilHi);
    regularPoly(fn, tmCx, tmCy, 54, 62, 6, Math.PI / 6);
    fn.fillStyle = tmGrad; fn.fill();
    fn.strokeStyle = BRAND.ink; fn.lineWidth = 3.8; fn.stroke();

    regularPoly(fn, tmCx, tmCy, 44, 52, 6, Math.PI / 6);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = pal.pale; fn.lineWidth = 1.5; fn.stroke();

    fn.fillStyle = BRAND.vermilion;
    polyPath(fn, [[tmCx, tmCy - 44], [tmCx + 10, tmCy - 35], [tmCx, tmCy - 26], [tmCx - 10, tmCy - 35]]);
    fn.fill();

    const srGrad = fn.createLinearGradient(0, tmCy - 24, 0, tmCy + 38);
    srGrad.addColorStop(0, "#FFFFFF");
    srGrad.addColorStop(0.5, pal.foilHi);
    srGrad.addColorStop(1, "#FFFFFF");
    drawStyledText(fn, "SR", tmCx, tmCy + 10, {
      font: makeFont(400, 56, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: srGrad
    });

    chamferRect(fn, 32, 814, W - 64, 40, 10);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = pal.foilHi; fn.lineWidth = 2; fn.stroke();
    drawFooterLine(fn, card, 834, {
      leftX: 48,
      rightX: W - 48,
      size: 20,
      numFill: "#FFFFFF",
      dateFill: pal.pale,
      brandFill: pal.pale
    });

    // --- MASK ---
    const r = mask.r.ctx;
    r.fillStyle = gray(125);
    r.fillRect(0, 0, W, H);
    r.save();
    chamferRect(r, win.x, win.y, win.w, win.h, win.c);
    r.clip();
    r.fillStyle = gray(212);
    r.fillRect(win.x, win.y, win.w, win.h);
    for (let x = -H; x < W + H; x += 34) {
      r.fillStyle = gray(252, 0.45);
      polyPath(r, [[x, win.y], [x + 13, win.y], [x + 13 - 240, win.y + win.h], [x - 240, win.y + win.h]]);
      r.fill();
    }
    r.restore();

    slantedChamfer(r, npX + 7, npY + 7, npW - 14, npH - 14, npSlant - 1.5, 8, 22, 10, 18);
    r.fillStyle = gray(25); r.fill();
    chamferRect(r, 32, 814, W - 64, 40, 10);
    r.fillStyle = gray(15); r.fill();

    const b = mask.b.ctx;
    b.fillStyle = gray(255);
    b.fillRect(0, 0, W, H);
    chamferRect(b, win.x, win.y, win.w, win.h, win.c);
    b.fillStyle = gray(0); b.fill();
    slantedChamfer(b, lvX, 28, lv.boxW, 44, lvSlant, 10, 18, 10, 10);
    b.fillStyle = gray(0); b.fill();
    slantedChamfer(b, W - 98, 28, 58, 44, 10, 16, 10, 10, 16);
    b.fillStyle = gray(0); b.fill();
    drawBrandMark(b, W - 65, 50, 27, gray(255));
    slantedChamfer(b, tabX, tabY, tabW, tabH, 12, 12, 16, 0, 0);
    b.fillStyle = gray(215); b.fill();
    b.strokeStyle = gray(255); b.lineWidth = 3.5; b.stroke();
    slantedChamfer(b, npX + 7, npY + 7, npW - 14, npH - 14, npSlant - 1.5, 8, 22, 10, 18);
    b.fillStyle = gray(0); b.fill();
    drawStyledText(b, nameStr, npX + 32, npY + 69, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.12,
      fill: gray(255)
    });
    regularPoly(b, tmCx, tmCy, 54, 62, 6, Math.PI / 6);
    b.fillStyle = gray(255); b.fill();
    regularPoly(b, tmCx, tmCy, 44, 52, 6, Math.PI / 6);
    b.fillStyle = gray(0); b.fill();
    drawStyledText(b, "SR", tmCx, tmCy + 10, {
      font: makeFont(400, 56, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: gray(255)
    });
    chamferRect(b, 32, 814, W - 64, 40, 10);
    b.fillStyle = gray(0); b.fill();

    // G channel: etched diamond lattice + 3D multi-plane corner facets outside window!
    const g = mask.g.ctx;
    g.save();
    g.beginPath();
    g.rect(0, 0, W, H);
    chamferSubpath(g, win.x, win.y, win.w, win.h, win.c);
    g.clip("evenodd");
    g.lineWidth = 2.0;
    for (let d = -H; d < W + H; d += 14) {
      g.strokeStyle = gray(178);
      g.beginPath(); g.moveTo(d, 0); g.lineTo(d + H, H); g.stroke();
      g.strokeStyle = gray(82);
      g.beginPath(); g.moveTo(d, H); g.lineTo(d + H, 0); g.stroke();
    }
    for (const [cx, cy, sx, sy] of srCorners) drawCornerFacet(g, cx, cy, sx, sy, true);
    g.restore();

    chamferRect(g, win.x - 6, win.y - 6, win.w + 12, win.h + 12, win.c + 4);
    g.strokeStyle = gray(216); g.lineWidth = 5.5; g.stroke();
    chamferRect(g, win.x, win.y, win.w, win.h, win.c);
    g.strokeStyle = gray(58); g.lineWidth = 4; g.stroke();

    slantedChamfer(g, tabX, tabY, tabW, tabH, 12, 12, 16, 0, 0);
    g.strokeStyle = gray(214); g.lineWidth = 3.5; g.stroke();
    slantedChamfer(g, npX, npY, npW, npH, npSlant, 10, 26, 14, 22);
    g.fillStyle = gray(138); g.fill();
    g.strokeStyle = gray(220); g.lineWidth = 6; g.stroke();

    drawStyledText(g, nameStr, npX + 32, npY + 69, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.12,
      fill: gray(222),
      stroke: gray(66),
      strokeW: 5.5
    });

    regularPoly(g, tmCx, tmCy, 54, 62, 6, Math.PI / 6);
    g.strokeStyle = gray(222); g.lineWidth = 6; g.stroke();
    drawStyledText(g, "SR", tmCx, tmCy + 10, {
      font: makeFont(400, 56, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: gray(226)
    });

    drawLevelMask(mask, lvStartX, 50, lv, { g: 218, b: 255, r: 190 });

    return {
      bg: bgL.canvas,
      frame: frL.canvas,
      subject: null,
      front: fnL.canvas,
      mask: mask.finish()
    };
  }

  // =========================================================================
  // TIER 4: SSR — Borderless Art, Slim Cut-Corner Inner Line, Slanted Glass
  //               Name Block Subject Overlaps, Etched Background Pattern
  // =========================================================================
  function composeSSR(card, images, scale) {
    const pal = derivePalette(card.tint);
    const bgL = makeCanvas(scale);
    const frL = makeCanvas(scale);
    const sbL = makeCanvas(scale);
    const fnL = makeCanvas(scale);
    const mask = new MaskBuilder(scale);

    // --- BG ---
    const bg = bgL.ctx;
    bg.fillStyle = pal.darker;
    bg.fillRect(0, 0, W, H);
    drawImageCover(bg, images[card.art], 0, 0, W, H, 0.5, 0.5);
    const botVig = bg.createLinearGradient(0, H - 135, 0, H);
    botVig.addColorStop(0, "rgba(12,10,18,0)");
    botVig.addColorStop(1, "rgba(12,10,18,0.68)");
    bg.fillStyle = botVig;
    bg.fillRect(0, H - 135, W, 135);

    // --- FRAME (BEHIND SUBJECT: Etched contour sheen + slim cut-corner inner line + rear kinetic frame rail) ---
    const f = frL.ctx;
    f.save();
    f.strokeStyle = pal.alpha(0.20, 0.80);
    f.lineWidth = 1.4;
    for (let rad = 74; rad <= 440; rad += 34) {
      chamferRect(f, W / 2 - rad * 0.72, 330 - rad, rad * 1.44, rad * 2, rad * 0.25);
      f.stroke();
    }
    f.restore();

    const lineGrad = f.createLinearGradient(0, 0, W, H);
    lineGrad.addColorStop(0.00, "#FFFFFF");
    lineGrad.addColorStop(0.32, pal.foilHi);
    lineGrad.addColorStop(0.65, "#FFFFFF");
    lineGrad.addColorStop(1.00, pal.vivid);

    chamferRect(f, 22, 22, W - 44, H - 44, 34);
    f.strokeStyle = "rgba(14,11,22,0.72)";
    f.lineWidth = 6.5;
    f.stroke();
    f.strokeStyle = lineGrad;
    f.lineWidth = 3.0;
    f.stroke();

    chamferRect(f, 31, 31, W - 62, H - 62, 28);
    f.strokeStyle = pal.alpha(0.75, 0.82);
    f.lineWidth = 1.3;
    f.stroke();

    for (const [x, y, sx, sy] of [
      [22, 22, 1, 1], [W - 22, 22, -1, 1],
      [22, H - 22, 1, -1], [W - 22, H - 22, -1, -1]
    ]) {
      f.save();
      f.translate(x, y); f.scale(sx, sy);
      f.strokeStyle = "#FFFFFF";
      f.lineWidth = 3.2;
      f.beginPath(); f.moveTo(0, 34); f.lineTo(34, 0); f.stroke();
      f.fillStyle = pal.vivid;
      polyPath(f, [[11, 34], [34, 11], [34, 20], [20, 34]]);
      f.fill();
      f.restore();
    }

    // Rear angled kinetic architectural wing BEHIND the subject (so blade & torso break boldly in front of it!)
    f.save();
    polyPath(f, [[22, 608], [W - 22, 578], [W - 22, 594], [22, 624]]);
    f.fillStyle = pal.alpha(0.48, 0.62);
    f.fill();
    f.strokeStyle = "rgba(255,255,255,0.68)";
    f.lineWidth = 1.4;
    f.stroke();
    f.restore();

    // --- SUBJECT ---
    const cutImg = card.cut ? images[card.cut] : null;
    drawSubjectLayer(sbL.ctx, cutImg, "ssr");

    // --- FRONT ---
    const fn = fnL.ctx;
    const lv = levelLayout(card.level, false);
    // Positioned cleanly inside the flat top rail of the cut-corner frame (zero chamfer collision!)
    const lvX = 56, lvSlant = 10;
    slantedChamfer(fn, lvX, 34, lv.boxW, 38, lvSlant, 8, 14, 8, 14);
    fn.fillStyle = "rgba(16,13,26,0.70)";
    fn.fill();
    fn.strokeStyle = pal.foilHi;
    fn.lineWidth = 2.2;
    fn.stroke();
    const lvStartX = levelStartX(lvX, lv, lvSlant);
    drawLevelMarks(fn, lvStartX, 53, lv, {
      light: "#FFFFFF",
      dark: pal.foilHi,
      stroke: BRAND.ink,
      strokeW: 2
    });

    slantedChamfer(fn, W - 114, 34, 54, 38, 10, 14, 8, 14, 8);
    fn.fillStyle = "rgba(16,13,26,0.70)";
    fn.fill();
    fn.strokeStyle = pal.foilHi;
    fn.lineWidth = 2.2;
    fn.stroke();
    drawBrandMark(fn, W - 82, 53, 25, "#FFFFFF");

    // Stepped Slanted Glass Series Tab
    const serTab = computeSeriesTab(fn, card.series, 404, 27);
    const tabX = 52, tabY = 632, tabW = serTab.tabW, tabH = 40;
    slantedChamfer(fn, tabX, tabY, tabW, tabH, 12, 10, 16, 0, 0);
    fn.fillStyle = "rgba(18,14,32,0.72)";
    fn.fill();
    fn.strokeStyle = pal.foilHi;
    fn.lineWidth = 2.5;
    fn.stroke();

    drawStyledText(fn, card.series || "", tabX + 26, tabY + 20, {
      font: makeFont(700, serTab.fit.size, FONT_KO_SUB),
      scaleX: serTab.fit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.14,
      fill: pal.pale,
      stroke: "rgba(12,10,20,0.90)",
      strokeW: 4
    });

    // Slanted Translucent Frosted Glass Name Block (more luminous translucency over right half so subject/blade shines!)
    const npX = 34, npY = 668, npW = 428, npH = 132, npSlant = 22;
    fn.save();
    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 12, 26, 16, 24);
    const glassGrad = fn.createLinearGradient(npX, npY, npX + npW, npY + npH);
    glassGrad.addColorStop(0.00, "rgba(18,14,34,0.62)");
    glassGrad.addColorStop(0.48, pal.alpha(0.30, 0.32));
    glassGrad.addColorStop(1.00, "rgba(16,13,30,0.44)");
    fn.fillStyle = glassGrad;
    fn.fill();

    fn.clip();
    const sheen = fn.createLinearGradient(npX, npY, npX + 190, npY + npH);
    sheen.addColorStop(0.0, "rgba(255,255,255,0.36)");
    sheen.addColorStop(0.42, "rgba(255,255,255,0.08)");
    sheen.addColorStop(1.0, "rgba(255,255,255,0)");
    fn.fillStyle = sheen;
    polyPath(fn, [[npX + 12, npY], [npX + 160, npY], [npX + 95, npY + npH], [npX - 30, npY + npH]]);
    fn.fill();

    fn.fillStyle = "rgba(255,255,255,0.20)";
    polyPath(fn, [[npX + 255, npY], [npX + 288, npY], [npX + 235, npY + npH], [npX + 202, npY + npH]]);
    fn.fill();

    // Crisp etched glass speed lines on right edge
    fn.strokeStyle = "rgba(255,255,255,0.28)";
    fn.lineWidth = 1.6;
    for (let i = 0; i < 4; i++) {
      const lx = npX + npW - 34 - i * 16;
      fn.beginPath(); fn.moveTo(lx + 18, npY + 20); fn.lineTo(lx - 4, npY + npH - 20); fn.stroke();
    }
    fn.restore();

    const bezelGrad = fn.createLinearGradient(npX, npY, npX + npW, npY + npH);
    bezelGrad.addColorStop(0.00, "#FFFFFF");
    bezelGrad.addColorStop(0.32, pal.foilHi);
    bezelGrad.addColorStop(0.68, "#FFFFFF");
    bezelGrad.addColorStop(1.00, pal.vivid);
    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 12, 26, 16, 24);
    fn.strokeStyle = bezelGrad;
    fn.lineWidth = 3.8;
    fn.stroke();
    slantedChamfer(fn, npX + 4, npY + 4, npW - 8, npH - 8, npSlant - 1.2, 10, 22, 12, 20);
    fn.strokeStyle = "rgba(255,255,255,0.46)";
    fn.lineWidth = 1.2;
    fn.stroke();

    const nameStr = card.name || "";
    const isShort = Array.from(nameStr).length <= 2;
    const targetNameSize = isShort ? 76 : Array.from(nameStr).length <= 3 ? 70 : 62;
    const nameSpacing = isShort ? 6 : 1;
    const nameFit = fitText(fn, nameStr, npW - 60, 900, targetNameSize, 40, FONT_KO_DISPLAY, nameSpacing);
    const nameGrad = fn.createLinearGradient(0, npY + 22, 0, npY + 114);
    nameGrad.addColorStop(0.00, "#FFFFFF");
    nameGrad.addColorStop(0.55, "#F6F3FF");
    nameGrad.addColorStop(1.00, pal.foilHi);
    drawStyledText(fn, nameStr, npX + 40, npY + 69, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.15,
      fill: nameGrad,
      stroke: BRAND.ink,
      strokeW: 10,
      shadowColor: pal.deep,
      shadowDx: 4.5,
      shadowDy: 5,
      letterSpacing: nameSpacing
    });

    // Sleek Slanted SSR Prism Crest (clean breather from glass block!)
    const tmX = 486, tmY = 674, tmW = 104, tmH = 122, tmSlant = 18;
    slantedChamfer(fn, tmX, tmY, tmW, tmH, tmSlant, 18, 12, 18, 12);
    const tmBg = fn.createLinearGradient(tmX, tmY, tmX + tmW, tmY + tmH);
    tmBg.addColorStop(0, "rgba(18,14,32,0.88)");
    tmBg.addColorStop(0.5, pal.alpha(0.76, 0.28));
    tmBg.addColorStop(1, "rgba(14,11,24,0.92)");
    fn.fillStyle = tmBg; fn.fill();
    fn.strokeStyle = bezelGrad; fn.lineWidth = 3.5; fn.stroke();


    const ssrGrad = fn.createLinearGradient(0, tmY + 42, 0, tmY + 104);
    ssrGrad.addColorStop(0, "#FFFFFF");
    ssrGrad.addColorStop(0.5, pal.foilHi);
    ssrGrad.addColorStop(1, "#FFFFFF");
    drawStyledText(fn, "SSR", tmX + tmW / 2 + tmSlant * 0.48, tmY + 72, {
      font: makeFont(400, 50, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      skew: 0.14,
      fill: ssrGrad,
      stroke: BRAND.ink,
      strokeW: 5
    });

    chamferRect(fn, 44, 816, W - 88, 38, 9);
    fn.fillStyle = "rgba(14,11,22,0.82)"; fn.fill();
    fn.strokeStyle = pal.alpha(0.72, 0.76); fn.lineWidth = 1.6; fn.stroke();
    drawFooterLine(fn, card, 835, {
      leftX: 58,
      rightX: W - 58,
      size: 19.5,
      numFill: "#FFFFFF",
      dateFill: pal.pale,
      brandFill: BRAND.pearl
    });

    // --- MASK ---
    const r = mask.r.ctx;
    r.fillStyle = gray(220);
    r.fillRect(0, 0, W, H);
    for (let x = -H; x < W + H; x += 40) {
      r.fillStyle = gray(252, 0.36);
      polyPath(r, [[x, 0], [x + 15, 0], [x + 15 - 300, H], [x - 300, H]]);
      r.fill();
    }
    if (cutImg) maskSubjectAttenuation(r, cutImg, "ssr", 0.78);
    chamferRect(r, 22, 22, W - 44, H - 44, 34);
    r.strokeStyle = gray(248); r.lineWidth = 6; r.stroke();
    slantedChamfer(r, tmX, tmY, tmW, tmH, tmSlant, 18, 12, 18, 12);
    r.fillStyle = gray(212); r.fill();
    chamferRect(r, 44, 816, W - 88, 38, 9);
    r.fillStyle = gray(20); r.fill();

    const g = mask.g.ctx;
    g.lineWidth = 2.4;
    for (let rad = 34; rad <= 590; rad += 14) {
      g.strokeStyle = gray(rad % 28 === 0 ? 192 : 68);
      chamferRect(g, W / 2 - rad * 0.74, 340 - rad, rad * 1.48, rad * 2, rad * 0.26);
      g.stroke();
    }
    g.lineWidth = 1.6;
    for (let d = -H; d < W + H; d += 26) {
      g.strokeStyle = gray(170, 0.45);
      g.beginPath(); g.moveTo(d, 0); g.lineTo(d + H * 0.5, H); g.stroke();
    }
    slantedChamfer(g, tabX, tabY, tabW, tabH, 12, 10, 16, 0, 0);
    g.strokeStyle = gray(214); g.lineWidth = 3.5; g.stroke();
    slantedChamfer(g, npX, npY, npW, npH, npSlant, 12, 26, 16, 24);
    g.fillStyle = gray(142, 0.75); g.fill();
    g.strokeStyle = gray(224); g.lineWidth = 5; g.stroke();
    chamferRect(g, 22, 22, W - 44, H - 44, 34);
    g.strokeStyle = gray(226); g.lineWidth = 4.5; g.stroke();

    drawStyledText(g, nameStr, npX + 40, npY + 69, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.15,
      fill: gray(232),
      stroke: gray(60),
      strokeW: 6,
      letterSpacing: nameSpacing
    });
    slantedChamfer(g, tmX, tmY, tmW, tmH, tmSlant, 18, 12, 18, 12);
    g.strokeStyle = gray(226); g.lineWidth = 5; g.stroke();
    drawStyledText(g, "SSR", tmX + tmW / 2 + tmSlant * 0.48, tmY + 72, {
      font: makeFont(400, 50, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      skew: 0.14,
      fill: gray(236)
    });

    const b = mask.b.ctx;
    chamferRect(b, 22, 22, W - 44, H - 44, 34);
    b.strokeStyle = gray(255); b.lineWidth = 5; b.stroke();
    chamferRect(b, 31, 31, W - 62, H - 62, 28);
    b.strokeStyle = gray(215); b.lineWidth = 2; b.stroke();
    slantedChamfer(b, tabX, tabY, tabW, tabH, 12, 10, 16, 0, 0);
    b.strokeStyle = gray(255); b.lineWidth = 3.5; b.stroke();
    slantedChamfer(b, npX, npY, npW, npH, npSlant, 12, 26, 16, 24);
    b.strokeStyle = gray(255); b.lineWidth = 5; b.stroke();
    drawStyledText(b, nameStr, npX + 40, npY + 69, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.15,
      fill: gray(245),
      letterSpacing: nameSpacing
    });
    slantedChamfer(b, tmX, tmY, tmW, tmH, tmSlant, 18, 12, 18, 12);
    b.strokeStyle = gray(255); b.lineWidth = 5; b.stroke();
    drawStyledText(b, "SSR", tmX + tmW / 2 + tmSlant * 0.48, tmY + 72, {
      font: makeFont(400, 50, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      skew: 0.14,
      fill: gray(255)
    });
    drawBrandMark(b, W - 82, 53, 25, gray(255));
    drawLevelMask(mask, lvStartX, 53, lv, { g: 218, b: 255, r: 220 });

    return {
      bg: bgL.canvas,
      frame: frL.canvas,
      subject: sbL.canvas,
      front: fnL.canvas,
      mask: mask.finish()
    };
  }

  // =========================================================================
  // TIER 5: UR — Borderless, Heavy Black & Gold Metal Ornament Broken Through
  //              by Subject, Radiating Etching, Embossed Gold Name
  // =========================================================================
  function composeUR(card, images, scale) {
    const pal = derivePalette(card.tint);
    const bgL = makeCanvas(scale);
    const frL = makeCanvas(scale);
    const sbL = makeCanvas(scale);
    const fnL = makeCanvas(scale);
    const mask = new MaskBuilder(scale);

    const cutHalo = Boolean(card.cut && images[card.cut]);
    // --- BG ---
    const bg = bgL.ctx;
    bg.fillStyle = "#120B09";
    bg.fillRect(0, 0, W, H);
    drawImageCover(bg, images[card.art], 0, 0, W, H, 0.5, 0.5);

    // --- FRAME (BEHIND SUBJECT) ---
    const f = frL.ctx;
    const goldBorder = makeGoldGrad(f, 0, 0, W, H);
    const radCx = W / 2, radCy = 370;

    f.save();
    for (let i = 0; i < 48; i++) {
      const ang = (i / 48) * Math.PI * 2;
      f.strokeStyle = i % 2 === 0 ? "rgba(255,226,132,0.16)" : "rgba(255,180,80,0.08)";
      f.lineWidth = i % 4 === 0 ? 2.4 : 1.0;
      f.beginPath();
      f.moveTo(radCx + Math.cos(ang) * 65, radCy + Math.sin(ang) * 65);
      f.lineTo(radCx + Math.cos(ang) * 580, radCy + Math.sin(ang) * 580);
      f.stroke();
    }
    f.restore();

    // Halo crest sits behind the subject, so full art without a cutout goes without it.
    if (cutHalo) {
    f.save();
    f.beginPath(); f.arc(radCx, radCy, 254, 0, Math.PI * 2);
    f.strokeStyle = BRAND.ink; f.lineWidth = 28; f.stroke();
    f.strokeStyle = goldBorder; f.lineWidth = 12; f.stroke();

    f.beginPath(); f.arc(radCx, radCy, 236, 0, Math.PI * 2);
    f.strokeStyle = pal.vivid; f.lineWidth = 3; f.stroke();

    for (let i = 0; i < 24; i++) {
      const a = (i / 24) * Math.PI * 2;
      if (i % 3 === 0) {
        f.save();
        f.translate(radCx, radCy); f.rotate(a);
        polyPath(f, [[242, -9], [282, 0], [242, 9], [234, 0]]);
        f.fillStyle = BRAND.ink; f.fill();
        f.strokeStyle = "#FFF0B8"; f.lineWidth = 2.5; f.stroke();
        polyPath(f, [[246, -4], [272, 0], [246, 4]]);
        f.fillStyle = "#F5CF6B"; f.fill();
        f.restore();
      } else {
        f.strokeStyle = "#C99634"; f.lineWidth = 2.4;
        f.beginPath();
        f.moveTo(radCx + Math.cos(a) * 240, radCy + Math.sin(a) * 240);
        f.lineTo(radCx + Math.cos(a) * 264, radCy + Math.sin(a) * 264);
        f.stroke();
      }
    }
    f.restore();
    }

    const drawHeavyURSide = (ctx, side, mode) => {
      ctx.save();
      if (side < 0) { ctx.translate(W, 0); ctx.scale(-1, 1); }
      polyPath(ctx, [
        [0, 118], [34, 152], [34, 276], [22, 304], [40, 356], [40, 444],
        [22, 496], [34, 524], [34, 728], [0, 762]
      ]);
      if (mode === "color") {
        ctx.fillStyle = BRAND.ink; ctx.fill();
        ctx.strokeStyle = goldBorder; ctx.lineWidth = 4.5; ctx.stroke();
        ctx.fillStyle = goldBorder;
        polyPath(ctx, [[10, 162], [22, 174], [22, 268], [10, 280]]); ctx.fill();
        polyPath(ctx, [[10, 534], [22, 546], [22, 718], [10, 730]]); ctx.fill();
        polyPath(ctx, [[12, 344], [30, 368], [30, 432], [12, 456]]);
        ctx.fillStyle = pal.vivid; ctx.fill();
        ctx.strokeStyle = "#FFF2C0"; ctx.lineWidth = 2; ctx.stroke();
      } else if (mode === "g") {
        ctx.fillStyle = gray(158); ctx.fill();
        ctx.strokeStyle = gray(236); ctx.lineWidth = 6; ctx.stroke();
        ctx.fillStyle = gray(228);
        ctx.fillRect(10, 168, 12, 106);
        ctx.fillRect(10, 540, 12, 184);
      } else if (mode === "b") {
        ctx.fillStyle = gray(80); ctx.fill();
        ctx.strokeStyle = gray(255); ctx.lineWidth = 6; ctx.stroke();
        ctx.fillStyle = gray(255);
        ctx.fillRect(10, 168, 12, 106);
        ctx.fillRect(10, 540, 12, 184);
      }
      ctx.restore();
    };
    drawHeavyURSide(f, 1, "color");
    drawHeavyURSide(f, -1, "color");

    const drawURCorner = (ctx, cx, cy, sx, sy, mode) => {
      ctx.save();
      ctx.translate(cx, cy); ctx.scale(sx, sy);
      polyPath(ctx, [[0, 0], [178, 0], [150, 28], [62, 28], [28, 62], [28, 150], [0, 178]]);
      if (mode === "color") {
        ctx.fillStyle = BRAND.ink; ctx.fill();
        ctx.strokeStyle = goldBorder; ctx.lineWidth = 5; ctx.stroke();
        polyPath(ctx, [[10, 10], [142, 10], [128, 20], [50, 20], [20, 50], [20, 128], [10, 142]]);
        ctx.fillStyle = goldBorder; ctx.fill();
        polyPath(ctx, [[30, 30], [54, 30], [30, 54]]);
        ctx.fillStyle = pal.vivid; ctx.fill();
        ctx.strokeStyle = "#FFF0BA"; ctx.lineWidth = 2; ctx.stroke();
      } else if (mode === "g") {
        ctx.fillStyle = gray(162); ctx.fill();
        ctx.strokeStyle = gray(238); ctx.lineWidth = 6; ctx.stroke();
        polyPath(ctx, [[10, 10], [142, 10], [128, 20], [50, 20], [20, 50], [20, 128], [10, 142]]);
        ctx.fillStyle = gray(234); ctx.fill();
      } else if (mode === "b") {
        ctx.fillStyle = gray(85); ctx.fill();
        ctx.strokeStyle = gray(255); ctx.lineWidth = 6; ctx.stroke();
        polyPath(ctx, [[10, 10], [142, 10], [128, 20], [50, 20], [20, 50], [20, 128], [10, 142]]);
        ctx.fillStyle = gray(255); ctx.fill();
      }
      ctx.restore();
    };
    for (const [cx, cy, sx, sy] of [[0, 0, 1, 1], [W, 0, -1, 1], [0, H, 1, -1], [W, H, -1, -1]]) {
      drawURCorner(f, cx, cy, sx, sy, "color");
    }

    polyPath(f, [[160, 0], [W - 160, 0], [W - 180, 22], [180, 22]]);
    f.fillStyle = BRAND.ink; f.fill();
    f.strokeStyle = goldBorder; f.lineWidth = 4; f.stroke();

    // --- SUBJECT ---
    const cutImg = card.cut ? images[card.cut] : null;
    drawSubjectLayer(sbL.ctx, cutImg, "ur");

    // --- FRONT ---
    const fn = fnL.ctx;
    const goldFront = makeGoldGrad(fn, 0, 625, W, 865);
    const lv = levelLayout(card.level, false);

    // Level Bar & Brand Seal shifted clear of the forged corner magma jewels!
    const lvX = 62, lvSlant = 10;
    slantedChamfer(fn, lvX, 34, lv.boxW, 38, lvSlant, 10, 16, 10, 10);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = makeGoldGrad(fn, lvX, 34, lvX + lv.boxW, 72);
    fn.lineWidth = 3; fn.stroke();
    const lvStartX = levelStartX(lvX, lv, lvSlant);
    drawLevelMarks(fn, lvStartX, 53, lv, {
      light: "#FFF7D0",
      dark: "#B47A1E",
      stroke: BRAND.ink,
      strokeW: 2
    });

    slantedChamfer(fn, W - 122, 34, 56, 38, 10, 16, 10, 10, 16);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = makeGoldGrad(fn, W - 122, 34, W - 56, 72);
    fn.lineWidth = 3; fn.stroke();
    drawBrandMark(fn, W - 89, 53, 25, makeGoldGrad(fn, W - 102, 38, W - 76, 68));

    // Stepped Series Shoulder Tab
    const serTab = computeSeriesTab(fn, card.series, 404, 27);
    const tabX = 44, tabY = 626, tabW = serTab.tabW, tabH = 42;
    slantedChamfer(fn, tabX + 4, tabY + 4, tabW, tabH, 10, 10, 16, 0, 0);
    fn.fillStyle = "rgba(8,5,4,0.85)"; fn.fill();
    slantedChamfer(fn, tabX, tabY, tabW, tabH, 10, 10, 16, 0, 0);
    const tabBg = fn.createLinearGradient(tabX, tabY, tabX + tabW, tabY);
    tabBg.addColorStop(0, "#1D1410");
    tabBg.addColorStop(0.5, pal.alpha(0.65, 0.28));
    tabBg.addColorStop(1, "#140F0D");
    fn.fillStyle = tabBg; fn.fill();
    fn.strokeStyle = makeGoldGrad(fn, tabX, tabY, tabX + tabW, tabY + tabH);
    fn.lineWidth = 3.2; fn.stroke();

    drawStyledText(fn, card.series || "", tabX + 28, tabY + 21, {
      font: makeFont(700, serTab.fit.size, FONT_KO_SUB),
      scaleX: serTab.fit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.10,
      fill: "#FFF3CB",
      stroke: BRAND.ink,
      strokeW: 4
    });

    // Main Heavy Forged Black & Gold Nameplate (clean separation from UR seal!)
    const npX = 28, npY = 664, npW = 438, npH = 136, npSlant = 14;
    slantedChamfer(fn, npX + 6, npY + 7, npW, npH, npSlant, 10, 26, 14, 22);
    fn.fillStyle = "rgba(6,4,3,0.88)"; fn.fill();

    slantedChamfer(fn, npX, npY, npW, npH, npSlant, 10, 26, 14, 22);
    fn.fillStyle = goldFront; fn.fill();
    fn.strokeStyle = BRAND.ink; fn.lineWidth = 3.5; fn.stroke();

    slantedChamfer(fn, npX + 8, npY + 8, npW - 16, npH - 16, npSlant - 1.5, 8, 20, 10, 16);
    const obsGrad = fn.createLinearGradient(npX, npY, npX, npY + npH);
    obsGrad.addColorStop(0.0, "#241C18");
    obsGrad.addColorStop(0.4, "#110E0D");
    obsGrad.addColorStop(1.0, "#1E1510");
    fn.fillStyle = obsGrad; fn.fill();

    slantedChamfer(fn, npX + 12, npY + 12, npW - 24, npH - 24, npSlant - 2.2, 6, 16, 8, 14);
    fn.strokeStyle = "rgba(235,190,88,0.45)";
    fn.lineWidth = 1.4; fn.stroke();

    const nameStr = card.name || "";
    const targetNameSize = Array.from(nameStr).length <= 3 ? 70 : 66;
    const nameFit = fitText(fn, nameStr, npW - 50, 900, targetNameSize, 38, FONT_KO_DISPLAY);
    const goldNameGrad = fn.createLinearGradient(0, npY + 22, 0, npY + 114);
    goldNameGrad.addColorStop(0.00, "#FFFCE0");
    goldNameGrad.addColorStop(0.26, "#F7D26B");
    goldNameGrad.addColorStop(0.50, "#B07516");
    goldNameGrad.addColorStop(0.75, "#FFE999");
    goldNameGrad.addColorStop(1.00, "#8B580E");
    drawStyledText(fn, nameStr, npX + 34, npY + 70, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.10,
      fill: goldNameGrad,
      stroke: "#120B06",
      strokeW: 9.5,
      innerStroke: "#FFF4C4",
      innerStrokeW: 1.8,
      shadowColor: "#402405",
      shadowDx: 4.5,
      shadowDy: 5
    });

    // Heavy Sculpted Octagonal UR Emblem (clean separation from nameplate!)
    const tmCx = 550, tmCy = 732;
    regularPoly(fn, tmCx + 4, tmCy + 5, 56, 62, 8, Math.PI / 8);
    fn.fillStyle = "rgba(6,4,3,0.88)"; fn.fill();

    regularPoly(fn, tmCx, tmCy, 56, 62, 8, Math.PI / 8);
    fn.fillStyle = makeGoldGrad(fn, tmCx - 56, tmCy - 62, tmCx + 56, tmCy + 62);
    fn.fill();
    fn.strokeStyle = BRAND.ink; fn.lineWidth = 3.8; fn.stroke();

    regularPoly(fn, tmCx, tmCy, 46, 52, 8, Math.PI / 8);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = "#F7DC84"; fn.lineWidth = 1.6; fn.stroke();

    fn.fillStyle = BRAND.vermilion;
    polyPath(fn, [[tmCx, tmCy - 45], [tmCx + 11, tmCy - 35], [tmCx, tmCy - 25], [tmCx - 11, tmCy - 35]]);
    fn.fill();
    fn.strokeStyle = "#FFF2BE"; fn.lineWidth = 1.5; fn.stroke();

    drawStyledText(fn, "UR", tmCx, tmCy + 11, {
      font: makeFont(400, 56, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: makeGoldGrad(fn, tmCx, tmCy - 24, tmCx, tmCy + 42),
      stroke: "#2A1704",
      strokeW: 3
    });

    chamferRect(fn, 28, 814, W - 56, 40, 10);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = makeGoldGrad(fn, 28, 814, W - 28, 854);
    fn.lineWidth = 2.6; fn.stroke();
    drawFooterLine(fn, card, 834, {
      leftX: 46,
      rightX: W - 46,
      size: 20,
      numFill: "#FFEBA8",
      dateFill: "#DFC88E",
      brandFill: "#F2CE6D"
    });

    // --- MASK ---
    const r = mask.r.ctx;
    r.fillStyle = gray(232); r.fillRect(0, 0, W, H);
    for (let i = 0; i < 36; i++) {
      const a = (i / 36) * Math.PI * 2;
      r.strokeStyle = gray(i % 2 === 0 ? 255 : 185);
      r.lineWidth = 10;
      r.beginPath(); r.moveTo(radCx, radCy);
      r.lineTo(radCx + Math.cos(a) * 620, radCy + Math.sin(a) * 620);
      r.stroke();
    }
    if (cutImg) maskSubjectAttenuation(r, cutImg, "ur", 0.72);
    slantedChamfer(r, npX + 8, npY + 8, npW - 16, npH - 16, npSlant - 1.5, 8, 20, 10, 16);
    r.fillStyle = gray(28); r.fill();
    drawStyledText(r, nameStr, npX + 34, npY + 70, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.10,
      fill: gray(195)
    });
    chamferRect(r, 28, 814, W - 56, 40, 10);
    r.fillStyle = gray(20); r.fill();

    const g = mask.g.ctx;
    for (let i = 0; i < 96; i++) {
      const a = (i / 96) * Math.PI * 2;
      g.strokeStyle = gray(i % 2 === 0 ? 198 : 66);
      g.lineWidth = i % 4 === 0 ? 3.2 : 2.0;
      g.beginPath();
      g.moveTo(radCx + Math.cos(a) * 28, radCy + Math.sin(a) * 28);
      g.lineTo(radCx + Math.cos(a) * 640, radCy + Math.sin(a) * 640);
      g.stroke();
    }
    g.lineWidth = 2.0;
    for (let rad = 52; rad <= 560; rad += 28) {
      g.strokeStyle = gray(rad % 56 === 0 ? 184 : 80, 0.72);
      g.beginPath(); g.arc(radCx, radCy, rad, 0, Math.PI * 2); g.stroke();
    }
    if (cutHalo) {
      g.beginPath(); g.arc(radCx, radCy, 254, 0, Math.PI * 2);
      g.strokeStyle = gray(232); g.lineWidth = 16; g.stroke();
    }

    drawHeavyURSide(g, 1, "g");
    drawHeavyURSide(g, -1, "g");
    for (const [cx, cy, sx, sy] of [[0, 0, 1, 1], [W, 0, -1, 1], [0, H, 1, -1], [W, H, -1, -1]]) {
      drawURCorner(g, cx, cy, sx, sy, "g");
    }

    slantedChamfer(g, tabX, tabY, tabW, tabH, 10, 10, 16, 0, 0);
    g.strokeStyle = gray(228); g.lineWidth = 4; g.stroke();
    slantedChamfer(g, npX, npY, npW, npH, npSlant, 10, 26, 14, 22);
    g.fillStyle = gray(145); g.fill();
    g.strokeStyle = gray(238); g.lineWidth = 8; g.stroke();
    drawStyledText(g, nameStr, npX + 34, npY + 70, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.10,
      fill: gray(245),
      stroke: gray(50),
      strokeW: 7
    });
    regularPoly(g, tmCx, tmCy, 56, 62, 8, Math.PI / 8);
    g.fillStyle = gray(142); g.fill();
    g.strokeStyle = gray(238); g.lineWidth = 8; g.stroke();
    drawStyledText(g, "UR", tmCx, tmCy + 11, {
      font: makeFont(400, 56, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: gray(244)
    });

    const b = mask.b.ctx;
    if (cutHalo) {
      b.beginPath(); b.arc(radCx, radCy, 254, 0, Math.PI * 2);
      b.strokeStyle = gray(255); b.lineWidth = 16; b.stroke();
    }

    drawHeavyURSide(b, 1, "b");
    drawHeavyURSide(b, -1, "b");
    for (const [cx, cy, sx, sy] of [[0, 0, 1, 1], [W, 0, -1, 1], [0, H, 1, -1], [W, H, -1, -1]]) {
      drawURCorner(b, cx, cy, sx, sy, "b");
    }

    slantedChamfer(b, tabX, tabY, tabW, tabH, 10, 10, 16, 0, 0);
    b.strokeStyle = gray(255); b.lineWidth = 4; b.stroke();
    slantedChamfer(b, npX, npY, npW, npH, npSlant, 10, 26, 14, 22);
    b.fillStyle = gray(255); b.fill();
    slantedChamfer(b, npX + 8, npY + 8, npW - 16, npH - 16, npSlant - 1.5, 8, 20, 10, 16);
    b.fillStyle = gray(55); b.fill();
    drawStyledText(b, nameStr, npX + 34, npY + 70, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "left",
      baseline: "middle",
      skew: 0.10,
      fill: gray(255)
    });
    regularPoly(b, tmCx, tmCy, 56, 62, 8, Math.PI / 8);
    b.fillStyle = gray(255); b.fill();
    regularPoly(b, tmCx, tmCy, 46, 52, 8, Math.PI / 8);
    b.fillStyle = gray(55); b.fill();
    drawStyledText(b, "UR", tmCx, tmCy + 11, {
      font: makeFont(400, 56, FONT_LATIN_BOLD),
      align: "center",
      baseline: "middle",
      fill: gray(255)
    });
    drawBrandMark(b, W - 89, 53, 25, gray(255));
    drawLevelMask(mask, lvStartX, 53, lv, { g: 228, b: 255, r: 220 });

    return {
      bg: bgL.canvas,
      frame: frL.canvas,
      subject: sbL.canvas,
      front: fnL.canvas,
      mask: mask.finish()
    };
  }

  // =========================================================================
  // TIER 6: LR — Its Own Layout: Pearl & Gold Relief Architecture Around Art,
  //              Large Name Lettering, Full Etched Surface, Stamped Serial
  // =========================================================================
  function lrArchSubpath(ctx, inset) {
    const xL = 32 + inset;
    const xR = W - 32 - inset;
    const yTop = 58 + inset;
    const yShoulder = 202 + inset * 0.5;
    const yBot = 674 - inset * 0.4;
    ctx.moveTo(W / 2, yTop);
    ctx.quadraticCurveTo(xR - 54, yTop + 18, xR, yShoulder);
    ctx.lineTo(xR, yBot);
    ctx.lineTo(xL, yBot);
    ctx.lineTo(xL, yShoulder);
    ctx.quadraticCurveTo(xL + 54, yTop + 18, W / 2, yTop);
    ctx.closePath();
  }

  function lrArchPath(ctx, inset) {
    ctx.beginPath();
    lrArchSubpath(ctx, inset);
  }

  function composeLR(card, images, scale) {
    const pal = derivePalette(card.tint);
    const bgL = makeCanvas(scale);
    const frL = makeCanvas(scale);
    const sbL = makeCanvas(scale);
    const fnL = makeCanvas(scale);
    const mask = new MaskBuilder(scale);

    // --- BG ---
    const bg = bgL.ctx;
    bg.fillStyle = "#141322";
    bg.fillRect(0, 0, W, H);
    drawImageCover(bg, images[card.art], 0, 0, W, H, 0.5, 0.5);

    // --- FRAME (BEHIND SUBJECT: Sculpted Pearl & Gold Cathedral Architecture + Celestial Astrolabe) ---
    const f = frL.ctx;
    const goldArch = makeGoldGrad(f, 0, 0, W, H);

    const haloCx = W / 2, haloCy = 268;
    f.save();
    for (const [rad, alpha, lw] of [[152, 0.28, 1.4], [176, 0.48, 2.6], [216, 0.24, 1.4], [248, 0.18, 1.2]]) {
      f.beginPath(); f.arc(haloCx, haloCy, rad, 0, Math.PI * 2);
      f.strokeStyle = `rgba(255,238,182,${alpha})`; f.lineWidth = lw; f.stroke();
    }
    for (let i = 0; i < 32; i++) {
      const a = (i / 32) * Math.PI * 2;
      const r0 = 152, r1 = i % 4 === 0 ? 190 : 170;
      f.strokeStyle = "rgba(255,240,192,0.38)";
      f.lineWidth = i % 4 === 0 ? 2.2 : 1.0;
      f.beginPath();
      f.moveTo(haloCx + Math.cos(a) * r0, haloCy + Math.sin(a) * r0);
      f.lineTo(haloCx + Math.cos(a) * r1, haloCy + Math.sin(a) * r1);
      f.stroke();
    }
    f.restore();

    f.save();
    f.beginPath(); f.rect(0, 0, W, H); lrArchSubpath(f, 0); f.clip("evenodd");

    const pearlGrad = f.createLinearGradient(0, 0, W, H);
    pearlGrad.addColorStop(0.00, "#FAF7F0");
    pearlGrad.addColorStop(0.28, "#EAE2D2");
    pearlGrad.addColorStop(0.55, "#F9F6EE");
    pearlGrad.addColorStop(0.82, "#DDD2BE");
    pearlGrad.addColorStop(1.00, "#F6F2E8");
    f.fillStyle = pearlGrad;
    f.fillRect(0, 0, W, H);

    f.strokeStyle = "rgba(182,138,52,0.30)";
    f.lineWidth = 1.4;
    for (let d = -H; d < W + H; d += 14) {
      f.beginPath(); f.moveTo(d, 0); f.lineTo(d + H, H); f.stroke();
      f.beginPath(); f.moveTo(d, H); f.lineTo(d + H, 0); f.stroke();
    }

    const spanTint = f.createLinearGradient(0, 0, 0, 215);
    spanTint.addColorStop(0, pal.alpha(0.24, 0.56));
    spanTint.addColorStop(1, pal.alpha(0.05, 0.56));
    f.fillStyle = spanTint;
    f.fillRect(0, 0, W, 215);

    for (const sx of [24, W - 24]) {
      for (const rad of [62, 86, 110]) {
        f.beginPath(); f.arc(sx, 24, rad, 0, Math.PI * 2);
        f.strokeStyle = rad === 86 ? "rgba(182,132,38,0.55)" : "rgba(255,244,205,0.65)";
        f.lineWidth = rad === 86 ? 2.2 : 1.3;
        f.stroke();
      }
    }
    f.restore();

    chamferRect(f, 11, 11, W - 22, H - 22, 18);
    f.strokeStyle = "#7D5412"; f.lineWidth = 7.5; f.stroke();
    f.strokeStyle = goldArch; f.lineWidth = 4.8; f.stroke();

    chamferRect(f, 19, 19, W - 38, H - 38, 14);
    f.strokeStyle = "#FFF5D0"; f.lineWidth = 1.6; f.stroke();

    for (const cx of [18, W - 27]) {
      f.fillStyle = goldArch;
      f.fillRect(cx, 188, 9, 486);
      f.strokeStyle = "#6F4A10"; f.lineWidth = 1.2;
      f.strokeRect(cx, 188, 9, 486);
      polyPath(f, [[cx + 4.5, 180], [cx + 12, 194], [cx + 4.5, 208], [cx - 3, 194]]);
      f.fillStyle = "#FFF2C0"; f.fill();
      f.strokeStyle = "#7D5412"; f.lineWidth = 1.5; f.stroke();
    }

    lrArchPath(f, -6);
    f.strokeStyle = "#6B470E"; f.lineWidth = 5; f.stroke();
    lrArchPath(f, -2);
    f.strokeStyle = goldArch; f.lineWidth = 9; f.stroke();
    lrArchPath(f, 4);
    f.strokeStyle = "#FFF9DC"; f.lineWidth = 2.2; f.stroke();

    // Top Center Cathedral Keystone Crest (elevated cleanly above crown!)
    polyPath(f, [[W / 2, 11], [W / 2 + 28, 31], [W / 2, 51], [W / 2 - 28, 31]]);
    f.fillStyle = goldArch; f.fill();
    f.strokeStyle = "#5F3E0A"; f.lineWidth = 2.2; f.stroke();
    polyPath(f, [[W / 2, 20], [W / 2 + 13, 31], [W / 2, 42], [W / 2 - 13, 31]]);
    f.fillStyle = pal.vivid; f.fill();
    f.strokeStyle = "#FFF4C8"; f.lineWidth = 1.2; f.stroke();

    // --- SUBJECT ---
    const cutImg = card.cut ? images[card.cut] : null;
    drawSubjectLayer(sbL.ctx, cutImg, "lr");

    // --- FRONT ---
    const fn = fnL.ctx;
    const goldFn = makeGoldGrad(fn, 0, 640, W, 880);
    // Compact level strip nestled strictly inside the top-left pearl spandrel (zero arch overlap!)
    const lv = levelLayout(card.level, true);
    const lvX = 24, lvY = 23, lvH = 34;
    chamferRect(fn, lvX, lvY, lv.boxW, lvH, 8, 8, 18, 8);
    fn.fillStyle = "rgba(20,17,15,0.90)"; fn.fill();
    fn.strokeStyle = makeGoldGrad(fn, lvX, lvY, lvX + lv.boxW, lvY + lvH);
    fn.lineWidth = 2.4; fn.stroke();
    const lvStartX = levelStartX(lvX, lv, 0);
    drawLevelMarks(fn, lvStartX, lvY + lvH / 2, lv, {
      light: "#FFF8D8",
      dark: "#B47A1E",
      stroke: BRAND.ink,
      strokeW: 1.6
    });

    // Top-right spandrel Brand Crest matching left spandrel symmetry
    chamferRect(fn, W - 80, lvY, 56, lvH, 8, 8, 8, 18);
    fn.fillStyle = "rgba(20,17,15,0.90)"; fn.fill();
    fn.strokeStyle = makeGoldGrad(fn, W - 80, lvY, W - 24, lvY + lvH);
    fn.lineWidth = 2.4; fn.stroke();
    drawBrandMark(fn, W - 52, lvY + lvH / 2, 23, "#FFEBA3");

    // Lower Pearl & Gold Architectural Pedestal
    const pedY = 668;
    const pedPts = [
      [20, pedY + 18], [130, pedY + 18], [164, pedY - 8],
      [W - 164, pedY - 8], [W - 130, pedY + 18], [W - 20, pedY + 18],
      [W - 20, H - 20], [20, H - 20]
    ];
    const pedGrad = fn.createLinearGradient(0, pedY, 0, H);
    pedGrad.addColorStop(0.00, "rgba(251,248,242,0.95)");
    pedGrad.addColorStop(0.22, "#F4EFE4");
    pedGrad.addColorStop(0.68, "#E8DFCD");
    pedGrad.addColorStop(1.00, "#F7F3EA");

    polyPath(fn, pedPts);
    fn.fillStyle = pedGrad; fn.fill();

    fn.save();
    polyPath(fn, pedPts); fn.clip();
    const glow = fn.createRadialGradient(W / 2, pedY + 74, 20, W / 2, pedY + 74, 290);
    glow.addColorStop(0, "rgba(255,244,205,0.68)");
    glow.addColorStop(1, "rgba(255,244,205,0)");
    fn.fillStyle = glow;
    fn.fillRect(20, pedY - 10, W - 40, H - pedY);

    fn.strokeStyle = "rgba(182,138,52,0.20)";
    fn.lineWidth = 1.2;
    for (let y = pedY; y < H; y += 8) {
      fn.beginPath(); fn.moveTo(20, y); fn.lineTo(W - 20, y); fn.stroke();
    }
    fn.restore();

    polyPath(fn, pedPts);
    fn.strokeStyle = "#6B470E"; fn.lineWidth = 7; fn.stroke();
    fn.strokeStyle = goldFn; fn.lineWidth = 4.2; fn.stroke();

    // Centered Series Cartouche Ribbon
    const ribW = 286, ribH = 36, ribX = (W - ribW) / 2, ribY = pedY - 16;
    chamferRect(fn, ribX, ribY, ribW, ribH, 12);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = goldFn; fn.lineWidth = 2.8; fn.stroke();
    for (const dx of [ribX - 18, ribX + ribW + 18]) {
      fn.fillStyle = goldFn;
      polyPath(fn, [[dx, ribY + ribH / 2 - 8], [dx + 9, ribY + ribH / 2], [dx, ribY + ribH / 2 + 8], [dx - 9, ribY + ribH / 2]]);
      fn.fill();
      fn.strokeStyle = "#6B470E"; fn.lineWidth = 1.2; fn.stroke();
    }

    const serFit = fitText(fn, card.series || "", ribW - 32, 700, 26, 20, FONT_KO_SUB);
    drawStyledText(fn, card.series || "", W / 2, ribY + ribH / 2 + 1, {
      font: makeFont(700, serFit.size, FONT_KO_SUB),
      scaleX: serFit.scaleX,
      align: "center",
      baseline: "middle",
      fill: "#FFF5D6"
    });

    // LARGE MONUMENTAL CARVED GOLD NAME LETTERING (centered, 76u!)
    const nameStr = card.name || "";
    const nameFit = fitText(fn, nameStr, W - 116, 900, 76, 44, FONT_KO_DISPLAY, 2);
    const nameHalf = nameFit.width * nameFit.scaleX * 0.5;
    if (W / 2 - nameHalf > 64) {
      fn.strokeStyle = "#B88628"; fn.lineWidth = 2;
      fn.beginPath();
      fn.moveTo(44, pedY + 74); fn.lineTo(W / 2 - nameHalf - 20, pedY + 74);
      fn.moveTo(W / 2 + nameHalf + 20, pedY + 74); fn.lineTo(W - 44, pedY + 74);
      fn.stroke();
    }

    const lrNameGrad = fn.createLinearGradient(0, pedY + 32, 0, pedY + 120);
    lrNameGrad.addColorStop(0.00, "#FFFDF0");
    lrNameGrad.addColorStop(0.28, "#F8D77B");
    lrNameGrad.addColorStop(0.54, "#B57D1E");
    lrNameGrad.addColorStop(0.80, "#FFECA8");
    lrNameGrad.addColorStop(1.00, "#8B5B10");
    drawStyledText(fn, nameStr, W / 2, pedY + 74, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "center",
      baseline: "middle",
      skew: 0.04,
      fill: lrNameGrad,
      stroke: BRAND.ink,
      strokeW: 10,
      innerStroke: "#FFF8DC",
      innerStrokeW: 2,
      shadowColor: "rgba(92,61,11,0.58)",
      shadowDx: 3,
      shadowDy: 4.5,
      letterSpacing: 2
    });

    fn.strokeStyle = "#B8872C"; fn.lineWidth = 1.8;
    fn.beginPath(); fn.moveTo(40, 792); fn.lineTo(W - 40, 792); fn.stroke();

    // LEFT ANCHOR: Hot-Foil Stamped Limited Serial Plaque (crisp Pretendard 800 so LK01-150 is razor-clear at 160px!)
    const serBoxX = 36, serBoxY = 801, serBoxW = 208, serBoxH = 48;
    chamferRect(fn, serBoxX, serBoxY, serBoxW, serBoxH, 9);
    fn.fillStyle = BRAND.ink; fn.fill();
    fn.strokeStyle = goldFn; fn.lineWidth = 2.8; fn.stroke();
    chamferRect(fn, serBoxX + 4, serBoxY + 4, serBoxW - 8, serBoxH - 8, 6);
    fn.strokeStyle = "rgba(255,235,168,0.48)"; fn.lineWidth = 1; fn.stroke();
    for (const [rx, ry] of [
      [serBoxX + 10, serBoxY + 10], [serBoxX + serBoxW - 10, serBoxY + 10],
      [serBoxX + 10, serBoxY + serBoxH - 10], [serBoxX + serBoxW - 10, serBoxY + serBoxH - 10]
    ]) {
      fn.fillStyle = "#F5D06F";
      fn.beginPath(); fn.arc(rx, ry, 2.2, 0, Math.PI * 2); fn.fill();
    }

    const serialStr = formatSerial(card);
    const serialFit = fitText(fn, serialStr, serBoxW - 30, 800, 22, 18, FONT_KO_SUB, 1.4);
    drawStyledText(fn, serialStr, serBoxX + serBoxW / 2, serBoxY + serBoxH / 2 + 1, {
      font: makeFont(800, serialFit.size, FONT_KO_SUB),
      scaleX: serialFit.scaleX,
      align: "center",
      baseline: "middle",
      fill: makeGoldGrad(fn, serBoxX, serBoxY + 8, serBoxX, serBoxY + 40),
      letterSpacing: 1.4
    });

    // CENTER ANCHOR: First-draw date + LAKOMICS
    const firstStr = card.first ? String(card.first).trim() : "";
    const centerInfoX = 358;
    drawStyledText(fn, firstStr, centerInfoX, 814, {
      font: makeFont(700, 19, FONT_KO_SUB),
      align: "center",
      baseline: "middle",
      fill: BRAND.ink,
      letterSpacing: 0.7
    });
    drawStyledText(fn, BRAND.word, centerInfoX, 838, {
      font: makeFont(800, 18, FONT_SERIF),
      align: "center",
      baseline: "middle",
      fill: "#7D5412",
      letterSpacing: 2.5
    });

    // RIGHT ANCHOR: Sculpted LR Gold & Vermilion Seal
    const lrX = W - 156, lrY = 799, lrW = 120, lrH = 52;
    chamferRect(fn, lrX, lrY, lrW, lrH, 13);
    fn.fillStyle = makeGoldGrad(fn, lrX, lrY, lrX + lrW, lrY + lrH);
    fn.fill();
    fn.strokeStyle = BRAND.ink; fn.lineWidth = 2.8; fn.stroke();

    chamferRect(fn, lrX + 5, lrY + 5, lrW - 10, lrH - 10, 9);
    const sealGlow = fn.createLinearGradient(lrX, lrY, lrX + lrW, lrY + lrH);
    sealGlow.addColorStop(0, BRAND.vermilion);
    sealGlow.addColorStop(1, "#7F1408");
    fn.fillStyle = sealGlow; fn.fill();
    fn.strokeStyle = "#FFF0B8"; fn.lineWidth = 1.2; fn.stroke();

    drawStyledText(fn, "LR", lrX + lrW / 2, lrY + lrH / 2 + 1, {
      font: makeFont(900, 36, FONT_SERIF),
      align: "center",
      baseline: "middle",
      fill: "#FFF8D8",
      stroke: "#3D0A04",
      strokeW: 3.2,
      letterSpacing: 3.5
    });

    // --- MASK ---
    const r = mask.r.ctx;
    r.fillStyle = gray(235); r.fillRect(0, 0, W, H);
    for (let rad = 56; rad <= 620; rad += 34) {
      r.strokeStyle = gray(rad % 68 === 0 ? 255 : 185);
      r.lineWidth = 9;
      r.beginPath(); r.arc(haloCx, haloCy, rad, 0, Math.PI * 2); r.stroke();
    }
    if (cutImg) maskSubjectAttenuation(r, cutImg, "lr", 0.72);
    r.save();
    r.beginPath(); r.rect(0, 0, W, H); lrArchSubpath(r, 0); r.clip("evenodd");
    r.fillStyle = gray(165); r.fillRect(0, 0, W, H);
    r.restore();

    polyPath(r, pedPts);
    r.fillStyle = gray(150); r.fill();
    drawStyledText(r, nameStr, W / 2, pedY + 74, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "center",
      baseline: "middle",
      skew: 0.04,
      fill: gray(240),
      letterSpacing: 2
    });
    chamferRect(r, serBoxX, serBoxY, serBoxW, serBoxH, 9);
    r.fillStyle = gray(25); r.fill();
    drawStyledText(r, serialStr, serBoxX + serBoxW / 2, serBoxY + serBoxH / 2 + 1, {
      font: makeFont(800, serialFit.size, FONT_KO_SUB),
      scaleX: serialFit.scaleX,
      align: "center",
      baseline: "middle",
      fill: gray(225),
      letterSpacing: 1.4
    });

    // G channel: FULL ETCHED SURFACE
    const g = mask.g.ctx;
    g.lineWidth = 2.2;
    for (let rad = 40; rad <= 620; rad += 13) {
      g.strokeStyle = gray(rad % 26 === 0 ? 190 : 70);
      g.beginPath();
      const steps = 128;
      const amp = 4.5 + (rad > 200 ? 3.5 : 0);
      const lobes = rad > 240 ? 24 : 16;
      for (let i = 0; i <= steps; i++) {
        const t = (i / steps) * Math.PI * 2;
        const rr = rad + Math.sin(t * lobes + rad * 0.05) * amp;
        const px = haloCx + Math.cos(t) * rr;
        const py = haloCy + Math.sin(t) * rr;
        if (i === 0) g.moveTo(px, py); else g.lineTo(px, py);
      }
      g.closePath();
      g.stroke();
    }
    g.save();
    g.beginPath(); g.rect(0, 0, W, H); lrArchSubpath(g, 0); g.clip("evenodd");
    g.fillStyle = gray(138); g.fillRect(0, 0, W, H);
    g.lineWidth = 2.0;
    for (let d = -H; d < W + H; d += 12) {
      g.strokeStyle = gray(186);
      g.beginPath(); g.moveTo(d, 0); g.lineTo(d + H, H); g.stroke();
      g.strokeStyle = gray(74);
      g.beginPath(); g.moveTo(d, H); g.lineTo(d + H, 0); g.stroke();
    }
    g.restore();

    lrArchPath(g, -2);
    g.strokeStyle = gray(240); g.lineWidth = 11; g.stroke();
    lrArchPath(g, -8);
    g.strokeStyle = gray(54); g.lineWidth = 3.5; g.stroke();

    chamferRect(g, 11, 11, W - 22, H - 22, 18);
    g.strokeStyle = gray(232); g.lineWidth = 6.5; g.stroke();

    g.save();
    polyPath(g, pedPts);
    g.fillStyle = gray(148); g.fill();
    g.clip();
    for (let y = pedY; y < H; y += 7) {
      g.strokeStyle = gray(y % 14 === 0 ? 176 : 110);
      g.lineWidth = 1.8;
      g.beginPath(); g.moveTo(20, y); g.lineTo(W - 20, y); g.stroke();
    }
    g.restore();
    polyPath(g, pedPts);
    g.strokeStyle = gray(238); g.lineWidth = 7; g.stroke();

    drawStyledText(g, nameStr, W / 2, pedY + 74, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "center",
      baseline: "middle",
      skew: 0.04,
      fill: gray(248),
      stroke: gray(48),
      strokeW: 7,
      letterSpacing: 2
    });

    chamferRect(g, serBoxX, serBoxY, serBoxW, serBoxH, 9);
    g.fillStyle = gray(82); g.fill();
    g.strokeStyle = gray(230); g.lineWidth = 4.5; g.stroke();
    drawStyledText(g, serialStr, serBoxX + serBoxW / 2, serBoxY + serBoxH / 2 + 1, {
      font: makeFont(800, serialFit.size, FONT_KO_SUB),
      scaleX: serialFit.scaleX,
      align: "center",
      baseline: "middle",
      fill: gray(242),
      letterSpacing: 1.4
    });

    chamferRect(g, lrX, lrY, lrW, lrH, 13);
    g.fillStyle = gray(176); g.fill();
    g.strokeStyle = gray(240); g.lineWidth = 5; g.stroke();
    drawStyledText(g, "LR", lrX + lrW / 2, lrY + lrH / 2 + 1, {
      font: makeFont(900, 36, FONT_SERIF),
      align: "center",
      baseline: "middle",
      fill: gray(248),
      letterSpacing: 3.5
    });

    // B channel: 145 satin pearl + 255 mirror gold
    const b = mask.b.ctx;
    b.save();
    b.beginPath(); b.rect(0, 0, W, H); lrArchSubpath(b, 0); b.clip("evenodd");
    b.fillStyle = gray(145); b.fillRect(0, 0, W, H);
    b.restore();

    polyPath(b, pedPts);
    b.fillStyle = gray(138); b.fill();
    b.strokeStyle = gray(255); b.lineWidth = 7; b.stroke();

    lrArchPath(b, -2);
    b.strokeStyle = gray(255); b.lineWidth = 10; b.stroke();
    chamferRect(b, 11, 11, W - 22, H - 22, 18);
    b.strokeStyle = gray(255); b.lineWidth = 6.5; b.stroke();
    b.fillStyle = gray(255);
    b.fillRect(18, 188, 9, 486);
    b.fillRect(W - 27, 188, 9, 486);

    for (const rad of [152, 176, 216]) {
      b.beginPath(); b.arc(haloCx, haloCy, rad, 0, Math.PI * 2);
      b.strokeStyle = gray(210); b.lineWidth = 2.6; b.stroke();
    }

    drawStyledText(b, nameStr, W / 2, pedY + 74, {
      font: makeFont(900, nameFit.size, FONT_KO_DISPLAY),
      scaleX: nameFit.scaleX,
      align: "center",
      baseline: "middle",
      skew: 0.04,
      fill: gray(255),
      letterSpacing: 2
    });
    chamferRect(b, serBoxX, serBoxY, serBoxW, serBoxH, 9);
    b.fillStyle = gray(28); b.fill();
    b.strokeStyle = gray(255); b.lineWidth = 4.5; b.stroke();
    drawStyledText(b, serialStr, serBoxX + serBoxW / 2, serBoxY + serBoxH / 2 + 1, {
      font: makeFont(800, serialFit.size, FONT_KO_SUB),
      scaleX: serialFit.scaleX,
      align: "center",
      baseline: "middle",
      fill: gray(255),
      letterSpacing: 1.4
    });
    chamferRect(b, lrX, lrY, lrW, lrH, 13);
    b.strokeStyle = gray(255); b.lineWidth = 5.5; b.stroke();
    drawStyledText(b, "LR", lrX + lrW / 2, lrY + lrH / 2 + 1, {
      font: makeFont(900, 36, FONT_SERIF),
      align: "center",
      baseline: "middle",
      fill: gray(255),
      letterSpacing: 3.5
    });
    chamferRect(b, lvX, lvY, lv.boxW, lvH, 8, 8, 18, 8);
    b.fillStyle = gray(0); b.fill();
    b.strokeStyle = gray(255); b.lineWidth = 3; b.stroke();
    chamferRect(b, W - 80, lvY, 56, lvH, 8, 8, 8, 18);
    b.fillStyle = gray(0); b.fill();
    b.strokeStyle = gray(255); b.lineWidth = 3; b.stroke();
    drawBrandMark(b, W - 52, lvY + lvH / 2, 23, gray(255));
    drawLevelMask(mask, lvStartX, lvY + lvH / 2, lv, { g: 234, b: 255, r: 235 });

    return {
      bg: bgL.canvas,
      frame: frL.canvas,
      subject: sbL.canvas,
      front: fnL.canvas,
      mask: mask.finish()
    };
  }

  // =========================================================================
  // CARD BACK — 100% 180-deg Rotationally Symmetrical, Vermilion + Ink + Pearl
  //             Clean Pearl Peel Edge + Pure Brand Mark + LAKOMICS + Foil Mask
  // =========================================================================
  function back(scale) {
    const s = scale || 1.5;
    const colL = makeCanvas(s);
    const mask = new MaskBuilder(s);
    const c = colL.ctx;
    const cx = W / 2, cy = H / 2;

    // 1. Clean Pearl Outer Edge (seen clearly while peeling!)
    c.fillStyle = BRAND.pearl;
    c.fillRect(0, 0, W, H);
    drawPaperGrain(c, W, H, 701, 0.022);

    const m = 24;
    chamferRect(c, m, m, W - m * 2, H - m * 2, 18);
    c.fillStyle = BRAND.ink;
    c.fill();

    // 2. Bold Vermilion Field with 180-deg Symmetric Ink & Pearl Pattern
    const vIn = 32;
    c.save();
    chamferRect(c, vIn, vIn, W - vIn * 2, H - vIn * 2, 14);
    const vGrad = c.createRadialGradient(cx, cy, 40, cx, cy, 490);
    vGrad.addColorStop(0.0, "#F5462D");
    vGrad.addColorStop(0.55, BRAND.vermilion);
    vGrad.addColorStop(1.0, "#BB210E");
    c.fillStyle = vGrad;
    c.fill();
    c.clip();

    for (let i = 0; i < 64; i++) {
      const a = (i / 64) * Math.PI * 2;
      c.strokeStyle = i % 4 === 0 ? "rgba(241,238,232,0.24)" : "rgba(20,17,15,0.22)";
      c.lineWidth = i % 4 === 0 ? 1.8 : 1.2;
      c.beginPath();
      c.moveTo(cx + Math.cos(a) * 140, cy + Math.sin(a) * 140);
      c.lineTo(cx + Math.cos(a) * 560, cy + Math.sin(a) * 560);
      c.stroke();
    }

    c.strokeStyle = "rgba(20,17,15,0.19)";
    c.lineWidth = 1.6;
    const step = 44;
    for (let k = -16; k <= 16; k++) {
      const off = k * step;
      c.beginPath(); c.moveTo(cx + off - 500, cy - 500); c.lineTo(cx + off + 500, cy + 500); c.stroke();
      c.beginPath(); c.moveTo(cx + off + 500, cy - 500); c.lineTo(cx + off - 500, cy + 500); c.stroke();
    }

    c.lineWidth = 1.6;
    for (const [baseR, amp, col] of [
      [196, 12, "rgba(241,238,232,0.42)"],
      [212, 12, "rgba(20,17,15,0.42)"]
    ]) {
      c.strokeStyle = col;
      c.beginPath();
      const steps = 160;
      for (let i = 0; i <= steps; i++) {
        const t = (i / steps) * Math.PI * 2;
        const rr = baseR + Math.sin(t * 24) * amp;
        const px = cx + Math.cos(t) * rr;
        const py = cy + Math.sin(t) * rr;
        if (i === 0) c.moveTo(px, py); else c.lineTo(px, py);
      }
      c.closePath();
      c.stroke();
    }

    for (const [rw, rh, ch, col, lw] of [
      [480, 712, 48, "rgba(20,17,15,0.58)", 4],
      [464, 696, 44, BRAND.pearl, 2.2],
      [392, 574, 86, "rgba(20,17,15,0.46)", 3],
      [376, 558, 82, "rgba(241,238,232,0.55)", 1.5]
    ]) {
      chamferRect(c, cx - rw / 2, cy - rh / 2, rw, rh, ch);
      c.strokeStyle = col; c.lineWidth = lw; c.stroke();
    }

    c.strokeStyle = BRAND.ink; c.lineWidth = 12;
    c.beginPath(); c.moveTo(cx, vIn); c.lineTo(cx, H - vIn); c.stroke();
    c.strokeStyle = BRAND.pearl; c.lineWidth = 3;
    c.beginPath(); c.moveTo(cx, vIn); c.lineTo(cx, H - vIn); c.stroke();

    c.strokeStyle = "rgba(20,17,15,0.58)"; c.lineWidth = 8;
    c.beginPath(); c.moveTo(vIn, cy); c.lineTo(W - vIn, cy); c.stroke();
    c.strokeStyle = BRAND.pearl; c.lineWidth = 2;
    c.beginPath(); c.moveTo(vIn, cy); c.lineTo(W - vIn, cy); c.stroke();

    c.restore();

    // 3. End-Symmetric Corners & LAKOMICS Banners (0° and 180°)
    const drawHalfColor = (ctx) => {
      for (const side of [1, -1]) {
        ctx.save();
        if (side < 0) { ctx.translate(W, 0); ctx.scale(-1, 1); }
        polyPath(ctx, [[32, 32], [134, 32], [110, 56], [56, 56], [56, 110], [32, 134]]);
        ctx.fillStyle = BRAND.ink; ctx.fill();
        ctx.strokeStyle = BRAND.pearl; ctx.lineWidth = 2.6; ctx.stroke();

        ctx.fillStyle = BRAND.vermilion;
        polyPath(ctx, [[46, 46], [68, 46], [46, 68]]); ctx.fill();
        ctx.restore();
      }

      const bW = 348, bH = 62, bX = (W - bW) / 2, bY = 74;
      chamferRect(ctx, bX - 5, bY - 5, bW + 10, bH + 10, 18);
      ctx.fillStyle = BRAND.pearl; ctx.fill();
      chamferRect(ctx, bX, bY, bW, bH, 15);
      ctx.fillStyle = BRAND.ink; ctx.fill();
      chamferRect(ctx, bX + 6, bY + 6, bW - 12, bH - 12, 11);
      ctx.strokeStyle = "rgba(241,238,232,0.36)"; ctx.lineWidth = 1.2; ctx.stroke();

      for (const dx of [bX + 26, bX + bW - 26]) {
        ctx.fillStyle = BRAND.vermilion;
        polyPath(ctx, [[dx, bY + bH / 2 - 7], [dx + 7, bY + bH / 2], [dx, bY + bH / 2 + 7], [dx - 7, bY + bH / 2]]);
        ctx.fill();
      }

      drawStyledText(ctx, BRAND.word, cx, bY + bH / 2 + 2, {
        font: makeFont(800, 34, FONT_SERIF),
        align: "center",
        baseline: "middle",
        fill: BRAND.pearlBright,
        letterSpacing: 5.5
      });

      polyPath(ctx, [[cx - 46, 152], [cx + 46, 152], [cx, 194]]);
      ctx.fillStyle = BRAND.ink; ctx.fill();
      ctx.strokeStyle = BRAND.pearl; ctx.lineWidth = 2.5; ctx.stroke();

      polyPath(ctx, [[cx - 22, 160], [cx + 22, 160], [cx, 180]]);
      ctx.fillStyle = BRAND.vermilion; ctx.fill();
    };

    drawHalfColor(c);
    c.save(); c.translate(W, H); c.rotate(Math.PI); drawHalfColor(c); c.restore();

    // 4. Central 180-deg Symmetric Medallion & Pure 3-Spine Brand Mark
    c.save();
    c.translate(cx, cy); c.rotate(Math.PI / 4);
    chamferRect(c, -158, -158, 316, 316, 26);
    c.fillStyle = BRAND.ink; c.fill();
    c.strokeStyle = BRAND.pearl; c.lineWidth = 5; c.stroke();
    chamferRect(c, -142, -142, 284, 284, 20);
    c.strokeStyle = BRAND.vermilion; c.lineWidth = 3; c.stroke();
    c.restore();

    c.beginPath(); c.arc(cx, cy, 134, 0, Math.PI * 2);
    c.fillStyle = BRAND.pearl; c.fill();
    c.beginPath(); c.arc(cx, cy, 124, 0, Math.PI * 2);
    c.fillStyle = BRAND.ink; c.fill();
    c.beginPath(); c.arc(cx, cy, 112, 0, Math.PI * 2);
    c.strokeStyle = BRAND.vermilion; c.lineWidth = 3.5; c.stroke();

    drawBrandMark(c, cx, cy, 154, null, BRAND.vermilion, 9);
    drawBrandMark(c, cx, cy, 154, BRAND.pearlBright, BRAND.ink, 3);

    // --- BACK MASK ---
    const r = mask.r.ctx;
    chamferRect(r, vIn, vIn, W - vIn * 2, H - vIn * 2, 14);
    r.fillStyle = gray(196); r.fill();
    r.save();
    chamferRect(r, vIn, vIn, W - vIn * 2, H - vIn * 2, 14);
    r.clip();
    for (let i = 0; i < 32; i++) {
      const a = (i / 32) * Math.PI * 2;
      r.strokeStyle = gray(i % 2 === 0 ? 248 : 155);
      r.lineWidth = 10;
      r.beginPath(); r.moveTo(cx, cy);
      r.lineTo(cx + Math.cos(a) * 560, cy + Math.sin(a) * 560);
      r.stroke();
    }
    r.restore();

    const drawHalfMaskR = (ctx) => {
      chamferRect(ctx, (W - 348) / 2, 74, 348, 62, 15);
      ctx.fillStyle = gray(25); ctx.fill();
      drawStyledText(ctx, BRAND.word, cx, 74 + 33, {
        font: makeFont(800, 34, FONT_SERIF),
        align: "center",
        baseline: "middle",
        fill: gray(222),
        letterSpacing: 5.5
      });
    };
    drawHalfMaskR(r);
    r.save(); r.translate(W, H); r.rotate(Math.PI); drawHalfMaskR(r); r.restore();

    r.beginPath(); r.arc(cx, cy, 124, 0, Math.PI * 2);
    r.fillStyle = gray(32); r.fill();
    drawBrandMark(r, cx, cy, 154, gray(240));

    const g = mask.g.ctx;
    g.save();
    chamferRect(g, vIn, vIn, W - vIn * 2, H - vIn * 2, 14);
    g.clip();
    for (let i = 0; i < 64; i++) {
      const a = (i / 64) * Math.PI * 2;
      g.strokeStyle = gray(i % 2 === 0 ? 186 : 72);
      g.lineWidth = 2.2;
      g.beginPath();
      g.moveTo(cx + Math.cos(a) * 130, cy + Math.sin(a) * 130);
      g.lineTo(cx + Math.cos(a) * 560, cy + Math.sin(a) * 560);
      g.stroke();
    }
    for (let rad = 148; rad <= 460; rad += 18) {
      g.strokeStyle = gray(rad % 36 === 0 ? 182 : 78);
      g.lineWidth = 2.2;
      g.beginPath();
      const steps = 144;
      for (let i = 0; i <= steps; i++) {
        const t = (i / steps) * Math.PI * 2;
        const rr = rad + Math.sin(t * 24) * 5;
        const px = cx + Math.cos(t) * rr;
        const py = cy + Math.sin(t) * rr;
        if (i === 0) g.moveTo(px, py); else g.lineTo(px, py);
      }
      g.closePath();
      g.stroke();
    }
    g.restore();

    chamferRect(g, m, m, W - m * 2, H - m * 2, 18);
    g.strokeStyle = gray(208); g.lineWidth = 6; g.stroke();

    const drawHalfMaskGB = (gCtx, bCtx) => {
      const bW = 348, bH = 62, bX = (W - bW) / 2, bY = 74;
      chamferRect(gCtx, bX - 5, bY - 5, bW + 10, bH + 10, 18);
      gCtx.fillStyle = gray(142); gCtx.fill();
      gCtx.strokeStyle = gray(226); gCtx.lineWidth = 6; gCtx.stroke();
      drawStyledText(gCtx, BRAND.word, cx, bY + bH / 2 + 2, {
        font: makeFont(800, 34, FONT_SERIF),
        align: "center",
        baseline: "middle",
        fill: gray(238),
        letterSpacing: 5.5
      });

      chamferRect(bCtx, bX - 5, bY - 5, bW + 10, bH + 10, 18);
      bCtx.strokeStyle = gray(255); bCtx.lineWidth = 6; bCtx.stroke();
      drawStyledText(bCtx, BRAND.word, cx, bY + bH / 2 + 2, {
        font: makeFont(800, 34, FONT_SERIF),
        align: "center",
        baseline: "middle",
        fill: gray(255),
        letterSpacing: 5.5
      });
    };
    drawHalfMaskGB(g, mask.b.ctx);
    g.save(); g.translate(W, H); g.rotate(Math.PI);
    mask.b.ctx.save(); mask.b.ctx.translate(W, H); mask.b.ctx.rotate(Math.PI);
    drawHalfMaskGB(g, mask.b.ctx);
    g.restore(); mask.b.ctx.restore();

    g.save();
    g.translate(cx, cy); g.rotate(Math.PI / 4);
    chamferRect(g, -158, -158, 316, 316, 26);
    g.fillStyle = gray(142); g.fill();
    g.strokeStyle = gray(230); g.lineWidth = 7; g.stroke();
    g.restore();

    g.beginPath(); g.arc(cx, cy, 134, 0, Math.PI * 2);
    g.strokeStyle = gray(230); g.lineWidth = 8; g.stroke();
    drawBrandMark(g, cx, cy, 154, gray(248), gray(56), 5);

    const b = mask.b.ctx;
    b.save();
    b.translate(cx, cy); b.rotate(Math.PI / 4);
    chamferRect(b, -158, -158, 316, 316, 26);
    b.strokeStyle = gray(255); b.lineWidth = 7; b.stroke();
    b.restore();
    b.beginPath(); b.arc(cx, cy, 130, 0, Math.PI * 2);
    b.strokeStyle = gray(255); b.lineWidth = 9; b.stroke();
    drawBrandMark(b, cx, cy, 154, gray(255));
    chamferRect(b, cx - 232, cy - 348, 464, 696, 44);
    b.strokeStyle = gray(235); b.lineWidth = 3; b.stroke();

    return {
      color: colL.canvas,
      mask: mask.finish()
    };
  }

  // =========================================================================
  // PUBLIC API
  // =========================================================================
  function compose(card, images, scale) {
    const s = scale || 1.5;
    const imgs = images || {};
    const tier = String((card && card.tier) || "n").toLowerCase();
    switch (tier) {
      case "r":   return composeR(card, imgs, s);
      case "sr":  return composeSR(card, imgs, s);
      case "ssr": return composeSSR(card, imgs, s);
      case "ur":  return composeUR(card, imgs, s);
      case "lr":  return composeLR(card, imgs, s);
      case "n":
      default:    return composeN(card, imgs, s);
    }
  }

  window.CardPrint = {
    W,
    H,
    compose,
    back
  };
})();
