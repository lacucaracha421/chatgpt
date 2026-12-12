import { ArrowsPointingInIcon, ArrowsPointingOutIcon, ArrowPathIcon, PhotoIcon, RectangleStackIcon } from "@heroicons/react/24/outline";
import { useState, type Ref } from "react";
import { Button } from "../../shared/ui/Button";
import { volumeLabel } from "../collectionFormat";
import type { BookTurn } from "./MangaBook";
import type { MangaWorkData } from "./MangaBookcase";
import "./workExhibit.css";

export function useExhibit(privacy: boolean, hasArt: boolean) {
  const [art, setArt] = useState(false);
  const [showArtStrip, setShowArtStrip] = useState(false);
  const [focus, setFocus] = useState(false);
  const available = !privacy && hasArt;
  return { stage: available && art ? "artwork" : "studio", available, setArt, focus, setFocus, showArtStrip, setShowArtStrip };
}

export type Exhibit = ReturnType<typeof useExhibit>;

export function ExhibitControls({ view, focusButton, canSwitchStrip }: { canSwitchStrip?: boolean; view: Exhibit; focusButton?: Ref<HTMLButtonElement> }) {
  return <div className="exhibit-controls">
    {!view.focus && canSwitchStrip && <Button size="icon" variant="ghost" onClick={() => view.setShowArtStrip(!view.showArtStrip)}
      title={view.showArtStrip ? "작품 선반 보기" : "작품 이미지 보기"} aria-label={view.showArtStrip ? "작품 선반 보기" : "작품 이미지 보기"}>
      {view.showArtStrip ? <RectangleStackIcon /> : <PhotoIcon />}
    </Button>}
    {!view.focus && <div role="group" aria-label="전시 배경" className="exhibit-background">
      <Button size="sm" variant="ghost" aria-pressed={view.stage === "studio"} onClick={() => view.setArt(false)}>스튜디오</Button>
      <Button size="sm" variant="ghost" aria-pressed={view.stage === "artwork"} disabled={!view.available} onClick={() => view.setArt(true)}>아트워크</Button>
    </div>}
    <Button ref={focusButton} size="icon" variant="ghost" aria-label={view.focus ? "집중 감상 종료" : "집중 감상"} title={view.focus ? "집중 감상 종료 (Esc)" : "집중 감상"} onClick={() => view.setFocus(!view.focus)}>
      {view.focus ? <ArrowsPointingInIcon /> : <ArrowsPointingOutIcon />}
    </Button>
  </div>;
}

export function ExhibitAction({ book }: { book: BookTurn }) {
  return <Button variant="primary" className="exhibit-action" onClick={book.flip}>
    <ArrowPathIcon />{book.isBack ? "앞표지 보기" : "뒤표지 보기"}
  </Button>;
}

// Only request the five covers around the displayed volume. The bookcase still reaches every volume.
export function VolumeCovers({ manga, thumbnail, onPick }: {
  manga: MangaWorkData; thumbnail(id: string): string | null; onPick(id: string): void;
}) {
  const current = manga.volumes.findIndex(volume => volume.id === manga.activeVolumeId);
  if (current < 0 || manga.volumes.length < 2) return null;
  const start = Math.max(0, Math.min(current - 2, manga.volumes.length - 5));
  const covers = manga.volumes.slice(start, start + 5).map(volume => ({
    volume, src: volume.coverArtworkId ? thumbnail(volume.coverArtworkId) : null,
  }));
  if (!covers.some(cover => cover.src)) return null;
  return <section className="exhibit-volumes" aria-label="권별 표지">
    <div><strong>권별 표지</strong><span>{current + 1} / {manga.volumes.length}</span></div>
    <div>{covers.map(({ volume, src }) => {
      const label = volumeLabel(volume);
      return <button type="button" key={volume.id} aria-label={label + " 표지 선택"} title={label}
        aria-pressed={volume.id === manga.activeVolumeId} onClick={() => onPick(volume.id)}>
        <span>{src && <img key={src} src={src} alt="" draggable={false} onError={event => { event.currentTarget.hidden = true; }} />}</span>
        <small>{label}</small>
      </button>;
    })}</div>
  </section>;
}
