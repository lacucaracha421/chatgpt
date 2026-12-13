(() => {
  "use strict";
  chrome.runtime.onMessage.addListener((message, sender, respond) => {
    if (message?.type !== "context:offscreen") return;
    // Only extension-owned service messages can reach this document. Page scripts
    // never receive its handle or any API/connection credentials.
    if (sender.id !== chrome.runtime.id || sender.tab) { respond({ ok: false, code: "forbidden_sender" }); return; }
    try {
      if (message.operation === "clipboard" && typeof message.text === "string") {
        const textarea = document.createElement("textarea"); textarea.value = message.text; document.body.append(textarea); textarea.select();
        let ok;
        try { ok = document.execCommand("copy"); } finally { textarea.remove(); }
        respond({ ok: ok === true, ...(!ok ? { code: "clipboard_failed" } : {}) });
      } else respond({ ok: false, code: "unknown_operation" });
    } catch { respond({ ok: false, code: "offscreen_failed" }); }
  });
})();
