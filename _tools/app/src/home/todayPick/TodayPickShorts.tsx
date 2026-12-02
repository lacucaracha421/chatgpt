import {
  ArrowPathIcon,
  ArrowTopRightOnSquareIcon,
  ChevronDownIcon,
  ChevronUpIcon,
  HeartIcon as HeartOutlineIcon,
  NoSymbolIcon,
  PlayIcon,
  SpeakerWaveIcon,
  SpeakerXMarkIcon,
} from "@heroicons/react/24/outline";
import { HeartIcon as HeartSolidIcon } from "@heroicons/react/24/solid";
import {
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type MouseEvent,
  type WheelEvent,
} from "react";
import { StableImage } from "../../shared/ui/StableImage";
import { VideoPlaybackContext } from "../../video/useVideoPreparation";
import { waitForVideoFrame } from "../../video/waitForVideoFrame";
import { formatPickDuration, type TodayPickVideoItem } from "./todayPickModel";

type TodayPickShortsProps = {
  items: TodayPickVideoItem[];
  index: number;
  totalPoolCount: number;
  muted: boolean;
  volume: number;
  pausedByOverlay: boolean;
  onIndexChange: (nextIndex: number) => void;
  onMutedChange: (muted: boolean) => void;
  onVolumeChange: (volume: number) => void;
  onToggleFavorite: (item: TodayPickVideoItem) => void;
  onOpenViewer: (item: TodayPickVideoItem) => void;
  onExclude: (item: TodayPickVideoItem) => void;
  onReshuffle: () => void;
  onNeedMore: () => void;
};

type HeartBurst = { id: number; x: number; y: number };

const WHEEL_COOLDOWN_MS = 240;
const WHEEL_THRESHOLD_PX = 36;
const SINGLE_CLICK_DELAY_MS = 210;

