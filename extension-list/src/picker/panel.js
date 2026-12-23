(() => {
  "use strict";
  // The Arca Live picker panel: a docked panel in a closed shadow root. It browses the PC
  // library through the extension's service worker (never a direct page request), collects an
  // ordered selection and hands pictures to the post body one at a time.
  const Model = globalThis.LakomicsPickerModel;
  const SVG = "http://www.w3.org/2000/svg";
  const ICONS = {
    folder: "M3 6h6l2 2h10v11H3z", chevron: "M6 9l6 6 6-6", close: "M6 6l12 12M18 6L6 18", refresh: "M20 11a8 8 0 1 0-2 7M20 3v8h-8",
    enter: "M21 5v10H4m6-6-6 6 6 6", pin: "M8 3h8v7l3 5H5l3-5zM12 15v6", time: "M3 10a9 9 0 1 1 2 8M3 4v6h6M12 7v6l4 2",
    keys: "M2 5h20v14H2zM6 9h.3M10 9h.3M14 9h.3M18 9h.3M8 15h8", sort: "M4 6h12M4 11h8M4 16h4M18 10v10m-4-4 4 4 4-4",
    shuffle: "M3 6h2c6 0 8 12 14 12h2m-4-4 4 4-4 4M3 18h2c6 0 8-12 14-12h2m-4-4 4 4-4 4", check: "M5 12l4 4L19 6", alert: "M12 8v5M12 17h.01M3 20L12 4l9 16z",
    search: "M10.5 17a6.5 6.5 0 1 1 0-13 6.5 6.5 0 0 1 0 13zM15.5 15.5L21 21", right: "M9 6l6 6-6 6", left: "M15 6l-6 6 6 6",
    image: "M3 3h18v18H3zM3 17l6-6 4 4 3-3 5 5M16 7h.01", plug: "M9 2v5M15 2v5M6 7h12v4a6 6 0 0 1-12 0zM12 17v5",
    character: "M8.5 7.5a3.5 3.5 0 1 1 7 0 3.5 3.5 0 0 1-7 0zM5 20v-1a5 5 0 0 1 5-5h4a5 5 0 0 1 5 5v1z",
    group: "M10 8a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM2 20v-.5A4.5 4.5 0 0 1 6.5 15h1a4.5 4.5 0 0 1 4.5 4.5V20zM15 5.2a3 3 0 0 1 0 5.6M16.5 15a4.5 4.5 0 0 1 4.5 4.5V20h-5",
  };
  const MARK = "M2 2h8v2H4v16h14v-6h2v8H2zM8 8h12v4H8z";
  const PANEL_WIDTH = 400, MIN_WIDTH = 264, MAX_WIDTH = 480, RAIL_WIDTH = 56, RETRY_MS = 5000, DECODE_CAP_MS = 1500, SKELETON_MS = 300;
  const portrait = win => win.innerWidth < 900 && win.innerHeight > win.innerWidth;
  const sheetHeights = height => [0, 72, Math.round(height * .55), height - 36];
  function snapSheet(height, velocity, viewportHeight) {
    const points = sheetHeights(viewportHeight);
    if (Math.abs(velocity) > .4) return velocity > 0 ? (points.find(point => point > height + 1) ?? points[3]) : ([...points].reverse().find(point => point < height - 1) ?? 0);
    return points.reduce((best, point) => Math.abs(point - height) < Math.abs(best - height) ? point : best);
  }
  const caretScroll = (bottom, height, viewportHeight) => height === viewportHeight - 36 ? 0 : Math.max(0, bottom - (viewportHeight - height - 24));

  function h(doc, tag, attrs = {}, ...kids) {
    const node = doc.createElement(tag);
    for (const [key, value] of Object.entries(attrs)) {
      if (value == null || value === false) continue;
      if (key === "class") node.className = value;
      else if (key === "style") node.style.cssText = value;
      else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
      else node.setAttribute(key, value === true ? "" : String(value));
    }
    node.append(...kids.flat().filter(kid => kid != null && kid !== false));
    return node;
  }
  function icon(doc, name, cls = "ic") {
    const svg = doc.createElementNS(SVG, "svg");
    svg.setAttribute("viewBox", "0 0 24 24"); svg.setAttribute("class", cls); svg.setAttribute("aria-hidden", "true");
    const path = doc.createElementNS(SVG, "path"); path.setAttribute("d", ICONS[name]); svg.append(path); return svg;
  }
  function markIcon(doc) {
    const svg = doc.createElementNS(SVG, "svg");
    svg.setAttribute("viewBox", "0 0 22 24"); svg.setAttribute("class", "lk-mark"); svg.setAttribute("aria-hidden", "true");
    const path = doc.createElementNS(SVG, "path"); path.setAttribute("d", MARK); path.setAttribute("fill", "currentColor"); svg.append(path); return svg;
  }

  function createPanel({ doc = document, win = window, css = globalThis.LakomicsPickerCss || "", send, storage = null, editor, inserter, detectTheme = () => "light", onOpenChange = () => {}, timers = {} } = {}) {
    const setTimer = timers.set || ((fn, ms) => win.setTimeout(fn, ms)), clearTimer = timers.clear || (id => win.clearTimeout(id));
    const selection = Model.createSelection(), seen = Model.createSeen(), jobs = Model.createJobs();
    const thumbs = new Map();
    const touch = Boolean(win.navigator.maxTouchPoints || win.matchMedia?.("(pointer: coarse)").matches);
    const recent = [];
    let previewTimer = null, cancelReorder = null;
    const touchLayout = () => touch || s.sheet;
    const s = { panelWidth: PANEL_WIDTH, width: PANEL_WIDTH, columns: 3, folded: false, overlay: false, dragging: false, folders: [], characters: [], folderId: null, scopeKind: null, scopeId: null, include: true, order: "random", nextOffset: null, gridKey: null, batchLoading: false, body: "loading", error: null, batch: [], allSeen: false, popover: false, notice: null, inserted: new Set(), focus: 0, jobVisible: false, running: false, hasGrid: false, expanded: new Set(), query: "", cursor: 0, settled: false };
    Object.assign(s, { sheet: false, sheetLevel: "half", sheetHeight: 0, keyboard: false });
    let keyboardRestore = null, keyboardInPanel = false, viewportBaseline = win.innerHeight, viewportWidth = win.innerWidth, sheetDrag = null, suppressClick = false, scrollFrame = null;
    let host = null, root = null, ui = {}, isOpen = false, opening = false, loadToken = 0, retryTimer = null, themeObserver = null, pushed = false, leaveTimer = null, resizeFrame = null, fillFrame = null, filling = false;
    const reduced = () => Boolean(win.matchMedia?.("(prefers-reduced-motion: reduce)").matches);
    const message = async payload => { try { return await send(payload); } catch { return { ok: false, kind: "offline" }; } };
    const announce = text => { if (ui.live) ui.live.textContent = text; };
    // The chosen scope: a folder, or a character or group of the PC library. `folderId` stays the
    // folder's id for a folder scope and is null otherwise.
    const scope = () => (s.scopeKind && s.scopeId ? { kind: s.scopeKind, id: s.scopeId } : null);
    const current = () => Model.findScope(s.folders, s.characters, scope());
    let prefetch = null, loadingItems = [];
    const batchKey = () => JSON.stringify([s.scopeKind, s.scopeId, s.include, s.order]);
    function discardPrefetch() { prefetch = null; loadingItems = []; ++loadToken; s.batchLoading = false; busy?.end(); skeleton?.end(); releaseThumbs(keepIds()); }
    function setScope(kind, id) { discardPrefetch(); s.scopeKind = id ? kind : null; s.scopeId = id || null; s.folderId = kind === "folder" ? id : null; }
    function scopeAncestors() {
      const entry = current();
      if (!entry) return [];
      if (s.scopeKind === "folder") return Model.ancestorIds(s.folders, s.scopeId);
      return [entry.seriesId, ...Model.ancestorIds(s.folders, entry.seriesId), ...(entry.groupId ? [entry.groupId] : [])];
    }

    // ---- persistence ---------------------------------------------------------------------
    async function loadView() {
      try {
        const stored = (await storage?.get([Model.VIEW_KEY]))?.[Model.VIEW_KEY];
        if (stored && typeof stored === "object") {
          const remembered = Model.cleanScope(stored.scope);
          if (remembered && remembered.kind !== "folder") setScope(remembered.kind, remembered.id);
          else setScope("folder", Model.validId(stored.folderId) ? stored.folderId : null);
          s.include = stored.includeDescendants !== false;
          s.order = stored.order === "newest" ? "newest" : "random";
          s.panelWidth = clampWidth(stored.panelWidth); s.folded = stored.folded === true;
        }
      } catch {}
    }
    function saveView() {
      const view = { folderId: s.folderId, includeDescendants: s.include, order: s.order, panelWidth: s.panelWidth, folded: s.folded };
      if (s.scopeKind && s.scopeKind !== "folder") view.scope = { kind: s.scopeKind, id: s.scopeId };
      try { void storage?.set({ [Model.VIEW_KEY]: view }); } catch {}
    }

    // ---- thumbnails ----------------------------------------------------------------------
    async function pool(list, size, work) {
      let next = 0;
      await Promise.all(Array.from({ length: Math.min(size, list.length) }, async () => { while (next < list.length) { const item = list[next++]; await work(item); } }));
    }
    async function ensureThumb(item) {
      if (thumbs.has(item.assetId)) return true;
      const reply = typeof item.thumbBase64 === "string" ? { ok: true, base64: item.thumbBase64, mime: item.thumbMime || "image/webp" } : await message({ type: "picker:thumb", assetId: item.assetId });
      if (!reply?.ok) return false;
      if (thumbs.has(item.assetId)) return true;
      try { thumbs.set(item.assetId, win.URL.createObjectURL(new win.Blob([Model.fromBase64(reply.base64)], { type: reply.mime }))); return true; } catch { return false; }
    }
    function releaseThumbs(keep) {
      for (const [id, url] of thumbs) if (!keep.has(id)) { try { win.URL.revokeObjectURL(url); } catch {} thumbs.delete(id); }
    }
    const keepIds = () => new Set([...s.batch.map(item => item.assetId), ...loadingItems.map(item => item.assetId), ...(prefetch?.items || []).map(item => item.assetId), ...selection.ids(), ...jobs.rows().map(row => row.id)]);

    // ---- DOM: build once -----------------------------------------------------------------
    function mount() {
      host = h(doc, "div", { id: "lakomics-arca-picker" });
      host.style.cssText = `position:fixed;top:0;right:0;bottom:0;width:${s.panelWidth}px;z-index:2147483646;contain:layout style;`;
      host.dataset.theme = detectTheme(doc);
      host.dataset.touch = String(touch);
      root = host.attachShadow({ mode: "closed" });
      if (win.CSSStyleSheet?.prototype.replaceSync) { const sheet = new win.CSSStyleSheet(); sheet.replaceSync(css); root.adoptedStyleSheets = [sheet]; }
      else root.append(h(doc, "style", {}, css));
      ui.path = h(doc, "span", { class: "path" });
      ui.kindIcon = icon(doc, "folder"); shownKind = "folder";
      ui.count = h(doc, "span", { class: "cnt" });
      ui.folderBtn = h(doc, "button", { type: "button", class: "folder", "aria-haspopup": "tree", "aria-expanded": "false", onclick: () => (s.popover ? closePopover() : openPopover()) }, ui.kindIcon, ui.path, ui.count, icon(doc, "chevron"));
      ui.fold = h(doc, "button", { type: "button", class: "cbtn sq", "aria-label": "접기", onclick: () => setFolded(true) }, icon(doc, "right"));
      ui.close = h(doc, "button", { type: "button", class: "cbtn sq", "aria-label": "닫기", onclick: () => close() }, icon(doc, "close"));
      ui.scope = h(doc, "button", { type: "button", class: "scope", role: "switch", "aria-checked": "true", onclick: () => setInclude(!s.include) }, h(doc, "span", { class: "sw" }), h(doc, "span", {}, "하위 폴더 포함"));
      ui.order = h(doc, "div", { class: "order", role: "radiogroup", "aria-label": "그림 정렬" },
        ...["random", "newest"].map(order => h(doc, "button", { type: "button", role: "radio", "data-order": order,
          onclick: () => void setOrder(order), onkeydown: event => {
            if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
            event.preventDefault(); event.stopPropagation();
            const next = s.order === "random" ? "newest" : "random";
            void setOrder(next); ui.order.querySelector(`[data-order="${next}"]`).focus();
          } }, icon(doc, order === "random" ? "shuffle" : "sort"), order === "random" ? "랜덤" : "최신순")));
      ui.shortcuts = h(doc, "div", { class: "shortcuts" });
      ui.history = h(doc, "button", { type: "button", class: "cbtn history", "aria-expanded": "false", onclick: () => openPopover(true) }, icon(doc, "time"), "최근");
      ui.body = h(doc, "div", { class: "body" });
      ui.job = h(doc, "div", { class: "job", hidden: true, "aria-label": "넣기 진행" });
      ui.tray = h(doc, "div", { class: "tray", hidden: true });
      ui.note = h(doc, "div", { class: "note", role: "status", hidden: true });
      ui.other = h(doc, "button", { type: "button", class: "cbtn", "aria-keyshortcuts": "R", onclick: () => refresh() }, icon(doc, "refresh"), "다른 그림", h(doc, "span", { class: "kb", "aria-hidden": "true" }, "R"));
      ui.busy = h(doc, "span", { class: "busy", hidden: true }, "불러오는 중");
      ui.insert = h(doc, "button", { type: "button", class: "btn primary", onclick: () => void insertSelected() }, "본문에 넣기");
      ui.live = h(doc, "div", { class: "sr", "aria-live": "polite", role: "status" });
      const foot = h(doc, "div", { class: "foot" }, ui.other, ui.busy, h(doc, "span", { class: "sp" }), ui.insert);
      ui.lk = h(doc, "div", { class: "lk", role: "complementary", "aria-label": "Lakomics 그림 넣기" },
        h(doc, "div", { class: "lk-head" }, markIcon(doc), h(doc, "strong", {}, "Lakomics"), h(doc, "span", { class: "caption" }, "그림 넣기"), ui.fold, ui.close),
        ui.folderBtn, h(doc, "div", { class: "fast" }, ui.shortcuts, ui.history),
        h(doc, "div", { class: "lk-sub" }, ui.scope, ui.order), ui.body, ui.job, ui.note, h(doc, "div", { class: "actions" }, ui.tray, foot), ui.live);
      ui.railItems = h(doc, "div", { class: "rail-items", "aria-label": "선택한 그림" });
      ui.railCount = h(doc, "span", { class: "rail-count", "aria-live": "polite" });
      ui.railInsert = h(doc, "button", { type: "button", class: "btn primary", onclick: () => void insertSelected() }, "넣기");
      ui.expand = h(doc, "button", { type: "button", class: "cbtn sq", "aria-label": "펼치기", onclick: () => setFolded(false) }, icon(doc, "left"));
      ui.rail = h(doc, "div", { class: "rail" }, ui.expand, ui.railItems, ui.railCount, ui.railInsert);
      ui.resize = h(doc, "div", { class: "resize", role: "separator", tabindex: "0", "aria-label": "패널 너비", "aria-orientation": "vertical", "aria-valuemin": MIN_WIDTH, "aria-valuemax": MAX_WIDTH,
        ondblclick: () => changeWidth(PANEL_WIDTH, true), onkeydown: event => {
          if (!["ArrowLeft", "ArrowRight"].includes(event.key)) return;
          event.preventDefault(); event.stopPropagation(); changeWidth(s.width + (event.key === "ArrowLeft" ? 16 : -16), true);
        } });
      installResize();
      ui.clip = h(doc, "div", { class: "clip" }, ui.lk, ui.rail);
      ui.dock = h(doc, "div", { class: "dock" }, ui.clip, ui.resize);
      ui.handle = h(doc, "button", { type: "button", class: "sheet-handle", "aria-label": "시트 접기 또는 펼치기", onclick: () => {
        if (!suppressClick) { if (s.folded) expandBar(); else setSheetLevel("bar"); }
      } }, h(doc, "span"));
      ui.scrim = h(doc, "div", { class: "sheet-scrim", onclick: () => setSheetLevel("half") });
      ui.caret = h(doc, "div", { class: "remembered-caret", hidden: true, "aria-hidden": "true" });
      ui.spacer = h(doc, "div", { "aria-hidden": "true", hidden: true });
      doc.body.append(ui.spacer);
      root.append(ui.scrim, ui.dock, ui.caret); ui.dock.append(ui.handle);
      installSheetDrag();
      ui.rail.addEventListener("click", event => { if (s.sheet && !suppressClick && !event.target.closest("button")) expandBar(); });
      ui.railInsert.addEventListener("pointerdown", event => { if (s.sheet) event.preventDefault(); });
      ui.railInsert.addEventListener("mousedown", event => { if (s.sheet) event.preventDefault(); });
      swipeToClose(ui.lk, () => close({ animate: false }));
      root.addEventListener("keydown", onKey);
      busy = Model.createDelayedBusy({ show: () => { ui.busy.hidden = false; }, hide: () => { ui.busy.hidden = true; }, setTimer, clearTimer });
      skeleton = Model.createDelayedBusy({ delay: SKELETON_MS, minShow: 0, show: () => { if (!s.hasGrid) showSkeleton(); }, hide: () => {}, setTimer, clearTimer });
      doc.documentElement.append(host);
    }
    let busy = null, skeleton = null, shownKind = "folder";

    // ---- rendering of small parts --------------------------------------------------------
    function renderPath() {
      const parts = Model.scopeParts(s.folders, s.characters, scope());
      const kind = s.scopeKind === "character" || s.scopeKind === "group" ? s.scopeKind : "folder";
      if (kind !== shownKind) { const next = icon(doc, kind); ui.kindIcon.replaceWith(next); ui.kindIcon = next; shownKind = kind; }
      ui.path.replaceChildren();
      const pins = s.folders.filter(f => f.pinned).sort((a, b) => (a.pinOrder ?? Infinity) - (b.pinOrder ?? Infinity));
      const shortcuts = (pins.length ? pins : s.folders.filter(f => !f.parentId)).slice(0, 3);
      ui.shortcuts.replaceChildren(pins.length ? icon(doc, "pin") : icon(doc, "folder"),
        ...shortcuts.map(f => h(doc, "button", { type: "button", class: "cbtn", title: f.name, "aria-pressed": String(f.id === s.folderId), onclick: () => chooseScope("folder", f.id) }, f.name)));
      ui.history.disabled = !recent.length;
      if (!parts.length) { ui.path.append(h(doc, "span", { class: "none" }, "폴더·캐릭터 선택")); return; }
      if (parts.length > 1) ui.path.append(h(doc, "span", { class: "par" }, parts.slice(0, -1).join(" › ") + " › "));
      ui.path.append(h(doc, "span", { class: "leaf" }, parts[parts.length - 1]));
    }
    function renderScope() {
      ui.scope.setAttribute("aria-checked", String(s.include)); ui.scope.firstChild.classList.toggle("on", s.include);
      // The sub-folder switch only means something for folders; it is hidden (the count keeps its place) otherwise.
      ui.scope.hidden = s.scopeKind === "character" || s.scopeKind === "group";
      ui.order.querySelectorAll("button").forEach(button => {
        const selected = button.dataset.order === s.order;
        button.setAttribute("aria-checked", String(selected)); button.tabIndex = selected ? 0 : -1;
      });
      const entry = current();
      ui.count.textContent = entry ? Model.formatCount(Model.scopeCount(entry, s.scopeKind, s.include)) + "장" + (s.order === "newest" ? (s.gridKey === batchKey() && s.nextOffset === null ? " · 끝" : "") : s.allSeen ? " · 모두 봄" : "") : "";
    }
    function renderFooter() {
      const count = selection.size;
      ui.insert.textContent = count ? `본문에 넣기 (${count}장)` : "본문에 넣기";
      ui.insert.disabled = !count || s.running;
      const otherLabel = s.order === "newest" ? "새로고침" : "다른 그림";
      ui.other.setAttribute("aria-label", otherLabel);
      ui.other.replaceChildren(icon(doc, "refresh"), otherLabel, h(doc, "span", { class: "kb", "aria-hidden": "true" }, "R"));
      ui.other.disabled = !s.scopeId || s.running;
      renderRail();
    }
    function renderNotice() {
      ui.note.hidden = !s.notice; ui.note.replaceChildren();
      if (!s.notice) return;
      ui.note.append(icon(doc, "alert"), h(doc, "span", {}, s.notice.text));
      if (s.notice.retry) ui.note.append(h(doc, "button", { type: "button", class: "cbtn", onclick: () => { const retry = s.notice.retry; s.notice = null; renderNotice(); retry(); } }, "다시 시도"));
    }
    function setNotice(text, retry = null) { s.notice = text ? { text, retry } : null; renderNotice(); }
    function renderTray(reveal) {
      cancelReorder?.();
      closePreview();
      renderJobs();
      ui.tray.hidden = s.jobVisible || !selection.size;
      if (ui.tray.hidden) { ui.tray.replaceChildren(); return; }
      const previous = ui.tray.querySelector(".strip")?.scrollLeft || 0;
      const strip = h(doc, "div", { class: "strip", role: "list", "aria-label": "선택한 그림" });
      selection.ids().forEach((id, index) => {
        const cell = h(doc, "div", { class: "t", role: "listitem", tabindex: index === 0 ? "0" : "-1", "data-id": id, "aria-label": `${index + 1}번째 그림`,
          onclick: event => {
            const x = event.target.closest(".x");
            if (x && directHit(event, x)) removeFromSelection(id);
            else {
              const at = s.batch.findIndex(item => item.assetId === id);
              if (at >= 0) focusTile(at);
            }
          } },
          thumbs.has(id) ? h(doc, "img", { src: thumbs.get(id), alt: "", draggable: "false" }) : null,
          h(doc, "span", { class: "num" }, String(index + 1)),
          h(doc, "button", { type: "button", class: "x", "aria-label": "선택 해제", tabindex: "-1" }, icon(doc, "close")));
        bindPreview(cell, id);
        strip.append(cell);
      });
      const arrow = (step, label) => h(doc, "button", { type: "button", class: "cbtn sq", "aria-label": label,
        onclick: () => { strip.scrollLeft += step * strip.clientWidth; } }, icon(doc, step < 0 ? "left" : "right"));
      const prev = arrow(-1, "선택 목록 이전"), next = arrow(1, "선택 목록 다음");
      const sync = () => {
        prev.disabled = strip.scrollLeft <= 1;
        next.disabled = strip.scrollLeft + strip.clientWidth >= strip.scrollWidth - 1;
      };
      strip.onscroll = () => { closePreview(); sync(); };
      const clear = h(doc, "button", { type: "button", class: "cbtn", onclick: () => { selection.clear(); afterSelection(); } }, "전체 해제");
      ui.tray.replaceChildren(
        h(doc, "div", { class: "tray-title" }, h(doc, "strong", {}, `선택 ${selection.size}장`),
          h(doc, "small", {}, touchLayout() ? "길게 눌러 순서 변경" : "드래그로 순서 변경"), clear),
        h(doc, "div", { class: "tray-row" }, prev, strip, next));
      strip.scrollLeft = previous;
      const at = selection.numberOf(reveal);
      if (at) strip.children[at - 1]?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
      sync();
      installReorder(strip);
    }

    function movePick(id, to) {
      if (!selection.move(id, to)) return;
      afterSelection(id);
      const cells = ui.tray.querySelectorAll(".t");
      cells.forEach((node, i) => { node.tabIndex = i === to ? 0 : -1; });
      cells[to]?.focus({ preventScroll: true });
      announce(`${to + 1}번째로 이동`);
    }

    function installReorder(strip) {
      let drag, blockClick = false;
      function lift() {
        if (!drag || drag.scroll) return;
        closePreview();
        drag.cell.classList.add("dragging");
        blockClick = true;
      }
      strip.onpointerdown = event => {
        blockClick = false;
        const cell = event.target.closest(".t"), x = event.target.closest(".x");
        if (!cell || event.button || !event.isPrimary || (x && directHit(event, x))) return;
        cell.setPointerCapture(event.pointerId);
        drag = { cell, pointer: event.pointerId, x: event.clientX, y: event.clientY, left: strip.scrollLeft, timer: setTimer(lift, 320) };
      };
      strip.onpointermove = event => {
        if (!drag || drag.pointer !== event.pointerId) return;
        const dx = event.clientX - drag.x;
        if (!blockClick && Math.hypot(dx, event.clientY - drag.y) > 7) {
          clearTimer(drag.timer);
          if (event.pointerType === "mouse") lift();
          else { drag.scroll = true; blockClick = true; }
        }
        if (!blockClick) return;
        if (drag.scroll) { strip.scrollLeft = drag.left - dx; return; }
        const bounds = strip.getBoundingClientRect();
        if (event.clientX < bounds.left + 18) strip.scrollLeft -= 10;
        if (event.clientX > bounds.right - 18) strip.scrollLeft += 10;
        const cells = Array.from(strip.children);
        const at = cells.findIndex(c => event.clientX < c.getBoundingClientRect().right);
        drag.to = at < 0 ? cells.length - 1 : at;
        cells.forEach((c, i) => c.classList.toggle("target", i === drag.to));
      };
      cancelReorder = () => {
        if (!drag) return;
        clearTimer(drag.timer); drag = null;
        for (const cell of strip.children) cell.classList.remove("dragging", "target");
      };
      strip.onpointercancel = strip.onlostpointercapture = cancelReorder;
      strip.onpointerup = () => {
        if (!drag) return;
        const { cell, to } = drag;
        cancelReorder();
        if (to != null) movePick(cell.dataset.id, to);
      };
      strip.addEventListener("click", event => {
        if (blockClick && event.detail) { event.stopPropagation(); event.preventDefault(); }
      }, true);
    }


    function renderJobs() {
      const rows = jobs.rows();
      ui.job.hidden = !s.jobVisible || !rows.length; ui.job.replaceChildren();
      if (ui.job.hidden) return;
      const counts = jobs.counts();
      const head = h(doc, "div", { class: "slab" }, h(doc, "span", { class: "c" }, `본문에 넣기 ${counts.done}/${counts.total}`), h(doc, "span", { class: "rule" }));
      if (s.running) head.append(h(doc, "button", { type: "button", class: "cbtn", onclick: () => { jobs.stop(); } }, "중지"));
      ui.job.append(head);
      rows.forEach((row, index) => {
        const thumb = thumbs.get(row.id);
        const label = row.state === "ok" ? [icon(doc, "check"), h(doc, "span", { class: "sr" }, "넣음")] : row.state === "bad" ? ["실패", h(doc, "small", {}, Model.jobReason(row.reason))] : row.state === "up" ? [upShown.has(row.id) ? "올리는 중" : null] : ["대기"];
        const line = h(doc, "div", { class: "jr " + row.state, "data-id": row.id },
          h(doc, "span", { class: "num" + (row.state === "bad" ? " bad" : "") }, String(index + 1)),
          h(doc, "span", { class: "th" }, thumb ? h(doc, "img", { src: thumb, alt: "" }) : null),
          h(doc, "span", { class: "st" }, ...label));
        if (row.state === "bad" && !s.running) line.append(h(doc, "button", { type: "button", class: "cbtn", onclick: () => void insertSelected([row.id], false) }, "다시 시도"));
        ui.job.append(line);
      });
    }
    // "올리는 중" appears only after 400 ms and then stays at least 300 ms, like every busy label.
    const upTimers = new Map(), upShown = new Map();
    function setJobState(id, state, reason, order) {
      if (state === "up") {
        jobs.set(id, "up", ""); clearTimer(upTimers.get(id));
        upTimers.set(id, setTimer(() => { upTimers.delete(id); upShown.set(id, Date.now()); renderJobs(); }, 400));
        renderJobs(); return;
      }
      clearTimer(upTimers.get(id)); upTimers.delete(id);
      const shownAt = upShown.get(id); upShown.delete(id);
      const apply = () => {
        jobs.set(id, state, reason); renderJobs(); renderRail(); decorateTiles();
        if (state === "bad" && s.sheet) setSheetLevel("half");
        else if (state === "bad" && s.folded) setFolded(false, { focus: false });
        if (state === "ok") announce("1장 넣음"); else if (state === "bad") announce(`${order}번 실패`);
      };
      const wait = shownAt ? Math.max(0, 300 - (Date.now() - shownAt)) : 0;
      if (wait) setTimer(apply, wait); else apply();
    }
    function afterSelection(reveal) { s.jobVisible = false; renderTray(reveal); renderFooter(); decorateTiles(); }

    // ---- body: skeleton, grid, empty -----------------------------------------------------
    function showSkeleton() { ui.body.replaceChildren(h(doc, "div", { class: "skel", "aria-hidden": "true" }, ...Array.from({ length: 9 }, () => h(doc, "i")))); }
    function showEmpty({ title, hint = "", action = null }) {
      s.hasGrid = false; ui.grid = null;
      const box = h(doc, "div", { class: "empty", role: "status" }, icon(doc, "plug", "ic big"), h(doc, "b", {}, title), hint ? h(doc, "small", {}, hint) : null);
      for (const button of Array.isArray(action) ? action : action ? [action] : []) box.append(h(doc, "button", { type: "button", class: "btn", onclick: button.run }, button.label));
      ui.body.replaceChildren(box); renderFooter();
    }
    function decorate(tile, item, index) {
      const id = item.assetId, number = selection.numberOf(id), state = jobs.get(id);
      tile.classList.toggle("sel", number > 0);
      tile.setAttribute("aria-selected", String(number > 0));
      if (number) tile.setAttribute("aria-description", `${number}번째`); else tile.removeAttribute("aria-description");
      tile.querySelector(".num")?.remove(); tile.querySelector(".done")?.remove();
      if (number) tile.prepend(h(doc, "span", { class: "num" + (state === "bad" ? " bad" : "") }, String(number)));
      tile.querySelector(".quick").disabled = s.running;
      if (s.inserted.has(id)) tile.append(h(doc, "span", { class: "done", role: "img", "aria-label": "넣음", title: "넣음" }, icon(doc, "check")));
    }
    function buildTile(item, index) {
      const id = item.assetId, url = thumbs.get(id);
      const tile = h(doc, "div", { class: "tile", role: "gridcell", tabindex: index === s.focus ? "0" : "-1", "aria-label": `그림 ${index + 1}`, "data-id": id,
        onclick: event => { if (!s.running && !suppressClick && !event.target.closest(".quick")) toggle(id); }, onfocus: () => { s.focus = index; } },
        url ? h(doc, "img", { src: url, alt: "", draggable: "false" }) : null,
        h(doc, "button", { type: "button", class: "quick", title: "바로 넣기", "aria-label": "바로 넣기", tabindex: "-1", onclick: event => {
          if (suppressClick) return;
          if (!directHit(event, event.currentTarget)) { toggle(id); return; }
          void insertSelected([id]);
        } }, icon(doc, "enter")));
      bindPreview(tile, id, true);
      decorate(tile, item, index); return tile;
    }
    function buildGrid(batch, baseIndex = 0) {
      // The grid is the scroller; in 최신순 nearing its bottom loads the next page.
      const grid = h(doc, "div", { class: "grid", role: "grid", "aria-multiselectable": "true", "aria-label": "그림 목록", onscroll: () => {
        closePreview();
        if (s.order !== "newest" || ui.grid !== grid || !grid.clientHeight) return;
        const tile = grid.querySelector(".tile");
        if (grid.scrollHeight - grid.scrollTop - grid.clientHeight <= (tile?.getBoundingClientRect().height || 120)) void loadMore();
      } });
      grid.setAttribute("aria-colcount", s.columns);
      for (let start = 0; start < batch.length; start += s.columns) grid.append(h(doc, "div", { class: "row", role: "row" }, ...batch.slice(start, start + s.columns).map((item, offset) => buildTile(item, baseIndex + start + offset))));
      return grid;
    }
    function decorateTiles() { ui.grid?.querySelectorAll(".tile").forEach((tile, index) => { const item = s.batch[index]; if (item) decorate(tile, item, index); }); }
    const tiles = () => Array.from(ui.grid?.querySelectorAll(".tile") || []);
    function focusTile(index, scroll = true) {
      const list = tiles(); if (!list.length) return;
      s.focus = Math.max(0, Math.min(list.length - 1, index));
      list.forEach((tile, i) => tile.setAttribute("tabindex", i === s.focus ? "0" : "-1"));
      list[s.focus].focus({ preventScroll: !scroll });
    }

    // ---- folders -------------------------------------------------------------------------
    async function loadFolders() {
      const reply = await message({ type: "picker:folders" });
      if (!reply?.ok) return reply || { ok: false, kind: "offline" };
      s.folders = reply.entries; s.characters = reply.characters || [];
      if (s.scopeId && !current()) return { ok: false, kind: s.scopeKind === "folder" ? "folderGone" : "scopeGone" };
      if (s.scopeId && !recent.length) recent.push(scope());
      renderPath();
      s.expanded = new Set(scopeAncestors());
      return reply;
    }
    function openPopover(history = false) {
      if (s.popover) {
        const same = s.history === history;
        closePopover({ refocus: false });
        if (same) return;
      }
      closePreview();
      s.history = history; s.popover = true; s.query = ""; s.cursor = 0;
      s.expanded = new Set([...s.expanded, ...scopeAncestors()]);
      (history ? ui.history : ui.folderBtn).setAttribute("aria-expanded", "true");
      ui.tree = h(doc, "div", { id: "picker-scopes", class: "tree", role: "tree", "aria-label": "폴더와 캐릭터" });
      ui.searchInput = h(doc, "input", {
        type: "search", enterkeyhint: "search", placeholder: history ? "최근 방문에서 찾기" : "폴더·캐릭터 찾기", "aria-label": "폴더·캐릭터 찾기", autocomplete: "off", spellcheck: "false",
        role: "combobox", "aria-expanded": "true", "aria-haspopup": "tree", "aria-controls": ui.tree.id, "aria-autocomplete": "list",
        oninput: () => { s.query = ui.searchInput.value; s.cursor = 0; renderTree({ reveal: true }); },
      });
      const hide = h(doc, "button", { type: "button", class: "cbtn sq hide-keys", "aria-label": "키보드 내리기", onclick: () => ui.searchInput.blur() }, icon(doc, "keys"), icon(doc, "chevron"));
      const dismiss = h(doc, "button", { type: "button", class: "cbtn sq", "aria-label": "검색 닫기", onclick: () => closePopover() }, icon(doc, "close"));
      ui.pop = h(doc, "div", { class: "pop", role: "dialog", "aria-label": "폴더·캐릭터 고르기" },
        h(doc, "div", { class: "find-row" }, h(doc, "label", { class: "search" }, icon(doc, "search"), ui.searchInput), hide, dismiss), ui.tree);
      ui.pop.addEventListener("mousedown", event => {
        if (event.target.closest(".trow,button")) event.preventDefault();
      });
      win.addEventListener("keydown", popoverKey, true);
      ui.lk.append(ui.pop); onViewport(); renderTree({ reveal: true });
      if (!touchLayout()) ui.searchInput.focus({ preventScroll: true });
    }
    function closePopover({ refocus = true } = {}) {
      if (!s.popover) return;
      s.popover = false; win.removeEventListener("keydown", popoverKey, true);
      ui.searchInput.blur(); ui.pop.remove(); ui.pop = null;
      if (!s.sheet) onViewport();
      const trigger = s.history ? ui.history : ui.folderBtn;
      trigger.setAttribute("aria-expanded", "false");
      if (refocus) trigger.focus({ preventScroll: true });
    }
    // `reveal`: keyboard moves bring the cursor row into view; a mouse expand/collapse keeps the
    // list where it was (rebuilding the rows would otherwise jump it to the top).
    function renderTree({ reveal = false } = {}) {
      const rows = s.history ? recent.flatMap(target => {
        const entry = Model.findScope(s.folders, s.characters, target);
        if (!entry || !entry.name.normalize().toLowerCase().includes(s.query.trim().normalize().toLowerCase())) return [];
        return [{ entry, kind: target.kind, depth: 0, secondary: Model.scopeParts(s.folders, s.characters, target).slice(0, -1).join(" › ") }];
      }) : Model.treeRows(s.folders, s.characters, { expanded: s.expanded, query: s.query });
      s.cursor = Math.max(0, Math.min(rows.length - 1, s.cursor)); s.rows = rows;
      const top = ui.tree.scrollTop;
      ui.tree.replaceChildren();
      if (!rows.length) {
        ui.searchInput.removeAttribute("aria-activedescendant");
        ui.tree.append(h(doc, "div", { class: "none", role: "status" }, s.folders.length ? "찾는 폴더·캐릭터가 없음" : "폴더 없음"));
        return;
      }
      if (s.history || s.query.trim()) ui.tree.append(h(doc, "div", { class: "tree-section" }, s.query.trim() ? "검색 결과" : "최근 방문"));
      let active;
      rows.forEach((row, index) => {
        if (row.section === "pinned" && (index === 0 || rows[index - 1].section !== "pinned"))
          ui.tree.append(h(doc, "div", { class: "tree-section", role: "presentation" }, "고정"));
        if (index > 0 && rows[index - 1].section === "pinned" && row.section !== "pinned")
          ui.tree.append(h(doc, "div", { class: "tree-section", role: "presentation" }, "폴더"));
        const entry = row.entry, name = entry.name, label = h(doc, "span", { class: "nmt" });
        if (row.match) label.append(name.slice(0, row.match[0]), h(doc, "mark", {}, name.slice(row.match[0], row.match[1])), name.slice(row.match[1])); else label.append(name);
        const mine = row.kind === s.scopeKind && entry.id === s.scopeId;
        const count = row.kind === "folder" ? entry.imageCountWithDescendants : entry.imageCount;
        const line = h(doc, "div", { class: "trow " + row.kind + (mine ? " me" : "") + (index === s.cursor ? " kf" : "") + (row.ancestorOnly ? " anc" : ""), role: "treeitem", "aria-level": String(row.depth + 1), "aria-selected": String(mine), "aria-expanded": row.hasChildren ? String(row.open) : null, "data-id": entry.id, "data-kind": row.kind, "data-section": row.section || "tree", style: `padding-left:${8 + row.depth * 16}px`, onclick: event => { if (event.target.closest(".tw")) return; chooseScope(row.kind, entry.id); } },
          row.hasChildren ? h(doc, "button", { type: "button", class: "tw", tabindex: "-1", "aria-label": row.open ? "접기" : "펼치기", onclick: () => toggleBranch(entry.id) }, icon(doc, row.open ? "chevron" : "right")) : s.query.trim() ? null : h(doc, "span", { class: "tw" }),
          icon(doc, row.kind, "ic ki"),
          h(doc, "span", { class: "nm" + (row.secondary ? " two" : "") }, label, row.secondary ? h(doc, "small", { class: "sec" }, row.secondary) : null),
          h(doc, "span", { class: "n" }, Model.formatCount(count)), mine ? h(doc, "span", { class: "cur", "aria-hidden": "true" }) : null);
        line.id = "picker-scope-" + index;
        if (index === s.cursor) active = line;
        ui.tree.append(line);
      });
      ui.tree.scrollTop = top;
      ui.searchInput.setAttribute("aria-activedescendant", active.id);
      if (reveal) active.scrollIntoView?.({ block: "nearest" });
    }
    function toggleBranch(id) {
      if (s.expanded.has(id)) s.expanded.delete(id); else s.expanded.add(id);
      const index = (s.rows || []).findIndex(row => row.section !== "pinned" && row.entry.id === id);
      if (index >= 0) s.cursor = index;
      renderTree();
    }
    // Listens on the window in the capture phase so page shortcuts cannot swallow the keys first.
    // During Korean composition the key reads "Process"; arrows still move the result cursor
    // (the IME commits the text itself), other keys are left to the IME.
    function popoverKey(event) {
      if (root.activeElement !== ui.searchInput) return;
      const composing = event.isComposing || event.keyCode === 229;
      const key = composing ? (event.code === "ArrowDown" || event.code === "ArrowUp" ? event.code : null) : event.key;
      if (!key) { event.stopPropagation(); return; }
      const rows = s.rows || [], row = rows[s.cursor];
      const stop = () => { if (!composing) event.preventDefault(); event.stopPropagation(); };
      if (key === "ArrowDown") { stop(); s.cursor = Math.min(rows.length - 1, s.cursor + 1); renderTree({ reveal: true }); }
      else if (key === "ArrowUp") { stop(); s.cursor = Math.max(0, s.cursor - 1); renderTree({ reveal: true }); }
      else if (key === "ArrowRight" && row?.hasChildren && !row.open && !s.query) { stop(); s.expanded.add(row.entry.id); renderTree({ reveal: true }); }
      else if (key === "ArrowLeft" && row && !s.query) {
        stop();
        if (row.open) { s.expanded.delete(row.entry.id); renderTree({ reveal: true }); return; }
        const parent = row.kind === "folder" ? (row.entry.parentId ? ["folder", row.entry.parentId] : null)
          : row.kind === "group" || !rows.some(r => r.kind === "group" && r.entry.id === row.entry.groupId) ? ["folder", row.entry.seriesId] : ["group", row.entry.groupId];
        if (parent) { s.cursor = Math.max(0, rows.findIndex(r => r.section !== "pinned" && r.kind === parent[0] && r.entry.id === parent[1])); renderTree({ reveal: true }); }
      }
      else if (key === "Enter" && row) { stop(); chooseScope(row.kind, row.entry.id, { refocus: true }); }
      else if (key !== "Escape") event.stopPropagation();
    }
    async function chooseScope(kind, id, { refocus = false } = {}) {
      const old = recent.findIndex(target => target.id === id && target.kind === kind);
      if (old >= 0) recent.splice(old, 1);
      recent.unshift({ kind, id });
      if (recent.length > 10) recent.pop();
      setScope(kind, id); s.allSeen = false; saveView(); renderPath(); renderScope();
      closePopover({ refocus });
      await loadBatch({ initial: !s.hasGrid });
    }
    async function setInclude(value) {
      if (s.include === value) return;
      discardPrefetch(); s.include = value; saveView(); renderScope();
      if (s.scopeKind === "folder") await loadBatch({ initial: !s.hasGrid });
    }

    async function setOrder(order) {
      if (s.order === order) return;
      discardPrefetch(); s.order = order; s.nextOffset = null; s.allSeen = false;
      saveView(); renderScope(); renderFooter();
      await loadBatch({ initial: !s.hasGrid });
    }

    // ---- batches (no flash: the old grid stays until the new one is ready) ----------------
    async function decodeAll(images) {
      const waits = images.filter(img => typeof img.decode === "function").map(img => img.decode().catch(() => {}));
      if (!waits.length) return;
      await Promise.race([Promise.all(waits), new Promise(resolve => setTimer(resolve, DECODE_CAP_MS))]);
    }
    function failure(kind) {
      s.error = kind;
      if (kind === "folderGone" || kind === "scopeGone") {
        // The remembered folder, character or group no longer exists on the PC: choose again.
        const folder = s.scopeKind === "folder";
        setScope(null, null); s.hasGrid = false; ui.grid = null; saveView(); renderPath(); renderScope();
        showEmpty({ title: "폴더·캐릭터 선택", hint: folder ? "PC에서 삭제된 폴더" : "삭제되거나 비활성화된 캐릭터·그룹" }); openPopover(); return;
      }
      if (s.hasGrid) { setNotice("그림을 불러오지 못함", () => void refresh()); return; }
      s.body = "error";
      const info = Model.stateFor(kind);
      showEmpty({ title: info.title, hint: info.hint, action: info.action === "settings" ? { label: "연결 설정", run: () => void message({ type: "picker:settings" }) } : { label: "다시 시도", run: () => void start() } });
      scheduleRetry(kind);
    }
    function scheduleRetry(kind) {
      clearTimer(retryTimer); retryTimer = null;
      if (!isOpen || ["unpaired", "forbidden"].includes(kind)) return;
      retryTimer = setTimer(() => { retryTimer = null; if (isOpen && s.body === "error" && !s.hasGrid) void start({ silent: true }); }, RETRY_MS);
    }
    function requestBatch(offset = 0, count = randomCount(), pinned = []) {
      const target = Model.batchTarget(scope(), s.include), order = s.order;
      const exclude = [...new Set([...seen.exclude(), ...pinned])];
      return (async () => {
        const ask = (ids, limit) => message({ type: "picker:batch", ...target, exclude: ids, limit: Math.min(24, limit),
          ...(order === "newest" ? { order, offset } : {}) });
        if (order === "newest") return ask(exclude, Model.BATCH);
        let list = [], filled = false;
        while (list.length < count) {
          const requested = Math.min(24, count - list.length);
          const reply = await ask([...new Set([...exclude, ...list.map(item => item.assetId)])], requested);
          if (!reply.ok) return reply;
          const have = new Set([...pinned, ...list.map(item => item.assetId)]);
          const added = reply.items.filter(item => !have.has(item.assetId));
          list.push(...added.slice(0, count - list.length));
          if (added.length < requested) {
            if (exclude.length) {
              const ids = [...new Set([...seen.fillExclude(list.map(item => item.assetId), count - list.length), ...pinned])];
              const second = await ask(ids, count - list.length);
              if (second.ok) {
                const picked = new Set([...pinned, ...list.map(item => item.assetId)]);
                list.push(...second.items.filter(item => !picked.has(item.assetId)).slice(0, count - list.length)); filled = true;
              }
            }
            break;
          }
        }
        return { ok: true, items: list, filled };
      })();
    }
    function prefetchNext() {
      if (!s.scopeId || (s.order === "newest" && (s.nextOffset === null || s.batch.length >= 240))) return;
      const held = { key: batchKey(), offset: s.nextOffset, items: [] };
      prefetch = held;
      held.promise = (async () => {
        const reply = await requestBatch(held.offset || 0);
        if (prefetch !== held || !reply.ok) return null;
        held.items = reply.items;
        await pool(reply.items, 9, ensureThumb);
        if (prefetch !== held) { releaseThumbs(keepIds()); return null; }
        return reply;
      })().catch(() => null);
    }
    async function loadBatch({ initial = false, append = false, replyPromise = null, topUp = false, more = false } = {}) {
      if (!s.scopeId) return;
      const token = ++loadToken, key = batchKey();
      s.batchLoading = true;
      if (ui.grid && !append) ui.grid.inert = true;
      busy.begin(); if (initial) skeleton.begin(); setNotice("");
      const held = !topUp && (append || s.order === "random") ? prefetch : null;
      try {
        let reply = held?.key === key && held.offset === s.nextOffset ? await held.promise : null;
        if (token !== loadToken || key !== batchKey()) return;
        const count = more ? Math.min(Model.BATCH, 240 - s.batch.length) : topUp ? randomCount() - s.batch.length : randomCount();
        if (!reply) reply = await (replyPromise || requestBatch(append ? s.nextOffset : 0, count, topUp ? s.batch.map(item => item.assetId) : []));
        if (token !== loadToken || key !== batchKey()) return;
        if (!reply.ok) { failure(reply.kind); return; }
        let list = reply.items;
        if (append) {
          const have = new Set(s.batch.map(item => item.assetId)); list = list.filter(item => !have.has(item.assetId));
          if (s.order === "newest") list = list.slice(0, 240 - s.batch.length);
        }
        loadingItems = list;
        await pool(list, 9, ensureThumb);
        if (token !== loadToken) { releaseThumbs(keepIds()); return; }
        if (!append) s.focus = 0;
        const grid = buildGrid(list, append ? s.batch.length : 0);
        await decodeAll(Array.from(grid.querySelectorAll("img")));
        if (token !== loadToken) { releaseThumbs(keepIds()); return; }
        if (append) {
          // Keep existing tile nodes, focus and selection; fill an incomplete final row first.
          Array.from(grid.querySelectorAll(".tile")).forEach((tile, offset) => {
            const index = s.batch.length + offset;
            if (index % s.columns === 0) ui.grid.append(h(doc, "div", { class: "row", role: "row" }));
            ui.grid.lastElementChild.append(tile);
          });
          s.batch = s.batch.concat(list);
        } else {
          closePreview(); s.batch = list; s.focus = 0;
          if (list.length || (s.order === "newest" && Number.isSafeInteger(reply.nextOffset))) {
            s.hasGrid = true; ui.grid = grid; ui.body.replaceChildren(grid);
            if (Number(grid.getAttribute("aria-colcount")) !== s.columns) regroup();
          }
          else emptyFolder();
        }
        ui.grid?.querySelector(".more")?.remove();
        const entry = current();
        if (s.hasGrid && entry && s.order === "random" && list.length &&
            s.batch.length < Math.min(240, Model.scopeCount(entry, s.scopeKind, s.include))) {
          ui.grid.append(h(doc, "button", { type: "button", class: "more", onclick: () => {
            if (!s.running && !s.batchLoading) void loadBatch({ append: true, topUp: true, more: true });
          } }, "더 보기", icon(doc, "chevron")));
        }
        seen.add(list.map(item => item.assetId));
        s.gridKey = key; s.error = null; s.allSeen = reply.filled; s.nextOffset = reply.nextOffset ?? null; s.body = s.batch.length ? "ready" : "empty";
        prefetch = null; releaseThumbs(keepIds());
        renderScope(); renderTray(); renderFooter(); prefetchNext(); if (!topUp) scheduleFill();
      } finally {
        if (token === loadToken) { loadingItems = []; releaseThumbs(keepIds()); s.batchLoading = false; busy.end(); skeleton.end(); if (ui.grid) ui.grid.inert = false; }
      }
    }
    function emptyFolder() {
      const entry = current(), extra = entry && s.scopeKind === "folder" ? entry.imageCountWithDescendants - entry.imageCount : 0;
      s.hasGrid = false; ui.grid = null;
      if (s.scopeKind !== "folder") { showEmpty({ title: s.scopeKind === "group" ? "이 그룹에 그림 없음" : "이 캐릭터에 그림 없음" }); return; }
      const action = !s.include && extra > 0 ? { label: "하위 폴더 포함", run: () => void setInclude(true) } : null;
      showEmpty({ title: "이 폴더에 그림 없음", hint: action ? `하위 폴더에 ${Model.formatCount(extra)}장` : "", action });
    }
    function gridHeight() { return ui.grid?.clientHeight || ui.body?.clientHeight || 0; }
    function rowHeight() { return (ui.grid?.querySelector(".tile")?.getBoundingClientRect().height || (s.width - 2 * (s.columns - 1)) / s.columns) + 2; }
    function randomCount() { const height = s.sheet ? win.innerHeight - 36 - 20 - 56 - 48 - 72 : gridHeight(); return height ? Math.max(18, s.columns * Math.ceil(height / rowHeight())) : 18; }
    function scheduleFill() {
      if (fillFrame != null || !isOpen) return;
      fillFrame = win.requestAnimationFrame(() => { fillFrame = null; void fillGrid(); });
    }
    async function fillGrid() {
      if (filling || !isOpen || s.folded || s.batchLoading || !s.hasGrid || s.gridKey !== batchKey()) return;
      filling = true;
      try {
        while (isOpen && !s.folded && !s.batchLoading && s.hasGrid && s.gridKey === batchKey()) {
          const before = s.batch.length, beforeOffset = s.nextOffset;
          if (s.order === "newest") {
            if (!gridHeight() || ui.grid.scrollHeight >= gridHeight() + rowHeight() || s.nextOffset === null || before >= 240) break;
            await loadMore();
          } else {
            if (before >= randomCount()) break;
            await loadBatch({ append: true, topUp: true });
          }
          if (s.error || (s.order === "newest" ? s.nextOffset === beforeOffset : s.batch.length <= before)) break;
        }
      } finally { filling = false; }
    }
    async function loadMore() {
      if (!s.scopeId || s.running || s.batchLoading || s.order !== "newest" || s.nextOffset === null || s.batch.length >= 240) return;
      await loadBatch({ append: true });
    }
    async function refresh() {
      if (!s.scopeId || s.running || s.batchLoading) return;
      if (s.order === "newest") { discardPrefetch(); if (ui.grid) ui.grid.scrollTop = 0; }
      await loadBatch({ initial: !s.hasGrid });
      if (s.hasGrid && !s.folded) focusTile(0, false);
    }
    async function start({ silent = false } = {}) {
      if (!silent) { s.body = "loading"; if (!s.hasGrid) { skeleton.begin(); } }
      const earlyKey = batchKey(), early = s.scopeId ? requestBatch() : null;
      const folders = await loadFolders();
      skeleton.end();
      if (!folders.ok) { failure(folders.kind); return; }
      if (!isOpen) return;
      renderPath(); renderScope();
      if (!s.scopeId) { s.body = "empty"; showEmpty({ title: "폴더·캐릭터 선택", action: { label: "목록 열기", run: () => openPopover() } }); openPopover(); return; }
      await loadBatch({ initial: !s.hasGrid, replyPromise: earlyKey === batchKey() ? early : null });
      if (!silent && isOpen && s.hasGrid && !s.popover && !s.folded) focusTile(0, false);
    }

    // ---- selection -----------------------------------------------------------------------
    function toggle(id) { if (s.running) return; selection.toggle(id); afterSelection(id); announce(selection.has(id) ? `${selection.numberOf(id)}번 선택` : "선택 해제"); }
    function removeFromSelection(id) { selection.remove(id); afterSelection(); }

    // ---- insertion -----------------------------------------------------------------------
    async function insertSelected(ids = selection.ids(), reset = true) {
      if (s.running || !ids.length) return;
      if (!editor.available()) { if (s.folded) setFolded(false, { focus: false }); setNotice("본문 편집기를 찾지 못함", () => void insertSelected(ids, reset)); return; }
      setNotice("");
      if (reset) jobs.start(ids); else for (const id of ids) jobs.set(id, "wait");
      closePreview(); s.running = true; s.jobVisible = true; renderTray(); renderFooter(); decorateTiles();
      const runner = globalThis.LakomicsPickerInsert.createJobRunner({
        inserter, shouldStop: () => jobs.stopped, ...(timers.pause ? { pause: timers.pause } : {}),
        fetchOriginal: async id => { const reply = await message({ type: "picker:original", assetId: id }); return reply.ok ? { ok: true, mime: reply.mime, bytes: Model.fromBase64(reply.base64) } : { ok: false, kind: reply.kind || "offline" }; },
        onState: (id, state, reason) => setJobState(id, state, reason, ids.indexOf(id) + 1),
      });
      let outcome = [];
      try { outcome = await runner.run(ids); } finally { s.running = false; }
      for (const result of outcome) if (result.ok) { selection.remove(result.id); s.inserted.add(result.id); }
      for (const result of outcome) if (!result.ok) selection.add(result.id);
      s.jobVisible = jobs.failed().length > 0 || outcome.some(result => !result.ok);
      if (isOpen && s.sheet) {
        const complete = outcome.length === ids.length && outcome.every(result => result.ok);
        setSheetLevel(complete && !selection.size ? "bar" : "half");
        if (complete) revealCaret();
      }
      if (outcome.length && outcome.every(result => result.ok) && outcome.length === ids.length) announce("모두 넣음");
      renderTray(); renderFooter(); decorateTiles();
      if (isOpen && doc.activeElement === host) {
        const target = s.folded ? (ui.railInsert.disabled ? ui.expand : ui.railInsert) : (ui.insert.disabled ? ui.other : ui.insert);
        target.focus?.();
      }
    }

    // Some touch browsers retarget a nearby tap to the small action button.
    function directHit(event, button) {
      if (event.type === "click" && !event.detail) return true;
      const box = button.getBoundingClientRect();
      return event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
    }
    function closePreview() {
      clearTimer(previewTimer); previewTimer = null;
      ui.peek?.remove(); ui.peek = null;
    }
    function showPreview(cell, id) {
      if (!isOpen || !cell.isConnected || s.popover || !thumbs.has(id)) return;
      const item = s.batch.find(entry => entry.assetId === id);
      const caption = item ? `${Model.formatCount(item.width)}×${Model.formatCount(item.height)} · ${Model.formatBytes(item.byteSize)}` : `선택 ${selection.numberOf(id)}번째`;
      ui.peek = h(doc, "div", { class: "peek", "aria-hidden": "true" },
        h(doc, "img", { src: thumbs.get(id), alt: "" }), h(doc, "div", {}, caption));
      root.append(ui.peek);
      if (!s.sheet) {
        const box = cell.getBoundingClientRect();
        const peek = ui.peek;
        const position = () => {
          peek.style.top = `${Math.min(win.innerHeight - peek.offsetHeight - 12, Math.max(12, box.top + box.height / 2 - peek.offsetHeight / 2))}px`;
        };
        peek.querySelector("img").onload = position;
        position();
      }
    }
    function bindPreview(cell, id, hold = false) {
      let start, held = false;
      cell.onpointerenter = event => {
        if (event.pointerType !== "mouse" || event.buttons || s.dragging) return;
        closePreview();
        previewTimer = setTimer(() => showPreview(cell, id), 240);
      };
      cell.onpointerleave = () => { if (!start) closePreview(); };
      if (!hold) return;
      cell.onpointerdown = event => {
        held = false; closePreview();
        if (!event.isPrimary || event.button || event.pointerType === "mouse" || event.target.closest(".quick")) return;
        start = event;
        previewTimer = setTimer(() => {
          if (!start || !cell.isConnected) return;
          held = true; showPreview(cell, id);
        }, 330);
      };
      cell.onpointermove = event => {
        if (start && !held && Math.hypot(event.clientX - start.clientX, event.clientY - start.clientY) > 9) {
          start = null; closePreview();
        }
      };
      cell.onpointerup = cell.onpointercancel = cell.onlostpointercapture = () => { start = null; closePreview(); };
      cell.oncontextmenu = event => { if (start || held) event.preventDefault(); };
      cell.addEventListener("click", event => {
        if (held && event.detail) { event.stopImmediatePropagation(); event.preventDefault(); held = false; }
      }, true);
    }


    function swipeToClose(el, onClose) {
      let x0 = 0, y0 = 0, t0 = 0, dx = 0, tracking = false, decided = false;
      el.addEventListener("touchstart", event => {
        if (s.sheet || event.target.closest(".tray,.pop")) return;
        if (event.touches.length !== 1) { tracking = false; return; }
        const t = event.touches[0]; x0 = t.clientX; y0 = t.clientY; t0 = Date.now(); dx = 0; tracking = true; decided = false;
      }, { passive: true });
      el.addEventListener("touchmove", event => {
        if (!tracking) return;
        const t = event.touches[0], mx = t.clientX - x0, my = t.clientY - y0;
        if (!decided) { if (Math.abs(mx) < 10 && Math.abs(my) < 10) return; decided = true; if (mx <= 0 || Math.abs(my) > Math.abs(mx)) { tracking = false; return; } }
        dx = Math.max(0, mx); el.style.transition = "none"; el.style.transform = `translateX(${dx}px)`;
        if (event.cancelable) event.preventDefault();
      }, { passive: false });
      const end = () => {
        if (!tracking) return; tracking = false;
        const fast = dx > 60 && Date.now() - t0 < 300, far = dx > el.getBoundingClientRect().width / 3;
        el.style.transition = reduced() ? "none" : "transform 160ms cubic-bezier(.2,0,0,1)";
        if (fast || far) {
          el.style.transform = `translateX(${el.getBoundingClientRect().width + 24}px)`;
          // Close first (the surface is already off-screen), then clear the drag offset unseen.
          const done = () => { onClose(); setTimer(() => { el.style.transition = ""; el.style.transform = ""; }, 200); };
          if (reduced()) done(); else setTimer(done, 160);
        } else el.style.transform = "";
      };
      el.addEventListener("touchend", end); el.addEventListener("touchcancel", end);
    }
    // ---- keyboard ------------------------------------------------------------------------
    function onKey(event) {
      const stop = () => { event.preventDefault(); event.stopPropagation(); };
      if (event.isComposing || event.keyCode === 229) return;
      if (event.key === "Escape") { stop(); if (s.popover && s.keyboard) ui.searchInput.blur(); else if (s.popover) closePopover(); else if (ui.peek) closePreview(); else close(); return; }
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k" && !s.folded) {
        stop(); if (!s.popover) openPopover(); ui.searchInput.focus(); return;
      }
      if (s.popover) return;
      const target = event.composedPath?.()[0] || event.target;
      if (/^[rR]$/.test(event.key) && !event.ctrlKey && !event.metaKey && !event.altKey && !target.closest?.("input")) { stop(); void refresh(); return; }
      if (target.closest?.(".quick,.x")) return;
      const tile = target.closest?.(".tile");
      if (tile) {
        const index = tiles().indexOf(tile), action = Model.gridKey(event, { index, count: s.batch.length, columns: s.columns });
        if (!action) return;
        stop();
        if (action.type === "move") focusTile(action.index);
        else if (action.type === "toggle") toggle(s.batch[index].assetId);
        else if (action.type === "insert") void insertSelected();
        else if (action.type === "refresh") void refresh();
        return;
      }
      const cell = target.closest?.(".tray .t");
      if (cell) {
        const cells = Array.from(ui.tray.querySelectorAll(".t")), index = cells.indexOf(cell), action = Model.trayKey(event, { index, count: cells.length });
        if (event.altKey && ["ArrowLeft", "ArrowRight"].includes(event.key)) {
          stop(); movePick(cell.dataset.id, index + (event.key === "ArrowLeft" ? -1 : 1)); return;
        }
        if (!action) return;
        stop();
        if (action.type === "move") { cells.forEach((c, i) => c.setAttribute("tabindex", i === action.index ? "0" : "-1")); cells[action.index].focus(); }
        else if (action.type === "remove") { removeFromSelection(cell.dataset.id); const next = ui.tray.querySelectorAll(".t"); next[Math.min(index, next.length - 1)]?.focus(); }
      }
    }

    // ---- open / close --------------------------------------------------------------------
    function clampWidth(value) { return Math.max(MIN_WIDTH, Math.min(MAX_WIDTH, Math.round(Number(value) || PANEL_WIDTH))); }
    function renderRail() {
      if (!ui.rail) return;
      const ids = selection.ids(), counts = jobs.counts();
      ui.railCount.textContent = s.running ? `${counts.done}/${counts.total}` : `${ids.length}장`;
      ui.railInsert.disabled = !ids.length || s.running;
      // Reserve the expand button and footer, and one slot for overflow when needed.
      const slots = s.sheet ? Math.max(0, Math.floor((win.innerWidth - 240) / 56)) : Math.max(0, Math.floor((win.innerHeight - 152) / 48));
      const shown = ids.length > slots ? Math.max(0, slots - 1) : slots;
      ui.railItems.replaceChildren(...ids.slice(0, shown).map((id, index) => h(doc, "button", {
        type: "button", class: "rail-thumb", "data-id": id, "aria-label": `${index + 1}번째 그림 펼치기`, onclick: () => {
          setFolded(false, { focus: false }); const at = s.batch.findIndex(item => item.assetId === id);
          if (at >= 0) focusTile(at); else focusTile(s.focus);
        } }, thumbs.has(id) ? h(doc, "img", { src: thumbs.get(id), alt: "" }) : null, h(doc, "span", { class: "num" }, String(index + 1)))));
      if (ids.length > shown) ui.railItems.append(h(doc, "span", { class: "rail-more" }, `+${ids.length - shown}`));
      for (const cell of ui.railItems.querySelectorAll(".rail-thumb")) bindPreview(cell, cell.dataset.id);
      ui.rail.classList.toggle("empty-rail", !ids.length && !s.running);
    }
    function setFolded(value, { focus = true } = {}) {
      if (s.sheet) { if (!value && s.keyboard) expandBar(); else setSheetLevel(value ? "bar" : "half"); return; }
      s.folded = value; saveView(); closePopover({ refocus: false }); closePreview();
      place(); renderRail();
      if (focus) { if (value) ui.expand.focus(); else focusTile(s.focus); }
      scheduleFill();
    }
    function changeWidth(value, save = false) {
      s.panelWidth = clampWidth(value); place();
      if (save) saveView();
      scheduleFill();
    }
    function installResize() {
      let pointer = null, startX = 0, startWidth = 0;
      const end = event => {
        if (event.pointerId !== pointer) return;
        const released = pointer; pointer = null;
        if (ui.resize.hasPointerCapture?.(released)) ui.resize.releasePointerCapture(released);
        s.dragging = false; host.removeAttribute("data-dragging");
        doc.documentElement.classList.remove("lakomics-arca-picker-dragging");
        if (isOpen) place(); saveView(); scheduleFill();
      };
      ui.resize.addEventListener("pointerdown", event => {
        if (event.button !== 0 || s.folded) return;
        pointer = event.pointerId; startX = event.clientX; startWidth = s.width;
        ui.resize.setPointerCapture?.(pointer); event.preventDefault(); s.dragging = true;
        host.setAttribute("data-dragging", ""); doc.documentElement.classList.add("lakomics-arca-picker-dragging");
      });
      ui.resize.addEventListener("pointermove", event => {
        if (isOpen && event.pointerId === pointer) changeWidth(startWidth + startX - event.clientX);
      });
      for (const name of ["pointerup", "pointercancel", "lostpointercapture"]) ui.resize.addEventListener(name, end);
    }
    function regroup() {
      if (!ui.grid) return;
      const list = tiles(), active = root.activeElement, scroll = ui.grid.scrollTop, more = ui.grid.querySelector(".more");
      ui.grid.replaceChildren();
      for (let i = 0; i < list.length; i += s.columns) ui.grid.append(h(doc, "div", { class: "row", role: "row" }, ...list.slice(i, i + s.columns)));
      if (more) ui.grid.append(more);
      ui.grid.setAttribute("aria-colcount", s.columns);
      if (list.includes(active)) active.focus({ preventScroll: true });
      ui.grid.scrollTop = scroll;
    }
    // Portrait uses the same panel and selection, with only its placement and gestures changed.
    function setSheetLevel(level, { keyboard = false } = {}) {
      if (!isOpen) return;
      closePreview();
      if (!keyboard) keyboardRestore = null;
      s.sheetLevel = level; s.folded = level === "bar";
      if (!keyboard) saveView();
      closePopover({ refocus: false });
      placeSheet(); renderRail(); renderFooter(); scheduleFill(); revealCaret();
    }
    function expandBar() {
      if (s.keyboard) { editor.remember(); editor.find?.()?.blur(); }
      setSheetLevel("half");
    }
    function placeSheet(height = null) {
      unplace({ keepSheet: true });
      const oldCols = s.columns;
      s.width = win.innerWidth; s.columns = Math.max(3, Math.min(8, Math.floor((s.width - 12) / 116)));
      const vv = win.visualViewport, panelKeyboard = s.keyboard && keyboardInPanel;
      const viewportHeight = panelKeyboard ? viewportBaseline : win.innerHeight;
      s.sheetHeight = height ?? (s.sheetLevel === "bar" ? 72 : s.sheetLevel === "full" ? viewportHeight - 36 : Math.round(viewportHeight * .55));
      if (panelKeyboard && vv) s.sheetHeight = Math.min(640, vv.height);
      host.dataset.panelKeyboard = String(panelKeyboard);
      host.style.top = "auto"; host.style.width = "100%"; host.style.height = `${s.sheetHeight}px`;
      host.style.bottom = `${s.keyboard && vv ? Math.max(0, win.innerHeight - (vv.offsetTop + vv.height)) : 0}px`;
      host.style.setProperty("--panel-width", `${s.width}px`); host.style.setProperty("--columns", s.columns);
      host.style.setProperty("--sheet-height", `${s.sheetHeight}px`);
      host.dataset.folded = String(s.folded); host.dataset.full = String(s.sheetLevel === "full"); host.dataset.overlay = "false";
      ui.fold.replaceChildren(icon(doc, "chevron"));
      ui.lk.inert = s.folded; ui.lk.setAttribute("aria-hidden", String(s.folded));
      ui.rail.inert = !s.folded; ui.rail.setAttribute("aria-hidden", String(!s.folded));
      ui.resize.hidden = true;
      ui.spacer.hidden = false;
      ui.spacer.style.transition = reduced() || host.hasAttribute("data-dragging") ? "none" : "height 200ms cubic-bezier(.2,0,0,1)";
      ui.spacer.style.height = `${s.sheetHeight}px`; ui.spacer.style.pointerEvents = "none"; ui.spacer.style.flex = "none";
      if (oldCols !== s.columns) regroup();
      drawCaret();
    }
    function onViewport() {
      if (!isOpen) return;
      const vv = win.visualViewport; if (!vv) return;
      if (viewportWidth !== win.innerWidth) {
        viewportWidth = win.innerWidth; viewportBaseline = win.innerHeight; keyboardRestore = null;
      }
      if (!s.keyboard) viewportBaseline = Math.max(viewportBaseline, win.innerHeight, vv.height);
      const keyboard = viewportBaseline - vv.height > 150 && (!vv.scale || vv.scale === 1);
      if (!s.sheet) {
        s.keyboard = keyboard;
        const searching = keyboard && s.popover;
        host.dataset.panelKeyboard = String(searching);
        host.style.top = searching ? `${vv.offsetTop}px` : "0";
        host.style.height = searching ? `${vv.height}px` : "";
        return;
      }
      if (keyboard && !s.keyboard) {
        s.keyboard = true;
        // Shadow-root focus identifies our search; keep its input mounted throughout the keyboard session.
        keyboardInPanel = s.popover && root.activeElement === ui.searchInput;
        if (!keyboardInPanel && !s.folded) { keyboardRestore = s.sheetLevel; setSheetLevel("bar", { keyboard: true }); }
      } else if (!keyboard && s.keyboard) {
        s.keyboard = false; keyboardInPanel = false;
        const restore = keyboardRestore; keyboardRestore = null;
        if (restore) setSheetLevel(restore, { keyboard: true });
      }
      placeSheet();
    }
    function drawCaret() {
      if (!ui.caret) return;
      const rect = editor.caretRect?.(), field = editor.find?.();
      const bottom = Number.parseFloat(host.style.bottom) || 0;
      ui.caret.hidden = !isOpen || !s.sheet || !rect || doc.activeElement === field || rect.top < 0 || rect.bottom > win.innerHeight - s.sheetHeight - bottom;
      if (ui.caret.hidden) return;
      ui.caret.style.left = `${rect.left}px`; ui.caret.style.top = `${rect.top}px`; ui.caret.style.height = `${rect.height || 20}px`;
    }
    function onFocusOut() { setTimer(drawCaret, 0); }
    function revealCaret() {
      if (!isOpen || !s.sheet) return;
      win.cancelAnimationFrame(scrollFrame);
      const rect = editor.caretRect?.(); if (!rect) return;
      const keyboardOffset = Number.parseFloat(host.style.bottom) || 0;
      const amount = s.sheetLevel === "full" ? 0 : caretScroll(rect.bottom, s.sheetHeight, win.innerHeight - keyboardOffset);
      if (!amount) { drawCaret(); return; }
      const start = win.scrollY, began = win.performance.now();
      const tick = now => {
        if (!isOpen || !s.sheet) return;
        const progress = reduced() ? 1 : Math.min(1, (now - began) / 200);
        // The sheet's easing is cubic-bezier(.2,0,0,1); solve x(t) for the same scroll timing.
        let lo = 0, hi = 1;
        for (let i = 0; i < 12; i++) { const t = (lo + hi) / 2, x = .6 * (1 - t) ** 2 * t + t ** 3; if (x < progress) lo = t; else hi = t; }
        const t = (lo + hi) / 2, eased = progress === 1 ? 1 : 3 * (1 - t) * t * t + t ** 3;
        win.scrollTo({ top: start + amount * eased, behavior: "instant" }); drawCaret();
        scrollFrame = progress < 1 ? win.requestAnimationFrame(tick) : null;
      };
      scrollFrame = win.requestAnimationFrame(tick);
    }
    function detachSheet() {
      win.visualViewport?.removeEventListener("resize", onViewport); win.visualViewport?.removeEventListener("scroll", onViewport);
      win.removeEventListener("scroll", drawCaret); doc.removeEventListener("focusin", drawCaret); doc.removeEventListener("focusout", onFocusOut);
      win.cancelAnimationFrame(scrollFrame); scrollFrame = null; sheetDrag = null;
      if (keyboardRestore) { s.folded = false; s.sheetLevel = keyboardRestore; }
      keyboardRestore = null; keyboardInPanel = false; s.keyboard = false;
    }
    function installSheetDrag() {
      // Touch events let a scrollable grid keep native scrolling until it reaches its top.
      ui.dock.addEventListener("touchstart", event => {
        if (!s.sheet || event.touches.length !== 1 || ui.peek) return;
        const target = event.target, grid = target.closest(".grid");
        const handle = target.closest(".sheet-handle"), bar = target.closest(".rail"), header = target.closest(".lk-head");
        if (target.closest("button") && !handle && !bar) return;
        if (!handle && !bar && !header && !(grid && grid.scrollTop <= 0)) return;
        const touch = event.touches[0];
        sheetDrag = { y: touch.clientY, x: touch.clientX, height: s.sheetHeight, lastY: touch.clientY, time: event.timeStamp, velocity: 0, grid: Boolean(grid), moved: false };
      }, { passive: true });
      ui.dock.addEventListener("touchmove", event => {
        const drag = sheetDrag; if (!drag || event.touches.length !== 1) return;
        const touch = event.touches[0], delta = drag.y - touch.clientY;
        if (!drag.moved) {
          if (Math.max(Math.abs(delta), Math.abs(touch.clientX - drag.x)) < 8) return;
          if (Math.abs(touch.clientX - drag.x) > Math.abs(delta) || drag.grid && delta >= 0) { sheetDrag = null; return; }
          drag.moved = true;
        }
        drag.velocity = (drag.lastY - touch.clientY) / Math.max(1, event.timeStamp - drag.time); drag.lastY = touch.clientY; drag.time = event.timeStamp;
        host.setAttribute("data-dragging", ""); ui.dock.style.animation = "none"; suppressClick = true;
        placeSheet(Math.max(0, Math.min(win.innerHeight - 36, drag.height + delta)));
        if (event.cancelable) event.preventDefault();
      }, { passive: false });
      const end = event => {
        const drag = sheetDrag; sheetDrag = null; if (!drag?.moved) return;
        void host.offsetHeight; void ui.spacer.offsetHeight;
        host.removeAttribute("data-dragging");
        const velocity = event.type === "touchcancel" || event.timeStamp - drag.time > 100 ? 0 : drag.velocity;
        const target = event.type === "touchcancel" ? drag.height : snapSheet(s.sheetHeight, velocity, win.innerHeight);
        if (!target) close(); else setSheetLevel(target === 72 ? "bar" : target === win.innerHeight - 36 ? "full" : "half");
        setTimer(() => { suppressClick = false; }, 0);
      };
      ui.dock.addEventListener("touchend", end); ui.dock.addEventListener("touchcancel", end);
    }
    function place() {
      const wasSheet = s.sheet;
      // A keyboard can shrink innerHeight past the portrait breakpoint without a rotation.
      const keyboardResize = wasSheet && viewportWidth === win.innerWidth && win.visualViewport && viewportBaseline - win.visualViewport.height > 150;
      const viewportHeight = keyboardResize ? Math.max(win.innerHeight, viewportBaseline) : win.innerHeight;
      s.sheet = portrait({ innerWidth: win.innerWidth, innerHeight: viewportHeight }) || (touch && viewportHeight > win.innerWidth); host.dataset.sheet = String(s.sheet);
      host.style.contain = "style";
      if (wasSheet !== s.sheet) {
        closePreview();
        if (!s.jobVisible && selection.size) renderTray();
        keyboardRestore = null; keyboardInPanel = false; s.keyboard = false;
        s.sheetLevel = s.folded ? "bar" : "half";
        if (!s.sheet) { ui.spacer.hidden = true; host.style.top = "0"; host.style.bottom = "0"; host.style.height = ""; ui.caret.hidden = true; }
      }
      if (s.sheet) { placeSheet(); return; }
      ui.fold.replaceChildren(icon(doc, "right"));
      const html = doc.documentElement, form = doc.querySelector("form#article_write_form"), wide = win.innerWidth >= 1024;
      const startingMargin = Number.parseFloat(win.getComputedStyle(html).marginRight) || 0;
      // Measure the final layout without an in-flight margin transition, then restore its
      // starting position before committing the animated destination in the same frame.
      html.classList.add("lakomics-arca-picker-fitting");
      html.classList.remove("lakomics-arca-picker-push");
      let width = Math.max(MIN_WIDTH, Math.min(s.panelWidth, win.innerWidth));
      const free = form ? win.innerWidth - form.getBoundingClientRect().right : 0;
      pushed = wide && form != null && free < (s.folded ? RAIL_WIDTH : width) + 16;
      const apply = value => { html.style.setProperty("--lakomics-picker-width", `${value}px`); html.classList.toggle("lakomics-arca-picker-push", pushed); };
      s.overlay = !wide;
      apply(s.folded ? RAIL_WIDTH : width);
      if (pushed && !s.folded) {
        const overflow = form.getBoundingClientRect().right - (win.innerWidth - width);
        if (overflow > 0) { width = Math.max(MIN_WIDTH, Math.floor(width - overflow)); apply(width); }
        if (form.getBoundingClientRect().right > win.innerWidth - width + 1) { width = MIN_WIDTH; s.overlay = true; pushed = false; apply(width); }
      }
      const oldCols = s.columns;
      s.width = width; s.columns = width < 300 ? 2 : width < 454 ? 3 : 4;
      host.style.setProperty("--panel-width", `${width}px`); host.style.setProperty("--columns", s.columns);
      host.dataset.folded = String(s.folded); host.dataset.overlay = String(s.overlay);
      ui.lk.inert = s.folded; ui.lk.setAttribute("aria-hidden", String(s.folded));
      ui.rail.inert = !s.folded; ui.rail.setAttribute("aria-hidden", String(!s.folded));
      ui.resize.hidden = s.folded; ui.resize.setAttribute("aria-valuenow", width);
      const destination = s.folded ? RAIL_WIDTH : width;
      html.classList.toggle("lakomics-arca-picker-push", startingMargin > 0); html.style.setProperty("--lakomics-picker-width", `${startingMargin}px`);
      void html.offsetWidth; html.classList.remove("lakomics-arca-picker-fitting");
      apply(destination); host.style.width = `${destination}px`;
      html.classList.toggle("lakomics-arca-picker-folded", s.folded);
      if (oldCols !== s.columns) regroup();
    }
    function onResize() {
      closePreview();
      if (resizeFrame != null) return;
      resizeFrame = win.requestAnimationFrame(() => {
        resizeFrame = null;
        if (isOpen) {
          const previousHeight = s.sheetHeight, wasSheet = s.sheet;
          place(); onViewport(); renderRail(); renderFooter(); scheduleFill();
          if (s.sheet && (!wasSheet || previousHeight !== s.sheetHeight)) revealCaret();
        }
      });
    }
    function unplace({ keepSheet = false } = {}) {
      doc.documentElement.classList.remove("lakomics-arca-picker-push", "lakomics-arca-picker-dragging", "lakomics-arca-picker-folded"); pushed = false;
      if (!keepSheet) { if (ui.spacer) ui.spacer.hidden = true; if (ui.caret) ui.caret.hidden = true; }
    }
    function syncTheme() { if (host) host.dataset.theme = detectTheme(doc); }
    function onSelectionChange() { if (isOpen) { editor.remember(); drawCaret(); } }
    async function open({ focus = true } = {}) {
      if (isOpen || opening) return;
      opening = true;
      editor.remember();
      try { if (!host) { await loadView(); mount(); } } finally { opening = false; }
      clearTimer(leaveTimer); leaveTimer = null;
      suppressClick = false;
      s.sheetLevel = s.folded ? "bar" : "half";
      isOpen = true; win.addEventListener("resize", onResize); win.visualViewport?.addEventListener("resize", onViewport); win.visualViewport?.addEventListener("scroll", onViewport);
      win.addEventListener("scroll", drawCaret); doc.addEventListener("focusin", drawCaret); doc.addEventListener("focusout", onFocusOut);
      host.style.display = ""; ui.dock.style.animation = ""; ui.dock.classList.remove("leaving"); syncTheme(); place(); onViewport();
      if (s.sheet) revealCaret();
      doc.addEventListener("selectionchange", onSelectionChange);
      themeObserver = new win.MutationObserver(syncTheme);
      for (const node of [doc.documentElement, doc.body]) if (node) themeObserver.observe(node, { attributes: true, attributeFilter: ["class"], subtree: node === doc.body });
      if (!editor.available()) setNotice("본문 편집기를 찾지 못함", () => { if (editor.available()) setNotice(""); else setNotice("본문 편집기를 찾지 못함"); });
      onOpenChange(true);
      renderPath(); renderScope(); renderTray(); renderFooter();
      if (s.hasGrid) { if (focus && !s.folded) focusTile(s.focus, false); scheduleFill(); } else await start({ silent: !focus });
      if (s.folded && focus && !s.sheet) ui.expand.focus();
    }
    function close({ animate = true } = {}) {
      if (!isOpen) return;
      cancelReorder?.(); isOpen = false; win.removeEventListener("resize", onResize); closePopover({ refocus: false }); closePreview();
      detachSheet();
      s.dragging = false; host.removeAttribute("data-dragging");
      clearTimer(retryTimer); retryTimer = null;
      doc.removeEventListener("selectionchange", onSelectionChange); themeObserver?.disconnect(); themeObserver = null;
      ui.dock.style.animation = "";
      if (animate) ui.dock.classList.add("leaving");
      const finish = () => { leaveTimer = null; if (!isOpen && host) host.style.display = "none"; };
      if (reduced() || !animate) finish(); else leaveTimer = setTimer(finish, 140);
      unplace(); onOpenChange(false);
      editor.restore();
    }
    function toggleOpen() { return isOpen ? setFolded(!s.folded, { focus: Boolean(root.activeElement) }) : open({ focus: false }); }
    function destroy() {
      isOpen = false; win.removeEventListener("resize", onResize); win.removeEventListener("keydown", popoverKey, true); win.cancelAnimationFrame(resizeFrame); win.cancelAnimationFrame(fillFrame); closePreview(); cancelReorder?.(); discardPrefetch(); clearTimer(retryTimer); clearTimer(leaveTimer); themeObserver?.disconnect();
      detachSheet(); ui.spacer?.remove();
      doc.removeEventListener("selectionchange", onSelectionChange); unplace(); host?.remove(); host = null;
      for (const url of thumbs.values()) { try { win.URL.revokeObjectURL(url); } catch {} }
      thumbs.clear();
    }

    return {
      open, close, toggle: toggleOpen, destroy, refresh, insert: insertSelected, selection, seen, jobs, state: s,
      get isOpen() { return isOpen; }, get root() { return root; }, get host() { return host; },
    };
  }

  globalThis.LakomicsPickerPanel = { createPanel, h, icon, portrait, snapSheet, caretScroll };
})();
