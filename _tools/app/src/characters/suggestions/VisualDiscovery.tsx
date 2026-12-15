import { invoke } from "@tauri-apps/api/core";
import { CheckIcon, MagnifyingGlassPlusIcon } from "@heroicons/react/24/outline";
import { useEffect, useMemo, useRef, useState } from "react";
import { assetUrl, thumbnailUrl } from "../../assets/mediaUrl";
import { commandErrorMessage } from "../../library/errorMessage";
import { AssetImage } from "../../privacy/AssetImage";
import { AnchoredPanel } from "../../shared/ui/AnchoredPanel";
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

import { groupKey, signature, unify, pair, matchTarget, type Example, type Group, type Inbox, type Result, type Destination } from "./unifiedDiscovery";
import type { SuggestionApi, IgnoredTag } from "./client";

// Mix central examples first so each appearance can contribute to the eight reference slots.
function interleave(groups: Example[][]) {
  const images: Example[] = [];
  for (let i = 0; groups.some(row => row.length > i); i++) {
    for (const row of groups) if (row[i] && !images.some(image => image.assetId === row[i].assetId)) images.push(row[i]);
  }
  return images;
}
type Draft = { name?: string; added: string[]; showAll: boolean; destination?: string; remember?: boolean; groupId?: string };
const toggle = (items: string[], id: string) => items.includes(id) ? items.filter(x => x !== id) : [...items, id];
const empty: Inbox = { seeds: [], targets: [], decided: [] };
function readLater(key: string): string[] {
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "[]");
    if (Array.isArray(saved)) return saved.filter(item => typeof item === "string");
  } catch { /* Device storage is optional. */ }
  return [];
}

function DiscoverySettings({ remember, saving, onChange }: {
  remember: boolean; saving: boolean; onChange(value: boolean): void;
}) {
  const [open, setOpen] = useState(false);
  return <AnchoredPanel open={open} onOpenChange={setOpen} title="세부 설정"
    trigger={<Button size="sm" variant="ghost" disabled={saving}>세부 설정</Button>}>
    <Checkbox checked={remember} disabled={saving} onChange={event => onChange(event.target.checked)}>
      이 이름으로 다음에도 찾기
    </Checkbox>
  </AnchoredPanel>;
}

