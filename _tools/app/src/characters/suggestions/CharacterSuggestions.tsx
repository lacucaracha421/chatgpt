import { AssetImage } from "../../privacy/AssetImage";
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { useOptionalLibrary } from "../../library/LibraryContext";
import { characterDefinitionRevision, subscribeCharacterDefinitionRevision, RevisionReadCache, seriesDataScope, type SeriesRevisions } from "../seriesMountCache";
import { onFolderPrefetchInvalidated } from "../../assets/folderPrefetch";
import { thumbnailUrl } from "../../assets/mediaUrl";
import { commandErrorMessage } from "../../library/errorMessage";
import { AnchoredPanel } from "../../shared/ui/AnchoredPanel";
import { Badge } from "../../shared/ui/Badge";
import { Button } from "../../shared/ui/Button";
import { Checkbox } from "../../shared/ui/Checkbox";
import { Menu } from "../../shared/ui/Menu";
import { SectionLabel } from "../../shared/ui/SectionLabel";
import { Skeleton } from "../../shared/ui/Skeleton";
import { ChevronDownIcon, ChevronUpIcon, ClockIcon, EllipsisHorizontalIcon, EyeSlashIcon, InformationCircleIcon, LinkIcon } from "@heroicons/react/24/outline";
import { Dialog } from "../../shared/ui/Dialog";
import { Toast } from "../../shared/ui/Toast";
import { useAutoDismiss } from "../../shared/ui/useAutoDismiss";
import { SuggestionDialog } from "./SuggestionDialog";
import { suggestionApi, suggestionName, type IgnoredTag, type Suggestion, type SuggestionApi, type SuggestionResult } from "./client";
import { readSuggestionFilters, writeSuggestionFilters } from "./suggestionFilters";
import { VisualDiscovery } from "./VisualDiscovery";
import "./CharacterSuggestions.css";

// Shared browsing filters: remembered on this device and independent of library data.
const shelfMinimum = 5;
let filters = readSuggestionFilters();
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; };
const snapshot = () => filters;
const setFilters = (next: typeof filters) => { filters = next; writeSuggestionFilters(next); listeners.forEach(listener => listener()); };

const suggestionCache = new RevisionReadCache<{ rows: Suggestion[]; ignored: IgnoredTag[] }>();
const suggestionSeriesRevisions = new WeakMap<object, Map<string, string>>();
onFolderPrefetchInvalidated(() => suggestionCache.clear());
export function prefetchCharacterSuggestions(version: number, scope: string, api: SuggestionApi = suggestionApi, seriesRevisions?: SeriesRevisions) {
  let seen = suggestionSeriesRevisions.get(api);
  if (!seen) suggestionSeriesRevisions.set(api, seen = new Map());
  const key = JSON.stringify([scope, shelfMinimum]);
  const analysis = seriesRevisions && JSON.stringify(Object.entries(seriesRevisions).sort(([a], [b]) => a.localeCompare(b)));
  const stale = analysis !== undefined && seen.has(key) && seen.get(key) !== analysis;
  if (analysis !== undefined) seen.set(key, analysis);
  const read = stale ? suggestionCache.refresh.bind(suggestionCache) : suggestionCache.read.bind(suggestionCache);
  return read(api, scope, version, String(shelfMinimum), async () => {
    const [rows, ignored] = await Promise.all([api.list(shelfMinimum), api.ignored()]);
    return { rows, ignored };
  });
}

