import { invoke } from "@tauri-apps/api/core";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { StableImage } from "../shared/ui/StableImage";
import { reducedMotion } from "../shared/motion/curves";
import { kimPine, motions, playback, type PetSettings } from "./pet";
import kimSheet from "./kim-pine.webp";
import "./sprite.css";

type Props = {
  settings: PetSettings; row: number; replay?: number;
  onReady?: () => void; onError?: () => void;
};

export function PetSprite({ settings, row, replay, onReady, onError }: Props) {
  const { petId } = settings;
  const [source, setSource] = useState(petId === kimPine.id ? kimSheet : "");
  const [reduce, setReduce] = useState(reducedMotion);
  const surface = useRef<HTMLDivElement>(null);
  const { speed, repeat } = playback(settings, row);
  const fail = useRef(onError);
  fail.current = onError;
  useEffect(() => {
    const query = window.matchMedia?.("(prefers-reduced-motion: reduce)");
    const update = () => setReduce(reducedMotion());
    query?.addEventListener("change", update);
    return () => query?.removeEventListener("change", update);
  }, []);
  useEffect(() => {
    if (petId === kimPine.id) { setSource(kimSheet); return; }
    let live = true;
    let url: string | undefined;
    void invoke<ArrayBuffer>("desktop_pet_sheet", { id: petId }).then(data => {
      if (!live) return;
      const type = new Uint8Array(data)[0] === 0x89 ? "image/png" : "image/webp";
      url = URL.createObjectURL(new Blob([data], { type }));
      setSource(url);
    }).catch(() => { if (live) fail.current?.(); });
    return () => { live = false; if (url) URL.revokeObjectURL(url); };
  }, [petId]);

  // The sheet has eight columns and square-pixel 192 x 208 cells in both versions.
  // Only the frame changes. Progress updates never restart a running loop.
  useLayoutEffect(() => {
    const node = surface.current!;
    const times = motions[row].frames;
    let timer: number;
    const frame = (column: number) => {
      node.style.setProperty("--pet-x", `${-100 * column}%`);
      if (reduce || (!repeat && column === times.length - 1)) return;
      timer = window.setTimeout(() => frame((column + 1) % times.length), times[column] * 100 / speed);
    };
    frame(0);
    return () => window.clearTimeout(timer);
  }, [row, speed, repeat, reduce, replay, source]);

  return <div ref={surface} className="pet-sprite" aria-hidden>
    {source && <StableImage alt="" src={source} draggable={false} style={{ top: `${-100 * row}%` }}
      onLoad={onReady} onError={onError} onPreloadError={onError} />}
  </div>;
}
