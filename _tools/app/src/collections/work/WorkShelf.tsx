import { useLayoutEffect, useRef, type ReactNode } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { createHorizontalWheelHandler } from "../../shared/ui/useHorizontalWheel";
import type { CollectionSummary } from "../../library/types";
import { CollectionShelfCase } from "../case/LightCase";
import { collectionCoverUrl } from "../collectionCover";
import "./WorkShelf.css";

type ShelfProps<T> = {
  items: readonly T[];
  currentId: string;
  privacy: boolean;
  onChoose(id: string): void;
};

export function DesktopWorkShelf(props: ShelfProps<CollectionSummary>) {
  return <WorkShelf {...props} label={props.items[0]?.type === "movie" ? "영화 선반" : "게임 선반"}
    renderCase={(item, selected) => <CollectionShelfCase collection={item} front={collectionCoverUrl(item)}
      privacy={props.privacy} active selected={selected} />} />;
}

// The exhibit follows the order the user opened, including filters and Showcase order.
// Bound mounted cases to the visible run so browsing a large group does not load every spine.
const step = 108;
export function WorkShelf<T extends { id: string; name: string }>({ items, currentId, label, onChoose, renderCase }: ShelfProps<T> & {
  label: string;
  renderCase(item: T, selected: boolean): ReactNode;
}) {
  const track = useRef<HTMLDivElement>(null);
  const current = items.findIndex(item => item.id === currentId);
  const row = useVirtualizer({
    horizontal: true, getScrollElement: () => track.current, count: items.length,
    estimateSize: () => step, overscan: 2, getItemKey: index => items[index].id,
    initialRect: { width: 960, height: 172 }, initialOffset: Math.max(0, (current - 4) * step),
  });
  useLayoutEffect(() => {
    const node = track.current;
    if (!node || current < 0) return;
    const left = current * step;
    if (node.clientWidth && (left < node.scrollLeft || left + step > node.scrollLeft + node.clientWidth)) {
      node.scrollLeft = left - (node.clientWidth - step) / 2;
    }
  }, [current, row.scrollRect?.width]);
  useLayoutEffect(() => {
    const node = track.current;
    if (!node) return;
    const wheel = createHorizontalWheelHandler(node);
    node.addEventListener("wheel", wheel, { passive: false });
    return () => node.removeEventListener("wheel", wheel);
  }, []);
  return <section className="work-shelf" aria-label={label}>
    <div className="work-shelf__heading"><strong>{label}</strong><span>{items.length.toLocaleString()}작품</span>
      <span>{current + 1} / {items.length}</span></div>
    <div className="work-shelf__track" ref={track}>
      <div style={{ width: row.getTotalSize(), height: "100%", position: "relative" }}>
        {row.getVirtualItems().map(({ index, start, size, key }) => {
          const item = items[index];
          const selected = current === index;
          return <button key={key} type="button" className="work-shelf__case" style={{ left: start, width: size }}
            aria-current={selected} title={item.name} aria-label={item.name}
            onClick={() => { if (!selected) onChoose(item.id); }}>
            {renderCase(item, selected)}
            <span className="work-shelf__title">{item.name}</span>
          </button>;
        })}
      </div>
    </div>
  </section>;
}
