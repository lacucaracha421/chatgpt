import type { CharacterTarget } from "../characters/api";
import type { S36PublicationSettings, S36Readiness } from "../characters/S36Publication";
import type { ShadowReviewSummary, ShadowVerdictCounts } from "../characters/shadowReviewApi";

export type RecognitionEligibility = "기록 부족" | "오판 초과" | "기준 충족" | "수동" | "꺼짐" | "미확인";
export type RecognitionRow = {
  targetId: string;
  name: string;
  recognition: RecognitionEligibility;
  /** 확인에서 판단한 학습 인식 후보 (the readiness count of reviewed automatic candidates), people and the automatic tags together. */
  judged: number;
  /** Of `judged`, the ones the automatic tags judged by agreeing (자동). */
  judgedAuto: number;
  /** 맞음 예시. */
  examples: number;
  wrong: number;
  /** Of `wrong`, the ones the automatic tags judged (자동). */
  wrongAuto: number;
  allowed: number;
  /** Whether the numbers are still short of the 학습 인식 line (30 판단, 50 예시). */
  collecting: boolean;
};
export type RecognitionSeries = { seriesId: string; seriesName: string; rows: RecognitionRow[]; learning: number };

/** This is eligibility for placement without a matching name, not a per-image verdict. */
function eligibility(target: CharacterTarget, numbers: S36Readiness | undefined, settings: S36PublicationSettings | null): RecognitionEligibility {
  if (!target.enabled || target.manualOnly) return "수동";
  if (!settings) return "미확인";
  if (!settings.scoringEnabled) return "꺼짐";
  if (numbers?.status === "learning") return "기준 충족";
  return numbers?.status === "hold" ? "오판 초과" : "기록 부족";
}

/** Characters grouped by series, each with its 판단 / 예시 / 틀림 numbers; busiest series first. */
export function recognitionSeries(
  targets: readonly CharacterTarget[],
  readiness: ReadonlyMap<string, S36Readiness>,
  settings: S36PublicationSettings | null,
  seriesName: (id: string) => string | undefined,
): RecognitionSeries[] {
  const bySeries = new Map<string, RecognitionSeries>();
  for (const target of targets) {
    if (target.role === "extras" || !target.seriesClassificationId) continue;
    const seriesId = target.seriesClassificationId;
    let series = bySeries.get(seriesId);
    if (!series) bySeries.set(seriesId, series = { seriesId, seriesName: seriesName(seriesId) ?? "시리즈 없음", rows: [], learning: 0 });
    const numbers = readiness.get(target.id);
    const judged = numbers?.reviewed ?? 0, examples = numbers?.examples ?? 0, wrong = numbers?.wrong ?? 0;
    const judgedAuto = numbers?.reviewedAuto ?? 0, wrongAuto = numbers?.wrongAuto ?? 0;
    const recognition = eligibility(target, numbers, settings);
    series.rows.push({ targetId: target.id, name: target.displayName, recognition, judged, judgedAuto, examples, wrong, wrongAuto, allowed: numbers?.allowed ?? 1,
      collecting: !numbers || numbers.status === "collecting" });
    if (recognition === "기준 충족") series.learning += 1;
  }
  const result = [...bySeries.values()];
  for (const series of result) series.rows.sort((a, b) => b.judged - a.judged || b.examples - a.examples || a.name.localeCompare(b.name, "ko"));
  return result.sort((a, b) => b.learning - a.learning || b.rows.reduce((sum, row) => sum + row.judged, 0) - a.rows.reduce((sum, row) => sum + row.judged, 0) || a.seriesName.localeCompare(b.seriesName, "ko"));
}

export type AccuracyRow = { label: string; judged: number; accepted: number; percent: number | null };
const accuracy = (label: string, counts: ShadowVerdictCounts | undefined): AccuracyRow => {
  const accepted = counts?.accepted ?? 0, judged = accepted + (counts?.rejected ?? 0);
  return { label, judged, accepted, percent: judged > 0 ? Math.round((accepted / judged) * 100) : null };
};

/** The overall table: how often the people's 확인 agreed with each kind of suggestion. */
export function accuracyRows(candidates: ShadowReviewSummary | null, doubtful: ShadowReviewSummary | null): AccuracyRow[] {
  return [
    accuracy("자동 후보", candidates?.automatic),
    accuracy("추천 후보", candidates?.recommended),
    accuracy("학습 인식이 넣은 것 다시 봄", doubtful?.doubtful),
  ];
}
