import { invoke } from "@tauri-apps/api/core";
import { CheckIcon, MagnifyingGlassPlusIcon } from "@heroicons/react/24/outline";
import { useState } from "react";
import { assetUrl, thumbnailUrl } from "../../assets/mediaUrl";
import { commandErrorMessage } from "../../library/errorMessage";
import { AssetImage } from "../../privacy/AssetImage";
import { Button } from "../../shared/ui/Button";
import { Checkbox } from "../../shared/ui/Checkbox";
import { Select } from "../../shared/ui/Select";
import { Dialog } from "../../shared/ui/Dialog";
import { Field, TextInput } from "../../shared/ui/TextInput";
import type { CharacterTarget } from "../api";
import { CHARACTER_SUGGESTIONS_CHANGED_EVENT, suggestionName } from "./client";
import { DiscoveryHint } from "./IdentityHint";
import { useDiscoveryHint } from "./identitySuggestions";
import "./VisualDiscovery.css";

type Example = { assetId: string; contentHash: string };
type Group = {
  seriesId: string;
  seriesName: string;
  images: Example[];
  seriesIndex: number;
  nearest: number[];
  strong: number;
  nameTag?: string | null;
  byName?: boolean;
  reviewIds?: string[];
  extraIds?: string[];
};
type Destination = { id: string; seriesId: string; name: string; revision: number; tags: string[] };
type Draft = { name?: string; added: string[]; showAll: boolean; destination?: string; remember?: boolean };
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
type Result = { eligible: number; usable: number; groups: Group[]; targets?: Destination[]; named?: boolean; skipped?: number };

function matchingTag(a: Group | undefined, b: Group) {
  return !!a?.nameTag && a.nameTag === b.nameTag;
}

