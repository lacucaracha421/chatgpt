# Changelog

## 4.0.1

- Updated Arca's image picker with desktop hover and touch hold previews, quick insertion, an ordered selection strip, recent locations and keyboard-aware tablet search.
- Kept the post editor focused when tapping sticker pack tabs on touch devices so the keyboard does not collapse and dismiss the popup.
- Reused successful drop insertion on editors that ignore paste and overlapped original retrieval with the existing upload cooldown.

## 4.0.0 — 2026-12-21

- **Image translation**: Reordered `box` ahead of text fields in structured schemas, upgraded prompts for full multi-column vertical Japanese bubbles, gikun/ateji ruby meaning and bounds, and small short bubbles. Added pixel-based `refineBoxes` (enclosed speech-bubble flood-fill, edge ink-bleed snap, and overlapping duplicate-fragment suppression), long unspaced scream wrapping with a 42 px shout cap and tighter vertical bubble widths, softer paper-cover corners, `thinkingLevel: "medium"` for Gemini image requests, a text-only residual CJK cleanup pass, persistent IndexedDB LRU caching (200 images), `name=large` X media upgrades, 400 KB PNG pass-through cap, `max_tokens: 8192`, and throttled 4×4 occluder checks.
- **YouTube subtitles**: Added parallel speculative first-chunk translation, cross-provider `glossaryModel` support, adaptive 120-word first chunk on long transcripts, `meta.title` dictionary matching, dangling-ending merges with speaker guards, Japanese clause breaks, extreme cue splitting, 40 s attempt / 120 s budget timeouts, shared per-provider 429 cooldowns with jitter, and background Kotoba health prefetching.
- **X translation**: Added synchronous in-memory cache fast paths, dedicated interactive lane for image/context calls, consolidated `{ dictionary, posts }` batch payloads with escaping, cross batch/single in-flight deduplication, read-only hashtag/mention link hints, SNS tone instructions, fallback retry/split hardening, fence stripping, and Korean middle-dot normalization.

## Source update on 2026-12-17

