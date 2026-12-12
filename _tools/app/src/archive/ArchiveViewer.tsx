import {
  ArrowDownTrayIcon,
  ArrowLeftIcon,
  ArrowTopRightOnSquareIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  EyeSlashIcon,
  FolderOpenIcon,
  HeartIcon as HeartOutlineIcon,
  TagIcon,
  TrashIcon,
  XMarkIcon,
} from "@heroicons/react/24/outline";
import { HeartIcon as HeartSolidIcon } from "@heroicons/react/24/solid";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import { archiveMediaUrl, archivePreviewUrl, archiveThumbnailUrl } from "../assets/mediaUrl";
import { useMediaViewChanged } from "../library/mediaViewChanged";
import { popToggle } from "../shared/motion/togglePop";
import { Button } from "../shared/ui/Button";
import { Dialog } from "../shared/ui/Dialog";
import { EmptyState } from "../shared/ui/EmptyState";
import { IconButton } from "../shared/ui/IconButton";
import { Skeleton } from "../shared/ui/Skeleton";
import { StableImage } from "../shared/ui/StableImage";
import {
  CenteredFilmstrip,
  filmstripControlsOffset,
  type StripItem,
} from "../shared/viewer/CenteredFilmstrip";
import {
  NO_VIEWER_ZONES,
  sameViewerZones,
  viewerZonesAt,
  viewerZonesShown,
  type ViewerZoneSet,
} from "../shared/viewer/viewerZones";
import {
  VIDEO_SEEK_STEP_SECONDS,
  VideoPlayerSurface,
  type VideoPlayerAsset,
  type VideoPlayerHandle,
} from "../video/VideoPlayer";
import { formatBytes, formatDurationMs } from "./format";
import type { ArchiveItem } from "./types";

const VIEWER_CHROME_IDLE_MS = 1_200;
const VIEWER_MAX_ZOOM = 8;
export const ARCHIVE_PREVIEW_MAX_EDGE = 2_560;
export const ARCHIVE_OPENED_DWELL_MS = 300;
const WHEEL_STEP_DELTA = 40;
const WHEEL_STEP_COOLDOWN_MS = 180;
const FILMSTRIP_HEIGHT = 124;

function archiveImageSrc(entry: ArchiveItem, preferOriginal = false): string {
  if (preferOriginal) return archiveMediaUrl(entry.id);
  if (entry.extension.toLowerCase() === "gif" || entry.fileName.toLowerCase().endsWith(".gif")) {
    return archiveMediaUrl(entry.id);
  }
  const hasKnownDims = entry.width != null && entry.height != null && entry.width > 0 && entry.height > 0;
  if (hasKnownDims && Math.max(entry.width!, entry.height!) <= ARCHIVE_PREVIEW_MAX_EDGE) {
    return archiveMediaUrl(entry.id);
  }
  const stageMax = typeof window !== "undefined" ? Math.max(window.innerWidth, window.innerHeight) : 0;
  if (stageMax > ARCHIVE_PREVIEW_MAX_EDGE) return archiveMediaUrl(entry.id);
  return `${archivePreviewUrl(entry.id, ARCHIVE_PREVIEW_MAX_EDGE)}?v=${entry.mtimeMs}-${entry.byteSize}`;
}

// Stable module-level reference so VideoPlayerSurface never reloads <video> on re-renders.
const resolveArchivePlaybackUrl = async (itemId: string) => archiveMediaUrl(itemId);

function isSpace(event: { key: string; code: string }): boolean {
  return event.key === " " || event.code === "Space";
}

function isTextTarget(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    Boolean(target.closest("input:not([type=range]),select,textarea,[contenteditable=true]"))
  );
}

function isRangeTarget(target: EventTarget | null): boolean {
  return target instanceof HTMLInputElement && target.type === "range";
}

