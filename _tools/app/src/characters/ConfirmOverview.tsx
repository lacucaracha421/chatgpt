import { SectionLabel } from "../shared/ui/SectionLabel";
import { BusyLabel } from "../shared/ui/BusyLabel";
import { AssetImage } from "../privacy/AssetImage";
import { CharacterSuggestionsOverview } from "./suggestions/CharacterSuggestions";
import { ArrowLeftIcon, ChevronRightIcon, UserIcon } from "@heroicons/react/24/outline";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { thumbnailUrl } from "../assets/mediaUrl";
import { ViewToolbar } from "../layout/ViewToolbar";
import { commandErrorMessage } from "../library/errorMessage";
import { useBackHandler } from "../shared/navigation/BackNavigation";
import { Button } from "../shared/ui/Button";
import { SegmentedControl } from "../shared/ui/SegmentedControl";
import { ReviewCharacterTile } from "../shared/ReviewCharacterTile";
import type { CharacterTarget } from "./api";
import { confirmSources, readConfirmItems, type ConfirmRead, type ConfirmScope, type ConfirmSources } from "./confirmClient";
import { CONFIRM_KINDS, confirmGroups, confirmKindLabel, emptyConfirmCounts, tallyConfirm, type ConfirmCharacter, type ConfirmGroup, type ConfirmKind } from "./confirmModel";
import "../home/characterReview.css";
import "../shared/fold.css";

type Props = {
  targets: readonly CharacterTarget[];
  seriesName: (id: string) => string | undefined;
  /** Moves when a review closes; the counts are read again. */
  version: number;
  saved?: ReadonlySet<string>;
  /** Lightweight mode: the full read is skipped. */
  restricted: boolean;
  privacyMode: boolean;
  onBack: () => void;
  onOpen: (scope: ConfirmScope) => void;
  sources?: ConfirmSources;
};

const ALL = "\u0000all";
const seriesKey = (group: ConfirmGroup) => group.seriesId ?? "";
const deferredCount = (group: ConfirmGroup) => group.folded.reduce((sum, character) => sum + character.counts.total, 0);

/**
 * The overview opens reviews by series or character. Back returns to Home.
 */
