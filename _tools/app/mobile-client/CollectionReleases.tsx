import {useCallback, useContext, useEffect, useMemo, useRef, useState, useSyncExternalStore, type ReactNode} from 'react';
import {BellIcon, RectangleStackIcon} from '@heroicons/react/24/outline';
import {japanReleaseLedger, koreanReleaseLedger} from '../src/collections/releaseLedger';
import {ReleaseLedgerView, ReleaseNotices} from '../src/collections/ReleaseLedgerView';
import {groupInbox} from '../src/collections/releaseCaption';
import {displayDateTime} from '../src/shared/displayDate';
import type {CollectionSummary as SharedSummary} from '../src/library/types';
import {Button, Dialog, DialogDescription, EmptyState, SegmentedControl, Skeleton} from './ui';
import {usePullToRefresh} from './usePullToRefresh';
import {cancelSegmentSwap, swapSegment} from '../src/shared/motion/viewSwap';
import {useFirstAppearance} from '../src/shared/motion/useFirstAppearance';
import {IMAGE_READY_CAP_MS} from '../src/shared/motion/viewportImages';
import {ArtworkMemoryContext} from './collectionArtwork';
import {Scrubber} from './Scrubber';
import {errorText} from './transport';
import type {CollectionSummary} from './collectionModel';
import {commitReleases, confirmReleaseEvents, releaseSnapshot, subscribeReleases, invalidateReleases, loadShelf, releaseEpoch, releaseStore, type ReleaseStore} from './releaseStore';
import {actionableReleases, passiveReleases, allUnreadReleases, localToday, releaseBoardEntry, releaseInboxItem} from './collectionReleasesModel';

type Region = 'kr' | 'jp';
export const SCHEDULE_ABSENT_NOTE = 'PC 앱을 업데이트하면 권별 발매 정보가 보여요';

/**
 * The shared 신간 ledger reads the published schedule with any queued tracking edits applied.
 * 확인 marks the work's events read on the server and keeps its release information visible.
 */
