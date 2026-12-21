import { test } from "node:test";
import assert from "node:assert/strict";
import { parseJson3 } from "./helpers/youtube-classic.mjs";
import { chunkUnits, chunkContexts } from "./helpers/youtube-classic.mjs";
import { chunkOrder } from "./helpers/youtube-classic.mjs";
import { applyResult, fallbackSegment, repairLines } from "./helpers/youtube-classic.mjs";
import { modeForTrack, storageMode, normalizeRegisterSetting } from "./helpers/youtube-classic.mjs";

const asrSample = {
  events: [
    { tStartMs: 0, dDurationMs: 5000, wWinId: 1 }, // window definition, no segs
    {
      tStartMs: 100,
      dDurationMs: 2000,
      segs: [{ utf8: "안녕" }, { utf8: " 하세요", tOffsetMs: 400 }, { utf8: " 여러분", tOffsetMs: 900 }],
    },
    { tStartMs: 2100, dDurationMs: 1, aAppend: 1, segs: [{ utf8: "\n" }] },
    { tStartMs: 2100, dDurationMs: 1500, segs: [{ utf8: "\n" }, { utf8: "반가워요", tOffsetMs: 0 }] },
  ],
};

function makeUnits(words, starts) {
  return words.map((text, i) => ({ text, startMs: starts[i] }));
}

test("applyResult clean mode preserves speaker hyphens and newline with the same letters", () => {
  const chunk = makeUnits(["그거", "진짜야", "응"], [0, 400, 900]);
  const text = "- 그거 진짜야?\n- 응.";
  // Word units carry no end: the last word "응" is assumed to take 250 + 60 ms.
  assert.deepEqual(applyResult(chunk, [{ from: 0, to: 2, text }], { mode: "clean" }), [
    { startMs: 0, endMs: 900 + 310, text },
  ]);
});

test("storageMode isolates speaker marks while preserving off-mode cache strings", () => {
  for (const [track, translate, register, base] of [
    ["ko:asr", true, "banmal", "clean"],
    ["en:asr", false, "auto", "clean"],
    ["en:asr", true, "auto", "translate-ko-auto"],
    ["en:asr", true, "haeyo", "translate-ko-haeyo"],
    ["ja:std", true, "banmal", "translate-ko-banmal"],
    ["en:asr", true, "bogus", "translate-ko-auto"],
  ]) {
    assert.equal(storageMode(track, translate, register), base);
    assert.equal(storageMode(track, translate, register, false), base);
    assert.equal(storageMode(track, translate, register, true), `${base}+spk`);
  }
});

test("parseJson3 reads word offsets, skips aAppend and whitespace-only segs", () => {
  const { units, endMs } = parseJson3(JSON.stringify(asrSample));
  assert.deepEqual(
    units.map((u) => [u.text, u.startMs, u.endMs]),
    [
      ["안녕", 100, 500],
      ["하세요", 500, 1000],
      ["여러분", 1000, 2100], // last word of the event ends at the event end
      ["반가워요", 2100, 3600],
    ],
  );
  assert.equal(endMs, 3600);
});

test("parseJson3 caps the event end at the next word start", () => {
  const { units } = parseJson3({
    events: [
      { tStartMs: 0, dDurationMs: 5000, segs: [{ utf8: "a" }] },
      { tStartMs: 1000, dDurationMs: 1000, segs: [{ utf8: "b" }] },
    ],
  });
  assert.equal(units[0].endMs, 1000);
  assert.equal(units[1].endMs, 2000);
});

test("chunkUnits splits at the largest gap and respects maxWords", () => {
  const starts = [0, 100, 200, 300, 5000, 5100, 5200, 5300, 5400, 5500];
  const units = makeUnits(starts.map((_, i) => `w${i}`), starts);
  const chunks = chunkUnits(units, 6);
  assert.deepEqual(chunks.map((c) => c.length), [4, 6]);
  assert.ok(chunks.every((c) => c.length <= 6));
  assert.deepEqual(chunks.flat(), units);
});

test("chunkUnits keeps every chunk within maxWords for long input", () => {
  const units = Array.from({ length: 1000 }, (_, i) => ({ text: `w${i}`, startMs: i * 300 + (i % 97 === 0 ? 1500 : 0) }));
  const chunks = chunkUnits(units, 100);
  assert.ok(chunks.every((c) => c.length <= 100));
  assert.deepEqual(chunks.flat(), units);
});

