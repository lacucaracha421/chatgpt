import { useLayoutEffect, useState, type ReactNode, type RefObject } from "react";
import { AdjustmentsHorizontalIcon } from "@heroicons/react/24/outline";
import { Menu } from "./Menu";
import { SegmentedControl } from "./SegmentedControl";
import { PerRowControl } from "./PerRowControl";
import { ViewOptionsSection } from "./ViewOptionsSection";

export function ViewOptionsLabel() {
  return <><AdjustmentsHorizontalIcon aria-hidden="true" /><span>보기</span></>;
}

/** 보기: `leading` sections (what is shown) come first, then 배치 with 한 줄에 N개, then `children`. */
export function ViewOptionsMenu<T extends string>({ layout, options, onLayoutChange, layoutShortcuts, perRow, min, max, onPerRowChange, hideSize = false, sizeControl, leading, children }: {
  layout: T; options: { value: T; label: string }[]; onLayoutChange(value: T): void;
  /** Keep the layout picker in the menu only when the toolbar has no visible shortcuts. */
  layoutShortcuts?: RefObject<HTMLElement | null>;
  perRow: number; min: number; max: number; onPerRowChange(value: number): void;
  /** Hide 한 줄에 N개 when another always-visible size control (e.g. bottom zoom slider) owns it. */
  hideSize?: boolean;
  /** Shown in place of 한 줄에 N개 (the game and AV 책장 sizes its spines instead). */sizeControl?: ReactNode; leading?: ReactNode; children?: ReactNode;
}) {
  const [shortcutsVisible, setShortcutsVisible] = useState(false);
  useLayoutEffect(() => {
    const group = layoutShortcuts?.current;
    if (!group) return;
    // The menu is portalled outside the toolbar's container query.
    const measure = () => setShortcutsVisible(getComputedStyle(group).display !== "none");
    measure();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(group);
    return () => observer?.disconnect();
  }, [layoutShortcuts]);
  return <Menu label="보기" align="end" triggerClassName="asset-toolbar__quiet-menu"
    trigger={<ViewOptionsLabel />} contentClassName="ui-view-options"
    content={<div className="ui-view-options__content" onKeyDown={event => event.stopPropagation()}>
      {leading}
      <ViewOptionsSection title="배치">
        {!(layoutShortcuts && shortcutsVisible) && <SegmentedControl label="배치" options={options} value={layout} onChange={onLayoutChange} fullWidth />}
        {sizeControl ?? (!hideSize && <PerRowControl value={perRow} min={min} max={max} onChange={onPerRowChange} />)}
      </ViewOptionsSection>
      {children}
    </div>} />;
}