- Added **이 페이지 번역** to the browser menu in `33620d48`. Google Translate starts the first translation. Users can switch to AI or show the original text.
- The manifest still reads 3.5.72. Check the loaded copy for the [page action](README.md#image-translation-and-browser-menus) before relying on the version alone.

## 3.5.72 — 2026-12-14

- Keep the browser menu and offer image translation directly on images.
- Keep the collector gesture and site exclusions. Remove clipboard read and page capture permissions.
- Show one settings section at a time and link missing image keys to the selected provider.

## 3.5.71 — 2026-10-31

- Keep folder search open and visible above the mobile keyboard in the Arca picker.

## 3.5.70 — 2026-10-29

- Keep ownership badges on JAVLibrary and AVDBS up to date by checking changed
  text and added rows instead of repeatedly walking the whole page.
- Group X gallery updates into animation frames and check only changed post text
  for automatic translation after the initial page scan.
- Stop watching individual page text edits while image translations are open.
  Keep layout tracking for scrolling, resizing, hidden media and position changes.

## 3.5.68 — 2026-10-26

- Keep X translation prefetch steady while scrolling: small scroll corrections no longer
  flip the prefetch direction, and unchanged posts are not re-read on every scroll.
- Store usage history by day and job so a routine usage update sends a few hundred bytes
  to open tabs instead of the whole history. Existing history moves over once.

## 3.5.67 — 2026-10-26

- Scrolling no longer makes the text-selection translate chip check the page. It still
  appears after a touch selection and hides on scroll as before.

## 3.5.66 — 2026-10-26

- Make X scrolling lighter: the extension no longer forces extra page layouts while
  watching timeline posts for saved badges and translations.
- Keep the translation cache in the extension's own database instead of shared extension
  storage, so saving a translation no longer sends the cache to every open tab. Existing
  translations move over once; clearing the cache works as before.
- Group translation usage records into fewer writes.

## 3.5.65 — 2026-10-22

- Keep the saved checkmark on X photos saved from a quoted post after the page reloads.
- Translate X posts longer than 12,000 characters in parts. A post too long even for that
  now says 너무 길어서 번역할 수 없음 instead of a generic failure.

## 3.5.64 — 2026-10-22

- Show only matching folders and characters in Arca Live picker search, with path hints
  and counts. The first result is highlighted; use Up/Down and Enter to choose it.

## 3.5.63 — 2026-10-21

- Browse and insert pictures from a draggable bottom sheet on portrait tablets,
  with a compact selection bar, keyboard-aware positioning and touch previews.
  Rotating the tablet keeps your selection and current pictures.
- Leave one empty typing line after the last inserted picture, including when
  only part of an insert job succeeds.

## 3.5.62 — 2026-10-21

- Resize the Arca Live picker and fold it into a compact selection rail while writing.
  The dock fits the write form, remembers your width and folded state, and keeps
  selected pictures ready to insert from the rail.
- Fill the available grid space in Random and Newest. Newest refresh now starts
  from the latest pictures; scrolling continues to load older pictures.

## 3.5.61 — 2026-10-21

- Server-backed picker batches now include thumbnails, so the tablet and PC-off picker load faster.

## 3.5.60 — 2026-10-21

- Load picker images faster with bundled PC thumbnails and a prepared next batch.
- Choose Random or Newest in the Arca Live picker. Newest keeps earlier images
  on screen while More or scrolling loads the next page, up to 240 images.

## 3.5.59 — 2026-10-21

- Frame X posts and selected text as source data so questions and conversational
  posts are translated instead of answered. Preserve link placeholders and return
  only the translation.
- Reject obvious chatbot replies, added Markdown and excessive expansion. Retry
  invalid translations once through the existing model selection, then show the
  existing failure state; rejected replies never enter the translation cache.

## 3.5.58 — 2026-10-21

- Image translation defaults to paper-colour covers: erase the original text box
  with its sampled background and centre Korean over it, using light text on dark
  paper. Choose the previous card style under translation cover in options.
  Older results without a sampled colour use white.
- Bound paper covers around neighbouring text, pair their paint order, and use cards for cramped text or busy backgrounds.

## 3.5.57 — 2026-10-21

- Add Neuralwatt as a third translation provider with DeepSeek V4 Flash and V4.1 Flash,
  a separate API key and token-based cost tracking. Both models support X, right-click
  and page translation; V4.1 Flash also supports image text. Reasoning is disabled.
  YouTube subtitles remain Anthropic-only.
- DeepSeek V4.1 Flash image text boxes are asked for and read on the 0–1000 scale it
  actually answers in, so overlays land on their balloons instead of shrinking toward
  the top-left.

## 3.5.56 — 2026-10-21

- X photo viewer (full-size photo): a long press on touch now opens the collector and
  image-text translation instead of Android's native image menu, even when X's
  transparent swipe layer sits over the photo; the displayed carousel slide is used.
- Image-translation notes and their toolbar no longer paint over X's interface: parts
  of the picture covered by the sticky header, bottom navigation, menus or dialogs clip
  the notes too. Position updates are coalesced to one per frame.
- Less work while scrolling X: post translation stops scanning while it is off, has no
  key, is blocked or the tab is hidden, and measures each post once per pass; translated
  cards read the original's height before inserting. Hidden gallery counters update at
  most once per frame.

## 3.5.53 — 2026-10-18

- The save half-circle opens without waiting for the settings check: it answers from
  stored data at once and refreshes menu settings in the background (changes show on
  the next open). A press on a collectable item also wakes the background worker early.
- The startup/update refresh now runs a few seconds after startup so it no longer
  competes with the first half-circle.
- X: returning to the tab no longer rescans every photo at once. The saved index is
  refetched at most every ten minutes and markers are re-applied in idle slices, which
  stops the freeze on a tablet resume. Saving still marks the photo immediately.
- Slim package: `python scripts/build-extension-slim.py` writes only the runtime files
  (no tests, docs or unused fonts), about half the size, for a faster reload.

## 3.5.50 — 2026-10-16

- Saving an image again after it was deleted in Lakomics (even after emptying the trash)
  now brings it back in the chosen folder; each save carries a fresh request id so old
  captures and replays never revive deleted assets.

## 3.5.49 — 2026-10-16

- Gemini 3.5 Flash Lite is no longer offered for image text translation (its image
  answers kept failing); a stored choice falls back to the default (Claude Sonnet 5.5).

## 3.5.48 — 2026-10-16

- Fix: since 3.5.43, text positions converted from pixel answers were fractional and were
  dropped when saving a translation to Lakomics; boxes are now rounded so saved
  translations keep their positions.

## 3.5.47 — 2026-10-16

- On stacked manga pages (pixiv multi-page works) the translation button group stays
  inside its own image when another image or overlay is within 80px, so it no longer
  lands on the neighbouring page; layout re-checks when lazy pages load.

## 3.5.46 — 2026-10-16

- Image translation keeps exactly one overlay and button group per image even when two
  translations start for it, follows an image the page re-renders (pixiv), and skips
  hidden duplicate images.

## 3.5.45 — 2026-10-16

- Translation notes and their button group scroll with the page natively (no jitter);
  they are repositioned only when the layout changes.
- Translating the same image again no longer leaves a second button group behind.
- The save window, its errors and status toasts always appear above translation notes.

## 3.5.44 — 2026-10-16

- Overlapping translation notes are separated (narrower shape first, then a small move,
  4px apart); notes that still overlap stack smallest on top and come forward on hover
  or touch.
- 원문 is a toggle: in original mode only a small 번역 chip stays and the other buttons
  fold away. The button group sits below (or above) the image when there is room.
- Image translation defaults to Claude Sonnet 5.5. Gemini 3.5 Flash Lite image requests
  get room for its mandatory reasoning; an unusable answer says the image was unreadable.

## 3.5.43 — 2026-10-16

- Translation notes follow the visible part of cropped or letterboxed images (X timeline
  crops), and text cut off by the crop gets no note.
- Text boxes are requested in each model's own convention: Claude gets the exact image
  size and answers in pixels; Gemini answers [ymin, xmin, ymax, xmax] on 0–1000.

## 3.5.42 — 2026-10-16

- Image text translation now lays solid translation notes over each text block on the
  picture instead of numbered markers and a list window; notes wrap by word, never go
  below 14px, mark sound effects with a small tag, and a corner bar offers 원문 (hold),
  모두 복사, 저장 and close. Tapping a note shows its original and a copy button.
- Arc save menu: dragging the centre toward the screen edge translates the image
  (violet fill); dragging down saves temporarily at the top level and goes back inside
  a folder; the path chips above the menu are gone; the accent is ivory.
- Touch: the menu opens at the pressed height on the nearer edge. PC: the mouse Back
  button goes up a folder (closes at the top) while the menu is open.
- The two-finger hold translation gesture was removed.

## 3.5.41 — 2026-10-16

- Tablet: after a touch or pen text selection settles, a small "번역" chip appears near
  the selection (above it, clear of the native toolbar, kept on screen) and translates
  the selection in the existing popover; mouse selections never show it.
- The custom right-click menu now opens on more sites: a capture-phase listener runs
  before page handlers but yields to pages that own their menu (editors, maps, games,
  a protected list), with a per-site switch in settings. Chrome's PDF viewer and other
  restricted pages cannot host it; use Chrome's menu or Shift+right-click there.
  Coverage notes: options/context-menu-coverage.md.

## 3.5.40 — 2026-10-13

- Tablet: moving between pictures in the preview keeps the same surface (no flash), and a
  rightward swipe closes the preview or the whole panel; the preview's close button and arrows
  are visible again.

- Server picker batches include signed thumbnail tickets, reused only inside the
  service worker until 30 seconds before expiry. Expired or failed inline tickets
  fall back to the thumbnail ticket route without exposing URLs to the panel.
- First-batch checks verify thumbnails only and reuse permitted HEAD metadata;
  originals are checked when requested for insertion. The panel loads nine
  thumbnails at a time while retaining the decoded-grid swap and 1.5-second cap.

## 3.5.39 — 2026-10-13

- The Arca picker uses the paired Lakomics server directly on Android/Helium or
  without a PC picker key. Desktop tries the PC first and falls back only on an
  unreachable PC; PC authorization and privacy refusals remain final.
- Server media tickets are downloaded only by the service worker. Pairing tokens
  and signed URLs never reach the panel/page, and downloads enforce size limits
  against both Content-Length and streamed bytes.
- Server folder order and pins follow the PC-published display settings; character
  and group membership/order follow the published character projection. Requires
  the new server picker API and PC display publication build.

## 3.5.38 — 2026-10-13

- The Arca Live picker follows the PC sidebar folder arrangement and the series/group
  screens' stored group and character order, including search matches. Groups, loose
  characters and sub-folders retain the series screen's section order.
- PC-pinned folders appear in a top 고정 section in pin order and remain in the full tree.
  Requires the PC picker API with explicit `order`, `pinned` and `pinOrder` fields.
  Older PC responses retain their supplied order and show no pin section.

## 3.5.37 — 2026-10-13

- Arca Live image picker: besides library folders the panel can pick from a character or a
  character group (COLLECTOR-PICKER-001). In the folder popover each series folder lists its
  groups (expandable to their characters), then its characters without a group, then its
  sub-folders, each with its image count and a small folder / group / character icon.
  Searching matches characters and groups by name too and shows their series path beside them.
  The header button names the chosen scope with its path. 하위 폴더 포함 only applies to folders,
  so it is hidden for a character or group (the count keeps its place). The last scope,
  folder or character/group, is remembered like the last folder.
- A character's pictures are the ones the PC's character folders show: every current acceptance
  (manual and automatic) plus its reference pictures; a group is the union of its enabled
  characters and its own 기타. Needs a PC Lakomics build whose `/v1/picker/folders` answers with
  `characters` and whose `/v1/picker/batch` accepts `scope`; an older PC still lists folders only.
- A character or group that disappeared or was switched off on the PC sends you back to the
  popover with a message, like a missing folder.

## 3.5.36 — 2026-10-13

- Add the Arca Live image picker (COLLECTOR-PICKER-001, desktop Chrome, new-post page
  `arca.live/b/*/write*` only). A Lakomics button after Arca's "이미지 업로드" toolbar
  button and the `Alt+Shift+L` command (rebindable at chrome://extensions/shortcuts) open a
  docked panel in a closed shadow root. Choose a PC library folder (optionally with its
  sub-folders), browse 18 random thumbnails, press 다른 그림 for more without repeats, select
  in order, then 본문에 넣기. The panel stays open; a failed picture stays selected (red number)
  while the rest continue, and 다시 시도 retries it. The toolbar icon is drawn in the focus blue
  (#2f6fdb light / #7db1ff dark) so it stands out from Arca's grey icons.
- Insertion hands each original to Arca's own editor as a synthetic paste (one drop fallback)
  at the remembered caret, so Arca uploads it; success is a new image hosted on Arca's image
  host, with a 60 s limit per picture. The event is dispatched by a small page-world helper
  (`src/picker/page-bridge.js`, MAIN world, this page only); if it does not answer, the content
  script dispatches the event itself. `#content` is never written and the post is never submitted.
- The service worker is the only holder of the PC connection key and the only caller of the PC
  service (`http://127.0.0.1:32145`, bearer key + `X-Lakomics-Extension-Id`). Thumbnails and
  originals reach the panel as base64 messages and are shown from blob URLs inside the shadow root;
  originals are fetched one at a time, only at insert. Add the key in settings › 연결 › PC 연결 키
  (copy it with PC Lakomics › 설정 › 브라우저 확장 › 키 복사).
- Requires a PC Lakomics build that contains the picker API (`/v1/picker/*`).
Manual acceptance on a real Arca Live draft is still needed (see the task report): the
isolated/page-world paste, large or several pictures, theme colours and the layout with Arca's
own right column were not exercised in a browser.

## 3.5.35 — 2026-10-13

- Enable the custom menu on HTTP pages and in HTTP(S), inherited about:blank,
  and srcdoc frames. Site exclusions use the top page host. Page downloads remain
  whole-tab actions and are unavailable from frames.
- Add video/audio URL copy, video poster download, and current-frame PNG download.
  Explain CORS, DRM, and unavailable video frames in Korean. Current-frame saving
  to Lakomics requires an image-byte upload API; the existing remote-URL capture
  API cannot accept a canvas image, so that item explains the limitation.
- Let Shift+right-click reach the browser while collection or translation owns
  a gesture.
- Open the custom menu after a 500 ms touch hold on links or existing selections.
  Preserve image picker holds, native selection gestures, and two-finger
  translation. Cancel pending holds on movement, scrolling, or multiple touches.
- Hide direct page clipboard actions when the Clipboard API is unavailable.
  Translated-copy actions continue using the extension's offscreen clipboard.

Manual acceptance is still needed in Chromium/Helium for cross-origin and
inherited frames, touch selection handles, duplicate native menus/clicks, player
controls, viewport placement, and animation. No browser automation was used.
