import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { SERIES_LABELS } from "../../autotags/dictionary";
import { prettifyName } from "../../autotags/autoTagModel";
import { commandErrorMessage } from "../../library/errorMessage";
import { suggestionName } from "./client";
import { modelName } from "../modelNames";

type Hint = {
  work: string;
  character: string | null;
  agreement: boolean;
  nameAgreement: boolean;
  registeredTag?: string;
};

export type SuggestionHint = {
  work: string | null;
  name: string | null | undefined;
  agreement?: boolean;
  nameAgreement?: boolean;
  tag?: string;
  estimated?: boolean;
  registered?: boolean;
  error: string;
};

export async function requestHint(assetIds: string[]): Promise<SuggestionHint> {
  try {
    const hint = await invoke<Hint | null>("identity_hint", { assetIds: assetIds.slice(0, 3) });
    const tag = hint?.character ?? hint?.registeredTag;
    return {
      tag,
      estimated: tag ? modelName(tag)?.estimated : false,
      work: hint && (SERIES_LABELS[hint.work] ?? prettifyName(hint.work)),
      name: hint?.character && (modelName(hint.character)?.name ?? suggestionName(hint.character).replace(/ \(.*\)$/, "")),
      agreement: hint?.agreement,
      nameAgreement: hint?.nameAgreement,
      error: "",
    };
  } catch (reason) {
    const error = reason && typeof reason === "object" && "code" in reason && reason.code === "character_runtime_failed"
      ? "Haruka 모델을 실행하지 못했어요. 모델과 태그 파일을 확인해 주세요."
      : commandErrorMessage(reason, "추천을 불러오지 못했어요.");
    return { work: null, name: null, error };
  }
}

function sampleKey(images: readonly { assetId: string }[]) {
  return images.length ? JSON.stringify(images.slice(0, 3).map(image => image.assetId)) : "";
}

// Keep one worker in flight. Rapid selection changes replace queued work, and
// the next group is prepared only after the current suggestion has arrived.
export function useDiscoveryHint(
  selected: readonly { assetId: string }[], upcoming: readonly { assetId: string }[],
) {
  const [results, setResults] = useState<Record<string, SuggestionHint>>({});
  const [busy, setBusy] = useState(false);
  const generation = useRef(0);
  const key = sampleKey(selected);
  const next = sampleKey(upcoming);
  const hint = results[key];
  const pending = !key ? "" : !hint ? key : !hint.error && !results[next] ? next : "";
  useEffect(() => {
    if (!pending || busy) return;
    const timer = window.setTimeout(async () => {
      const scan = generation.current;
      setBusy(true);
      const response = await requestHint(JSON.parse(pending));
      if (scan === generation.current) {
        setResults(previous => ({ ...previous, [pending]: response }));
      }
      setBusy(false);
    }, pending === key ? 180 : 450);
    return () => window.clearTimeout(timer);
  }, [pending, key, busy]);

  function resetHints() {
    generation.current++;
    setResults({});
  }
  function retry() {
    setResults(previous => {
      const copy = { ...previous };
      delete copy[key];
      return copy;
    });
  }
  return { hint, retry, resetHints };
}
