import { previewAssets } from "../../../src/preview/fixtures.ts";

const matched = __GALLERY_MATCHED__;
const phase = name => {
  if (matched) window.ipc.postMessage("phase " + Date.now() + " " + name);
};

// Loaded only through the benchmark entry, before React mounts.
const sample = previewAssets.slice(0, 28);
previewAssets.length = 0;
for (let i = 0; i < 1008; i++) {
  const id = "asset-" + String(i + 1).padStart(3, "0");
  const collectedAt = new Date(Date.UTC(2026, 9, 31 - Math.floor(i / 28), 5, 59 - i % 28)).toISOString();
  const source = sample[i % 28];
  const scale = matched ? 2 : 1;
  previewAssets.push({ ...source, width: source.width * scale, height: source.height * scale,
    id, collectedAt, title: id, originalName: id + ".jpg",
    thumbnailRevision: id, media: { kind: "image" } });
}

const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
const find = selector => document.querySelector(selector);
const key = (target, key) => target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));

async function waitFor(name, read) {
  const until = performance.now() + 7000;
  while (performance.now() < until) {
    const value = read();
    if (value) return value;
    await frame();
  }
  throw new Error("Timed out at " + name);
}

function visibleTiles(scroller) {
  const bounds = scroller.getBoundingClientRect();
  return Array.from(scroller.querySelectorAll("[data-asset-id]")).filter(tile => {
    const rect = tile.getBoundingClientRect();
    return rect.top >= bounds.top && rect.bottom <= bounds.bottom && rect.height > 0;
  });
}

async function original(id) {
  const image = await waitFor(id, () => {
    const img = find(".asset-viewer__media:not([data-stable-image-loading])");
    return img?.naturalWidth && img.src.endsWith("/asset/" + id) && img;
  });
  const asset = previewAssets[Number(id.slice(6)) - 1];
  if (image.naturalWidth !== asset.width || image.naturalHeight !== asset.height) {
    throw new Error("Wrong original dimensions for " + id);
  }
  await frame();
}

async function zoom(stage, id) {
  stage.dispatchEvent(new WheelEvent("wheel", { ctrlKey: true, deltaY: -240,
    clientX: innerWidth / 2, clientY: innerHeight / 2, bubbles: true, cancelable: true }));
  await waitFor("zoom", () => stage.dataset.zoomed);
  await original(id);
}

// Keep the optional marker geometry in sync with ui.slint and frame-probe.ps1.
function stepMarker() {
  const strip = document.createElement("canvas");
  strip.width = 144;
  strip.height = 12;
  strip.style.cssText = "position:fixed;left:16px;top:8px;width:144px;height:12px;z-index:2147483647;pointer-events:none";
  const ctx = strip.getContext("2d", { alpha: false });
  document.body.append(strip);
  return step => {
    if (!step) return strip.remove();
    ctx.fillStyle = "black";
    ctx.fillRect(0, 0, 144, 12);
    ctx.fillStyle = "white";
    ctx.fillRect(0, 0, 12, 12);
    for (let bit = 0; bit < 10; bit++) {
      if (step & (1 << bit)) ctx.fillRect((bit + 1) * 12, 0, 12, 12);
    }
  };
}

async function scroll(scroller, mark) {
  const times = [];
  let previous = await frame();
  async function leg(start, step, count) {
    for (let i = 1; i <= count; i++) {
      const target = start + i * step;
      scroller.scrollTop = target;
      mark?.(times.length + 1);
      const now = await frame();
      times.push(now - previous);
      previous = now;
    }
  }
  await leg(0, matched ? 72 : 48, matched ? 500 : 240);
  const maxReached = scroller.scrollTop;
  if (matched) {
    if (Math.abs(maxReached - 36000) > 1) throw new Error("Incomplete forward scroll: " + maxReached);
    await waitFor("last date", () => visibleTiles(scroller).some(tile =>
      Number(tile.dataset.assetId.slice(6)) >= 981 && tile.querySelector("img")?.naturalWidth));
    // Keep the page-readiness wait out of animation frame statistics.
    previous = await frame();
    await leg(36000, -72, 340);
  }
  times.sort((a,b) => a-b);
  const percentile = p => times[Math.ceil(times.length * p) - 1];
  return { steps: times.length, maxReached, p50: percentile(.5), p95: percentile(.95),
    p99: percentile(.99), over25ms: times.filter(t => t > 25).length,
    over50ms: times.filter(t => t > 50).length };
}

