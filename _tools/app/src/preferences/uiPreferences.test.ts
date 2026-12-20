import { describe, expect, it } from "vitest";
import {
  DEFAULT_UI_PREFERENCES,
  loadUiPreferences,
  saveUiPreferences,
  UI_PREFERENCES_KEY,
} from "./uiPreferences";

function storage(): Storage {
  const values = new Map<string, string>();
  return {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => values.set(key, value),
    removeItem: (key) => values.delete(key),
    clear: () => values.clear(),
    key: (index) => [...values.keys()][index] ?? null,
    get length() {
      return values.size;
    },
  };
}

describe("UI preferences", () => {
  it("defaults to RTL and migrates legacy LTR only once, preserving later explicit choices", () => {
    const target = storage();
    expect(loadUiPreferences(target).mangaReadingDirection).toBe("rtl");
    target.clear();
    target.setItem(UI_PREFERENCES_KEY, JSON.stringify({ mangaReadingDirection: "ltr", appZoom: 125, futureField: "keep" }));
    expect(loadUiPreferences(target)).toMatchObject({ mangaReadingDirection: "rtl", appZoom: 125 });
    expect(JSON.parse(target.getItem(UI_PREFERENCES_KEY)!)).toMatchObject({ mangaReadingDirection: "rtl", futureField: "keep" });
    saveUiPreferences({ ...loadUiPreferences(target), mangaReadingDirection: "ltr" }, target);
    expect(loadUiPreferences(target).mangaReadingDirection).toBe("ltr");
    expect(loadUiPreferences(target).mangaReadingDirection).toBe("ltr");
  });
  it("saves preferences for a later load", () => {
    const localStorage = storage();
    const value = {
      galleryLayout: "masonry" as const,
      metadataVisible: false,
      privacyMode: false, nsfwFilter: false,
      appZoom: 100,
      sidebarWidth: 240,
      expandedClassificationIds: ["a"],
      classificationOrderIds: [],
      pinnedClassificationIds: ["pinned-folder"],
      expandedAlbumIds: ["album-a"],
      assetSort: "oldest" as const,
      assetDurationFilter: "all" as const,
      thumbnailRowHeight: 220,
      creatorCardSize: 240,
      collectionType: "manga" as const,
      mangaReadingDirection: "rtl" as const,
      mangaPageMode: "double" as const,
      mangaCoverSingle: false,
      mangaViewerMargin: "wide" as const,
      mangaViewerGap: "wide" as const,
    };

    saveUiPreferences(value, localStorage);

    expect(loadUiPreferences(localStorage)).toEqual(value);
  });

  it("uses defaults when stored JSON is malformed", () => {
    const localStorage = storage();
    localStorage.setItem(UI_PREFERENCES_KEY, "{");

    expect(loadUiPreferences(localStorage)).toEqual(DEFAULT_UI_PREFERENCES);
  });

  it("restores privacy mode and replaces an invalid value with false", () => {
    const localStorage = storage();
    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({ privacyMode: true }));
    expect(loadUiPreferences(localStorage).privacyMode).toBe(true);

    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({ privacyMode: "on" }));
    expect(loadUiPreferences(localStorage).privacyMode).toBe(false);
  });

  it("migrates a missing thumbnail height and clamps stored values", () => {
    const localStorage = storage();
    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({ thumbnailRowHeight: 999 }));
    expect(loadUiPreferences(localStorage).thumbnailRowHeight).toBe(320);

    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({ thumbnailRowHeight: 40 }));
    expect(loadUiPreferences(localStorage).thumbnailRowHeight).toBe(96);
  });

  it("migrates a missing creator card size and clamps stored values", () => {
    const localStorage = storage();
    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({ creatorCardSize: 999 }));
    expect(loadUiPreferences(localStorage).creatorCardSize).toBe(320);

    localStorage.setItem(UI_PREFERENCES_KEY, JSON.stringify({ creatorCardSize: 40 }));
    expect(loadUiPreferences(localStorage).creatorCardSize).toBe(96);
  });

});

it('persists the independent NSFW preference and defaults missing legacy values to off',()=>{
 localStorage.clear();expect(loadUiPreferences().nsfwFilter).toBe(false);
 saveUiPreferences({...DEFAULT_UI_PREFERENCES,privacyMode:true,nsfwFilter:true});
 expect(loadUiPreferences()).toMatchObject({privacyMode:true,nsfwFilter:true});
 saveUiPreferences({...loadUiPreferences(),privacyMode:false});
 expect(loadUiPreferences()).toMatchObject({privacyMode:false,nsfwFilter:true});
});
