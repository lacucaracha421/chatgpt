import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

export type PetInfo = { id: string; name: string; description: string; rows: number };
export const kimPine: PetInfo = {
  id: "kim-pine", name: "킴 파인", description: "무표정하게 기다리다가 작업 중엔 스네어를 두드리는 킴 파인.", rows: 9,
};

export const motions = [
  { name: "대기", frames: [1680, 660, 660, 840, 840, 1920] },
  { name: "오른쪽 이동", frames: [120, 120, 120, 120, 120, 120, 120, 220] },
  { name: "왼쪽 이동", frames: [120, 120, 120, 120, 120, 120, 120, 220] },
  { name: "인사", frames: [140, 140, 140, 280] },
  { name: "점프", frames: [140, 140, 140, 140, 280] },
  { name: "실패", frames: [140, 140, 140, 140, 140, 140, 140, 240] },
  { name: "대기 요청", frames: [150, 150, 150, 150, 150, 260] },
  { name: "작업 중", frames: [120, 120, 120, 120, 120, 220] },
  { name: "완료", frames: [150, 150, 150, 150, 150, 280] },
] as const;
export const IDLE = 0;
export const WORKING = 7;
export type Playback = { speed: number; repeat: boolean };
export type PetSettings = {
  enabled: boolean; petId: string; size: number; followLakomics: boolean;
  motions: Partial<Record<number, Playback>>;
};

export function playback(prefs: PetSettings, row: number): Playback {
  return prefs.motions[row] ?? { speed: 100, repeat: true };
}

export function usePetSettings() {
  const [settings, setSettings] = useState<PetSettings>();
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    let stop: (() => void) | undefined;
    // Subscribe before reading so opening the page never rolls back a newer tray change.
    let received = false;
    void listen<PetSettings>("desktop-pet://changed", ({ payload }) => {
      received = true;
      if (live) setSettings(payload);
    }).then(async unlisten => {
      if (!live) { unlisten(); return; }
      stop = unlisten;
      const initial = await invoke<PetSettings>("desktop_pet_settings");
      if (live && !received) setSettings(initial);
    }).catch(cause => {
      if (live) setError(typeof cause === "string" ? cause : "펫 설정을 불러오지 못했어요.");
    });
    return () => { live = false; stop?.(); };
  }, []);
  return { settings, setSettings, error, setError };
}
