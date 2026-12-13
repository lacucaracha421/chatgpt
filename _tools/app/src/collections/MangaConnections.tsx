import { BusyLabel } from "../shared/ui/BusyLabel";
import { displayDateTime } from "../shared/displayDate";
import { CheckIcon, ChevronDownIcon, ChevronRightIcon, LinkIcon } from "@heroicons/react/24/outline";
import { useState } from "react";
import type { BookConnection, MangaDexConnection } from "../library/types";
import { Button } from "../shared/ui/Button";
import "./mangaConnections.css";

type Props = {
  /** undefined while loading, null when not connected. */
  mangaDex: MangaDexConnection | null | undefined;
  kakao: BookConnection | null | undefined;
  mangaDexBusy: boolean;
  kakaoBusy: boolean;
  onConnectMangaDex: () => void;
  onRefreshMangaDex: () => void;
  onConnectKakao: () => void;
  onRefreshKakao: () => void;
  hideConnectionPrompt?: boolean;
};

const GAINS = { mangadex: "일본판 권 목록 · 표지 · 원제", kakao: "국내 출판 권 목록 · 발매일 · 신간 알림" } as const;

/**
 * MangaDex / 카카오 for a manga, as on the tablet. When both are connected it is one small folded
 * row, "연결 ✓MangaDex · ✓카카오", that opens to per-provider rows (새로고침, 다시 연결). Otherwise
 * it is a 작품 연결 panel with a choice per provider, Kakao (which brings 신간 알림) primary.
 */
