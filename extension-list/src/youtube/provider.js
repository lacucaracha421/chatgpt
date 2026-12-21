(() => {
  "use strict";
  const { callClaude, callGlossary } = globalThis.LakomicsYouTube.anthropic;
  const gemini = globalThis.LakomicsYouTube.gemini;
  const neuralwatt = globalThis.LakomicsYouTube.neuralwatt;
  // Independent of X's queue, across all videos and glossary calls.
  let running = 0;
  const waiting = [];
  const cooldownUntil = new Map();
  function isCustomClock(clock) { return Boolean(clock && (clock.now || clock.setTimeout || clock.clearTimeout)); }
  function noteRateLimit(provider, waitMs, clock) {
    if (isCustomClock(clock)) return;
    const ms = Number.isFinite(waitMs) && waitMs > 0 ? Math.min(60000, waitMs) : 0;
    if (!ms) return;
    cooldownUntil.set(provider, Math.max(cooldownUntil.get(provider) || 0, Date.now() + ms));
  }
  async function waitCooldown(provider, budget, sleep, clock) {
    if (isCustomClock(clock)) return;
    const remaining = (cooldownUntil.get(provider) || 0) - Date.now();
    if (remaining <= 0) return;
    const jitter = Math.floor(Math.random() * 350);
    await budget.wait(Math.min(60000, remaining + jitter), sleep);
  }
  async function run(provider, kind, args) {
    let work;
    if (provider === "anthropic") work = kind === "chunk" ? callClaude : callGlossary;
    else if (provider === "gemini" && gemini) work = kind === "chunk" ? gemini.callGemini : gemini.callGlossary;
    else if (provider === "neuralwatt" && neuralwatt) work = kind === "chunk" ? neuralwatt.callNeuralwatt : neuralwatt.callGlossary;
    else throw new Error("Unsupported subtitle provider");
    if (running >= 8) await new Promise(resolve => waiting.push(resolve));
    else running++;
    try { return await work(args); }
    finally {
      if (waiting.length) waiting.shift()();
      else running--;
    }
  }
  globalThis.LakomicsYouTube.provider = {
    callChunk: (provider, args) => run(provider, "chunk", args),
    callGlossaryFor: (provider, args) => run(provider, "glossary", args),
    noteRateLimit,
    waitCooldown,
  };
})();
