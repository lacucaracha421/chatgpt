import * as RadixDialog from "@radix-ui/react-dialog";
import { useMotionSurface } from "./useMotionSurface";
import { XMarkIcon } from "@heroicons/react/24/outline";
import { useCallback, useId, useLayoutEffect, useRef, useState, type CSSProperties, type ReactElement, type ReactNode } from "react";
import { useBackHandler } from "../navigation/BackNavigation";

const EDGE = 12;
const GAP = 8;
type AnchoredPanelProps = {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  trigger: ReactElement;
  title: string;
  description?: string;
  anchor?: "index" | "rail" | "below";
  showHeader?: boolean;
  children: ReactNode;
  footer?: ReactNode;
};

/** A non-modal, viewport-bounded sheet that never reserves gallery space. */
export function AnchoredPanel({ open, onOpenChange, trigger, title, description, children, footer, anchor = "index", showHeader = true }: AnchoredPanelProps) {
  const id = useId();
  const triggerRef = useRef<HTMLButtonElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const [contentNode, setContentNode] = useState<HTMLDivElement | null>(null);
  const surfaceRef = useMotionSurface("menu");
  const attachContent = useCallback((node: HTMLDivElement | null) => { contentRef.current = node; setContentNode(node); surfaceRef(node); }, [surfaceRef]);
  const [position, setPosition] = useState<CSSProperties>({ visibility: "hidden" });
  const closeRef = useRef(onOpenChange);
  closeRef.current = onOpenChange;
  useBackHandler(() => closeRef.current(false), 90, open);
  useLayoutEffect(() => {
    if (!open) return;
    const triggerNode = triggerRef.current;
    const content = contentNode;
    if (!triggerNode || !content) return;
    const navigation = triggerNode.closest<HTMLElement>(".workspace-navigation");
    // The sidebar stays visible when its inner index is collapsed.
    const index = (anchor === "rail" ? triggerNode.closest<HTMLElement>(".workspace-rail") ?? navigation : null)
      ?? triggerNode.closest<HTMLElement>(".workspace-index")
      ?? navigation?.querySelector<HTMLElement>(".workspace-index")
      ?? triggerNode;
    const positionPanel = () => {
      const triggerRect = triggerNode.getBoundingClientRect();
      const side = index.getBoundingClientRect();
      const rect = content.getBoundingClientRect();
      // Entrance scale must not change the settled viewport bounds.
      const panelWidth = content.offsetWidth || rect.width, panelHeight = content.offsetHeight || rect.height;
      const viewport = window.visualViewport;
      const width = viewport?.width ?? window.innerWidth;
      const height = viewport?.height ?? window.innerHeight;
      const offsetX = viewport?.offsetLeft ?? 0;
      const offsetY = viewport?.offsetTop ?? 0;
      const below = anchor === "below" || (anchor === "rail" && side.width > side.height);
      const left = below
        ? Math.max(offsetX + EDGE, Math.min(anchor === "below" ? triggerRect.left : triggerRect.right - panelWidth, offsetX + width - panelWidth - EDGE))
        : Math.max(offsetX + EDGE, Math.min(side.right + GAP, offsetX + width - panelWidth - EDGE));
      const top = below
        ? Math.max(offsetY + EDGE, Math.min(triggerRect.bottom + GAP, offsetY + height - panelHeight - EDGE))
        : Math.max(offsetY + EDGE, Math.min(triggerRect.bottom - panelHeight, offsetY + height - panelHeight - EDGE));
      setPosition({ left, top, visibility: "visible", transformOrigin: `${Math.max(0, Math.min(panelWidth, triggerRect.right - left))}px ${below ? 0 : Math.max(0, Math.min(panelHeight, triggerRect.top + triggerRect.height / 2 - top))}px` });
    };
    positionPanel();
    const observer = new ResizeObserver(positionPanel);
    observer.observe(content);
    observer.observe(index);
    window.addEventListener("resize", positionPanel);
    window.visualViewport?.addEventListener("resize", positionPanel);
    return () => { observer.disconnect(); window.removeEventListener("resize", positionPanel); window.visualViewport?.removeEventListener("resize", positionPanel); };
  }, [open, contentNode, anchor]);
  return <RadixDialog.Root modal={false} open={open} onOpenChange={onOpenChange}>
    <RadixDialog.Trigger ref={triggerRef} asChild>{trigger}</RadixDialog.Trigger>
    <RadixDialog.Portal>
      <RadixDialog.Content ref={attachContent} className="ui-anchored-panel"
        style={position} data-workspace-popover={id} aria-modal={false} aria-describedby={undefined} aria-label={showHeader ? undefined : title}
        onCloseAutoFocus={anchor === "rail" ? event => { event.preventDefault(); triggerRef.current?.focus({ preventScroll: true }); } : undefined}
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          const content = contentRef.current;
          const previousFocus = document.activeElement;
          requestAnimationFrame(() => {
            // A nested menu or another interaction may have taken focus before this frame.
            if (!content?.isConnected || document.activeElement !== previousFocus) return;
            // Skip controls inside closed <details> or otherwise hidden, which cannot take focus.
            const first = (selector: string) => [...content.querySelectorAll<HTMLElement>(selector)].find(node => node.checkVisibility?.() ?? true);
            (first("select:not(:disabled), input:not(:disabled)") ?? first("button:not(:disabled)") ?? content).focus({ preventScroll: true });
          });
        }}
        onEscapeKeyDown={(event) => { event.preventDefault(); event.stopPropagation(); onOpenChange(false); }}
        onInteractOutside={(event) => {
          const target = event.target;
          // A child menu may live in another DOM portal.
          if (target instanceof Node && contentRef.current?.contains(target)) event.preventDefault();
          if (target instanceof Element && target.closest("[data-panel-owner]")?.getAttribute("data-panel-owner") === id) event.preventDefault();
        }}
      >
        {!showHeader && <RadixDialog.Title hidden>{title}</RadixDialog.Title>}
        {showHeader && <div className="ui-anchored-panel__head">
          <RadixDialog.Title>{title}</RadixDialog.Title>
          <RadixDialog.Close className="ui-button ui-button--icon ui-button--ghost" aria-label={`${title} 닫기`}><XMarkIcon aria-hidden="true" /></RadixDialog.Close>
        </div>}
        {description && <p className="ui-anchored-panel__context">{description}</p>}
        <div className="ui-anchored-panel__body">{children}</div>
        {footer && <div className="ui-anchored-panel__foot">{footer}</div>}
      </RadixDialog.Content>
    </RadixDialog.Portal>
  </RadixDialog.Root>;
}
