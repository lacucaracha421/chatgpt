import { ArchiveBoxIcon } from "@heroicons/react/24/outline";
import { useEffect, useRef, useState } from "react";
import { Button } from "../shared/ui/Button";
import { BusyLabel } from "../shared/ui/BusyLabel";
import { Dialog } from "../shared/ui/Dialog";
import { Skeleton } from "../shared/ui/Skeleton";
import type { CardState, OpenResult, ServerCard } from "./api";
import { BoosterPack } from "./BoosterPack";
import { keepOrRead } from "./keep";
import { finishOperation, isUndecided, operationId, readResult, saveResult } from "./packStore";
import { PackOpening } from "./PackOpening";
import type { CardData, PackCover } from "./types";
import "./dailyCard.css";

/** The pack commands and card art of one client (the PC's Tauri bridge or the tablet's server calls). */
export interface DailyCardClient {
  open(packId: string, operationId: string): Promise<OpenResult>;
  keep(packId: string, operationId: string, slots: number[]): Promise<OpenResult>;
  pack(packId: string): Promise<OpenResult>;
  display(cards: readonly ServerCard[], packId?: string): Promise<CardData[]>;
}
/** Today's card state as each client's state hook reads it. */
export interface DailyCardState {
  snapshot: { state: CardState; cover: PackCover } | null;
  error: boolean; pending: boolean;
  refresh(): void; retry(): void;
}
interface Session { packId: string; cover: PackCover; cards?: CardData[]; undecided?: boolean }
const noBack = (_close: () => void, _open: boolean) => undefined;

function PackButton({ cover, label, opened = false, onClick }: {
  cover: PackCover; label: string; opened?: boolean; onClick: () => void;
}) {
  return <button type="button" className="daily-card-pack" data-opened={opened || undefined}
    aria-label={label} title={label} onClick={onClick}>
    <span aria-hidden="true" inert><BoosterPack cover={cover} disabled /></span>
  </button>;
}

