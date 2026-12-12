import {useEffect, useState} from 'react';
import {SparklesIcon, StarIcon} from '@heroicons/react/24/outline';
import {SparklesIcon as SparklesSolid} from '@heroicons/react/24/solid';
import {Button, Dialog, DialogDescription, IconButton, SectionLabel} from './ui';
import {BottomSheet} from './BottomSheet';
import {useAndroidBack} from './cards/useAndroidBack';
import {MEMO_LIMIT, memoLength, type CollectionEditField, type CollectionEditValue} from './collectionEditOutbox';
import {OWNED_PLATFORMS, ownedPlatformLabel, recordStates, statusLabel} from '../src/collections/work/WorkRecord';
import type {CollectionDetail, CollectionSummary} from './collectionModel';
import {OwnedSheet, ReleaseWatchAction, trackedEditions, TrackingRows} from './CollectionTracking';
import {useMotionSurface} from '../src/shared/ui/useMotionSurface';

/** `owned-N` edits the owned-volume count of edition N; `status` / `platform` the PC work record. */
export type PersonalSheet = 'rating' | 'memo' | 'conflict' | 'status' | 'platform' | `owned-${number}` | null;
type Visible<T> = {value: T; pending: boolean; conflict: {current: CollectionEditValue} | null};
export type PersonalEdits = {
  supported: boolean;
  /** 신간 알림 and owned volumes may be edited (`capabilities.collectionTrackingEdit`). */
  trackingSupported: boolean;
  /** 상태 and 기기 may be edited (`capabilities.collectionRecordEdit`, a version-3 PC). */
  recordSupported: boolean;
  failure: string;
  /** A short message about an edit that was not kept. */
  notice: string;
  /** True once the edit is kept on this device, including queued edits. */
  edit(collectionId: string, field: CollectionEditField, value: CollectionEditValue, authoritative: CollectionEditValue): boolean;
  resolveConflict(collectionId: string, field: CollectionEditField, choice: 'overwrite' | 'discard'): void;
  visible<T extends CollectionEditValue>(collectionId: string, field: CollectionEditField, authoritative: T): Visible<T>;
};

/** The published 상태 id, or null; the server value a record edit is composed against. */
const publishedStatus = (item: CollectionSummary) => item.status && recordStates[item.type]?.some(([id]) => id === item.status) ? item.status : null;
/** The published 기기 (games only), trimmed like the server compares it, or null. */
const publishedPlatform = (item: CollectionSummary) => item.type === 'game' ? item.ownedPlatform?.trim() || null : null;

/**
 * 상태 and 기기 from the PC's work record (an upgraded PC publishes them), with the PC's own
 * labels; a row the PC did not publish is left out rather than shown as 미입력. With `edits`,
 * a queued or just-confirmed tablet value is shown in place of the published one.
 */
export function workRecordFacts(item: CollectionSummary, edits?: Pick<PersonalEdits, 'visible'>): [string, string][] {
  const statusId = edits ? edits.visible(item.id, 'status', publishedStatus(item)).value : publishedStatus(item);
  const status = statusId ? statusLabel(item.type, statusId) : null;
  const platform = edits ? edits.visible(item.id, 'ownedPlatform', publishedPlatform(item)).value : publishedPlatform(item);
  return [...(status ? [['상태', status] as [string, string]] : []), ...(platform ? [['기기', platform] as [string, string]] : [])];
}

/**
 * 상태 and, for games, 기기 as rows of 내 기록. Editable (a tap opens the sheet, 미입력 shown
 * for an empty record) only while the server advertises `collectionRecordEdit`; otherwise the
 * published values are shown read-only, as `workRecordFacts` lists them.
 */
function RecordRows({item, edits, onSheet}: {item: CollectionDetail; edits: PersonalEdits; onSheet(sheet: PersonalSheet): void}) {
  if (!edits.recordSupported) return <>{workRecordFacts(item, edits).map(([label, value]) => <div key={label} className="collection-personal-row"><span className="collection-personal-label">{label}</span><span className="collection-personal-value">{value}</span></div>)}</>;
  const status = edits.visible(item.id, 'status', publishedStatus(item));
  const platform = edits.visible(item.id, 'ownedPlatform', publishedPlatform(item));
  const rows: [string, PersonalSheet, string, boolean][] = [['상태', 'status', statusLabel(item.type, status.value), status.pending]];
  if (item.type === 'game') rows.push(['기기', 'platform', ownedPlatformLabel(platform.value) ?? '미입력', platform.pending]);
  return <>{rows.map(([label, sheet, text, pending]) => <button key={label} className={`collection-personal-row${pending ? ' is-pending' : ''}`} aria-label={`${label} ${text}${pending ? ', 전송 대기' : ''}, 바꾸기`} onClick={() => onSheet(sheet)}>
    <span className="collection-personal-label">{label}</span><span className="collection-personal-value">{text}</span><PendingSlot shown={pending}/>
  </button>)}</>;
}

