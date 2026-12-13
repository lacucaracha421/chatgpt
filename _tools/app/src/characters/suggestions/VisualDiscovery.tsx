import { invoke } from "@tauri-apps/api/core";
import { CheckIcon, MagnifyingGlassPlusIcon } from "@heroicons/react/24/outline";
import { useState } from "react";
import { assetUrl, thumbnailUrl } from "../../assets/mediaUrl";
import { commandErrorMessage } from "../../library/errorMessage";
import { AssetImage } from "../../privacy/AssetImage";
import { Button } from "../../shared/ui/Button";
import { Dialog } from "../../shared/ui/Dialog";
import { Field, TextInput } from "../../shared/ui/TextInput";
import type { CharacterTarget } from "../api";
import { CHARACTER_SUGGESTIONS_CHANGED_EVENT } from "./client";
import "./VisualDiscovery.css";

type Example = { assetId: string; contentHash: string };
type Group = {
  seriesId: string;
  seriesName: string;
  images: Example[];
  seriesIndex: number;
  nearest: number[];
  strong: number;
};
type Draft = { name: string; added: string[]; showAll: boolean };
const groupKey = (g: Group) => g.images[0].assetId;
const toggle = (items: string[], id: string) => items.includes(id) ? items.filter(x => x !== id) : [...items, id];

// Mix central examples first so each appearance can contribute to the eight reference slots.
function interleave(groups: Example[][]) {
  const images: Example[] = [];
  for (let i = 0; groups.some(row => row.length > i); i++) {
    for (const row of groups) if (row[i]) images.push(row[i]);
  }
  return images;
}
type Result = { eligible: number; usable: number; groups: Group[] };

