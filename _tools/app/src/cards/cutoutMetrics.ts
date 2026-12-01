/**
 * Client-side cutout quality check, subject-aware framing and artwork tint extraction.
 *
 * Existing server cutouts may include failed background removals, wide/square ratios that leave
 * an empty gap above the nameplate, or subjects already sliced at the top edge. Measuring a tiny
 * offscreen copy once per URL lets both PC and tablet fall back to full art when a cutout failed,
 * frame valid cutouts proportionally inside the 630x880 print plate, allow head pop-out only when
 * headroom is clean, and match the generated backdrop to the illustration's own palette.
 */

export interface CutoutFrame {
  sx: number;
  sy: number;
  sw: number;
  sh: number;
}

export interface CutoutAnalysis {
  usable: boolean;
  popOutSafe: boolean;
  frame: CutoutFrame;
  tint?: string;
}

const PLATE_W = 100; // cqw
const PLATE_H = 100 * 88 / 63; // 139.6825 cqw
const SAMPLE_EDGE = 96;
const cache = new Map<string, Promise<CutoutAnalysis | null>>();

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, value));

/** Synchronous cover-fit box in cqw so square/wide cutouts never float tiny before pixel analysis lands. */
export function defaultCutoutFrame(width: number, height: number): CutoutFrame {
  const w = width > 0 ? width : 630;
  const h = height > 0 ? height : 880;
  const scale = Math.max(PLATE_W / w, PLATE_H / h);
  const sw = w * scale;
  const sh = h * scale;
  return {
    sw,
    sh,
    sx: (PLATE_W - sw) / 2,
    sy: (PLATE_H - sh) * 0.16,
  };
}

/** Computes a balanced portrait-plate frame from image dimensions and normalized subject bounds. */
export function frameFromBounds(
  imgW: number,
  imgH: number,
  bounds: { minX: number; maxX: number; minY: number; maxY: number },
  edges: { left: number; right: number; bottom: number },
): CutoutFrame {
  const base = defaultCutoutFrame(imgW, imgH);
  const subjW = Math.max(0.05, bounds.maxX - bounds.minX);
  const subjH = Math.max(0.05, bounds.maxY - bounds.minY);

  // Start from cover scale; if the subject sits inside loose transparent padding, scale gently so
  // the character fills the card well without over-zooming low-res art or clipping sides.
  const coverScale = Math.max(PLATE_W / imgW, PLATE_H / imgH);
  const desiredHeightScale = (PLATE_H * 0.9) / (subjH * imgH);
  const maxWidthScale = (PLATE_W * 1.12) / (subjW * imgW);
  const boosted = clamp(Math.min(desiredHeightScale, maxWidthScale), coverScale, coverScale * 1.45);
  const scale = subjH < 0.72 && edges.bottom < 0.05 ? boosted : coverScale;

  const sw = imgW * scale;
  const sh = imgH * scale;
  const centerX = ((bounds.minX + bounds.maxX) / 2) * sw;
  let sx = PLATE_W / 2 - centerX;
  // Never pull a clipped left/right source edge inside the card frame.
  if (edges.left > 0.03) sx = Math.min(0, sx);
  if (edges.right > 0.03) sx = Math.max(PLATE_W - sw, sx);
  if (sw >= PLATE_W) sx = clamp(sx, PLATE_W - sw, 0);
  else sx = (PLATE_W - sw) / 2;

  // Anchor the subject's bottom to the lower edge so it never floats above the nameplate,
  // while keeping the subject's head in the upper region.
  const subjTop = bounds.minY * sh;
  const subjBot = bounds.maxY * sh;
  let sy = PLATE_H - subjBot;
  if (subjTop + sy < PLATE_H * 0.04) sy = PLATE_H * 0.04 - subjTop;
  if (edges.bottom > 0.05) sy = Math.min(sy, PLATE_H - sh);
  if (sh >= PLATE_H) sy = clamp(sy, PLATE_H - sh, 0);
  else sy = Math.max(0, PLATE_H - sh);

  if (!Number.isFinite(sx) || !Number.isFinite(sy) || !Number.isFinite(sw) || !Number.isFinite(sh)) {
    return base;
  }
  return { sx, sy, sw, sh };
}

