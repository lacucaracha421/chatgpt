import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { readFile } from 'node:fs/promises';
import { JSDOM } from '../../_tools/app/node_modules/jsdom/lib/api.js';

const load = name => readFile(new URL(`../src/${name}`, import.meta.url), 'utf8');
const youtubeSources = await Promise.all([
  'translation/korean-rules.js',
  'translation/korean.js',
  'translation/terms.js',
  'translation/deadline.js',
  'translation/image.js',
  'usage.js',
  'translate-service.js',
  'youtube/settings.js',
  'youtube/terms.js',
  'youtube/korean.js',
  'youtube/deadline.js',
  'youtube/parse.js',
  'youtube/chunk.js',
  'youtube/order.js',
  'youtube/display.js',
  'youtube/cues.js',
  'youtube/timing.js',
  'youtube/resume.js',
  'youtube/mode.js',
  'youtube/prompts.js',
  'youtube/results.js',
  'youtube/anthropic.js',
  'youtube/gemini.js',
  'youtube/neuralwatt.js',
  'youtube/provider.js',
  'youtube/server-cache.js',
  'youtube/asr-choice.js',
  'youtube/source-pref.js',
  'youtube/service.js',
].map(load));

function makeStorage(initial = {}) {
  const memory = structuredClone(initial);
  return {
    memory,
    local: {
      async get(keys) {
        if (keys == null) return structuredClone(memory);
        const list = Array.isArray(keys) ? keys : [keys];
        return Object.fromEntries(list.filter(k => Object.hasOwn(memory, k)).map(k => [k, structuredClone(memory[k])]));
      },
      async set(values) { Object.assign(memory, structuredClone(values)); },
      async remove(keys) { for (const k of Array.isArray(keys) ? keys : [keys]) delete memory[k]; },
    },
  };
}

function createWorker({ stored = {}, fetchImpl }) {
  const storage = makeStorage(stored);
  const requests = [];
  const context = vm.createContext({
    URL, URLSearchParams, AbortController, AbortSignal, TextEncoder, TextDecoder,
    setTimeout, clearTimeout, setInterval, clearInterval, console, crypto: globalThis.crypto,
    LakomicsTranslationCacheStore: { async read() {}, async write() {}, async clear() {} },
    LakomicsListApi: { async readConnection() { return null; }, connectionIdentity() { return ''; } },
    chrome: {
      runtime: { id: 'ext-id', getURL: p => `chrome-extension://ext-id/${p}`, getPlatformInfo: cb => cb?.({}) },
      storage: { local: storage.local },
      tabs: { async sendMessage() {} },
    },
    fetch: async (url, init) => {
      requests.push({ url: String(url), init, body: init?.body ? JSON.parse(init.body) : null });
      return fetchImpl(String(url), init, requests.length);
    },
  });
  context.globalThis = context;
  for (const src of youtubeSources) vm.runInContext(src, context);
  return { context, storage, requests };
}