export const scoreText = (score: number | null) => score === null ? '미평가' : `★ ${score.toFixed(1)} / 5`;
const Pending = () => <span className="collection-personal-pending" role="status">전송 대기</span>;
/** A row's pending slot is always there at a fixed width, so 전송 대기 never moves the value or switch. */
const PendingSlot = ({shown}: {shown: boolean}) => <span className="collection-personal-pending is-slot" role="status">{shown ? '전송 대기' : ''}</span>;

/**
 * 내 기록 beside the cover: my rating plus, for manga, the owned volumes
 * (`CollectionTracking.tsx`). They are editable only while the server advertises
 * `collectionPersonalEdit` (tracking: `collectionTrackingEdit`); otherwise they are shown
 * read-only without an error. A queued value shows at once with the bookmark-style "전송 대기" mark.
 */
export function PersonalRecord({item, edits, onSheet, includeTracking = true}: {item: CollectionDetail; edits: PersonalEdits; onSheet(sheet: PersonalSheet): void; includeTracking?: boolean}) {
  const score = edits.visible(item.id, 'myScore', item.myScore ?? null);
  const showcase = edits.visible(item.id, 'showcase', item.showcase);
  const memo = edits.visible(item.id, 'memo', item.description ?? null);
  const trackingPending = item.type === 'manga' && ((item.releaseWatch && edits.visible(item.id, 'releaseWatch', item.releaseWatch.enabled).pending)
    || trackedEditions(item).some(editionIndex => edits.visible(item.id, 'ownedVolumes', {editionIndex, count: item.ownedVolumes?.find(entry => entry.editionIndex === editionIndex)?.count ?? null}).pending));
  const recordPending = edits.visible(item.id, 'status', publishedStatus(item)).pending || edits.visible(item.id, 'ownedPlatform', publishedPlatform(item)).pending;
  const anyPending = score.pending || showcase.pending || memo.pending || !!trackingPending || recordPending;
  return <section className="collection-personal" aria-label="내 기록">
    {edits.supported
      ? <button className={`collection-personal-row${score.pending ? ' is-pending' : ''}`} aria-label={`내 별점 ${scoreText(score.value)}${score.pending ? ', 전송 대기' : ''}, 바꾸기`} onClick={() => onSheet('rating')}>
          <span className="collection-personal-label">내 별점</span><span className="collection-personal-value numeric">{scoreText(score.value)}</span><PendingSlot shown={score.pending}/>
        </button>
      : <div className={`collection-personal-row${score.pending ? ' is-pending' : ''}`}><span className="collection-personal-label">내 별점</span><span className="collection-personal-value numeric">{scoreText(score.value)}</span>{score.pending && <Pending/>}</div>}
    <RecordRows item={item} edits={edits} onSheet={onSheet}/>
    {includeTracking && <TrackingRows item={item} edits={edits} onOwned={edition => onSheet(`owned-${edition}`)}/>}
    {anyPending && edits.failure && <p className="collection-personal-failure" role="alert">{edits.failure}</p>}
    {edits.notice && <p className="collection-personal-failure" role="alert">{edits.notice}</p>}
  </section>;
}

/**
 * The detail's top-bar actions: Showcase membership (sparkles) and, for manga, 신간 알림 (bell).
 * A tap that cannot change anything explains why in a brief toast.
 */