test("chunkUnits supports a smaller firstMaxWords opening chunk without losing words", () => {
  const units = Array.from({ length: 700 }, (_, i) => ({ text: `w${i}`, startMs: i * 300 }));
  const chunks = chunkUnits(units, 200, { firstMaxWords: 120 });
  assert.ok(chunks[0].length <= 120 && chunks[0].length >= 60);
  assert.ok(chunks.slice(1).every((c) => c.length <= 200));
  assert.deepEqual(chunks.flat(), units);
});

test("applyResult happy path keeps the model text", () => {
  const chunk = makeUnits(["안녕", "하세요", "여러분", "반가워요"], [0, 400, 900, 2000]);
  const cues = applyResult(chunk, [
    { from: 0, to: 2, text: "안녕하세요, 여러분." },
    { from: 3, to: 3, text: "반가워요!" },
  ]);
  assert.deepEqual(cues, [
    { startMs: 0, endMs: 900 + 250 + 60 * 3, text: "안녕하세요, 여러분." },
    { startMs: 2000, endMs: 2000 + 250 + 60 * 4, text: "반가워요!" },
  ]);
});

test("applyResult falls back to fallbackSegment on a coverage gap", () => {
  const chunk = makeUnits(["안녕", "하세요", "여러분", "반가워요"], [0, 400, 900, 1500]);
  const expected = fallbackSegment(chunk);
  assert.ok(expected.length > 0);
  assert.deepEqual(applyResult(chunk, [{ from: 0, to: 0, text: "안녕" }, { from: 2, to: 3, text: "여러분 반가워요" }]), expected);
  // overlap
  assert.deepEqual(applyResult(chunk, [{ from: 0, to: 2, text: "안녕하세요 여러분" }, { from: 2, to: 3, text: "여러분 반가워요" }]), expected);
  // missing tail
  assert.deepEqual(applyResult(chunk, [{ from: 0, to: 2, text: "안녕하세요 여러분" }]), expected);
  // not an array
  assert.deepEqual(applyResult(chunk, null), expected);
});

test("fallbackSegment splits at pauses and at the maximum length", () => {
  const paused = makeUnits(["a", "b", "c", "d"], [0, 300, 2000, 2300]);
  assert.deepEqual(
    fallbackSegment(paused).map((c) => c.text),
    ["a b", "c d"],
  );

  const words = Array.from({ length: 20 }, () => "가나다라마");
  const long = makeUnits(words, words.map((_, i) => i * 300));
  const cues = fallbackSegment(long);
  assert.ok(cues.length > 1);
  assert.ok(cues.every((c) => c.text.length <= 40));
  assert.equal(cues.map((c) => c.text).join(" "), words.join(" "));
});

test("applyResult in translate-ko mode keeps translated text", () => {
  const chunk = makeUnits(["Hello", "everyone", "nice", "to", "see", "you"], [0, 400, 900, 1500, 1800, 2100]);
  const cues = applyResult(
    chunk,
    [
      { from: 0, to: 1, text: "  안녕하세요, 여러분.  " },
      { from: 2, to: 5, text: "만나서 반가워요." },
    ],
    { mode: "translate-ko" },
  );
  assert.deepEqual(cues, [
    { startMs: 0, endMs: 900, text: "안녕하세요, 여러분.", orig: "Hello everyone" },
    { startMs: 900, endMs: 2100 + 250 + 60 * 3, text: "만나서 반가워요.", orig: "nice to see you" },
  ]);
  // clean mode would have replaced the changed text with the original words
  const clean = applyResult(chunk, [{ from: 0, to: 5, text: "안녕하세요" }]);
  assert.equal(clean[0].text, "Hello everyone nice to see you");
});

test("applyResult in translate-ko mode falls back when nothing is usable", () => {
  const chunk = makeUnits(["Hello", "everyone", "nice", "to"], [0, 400, 900, 1500]);
  const expected = fallbackSegment(chunk, { mode: "translate-ko" });
  assert.deepEqual(applyResult(chunk, null, { mode: "translate-ko" }), expected);
  assert.deepEqual(applyResult(chunk, [{ from: 3, to: 1, text: "x" }, { from: 0, to: 9, text: "y" }], { mode: "translate-ko" }), expected);
  assert.equal(expected.map((c) => c.text).join(" "), "Hello everyone nice to");
});

test("repairLines absorbs a gap in the middle by extending the previous line", () => {
  const l = (from, to, text) => ({ from, to, text });
  assert.deepEqual(repairLines(6, [l(0, 1, "a"), l(4, 5, "b")]), [l(0, 3, "a"), l(4, 5, "b")]);
});