test('YouTube subtitles run end-to-end on Neuralwatt DeepSeek V4.1 Flash with separate cache key and cached-token usage', async () => {
  const ytSender = { id: 'ext-id', tab: { id: 3 }, frameId: 0, url: 'https://www.youtube.com/watch?v=nwVideo123' };
  const { context, requests } = createWorker({
    stored: {
      'lakomics:translation:storage-v4': true,
      'lakomics:translation:cache-indexeddb-v1': true,
      'lakomics:translation:v1': { neuralwattApiKey: 'nw-yt-key' },
      'lakomics:youtube:settings:model': 'neuralwatt:deepseek-v4.1-flash',
    },
    fetchImpl: async (_url, init) => {
      const body = JSON.parse(init.body);
      const isGlossary = body.response_format?.json_schema?.schema?.required?.includes('terms');
      return {
        ok: true, status: 200,
        async json() {
          return {
            choices: [{
              finish_reason: 'stop',
              message: {
                content: JSON.stringify(isGlossary
                  ? { register: 'haeyo', terms: [{ source: 'Jeff', korean: '제프' }] }
                  : { register: 'haeyo', lines: [{ from: 0, to: 1, text: '안녕 제프' }] }),
              },
            }],
            usage: isGlossary
              ? { prompt_tokens: 400, completion_tokens: 40 }
              : { prompt_tokens: 1000, completion_tokens: 100, prompt_tokens_details: { cached_tokens: 600 } },
            ...(isGlossary ? {} : { energy: { energy_kwh: 0.000004 } }),
          };
        },
      };
    },
  });

  const json3 = { events: [{ tStartMs: 0, dDurationMs: 2000, segs: [{ utf8: 'Hello', tOffsetMs: 0 }, { utf8: ' Jeff', tOffsetMs: 500 }] }] };
  const result = await context.LakomicsYouTubeService.handle({
    type: 'youtube:process', videoId: 'nwVideo123', trackKey: 'en:asr', json3, positionMs: 0,
    meta: { videoId: 'nwVideo123', title: 'Neuralwatt test', author: 'A', shortDescription: '', keywords: [] },
  }, ytSender);
  assert.equal(result.ok, true);
  assert.equal(result.cues[0].text, '안녕 제프');
  assert.equal(requests.length, 2);
  for (const req of requests) {
    assert.equal(req.url, 'https://api.neuralwatt.com/v1/chat/completions');
    assert.equal(req.init.headers.authorization, 'Bearer nw-yt-key');
    assert.equal(req.body.model, 'deepseek-v4.1-flash');
    assert.equal(req.body.reasoning_effort, 'none');
    assert.equal(req.body.response_format.type, 'json_schema');
    assert.equal(req.body.response_format.json_schema.strict, true);
  }
  const storedMode = context.LakomicsYouTubeService.storedModeFor('en:asr', {
    translate: true, registerSetting: 'auto', speakers: false, glossarySonnet: true,
    model: 'neuralwatt:deepseek-v4.1-flash', dictionaryRevision: 0,
  });
  assert.match(storedMode, /\+deepseek-v4\.1-flash/);
  assert.doesNotMatch(storedMode, /sonnet/);

  await context.LakomicsUsage.flush();
  const log = context.LakomicsUsage.summarize(await context.LakomicsUsage.load());
  assert.equal(log.rows.youtube.total.requests, 2);
  assert.equal(log.rows.youtube.total.input, 1400);
  assert.equal(log.rows.youtube.total.output, 140);
  // Glossary (no energy block): 400*0.15 + 40*0.60 = 84 -> 0.000084
  // Chunk (energy block): 0.000004 kWh * $10/kWh = 0.00004
  // Total = 0.000124
  assert.equal(log.rows.youtube.total.costUsd, 0.000124);
});

test('YouTube subtitles report missing Neuralwatt key and stop cleanly on HTTP 402 credit exhaustion', async () => {
  const ytSender = { id: 'ext-id', tab: { id: 3 }, frameId: 0, url: 'https://www.youtube.com/watch?v=nwErr1' };
  const json3 = { events: [{ tStartMs: 0, dDurationMs: 1000, segs: [{ utf8: 'Hello', tOffsetMs: 0 }] }] };
  const missing = createWorker({
    stored: {
      'lakomics:translation:storage-v4': true,
      'lakomics:translation:cache-indexeddb-v1': true,
      'lakomics:translation:v1': { neuralwattApiKey: '' },
      'lakomics:youtube:settings:model': 'neuralwatt:deepseek-v4.1-flash-flex',
    },
    fetchImpl: async () => assert.fail('must not call network without key'),
  });
  const noKey = await missing.context.LakomicsYouTubeService.handle({
    type: 'youtube:process', videoId: 'nwErr1', trackKey: 'en:asr', json3, positionMs: 0,
  }, ytSender);
  assert.equal(noKey.ok, false);
  assert.match(noKey.error, /Neuralwatt API 키/);

  const noCredit = createWorker({
    stored: {
      'lakomics:translation:storage-v4': true,
      'lakomics:translation:cache-indexeddb-v1': true,
      'lakomics:translation:v1': { neuralwattApiKey: 'nw-key' },
      'lakomics:youtube:settings:model': 'neuralwatt:deepseek-v4.1-flash-flex',
    },
    fetchImpl: async () => ({ ok: false, status: 402, json: async () => ({ error: { message: 'insufficient credits' } }) }),
  });
  const res = await noCredit.context.LakomicsYouTubeService.handle({
    type: 'youtube:process', videoId: 'nwErr2', trackKey: 'ko:asr', json3, positionMs: 0,
  }, ytSender);
  assert.equal(res.ok, false);
  assert.match(res.error, /잔액/);
  assert.equal(noCredit.requests.length, 1);
  assert.equal(noCredit.requests[0].body.model, 'deepseek-v4.1-flash-flex');
});