/** Pure pixel-level analysis separated for direct unit testing without image decoding. */
export function inspectCutoutRgba(data: Uint8ClampedArray, w: number, h: number): CutoutAnalysis {
  const total = w * h;
  if (total === 0) return { usable: false, popOutSafe: false, frame: defaultCutoutFrame(w, h) };

  const band = Math.max(1, Math.min(3, Math.round(Math.min(w, h) * 0.025)));
  let opaque = 0;
  let topCount = 0, topTotal = 0;
  let botCount = 0, botTotal = 0;
  let leftCount = 0, leftTotal = 0;
  let rightCount = 0, rightTotal = 0;
  let minX = w, maxX = -1, minY = h, maxY = -1;

  // Weighted color accumulator (prefers vivid mid-luminance foreground pixels for card tint)
  let wr = 0, wg = 0, wb = 0, wSum = 0;
  let fr = 0, fg = 0, fb = 0, fCount = 0;

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const idx = (y * w + x) * 4;
      const a = data[idx + 3];
      const on = a > 128;
      if (y < band) { topTotal++; if (on) topCount++; }
      if (y >= h - band) { botTotal++; if (on) botCount++; }
      if (x < band) { leftTotal++; if (on) leftCount++; }
      if (x >= w - band) { rightTotal++; if (on) rightCount++; }
      if (!on) continue;

      opaque++;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;

      const r = data[idx], g = data[idx + 1], b = data[idx + 2];
      fr += r; fg += g; fb += b; fCount++;
      const maxC = Math.max(r, g, b), minC = Math.min(r, g, b);
      const sat = maxC > 0 ? (maxC - minC) / maxC : 0;
      const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
      if (sat > 0.16 && lum > 0.14 && lum < 0.86) {
        const weight = sat * sat * (1 - Math.abs(lum - 0.48));
        wr += r * weight; wg += g * weight; wb += b * weight; wSum += weight;
      }
    }
  }

  const coverage = opaque / total;
  const topEdge = topTotal ? topCount / topTotal : 0;
  const bottomEdge = botTotal ? botCount / botTotal : 0;
  const leftEdge = leftTotal ? leftCount / leftTotal : 0;
  const rightEdge = rightTotal ? rightCount / rightTotal : 0;
  const blockedEdges = [topEdge, bottomEdge, leftEdge, rightEdge].filter(v => v > 0.65).length;

  const usable =
    coverage >= 0.05 &&
    coverage <= 0.80 &&
    blockedEdges < 3 &&
    !(coverage > 0.68 && blockedEdges >= 2 && topEdge > 0.45);

  const bounds = maxX >= minX && maxY >= minY
    ? { minX: minX / w, maxX: (maxX + 1) / w, minY: minY / h, maxY: (maxY + 1) / h }
    : { minX: 0, maxX: 1, minY: 0, maxY: 1 };

  const popOutSafe = usable && topEdge < 0.03 && bounds.minY > 0.005;
  const frame = frameFromBounds(w, h, bounds, { left: leftEdge, right: rightEdge, bottom: bottomEdge });

  let tint: string | undefined;
  if (wSum > 0.01) {
    tint = toHex(wr / wSum, wg / wSum, wb / wSum);
  } else if (fCount > 0) {
    tint = toHex(fr / fCount, fg / fCount, fb / fCount);
  }

  return { usable, popOutSafe, frame, tint };
}

function toHex(r: number, g: number, b: number): string {
  const hex = (n: number) => clamp(Math.round(n), 0, 255).toString(16).padStart(2, "0");
  return `#${hex(r)}${hex(g)}${hex(b)}`;
}

/** Loads and inspects a cutout URL once, returning quality, framing and extracted tint. */
export function analyzeCutout(src: string): Promise<CutoutAnalysis | null> {
  if (!src) return Promise.resolve(null);
  if (cache.has(src)) return cache.get(src)!;
  const promise = new Promise<CutoutAnalysis | null>(resolve => {
    const image = new Image();
    if (!src.startsWith("data:")) image.crossOrigin = "anonymous";
    const timer = setTimeout(() => resolve(null), 1800);
    image.onload = () => {
      clearTimeout(timer);
      try {
        const iw = image.naturalWidth || image.width;
        const ih = image.naturalHeight || image.height;
        if (!iw || !ih) { resolve(null); return; }
        const scale = Math.min(1, SAMPLE_EDGE / Math.max(iw, ih));
        const cw = Math.max(1, Math.round(iw * scale));
        const ch = Math.max(1, Math.round(ih * scale));
        const canvas = document.createElement("canvas");
        canvas.width = cw;
        canvas.height = ch;
        const context = canvas.getContext("2d", { willReadFrequently: true });
        if (!context) { resolve(null); return; }
        context.drawImage(image, 0, 0, cw, ch);
        const { data } = context.getImageData(0, 0, cw, ch);
        resolve(inspectCutoutRgba(data, cw, ch));
      } catch {
        resolve(null);
      }
    };
    image.onerror = () => { clearTimeout(timer); resolve(null); };
    image.src = src;
  });
  if (cache.size >= 96) cache.delete(cache.keys().next().value!);
  cache.set(src, promise);
  return promise;
}
