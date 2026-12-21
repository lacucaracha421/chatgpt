(() => {
  "use strict";
  function createController({ doc = document, win = window, css, collector, send, initialSettings, watchSession }) {
    const model = globalThis.LakomicsContextModel;
    const surfaces = globalThis.LakomicsContextSurfaces.createSurfaces({ doc, win, css });
    const alive = context => !context.departed && context.href === win.location.href;
    const translator = globalThis.LakomicsContextImage.create({ doc, win, send, surfaces, collector, watchSession, alive });
    const page = globalThis.LakomicsContextPage?.create({ doc, win, send, surfaces, collector, settings: () => ({}), watchSession });
    let config, target, request = 0, cachedSettings = null;
    globalThis.chrome?.storage?.onChanged?.addListener?.((changes, area) => {
      if (area === "local" && changes["lakomics:translation:v1"]) cachedSettings = null;
    });

    function allowed() {
      return config.enabled && !model.excluded(model.topHostname(win), config.excludedHosts);
    }
    function update(value) {
      config = { enabled: value?.imageEnabled !== false, excludedHosts: model.hosts(value?.excludedHosts) };
      if (!allowed()) {
        request++;
        target = null;
        cachedSettings = null;
        translator.close();
      }
    }
    update(initialSettings);

    const source = image => image.currentSrc || image.src;
    function translateImage(image, origin, event, touch = true) {
      if (!allowed() || !event?.isTrusted || !image?.isConnected || !source(image)) return false;
      const context = { image, imageUrl: source(image), href: win.location.href, touch };
      const id = ++request;
      const error = label => surfaces.toast(origin, image).show(label, { error: true });
      if (context.imageUrl.startsWith("http:")) {
        error("HTTPS 이미지에서만 번역할 수 있어요");
        return false;
      }
      if (cachedSettings) {
        context.imageModel = cachedSettings.imageModel;
        context.imageCover = cachedSettings.imageCover;
        void Promise.resolve(translator.translate(context, event)).catch(() => {
          if (id === request && alive(context)) error("이미지를 번역하지 못했어요. 다시 시도해 주세요.");
        });
        return true;
      }
      void send({ type: "translation:settings" }).then(settings => {
        if (id !== request || !alive(context) || !image.isConnected || source(image) !== context.imageUrl) return;
        if (!settings?.ok) return error("번역 설정을 불러오지 못했어요. 페이지를 새로고침해 주세요.");
        if (!settings.hasImageApiKey) return send({ type: "context:settings" });
        cachedSettings = { imageModel: settings.imageModel, imageCover: settings.imageCover };
        context.imageModel = settings.imageModel;
        context.imageCover = settings.imageCover;
        return translator.translate(context, event);
      }).catch(() => {
        if (id === request && alive(context)) error("이미지를 번역하지 못했어요. 다시 시도해 주세요.");
      });
      return true;
    }

    // A native click supplies the URL and frame, but not the element. Keep the
    // exact target for repeated images and open shadow roots. Never cancel input.
    function remember(event) {
      if (!event.isTrusted) return;
      target = null;
      if (!allowed()) return;
      const image = event.composedPath().find(node => node.tagName === "IMG");
      if (image) target = { image, event, href: win.location.href, origin: { x: event.clientX, y: event.clientY } };
    }
    function onMessage(message, sender, respond) {
      if (sender.id !== chrome.runtime.id || sender.tab) return;
      if (message?.type === "page:translate") {
        page?.activate({ target: doc.body || doc.documentElement }, { x: 24, y: 24 },
          { engine: message.engine === "ai" ? "ai" : "google", toggle: message.toggle === true });
        respond?.({ ok: true });
        return;
      }
      if (message?.type !== "image:translate") return;
      const hit = target;
      target = null;
      if (!allowed()) {
        if (config.enabled) surfaces.toast({ x: 24, y: 24 }, doc.body).show("이미지 번역에서 제외한 사이트예요", { error: true });
      } else if (hit && alive(hit) && hit.image.isConnected && source(hit.image) === message.srcUrl) {
        translateImage(hit.image, hit.origin, hit.event, false);
      } else {
        surfaces.toast({ x: 24, y: 24 }, doc.body).show("이미지를 다시 우클릭해 주세요", { error: true });
      }
      respond?.();
    }
    win.addEventListener("contextmenu", remember, { capture: true, passive: true });
    chrome.runtime.onMessage?.addListener(onMessage);
    return { translateImage, page, update, allowed };
  }
  globalThis.LakomicsContextMenu = { createController };
})();
