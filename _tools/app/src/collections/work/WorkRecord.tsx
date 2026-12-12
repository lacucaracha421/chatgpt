import { useLayoutEffect, useRef, useState } from "react";
import { StarIcon } from "@heroicons/react/24/outline";
import { ChevronDownIcon } from "@heroicons/react/24/outline";
import type { CollectionSummary, CollectionRecordEdit, CollectionWorkRecord } from "../../library/types";
import { displayDate } from "../../shared/displayDate";
import { useWorkMemoSession } from "./WorkMemoSession";
import { Button } from "../../shared/ui/Button";
import { Menu } from "../../shared/ui/Menu";
import { SectionLabel } from "../../shared/ui/SectionLabel";
import { Toast } from "../../shared/ui/Toast";
import { casePlatform, type CasePlatform } from "../case/CollectionCase";

export const recordStates: Record<string, readonly [string, string][]> = {
  game: [["done", "다 함"], ["playing", "하는 중"], ["unplayed", "안 함"]],
  av: [["watched", "다 봄"], ["unwatched", "안 봄"]],
  movie: [["watched", "다 봄"], ["watching", "보는 중"], ["unwatched", "안 봄"]],
  manga: [["collecting", "모으는 중"], ["complete", "다 모음"]],
};
export function statusLabel(type: string, status: string | null) {
  return recordStates[type]?.find(([id]) => id === status)?.[1] ?? "미입력";
}
export function defaultRecord(collection: CollectionSummary): CollectionWorkRecord {
  return { status: null, ownedPlatform: null, myScore: collection.myScore, memo: collection.description };
}
/** The only 기기 choices (user, 2026-10-17), stored as these exact strings. Shared with the tablet. */
export const OWNED_PLATFORMS = ["Switch", "Switch 2", "PS4", "PS5", "PC"] as const;
const BUCKET_LABELS: Partial<Record<CasePlatform, (typeof OWNED_PLATFORMS)[number]>> = { sw: "Switch", sw2: "Switch 2", ps4: "PS4", ps5: "PS5", pc: "PC" };
/** A recorded 기기 as the picker names it: an older stored value ("PC (Microsoft Windows)", "Wii") shows as its bucket. */
export function ownedPlatformLabel(owned: string | null | undefined): string | null {
  const value = owned?.trim();
  return value ? BUCKET_LABELS[casePlatform(null, value)] ?? value : null;
}
export function RecordStars({ score, onChange, disabled = false }: { score: number | null; onChange?(score: number | null): void; disabled?: boolean }) {
  // Stars are the personal rating control; a half already stored remains visible.
  return <span className="work-stars" role={onChange ? "group" : "img"} aria-label={`내 별점 ${score ?? "미평가"}`}>
    {[1, 2, 3, 4, 5].map(value => {
      const star = <><StarIcon aria-hidden="true" /><span style={{ width: `${Math.max(0, Math.min(1, (score ?? 0) - value + 1)) * 100}%` }}><StarIcon aria-hidden="true" /></span></>;
      const current = score !== null && score > 0 && Math.ceil(score) === value;
      return onChange ? <button className="work-star" key={value} type="button" disabled={disabled} aria-label={`내 별점 ${value}점`} aria-description={current ? `현재 ${score}점, 다시 누르면 해제` : undefined} aria-pressed={current} onClick={() => onChange(current ? null : value)}>{star}</button> : <span className="work-star" key={value}>{star}</span>;
    })}
  </span>;
}
type RecordProps = { visible?: boolean; collection: CollectionSummary; record: CollectionWorkRecord; onSave(edit: CollectionRecordEdit): Promise<CollectionWorkRecord> };

export function WorkRecordEditor(props: RecordProps) {
  return <WorkRecordForm key={props.collection.id} {...props} />;
}

