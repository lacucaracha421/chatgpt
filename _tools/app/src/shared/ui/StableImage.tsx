import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ImgHTMLAttributes, type Ref, type SyntheticEvent } from "react";

import { beginNativePhase } from "../nativePerf";
import { contentCross, EASE_STANDARD, reducedMotion } from "../motion/curves";
import { REVEAL_HOLD_ATTRIBUTE, viewportImageDecoded } from "../motion/viewportImages";

type StableImageProps = Omit<ImgHTMLAttributes<HTMLImageElement>, "src" | "alt"> & {
  src: string;
  alt: string;
  /** Receives each real image slot (including the spare loading slot). */
  ref?: Ref<HTMLImageElement>;
  onPreloadError?: () => void;
  /** Load one adjacent image in the actual spare DOM slot, after the current image is ready. */
  prefetchSrc?: string;
  /** A second adjacent source, using one extra DOM slot only when needed. */
  prefetchSecondarySrc?: string;
  /** Ordered adjacent sources to decode into spare DOM slots once the current image is ready. */
  prefetchSources?: readonly string[];
  /** Opt-in native-kit tracing; absent in ordinary image surfaces. */
  perfName?: string;
  /**
   * A new shelf cover may paint on load (no late 150ms fade either); replacements still
   * decode in the spare slot.
   */
  decodeFirst?: boolean;
  /** Tablet folder covers can opt out of the late first-load fade under reduced motion. */
  respectReducedMotion?: boolean;
};

type Slot = { src: string; alt: string; ready?: boolean; decoded?: boolean; failed?: boolean };

/**
 * Keeps the current image on screen until the next one has loaded and decoded.
 *
 * Image slots take turns: a hidden one loads the next source and becomes the visible one
 * once ready. Showing the element that did the loading matters on the PC (WebKitGTK), which does not
 * reliably reuse a preloaded `lakomics://` image for a fresh <img>, so swapping `src` flashed blank.
 */
