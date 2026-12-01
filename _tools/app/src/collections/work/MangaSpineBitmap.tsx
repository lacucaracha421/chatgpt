import { createContext, useContext, useEffect, useRef, useState, type ReactNode, type SyntheticEvent } from "react";
import { peekSpineBitmap, requestSpineBitmap, type SpineBitmap } from "./mangaSpineBitmaps";
import { spineBitmapKey, type SpineBitmapSpec } from "./mangaSpineBitmapCache";

export const MangaBitmapScale = createContext({ scale: 1, dpr: 1 });

// One shared viewport observer for all mounted manga spines (not one observer per volume).
const visibilityCallbacks = new Map<Element, Set<(visible: boolean) => void>>();
let sharedObserver: IntersectionObserver | null = null;
function observeSpineVisibility(element: Element, callback: (visible: boolean) => void): () => void {
  if (typeof IntersectionObserver === "undefined") return () => {};
  sharedObserver ??= new IntersectionObserver(entries => {
    for (const entry of entries) {
      const listeners = visibilityCallbacks.get(entry.target);
      if (listeners) for (const listener of listeners) listener(entry.isIntersecting);
    }
  });
  let listeners = visibilityCallbacks.get(element);
  if (!listeners) {
    listeners = new Set();
    visibilityCallbacks.set(element, listeners);
    sharedObserver.observe(element);
  }
  listeners.add(callback);
  return () => {
    const current = visibilityCallbacks.get(element);
    if (!current) return;
    current.delete(callback);
    if (!current.size) {
      visibilityCallbacks.delete(element);
      sharedObserver?.unobserve(element);
    }
    if (!visibilityCallbacks.size && sharedObserver) { sharedObserver.disconnect(); sharedObserver = null; }
  };
}

/** The loading slot itself is decoded and revealed; no fresh <img> on promotion. */
export function MangaSpineBitmap({ spec, children, onReady, paperWhilePending = false }: {
  spec: SpineBitmapSpec; children: ReactNode; onReady?(ratio: number | null): void; paperWhilePending?: boolean;
}) {
  const density = useContext(MangaBitmapScale);
  const input = { ...spec, ...density };
  const key = spineBitmapKey(input);
  const cached = typeof peekSpineBitmap === "function" ? peekSpineBitmap(input) : undefined;
  const [prepared, setPrepared] = useState<{ key: string; value: SpineBitmap } | null>(() => cached ? { key, value: cached } : null);
  const [painted, setPainted] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const image = useRef<HTMLImageElement>(null);
  const visible = useRef(false);
  const current = useRef(key); current.current = key;
  const value = prepared?.key === key ? prepared.value : cached ?? null;
  const ready = Boolean(value && painted === key);
  useEffect(() => {
    // Returning to a formerly painted key still changes this slot's source: decode it again.
    setPainted(null);
    setFailed(null);
    const hit = typeof peekSpineBitmap === "function" ? peekSpineBitmap(input) : undefined;
    if (hit) {
      setPrepared(prev => prev?.key === key && prev.value === hit ? prev : { key, value: hit });
      return;
    }
    const parent = image.current?.parentElement;
    const stopObserving = parent ? observeSpineVisibility(parent, isVisible => { visible.current = isVisible; }) : () => {};
    let live = true;
    const cancel = requestSpineBitmap(input, {
      priority: () => visible.current ? 0 : 1,
      done: value => { if (live) setPrepared({ key, value }); },
      failed: () => { if (live) setFailed(key); },
    });
    return () => { live = false; cancel(); stopObserving(); };
    // The key contains every rendering input; input is intentionally not an effect dependency.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  const decoded = async (event: SyntheticEvent<HTMLImageElement>) => {
    const element = event.currentTarget;
    try { await element.decode(); } catch { if (current.current === key) setFailed(key); return; }
    if (element.isConnected && current.current === key && element.getAttribute("src") === value?.url) {
      onReady?.(value.ratio);
      setPainted(key);
    }
  };
  return <>
    {!ready && ((paperWhilePending || Boolean(cached)) && failed !== key
      ? <span className="manga-spine-strip" aria-hidden="true" style={{ background: input.privacy ? "#f4f1e9" : input.ink }} />
      : children)}
    <img ref={image} className="manga-spine-strip manga-spine-bitmap" src={value?.url} alt="" aria-hidden="true" draggable={false}
      onLoad={decoded} onError={() => setFailed(key)} style={{ visibility: ready ? undefined : "hidden" }} />
  </>;
}
