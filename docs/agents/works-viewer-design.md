# Lakomics Works viewer / presentation direction

> Status: current media-specific presentation reference.
> Use the [Graphite sidebar reference](graphite-workspace.md#left-sidebar-reference) for shared controls and the [PC design reference](pc-design-reference.md) and [foundation](../../DESIGN.md#12-foundation-pc-and-tablet) for behavior.
> This document defines how game, manga, video, AV, and Showcase differ **inside** that shared system. It is not a backlog.

## 1. Shared rule

Collections represent works the user cares about; they should not all look like the same generic poster card.

Visual priority:

1. artwork / cover / poster / hero
2. work identity and current context
3. personal state such as rating, memo, Showcase, linked local state
4. useful external metadata
5. provider/debug/maintenance controls

External APIs shape useful structure; they do not justify dumping every field into a property table.

Personal state outranks external score/provider state. Provider refresh must preserve explicit user edits and presentation choices.

Presentation intensity is **library grid < Detail < Showcase**. Ordinary browsing stays dense; detail can add restrained collectibility; Showcase can breathe more without becoming a second renderer.

Work-stage interaction (2026-10-02): PC wheel and tablet pinch zoom 0.6×–2.5×; retain drag-to-turn and reset with 정면으로. On the tablet, one-finger vertical dragging scrolls the page without fling. Empty stage clicks close an open case. Manga and AV use quiet cover/jacket backdrops as described below; ordinary game/film hero artwork keeps its original role.

### Viewer background

The 2026-12-15 working tree uses [WorkExhibit](../../_tools/app/src/collections/work/WorkExhibit.tsx) for the **전시 배경** choice on [PC](../../_tools/app/src/collections/work/CollectionWorkScreen.tsx) and [tablet](../../_tools/app/mobile-client/CollectionWork.tsx).

- Start a new viewer in **아트워크** when artwork is available. Keep **스튜디오** as the manual neutral background. Privacy mode and missing artwork select 스튜디오 and disable 아트워크 while the restriction applies.
- Use the selected hero or movie backdrop when available. For games and films without one, the viewer can use the case front. Manga follows the displayed volume cover and AV uses the jacket front. Keep the foreground object crisp.
- The background choice, image strip and 집중 감상 are independent. Preserve the chosen background when leaving focus mode. Switching backgrounds leaves the Work's artwork assignments intact.

## 2. Manga — volume shelf

Manga is volume-centric. The pleasure is seeing covers together, understanding sequence/release state, and opening a cover for appreciation.

- Use cover-first rows/shelves with a subtle shared support/contact cue.
- Front cover remains roughly 90–95% of the perceived object.
- Paperback FINAL remains a paper-cover/page-block reference. Current manga/game/AV presentation supports spine shelves and flat covers, shared shelf pull-out, turn/zoom and optional sounds on PC/tablet; earlier spine-only rejection is superseded. Keep medium-specific detail grammar and avoid room furniture (shelf physical detail — board thickness, light, shadows — is allowed since 2026-10-23).
- Library/volume rows show cached static renders of that model. Only the current appreciation book is live 3D; no per-tile WebGL contexts.
- Preserve source aspect ratio rather than cropping every volume into one cabinet shape.

### Manga detail

The volume shelf is the primary content, not a generic metadata hero.

- volume number/order is stable and first-class;
- routine release state belongs below/around the cover rather than over artwork when possible;
- hide edition UI when only one edition exists;
- use meaningful edition names when available;
- clicking a volume primarily opens cover appreciation with previous/next volume navigation;
- the large cover and the same-edition thumbnail strip occupy separate layout rows; preserve the cover aspect and leave the strip unobscured;
- retain the gentle cursor tilt, respect reduced motion, and offer an original-image fallback/view;
- the accepted work-stage backdrop (2026-10-02) is a faint blurred version of the shown volume cover; keep the book crisp and dominant;
- the selected volume lifts slightly; compact work information stays secondary to the shelf; large lists use row virtualization without losing order, keyboard focus or scroll restoration;
- ISBN, publisher, provider identity and other deep edition data stay secondary.

MangaDex may supply work identity/general metadata and cover candidates. Korean release providers such as Kakao book search supply local commercial-edition/release information. The shelf design must survive provider replacement.

## 3. Game — closed package exhibit

Games are work-centric. The core composition is **hero/main artwork + closed collectible package + concise identity + artwork/screenshots**.

### Browser

- Use the seam-side closed neutral case defined in `pc-design-reference.md`.
- The front cover remains immediately recognizable at normal grid size.
- No platform branding, fake spine title, fake illustrated back, giant tilt, or continuous pointer tracking. Exception (user, 2026-10-23): manga 책장 volume spines may be synthesised printed spines when no real scan exists (DESIGN.md §8); backs are never synthesised.
- Loading/fallback preserves the same case object silhouette instead of flashing a flat poster.

### Detail

- Hero/backdrop establishes atmosphere and remains visually important.
- Foreground package overlaps the hero and stays crisp above the broad lower fade.
- Compose title, release/genres/platforms and primary developer/publisher into concise identity lines.
- Personal rating should be easier to find than external score/provider diagnostics.
- Artwork/screenshots adapt to 1, 2, 3, or many items without leaving a dead lower half.
- Management/provider actions move toward quiet contextual/overflow surfaces.

Useful future IGDB enrichment is structural rather than exhaustive: release chronology, franchise/related works, additional artwork, or other relations that improve the screen. Do not add fields merely because the API exposes them.

## 4. Video — poster archive

Normal video browsing is a flat poster archive. Do not inherit game-case or manga-book treatment for visual consistency.

Current implementation is movie/film-oriented; future product direction includes both Film and Series without forcing an immediate persistence rename.

- Film: one work with poster/backdrop, runtime, release history, cast/staff and related works.
- Series: seasons and episodes, season posters, compact episode list and aggregate staff/cast.
- Animation/live-action is an attribute or presentation nuance, not the main structural split.
- Anime films use Film structure; TV anime uses Series structure.

### Shared video identity

- selected original backdrop/hero behind;
- poster in front;
- localized/original title as needed;
- year/range, format/status, genres and personal rating;
- broad lower fade on the backdrop layer only.

In an ordinary details layout, collapse the hero area when no hero exists. The [Collection viewer](#viewer-background) has a separate background treatment. Keep its cover fallback confined to the stage.

### Film

Prefer the sequence: identity → overview → key cast/staff → artwork → release history → related works → personal state/linked Lakomics data.

### Series

Prefer the sequence: identity → season poster grid → selected season + compact episode list → key cast/staff → artwork → related works → personal state.

Episode stills may exist as a richer optional view; they should not force every series detail into a giant streaming-service grid.

TMDB expansion should add only data needed by an approved presentation: TV search/detail, season/episode identity, season imagery, useful credits/relations, and release history. Provider state remains secondary to the user's library state.

## 5. Showcase

Showcase is a manually curated exhibition, not an automatic favorites filter or ranking page.

- membership and order remain user-controlled;
- game, manga, film and AV are separate exhibition scopes; type-aware presentation remains intact;
- selected works, not synthetic ranking or recommendations, fill a cover-only wall: up to 9 uses 3×3, 10–16 uses 4×4, more than 16 continues on pages;
- pack the wall by the available book/poster height rather than distributing narrow objects across the whole window; titles are always visible, never hover-only;
- use the same primitives as normal Library/Detail with slightly more space and appreciation;
- stronger book/package lift or larger artwork is allowed, but no simulated room, cabinet renderer, or continuous animation;
- clicking a Showcase item opens the normal Collection detail model.

## 6. Related works and provider structure

Relationship data is most valuable when it reconnects to the user's own library.

Prefer compact rails/groups for:

- prequel / sequel;
- same franchise / series;
- adaptation / source relation;
- same creator/studio/developer where genuinely useful.

Show local Lakomics Collections first when a provider relation can be resolved locally; external-only relations are clearly secondary. Do not build a graph visualization just because the data forms a graph.

## 7. Information density

Use three layers:

- **Always visible**: 5–8 identity facts at most.
- **Structural**: shelves, seasons, artwork strips, release timelines, related-work rails.
- **Deep/on demand**: full credits, ISBNs, provider IDs/snapshots, every release/platform row.

The second layer is the preferred destination for richer provider data.

## 8. Shared presentation primitives

Reusable concepts may include:

- type-aware `WorkTile`;
- lightweight physical cover/package primitive;
- responsive artwork strip;
- compact metadata line;
- related works rail;
- `collectionType -> presentation preset` mapping.

Names and exact component boundaries are implementation choices, not a requirement to create abstraction before a second real use case exists.

Ordinary grids remain static image surfaces. The approved Paperback FINAL allows one shared, on-demand WebGL2 renderer to bake nearby book thumbnails and display one live appreciation book. It does not authorize a WebGL canvas per tile, continuous animation, or unbounded full-resolution decoding.

Renderer scope amendment — 2026-10-22: the following budgets describe the retained paperback physical renderer in `_tools/app/src/collections/physical/`, not every current shelf or shared game/AV case. Shelf placement is separately defined in `spineShelfLayout.ts`; no new performance measurements are claimed. The retained renderer uses a common 7,888-triangle model, serialized/cancellable snapshot queue, reference-counted bounded raster cache, and one live-book owner. The shared raster cache holds at most 256 entries / 64 MiB of encoded snapshots / 128 MiB estimated decoded pixels with 128 pending, on-screen covers first (`RenderCache.ts`); GPU cover textures have an estimated 12 MiB / 4-entry budget. These are managed-resource estimates, not total browser RAM/VRAM measurements. Live drawing follows the selected performance-profile frame budget (30fps in restricted mode), with DPR capped at 1.5 and 1.4 million pixels; drawing stops at idle and when hidden. Current-view callbacks and image URLs are released on scope/source changes. Source keys include library scope, artwork URL, revision, render preset and pixel bucket; no DB or provider state moves into the renderer. Finished renders persist in the WebView's IndexedDB (`snapshotStore.ts`, same source key, LRU at 64 MiB, versioned), so they survive restart. Native cover responses allow anonymous canvas use only for exact app origins and cover-image routes (`src-tauri/src/collectible_cors.rs`); CSP permits local blob images, not remote script execution, and failure falls back to the original cover.

Game optimization reuses the existing `drawGameCase.ts` projection unchanged, snapshots through a shared 2D surface, and releases offscreen tile subscriptions. It is not a game-case redesign. Movie detail remains unchanged.

## 9. Non-goals

Do not turn Works into:

- a game launcher with install/play/achievement chrome;
- a streaming-service clone;
- a realistic bookshelf/room scene;
- a provider database viewer;
- one universal detail template forced across incompatible media;
- a reason to merge Asset, Collection, WorkArtwork, Volume, Edition, or ExternalBinding ownership.

## 10. Backlog boundary

Use the [backlog](../roadmap/lakomics-backlog.md) for the current status of AV-AUTHORITY-001 and COLLECTION-READ-001. The [completed ledger](../roadmap/lakomics-completed.md) records retired WORKS/LONG presentation IDs.

The retired `docs/archive/roadmap/works-collection-visual-redesign-plan.md` is historical planning context and must not compete with the living backlog or this reference.