export function CollectionReleases({active, refresh, revision: listRevision, onRevision, onOpen, cover, ownedOf, watching}: {
  active: boolean;
  /** Bumped by the parent after it invalidated the shared release store; re-checks what to read. */
  refresh: number;
  /** The release list revision the parent last saw (it moves when the PC publishes or anything is confirmed). */
  revision: number | null;
  /** The screen learned a newer release list revision (a read, or its own 확인). */
  onRevision(revision: number | null): void;
  onOpen(collectionId: string): void;
  cover(work: CollectionSummary | undefined, revision: string, name: string): ReactNode;
  /** The visible owned count of one edition (a queued edit included), or null when untracked. */
  ownedOf(work: CollectionSummary, edition: number): number | null;
  /** 신간 알림 is on (a queued edit included). */
  watching(work: CollectionSummary): boolean;
}) {
  // The chosen region answers the switch at once; the shown one changes with the list (see below).
  const [region, setRegion] = useState<Region>('kr');
  const [shownRegion, setShownRegion] = useState<Region>('kr');
  const artworks = useContext(ArtworkMemoryContext);
  const data = useSyncExternalStore(subscribeReleases, releaseSnapshot);
  const [status, setStatus] = useState({busy: false, error: ''});
  const [nonce, setNonce] = useState(0);
  const [ackError, setAckError] = useState('');
  const [confirmAll, setConfirmAll] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const reportRevision = useRef(onRevision); reportRevision.current = onRevision;
  const commit = (next: ReleaseStore) => { commitReleases(next); };

  // Only what is out of date is read (the store is shared with Home, which may already have
  // read the shelf): the whole manga shelf when the publication (or a personal edit) moved,
  // the unread events when that or the release list revision moved.
  useEffect(() => {
    if (!active) return;
    const current = releaseStore.current, at = releaseEpoch();
    const wantShelf = !current.shelf || current.shelfEpoch !== at;
    const wantEvents = current.eventsEpoch !== at || current.eventsRevision !== listRevision;
    if (!wantShelf && !wantEvents) return;
    const controller = new AbortController();
    setStatus({busy: true, error: ''});
    void Promise.all([wantShelf ? loadShelf(controller.signal) : null, wantEvents ? allUnreadReleases(controller.signal) : null]).then(([shelf, releases]) => {
      if (controller.signal.aborted) return;
      const next = {...releaseStore.current, loaded: true};
      if (shelf) Object.assign(next, {shelf, shelfEpoch: at});
      if (releases) Object.assign(next, {events: releases.items, eventsEpoch: at, eventsRevision: releases.revision});
      commit(next);
      setStatus({busy: false, error: ''});
      if (releases) reportRevision.current(releases.revision);
    }).catch(reason => {
      if (!controller.signal.aborted) setStatus({busy: false, error: errorText(reason) || '신간 정보를 불러오지 못했습니다.'});
    });
    return () => controller.abort();
  }, [active, refresh, listRevision, nonce]);

  /** A pull (or 다시 시도) reads everything again. */
  const reload = useCallback(() => {
    invalidateReleases();
    setNonce(n => n + 1);
  }, []);
  const pull = usePullToRefresh(scroller, reload, status.busy, !active);

  const acknowledge = async (items: typeof data.events) => {
    setAckError('');
    try {
      await confirmReleaseEvents(items);
      reportRevision.current(releaseStore.current.eventsRevision);
    } catch (reason) { setAckError(errorText(reason) || '확인하지 못했습니다.'); }
  };

  const today = localToday();
  const shelf = data.shelf;
  const works = (shelf?.works ?? []).filter(work => work.type === 'manga');
  const watched = works.filter(watching);
  // An older PC publishes no `releaseSchedule` at all; one upgraded PC key anywhere means it is live.
  const absent = !!shelf && works.length > 0 && !works.some(work => work.releaseSchedule !== undefined);
  // The shared ledger reads the PC's board and inbox; the rows carry the published work back.
  const board = new Map(works.map(work => [work.id, releaseBoardEntry(work, ownedOf, watching)]));
  const actionable = actionableReleases(data.events, works, watching);
  const inbox = groupInbox(actionable.map(releaseInboxItem));
  const shared = works as unknown as SharedSummary[];
  const korean = koreanReleaseLedger(shared, board, inbox, today);
  const japan = japanReleaseLedger(shared, board, inbox, today);
  const ordered = shownRegion === 'kr' ? korean : japan;
  // Confirmations change highlights, not the row positions beneath the finger.
  const order = useRef<{shelf: typeof shelf; region: Region; signature: string; ids: string[]} | null>(null);
  const signature = JSON.stringify(works.map(work => [work.id, watching(work), ownedOf(work, work.releaseSchedule?.kakao?.editionIndex ?? 0)]));
  if (!order.current || order.current.shelf !== shelf || order.current.region !== shownRegion || order.current.signature !== signature)
    order.current = {shelf, region: shownRegion, signature, ids: ordered.map(row => row.work.id)};
  const positions = new Map(order.current.ids.map((id, index) => [id, index]));
  const rows = [...ordered].sort((a, b) => (positions.get(a.work.id) ?? Infinity) - (positions.get(b.work.id) ?? Infinity));
  // A work either tab lists keeps its notifications there; the rest are listed plainly below.
  const shown = new Set([...korean, ...japan].map(row => row.work.id));
  const unmatched = [...groupInbox(actionable.filter(event => !shown.has(event.collectionId)).map(releaseInboxItem)).entries()];
  const others = [...groupInbox(passiveReleases(data.events, works, watching).map(releaseInboxItem)).entries()];
  const unread = actionable.length;
  const checkedAt = works.map(work => work.releaseSchedule?.[shownRegion === 'kr' ? 'kakao' : 'mangadex']?.checkedAt).filter((value): value is string => !!value).sort().reverse()[0];
  const scrubberSort=useMemo(()=>({kind:'date' as const,values:actionable.map(event=>event.detectedAt)}),[data.events, signature]);
  const revision = shelf?.revision ?? '';
  const worksById = new Map(works.map(work => [work.id, work]));
  const renderCover = (id: string, name: string) => cover(worksById.get(id), revision, name);
  // 한국 정발 ⇄ 일본 is a category switch: the shown ledger stays until the other region's first
  // covers are decoded (capped like the gallery's first viewport), then the shared view swap moves
  // it in from the side of the chosen region while the region bar stays still.
  const swapOwner = useRef({}).current;
  const regionRows = useRef({kr: korean, jp: japan}); regionRows.current = {kr: korean, jp: japan};
  useEffect(() => {
    if (region === shownRegion) { cancelSegmentSwap(swapOwner); return; }
    const controller = new AbortController();
    const firstScreen = regionRows.current[region].slice(0, 12).map(entry => entry.work as unknown as CollectionSummary);
    const covers = artworks && firstScreen.length ? artworks.preload(firstScreen, revision, controller.signal).catch(() => undefined) : Promise.resolve();
    void Promise.race([covers, new Promise(resolve => window.setTimeout(resolve, IMAGE_READY_CAP_MS))]).then(() => {
      if (controller.signal.aborted) return;
      const host = scroller.current;
      swapSegment(swapOwner, {forward: region === 'jp', target: host, still: host?.querySelector<HTMLElement>(':scope > .release-ledger__bar'), commit: () => setShownRegion(region)});
    });
    return () => controller.abort();
  }, [region, shownRegion]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => () => cancelSegmentSwap(swapOwner), [swapOwner]);
  // The ledger's first rows rise in like the gallery's first batch, once per visit to 신간.
  const visit = useRef({active, count: 0});
  if (active !== visit.current.active) visit.current = {active, count: visit.current.count + (active ? 1 : 0)};
  useFirstAppearance(scroller, rows.length, active && data.loaded, 'collection-releases', '.collection-releases__ledger tbody tr', visit.current.count);

  const confirmButton = (id: string, name: string) => <Button variant="ghost" size="sm" className="collection-release-action" aria-label={`${name} 확인`} onClick={event => { event.stopPropagation(); void acknowledge(actionable.filter(item => item.collectionId === id)); }}>확인</Button>;
  return <div ref={scroller} className="collection-scroll collection-releases" style={{display: active ? undefined : 'none'}}>
    {pull}
    <div className="release-ledger__bar">
      <SegmentedControl<Region>
        className="collection-segments"
        label="신간 지역"
        options={[{value: 'kr', label: '한국 정발', count: korean.length}, {value: 'jp', label: '일본', count: japan.length}]}
        value={region}
        onChange={setRegion}
      />
      {checkedAt && <span className="collection-releases__checked">{displayDateTime(checkedAt)} 확인</span>}
      <Button variant="ghost" size="sm" className="collection-releases-all" disabled={unread === 0} onClick={() => setConfirmAll(true)}>모두 확인</Button>
    </div>
    {status.error && <div className="inline-error" role="alert"><span>{status.error}</span><Button variant="ghost" onClick={reload}>다시 시도</Button></div>}
    {ackError && <div className="inline-error" role="alert"><span>{ackError}</span></div>}
    {status.busy && !data.loaded && <Skeleton className="collection-releases__skeleton-row" label="신간 정보를 불러오는 중" />}
    {data.loaded && shelf && !shelf.ready && <EmptyState icon={RectangleStackIcon} title="컬렉션이 아직 공유되지 않았습니다" />}
    {absent && <p className="collection-tracking-reason collection-release-note" role="note">{SCHEDULE_ABSENT_NOTE}</p>}
    {data.loaded && shelf?.ready && !absent && !watched.length && !others.length && !unmatched.length && <EmptyState icon={BellIcon} title="신간 알림을 켠 만화가 없습니다" />}
    {data.loaded && !absent && watched.length > 0 && !rows.length && <EmptyState icon={BellIcon} title={shownRegion === 'jp' ? '일본 발매 정보가 없습니다' : '소장하지 않은 정발 권이 없습니다'} />}
    {rows.length > 0 && <ReleaseLedgerView rows={rows} region={shownRegion} today={today}
      renderCover={renderCover} onOpen={onOpen} renderConfirm={confirmButton} />}
    {data.loaded && unmatched.length > 0 && <ReleaseNotices groups={unmatched} heading={shown.size ? '그 밖의 새 알림' : '새 알림'}
      renderCover={renderCover} onOpen={onOpen} renderConfirm={confirmButton} />}
    {data.loaded && others.length > 0 && <ReleaseNotices groups={others} heading="다른 작품 신간"
      renderCover={renderCover} onOpen={onOpen} />}

    <Scrubber scrollRef={scroller} total={actionable.length} sort={scrubberSort} hidden={!active||!data.loaded||confirmAll}/>

    {confirmAll && <Dialog open title="모두 확인할까요?" onClose={() => setConfirmAll(false)}><DialogDescription className="collection-sheet-label">한국 정발과 일본의 새 알림 {unread.toLocaleString()}개를 모두 읽음으로 바꿉니다. PC에도 반영되며 발매 정보는 그대로 남습니다.</DialogDescription>
      <div className="library-sheet collection-memo-choice">
        <Button variant="primary" onClick={() => { setConfirmAll(false); void acknowledge(actionable); }}>모두 확인</Button>
        <Button variant="ghost" onClick={() => setConfirmAll(false)}>취소</Button>
      </div>
    </Dialog>}
  </div>;
}