function WorkRecordForm({ collection, record, onSave, visible = true }: RecordProps) {
  const id = collection.id;
  const session = useWorkMemoSession();
  const [draft, setDraft] = useState(record);
  const [memo, setMemo] = useState(() => session.get(id));
  const [feedback, setFeedback] = useState<{ message: string; retry?: CollectionRecordEdit } | null>(null);
  const [busy, setBusy] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const unsent = useRef<string | null>(null);
  const confirmed = useRef(record);
  const pending = useRef<CollectionRecordEdit | null>(null);
  const saveRef = useRef(onSave); saveRef.current = onSave;
  useLayoutEffect(() => {
    if (!pending.current) confirmed.current = record;
    const edit = pending.current;
    setDraft(edit ? { ...record, [edit.field]: edit.value } : record);
  }, [record]);
  useLayoutEffect(() => {
    if (!visible) return;
    const stop = session.watch(id, (next, saved) => {
      if (timer.current) return;
      setMemo(next);
      if (saved) {
        confirmed.current = saved;
        const edit = pending.current;
        setDraft(edit ? { ...saved, [edit.field]: edit.value } : saved);
        setFeedback({ message: "저장됨" });
      } else if (next) setFeedback(null);
    });
    return () => {
      stop();
      if (timer.current) {
        clearTimeout(timer.current);
        timer.current = null;
        void session.write(collection, { field: "memo", value: unsent.current }, saveRef.current);
      }
    };
  }, [id, session, visible]);

  async function save(edit: CollectionRecordEdit) {
    pending.current = edit;
    setDraft(current => ({ ...current, [edit.field]: edit.value }));
    setBusy(true); setFeedback(null);
    try {
      const next = await session.write(collection, edit, onSave);
      confirmed.current = next;
      setDraft(next);
      setFeedback({ message: "저장됨" });
    } catch (reason) {
      setDraft(confirmed.current);
      setFeedback({ message: reason instanceof Error ? reason.message : "기록을 저장하지 못했습니다.", retry: edit });
    } finally {
      pending.current = null;
      setBusy(false);
    }
  }
  function flushMemo() {
    if (!timer.current) return;
    clearTimeout(timer.current);
    timer.current = null;
    void session.write(collection, { field: "memo", value: unsent.current }, saveRef.current);
  }
  function editMemo(value: string) {
    unsent.current = value || null;
    setMemo({ name: collection.name, value: unsent.current, failed: false });
    setFeedback(null);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(flushMemo, 600);
  }
  const ownedLabel = ownedPlatformLabel(draft.ownedPlatform);
  return <section className="work-record"><SectionLabel title="내 기록" /><dl>
    <div><dt>들인 날</dt><dd>{displayDate(collection.createdAt)}</dd></div>
    <div><dt>상태</dt><dd><Menu label="상태" triggerClassName="work-record-menu" disabled={busy} trigger={<>{statusLabel(collection.type, draft.status)}<ChevronDownIcon /></>} items={[["", "미입력"], ...(recordStates[collection.type] ?? [])].map(([id, label]) => ({ id, label, group: "status", selected: (draft.status ?? "") === id, onSelect: () => { void save({ field: "status", value: id || null }); } }))} /></dd></div>
    <div><dt>내 별점</dt><dd><RecordStars score={draft.myScore} disabled={busy} onChange={value => { void save({ field: "myScore", value }); }} /></dd></div>
    {collection.type === "game" && <div><dt>기기</dt><dd><Menu label="소유 기기" disabled={busy} triggerClassName="work-record-menu" trigger={<>{ownedLabel ?? "미입력"}<ChevronDownIcon /></>} items={["", ...OWNED_PLATFORMS].map(value => ({ id: value, label: value || "미입력", group: "platform", selected: (ownedLabel ?? "") === value, onSelect: () => { void save({ field: "ownedPlatform", value: value || null }); } }))} /></dd></div>}
    <div><dt>메모</dt><dd>
      <textarea aria-label="메모" className="ui-text-input work-record-memo" rows={3} placeholder="메모 남기기"
        value={(memo ? memo.value : draft.memo) ?? ""} onChange={event => editMemo(event.target.value)} onBlur={flushMemo} />
      {memo?.failed && <span className="work-record-retry" role="alert">메모 저장 실패 · 앱을 닫으면 초안이 사라집니다.
        <Button size="sm" onClick={() => void session.write(collection, { field: "memo", value: memo.value }, onSave)}>다시 시도</Button>
      </span>}
    </dd></div>
  </dl>{feedback && <Toast tone={feedback.retry ? "error" : "status"} onDismiss={() => setFeedback(null)} actionLabel={feedback.retry ? "다시 시도" : undefined} onAction={feedback.retry ? () => { if (feedback.retry) void save(feedback.retry); } : undefined}>{feedback.message}</Toast>}</section>;
}
