import { BusyLabel } from "../shared/ui/BusyLabel";
import { useState } from "react";
import { applyTaggerReview, previewTaggerReview, type TaggerReviewPreview, type TaggerReviewSummary } from "../characters/taggerReviewClient";
import { commandErrorMessage } from "../library/errorMessage";
import { Button } from "../shared/ui/Button";

function targetLines(summary: TaggerReviewSummary) {
  return summary.targets.filter((target) => target.count > 0).sort((a, b) => b.count - a.count)
    .map((target) => `${target.seriesName} › ${target.targetName} ${target.count.toLocaleString("ko-KR")}`).join(" · ");
}

export function TaggerReviewSettings({ disabled }: { disabled: boolean }) {
  const [preview, setPreview] = useState<TaggerReviewPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<{ text: string; error: boolean } | null>(null);

  async function run(action: "preview" | "apply") {
    if (busy || disabled) return;
    setBusy(true);
    setMessage(null);
    try {
      if (action === "preview") {
        setPreview(await previewTaggerReview());
      } else if (preview) {
        const applied = await applyTaggerReview(preview.previewToken);
        setPreview(null);
        setMessage({ text: `태그 추천 ${applied.recommend.count.toLocaleString("ko-KR")}건을 반영했어요.`, error: false });
      }
    } catch (reason) {
      const stale = String((reason as { code?: string })?.code ?? reason).includes("stale");
      setPreview(null);
      setMessage({ text: stale ? "미리보기 이후 데이터가 바뀌었습니다. 다시 미리보기 해 주세요." : commandErrorMessage(reason, "자동 태그 판단을 적용하지 못했습니다."), error: true });
    } finally {
      setBusy(false);
    }
  }

  return <dl className="settings-view__property">
    <dt>자동 태그 판단 적용</dt>
    {preview && <dd className="settings-view__status settings-view__stacked-status">
      <span>태그 추천 {preview.recommend.count.toLocaleString("ko-KR")}건{preview.recommend.count > 0 && ` — ${targetLines(preview.recommend)}`}</span>
    </dd>}
    <dd className="settings-view__inline-controls"><Button size="sm" disabled={busy || disabled} onClick={() => void run("preview")}><BusyLabel busy={!!(busy && !preview)} idle={"미리보기"}>계산 중…</BusyLabel></Button>
    {preview && <Button size="sm" disabled={busy || disabled || preview.recommend.count === 0} onClick={() => void run("apply")}><BusyLabel busy={!!(busy)} idle={"적용"}>적용 중…</BusyLabel></Button>}</dd>
    {message && <dd className="settings-view__row-message" role={message.error ? "alert" : "status"}>{message.text}</dd>}
  </dl>;
}
