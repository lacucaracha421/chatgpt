import type { AssetView } from "../library/types";

type CollectionView = Extract<AssetView, { kind: "collections" }>;

function collectionLevel(view: CollectionView) {
  if (view.releaseCalendar || view.releaseProvider || view.kakaoReview) return 2;
  return view.showcase ? 1 : 0;
}

/** A local return closes a section, even if its media type changed while it was open. */
export function recordCollectionNavigation(history: AssetView[], current: CollectionView, next: CollectionView) {
  const level = collectionLevel(next);
  if (collectionLevel(current) <= level) {
    history.push(current);
    return;
  }
  let previous = history[history.length - 1];
  while (previous?.kind === "collections" && collectionLevel(previous) > level) {
    history.pop();
    previous = history[history.length - 1];
  }
  if (previous?.kind === "collections" && previous.typeFilter === next.typeFilter && collectionLevel(previous) === level) {
    history.pop();
  }
}

export function backNavigationTab(view: AssetView): string {
  switch (view.kind) {
    // The 작가 hub is an asset quick view: back from it returns to the folder it was opened from.
    case "classification": case "albums": case "album":
    case "artists": case "creator": case "description_search": return "assets";
    case "collection": case "collections": return "collections";
    default: return view.kind;
  }
}

export function initialWorkspaceView(): AssetView {
  if (!__LAKOMICS_PREVIEW__) return { kind: "home" };
  switch (new URLSearchParams(window.location.search).get("view")) {
    case "assets": return { kind: "classification", classificationId: null };
    case "assets-folder": return { kind: "classification", classificationId: "class-reverse" };
    case "character-series": {
      const params = new URLSearchParams(window.location.search);
      return { kind: "classification", classificationId: "class-zzz", characterId: params.get("character") ?? undefined, characterGroupId: params.get("group") ?? undefined };
    }
    case "assets-parent": return { kind: "classification", classificationId: "class-game" };
    case "artists": return { kind: "artists" };
    case "artist": return { kind: "creator", creatorKey: "artist-1" };
    case "albums": return { kind: "albums" };
    case "collections": return { kind: "collections", typeFilter: "game", showcase: false };
    case "collection-detail": return { kind: "collection", collectionId: new URLSearchParams(window.location.search).get("id") ?? "game-1" };
    case "calendar": return { kind: "collections", typeFilter: "game", showcase: false, releaseCalendar: true };
    case "manga":
    case "manga-catalog": return { kind: "manga" };
    case "archive": return { kind: "archive" };
    case "notes": return { kind: "notes" };
    case "settings": return { kind: "settings", section: "frequent" };
    default: return { kind: "home" };
  }
}

