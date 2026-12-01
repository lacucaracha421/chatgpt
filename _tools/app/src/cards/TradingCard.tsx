import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { BackFace } from "./CardBack";
import { renderBackground, type BackgroundVariant } from "./backgrounds";
import { analyzeCutout, defaultCutoutFrame, type CutoutAnalysis } from "./cutoutMetrics";
import { createPointerTilt, useCardReducedMotion } from "./motion";
import { printVariables } from "./printAssets";
import { luminanceMask } from "./luminance";
import { hasCutoutLayer, tierClass, tierRank, type CardData, type CardTier } from "./types";
import "./cards.css";
import { useAssetMask } from "../privacy/PrivacyContext";
import { StableImage } from "../shared/ui/StableImage";

/** The pop-out layer exists only for SSR/UR/LR; any other tier keeps the full-art look. */
const rawCutoutOf = (card: CardData) => hasCutoutLayer(card.tier) ? card.cutoutUrl : undefined;
const DEFAULT_TINT = "#545d72";

function formatSerial(tier: CardTier, serial?: string) {
  if (!serial) return undefined;
  const clean = serial.startsWith("#") ? serial : `#${serial}`;
  return tier === "lr" ? `LIMITED · ${clean}` : clean;
}

function background(card: CardData, activeCutout: string | undefined, tint: string) {
  if (!activeCutout) return card.artUrl;
  const variants: BackgroundVariant[] = ["digital", "ribbon", "ornament", "aurora"];
  const hash = [...card.id].reduce((value, char) => Math.imul(value ^ char.charCodeAt(0), 16777619), 2166136261) >>> 0;
  try { return renderBackground(variants[(hash + tierRank(card.tier)) % 4], card.tier, tint); }
  catch { return card.artUrl; }
}

function Filigree({ tier }: { tier: CardTier }) {
  if (tier !== "ur" && tier !== "lr") return null;
  const stroke = tier === "lr" ? "#ffe396" : "#ecc15c";
  return <svg className="f-filigree" viewBox="0 0 630 880" fill="none" stroke={stroke} aria-hidden="true">
    {tier === "lr" ? <>
      <rect x="20" y="20" width="590" height="840" rx="14" strokeWidth="1.6" strokeOpacity="0.72" />
      <path d="M20 90 C20 44 44 20 90 20 M540 20 C586 20 610 44 610 90 M20 790 C20 836 44 860 90 860 M540 860 C586 860 610 836 610 790" strokeWidth="2.4" />
      <path d="M315 10 l7 10 -7 10 -7 -10z" fill={stroke} />
    </> : <>
      <rect x="20" y="20" width="590" height="840" rx="14" strokeWidth="1.2" strokeOpacity="0.45" />
      <path d="M20 62 L20 20 L62 20 M568 20 L610 20 L610 62 M20 818 L20 860 L62 860 M568 860 L610 860 L610 818" strokeWidth="2.2" />
    </>}
  </svg>;
}

export interface TradingCardProps {
  card: CardData;
  faceDown?: boolean;
  onReveal?: () => void;
}

