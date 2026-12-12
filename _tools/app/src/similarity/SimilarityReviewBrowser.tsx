import { BusyLabel } from "../shared/ui/BusyLabel";
import { AssetImage } from "../privacy/AssetImage";
import { Square2StackIcon } from "@heroicons/react/24/outline";
import { useCallback, useEffect, useId, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { SimilarityClues } from "./SimilarityClues";
import { assetClueSide, choiceLabel, EMPTY_CLUES, reasonSentence, sideNames, SIMILARITY_CHOICES } from "./clues";
import { assetUrl } from "../assets/mediaUrl";
import { commandErrorMessage } from "../library/errorMessage";
import type { ImageSimilarityScan, LibraryGateway, SimilarityDecision, SimilarityReviewAsset, SimilarityReviewSummary } from "../library/types";
import { useGraphite } from "../layout/AppShell";
import { ViewToolbar } from "../layout/ViewToolbar";
import { useAssetMask, usePrivacy } from "../privacy/PrivacyContext";
import { Badge } from "../shared/ui/Badge";
import { Button } from "../shared/ui/Button";
import { EmptyState } from "../shared/ui/EmptyState";
import { SegmentedControl } from "../shared/ui/SegmentedControl";
import { Skeleton } from "../shared/ui/Skeleton";
import { Tabs } from "../shared/ui/Tabs";
import { Toast } from "../shared/ui/Toast";
import { useAutoDismiss } from "../shared/ui/useAutoDismiss";
import { VideoSimilarityPanel } from "./video/VideoSimilarityPanel";
import { SIMILARITY_REVIEW_CHANGED_EVENT } from "./useSimilarityReviewInbound";
import { CompareTools, ImageCompare, useImageCompare, type CompareImage, type CompareSurfaceState } from "./compare/ImageCompare";
import { FIT } from "./compare/compareView";
import { REVIEW_TITLE } from "./reviewLabels";

type Props = {
  gateway: LibraryGateway;
  onCountChange(count: number): void;
  onClose(): void;
  videoAssetIds?: string[];
};

const NO_VIDEO_SELECTION: string[] = [];
const REVIEW_MODES = [{ value: "image", label: "이미지" }, { value: "video", label: "영상" }] as const;
const INCOMING_EFFECTS: Record<SimilarityDecision, string | null> = {
  keep_existing: "새 이미지 영구 삭제",
  replace_existing: "기존 이미지 휴지통 이동",
  keep_both: null,
};

export function SimilarityReviewBrowser({ videoAssetIds = NO_VIDEO_SELECTION, ...props }: Props) {
  const [mode, setMode] = useState<"image" | "video">(videoAssetIds.length >= 2 ? "video" : "image");
  // Each panel mounts its own toolbar. Keep arrow navigation on the new selector after switching.
  const restoreFocus = useRef(false);
  const modeTabs = useGraphite() ? <div className="similarity-review__mode" ref={node => {
    if (!node || !restoreFocus.current) return;
    restoreFocus.current = false;
    node.querySelector<HTMLButtonElement>('[role="radio"][aria-checked="true"]')?.focus({ preventScroll: true });
  }}>
    <SegmentedControl label="검토 미디어" options={REVIEW_MODES} value={mode} onChange={next => {
      restoreFocus.current = next !== mode;
      setMode(next);
    }} />
  </div> : <Tabs label="검토 미디어" tabs={REVIEW_MODES} value={mode} onChange={setMode} />;
  return <div className="similarity-review-workspace">
    {mode === "video" ? <VideoSimilarityPanel assetIds={videoAssetIds} onClose={props.onClose} modeTabs={modeTabs} /> : <ImageSimilarityReviewBrowser {...props} modeTabs={modeTabs} />}
  </div>;
}

function ImageSimilarityReviewBrowser({ gateway, onCountChange, onClose, modeTabs }: Props & { modeTabs: ReactNode }) {
  const graphite = useGraphite();
  const effectId = useId();
  const [review, setReview] = useState<SimilarityReviewSummary | null>(null);
  const reviewRef = useRef<SimilarityReviewSummary | null>(null);
  const [staged, setStaged] = useState<{review: SimilarityReviewSummary; count: number; generation: number} | null>(null);
  const [totalCount, setTotalCount] = useState(0);
  const [initialTotal, setInitialTotal] = useState(0);
  const [loading, setLoading] = useState(true);
  const [listError, setListError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const [scan, setScan] = useState<ImageSimilarityScan | null | undefined>(undefined);
  const [scanRunning, setScanRunning] = useState(false);
  const scanCancelled = useRef(false);
  useEffect(() => {
    const cancel = () => { scanCancelled.current = true; };
    window.addEventListener("lakomics:cancel-user-scans", cancel);
    return () => window.removeEventListener("lakomics:cancel-user-scans", cancel);
  }, []);
  const [message, setMessage] = useState<string | null>(null);
  useAutoDismiss(message, setMessage);
  const generationRef = useRef(0);
  const mountedRef = useRef(false);
  const compare = useImageCompare(review?.id);

  const load = useCallback(async (afterDecision = false) => {
    const generation = ++generationRef.current;
    setLoading(true);
    setStaged(null);
    setMessage(null);
    try {
      const page = await gateway.listSimilarityReviews({ after: null, limit: 1 });
      if (generation !== generationRef.current) return;
      setListError(null);
      const next = page.items[0] ?? null;
      if (reviewRef.current && next && next.id !== reviewRef.current.id) {
        setStaged({ review: next, count: page.totalCount, generation });
        return;
      }
      setStaged(null);
      setReview(next);
      reviewRef.current = next;
      setTotalCount(page.totalCount);
      setInitialTotal((current) => Math.max(current, page.totalCount));
      onCountChange(page.totalCount);
    } catch (error) {
      if (generation === generationRef.current) {
        // A committed decision cannot be submitted again when fetching its successor fails.
        reviewRef.current = null;
        setReview(null);
        setListError(afterDecision ? "선택은 저장했지만 다음 검토 목록을 불러오지 못했습니다." :
          commandErrorMessage(error, "유사 이미지 검토 목록을 불러오지 못했습니다."));
      }
    } finally {
      if (generation === generationRef.current) setLoading(false);
    }
  }, [gateway, onCountChange]);

  useEffect(() => {
    mountedRef.current = true;
    void load();
    return () => { mountedRef.current = false; generationRef.current += 1; };
  }, [load]);

  // Decisions made on a phone and applied here resolve pairs underneath this screen.
  const pendingRef = useRef(false);
  pendingRef.current = pending;
  useEffect(() => {
    const reload = () => { if (!pendingRef.current) void load(); };
    window.addEventListener(SIMILARITY_REVIEW_CHANGED_EVENT, reload);
    return () => window.removeEventListener(SIMILARITY_REVIEW_CHANGED_EVENT, reload);
  }, [load]);

  useEffect(() => {
    let active = true;
    if (!gateway.getImageSimilarityScan) {
      setScan(null);
      return () => { active = false; };
    }
    void gateway.getImageSimilarityScan()
      .then((value) => { if (active) setScan(value); })
      .catch((error) => {
        if (!active) return;
        setScan(null);
        setMessage(commandErrorMessage(error, "기존 보관함 검사 상태를 불러오지 못했습니다."));
      });
    return () => { active = false; };
  }, [gateway]);

  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !pending) onClose();
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [onClose, pending]);

  async function decide(decision: SimilarityDecision) {
    if (!review || pending) return;
    setPending(true);
    setMessage(null);
    try {
      await gateway.decideSimilarityReview({ reviewId: review.id, decision });
      if (!mountedRef.current) return;
      await load(true);
    } catch (error) {
      if (mountedRef.current) setMessage(commandErrorMessage(error, "선택을 저장하지 못했습니다."));
    } finally {
      if (mountedRef.current) setPending(false);
    }
  }

  async function runHistoricalScan() {
    if (scanRunning || !gateway.startImageSimilarityScan || !gateway.runImageSimilarityScanBatch) return;
    scanCancelled.current = false;
    setScanRunning(true);
    setMessage(null);
    try {
      let current = scan && !scan.completed ? scan : await gateway.startImageSimilarityScan();
      if (!mountedRef.current) return;
      setScan(current);
      while (mountedRef.current && !scanCancelled.current && !current.completed) {
        current = await gateway.runImageSimilarityScanBatch(current.id);
        if (!mountedRef.current) return;
        setScan(current);
      }
      if (mountedRef.current) await load();
    } catch (error) {
      if (mountedRef.current) {
        setMessage(commandErrorMessage(error, "기존 보관함 유사 이미지 검사를 이어가지 못했습니다."));
      }
    } finally {
      if (mountedRef.current) setScanRunning(false);
    }
  }

  const current = initialTotal > 0 ? initialTotal - totalCount + 1 : 0;
  const names = sideNames(review?.historical ?? false);
  const sides = review ? [assetClueSide(review.existing.asset, review.existing.accountRole, review.existing.format), assetClueSide(review.candidate.asset, review.candidate.accountRole, review.candidate.format)] as const : null;
  const recommended = review?.recommendedAssetId === review?.existing.asset.id ? "a" : review?.recommendedAssetId === review?.candidate.asset.id ? "b" : null;
  const promote = () => {
    if (!staged || staged.generation !== generationRef.current) return;
    reviewRef.current = staged.review;
    setReview(staged.review); setTotalCount(staged.count); onCountChange(staged.count); setStaged(null);
  };
  const hasScan = Boolean(gateway.startImageSimilarityScan && gateway.runImageSimilarityScanBatch);
  const position = review && initialTotal > 0 ? <span className="view-toolbar__count">{current} / {initialTotal}</span> : undefined;
  return <section className="similarity-review" aria-label="유사 이미지 검토" onKeyDown={(event) => event.stopPropagation()}>
    <ViewToolbar
      title={graphite ? REVIEW_TITLE : "유사 이미지 검토"}
      titleAccessory={graphite ? position : modeTabs}
      trailingAction={graphite ? modeTabs : undefined}
      chrome={{ status: graphite ? undefined : position }}
    />
    {message && <Toast onDismiss={() => setMessage(null)}>{message}</Toast>}
    {(review || hasScan) && (
      <div className="similarity-review__subbar">
        {review && <CompareTools className="similarity-review__compare-tools" state={compare} names={names} />}
        {hasScan && <HistoricalScanStatus
          scan={scan}
          running={scanRunning}
          compact={Boolean(review)}
          onRun={() => void runHistoricalScan()}
        />}
      </div>
    )}
    {listError ? (
      <EmptyState role="alert" title={listError}
        action={<Button disabled={loading} onClick={() => void load()}>다시 시도</Button>} />
    ) : loading && !review ? <Skeleton className="similarity-review__skeleton" label="유사 이미지를 불러오는 중" /> : !review ? (
      <EmptyState icon={Square2StackIcon} title="검토할 유사 이미지 없음">새 이미지 추가 시 여기에 표시</EmptyState>
    ) : <>
      <div className="similarity-review__pairs">
        {[review, ...(staged ? [staged.review] : [])].map(pair => <ReviewPair key={pair.id} review={pair} compare={compare} visible={pair.id === review.id} onReady={pair.id === staged?.review.id ? promote : undefined} />)}
      </div>
      <footer className="similarity-review__actions">
        {review.clues !== undefined && sides && <p className="similarity-review__reason" data-none={!review.reason || undefined}>{reasonSentence(review.reason ?? null, review.clues ?? EMPTY_CLUES, names, [...sides])}</p>}
        {review.historical && <p className="similarity-review__action-hint">미선택 이미지 → 휴지통 이동 · 결정 전 원본 유지</p>}
        <div className="similarity-review__buttons">{SIMILARITY_CHOICES.map(choice => {
          const primary = (choice.decision === "keep_existing" && recommended === "a") || (choice.decision === "replace_existing" && recommended === "b");
          const effect = review.historical ? null : INCOMING_EFFECTS[choice.decision];
          const id = `${effectId}-${choice.decision}`;
          return <div key={choice.decision} className="similarity-review__choice">
            {effect && <span id={id} className="similarity-review__effect">
              {primary && <span className="sr-only">권장. </span>}
              {choice.decision === "keep_existing" ? <Badge variant="danger">{effect}</Badge> : effect}
            </span>}
            <Button variant={primary ? "primary" : "secondary"} aria-description={primary ? "권장" : undefined}
              aria-describedby={effect ? id : undefined} disabled={pending || loading || !!staged}
              onClick={() => void decide(choice.decision)}>{choiceLabel(choice.decision, review.historical)}</Button>
          </div>;
        })}</div>
      </footer>
    </>}
  </section>;
}