test("repairLines fills a missing start and a missing end", () => {
  const l = (from, to, text) => ({ from, to, text });
  assert.deepEqual(repairLines(5, [l(2, 4, "a")]), [l(0, 4, "a")]);
  assert.deepEqual(repairLines(5, [l(0, 1, "a"), l(2, 2, "b")]), [l(0, 1, "a"), l(2, 4, "b")]);
});

test("repairLines drops malformed entries and returns null when none is usable", () => {
  const l = (from, to, text) => ({ from, to, text });
  const bad = [null, { from: 1.5, to: 2, text: "x" }, l(3, 1, "x"), l(0, 9, "x"), l(-1, 1, "x"), { from: 0, to: 1 }, "x"];
  assert.deepEqual(repairLines(4, [...bad, l(1, 2, "ok")]), [l(0, 3, "ok")]);
  assert.equal(repairLines(4, bad), null);
  assert.equal(repairLines(4, []), null);
  assert.equal(repairLines(4, null), null);
  assert.equal(repairLines(0, [l(0, 0, "x")]), null);
});

test("modeForTrack: Korean tracks are cleaned, others translated unless disabled", () => {
  assert.equal(modeForTrack("ko:asr"), "clean");
  assert.equal(modeForTrack("ko-KR:std"), "clean");
  assert.equal(modeForTrack("en:asr"), "translate-ko");
  assert.equal(modeForTrack("en:asr", true), "translate-ko");
  assert.equal(modeForTrack("en:asr", false), "clean");
  assert.equal(modeForTrack("ja:std", undefined), "translate-ko");
  assert.equal(modeForTrack("ko:asr", false), "clean");
});

test("storageMode adds the register setting only to translate mode", () => {
  assert.equal(storageMode("en:asr", true, "auto"), "translate-ko-auto");
  assert.equal(storageMode("en:asr", true, "haeyo"), "translate-ko-haeyo");
  assert.equal(storageMode("ja:std", undefined, "banmal"), "translate-ko-banmal");
  assert.equal(storageMode("en:asr", true, "bogus"), "translate-ko-auto");
  assert.equal(storageMode("en:asr", true), "translate-ko-auto");
  assert.equal(storageMode("en:asr", false, "banmal"), "clean");
  assert.equal(storageMode("ko:asr", true, "banmal"), "clean");
  assert.equal(normalizeRegisterSetting(undefined), "auto");
  assert.equal(normalizeRegisterSetting("banmal"), "banmal");
});

test("chunkContexts gives each chunk the last words before it, capped", () => {
  const units = Array.from({ length: 10 }, (_, i) => ({ text: `w${i}`, startMs: i * 100 }));
  const chunks = [units.slice(0, 4), units.slice(4, 8), units.slice(8)];
  assert.deepEqual(chunkContexts(chunks, 3), [[], ["w1", "w2", "w3"], ["w5", "w6", "w7"]]);
  assert.deepEqual(chunkContexts(chunks, 60)[2], ["w0", "w1", "w2", "w3", "w4", "w5", "w6", "w7"]);
  assert.deepEqual(chunkContexts(chunks, 0), [[], [], []]);
  assert.deepEqual(chunkContexts([]), []);
});

test("chunkOrder starts at the chunk containing the position, then later chunks, then earlier ones", () => {
  const mk = (start) => [{ text: "a", startMs: start, endMs: start + 50 }];
  const chunks = [mk(0), mk(1000), mk(2000), mk(3000), mk(4000)];
  assert.deepEqual(chunkOrder(chunks, 2500), [2, 3, 4, 1, 0]);
  assert.deepEqual(chunkOrder(chunks, 2000), [2, 3, 4, 1, 0]); // a chunk starts at its first word
  assert.deepEqual(chunkOrder(chunks, 1999), [1, 2, 3, 4, 0]);
  assert.deepEqual(chunkOrder(chunks, 0), [0, 1, 2, 3, 4]);
  assert.deepEqual(chunkOrder(chunks, -5), [0, 1, 2, 3, 4]); // before the first word
  assert.deepEqual(chunkOrder(chunks, 999999), [4, 3, 2, 1, 0]); // after the last
  assert.deepEqual(chunkOrder(chunks, NaN), [0, 1, 2, 3, 4]);
  assert.deepEqual(chunkOrder(chunks, undefined), [0, 1, 2, 3, 4]);
  assert.deepEqual(chunkOrder([], 100), []);
  assert.deepEqual(chunkOrder([mk(500)], 100), [0]);
});