export function TradingCard({ card, faceDown = false, onReveal }: TradingCardProps) {
  const masked = useAssetMask(card.artAssetId);
  const host = useRef<HTMLDivElement>(null);
  const reduced = useCardReducedMotion();
  const [teasing, setTeasing] = useState(false);
  const rawCutout = rawCutoutOf(card);
  const [cutoutState, setCutoutState] = useState<{ src: string; info: CutoutAnalysis } | null>(null);

  useEffect(() => {
    if (masked || !rawCutout) return;
    let live = true;
    void analyzeCutout(rawCutout).then(info => {
      if (live && info) setCutoutState({ src: rawCutout, info });
    });
    return () => { live = false; };
  }, [rawCutout, masked]);

  const analysis = cutoutState && cutoutState.src === rawCutout ? cutoutState.info : null;
  // A cutout that failed background separation automatically falls back to full art.
  const activeCutout = rawCutout && analysis?.usable !== false ? rawCutout : undefined;
  const popOut = !!activeCutout && (card.tier === "ur" || card.tier === "lr") && analysis?.popOutSafe === true;
  const tint = card.tint || analysis?.tint || DEFAULT_TINT;
  const frame = useMemo(
    () => analysis?.frame ?? defaultCutoutFrame(card.artWidth, card.artHeight),
    [analysis, card.artWidth, card.artHeight],
  );

  const art = useMemo(() => masked ? "" : background(card, activeCutout, tint), [card, activeCutout, tint, masked]);
  // Keyed by the art's asset: a sharper copy of the same picture (card viewer) keeps the mask instead of flashing the sheen.
  const lumKey = card.artAssetId ?? card.artUrl, lumUrl = useRef(card.artUrl);
  lumUrl.current = card.artUrl;
  useEffect(() => {
    const node = host.current!; let live = true;
    node.style.removeProperty("--lum");
    if (!masked && !activeCutout) void luminanceMask(lumUrl.current).then(mask => { if (live && mask) node.style.setProperty("--lum", mask); });
    return () => { live = false; };
  }, [lumKey, activeCutout, masked]);

  useEffect(() => {
    const node = host.current!;
    const tilt = createPointerTilt(node, reduced);
    const move = (event: PointerEvent) => tilt.move(event.clientX, event.clientY);
    node.addEventListener("pointermove", move);
    node.addEventListener("pointerleave", tilt.reset);
    return () => { node.removeEventListener("pointermove", move); node.removeEventListener("pointerleave", tilt.reset); tilt.reset(); };
  }, [reduced]);

  const rank = tierRank(card.tier);
  const fullBleed = rank >= 3;
  const serialText = rank >= 4 ? formatSerial(card.tier, card.serial) : undefined;
  const pipCount = Math.min(rank + 1, 4);
  const style = {
    ...printVariables,
    "--tint": tint,
    "--sx": `${frame.sx.toFixed(2)}cqw`,
    "--sy": `${frame.sy.toFixed(2)}cqw`,
    "--sw": `${frame.sw.toFixed(2)}cqw`,
    "--sh": `${frame.sh.toFixed(2)}cqw`,
  } as CSSProperties;

  return <div className="lkm-cards trading-card" style={style} data-reduced-motion={reduced}>
    <div ref={host} className={`card ${tierClass(card.tier)}${faceDown ? " down" : " revealed"}${teasing && faceDown ? " hover" : ""}${reduced ? " xfade" : ""}`}
      data-tier={card.tier} data-cut={activeCutout ? "1" : "0"} data-subj={activeCutout ? "1" : "0"} data-samebg={activeCutout ? "0" : "1"} data-pop={popOut ? "1" : "0"}
      role={onReveal ? "button" : "img"} tabIndex={onReveal ? 0 : undefined}
      aria-label={faceDown ? "카드 뒤집기" : `${card.tier.toUpperCase()} ${card.characterName}, ${card.seriesName}, 보유 ${card.count}장, 레벨 ${card.level}`}
      onClick={() => { if (faceDown) onReveal?.(); }}
      onKeyDown={event => { if (faceDown && (event.key === "Enter" || event.key === " ")) { event.preventDefault(); onReveal?.(); } }}
      onPointerEnter={() => setTeasing(true)} onPointerLeave={() => setTeasing(false)} onPointerDown={() => setTeasing(true)} onPointerUp={() => setTeasing(false)} onPointerCancel={() => setTeasing(false)}
      onFocus={() => setTeasing(true)} onBlur={() => setTeasing(false)}>
      <div className="card__flip"><div className="card__tilt">
        <div className="face front" aria-hidden={faceDown}>
          <div className="f-plate">
            <div className="f-clip">
              <div className="f-win">
                {masked ? <span className="f-bg privacy-mask" aria-label="이미지 숨김" /> : art && <StableImage className="f-bg" src={art} alt="" draggable={false} respectReducedMotion />}
                <div className="f-sheen" />
                <div className="f-etch" />
                {fullBleed && <div className="f-scrim" />}
              </div>
              {card.tier === "n" && <div className="f-paper" />}
              <div className="f-glare" />
              <div className="f-rim" />
              <Filigree tier={card.tier} />
              {card.tier === "lr" && <div className="f-motes">{Array.from({ length: 10 }, (_, i) => <i key={i} style={{ left: `${8 + i * 37 % 84}%`, top: `${44 + i * 23 % 48}%`, "--d": `${7 + i * 7 % 4}s`, "--w": `${-i * .85}s` } as CSSProperties} />)}</div>}
            </div>
            {!masked && activeCutout && <div className="f-subjwrap"><StableImage className="f-subj" src={activeCutout} alt="" draggable={false} respectReducedMotion /></div>}
            <div className="f-foot">
              <div className="f-titles">
                <span className="f-name">{card.characterName}</span>
                {card.seriesName && <span className="f-series">{card.seriesName}</span>}
              </div>
              <div className="f-rank">
                <span className="f-tier">{card.tier.toUpperCase()}</span>
                {serialText ? <span className="f-serial">{serialText}</span>
                  : <span className="f-pips" aria-hidden="true">{Array.from({ length: pipCount }, (_, i) => <i key={i} />)}</span>}
              </div>
            </div>
          </div>
        </div><BackFace />
      </div></div>
      <span className="rim" aria-hidden="true"><i /></span>
      {!faceDown && card.tier === "lr" && reduced && <span className="lr-banner">LR · 별빛 한정</span>}
    </div>
  </div>;
}
