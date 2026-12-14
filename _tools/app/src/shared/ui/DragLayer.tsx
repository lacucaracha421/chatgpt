import type { PointerDragState } from "../interaction/pointerDrag";

export function DragLayer({ state, destination }: { state: PointerDragState; destination?: string }) {
  if (state.phase !== "dragging") return null;
  const label = state.payload.kind === "assets"
    ? `${state.payload.assetIds.length}개 자산${destination ? " · " + destination : ""}`
    : state.payload.kind === "character-group" ? "그룹 순서 변경" : "폴더 이동";
  return <div className="ui-drag-layer" data-kind={state.payload.kind} style={{ transform: `translate(${state.x + 12}px, ${state.y + 12}px)` }} aria-hidden="true">{label}</div>;
}
