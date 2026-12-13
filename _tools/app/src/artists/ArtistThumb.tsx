import { thumbnailUrl } from "../assets/mediaUrl";
import { AssetImage } from "../privacy/AssetImage";

export function ArtistThumb({ assetId, privacyMode, className = "artist-thumb" }: { assetId?: string; privacyMode: boolean; className?: string }) {
  return <span className={className} aria-hidden="true">
    {assetId && !privacyMode && <AssetImage src={thumbnailUrl(assetId)} alt="" loading="lazy" decoding="async" draggable={false} />}
  </span>;
}

/** A row of thumbnails at one height, each in its own aspect ratio; overflow is clipped. */
export function ThumbStrip({ assetIds, privacyMode, label, onOpen }: { assetIds: string[]; privacyMode: boolean; label: string; onOpen?: (assetId: string) => void }) {
  return <div className="artist-strip" aria-label={label}>
    {assetIds.map((assetId) => onOpen
      ? <button key={assetId} type="button" className="artist-strip__item" aria-label={`${label} 이미지 열기`} onClick={() => onOpen(assetId)}>
        {!privacyMode && <AssetImage src={thumbnailUrl(assetId)} alt="" loading="lazy" decoding="async" draggable={false} />}
      </button>
      : <span key={assetId} className="artist-strip__item">{!privacyMode && <AssetImage src={thumbnailUrl(assetId)} alt="" loading="lazy" decoding="async" draggable={false} />}</span>)}
  </div>;
}
