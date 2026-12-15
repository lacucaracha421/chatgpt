import type { ReactNode } from "react";
import { CountBadge } from "./ui/Badge";
import "./ReviewCharacterTile.css";

export function ReviewCharacterTile({ name, series, count, children, onOpen }: {
  name: string; series?: string; count: number; children: ReactNode; onOpen: () => void;
}) {
  return <button type="button" className="review-character-tile" onClick={onOpen}
    aria-label={`${series ? series + " › " : ""}${name} 확인 ${count}건`}>
    <span className="review-character-tile__portrait" aria-hidden="true">{children}</span>
    <strong>{name}</strong>
    <CountBadge value={count} unit="건" variant="scrim" />
  </button>;
}
