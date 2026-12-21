(() => {
"use strict";
const { requestBudget } = globalThis.LakomicsYouTube.deadline;
const { buildChunkPrompt, buildGlossaryPrompt } = globalThis.LakomicsYouTube.prompts;
const { validateChunk, validateGlossary } = globalThis.LakomicsYouTube.results;

const API_URL = "https://api.neuralwatt.com/v1/chat/completions";
const MAX_RETRIES = 2;
const MAX_RETRY_WAIT_MS = 60000;

function apiModel(model) {
  return String(model || "").replace(/^neuralwatt:/, "");
}

function buildRequestBody(args) {
  const { system, userText, schema } = buildChunkPrompt(args);
  return {
    model: apiModel(args.model),
    temperature: 0.2,
    max_tokens: 16000,
    reasoning_effort: "none",
    messages: [
      { role: "system", content: system },
      { role: "user", content: userText },
    ],
    response_format: {
      type: "json_schema",
      json_schema: { name: "youtube_subtitles_chunk", strict: true, schema },
    },
  };
}

function buildGlossaryBody(args) {
  const { system, userText, schema } = buildGlossaryPrompt(args);
  return {
    model: apiModel(args.model),
    temperature: 0.2,
    max_tokens: 4000,
    reasoning_effort: "none",
    messages: [
      { role: "system", content: system },
      { role: "user", content: userText },
    ],
    response_format: {
      type: "json_schema",
      json_schema: { name: "youtube_subtitles_glossary", strict: true, schema },
    },
  };
}

function apiError(message, extra = {}) {
  return Object.assign(new Error(message), extra);
}

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function retryDelayMs(response, attempt) {
  const header = response.headers && response.headers.get ? response.headers.get("retry-after") : null;
  const seconds = typeof header === "string" && header.trim() ? Number(header) : NaN;
  if (Number.isFinite(seconds) && seconds >= 0) return Math.min(seconds * 1000, MAX_RETRY_WAIT_MS);
  return 1000 * 2 ** attempt;
}

async function httpError(response) {
  let detail = "", code = "";
  try {
    const body = await response.json();
    detail = body?.error?.message || "";
    code = body?.error?.code || body?.error?.type || "";
  } catch (err) {
    if (err?.name === "AbortError") throw err;
  }
  const status = response.status;
  let message;
  if (status === 401 || status === 403) message = "API 키가 올바르지 않아요. 옵션에서 확인해 주세요.";
  else if (status === 402) message = "API 잔액이 부족해요. Neuralwatt 크레딧을 확인해 주세요.";
  else if (status === 429) message = "요청이 너무 많아요. 잠시 후 다시 시도해 주세요.";
  else message = `API 오류가 났어요 (${status}). 잠시 후 다시 시도해 주세요.`;
  console.warn("[Lakomics YouTube] Neuralwatt API error", status, code, detail);
  return apiError(message, { status, code, detail });
}

function extractUsage(raw, energy) {
  const input = Number.isFinite(raw?.prompt_tokens) ? raw.prompt_tokens : 0;
  const output = Number.isFinite(raw?.completion_tokens) ? raw.completion_tokens : 0;
  const cached = Number.isFinite(raw?.prompt_tokens_details?.cached_tokens) ? raw.prompt_tokens_details.cached_tokens : 0;
  const energyKwh = Number.isFinite(energy?.energy_kwh) && energy.energy_kwh > 0 ? energy.energy_kwh
    : Number.isFinite(energy?.energy_joules) && energy.energy_joules > 0 ? energy.energy_joules / 3600000 : 0;
  return {
    input_tokens: input, output_tokens: output,
    ...(cached > 0 ? { cached_tokens: cached } : {}),
    ...(energyKwh > 0 ? { energy_kwh: energyKwh } : {}),
  };
}

async function requestJson({ apiKey, requestBody, sleep = defaultSleep, kind = "chunk", clock, budget = requestBudget(kind, clock) }) {
  const body = JSON.stringify(requestBody);
  const headers = {
    "content-type": "application/json",
    authorization: `Bearer ${apiKey}`,
  };

  let data;
  const sharedCooldown = !clock && sleep === defaultSleep;
  for (let attempt = 0; ; attempt++) {
    try {
      if (sharedCooldown) await globalThis.LakomicsYouTube.provider?.waitCooldown?.("neuralwatt", budget, sleep, clock);
      const result = await budget.run(async (signal) => {
        const response = await fetch(API_URL, { method: "POST", headers, body, signal, credentials: "omit", redirect: "error" });
        if (response.ok) return { data: await response.json() };
        return { response, failure: await httpError(response) };
      });
      if (result.data) { data = result.data; break; }
      const { response, failure } = result;
      if ((response.status === 429 || response.status >= 500) && attempt < MAX_RETRIES) {
        const delay = retryDelayMs(response, attempt);
        if (sharedCooldown && response.status === 429) globalThis.LakomicsYouTube.provider?.noteRateLimit?.("neuralwatt", delay, clock);
        await budget.wait(delay, sleep);
        continue;
      }
      throw failure;
    } catch (err) {
      if (err?.code !== "timeout" || attempt >= MAX_RETRIES || !budget.remaining()) throw err;
      await budget.wait(1000 * 2 ** attempt, sleep);
    }
  }

  const usage = extractUsage(data?.usage, data?.energy);
  const choice = Array.isArray(data?.choices) ? data.choices[0] : null;
  const finishReason = choice?.finish_reason;
  if (finishReason === "content_filter" || choice?.message?.refusal) {
    throw apiError("모델이 이 자막의 처리를 거부했어요.", { code: "refusal", usage });
  }
  if (finishReason === "length") {
    throw apiError("응답이 너무 길어서 잘렸어요.", { code: "max_tokens", usage });
  }

  const raw = choice?.message?.content;
  if (raw == null || raw === "") throw apiError("모델 응답에 텍스트가 없어요.", { usage });

  let parsed;
  try {
    parsed = typeof raw === "string" ? JSON.parse(raw) : raw;
  } catch {
    throw apiError("모델 응답을 읽을 수 없어요.", { usage });
  }
  return { parsed, usage };
}

async function callNeuralwatt({ apiKey, model, chunk, mode = "clean", register = null, context = [], following = [], speakers = false, glossary = [], meta = null, retryNote = "", sleep = defaultSleep, clock, budget }) {
  const { parsed, usage } = await requestJson({ apiKey, sleep, clock, budget,
    requestBody: buildRequestBody({ model, chunk, mode, register, context, following, speakers, glossary, meta, retryNote }) });
  return validateChunk(parsed, usage);
}

async function callGlossary({ apiKey, model, transcript, meta = null, userTerms = [], sleep = defaultSleep, clock, budget }) {
  const { parsed, usage } = await requestJson({ apiKey, sleep, clock, budget, kind: "glossary",
    requestBody: buildGlossaryBody({ model, transcript, meta, userTerms }) });
  return validateGlossary(parsed, usage);
}

(globalThis.LakomicsYouTube ??= {}).neuralwatt = { API_URL, buildRequestBody, buildGlossaryBody, callNeuralwatt, callGlossary };
})();
