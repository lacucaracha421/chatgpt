import { useEffect, useState } from "react";
import { useCatalogMasked } from "../privacy/catalogMask";
import { BookmarkToggle } from "../shared/ui/BookmarkToggle";
import { Badge } from "../shared/ui/Badge";
import { Skeleton } from "../shared/ui/Skeleton";
import { StableImage } from "../shared/ui/StableImage";
import { Menu } from "../shared/ui/Menu";
import { EllipsisHorizontalIcon } from "@heroicons/react/24/outline";

export type MangaCardProps = {
  title: string;
  displayTitle?: string;
  artist?: string;
  pageCount: number;
  coverUrl: string | null;
  privacyMode?: boolean;
  opening?: boolean;
  onOpen: (opener: HTMLButtonElement) => void;
  onRead?: (opener: HTMLButtonElement) => void;
  selected?: boolean;
  bookmarked?: boolean;
  savedEdition?: boolean;
  bookmarkPending?: boolean;
  onBookmark?: () => void;
  onRefreshThumbnail?: () => void;
  refreshingThumbnail?: boolean;
};

/** Shared cover object: the corner bookmark and page badge belong to the artwork. */
export function MangaCard({ title, displayTitle = title, artist, pageCount, coverUrl, privacyMode, opening, onOpen, onRead, selected, bookmarked, savedEdition, bookmarkPending, onBookmark, onRefreshThumbnail, refreshingThumbnail }: MangaCardProps) {
  return <article className="manga-card">
    {onRefreshThumbnail && <div className="manga-card__menu"><Menu label={`${title} 관리`} trigger={<EllipsisHorizontalIcon aria-hidden="true" />} items={[
      { id: "refresh-thumbnail", label: "썸네일 갱신", disabled: refreshingThumbnail, onSelect: onRefreshThumbnail },
    ]} /></div>}
    <button type="button" className="manga-card__body" aria-label={`${title} 상세 보기`} aria-pressed={selected} disabled={opening} onClick={event => {
      // One click opens the detail at once (user 2026-10-05); the second click of a double click
      // is ignored here so only the double click's reader opens.
      if (event.detail <= 1 || !onRead) onOpen(event.currentTarget);
    }} onDoubleClick={onRead ? event => onRead(event.currentTarget) : undefined}>
      <span className="manga-card__frame ui-selectable-media" aria-selected={selected ?? false}>
        <MangaCover src={coverUrl} title={title} privacyMode={privacyMode} className="manga-card__cover ui-reticle" reportBusy={false} />
        <Badge variant="scrim" className="manga-card__pages">{pageCount}p</Badge>
        {selected && <span className="ui-selection-check" aria-hidden="true" />}
      </span>
      <strong className="manga-card__title" aria-description={displayTitle !== title ? title : undefined}>{displayTitle}</strong>
      <span className="manga-card__artist">{artist?.trim()}</span>
    </button>
    {onBookmark && <BookmarkToggle form="corner" className="manga-card__bookmark" bookmarked={!!bookmarked}
      label={`${title} ${bookmarked ? "북마크 해제" : "북마크"}`}
      aria-description={savedEdition ? "북마크된 판본 있음" : undefined} data-saved-edition={savedEdition || undefined}
      disabled={bookmarkPending} onClick={onBookmark} />}
  </article>;
}

export function MangaCover({ src, title, privacyMode, className = "", reportBusy = true }: { src: string | null; title: string; privacyMode?: boolean; className?: string; reportBusy?: boolean }) {
  const [loadedSrc, setLoadedSrc] = useState<string | null>(null);
  const [failedSrc, setFailedSrc] = useState<string | null>(null);
  const [retryingSrc, setRetryingSrc] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const masked = useCatalogMasked(privacyMode);
  useEffect(() => {
    setFailedSrc(null);
    setRetryingSrc(null);
    setAttempt(0);
  }, [src, masked]);
  useEffect(() => {
    if (!retryingSrc || retryingSrc !== src) return;
    const timer = window.setTimeout(() => {
      setRetryingSrc(null);
      setAttempt(1);
    }, 1200);
    return () => window.clearTimeout(timer);
  }, [retryingSrc, src]);
  if (masked) return <Skeleton className={`${className} privacy-mask`} label="비공개 모드" />;
  const handleError = (erroredSrc: string | null) => {
    if (!erroredSrc || erroredSrc !== src) return;
    setLoadedSrc(null);
    if (attempt === 0) setRetryingSrc(erroredSrc);
    else setFailedSrc(erroredSrc);
  };
  const showImage = Boolean(src && src !== failedSrc && src !== retryingSrc);
  // Lazy grid covers must not hold area readiness; the area prepares its viewport images.
  return <span className={`${className} manga-cover`} aria-busy={reportBusy ? Boolean(src && src !== loadedSrc && src !== failedSrc) : undefined}>
    {showImage && <StableImage key={attempt} src={src!} alt={`${title} 표지`} referrerPolicy="no-referrer" draggable={false}
      loading="lazy" className="manga-cover__image" style={loadedSrc ? undefined : { visibility: "hidden" }}
      onLoad={(event) => setLoadedSrc(event.currentTarget.getAttribute("src"))}
      onError={(event) => handleError(event.currentTarget.getAttribute("src"))}
      onPreloadError={() => handleError(src)} />}
  </span>;
}

/** `more` is the row shown under loaded cards while the next page arrives: the same columns, one row tall. */
export function MangaSkeletonGrid({ more = false }: { more?: boolean } = {}) {
  return <div className={more ? "manga-grid manga-grid--more" : "manga-grid"} aria-label={more ? "다음 망가 불러오는 중" : "망가 불러오는 중"}>
    {Array.from({ length: 12 }, (_, index) => <div className="manga-card manga-card--skeleton" key={index}>
      <Skeleton className="manga-card__frame" label="표지" />
      <Skeleton className="manga-card__title" label="제목" />
      <Skeleton className="manga-card__artist" label="작가" />
    </div>)}
  </div>;
}
