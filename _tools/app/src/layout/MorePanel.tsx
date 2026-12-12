import { SectionLabel } from "../shared/ui/SectionLabel";
import { useState } from "react";
import { EllipsisHorizontalIcon } from "@heroicons/react/24/outline";
import { AnchoredPanel } from "../shared/ui/AnchoredPanel";
import { CountBadge } from "../shared/ui/Badge";
import { imageReviewCount, REVIEW_TITLE } from "../similarity/reviewLabels";
import { useGraphite } from "./AppShell";
import { NAVIGATION_GROUP_LABELS, type NavigationEntry } from "./navigationEntries";

/** The rail's 더보기 entry: non-empty review queues first, then every destination that left the rail. */
export function MorePanel({ entries, current = false, onOpenChange }: { entries: NavigationEntry[]; current?: boolean; onOpenChange?: (open: boolean) => void }) {
  const graphite = useGraphite();
  const [open, setOpenState] = useState(false);
  const setOpen = (next: boolean) => { setOpenState(next); onOpenChange?.(next); };
  const queues = entries.filter((entry) => entry.group === "queue");
  const destinations = entries.filter((entry) => entry.group === "go");
  // Only 유사 이미지 검토 feeds the rail mark: 미분류 is usually large and would keep it on permanently.
  const queueTotal = queues.find((entry) => entry.id === "review")?.count ?? 0;
  const activity = entries.find((entry) => entry.activity)?.activity;
  const label = queueTotal <= 0 ? "더보기" : graphite
    ? `더보기 · ${REVIEW_TITLE} · ${imageReviewCount(queueTotal)}`
    : `더보기 · 유사 이미지 검토 ${queueTotal.toLocaleString()}개`;
  return <AnchoredPanel
    open={open}
    onOpenChange={setOpen}
    title="더보기"
    anchor="rail"
    showHeader={false}
    trigger={<button type="button" className="workspace-rail__item workspace-deck__tool" aria-label={label} aria-description={activity} title={activity ?? label}
      aria-current={current ? "page" : undefined}>
      <span className="workspace-rail__icon">
        <EllipsisHorizontalIcon aria-hidden="true" />
        {queueTotal > 0 && <CountBadge variant="orange" className="workspace-rail__count" aria-hidden="true" value={queueTotal} max={99} />}
      </span>
      <span className="sr-only">더보기</span>
      {activity && <span className="workspace-rail__activity" aria-hidden="true" />}
    </button>}
  >
    <MoreEntryList entries={queues} heading={NAVIGATION_GROUP_LABELS.queue} onRun={() => setOpen(false)} />
    <MoreEntryList entries={destinations} heading={NAVIGATION_GROUP_LABELS.go} onRun={() => setOpen(false)} />
  </AnchoredPanel>;
}

/** A list of navigation entries as index links; also used as the index fallback on 관리-type screens. */
export function MoreEntryList({ entries, heading, onRun }: { entries: NavigationEntry[]; heading: string; onRun?: () => void }) {
  const graphite = useGraphite();
  if (!entries.length) return null;
  return <nav className="more-panel__navigation" aria-label={heading}>
    <SectionLabel className="workspace-section-label" title={heading} />
    {entries.map((entry) => {
      const review = graphite && entry.id === "review";
      const label = review ? REVIEW_TITLE : entry.label;
      const count = review && entry.count !== undefined ? imageReviewCount(entry.count) : entry.count?.toLocaleString();
      return <button key={entry.id} type="button" className="workspace-index-link"
        aria-label={count === undefined ? undefined : `${label} ${count}${review ? "" : "개"}`}
        aria-current={entry.selected ? "page" : undefined} aria-description={entry.activity}
        onClick={() => { onRun?.(); entry.run(); }}>
        <span className="ui-menu__item-icon" aria-hidden="true">{entry.icon}</span>
        <span className="more-panel__label">{label}</span>
        {count !== undefined && <span className="more-panel__count">{count}</span>}
        {entry.activity && <span className="more-panel__activity" aria-hidden="true" />}
      </button>;
    })}
  </nav>;
}