export function ConfirmOverview({ targets, seriesName, version, saved, restricted, privacyMode, onBack, onOpen, sources = confirmSources }: Props) {
  useBackHandler(onBack, 50);
  const [snapshot, setSnapshot] = useState<ConfirmRead | null>(null);
  // Remove only committed pairs before the first frame back. Other characters
  // on the same image stay visible while the authoritative refresh runs.
  useLayoutEffect(() => {
    if (!saved?.size) return;
    setSnapshot(read => read && ({
      ...read,
      items: read.items.filter(item => !saved.has(item.key)),
      folded: read.folded.filter(item => !saved.has(item.key)),
    }));
  }, [saved]);
  const tallies = useMemo(() => snapshot && tallyConfirm(snapshot.items), [snapshot]);
  const foldedTallies = useMemo(() => snapshot ? tallyConfirm(snapshot.folded) : [], [snapshot]);
  const [expanded, setExpanded] = useState(false);
  const [reading, setReading] = useState(false);
  const [unread, setUnread] = useState<ConfirmKind[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [retry, setRetry] = useState(0);
  const [selected, setSelected] = useState(ALL);
  const [view, setView] = useState<"review" | "discover">("review");
  const [verificationCount, setVerificationCount] = useState<number | null>(null);
  const [suggestionCount, setSuggestionCount] = useState<number>();
  const targetsRef = useRef(targets);
  targetsRef.current = targets;

  useEffect(() => {
    if (restricted) return;
    let live = true;
    setReading(true); setError(null);
    void sources.shadow.page({ mode: "verification", offset: 0, limit: 1 }).then(page => {
      if (live) setVerificationCount(page.summary.recommended.pending);
    }).catch(() => { if (live) setVerificationCount(null); });
    readConfirmItems(sources, {}, targetsRef.current, () => live, "overview").then(read => {
      if (!live || !read) return;
      if (read.failed.length === CONFIRM_KINDS.length) { setError("확인 목록을 읽지 못했습니다."); return; }
      setSnapshot(read); setUnread(read.failed);
    }, (e: unknown) => {
      if (live) setError(commandErrorMessage(e, "확인 목록을 읽지 못했습니다."));
    }).finally(() => { if (live) setReading(false); });
    return () => { live = false; };
  }, [sources, restricted, version, retry]);

  const groups = useMemo(() => tallies ? confirmGroups(tallies, targets, seriesName, foldedTallies) : [], [tallies, foldedTallies, targets, seriesName]);
  // Only counted series belong in the main list; all folded characters share the bottom section.
  const counted = useMemo(() => groups.filter(group => group.counts.total > 0), [groups]);
  const foldedGroups = useMemo(() => groups.filter(group => group.folded.length > 0), [groups]);
  const totals = useMemo(() => groups.reduce((sum, group) => {
    for (const kind of CONFIRM_KINDS) sum[kind] += group.counts[kind];
    sum.total += group.counts.total;
    return sum;
  }, emptyConfirmCounts()), [groups]);
  const current = counted.find(group => seriesKey(group) === selected);
  // A series that emptied out after a review falls back to 전체.
  const shown = current ? [current] : counted;

  const index = <nav className="crv-index" aria-label="확인 시리즈">
    {counted.length > 0 && !restricted && view === "review" && <>
      <SectionLabel as="h2" className="workspace-section-label" title="시리즈" />
      <IndexRow label="전체" count={totals.total} current={!current} onClick={() => setSelected(ALL)} />
      {counted.map(group => <IndexRow key={seriesKey(group)} label={group.seriesName} count={group.counts.total} current={current === group}
        onClick={() => setSelected(seriesKey(group))} />)}
    </>}
  </nav>;

  let body;
  if (restricted) {
    body = <div className="crv-notice" role="status">
      <p><b>절약 모드</b>에서는 확인 목록 전체를 읽지 않아 시리즈 · 캐릭터별로 나누어 보여 주지 않습니다. 절약 모드를 끄면 바로 셉니다.</p>
      <Button size="sm" onClick={() => onOpen({})}>전체 확인</Button>
    </div>;
  } else if (error) {
    body = <div className="crv-notice" role="alert"><p>{error}</p><Button size="sm" onClick={() => setRetry(value => value + 1)}>다시 시도</Button></div>;
  } else if (!tallies) {
    body = null;
  } else {
    body = <>
      {unread.length > 0 && <div className="crv-notice" role="status"><p>{unread.map(kind => confirmKindLabel[kind]).join(" · ")} 목록은 읽지 못해 세지 않았습니다.</p><Button size="sm" onClick={() => setRetry(value => value + 1)}>다시 시도</Button></div>}
      {totals.total === 0 && !foldedGroups.length && <div className="crv-notice" role="status"><p>확인할 항목이 없습니다.</p></div>}
      <div className="crv-groups" aria-busy={reading || undefined}>
        {shown.map(group => <section key={seriesKey(group)} className="crv-group" aria-label={group.seriesName}>
          <header className="crv-group__head">
            <h3>{group.seriesName}</h3>
            <span className="crv-count numeric">{group.counts.total.toLocaleString()}<small>건</small></span>
            <span className="crv-space" />
            {!current && group.seriesId && group.counts.total > 0 && <Button size="sm" variant="ghost" className="crv-group__open" aria-label={`${group.seriesName} 전체 확인 ${group.counts.total}건`}
              onClick={() => onOpen({ series: { id: group.seriesId!, name: group.seriesName } })}>시리즈 전체 확인<ChevronRightIcon aria-hidden="true" /></Button>}
          </header>
          <div className="review-character-grid">
            {group.characters.map(character => <CharacterTile key={character.targetId} group={group} character={character} privacyMode={privacyMode} onOpen={onOpen} />)}
          </div>
        </section>)}
      </div>
      {foldedGroups.length > 0 && <FoldedCharacters groups={foldedGroups} privacyMode={privacyMode} open={expanded} onOpen={onOpen}
        onToggle={() => setExpanded(previous => !previous)} />}
    </>;
  }

  return <div className="crv-view">
    <ViewToolbar title="확인"
      leadingAction={<Button size="icon" variant="ghost" aria-label="홈으로 돌아가기" onClick={onBack}><ArrowLeftIcon aria-hidden="true" /></Button>}
      chrome={{ navigation: index }} />
    {!restricted && <div className="crv-tools">
      <SegmentedControl label="확인 작업" value={view} onChange={setView} options={[
        { value: "review", label: "분류 대기", count: tallies && !error ? totals.total : undefined },
        { value: "discover", label: "새 캐릭터 제안", count: suggestionCount },
      ]} />
      <Button size="sm" variant="quiet" onClick={() => onOpen({ verification: true })}>우선 확인{verificationCount !== null && ` ${verificationCount.toLocaleString()}건`}</Button>
      {view === "review" && !error && totals.total > 0 && <Button size="sm" variant="primary"
        onClick={() => onOpen(current?.seriesId ? { series: { id: current.seriesId, name: current.seriesName } } : {})}>
        {current?.seriesId ? "이 시리즈 확인" : "전체 확인"}
      </Button>}
    </div>}
    {!restricted && <div className="crv-scroll" hidden={view !== "discover"}>
      <div className="crv-page">
        <CharacterSuggestionsOverview active={view === "discover"} inTab version={version} privacyMode={privacyMode} onCount={setSuggestionCount} onDiscoverySaved={() => setRetry(value => value + 1)} onSaved={() => setRetry(value => value + 1)} />
      </div>
    </div>}
    <div className="crv-scroll" hidden={!restricted && view !== "review"}>
      <div className="crv-page">
        <BusyLabel busy={!restricted && !error && tallies === null && reading} delay={400}><p className="crv-reading" role="status">확인 목록 읽는 중</p></BusyLabel>
        {body}
      </div>
    </div>
  </div>;
}

function IndexRow({ label, count, current, onClick }: { label: string; count: number; current: boolean; onClick: () => void }) {
  return <button type="button" className="workspace-index-link crv-index__row" aria-current={current ? "page" : undefined} onClick={onClick}>
    <span className="crv-index__label">{label}</span><span className="crv-index__count numeric">{count.toLocaleString()}</span>
  </button>;
}

function CharacterTile({ group, character, privacyMode, onOpen }: { group: ConfirmGroup; character: ConfirmCharacter; privacyMode: boolean; onOpen: (scope: ConfirmScope) => void }) {
  return <ReviewCharacterTile series={group.seriesName} name={character.name} count={character.counts.total}
    onOpen={() => onOpen({ ...(group.seriesId ? { series: { id: group.seriesId, name: group.seriesName } } : {}), target: { id: character.targetId, name: character.name } })}>
    {character.thumbnailAssetId && !privacyMode ? <AssetImage src={thumbnailUrl(character.thumbnailAssetId)} alt="" loading="lazy" decoding="async" /> : <UserIcon />}
  </ReviewCharacterTile>;
}

/**
 * Learning suggestions stay grouped at the bottom, with the same review entry points.
 */
function FoldedCharacters({ groups, privacyMode, open, onToggle, onOpen }: { groups: ConfirmGroup[]; privacyMode: boolean; open: boolean; onToggle: () => void; onOpen: (scope: ConfirmScope) => void }) {
  return <section className="crv-folded" aria-label="보류 후보">
    <SectionLabel title="보류 후보" count={groups.reduce((sum, group) => sum + group.folded.length, 0)} unit="명"
      collapsible={{ open, onToggle, controls: "crv-folded-characters" }} />
    <div id="crv-folded-characters" className="ui-fold" data-open={open} inert={!open} aria-hidden={!open}>
      <div className="ui-fold__inner">
        {groups.map(group => <section key={seriesKey(group)} className="crv-folded__series" aria-label={group.seriesName}>
          <h3>{group.seriesName}</h3>
          {group.seriesId && <Button size="sm" variant="ghost" className="crv-group__open" aria-label={`${group.seriesName} 보류 후보 ${deferredCount(group)}건`}
            onClick={() => onOpen({ deferred: true, series: { id: group.seriesId!, name: group.seriesName } })}>보류 후보 확인<ChevronRightIcon aria-hidden="true" /></Button>}
          <div className="review-character-grid">
            {group.folded.map(character => <CharacterTile key={character.targetId} group={group} character={character} privacyMode={privacyMode} onOpen={scope => onOpen({ ...scope, deferred: true })} />)}
          </div>
        </section>)}
      </div>
    </div>
  </section>;
}
