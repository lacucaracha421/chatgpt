import { BusyLabel } from "../shared/ui/BusyLabel";
import { useAssetMask } from "../privacy/PrivacyContext";
import { AssetImage } from "../privacy/AssetImage";
import { workloadPollDelay, getWorkloadProfile } from "../app/workloadProfile";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type SyntheticEvent } from "react";
import { ArrowDownIcon, ArrowLeftIcon, ArrowRightIcon, ArrowUpIcon, XMarkIcon } from "@heroicons/react/24/outline";
import { Button } from "../shared/ui/Button";
import { Dialog } from "../shared/ui/Dialog";
import { CharacterTransition, useReviewIdentity } from "../shared/CharacterTransition";
import { assetPreviewUrl, assetUrl, thumbnailUrl } from "../assets/mediaUrl";
import { commandErrorMessage } from "../library/errorMessage";
import type { ClassificationEntry } from "../library/types";
import type { CharacterTarget } from "./api";
import { confirmReviewItems, confirmSources, getConfirmOverviewRead, readConfirmItems, type ConfirmRead, type ConfirmScope, type ConfirmSources } from "./confirmClient";
import { CONFIRM_KINDS, confirmGroups, confirmKindLabel, groupByCharacter, tallyConfirm, type ConfirmItem, type ConfirmKind } from "./confirmModel";
import { decisionRequest, saveJudgments, type Decision, type Judgment } from "./confirmSave";
import { classificationIsInSeries, taggerDecisionApi, type TaggerDecisionApi } from "./taggerReviewClient";
import "./ConfirmList.css";

const PRELOAD_AHEAD = 3;
const PREFETCH_MAX_AGE = 5000;
const scopeKey = (scope: ConfirmScope) => JSON.stringify([scope.series?.id, scope.target?.id, !!scope.deferred]);
type Prefetched = { promise: Promise<ConfirmRead | null>; read?: ConfirmRead; at: number; inbound: number | null };
/** Review copies come in a few sizes so every preloaded image of a stage size shares one cache entry. */
const PREVIEW_EDGES = [1280, 1600, 2048] as const;
const DEFAULT_PREVIEW_EDGE = 1600;

/** The smallest size that fills the stage on this screen; larger screens stop at the biggest (speed over sharpness). */
export function previewEdge(stageLongEdge: number, pixelRatio: number): number {
  const needed = stageLongEdge * (pixelRatio > 0 ? pixelRatio : 1);
  return PREVIEW_EDGES.find(edge => edge >= needed) ?? PREVIEW_EDGES[PREVIEW_EDGES.length - 1]!;
}

type Props = {
  scope?: ConfirmScope;
  targets: readonly CharacterTarget[];
  /** Folder tree, to tell whether a tag-listed image already sits in its character's series. */
  classifications: readonly ClassificationEntry[];
  privacyMode?: boolean;
  onClose: (saved: ReadonlySet<string>) => void;
  /** Called after a judgment is stored so galleries can refresh. */
  onChanged?: () => void;
  sources?: ConfirmSources;
  decisions?: TaggerDecisionApi;
};

type Folder = { key: string; state: "inside" | "outside" };
/**
 * One-at-a-time judgments advance at once and are stored in the background: a flush starts when this many wait, or after
 * this long without a new judgment, and always before the screen closes or moves on. If the app is killed mid-review, at
 * most the judgments of the last flush window (under FLUSH_AT queued plus one batch in flight, about a second of work)
 * are lost; nothing else is kept on disk.
 */
const FLUSH_AT = 5;
const FLUSH_IDLE_MS = 1000;
const decisionText = (decision: Decision) => ({
  accepted: "맞음", rejected: "아님", classification_excluded: "분류 제외", accepted_wrong_region: "맞음 · 위치 틀림",
})[decision];