export function TodayPickShorts({
  items,
  index,
  totalPoolCount,
  muted,
  volume,
  pausedByOverlay,
  onIndexChange,
  onMutedChange,
  onVolumeChange,
  onToggleFavorite,
  onOpenViewer,
  onExclude,
  onReshuffle,
  onNeedMore,
}: TodayPickShortsProps) {
  const safeIndex = Math.max(0, Math.min(index, Math.max(0, items.length - 1)));
  const activeItem = items[safeIndex] ?? null;

  const setViewerVideoPlaying = useContext(VideoPlaybackContext);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const wheelLockUntil = useRef(0);
  const wheelAccum = useRef(0);
  const clickTimer = useRef<number | null>(null);
  const burstSeq = useRef(0);

  const [paused, setPaused] = useState(false);
  const [videoReady, setVideoReady] = useState(false);
  const [currentSec, setCurrentSec] = useState(0);
  const [durationSec, setDurationSec] = useState(0);
  const [detectedDims, setDetectedDims] = useState<{ key: string; w: number; h: number } | null>(null);
  const [bursts, setBursts] = useState<HeartBurst[]>([]);

  useEffect(() => () => {
    if (clickTimer.current !== null) window.clearTimeout(clickTimer.current);
  }, []);

  const step = useCallback(
    (delta: number) => {
      if (items.length <= 1) return;
      const next = Math.max(0, Math.min(items.length - 1, safeIndex + delta));
      if (next !== safeIndex) {
        setPaused(false);
        setVideoReady(false);
        setCurrentSec(0);
        setDurationSec(0);
        onIndexChange(next);
      }
    },
    [items.length, onIndexChange, safeIndex],
  );

  // Ask parent to append another shuffled cycle before running out of cards.
  useEffect(() => {
    if (items.length > 0 && safeIndex >= items.length - 3) {
      onNeedMore();
    }
  }, [items.length, onNeedMore, safeIndex]);

  // Pause background video preparation while Shorts is actively playing.
  useEffect(() => {
    const active = Boolean(activeItem && !pausedByOverlay && !paused);
    setViewerVideoPlaying?.(active);
    return () => {
      setViewerVideoPlaying?.(false);
    };
  }, [activeItem, paused, pausedByOverlay, setViewerVideoPlaying]);

  // Manage the single active <video> element: reveal only after first frame paints and always
  // release the underlying custom-protocol stream on slide switch, overlay open, or unmount.
  useEffect(() => {
    const video = videoRef.current;
    if (!activeItem || pausedByOverlay || !video) {
      setVideoReady(false);
      return;
    }
    setVideoReady(false);
    setCurrentSec(0);
    setDurationSec(activeItem.durationMs ? activeItem.durationMs / 1000 : 0);

    video.volume = Math.max(0, Math.min(1, volume));
    video.muted = muted || volume <= 0;
    if (video.getAttribute("src") !== activeItem.mediaUrl) {
      video.src = activeItem.mediaUrl;
    }

    const cancelFrame = waitForVideoFrame(video, 0, () => {
      setVideoReady(true);
    });

    const playAttempt = video.play();
    if (playAttempt && typeof playAttempt.catch === "function") {
      playAttempt.catch(() => {
        if (!video.muted) {
          video.muted = true;
          onMutedChange(true);
          void video.play()?.catch(() => undefined);
        }
      });
    }

    return () => {
      cancelFrame();
      setVideoReady(false);
      video.pause();
      video.removeAttribute("src");
      video.load();
    };
    // `muted` and `paused` are synced by separate effects so toggling them never reloads the stream.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeItem?.key, activeItem?.mediaUrl, pausedByOverlay]);

  useEffect(() => {
    const video = videoRef.current;
    if (!video || !activeItem || pausedByOverlay) return;
    video.volume = Math.max(0, Math.min(1, volume));
    video.muted = muted || volume <= 0;
  }, [activeItem, muted, pausedByOverlay, volume]);

  useEffect(() => {
    const video = videoRef.current;
    if (!video || !activeItem || pausedByOverlay) return;
    if (paused) {
      video.pause();
    } else {
      void video.play()?.catch(() => undefined);
    }
  }, [activeItem, paused, pausedByOverlay]);

  // Keyboard navigation while Shorts is active.
  useEffect(() => {
    if (pausedByOverlay || !activeItem) return;
    const onKeyDown = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("input,textarea,select,[contenteditable=true]")) return;
      if (event.key === "ArrowDown" || event.key === "j" || event.key === "J") {
        event.preventDefault();
        step(1);
      } else if (event.key === "ArrowUp" || event.key === "k" || event.key === "K") {
        event.preventDefault();
        step(-1);
      } else if (event.key === " " || event.code === "Space") {
        event.preventDefault();
        setPaused((prev) => !prev);
      } else if (event.key === "m" || event.key === "M") {
        event.preventDefault();
        onMutedChange(!muted);
      } else if (event.key === "l" || event.key === "L") {
        event.preventDefault();
        onToggleFavorite(activeItem);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeItem, muted, onMutedChange, onToggleFavorite, pausedByOverlay, step]);

  const handleWheel = (event: WheelEvent<HTMLDivElement>) => {
    if (pausedByOverlay || items.length <= 1) return;
    const now = performance.now();
    if (now < wheelLockUntil.current) return;
    wheelAccum.current += event.deltaY;
    if (Math.abs(wheelAccum.current) < WHEEL_THRESHOLD_PX) return;
    const dir = wheelAccum.current > 0 ? 1 : -1;
    wheelAccum.current = 0;
    wheelLockUntil.current = now + WHEEL_COOLDOWN_MS;
    step(dir);
  };

  const handleSeek = (nextSec: number) => {
    const video = videoRef.current;
    if (!video) return;
    video.currentTime = nextSec;
    setCurrentSec(nextSec);
  };

  const spawnBurst = (x: number, y: number) => {
    const id = ++burstSeq.current;
    setBursts((prev) => [...prev.slice(-4), { id, x, y }]);
    window.setTimeout(() => {
      setBursts((prev) => prev.filter((entry) => entry.id !== id));
    }, 680);
  };

  const handleViewportClick = (event: MouseEvent<HTMLDivElement>) => {
    if ((event.target as HTMLElement | null)?.closest("button, input")) return;
    if (clickTimer.current !== null) {
      window.clearTimeout(clickTimer.current);
      clickTimer.current = null;
      return;
    }
    clickTimer.current = window.setTimeout(() => {
      clickTimer.current = null;
      setPaused((prev) => !prev);
    }, SINGLE_CLICK_DELAY_MS);
  };

  const handleViewportDoubleClick = (event: MouseEvent<HTMLDivElement>) => {
    if (!activeItem || (event.target as HTMLElement | null)?.closest("button, input")) return;
    if (clickTimer.current !== null) {
      window.clearTimeout(clickTimer.current);
      clickTimer.current = null;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    spawnBurst(event.clientX - rect.left, event.clientY - rect.top);
    if (!activeItem.favorite) {
      onToggleFavorite(activeItem);
    }
  };

  if (!activeItem) return null;

  // Render posters for [safeIndex - 1, safeIndex, safeIndex + 1], and mount ONLY ONE <video>
  // on the active slide so Windows WebView2 never holds multiple DComp video surfaces at once.
  const windowIndices: number[] = [];
  for (let i = safeIndex - 1; i <= safeIndex + 1; i += 1) {
    if (i >= 0 && i < items.length) windowIndices.push(i);
  }

  const knownW = detectedDims?.key === activeItem.key ? detectedDims.w : activeItem.width;
  const knownH = detectedDims?.key === activeItem.key ? detectedDims.h : activeItem.height;
  const aspectRatio = knownW && knownH && knownH > 0 ? knownW / knownH : 9 / 16;
  const isLandscape = aspectRatio > 1.12;
  const isTallPortrait = aspectRatio <= 0.72;

  const totalSec = durationSec > 0 ? durationSec : activeItem.durationMs ? activeItem.durationMs / 1000 : 0;
  const progressPct = totalSec > 0 ? Math.min(100, Math.max(0, (currentSec / totalSec) * 100)) : 0;
  const sourceBadge = activeItem.source === "archive" ? `서고 · ${activeItem.folderLabel}` : `에셋 · ${activeItem.folderLabel}`;
  const creatorHandle =
    activeItem.source === "assets" && activeItem.creatorLabel
      ? `@${activeItem.creatorLabel.replace(/^@/, "")}`
      : `@${activeItem.folderLabel}`;
  const currentTimeText = formatPickDuration(currentSec * 1000) || "0:00";
  const totalTimeText = formatPickDuration(totalSec * 1000);

  return (
    <div className="tp-shorts" onWheel={handleWheel} aria-label="쇼츠 피드">
      {/* Subtle ambient glow sampled from the active video's thumbnail */}
      <div className="tp-shorts__ambient" aria-hidden="true">
        <img src={activeItem.thumbUrl} alt="" className="tp-shorts__ambient-img" />
      </div>

      <div className="tp-shorts__center">
        <div className={`tp-shorts__reel-wrap${isLandscape ? " is-landscape" : ""}`}>
          <div
            className={`tp-shorts__reel${isTallPortrait ? " is-cover" : ""}`}
            onClick={handleViewportClick}
            onDoubleClick={handleViewportDoubleClick}
            role="presentation"
          >
            {windowIndices.map((slotIdx) => {
              const item = items[slotIdx]!;
              const isCurrent = slotIdx === safeIndex;
              const offset = slotIdx - safeIndex;
              return (
                <div
                  key={`${item.key}-${slotIdx}`}
                  className={`tp-shorts__slide${isCurrent ? " is-active" : ""}`}
                  style={{ transform: `translateY(${offset * 100}%)` }}
                  aria-hidden={!isCurrent}
                >
                  <StableImage
                    src={item.thumbUrl}
                    alt=""
                    className="tp-shorts__poster"
                    loading="eager"
                    decoding="async"
                  />
                  {isCurrent && !pausedByOverlay && (
                    <video
                      ref={videoRef}
                      className={`tp-shorts__video${videoReady ? " is-ready" : ""}`}
                      loop
                      playsInline
                      muted={muted}
                      tabIndex={-1}
                      aria-hidden="true"
                      onLoadedMetadata={(event) => {
                        const node = event.currentTarget;
                        if (Number.isFinite(node.duration) && node.duration > 0) setDurationSec(node.duration);
                        if (node.videoWidth > 0 && node.videoHeight > 0) {
                          setDetectedDims({ key: activeItem.key, w: node.videoWidth, h: node.videoHeight });
                        }
                      }}
                      onTimeUpdate={(event) => {
                        setCurrentSec(event.currentTarget.currentTime);
                      }}
                    />
                  )}
                </div>
              );
            })}

            {/* Top-left minimal NSFW pill + mute hint */}
            <div className="tp-shorts__top-hud">
              <span className="tp-shorts__live-pill">
                <span className="tp-shorts__live-dot" aria-hidden="true" />
                {sourceBadge}
              </span>
              {muted && (
                <button
                  type="button"
                  className="tp-shorts__mute-pill"
                  onClick={(event) => {
                    event.stopPropagation();
                    onMutedChange(false);
                  }}
                >
                  <SpeakerXMarkIcon aria-hidden="true" />
                  소리 켜기
                </button>
              )}
            </div>

            {paused && (
              <div className="tp-shorts__pause-badge" aria-hidden="true">
                <PlayIcon />
              </div>
            )}

            {bursts.map((burst) => (
              <span
                key={burst.id}
                className="tp-shorts__heart-burst"
                style={{ left: burst.x, top: burst.y }}
                aria-hidden="true"
              >
                <HeartSolidIcon />
              </span>
            ))}

            {/* Bottom-left TikTok-style compact metadata + rim scrubber */}
            <div className="tp-shorts__bottom-hud">
              <div className="tp-shorts__meta">
                <span className="tp-shorts__handle">{creatorHandle}</span>
                <p className="tp-shorts__title">{activeItem.title}</p>
              </div>

              <div className="tp-shorts__scrubber">
                <span className="tp-shorts__timecode numeric">
                  {currentTimeText}
                  {totalTimeText ? ` / ${totalTimeText}` : ""}
                </span>
                <div className="tp-shorts__track">
                  <div className="tp-shorts__track-fill" style={{ width: `${progressPct}%` }} />
                  <input
                    type="range"
                    className="tp-shorts__seek"
                    min={0}
                    max={totalSec > 0 ? totalSec : 1}
                    step={0.05}
                    value={Math.min(currentSec, totalSec > 0 ? totalSec : 1)}
                    aria-label="재생 위치"
                    onClick={(event) => event.stopPropagation()}
                    onChange={(event) => handleSeek(Number(event.target.value))}
                  />
                </div>
              </div>
            </div>
          </div>

          {/* TikTok right-side circular frosted action column */}
          <div className="tp-shorts__actions" role="toolbar" aria-label="쇼츠 조작">
            <button
              type="button"
              className={`tp-shorts__orb${activeItem.favorite ? " is-heart" : ""}`}
              aria-label={activeItem.favorite ? "좋아요 해제" : "좋아요"}
              aria-pressed={activeItem.favorite}
              onClick={() => onToggleFavorite(activeItem)}
            >
              <span className="tp-shorts__orb-circle">
                {activeItem.favorite ? <HeartSolidIcon aria-hidden="true" /> : <HeartOutlineIcon aria-hidden="true" />}
              </span>
              <span className="tp-shorts__orb-label">좋아요</span>
            </button>

            <div className="tp-shorts__vol-wrap">
              <button
                type="button"
                className={`tp-shorts__orb${muted || volume <= 0 ? " is-muted" : ""}`}
                aria-label={muted || volume <= 0 ? "음소거 해제" : "음소거"}
                aria-pressed={muted || volume <= 0}
                onClick={() => {
                  if (muted || volume <= 0) {
                    if (volume <= 0) onVolumeChange(0.7);
                    else onMutedChange(false);
                  } else {
                    onMutedChange(true);
                  }
                }}
              >
                <span className="tp-shorts__orb-circle">
                  {muted || volume <= 0 ? <SpeakerXMarkIcon aria-hidden="true" /> : <SpeakerWaveIcon aria-hidden="true" />}
                </span>
                <span className="tp-shorts__orb-label numeric">
                  {muted || volume <= 0 ? "음소거" : `${Math.round(volume * 100)}%`}
                </span>
              </button>

              <div className="tp-shorts__vol-pop" aria-label="볼륨 조절">
                <div className="tp-shorts__vol-track">
                  <div
                    className="tp-shorts__vol-fill"
                    style={{ width: `${muted ? 0 : Math.round(volume * 100)}%` }}
                  />
                  <input
                    type="range"
                    className="tp-shorts__vol-range"
                    min={0}
                    max={1}
                    step={0.02}
                    value={muted ? 0 : volume}
                    aria-label="볼륨"
                    onChange={(event) => onVolumeChange(Number(event.target.value))}
                  />
                </div>
                <span className="tp-shorts__vol-pct numeric">{muted ? 0 : Math.round(volume * 100)}%</span>
              </div>
            </div>

            <button
              type="button"
              className="tp-shorts__orb"
              aria-label="전체 뷰어로 열기"
              onClick={() => onOpenViewer(activeItem)}
            >
              <span className="tp-shorts__orb-circle">
                <ArrowTopRightOnSquareIcon aria-hidden="true" />
              </span>
              <span className="tp-shorts__orb-label">뷰어</span>
            </button>

            <button
              type="button"
              className="tp-shorts__orb"
              aria-label="쇼츠 다시 셔플"
              onClick={onReshuffle}
            >
              <span className="tp-shorts__orb-circle">
                <ArrowPathIcon aria-hidden="true" />
              </span>
              <span className="tp-shorts__orb-label">셔플</span>
            </button>

            <button
              type="button"
              className="tp-shorts__orb tp-shorts__orb--danger"
              aria-label="추천에서 영구 제외"
              onClick={() => onExclude(activeItem)}
            >
              <span className="tp-shorts__orb-circle">
                <NoSymbolIcon aria-hidden="true" />
              </span>
              <span className="tp-shorts__orb-label">제외</span>
            </button>
          </div>
        </div>
      </div>

      {/* Far-right TikTok Web desktop up/down pager */}
      <div className="tp-shorts__pager" aria-label="영상 이동">
        <button
          type="button"
          className="tp-shorts__pager-btn"
          aria-label="이전 쇼츠"
          disabled={safeIndex <= 0}
          onClick={() => step(-1)}
        >
          <ChevronUpIcon aria-hidden="true" />
        </button>
        <span className="tp-shorts__pager-count numeric" aria-live="polite">
          {((safeIndex % Math.max(1, totalPoolCount)) + 1)}/{Math.max(1, totalPoolCount)}
        </span>
        <button
          type="button"
          className="tp-shorts__pager-btn"
          aria-label="다음 쇼츠"
          disabled={safeIndex >= items.length - 1}
          onClick={() => step(1)}
        >
          <ChevronDownIcon aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}