export function MangaConnections({ mangaDex, kakao, mangaDexBusy, kakaoBusy, onConnectMangaDex, onRefreshMangaDex, onConnectKakao, onRefreshKakao, hideConnectionPrompt = false }: Props) {
  const [open, setOpen] = useState(false);
  if (mangaDex === undefined || kakao === undefined) return null;
  const kakaoConnected = Boolean(kakao);
  const synced = (value: string | null | undefined) => value ? `마지막 갱신 ${displayDateTime(value, new Date(), { withTime: true })}` : "아직 갱신 전";

  if (hideConnectionPrompt && !kakaoConnected) return <section className="manga-connections is-folded" aria-label="연결">
    <button type="button" className="manga-connections__fold" aria-expanded={open} onClick={() => setOpen(value => !value)}>
      <LinkIcon aria-hidden="true" /><span>연결</span>
      {mangaDex ? <span className="manga-connections__ok"><CheckIcon aria-label="연결됨" />MangaDex</span> : <span className="manga-connections__state">MangaDex 미연결</span>}
      <span className="manga-connections__sep" aria-hidden="true" />
      <span className="manga-connections__state">카카오 미연결</span>
      <ChevronDownIcon className="manga-connections__chevron" aria-hidden="true" />
    </button>
    {open && <div className="manga-connections__rows">
      <div className="manga-connections__row">
        <span className="manga-connections__name">MangaDex</span>
        <span className="manga-connections__state">{mangaDex ? <>연결됨<small>{synced(mangaDex.lastSyncedAt)}</small></> : "미연결"}</span>
        {mangaDex ? <><Button size="sm" variant="ghost" aria-label="MangaDex 새로고침" disabled={mangaDexBusy} onClick={onRefreshMangaDex}><BusyLabel busy={!!(mangaDexBusy)} idle={"새로고침"}>새로고침 중…</BusyLabel></Button><Button size="sm" variant="ghost" aria-label="MangaDex 다시 연결" disabled={mangaDexBusy} onClick={onConnectMangaDex}>다시 연결</Button></> : <Button size="sm" variant="ghost" aria-label="MangaDex 연결" disabled={mangaDexBusy} onClick={onConnectMangaDex}>연결</Button>}
      </div>
      <div className="manga-connections__row">
        <span className="manga-connections__name">카카오</span>
        <span className="manga-connections__state">미연결</span>
        <Button size="sm" variant="ghost" aria-label="카카오 연결" disabled={kakaoBusy} onClick={onConnectKakao}>카카오 연결</Button>
      </div>
    </div>}
  </section>;

  if (mangaDex && kakaoConnected) return <section className="manga-connections is-folded" aria-label="연결">
    <button type="button" className="manga-connections__fold" aria-expanded={open} onClick={() => setOpen(value => !value)}>
      <LinkIcon aria-hidden="true" /><span>연결</span>
      <span className="manga-connections__ok"><CheckIcon aria-label="연결됨" />MangaDex</span>
      <span className="manga-connections__sep" aria-hidden="true" />
      <span className="manga-connections__ok"><CheckIcon aria-label="연결됨" />카카오</span>
      <ChevronDownIcon className="manga-connections__chevron" aria-hidden="true" />
    </button>
    {open && <div className="manga-connections__rows">
      <div className="manga-connections__row">
        <span className="manga-connections__name">MangaDex</span>
        <span className="manga-connections__state">연결됨<small>{synced(mangaDex.lastSyncedAt)}</small></span>
        <Button size="sm" variant="ghost" aria-label="MangaDex 새로고침" disabled={mangaDexBusy} onClick={onRefreshMangaDex}><BusyLabel busy={!!(mangaDexBusy)} idle={"새로고침"}>새로고침 중…</BusyLabel></Button>
        <Button size="sm" variant="ghost" aria-label="MangaDex 다시 연결" disabled={mangaDexBusy} onClick={onConnectMangaDex}>다시 연결</Button>
      </div>
      <div className="manga-connections__row">
        <span className="manga-connections__name">카카오</span>
        <span className="manga-connections__state">연결됨<small>{[kakao!.query, synced(kakao!.lastSyncedAt)].filter(Boolean).join(" · ")}</small></span>
        <Button size="sm" variant="ghost" aria-label="카카오 새로고침" disabled={kakaoBusy} onClick={onRefreshKakao}><BusyLabel busy={!!(kakaoBusy)} idle={"새로고침"}>새로고침 중…</BusyLabel></Button>
        <Button size="sm" variant="ghost" aria-label="카카오 다시 연결" disabled={kakaoBusy} onClick={onConnectKakao}>다시 연결</Button>
      </div>
    </div>}
  </section>;

  const choice = (provider: "mangadex" | "kakao") => {
    const name = provider === "mangadex" ? "MangaDex" : "카카오";
    const connected = provider === "mangadex" ? Boolean(mangaDex) : kakaoConnected;
    const busy = provider === "mangadex" ? mangaDexBusy : kakaoBusy;
    if (connected) return <div key={provider} className="manga-connections__choice is-done">
      <CheckIcon aria-hidden="true" />
      <span className="manga-connections__text"><strong>{name} 연결됨</strong><small>{GAINS[provider]}</small></span>
      <Button size="sm" variant="ghost" aria-label={`${name} 새로고침`} disabled={busy} onClick={provider === "mangadex" ? onRefreshMangaDex : onRefreshKakao}><BusyLabel busy={!!(busy)} idle={"새로고침"}>새로고침 중…</BusyLabel></Button>
      <Button size="sm" variant="ghost" aria-label={`${name} 다시 연결`} disabled={busy} onClick={provider === "mangadex" ? onConnectMangaDex : onConnectKakao}>다시 연결</Button>
    </div>;
    const primary = provider === "kakao";
    const label = `${name} 연결`;
    return <button key={provider} type="button" className={`manga-connections__choice${primary ? " is-primary" : ""}`} aria-label={label}
      onClick={provider === "mangadex" ? onConnectMangaDex : onConnectKakao}>
      <span className="manga-connections__text"><strong>{label}</strong><small>{GAINS[provider]}</small></span>
      <ChevronRightIcon aria-hidden="true" />
    </button>;
  };
  return <section className="manga-connections is-panel" aria-label="연결">
    <h2><LinkIcon aria-hidden="true" />작품 연결</h2>
    <p>권별 표지·발매일 자동 수집 · 신간 알림 지원</p>
    <div className="manga-connections__choices">{choice("mangadex")}{choice("kakao")}</div>
  </section>;
}