export function StableImage({ src, alt, onPreloadError, prefetchSrc, prefetchSecondarySrc, prefetchSources, perfName, decodeFirst = true, respectReducedMotion = false, ...props }: StableImageProps) {
  const [slots, setSlots] = useState<(Slot | null)[]>([{ src, alt }, null]);
  const [active, setActive] = useState(0);
  const appeared = useRef(false);
  const firstFramePassed = useRef(false);
  // A cached load can arrive just after attachment. If it decodes before the first frame,
  // its first paint belongs to the page; only genuinely late first pixels need a fade.
  useLayoutEffect(() => {
    firstFramePassed.current = false;
    const frame = window.requestAnimationFrame(() => { firstFramePassed.current = true; });
    return () => window.cancelAnimationFrame(frame);
  }, []);
  const cached = useRef(new WeakMap<HTMLImageElement, string>());
  const imageRef = useCallback((element: HTMLImageElement | null) => {
    // Capture cache readiness at attachment, before a later load event can hide painted pixels.
    if (element?.complete && element.naturalWidth) cached.current.set(element, element.getAttribute("src") ?? "");
    if (typeof props.ref === "function") return props.ref(element);
    if (props.ref) props.ref.current = element;
  }, [props.ref]);
  const fade = useRef<Animation | null>(null);
  useEffect(() => () => fade.current?.cancel(), []);

  const wanted = useRef(src);
  wanted.current = src;
  const trace = useRef<ReturnType<typeof beginNativePhase>>(null);
  useLayoutEffect(() => {
    if (!perfName) return;
    const phase = beginNativePhase(`${perfName}.request`);
    trace.current = phase;
    // Paint of the slot's mount: with the viewer's zoom preview, the first picture on screen.
    const stopPaint = phase?.afterPaint("mounted-paint");
    return () => { stopPaint?.(); phase?.cancel(); trace.current = null; };
  }, [src, perfName]);
  useLayoutEffect(() => {
    if (slots[active]?.src !== src || !slots[active]?.ready) return;
    trace.current?.mark(slots[active]?.decoded ? "decoded" : "load-ready");
    return trace.current?.afterPaint("visible");
  }, [active, src, slots]);

  const rawPrefetch = prefetchSources ?? [prefetchSrc, prefetchSecondarySrc];
  const prefetchKey = rawPrefetch.filter((target): target is string => Boolean(target) && target !== src).join("\0");

  useEffect(() => {
    const targets = prefetchKey ? Array.from(new Set(prefetchKey.split("\0"))) : [];
    const current = slots[active];
    if (current?.src === src) {
      let updated = current.alt === alt ? slots : replaceSlot(slots, active, { ...current, alt });
      if (current.ready) {
        for (const target of targets) {
          if (updated.some(slot => slot?.src === target)) continue;
          const spare = updated.findIndex((slot, index) => index !== active && !targets.includes(slot?.src ?? ""));
          updated = replaceSlot(updated, spare < 0 ? updated.length : spare, { src: target, alt: "" });
        }
        const maxLiveSlots = Math.max(3, targets.length + 1);
        let liveCount = updated.filter(Boolean).length;
        if (liveCount > maxLiveSlots) {
          for (let index = updated.length - 1; index >= 0 && liveCount > maxLiveSlots; index--) {
            const slot = updated[index];
            if (index === active || !slot || targets.includes(slot.src)) continue;
            updated = clearSlot(updated, index);
            liveCount--;
          }
        }
      }
      if (updated !== slots) setSlots(updated);
      return;
    }
    const existing = slots.findIndex(slot => slot?.src === src);
    const other = existing >= 0 ? existing : pickSpareSlot(slots, active, targets);
    const next = slots[other];
    if (next?.src === src) {
      if (next.alt !== alt) setSlots((previous) => replaceSlot(previous, other, { ...next, alt }));
      if (next.failed) onPreloadError?.();
      else if (next.ready) setActive(other);
      return;
    }
    setSlots((previous) => replaceSlot(previous, other, { src, alt }));
  }, [active, alt, slots, src, prefetchKey, onPreloadError]);

  const loaded = (index: number, event: SyntheticEvent<HTMLImageElement>) => {
    const loadedSrc = slots[index]?.src;
    const element = event.currentTarget;
    const preparingOnLoad = Boolean(element.closest('[data-folder-move="pending"], [data-motion-view][style*="opacity: 0"]') || element.hasAttribute(REVEAL_HOLD_ATTRIBUTE));
    // A first bitmap must not paint while its asynchronous decode is still pending.
    // decodeFirst={false} callers paint their first bitmap on load and own its arrival.
    const held = decodeFirst && !appeared.current && loadedSrc === wanted.current && !slots[index]?.decoded && cached.current.get(element) !== loadedSrc && !viewportImageDecoded(element);
    if (held) element.style.opacity = "0";
    const show = (decoded: boolean) => {
      // Always release the hold, even when the source moved on meanwhile: React does not own
      // this inline opacity, so a stale hold would keep a later bitmap invisible for good.
      if (held) element.style.opacity = props.style?.opacity === undefined ? "" : String(props.style.opacity);
      if (!element.isConnected || element.getAttribute("src") !== loadedSrc) return;
      if (loadedSrc === wanted.current && !appeared.current) {
        appeared.current = true;
        // The area owns prepared images; only late first loads get their own fade. A late tile held
        // for a shared reveal (revealTogether) appears with its batch, not on a fade of its own.
        // The page may release its marker before this decode callback gets its turn.
        const preparing = preparingOnLoad || element.closest('[data-folder-move="pending"], [data-motion-view][style*="opacity: 0"]') || element.hasAttribute(REVEAL_HOLD_ATTRIBUTE);
        const late = firstFramePassed.current || typeof element.decode !== "function";
        if (held && late && !preparing && !(respectReducedMotion && reducedMotion()) && typeof element.animate === "function") {
          fade.current = element.animate([{opacity: 0}, {opacity: props.style?.opacity ?? 1}], {duration: contentCross.image, easing: EASE_STANDARD});
        }
      } else if (loadedSrc === wanted.current && index !== active) {
        fade.current?.cancel(); fade.current = null;
      }
      // A late speculative decode may only promote the source still requested by the viewer.
      if (loadedSrc === wanted.current) setActive(index);
      setSlots(previous => {
        const slot = previous[index];
        return slot?.src === loadedSrc && !slot.ready
          ? replaceSlot(previous, index, { ...slot, ready: true, decoded }) : previous;
      });
    };
    if (loadedSrc === wanted.current) trace.current?.mark("loaded");
    if (!decodeFirst && index === active && !slots[index]?.ready && slots.every((slot, other) => other === index || slot === null)) {
      show(false);
      return;
    }
    const phase = perfName ? beginNativePhase(`${perfName}.${loadedSrc === wanted.current ? "decode" : "prefetch-decode"}`) : null;
    const decoded = () => { phase?.mark("done"); phase?.cancel(); show(true); };
    if (typeof element.decode === "function") void element.decode().then(decoded, decoded);
    else decoded();
  };
  const failed = (index: number) => {
    // A speculative failure must not replace the current image with an error surface.
    if (index !== active) setSlots(previous => previous[index]
      ? replaceSlot(previous, index, { ...previous[index]!, failed: true }) : previous);
  };

  return <>{slots.map((slot, index) => slot && <img
    key={index}
    {...props}
    ref={imageRef}
    loading={index !== active ? "eager" : props.loading}
    src={slot.src}
    alt={index === active ? slot.alt : ""}
    // Inline style, not `hidden`: callers' classes (e.g. display: block) would override the attribute.
    // The loading element stays out of layout and invisible but keeps loading and decoding.
    style={index === active ? props.style : { ...props.style, position: "absolute", visibility: "hidden", pointerEvents: "none" }}
    data-stable-image-loading={index !== active ? "true" : undefined}
    data-stable-image-pending={index !== active && slot.src === src ? "true" : undefined}
    aria-hidden={index !== active ? true : undefined}
    onLoad={(event) => { loaded(index, event); if (slot.src === src) props.onLoad?.(event); }}
    onError={(event) => { failed(index); if (index === active) props.onError?.(event); }}
  />)}</>;
}

function replaceSlot(slots: (Slot | null)[], index: number, slot: Slot): (Slot | null)[] {
  const updated = [...slots];
  updated[index] = slot;
  return updated;
}

function clearSlot(slots: (Slot | null)[], index: number): (Slot | null)[] {
  const updated = [...slots];
  updated[index] = null;
  return updated;
}

function pickSpareSlot(slots: (Slot | null)[], active: number, targets: readonly string[]): number {
  const empty = slots.findIndex((slot, index) => index !== active && slot === null);
  if (empty >= 0) return empty;
  const unused = slots.findIndex((slot, index) => index !== active && slot !== null && !targets.includes(slot.src));
  if (unused >= 0) return unused;
  for (let index = slots.length - 1; index >= 0; index--) {
    if (index !== active) return index;
  }
  return slots.length;
}