type Props = {
  items: ArchiveItem[];
  index: number;
  totalCount?: number;
  privacyMode: boolean;
  onIndexChange: (nextIndex: number) => void;
  onClose: () => void;
  onToggleFavorite: (item: ArchiveItem) => void;
  onEditTags?: (item: ArchiveItem) => void;
  onImportToLibrary?: (item: ArchiveItem) => void;
  onOpenExternal: (item: ArchiveItem) => void;
  onRevealItem: (item: ArchiveItem) => void;
  onRequestTrash?: (item: ArchiveItem) => void;
  onSavePlayback: (itemId: string, resumeMs: number | null, markOpened: boolean) => void;
  onVideoDurationKnown?: (
    itemId: string,
    durationMs: number,
    width: number | null,
    height: number | null,
  ) => void;
  onNearEnd?: () => void;
};

export function ArchiveViewer({
  items,
  index,
  totalCount,
  privacyMode,
  onIndexChange,
  onClose,
  onToggleFavorite,
  onEditTags,
  onImportToLibrary,
  onOpenExternal,
  onRevealItem,
  onRequestTrash,
  onSavePlayback,
  onVideoDurationKnown,
  onNearEnd,
}: Props) {
  const item = items[index];
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const playerRef = useRef<VideoPlayerHandle | null>(null);
  const chromeRef = useRef<HTMLDivElement | null>(null);
  const favoriteButtonRef = useRef<HTMLButtonElement | null>(null);
  const stageRef = useRef<HTMLDivElement | null>(null);
  const detachWheelRef = useRef<(() => void) | null>(null);
  const wheelHandlerRef = useRef<(event: globalThis.WheelEvent) => void>(() => undefined);

  const lastSavedRef = useRef<{ itemId: string; ms: number }>({ itemId: "", ms: 0 });
  const resumeAppliedForRef = useRef<string | null>(null);
  const nearEndLengthRef = useRef<number | null>(null);
  const wheelRef = useRef({ accumulated: 0, lastStepAt: 0 });

  // Pointer-zone chrome visibility matching AssetViewer (viewerZones.ts)
  const pointerZonesRef = useRef<ViewerZoneSet>(NO_VIEWER_ZONES);
  const pointerOverRef = useRef({ top: false, left: false, right: false, bottom: false });
  const stripActiveRef = useRef(false);
  const keyboardFocusRef = useRef(false);
  const chromeTimerRef = useRef<number | null>(null);
  const [zones, setZones] = useState<ViewerZoneSet>(NO_VIEWER_ZONES);

  const [videoPlaying, setVideoPlaying] = useState(false);
  const [videoError, setVideoError] = useState(false);
  const [imageFailed, setImageFailed] = useState(false);
  const [replacementFailed, setReplacementFailed] = useState(false);
  const [resumedNoticeMs, setResumedNoticeMs] = useState<number | null>(null);
  const [originalUnlockedFor, setOriginalUnlockedFor] = useState<string | null>(null);
  const prevIndexRef = useRef(index);
  const directionRef = useRef<1 | -1>(1);
  if (index >= 0 && prevIndexRef.current >= 0 && index !== prevIndexRef.current) {
    directionRef.current = index > prevIndexRef.current ? 1 : -1;
  }
  prevIndexRef.current = index;
  useMediaViewChanged(item?.id, Boolean(item));

  // Ctrl+wheel image zoom & drag pan (matching AssetViewer)
  const [zoom, setZoom] = useState({ scale: 1, x: 0, y: 0 });
  const panRef = useRef<{ pointerId: number; x: number; y: number } | null>(null);
  const panDeltaRef = useRef({ x: 0, y: 0 });
  const panFrameRef = useRef<number | null>(null);

  const flushPan = useCallback(() => {
    if (panFrameRef.current !== null) window.cancelAnimationFrame(panFrameRef.current);
    panFrameRef.current = null;
    const { x, y } = panDeltaRef.current;
    panDeltaRef.current = { x: 0, y: 0 };
    if (x || y) setZoom((current) => ({ ...current, x: current.x + x, y: current.y + y }));
  }, []);

  const attachStage = useCallback((stage: HTMLDivElement | null) => {
    detachWheelRef.current?.();
    detachWheelRef.current = null;
    stageRef.current = stage;
    if (!stage) return;
    const listener = (event: globalThis.WheelEvent) => wheelHandlerRef.current(event);
    stage.addEventListener("wheel", listener, { passive: false });
    detachWheelRef.current = () => stage.removeEventListener("wheel", listener);
  }, []);

  const refreshZones = useCallback(() => {
    const root = chromeRef.current;
    const focusIn = (selector: string) =>
      keyboardFocusRef.current && Boolean(root?.querySelector(selector)?.contains(document.activeElement));
    const menuOpen = Boolean(root?.querySelector('.asset-viewer__topbar .ui-menu__trigger[data-state="open"]'));
    const next = viewerZonesShown(pointerZonesRef.current, {
      top: pointerOverRef.current.top || menuOpen || focusIn(".asset-viewer__topbar"),
      left: pointerOverRef.current.left || focusIn(".asset-viewer__edge--left"),
      right: pointerOverRef.current.right || focusIn(".asset-viewer__edge--right"),
      bottom: pointerOverRef.current.bottom || stripActiveRef.current || focusIn(".asset-viewer__filmstrip"),
    });
    setZones((current) => (sameViewerZones(current, next) ? current : next));
    return menuOpen;
  }, []);

  const armIdle = useCallback(() => {
    if (chromeTimerRef.current !== null) window.clearTimeout(chromeTimerRef.current);
    chromeTimerRef.current = window.setTimeout(() => {
      chromeTimerRef.current = null;
      pointerZonesRef.current = NO_VIEWER_ZONES;
      if (refreshZones()) armIdle();
    }, VIEWER_CHROME_IDLE_MS);
  }, [refreshZones]);

  const revealChrome = useCallback(() => {
    refreshZones();
    armIdle();
  }, [armIdle, refreshZones]);

  useEffect(() => {
    return () => {
      if (chromeTimerRef.current !== null) window.clearTimeout(chromeTimerRef.current);
      chromeTimerRef.current = null;
      pointerZonesRef.current = NO_VIEWER_ZONES;
      detachWheelRef.current?.();
      detachWheelRef.current = null;
    };
  }, []);

  const hasPrev = index > 0;
  const hasNext = index < items.length - 1;
  const showFilmstrip = Boolean(item && items.length > 1);

  const stripItems = useMemo<StripItem[]>(
    () =>
      items.map((entry) => ({
        id: entry.id,
        width: entry.width ?? (entry.mediaKind === "video" ? 16 : 4),
        height: entry.height ?? (entry.mediaKind === "video" ? 10 : 5),
      })),
    [items],
  );

  const flushResume = useCallback(() => {
    const video = videoRef.current;
    if (!item || item.mediaKind !== "video" || !video || !Number.isFinite(video.currentTime)) return;
    const ms = Math.floor(video.currentTime * 1000);
    const durationMs = Number.isFinite(video.duration) ? Math.floor(video.duration * 1000) : 0;
    const normalized = durationMs > 10_000 && ms >= durationMs - 3_000 ? 0 : ms;
    if (lastSavedRef.current.itemId === item.id && Math.abs(lastSavedRef.current.ms - normalized) < 1_500) {
      return;
    }
    lastSavedRef.current = { itemId: item.id, ms: normalized };
    onSavePlayback(item.id, normalized, false);
  }, [item, onSavePlayback]);

  const flushResumeRef = useRef(flushResume);
  flushResumeRef.current = flushResume;

  const handleClose = useCallback(() => {
    flushResumeRef.current();
    onClose();
  }, [onClose]);

  const stepTo = useCallback(
    (nextIndex: number) => {
      if (nextIndex < 0 || nextIndex >= items.length || nextIndex === index) return;
      flushResumeRef.current();
      onIndexChange(nextIndex);
    },
    [items.length, index, onIndexChange],
  );

  // Reset per-item state and record open telemetry after a short dwell so rapid arrow stepping skips DB writes.
  useEffect(() => {
    if (!item) return;
    setVideoError(false);
    setImageFailed(false);
    setReplacementFailed(false);
    setVideoPlaying(false);
    setResumedNoticeMs(null);
    setOriginalUnlockedFor(null);
    setZoom((current) => (current.scale === 1 && current.x === 0 && current.y === 0 ? current : { scale: 1, x: 0, y: 0 }));
    if (panFrameRef.current !== null) window.cancelAnimationFrame(panFrameRef.current);
    panFrameRef.current = null;
    panDeltaRef.current = { x: 0, y: 0 };
    panRef.current = null;
    resumeAppliedForRef.current = null;
    lastSavedRef.current = { itemId: item.id, ms: item.resumeMs };
    const openedItemId = item.id;
    const openTimer = window.setTimeout(() => {
      onSavePlayback(openedItemId, null, true);
    }, ARCHIVE_OPENED_DWELL_MS);
    return () => {
      window.clearTimeout(openTimer);
      flushResumeRef.current();
    };
  }, [item?.id]);

  // Automatically load the next page before reaching the end of the loaded items (matching AssetViewer)
  useEffect(() => {
    if (!item || index < 0 || !onNearEnd || index < items.length - 5 || nearEndLengthRef.current === items.length) {
      return;
    }
    nearEndLengthRef.current = items.length;
    onNearEnd();
  }, [item, index, items.length, onNearEnd]);

  // Auto-dismiss resume pill gently after 4.5s
  useEffect(() => {
    if (resumedNoticeMs === null) return;
    const timer = window.setTimeout(() => setResumedNoticeMs(null), 4_500);
    return () => window.clearTimeout(timer);
  }, [resumedNoticeMs]);

  // Periodic resume save every 5 seconds while playing
  useEffect(() => {
    if (!item || item.mediaKind !== "video") return;
    const timer = window.setInterval(() => {
      const video = videoRef.current;
      if (video && !video.paused && !video.ended) {
        flushResumeRef.current();
      }
    }, 5_000);
    return () => window.clearInterval(timer);
  }, [item?.id, item?.mediaKind]);

  const videoAsset = useMemo<VideoPlayerAsset | null>(
    () =>
      item && item.mediaKind === "video"
        ? {
            id: item.id,
            title: item.fileName,
            originalName: item.fileName,
            media: { durationMs: item.durationMs ?? 0, scrubFrameCount: 0 },
          }
        : null,
    [item],
  );

  if (!item) return null;

  const direction = directionRef.current;
  const prefetchSources = privacyMode
    ? []
    : [direction, -direction, direction * 2, direction * 3]
        .map((offset) => items[index + offset])
        .filter((candidate): candidate is ArchiveItem => Boolean(candidate && candidate.mediaKind === "image"))
        .map((candidate) => archiveImageSrc(candidate, false));
  const total =
    totalCount != null && Number.isFinite(totalCount) && totalCount >= items.length
      ? totalCount
      : items.length;
  const mediaUrl = archiveMediaUrl(item.id);
  const currentImageSrc =
    item.mediaKind === "image" ? archiveImageSrc(item, originalUnlockedFor === item.id) : mediaUrl;
  const seekable = item.mediaKind === "video" && !privacyMode && !videoError;
  const zoomable = item.mediaKind === "image" && !privacyMode && !imageFailed;
  const filmstripVisible = showFilmstrip && !videoPlaying && (zones.bottom || seekable);

  const metaParts = [
    item.folderRelPath || null,
    formatBytes(item.byteSize),
    item.width && item.height ? `${item.width}×${item.height}` : null,
    item.durationMs ? formatDurationMs(item.durationMs) : null,
    item.tags.length > 0 ? item.tags.map((t) => `#${t}`).join(" ") : null,
  ].filter(Boolean);
  const metaLabel = metaParts.join(" · ");

  const overlayHover = (zone: "top" | "left" | "right" | "bottom") => ({
    onPointerEnter: () => {
      pointerOverRef.current[zone] = true;
      refreshZones();
    },
    onPointerLeave: () => {
      pointerOverRef.current[zone] = false;
      if (zone === "bottom") pointerZonesRef.current = { ...pointerZonesRef.current, bottom: true };
      revealChrome();
    },
  });

  wheelHandlerRef.current = (event) => {
    if (event.target instanceof HTMLElement && event.target.closest(".centered-filmstrip, .ui-menu")) return;
    if (event.ctrlKey) {
      event.preventDefault();
      if (!zoomable || !stageRef.current) return;
      const bounds = stageRef.current.getBoundingClientRect();
      const px = event.clientX - (bounds.left + bounds.width / 2);
      const py = event.clientY - (bounds.top + bounds.height / 2);
      flushPan();
      setZoom((current) => {
        const scale = Math.min(VIEWER_MAX_ZOOM, Math.max(1, current.scale * Math.exp(-event.deltaY * 0.002)));
        if (scale === 1) return { scale: 1, x: 0, y: 0 };
        const ratio = scale / current.scale;
        return { scale, x: px - (px - current.x) * ratio, y: py - (py - current.y) * ratio };
      });
      if (event.deltaY < 0) setOriginalUnlockedFor(item.id);
      return;
    }
    if (Math.abs(event.deltaY) <= Math.abs(event.deltaX)) return;
    event.preventDefault();
    const state = wheelRef.current;
    const now = performance.now();
    if (Math.sign(event.deltaY) !== Math.sign(state.accumulated)) state.accumulated = 0;
    state.accumulated += event.deltaY;
    if (Math.abs(state.accumulated) < WHEEL_STEP_DELTA || now - state.lastStepAt < WHEEL_STEP_COOLDOWN_MS) return;
    const forward = state.accumulated > 0;
    state.accumulated = 0;
    state.lastStepAt = now;
    stepTo(forward ? index + 1 : index - 1);
  };

  const handleVideoLoadedMetadata = () => {
    const video = videoRef.current;
    if (!video) return;
    if (
      Number.isFinite(video.duration) &&
      video.duration > 0 &&
      (!item.durationMs || item.durationMs <= 0)
    ) {
      onVideoDurationKnown?.(
        item.id,
        Math.round(video.duration * 1000),
        video.videoWidth > 0 ? video.videoWidth : null,
        video.videoHeight > 0 ? video.videoHeight : null,
      );
    }
    if (resumeAppliedForRef.current === item.id) return;
    resumeAppliedForRef.current = item.id;
    if (item.resumeMs <= 2_000 || video.currentTime >= 1) return;
    const targetSec = item.resumeMs / 1000;
    if (Number.isFinite(video.duration) && targetSec < Math.max(0, video.duration - 3)) {
      video.currentTime = targetSec;
      setResumedNoticeMs(item.resumeMs);
    }
  };

  const restartFromBeginning = () => {
    const video = videoRef.current;
    if (!video) return;
    video.currentTime = 0;
    setResumedNoticeMs(null);
    onSavePlayback(item.id, 0, false);
  };

  return (
    <Dialog
      open
      variant="fullscreen"
      title={item.fileName}
      onClose={handleClose}
      onKeyUp={(event) => {
        if (seekable && isSpace(event) && !isTextTarget(event.target)) event.preventDefault();
      }}
      onKeyDown={(event) => {
        if (isTextTarget(event.target)) return;
        const plain = !event.altKey && !event.ctrlKey && !event.metaKey;
        const arrow = event.key === "ArrowLeft" || event.key === "ArrowRight";

        // On video, Left/Right seeks ±5s (identical to AssetViewer); previous/next stays on wheel, filmstrip, and edge buttons.
        if (arrow && seekable && plain) {
          if (isRangeTarget(event.target)) return;
          event.preventDefault();
          playerRef.current?.seekBy(
            event.key === "ArrowLeft" ? -VIDEO_SEEK_STEP_SECONDS : VIDEO_SEEK_STEP_SECONDS,
          );
          return;
        }
        if (seekable && isSpace(event) && !event.defaultPrevented) {
          event.preventDefault();
          playerRef.current?.togglePlayback();
          return;
        }
        if (event.key === "Tab") keyboardFocusRef.current = true;
        revealChrome();
        if (arrow && plain) {
          event.preventDefault();
          if (event.key === "ArrowLeft" && hasPrev) stepTo(index - 1);
          if (event.key === "ArrowRight" && hasNext) stepTo(index + 1);
          return;
        }
        if ((event.ctrlKey || event.metaKey) && event.key === "0") {
          event.preventDefault();
          flushPan();
          setZoom({ scale: 1, x: 0, y: 0 });
          return;
        }
        if (plain && event.key.toLowerCase() === "f") {
          event.preventDefault();
          if (favoriteButtonRef.current) popToggle(favoriteButtonRef.current, !item.favorite);
          onToggleFavorite(item);
          return;
        }
        if (plain && event.key === "Delete" && onRequestTrash) {
          event.preventDefault();
          onRequestTrash(item);
        }
      }}
    >
      <div
        className={`asset-viewer archive-viewer${videoPlaying ? " asset-viewer--playing" : ""}`}
        data-top-visible={zones.top}
        data-left-visible={zones.left}
        data-right-visible={zones.right}
        data-filmstrip-visible={filmstripVisible}
        style={
          {
            "--viewer-controls-offset": `${filmstripControlsOffset(FILMSTRIP_HEIGHT, true, filmstripVisible)}px`,
          } as CSSProperties
        }
        onPointerMove={(event) => {
          const rect = stageRef.current?.getBoundingClientRect();
          const at = rect ? viewerZonesAt(event.clientX, event.clientY, rect) : NO_VIEWER_ZONES;
          pointerZonesRef.current = at;
          keyboardFocusRef.current = false;
          revealChrome();
        }}
        onPointerDown={() => {
          keyboardFocusRef.current = false;
        }}
        onPointerLeave={() => {
          pointerZonesRef.current = NO_VIEWER_ZONES;
          refreshZones();
        }}
      >
        <div
          ref={attachStage}
          className={`asset-viewer__stage${showFilmstrip ? " asset-viewer__stage--filmstrip" : ""}${seekable ? " asset-viewer__stage--video" : ""}`}
          data-zoomed={zoom.scale > 1 ? "true" : undefined}
          onPointerDown={(event) => {
            if (
              zoom.scale === 1 ||
              event.button !== 0 ||
              (event.target instanceof HTMLElement && event.target.closest("button, a, input, .ui-menu"))
            ) {
              return;
            }
            panRef.current = { pointerId: event.pointerId, x: event.clientX, y: event.clientY };
            event.currentTarget.setPointerCapture?.(event.pointerId);
          }}
          onPointerMove={(event) => {
            const pan = panRef.current;
            if (!pan || pan.pointerId !== event.pointerId) return;
            const dx = event.clientX - pan.x;
            const dy = event.clientY - pan.y;
            panRef.current = { pointerId: pan.pointerId, x: event.clientX, y: event.clientY };
            panDeltaRef.current.x += dx;
            panDeltaRef.current.y += dy;
            if (panFrameRef.current === null) panFrameRef.current = window.requestAnimationFrame(flushPan);
          }}
          onPointerUp={() => {
            flushPan();
            panRef.current = null;
          }}
          onPointerCancel={() => {
            flushPan();
            panRef.current = null;
          }}
        >
          <div
            ref={chromeRef}
            className="asset-viewer__chrome"
            onFocusCapture={revealChrome}
            onBlurCapture={revealChrome}
          >
            <div
              className="asset-viewer__topbar archive-viewer__topbar"
              data-tauri-drag-region="deep"
              {...overlayHover("top")}
              onPointerDown={(event) => event.stopPropagation()}
              onPointerMove={(event) => event.stopPropagation()}
              onPointerUp={(event) => event.stopPropagation()}
              onPointerCancel={(event) => event.stopPropagation()}
            >
              <Button
                className="asset-viewer__vbtn"
                size="icon"
                variant="ghost"
                aria-label="뒤로"
                onClick={handleClose}
              >
                <ArrowLeftIcon aria-hidden="true" />
              </Button>
              <span className="asset-viewer__position">
                <b>{index + 1}</b> / {total.toLocaleString("ko-KR")}
              </span>
              <span className="asset-viewer__title">
                <strong aria-description={item.relPath}>{item.fileName}</strong>
                {metaLabel && <small>{metaLabel}</small>}
              </span>
              <span className="asset-viewer__spacer" />

              <IconButton
                className="asset-viewer__vbtn asset-viewer__favorite"
                tone="heart"
                pop
                label="즐겨찾기"
                icon={HeartOutlineIcon}
                activeIcon={HeartSolidIcon}
                active={item.favorite}
                data-toggle-key={item.id}
                ref={favoriteButtonRef}
                onClick={() => onToggleFavorite(item)}
              />
              {onEditTags && (
                <Button
                  className={`asset-viewer__vbtn${item.tags.length > 0 ? " asset-viewer__vbtn--on" : ""}`}
                  size="icon"
                  variant="ghost"
                  aria-label="태그 편집"
                  aria-description={item.tags.length > 0 ? `태그 ${item.tags.length}개` : "태그 편집"}
                  onClick={() => onEditTags(item)}
                >
                  <TagIcon aria-hidden="true" />
                </Button>
              )}
              {onImportToLibrary && (
                <Button
                  className="asset-viewer__vbtn"
                  size="icon"
                  variant="ghost"
                  aria-label="에셋으로 복사"
                  aria-description="에셋 라이브러리로 복사"
                  onClick={() => onImportToLibrary(item)}
                >
                  <ArrowDownTrayIcon aria-hidden="true" />
                </Button>
              )}
              <Button
                className="asset-viewer__vbtn"
                size="icon"
                variant="ghost"
                aria-label="폴더에서 보기"
                aria-description="탐색기에서 파일 위치 열기"
                onClick={() => onRevealItem(item)}
              >
                <FolderOpenIcon aria-hidden="true" />
              </Button>
              <Button
                className="asset-viewer__vbtn"
                size="icon"
                variant="ghost"
                aria-label="외부 플레이어로 열기"
                aria-description="외부 플레이어로 열기"
                onClick={() => onOpenExternal(item)}
              >
                <ArrowTopRightOnSquareIcon aria-hidden="true" />
              </Button>
              {onRequestTrash && (
                <Button
                  className="asset-viewer__vbtn"
                  size="icon"
                  variant="danger"
                  aria-label="OS 휴지통으로"
                  onClick={() => onRequestTrash(item)}
                >
                  <TrashIcon aria-hidden="true" />
                </Button>
              )}
              <Button
                className="asset-viewer__vbtn"
                size="icon"
                variant="ghost"
                aria-label="뷰어 닫기"
                aria-description="뷰어 닫기"
                aria-keyshortcuts="Escape"
                onClick={handleClose}
              >
                <XMarkIcon aria-hidden="true" />
              </Button>
            </div>

            {hasPrev && (
              <button
                type="button"
                className="asset-viewer__edge asset-viewer__edge--left"
                aria-label="이전 항목"
                onClick={() => stepTo(index - 1)}
                {...overlayHover("left")}
              >
                <ChevronLeftIcon aria-hidden="true" />
              </button>
            )}

            {hasNext && (
              <button
                type="button"
                className="asset-viewer__edge asset-viewer__edge--right"
                aria-label="다음 항목"
                onClick={() => stepTo(index + 1)}
                {...overlayHover("right")}
              >
                <ChevronRightIcon aria-hidden="true" />
              </button>
            )}

            {showFilmstrip && (
              <CenteredFilmstrip
                items={stripItems}
                index={index}
                height={FILMSTRIP_HEIGHT}
                grown
                className="asset-viewer__filmstrip"
                {...overlayHover("bottom")}
                onIndex={stepTo}
                onInteract={revealChrome}
                onInteractionChange={(active) => {
                  stripActiveRef.current = active;
                  revealChrome();
                }}
                renderThumbnail={(_, i) =>
                  privacyMode ? (
                    <span className="centered-filmstrip__placeholder" />
                  ) : (
                    <img
                      src={archiveThumbnailUrl(items[i].id)}
                      alt=""
                      loading="lazy"
                      decoding="async"
                      draggable={false}
                    />
                  )
                }
              />
            )}
          </div>

          <div className="asset-viewer__media-surface">
            {privacyMode ? (
              <div className="archive-viewer__fallback">
                <Skeleton className="privacy-mask asset-viewer__media-mask" label="비공개 모드" />
                <p className="archive-viewer__privacy-note">
                  <EyeSlashIcon aria-hidden="true" />
                  <span>프라이버시 모드가 켜져 있어 미디어가 가려졌습니다.</span>
                </p>
              </div>
            ) : item.mediaKind === "video" ? (
              videoError ? (
                <div className="archive-viewer__fallback" role="alert">
                  <p>
                    이 파일 형식(<code>.{item.extension}</code>) 또는 코덱은 내장 플레이어에서 바로 재생할 수 없습니다.
                  </p>
                  <Button type="button" variant="primary" onClick={() => onOpenExternal(item)}>
                    <ArrowTopRightOnSquareIcon aria-hidden="true" />
                    <span>외부 플레이어로 열기</span>
                  </Button>
                </div>
              ) : videoAsset ? (
                <VideoPlayerSurface
                  key={item.id}
                  ref={playerRef}
                  asset={videoAsset}
                  sourceUrl={mediaUrl}
                  resolvePlaybackUrl={resolveArchivePlaybackUrl}
                  scrubFrameUrlBuilder={null}
                  poster={archiveThumbnailUrl(item.id)}
                  preload="metadata"
                  mediaRef={videoRef}
                  mediaEvents={{
                    onLoadedMetadata: handleVideoLoadedMetadata,
                    onPlay: () => setVideoPlaying(true),
                    onPause: () => {
                      setVideoPlaying(false);
                      revealChrome();
                      flushResumeRef.current();
                    },
                    onEnded: () => {
                      setVideoPlaying(false);
                      revealChrome();
                      flushResumeRef.current();
                    },
                    onError: () => setVideoError(true),
                  }}
                />
              ) : null
            ) : imageFailed ? (
              <EmptyState title="이미지를 불러오지 못했습니다">
                다른 항목으로 이동하면 자동으로 다시 시도합니다.
              </EmptyState>
            ) : (
              <StableImage
                className="asset-viewer__media"
                prefetchSources={prefetchSources}
                style={
                  zoom.scale > 1
                    ? { transform: `translate(${zoom.x}px, ${zoom.y}px) scale(${zoom.scale})` }
                    : undefined
                }
                src={currentImageSrc}
                alt={item.fileName}
                draggable={false}
                onError={() => setImageFailed(true)}
                onPreloadError={() => setReplacementFailed(true)}
              />
            )}
          </div>

          {replacementFailed && (
            <div className="asset-viewer__load-error" role="status">
              이미지를 불러오지 못했습니다. 다른 항목으로 이동하면 다시 시도합니다.
            </div>
          )}

          {resumedNoticeMs !== null && !privacyMode && !videoError && (
            <div className="archive-viewer__resume-pill">
              <span>{formatDurationMs(resumedNoticeMs)}부터 이어보기</span>
              <button type="button" onClick={restartFromBeginning}>
                처음부터
              </button>
            </div>
          )}
        </div>
      </div>
    </Dialog>
  );
}