export function VisualDiscovery({ onSaved, api, active = true, scope = "", onCount, ignored = [], onIgnore, onRestore }: {
  onSaved(): void; api?: SuggestionApi; active?: boolean; scope?: string; onCount?(n: number): void;
  ignored?: IgnoredTag[]; onIgnore?(tag: string): void; onRestore?(): void;
}) {
  const storage = "lakomics.discovery.later.v1." + scope;
  const [later, setLater] = useState(() => readLater(storage));
  const [deferred, setDeferred] = useState(false);
  const [inbox, setInbox] = useState<Inbox>();
  const [scan, setScan] = useState<Result>({ groups: [] });
  const [reading, setReading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [current, setCurrent] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [selectionEdits, setSelectionEdits] = useState<Record<string, boolean>>({});
  const [expanded, setExpanded] = useState("");
  const [preview, setPreview] = useState("");
  const [saved, setSaved] = useState<Destination[]>([]);
  const [done, setDone] = useState<string[]>([]);
  const [folders, setFolders] = useState<Awaited<ReturnType<SuggestionApi["groups"]>>>([]);
  const [round, setRound] = useState(0);
  const [started, setStarted] = useState(active);
  useEffect(() => { if (active) setStarted(true); }, [active]);
  useEffect(() => {
    if (!started) return;
    let live = true;
    const timer = setTimeout(async () => {
      setReading(true);
      setError("");
      try {
        const fast = api ? await invoke<Inbox>("discovery_inbox") : empty;
        if (!live) return;
        setInbox(fast);
        let found: Result;
        try { found = await invoke<Result>("discover_characters", { withNames: true }); }
        catch {
          if (!live) return;
          found = await invoke<Result>("discover_characters", { withNames: false });
          if (live) setError("이름 비교를 마치지 못해 태그와 외형으로 찾은 제안만 보여요.");
        }
        if (live) setScan(found);
      } catch (reason) {
        if (live) setError(commandErrorMessage(reason, "제안을 모두 불러오지 못했어요."));
      } finally { if (live) setReading(false); }
    }, 0);
    return () => { live = false; clearTimeout(timer); };
  }, [started, api, round]);

  // Restoring an ignored name can bring back seeds absent from the initial query.
  const previousIgnored = useRef(ignored);
  useEffect(() => {
    const restored = previousIgnored.current.some(old => !ignored.some(i => i.tag === old.tag));
    previousIgnored.current = ignored;
    if (!restored || !inbox || !api) return;
    let live = true;
    void invoke<Inbox>("discovery_inbox").then(value => { if (live) setInbox(value); },
      reason => { if (live) setError(commandErrorMessage(reason, "되돌린 제안을 불러오지 못했어요.")); });
    return () => { live = false; };
  }, [ignored, inbox, api]);

  const decisions = useMemo(() => new Set(inbox?.decided.map(([a,t]) => pair(a,t))), [inbox]);
  const all = useMemo(() => unify(inbox ?? empty, scan, decisions), [inbox, scan, decisions]);
  const destinations = useMemo(() => [...saved, ...(scan.targets ?? inbox?.targets ?? []).filter(t => !saved.some(s => s.id === t.id))], [inbox, scan, saved]);
  const [pinned, setPinned] = useState<Group>();
  const itemRef = useRef<HTMLButtonElement>(null);
  const pages = useMemo(() => {
    const postponed = new Set(later);
    const ready: Group[] = [], held: Group[] = [];
    for (const g of all) {
      if (done.includes(groupKey(g)) || (g.nameTag && (ignored.some(i => i.tag === g.nameTag) || saved.some(t => t.tags.includes(g.nameTag!))))) continue;
      const heldOpen = deferred && pinned && groupKey(pinned) === groupKey(g);
      (heldOpen || g.later || postponed.has(signature(g)) ? held : ready).push(g);
    }
    return [ready, held];
  }, [all, later, done, ignored, saved, deferred, pinned]);
  const [ready, held] = pages;
  useEffect(() => { if (inbox) onCount?.(ready.length); }, [onCount, inbox, ready.length]);
  const groups = deferred ? held : ready;
  // Keep the selection stable when a slower pass arrives. Never check newly arrived
  // images under a user who is already editing or about to press Register.
  const group = groups.find(g => groupKey(g) === current) ?? groups[0];
  const key = group ? groupKey(group) : "";
  useEffect(() => {
    if (group && current !== key) setCurrent(key);
    if (group && reading && (!pinned || groupKey(pinned) !== key)) setPinned(group);
  }, [key, group, current, reading, pinned]);
  useEffect(() => {
    if (active) itemRef.current?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [key, active, groups.length]);
  const draft: Draft = drafts[key] ?? { added: [], showAll: true };
  const siblings = groups.filter(g => g.seriesId === group?.seriesId && g !== group &&
    !g.images.some(i => group.images.some(j => j.assetId === i.assetId)));
  const ranks = new Map(group?.nearest.map((n, i) => [n, i]));
  siblings.sort((a,b) => (ranks.get(a.seriesIndex) ?? Infinity) - (ranks.get(b.seriesIndex) ?? Infinity));
  const suggestions = siblings.filter(g => (ranks.get(g.seriesIndex) ?? Infinity) < (group?.strong ?? 0) && !(g.nameTag && group?.nameTag));
  const added = siblings.filter(g => draft.added.includes(groupKey(g)));
  const combined = group ? [group, ...added] : [];
  const reviewIds = new Set(combined.flatMap(g => g.reviewIds ?? []));
  const extraIds = new Set(combined.flatMap(g => g.extraIds ?? []));
  if (pinned && group && groupKey(pinned) === key) {
    for (const i of group.images) if (!pinned.images.some(p => p.assetId === i.assetId)) reviewIds.add(i.assetId);
  }
  const omitted = (g: Group, id: string) => selectionEdits[pair(id, groupKey(g))] ?? reviewIds.has(id);
  const visible = interleave(combined.map(g => g.images));
  const checked = combined.map(g => g.images.filter(i => !omitted(g,i.assetId)));
  const selection = interleave(checked);
  const next = groups.slice(groups.indexOf(group) + 1).find(g => !combined.includes(g));
  const { hint, retry, resetHints } = useDiscoveryHint(
    active && !group?.nameTag && selection.length <= 200 ? selection : [],
    next && !next.nameTag ? next.images.filter(image => !omitted(next, image.assetId)) : [],
  );
  const seriesId = group?.seriesId;
  useEffect(() => {
    let live = true;
    setFolders([]);
    if (api && seriesId) void api.groups(seriesId).then(value => { if (live) setFolders(value); },
      () => { if (live) setError("그룹을 불러오지 못했어요."); });
    return () => { live = false; };
  }, [api, seriesId]);
  const targets = destinations.filter(t => t.seriesId === seriesId).sort((a,b) => a.name.localeCompare(b.name,"ko"));
  const tag = group?.nameTag ?? hint?.tag;
  const proposed = group?.nameTag ? suggestionName(group.nameTag) : hint?.name ?? "";
  const suggestedTarget = matchTarget(targets, tag, proposed);
  const destinationId = draft.destination ?? (draft.name === undefined ? suggestedTarget?.id : undefined);
  const existing = targets.find(t => t.id === destinationId);
  const blocked = (id: string) => !!existing && decisions.has(pair(id,existing.id));
  const selected = selection.filter(i => !blocked(i.assetId));
  const valid = selected.length <= 200 && checked.every(row => row.some(i => !blocked(i.assetId)));
  const displayName = existing?.name ?? draft.name ?? proposed;
  const suggested = draft.name === undefined && !!proposed;
  const canRemember = !!tag && !destinations.some(t => t.tags.includes(tag));
  const remember = canRemember && (draft.remember ?? true);
  function groupLabel(g: Group) {
    if (!g.nameTag) return g.seriesName;
    const name = suggestionName(g.nameTag);
    return matchTarget(destinations.filter(t => t.seriesId === g.seriesId),g.nameTag,name)?.name ?? name;
  }
  const showAll = draft.showAll || !suggestions.length;
  const options = showAll ? siblings : siblings.filter(g => suggestions.includes(g) || added.includes(g));
  function update(change: Partial<Draft>) {
    setDrafts(previous => ({ ...previous, [key]: { ...draft, ...change } }));
  }
  function choose(g?: Group) {
    if (pinned && group && key === groupKey(pinned)) {
      setSelectionEdits(prev => ({ ...Object.fromEntries([...reviewIds].map(id => [pair(id, key), true])), ...prev }));
    }
    setPinned(reading ? g : undefined);
    setCurrent(g ? groupKey(g) : "");
    setError(""); setNotice("");
  }
  function postpone() {
    const updated = toggle(later, signature(group));
    try { localStorage.setItem(storage, JSON.stringify(updated)); } catch { /* Session only. */ }
    setLater(updated);
    choose(next);
  }
  function reload() {
    resetHints(); choose(); setDrafts({}); setSelectionEdits({}); setSaved([]); setDone([]);
    setScan({ groups: [] }); setInbox(undefined); setRound(r => r + 1);
  }
  async function register() {
    if (!group || saving || !valid || !selected.length || !displayName.trim()) return;
    setSaving(true); setError(""); setNotice("");
    try {
      const target = await invoke<CharacterTarget>("register_discovery", { request: {
        seriesId: group.seriesId, displayName: displayName.trim(), images: selected,
        ...(!existing && draft.groupId && { groupId: draft.groupId }),
        ...(existing && { existing: { id: existing.id, revision: existing.revision } }),
        ...(remember && { linkTag: tag }),
      } });
      const tags = [...(existing?.tags ?? [])];
      if (remember && tag) tags.push(tag);
      const saved = { id: target.id, seriesId: group.seriesId, name: target.displayName, revision: target.revision, tags };
      setSaved(list => [saved, ...list.filter(t => t.id !== saved.id)]);
      setDone(list => [...list, ...combined.map(groupKey)]);
      choose(next);
      setNotice(target.displayName + " · " + selected.length + "장 등록 완료");
      window.dispatchEvent(new Event(CHARACTER_SUGGESTIONS_CHANGED_EVENT));
      onSaved();
    } catch (reason) {
      setError(commandErrorMessage(reason, "등록하지 못했어요. 이미지를 확인해 주세요."));
    } finally { setSaving(false); }
  }
  return <>
      <div className="visual-discovery">
        <div className="visual-discovery__bar">
          <Button size="sm" variant={!deferred ? "primary" : "ghost"} aria-pressed={!deferred} disabled={saving}
            onClick={() => { setDeferred(false); choose(ready[0]); }}>추천 {ready.length}</Button>
          <Button size="sm" variant={deferred ? "primary" : "ghost"} aria-pressed={deferred} disabled={saving}
            onClick={() => { setDeferred(true); choose(held[0]); }}>보류 {held.length}</Button>
          <span role="status">{notice || (reading ? "추가 제안 찾는 중…" : "")}</span>
          {onRestore && <Button size="sm" variant="ghost" disabled={saving} onClick={onRestore}>무시 목록 {ignored.length}</Button>}
          <Button size="sm" variant="ghost" disabled={reading || saving} onClick={reload}>다시 찾기</Button>
        </div>
        {error && <p role="alert">{error}</p>}
        {!!scan.skipped && <small>이미지 {scan.skipped}장의 이름을 읽지 못했어요.</small>}
        {!reading && inbox && !group && <p>{deferred ? "보류한 제안이 없어요." : "추천을 모두 확인했어요."}</p>}
        {inbox && group && <div className="visual-discovery__workspace">
          <div className="visual-discovery__list" aria-label="캐릭터 제안">
            {groups.map((g, i) => <button type="button" key={groupKey(g)}
              ref={g === group ? itemRef : undefined}
              aria-label={`${g.seriesName} ${g.images.length}장 · ${i + 1}번째 묶음`}
              aria-pressed={g === group} disabled={saving} onClick={() => { choose(g); }}>
              <AssetImage loading="lazy" src={thumbnailUrl(g.images[0].assetId)} alt="" />
              <span>{groupLabel(g)}{g.nameTag && <small>{g.seriesName}</small>}</span>
              <small>{added.includes(g) ? "함께 등록" : g.images.length + "장"}</small>
            </button>)}
          </div>
          <div className="visual-discovery__detail">
            <div className="visual-discovery__heading">
              <h3>{group.nameTag && groupLabel(group) + " · "}{group.seriesName} · {selected.length} / {visible.length}장</h3>
              {canRemember && <DiscoverySettings key={key} remember={remember} saving={saving}
                onChange={value => update({ remember: value })} />}
              {!!siblings.length && !!group.nameTag && <Button size="sm" variant="quiet" disabled={saving} aria-expanded={expanded === key}
                onClick={() => setExpanded(expanded === key ? "" : key)}>{expanded === key ? "접기" : added.length ? "함께 등록 " + added.length : "묶음 합치기"}</Button>}
            {(!deferred || later.includes(signature(group))) && <Button size="sm" variant="quiet" disabled={saving} onClick={postpone}>{deferred ? "추천으로" : "보류하기"}</Button>}
            {onIgnore && group.nameTag && <Button size="sm" variant="ghost" disabled={saving} onClick={() => onIgnore(group.nameTag!)}>이 이름 무시</Button>}
            </div>
            {siblings.length > 0 && (!group.nameTag || expanded === key) && <div className="visual-discovery__combine">
              <div>
                <strong>{showAll ? group.nameTag ? "같은 작품" : "같은 작품 · 닮은 순" : "추천 묶음"}</strong>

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
                    <AssetImage loading="lazy" src={thumbnailUrl(g.images[0].assetId)} alt="" />
                    <span>{chosen ? "✓ 선택" : suggestions.includes(g) ? "외형 추천" : "추가"} · {g.images.length}장</span>
                  </button>;
                })}
              </div>
            </div>}
            <div className="visual-discovery__images" key={key}>
              {visible.map(({ assetId }, i) => {
                const owner = combined.find(g => g.images.some(i => i.assetId === assetId))!;
                const unchecked = blocked(assetId) || omitted(owner, assetId);
                return <div key={assetId}>
                  <button type="button" aria-label={`${i + 1}번째 이미지 선택`} aria-pressed={!unchecked}
                    disabled={saving || blocked(assetId)} onClick={() => setSelectionEdits(previous => ({ ...previous, [pair(assetId, groupKey(owner))]: !unchecked }))}>
                    <AssetImage loading="lazy" src={thumbnailUrl(assetId)} alt="" />
                    {(reviewIds.has(assetId) || extraIds.has(assetId)) && <span className="visual-discovery__mark">
                      {reviewIds.has(assetId) ? "확인 필요" : "이름 일치"}
                    </span>}
                    {!unchecked && <CheckIcon />}
                  </button>
                  <Button type="button" size="icon" aria-label={`${i + 1}번째 이미지 확대`} onClick={() => setPreview(assetId)}><MagnifyingGlassPlusIcon /></Button>
                </div>;
              })}
            </div>
            {valid && !group.nameTag && <DiscoveryHint hint={hint && suggestedTarget ? { ...hint, name: suggestedTarget.name, registered: true } : hint}
              retry={retry} count={selected.length} series={group.seriesName} />}
            <form onKeyDown={event => {
              if (event.key === "Enter" && (event.repeat || event.nativeEvent.isComposing)) event.preventDefault();
            }} onSubmit={event => { event.preventDefault(); void register(); }}>
              {targets.length > 0 && <Select label="등록 대상" value={existing?.id ?? ""} disabled={saving}
                onChange={e => update({ destination: e.target.value })}>
                <option value="">새 캐릭터</option>
                {targets.map(t => <option key={t.id} value={t.id}>{t.name}{t.id === suggestedTarget?.id ? " · 추천" : ""}</option>)}
              </Select>}
              {!existing && <Field label="캐릭터 이름"><TextInput value={displayName} disabled={saving} placeholder="이름 입력"
                onChange={e => update({ name: e.target.value })} /></Field>}
              {!existing && folders.length > 0 && <Select label="그룹" value={draft.groupId ?? ""} disabled={saving}
                onChange={e => update({ groupId: e.target.value })}>
                <option value="">그룹 없음</option>
                {folders.map(f => <option key={f.id} value={f.id}>{f.name}</option>)}
              </Select>}
              <Button type="submit" variant="primary" onClick={event => { if (event.detail > 1) event.preventDefault(); }}
                disabled={!valid || !selected.length || !displayName.trim() || saving}>
                {saving ? "등록 중…" : existing ? `${selected.length}장 추가` : suggested ? `확인 후 ${selected.length}장 등록` : `${selected.length}장으로 등록`}
              </Button>
            </form>
            <small>{!valid ? (selected.length > 200 ? "한 번에 최대 200장까지 등록할 수 있어요." : "각 묶음에서 한 장 이상 선택하거나 함께 등록할 묶음을 해제해 주세요.") :
              existing ? `기존 캐릭터 ‘${existing.name}’에 선택한 이미지만 추가해요.` :
              ""}</small>
          </div>
        </div>}
      </div>
      {preview && <Dialog open title="이미지 확대" variant="wide" onClose={() => setPreview("")}>
        <Button onClick={() => setPreview("")}>확대 닫기</Button>
        <AssetImage className="visual-discovery__preview" src={assetUrl(preview)} alt="이미지 확대" />
      </Dialog>}
  </>;
}
