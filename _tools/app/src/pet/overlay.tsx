import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { usePetActivity } from "./activity";
import { PetSprite } from "./PetSprite";
import { IDLE, kimPine, usePetSettings, WORKING } from "./pet";

function Overlay() {
  const { settings } = usePetSettings();
  const activity = usePetActivity();
  const [unavailable, setUnavailable] = useState<string>();
  const [direction, setDirection] = useState<number>();
  const [wave, setWave] = useState(false);
  const [result, setResult] = useState<number>();
  const wasWorking = useRef(false);
  const wasFailed = useRef(false);
  const local = settings?.followLakomics ? activity : "idle";
  const busy = local === "working";

  useEffect(() => {
    if (!settings?.followLakomics || local === "waiting") setResult(undefined);
    else if (busy) { setResult(undefined); setWave(false); }
    else if (wasWorking.current) setResult(local === "failed" && !wasFailed.current ? 5 : 8);
    wasWorking.current = busy;
    if (!busy) wasFailed.current = local === "failed";
  }, [busy, local, settings?.followLakomics]);

  useEffect(() => {
    if (result === undefined) return;
    const timer = window.setTimeout(() => setResult(undefined), 2400);
    return () => window.clearTimeout(timer);
  }, [result]);
  useEffect(() => {
    if (!wave) return;
    const timer = window.setTimeout(() => setWave(false), 900);
    return () => window.clearTimeout(timer);
  }, [wave]);

  useEffect(() => {
    const pet = getCurrentWindow();
    let x: number | undefined;
    let timer: number;
    const stop = pet.onMoved(({ payload }) => {
      if (x !== undefined && x !== payload.x) {
        setDirection(payload.x > x ? 1 : 2);
        window.clearTimeout(timer);
        timer = window.setTimeout(() => setDirection(undefined), 250);
      }
      x = payload.x;
    });
    return () => { void stop.then(unlisten => unlisten()); window.clearTimeout(timer); };
  }, []);

  if (!settings) return null;
  const row = direction ?? (busy ? WORKING : wave ? 3 : local === "waiting" ? 6 : result ?? IDLE);
  return <div style={{ height: "100%" }}
    onContextMenu={event => event.preventDefault()}
    onPointerDown={event => {
      if (event.button !== 0) return;
      if (!busy) setWave(true);
      void getCurrentWindow().startDragging();
    }}>
    <PetSprite settings={unavailable === settings.petId ? { ...settings, petId: kimPine.id } : settings}
      row={row} onError={() => setUnavailable(settings.petId)}
      onReady={() => { void invoke("desktop_pet_ready"); }} />
  </div>;
}

createRoot(document.getElementById("pet")!).render(<Overlay />);
