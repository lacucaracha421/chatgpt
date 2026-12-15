import { SeriesPicker } from "../SeriesPicker";
import { RegistrationScope } from "../RegistrationScope";
import { BusyLabel } from "../../shared/ui/BusyLabel";
import { AssetImage } from "../../privacy/AssetImage";
import { useHorizontalWheel } from "../../shared/ui/useHorizontalWheel";
import { useEffect, useRef, useState } from "react";
import { assetUrl, thumbnailUrl } from "../../assets/mediaUrl";
import { commandErrorMessage } from "../../library/errorMessage";
import { Button } from "../../shared/ui/Button";
import { Badge } from "../../shared/ui/Badge";
import { Checkbox } from "../../shared/ui/Checkbox";
import { Dialog } from "../../shared/ui/Dialog";
import { Select } from "../../shared/ui/Select";
import { Skeleton } from "../../shared/ui/Skeleton";
import { Field, TextInput } from "../../shared/ui/TextInput";
import type { CharacterGroup } from "../hubApi";
import { folderPath, suggestionName, type Suggestion, type SuggestionApi, type SuggestionContext, type SuggestionDetail, type SuggestionImage, type SuggestionResult } from "./client";

export function SuggestionDialog({ suggestion, mode, privacyMode, api, onClose, onSaved }: {
  suggestion: Suggestion; mode: "register" | "merge"; privacyMode: boolean; api: SuggestionApi;
  onClose(): void; onSaved(result: SuggestionResult): void;
}) {
  const stripWheel = useHorizontalWheel();
  const [context, setContext] = useState<SuggestionContext | null>(null);
  const [chooseSeries, setChooseSeries] = useState(false);
  const [detailSeries, setDetailSeries] = useState<string | null>(null);
  const [name, setName] = useState(suggestionName(suggestion.tag));
  const [seriesId, setSeriesId] = useState(suggestion.seriesId ?? "");
  const [targetId, setTargetId] = useState("");
  const [query, setQuery] = useState("");
  const [groups, setGroups] = useState<CharacterGroup[]>([]);
  const [groupId, setGroupId] = useState("");
  const [detail, setDetail] = useState<SuggestionDetail | null>(null);
  const [references, setReferences] = useState<string[]>([]);
  const [previewId, setPreviewId] = useState<string | null>(null);
  const [includeOutside, setIncludeOutside] = useState(false);
  const [linkTag, setLinkTag] = useState(true);
  const [previewPending, setPreviewPending] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [retry, setRetry] = useState(0);
  const saving = useRef(false);
  const target = context?.targets.find(item => item.id === targetId);
  const seriesEntry = context?.folders.find(entry => entry.id === seriesId);
  useEffect(() => { if (mode === "register" && seriesEntry?.isContainer) setChooseSeries(true); }, [mode, seriesEntry?.id, seriesEntry?.isContainer]);
  const chosenSeries = mode === "merge" ? target?.seriesClassificationId ?? null : seriesId || null;
  useEffect(() => {
    let live = true;
    void api.context().then(value => { if (live) setContext(value); }, reason => {
      if (live) setError(commandErrorMessage(reason, "폴더와 캐릭터를 불러오지 못했습니다."));
    });
    return () => { live = false; };
  }, [api, retry]);
  useEffect(() => {
    let live = true;
    setPreviewId(null); setGroupId(""); setError(null);
    if (!chosenSeries || seriesEntry?.isContainer) return;
    void Promise.all([api.detail(suggestion.tag, chosenSeries), mode === "register" ? api.groups(chosenSeries) : Promise.resolve([])]).then(([value, nextGroups]) => {
      if (!live) return;
      setIncludeOutside(false); setDetail(value); setDetailSeries(chosenSeries); setGroups(nextGroups); setReferences(mode === "register" ? value.referenceIds : []);
    }, reason => { if (live) setError(commandErrorMessage(reason, "제안을 불러오지 못했습니다.")); });
    return () => { live = false; };
  }, [api, suggestion.tag, chosenSeries, mode, retry, seriesEntry?.isContainer]);

  const candidateImages = detail?.images.filter(image => !references.includes(image.assetId) && (includeOutside || image.insideSeries)) ?? [];
  const candidateCount = candidateImages.length;
  // Every suggested image can be a reference; those outside the series folder move in on saving.
  const choosableImages = [...(detail?.images ?? []).filter(i => includeOutside || i.insideSeries)].sort((a, b) =>
    Number(b.insideSeries) - Number(a.insideSeries) || Number(b.solo) - Number(a.solo) || b.pixaiScore - a.pixaiScore || a.assetId.localeCompare(b.assetId));
  const replacements = choosableImages.filter(image => !references.includes(image.assetId));
  const movingIn = references.filter(id => detail?.images.some(image => image.assetId === id && !image.insideSeries)).length;
  const preview = choosableImages.find(image => image.assetId === previewId);
  const movePreview = (delta: number) => {
    const index = choosableImages.findIndex(image => image.assetId === previewId);
    setPreviewId(choosableImages[(index + delta + choosableImages.length) % choosableImages.length].assetId);
  };
  const toggleReference = (image: SuggestionImage) => {
    if (busy || previewPending) return;
    setReferences(ids => ids.includes(image.assetId) ? ids.filter(id => id !== image.assetId) : ids.length < 8 ? [...ids, image.assetId] : ids);
  };
  async function save() {
    if (!detail || saving.current) return;
    saving.current = true; setBusy(true); setError(null);
    try {
      const result = mode === "register" ? await api.register({
        tag: suggestion.tag, seriesId, displayName: name.trim(), previewToken: detail.previewToken,
        referenceIds: references, excludedAssetIds: [], includeOutside, linkTag,
        groupId: groupId || null, expectedGroupRevision: groups.find(group => group.id === groupId)?.revision ?? null,
      }) : target ? await api.merge({ tag: suggestion.tag, targetId: target.id, expectedFingerprint: target.fingerprint, previewToken: detail.previewToken, linkTag }) : null;
      if (result) onSaved(result);
    } catch (reason) { setError(commandErrorMessage(reason, "저장 실패 · 목록 새로고침 후 재확인 필요")); }
    finally { saving.current = false; setBusy(false); }
  }
  const selectDisabled = busy || previewPending || !context;
  return <Dialog open title={mode === "register" ? "새 캐릭터 등록" : "같은 캐릭터 고르기"} variant={mode === "register" ? "workspace" : "medium"} onClose={() => { if (previewId) setPreviewId(null); else if (!busy && !previewPending) onClose(); }}>
    <div className="character-suggestion-dialog">
      <div className="character-suggestion-dialog__content" inert={preview ? true : undefined}>
      <header className="character-suggestion-dialog__head">
        <h2>{mode === "register" ? "새 캐릭터 등록" : "같은 캐릭터 고르기"}</h2>
        <p className="character-suggestion-tag">제안에서 · {suggestion.tag}</p>
      </header>
      <div className={mode === "register" ? "character-suggestion-dialog__columns" : "character-suggestion-dialog__merge"}>
        <div className="character-suggestion-dialog__settings">
          {mode === "register" ? <>
            <Field label="이름"><TextInput value={name} disabled={busy || previewPending} onChange={event => setName(event.target.value)} /></Field>
            <small>이름 변경 시 태그 연결 유지</small>
            <Select label="시리즈 폴더" value={seriesId} disabled={selectDisabled} onChange={event => setSeriesId(event.target.value)}>
              <option value="">폴더 선택</option>
              {context?.folders.map(folder => <option key={folder.id} value={folder.id}>{folderPath(folder.id, context.folders)}</option>)}
            </Select>
            <Select label="그룹" value={groupId} disabled={busy || previewPending || !detail} onChange={event => setGroupId(event.target.value)}>
              <option value="">없음</option>{groups.map(group => <option key={group.id} value={group.id}>{group.name}</option>)}
            </Select>
            <Checkbox checked={includeOutside} disabled={busy || previewPending} onChange={event => {
              setIncludeOutside(event.target.checked);
              if (!event.target.checked) setReferences(ids => ids.filter(id => detail?.images.some(i => i.assetId === id && i.insideSeries)));
            }}>시리즈 폴더 밖 이미지도 후보로</Checkbox>
          </> : <>
            <Field label="캐릭터 찾기"><TextInput value={query} disabled={busy || previewPending} onChange={event => setQuery(event.target.value)} /></Field>
            <div className="character-suggestion-targets" role="radiogroup" aria-label="합칠 캐릭터">
              {context?.targets.filter(item => item.seriesClassificationId && item.displayName.toLocaleLowerCase().includes(query.toLocaleLowerCase()))
                .sort((a, b) => Number(b.seriesClassificationId === suggestion.seriesId) - Number(a.seriesClassificationId === suggestion.seriesId))
                .map(item => <label key={item.id}><input type="radio" name="suggestion-target" checked={targetId === item.id} disabled={busy || previewPending} onChange={() => setTargetId(item.id)} />
                  <span>{item.displayName}<small>{folderPath(item.seriesClassificationId!, context.folders)}</small></span>
                </label>)}
            </div>
          </>}
          <Checkbox checked={linkTag} disabled={busy || previewPending} onChange={event => setLinkTag(event.target.checked)}>{mode === "register" ? "태그를 이 캐릭터에 연결" : "이 태그를 선택한 캐릭터로 기억"}</Checkbox>
          {!linkTag && <small>미연결 시 이 태그 재제안 가능</small>}
          <p className="character-suggestion-note">{mode === "register" ? "시리즈 폴더 안의 단독 이미지 우선 선택" : "후보는 확인 목록에 추가 · 즉시 확정 안 함"}</p>
        </div>
        {mode === "register" && <div className="character-suggestion-dialog__images" inert={detailSeries !== chosenSeries || previewPending ? true : undefined}>
          {!chosenSeries && <p>레퍼런스를 고를 시리즈 폴더 선택 필요</p>}
          {chosenSeries && !detail && !error && <Skeleton className="character-suggestion-references-skeleton" label="이미지 불러오는 중" />}
          {detail && <>
            <h3>레퍼런스 {references.length}<small>단독 우선 · 최대 8장</small></h3>
            <div ref={stripWheel} className="character-suggestion-references" role="group" aria-label="레퍼런스">
              {Array.from({ length: 8 }, (_, index) => {
                const id = references[index];
                const image = detail.images.find(item => item.assetId === id);
                return image ? <ImageChoice key={id} image={image} privacyMode={privacyMode} selected index={index + 1} disabled={busy || previewPending} onClick={() => setPreviewId(id)} />
                  : <div key={`empty-${index}`} className="character-suggestion-reference-empty" aria-label={`빈 레퍼런스 슬롯 ${index + 1}`}><span>{index + 1}</span></div>;
              })}
            </div>
            {references.length < 5 && <p className="character-suggestion-warning">레퍼런스 5장 미만 · 수동 모드 시작</p>}
            {movingIn > 0 && <p className="character-suggestion-note">외부 레퍼런스 {movingIn}장 · 등록 시 시리즈 폴더로 이동</p>}
            <h3>레퍼런스 바꾸기<small>눌러서 크게 보기 · 단독 우선</small></h3>
            <div className="character-suggestion-replacements" role="group" aria-label="레퍼런스 바꾸기">
              {replacements.map(image => <ImageChoice key={image.assetId} image={image} privacyMode={privacyMode} disabled={busy || previewPending} onClick={() => setPreviewId(image.assetId)} />)}
              {!replacements.length && <p className="character-suggestion-tag">교체 가능한 레퍼런스 없음</p>}
            </div>
            <p className="character-suggestion-candidate-summary">확인 대상 {candidateCount}장 · 태그·인식 모두 일치 시 자동 확정, 나머지 확인 목록 이동</p>
          </>}
        </div>}
      </div>
      {error && <p role="alert">{error} <Button size="sm" disabled={busy || previewPending} onClick={() => setRetry(value => value + 1)}>다시 시도</Button></p>}
      <RegistrationScope onPendingChange={setPreviewPending} loadPreview={api.previewRegistration} request={{ seriesId: chosenSeries ?? "", mode: mode === "register" ? "suggestion" : "manual", referenceIds: references }} entries={context?.folders ?? []} onSeriesSelected={entry => { setContext(current => current ? { ...current, folders: [...current.folders.filter(folder => folder.id !== entry.id), entry] } : current); setSeriesId(entry.id); }}>
      {(guard, pending) => <div className="character-suggestion-dialog__footer">
        <p>{mode === "register" ? <>{name || "캐릭터"} 등록 · 레퍼런스 {references.length}장 · 확인 {candidateCount}장</> : <>{target?.displayName ?? "캐릭터"}에 최대 {detail?.images.length ?? 0}장 확인 추가 · 기존 레퍼런스·판단 유지</>}</p>
        <Button variant="ghost" disabled={busy || previewPending} onClick={onClose}>취소</Button>
        <Button variant="primary" disabled={busy || previewPending || pending || !detail || detailSeries !== chosenSeries || !context || (mode === "register" ? !name.trim() || !seriesId : !target)} onClick={() => mode === "register" ? guard(save) : void save()}><BusyLabel busy={!!(busy)} idle={mode === "register" ? "캐릭터 만들기" : "선택한 캐릭터에 합치기"}>저장 중…</BusyLabel></Button>
      </div>}
      </RegistrationScope>
      {chooseSeries && seriesEntry && <SeriesPicker parent={seriesEntry} entries={context?.folders ?? []} onClose={() => { setChooseSeries(false); setSeriesId(""); }} onSelected={entry => { setContext(current => current ? { ...current, folders: [...current.folders.filter(folder => folder.id !== entry.id), entry] } : current); setSeriesId(entry.id); setChooseSeries(false); }} />}
      </div>
      {preview && <ImagePreview image={preview} privacyMode={privacyMode} selected={references.includes(preview.assetId)}
        canAdd={references.length < 8} onMove={movePreview} onToggle={() => toggleReference(preview)} onClose={() => setPreviewId(null)} />}
    </div>
  </Dialog>;
}