export function VisualDiscovery({ onSaved }: { onSaved(): void }) {
  const [open, setOpen] = useState(false);
  const [reading, setReading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [result, setResult] = useState<Result>();
  const [current, setCurrent] = useState(0);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [excluded, setExcluded] = useState<string[]>([]);
  const [preview, setPreview] = useState("");
  const group = result?.groups[current];
  const key = group?.images[0].assetId ?? "";
  const draft = drafts[key] ?? { name: "", added: [], showAll: true };
  // The left list is size-sorted and shrinks after registration. Keep the original
  // series indices so removing a group never shifts another group's rank or badge.
  const byIndex = new Map(result?.groups.filter(g => g.seriesId === group?.seriesId)
    .map(g => [g.seriesIndex, g]));
  const ranked = group?.nearest ?? [];
  const siblings = ranked.flatMap(index => byIndex.get(index) ?? []);
  const suggestions = ranked.slice(0, group?.strong ?? 0).flatMap(index => byIndex.get(index) ?? []);
  const added = siblings.filter(g => draft.added.includes(groupKey(g)));
  const combined = group ? [group, ...added] : [];
  const visible = interleave(combined.map(g => g.images));
  const checked = combined.map(g => g.images.filter(image => !excluded.includes(image.assetId)));
  const selected = interleave(checked);
  const valid = selected.length <= 200 && checked.every(row => row.length > 0);
  const showAll = draft.showAll || !suggestions.length;
  const options = showAll ? siblings : siblings.filter(g => suggestions.includes(g) || added.includes(g));
  function update(change: Partial<Draft>) {
    setDrafts(previous => ({ ...previous, [key]: { ...draft, ...change } }));
  }
  async function scan() {
    setReading(true); setError(""); setNotice("");
    try {
      const found = await invoke<Result>("discover_characters");
      setResult(found); setCurrent(0); setDrafts({}); setExcluded([]);
    } catch (reason) {
      setError(commandErrorMessage(reason, "비슷한 이미지를 찾지 못했어요."));
    } finally { setReading(false); }
  }
  async function register() {
    if (!result || !group || saving || reading || !valid || !selected.length || !draft.name.trim()) return;
    setSaving(true); setError(""); setNotice("");
    try {
      const target = await invoke<CharacterTarget>("register_discovery", { request: {
        seriesId: group.seriesId, displayName: draft.name.trim(), images: selected,
      } });
      const groups = result.groups.filter(g => !combined.includes(g));
      const next = result.groups.slice(current + 1).find(g => !combined.includes(g));
      setResult({ ...result, groups });
      setCurrent(next ? groups.indexOf(next) : Math.max(0, groups.length - 1));
      setNotice(`${target.displayName} · ${selected.length}장 등록 완료${target.manualOnly ? " · 수동 분류" : ""}`);
      window.dispatchEvent(new Event(CHARACTER_SUGGESTIONS_CHANGED_EVENT));
      onSaved();
    } catch (reason) {
      setError(commandErrorMessage(reason, "등록하지 못했어요. 이미지를 확인해 주세요."));
    } finally { setSaving(false); }
  }
  return <>
    <Button size="sm" onClick={() => { setOpen(true); if (!result && !reading) void scan(); }}>
      {reading ? "외형 분석 중…" : "외형으로 찾기"}
    </Button>
    {open && <Dialog open title="외형으로 새 캐릭터 찾기" variant="workspace"
      onClose={() => { if (!saving && !preview) setOpen(false); }}>
      <div className="visual-discovery">
        <div className="visual-discovery__bar">
          <h2>외형으로 새 캐릭터 찾기</h2>
          <span role="status">{reading ? "작품별 미분류 이미지에서 닮은 인물을 찾고 있어요. 창을 닫아도 계속 찾아요." :
            notice || (result && `미분류 ${result.eligible.toLocaleString()}장 · 비교한 이미지 ${result.usable.toLocaleString()}장 · 남은 묶음 ${result.groups.length}개`)}</span>
          <Button size="sm" disabled={reading || saving} onClick={() => void scan()}>다시 찾기</Button>
          <Button size="sm" disabled={saving} variant="ghost" onClick={() => setOpen(false)}>닫기</Button>
        </div>
        {error && <p role="alert">{error}</p>}
        {!reading && result && !group && <p>{notice ? "남은 묶음이 없어요." : "같은 작품에서 닮은 인물이 두 번 이상 나온 묶음이 없어요."}</p>}
        {!reading && result && group && <div className="visual-discovery__workspace">
          <div className="visual-discovery__list" aria-label="외형 묶음">
            {result.groups.map((g, i) => <button type="button" key={g.images[0].assetId}
              aria-label={`${g.seriesName} ${g.images.length}장 · ${i + 1}번째 묶음`}
              aria-pressed={current === i} disabled={saving} onClick={() => { setCurrent(i); setError(""); setNotice(""); }}>
              <AssetImage loading="lazy" src={thumbnailUrl(g.images[0].assetId)} alt="" />
              <span>{g.seriesName}</span><small>{added.includes(g) ? "함께 등록" : `${g.images.length}장`}</small>
            </button>)}
          </div>
          <div className="visual-discovery__detail">
            <h3>{group.seriesName} · {combined.length}개 묶음 · {selected.length} / {visible.length}장 선택</h3>
            {siblings.length > 0 && <div className="visual-discovery__combine">
              <div>
                <strong>{showAll ? "같은 작품 · 닮은 순" : "닮은 묶음"}</strong>
                <small>같은 캐릭터를 눌러 함께 등록하세요.</small>
                {suggestions.length > 0 && siblings.length > suggestions.length &&
                  <Button size="sm" variant="ghost" disabled={saving} onClick={() => update({ showAll: !showAll })}>
                    {showAll ? "추천만 보기" : `같은 작품 전체 ${siblings.length}개`}
                  </Button>}
              </div>
              <div className="visual-discovery__choices" key={`${key}-${showAll}`}>
                {options.map((g, i) => {
                  const id = groupKey(g);
                  const chosen = added.includes(g);
                  return <button key={id} type="button" aria-pressed={chosen} disabled={saving}
                    aria-label={`${i + 1}번째 묶음 ${g.images.length}장 함께 등록`}
                    onClick={() => update({ added: toggle(draft.added, id) })}>
                    <AssetImage loading="lazy" src={thumbnailUrl(id)} alt="" />
                    <span>{chosen ? "✓ 선택" : suggestions.includes(g) ? "추천" : "추가"} · {g.images.length}장</span>
                  </button>;
                })}
              </div>
            </div>}
            <span>다른 인물이 섞였다면 이미지를 눌러 빼 주세요.</span>
            <div className="visual-discovery__images" key={key}>
              {visible.map(({ assetId }, i) => {
                const omitted = excluded.includes(assetId);
                return <div key={assetId}>
                  <button type="button" aria-label={`${i + 1}번째 이미지 선택`} aria-pressed={!omitted}
                    disabled={saving} onClick={() => setExcluded(previous => toggle(previous, assetId))}>
                    <AssetImage loading="lazy" src={thumbnailUrl(assetId)} alt="" />
                    {!omitted && <CheckIcon />}
                  </button>
                  <Button type="button" size="icon" aria-label={`${i + 1}번째 이미지 확대`} onClick={() => setPreview(assetId)}><MagnifyingGlassPlusIcon /></Button>
                </div>;
              })}
            </div>
            <form onSubmit={event => { event.preventDefault(); void register(); }}>
              <Field label="캐릭터 이름"><TextInput value={draft.name} disabled={saving} placeholder="이름 입력"
                onChange={e => update({ name: e.target.value })} /></Field>
              <Button type="submit" variant="primary" disabled={!valid || !selected.length || !draft.name.trim() || saving}>
                {saving ? "등록 중…" : `${selected.length}장으로 등록`}
              </Button>
            </form>
            <small>{!valid ? (selected.length > 200 ? "한 번에 최대 200장까지 등록할 수 있어요." : "각 묶음에서 한 장 이상 선택하거나 함께 등록할 묶음을 해제해 주세요.") :
              selected.length < 5 ? "5장 미만은 수동 캐릭터로 등록돼요. 레퍼런스를 5장까지 채우면 인식을 시작할 수 있어요." :
              "선택한 이미지를 모두 등록하고, 앞에서 최대 8장을 인식용 레퍼런스로 사용해요."}</small>
          </div>
        </div>}
      </div>
      {preview && <Dialog open title="이미지 확대" variant="wide" onClose={() => setPreview("")}>
        <Button onClick={() => setPreview("")}>확대 닫기</Button>
        <AssetImage className="visual-discovery__preview" src={assetUrl(preview)} alt="이미지 확대" />
      </Dialog>}
    </Dialog>}
  </>;
}
