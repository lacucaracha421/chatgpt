import type { AlbumEntry, ClassificationEntry } from "../library/types";
import type { ClassificationDropTarget, InternalDragPayload } from "../shared/interaction/pointerDrag";

export type SidebarDropTarget = Exclude<ClassificationDropTarget, { kind: "character" }> & { shelf?: true };

/** The row without the gap its own drop mark opens above or below it (the rows part there), so the half the pointer is in does not flip while the gap opens. */
function rowBox(element: HTMLElement) {
  const rect = element.getBoundingClientRect();
  const style = typeof getComputedStyle === "function" ? getComputedStyle(element) : null;
  const top = Number.parseFloat(style?.paddingTop ?? "") || 0, bottom = Number.parseFloat(style?.paddingBottom ?? "") || 0;
  // Only a row showing a drop mark carries the gap; its normal padding is zero vertically.
  const gap = element.dataset.dropState === "valid" && element.dataset.dropPosition !== "inside";
  return gap ? { top: rect.top + top, height: rect.height - top - bottom } : { top: rect.top, height: rect.height };
}

/** A group row is a drop place only for another group of the same series; the upper half drops before it, the lower half after. */
function groupTargetAt(x: number, y: number, payload: Extract<InternalDragPayload, { kind: "character-group" }>): SidebarDropTarget | null {
  const element = document.elementFromPoint?.(x, y)?.closest<HTMLElement>("[data-character-group-id]");
  const entryId = element?.dataset.characterGroupId;
  if (!element || !entryId) return null;
  const rect = rowBox(element);
  const position = rect.height > 0 && y - rect.top >= rect.height / 2 ? "after" : "before";
  return { kind: "character-group", entryId, position, valid: entryId !== payload.groupId && element.dataset.seriesId === payload.seriesId };
}

export function sidebarTargetAt(x: number, y: number, payload: InternalDragPayload, entries: ClassificationEntry[], albums: AlbumEntry[]): SidebarDropTarget | null {
  if (payload.kind === "character-group") return groupTargetAt(x, y, payload);
  const element = document.elementFromPoint?.(x, y)?.closest<HTMLElement>("[data-classification-id], [data-album-id], [data-series-drop-id]");
  const seriesId = element?.dataset.seriesDropId;
  if (seriesId) {
    if (payload.kind !== "assets" || element?.closest("[inert]") || !entries.some(entry => entry.id === seriesId)) return null;
    return { kind: "classification", entryId: seriesId, position: "inside", valid: true, shelf: true };
  }
  const kind = element?.dataset.albumId ? "album" : "classification";
  const entryId = kind === "album" ? element?.dataset.albumId : element?.dataset.classificationId;
  if (!element || !entryId) return null;
  const rect = rowBox(element);
  const fraction = rect.height > 0 ? (y - rect.top) / rect.height : 0.5;
  const position = payload.kind === "classification" && kind === "classification"
    ? fraction < 0.25 ? "before" : fraction > 0.75 ? "after" : "inside"
    : "inside";
  const target = { kind, entryId, position, valid: true } as const;
  const valid = payload.kind === "assets"
    || payload.kind === kind && (kind === "album"
      ? validTreeDrop(payload.entryId, entryId, albums)
      : validClassificationDrop(payload.entryId, target, entries));
  return { ...target, valid };
}

function validClassificationDrop(entryId: string, target: SidebarDropTarget, entries: ClassificationEntry[]) {
  const entry = entries.find((candidate) => candidate.id === entryId);
  const destination = entries.find((candidate) => candidate.id === target.entryId);
  if (!entry || !destination || entry.id === destination.id) return false;
  const parentId = target.position === "inside" ? destination.id : destination.parentId;
  const parent = entries.find((candidate) => candidate.id === parentId);
  if (target.position === "inside" && entry.parentId === parentId) return false;
  if (isDescendant(parentId, entry.id, entries)) return false;
  if (entries.some((candidate) => candidate.id !== entry.id && candidate.parentId === parentId && candidate.name.toLocaleLowerCase() === entry.name.toLocaleLowerCase())) return false;
  return entry.kind !== "work" || parent?.kind === "root";
}

function validTreeDrop(entryId: string, parentId: string, entries: Array<{ id: string; name: string; parentId: string | null }>) {
  const entry = entries.find((candidate) => candidate.id === entryId);
  const parent = entries.find((candidate) => candidate.id === parentId);
  return Boolean(entry && parent
    && entry.parentId !== parent.id
    && parent.id !== entry.id
    && !isDescendant(parent.id, entry.id, entries)
    && !entries.some((candidate) => candidate.id !== entry.id && candidate.parentId === parent.id && candidate.name.toLocaleLowerCase() === entry.name.toLocaleLowerCase()));
}

function isDescendant(candidateId: string | null, ancestorId: string, entries: Array<{ id: string; parentId: string | null }>) {
  let current = entries.find((entry) => entry.id === candidateId);
  while (current) {
    if (current.id === ancestorId) return true;
    current = entries.find((entry) => entry.id === current?.parentId);
  }
  return false;
}

export function nativeDropClientPoint(position: { x: number; y: number }) {
  const scale = Number.isFinite(window.devicePixelRatio) && window.devicePixelRatio > 0 ? window.devicePixelRatio : 1;
  return { x: position.x / scale, y: position.y / scale };
}

export function sameAssetIds(left: string[] | null, right: string[]) {
  return Boolean(left && left.length === right.length && left.every((id, index) => id === right[index]));
}

export function outsideViewport(x: number, y: number) {
  return x < 0 || y < 0 || x > window.innerWidth || y > window.innerHeight;
}

/** The click that follows a finished drag lands on the dragged row (it holds the pointer); it must not open that row. */
export function swallowNextClick() {
  const swallow = (event: Event) => { event.stopPropagation(); event.preventDefault(); };
  window.addEventListener("click", swallow, { capture: true, once: true });
  window.setTimeout(() => window.removeEventListener("click", swallow, { capture: true }), 100);
}