export function useCharacterSuggestions(version: number, api: SuggestionApi = suggestionApi, seriesRevisions?: SeriesRevisions) {
  const currentFilters = useSyncExternalStore(subscribe, snapshot);
  const library = useOptionalLibrary();
  const dataScope = seriesDataScope(library?.gateway, library?.library?.root);
  const definitionVersion = useSyncExternalStore(subscribeCharacterDefinitionRevision, () => characterDefinitionRevision(library?.gateway, dataScope, version));
  const revision = useSyncExternalStore(suggestionCache.subscribe, () => suggestionCache.generation(api, dataScope));
  const analysisRevision = seriesRevisions && JSON.stringify(seriesRevisions);
  const currentCached = suggestionCache.peek(api, dataScope, definitionVersion, String(shelfMinimum));
  const cached = currentCached ?? suggestionCache.peekKnown(api, dataScope, String(shelfMinimum));
  const [rows, setRows] = useState<Suggestion[]>([]);
  const [ignored, setIgnored] = useState<IgnoredTag[]>([]);
  const [settledRequest, setSettledRequest] = useState<{ api: SuggestionApi; scope: string; version: number; revision: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const loading = !currentCached && (!settledRequest || settledRequest.api !== api || settledRequest.scope !== dataScope || settledRequest.version !== definitionVersion || settledRequest.revision !== revision);
  // Only the first read for this scope locks the rows; a later refresh (analysis keeps changing the
  // library) keeps the shown rows and their actions usable instead of flickering.
  const firstLoad = loading && !cached && !(settledRequest && settledRequest.api === api && settledRequest.scope === dataScope);
  const [message, setMessage] = useState<string | null>(null);
  const [postponed, setPostponed] = useState<string[]>([]);
  const refresh = useCallback(() => suggestionCache.invalidate(api, dataScope), [api, dataScope]);
  useEffect(() => {
    let live = true;
    setError(null);
    const request = { api, scope: dataScope, version: definitionVersion, revision };
    void prefetchCharacterSuggestions(definitionVersion, dataScope, api, seriesRevisions).then(({ rows: next, ignored: hidden }) => {
      if (live) { setRows(next); setIgnored(hidden); setSettledRequest(request); }
    }, reason => { if (live) { setSettledRequest(request); setError(commandErrorMessage(reason, "새 캐릭터 제안을 불러오지 못했습니다.")); } });
    return () => { live = false; };
  }, [api, dataScope, definitionVersion, revision, analysisRevision]);
  const ignore = async (tag: string, value: boolean) => {
    if (busy) return;
    setBusy(true); setError(null);
    try { await api.ignore(tag, value); setMessage(value ? "제안 무시됨 · 무시 목록에서 되돌리기 가능" : "제안 되돌림"); refresh(); }
    catch (reason) { setError(commandErrorMessage(reason, "무시 설정을 저장하지 못했습니다.")); }
    finally { setBusy(false); }
  };
  useAutoDismiss(message, setMessage);
  const saved = (result: SuggestionResult) => {
    setMessage(result.queuedCount > 0 ? `${result.target.displayName} · ${result.queuedCount.toLocaleString("ko-KR")}장을 확인에 넣었습니다.` : `${result.target.displayName} · 저장했습니다.`);
    refresh();
  };
  return {
    rows: (cached?.rows ?? rows).filter(row => (!currentFilters.insideOnly || row.insideCount > 0) && !postponed.includes(row.tag)),
    ignored: cached?.ignored ?? ignored, loading, firstLoad, busy, error, message, dismissMessage: () => setMessage(null), refresh, ignore, saved, api,
    filters: currentFilters, setFilters,
    postponed, postpone: (tag: string) => setPostponed(tags => [...tags, tag]), clearPostponed: () => setPostponed([]),
  };
}
export type SuggestionState = ReturnType<typeof useCharacterSuggestions>;

export function CharacterSuggestionsOverview({ version, privacyMode, api = suggestionApi, onCount, onSaved, onDiscoverySaved, active = true, inTab = false }: {
  active?: boolean; inTab?: boolean;
  version: number; privacyMode: boolean; api?: SuggestionApi; onCount?: (count: number) => void;
  /** Called after a registration or merge is stored: its images just entered 확인, so the host list must read again. */
  onSaved?: (result: SuggestionResult) => void;
  onDiscoverySaved?: () => void;
}) {
  const state = useCharacterSuggestions(version, api);
  const [collapsed, setCollapsed] = useState(false);
  const [unfiled, setUnfiled] = useState(false);
  const [ignoredOpen, setIgnoredOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [editor, setEditor] = useState<{ suggestion: Suggestion; mode: "register" | "merge" } | null>(null);
  const library = useOptionalLibrary();
  const scope = library?.library?.root ?? "";
  const unified = !privacyMode && !!onDiscoverySaved;
  useEffect(() => { if (!unified) onCount?.(state.rows.length); }, [onCount, state.rows.length, unified]);
  const groups = new Map<string, Suggestion[]>();
  for (const row of state.rows) {
    if (unified && row.seriesId) continue;
    const key = row.seriesId ?? "";
    const group = groups.get(key) ?? []; group.push(row); groups.set(key, group);
  }
  const busy = state.busy || state.firstLoad;
  return <section id="new-character-suggestions" className="character-suggestions" aria-label="새 캐릭터 제안">
    {unified && <VisualDiscovery key={scope} active={active} scope={scope} api={api} onCount={onCount}
      ignored={state.ignored} onIgnore={tag => void state.ignore(tag, true)} onRestore={() => setIgnoredOpen(true)}
      onSaved={() => { state.refresh(); onDiscoverySaved(); }} />}
    {!unified && <header className="character-suggestions__bar">
      <h3>{!inTab && <button type="button" aria-expanded={!collapsed} onClick={() => setCollapsed(value => !value)}><span>새 캐릭터 제안 <span className="numeric">{state.rows.length}</span>명</span>{collapsed ? <ChevronDownIcon aria-hidden="true" /> : <ChevronUpIcon aria-hidden="true" />}</button>}
        <AnchoredPanel open={helpOpen} onOpenChange={setHelpOpen} title="새 캐릭터 제안" trigger={<Button size="icon" variant="ghost" aria-label="새 캐릭터 제안 도움말"><InformationCircleIcon aria-hidden="true" /></Button>}>
          <p>자동 태그에서 감지된 미등록 캐릭터 · 자동 등록 안 함 · 등록 시 해당 이미지를 확인 목록에 추가</p>
        </AnchoredPanel></h3>
      {!collapsed && <>
        <span className="character-suggestions__space" />
        <Checkbox checked={state.filters.insideOnly} onChange={event => state.setFilters({ ...state.filters, insideOnly: event.target.checked })}>시리즈 폴더 안에 있는 것만</Checkbox>
        {state.postponed.length > 0 && <Button size="sm" variant="quiet" onClick={state.clearPostponed}>보류 {state.postponed.length} · 다시 보기</Button>}
        <Button size="sm" variant="quiet" onClick={() => setIgnoredOpen(true)}>무시 목록 <span className="numeric">{state.ignored.length}</span></Button>
      </>}
    </header>}
    {!collapsed && <>
      {!unified && state.firstLoad && <div className="character-suggestion-cards" aria-label="제안 불러오는 중">{[0, 1, 2].map(index => <Skeleton key={index} className="character-suggestion-card-skeleton" label={null} />)}</div>}
      {state.error && <p role="alert">{state.error} <Button size="sm" onClick={state.refresh}>다시 시도</Button></p>}
      {!unified && !state.firstLoad && !state.error && state.rows.length === 0 && <p>조건에 맞는 새 캐릭터 제안 없음</p>}
      {unified && groups.size > 0 && <button type="button" className="character-suggestions__unfiled" aria-expanded={unfiled} onClick={() => setUnfiled(!unfiled)}>시리즈 폴더 없음 · {groups.get("")?.length}명 {unfiled ? "접기" : "보기"}</button>}
      {(!unified || unfiled) && [...groups].map(([key, rows]) => <section key={key} className="character-suggestions__group" aria-label={rows[0].seriesName ?? "시리즈 폴더 없음"}>
        <SectionLabel as="h3" title={rows[0].seriesName ?? "시리즈 폴더 없음"} count={rows.length} unit="명" actions={!key ? <small>등록 시 폴더 선택</small> : undefined} />
        <div className="character-suggestion-cards">
          {rows.map(row => <SuggestionCard key={row.tag} suggestion={row} privacyMode={privacyMode} disabled={busy}
            onRegister={() => setEditor({ suggestion: row, mode: "register" })} onMerge={() => setEditor({ suggestion: row, mode: "merge" })}
            onIgnore={() => void state.ignore(row.tag, true)} onPostpone={() => state.postpone(row.tag)} />)}
        </div>
      </section>)}
    </>}
    {state.message && <Toast onDismiss={() => state.dismissMessage()}>{state.message}</Toast>}
    {ignoredOpen && <Dialog open title="무시한 캐릭터 제안" onClose={() => setIgnoredOpen(false)}>
      <div className="character-suggestion-ignored">
        {!state.ignored.length && <p>무시한 제안 없음</p>}
        {state.ignored.map(row => <div key={row.tag}><span>{suggestionName(row.tag)}<small>{row.tag}</small></span><Button size="sm" disabled={state.busy} onClick={() => void state.ignore(row.tag, false)}>되돌리기</Button></div>)}
      </div>
      {state.error && <p role="alert">{state.error}</p>}
      <Button variant="ghost" onClick={() => setIgnoredOpen(false)}>닫기</Button>
    </Dialog>}
    {editor && <SuggestionDialog {...editor} privacyMode={privacyMode} api={api} onClose={() => setEditor(null)} onSaved={result => { setEditor(null); state.saved(result); onSaved?.(result); }} />}
  </section>;
}

const FOLDER_PICTURES = 3;
/** One sentence from the same counts the row used: folder, then the images found elsewhere. */
export function suggestionFolderSentence(row: Suggestion): string {
  if (!row.seriesId) return "시리즈 폴더 없음";
  const elsewhere = row.imageCount - row.insideCount;
  if (elsewhere <= 0) return `${row.seriesName} 폴더에 ${row.insideCount}장`;
  if (row.insideCount <= 0) return `${row.seriesName} 폴더에는 없고 다른 곳에 ${elsewhere}장`;
  return `${row.seriesName} 폴더에 ${row.insideCount}장, 다른 곳에 ${elsewhere}장`;
}

function SuggestionCard({ suggestion: row, privacyMode, disabled, onRegister, onMerge, onIgnore, onPostpone }: {
  suggestion: Suggestion; privacyMode: boolean; disabled: boolean; onRegister(): void; onMerge(): void; onIgnore(): void; onPostpone(): void;
}) {
  const name = suggestionName(row.tag);
  return <article className="character-suggestion-card" aria-label={name}>
    <div className="character-suggestion-card__media" aria-label="표본 이미지">
      {Array.from({ length: FOLDER_PICTURES }, (_, slot) => {
        const id = row.sampleAssetIds[slot];
        return <span key={slot} className="character-suggestion-card__thumb">
          {!privacyMode && id && <AssetImage loading="lazy" draggable={false} src={thumbnailUrl(id, row.sampleThumbnailRevisions?.[id])} alt="" />}
          {slot === FOLDER_PICTURES - 1 && row.imageCount > FOLDER_PICTURES && <Badge variant="scrim">+{row.imageCount - FOLDER_PICTURES}</Badge>}
        </span>;
      })}
    </div>
    <div className="character-suggestion-card__body">
      <div className="character-suggestion-card__name"><b>{name}</b><span className="numeric">{row.imageCount}장</span></div>
      {row.seriesId && row.insideCount < row.imageCount && <p className="character-suggestion-card__where">{suggestionFolderSentence(row)}</p>}
      <div className="character-suggestion-card__actions">
        <Button disabled={disabled} onClick={onRegister}>캐릭터로 등록</Button>
        <Menu label={`${name} 더 보기`} align="end" disabled={disabled} triggerClassName="ui-button ui-button--quiet character-suggestion-card__more" trigger={<EllipsisHorizontalIcon aria-hidden="true" />} items={[
          { id: "merge", label: "다른 캐릭터와 같음…", icon: <LinkIcon />, onSelect: onMerge },
          { id: "postpone", label: "보류", icon: <ClockIcon />, onSelect: onPostpone },
          { id: "ignore", label: "무시", icon: <EyeSlashIcon />, onSelect: onIgnore },
        ]} />
      </div>
    </div>
  </article>;
}

export function CharacterSuggestionTile({ suggestion, state, privacyMode, onChanged }: { suggestion: Suggestion; state: SuggestionState; privacyMode: boolean; onChanged(): void }) {
  const [open, setOpen] = useState(false);
  const [mode, setMode] = useState<"register" | "merge" | null>(null);
  const edit = (value: "register" | "merge") => { setOpen(false); setMode(value); };
  return <>
    <AnchoredPanel open={open} onOpenChange={setOpen} title={suggestionName(suggestion.tag)} description={suggestion.tag}
      trigger={<button type="button" className="character-suggestion-tile" aria-label={`${suggestionName(suggestion.tag)} 제안 ${suggestion.imageCount}장`}>
        <span className="character-suggestion-tile__mosaic character-suggestion-tile__mosaic--suggestion">{!privacyMode && suggestion.sampleAssetIds.map(id => <AssetImage key={id} draggable={false} loading="lazy" src={thumbnailUrl(id, suggestion.sampleThumbnailRevisions?.[id])} alt="" />)}</span>
        <span className="character-suggestion-tile__flag">제안</span><b>{suggestionName(suggestion.tag)}</b><small>{suggestion.imageCount}장 · PixAI</small>
      </button>}
      footer={<SuggestionActions disabled={state.busy} onRegister={() => edit("register")} onMerge={() => edit("merge")} onIgnore={() => { setOpen(false); void state.ignore(suggestion.tag, true); }} onPostpone={() => state.postpone(suggestion.tag)} />}>
      <SuggestionCounts suggestion={suggestion} /><Samples suggestion={suggestion} privacyMode={privacyMode} /><Location suggestion={suggestion} />
    </AnchoredPanel>
    {mode && <SuggestionDialog suggestion={suggestion} mode={mode} privacyMode={privacyMode} api={state.api} onClose={() => setMode(null)} onSaved={result => { setMode(null); state.saved(result); onChanged(); }} />}
  </>;
}

function SuggestionCounts({ suggestion: row }: { suggestion: Suggestion }) {
  return <div className="character-suggestion-count"><b><span className="numeric">{row.imageCount}</span>장</b><small>PixAI</small></div>;
}
function Samples({ suggestion, privacyMode }: { suggestion: Suggestion; privacyMode: boolean }) {
  return <div className="character-suggestion-samples" aria-label="표본 이미지">{suggestion.sampleAssetIds.map(id => <span key={id}>{!privacyMode && <AssetImage loading="lazy" draggable={false} src={thumbnailUrl(id, suggestion.sampleThumbnailRevisions?.[id])} alt="" />}</span>)}{suggestion.imageCount > 4 && <small>+{suggestion.imageCount - 4}</small>}</div>;
}
function Location({ suggestion }: { suggestion: Suggestion }) {
  return <div className="character-suggestion-location">{suggestion.seriesId ? <><span>{suggestion.seriesName} 폴더 {suggestion.insideCount}장</span><small>{suggestion.imageCount === suggestion.insideCount ? "모두 시리즈 폴더 안" : `다른 곳 ${suggestion.imageCount - suggestion.insideCount}장`}</small></> : <span>시리즈 폴더 없음</span>}</div>;
}
function SuggestionActions({ disabled, onRegister, onMerge, onIgnore, onPostpone }: { disabled: boolean; onRegister(): void; onMerge(): void; onIgnore(): void; onPostpone(): void }) {
  return <div className="character-suggestion-actions"><Button size="sm" disabled={disabled} onClick={onRegister}>등록</Button><Button size="sm" variant="ghost" disabled={disabled} onClick={onMerge}>다른 캐릭터와 같음…</Button><Button size="sm" variant="ghost" disabled={disabled} onClick={onPostpone}>보류</Button><Button size="sm" variant="ghost" disabled={disabled} onClick={onIgnore}>무시</Button></div>;
}