function ImageChoice({ image, privacyMode, selected = false, index, disabled, onClick }: {
  image: SuggestionImage; privacyMode: boolean; selected?: boolean; index?: number; disabled: boolean; onClick(): void;
}) {
  const strong = image.pixaiScore >= .85;
  return <button type="button" className={`character-suggestion-image${selected ? " character-suggestion-image--selected" : ""}`} disabled={disabled} aria-pressed={selected} aria-label={`${image.assetId} 크게 보기`} onClick={onClick}>
    {!privacyMode && <AssetImage draggable={false} src={thumbnailUrl(image.assetId)} alt="" loading="lazy" />}
    {index && <b>{index}</b>}{image.solo && <span className="character-suggestion-image__solo">단독</span>}{!image.insideSeries && <span className="character-suggestion-image__outside">밖</span>}
    <Badge variant="scrim" className="character-suggestion-image__score" title={`PixAI ${image.pixaiScore.toFixed(3)}`}>{strong ? "확실" : "불확실"}</Badge>
  </button>;
}

function ImagePreview({ image, privacyMode, selected, canAdd, onMove, onToggle, onClose }: {
  image: SuggestionImage; privacyMode: boolean; selected: boolean; canAdd: boolean;
  onMove(delta: number): void; onToggle(): void; onClose(): void;
}) {
  const surface = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    surface.current?.focus();
    return () => {
      // A reference toggle can move the opener to the other strip.
      const button = Array.from(document.querySelectorAll<HTMLButtonElement>(".character-suggestion-image"))
        .find(item => item.getAttribute("aria-label") === opener?.getAttribute("aria-label"));
      (opener?.isConnected ? opener : button)?.focus();
    };
  }, []);
  return <div ref={surface} className="character-suggestion-preview" role="dialog" aria-modal="true" aria-label="레퍼런스 크게 보기" tabIndex={-1}
    onKeyDown={event => {
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault(); event.stopPropagation(); onMove(event.key === "ArrowLeft" ? -1 : 1);
      } else if (event.key === "Tab") {
        const buttons = Array.from(surface.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? []);
        const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
        event.preventDefault();
        const next = index < 0 ? (event.shiftKey ? buttons.length - 1 : 0) : (index + (event.shiftKey ? -1 : 1) + buttons.length) % buttons.length;
        buttons[next]?.focus();
      }
    }}>
    <div className="character-suggestion-preview__image">
      {privacyMode ? <span>프라이버시 모드</span> : <AssetImage src={assetUrl(image.assetId)} alt="레퍼런스 미리보기" />}
    </div>
    <div className="character-suggestion-preview__controls">
      <Button aria-label="이전 이미지" onClick={() => onMove(-1)}>←</Button>
      <span>{image.solo && "단독 · "}<Badge title={`PixAI ${image.pixaiScore.toFixed(2)}`}>{image.pixaiScore >= .85 ? "확실" : "불확실"}</Badge></span>
      <Button aria-label="다음 이미지" onClick={() => onMove(1)}>→</Button>
      <Button disabled={!selected && !canAdd} onClick={onToggle}>{selected ? "레퍼런스에서 제거" : "레퍼런스로"}</Button>
      <Button onClick={onClose}>미리보기 닫기</Button>
    </div>
  </div>;
}
