(() => {
  "use strict";
  const OFFSCREEN = "src/context-menu/offscreen.html";
  let creating = null, offscreenJobs = Promise.resolve();
  function contentSender(sender) {
    try {
      if (sender.id !== chrome.runtime.id || !Number.isInteger(sender.tab?.id)) return false;
      if (["https:", "http:"].includes(new URL(sender.url).protocol)) return true;
      return ["about:blank", "about:srcdoc"].includes(sender.url) && sender.frameId > 0 && Boolean(safeUrl(sender.tab.url)) && Boolean(safeUrl(sender.origin));
    }
    catch { return false; }
  }
  function callbackCall(invoke) {
    return new Promise((resolve, reject) => { try { invoke(value => chrome.runtime.lastError ? reject(new Error(chrome.runtime.lastError.message)) : resolve(value)); } catch (error) { reject(error); } });
  }
  async function ensureOffscreen() {
    if (creating) return creating;
    creating = (async () => {
      const contexts = await chrome.runtime.getContexts({ contextTypes: ["OFFSCREEN_DOCUMENT"], documentUrls: [chrome.runtime.getURL(OFFSCREEN)] });
      if (!contexts.length) await chrome.offscreen.createDocument({ url: OFFSCREEN, reasons: ["CLIPBOARD"], justification: "Copy translated image text when the page clipboard is unavailable." });
    })();
    try { await creating; } finally { creating = null; }
  }
  function offscreen(operation, value) {
    const result = offscreenJobs.then(async () => {
      await ensureOffscreen();
      return callbackCall(callback => chrome.runtime.sendMessage({ type: "context:offscreen", operation, ...value }, callback));
    });
    offscreenJobs = result.catch(() => {}); return result;
  }
  function safeUrl(value) {
    try { const url = new URL(value); return ["https:", "http:"].includes(url.protocol) && !url.username && !url.password ? url.href : null; }
    catch { return null; }
  }
  async function handle(message, sender) {
    if (!contentSender(sender)) return { ok: false, code: "forbidden_sender" };
    try {
      if (message.type === "context:settings") {
        await chrome.tabs.create({ url: chrome.runtime.getURL("options/options.html") + "#image-key" }); return { ok: true };
      }
      if (message.type === "context:clipboard") {
        if (typeof message.text !== "string" || !message.text || message.text.length > 40000) return { ok: false, code: "invalid_text" };
        return await offscreen("clipboard", { text: message.text });
      }
      return { ok: false, code: "unknown_message" };
    } catch { return { ok: false, code: "browser_action_failed" }; }
  }
  globalThis.LakomicsContextBackground = { handle };
})();