test('options page links YouTube Neuralwatt models to the Neuralwatt key card and hides Sonnet glossary toggle', async () => {
  const html = await readFile(new URL('../options/options.html', import.meta.url), 'utf8');
  const sources = await Promise.all(['classification-tree', 'api-client', 'profile-store', 'arc-collector'].map(name => readFile(new URL(`../src/${name}.js`, import.meta.url), 'utf8')));
  const optionsSource = await readFile(new URL('../options/options.js', import.meta.url), 'utf8');
  const dom = new JSDOM(html, { url: 'https://extension.test/options.html', runScripts: 'outside-only' });
  const w = dom.window;
  let ytModel = 'claude-haiku-5-5';
  const models = [
    { id: 'neuralwatt:deepseek-v4.1-flash', label: 'DeepSeek V4.1 Flash (Neuralwatt)' },
    { id: 'neuralwatt:deepseek-v4.1-flash-flex', label: 'DeepSeek V4.1 Flash Flex (Neuralwatt)' },
  ];
  w.chrome = { runtime: { async sendMessage(message) {
    if (message.type === 'settings:get') return { paired: false, state: null };
    if (message.type === 'translation:settings') return { ok: true, enabled: true, hasOpenRouterKey: false, hasGeminiKey: false, hasAnthropicKey: true, hasNeuralwattKey: false, hasApiKey: false, model: models[0].id, contextModel: '', imageModel: models[0].id, imageModels: models, models };
    if (message.type === 'youtube:settings') return { ok: true, settings: { enabled: true, model: ytModel, translate: true, register: 'auto', speakers: false, glossarySonnet: false, fontScale: 1, position: 'default', showOriginal: false, rolling: false, localAsr: true, speakerColors: true } };
    if (message.type === 'youtube:update') { ytModel = message.patch.model ?? ytModel; return { ok: true, settings: { enabled: true, model: ytModel, translate: true, register: 'auto', speakers: false, glossarySonnet: false, fontScale: 1, position: 'default', showOriginal: false, rolling: false, localAsr: true, speakerColors: true } }; }
    return { ok: true };
  } } };
  for (const source of sources) w.eval(source);
  w.eval(optionsSource);
  await new Promise(r => setTimeout(r, 10));

  const ytSelect = w.document.querySelector('#youtube-model');
  ytSelect.value = 'neuralwatt:deepseek-v4.1-flash';
  ytSelect.dispatchEvent(new w.Event('change', { bubbles: true }));
  await new Promise(r => setTimeout(r, 10));
  assert.match(w.document.querySelector('#youtube-enabled-key-meta').textContent, /Neuralwatt API 키 필요/);
  assert.equal(w.document.querySelector('#youtube-glossarySonnet').closest('.row').hidden, true);
  assert.match(w.document.querySelector('#translation-neuralwatt-key-uses').textContent, /YouTube 자막/);
  dom.window.close();
});

test('YouTube supports cross-provider glossaryModel (Gemini glossary + Neuralwatt chunks) with fallback when key missing', async () => {
  const ytSender = { id: 'ext-id', tab: { id: 9 }, frameId: 0, url: 'https://www.youtube.com/watch?v=crossProv1' };
  const json3 = { events: [{ tStartMs: 0, dDurationMs: 2000, segs: [{ utf8: 'Hello', tOffsetMs: 0 }, { utf8: ' Jeff', tOffsetMs: 500 }] }] };
  const { context, requests } = createWorker({
    stored: {
      'lakomics:translation:storage-v4': true,
      'lakomics:translation:cache-indexeddb-v1': true,
      'lakomics:translation:v1': { neuralwattApiKey: 'nw-key', geminiApiKey: 'AIza-g-key' },
      'lakomics:youtube:settings:model': 'neuralwatt:deepseek-v4.1-flash',
      'lakomics:youtube:settings:glossaryModel': 'gemini:gemini-4-hydrogen',
    },
    fetchImpl: async (url) => {
      if (url.includes('generativelanguage.googleapis.com')) {
        return {
          ok: true, status: 200,
          async json() {
            return {
              candidates: [{ finishReason: 'STOP', content: { parts: [{ text: JSON.stringify({ register: 'haeyo', terms: [{ source: 'Jeff', korean: '제프' }] }) }] } }],
              usageMetadata: { promptTokenCount: 200, candidatesTokenCount: 20 },
            };
          },
        };
      }
      return {
        ok: true, status: 200,
        async json() {
          return {
            choices: [{ finish_reason: 'stop', message: { content: JSON.stringify({ register: 'haeyo', lines: [{ from: 0, to: 1, text: '안녕 제프' }] }) } }],
            usage: { prompt_tokens: 300, completion_tokens: 30 },
          };
        },
      };
    },
  });
  const res = await context.LakomicsYouTubeService.handle({
    type: 'youtube:process', videoId: 'crossProv1', trackKey: 'en:asr', json3, positionMs: 0,
  }, ytSender);
  assert.equal(res.ok, true);
  assert.equal(requests.length, 2);
  assert.match(requests[0].url, /gemini-4-hydrogen:generateContent/);
  assert.equal(requests[0].init.headers['x-goog-api-key'], 'AIza-g-key');
  assert.equal(requests[1].url, 'https://api.neuralwatt.com/v1/chat/completions');
  assert.equal(requests[1].init.headers.authorization, 'Bearer nw-key');
  const mode = context.LakomicsYouTubeService.storedModeFor('en:asr', {
    translate: true, registerSetting: 'auto', speakers: false, glossarySonnet: false,
    model: 'neuralwatt:deepseek-v4.1-flash', glossaryModel: 'gemini:gemini-4-hydrogen', dictionaryRevision: 0,
  });
  assert.match(mode, /\+gm-gemini-4-hydrogen/);
  assert.match(mode, /\+deepseek-v4\.1-flash/);

  // Missing glossary key falls back silently to main model.
  const fallback = createWorker({
    stored: {
      'lakomics:translation:storage-v4': true,
      'lakomics:translation:cache-indexeddb-v1': true,
      'lakomics:translation:v1': { neuralwattApiKey: 'nw-key', geminiApiKey: '' },
      'lakomics:youtube:settings:model': 'neuralwatt:deepseek-v4.1-flash',
      'lakomics:youtube:settings:glossaryModel': 'gemini:gemini-4-hydrogen',
    },
    fetchImpl: async (_url, init) => {
      const body = JSON.parse(init.body);
      const isGlossary = body.response_format?.json_schema?.schema?.required?.includes('terms');
      return {
        ok: true, status: 200,
        async json() {
          return {
            choices: [{ finish_reason: 'stop', message: { content: JSON.stringify(isGlossary ? { register: 'haeyo', terms: [] } : { register: 'haeyo', lines: [{ from: 0, to: 1, text: '안녕' }] }) } }],
            usage: { prompt_tokens: 100, completion_tokens: 10 },
          };
        },
      };
    },
  });
  const fbRes = await fallback.context.LakomicsYouTubeService.handle({
    type: 'youtube:process', videoId: 'crossProv2', trackKey: 'en:asr', json3, positionMs: 0,
  }, ytSender);
  assert.equal(fbRes.ok, true);
  assert.ok(fallback.requests.every(r => r.url === 'https://api.neuralwatt.com/v1/chat/completions'));
});

