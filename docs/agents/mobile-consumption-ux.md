# Lakomics Mobile consumption UX

Source review on 2026-12-15 supersedes the 2026-10-22 snapshot at `2e8db984` (Android 0.9.140). Use the [Android guide](../../android/README.md) for current capabilities and packaging. Keep [device checks and deployment evidence](../roadmap/lakomics-backlog.md) separate from browser previews.

Use the [Graphite sidebar reference](graphite-workspace.md#left-sidebar-reference) and [shared foundation](../../DESIGN.md#12-foundation-pc-and-tablet). Apply the same roles, states and display rules in the same design round. Follow [tablet sizing](../../_tools/app/mobile-client/graphite.css) for touch, portrait and gestures. Keep bottom navigation and sheets.

This document defines the consumption-oriented UI and loading behavior for the
Galaxy Tab Lakomics client. It refines the product direction in `mobile.md`;
current code and contracts remain authoritative for implemented behavior.
Concrete implementation work belongs in `docs/roadmap/lakomics-backlog.md` when
it is scheduled.

## Experience priority

Mobile should optimize for these activities in order:

1. inspect recently saved media immediately;
2. choose a classification or creator and browse it deliberately;
3. rediscover older media without a specific destination.

Historical (superseded by `DESIGN.md` §12 and the current tablet source): the
2026-09-19 user direction prioritized portrait over landscape. Its guidance to
reduce persistent chrome, redundant headings and explanatory copy, keep assets and
thumbnails dominant, and preserve loading/error feedback and Android Back behavior
remains applicable; the shared foundation now follows the PC-first rule.

## Scope

This design covers:

- the Mobile home hierarchy;
- classification-based library browsing;
- aspect-ratio-preserving grids and density control;
- image and video viewer sizing;
- progressive thumbnail-to-original loading;
- bounded adjacent-image preloading;
- loading, error, and state-restoration behavior.

This design does not cover:

- Historical scope note: Collections or Showcase implementation was outside this
  document's original scope; the current tablet source includes Collections.
- Online Manga Catalog browsing, catalog bookmarks, or reading-progress sync;
- Android `DocumentsProvider` or the native application shell;
- a new cloud `display.webp` representation;
- deep desktop management; supported tablet folder/Album edits and batch organization now follow the current shared tools.

Collections and the Online Manga Catalog are current tablet destinations; their
detailed behavior is outside this focused consumption reference and follows the
current source and subsystem documents.

## Information architecture

Historical (superseded by the current tablet source and `DESIGN.md` §12): the
initial bottom navigation contained two destinations:

- **Home** — inspect recent additions and enter lightweight revisit
  or discovery experiences;
- **Library** — browse the existing classification hierarchy and its assets.

The current tablet bottom navigation is **홈 · 에셋 · 컬렉션 · 카탈로그 · 메모**. More reaches secondary tools. Use shared pins and the folder drawer, recent destinations, long-press action sheets, select all and drag selection. Android Back closes the foremost surface before navigating away.

With folder editing enabled, use 새 폴더 in the 분류 header to create a top-level folder. Ordinary folders also support child creation, renaming and icon or color changes. The tablet supports Albums, Asset organization and authorized Collections and AV edits. Folder moves, folder deletion and deep character management remain PC-only.

Use 더보기 for settings, transfer and secondary destinations. Keep bottom navigation available for primary destinations.

## Home

[Home](../../_tools/app/mobile-client/Home.tsx) uses the shared Sunday to Saturday month grid. The month title opens a year and month picker. The [day sheet](../../_tools/app/mobile-client/homeTablet/TabletDaySheet.tsx) offers a memo, releases, saved images and subscription information. Manage entries in 메모. Keep quick memo, daily cards and attention shortcuts available. Open kept links from More or Find. Continue and the initial Recent gallery are historical.

**Saved images.** Tapping 저장한 이미지 opens only images from the selected local day. Use the [shared day range](../../_tools/app/src/home/homeMonthModel.ts) from local midnight to the next local midnight, with an exclusive end. Keep the day in [request and view identity](../../_tools/app/mobile-client/model.ts). The [server](../../server/lakomics-api/library_assets.py) must echo the requested `saved_day`. If that filter is unavailable, surface the failure instead of showing the whole library.

## Aspect-ratio-preserving gallery

The current tablet asset gallery uses a justified-row layout:

- every image is shown at its complete intrinsic aspect ratio;
- rows share a target height while tile widths vary by media aspect ratio;
- the final row may remain ragged rather than crop or distort its items;
- video posters follow the same geometry and retain a clear video marker;
- tile order remains the query order from left to right, then top to bottom.

Layout calculations use stored media dimensions. A missing or invalid aspect
ratio uses a neutral fallback ratio until valid metadata is available. Loading
an image must not change the geometry of already laid-out rows.

### Density control

The 타일 크기 slider in 보기 has five steps from 크게 to 촘촘하게. 균형 is the default. [Density settings](../../_tools/app/mobile-client/model.ts) select the target row height. Persist the preference on the device and retain the visible anchor during reflow when practical.

The [shared tablet gallery](../../_tools/app/mobile-client/Gallery.tsx) uses collection dates for chronological headings. Retain the headings below folder shelves. A shuffled or favourites ranking has no chronological month index. Preserve the query order.

## Navigation and state continuity

- The previous grid remains visible until a replacement view has a committed
  first page; navigation must not flash an empty gallery.
- Responses from superseded queries or selections are ignored.
- Returning from the viewer restores the gallery, density, selected view, and
  scroll position.
- Use the shared folder drawer and recent destinations for the hierarchy. Preserve the current folder when the tablet rotates.
- Cursor requests remain bounded, while continuous scrolling appends subsequent
  batches. Virtualized rows keep the full library out of the DOM. The next batch
  is prefetched as metadata only; visible thumbnails never block a list commit.

## Media viewer

For ordinary library Assets, the viewer offers 원본 저장 and sharing when privacy permits. Pending captures and masked views have separate restrictions. [Information](../../_tools/app/mobile-client/ViewerInfo.tsx) can open the artist, show assigned classification paths and list other images from the same post when data is available.

The viewer opens immediately and prioritizes the media surface.

### Initial fit

- At the default zoom, the complete image or video fits inside the usable
  Galaxy Tab viewport, including safe areas and any visible viewer controls.
- Initial viewing never requires vertical page scrolling or dragging to find an
  edge of the media.
- Images and videos preserve their intrinsic aspect ratio and use contain-style
  sizing. Letterboxing is preferable to cropping or distortion.
- Switching to another item resets the viewer to the fitted state.

### Image zoom

- Pinch zoom is available for images only.
- Panning becomes active only after the image is enlarged beyond the fitted
  scale.
- At fitted scale, horizontal gestures belong to previous/next navigation
  rather than image panning.
- An original request started for zoom is cancelled or ignored if the active
  asset changes before it completes.

### Video

- Video always starts contained within the usable viewport.
- The shared video player controls remain operable. Their gestures must never trigger a gallery swipe.
- The poster remains visible until the video can present a frame.
- Metadata remains available on demand rather than permanently reducing the
  media area.

## Progressive media loading

The first implementation reuses the existing cloud `thumbnail` and `original`
variants. It does not add a third representation.

### Image open sequence

1. Reuse the already displayed thumbnail and open the viewer without a blank
   intermediate frame.
2. Fit that thumbnail to the viewer using the asset's intrinsic aspect ratio.
3. Request the original in the background.
4. Decode the original before replacing the thumbnail in place.
5. Keep the thumbnail visible if the original request or decode fails, and
   offer a non-destructive retry.

The replacement must not alter zoom, viewport geometry, or the active viewer
sequence. A late result for an inactive asset is ignored.

### Adjacent-image preload

- After the active item is known, preload at most the immediately previous and
  next image originals.
- Preloading is deduplicated by asset ID and variant.
- A change of viewer sequence or active view cancels or invalidates irrelevant
  work.
- Preload failures are silent; they do not interrupt the current item.
- Videos are not preloaded as adjacent originals in this first pass.

### Video open sequence

1. Reuse the server thumbnail as an immediate fitted poster.
2. Request only the selected video's original media ticket.
3. Prepare metadata and playback without removing the poster prematurely.
4. Let range-capable media delivery and the native video element own buffering
   and seeking behavior.

The viewer must not download neighboring videos speculatively.

## Why thumbnails do not replace viewer media

Current Lakomics image thumbnails are bounded to 360 px and encoded as lossy
WebP at quality 85. They are appropriate for an immediate placeholder and grid
display, but too small to be the settled full-screen image on a Galaxy Tab.

The initial optimization is therefore `thumbnail -> original`, not
`thumbnail -> display.webp -> original`. A viewer-sized representation may be
considered later only if device measurements show that bounded preloading and
progressive replacement still leave unacceptable original-load or decode
latency. Originals must not be destructively replaced as part of that decision.

## Loading and failure behavior

- Home keeps the calendar available as secondary data arrives. Preserve the selected month and date during refresh.
- An already useful grid or viewer thumbnail is never replaced by a global
  loading message.
- Loading uses the §12 skeleton blocks in the shape of the content; content areas
  use no spinners. A no-content state may use a spinner only when no visual
  placeholder exists.
- Original-image failure leaves the thumbnail visible with a retry action.
- Video failure leaves the poster visible with a retry action and a concise
  error state.
- Signed-ticket, fetch, and decode failures are distinguishable in diagnostics
  without exposing tokens or signed URLs.
- Refresh invalidates expired media tickets without discarding unrelated view
  and scroll state.

## Verification

Select checks for the changed behavior from the following list.

- justified-row calculations preserve order and complete aspect ratios;
- the five density steps reflow predictably and the chosen step persists
- an already rendered thumbnail remains visible until the decoded original
  replaces it;
- stale original and preload responses cannot replace the active asset;
- adjacent preloading is bounded to one item on each side and deduplicated;
- switching assets resets fitted image state and cancels obsolete zoom work;
- video-control interaction is not treated as a swipe;
- view changes retain the old grid until the new first page commits.

The Galaxy Tab S11 device gate should cover portrait first and then landscape:

1. The month picker opens the chosen month. A day with saved images opens the matching image list.
2. Every gallery tile shows the complete media aspect ratio without cropping or
   layout shifts.
3. Changing 타일 크기 reflows the gallery and survives reload.
4. Tapping a loaded tile produces no blank or black intermediate viewer frame.
5. A preloaded previous or next image appears without a content spinner.
6. Large portrait and landscape images initially fit without page scrolling or
   dragging; panning begins only after pinch zoom.
7. Videos initially fit the viewport, keep their poster until ready, and retain
   usable player controls.

Record cold and warm timings for tap-to-first-visual, tap-to-original-replace,
adjacent navigation, and video first-frame presentation. Measurements decide
whether a future viewer-sized derivative is warranted; its need is not assumed
by this design.

## 2026-09-07 Home and transfer update (0.2.0)

This September checkpoint describes a superseded Home. The [current Home](#home) uses the calendar and day sheet.

The September design replaced the introductory/Continue blocks with a compact Recent entry and varied real-library exploration. Home presents recent 12, up to six visited classifications, four daily classification covers chosen across top-level branches before filling remaining slots, and date/creator Revisit image groups. Classifications use saved IDs/counts/breadcrumbs, with no fixed personal folders. Recent is usable before up to four cover metadata requests finish (concurrency two). Classification collages may crop their previews; Library/gallery and viewer preserve complete media aspect ratios.

Leaving the viewer cancels native original requests. Gallery thumbnails pause beneath the viewer and adjacent original preload is reduced to one known-size image no larger than 8 MiB. Viewed image originals up to 32 MiB share the native 1 GiB media cache; videos use direct signed streaming URLs. A delayed video offers retry with a renewed URL and preserved playback position. The device timing gates above remain required; build/browser checks do not establish a measured speedup.
