import { mangaShelfStyle } from "../mangaDimensions";
import {performerName} from "../av/performerName";
import {useWorkSurfaceReady} from "./useWorkSurfaceReady";
import { WorkZoomObject, WorkZoomProvider, WorkZoomStage } from "./WorkZoom";
import { WorkBackdrop } from "./WorkBackdrop";
import { ArrowLeftIcon, BookOpenIcon, ChevronLeftIcon, ChevronRightIcon, ChevronUpIcon, EllipsisHorizontalIcon, InformationCircleIcon, PencilIcon, SparklesIcon } from "@heroicons/react/24/outline";
import { SparklesIcon as SparklesSolidIcon } from "@heroicons/react/24/solid";
import { useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { AreaVisible } from "../../shared/motion/AreaSwitch";
import { IconButton } from "../../shared/ui/IconButton";
import type { CollectionSummary, WorkArtworkSummary, CollectionWorkRecord, CollectionRecordEdit, TmdbConnection } from "../../library/types";
import type { AvCoverSet, AvDetails, AvRelated } from "../avTypes";
import { workArtworkThumbnailUrl, workArtworkUrl } from "../../assets/mediaUrl";
import { Button } from "../../shared/ui/Button";
import { Menu, type MenuItem } from "../../shared/ui/Menu";
import { StableImage } from "../../shared/ui/StableImage";
import { CaseInside, CollectionCase, type CaseData } from "../case/CollectionCase";
import { jableUrl } from "../av/jableLink";
import { handedCaseAngle } from "../case/caseHandoff";
import { playCaseSound } from "../case/caseSounds";
import { AvPortrait } from "../av/AvPortrait";
import { WorkInfo, insideFacts, insideRecord } from "./WorkInfo";
import { backFacts } from "./workFacts";
import { useBookTurn } from "./MangaBook";
import { MangaStage, MangaBookcase, editionName, type MangaWorkData } from "./MangaBookcase";
import { defaultRecord } from "./WorkRecord";
import { volumeLabel } from "../collectionFormat";
import type { StageBox } from "../case/fitCaseStage";
import { FlatJacket, HeroBand, WorkStrip, heroArtwork, workMeta, workStripShown } from "./WorkStage";
import "./collectionWork.css";
import { useBackHandler } from "../../shared/navigation/BackNavigation";
import { ExhibitAction, ExhibitControls, VolumeCovers, useExhibit } from "./WorkExhibit";
import { DesktopWorkShelf } from "./WorkShelf";

export type CollectionWorkData = { collection: CollectionSummary; record?: CollectionWorkRecord; tmdb?: TmdbConnection | null; providerBusy?: boolean; manga?: MangaWorkData; av: AvDetails | null; covers: AvCoverSet | null; related: AvRelated | null; case: CaseData; artworks: WorkArtworkSummary[]; position: number; total: number; providerConnected: boolean };
export type WorkActions = {
  onClose(): void; onStep(offset: -1 | 1): void; onEdit(collection: CollectionSummary): void; onShowcase(collection: CollectionSummary): void;
  onManage(data: CollectionWorkData): MenuItem[]; onSave(collection: CollectionSummary, edit: CollectionRecordEdit): Promise<CollectionWorkRecord>; onPickVolume?(id: string): void; onEnlargeManga?(volumeId: string): void;
  onOpenPerson(id: string): void; onOpenCollection?(id: string): void; /** Resolves once the code is on the clipboard, so the copy icon can show it was copied. */
  onCopyCode(code: string | null): Promise<unknown> | void;
  /** PC only: a long press on the AV disc opens this product page in the browser. Without it the disc stays inert. */
  onOpenJable?(url: string): void;
};
function samePresentation(left: CollectionWorkData, right: CollectionWorkData) {
  // Game spine images keep their own painted slot, preserving the current case rotation.
  return left.collection.id === right.collection.id && heroArtwork(left.collection) === heroArtwork(right.collection) && left.manga?.activeVolumeId === right.manga?.activeVolumeId && JSON.stringify(left.artworks) === JSON.stringify(right.artworks) && JSON.stringify(left.manga?.volumes.map(volume => [volume.id, volume.coverArtworkId, volume.spineScan])) === JSON.stringify(right.manga?.volumes.map(volume => [volume.id, volume.coverArtworkId, volume.spineScan])) && (["front", "spine", "back", "platform", "privacy"] as const).every(key => (key === "spine" && right.collection.type === "game") || left.case[key] === right.case[key]);
}
export function CollectionWorkScreen({ data, pending, actions, shelfItems }: { shelfItems?: readonly CollectionSummary[]; data: CollectionWorkData; pending: boolean; actions: WorkActions }) {
  const root = useRef<HTMLElement>(null);
  const areaVisible = useContext(AreaVisible);
  const [entered, setEntered] = useState(false);
  useEffect(() => { if (areaVisible && entered) root.current?.focus({ preventScroll: true }); }, [areaVisible, entered]);
  const [slots, setSlots] = useState<[CollectionWorkData | null, CollectionWorkData | null]>([data, null]);
  const [active, setActive] = useState<0 | 1>(0);
  const [showInfo, setInfo] = useState(true);
  const [shelfOpen, setShelfOpen] = useState(true);
  const requested = useRef(data); requested.current = data;
  const metadataOnly = samePresentation(slots[active]!, data);
  const visible = metadataOnly ? data : slots[active]!;
  useEffect(() => {
    if (slots[active] === data) return;
    // Metadata-only edits preserve the painted case and the record draft.
    if (metadataOnly) {
      setSlots(previous => active === 0 ? [data, previous[1]] : [previous[0], data]); return;
    }
    const other = active === 0 ? 1 : 0;
    if (slots[other] === data) return;
    setSlots(previous => other === 0 ? [data, previous[1]] : [previous[0], data]);
  }, [data, slots, active, metadataOnly]);
  const waiting = pending || visible !== data;
  const activeVolume = visible.manga?.volumes.find(volume => volume.id === visible.manga?.activeVolumeId);
  const title = visible.manga ? `${visible.collection.name}${activeVolume ? ` ${volumeLabel(activeVolume)}` : ""}` : visible.case.title;
  const privacy = data.case.privacy;
  const view = useExhibit(privacy, Boolean(heroArtwork(visible.collection) || (visible.manga ? activeVolume?.coverArtworkId : visible.case.front)));
  const info = showInfo && !view.focus;
  const showShelf = shelfOpen && !view.focus;
  const canBrowseShelf = !visible.manga && visible.collection.type !== "av" && shelfItems && shelfItems.length > 1
    && shelfItems.some(item => item.id === visible.collection.id) && actions.onOpenCollection;
  const hasArtStrip = workStripShown(visible.collection.type === "av", visible.artworks.length);
  const shelf = !view.focus && (!hasArtStrip || !view.showArtStrip) && canBrowseShelf;
  useBackHandler(() => view.setFocus(false), 15, areaVisible && view.focus);
  const focusButton = useRef<HTMLButtonElement>(null);
  const wasFocused = useRef(false);
  useLayoutEffect(() => {
    if (view.focus) root.current?.focus({ preventScroll: true });
    else if (wasFocused.current) focusButton.current?.focus({ preventScroll: true });
    wasFocused.current = view.focus;
  }, [view.focus]);
  return <WorkZoomProvider workId={visible.collection.id}><article data-design="graphite" data-stage={view.stage} data-focus={view.focus || undefined} data-shelf={shelf ? "" : undefined} ref={root} tabIndex={-1} className={`collection-work asset-viewer${info ? " asset-viewer--docked" : ""}`} aria-label={visible.manga ? "만화 작품 화면" : visible.collection.type === "av" ? "AV 작품 화면" : visible.collection.type === "movie" ? "영화 작품 화면" : "게임 작품 화면"} aria-busy={waiting || !entered}
    onKeyDown={event => {
      if (event.defaultPrevented || (event.target instanceof HTMLElement && event.target.closest("input,textarea,select,[contenteditable],.ui-menu,.work-stars,.work-record-menu"))) return;
      if (!event.altKey && !event.ctrlKey && !event.metaKey && !event.repeat && !event.nativeEvent.isComposing) {
        switch (event.key.toLowerCase()) {
          case "b": if (view.available) view.setArt(view.stage !== "artwork"); break;
          case "i": if (!view.focus) setInfo(value => !value); break;
          case "f": view.setFocus(!view.focus); break;
        }
      }
      if (view.focus && event.key === "Escape") { event.preventDefault(); view.setFocus(false); return; }
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") { event.preventDefault(); if (!waiting) actions.onStep(event.key === "ArrowLeft" ? -1 : 1); }
    }}>
    <header hidden={view.focus} className="asset-viewer__topbar" data-tauri-drag-region="deep">
      <Button className="asset-viewer__vbtn" size="icon" variant="ghost" aria-label={visible.manga ? "컬렉션으로 돌아가기" : "목록으로"} onClick={actions.onClose}><ArrowLeftIcon /></Button>
      <span className="asset-viewer__title"><strong role="heading" aria-level={1}>{title}</strong><small>{visible.manga ? editionName(visible.manga.editionIndex) : workMeta(visible.collection, visible.case.platform, visible.av)}</small></span>
      <span className="asset-viewer__spacer" />
      <IconButton className="asset-viewer__vbtn asset-viewer__favorite" pop label="쇼케이스" icon={SparklesIcon} activeIcon={SparklesSolidIcon} active={visible.collection.showcase} data-toggle-key={visible.collection.id} disabled={waiting} onClick={() => actions.onShowcase(visible.collection)} />
      <Button className="asset-viewer__vbtn" size="icon" variant="ghost" aria-label="편집" disabled={waiting} onClick={() => actions.onEdit(visible.collection)}><PencilIcon /></Button>
      <Menu label="작품 관리" disabled={waiting} trigger={<EllipsisHorizontalIcon />} items={actions.onManage(visible)} />
      {!view.focus && <ExhibitControls view={view} focusButton={focusButton} canSwitchStrip={!!canBrowseShelf && hasArtStrip} />}
      {visible.manga && <Button className={`asset-viewer__vbtn${shelfOpen ? " asset-viewer__vbtn--on" : ""}`} size="icon" variant="ghost" aria-label={shelfOpen ? "책장 숨기기" : "책장 보기"} aria-description={shelfOpen ? "책장 숨기기" : "책장 보기"} aria-pressed={shelfOpen} onClick={() => setShelfOpen(value => !value)}><BookOpenIcon aria-hidden="true" /></Button>}
      <Button className="asset-viewer__vbtn" size="icon" variant="ghost" aria-label="정보" aria-pressed={info} onClick={() => setInfo(value => !value)}><InformationCircleIcon /></Button>
    </header>
    {view.focus && <ExhibitControls view={view} />}
    {slots.map((slot, index) => slot && <div key={index} data-collection-id={slot.collection.id} className={`work-surface${info ? " work-surface--info" : ""}${slot.manga && !showShelf ? " work-surface--no-shelf" : ""}`} style={{ ...mangaShelfStyle(false), ...(index === active ? {} : { visibility: "hidden", pointerEvents: "none" }) }} inert={index !== active || waiting} aria-hidden={index !== active}>
      <WorkSurface data={index === active ? visible : slot} active={index === active} privacy={privacy} info={info} focus={view.focus} art={view.stage === "artwork"} shelfOpen={showShelf} onShowShelf={() => setShelfOpen(true)} actions={actions} onReady={() => {
        if (index === active) setEntered(true);
        else if (slot === requested.current) { setEntered(true); setActive(index as 0 | 1); root.current?.focus({ preventScroll: true }); }
      }} />
    </div>)}
    {shelf && <div className="work-shelf-frame" inert={waiting}>
      <DesktopWorkShelf items={shelfItems} currentId={visible.collection.id} privacy={privacy} onChoose={shelf} />
    </div>}
  </article></WorkZoomProvider>;
}
function WorkSurface({ data, active, privacy, info, focus, art, shelfOpen, onShowShelf, actions, onReady }: { data: CollectionWorkData; active: boolean; privacy: boolean; info: boolean; focus: boolean; art: boolean; shelfOpen: boolean; onShowShelf(): void; actions: WorkActions; onReady(): void }) {
  const stage = useRef<HTMLDivElement>(null);
  const bookTurn = useBookTurn();
  const [stageBox, setStageBox] = useState<StageBox>();
  useLayoutEffect(() => {
    const node = stage.current; if (!node) return;
    const measure = () => {
      const { width, height } = node.getBoundingClientRect();
      if (width > 0 && height > 0) setStageBox(previous => previous?.width === width && previous.height === height ? previous : { width, height });
    };
    measure();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(node);
    return () => observer?.disconnect();
  }, [info, data.collection.id]);
  const caseData = { ...data.case, privacy, discLabel: [data.av?.productCode, data.av?.maker, data.av?.label].filter(Boolean).join(" · ") };
  const jable = data.collection.type === "av" ? jableUrl(data.av?.productCode) : null;
  const heroId = heroArtwork(data.collection);
  const heroSrc = !privacy && heroId ? workArtworkUrl(heroId) : null;
  const activeVolume = data.manga?.volumes.find(volume => volume.id === data.manga?.activeVolumeId);
  const coverSrc = privacy ? null : data.collection.type === "av" ? data.case.front : activeVolume?.coverArtworkId ? workArtworkUrl(activeVolume.coverArtworkId) : null;
  const presentation = JSON.stringify([data.collection.id, data.manga?.activeVolumeId, activeVolume?.spineScan, data.case.front, data.case.spine, data.case.back, heroSrc, coverSrc, data.artworks, privacy]);
  const objectPresentation = JSON.stringify([data.collection.id, data.manga?.activeVolumeId, activeVolume?.spineScan, data.case.front, data.case.spine, data.case.back, data.case.platform, coverSrc, privacy]);
  const ready = useWorkSurfaceReady(presentation, !heroSrc, !coverSrc, onReady, objectPresentation);
  const [mode, setMode] = useState("case");
  const [picked, setPicked] = useState("case");
  // Counts the user's moves that visibly open or close the case; each one plays its case sound.
  const [caseTurn, setCaseTurn] = useState(0);
  const flatReady = useRef(false);
  useEffect(() => { setMode("case"); setPicked("case"); flatReady.current = false; }, [data.collection.id]);
  const desired = useRef(picked); desired.current = picked;
  const artworkIndex = data.artworks.findIndex(item => item.id === picked);
  const artwork = artworkIndex >= 0 ? data.artworks[artworkIndex] : undefined;
  const artworkPrefetchSources = privacy || artworkIndex < 0
    ? []
    : [data.artworks[artworkIndex + 1], data.artworks[artworkIndex - 1], data.artworks[artworkIndex + 2]]
        .filter((item): item is WorkArtworkSummary => Boolean(item))
        .map(item => workArtworkUrl(item.id));
  function pick(next: string, user = true) {
    setPicked(next);
    if (!(next === "case" || next === "open" || privacy || (next === "flat" && flatReady.current))) return;
    // Views that hide the case (flat sheet, artwork) close it silently.
    if (user && (next === "open" ? mode !== "open" : next === "case" && mode === "open")) setCaseTurn(turn => turn + 1);
    setMode(next);
  }
  const isObject = mode === "case" || mode === "open";
  const fallback = art && !privacy && !heroSrc && !coverSrc && !data.manga ? data.case.front : null;
  const meta = data.manga ? ["만화", activeVolume && volumeLabel(activeVolume)].filter(Boolean).join(" · ") : workMeta(data.collection, data.case.platform, data.av);
  const record = data.record ?? defaultRecord(data.collection);
  return <>
    {fallback && <div className="work-cover-band"><WorkBackdrop src={fallback} /></div>}
    {coverSrc && <div className={`work-cover-band${data.collection.type === "av" ? " work-cover-band--av" : ""}${info ? " work-cover-band--info" : ""}`}><WorkBackdrop key={coverSrc} src={coverSrc} onReady={() => ready("backdrop")} /></div>}
    {heroSrc && <HeroBand src={heroSrc} manga={Boolean(data.manga)} readable onReady={() => ready("hero")} />}
    {data.manga ? <><MangaStage manga={data.manga} privacy={privacy} title={data.collection.name} author={data.collection.author} turn={bookTurn} painted={active} onPick={id => actions.onPickVolume?.(id)} onReady={() => ready("object")} /><MangaBookcase key={data.collection.id} hidden={!shelfOpen} title={data.collection.name} author={data.collection.author} publisher={data.collection.publisher} onReady={() => ready("strip")} manga={data.manga} privacy={privacy} onPick={id => actions.onPickVolume?.(id)} onEnlarge={actions.onEnlargeManga && (volumeId => {
      // The volume viewer opens only on a volume with a cover; the book sound goes with it.
      if (data.manga?.volumes.some(volume => volume.id === volumeId && volume.coverArtworkId)) playCaseSound("book", "open");
      actions.onEnlargeManga?.(volumeId);
    })} />{!shelfOpen && !focus && <button type="button" className="work-shelf-reveal" aria-label="책장 꺼내기" onClick={onShowShelf}><ChevronUpIcon aria-hidden="true" /><span>책장</span></button>}</> : <>
    <WorkZoomStage stageRef={stage} className={`work-stage${workStripShown(data.collection.type === "av", data.artworks.length) ? "" : " work-stage--no-strip"}`} enabled={isObject || mode === "flat"} onEmptyClick={() => { if (mode !== "case" || picked !== "case") pick("case"); }}>
      <WorkZoomObject>
      <div style={isObject ? undefined : { position: "absolute", inset: 0, visibility: "hidden", pointerEvents: "none" }} className="work-case-slot" inert={!isObject} aria-hidden={!isObject}>
        <CollectionCase readyKey={objectPresentation} data={caseData} large stageBox={stageBox} open={mode === "open"} sound={active ? { turn: caseTurn, work: data.collection.id } : undefined} onOpenChange={open => pick(open ? "open" : "case")} initialAngle={handedCaseAngle(data.collection.id)} onDiscHold={jable && actions.onOpenJable ? () => actions.onOpenJable?.(jable) : undefined}
          backContent={{ hero: heroSrc, overview: data.collection.overview,
            screenshots: data.artworks.filter(art => art.kind === "screenshot").slice(0, 3).map(art => workArtworkThumbnailUrl(art.id)),
            facts: backFacts(data.collection, data.av),
            publisher: data.collection.type === "av" ? data.av?.maker : data.collection.type === "movie" ? data.collection.productionCompany : data.collection.publisher,
            platformName: data.collection.type === "game" ? record.ownedPlatform || data.collection.platforms?.split("·")[0]?.trim() : null }}
          inside={<CaseInside title={data.collection.name} type={data.collection.type} hero={heroSrc} front={caseData.front} privacy={privacy} record={insideRecord(data.collection, record)} facts={insideFacts(data.collection, data.av)}
            people={data.av?.people.map(person => ({ ...person, name: performerName(person).primary, nameJa: performerName(person).secondary, portrait: person.portrait ? <AvPortrait portrait={person.portrait} name={person.displayName} size="performer" /> : null }))} />}
          onReady={() => ready("object")} />
      </div>
      {data.collection.type === "av" && <div className="work-flat-slot" style={mode === "flat" ? undefined : { visibility: "hidden", pointerEvents: "none" }} aria-hidden={mode !== "flat"} inert={mode !== "flat"}><FlatJacket key={data.collection.id} data={caseData} stageBox={stageBox} onReady={() => { flatReady.current = true; if (desired.current === "flat") setMode("flat"); }} /></div>}
      </WorkZoomObject>
      {artwork && <div className="work-art" style={mode === "case" || mode === "open" || mode === "flat" ? { visibility: "hidden", pointerEvents: "none" } : undefined} aria-hidden={mode === "case" || mode === "open" || mode === "flat"}>{privacy ? <span className="privacy-mask" aria-label="비공개 모드" /> : <StableImage src={workArtworkUrl(artwork.id)} prefetchSources={artworkPrefetchSources} alt={`${data.case.title} ${artwork.kind === "screenshot" ? "스크린샷" : "아트워크"}`} draggable={false} onLoad={async event => {
        const image = event.currentTarget; try { await image.decode?.(); } catch { /* Settled artwork remains navigable. */ }
        if (desired.current === artwork.id) setMode(artwork.id);
      }} onError={() => { if (desired.current === artwork.id) setMode(artwork.id); }} onPreloadError={() => { pick("case", false); }} />}</div>}
      {/* Wide edge targets and the strip belong to the immersive media viewer. */}
      <button className="asset-viewer__edge asset-viewer__edge--left" aria-label="이전 작품" disabled={data.position <= 1} onClick={() => actions.onStep(-1)}><ChevronLeftIcon /></button>
      <button className="asset-viewer__edge asset-viewer__edge--right" aria-label="다음 작품" disabled={data.position >= data.total} onClick={() => actions.onStep(1)}><ChevronRightIcon /></button>
    </WorkZoomStage>
    <WorkStrip onReady={() => ready("strip")} av={data.collection.type === "av"} mode={picked} frontThumbnailUrl={caseData.front} artworks={data.artworks} privacy={privacy} onPick={pick} />
    </>}
    <aside className="asset-viewer__dock work-dock" aria-label="작품 정보" style={info ? undefined : { visibility: "hidden", pointerEvents: "none" }} aria-hidden={!info} inert={!info}><div className="asset-viewer__dock-body">
      <div className="exhibit-identity">
        {meta && <small>{meta}</small>}
        <strong>{data.case.title}</strong>
        {data.collection.originalTitle && data.collection.originalTitle !== data.case.title && <span>{data.collection.originalTitle}</span>}
        {data.manga && <ExhibitAction book={bookTurn} />}
      </div>
      {data.manga && !privacy && actions.onPickVolume && <VolumeCovers manga={data.manga} thumbnail={workArtworkThumbnailUrl} onPick={actions.onPickVolume} />}
      {data.manga?.ownership}<WorkInfo visible={active && info} collection={data.collection} av={data.av} related={data.related} tmdb={data.tmdb} record={record}
      onSave={edit => actions.onSave(data.collection, edit)} onOpenPerson={actions.onOpenPerson} onOpenCollection={actions.onOpenCollection} onCopyCode={code => actions.onCopyCode(code)} />{data.manga?.management}</div></aside>
  </>;
}