export function VisualDiscovery({ onSaved }: { onSaved(): void }) {
  const [open, setOpen] = useState(false);
  const [reading, setReading] = useState(false);
  const [expanding, setExpanding] = useState(false);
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
  const draft: Draft = drafts[key] ?? { added: [], showAll: true };
  // The left list is size-sorted and shrinks after registration. Keep the original
  // series indices so removing a group never shifts another group's rank or badge.
  const byIndex = new Map(result?.groups.filter(g => g.seriesId === group?.seriesId)
    .map(g => [g.seriesIndex, g]));
  const ranked = group?.nearest ?? [];
  const siblings = ranked.flatMap(index => byIndex.get(index) ?? [])
    .sort((a, b) => Number(matchingTag(group, b)) - Number(matchingTag(group, a)));
  const close = new Set(ranked.slice(0, group?.strong ?? 0));
  const suggestions = siblings.filter(g => group?.nameTag && g.nameTag
    ? matchingTag(group, g) : close.has(g.seriesIndex));
  const added = siblings.filter(g => draft.added.includes(groupKey(g)));
  const combined = group ? [group, ...added] : [];
  const visible = interleave(combined.map(g => g.images));
  const checked = combined.map(g => g.images.filter(image => !excluded.includes(image.assetId)));
  const selected = interleave(checked);
  const reviewIds = new Set(combined.flatMap(g => g.reviewIds ?? []));
  const extraIds = new Set(combined.flatMap(g => g.extraIds ?? []));
  const valid = selected.length <= 200 && checked.every(row => row.length > 0);
  const next = result?.groups.slice(current + 1).find(g => !combined.includes(g));
  const { hint, retry, resetHints } = useDiscoveryHint(
    open && !reading && valid ? selected : [],
    next?.images.filter(image => !excluded.includes(image.assetId)) ?? [],
  );
  // Even clearing a suggestion is an edit. Only untouched drafts follow the current sample.
  const targets = (result?.targets ?? []).filter(t => t.seriesId === group?.seriesId)
    .sort((a, b) => a.name.localeCompare(b.name, "ko"));
  const tag = hint?.tag;
  const linked = tag ? targets.filter(t => t.tags.includes(tag)) : [];
  const proposed = (linked.length === 1 ? linked[0].name : hint?.name) ?? "";
  const matches = targets.filter(t => proposed && t.name === proposed);
  const suggestedTarget = linked.length === 1 ? linked[0] : matches.length === 1 ? matches[0] : undefined;
  const destinationId = draft.destination ?? (draft.name === undefined ? suggestedTarget?.id : undefined);
  const existing = targets.find(t => t.id === destinationId);
  const displayName = existing?.name ?? draft.name ?? proposed;
  const suggested = draft.name === undefined && !!proposed;
  const canRemember = !!tag && !result?.targets?.some(t => t.tags.includes(tag));
  const remember = canRemember && (draft.remember ?? (!existing || existing.id === suggestedTarget?.id));
  function groupLabel(g: Group) {
    const nameTag = g.nameTag;
    if (!nameTag) return g.seriesName;
    const known = result?.targets?.filter(t => t.seriesId === g.seriesId && t.tags.includes(nameTag));
    return known?.length === 1 ? known[0].name : suggestionName(nameTag);
  }
  const showAll = draft.showAll || !suggestions.length;
  const options = showAll ? siblings : siblings.filter(g => suggestions.includes(g) || added.includes(g));
  function update(change: Partial<Draft>) {
    setDrafts(previous => ({ ...previous, [key]: { ...draft, ...change } }));
  }
  async function scan(named = false) {
    resetHints();
    setExpanding(named);
    setReading(true); setError(""); setNotice("");
    try {
      const found = await invoke<Result>("discover_characters", { withNames: named });
      const warnings = found.groups.flatMap(g => g.reviewIds ?? []);
      setResult(found);
      setCurrent(Math.max(0, found.groups.findIndex(g => groupKey(g) === key)));
      setDrafts(named ? drafts : {});
      setExcluded(named ? [...new Set([...excluded, ...warnings])] : []);
    } catch (reason) {
      setError(commandErrorMessage(reason, "비슷한 이미지를 찾지 못했어요."));
    } finally { setReading(false); setExpanding(false); }
  }
  async function register() {
    if (!result || !group || saving || reading || !valid || !selected.length || !displayName.trim()) return;
    setSaving(true); setError(""); setNotice("");
    try {
      const target = await invoke<CharacterTarget>("register_discovery", { request: {
        seriesId: group.seriesId, displayName: displayName.trim(), images: selected,
        ...(existing && { existing: { id: existing.id, revision: existing.revision } }),
        ...(remember && { linkTag: tag }),
      } });
      const groups = result.groups.filter(g => !combined.includes(g));
      const tags = [...(existing?.tags ?? [])];
      if (remember && tag) tags.push(tag);
      const saved = { id: target.id, seriesId: group.seriesId, name: target.displayName, revision: target.revision, tags };
      setResult({ ...result, groups, targets: [...(result.targets ?? []).filter(t => t.id !== target.id), saved] });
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
      {reading ? expanding ? "이름 비교 중…" : "외형 분석 중…" : "외형으로 찾기"}
    </Button>
    {open && <Dialog open title="외형으로 새 캐릭터 찾기" variant="workspace"
      onClose={() => { if (!saving && !preview) setOpen(false); }}>
      <div className="visual-discovery">
        <div className="visual-discovery__bar">
          <h2>외형으로 새 캐릭터 찾기</h2>
          <span role="status">{expanding ? "같은 시리즈에서 이름을 비교하고 있어요. 첫 분석은 오래 걸릴 수 있어요. 창을 닫아도 계속 찾아요." : reading ? "작품별 미분류 이미지에서 닮은 인물을 찾고 있어요. 창을 닫아도 계속 찾아요." :
            notice || (result && `미분류 ${result.eligible.toLocaleString()}장 · 비교한 이미지 ${result.usable.toLocaleString()}장 · 남은 묶음 ${result.groups.length}개`)}</span>
          {result && !result.named && <Button size="sm" disabled={reading || saving} onClick={() => void scan(true)}>이름으로 더 찾기</Button>}
          <Button size="sm" disabled={reading || saving} onClick={() => void scan(!!result?.named)}>다시 찾기</Button>
          <Button size="sm" disabled={saving} variant="ghost" onClick={() => setOpen(false)}>닫기</Button>
        </div>
        {error && <p role="alert">{error}</p>}
        {!reading && !!result?.skipped && <small>이미지 {result.skipped}장의 이름을 읽지 못했어요. 외형 결과는 유지했어요.</small>}
        {!reading && result && !group && <p>{notice ? "남은 묶음이 없어요." : "같은 작품에서 닮은 인물이 두 번 이상 나온 묶음이 없어요."}</p>}
        {!reading && result && group && <div className="visual-discovery__workspace">
          <div className="visual-discovery__list" aria-label="외형 묶음">
            {result.groups.map((g, i) => <button type="button" key={g.images[0].assetId}
              aria-label={`${g.seriesName} ${g.images.length}장 · ${i + 1}번째 묶음`}
              aria-pressed={current === i} disabled={saving} onClick={() => { setCurrent(i); setError(""); setNotice(""); }}>
              <AssetImage loading="lazy" src={thumbnailUrl(g.images[0].assetId)} alt="" />
              <span>{groupLabel(g)}</span>
              <small>{added.includes(g) ? "함께 등록" : `${g.byName ? "이름 · " : ""}${g.images.length}장`}</small>
            </button>)}
          </div>
          <div className="visual-discovery__detail">
            <h3>{group.seriesName} · {combined.length}개 묶음 · {selected.length} / {visible.length}장 선택</h3>
            {siblings.length > 0 && <div className="visual-discovery__combine">
              <div>
                <strong>{showAll ? group.nameTag ? "같은 작품 · 이름 일치 우선" : "같은 작품 · 닮은 순" : "추천 묶음"}</strong>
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
                    <span>{chosen ? "✓ 선택" : matchingTag(group, g) ? "이름 일치" : suggestions.includes(g) ? "외형 추천" : "추가"} · {g.images.length}장</span>
                  </button>;
                })}
              </div>
            </div>}
            <span>{reviewIds.size ? "외형 차이가 큰 이미지는 처음에 선택을 해제했어요. 확인 후 눌러서 포함할 수 있어요." :
              group.byName ? "같은 이름으로 찾은 묶음이에요. 다른 인물은 눌러서 빼 주세요." :
              extraIds.size ? "이름이 같아 추가한 이미지도 함께 확인해 주세요." : "다른 인물이 섞였다면 이미지를 눌러 빼 주세요."}</span>
            <div className="visual-discovery__images" key={key}>
              {visible.map(({ assetId }, i) => {
                const omitted = excluded.includes(assetId);
                return <div key={assetId}>
                  <button type="button" aria-label={`${i + 1}번째 이미지 선택`} aria-pressed={!omitted}
                    disabled={saving} onClick={() => setExcluded(previous => toggle(previous, assetId))}>
                    <AssetImage loading="lazy" src={thumbnailUrl(assetId)} alt="" />
                    {(reviewIds.has(assetId) || extraIds.has(assetId)) && <span className="visual-discovery__mark">
                      {reviewIds.has(assetId) ? "외형 확인" : "이름 일치"}
                    </span>}
                    {!omitted && <CheckIcon />}
                  </button>
                  <Button type="button" size="icon" aria-label={`${i + 1}번째 이미지 확대`} onClick={() => setPreview(assetId)}><MagnifyingGlassPlusIcon /></Button>
                </div>;
              })}
            </div>
            {valid && <DiscoveryHint hint={hint && linked.length === 1 ? { ...hint, name: linked[0].name, registered: true } : hint}
              retry={retry} count={selected.length} series={group.seriesName} />}
            {canRemember && <Checkbox checked={remember} disabled={saving} onChange={e => update({ remember: e.target.checked })}>
              이 이름 태그를 선택한 캐릭터로 기억 ({tag})
            </Checkbox>}
            <form onSubmit={event => { event.preventDefault(); void register(); }}>
              {targets.length > 0 && <Select label="등록 대상" value={existing?.id ?? ""} disabled={saving}
                onChange={e => update({ destination: e.target.value, remember: undefined })}>
                <option value="">새 캐릭터</option>
                {targets.map(t => <option key={t.id} value={t.id}>{t.name}{t.id === suggestedTarget?.id ? " · 추천" : ""}</option>)}
              </Select>}
              {!existing && <Field label="캐릭터 이름"><TextInput value={displayName} disabled={saving} placeholder="이름 입력"
                onChange={e => update({ name: e.target.value })} /></Field>}
              <Button type="submit" variant="primary" disabled={!valid || !selected.length || !displayName.trim() || saving}>
                {saving ? "등록 중…" : existing ? `${selected.length}장 추가` : suggested ? `확인 후 ${selected.length}장 등록` : `${selected.length}장으로 등록`}
              </Button>
            </form>
            <small>{!valid ? (selected.length > 200 ? "한 번에 최대 200장까지 등록할 수 있어요." : "각 묶음에서 한 장 이상 선택하거나 함께 등록할 묶음을 해제해 주세요.") :
              existing ? `기존 캐릭터 ‘${existing.name}’에 선택한 이미지만 추가해요.` :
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