async function measure(scroller, pass) {
  if (!matched) {
    scroller.scrollTop = 0;
    await delay(650);
  }
  phase("scroll-" + pass);
  const mark = __GALLERY_PROBE__ ? stepMarker() : null;
  const timing = await scroll(scroller, mark);
  await delay(matched ? 400 : 350);
  mark?.(0);
  const tile = await waitFor("gallery target", () => visibleTiles(scroller)
    .find(item => !matched || item.dataset.assetId === "asset-321"));
  const id = tile.dataset.assetId;
  const next = "asset-" + String(Number(id.slice(6)) + 1).padStart(3, "0");
  const top = scroller.scrollTop;
  if (Math.abs(top - 11520) > 1) throw new Error("Incomplete scroll journey");
  phase("viewer-" + pass);
  tile.focus({ preventScroll: true });
  const start = performance.now();
  key(tile, "Enter");
  const stage = await waitFor("viewer", () => find(".asset-viewer__stage"));
  await zoom(stage, id);
  const opened = performance.now() - start;
  if (matched) await delay(1200);
  const nextStart = performance.now();
  key(stage, "ArrowRight");
  await waitFor("next", () => find(".asset-viewer__position b")?.textContent === String(Number(next.slice(6))));
  if (matched) {
    const nextStage = await waitFor("zoom reset", () => find(".asset-viewer__stage:not([data-zoomed])"));
    await zoom(nextStage, next);
  } else {
    await original(next);
  }
  const nextOpened = performance.now() - nextStart;
  await delay(matched ? 1200 : 250);
  key(find(".asset-viewer__stage"), "Escape");
  await waitFor("close", () => !find(".asset-viewer__stage"));
  phase("return-" + pass);
  await delay(matched ? 2500 : 400);
  const offset = scroller.scrollTop - top;
  if (Math.abs(offset) > 1 || !scroller.isConnected || !visibleTiles(scroller).some(t => t.dataset.assetId === id))
    throw new Error("Lost the gallery anchor " + id);
  if (matched) {
    phase("reset-" + pass);
    scroller.scrollTop = 0;
    await delay(650);
    if (scroller.scrollTop > 1) throw new Error("Reset to top failed");
  }
  return { id, next, top, offset, ...timing, opened, nextOpened };
}

async function run() {
  const scroller = await waitFor("gallery", () => find(".asset-gallery__scroll"));
  await waitFor("date groups", () => scroller.querySelector("[data-gallery-date]"));
  await waitFor("first thumbnail", () => visibleTiles(scroller)[0]?.querySelector("img")?.naturalWidth);
  const ready = performance.now();
  const style = getComputedStyle(scroller);
  const layout = {gap: style.getPropertyValue("--gallery-gap"), padding: style.padding,
    perRow: localStorage.getItem("lakomics.assets.perRow.v1"),
    firstCells: Array.from(scroller.querySelectorAll("[data-gallery-cell]")).slice(0, 9)
      .map(node => [node.offsetLeft, node.offsetTop, node.offsetWidth, node.offsetHeight])};
  phase("idle");
  if (matched) await delay(2500);
  const first = matched ? undefined : await measure(scroller, 0);
  const runs = [];
  for (let i = 1; i <= 3; i++) runs.push(await measure(scroller, i));
  phase("idle-end");
  if (matched) await delay(6000);
  phase("done");
  return { ready, viewport: [innerWidth, innerHeight, devicePixelRatio],
    grid: [scroller.clientWidth, scroller.clientHeight], layout, first, runs };
}
window.addEventListener("load", () => {
  run().catch(e => ({ error: e.message, context: document.body.innerText.slice(0,280),
    src: find(".asset-viewer__media")?.src, title: find(".asset-viewer__title")?.textContent }))
    .then(result => window.ipc.postMessage(JSON.stringify(result)));
});
