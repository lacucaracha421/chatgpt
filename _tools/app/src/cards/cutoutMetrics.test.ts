import { describe, expect, it } from "vitest";
import { defaultCutoutFrame, inspectCutoutRgba } from "./cutoutMetrics";

function makeRgba(w: number, h: number, fill: (x: number, y: number) => [number, number, number, number]) {
  const data = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const [r, g, b, a] = fill(x, y);
      const i = (y * w + x) * 4;
      data[i] = r; data[i + 1] = g; data[i + 2] = b; data[i + 3] = a;
    }
  }
  return data;
}

describe("cutoutMetrics", () => {
  it("rejects failed cutouts where the background stayed opaque", () => {
    const solid = makeRgba(40, 56, () => [180, 60, 80, 255]);
    const result = inspectCutoutRgba(solid, 40, 56);
    expect(result.usable).toBe(false);
    expect(result.popOutSafe).toBe(false);
  });

  it("accepts clean subjects with headroom, extracts tint, and enables safe pop-out", () => {
    const clean = makeRgba(60, 84, (x, y) => {
      const inside = x >= 15 && x < 45 && y >= 14 && y < 78;
      return inside ? [200, 48, 64, 255] : [0, 0, 0, 0];
    });
    const result = inspectCutoutRgba(clean, 60, 84);
    expect(result.usable).toBe(true);
    expect(result.popOutSafe).toBe(true);
    expect(result.tint).toBe("#c83040");
  });

  it("keeps top-clipped subjects inside the frame instead of exposing a flat cut edge", () => {
    const clippedTop = makeRgba(60, 84, (x, y) => {
      const inside = x >= 16 && x < 44 && y >= 0 && y < 76;
      return inside ? [60, 100, 200, 255] : [0, 0, 0, 0];
    });
    const result = inspectCutoutRgba(clippedTop, 60, 84);
    expect(result.usable).toBe(true);
    expect(result.popOutSafe).toBe(false);
  });

  it("scales square and wide cutouts to cover the portrait plate without a bottom gap", () => {
    const wide = defaultCutoutFrame(1100, 640);
    expect(wide.sh).toBeCloseTo(100 * 88 / 63, 1);
    expect(wide.sw).toBeGreaterThan(100);
    expect(wide.sx).toBeLessThan(0);
  });
});
