import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../shared/ui/Button";
import { Dialog } from "../shared/ui/Dialog";
import type { CharacterTarget } from "./api";

type Props = {
  assetId: string;
  revision: number;
  current?: CharacterTarget;
  targets: CharacterTarget[];
  busy: boolean;
  onRemove: (source: CharacterTarget) => void;
  onExtras: (source?: CharacterTarget) => void;
  picker: (source: CharacterTarget | null, close: () => void) => ReactNode;
};

export function SeriesAssetActions({ assetId, revision, current, targets, busy, onRemove, onExtras, picker }: Props) {
  const [links, setLinks] = useState<string[] | null>();
  const [retry, setRetry] = useState(0);
  const [editing, setEditing] = useState<CharacterTarget | null>();
  useEffect(() => {
    let active = true;
    setLinks(undefined);
    void invoke<string[]>("character_relations_for_asset", { assetId })
      .then(ids => { if (active) setLinks(Array.isArray(ids) ? ids : null); }, () => { if (active) setLinks(null); });
    return () => { active = false; };
  }, [assetId, revision, retry]);
  const linked = targets.filter(target => links?.includes(target.id) ||
    [...target.references, ...target.learnedReferences ?? []].some(ref => ref.assetId === assetId));
  if (current && !linked.some(target => target.id === current.id)) linked.unshift(current);
  const soleCharacter = linked.filter(target => target.role !== "extras").length === 1;
  const close = () => setEditing(undefined);
  return <section className="series-asset-actions" aria-label="이미지 분류">
    <div><strong>캐릭터</strong>
      <Button size="sm" variant="ghost" disabled={busy} onClick={() => setEditing(null)}>캐릭터 지정</Button>
    </div>
    {links === null && <Button size="sm" onClick={() => setRetry(n => n + 1)}>연결 조회 다시 시도</Button>}
    {links && !linked.length && <div><span>미정리</span><Button size="sm" disabled={busy} onClick={() => onExtras()}>기타로 이동</Button></div>}
    {linked.map(target => {
      const extra = target.role === "extras";
      const reference = [...target.references, ...target.learnedReferences ?? []].some(ref => ref.assetId === assetId);
      return <div key={target.id} role="group" aria-label={target.displayName}>
        <span>{extra ? "기타" : target.displayName}</span>
        {reference ? <small>참조 이미지 · 캐릭터 편집에서 해제</small> : <>
          <Button size="sm" disabled={busy} onClick={() => setEditing(target)}>변경</Button>
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => onRemove(target)}>{extra ? "기타에서 빼기" : "지정 해제"}</Button>
          {!extra && links && soleCharacter && <Button size="sm" variant="ghost" disabled={busy} onClick={() => onExtras(target)}>기타로 이동</Button>}
        </>}
      </div>;
    })}
    {editing !== undefined && <Dialog open title={editing ? "캐릭터 변경" : "캐릭터 지정"} onClose={close}>
      <div className="series-asset-picker">{picker(editing, close)}</div>
    </Dialog>}
  </section>;
}