test('options page exposes YouTube glossaryModel selector and links its provider key', async () => {
  const html = await readFile(new URL('../options/options.html', import.meta.url), 'utf8');
  const sources = await Promise.all(['classification-tree', 'api-client', 'profile-store', 'arc-collector'].map(name => readFile(new URL(`../src/${name}.js`, import.meta.url), 'utf8')));
  const optionsSource = await readFile(new URL('../options/options.js', import.meta.url), 'utf8');
  const dom = new JSDOM(html, { url: 'https://extension.test/options.html', runScripts: 'outside-only' });
  const w = dom.window;
  let ytGlossaryModel = '';
  const models = [{ id: 'neuralwatt:deepseek-v4.1-flash', label: 'DeepSeek V4.1 Flash (Neuralwatt)' }];
  w.chrome = { runtime: { async sendMessage(message) {
    if (message.type === 'settings:get') return { paired: false, state: null };
    if (message.type === 'translation:settings') return { ok: true, enabled: true, hasOpenRouterKey: false, hasGeminiKey: false, hasAnthropicKey: false, hasNeuralwattKey: true, hasApiKey: true, model: models[0].id, contextModel: '', imageModel: models[0].id, imageModels: models, models };
    if (message.type === 'youtube:settings') return { ok: true, settings: { enabled: true, model: models[0].id, glossaryModel: ytGlossaryModel, translate: true, register: 'auto', speakers: false, glossarySonnet: false, fontScale: 1, position: 'default', showOriginal: false, rolling: false, localAsr: true, speakerColors: true } };
    if (message.type === 'youtube:update') { ytGlossaryModel = message.patch.glossaryModel ?? ytGlossaryModel; return { ok: true, settings: { enabled: true, model: models[0].id, glossaryModel: ytGlossaryModel, translate: true, register: 'auto', speakers: false, glossarySonnet: false, fontScale: 1, position: 'default', showOriginal: false, rolling: false, localAsr: true, speakerColors: true } }; }
    return { ok: true };
  } } };
  for (const source of sources) w.eval(source);
  w.eval(optionsSource);
  await new Promise(r => setTimeout(r, 10));
  const select = w.document.querySelector('#youtube-glossaryModel');
  select.value = 'gemini:gemini-4-hydrogen';
  select.dispatchEvent(new w.Event('change', { bubbles: true }));
  await new Promise(r => setTimeout(r, 10));
  assert.equal(ytGlossaryModel, 'gemini:gemini-4-hydrogen');
  assert.match(w.document.querySelector('#youtube-glossaryModel-key-meta').textContent, /API 키 필요/);
  assert.match(w.document.querySelector('#translation-gemini-key-uses').textContent, /YouTube 용어 목록/);
  dom.window.close();
});
