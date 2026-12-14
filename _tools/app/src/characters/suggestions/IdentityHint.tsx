import { useState } from "react";
import { Button } from "../../shared/ui/Button";
import { requestHint, type SuggestionHint } from "./identitySuggestions";
import "./IdentityHint.css";

function Details({ hint }: { hint: SuggestionHint }) {
  if (!hint.work) return <span>추천할 단서가 부족해요.</span>;
  return <>
    <span>추천 작품 <strong>{hint.work}</strong> · {hint.agreement ? "두 모델 일치" : "Haruka"}</span>
    {hint.name && <span title={hint.tag}>추천 이름 <strong>{hint.name}</strong> · {hint.registered ? "기존 캐릭터" : hint.nameAgreement ? "두 모델 일치" : "Haruka"}{hint.estimated && !hint.registered ? " · 표기 확인" : ""}</span>}
  </>;
}

export function DiscoveryHint({ hint, retry, count, series }: {
  hint?: SuggestionHint;
  retry(): void;
  count: number;
  series: string;
}) {
  return <div className="identity-hint" aria-live="polite">
    <span>등록 위치 <strong>{series}</strong></span>
    {!hint ? <span>{count > 3 ? "앞 3장으로 " : ""}작품과 이름을 찾는 중…</span>
      : hint.error ? <>
        <span role="alert">{hint.error}</span>
        <Button type="button" size="sm" onClick={retry}>다시 추천</Button>
      </> : <Details hint={hint} />}
  </div>;
}

export function IdentityHint({ assetIds }: { assetIds: string[] }) {
  if (!assetIds.length) return null;
  return <SelectionHint key={JSON.stringify(assetIds)} assetIds={assetIds} />;
}

function SelectionHint({ assetIds }: { assetIds: string[] }) {
  const [hint, setHint] = useState<SuggestionHint>();
  const [busy, setBusy] = useState(false);
  async function lookup() {
    setBusy(true);
    setHint(await requestHint(assetIds));
    setBusy(false);
  }

  return <div className="identity-hint" aria-live="polite">
    {(!hint || hint.error) && <Button type="button" size="sm" disabled={busy} onClick={() => void lookup()}>
      {busy ? "비교 중…" : "작품·이름 추천"}
    </Button>}
    {hint && (hint.error ? <span role="alert">{hint.error}</span> : <Details hint={hint} />)}
  </div>;
}