/** Home presents the wrapper. A sealed pack draws once and an opened one replays its stored result. */
export function DailyCard({ client, cards: { snapshot, error, pending, refresh, retry }, root, onAlbum, albumInSidebar = false, touch = false, useBack = noBack, openingClassName }: {
  client: DailyCardClient; cards: DailyCardState; root: string; onAlbum?: () => void; albumInSidebar?: boolean;
  touch?: boolean; useBack?: (close: () => void, open: boolean) => void; openingClassName?: string;
}) {
  const [session, setSession] = useState<Session | null>(null), [resumeFailed, setResumeFailed] = useState(false);
  const [last, setLast] = useState<{ result: OpenResult; cards: CardData[] } | null>(null);
  const mounted = useRef(false);
  // Today's opened packs already fetched here: their snapshots do not change, so a later state change needs no request.
  const fetched = useRef("");
  useBack(() => setSession(null), session !== null);
  useEffect(() => {
    mounted.current = true; let live = true;
    const saved = readResult(root);
    if (saved) void client.display(saved.cards, saved.packId).then(cards => { if (live) setLast({ result: saved, cards }); });
    return () => { live = false; mounted.current = false; };
  }, [client, root]);
  useEffect(() => {
    const state = snapshot?.state;
    if (!state || state.unopened.length) return;
    let live = true;
    // /state accrues today's daily pack before answering. With no unopened packs,
    // today's granted IDs are necessarily closed: POST only retrieves their snapshots.
    const compact = state.day.replace(/-/g, ""), ids = [`d-${compact}`, ...(state.bonusGranted ? [`b-${compact}`] : [])];
    // A result this device already holds for the newest pack needs no request.
    const fetchKey = `${root}:${ids.join()}`;
    if (readResult(root)?.packId === ids[ids.length - 1] || fetched.current === fetchKey) return;
    void Promise.resolve().then(() => Promise.allSettled(ids.map(id => client.open(id, operationId(root, id))))).then(async replies => {
      const stored = readResult(root);
      const results = replies.flatMap(reply => reply.status === "fulfilled" ? [reply.value] : []);
      if (stored) results.push(stored);
      const latest = results.sort((a, b) => Date.parse(b.openedAt) - Date.parse(a.openedAt))[0];
      if (!latest || !live) return;
      saveResult(root, latest); replies.forEach((reply, index) => { if (reply.status === "fulfilled") finishOperation(root, ids[index]); });
      const cards = await client.display(latest.cards, latest.packId);
      if (!live) return;
      setLast({ result: latest, cards });
      if (replies.every(reply => reply.status === "fulfilled")) fetched.current = fetchKey;
    }).catch(() => undefined);
    return () => { live = false; };
  }, [client, root, snapshot?.state.revision, snapshot?.state.day, snapshot?.state.unopened.length, snapshot?.state.bonusGranted]);
  const state = snapshot?.state, cover = snapshot?.cover ?? { imageUrls: [] };
  const open = async (packId: string) => {
    const result = await client.open(packId, operationId(root, packId));
    saveResult(root, result); finishOperation(root, packId);
    const cards = await client.display(result.cards, result.packId);
    if (mounted.current) { setLast({ result, cards }); refresh(); }
    return { cards, alreadyOpened: result.alreadyOpened, undecided: isUndecided(result) };
  };
  /** Puts the chosen slots into the album, then shows the pack as the album now holds it. */
  const keepPack = async (packId: string, slots: number[]) => {
    try {
      const { result, refused } = await keepOrRead(() => client.keep(packId, operationId(root, packId, "keep"), slots), () => client.pack(packId), slots);
      saveResult(root, result); finishOperation(root, packId, "keep");
      const cards = await client.display(result.cards, result.packId);
      if (mounted.current) setLast({ result, cards });
      refresh();
      return { cards, refused };
    } catch (failure) { refresh(); throw failure; }
  };
  // The decision can arrive before the refreshed list, especially when an empty keep closes the pack.
  const waiting = (state?.pendingKeep ?? []).filter(item => item.packId !== last?.result.packId || isUndecided(last.result));
  const pack = state?.unopened[0];
  // Keep older deferred decisions reachable even when the newest result is already on this device.
  const deferred = waiting.find(item => pack || item.packId !== last?.result.packId);
  const resume = async () => {
    const id = deferred?.packId;
    if (!id) return;
    setResumeFailed(false);
    try {
      const result = await client.pack(id), cards = await client.display(result.cards, result.packId);
      if (mounted.current) setSession({ packId: id, cover, cards, undecided: isUndecided(result) });
      if (!isUndecided(result)) refresh();
    } catch { if (mounted.current) setResumeFailed(true); }
  };
  const goAlbum = () => { setSession(null); onAlbum?.(); };
  const opening = session && <PackOpening key={session.packId} cover={session.cover} cards={session.cards} initialResults={!!session.cards} undecided={session.undecided}
    autoOpen={!session.cards} loadDraw={session.cards ? undefined : () => open(session.packId)} keep={{ onKeep: slots => keepPack(session.packId, slots), onLater: () => setSession(null) }}
    onClose={() => setSession(null)} onAlbum={onAlbum ? goAlbum : undefined} />;
  return <section className={`home-attention-section home-daily-card${touch ? " home-daily-card--touch" : ""}`} aria-label="오늘의 카드">
    <div className="home-daily-card__body">
      {!snapshot ? <div className="home-daily-card__loading">{pending && <Skeleton className="daily-card-skeleton" label="오늘의 카드" />}<BusyLabel busy={pending} delay={400}>불러오는 중</BusyLabel></div>
        : pack ? <PackButton label="오늘의 카드 팩 열기" cover={cover} onClick={() => setSession({ packId: pack.id, cover })} />
        : last && !deferred && <PackButton label="오늘의 결과 보기" cover={cover} opened onClick={() => setSession({
          packId: last.result.packId, cover, cards: last.cards, undecided: waiting.some(item => item.packId === last.result.packId),
        })} />}
      {deferred && <PackButton label={`정리할 팩 ${waiting.length}개`} cover={cover} opened onClick={() => { void resume(); }} />}
      {onAlbum && !albumInSidebar && <button type="button" className="home-daily-card__album" aria-label="앨범" title="카드 앨범" onClick={goAlbum}>
        <ArchiveBoxIcon aria-hidden="true" />
      </button>}
    </div>
    {resumeFailed && <p role="alert" className="daily-card-error">정리 안 한 팩을 불러오지 못했습니다. <Button variant="quiet" onClick={() => { void resume(); }}>다시 시도</Button></p>}
    {error && <p role="alert" className="daily-card-error">카드를 불러오지 못했습니다. <Button variant="quiet" onClick={retry}>다시 시도</Button></p>}
    <Dialog open={session !== null} title="오늘의 카드" variant="fullscreen" onClose={() => setSession(null)}>
      {openingClassName ? opening && <div className={openingClassName}>{opening}</div> : opening}
    </Dialog>
  </section>;
}