export function PersonalActions({item, edits,tracking=true}: {item: CollectionDetail; edits: PersonalEdits;tracking?:boolean}) {
  const showcase = edits.visible(item.id, 'showcase', item.showcase);
  const [toast, setToast] = useState<{text: string; key: number} | null>(null);
  useEffect(() => { if (!toast) return; const timer = window.setTimeout(() => setToast(null), 3000); return () => clearTimeout(timer); }, [toast]);
  // Enters and leaves like the shared toast: a short rise in, a fade and small drop out.
  const toastRef = useMotionSurface('toast');
  return <>
    <div className="collection-bar-actions" role="group" aria-label="작품 동작">
      {edits.supported
        ? <IconButton className={`collection-bar-action${showcase.pending ? ' is-pending' : ''}`} pop icon={SparklesIcon} activeIcon={SparklesSolid} active={showcase.value} label={`쇼케이스${showcase.pending ? ', 전송 대기' : ''}`} onClick={() => edits.edit(item.id, 'showcase', !showcase.value, item.showcase)}>
            <span className="collection-bar-pending" aria-hidden="true"/>
          </IconButton>
        : (showcase.value || showcase.pending) && <span className={`collection-bar-action is-static${showcase.pending ? ' is-pending' : ''}`} role="img" aria-label={`쇼케이스에 추가됨${showcase.pending ? ', 전송 대기' : ''}`}>{showcase.value ? <SparklesSolid aria-hidden="true"/> : <SparklesIcon aria-hidden="true"/>}<span className="collection-bar-pending" aria-hidden="true"/></span>}
      {tracking&&<ReleaseWatchAction item={item} edits={edits} onReason={text => setToast(current => ({text, key: (current?.key ?? 0) + 1}))}/>}
    </div>
    {toast && <p key={toast.key} ref={toastRef} data-state="open" className="collection-toast" role="status">{toast.text}</p>}
  </>;
}

/**
 * My memo section plus the personal sheets (rating, 상태, 기기, owned count, memo, memo
 * conflict). The memo is editable only while the server advertises `collectionPersonalEdit`.
 */
export function CollectionPersonal({item, edits, sheet, onSheet}: {item: CollectionDetail; edits: PersonalEdits; sheet: PersonalSheet; onSheet(sheet: PersonalSheet): void}) {
  const score = edits.visible(item.id, 'myScore', item.myScore ?? null);
  const memo = edits.visible(item.id, 'memo', item.description ?? null);
  const status = edits.visible(item.id, 'status', publishedStatus(item));
  const platform = edits.visible(item.id, 'ownedPlatform', publishedPlatform(item));
  const editable = edits.supported;
  const ownedEdition = sheet?.startsWith('owned-') ? Number(sheet.slice(6)) : null;
  // A memo conflict asks once when it appears; the banner keeps it reachable.
  const conflictKey = memo.conflict ? JSON.stringify([item.id, memo.conflict.current]) : '';
  const [asked, setAsked] = useState('');
  useEffect(() => { if (conflictKey && asked !== conflictKey && sheet === null) { setAsked(conflictKey); onSheet('conflict'); } }, [conflictKey, asked, sheet, onSheet]);

  return <>
    {(editable || memo.value || memo.pending) && <section className="collection-block collection-memo" aria-label="내 메모">
      <SectionLabel title="내 메모" actions={<>{memo.pending && !memo.conflict && <Pending/>}{editable && <Button variant="ghost" className="collection-memo-edit" onClick={() => onSheet('memo')}>{memo.value ? '편집' : '메모 쓰기'}</Button>}</>}/>
      {memo.conflict && <div className="collection-memo-conflict" role="alert"><span>PC에서 메모가 바뀌었습니다</span><Button variant="ghost" onClick={() => onSheet('conflict')}>확인</Button></div>}
      {memo.value && <p className={`collection-memo-text${memo.pending ? ' is-pending' : ''}`}>{memo.value}</p>}
    </section>}
    {sheet === 'rating' && <BottomSheet title="내 별점" onClose={() => onSheet(null)}>
      <div role="radiogroup" aria-label="내 별점">
        <button className="sheet-option" role="radio" aria-checked={score.value === null} onClick={() => { edits.edit(item.id, 'myScore', null, item.myScore ?? null); onSheet(null); }}>미평가<span className="radio-dot"/></button>
        <div className="collection-star-grid">{Array.from({length: 11}, (_, i) => (10 - i) / 2).map(value => <button key={value} role="radio" aria-checked={score.value === value} aria-label={`${value.toFixed(1)}점`} onClick={() => { edits.edit(item.id, 'myScore', value, item.myScore ?? null); onSheet(null); }}><StarIcon aria-hidden="true"/><span className="numeric">{value.toFixed(1)}</span></button>)}</div>
      </div>
    </BottomSheet>}
    {sheet === 'status' && <BottomSheet title="상태" onClose={() => onSheet(null)}>
      <div role="radiogroup" aria-label="상태">
        {[['', '미입력'], ...(recordStates[item.type] ?? [])].map(([id, label]) => <button key={id} className="sheet-option" role="radio" aria-checked={(status.value ?? '') === id} onClick={() => { edits.edit(item.id, 'status', id || null, publishedStatus(item)); onSheet(null); }}>{label}<span className="radio-dot"/></button>)}
      </div>
    </BottomSheet>}
    {sheet === 'platform' && item.type === 'game' && <BottomSheet title="기기" onClose={() => onSheet(null)}>
      <div role="radiogroup" aria-label="기기">
        {['', ...OWNED_PLATFORMS].map(value => <button key={value} className="sheet-option" role="radio" aria-checked={(ownedPlatformLabel(platform.value) ?? '') === value} onClick={() => { edits.edit(item.id, 'ownedPlatform', value || null, publishedPlatform(item)); onSheet(null); }}>{value || '미입력'}<span className="radio-dot"/></button>)}
      </div>
    </BottomSheet>}
    {ownedEdition !== null && item.type === 'manga' && <OwnedSheet key={`${item.id}:${ownedEdition}`} item={item} edition={ownedEdition} edits={edits} onClose={() => onSheet(null)}/>}
    {sheet === 'memo' && <MemoSheet key={item.id} initial={memo.value ?? ''} authoritative={item.description ?? null} onClose={() => onSheet(null)} onSave={(value, expected) => edits.edit(item.id, 'memo', value, expected)}/>}
    {sheet === 'conflict' && memo.conflict && <Dialog open title="PC에서 메모가 바뀌었습니다" onClose={() => onSheet(null)}><DialogDescription className="collection-sheet-label">내 메모를 보내기 전에 PC에서 메모가 바뀌었습니다. 어느 쪽을 남길지 골라 주세요.</DialogDescription>
      <div className="library-sheet collection-memo-choice">
        <p className="collection-sheet-label">PC 메모</p><p className="collection-memo-text">{typeof memo.conflict.current === 'string' && memo.conflict.current ? memo.conflict.current : '(메모 없음)'}</p>
        <p className="collection-sheet-label">내 메모</p><p className="collection-memo-text">{memo.value || '(메모 없음)'}</p>
        <Button variant="primary" onClick={() => { edits.resolveConflict(item.id, 'memo', 'overwrite'); onSheet(null); }}>덮어쓰기</Button>
        <Button onClick={() => { edits.resolveConflict(item.id, 'memo', 'discard'); onSheet(null); }}>버리기</Button>
        <Button variant="ghost" onClick={() => onSheet(null)}>나중에</Button>
      </div>
    </Dialog>}
  </>;
}

