import type { ReactNode } from "react";
import type { ReleaseInboxItem } from "../library/types";
import { displayCount, displayDayHeading, displayDDay } from "../shared/displayDate";
import { Badge } from "../shared/ui/Badge";
import { releaseLine } from "./releaseCaption";
import { releaseLedgerCounts, type ReleaseLedgerChip, type ReleaseLedgerRow } from "./releaseLedger";
import "./collectionReleases.css";

type RowActions = {
  renderCover: (id: string, name: string) => ReactNode;
  renderConfirm?: (id: string, name: string, items: ReleaseInboxItem[]) => ReactNode;
  onOpen: (id: string) => void;
};

function WorkTitle({ id, name, cover, unread, owned }: {
  id: string; name: string; cover: ReactNode; unread: number; owned?: number | null;
}) {
  return <button type="button" className="collection-releases__work" aria-label={name} data-collection-id={id}>
    <span className="collection-releases__cover">{cover}</span>
    <span className="collection-releases__description">
      <span className="collection-releases__title-line">
        <strong className="collection-releases__work-title">{name}</strong>
        {unread > 0 && <Badge variant="accent" aria-label={`새 알림 ${unread}개`}>NEW</Badge>}
      </span>
      {owned !== undefined && <span className="collection-releases__detail">
        {owned == null ? "소장 기록 없음" : owned === 0 ? "소장 없음" : `${displayCount(owned, "권")}까지 소장`}
      </span>}
    </span>
  </button>;
}

// Adjacent volumes can share a range only if their unread state is also the same.
function releasedRanges(chips: ReleaseLedgerChip[]) {
  const ranges: { start: number; end: number; kind: ReleaseLedgerChip["kind"] }[] = [];
  for (const { released, volumeNumber, kind } of chips) {
    if (!released) continue;
    const last = ranges[ranges.length - 1];
    if (last && last.kind === kind && last.end + 1 === volumeNumber) last.end = volumeNumber;
    else ranges.push({ start: volumeNumber, end: volumeNumber, kind });
  }
  return ranges;
}

function ReleaseInfo({ row, now }: { row: ReleaseLedgerRow; now: Date }) {
  if (row.latest !== undefined) return <>
    <span>{displayCount(row.latest, "권")}까지 발매</span>
    {row.ahead && <span className="collection-releases__detail">{row.ahead}</span>}
  </>;
  const day = (value: string) => displayDayHeading(value, now).split(" (")[0];
  const pending = row.chips.filter(chip => !chip.released);
  if (!pending.length) return <span className="collection-releases__date">{row.date ? `${day(row.date)} 발매` : "발매일 미정"}</span>;
  return pending.map(chip => <div key={chip.volumeNumber} className="collection-releases__schedule" data-chip-kind={chip.kind}>
    <span>{displayCount(chip.volumeNumber, "권")}</span>
    {chip.date && <strong className="collection-releases__soon">{displayDDay(chip.date, now)}</strong>}
    <span className="collection-releases__detail">{chip.date ? `${day(chip.date)} 발매 예정` : "발매일 미정"}</span>
  </div>);
}

type LedgerProps = RowActions & { rows: ReleaseLedgerRow[]; region: "kr" | "jp"; today: string };

export function ReleaseLedgerView({ rows, region, today, renderCover, renderConfirm, onOpen }: LedgerProps) {
  const counts = releaseLedgerCounts(rows);
  const now = new Date(`${today}T12:00:00`);
  const japan = region === "jp";
  return <section className="collection-releases__section">
    <div className="collection-releases__summary">
      <h3>알림을 켠 작품</h3>
      <div className="collection-releases__counts" aria-label="권별 집계">
        <span>미소장 <strong>{displayCount(counts.unowned + counts.fresh, "권")}</strong></span>
        {!japan && counts.upcoming > 0 && <span>발매 예정 <strong className="collection-releases__soon">{displayCount(counts.upcoming, "권")}</strong></span>}
      </div>
    </div>
    <table className="collection-releases__ledger" aria-label={japan ? "일본 신간" : "한국 정발 신간"}>
      <colgroup><col className="collection-releases__title-col" /><col className="collection-releases__volume-col" /><col /></colgroup>
      <thead><tr><th scope="col">작품</th><th scope="col">미소장</th><th scope="col">{japan ? "일본 최신권" : "발매 정보"}</th></tr></thead>
      <tbody>{rows.map(row => {
        const { id, name } = row.work;
        const ranges = releasedRanges(row.chips);
        return <tr key={id} aria-label={name} onClick={() => onOpen(id)}>
          <td><WorkTitle id={id} name={name} cover={renderCover(id, name)} unread={row.items.length} owned={row.owned} /></td>
          <td><div className="collection-releases__chips" aria-label={`${name} ${japan ? "일본" : "정발"} 권`}>
            {ranges.map(({ start, end, kind }) => <span key={start} data-chip-kind={kind}>
              <span>{start === end ? displayCount(end, "권") : `${displayCount(start)}–${displayCount(end, "권")}`}</span>
            </span>)}
            {!ranges.length && <span className="collection-releases__detail">—</span>}
          </div></td>
          <td><div className="collection-releases__info">
            <div><ReleaseInfo row={row} now={now} /></div>
            {row.items.length > 0 && renderConfirm?.(id, name, row.items)}
          </div></td>
        </tr>;
      })}</tbody>
    </table>
  </section>;
}

type NoticeProps = RowActions & { groups: [string, ReleaseInboxItem[]][]; heading: string };

export function ReleaseNotices({ groups, heading, renderCover, renderConfirm, onOpen }: NoticeProps) {
  return <section className="collection-releases__section">
    <div className="collection-releases__summary">
      <h3>{heading}</h3>
      {!renderConfirm && <span>알림을 끈 작품 · 최근 30일</span>}
    </div>
    {groups.map(([id, items]) => {
      const name = items[0]!.collectionName;
      const lines = items.map(item => ({ region: item.provider === "mangadex" ? "일본" : "한국 정발", text: releaseLine(item) }));
      const unique = new Map(lines.map(line => [line.region + line.text, line]));
      return <div key={id} className="collection-releases__other" role="region" aria-label={name} onClick={() => onOpen(id)}>
        <WorkTitle id={id} name={name} cover={renderCover(id, name)} unread={renderConfirm ? items.length : 0} />
        <div className="collection-releases__events">
          {[...unique].map(([key, line]) => <div className="collection-releases__event" key={key}>
            <span>{line.text}</span><span className="collection-releases__detail">{line.region}</span>
          </div>)}
        </div>
        {renderConfirm?.(id, name, items)}
      </div>;
    })}
  </section>;
}