function HistoricalScanStatus({ scan, running, compact = false, onRun }: {
  scan: ImageSimilarityScan | null | undefined;
  running: boolean;
  compact?: boolean;
  onRun(): void;
}) {
  const detail = scan === undefined
    ? ""
    : scan === null
      ? "저장된 이미지끼리 비교해 유사 항목 검색"
      : scan.completed
        ? `검사 완료 · 검토 ${scan.reviewsCreated.toLocaleString()}건 발견`
        : `${running ? "검사 중" : "일시 중지"} · ${scan.comparedPairs.toLocaleString()} / ${scan.totalPairs.toLocaleString()}쌍`;
  const action = scan && !scan.completed ? "검사 이어가기" : scan?.completed ? "다시 검사" : "기존 보관함 검사";
  return <section className={`similarity-review__scan${compact ? " similarity-review__scan--compact" : ""}`} aria-label="기존 보관함 유사 이미지 검사">
    <div>
      <strong><BusyLabel busy={scan === undefined} idle={detail}>검사 상태 확인 중</BusyLabel></strong>
      {scan && !compact && <span>{scan.totalAssets.toLocaleString()}개 대상 · 해시 미준비 {scan.skippedAssets.toLocaleString()}개</span>}
      {scan && scan.totalPairs > 0 && (!compact || running || !scan.completed) && (
        <div className="similarity-review__progress" role="progressbar" aria-label="기존 보관함 검사 진행률" aria-valuemin={0} aria-valuemax={scan.totalPairs} aria-valuenow={scan.comparedPairs}>
          <span className="similarity-review__progress-fill" style={{ width: `${Math.min(100, Math.round((scan.comparedPairs / scan.totalPairs) * 100))}%` }} />
        </div>
      )}
    </div>
    <Button size={compact ? "sm" : undefined} variant="secondary" disabled={running || scan === undefined} onClick={onRun}><BusyLabel busy={!!(running)} idle={action}>검사 중</BusyLabel></Button>
  </section>;
}