function MemoSheet({initial, authoritative, onClose, onSave}: {initial: string; authoritative: string | null; onClose(): void; onSave(value: string, expected: string | null): boolean}) {
  // A cached work can refresh while typing. Keep the PC value the draft started from.
  const [{original, expected}] = useState(() => ({original: initial, expected: authoritative}));
  const [draft, setDraft] = useState(initial);
  const [failed, setFailed] = useState(false);
  const [confirmDiscard, setConfirmDiscard] = useState(false);
  const dismiss = () => draft === original ? onClose() : setConfirmDiscard(true);
  useAndroidBack(() => confirmDiscard ? setConfirmDiscard(false) : dismiss());
  const length = memoLength(draft.trim());
  const over = length > MEMO_LIMIT;
  return <Dialog open title="내 메모" onClose={dismiss}><DialogDescription className="sr-only">이 작품에 대한 메모를 씁니다. PC와 함께 씁니다.</DialogDescription>
    <div className="library-sheet collection-memo-sheet">
      <textarea aria-label="내 메모" value={draft} onChange={event => setDraft(event.target.value)} rows={8}/>
      <p className={`collection-memo-counter numeric${over ? ' is-over' : ''}`} aria-live="polite">{length.toLocaleString()} / {MEMO_LIMIT.toLocaleString()}</p>
      {failed && <p role="alert">기기에 저장하지 못했습니다. 내용을 확인하고 다시 저장해 주세요.</p>}
      <Button variant="primary" disabled={over} onClick={() => { if (onSave(draft, expected)) onClose(); else setFailed(true); }}>저장</Button>
      <Button variant="ghost" onClick={dismiss}>취소</Button>
    </div>
    {confirmDiscard && <Dialog open title="수정한 메모를 버릴까요?" onClose={() => setConfirmDiscard(false)}>
      <DialogDescription>저장하지 않은 내용이 사라집니다.</DialogDescription>
      <div className="ui-dialog__actions">
        <Button onClick={() => setConfirmDiscard(false)}>계속 편집</Button>
        <Button variant="danger" onClick={onClose}>버리기</Button>
      </div>
    </Dialog>}
  </Dialog>;
}
