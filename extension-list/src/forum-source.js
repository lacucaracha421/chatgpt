(() => {
  "use strict";

  function siteFor(value) {
    try {
      const url = new URL(value);
      if (url.protocol !== "https:") return null;
      if (url.hostname === "arca.live") return "arca";
      if (["gall.dcinside.com", "m.dcinside.com"].includes(url.hostname)) return "dcinside";
    } catch {}
    return null;
  }

  function directUrl(value) {
    if (!value) return null;
    try {
      const url = new URL(value, globalThis.document?.baseURI || globalThis.location?.href);
      if (!["https:", "http:"].includes(url.protocol) || url.username || url.password || url.port) return null;
      if (/\.(m3u8|mpd)(?:$|[?#])/i.test(url.href)) return null;
      return url.href;
    } catch { return null; }
  }

  function fileType(value) {
    const path = new URL(value).pathname;
    if (/\.(png|jpe?g|gif|webp|avif|bmp)$/i.test(path)) return "image";
    if (/\.(mp4|webm|mov|m4v)$/i.test(path)) return "video";
    if (/\.(mp3|m4a|ogg|wav|flac|aac)$/i.test(path)) return "audio";
    return "file";
  }

  function largestSrcset(value) {
    return String(value || "").split(",").map(part => {
      const [url, size = "1x"] = part.trim().split(/\s+/);
      return { url, size: Number.parseFloat(size) * (size.endsWith("x") ? 1000 : 1) };
    }).filter(item => directUrl(item.url) && Number.isFinite(item.size))
      .sort((a, b) => b.size - a.size)[0]?.url;
  }

  const CHROME_SELECTOR = [
    "header", "nav", "footer", "aside",
    '[role="banner"]', '[role="navigation"]', '[role="menubar"]', '[role="toolbar"]', '[role="tablist"]',
    ".navbar", ".navbar-wrapper", ".nav-bar",
    ".sidebar", ".right-sidebar", ".sticky-container",
    ".ad", ".ads", ".ad-wrapper", ".adsbygoogle", "ins.adsbygoogle",
  ].join(", ");

  const EDITABLE_SELECTOR = 'input, textarea, select, [contenteditable="true"], [contenteditable=""], form#article_write_form, .write-body';

  // Arca Live real content containers (post body, attachments, comment uploads, lightbox/modal viewer).
  const ARCA_CONTENT_SELECTOR = [
    ".article-body",
    ".article-content",
    ".article-file",
    ".fr-view",
    ".article-comment",
    ".comment-wrapper",
    ".comment-item",
    '[role="dialog"]',
    ".modal",
    '[class*="lightbox" i]',
    '[class*="viewer" i]',
    '[id*="viewer" i]',
  ].join(", ");

  // Arca Live chrome, board lists, previews, editor toolbars, avatars, and ArcaCon emoticons.
  const ARCA_EXCLUDED_SELECTOR = [
    "form#article_write_form",
    ".write-body",
    ".fr-toolbar",
    ".fr-popup",
    ".board-title",
    ".board-info",
    ".channel-icon",
    ".channel-banner",
    ".list-table",
    ".board-article-list",
    ".article-list",
    ".vrow",
    ".vrow-preview",
    ".vrow-hybrid",
    ".emoticon",
    ".emoticon-wrapper",
    ".emoticons-wrapper",
    ".arca-emoticon",
    "[data-emoticon-id]",
    ".user-info",
    ".member-info",
    ".avatar",
  ].join(", ");

  const EMOTICON_OR_UI_ANCESTOR = [
    ".emoticon", ".emoticon-wrapper", ".emoticons-wrapper", ".arca-emoticon", "[data-emoticon-id]",
    ".dccon", ".written_dccon", ".dccon_wrap",
    ".user-info", ".member-info", ".avatar",
  ].join(", ");

  const UI_MEDIA_CLASS = /\b(?:emoticon|dccon|emoji|avatar|favicon|badge|logo|icon)\b/i;

  function isXHostname(hostname) {
    return /(?:^|\.)(?:x|twitter)\.com$/i.test(String(hostname || ""));
  }

  function isStandaloneMedia(media) {
    const doc = media?.ownerDocument;
    return Boolean(doc && /^(?:image|video|audio)\//i.test(doc.contentType || ""));
  }

  function isEditable(node) {
    return Boolean(node?.isContentEditable || node?.closest?.(EDITABLE_SELECTOR));
  }

  function isTooSmallMedia(media) {
    if (!media || isStandaloneMedia(media)) return false;
    const tag = String(media.tagName || "").toLowerCase();
    if (tag === "audio") return false;
    const rect = media.getBoundingClientRect?.();
    if (rect && (rect.width > 0 || rect.height > 0)) {
      return Math.max(rect.width, rect.height) < 80 || Math.min(rect.width, rect.height) < 48;
    }
    const nw = Number(media.naturalWidth || media.videoWidth || media.getAttribute?.("width")) || 0;
    const nh = Number(media.naturalHeight || media.videoHeight || media.getAttribute?.("height")) || 0;
    if (nw > 0 && nh > 0) {
      return Math.max(nw, nh) < 80 || Math.min(nw, nh) < 48;
    }
    return false;
  }

  function isNonContentMedia(media, mediaUrl, source) {
    if (isStandaloneMedia(media)) return false;
    const tag = String(media.tagName || "").toLowerCase();
    if (tag === "img" && /\.(?:svg|ico)(?:$|[?#])/i.test(mediaUrl)) return true;
    if (tag === "img" && /\/emoji\/v\d+\//i.test(mediaUrl)) return true;
    if (media.closest?.(EMOTICON_OR_UI_ANCESTOR)) return true;
    const className = typeof media.className === "string" ? media.className : "";
    if (UI_MEDIA_CLASS.test(className)) return true;
    if (source === "web" && media.closest?.('button, [role="button"]')) {
      const rect = media.getBoundingClientRect?.();
      if (!rect || (rect.width <= 0 && rect.height <= 0) || Math.max(rect.width, rect.height) < 160) return true;
    }
    return isTooSmallMedia(media);
  }

  function findCandidate(target, allowGeneric = false) {
    const sourceUrl = /^https?:/.test(globalThis.location?.href || "") ? globalThis.location.href : globalThis.document?.baseURI;
    const source = siteFor(sourceUrl) ?? (allowGeneric && directUrl(sourceUrl) ? "web" : null);
    if (!source) return null;
    if (source === "web" && isXHostname(globalThis.location?.hostname)) return null;
    if (!target || isEditable(target)) return null;
    const media = target?.closest?.("img, video, audio")
      ?? target?.closest?.(".video-js")?.querySelector?.("video");
    const standalone = Boolean(media && isStandaloneMedia(media));
    if (!standalone) {
      if (target.closest?.(CHROME_SELECTOR)) return null;
      if (source === "arca") {
        if (target.closest?.(ARCA_EXCLUDED_SELECTOR)) return null;
        if (!target.closest?.(ARCA_CONTENT_SELECTOR)) return null;
      }
    }
    const link = target?.closest?.("a[href]");
    let element = media;
    let mediaUrl = null;
    let type;
    let filename = null;
    if (media) {
      type = String(media.tagName).toLowerCase() === "img" ? "image" : String(media.tagName).toLowerCase();
      const linked = directUrl(link?.getAttribute?.("href"));
      mediaUrl = type === "image" && linked && fileType(linked) === "image" ? linked : null;
      mediaUrl ??= [media.getAttribute?.("data-originalurl"), media.getAttribute?.("data-original"), media.getAttribute?.("data-src"),
        type === "image" ? largestSrcset(media.getAttribute?.("srcset")) : null,
        media.currentSrc, media.src, media.getAttribute?.("src"),
        ...Array.from(media.querySelectorAll?.("source[src]") ?? [], (node) => node.getAttribute("src")),
      ].map(directUrl).find(Boolean);
      if (!mediaUrl || isNonContentMedia(media, mediaUrl, source)) return null;
    } else if (link) {
      if (link.closest?.('button, [role="button"]')) return null;
      mediaUrl = directUrl(link.getAttribute("href"));
      if (!mediaUrl) return null;
      const url = new URL(mediaUrl);
      const download = link.getAttribute("download");
      const forumDownload = (source === "arca" || source === "dcinside") && /\/(?:download|file_down)(?:\.|\/|$)/i.test(url.pathname);
      if (download === null && fileType(mediaUrl) === "file"
        && !/\.(zip|7z|rar|pdf|txt|json|csv|psd|clip|epub|torrent)$/i.test(url.pathname)
        && !forumDownload) return null;
      element = link;
      type = fileType(mediaUrl);
      const label = link.textContent?.trim() || "";
      filename = download || (/\.[a-z0-9]{1,8}$/i.test(label) ? label : null);
    }
    if (!mediaUrl || !element) return null;
    // ArcaRefresher's JPEG optimization: avoid forcing orig for known widths <=1280.
    // Unknown dimensions stay on the original path; explicit URL choices are preserved.
    const url = new URL(mediaUrl);
    if (source === "arca" && (url.hostname === "ac-o.arca.live" || /^(ac-[a-z0-9-]+|ac)\.namu\.la$/.test(url.hostname))) {
      const width = Number(media?.getAttribute?.("width"));
      const fastJpeg = type === "image" && /^img$/i.test(media?.tagName ?? "")
        && /\.jpe?g$/i.test(url.pathname) && Number.isFinite(width) && width > 0 && width <= 1280;
      if (!fastJpeg || url.searchParams.getAll("type").includes("orig")) {
        url.searchParams.set("type", "orig");
      }
    }
    return { source, type, element, mediaUrl: url.href, sourceUrl, filename };
  }

  globalThis.LakomicsForumSource = { findCandidate, findGenericCandidate: target => findCandidate(target, true), siteFor };
})();