const ignore = () => {};

function ReviewPair({review, compare, visible, onReady}: {review: SimilarityReviewSummary; compare: CompareSurfaceState; visible: boolean; onReady?: () => void}) {
  const loaded = useRef(new Set<string>());
  const names = sideNames(review.historical);
  useEffect(() => { if (loaded.current.size === 2) onReady?.(); }, [onReady]);
  const ready = (id: string) => { loaded.current.add(id); if (loaded.current.size === 2) onReady?.(); };
  // A staged (preloading) pair waits in the same mode at the fit, unzoomed and showing A.
  const state: CompareSurfaceState = visible ? compare : {mode: compare.mode, view: FIT, setView: ignore, showB: false, wipe: compare.wipe, setWipe: ignore};
  const image = (index: 0 | 1, reviewAsset: SimilarityReviewAsset): CompareImage => ({
    name: names[index], label: names[index], size: {width: reviewAsset.asset.width, height: reviewAsset.asset.height},
    render: ({className, style}) => <ReviewImage reviewAsset={reviewAsset} label={names[index]} className={className} style={style} onReady={() => ready(reviewAsset.asset.id)} />,
  });
  return <div className="similarity-review__comparison" data-mode={compare.mode} data-staged={!visible || undefined} aria-hidden={!visible || undefined}>
    <ImageCompare state={state} images={[image(0, review.existing), image(1, review.candidate)]}
      className={index => `similarity-review__preview similarity-review__preview--${index === 0 ? "a" : "b"}`} />
    <SimilarityClues names={names} sides={[assetClueSide(review.existing.asset, review.existing.accountRole, review.existing.format), assetClueSide(review.candidate.asset, review.candidate.accountRole, review.candidate.format)]} clues={review.clues} reason={review.reason} recommended={review.recommendedAssetId === review.existing.asset.id ? "a" : review.recommendedAssetId === review.candidate.asset.id ? "b" : null} />
  </div>;
}

/** The original at once (it is local); the privacy mask instead while privacy mode is on. */
function ReviewImage({ reviewAsset, label, className, style, onReady }: { reviewAsset: SimilarityReviewAsset; label: string; className: string; style: CSSProperties; onReady(): void }) {
  const { privacyMode } = usePrivacy();
  const masked = useAssetMask(reviewAsset.asset);
  useEffect(() => { if (privacyMode || masked) onReady(); }, [privacyMode, masked, onReady]);
  const { asset } = reviewAsset;
  return privacyMode ? <Skeleton className={`privacy-mask ${className}`} label="비공개 모드" /> : <AssetImage asset={asset} src={assetUrl(asset.id)} alt={label} className={className} style={style} draggable={false} onLoad={event => {
    const image = event.currentTarget;
    if (typeof image.decode === "function") void image.decode().catch(() => {}).then(onReady);
    else onReady();
  }} onError={onReady} />;
}