export function ConfirmList({ scope, targets, classifications, privacyMode = false, onClose, onChanged, sources = confirmSources, decisions = taggerDecisionApi }: Props) {
  const [activeScope, setActiveScope] = useState(scope);
  const [switchTo, setSwitchTo] = useState<ConfirmScope | null>(null);
  const verification = !!scope?.verification;
  const deferred = !!scope?.deferred;
  const [overview] = useState(() => verification ? undefined : getConfirmOverviewRead(sources));
  const [items, setItems] = useState<ConfirmItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loaded, setLoaded] = useState(false);
  const [failed, setFailed] = useState<ConfirmKind[]>([]);
  const [busy, setBusy] = useState(false);
  const [decisionError, setDecisionError] = useState<string | null>(null);
  const [last, setLast] = useState<Judgment | null>(null);
  const [zoomKey, setZoomKey] = useState<string | null>(null);
  const [reload, setReload] = useState(0);
  const [folder, setFolder] = useState<Folder | null>(null);
  /** The image whose full original was asked for (click or F); the review copy is shown until then. */
  const [originalKey, setOriginalKey] = useState<string | null>(null);
  const [edge, setEdge] = useState(DEFAULT_PREVIEW_EDGE);
  const stageRef = useRef<HTMLDivElement>(null);
  const judged = useRef(new Map<string, Judgment>());
  const pending = useRef(false);
  /** Judgments made but not yet sent, those being sent, and the background sends in order. */
  const queue = useRef<Judgment[]>([]);
  const inflight = useRef(new Set<Judgment>());
  const chain = useRef<Promise<void>>(Promise.resolve());
  const flushTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const failures = useRef(0);
  /** Keys of judgments that came back after a failed save; the error line stays until they are all stored. */
  const retryKeys = useRef(new Set<string>());
  const waitingForSave = useRef(false);
  const decisionsRef = useRef(decisions);
  decisionsRef.current = decisions;
  const onChangedRef = useRef(onChanged);
  onChangedRef.current = onChanged;
  const targetsRef = useRef(targets);
  targetsRef.current = targets;
  const classificationsRef = useRef(classifications);
  classificationsRef.current = classifications;
  const seriesId = activeScope?.series?.id;
  const targetId = activeScope?.target?.id;
  const requestedScope = switchTo ?? activeScope;
  const prefetches = useMemo(() => new Map<string, Prefetched>(), [sources]);
  const [, setPrefetchVersion] = useState(0);
  const inboundCounter = useRef<number | null>(null);
  const activatedCache = useRef<Prefetched | null>(null);

  function activateScope(nextScope: ConfirmScope, read: ConfirmRead) {
    if (nextScope.target) {
      requireFreshKey.current = true;
      acknowledge(nextScope.target);
    }
    setItems(confirmReviewItems(read, deferred).filter(item => !judged.current.has(item.key)));
    setActiveScope(nextScope);
    setSwitchTo(null);
    setZoomKey(null);
    setFailed(read.failed);
    setLoaded(true);
  }

  const readScope = useMemo<ConfirmScope>(() => ({
    ...(verification ? { verification: true } : {}),
    ...(requestedScope?.series ? { series: requestedScope.series } : {}),
    ...(requestedScope?.target ? { target: requestedScope.target } : {}),
  }), [verification, requestedScope?.series?.id, requestedScope?.target?.id, requestedScope?.series?.name, requestedScope?.target?.name]);

  // Old content stays until the new read lands; the open image keeps its place across a reload.
  useEffect(() => {
    let live = true;
    const cached = activatedCache.current;
    activatedCache.current = null;
    if (cached && Date.now() - cached.at <= PREFETCH_MAX_AGE && cached.inbound === inboundCounter.current) {
      setLoading(false);
      return;
    }
    setLoading(true);
    const prefetched = switchTo ? prefetches.get(scopeKey(readScope)) : undefined;
    const reading = prefetched && !prefetched.read ? prefetched.promise : readConfirmItems(sources, readScope, targetsRef.current, () => live, reload || cached ? "fresh" : "open");
    void reading.then(read => {
      if (!live || !read) return;
      if (cached && read.failed.length > 0) return;
      if (switchTo && read.failed.length > 0) {
        setDecisionError("다음 확인 목록을 읽지 못했습니다. 다시 시도해 주세요.");
        prefetches.delete(scopeKey(readScope));
        setSwitchTo(null);
        return;
      }
      setItems(confirmReviewItems(read, deferred).filter(item => !judged.current.has(item.key)));
      if (switchTo) {
        activateScope(switchTo, read);
      }
      setFailed(read.failed);
      setLoaded(true);
    }).finally(() => { if (live) setLoading(false); });
    return () => { live = false; };
  }, [sources, readScope, reload]);

  const groups = useMemo(() => groupByCharacter(items), [items]);
  const ordered = useMemo(() => groups.flatMap(group => group.items), [groups]);
  const selectedIndex = zoomKey ? ordered.findIndex(item => item.key === zoomKey) : -1;
  const currentIndex = Math.max(0, selectedIndex);
  const current = ordered[currentIndex];
  const { previous, acknowledge } = useReviewIdentity(current?.targetId, current?.targetName);
  const currentGroup = groups.find(group => group.targetId === current?.targetId);
  const seriesName = current && classifications.find(entry => entry.id === current.seriesId)?.name;
  const section = useRef<HTMLElement>(null);
  const wasPaused = useRef(false);
  const requireFreshKey = useRef(false);
  useLayoutEffect(() => {
    if (previous) {
      requireFreshKey.current = true;
      section.current?.querySelector<HTMLButtonElement>("[data-review-start]")?.focus({ preventScroll: true });
    } else if (wasPaused.current) section.current?.focus({ preventScroll: true });
    wasPaused.current = !!previous;
  }, [previous, current?.targetId]);
  function startCharacter() {
    if (!current || busy || !previous) return;
    acknowledge({ id: current.targetId, name: current.targetName });
  }
  // Persist the fallback selection so a later refresh keeps the image now on screen.
  useEffect(() => { if (current) setZoomKey(current.key); }, [current?.key]);
  const zooming = current !== undefined;
  const next = zooming && ordered.length > 1 ? ordered[(currentIndex + 1) % ordered.length] : undefined;
  // Keep the actual decoded elements, as the main viewer does: native media protocols
  // do not reliably reuse a detached Image's bitmap when a fresh element mounts.
  const prepared = zooming ? Array.from({ length: Math.min(PRELOAD_AHEAD + 1, ordered.length) },
    (_, offset) => ordered[(currentIndex + offset) % ordered.length]!) : [];
  // The review copy follows the stage size, in a few buckets so a resize rarely refetches.
  useLayoutEffect(() => {
    const stage = stageRef.current;
    if (!stage) return;
    const measure = () => {
      if (stage.clientWidth > 0 && stage.clientHeight > 0) setEdge(previewEdge(Math.max(stage.clientWidth, stage.clientHeight), window.devicePixelRatio));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(stage);
    return () => observer.disconnect();
  }, [zooming, previous]);
  // Mobile judgments applied in the background move the list; read again when the counter moves.
  useEffect(() => {
    const inboundStatus = sources.shadow.inboundStatus;
    if (!inboundStatus) return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout>;
    let inbound: number | null = null;
    async function poll() {
      try {
        if (getWorkloadProfile().hidden) return;
        const { applied } = await inboundStatus!();
        if (!disposed) inboundCounter.current = applied;
        if (!disposed && inbound !== null && applied !== inbound) setReload(value => value + 1);
        inbound = applied;
      } catch { /* The list itself reports read failures. */ }
      finally { if (!disposed) timer = setTimeout(() => void poll(), workloadPollDelay(1000)); }
    }
    void poll();
    return () => { disposed = true; clearTimeout(timer); };
  }, [sources]);
  // Returning to the window may follow judgments made elsewhere (another window, mobile).
  useEffect(() => {
    const onFocus = () => setReload(value => value + 1);
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  // Where the image sits now: a tag-listed image outside its series is moved in when judged 맞음.
  useEffect(() => {
    if (!current?.fromTags) { setFolder(null); return; }
    let live = true;
    const { key, assetId, fromTags } = current;
    void decisions.classifications(assetId).then(ids => {
      if (live) setFolder({ key, state: classificationIsInSeries(ids, fromTags.seriesId, classificationsRef.current) ? "inside" : "outside" });
    }, () => { if (live) setFolder(null); });
    return () => { live = false; };
  }, [current?.key, decisions]);

  /** The queued judgments go out now, in order behind any send already running. Never throws; failures come back into the list. */
  function flushNow(): Promise<void> {
    clearTimeout(flushTimer.current);
    if (queue.current.length === 0) return chain.current;
    const batch = queue.current.splice(0);
    for (const judgment of batch) inflight.current.add(judgment);
    chain.current = chain.current.then(async () => {
      const { saved, failed } = await saveJudgments(decisionsRef.current, batch, classificationsRef.current);
      for (const judgment of batch) inflight.current.delete(judgment);
      if (saved.length > 0) {
        const hadRetries = retryKeys.current.size > 0;
        for (const judgment of saved) retryKeys.current.delete(judgment.item.key);
        if (hadRetries && retryKeys.current.size === 0) setDecisionError(null);
        // A move cannot be taken back, so its 되돌리기 goes away once the move is stored.
        setLast(previous => previous?.moved ? null : previous);
        onChangedRef.current?.();
      }
      if (failed.length > 0) {
        failures.current += failed.length;
        const back = new Set(failed.map(row => row.judgment.item.key));
        for (const key of back) { judged.current.delete(key); retryKeys.current.add(key); }
        setItems(previous => [...failed.map(row => row.judgment.item), ...previous.filter(row => !back.has(row.key))]);
        setLast(previous => previous && back.has(previous.item.key) ? null : previous);
        setDecisionError(`${failed[0]!.message} ${failed.length.toLocaleString()}장은 저장하지 못해 목록에 남겼습니다.`);
      }
    });
    return chain.current;
  }
  const scheduleFlush = () => {
    clearTimeout(flushTimer.current);
    flushTimer.current = setTimeout(() => void flushNow(), FLUSH_IDLE_MS);
  };
  /** Runs `action` once every judgment is stored; if a save failed it is not run, and the failed images are back in the list. */
  function afterSaved(action: () => void) {
    if (pending.current || waitingForSave.current) return;
    if (queue.current.length === 0 && inflight.current.size === 0) { action(); return; }
    waitingForSave.current = true;
    setBusy(true);
    const failuresBefore = failures.current;
    void flushNow().then(() => { if (failures.current === failuresBefore) action(); }).finally(() => { waitingForSave.current = false; setBusy(false); });
  }
  const close = () => afterSaved(() => onClose(new Set(judged.current.keys())));
  // Leaving without onClose (the parent unmounts the screen) still sends what is queued.
  useEffect(() => () => { void flushNow(); }, []);

  /** Advances at once; the judgment is stored in the background (see FLUSH_AT). */
  function judge(decision: Decision) {
    if (!current || previous || pending.current || waitingForSave.current || judged.current.has(current.key)) return;
    if (decision === "accepted_wrong_region" && !current.crop) return;
    const item = current;
    const judgment: Judgment = { item, decision, moved: false };
    judged.current.set(item.key, judgment);
    queue.current.push(judgment);
    setItems(previous => previous.filter(row => row.key !== item.key));
    setZoomKey(next?.key ?? null);
    setLast(judgment);
    // Nothing left to look at: store now so the finished block does not wait on the idle timer.
    if (!next || queue.current.length >= FLUSH_AT) void flushNow(); else scheduleFlush();
  }
  /** Puts a judged image back in the list and opens it alone. */
  function restore(judgment: Judgment) {
    acknowledge({ id: judgment.item.targetId, name: judgment.item.targetName });
    judged.current.delete(judgment.item.key);
    const restoreScope = Boolean((targetId && judgment.item.targetId !== targetId) || (seriesId && judgment.item.seriesId !== seriesId));
    setItems(previous => [judgment.item, ...previous.filter(row => row.key !== judgment.item.key && (!restoreScope || row.targetId === judgment.item.targetId))]);
    setZoomKey(judgment.item.key);
    if (restoreScope) {
      const restoredSeries = judgment.item.seriesId && classificationsRef.current.find(entry => entry.id === judgment.item.seriesId);
      setActiveScope({ ...(restoredSeries ? { series: { id: restoredSeries.id, name: restoredSeries.name } } : {}),
        target: { id: judgment.item.targetId, name: judgment.item.targetName } });
    }
    setLast(null);
  }
  /** A judgment still waiting in the queue is simply taken out of it; a stored one is cleared on the server. */
  async function undo() {
    if (!last || pending.current || waitingForSave.current) return;
    const judgment = last;
    const queuedAt = queue.current.indexOf(judgment);
    if (queuedAt >= 0) {
      queue.current.splice(queuedAt, 1);
      setDecisionError(null);
      restore(judgment);
      return;
    }
    pending.current = true;
    setBusy(true); setDecisionError(null);
    try {
      if (inflight.current.has(judgment)) {
        await chain.current;
        // It failed (and is back in the list) or was a move: there is nothing to take back.
        if (judged.current.get(judgment.item.key) !== judgment || judgment.moved) { setLast(null); return; }
      }
      await decisions.decide(decisionRequest(judgment.item, "cleared"));
      restore(judgment);
      onChanged?.();
    } catch (e) {
      setDecisionError(commandErrorMessage(e, "판단을 되돌리지 못했습니다."));
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  /** One at a time: on to the next image without deciding this one. */
  function skip() {
    if (!current || previous || busy || !next) return;
    setDecisionError(null);
    setZoomKey(next.key);
  }
  const retry = () => setReload(value => value + 1);

  // Another character already judged on this same image in this window.
  const session = [...judged.current.values()];
  const sameImage = current ? session.filter(j => j.item.assetId === current.assetId && j.item.targetId !== current.targetId) : [];
  const scopeName = [activeScope?.series?.name, activeScope?.target?.name].filter(Boolean).join(" › ");
  const scopedJudgments = verification ? session : session.filter(({ item }) => targetId ? item.targetId === targetId : seriesId ? item.seriesId === seriesId : false);
  const done = loaded && items.length === 0 && failed.length === 0 && scopedJudgments.length > 0;
  const excluded = scopedJudgments.filter(judgment => judgment.decision === "classification_excluded").length;
  const rejected = scopedJudgments.filter(judgment => judgment.decision === "rejected").length;
  const accepted = scopedJudgments.length - rejected - excluded;
  const tally = `맞음 ${accepted.toLocaleString()} · 아님 ${rejected.toLocaleString()}${excluded ? ` · 분류 제외 ${excluded.toLocaleString()}` : ""}`;
  const overviewGroups = useMemo(() => overview ? confirmGroups(tallyConfirm(overview.items), targets,
    id => classifications.find(entry => entry.id === id)?.name, tallyConfirm(overview.folded)) : [], [overview, targets, classifications]);
  // Only the end of a scoped queue offers a continuation. Avoid walking
  // the full library on every key press or image load.
  const pendingCounts = new Map<string, number>();
  if (overview && (targetId || seriesId) && items.length <= PRELOAD_AHEAD) {
    for (const item of confirmReviewItems(overview, deferred)) {
      if (!judged.current.has(item.key)) pendingCounts.set(item.targetId, (pendingCounts.get(item.targetId) ?? 0) + 1);
    }
  }
  const prioritySeries = seriesId ?? targets.find(target => target.id === targetId)?.seriesClassificationId;
  const prioritizedGroups = [...overviewGroups.filter(group => group.seriesId === prioritySeries), ...overviewGroups.filter(group => group.seriesId !== prioritySeries)];
  const nextCharacter = pendingCounts.size === 0 ? undefined : prioritizedGroups.flatMap(group =>
    (deferred ? group.folded : group.characters).map(character => ({ group, character })))
    .map(row => ({ ...row, count: pendingCounts.get(row.character.targetId) ?? 0 }))
    .find(row => row.character.targetId !== targetId && row.count > 0);
  const nextScope = useMemo<ConfirmScope | null>(() => nextCharacter ? {
    ...(deferred ? { deferred: true } : {}),
    ...(nextCharacter.group.seriesId ? { series: { id: nextCharacter.group.seriesId, name: nextCharacter.group.seriesName } } : {}),
    target: { id: nextCharacter.character.targetId, name: nextCharacter.character.name },
  } : null, [deferred, nextCharacter?.group.seriesId, nextCharacter?.group.seriesName, nextCharacter?.character.targetId, nextCharacter?.character.name]);
  useEffect(() => {
    if (!loaded || items.length > PRELOAD_AHEAD || !nextScope) return;
    const key = scopeKey(nextScope);
    if (prefetches.has(key)) return;
    let live = true;
    const entry: Prefetched = { promise: readConfirmItems(sources, nextScope, targetsRef.current, undefined, "open"), at: 0, inbound: inboundCounter.current };
    prefetches.set(key, entry);
    void entry.promise.then(read => {
      if (!read) return;
      entry.read = read;
      entry.at = Date.now();
      if (live) setPrefetchVersion(value => value + 1);
    });
    return () => { live = false; };
  }, [loaded, items.length <= PRELOAD_AHEAD, nextScope, sources, prefetches]);
  // Keep these very same elements mounted through the done block and into the next stage.
  const nextRead = nextScope && prefetches.get(scopeKey(nextScope))?.read;
  const nextPrepared = nextRead && nextRead.failed.length === 0
    ? groupByCharacter(confirmReviewItems(nextRead, deferred).filter(item => !judged.current.has(item.key))).flatMap(group => group.items).slice(0, PRELOAD_AHEAD) : [];
  const stageItems = [...prepared, ...nextPrepared.filter(item => !prepared.some(row => row.key === item.key))];
  function continueReview() {
    if (busy || loading || switchTo) return;
    if (!nextCharacter) { close(); return; }
    setDecisionError(null);
    if (!nextScope) return;
    // Everything judged here is stored before the next character opens (at once when nothing waits).
    afterSaved(() => {
      const cached = prefetches.get(scopeKey(nextScope));
      if (cached?.read && cached.read.failed.length === 0) {
        activatedCache.current = cached;
        activateScope(nextScope, cached.read);
      } else setSwitchTo(nextScope);
    });
  }
  const allFailed = verification ? failed.length > 0 : failed.length === CONFIRM_KINDS.length;
  const heading = verification ? "우선 확인" : deferred ? "보류 후보" : "확인";
  const references = current && current.referenceAssetIds.length > 0 && <ul className="confirm-list__references" aria-label={`${current.targetName} 레퍼런스`}>
    {current.referenceAssetIds.slice(0, 4).map(id => <li key={id}><AssetImage src={thumbnailUrl(id)} alt="" className={privacyMode ? "character-private" : undefined} loading="lazy" /></li>)}
  </ul>;
  const undoButton = last && <Button className="confirm-list__undo" size="sm" variant="ghost" disabled={busy || !!switchTo} onClick={() => void undo()}>되돌리기: {last.item.targetName} {decisionText(last.decision)} <kbd>Z</kbd></Button>;
  return <Dialog open variant="fullscreen" title={heading} onClose={close}
    onKeyDown={event => {
      if (switchTo || event.nativeEvent.isComposing) return;
      if (event.altKey || event.ctrlKey || event.metaKey) return;
      const key = event.key.toLowerCase();
      if (requireFreshKey.current && event.repeat) { event.preventDefault(); return; }
      if (!previous && !event.repeat) requireFreshKey.current = false;
      if (key === "z" && last) { event.preventDefault(); if (!event.repeat) void undo(); return; }
      if (previous) {
        if (key === "enter" && event.target instanceof HTMLElement && !event.target.closest("button:not([data-review-start])")) {
          event.preventDefault();
          if (!event.repeat) startCharacter();
        }
        return;
      }
      if (done && key === "enter") {
        // Let the focused secondary/undo button retain its native Enter action.
        if (event.target instanceof HTMLElement && event.target.closest(".confirm-list__empty-block button:not([data-confirm-continue])")) return;
        event.preventDefault();
        if (!event.repeat) continueReview();
        return;
      }
      if (!zooming) return;
      if (key === "arrowright" || key === "d") { event.preventDefault(); void judge("accepted"); }
      else if (key === "arrowleft" || key === "a") { event.preventDefault(); void judge("rejected"); }
      else if (key === "x") { event.preventDefault(); if (!event.repeat) judge("classification_excluded"); }
      else if (key === "arrowup" || key === "w") { event.preventDefault(); void judge("accepted_wrong_region"); }
      else if (key === "arrowdown" || key === "s") { event.preventDefault(); skip(); }
      else if (key === "f" && current) { event.preventDefault(); setOriginalKey(current.key); }
    }}>
    <section className="confirm-list" aria-label={heading} ref={section} tabIndex={-1}>
      <header className="confirm-list__header">
        <h2>{heading}</h2>
        {scopeName && <small className="confirm-list__scope">{scopeName}</small>}
        <span className="confirm-list__remaining" aria-live="polite">남은 항목 <b className="numeric">{ordered.length.toLocaleString()}</b></span>
        <Button size="icon" variant="ghost" aria-label="확인 닫기" onClick={close}><XMarkIcon aria-hidden="true" /></Button>
      </header>
      <BusyLabel busy={loading && !loaded}><p className="character-message confirm-list__notice" role="status">불러오는 중…</p></BusyLabel>
      {loaded && failed.length > 0 && !allFailed && <p className="character-message confirm-list__notice" role="status">
        {failed.map(item => confirmKindLabel[item]).join(" · ")} 목록을 읽지 못했습니다. <Button size="sm" onClick={retry}>다시 시도</Button>
      </p>}
      <div className="confirm-list__body" style={{ display: current && !previous && !allFailed ? undefined : "none" }}>
        <div className="confirm-list__stage" ref={stageRef}>
          {stageItems.map(item => <ConfirmImage key={item.key} item={item} privacyMode={privacyMode} active={item.key === current?.key} edge={edge}
            showOriginal={originalKey === item.key} onShowOriginal={() => setOriginalKey(item.key)} />)}
        </div>
        {current && !previous && <aside className="confirm-list__panel" aria-label="확인 정보">
          <div className="confirm-list__identity">
            {!scopeName && seriesName && <div className="confirm-list__meta">{seriesName}</div>}
            <h3 className="confirm-list__character">{current.targetName}?</h3>
            {groups.length > 1 && <span className="numeric">{currentGroup?.items.length.toLocaleString()}장 남음</span>}
          </div>
          {references}
          {folder?.key === current.key && folder.state === "outside" && <p className="confirm-list__note" role="note">폴더 밖 · 맞음을 누르면 {current.targetName}의 시리즈로 옮깁니다.</p>}
          {sameImage.length > 0 && <p className="confirm-list__note" role="note">이 이미지에서 {sameImage.map(j => `${j.item.targetName} ${decisionText(j.decision)}`).join(", ")}</p>}
          {decisionError && <p className="character-message" role="alert">{decisionError}</p>}
          <div className="confirm-list__actions" role="group" aria-label="방향키 판정">
            {current.crop && <Button className="confirm-list__up" disabled={busy} aria-label="맞음 · 위치 틀림" aria-keyshortcuts="ArrowUp W"
              onClick={() => judge("accepted_wrong_region")}>
              <ArrowUpIcon aria-hidden="true" />위치만 틀림<kbd aria-hidden="true">W</kbd>
            </Button>}
            <Button className="confirm-list__left" disabled={busy} aria-keyshortcuts="ArrowLeft A" onClick={() => judge("rejected")}>
              <ArrowLeftIcon aria-hidden="true" />아님<kbd aria-hidden="true">A</kbd>
            </Button>
            <Button className="confirm-list__down" disabled={busy || !next} aria-keyshortcuts="ArrowDown S" onClick={skip}>
              <ArrowDownIcon aria-hidden="true" />건너뛰기<kbd aria-hidden="true">S</kbd>
            </Button>
            <Button className="confirm-list__right" variant="primary" disabled={busy} aria-keyshortcuts="ArrowRight D" onClick={() => judge("accepted")}>
              <ArrowRightIcon aria-hidden="true" />맞음<kbd aria-hidden="true">D</kbd>
            </Button>
          </div>
          <div className="confirm-list__secondary">
            <Button size="sm" variant="ghost" disabled={busy} aria-description="이 캐릭터에서만 제외하고 오답으로 학습하지 않아요." onClick={() => judge("classification_excluded")}>맞지만 분류 제외 <kbd>X</kbd></Button>
            {last && <Button size="sm" variant="ghost" disabled={busy} aria-label={`되돌리기: ${last.item.targetName} ${decisionText(last.decision)} Z`} onClick={() => void undo()}>되돌리기 <kbd>Z</kbd></Button>}
          </div>
        </aside>}
      </div>
      {allFailed && <p className="character-message confirm-list__notice" role="alert">확인 목록을 불러오지 못했습니다. <Button size="sm" onClick={retry}>다시 시도</Button></p>}
      {!allFailed && current && previous && <CharacterTransition previous={previous.name} name={current.targetName} series={seriesName}
        count={currentGroup?.items.length} keyboard onStart={startCharacter} disabled={busy} references={references}>
        {undoButton}
        {decisionError && <p className="character-message" role="alert">{decisionError}</p>}
      </CharacterTransition>}
      {!allFailed && !current && (loaded || !loading) && <div className="confirm-list__empty">
        <div className="confirm-list__empty-block" aria-busy={switchTo !== null || undefined}>
          <h3>{done ? verification ? "우선 확인 완료" : `${activeScope?.target?.name ?? activeScope?.series?.name} 확인 끝` : "확인할 항목이 없습니다"}</h3>
          {done ? <>
            <p className="confirm-list__meta numeric">{tally}</p>
            {!nextCharacter && <p className="confirm-list__empty-copy">{overview && overview.failed.length === 0 ? "모두 확인했습니다" : "이 범위의 확인을 마쳤습니다"}</p>}
            <div className="confirm-list__empty-actions">
              <Button data-confirm-continue variant="primary" disabled={busy || loading || switchTo !== null} onClick={continueReview}>
                {nextCharacter ? `다음: ${nextCharacter.character.name} · ${nextCharacter.count.toLocaleString()}장` : "닫기"} <kbd>Enter</kbd>
              </Button>
              {nextCharacter && <Button disabled={busy} onClick={close}>닫기 <kbd>Esc</kbd></Button>}
            </div>
          </> : <>
            <Button size="sm" disabled={loading} onClick={retry}>새로고침</Button>
          </>}
          {undoButton}
          {decisionError && <p className="character-message" role="alert">{decisionError}</p>}
        </div>
      </div>}
    </section>
  </Dialog>;
}

type Layer = "loading" | "ready" | "failed";

/**
 * Thumbnail first, then a screen-size review copy once it has loaded and decoded (a refused copy falls back to the
 * original); the full original only on request. A failed layer keeps what is below it. The person box rides on the image.
 */
function ConfirmImage({ item, privacyMode, active, edge, showOriginal, onShowOriginal }: {
  item: ConfirmItem; privacyMode: boolean; active: boolean; edge: number; showOriginal: boolean; onShowOriginal: () => void;
}) {
  const [copy, setCopy] = useState<Layer>("loading");
  const [fallback, setFallback] = useState(false);
  const [full, setFull] = useState<Layer>("loading");
  const masked = useAssetMask(item.assetId, privacyMode);
  const alt = `${item.originalName} — ${item.targetName} 후보`;
  const ratio = item.width > 0 && item.height > 0 ? item.width / item.height : 1;
  const box = item.crop?.box;
  const privateClass = privacyMode ? " character-private" : "";
  const decoded = (set: (state: Layer) => void) => (event: SyntheticEvent<HTMLImageElement>) => {
    const image = event.currentTarget;
    const done = typeof image.decode === "function" ? image.decode() : Promise.resolve();
    void done.then(() => { if (image.isConnected) set("ready"); }, () => { if (image.isConnected) set("failed"); });
  };
  const copyFailed = () => {
    if (fallback) setCopy("failed");
    else { setFallback(true); setCopy("loading"); }
  };
  const askOriginal = active && !showOriginal && !masked ? onShowOriginal : undefined;
  return <figure className={`confirm-list__figure${active ? "" : " confirm-list__figure--preload"}`} aria-hidden={!active || undefined}>
    <div className={`confirm-list__frame${askOriginal ? " confirm-list__frame--zoomable" : ""}`} style={{ aspectRatio: ratio, "--confirm-ratio": ratio } as CSSProperties} onClick={askOriginal}>
      <AssetImage className={`confirm-list__image${privateClass}`} src={thumbnailUrl(item.assetId)} alt={copy === "ready" && !masked ? "" : alt} draggable={false} />
      {!masked && copy !== "failed" && <img className={`confirm-list__image${copy === "ready" ? "" : " confirm-list__image--pending"}${privateClass}`}
        src={fallback ? assetUrl(item.assetId) : assetPreviewUrl(item.assetId, edge)} alt={copy === "ready" ? alt : ""} draggable={false}
        decoding="async" onLoad={decoded(setCopy)} onError={copyFailed} />}
      {!masked && showOriginal && full !== "failed" && <img className={`confirm-list__image${full === "ready" ? "" : " confirm-list__image--pending"}${privateClass}`}
        src={assetUrl(item.assetId)} alt="" draggable={false}
        decoding="async" onLoad={decoded(setFull)} onError={() => setFull("failed")} />}
      {box && !masked && <span className="confirm-list__crop" role="img" aria-label={`${item.targetName} 감지 영역`} style={{
        left: `${box[0] * 100}%`, top: `${box[1] * 100}%`, width: `${(box[2] - box[0]) * 100}%`, height: `${(box[3] - box[1]) * 100}%`,
      }} />}
    </div>
    {copy === "failed" && <figcaption className="confirm-list__image-note" role="status">원본 로드 실패 · 축소 이미지 표시</figcaption>}
    {copy !== "failed" && showOriginal && full === "failed" && <figcaption className="confirm-list__image-note" role="status">원본 로드 실패 · 저화질 표시</figcaption>}
  </figure>;
}
