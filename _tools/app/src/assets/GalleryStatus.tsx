import { EyeIcon, MinusIcon, PlusIcon } from "@heroicons/react/24/outline";
import { useGalleryCount } from "./galleryCount";

type Props = {
  total: number | null;
  selected: number;
  thumbnailRowHeight: number;
  onOpen?: () => void;
};

/** Same density as the View menu. Moving right enlarges thumbnails, so fewer fit in a row. */
export function GalleryStatus({ total, selected, thumbnailRowHeight, onOpen }: Props) {
  const [perRow, setPerRow] = useGalleryCount(thumbnailRowHeight);
  return <div className="gallery-status">
    <button type="button" onClick={onOpen} disabled={!onOpen} title={onOpen ? "감상" : "에셋을 먼저 선택하세요"}>
      <EyeIcon aria-hidden="true" />감상
    </button>
    <span>{total !== null && `${total.toLocaleString("ko-KR")}개 항목`}{selected > 0 && ` · ${selected.toLocaleString("ko-KR")}개 선택`}</span>
    <div className="gallery-status__zoom">
      <button type="button" aria-label="썸네일 축소" disabled={perRow >= 12} onClick={() => setPerRow(perRow + 1)}><MinusIcon aria-hidden="true" /></button>
      <input type="range" aria-label="썸네일 크기" min={0} max={9} value={12 - perRow}
        aria-valuetext={`한 줄에 ${perRow}개`} onChange={event => setPerRow(12 - event.currentTarget.valueAsNumber)} />
      <button type="button" aria-label="썸네일 확대" disabled={perRow <= 3} onClick={() => setPerRow(perRow - 1)}><PlusIcon aria-hidden="true" /></button>
    </div>
  </div>;
}
