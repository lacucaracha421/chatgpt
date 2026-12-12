const paintedPull = ".spine-shelf__out:not(.is-leaving):not(.is-preparing)";

function mangaHero(host: HTMLElement, collectionId: string) {
  // A series can span several packed rows. A body portal belongs only to the
  // run that created it, and only while that volume occupies the selected slot.
  const stage = host.closest(".motion-stage");
  const work = stage?.querySelector<HTMLElement>(':scope > [data-motion-view="collection-work"] .work-surface:not([aria-hidden="true"])');
  if (work?.dataset.collectionId && work.dataset.collectionId !== collectionId) return null;
  const active = work?.querySelector<HTMLElement>('.manga-spine[aria-pressed="true"]')?.dataset.volumeId;
  for (const label of host.querySelectorAll<HTMLElement>(".manga-shelf-row__label[data-collection-id]")) {
    if (label.dataset.collectionId !== collectionId) continue;
    const run = label.closest(".manga-shelf-run");
    const bookcase = run?.querySelector<HTMLElement>(".manga-bookcase");
    if (!bookcase) continue;
    const spine = Array.from(bookcase.querySelectorAll<HTMLElement>(".manga-spine[data-volume-id]"))
      .find(item => active ? item.dataset.volumeId === active : item.getAttribute("aria-pressed") === "true");
    if (!spine) continue;
    if (!spine.hasAttribute("data-out")) return spine.querySelector<HTMLElement>(".manga-spine-strip");
    const portal = host.ownerDocument.getElementById(bookcase.dataset.pullId ?? "");
    if (portal?.matches(paintedPull) && portal.dataset.pullVolume === spine.dataset.volumeId) {
      return portal.querySelector<HTMLElement>(".collection-case-object");
    }
  }
  return null;
}

/**
 * The shared object of a shelf item and its work screen, for the browser's shelf <-> work snapshot
 * (AreaSwitch `hero`). Capture outside the preserve-3d renderer: naming that renderer
 * would flatten its faces. The snapshot must contain the entire case or book.
 */
export function collectionHero(key: string, host: HTMLElement, collectionId: string) {
  if (key === "collection-work") {
    // A second surface may still be decoding or retained from the previous work.
    const surface = host.querySelector<HTMLElement>('.work-surface:not([aria-hidden="true"])');
    if (surface?.dataset.collectionId && surface.dataset.collectionId !== collectionId) return null;
    if (!surface && host.querySelector(".work-surface")) return null;
    return (surface ?? host).querySelector<HTMLElement>('.work-case-slot:not([aria-hidden="true"]) .collection-case-object, .manga-book-object, .work-flat-slot:not([aria-hidden="true"]) .work-flat-sheet');
  }
  if (key !== "collections") return null;
  // The 책장's pulled-out case is the same 3D model as the work screen's.
  const out = Array.from(host.querySelectorAll<HTMLElement>(paintedPull)).find(element => element.dataset.id === collectionId);
  if (out) return out.querySelector<HTMLElement>(".collection-case-object");
  const card = Array.from(host.querySelectorAll<HTMLElement>(".collection-card[data-collection-id]")).find(element => element.dataset.collectionId === collectionId);
  if (!card) return mangaHero(host, collectionId);
  return card.querySelector<HTMLElement>('.collection-card__light:not([aria-hidden="true"]) .collection-light-case, .collection-card__object:not([aria-hidden="true"]) .collection-card__cover') ?? null;
}
