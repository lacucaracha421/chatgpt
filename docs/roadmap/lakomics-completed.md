# Lakomics Completed & Historical Work

This is the archive for completed, superseded, and historical Lakomics work. It is **not** a second backlog. New executable work belongs only in [lakomics-backlog.md](lakomics-backlog.md).

<a id="usb-retirement"></a>
## USB Private Vault retirement (2026-12-08)

Commit `62f5b02d` removed the desktop implementation and tablet UI. This supersedes older follow-ups in this ledger.

- **VAULT-ENC-001** — The residual scan-error, cache header and tile-probe audit applied to the removed browser. Retired without claiming those checks passed.
- **USER-REQ-20261007** — The combined Assets, Collections and Notes Trash was delivered in `1d2ff4bd` and `90d7b557`. The remaining question about encrypted Trash placement no longer applies. Preserve PC restore, empty and retention controls, tablet restore and server authority.

<a id="source-checkpoint--2026-10-22"></a>
## Source checkpoint — 2026-10-22

Documentation reconciliation at `2e8db984`; the 2026-10-18 checkpoint below is unchanged as dated evidence. No new runtime, browser, device, deployment or production-sync check was performed. These deliveries do not close items with pending feedback/checks in the backlog.

- **Series-member runs:** `d6c5f752`, `0d955f1b`, `10d383a1`, `57e1eb1a` deliver/refine eligible unassigned/single-known-member images, pending-review exclusion and on-demand S36 preparation. Small series (2–5) use Sonnet with ≥0.9 automatic acceptance; 6+ use Haiku-only recommendations. The 2,244-image run/$12.39/207 automatic acceptances/696 images with recommendations are the dated `57e1eb1a` record, not a new run. Tablet review/feed retirement remains in CHAR-CLAUDE-001.
- **Favourite characters:** `b29a9f17`, `ee3217c9`, `c8a8dc63`, `d6d40389` deliver PC/tablet curation, profiles/related Works, manual entries, hero/paste covers and cover-only exclusion. Source Android version is 0.9.140 (277); the backlog separately records installation and pending feedback. FAV-CHAR stays active.
- **Arca picker:** `d5eacc9e`, `2e8db984` deliver random/newest, incremental newest browsing, flat search/arrow keys, desktop docking and portrait tablet sheets; `ab7c8fd2` improves server-relay media caching. Source Companion version is 3.5.64; no new reload or browser acceptance is claimed.

### DONE records transferred from the backlog

<a id="collection-name-001"></a>
## COLLECTION-NAME-001 — Explain names reserved by trashed Collections (2026-10-18)

Status: `DONE` 2026-10-18 (`d6c5f752`) — Collection create/rename explains when a trashed Collection holds the name and offers guidance to restore it or choose another name, instead of a silent conflict. This extends the AV inbox apply guidance from `a49bc846` to general create/rename on PC and tablet.

<a id="manga-spine-size-001"></a>
## MANGA-SPINE-SIZE-001 — Manga bookshelf spine size (2026-10-18)

Status: `DONE` 2026-10-18 (`d6c5f752`) — Manga 책장 now exposes 책등 크기 through the shared View controls on PC and tablet, like game/AV. Larger spine thumbnails for 150% scaling are dropped (user 2026-10-18: 150% is not used).

<a id="img-cover-001"></a>
## IMG-COVER-001 — Paper-colour translation covers overlap (2026-10-21)

Status: `DONE` 2026-10-21 (`329974ed`, 3.5.58: covers grow only up to the midpoint toward neighbouring text, text clips to its own cover, paper text may shrink to 11px, cramped lines and busy backgrounds become card notes, crisper edge; user checked on the tablet). Original report: The selectable 지면색/카드 cover (mockup `docs/prototypes/overlay-cover-20261021/`, option C) works, but on a JoJo fan comic page the 지면색 covers collide:

- Neighbouring balloons: covers stay on their own boxes and every text sits above every cover, so the Korean of one balloon (맡겨달라고) runs into the next (부서진 베이글 장비가 잔뜩 있어서~… 부탁해~).
- A small, dense in-picture caption (a paper note) got a long Korean sentence that spills far outside its cover and over another balloon's text (죠스케 군~), unreadable.
- The soft 3 px edge reads as a white smear over line art where the cover bleeds past the balloon.

The overlay-cover prototype path above is an untracked reference of unknown retention status; it was not moved, recreated or inspected in this pass. No new live browser observation.



<a id="closure-checkpoint--2026-10-18--home-cards-tablet-structure-and-performance"></a>
## Closure checkpoint — 2026-10-18 — Home, cards, tablet structure and performance

Reconciled against `main` at `9bb8e8ad` using `git log --since=2026-10-13 --format='%h %ad %s%n%b' --date=short`, commit diffs, current source and the controller's 2026-10-17/18 record. Documentation only: no new runtime, device, network or production check. Deployment/data-operation statements below are dated reports, not actions taken here. Under the user's 2026-10-12 rule, unmentioned later device/native checks count as passed; this does not create frame-time measurements or confirm the laptop update.

### Home calendar and daily tools

- <a id="home-cal-001"></a>**HOME-CAL-001 (`5232ec47`, `2b450958`, redesigned `9bb8e8ad`):** PC/tablet month calendar, selected-day saves/releases, day memo, ledger entry/edit and month total, folded subscriptions/wishlist and privacy-hidden amounts are delivered. Day memos use hidden per-month encrypted notes; the ledger reuses encrypted Notes data. 링크 보관 stays reachable from 더보기 and 찾기. The 2026-10-17 Monday-first design is superseded by the approved [classic calendar mockup](../prototypes/home-calendar-classic-20261018/README.md): Sunday–Saturday, red Sundays/Korean holidays, blue Saturdays, one-colour release chips with bright NEW, faint saved-image tint and two-line charge chips on PC. Built-in lunar/election dates cover **2026–2027 only** and must be extended yearly (`src/home/koreanHolidays.ts`); no inferred lunar holidays outside the table.
- <a id="home-redesign-001"></a>**HOME-REDESIGN-001 (`d245f709`, `7d04225d`, `1b51133a`, `98c16bc8`, `9bb8e8ad`):** layout A and encrypted quick memo/link keeping shipped on PC and tablet. Link previews show page titles and can import images into 기타; later calendar work moved links off Home. The latest compact column places today's card beside the transfer icon tile (spin while sending, one-time failure shake), with shorter quick memo. 지금 하는 중, 오늘의 그림, 1년 전 오늘 and cross-tab shortcuts remain removed. Earlier placeholders, two-week layout and undecided card slot are superseded. Later image-translation/subtitle/radar tool ideas were not delivered or newly approved; retained below as historical ideas, not the next Home implementation batch.

### Tablet structure, navigation and accepted checks

- <a id="tablet-struct-001"></a>**TABLET-STRUCT-001 slices 1–3 (`4f2fee46`, `ed156f67`, `93c5b51f`, tablet 0.9.111–0.9.119):** shared long-press action sheets, recent classification/album destinations, whole-list selection, drag range selection, server folder pins, icon/colour editing, folder drawer and history Back are delivered. Drawer: 빠른 보기 → 고정 → 최근 → one-open-path folder tree; 앨범 is a quick entry. Tablet recent-chip rows were replaced by the drawer; per-device history remains. E (swipe-down close), album tree, and character/group rows in classification sheets were dropped; character assignment stays PC-only. [Approved spec](../prototypes/tablet-structure-20261017/README.md). No planned slice remains.
- <a id="folder-nav-001"></a>**FOLDER-NAV-001 (`7e5d3678`, follow-ups `ccfe7089`, `9bb8e8ad`):** PC one-open-path sidebar, Ctrl+click/keyboard sibling exceptions, follow-current-location and recent folder chips/menu are delivered. Latest chips follow the title, fade instead of sliding and show no hidden-count badge. Tablet navigation is the delivered drawer above, superseding the chip-only design. [Design reference](../prototypes/folder-nav-20261017/README.md); its older live-motion/pin-tooltip notes are not newly verified by this checkpoint.
- <a id="char-container-001"></a>**CHAR-CONTAINER-001 (`6b6e3363`, `fbd2a6cc`):** desktop-local top-level 분류함, child-series registration and scope preview shipped; conversion is atomic, previews lost references and moves characters without a re-check. Manual characters do not re-check and have no scope preview. [Approved mockup](../prototypes/container-folders-20261015/index.html); 정리 대기 was dropped. No later device/native complaint was recorded, so the former flow-check wait is closed; this does not claim today's production folders were inspected or converted.
- **USER-FEEDBACK-20261009 / USER-REQ-20261007 delivered checks:** live Kakao, tablet Collections header, 더보기 and combined asset/Collection/Notes trash checks count as passed under the user rule. Manga/game series organisation was reported done 2026-10-12. Encrypted-vault trash placement remains unresolved in the active backlog.

### Cards and performance slices

- <a id="card-gacha-001"></a>**CARD-GACHA-001 delivery (`926bcc2b`, `728c42e4`, `26d30ffc`, `6b930e9c`, `bb836898`, `7d04225d`, `1b51133a`, `35e1634a`):** six-tier character cards, navy/Cinzel back, daily cover pack, tear/open/reveal/keep flow, shared album/viewer and PC background ToonOut cutouts shipped across PC/server/tablet. Retained rules: N/R/SR/SSR/UR/LR odds 55/25/13/5/1.8/0.2%, five cards with SR+ guarantee, 05:00 KST reset, up to three unopened packs including the 50-save bonus, duplicates retain first art and increase count/level (max 5), separate tiers remain separate cards, privacy masks adult art. Packs are pre-drawn; opening does not add cards to the album until selected slots are kept. SSR+ cutouts are made on PC, with full-art fallback until uploaded. [Card design](../prototypes/gacha-cards-20261013/), [back/pack](../prototypes/card-back-pack-20261015/). Later `531e05c6`/`df8cb699` added card trash and a card-only exhausted-pack tile; `4e714dc5` limits frame pop-out. NEW is removed from cards (calendar release NEW is separate). Per-card touch-up remains a later idea, not a blocker. End-to-end pack/reveal/album performance measurement remains open as PERF-20261018 item 1; deployment is not inferred merely from the early API commits.
- **PERF-20261018 item 2 (`66e78c28`, `5973adaf`):** small/portrait pack stages, reveal rows, viewer controls and long album names fit; card print scales as one layout so cost/count/edge text stays in place.
- **PERF-20261018 item 3 (`f12aafcd`, `5973adaf`):** tablet device oversampling and turning without per-move React renders shipped; no later problem was reported, so smoothness is accepted under the user rule. This is not a separate new measurement of all models/animations.
- **PERF-20261018 item 4 (`2b12d7ee`, `b48ccfb5`):** recorded Home data ready 11.2–16.1 s → 1.6 s, splash ~8 s → 2.0 s; wishlist/calendar arrive at 3.6 s instead of 6.5–10 s. Review counts are deferred/cached and startup character work is batched after a grace period. Remaining long character DB holds are a separate open PERF-ALL-001 item.
- **PERF-20261018 item 5 (`5973adaf`):** tablet turn/page-scroll intent separates after a short drag; zoomed turns stop re-rasterising faces (recorded 2.5× zoom: 25 ms → 8.3 ms frames, 91 → 0 long frames). Card print scaling and original/2560 px viewer art plus 768 px tablet card medium address displaced text and low-resolution album images. Server parts were reported deployed 2026-10-18; tablet 0.9.126.
- **Manga catalog freeze (`9bb8e8ad`):** membership rebuild writes only changed rows; manga/catalog commands run asynchronously; catalog cards are memoised on page append. Source confirms delivery. Potential UI freezes from startup `character_shadow_review.rs` / `character_incremental.rs` holds up to 4.25 s remain open (controller record; no new timing here).

### AV, references, similarity and collector

- **AV jacket/review/spines (`d532ebc1`, `5973adaf`, `ab2563a4`, `99082666`):** wide DMM jacket preferred, front-only covers upgrade to wraps, missing spines borrow DVD artwork, shared PC/tablet cover review redesigned, tablet shelf originals/768 px medium and AV 아주 크게 delivered. The four 800 px jackets were reported backfilled 2026-10-17; later server artwork changes were reported deployed 2026-10-18. These records do not trigger another backfill.
- **AV directors retired (`c7bc5a07`, `9bb8e8ad`):** edit panels add performers only. Controller/commit records report 20 director credits removed, then 17 director-only people deleted on the server with publisher-only `deletePerson` and `av_person_purge.py`; PC applies `deletedPeople`. **The laptop must update Lakomics before Collection sync works again**, because old builds reject that feed entity; waiting remains in the backlog.
- **AV inbox apply (`5ecfd4ec`, `a49bc846`):** deadlock fixed and names held by trashed Collections explained. General Collection create/rename guidance is a separate new backlog item.
- **Quiet reference reinforcement (`9bb8e8ad`):** safe candidates fill every free slot within the existing 25-reference capacity; ghost tiles list unsafe candidates only. This supersedes the four-per-run limit in the 2026-10-13 checkpoint; safety/undo/manual-origin rules remain.
- <a id="sim-original-001"></a>**SIM-ORIGINAL-001 (`c8b9cc64`):** original-author ranking, shared clue table/reason and emphasized recommendation shipped; account rank artist → unknown → reposter, same account skips time for resolution, byte sizes within 2% tie. Near-identical non-reposter/reposter pairs resolve automatically at ingest/scans; kept images inherit classifications, albums and like, including manual decisions. Existing record reports server deployment 2026-10-17 01:20 KST, PC rebuild, tablet 0.9.102 and user-confirmed clue review. [Approved design](../prototypes/similar-original-20261017/README.md).
- <a id="collector-tablet-001--tablet-translation-chip-and-touch-menu"></a>**COLLECTOR-TABLET-001 (`a36403e9`, 3.5.41):** touch/pen selection gets a 번역 chip; capture-phase menu handling, per-site switch and restricted-page/PDF fallback are delivered. Earlier `4c91a1bf` two-finger image/page translation, draggable save-capable popover and `0f578b44` link/selection hold remain. No planned chip/touch slice remains; unconfirmed site-specific coverage and save-post/link/page ideas stay under COLLECTOR-MENU-SCOPE-001.
- **AV pick retirement (`dfdc4e06`):** unused Home computation, `avPick` publication/cover upload, server routes/module and tablet allowlist entry removed; stored table/artwork/state rows remain. Commit did not establish deployment; no new live route check here.
- **Existing-model polish:** realistic-case upgrade dropped by the user 2026-10-17; no new visual-effects plan remains. Manga side-angle gap (`44874f99`) and put-back shadow (`abb8cb78`) fixes shipped. Continue only for a reported gap/see-through defect.

### Other delivered work and retained limits

- **TRANSFER-001 S1–S6 (`27b5b245`, `fc553dbb`, `60df76f8`, `41b174b5`, `793fe6d8`, `edbca7a2`, `6e57dea7`):** paired mutual-TLS LAN/Tailscale send/receive, server fallback, route words and Windows firewall helper delivered. User confirmed 직접 in both directions on the same Wi-Fi. Optional multicast/throughput and a direct-only limit above 2 GiB remain active; unexercised Tailscale-away/UAC scenarios are not newly established here.
- **Cleanup (`c365296e`, `57358118`, `67c0aa49`, `c7d61bbd`, `f9923c2a`, `ab960c6b`, `48f4506f`):** unreachable UI/commands/routes and over-cautious tests removed; large Rust test modules split and guards updated. Historical runtime/test results are not rerun by this checkpoint.
- **NL search (`7b9e092e`):** paused by the user; code/data remain and the active backlog retains pause/resume operations notes. No resumed rollout is implied.
- **Historical Home/card ideas only:** image translation tool polish, AV subtitle-quality trial, X artist radar, per-card touch-up/export and further cutout-model experiments are not delivered or newly authorized by this reconciliation. Revisit only on a user request; do not restore obsolete design questions as active blockers.

<a id="closure-checkpoint--2026-10-13--pc-feedback-jobs-reference-editor-and-resize"></a>
## Closure checkpoint — 2026-10-13 — PC feedback, jobs, reference editor and resize

Reconciled against `main` at `2e751573` using `git log 6c524cc3..2e751573`, commit diffs and current source. This documentation-only checkpoint performs no new runtime, device, network or production check. The user confirmed all `USER-FEEDBACK-20261013` items 1–13 on 2026-10-13, including satisfaction with the jobs panel's second pass in `2e751573`. Recorded delivery and source completion below do not imply additional acceptance.

### USER-FEEDBACK-20261013 — all 13 items closed

Numbering follows the original feedback; all items below are user-confirmed on 2026-10-13.

1. **Release-calendar status (`44774933`):** its connection row is present from first render and keeps the last value while revalidating.
2. **Jobs panel (`82d035c1`, `2e751573`):** one running/waiting/recently-finished list, failures at the top, known-total meters and existing pause controls; cloud upload is part of the list. The second pass covers video similarity, artwork/cover work, backup/trash cleanup, style ranking, description-search preparation, auxiliary/learned/past character scoring, capture fetch, in-flight exchange/bookmark sync, downloads, grouped tablet publication, cloud thumbnails and release/calendar/wishlist checks. The user confirmed satisfaction after this second pass; no check remains open.
3. **Todo sections (`09618706`):** each section has a quiet plus button next to copy/more, adding immediately below; unnamed memos keep one add-section button. Checklist ticks use square marks; shared with the tablet.
4. **Collections controls (`09618706`, tablet 0.9.91):** one View menu/sheet orders rating, layout, sort and management; the active rating chip sits in the list header, and spine retrieval is in the PC menu.
5. **Unclassified/all switch (`44774933`):** a single quiet swap when ready replaces segment fade/slide.
6. **Viewer overlays (`44774933`):** top bar, side arrows and film strip appear only in their own pointer zones; the centre shows just the asset. The strip's immediate full size was accepted.
7. **Artist screens (`44774933`):** stable hero mosaic, reserved detail-header space, gallery readiness and quiet sidebar entry remove flashes and content shifts.
8. **Character-shelf scrolling (`44774933`):** wheel events over the shelf stay in the shelf rather than scrolling the asset pane.
9. **Find priorities (`09618706`):** Enter opens the best match, strong matches precede weak ones, tab context determines group priority, and screen/command results share Menu. Scene search is last and limited to Assets/Home; the tablet uses the shared ordering.
10. **Reference editor and quiet reinforcement (`c1d33569`, `6caa8ae4`):** slices 1–3 are complete: a reserved delayed status slot, cached inspections, neutral person badges and blocked-save guidance; header-based image sizes; safe manual-origin suggestions added quietly (up to four per run, within 25) with undo, and remaining suggestions as ghost tiles. Automatic Claude decisions do not trigger reinforcement. Character cards use quiet explanatory states; the gallery/sidebar inset is 16 px (`4c045e6f`). The user confirmed the editor and reinforcement.
11. **Miscellaneous-folder header (`44774933`):** extra series-shelf padding and label-row growth were removed; the user confirmed the result.
12. **Character/group and folder-shelf ordering (`09618706`, `82d035c1`):** hold-drag, gap placeholders, keyboard/menu moves, group insertion/removal and persisted order; plain-folder shelves and nested-series subfolder bands follow and edit sidebar order. All extensions are user-confirmed.
13. **Character move into a nested series (`44774933`, `c1d33569`):** the move menu returned, and participants already unsupported by the current folder no longer block the move. The user confirmed Rebecca moved into Cyberpunk.

**Reference reinforcement run note (user report, 2026-10-13):** batches of 30 and 50 characters were run; learned references increased from 699 to 819. Their results were left for the user to review per character. This records completed runs, not user acceptance of every added reference.

### Other closures and delivered slices

- <a id="pc-reduced-motion-001"></a>**PC-REDUCED-MOTION-001 (`a3797fff`):** transitions are disabled under reduced motion; keyframe delays/end states remain and surfaces exit immediately. The user confirmed this fix together with the manga-selection flash. The old backlog priority incorrectly cited `44774933`; the delivery commit is `a3797fff`.
- <a id="pc-resize-freeze-001"></a>**PC-RESIZE-FREEZE-001 (`09618706`):** rapid resizing no longer deadlocks window-size persistence; native window reads precede the state lock, the writer does disk work only, and close flush is bounded. Closed as done by the user's supplied task record; no new native check was run here.
- **Picker display publication (`2e751573`, COLLECTOR-PICKER-001 follow-up):** the publisher-only display PUT now uses `CloudPublisher` instead of the reader credential that was silently rejected. Source-complete; live publication was not rechecked here.
- **Refresh-arrival motion / USER-FEEDBACK-20260928B (`a3797fff`, tablet delivery `6caa8ae4`):** newly arrived tiles in the same refreshed scope fade in once their thumbnails are ready; first load, revisits, filters, paging and reduced motion retain their existing rules. Source-complete; the prior PC/tablet real-app check is not newly confirmed by this checkpoint.
- **Find convenience / USER-FEEDBACK-20260928B (`09618706`):** the retained convenience request is covered by feedback item 9. Remaining natural-language-search scope stays in `NL-SEARCH-001`.
- **Manga selection flash / MANGA-CATALOG-FEEDBACK-20261004 (`a3797fff`):** user-confirmed gone after the reduced-motion fix.
- **Manga archive-original trash / MANGA-CATALOG-FEEDBACK-20261004 (`a3797fff`):** unchanged ZIP/CBZ originals go to the OS trash when undo is dismissed or the app exits normally; changed originals, failed trash operations and crashes leave them in place. Source-complete on Windows/Linux; real OS-trash acceptance remains unverified. Author-folder destinations and tablet/server upload stay active.
- **AV link-label polish / AV-AUTHORITY-001 (`a3797fff`):** agency and studio-profile links have distinct labels. The prior read-only record says inbox SAVR-01185 was dismissed on 2026-09-27; this is not a new production check. Arbitrary tablet portrait crop remains active.
- **Windows test debt / WIN-FEEDBACK-20261004 (`a3797fff`):** the server encoder expectation accounts for absent FFmpeg, and jsdom storage is restored for newer Node versions. The prior backlog recorded 105 WSL tests passing and 34 FFmpeg tests skipped; those checks were not rerun here.
- **Home release-thumbnail mismatch / TABLET-FEEDBACK-20260928:** closed without a repro in today's committed backlog record (`a3797fff`); Home now uses the shared release grid. Reopen if observed again; this does not claim a newly reproduced/fixed defect.

Remaining ideas, holds and items without delivery evidence stay in the active backlog. Reference-batch review above remains unaccepted per character. Old thumbnail deletion remains gated until after 2026-10-17 with separate approval.

<a id="closure-checkpoint--2026-10-13--claude-character-decisions-arca-picker-tablet-batches-and-motion"></a>
## Closure checkpoint — 2026-10-13 — Claude character decisions, Arca picker, tablet batches and motion

Reconciled against `main` at `6c524cc3` using local Git history and the existing backlog. This is a documentation checkpoint, not a new runtime, deployment or device test. User acceptance below comes from recorded confirmation; extension 3.5.27–3.5.40 and tablet 0.9.87–0.9.89 are source/delivery history, not proof of the currently installed versions. The user confirmed Collections motion and the reference-picker button the same day.

- <a id="char-ref-other-001"></a>**CHAR-REF-OTHER-001 (`4d0bea4e`):** a greyed-out reference person held by another character's acceptance offers "<name> 아님", records a manual rejection and refreshes the picker in place so the person can be selected immediately. A person used as another character's own reference has no button. PC only; user-confirmed in the running app 2026-10-13.
- <a id="char-folder-perf-001"></a>**CHAR-FOLDER-PERF-001 (`5e04c683`):** large series folders open in 0.10–0.26 s instead of 0.47–1.79 s in the recorded release measurements; user confirmed speed and no entry flicker. Schema 130 indexes/sidebar counts and per-series/revision caching avoid holding the library connection during S36 cache reads; up to 16 visited series stay mounted and already-decoded images skip late fades. The probe gains series selection/S36 cache copy and `LAKOMICS_PERF_NATIVE_SECS`; first schema-130 index build was ~20 s once.
- <a id="tablet-tab-bounce-001"></a>**TABLET-TAB-BOUNCE-001 (`127703da`, tablet 0.9.89):** tapping 에셋 no longer flashes 홈; the next area activates when its page commits and background reloads target the pending destination. Pop-up resizing keeps the current screen; real Activity/renderer recreation restores the last tab and Library place. User confirmed the tab and resize fixes.
- <a id="tablet-case-lift-001"></a>**TABLET-CASE-LIFT-001 (`a5ee2111`, `127703da`, tablet 0.9.87–0.9.89):** the front-facing picked case fits its cell, keeps its hinge and paints above neighbours; the grey pressed-cell fill was dropped (backlog records the 0.9.88 follow-up, committed with 0.9.89). User confirmed.
- <a id="pc-series-switch-blank-001"></a>**PC-SERIES-SWITCH-BLANK-001 (`6c524cc3`):** series switches no longer paint a hidden/blank frame when Windows animation effects are off; user confirmed the flash is gone. Reduced motion plus the blanket 0.01 ms transition override caused the frame; transitions are disabled within the folder switch. The recorded probe was ~95 ms versus ~220 ms. Settings › 화면 › 애니메이션 "항상 켜기" applies after restart. Collections acceptance is recorded below; the systemic override replacement was later closed in the [latest checkpoint](#closure-checkpoint--2026-10-13--pc-feedback-jobs-reference-editor-and-resize).
- <a id="pc-collection-motion-001"></a>**PC-COLLECTION-MOTION-001 (`6c524cc3`):** Collections stopped animating because Windows "애니메이션 효과" off made WebView2 report reduced motion; Settings › 화면 › 애니메이션 "항상 켜기" (applies after a restart) restores the motion. User-confirmed 2026-10-13; `PC-REDUCED-MOTION-001` was later closed in the [latest checkpoint](#closure-checkpoint--2026-10-13--pc-feedback-jobs-reference-editor-and-resize).
- <a id="yt-mobile-001"></a>**YT-MOBILE-001 (`ff53b943`, extension 3.5.17):** the installed YouTube web app in tablet Helium now shows the AI button beside mobile CC and translated subtitles on `m.youtube.com`; the hook/sender accept that host and controls auto-hide together. Device-confirmed by the user.
- <a id="yt-sub-timing-001"></a>**YT-SUB-TIMING-001 (`482c6a3f`, `694ed853`, round 2 `6cf8d369`, extension 3.5.13 → 3.5.27):** Korean sentences/predicate tails stay together, chunking prefers sentence ends and avoids tiny dangling endings, human tracks retain their event end, and fragment boundaries follow word starts. Round 2 committed one display policy (speech end or reading time at 12 chars/s, 1.2–6 s, small gaps bridged), in-place consecutive cues without blank/fade frames, original-strength profanity and default 원문 말투 따라가기. Two-line roll-up ("이전 자막 한 줄 더 보기") ended **default off**, superseding the experimental default-on note; cache `+t6` / AVGN `+avgn1` remakes old results. The earlier "131 early ends" figure counted silence and proportional source splits and is not a valid metric; the committed replay covers a real five-minute json3 slice. User's unreported later check is treated as passed under the backlog's 2026-10-12 rule, not a new device observation.
- <a id="collector-imagetext-001--keep-image-translation-with-the-saved-image"></a>**COLLECTOR-IMAGETEXT-001 (`2e2ac4f4`, `bd55a385`, `ea22e713`, `680ca130`):** saving from the translation popover keeps already-translated original/Korean lines and boxes through capture, PC import (schema 129) and the PC/tablet viewers; no automatic translation or extra model call on save, and text is not added to search. User-confirmed all slices. A folded "번역 N줄" section at the top of the info panel and a conditional 번역 button (PC T) reveal numbered markers at bubble top-left, linked to rows; state starts folded on viewer entry and carries during paging. Portrait tablet uses a non-dimming half sheet with image gestures retained. Markers track zoom/pan, keep their size and stay inside the image; minor SFX/watermarks/signatures/handles are excluded, with possible loss of relevant non-dialogue text retained as a limitation. Text-only re-saves refresh when the PC viewer opens the image.
- <a id="view-filter-001--active-view-filter-indicator"></a>**VIEW-FILTER-001 (`876210bb` PC, `5e267503` tablet 0.9.83):** persistent 종류/비율/길이 filters remain intentional; a shared active-filter chip and one-tap clear beside the title explain filtered empty states instead of making a folder look empty. Closed by the existing 2026-10-12 priority record.
- <a id="collector-picker-001--arca-live-post-editor-library-image-picker"></a>**COLLECTOR-PICKER-001 (`e60ae6d0`, `8549e7ad`, `7b2062c0`, `86694578`, `fb5083ec`, `09b68d13`; extension 3.5.36 → 3.5.40):** user-confirmed on PC and tablet Helium, inside an Arca Live post draft (not comments). A coloured Lakomics toolbar button / Alt+Shift+L opens a docked panel with folder/descendant, character and group scopes, the PC's order and pins, remembered scope, random batches without repeats, ordered multi-select and preview. Only explicit 본문에 넣기 releases originals (≤20 MiB) through Arca's upload flow; no post submission, duplicate upload folder or new Collection type. The panel stays open after insertion; failed images stay selected for 다시 시도 while the rest continue. PC privacy refuses and NSFW filtering limits to g; the tablet/server panel has no NSFW/privacy filter by user decision, while vault/trash/review/video stay excluded. Desktop uses PC first, server when unreachable; tablet uses paired server picker-only grants and five-minute media tickets, with PC-published order/pins. 3.5.40 fixes tablet toolbar taps, checks actual insertion before paste→drop fallback, and cuts the first 18 thumbnails to one API call; preview close/arrows are visible, paging does not flash, and a right swipe closes preview/panel without disrupting vertical scroll. Design: `docs/archive/prototypes/arca-picker-20261013/`.
- <a id="pc-review-001--fix-findings-of-the-2026-09-25-pc-app-review"></a>**PC-REVIEW-001 (user closure 2026-10-13, recorded in `8032e7d4`):** both remaining findings were closed without implementation: S36 rollback after trashing an automatic acceptance (feature unused) and long HEVC/ProRes runtime limits (revisit only for a real misbehaving file). Earlier fixes remain recorded below (`f78368b8`, `841bbcb3`); the 2026-10-10 read-only review found no authority purge-guard defect, existing restore/recovery/re-baseline fixes and an artwork cleanup race fixed in `af2fd1a4`. Closure does not prove every purge/recovery edge accepted.

### Related delivered slices and follow-ups

- **CHAR-CLAUDE-001 slices 1/1b/2 (`310b37b4`, `38a3ff8d`):** PC idle automatic decisions use Haiku yes → accept, else Sonnet no → reject / yes ≥0.9 → accept; uncertain cases remain for the user. Automatic origin/engine `claude` is never a learning example or user judgment; manual decisions override. OS credential store, default-off setting, monthly cap/spend/status, reference prompt caching and own-reference skipping shipped. Below 12% image height an acceptance stays for the user; rejection is still possible. First recorded live run: 148 pairs, 38 accepted, 43 rejected, 47 left, ~20 not written, $2.28. Full-image replay on 200 past manual decisions yielded 120 automatic decisions / 6 wrong and 80 left (~$0.026/pair); crops worsened errors (13/139 versus 6/120, only 13% cheaper). Slice 3 and tablet retirement remain in the backlog.
- **Tablet batches / TABLET-PARITY-001 (`a5ee2111`):** album membership, folder/classification assignment and multi-select like/add/remove use server batches of up to 100 commands, independent results and retry receipts; failed items remain selected and older servers fall back to single routes. This closes the former true-batch Remaining bullet. Keep subtree cursor/cache identity and direct versus descendant counts distinct; folder move/delete and deep character work stay PC-only. The user closed the 30 px manga-spine touch-target finding on 2026-10-13 without a change.
- **UI-REVIEW-20261011 tablet leftovers (`dd843b09`, `6114dad6`, tablet 0.9.86):** T10/T12/T17/T18/T19 close with quiet artist controls, square Home badges/units, shelf press containment, fresh More-sheet trash counts and retrying/fading folder covers; T13 closes with album counts. T8/T11/T14 were already fixed by the shared top bar (`593494ca`, `31a9c281`). Only P14c copy and catalog-detail layout decisions remain.
- **Album counts (`6114dad6`):** tablet album cards show direct and distinct descendant totals carried by the server baseline and durable schema-v8 replica; unknown counts have no badge. Commit records deployment 2026-10-12 19:45 KST; not rechecked live here.
- **Tablet per-revision caches (`3f70f6b3`):** character index/series, summary, classifications, artists and Home revisit avoid repeated full reads with generation caches and ETag/304. Recorded production-copy timings: character index 363 → 23 ms, series 320–360 → 29–57 ms, summary 153 → 12 ms; commit records deployment and user-confirmed faster tablet browsing.
- **Menu scope slice (`0f578b44`, extension 3.5.35):** HTTP pages, child frames, video/audio and touch link/selection holds now expose the menu; site inventory, PDF viewer and later save-post/link/page scope remain open.
- **Page translation / usage (`1ef5f0e5`, extension 3.5.28–3.5.29):** in-place translation includes navigation/comments and later content, viewport-first work, original text on hover/long-press, shared caching and an 800-block soft cap with 계속 번역. Per-feature today/month/total usage, recent jobs and page-run cost are visible; the cap partly bounds work, not money.
- **YouTube local Kotoba source (`b6bd9b03`, `98f913ce`, extension 3.5.34):** optional PC-only `_tools/asr/` transcription/diarization adds audio-based speaker colours, per-video source choice and retranslation; the server subtitle cache preserves speaker numbers for other devices. The local service listens on loopback and absent/failing ASR retains YouTube captions. Commit records the server deployment on 2026-10-13; not rechecked live here.
- **Cloud residual diagnostics / USER-REQ-20260924 (`8032e7d4`):** upload preparation/counts skip server-born captures (~670 in the recorded report); legacy "Collection snapshot changed" 409 means retry, while real key collisions retain their message. No executable residual remains under that item. CLOUD-POST-001 step 2 was closed by the user: keep the calendar/wishlist PUT fallback for server-calendar-off or unmigrated libraries.
- **Image-text burst follow-up (`2420f351`):** capture-id indexing, DB-free projection serialization, connection-local flags and no-op re-save upserts keep the path cheaper under write bursts. The first deploy's lock cause remains (unverified 2026-10-13); the original backlog recorded rollback, redeploy and subsequent zero locks. Commit records redeployment 2026-10-12 18:55 KST.
- **Pixiv image fetch (`6de9c6f2`, extension 3.5.16):** the extension's image requests carry the pixiv Referer, enabling image-text translation without cookies or a new install warning; other protected hosts remain open.
- **GPU scan / job visibility (`653bd05e`, `1fb7e67d`):** Windows main-profile DirectML scan is committed with feature-equivalence receipts and unchanged CPU/Linux identities; character reconsideration now appears in 작업 with remaining count and pause/resume.
- **Test drift / shared HomeToday (`fb11ee82`) and picker startup expectation (`adb8ccb7`):** drifted frontend expectations were aligned with intentional behavior, tablet HomeToday now reuses the shared component, and the server test expects picker startup. This records committed test changes, not a new passing suite.
- **Documentation follow-ups (`21fe27ef`, `7676908e`, `2d8df9d9`, `4926524b`, `c980bdc0`):** the 2026-10-12 checkpoint, collector/image-text/GPU requests, subtitle diagnosis and 2026-10-13 picker acceptance were recorded; current open work supersedes their old priority text.

## Closure checkpoint — 2026-10-12 — character folders, video and worker tooling

The user confirmed on 2026-10-12 the collector features of that day (`COLLECTOR-VERIFY-20261012`, `COLLECTOR-OPTIONS-001` 3.5.6 `4957e893`, `COLLECTOR-DRAG-001` `fc59c40c`/`db78c486`) and the work below.

- **Video playback (`93d55b42`, `36f0e594`):** viewer and gallery tile keep the still until the frame for the requested time is actually displayed (requestVideoFrameCallback expected display time, decoded-data fallback); seeking past the stored length waits for the clamped end; the tile stops cycling hover frames once playback starts.
- **Character screens (`a77ed3f1`):** the character picker in a plain folder inside a series opens on that series with its 기타 rows; character folders appear without the rise animation; the review crop box is a light line between dark hairlines.
- **Character classification (`0b4b6a24`, `03bae2e1`):** pairs 학습 인식 judges automatic and both taggers read (≥ 0.85) are placed automatically when the tagger review is applied (daily 16:00 inbox), also for characters 학습 인식 does not own yet — previously they left 확인 and stayed unclassified (two 토키 images); 새 캐릭터 추천 ignores character-excluded folders; new folder menu 그룹으로 정리 (preview, then one transaction: unassigned images into the same-named group's 기타, the rest to the series folder, empty folder deleted; references count as having their character).
- **Library writes (user-approved, production, 2026-10-12):** 게임 registered as a series; 기타/ai added to the character exclusions; 걸밴크·봇치 regrouped under 밴드물, the 기타 만화 and 기타 게임 sub-series regrouped into groups (기타-only groups for folders without characters); 그룹으로 정리 applied to 14 folders under 기타 게임/기타 만화 (230 images kept their characters, 219 went to group 기타, 8 non-normal assets moved up, 14 empty folders deleted).
- **Worker tooling (`fbec21c4`, `b84b3788`, global instructions):** `scripts/cargo-test.ps1` for the Codex Windows sandbox (Git Bash cannot start there); `~/.claude/scripts/codex-sol.sh` queues Sol runs because a second run on the same CODEX_HOME fails with `CreateProcessAsUserW failed: 5`; `--sandbox read-only` fails on Windows, so consultations use workspace-write with a no-edit brief and a git check; Windows builds link with rust-lld (incremental release build ~45–50 s vs ~2 min).

### Earlier removal details retained from the 2026-10-12 backlog

Historical closure details; subsequent user confirmations and the 2026-10-13 checkpoint supersede old acceptance status.

- **CLOUD-POST-001 cleanup step (1)** — dead Settings → 고급 "모바일 컬렉션" push row, gateway method, publication-job kind and Tauri command removed: `061accbc`.
- **PERF-ALL-001 "PC Home vs status mismatch"** — Home's server row follows the live sync-health source: `457fb896`.
- **PERF-ALL-001 "Previously open" tablet items** — `collections.detail` bucket split, placeholder tile aspect, catalog first open and More sheet timing: `d018aaf5` (0.9.63), `14ce4b17` (0.9.65), `8a85e1da` (0.9.61); dated results remain in `PERF-ALL-001`.
- **UI-REVIEW-20261011 fixed lists (0.9.66–0.9.71) and T15** — `d37da69f`, `0fada402`, `b9b0fb3f`, `f17f6cf0`, `a73082f3`, T15 via `31a9c281`.
- **TABLET-PARITY-001 subtree folder listing, shelf thumbnail/count projection** — `d1ac6a17` (미분류/전체 scope with subtree counts and covers).
- **TABLET-PARITY-001 user-selected round of 2026-10-10, items 1–6** — (1) album management and (2) multi-select like/trash/remove-from-album: `5d94aaa1`; (3) folder subtree plus tablet create/rename (move/delete stay PC-only by decision), (4) content search server/tablet part, (5) 좋아요순/랜덤 sort with reshuffle: `d1ac6a17`; (6) per-volume synopsis/price/publisher/ISBN on the manga case back: `5d94aaa1`. Device look unverified.
- **WIN-FEEDBACK-20261004 "Tablet manga back synopsis/price"** — replica fields and case-back display: `5d94aaa1`.
- **PC-REVIEW-001 fixes** — UI-thread sync commands, `empty_trash`/purge lock scope, Kakao lower-volume renumbering retry (PC + server), TrashBrowser retention draft, repeated content-hash mismatch (parks, then self-heals): `f78368b8`; IGDB screenshot hero label (import and replace already worked; regression tests added) and per-asset detail for refused trash/restore intents (status panel lists up to five rejected assets): `841bbcb3`.
- **SERVER-INDEP-001 stale "real content refresh remains unverified; keep this gate open" text** — the refresh passed 2026-10-10 23:18 KST (controller read-only check recorded in `32faebb8`); the item keeps the result and a monitoring note.
- **NL-SEARCH-001 tablet option A steps 1a–5 (as separate to-dos)** — caption generation, import and publication lane `6e8e6adf`; server caption store/route and tablet strip `d1ac6a17`; caption completion remains a dated unverified observation in `NL-SEARCH-001`; older unreported device checks follow the backlog acceptance rule.
- **COLLECTOR-TRANSLATE-001 (largely done 2026-10-12, extension 3.0.0.50 → 3.5.3)** — X translation port to the shared Korean-rules core, stuck-post fix and speed: `1de6eb98`; YouTube subtitles in the collector with the server subtitle cache (`GET/PUT/DELETE /v1/extension/subtitles`, deployed): `4761d367`; custom right-click menu and rename to Lakomics Companion (3.5.2): `f31ff1fb`; image-text translation and page-body translation (3.5.3): `08f9cf62`. Real-browser behavior was later confirmed by the user on 2026-10-12 (see this checkpoint).

## Dropped by the user — 2026-10-10 (held items)

The user asked to delete every held backlog item except the realistic game case mockup. Removed from the backlog without implementation; reopen only on a new request (the full text is in Git history before this change): `MOBILE-CACHE-001` (Android durable metadata replica), `PC-RELEASE-FEEDBACK-20260929` (late PC calendar covers), `OSS-SCAN-20260926` (optional OSS trials), `MOBILE-UX-001` (landscape two-pane Library and classification-capacity research), `CHAR-AUTO-007` / `CHAR-AUTO-008` (character auto-assignment follow-up; dropped from the order the same day), `CHAR-MODEL-001` (character-model re-evaluation research), `SIMILARITY-003` (video similarity validation / vPDQ), `PERF-SIMILARITY` (metric index gate), `ASSET-EAGLE-20261001` (Eagle-style Asset candidates), `IDEA-002` (date timeline), `NL-SEARCH-PERF-001` (VisionMind comparison research), and the held bullets for ledger import, character panel region editing, light theme, AV work-screen disc animation and Collections cache persistence.

## Closure checkpoint — 2026-10-10 (night) — quiet Kakao first checks, auto-tag gate, similarity switch

- **KAKAO-NOTIFY-001 — fixed (`8b0e3832`, `cca57db9`, deployed 2026-10-10 ~19:20 KST, rollback `/home/linuxuser/lakomics-quietrevisit-20261010/rollback`):** a work's first Kakao check now records existing volumes as a quiet baseline; later new volumes still notify. The 10 false `신부이야기` events were acknowledged.
- **AUTO-TAG-001 — production import/apply gate closed:** the daily 16:00 tagger runs of 2026-10-09 and 2026-10-10 completed (`exit 0`, 33 new images, 0 errors) and exported `auto-tags-latest.sqlite` / `artist-style-latest.sqlite` to the inbox; the library holds the same 362,427 tag rows (controller, read-only, 2026-10-10). Standing policy kept: awake/session-up operation without missed-night catch-up, quarterly model comparisons before switching, preview/apply and optional tagger review preserved; tablet tagging stays dropped.
- **Similarity server apply switched ON** 2026-10-10 ~21:30 KST (user-approved); device check remains under `SERVER-INDEP-001`.

## Closure checkpoint — 2026-10-10 (evening) — server ownership of wishlist, Kakao and MangaDex binds

All live results and acceptance below were verified by the controller on **2026-10-10 KST** and supplied for this documentation update. No new runtime, deployment, device, production-data or Git writes were performed for this update. This checkpoint supersedes the morning reconciliation's pending wishlist/Kakao/MangaDex handover and binding-fence claims; unrelated acceptance gates remain in the [active backlog](lakomics-backlog.md#waiting-on-the-user-devicenative-checks).

- **SERVER-INDEP-001 — wishlist slice 2 (`b0ebbb67`):** PC handover completed and `LAKOMICS_RELEASE_WISHLIST=1` is ON; server mode=`server`, with **16 items / 35 dates / 2 read events**, equal to the PC. The user confirmed calendar/wishlist works. Rollback DB backup: `/home/linuxuser/lakomics-wishlist-on-202610100534/rollback/`. Supersedes dormant slice 1 (`4c19a520`) and the activation gate. Preserve [wishlist §8 decisions](../archive/research/server-wishlist-20261009.md#8-controller-decisions-2026-10-09): PC parity, no manual-ID route, no reverse handover.
- **SERVER-INDEP-001 — Kakao binds slice 2 (`dd8f6670`, tablet 0.9.54 `d099c2ab`):** `LAKOMICS_KAKAO_BINDS=1` is ON. Live tablet bind **request 16** was executed by the server and applied within a second; the user confirmed. Before release, the controller fixed a PC self-deadlock in `has_server_kakao_intent`. Supersedes dormant slice 1 (`a589622a`) and the bind-handover gate. Preserve [Kakao §8 decisions](../archive/research/server-kakao-binds-20261009.md#8-decisions-user-2026-10-09): quiet baseline, old products kept on rebind, failure reason in 연결 점검, no new tablet unbind/refresh controls, no Kakao artwork. Search/refresh acceptance remains separate.
- **SERVER-INDEP-001 — MangaDex server binds (`98278fd8`, design `855a88a1`, tablet 0.9.55 `8f15f6ec`):** `LAKOMICS_MANGADEX_BINDS=1` is ON; deployed after **2,289 stage tests**, with one unrelated media-ticket timing flake passing alone **3/3**. Live PC and tablet MangaDex links work, confirmed by the user. Contract/design: [server MangaDex binds](../archive/research/server-mangadex-binds-20261010.md).
- **MangaDex cover fill and PC pending rechecks (`07398a62`):** server fills missing Japanese MangaDex volume covers **8 per wake**, including older works. The user chose to fill all **189 slots / 17 works**; all were filled. PC Kakao/MangaDex dialogs automatically recheck pending requests; the PC release was rebuilt from this commit.
- **Binding fence defect — resolved for Kakao and MangaDex:** server executors now process both providers' tablet bind requests, removing the PC dependency. Legacy PC-owned tablet requests remain fenced; none are pending. Do not reopen the defect based on that retained legacy fence.
- **Provider watch — controller check 2026-10-10 18:10 KST:** Kakao release checks had run since **2026-10-09 20:44 KST** on all **29 bound works**, with **zero failures**; the one-day watch effectively passed. Wishlist provider checks ran **2026-10-10 14:44 KST** with no failures. Release-calendar last fetch was **2026-10-09 23:17 KST**, with its next 24-hour refresh due around **2026-10-10 23:17 KST**; real refresh remains unverified and open in `SERVER-INDEP-001`. Contract: [release checks](../archive/research/server-release-checks-20261009.md).
- **Rust test tooling (`3bd35a67`):** `scripts/cargo-test.sh` provides process preflight, lock/hang visibility and a timeout; workers use `CARGO_TARGET_DIR=_tools/app/src-tauri/target-worker` from the repository root. This records delivered tooling, not a new test run during this update.

The realistic game-case mockup (`c2949cc8`) remains **HOLD** in the active backlog. The next priority is `PERF-ALL-001`, followed by `KAKAO-NOTIFY-001` investigation of bulk first-check notifications for existing volumes; the cause is unverified.

## Closure checkpoint — 2026-10-10 — backlog reconciliation

Reconciled against committed `main` at `0be3353d`. Source and Git history were compared with the linked dated records; no network, runtime, deployment, device install, production-data or Git writes were performed. Acceptance below is attributed to the recorded user confirmation, not inferred from a commit or build. The 2026-10-05 blanket closure applies to that release/0.9.26; the 2026-10-09 release/0.9.52 confirmation closes that feedback round's visible changes. Later targeted AV, trash and provider checks remain in the [active backlog](lakomics-backlog.md#waiting-on-the-user-devicenative-checks). Older checkpoints remain historical and do not override the newer ownership records.

### Delivered and accepted request slices

- **USER-REQ-20260924 — Collections authority 1A/1B/1C:** 1A verify-only staging/PC check `883a36a6`; 1B replica `a54ea974`, core commands/PC/tablet forms `544e3ace`, `16b8d491`, `1bf9ef40`, artwork/volumes `9d6c14e5`, providers/tracking `ca2da8b0`, AV reads `53f2142f`, fences `b28d25dd`, retirement/restore guard `59461c1c`. Baseline Steam/slot-flag corrections `237e6437`, `5a665353`, `c80351cd`; `selectArtwork` now updates per-artwork flags, so that is not an open 1B task. Production dry run was lossless, then separately approved activation occurred **2026-10-06 22:46 KST, epoch 1** (`8d368991`, [plan §§6–7](../research/collection-authority-1b-plan-20261006.md), [ADR index](../adr/README.md)): 346 works, 470 bindings, 2,995 artworks, 2,585 volumes, 207 volume sources, 117 ownership rows, 4 people; backup/quiet legacy lane and empty PC outbox recorded. This closes activation, not every remaining provider feature or diagnostic.
- **USER-REQ-20260926B — tablet Collection creation:** installed 0.9.31 created a Collection and edited its score, both reaching the PC (cursor 2), per the activation record. Later + creation `d7f4e963`, TMDB/IGDB tablet flow `28b0b494`, series creation `accc1425`. Character creation remains PC-only (user 2026-09-27). The existing backlog anchor is retained as a pointer.
- **TABLET-PARITY-001 — Artist editing slice 1:** rename/hide/pin, 숨긴 작가 and PC wake/refresh `02656706`, `ebb5f59b`; old device acceptance closed 2026-10-05. Merge/detach remain PC-only. This does not close the separate server-owned intent-applier request. TMDB/IGDB authority support subsequently returned (`00c4fddc`, `28b0b494`, `905e7de5`); isolated provider error investigations remain active.
- **AV-AUTHORITY-001 — accepted performer page redesign:** `3f559137`, native PC test-library inspection and tablet 0.9.45 user approval recorded 2026-10-08. User chose variant A of [performer mockups](../prototypes/av-performer-20261008/): large portrait/name/favourite/body facts/quiet links/memo/stats in a fixed left column, smaller cases right; tablet portrait-plus-facts row. IDs/portrait source leave the page; filter is 전체 · 단독 · 공동 출연. 접기 restored, `내 작품 N편 · 단독 N · 발매 …` with average only when scored, 이 작품 in the date line, hover/focus 사진 바꾸기. Two 공식 link labels remain active polish. AV authority steps 1–6 are source-complete, but their targeted native interactions remain active; they are not archived as accepted end-to-end flows.
- **AV-AUTHORITY-001 / SERVER-INDEP-001 — book import retired:** user 2026-10-09 no longer uses it; Settings book-folder import row removed (`69805f82`), backend still fenced. Supersedes the handoff's "book import next" recommendation; do not implement a server book-import route from that old order.
- **LONG-001 — former AV lookup rollout:** collector → request inbox → LibreDMM/Wikidata chooser (`67e0cd97`, `b9c4f89a`, `b00f3bfe`), native candidate-flow gate closed by user 2026-10-05. User 2026-09-27 chose LibreDMM, DMM/FANZA affiliate API dropped (Korean geo/address barrier), JavLibrary browsing only; explicit front/spine/back choices/manual artwork preservation, acquisition separate from application, no Vault coupling/second lifecycle ([original design](../archive/research/av-link-design-20260927.md), [sources](../archive/research/av-sources-20260926.md)). Lookup ownership was superseded by server inbox `5c3ea3d9`, deployed per [handoff](../archive/operations/handoff-2026-10-09-linux-laptop.md); PC migration/apply `278c1e57` and tablet apply `dcb7e0c4` still have targeted acceptance under AV-AUTHORITY-001. The LONG-001 anchor points there rather than schedule another rollout.

### USER-FEEDBACK-20261009 — closed visible fixes

The active backlog recorded the user's same-day release-build and tablet 0.9.52 confirmation (`23a1bee4` and the backlog change in `b5bec8ef`). No itemised live-provider or conflict/migration test is implied.

- **Kakao A+B search rules and 연결 점검:** `595de29b`, server count/tablet shade follow-up `856788df`; deployed 2026-10-09 per the user's 2026-10-10 reconciliation correction (no independent live deployment access here). Earlier "server deploy pending" is stale. UI accepted on 0.9.52, since 0.9.50/51 had stale frontend bundles. User chose A search rules then B, variant A of [mockups](../prototypes/kakao-unlinked-20261009/README.md): 만화 연결 점검 N (hidden at zero), 미연결 / 일부 권 / 제외, editable Korean-name or MangaDex Korean-alt-title query, hideConnectionPrompt/연결 안 함, collapse after linking, binding-level 이대로 두기. 일부 권 spans 1 to max(highest linked, highest owned); selected search result accent stripe removed. Parsing retains unnumbered volume 1 and edition suffixes, word-aware exclusions, normalized sibling grouping/preselection and punctuation retry. Original read-only observations: 122/150 works unbound, 10/28 bound works partial; e-book-only hypothesis untestable, not a proven cause. Live Kakao search/link/refresh and the separate tablet-bind server handover remain active.
- **AV top-toggle counts:** removed (`18a333c8`); 받은 품번 remains inside AV. Replaces the stale TODO.
- **Collection title plate/line spacing:** cover-width plate directly under plank, two lines with looser spacing (`71690e3e`); closes the long bar reported from the 2026-10-07 screenshot. PC first/tablet in the same round.
- **Asset scrollbar thumb:** proportional to actual reserved scroll range, minimum 32 px with stable drag grab point (`5920517b`); shared PC Assets/Collections/Manga scrubber. Replaces the stale TODO.
- **Character suggestion repeats:** tagger imports preserve/deduplicate character tag links (`c6f7b450`). User-approved restore of 201 wiped links from 186 characters: 79 → 280 links / 237 linked characters, quick_check ok, 2026-10-07 pre-migration backup and pre-restore copy `backups/pre-tag-link-restore-20261009.sqlite`, recorded in `23a1bee4`. Examples 라미·네네·페코라; do not rerun the restore. The subsequent 0.9.53 Collections-header redesign is implemented (`b5bec8ef`, `a64480f6`) but remains awaiting its own device check.
- **AV visible controls:** name-side edit icon, compact PC/tablet profile dialog/sheet and product-code copy (`41c4366f`, `595de29b`) fall under the recorded visible-round confirmation. Profile save/reset/conflict and StashDB persistence remain active targeted checks.

### Performance and prior completed slices

- **PERF-ALL-001 / WIN-FEEDBACK-20261004 — prior thumbnail/startup priority:** newer-view thumbnails first `90ae5664`; tablet start `06f00160` (0.9.28), stuck Home bar `acb79117` (0.9.29), opt-in timing `619bf95c`. Historical done measurements are retained below; remaining cold-cache/uncached first-launch, new-PC idle, battery and rapid-switch timing work stays in PERF-ALL-001. Thumbnail restoration moved to `ThumbnailCache.restoreAsync`; the AUDIT-20261003 claim that this restoration still runs on the UI thread is superseded.
- **PERF-ALL-001 — superseded 93% replication diagnostic:** original read-only 2026-10-06 observation "복제 완료 · 8,984 / 9,655 (93%)", 672 server-born extension captures without PC upsert rows. Source repair `22810e58` counts normal Assets with confirmed authority state and no PC upsert history as present; no new native acceptance is claimed. Does not prove server presence from import-source text or hide pending/failed PC uploads. The ~670-Asset upload-preflight scope is a separate retained issue.
- **SERVER-INDEP-001 — provider pacing correction:** shared Relay releases its lock during pacing (`4c19a520`) and re-waits only after another caller used the provider (`0ddad638`); supersedes calendar review M3's source-level lock issue. This source correction is not a new provider/runtime acceptance claim.
- **WIN-FEEDBACK-20261004 — source_root_* Windows test repair:** native separators `7c1dd0e5`; WSL thumbnail codec exit 7 vs 4 remains active test debt, not a regression resolved here.
- **GPU-BATCH-001 — completed heavy runs:** full PixAI v1.0/canary/Kaloscope GPU re-run and inbox exports recorded 2026-10-04 (0.2–0.4 s/image, pack-copy preprocessing, prior DB float16 parity; nightly switched to pack copy). B36 item 1 finished 2026-10-05 23:23 and was already archived in the night checkpoint. S36 coverage/top-up/grouping, video fingerprint backfill and optional GPU provider changes remain active; no completed grouping run is proved by source.
- **NL-SEARCH-001 — accepted PC search:** 7c7170d6 / 9e44fb2d implementation, backend/palette/result UI, no-match 60% vocabulary gate and override, replacing searches, Ctrl+Q; production import 9,139 SigLIP/Qwen vectors and 13,608 vocabulary units without UI freeze, results confirmed by user 2026-10-05. Worker bundling `9de785a2` and one-syllable queries `d9a4d766` shipped. Tablet option A, later scopes and the handoff's rebuilt-Windows search check remain active; do not infer tablet caption publication from PC completion.

### Historical performance measurements retained

These were already labelled done in the backlog; the 2026-10-05 source/UI acceptance and later 0.9.52 visible-use confirmation are recorded above. Measurements describe their dated inputs, not current-main performance or a new benchmark. Remaining work formerly appended to these lines is preserved in PERF-ALL-001.

- **Done 2026-10-05 — PC folder switches and first Home load (source + `perf_probe`; Windows release timings recorded 2026-10-06):** thumbnail lookups use pooled read-only connections outside the library lock (~2.5 → ~0.15 ms each, concurrent; immutable revisioned URLs) (`c0e41223`); a folder switch waits only for first-screen tiles (e.g. 블아 278 → 56 images) and a 150 ms hover prefetches the folder's first page (`2eef344c`); series ↔ plain folder switches keep the painted view until the next is ready (`288ae552`); series suggestions (~140 ms) and sidebar counts (~60 ms) are cached across mounts and prefetched on hover (`01e48a31`). First Home no longer waits for the duplicate-edition scan (5.6–5.9 s per start → persisted count, ~26 ms on an unchanged restart); backup/trash maintenance start after the splash and the backup copies through a snapshot connection (reads during it 2.4–2.7 s → 6–21 ms) (`8431e063`). Probe scenarios `series_open` / `home` (`a093aa3b`).
- **Done 2026-10-03 — PC idle residue:** quiet release, 10 min idle: 3.6 % → 1.6 % app (process median 1 %). Causes: ~12 publication threads spawned every 10 s with costly due checks (`0edba28c`, `7e2a83d8`), auto-tag publication re-walking all assets, Home bodies rebuilt every 60 s, review feeds every 5 min (`6025718e`), per-second window queries and unfocused pollers (`ffb44561`).
- **Tablet startup (done 2026-10-06):** opt-in startup timing (`619bf95c`, android/tools/PERFORMANCE.md "Startup"); 0.9.27 → 0.9.28 on the user's tablet, 3 cold starts each: Home ready 2.0–2.4 s → 0.75–0.91 s, splash end ~2.9–3.4 s → ~1.4–1.6 s after launch (persisted release-shelf input, first sync signal as baseline, bridge pool 6, thumbnail-cache restore off the UI thread).
- **Tablet startup requests (done 2026-10-06, 0.9.30, 3 cold starts each vs 0.9.29):** duplicate startup reads removed (status-object effect deps, two classification effects, double generation listeners; list-generation reads shared) and full Collections paging waits for Home's small reads: startup-window requests 49–51 → 35–38, cancelled 7 → 0, bridge queue wait median 95 → 0 ms (p90 397 → 292 ms), Home ready 0.89–0.92 → 0.72–0.89 s, splash end 1.31–1.35 → 1.14–1.32 s after page start.

## Closure checkpoint — 2026-10-06 — user-reported fixes

- **Wrong Collection overview** (found 2026-10-04): 가치아쿠타 carried the MangaDex overview of 극락가 (same author). Fixed by the user (reported 2026-10-06); the fix itself was not inspected in this session.

## Closure checkpoint — 2026-10-05 (night) — UI unification phases 2–3, folder-move motion, bookmarks speed and acceptance closure

Reconciled against committed `main` at `223fac11` (commits after `75f70dba`). Records are source-complete unless stated; Android 0.9.25 (`ad825712`) and 0.9.26 (`223fac11`) were built and installed on the tablet 2026-10-05.

- **Home (`USER-FEEDBACK-20261005`):** 다시보기 opens the image in one step and closing it returns Home; the 지금 하는 중 shelf uses the shared shelf control (hidden scrollbar, no gap, no cut edge) (`1dd4ac69`).
- **Multi-person references (`USER-FEEDBACK-20261005`):** an image owned by another character can be a region-scoped reference (only the chosen crop feeds B36/S36/training); a whole-image reference there stays blocked with a hint naming the other character. Tagger review gains a third decision 맞음 · 영역 틀림 (membership without learning the crop) (`40c99d25`).
- **Tagger review and 오리지널:** 맞음, 맞음 · 영역 틀림 and bulk 맞음 in 태거 검토 can move an image out of the 오리지널 folder through the normal classification path; every other move still refuses 오리지널 (`67e55346`).
- **Catalog bookmarks 최근 추가순 speed:** the PC page is seeded from the bookmark set (2.4 s → 14 ms on a copy of real data, same order); the server bookmark scope is driven by canonical bookmark ids (87–331 ms → 6–9 ms) (`e92321d3`). Server deployed 2026-10-05 (sha256 prefix `e169f82802e28905`, 147 server tests OK on the VPS stage).
- **UI unification phases 2–3 (`USER-FEEDBACK-20261005`):** one wording per meaning on PC and tablet (휴지통으로, 내 별점, 고정/고정 해제, 좋아요, 검색 결과 없음, 새로고침, 다시 시도; 빼기 vs 제거 rule in `DESIGN.md`); shared Badge (count/scrim/corner), SectionLabel, EmptyState, Skeleton, displayDate and DDay, guarded by the `sharedPieces` ratchet test (`dcdc988c`).
- **Folder-move motion (user decision 2026-10-05):** plain folders, series/group/character shelves and tablet galleries swap in one step without animation once the new first screen is ready; the first load of a visit still rises (`dcdc988c`).
- **Gallery double click:** a tile opens only when both presses landed on it, so double-clicking a character card no longer opens the image that appears under it (`dcdc988c`).
- **Bookmark default sort:** 최근 추가순 is the default 북마크 sort on PC and tablet; a stored 최신순 choice wins (`dcdc988c`).
- **GPU-BATCH-001 item 1 — CCIP feature backfill:** user-approved one-off backfill wrote B36 features for every remaining normal image into the legacy cache namespace `123e34f8…` after an equivalence gate proved them bit-identical to the current extraction identity `4197ada2…` (compat receipt `4197ada2` → `123e34f8` written); `library.sqlite` read-only. Finished 2026-10-05 23:23 after one interruption (PC crash at 1833/2389, resumed: 555 written, 0 failed). Items 2–3 stay open in the backlog.

### Acceptance closure (user 2026-10-05)

The user closed all pending native PC / tablet / Windows acceptance on 2026-10-05 ("실기기 확인은 모두 완료해도 될듯? 이제 이상한건 딱히 없네") after using the current PC release build (from `223fac11`) and tablet Android 0.9.26 and finding nothing wrong. This was **closed by the user's overall use on 2026-10-05 without itemised checks**; it does not record per-item test evidence. Source-level uncertainties, measurements and real unbuilt work from these lines stay in the backlog (`VAULT-ENC-001` audit claims, the manga-spine touch-target gap under `TABLET-PARITY-001`, live R2 Content-Length enforcement under `TRANSFER-REVIEW-001`, deployment status under `LONG-001`, native notifications under `PC-POLISH-20261002`). Former backlog `ACCEPTANCE` lines:

<a id="vault-enc-001--lakomics-encrypted-private-vault-adr-0039"></a>
- **VAULT-ENC-001:** Windows compile/real USB, Credential Manager, unlock/removal, video and same-letter card swaps (`cc917f65`, `17c10b72`); ADR-0039.
<a id="win-sync-001--update-the-windows-pc-after-the-2026-09-24-changes"></a>
- **WIN-SYNC-001:** Windows update from pushed source: Collection publication handshake, vault and WebView2 FAULT originals (`4e4163a0`, `17c10b72`).
<a id="home-dash-001--information-dashboard-home-tablet-first"></a>
<a id="user-req-20260927--pc-redesigns-and-fixes-requested-2026-09-27-evening"></a>
- **HOME-DASH-001 / USER-REQ-20260927:** PC Home, artist/review, AV/portrait, calendar and Settings (`60d4e3a6`, `532b7cc0`, `21b5aea1`, `48c8d2c8`).
- **TABLET-PARITY-001 / TABLET-FEEDBACK-20260928:** published performer profiles/portraits, Home parity and density after process restart (`d997b208`, `ea8e72e0`, `c60e57f9`).
<a id="artist-suggest-001--닮은-작가-후보-artist-suggestions-from-art-style"></a>
- **ARTIST-SUGGEST-001:** grouped suggestions, inspector, reposter flag and explicit assignment/dismissal (`e88c21ff`).
- **USER-FEEDBACK-20260928B:** PC/tablet memo caret/undo/sync-on-finish and sync-button re-render (`60d1429d`, `86f1b2d7`); manga reader/sidebar, folder counts and cross-device pins (`4962f9bf`, `bdbfbfd2`, `4542a6b9`, `02319ffd`).
- **PC-RELEASE-FEEDBACK-20260929:** release picker items 4–5, series-scoped choices and all-series/unclassified behaviour (`d44edc0c`).
<a id="section-bar-20261001--section-bar-on-pc-and-tablet"></a>
- **SECTION-BAR-20261001:** PC scroll-away/hover-drop/close/title toggle, narrow manga toolbar; tablet shade pull/bounce/thickness (`cc85d8ab`, `513581fa`, `00a2e8b3`).
<a id="collection-shortcuts-20261001--tablet-collections-shortcut-row-and-overlays"></a>
- **COLLECTION-SHORTCUTS-20261001:** one-row action placement, overlay dismissal/Back stacking/list restoration (`cc85d8ab`, `97edc2c9`, `297891ea`).
<a id="tablet-feedback-20261001--tablet-scrubber-feedback"></a>
- **TABLET-FEEDBACK-20261001:** scrubber B touch thickening/labels and Collections full-list scale stability (`c4d1819e`, `cc85d8ab`).
<a id="asset-toc-20261001--query-toc-and-stable-tablet-scrubber-seeks"></a>
- **ASSET-TOC-20261001:** phase-2 artist/character dated sorting, seeks and query-generation consistency (`73d22496`).
- **HOME-OPT-001:** reserved heights, failed/empty/offline/retry states, counts and midnight/privacy races (`8fa77090`, `c9bc474b`, `71855626`, `7f3144f6`).
<a id="pc-declutter-001--pc-app-declutter-concepts-abc-staged"></a>
- **PC-DECLUTTER-001:** Windows rail/chrome/status/Settings/Home (`57a4fa85`, `532b7cc0`, `60d4e3a6`).
- **PC-REVIEW-001:** Asset restore/re-baseline, skipped exclusions, UI-thread relief, Windows leftovers/credentials and live IGDB (`7326f48d`, `24058df6`); residual source claims stay in the backlog.
- **TRANSFER-REVIEW-001:** transfer cursor/recovery/ZIP bounds (`0c2b7118`, `8443890c`); live R2 storage enforcement stays in the backlog.
- **SERVER-REVIEW-20260924:** native/production similarity-kept Trash refusal (`8bb55420`, `39d9ed02`).
- **MOBILE-UX-001:** older tablet copy/Back/icons/framing/catalog dialog/filter/search/Album/Character/duration checks and PC-off capture/poster-v2/scheduled-refresh (`49e9f224`, `a0782486`, `1a8ede19`, `6c0fd5ce`).
<a id="collection-view-20261001--manga-layouts-and-shelf-case-proportions"></a>
- **COLLECTION-VIEW-20261001:** three manga layouts/default shelf, matte title spine/depth, ledger G, AV rotation and small-case proportions (`cc85d8ab`, `57a23b5e`, `c552ff7d`, `678cc422`); the spine touch-target gap stays in the backlog.
- **LONG-001:** collector code → inbox → LibreDMM candidates, Korean names and explicit cover selection (`67e0cd97`, `b9c4f89a`, `b00f3bfe`).
- **PC-POLISH-20261002 items 1–2, 4, 6–13 / likes:** scrubber, dock/reflow, shortcuts, manga hide/search, zoom/backdrops, tablet pinch/scroll, Find/More, memo, ledger/reminders, attention-first Home, auto-tag publication/tablet tags and likes album (`b29bd44e`, `62e90091`, `5b8b51c0`, `97edc2c9`, `628b6da3`, `86f1b2d7`, `8fc0bd1f`, `71855626`, `a8d19545`, `116875b1`, `260bdc6b`).
<a id="audit-20261002--acceptance-after-source-fixes"></a>
- **AUDIT-20261002:** Windows case-only manga renames, viewer/IME/refresh, Android privacy/Back/record convergence, upload/Notes/library rollout (`001b7bd8`, `eccb2ac4`, `af2fd1a4`, `6902ac36`).
<a id="audit-20261002b--acceptance-after-source-fixes"></a>
- **AUDIT-20261002B:** document grants/retries, collector pairing, privacy/secret sections, ledger edits, Home NEW failures, tile keys/local month, cleared creators (`c523900b`, `57b9b6e7`, `9079611b`, `71855626`); album-tree grants stay refused pending membership support (a compatibility limit).
<a id="pc-ui-001--pc-ui-consistency-pass"></a>
- **PC-UI-001:** native visual items 5–7, 9–11 and GalleryTile preview selection (`3cd97057`, `87e87e93`, `6902ac36`).
- **STATS-001:** native inventory/recorded-era figures (`7c72e41a`); metric definitions stay in the backlog.
<a id="artist-001--replace-revisit-tab-with-an-artist-hub"></a>
- **ARTIST-001:** PC source-fill preview/apply, conservative merge, pins/hide/display names and PC-authoritative links (`57a4fa85`, `532b7cc0`, `b5c4eafa`).

Also closed by the same decision: the tablet catch-up device check (priority 0 of the 2026-10-05 checkpoint); `WIN-FEEDBACK-20261004` source-fixed bullets (Saving Mode launch label, tab ghosting/sidebar motion, Home tab delay, shelf pop-in, 쇼케이스 look, delayed busy labels, tablet follow-up by sharing, asset folder switch bounce, Home fill layout, 3D collection objects (1)–(6)); `MANGA-CATALOG-FEEDBACK-20261004` 로컬 view settings / mode-toggle counts / scan label / 망가 tab readiness (`1d329325`, `2748f0db`); `TABLET-PARITY-001` slice 1 native timing. The tablet manga back synopsis/price (replica volume fields) stays open in the backlog.

## Closure checkpoint — 2026-10-05 — Tablet catch-up, UI unification phase 1 and PC speed

Reconciled against committed `main` at `75f70dba`. Uncommitted worktree changes at writing (Home 다시보기/지금 하는 중, multi-person references, tagger review) are excluded and stay `IN_PROGRESS` in the backlog. Records below are source-complete; native/device acceptance is not inferred unless stated. Android 0.9.16–0.9.24 were built today; 0.9.21–0.9.24 were installed on the tablet.

- **Tablet catch-up (priority 0):** shared shelf rules and work-entry readiness, approved Home layout, full-screen layers/folds/swipe card motion, delayed busy labels and count parity, View Transitions tab switch on PC (`07af036e`, Android 0.9.16); follow-ups: Home 지금 하는 중 opens the work directly and returns Home (`5d4f006c`), artist detail opens with its real first page (`edcc613c`), character shelf and 미분류/전체 switch match the PC (`7ee09ee8`). The user's device check is pending.
- **WIN-FEEDBACK-20261004 — Home fill layout (spec as approved 2026-10-04):** two columns (left ≈1.75fr media: 지금 하는 중 on a plank, 2주 안에 발매; right ≈1fr: 오늘 할 것, 1년 전 오늘; quiet day: 오늘의 한 장, a daily highly rated portrait/near-square asset shown whole on a blurred copy). PC `2748f0db`, tablet `07af036e`; mockup `docs/archive/prototypes/pc-home-fill-20261004/` (untracked, real covers).
- **UI unification phase 1:** one Heroicons family (solid only for an on state), shared IconButton and BookmarkToggle on PC and tablet (`2eef344c`). Phases 2–3 are open in `USER-FEEDBACK-20261005`.
- **Motion:** one shared view swap for category switches (`b43a6922`); shared-element Collection work entry, search swaps, tablet character/artist motion (`3da5087f`); the whole case flies between shelf and work screen (`18814fe5`); toggle pop for likes/bookmarks/showcase (`11d4ede0`).
- **Launch splash:** the Lakomics mark covers the first Home load on PC and Android 12+ (8 s fail-safe, loading line after 3 s) (`3dd73981`).
- **Assets:** sectioned 보기 menu; series, group and character folders gain 종류/정렬/비율 (`7df25047`); image-first info panel and series/character folders using the shared asset pieces (focus/select, dock, viewer, selection bar, in-place updates) (`ad8ddaeb`); no stale character grid and steady 미분류/전체 switch (`e643ec64`); video hover preview survives the heart and no first-frame flash on scrub (`28f87a52`, `e870308c`).
- **Tablet viewer videos:** only the video the viewer opened on autoplays; others wait for a tap (`e0364f31`).
- **Notes:** 섹션 추가 button, count at the bottom, no caret pinning on PC (`789aa8c3`); dropping files on a PC note inserts their paths (`19ef652e`, option (b) decided by the user 2026-10-05).
- **Manga:** sidebar starts closed with a clearer toggle and sliding width (`6abacd47`); shared reader control bar on PC, right-to-left default with a one-time migration, wheel paging (`121d60be`); double-click a catalog work to read from page 1 (`f9fe6c60`; single-click delay follow-up open).
- **Catalog:** 북마크 sorts by 최근 추가순 on PC and tablet (`75f70dba`); server deployed by the user 2026-10-05 (backup `~/lakomics-deploy-bookmark-20261005` on the server). Home 중복 판본 counts the whole-catalog queue (`68406c27`).
- **Collections:** recorded case sounds with a Settings switch and the PC showcase on the library shelf (`4d261d66`), late clips trimmed (`cff73ddd`); switching type inside 쇼케이스 stays there, tablet showcase type tabs (`3b3b2e8b`); game spines name the developer (`a2307324`); connect a hand-made game to IGDB (`53846561`).
- **AV:** StashDB is the default performer photo, picker photos no longer overlap (`adbdcb8c`); spine lines sit on the printed seams (`9aca7944`).
- **Other fixes:** promoting an incoming duplicate declares its folder (`288c5e87`); the artist is filled from the x.com post URL on save (`62e21814`); the PC tablet row describes file transfer, not sync (`dfac2a9d`); NL search release bundle and one-syllable queries (`9de785a2`, `d9a4d766`).
- **Performance:** PC folder switches and first Home load (`c0e41223`, `2eef344c`, `288ae552`, `01e48a31`, `8431e063`, probe `a093aa3b`); figures and remaining measurements are in backlog `PERF-ALL-001`.

## Closure checkpoint — 2026-10-04 — NSFW running round

- **RUNNING-ROUND-20261003 — NSFW filtering and rollout:** closed by the user on 2026-10-04 (PC/server/tablet NSFW filtering, catalog masking under privacy mode or the filter, AUDIT-20261003 fixes, server deployment of 2026-10-03). Former record:

  > Status: `IN_PROGRESS` — user priority 2026-10-03. Finish shared PC/server/tablet NSFW filtering and mask catalog covers/pages under either privacy mode or the NSFW filter; integrate today's audit fixes, then deploy the server under the running round's authorization.
  > Committed HEAD does not establish completion of the concurrent changes or deployment. Retain the PC-before-server upload compatibility order from `001b7bd8`.

## Closure checkpoint — 2026-10-03 backlog reconciliation

Reconciled committed `main` at `adb00569` (full SHA `adb0056910169856969c83cc2bc922e9e79aa29b`). No concurrent worktree code, build/install, deployment, production-data write or Git write is included. These one-line records replace historical narration and obsolete source TODOs; an implementation record can close a slice while its parent ID retains a feature, authorization gate or acceptance check in the [active backlog](lakomics-backlog.md).

The user's 2026-10-03 order is running NSFW/privacy/audit/deployment round → measured performance → Collection authority slice 1/tablet creation → tablet Artist editing → the other retained items. VERIFY-only records are consolidated in the backlog's single ACCEPTANCE section; no new acceptance is inferred from source, release version or passing tests. Prior user confirmations keep their recorded scope. Historical records below this checkpoint are unchanged and may describe earlier incomplete states.

### Done in committed source (acceptance remains in the backlog where specified)

- **USER-REQ-20260924 / USER-REQ-20260926B — delivered request slices:** mobile design, Notes/release captions and chat-style transfer are source-complete (`92db6f4d`, `7379d92e`, `595b7401`, `60d4e3a6`); retained authority/creation work stays open.
- **HOME-DASH-001 / USER-REQ-20260927 — Home and requested PC surfaces:** dashboard, artist grid, review speed, AV detail/portraits, calendar and titles implemented (`532b7cc0`, `21b5aea1`, `b5c4eafa`, `60d4e3a6`, `48c8d2c8`); calendar stays PC-sourced.
- **TABLET-PARITY-001 — delivered parity slices:** Home/calendar/Collections/shared controls/Asset port (`c60e57f9`, `c552ff7d`, `ea8e72e0`, `d997b208`); recorded 0.8.85 user confirmation covers the Asset port, not the residual edit/server work.
- **AUTO-TAG-001 — PC import/review/registration:** PixAI import, veto/recommendation review, new-character register/merge/ignore/postpone and style inbox implemented (`b00f3bfe`, `532b7cc0`, `e8e34e5e`, `e88c21ff`); production approval and nightly export configuration remain distinct.
- **AUTO-TAG-001 — automatic configured inbox import:** workload scheduler polls the machine-local SQLite inbox (`e88c21ff`, `workload.rs`); remove the stale blanket claim that app import is manual-only; `.npz` export into that inbox is not proven here.
- **AUTO-TAG-001 — tagger trials:** PixAI v1/canary findings and stopped Camie trial are historical (`b00f3bfe`, existing 2026-09-30 research record); user 2026-09-27 chose nightly Linux tagging, quarterly model checks before switching, and explicit production apply.
- **ARTIST-SUGGEST-001 — implemented chosen design:** user 2026-09-28 selected A grouped artists + C inspector + D reposter flag; explicit assignment/dismissal only (`e88c21ff`), [mockups](../prototypes/artist-style-suggest-20260928/index.html); acceptance stays open.
- **TABLET-FEEDBACK-20260928 — first feedback fixes:** sort/filter feedback, memo status/caret, remount appearance, character-thumbnail keys, Showcase and source opening (`f9104c13`); subsequent shared ports `40da202d`, `bde76a5f`, `4731c0de`, `63908e13`, `c60e57f9` are implemented.
- **TABLET-FEEDBACK-20260928 — catalog request path:** cover priority/concurrency/observer reuse and hidden prewarm implemented (`8ba96f04`, `af8321ea`, `e85df550`); fresh cold-device measurements remain in PERF.
- **USER-FEEDBACK-20260928B — memo workflow:** full-area editor, no sidebar, caret/undo, sync-on-finish and plain-text sections (`60d4e3a6`, `60d1429d`, `86f1b2d7`); tablet bottom quick-add later removed (`7239381e`), current acceptance retained.
- **USER-FEEDBACK-20260928B — manga reader/sidebar/cleanup UI:** flicker fix, catalog A/detail B/reader C/local D, bookmark-derived frequent tags/artists and pins, local counts and selected vanished-folder records with verified backup (`298ae2ac`, `4962f9bf`, `bdbfbfd2`, `4542a6b9`, `02319ffd`, `af2fd1a4`); user accepted A–D 2026-09-29, production cleanup itself remains separately gated.
- **USER-FEEDBACK-20260928B — catalog automatic edition confirmation:** confident pairs auto-merge, uncertain pairs stay for review, decisions are durable and mobile can veto/undo (`3c788435`, `catalog_duplicate_sync.rs`); user 2026-09-28 required certainty, logging and undo; removed the obsolete automatic-confirmation TODO.
- **USER-FEEDBACK-20260928B — Asset redesign:** gallery/inspector, focus/selection, album mosaic, artist filtering/search, character picker/drop target and viewer/folder surfaces implemented (`ff4887e8`, `57cb571c`, `bb768b59`, `d44edc0c`); source design links remain in the 2026-09-30 archive.
- **USER-FEEDBACK-20260928B — Home designs/data:** PC Home D/E, tablet A, scroll layout, related series and performer favourites implemented (`60d4e3a6`, `3a82a445`, `1d6f4e2e`, `8fa77090`); residual AV routing/feed/tablet data remains open.
- **USER-FEEDBACK-20260928B — Collections design round:** user 2026-09-29 chose ownership C2 and rejected release design E for dense ledger G (`16a45c87`, `c552ff7d`); case/shelf and merged immersive screen implemented (`e7186580`, `4296bafa`, `e658ea56`, `615c32cd`), [list/detail](../archive/prototypes/pc-collections-20260929/), [merged screen](../archive/prototypes/pc-collection-viewer-20260930/).
- **USER-FEEDBACK-20260928B — AV rotation:** PC free case rotation and tablet shared touch case implemented (`57cb571c`, `c552ff7d`); device acceptance remains.
- **USER-FEEDBACK-20260928B — browser preview:** dev-only fake-data gateway / `dev:preview` implemented (`57cb571c`); no production library or release-build use.
- **USER-FEEDBACK-20260928B — shared UI audit/foundation:** role/control/CSS-order fixes, SectionLabel/Badge/EmptyState/skeletons/Settings rows and edge-stripe removal implemented (`ba73e69c`, `8b81f859`, `40da202d`, `bde76a5f`, `4731c0de`); GalleryTile preview remains unverified.
- **USER-FEEDBACK-20260928B — Settings A:** chosen PC design and shared rows/removals implemented (`60d4e3a6`), [prototype](../archive/prototypes/settings-remake-20260929/); current native acceptance retained.
- **USER-FEEDBACK-20260928B — lightweight video notice:** user's 2026-09-29 choice was visibility rather than preparing posters while restricted; pending tiles and app indicate the hold (`298ae2ac`, `9da06cee`); no new preparation-policy TODO.
- **USER-FEEDBACK-20260928B — release calendar:** chosen A captions/day groups/spacing/bookmarks/top row/cache implemented (`595b7401`, `d83a2453`, `48c8d2c8`); calendar now retains the past seven local days (`d983ddd6`); deferred late covers stay open.
- **USER-FEEDBACK-20260928B — PC motion:** accepted ABAD+ABAB motion, first-load appearance, viewer zoom/centred strip and shelf timing implemented (`297891ea`, `97edc2c9`); later bar/strip/transition corrections `24fe26b7`, `dc87766a`, `b8a60a3b`, `aec0cb82`; device acceptance is not claimed.
- **PC-RELEASE-FEEDBACK-20260929 — release-confirmed slices:** items 1–3 and 6–13 source fixes in `d83a2453` and the recorded user's 2026-09-29 release check; items 4–5 remain acceptance-only (`d44edc0c`).
- **SECTION-BAR-20261001 — committed revision:** scroll-away PC bar, hover drop and tablet bounce fix are committed (`cc85d8ab`, `513581fa`, `00a2e8b3`), no longer uncommitted; user 2026-10-01 retained click toggle/shade and rejected direction auto-hide/title-bar merger; responsive/touch acceptance retained.
- **COLLECTION-SHORTCUTS-20261001 — overlays:** user-chosen shortcuts, bottom overlay, dismissal/Back stack and list restoration implemented (`cc85d8ab`), [spec](../prototypes/collection-shortcuts-20261001/README.md); later one-row placement `97edc2c9` is current.
- **TABLET-FEEDBACK-20261001 — stable Collections scale:** remaining pages fetch after page one (`cc85d8ab`); scrubber B implemented in `c4d1819e`; recorded 0.8.89 install is not acceptance of the later scale fix.
- **ASSET-TOC-20261001 — phase 1:** server opt-in counts/cursors/local months and tablet assets/folders/albums (`77b35a86`, `114bc018`, `ae87efcc`), deployed and user device-accepted 2026-10-01 night as already recorded.
- **ASSET-TOC-20261001 — phase 2:** artist/character dated TOC, server routes and sort-race fixes implemented (`73d22496`); only native/device acceptance stays in the backlog.
- **HOME-OPT-001 — findings 1–8:** tablet shelf overflow (`8fa77090`), failure/retry states, partial overview, reserved heights/count readiness, local midnight clock, privacy reply guard and offline/error distinction are fixed in the recorded 2026-09-30 source batch (`7f3144f6`; Home follow-ups `71855626`, `c9bc474b`); measurements/test debt/acceptance retained.
- **HOME-OPT-001 — WebView memory investigation and guards:** recorded 2026-09-28 device memory peaks/reclamation, user chose only bug-like guards (no >24 MP neighbour prefetch, remove redundant reader layer; source checkpoint `c60e57f9`); broader decoded-pixel/preload/virtualisation/trim ideas remain parked, not active work.
- **PC-DECLUTTER-001 — stages C/A, Artist and Home:** quiet chrome/navigation/status/settings and focused surfaces implemented (`cc620e79`, `57a4fa85`, `532b7cc0`, `60d4e3a6`), [concepts](../archive/prototypes/pc-declutter-20260924/); Windows acceptance remains.
- **PC-REVIEW-001 — original high/follow-up fixes:** source changes committed (`233cb609`, `24058df6`, `7326f48d`, `17c10b72`): relation re-baseline, skipped exclusions, read-only vault recovery index, restore guard, off-UI-thread open/trash/credentials, focus-event removal, safe leftovers/credentials/tokens; residual edges remain unverified.
- **PC-REVIEW-001 — in-flight artwork cleanup:** preparation/registration race serialized (`af2fd1a4`); remove the stale source-fix request, retain broader purge/recovery review and platform acceptance.
- **TRANSFER-REVIEW-001 — implemented transfer bounds/recovery:** identity, foreground retries/crash-safe receive, bind recheck, withdrawal paging and thumbnail revision (`5b7c5c2`, `8443890c`, `f4a5672`, `4209a38`); signed upload length, inbox cursors, chunked ZIP cap and resumed orphan sweep (`0c2b7118`); live R2 acceptance retained.
- **SERVER-REVIEW-20260924 — already-fixed judgments:** stable trash order/review checks/media tickets (`39d9ed02`); long legacy memo expected value and auth-before-validation (`67e0cd97`, items 5/9); shared-token lifecycle commands were design-compatible, not an implementation defect.
- **PERF-ALL-001 — previous benchmark batches:** connectivity callbacks, one-request Library pages, R2 video, album join, request reductions, lightweight gates and migrations 0114/0115 are source-complete (`3022e938`, `bf40389b`, `1d6f4e2e`, `48c8d2c8` and existing 2026-09-30 checkpoint); no new acceptance implied.
- **Future-work notes — mobile multi-select:** album membership available (`c60e57f9`), multi-selection classification implemented with bounded per-asset intents/progress/failure retention (`f027836c`, `0b3e401d`); true server batch operations remain in TABLET-PARITY-001.
- **Future-work notes — accepted release/rediscovery flows:** in-app release notifications/ledger (`f94dcc77`, `16a45c87`), mobile edition review (`3c788435`) and Home artist rediscovery (`232ff680`, `532b7cc0`) already delivered; removed duplicate historical recommendations.
- **Future-work notes — extension polish/GIF/navigation:** recorded user confirmations 2026-09-23/24 for `EXT-011`/`EXT-012` and animation/selection/X GIF scope; dark arc UI, navigation disposal and X animated-media implementation `c9f22bc1` (3.0.0.30) is preserved with the 2026-09-23 closure; local-prototype/test narration is historical, not renewed pending work.
- **Future-work notes — Film/TV polish:** `WORKS-001` user accepted 2026-09-26 after TMDB refresh (existing checkpoint; `21b5aea1` later AV/calendar slice); removed the duplicate candidate-list entry.
- **MOBILE-UX-001 — portrait/sidebar/viewer/dimensions:** implemented compact info/copy, icons/selection/frame/Back, availability refresh and optional dimension replication (`49e9f224`); source/deployed state were different at that checkpoint, later dimension rollout is recorded separately.
- **MOBILE-UX-001 — catalog preferences/search/Settings/typography:** source/deployment/0.6.4–0.6.5 installation checkpoints recorded (`a0782486`); categories OR, exact hidden tags, phrase aliases and compact settings/sidebar with reserved long-title area; exhaustive touch acceptance stays open.
- **MOBILE-UX-001 — media worker and metadata repair:** bounded GIF/video posters/dimensions/duration and historical metadata fill/0.6.6 delivery (`1a8ede19`, existing 2026-09-20 rollout record); recorded zero missing dimensions/durations, byte-preserved originals and checked backups are historical evidence, not a rerun.
- **MOBILE-UX-001 — thumbnail rollout/repair:** 17 images and four videos repaired in recorded 2026-09-19/20 operations (`49e9f224`, `1a8ede19`); user confirmed repaired/new thumbnails, remaining exact fresh-capture/poster interactions stay acceptance-only.
- **MOBILE-UX-001 — two video limit failures:** bounded decoder memory/time and retry classification fixed, two jobs repaired (`6c0fd5ce`, 2026-09-23 rollout record); repaired-item tablet rendering was not separately inspected.
- **MOBILE-UX-001 — media filters/hourly refresh:** poster-v2, live technical metadata overlay, duration/ratio/kind filters and durable hourly scheduler delivered (`1a8ede19`); `b5245df4` later refreshes recent view counts, `1f46e0c0` coalesces publication; old statements that scheduling/duplicate APIs/dimensions were absent are superseded.
- **CHAR-AUTO-007 — stages 1–4 source:** chronological evaluator/calibration/extraction, shadow scoring, review and per-series live switch exist (`9b72e87e`, `0c6b91b7`, `7f9d7bef`, `d8546dba`, `bc8770df`, `557b8467`, `c9e13eb1`, `f87a67f1`); stage numbering in the old narrative was stale, enablement/cases stay open.
- **COLLECTION-VIEW-20261001 — layout/proportions:** user's 2026-10-01 grid/shelf/bookcase decision, shelf default and ~8%-height depth committed (`cc85d8ab`, `57a23b5e`, `a1db36ef`), not uncommitted; later layout/no-flash fixes `f460bc8e`, `678cc422`; 30 px touch gap/acceptance retained.
- **Collections round — publication/records/providers:** 상태·기기/cover focus/people/portraits published (`0d6667a1`, `cd248fe1`, `4cc5b223`, `b9a592ec`, `ea8e72e0`, `d997b208`), tablet edits v3 (`4e4163a0`); controller-recorded 2026-10-01 deployments/0.8.89 install, LaunchBox 85 spines/platforms and 345 publications are historical, not fresh checks.
- **Collections round — stutter/windowing:** source fixes (`f2e04ed1`, `71bb6737`, `00a2e8b3`), user confirmed smoother PC 2026-10-01; later native test-library cover cost improved (`6d6c00e0`), residual first-open work stays in PERF.
- **LONG-001 — acquisition source:** LibreDMM/Wikidata chooser and code inbox/collector implemented (`67e0cd97`, `b9c4f89a`, `b00f3bfe`); user 2026-09-27 explicitly retains candidate choice/manual artwork, native/rollout status remains open.
- **PC-POLISH-20261002 / AUDIT-20261002 / AUDIT-20261002B — completed source:** mapped in existing 2026-10-02 checkpoint through `71855626`; remove repeated fix narration, retain only PERF, native notifications and consolidated acceptance/album-grant limit.
- **PERF-20261002 — render/kit fixes:** scroll/refetch tile renders, memo commits/saves, idle commits and startup render reduced; native click/settle and token kit corrections implemented (`7db78e24`); missing native Notes/hidden-idle scenarios remain explicit.
- **PERF-20261002 — thumbnail contract:** immutable server/tool and PC upload path implemented (`d8996552`, `4023d37a`), recorded pilot 25/full-run start 2026-10-02; completion and 14-day deletion are not claimed.
- **PERF-20261002 — fan/startup/background work:** backup-wide verification and S36 catch-up reopen removed, quieter idle/publication/LaunchBox ticks (`06b063ff`, `fcc1edac`, `c60dc0a6`); recorded 16-minute release CPU 21% → 3.4%, Tctl 56.5 → 49°C; residual idle cost stays open.
- **PERF-20261002 — backup retention:** newest-three pre-migration policy (`af097687`); user's approved cleanup recorded 2026-10-03 removed 15 snapshots, 24 → 11 GB; no cleanup rerun in reconciliation.
- **PERF-20261002 — server S1–S3/P0:** asset×asset feed (`4dd26743`), plans/read budget/draining/shutdown/tickets/timeouts, bounded HTML cache, duplicate-index race, capture deadlines/reclaim and temp journals (`61eb4850`) source-fixed; stricter remaining shutdown/storage findings remain exactly in AUDIT-20261003.
- **PERF-20261002 — server P2:** coalesced catalog publication/views-only throttle (`1f46e0c0`); page-level Collection queries, suggestion caches, conditional tag recount, finished refresh-job retention, streamed ledger comparison and capture-inbox reclaim (`5c1b80d7`); personal-edit/noop/refresh-receipt retention is not closed.
- **EXTERNAL-REFS-20261002 — measured thumbnail lever:** resize 13.6% did not justify fast_image_resize; existing-binding static WebP decode delivered 43.4 → 31.0 ms median, byte/pixel match 300/300 (`59c95ff0`); untested external references remain optional.
- **PC-UI-001 — source items 1–11 and docs:** settings/S36 cache/TV/catalog/series consistency (`3cd97057`), selection/date/genre/caption conventions (`87e87e93`, `81c9ac53`); 2026-09-26 documentation migration recorded in existing archive; only specified native/preview checks remain.
- **ARTIST-001 — hub:** source-fill preview/apply, conservative merge, pins/hide/names and PC-owned links (`57a4fa85`, `532b7cc0`, `b5c4eafa`); read surfaces implemented, tablet edits/native acceptance remain open.

- **VAULT-ENC-001 — encrypted-vault stages:** crypto format/key wrapping/chunked reads/index, create/unlock/import, encrypted thumbnails and add/export/trash/video implemented (`cc917f65`); Linux user acceptance recorded 2026-09-24/26, Windows and any original-audit survivors retained for recheck.
- **STATS-001 — inventory/activity source:** statistics panel and collection-open recording implemented (`7c72e41a`); native acceptance and unresolved metric definitions retained, no timestamp-derived activity claim.

### Dropped or superseded by recorded decisions

- **USER-REQ-20260926B — tablet character creation:** dropped, user 2026-09-27 chose PC-only character management; Collection creation remains open.
- **AUTO-TAG-001 — tablet tagger recommendations/veto/registration:** dropped, user 2026-09-27 PC-only classification decision; no tablet/server inference scope revived.
- **TABLET-PARITY-001 / USER-FEEDBACK-20260928B — multi-select character assignment:** dropped, user 2026-09-29 kept deep classification on PC; individual viewer editors and album/classification selection remain.
- **USER-FEEDBACK-20260928B — Home/local media resume:** dropped, user 2026-09-30 no-resume decision; local manga starts page 1 and library video 0:00, 0114 tables unused; online catalog progress has its separate manga contract.
- **USER-FEEDBACK-20260928B — old animation-free tab decision:** superseded by the user-accepted motion decision recorded 2026-10-02 (`297891ea`), implemented 2026-10-03 (`97edc2c9`); current first-load/tab effects and acceptance replace a new design-decision TODO.
- **COLLECTION-SHORTCUTS-20261001 — second shortcut row:** superseded, user's one-row revision recorded 2026-10-02 (`297891ea`), implemented 2026-10-03 (`97edc2c9`); preserve overlay behaviour and current acceptance, not the old placement.
- **ASSET-TOC-20261001 — revisit/trash phase 2 and catalog phase 3:** dropped, user 2026-10-02 reads manga once and does not scrub far in catalog; artist/character source and acceptance remain separate.
- **MOBILE-UX-001 / Future-work notes — actual 3D model viewer:** dropped/closed, user 2026-09-24 said current physical-cover 3D is enough; do not retain model-file/GLB/glTF investigation as active.
- **MOBILE-UX-001 — three-column root cards:** recorded as dropped by this 2026-10-03 reconciliation; original decision date not recorded; keep current shared PC/tablet presentation.
- **Future-work notes — on-device Asset duplicate discovery:** dropped, user 2026-09-27; reviewing PC-discovered candidates stays supported, not a request to port discovery.
- **Future-work recommendations — extra general worker/edit/delete foundations:** superseded by user closures of CLOUD-WORK-001, MOBILE-WRITE-002 and MOBILE-003 on 2026-09-26; remaining specific parity/ownership gaps stay separately scoped.
<a id="char-auto-009--person-crop-quality-and-main-character-focus"></a>
- **CHAR-AUTO-009 — alternative crops/main-character-only:** dropped, user 2026-09-23 kept measured best P0 policy (34.6% recall at ~3% FP); alternatives were worse. Concrete future crop mistakes may reopen bounded work, not the old rejected rule.
<a id="char-auto-003--cluster-based-character-candidate-research"></a>
- **CHAR-AUTO-003 — candidate-cluster product/review UI:** dropped, user 2026-09-26 said stop after shadow report (`be4c5e1c`), no review screen; retained tool may inform future multi-form work.
- **LONG-001 — DMM/FANZA affiliate acquisition:** dropped, user 2026-09-27 chose LibreDMM because Korean geo/address requirements block affiliate registration; JavLibrary is browsing only.
- **ASSET-EAGLE-20261001 — thumbnail-size slider:** superseded by user's 2026-09-30 shared row-count decision (`615c32cd`); other held Eagle candidates remain.
- **PC-UI-001 item 12 — cropped TV backdrop:** dropped, recorded 2026-09-23 screenshot was scrolled, not a product defect; no backdrop fix owed.

## Closure checkpoint — 2026-10-02 — PC polish and audit fixes

Reconciled against `main` through `71855626` (task baseline `260bdc6b`); the concurrent Home/server follow-up committed during this reconciliation is included. This archives source implementation and historical audit findings, not native/device acceptance, a new release, deployment or production-data verification. Other uncommitted health/cleanup changes are excluded from closure claims. Remaining acceptance, performance work and deferred compatibility/features stay in the [active backlog](lakomics-backlog.md#pc-polish-20261002--remaining-polish-and-acceptance).

### PC-POLISH-20261002 — implemented items

The original item numbers are retained; item 5 (the measured performance pass) remains open. Current design rules are in [DESIGN.md](../../DESIGN.md), with the accepted [calm grid](../prototypes/assets-calm-20261002/README.md), [Home / More / Find](../prototypes/home-more-find-20261002/README.md) and [Notes / Ledger](../prototypes/notes-ledger-20261002/README.md) references.

| Item | Implemented scope | Commit references |
| --- | --- | --- |
| 1 | Shared PC/tablet list scrubber; PC Asset labels use loaded tiles, without a full PC month TOC. | `b29bd44e`; local-date month fix `9079611b` |
| 2 | Calm image-only Asset grid, quiet headings/sidebar and docked information panel; later removed hover select circles. | `62e90091`, `f901c437` |
| 3 | No square mark before any top-bar title. | `b29bd44e` |
| 4 | More opens beside the rail button; Find searches work/artist/note/folder names on PC and tablet. | `5b8b51c0`, `b1476723`, `628b6da3`; stale-result fix `d0e317c2` |
| 6 | Full-width PC Collections without the sidebar; shortcuts use the second section-bar row and existing views. | `f90942ec`, `45640138` |
| 7 | Manga sidebar hide/restore, remembered per area; catalog search stays available. | `b29bd44e` |
| 8 | Work-stage wheel/pinch zoom 0.6×–2.5×, reset through 정면으로; empty stage click closes a case. | `5b8b51c0`, `cc2ae107` |
| 9 | Quiet manga-cover and AV-jacket stage backdrops (option A); the earlier AV design choice is resolved. | `5b8b51c0` |
| 10 | Shared memo editor with 글 / 할 일, section editing/filter/copy/move/reorder, tablet-only 메모 작성 field; legacy checklists edit as task memos. Text-body compatibility and conflict copies remain; old Markdown is literal. | `b29bd44e`, `1f1b3ed6`, `f901c437`, `cc2ae107`; audit corrections `a18f782b`, `afc3fb4c`, `57b9b6e7` |
| 11 | Ledger budget, recurring cycles/trials/cancellation, price history, in-app reminders, wishlist and manual spending on both clients. Native notifications remain future work. | `8fc0bd1f`, `cb46bd2f`; audit corrections `eccb2ac4`, `afc3fb4c`, `57b9b6e7` |
| 12 | Attention-first Home; NEW since the last visit, two-week releases and anniversary assets; anniversary moved below 오늘 할 것 on both clients. Bookmarked catalog chapters are excluded. | `62e90091`, `f97599b3`, `6426fd99`, `c538c508`; audit corrections `afc3fb4c`, `9079611b`, `71855626` |
| 13 | Tablet name suggestions and tag chips, server filters/suggestions, and PC auto-tag publication (source schema v120). First publication/live use still needs acceptance. | `1dd5e2b7`, `a8d19545`, `116875b1`, `1c8e7d24` |

Related source work: heart = designated, undeletable 마음에 들어요 album (`45d4e4e1`), per-tile heart targeting (`9079611b`), and safe server designation/album-queue recovery (`260bdc6b`). Gallery selection/privacy and tablet list information sheet fixes are recorded in `6902ac36`.

Historical delivery records carried from the backlog: server tags/filters/suggestions deployed around 10:50 KST; memo/scrubber entered tablet 0.8.96, with ledger, calm grid, Home and tag chips in 0.8.97. These records do not establish that the later audit fixes are deployed or installed. Earlier manga slices 5–6 are in `4542a6b9` / `02319ffd`; the recorded 07:45 KST server rollout and PC/tablet 0.8.95 delivery leave cross-device pin acceptance open.

### AUDIT-20261002 — 31 findings addressed in source

Original static audit snapshot: `c538c508`, recorded by `99ce672b`. The symptoms and line references below are historical, not current navigation targets. Each source resolution is mapped to its fixing commit; the original audit was not runtime reproduction.

- **P0** Shared API token can obtain a PUT URL for an existing `library/{asset_id}/original` and overwrite the stored
  original (`server/lakomics-api/app.py:433–459`, `r2.py:39–55`): require publisher + no-overwrite condition. **Source fix:** `001b7bd8`.

- **P0** Notes store `rebaseList` replaces a whole item with the stale newer draft, dropping another device's merged text
  when the user toggles the same item during a save (`src/notes/store.ts:25–29,168–175`); also secret fields/ledger rows. **Source fix:** `001b7bd8`.

- **P0** Permanent delete can remove the original/thumbnails of an asset ingested with the same bytes right after the
  shared-file check (`src-tauri/src/library/trash.rs:300–304`, `ingestion.rs:838–848`): serialize with ingestion. **Source fix:** `af2fd1a4`.

- **P0** Work-artwork cleanup can delete another work's file prepared but not yet registered
  (`work_artwork.rs:566–595,680–682`, `collection_volume.rs:201–224`). **Source fix:** `af2fd1a4`.

- **P0** An unmounted Linux manga root (empty mount dir) makes every series a vanished-folder candidate; purge deletes
  their metadata (`manga_index.rs:300–306,240–259`): check volume/dir identity before purging. **Source fix:** `af2fd1a4`.

- **P0** Tablet privacy mode: manga spine double-tap opens the original cover viewer (`mobile-client/Collections.tsx:673,200`). **Source fix:** `6902ac36`.

- **P0** Tablet catalog reader ignores privacy mode (`mobile-client/CatalogReader.tsx:15,26`). **Source fix:** `6902ac36`.

- **P1** Legacy `/v1/assets` upsert can change a committed asset's path/kind/hash without authority state (`app.py:352–405`). **Source fix:** `eccb2ac4`.

- **P1** Ledger backup import re-ids notes but keeps month notes' `ledger` references (`library/notes.rs:753–758`). **Source fix:** `eccb2ac4`.

- **P1** A ledger conflict copy (over 300 entries) cannot be edited: saves require derived month ids (`notes.rs:1026–1033,
  908–914`; Android `NotesRepository.java:139`). **Source fix:** `eccb2ac4`.

- **P1** `info.txt` title/artist edits are skipped by the rescan early return (`manga.rs:293,299–329`). **Source fix:** `eccb2ac4`.

- **P1** Tablet keeps showing its own confirmed record edit after the PC changes it back (`mobile-client/useCollectionEdits.ts:67,120`). **Source fix:** `a18f782b`.

- **P1** An open PC work detail does not reload status/device changed on the tablet (`src/collections/work/useWorkRecord.ts:19`). **Source fix:** `d0e317c2`.

- **P1** A late MangaDex/Kakao refresh of work A lands on work B (`src/collections/CollectionOverlay.tsx:300,323`). **Source fix:** `d0e317c2`.

- **P1** Double-tapping another volume enlarges the previously shown one (`mobile-client/CollectionWork.tsx:211`). **Source fix:** `a18f782b`.

- **P1** Date-only release compares in UTC: on release day 00:00–08:59 KST it is still "upcoming" (`collection_volume.rs:287`). **Source fix:** `eccb2ac4`.

- **P1** PC viewer: returning A→B→A keeps B on screen (`src/shared/ui/StableImage.tsx:29`, `AssetViewer.tsx:349`). **Source fix:** `d0e317c2`.

- **P1** A late source-info save for asset A clears the draft being edited for B (`src/assets/AssetInfoPanel.tsx:141–143`). **Source fix:** `d0e317c2`.

- **P1** Tablet artist list mixes pages from two sort orders (`mobile-client/Artists.tsx:156–163`). **Source fix:** `73d22496`.

- **P1** Tablet artist 영상 filter shows an image fallback instead of an empty result (`mobile-client/Artists.tsx:166`). **Source fix:** `73d22496`.

- **P1** Tablet back gesture in the viewer's 분류 picker closes the whole viewer (`mobile-client/Viewer.tsx:104–109`). **Source fix:** `a18f782b`.

- **P1** Tablet back gesture on the memo section-delete dialog closes the note (`mobile-client/Notes.tsx:193–197`). **Source fix:** `a18f782b`.

- **P1** Escape used to cancel IME composition closes shared dialogs, e.g. the ledger editor (`src/shared/ui/Dialog.tsx:84–86`). **Source fix:** `d0e317c2`.

- **P2** 동기화 상태 복구 re-queues a running upload without the replication lock (`cloud/backfill.rs:168–179,873–881`). **Source fix:** `f0e7153a`.

- **P2** Automatic similarity analysis runs in lightweight mode (`similarity_review_sync.rs:334–336`, `similarity_scan.rs:170–204`). **Source fix:** `f0e7153a`.

- **P2** Windows: a case-only folder rename creates a duplicate manga series (`manga.rs:317–334,354–356`). **Source fix:** `eccb2ac4`.

- **P2** A failed manga thumbnail write leaves a file that later scans treat as valid (`manga.rs:339–347,451–458`). **Source fix:** `eccb2ac4`.

- **P2** Two concurrent uncached remote image requests share one `.bin.partial`, one fails with 502 (`remote_media.rs:126–134,172–180`). **Source fix:** `f0e7153a`.

- **P2** 찾기: Enter can run a result from the previous query while the deferred list catches up (`src/layout/CommandPalette.tsx:60–64,107–109`). **Source fix:** `d0e317c2`.

- **P2** Folder covers blank and reappear on a background refresh (`src/assets/AssetBrowser.tsx:142–158`; no-flash rule). **Source fix:** `d0e317c2`.

- **P2** Tablet transfer thumbnails (base64 JPEGs) accumulate without a cap (`mobile-client/useExchange.ts:37,53–58`). **Source fix:** `a18f782b`.

### AUDIT-20261002B — source fixes and retained finding history

Original static audit snapshot: `7b90c5ef`, recorded by `6b46e96d` as 28 findings (some bullets group several defects). The fixes are mapped below. Explicitly cleared creators and tablet Home unclassified navigation, still open at the task baseline `260bdc6b`, were addressed by `71855626` during reconciliation. Historical line references are retained for traceability.

- **P0** Tablet privacy: a character opened from 찾기 shows thumbnails (`mobile-client/CharacterBrowser.tsx:370` → Gallery without `privacy`). **Resolution:** `afc3fb4c`.

- **P0** Tablet ledger editor merges its stale snapshot over a synced change (price/history revert) (`mobile-client/NoteLedgerSheets.tsx:132`, `NoteLedger.tsx:53`). **Resolution:** `afc3fb4c`.

- **P0** Encrypted notes' section titles are written in plaintext to localStorage by the quick-add section memory (`mobile-client/Notes.tsx:42,49–52`). **Resolution:** `afc3fb4c`.

- **P0** Android document provider: a grant on one album lets another app open any document (`LibraryDocumentsProvider.java:109`). **Resolution:** `c523900b`.

- **P0** Collector: any HTTPS page at `/extension-pair#…` can re-pair the extension to an attacker server (`extension-list/src/pairing-bridge.js:72`, `api-client.js:75`). **Resolution:** `c523900b`.

- **P1** First likes-album creation race between PC (createAlbum) and tablet (ensureLikesAlbum) blocks PC album sync (`album.rs:124`, `album_authority.rs:886`, `album_reconciliation.rs:137`). **Resolution:** `260bdc6b`.

- **P1** Tablet heart toggles the fresh server value instead of the shown one (`mobile-client/useLikesAlbum.ts:39,50–55`, `Artists.tsx:188`). **Resolution:** `afc3fb4c`.

- **P1** A creator explicitly cleared on the PC is still matched via the server's old handle (`asset_filters.py:159–165`, `auto_tag_publication.rs:264–265`). **Resolution:** `71855626` (published null suppresses the legacy creator fallback).

- **P1** Ledger: a charge confirmed then moved to the next month counts twice (`src/notes/ledger/presentation.ts:7–10`); PC double-click confirm creates two entries (`LedgerView.tsx:94–100,205–207`); 안 사기로 함 items vanish with no restore (`LedgerContents.tsx:41`, `LedgerEditors.tsx:103`); skipped charges still show as upcoming/reminders (`presentation.ts:30–37`, `summary.ts:88–96`). **Resolution:** `57b9b6e7`.

- **P1** PC heart on an unselected tile changes the selected assets (`AssetBrowser.tsx:381–385`, `AssetGallery.tsx:439`). **Resolution:** `9079611b`.

- **P1** Memo: editing a task line in a mixed (글) note drops its `- [x]`; editing inside a code fence inserts `\#` (`memoModel.ts:12,77,84,90–97`). **Resolution:** `57b9b6e7`.

- **P1** Home: NEW items missed when the visit mark advances before data loads (`useHomeVisit.ts:19,29`, `homeAttention.ts:62`); tablet 미분류 row opens the last folder (`mobile-client/Home.tsx:192`, `App.tsx:689–694,865`); tablet owned game/movie release NEW path never fires (`Home.tsx:153–156`, `releaseStore.ts:67`). **Resolution:** NEW read handling: `9079611b`; owned releases: `afc3fb4c`; tablet unclassified navigation and successful-read gating on both clients: `71855626`.

- **P1** Android: classification-folder grants cannot open files (contains route not allowlisted) (`LibraryDocumentsProvider.java:105`, `NetworkPolicy.java:27`); exhausted transfer retries hide the manual retry (`ExchangeService.java:907`, `mobile-client/exchange.ts:119`). **Resolution:** `c523900b`.

- **P1** Collector profile queue: an old offline change overwrites a later saved one; a retry added during flush is lost; a late bootstrap from the old server overwrites the new one (`extension-list/src/profile-store.js:42,61,105,136,151,155`). **Resolution:** `c523900b`.

- **P2** A same-named album created right after migration 0121 makes the likes designation ambiguous (`album.rs:152–170`); price paste `10,000.00` saves 1,000,000 (`input.ts:19–23`); Tab-focused first tile ignores ↓/F/C (`AssetGallery.tsx:369–395,433`); scrubber month uses UTC (`scrubberModel.ts:37–40`); collector "saved" marks leak across servers (`save-client.js:169,252`). **Resolution:** Likes designation: `260bdc6b`; price input: `57b9b6e7`; keyboard focus and local months: `9079611b`; collector marks: `c523900b`.

### Documentation and measurement tooling checkpoint

- `b29bd44e` replaced the old checklist editor and Asset scrollbar with shared memo/scrubber modules; `813ba0fc` removed unused tablet NoteChecklist and other dead UI. The active source references now point to `src/notes/memo/` and `src/shared/ui/scrubber/`.
- `7b90c5ef` removed the unused `/v1/extension-backup` server routes. The active collector remains `extension-list/`; no replacement backup endpoint is implied.
- `888f528c` supplied the [native kit](../../_tools/app/scripts/native-check/README.md#one-command-per-kit), [PC render kit](../../_tools/app/scripts/perf/README.md), [tablet/device kit](../../android/tools/PERFORMANCE.md) and [local API kit](../../server/lakomics-api/tools/PERFORMANCE.md). Tooling completion is not completion of PC-POLISH item 5 or PERF-ALL-001; measurements and supported platform acceptance remain open.
- Historical check reports: `001b7bd8` records server 1,730, cloud Rust 208 and Notes/App Vitest 296 passing; `eccb2ac4` records ledger/manga/release, server and Android model checks; `f0e7153a` records Rust 2,219 passed / 53 ignored; `c523900b` records Android provider/network/transfer and collector checks; `9079611b` records PC 2,100 passed / 19 skipped, tablet 1,176 passed and both TypeScript checks; `260bdc6b` records Rust 2,228 passed / 53 ignored; `71855626` records server suite success, PC Home/App 160 passing and tablet Home/gallery test success. These are commit-reported results, not reruns in this documentation batch or evidence of native/device acceptance.
- Upload hardening in `001b7bd8` has a compatibility-sensitive delivery order: PC release before server rollout. This checkpoint does not authorize or claim either delivery.

## Closure checkpoint — 2026-09-30 — Design foundation, Home/Settings/calendar redesigns and the 에셋 round

This checkpoint reconciles the 2026-09-28–30 source and history through `c60e57f9` on `main`. The source migration set now reaches `0115` (`0110`–`0115`); the production Linux library's applied version remains v109 only as recorded by the earlier checkpoint and commit history. This records implementation and the supplied device/release evidence; it does not imply a new production migration, deployment or release build.

### Design foundation and shared presentation

- **Foundation and shared controls.** Pretendard, role tokens, spacing/type/radius rules, shared controls, floating surfaces, date/number formatters, `SectionLabel`, cover `Badge`, `EmptyState`, segment motion and no-flash rules landed in `ed382c75`, `45ef7354`, `8b81f859`, `ba73e69c`, `34094c31` and `d44edc0c`. The ratchet/source checks are present; Android 0.8.74–0.8.77 were installed and checked on the tablet in the corresponding commit records. The design system's GalleryTile preview still shows the old selection look and remains open in the backlog.
- **Shared client rules.** PC remains canonical, with tablet CSS order, type roles and control sizes aligned in `ba73e69c` and later shared-component ports. This is source/device evidence for the recorded screens, not a blanket native acceptance claim for every screen.

### Home, Settings, calendar and notes redesigns

- **PC Home and Settings.** Home D, Settings A, full-screen Notes, the 에셋 root navigation and calendar A shipped in `60d4e3a6`; Home E with one centre/right scroll, 이어 보기, 이어지는 시리즈 and 즐겨찾는 배우 shipped in `3a82a445`. The source path is implemented. Current native PC acceptance is not recorded for the post-round source; the last PC release binary predates later fixes.
- **Tablet Home, Settings, Collections and calendar.** The decided Home A/D order, shared logic, shared components, calendar day groups/bookmarks and Collections section treatment shipped through `d3e1c6b5`, `8fa77090`, `a0dff198`, `39b0b075`, `40da202d`, `bde76a5f`, `4731c0de` and `63908e13`. Android 0.8.68–0.8.77 were installed and the corresponding Home, Collections, calendar, Settings and Notes surfaces were checked on the tablet in the commit records.
- **Home persistence and release data.** Migration `0114` and `1d6f4e2e` added manga/video resume positions, AV performer favourites and Home continuation rows. Migration `0115` and `48c8d2c8` bound calendar ports to their tracked platforms and aligned Home collection counts with the published rule. These are source/migration records; production application beyond the earlier v109 record is not claimed.
- **Feedback fixes.** `f9104c13` (Android 0.8.67) fixed the tablet memo preview, filter/sort feedback, mounted segment switching, character thumbnail keys, Showcase counts and source-link target. `4731c0de` brought the tablet memo card/list chrome to the shared PC treatment. `298ae2ac` kept the painted manga spread until the next spread decoded. These source changes are archived; any remaining real-use gaps stay in the backlog.

### Artist and automatic-tag source slices

- **Artist style suggestions.** `e88c21ff` added migrations `0110`–`0111`, the style-feature import/ranking path, PC grouped recommendations, assignment/dismissal and the `퍼온 계정` exclusion. Source implementation is proven by the current PC commands, gateway and Artist page; native/user acceptance is not recorded, so `ARTIST-SUGGEST-001` remains `VERIFY`.
- **Automatic-tag inbox.** `e88c21ff` also added the machine-local `auto-tags-latest.sqlite` / `artist-style-latest.sqlite` inbox, with optional tagger-review application. The source path is implemented; production import/apply authorization remains a backlog gate.
- **AV profile and collection data.** The same commit added migrations `0112`–`0113`, StashDB performer profile/portrait selection and manga volume-range/new-cover source paths. The remaining tablet publication and native checks remain in the backlog.

### 에셋 round

- **PC grid and viewer.** `ff4887e8` implemented grid A with the overlay info panel and shared shelf/panel components; `57cb571c` implemented plain-click focus, Ctrl/Shift selection and the selected mockup decisions; `bb768b59` implemented viewer B/C, the filmstrip, video surface and stable image transition; `d83a2453` implemented release feedback items 1–3 and 6–13; `d44edc0c` implemented folder D, 미분류/전체, the character folder and the series-scoped picker. The decided records remain at `docs/archive/prototypes/pc-assets-20260929/`, `docs/archive/prototypes/pc-folders-20260929/`, `docs/archive/prototypes/assets-nav-20260929/` and `docs/archive/prototypes/character-assign-20260929/`. Items 1–3 and 6–13 were checked by the user in the 2026-09-29 release build; items 4–5 are source-implemented but release-build acceptance is not recorded.
- **Tablet 에셋 port.** `c60e57f9` ports the 에셋 gallery, folder/character views, viewer, toolbar filters, filmstrip, info sheet/dock and long-press album selection. The selection look is shared through `ui-selectable-media` / `ui-selection-check` in `src/styles/controls.css`. Android 0.8.85 was installed on the tablet and confirmed by the user on 2026-09-30. This is user-recorded device evidence for the port, not release-build evidence; the last PC release binary was built before later source fixes.
- **Deferred by decision.** Tablet server support for subtree folder listing, shelf projection and batch album/folder moves; the tablet 작가 edit path/further 작가-tab port; the character edit-panel redesign; and late PC calendar covers remain deferred or open in the backlog. The user chose the next redesign order as 망가, then 컬렉션, with PC first and the tablet in the same round. Decided 망가 mockups A–D remain at `docs/archive/prototypes/pc-manga-20260929/`.

### Original backlog records (verbatim, as of `c60e57f9`)

Kept for the decisions and measurements behind the shipped work; wording such as "in progress", "uncommitted" or "awaiting the user's pick" reflects the time of writing, not the current state.

#### `AUTO-TAG-001` research and implementation notes

- PC phase 1 (in progress): 자동 태그 imported from the PixAI v0.9 backfill (user-triggered import; production import needs approval). Inspector: 주요 태그 row above 출처 = 추정 character only (score ≥ 0.85, no confirmed character; series from the name qualifier or a small map); full tags below 출처 grouped by kind (mockup 1B); sexual tags shown like others. Edit = remove/undo + add (2B). Search = Ctrl+K tag filters with include/exclude (3A). Korean labels only, English on hover (4). PC only; no server/tablet.
- Character signal: PixAI agrees with 89 % of manual confirmations and only 2 % of rejections (30 of 64 targets); 451 undecided candidates. Next: use as a second signal in character classification (agree → auto, disagree → review, PixAI-only → candidates) after checking a sample of the candidates.
- Newer taggers: wd-eva02 2026 canary trial done (92 % of manual confirmations on 46 targets, 2.8 % of rejections; table in the research note).
- 2026-09-27: the approved one-off Hugging Face Jobs run completed (own account, private bucket; PixAI v1.0 + canary over 8,899 library images and Prombot thumbnails for NAI). Trial matched local results; buckets were deleted. The active import/veto/recommendation path is committed below, but production apply still needs approval. New images are tagged on the laptop with v1.0 (user: < 100 images a day; low priority, one at a time, ~7.5 GB RAM).
- 2026-09-27 results: HF Jobs run done (≈ $1.5, buckets deleted; outputs in `~/.cache/lakomics-oss/hfjob/out/`). PixAI v1.0: series tag on 81 % of images, artist tag on 8 %; characters 90 % of manual confirmations, 1.7 % of rejections. Both taggers agreeing: 1.5 % of rejections, 438 new candidates. The user checked 20 automatic acceptances that both taggers reject (73 in total): 19 were wrong → "tagger veto".
- Implemented in `b00f3bfe` (2026-09-27): PixAI v1.0 import, canary scores, target → tag mapping, **tagger veto** and **tagger recommendations**; preview → apply remains explicitly gated. Production import/apply still needs the user's approval.
- `DROPPED` 2026-09-27 (user decision) — tablet tagger recommendations, vetoed pairs and character registration stay out of the tablet because character classification is PC-only.
- Implemented in `532b7cc0` (migration 0106; mockups `docs/archive/prototypes/new-character-suggest-20260927/`): **새 캐릭터 제안** for unregistered tagger characters with register, merge, ignore and postpone actions.
- Camie Tagger v2 trial 2026-09-27 (GPL-3.0, ONNX, Danbooru 2024; 2,167 decided images, CPU ≈ 1.4–2 s/image): knows 48 of 74 mapped target tags (missing most 2025 characters). On characters it knows it hits 35 % of manual confirmations vs 83 % for PixAI and canary, and 0 % of rejections (PixAI/canary 1.5 %). Too weak as a third voter; not adopted, run stopped. Scripts `~/.cache/lakomics-oss/camie/`.

#### `ARTIST-SUGGEST-001` evaluation and design

- 2026-09-28 re-evaluation (read-only, `~/.cache/lakomics-oss/kaloscope/scripts/evaluate2.py`): near-duplicates grouped by source post and the app's PDQ rule (min of whole/crop hashes ≤ 20); walk-forward by collected time. No plain threshold reaches 90 %; rule chosen: best-neighbour similarity ≥ 0.55 and a lead ≥ 0.05 over the second artist → about 85 % precision at 8 % coverage; 363 of 5,396 작가 미상 images get a suggestion (175 artists). User review of 40 random suggestions: 34 correct, 0 wrong, 6 unsure (5 were accounts reposting official art/screenshots) → add a "퍼온 계정 — 작가 아님" flag that removes an account from suggestion targets.
- Mockups: [artist-style-suggest-20260928](../prototypes/artist-style-suggest-20260928/index.html) — A grouped by suggested artist (recommended) vs B grid badges; C inspector box; D reposter flag. Decision 2026-09-28: A (grouped by suggested artist) + C + D.
- Goal: for 작가 미상 images (no creator key, no assignment), suggest "닮은 작가" from the artists already in the library, by art style; the user confirms (작가 지정) or dismisses. Never assign automatically.
- Model: [Kaloscope 2.0](https://huggingface.co/heathcliff01/Kaloscope2.0) (Apache-2.0, 2025-11, LSNet-XL 448 px, 39,260 Danbooru artists; PyTorch + timm, no ONNX file on the card). Local CPU ≈ 0.4 s/image; checkpoint 2.9 GB. Trial scripts and outputs outside the repo: `~/.cache/lakomics-oss/kaloscope/` (`scripts/infer.py`, `scripts/evaluate.py`, `out/preds.npz` = top-10 classes + 512-d feature per packed image).
- Trial 2026-09-27 (8,899 packed 1008 px copies; 3,503 images with a known artist, 2,148 artists, 260 with ≥ 3 images):
  - Direct Danbooru-name match is weak as a metric: top-1 name equals a library name for 5.6 % (25.6 % at confidence ≥ 0.5). This undercounts: library artists are X/pixiv handles and Danbooru names differ (tunoboku → horn_wood, ryosuketarou → takeuchi_ryousuke).
  - Style consistency: 68 of 260 artists have ≥ 60 % of their images on one top-1 class.
  - Library kNN on the model's feature (centred, cosine): nearest image is by the same artist for 65.9 % overall; similarity ≥ 0.6 → precision 86.9 % at 21.7 % coverage; ≥ 0.5 → 85.6 % at 46.8 %. Caveat: near-duplicate variants of one post are not excluded yet and may inflate these numbers.
  - Full run (5,396 images without an artist): 295 images have a known-artist neighbour at ≥ 0.6 (129 artists), 764 at ≥ 0.5 (303 artists); 84 are at ≥ 0.8, likely near-duplicates of attributed images (check before counting them as style matches). 154 get a top-1 Danbooru name (confidence ≥ 0.3) that matches a library artist name.
- Proposed design: store the feature per image (like the character caches, rebuilt by one backfill + daily new images); per unknown image rank artists by their best (or top-3 mean) neighbour similarity; show candidates above a calibrated threshold in the 작가 미상 view and on the image inspector ("닮은 작가: ○○ · 유사도"), grouped per suggested artist for bulk confirmation; dismissals are remembered. Optionally show the Danbooru name as a hint when its confidence is high.
- Before building: finish the full-library run, exclude near-duplicates (same post / PDQ match) from the evaluation, pick the threshold on walk-forward data, and check the false-suggestion rate on a sample the user reviews. Heavy runs go one at a time on the laptop (see PC load limits) or on a rented GPU.

#### `TABLET-FEEDBACK-20260928` requests as recorded

- **Bugs and polish (batch 1, after the scrubber lands):** sort/filter sheet flickers when it opens (에셋); thumbnail-size setting is not kept; filter chips keep a selected/pressed effect (remove it); 메모 shows "저장됨" while editing (hide it); Folder/Album switch looks like thumbnails reload; character folder thumbnails flicker (cache miss?); 쇼케이스 per-type counts do not update and the game view briefly shows every Showcase; bottom-bar tab switch shows the un-blurred background for a moment before the gradient applies; 출처 열기 should open the post (drop Twitter/X `/photo/N`); Home: "마법소녀를 동경해서" thumbnail refreshes on each Home visit while 신간 calendar covers stay (compare paths); 메모 editor puts the caret at the top when tapping text lower down; Catalog image request path optimisation.
- **Design (mockups first):** Home — remove 관심 marks from the release calendar, drop the "발매 예정" label, consistent text sizes, fewer words and more content, drop or fold 처리할 것, a transition animation when switching to Home; Collections — 신간/캘린더 blend into the page and replace that toggle-button style (used elsewhere too) (decided 2026-09-29: `docs/archive/prototypes/tablet-collections-20260929/` design A — per type 쇼케이스 → 소식 → list, both sections fold on tap; shared segmented control = ivory sliding slab with drag, `docs/archive/prototypes/segmented-20260929/` A); 신간 캘린더 bookmark mark placed outside the cover; 에셋 top level split into 분류 · 앨범 · 작가 (artist entry point on the tablet); artist list sort and edit on the tablet; 메모 gets a 피드백 kind (feedback and fix notes about the user's own apps). Replaced 2026-09-29 (user) by fixed heading lines + folding sections in ordinary notes (PC and tablet): `docs/archive/prototypes/note-fixed-headings-20260929/`.

#### `USER-FEEDBACK-20260928B` decisions for the shipped PC/tablet work

- **PC 에셋 (third batch, 2026-09-28):** sidebar top level = 전체 · 작가 · 앨범, and these three stay pinned at the top of the sidebar inside 작가 and 앨범; 앨범 laid out as a mosaic like the tablet, add/edit from the sidebar; 작가 tab hides "그 외 작가" and one-image artists, and 주요 작가 are searchable; hide character folders from the sidebar; after multi-selecting assets, the character picker groups smarter (same group together, sort by count instead of name); plain click must not start multi-select on the PC (only Ctrl/Shift-click does). Mockup 2026-09-29: `docs/archive/prototypes/assets-nav-20260929/` (P1–P3 PC, T1–T2 tablet). Decided 2026-09-29: the PC 작가 index also drops 숨긴 작가 and 퍼온 계정 (only search reaches them); tablet artist rename/hide need a tablet→PC edit path and wait. Implemented 2026-09-29 (uncommitted at the time); gap: removing the sidebar character rows also removed the only drop target for moving assets onto a character (App test skipped) — design a new drop target (e.g. the character picker or the Characters screen). Decided 2026-09-29 (user): no sidebar rows; design A of `docs/archive/prototypes/character-assign-20260929/` — selection bar 캐릭터 (C) opens a search popover (추천 from tagger guesses over the selection, 최근, series → group → character by count), one click assigns and moves into the series folder, notice with 열기. Undo was built and then removed the same day (user chose A): a read-only review found it could overwrite another device's folder change (the classification authority rebases conflicts), could not restore consumed tagger candidates, and its `Cleared` decision blocks later recommendations/S36 publication and breaks mobile decision provenance. A safe undo needs an authority-revision-conditional restore, candidate restoration and an explicit compensation decision kind — separate task (Sol xhigh + Astra review). Tablet side implemented 2026-09-29 (uncommitted, not on the device yet): 에셋 segments 분류 · 앨범 · 작가 on the shared segmented control; 작가 = inline search, sort sheet (최근 저장 · 장수 · 이름, remembered on the device), 3-column cards with a pin badge, pinned first; a card opens the artist detail and Back returns to 에셋 › 작가; Home 작가 전체 opens this segment. Tablet pin/rename/hide still wait for the tablet→PC edit path.
- **PC Home:** text minimised like the tablet design A (`docs/archive/prototypes/tablet-home-minimal-20260928/`). Decided 2026-09-29 from `docs/archive/prototypes/pc-home-minimal-20260929/` (layout D): index = two large memo blocks, 자산 현황, 상태 (전송 removed from Home); content = 캘린더 shelf, then 다시 보기 · 작가, right column AV 배우 + 검토 list. Scroll round 2026-09-29 (user: keep the sidebar scrolling, let the centre and AV column scroll down with more content; wanted 이어 보기, 이어지는 시리즈, AV 확장): mockups `docs/archive/prototypes/pc-home-scroll-20260929/` — E (recommended) centre + right column share one scroll, F full-width bands below the first screen, G independent column scroll for comparison; awaiting the user's pick. Data gaps: 이어 보기 needs new position storage (local manga reader and video player keep none; only online-catalog galleries have `remote_reading_progress`), 이어지는 시리즈 can reuse `koreanReleases` (release-watched Kakao manga only), favourite performers and AV release feeds do not exist yet. Suggested order: scroll structure + 이어지는 시리즈 first. Decided 2026-09-29 (user): 이어지는 시리즈 = volumes already released but not owned; the 캘린더 shelf keeps upcoming volumes. Data layer done the same day (migration 0114, user-approved): manga page and library-video position are recorded and resumed (vault and similarity-review players never record), `list_continue_items`, AV performer 즐겨찾기 toggle + `list_av_favorites`, `nextInSeriesRows` model. Home sections wait for the layout pick; AV 신작 needs a release feed that does not exist.
- **Tablet Home aligned to PC D:** mockups `docs/archive/prototypes/tablet-home-d-20260929/` — A (recommended) one scrolling column in PC D order (캘린더, 다시 보기 · 작가, AV 배우 · 검토, 메모, 자산 현황, then the PC scroll-round sections); B main + 256px side column. Awaiting the user's pick.
- **PC 에셋 main screen (decided 2026-09-29):** mockups `docs/archive/prototypes/pc-assets-20260929/`. Grid = A (count + kind segment + sort + layout in the toolbar, no per-tile time caption — artist · time on hover, one date-header style, one-line selection bar), inspector ordered artist → same post → characters/auto tags → source → file with app dates (9.29 07:20); **grid inspector opens as an overlay** (slides in, grid never reflows); viewer = B (immersive: position, artist, folder/date, actions, edge-wide previous/next, filmstrip, bars fade) and **the viewer's inspector pushes** (C); folder header = D (one horizontally scrolling shelf: characters → dashed suggestions → folders; 미분류/전체 이미지 as the shared segmented control with counts). Order agreed: foundation fixes → shared components → shared logic → this screen. The sidebar-bottom 보기 설정 is removed once its controls move to the toolbar (user, 2026-09-29).
- **에셋 round plan (user, 2026-09-29):** finish every PC 에셋 piece first — viewer B/C, then folder D + character folder (`docs/archive/prototypes/pc-folders-20260929/`) — and port the whole 에셋 area to the tablet in one pass at the end of the round, before 망가. Tablet-only needs noted while building on the PC (collect here): larger touch targets, portrait layout, viewer swipe instead of edge areas, shelf drag, picker as a sheet.
- **Tablet 에셋 port — added from device feedback (2026-09-30, not in the first port plan):** PC-like video player on the tablet; tablet top bar with 전체·이미지·영상 · 정렬 · 보기 like the PC toolbar (replacing the sliders sheet); 작가 tab alignment deferred by the user to its own design port later (search, sort position, cards differ from 분류/앨범 today). Planned items that needed rework: selection look (hidden under the image), filmstrip drag/smooth follow, 미분류/전체 flicker.
- **Shared-asset audit (2026-09-29, redesigned areas only):** root cause of tablet style traps — `mobile-client/main.tsx` loads screen CSS before `mobile.css` (tokens + controls), so equal-specificity screen rules lose; tablet body/title use PC sizes (15/20 vs 17/22); tablet re-defines `.ui-button`; 6+ section-label copies per client; hand-made NEW/count badges; tablet Settings still the old dialog; tablet edge stripes (bottom-nav top bar, character-folder hairline); loading text/spinners instead of skeletons. Logic: 20+ tablet copies of PC helpers; user-visible splits in D-day (PC calendar hides D-DAY, PC Home D-0, tablet 오늘/지난), released event line, Home ledger card (available vs spent), next-in-series rules, artist search/date/handle, notes card dates, collection credit/volume label. PC is canonical; fix PC first, then import on the tablet.
- **PC 설정 remake:** gather frequently used functions in one place, one type scale and form style, remove unused settings. Decided 2026-09-29 from `docs/archive/prototypes/settings-remake-20260929/` (design A): sections 자주 쓰는 것 · 화면 · 라이브러리 · 연결 · 카탈로그 · 보관함 · 고급 (정보 folded into 고급, extension settings merged into 연결), one-line rows with shared controls, explanations behind ⓘ, no settings search, opened from 더보기 as today. Removed from the UI (backend kept): S36 시험 채점 toggle (a "켜기" button appears beside the series warning when scoring is off), 캐릭터 누락 보완, 구버전 자료 가져오기, 카탈로그 수집 상세, 동기화 최근 실행 상세, 진행 중인 검사 중단 요청.
- **PC 발매 캘린더:** remove the anime/film release-type captions (일본 방영, 국내 상영 …) in the calendar view too (Home already dropped them); consistent spacing between icon badges and text. Done 2026-09-29 (captions removed, badge spacing). Redesign decided 2026-09-29 from `docs/archive/prototypes/release-calendar-20260929/` (design A): one top row (kind segmented control with counts, 관심 toggle + NEW, 갱신 time + 새로 고침), bookmark outside the cover on the date row, date + D-day like the Home shelf, unread events as NEW + one line with a ✓ confirm, month section labels.
- **Design rules — foundation done 2026-09-28:** `DESIGN.md` section 12 (PC + tablet: Pretendard, spacing 4–32, type roles, radius, colour roles, buttons/compact buttons/inputs/checkbox/round toggle/badges/segmented/tabs, icons, rows), role tokens in `tokens.css` + tablet overrides in `mobile.css`, opt-in shared classes in `src/styles/controls.css` (`ui-badge`, `ui-checkbox`, `ui-switch`, `ui-text-input`, `ui-field`, `ui-button--quiet`), and the ratchet test `src/styles/designFoundation.test.ts`. Next: apply it in the Home, Settings and calendar redesigns and migrate other screens one by one (tablet 17/13 text needs device checks); tablet memory follow-up: WebView renderer baseline grew 55 → ~170 MB over 1 h 45 min with one 704 MB spike (large image in the viewer?) — check viewer image release and WebView image-cache bounds (HOME-OPT-001).

#### `PC-RELEASE-FEEDBACK-20260929` items as recorded

Status 2026-09-29 night: 1–3 and 6–13 done and checked by the user in the release build; 4–5 wait for the character-folder design with folder D. Follow-ups done in the same round: segmented controls select on tap on the PC, calendar kind switch no longer slides its list, 에셋 filter chip row removed, 작가 hub (other artists row, 다시 고르기 rotates the hero, no X, +N badge, two-row paging, corner hover tools). Open: calendar covers still appear late on the PC (user deferred; session-only cache today — a disk cache is the likely fix if it matters on first open).

1. **정보 panel close animation:** the overlay pauses briefly, then disappears; it should slide/fade out in one continuous motion (`OverlayPanel` exit in the 에셋 grid).
2. **Sparse days waste space:** when many consecutive days hold one asset each, every day takes a full row. Bring back the earlier behaviour that packs consecutive dates side by side in one row (each keeps its own date label).
3. **Tile artist caption still shown:** the 에셋 grid still passes the artist caption (`useArtistCaptionLabel` in `AssetBrowser.tsx`); remove it so tiles show no source/artist at all (view-supplied notes such as the vault file name and picker "원본 없음" stay).
4. **Character folder assign dialog:** the character-assign picker opened inside a character folder still uses the old dialog; switch it to the current picker.
5. **Character choices limited to the series:** in a series' character folder, the character picker lists only that series' characters.
   Decided (user, 2026-09-29): the character folder screen has not been redesigned yet; mock it up together with folder D in the 에셋 round and solve items 4–5 inside that design rather than patching the old screen.
   Mockups: `docs/archive/prototypes/pc-folders-20260929/` (folder D refined, character folder, picker). Decided (user, 2026-09-29): 미분류 / 전체 replaces 하위 폴더 포함 (word 미분류 kept; not remembered, every folder opens on 미분류); character references live only in the edit panel; the picker lists the series' characters first and ends with a visible 모든 시리즈 row; no sidebar character list, the title breadcrumb is enough.
6. **Toolbar clean-up:** remove "5,918장 · 이 폴더만 436장" from the top bar, the count next to the folder name ("게임 5,918"), and the fault (게임 play) icon.
7. **"현재 분류만" by default:** showing only the current folder (no subfolders) is the default, with a toggle to include subfolders.
8. **전체 · 이미지 · 영상 switch:** keep the sliding indicator but switch content immediately on click (the content slide feels heavy, though it looks nice).
9. **비율 merged into 보기:** the aspect filter moves into the 보기 menu, with rectangle/square icons on the left of each option.
10. **PC 발매 캘린더 spacing:** the gap between the header and the 전체 · 게임 · 영화 · 애니 / 관심 bar feels cramped-yet-low; move the filter bar up and tighten the space around it and the first month label.
11. **PC 발매 캘린더 caching:** covers and data appear to reload every time the calendar opens; cache them so a revisit shows immediately.
12. **Artist page top bar breaks:** on an artist's 에셋 page the toolbar is overfull — the artist name truncates ("til83488 …"), the count truncates ("4…"), and "연속 보기" wraps onto two lines next to pin/edit, 전체 · 이미지 · 영상, 정렬, 비율, 보기, 상태. The artist accessories were never fitted into the new 에셋 toolbar; redesign the artist page header (identity and actions in the stats strip or the page head, not the toolbar) together with items 6 and 9. The tiles there also show the artist's own name (item 3).
13. **주요 작가 sorted by count:** the sidebar 주요 작가 list sorts by saved-image count, most first (today it is unordered by count, e.g. 48, 6, 10, 6, 27 …).

## Closure checkpoint — 2026-09-28 — Home, artist, release calendar and tablet parity

This checkpoint records implementation slices confirmed in the current `main` history. Native Windows acceptance, the next IGDB refetch and the remaining tablet AV/전송 gaps stay in the living backlog.

### Archived implementation slices

- **`MOBILE-008` — Catalog update requests and status.** The server refresh worker and Android request/status surface are present; the user reported it working on 2026-09-27. The later hourly refresh/view-count adjustment is `b5245df4`.
- **`USER-REQ-20260926` — 2026-09-26 request batch.** Full-tweet translation, Fault balance, the Collections type switch, keyboard-safe Notes editing, the video Range proxy and fast failed-address selection landed in `535bd1ba`, `b8517ee5`, `cd09e318`, `25dbcc0b` and `03639fcf`; the cold-start thumbnail warm-up is `0294b943`. The recorded tablet/live-X checks accepted this batch.
- **`NET-R2-001` resolution.** Native Range playback and bounded failed-address selection landed in `b8517ee5`, `cd09e318` and `25dbcc0b`; the user accepted the current media-delivery scope, with no Cloudflare change required.
- **`USER-REQ-20260926B` delivered slices.** The selected mobile release/type/connect/Notes designs shipped in `a3e48468`; PC Notes and release captions in `a83209cf`; and the chat-style 전송 timeline in `7379d92`. Tablet character creation was dropped by the user's 2026-09-27 PC-only character decision; tablet Collection creation remains active in the backlog.
- **`PC-CHAR-UI-20260927`.** The two character-folder bugs were fixed in `e8e34e5e`; persisted manual folder order, migration 0103 and scoped move tests shipped in `b00f3bfe`. Small casts remain user-organized as a manual-only 기타 character inside the group; no group-linked ordinary folder was added.
- **`TEST-BASELINE-20260926`.** The full Rust, desktop, mobile, server and collector baseline was green in `699d0e45`; the documented heavy-load Catalog flakiness remains a test note, not an open product item.
- **NovelAI cross-reference.** The NovelAI items from the 2026-09-26 batch remain in `nai_frontend/docs/BACKLOG.md` under `NAI-009`.
- **`MOBILE-DESIGN-001`.** The portrait layout pass, scroll tile arrival and related mobile chrome shipped through `85aa109b` and `04042d15`; the user accepted the current tablet direction. Later Home parity is recorded below.

### Artist and Home delivery

- **`ARTIST-001` phase 1.** The PC-authoritative Artist hub replaced Revisit in `57a4fa85`, including user names, pins/hide, source assignments, source-fill preview/apply and merge suggestions. The mosaic/grid extension and Home artist integration shipped in `532b7cc0` and `b5c4eafa`. `ARTIST-SUGGEST-001` remains separate and unimplemented.
- **`HOME-DASH-001` delivered slices.** Tablet information Home and the library summary shipped in `54e835ca`, `232ff680` and `7acd7131`; PC Home B and its publisher-backed data shipped in `e8ff919d`, `532b7cc0`, `21b5aea1` and `b5c4eafa`. The current PC Home includes index tiles, a scrolling 발매 예정 shelf, `1년 전 오늘`, `오늘의 작가`, AV pick, asset totals, memos and connection/status surfaces.
- **Home character and source-scope decisions.** Home review counts split by series/character in `b2d178fd`, `14240a8c`, `c7efc4cc`, `c9b4f1d2` and `31408ba9`; the broad-folder recognition rule is a retained setting with default off in `bf40389b` and `84d532ce`. The tablet keeps character review PC-only by the 2026-09-27 decision.
- **`USER-REQ-20260927` delivered PC slices.** PC Home, artist grid, fast tagger review and 새 캐릭터 제안 shipped in `532b7cc0`; AV detail, performer page/portraits, TV anime calendar and Home publishers in `21b5aea1`; server anime/AV publication in `77c15338`; and the later calendar/Home corrections in `d7eaa909` and `b5c4eafa`. Native PC acceptance remains a backlog verification item.
- **Collector slice.** The X 새 게시물 placement and AV product-code search/컬렉션에 보내기 flow shipped in `b9c4f89a`; AV lookup server support is `67e0cd97` and PC chooser/migration support is `b00f3bfe`. Deployment and native acceptance remain under `LONG-001`.

### 2026-09-28 release/calendar, notes and parity corrections

- **Release calendar (`d7eaa909`).** IGDB `YYYYMMDD`/`YYYYMM` dates are parsed instead of dropped; want-to-play requires at least 30 hypes on every platform; ports are headlined by their in-window date and marked 이식; bare-year titles are grouped last and kept off Home; platform brand icon chips were added; Settings › 연결 has 지금 새로 받기 with no limits. The next refetch must still verify the dated game case.
- **PC Home and window state.** `b5c4eafa` added index 자산 현황/메모/전송 tiles, moved 연결 into the status panel, added the scrolling shelf and 다시 보기 blocks, and makes the AV daily pick prefer performers with portraits. `6c8fd894` remembers size and maximized state. The Home title is date-only.
- **Notes and Catalog presentation.** `c6ff1373` added concealed note listing, plain-text checklist conversion, the 300 px note-card cap, no-wrap ledger month rows, detail-dialog catalog editions and cover hover overlay. `dcdf9210` (deployed 2026-09-28) and `040c04cd` carry the optional `port` flag through the PC publisher; stage suite 1623 was reported OK.
- **Tablet 0.8.60/0.8.61.** `304a9d65` and `29a618b5` installed hidden Notes, the checklist fix, catalog/platform presentation, 이식 badges, one-screen Home and two-column 오늘의 AV 배우. Tablet performer portraits are not published yet; that gap stays open.
- **Mobile design decisions.** The archived portrait pass used the approved logo/top-bar, three-column Library root, compact viewer actions, neutral Catalog filter, 60 px bottom navigation and whole-card arrival rules; current device acceptance is recorded separately from the source implementation.
- **Operational record.** The production library was migrated to v109 with the recorded pre-migration backup, and PC publishing for upcoming titles, AV pick, artists and the AV replica was live at the 2026-09-28 checkpoint. The release calendar remains PC-sourced by decision. The Luna-first server port-flag and tablet tests/Home badge tasks passed on the first attempt; this is source/task evidence, not a substitute for Windows or native acceptance.

## PC design reference history (moved 2026-09-26, PC-UI-001 documentation follow-up)

Verification logs and dated notes moved out of `docs/agents/pc-design-reference.md`. They record the state at their dates; current rules live in that reference.

- **Chrome 03b integration (`2d7bac2`, 2026-09-06).** Commit `2d7bac2` introduced the desktop archive UI/navigation chrome; same-day corrections refined labels, shell hints, selection, catalog controls, icon geometry and search placement. Evidence: TypeScript and focused React/Vitest coverage for shell, App, Asset toolbar, file ingestion, Manga/Online Catalog and shared menus; isolated Edge/Chromium fixture rendering at normal and narrow sizes; View Settings stayed inside the viewport without changing gallery width; Collection fixture search narrowed results. Not native production-library acceptance (file dialog, OS window, media protocol, active-library performance, every DPR/GPU path).
- **Paperback FINAL / case optimization (2026-09-06).** The final prototype was approved for application; renderer, virtual grids, appreciation strip and paged exhibition were integrated with no prototype artwork or fixture gateway shipped. TypeScript passed; the Collection suite passed 393 tests during integration and the affected 249-test subset after final changes; the native response helper passed 3 Rust tests. An isolated Edge 152 fixture with synthetic artwork showed 1,000-item lists keeping 28–42 card DOM nodes, one reusable WebGL book context, no live canvas per tile, and zero renders over two idle seconds; `drawGameCase.ts` was unchanged. The fixture covered 9/10/16/20-item exhibition boundaries, 800×640 and 1536×960, DPR 1.125/1.25/2, original-image fallback, context loss/restore, privacy unmount, previous/next volumes, Esc-to-opener focus and virtual-grid scroll/focus restoration; an 8px exhibition overflow and a frame/label overlap were fixed. The game-case jagged top edge was found at 154×231 CSS px, DPR 1.125, and visually improved at DPR 1.25. Native CORS/CSP was compiled/tested but not verified against the active library. The snapshot cache was memory-only at the time (limit 64 entries / ~24 MiB decoded); it later became the 256-entry / 64 MiB cache with IndexedDB persistence described in `works-viewer-design.md`.
- **Status/statistics additions (2026-09-06).** The rail then showed `동기화 문제 N` while failed queue items or direction-specific transport/metadata errors remained, opening Cloud Settings with public fixed messages only (PC-DECLUTTER-001 later moved it into the titlebar status center). Management gained `통계` with dense tables: inventory aggregates count normal Assets only, Collection totals all works, and metrics state scope, local-time basis and recorded-era limits. Collection opens are recorded once per uninterrupted detail session and never block viewing; v42 started Collection/daily telemetry without backfill (legacy Asset lifetime start is unknown); daily rows are bounded to 90 days with 30 shown. Storage inspection is opt-in, capped at 10,000 registered derivative paths, measures files outside the SQLite lock, shows partial/missing counts and labels original sizes as recorded sizes.
- **Manga ownership and release notifications (schema 41).** Schema 41 added ownership storage without inferring holdings or rewriting past notification states. The first UI had a toolbar unread inbox, a next-release-date line and a last-check/next-eligible line in the work sidebar; those were later replaced by the 신간 index row and omitted lines described in `lakomics-works-handoff-v2.md`.

## Closure checkpoint — 2026-09-26 evening — PERF-ALL batches, user acceptance and closed holds

Archived from the backlog on 2026-09-26 after the user's in-app checks (Windows still pending where noted) and the user's decision to close deferred items that are already covered or not needed.

### CLOUD-WORK-001 — Server-owned durable jobs with PC workers

Status: `CLOSED` 2026-09-26 (user) — not needed now; the current server/PC split covers the use cases.

The server should own what work is pending and what result is current, while heavy compute can stay on the PC. Generalize the durable lease/restart pattern already used by `mobile_catalog_refresh_jobs` instead of making the VPS perform every expensive task.

- Server owns job identity/state (`queued/running/completed/failed`), lease owner/expiry, retry state and accepted result revision.
- PC startup order for worker-backed domains: reconcile server changes -> preserve/flush local intents -> only then claim new work. A worker must not blindly calculate from a stale local snapshot.
- A job/result carries enough identity to prove what was analyzed: `asset_id`, content hash, input/entity revision, model version, reference-set version and relevant classifier/config version.
- Result commit is compare-and-set/fenced: if the canonical asset or relevant classification state changed after the job input was captured, reject the stale automatic result or retain it only as a non-authoritative suggestion.
- Manual/user-confirmed classification outranks automatic classification. A late model result must never silently overwrite a user decision made from mobile or another PC.
- Job/result submission is idempotent by stable job/operation ID. If a PC dies mid-job, the lease expires and another worker may retry; duplicate late completions must not apply twice.
- Multiple PCs may participate later, but only the current lease holder may commit ordinary work; recovery from an expired lease remains deterministic.
- Keep light network/provider jobs on the server where convenient, while CLIP/embedding, FFmpeg/video and other expensive processing can be leased to a capable PC.

Acceptance includes: PC-off queueing; mobile/manual edit while PC is off; stale result rejection after that edit; worker crash and lease recovery; lost response/idempotent resubmit; and two-PC contention without a double commit or manual-state overwrite.

### MOBILE-WRITE-002 — 서버 원천화 이후 모바일 편집 확대

Status: `CLOSED` 2026-09-26 (user) — mobile edits already cover the needed domains (bookmarks, albums, classification, personal edits, reviews, exclusions, bindings).

Once bookmark convergence is boring and reliable, expand mobile writes only where the interaction benefits from a tablet/phone. Reuse the same stable identity, expected-revision, durable intent, receipt and conflict model rather than adding ad-hoc endpoints.

Preferred early domains:
- ratings/favorites/showcase state;
- album membership and lightweight organization;
- character-classification confirm/correct actions;
- tags and small metadata edits where bulk desktop tooling is unnecessary;
- Collection/read-state style personal metadata where cross-device continuity matters.

Keep destructive global media deletion under `MOBILE-003`; do not use this item to bypass tombstone/grace/recovery requirements. Bulk filesystem reorganization, GPU work and large maintenance operations remain PC-oriented even though their committed shared results converge through the server.

Acceptance: a supported edit can be made with PC off, survives offline retry/response loss, becomes authoritative exactly once, and appears later on PC without a manual publish/sync step.

### MOBILE-003 — Safe global deletion / tombstone protocol

Status: `CLOSED` 2026-09-26 (user) — covered by Library Trash and the asset lifecycle authority; no separate tombstone protocol needed.
Risk: HIGH.

Global cross-device deletion remains intentionally deferred. Require tombstones, grace period, acknowledgement/reconciliation, explicit purge, conflict handling, and recovery before activation.

### DEPS-001 — Vitest 5

Status: `CLOSED` 2026-09-26 (user) — not needed.

Vitest 5 changes assertion types to `Assertion<R, T>`; jest-dom 7.0.1 still augments the old shape, so its matchers lose their types and the desktop `tsc` build (which type-checks tests) would fail. Runtime behaviour is unaffected. Our tests use none of the removed APIs; set `clearMocks: false` if call history across tests turns out to matter. Other dependencies were updated in range on 2026-09-23.

### CHAR-REVIEW-001 — Per-series S36 candidate review

Status: `DONE` — accepted in the app by the user 2026-09-26 (PC per-series scope). Mobile stays global.

The S36 candidate queue (자동 후보 + 추천 awaiting a judgment) is one list across all series. After stage C, the series header shows `후보 확인 · N`, but N is the global pending count (`character_shadow_review_page` summary), and the review opens the global list. Once S36 is enabled for more than one series, candidates from other series mix in.
- Native: let the shadow review page query accept an optional series scope, and return that series' pending counts (filter by the target character's series).
- PC: the series header count and the review opened from it use the series scope. A global entry (e.g. the status panel's 확인할 것 queue) can keep the all-series list.
- Mobile review of the same queue: check whether it should get the same filter and whether that touches the server path.

### PC-POLL-002 — Fold the remaining desktop pollers into the coordinated pass

Status: `DONE` — implemented 2026-09-26 (`d84f2a0` server heads + long-poll, `7d80251` desktop fold/watcher, review fixes `17c10b7`); accepted in the app by the user.

With the app idle for 15 minutes, these endpoints are still read about once a minute each, outside the shared status pass: `/v1/captures/pending` 18, `/v1/library/characters/review/decisions` 16, `/v1/library/characters/exclusions` 16, `/v1/library/similarity/review/decisions` 15, `/v1/collections/status` 15, `/v1/collections/personal-edits` 15 (~95 of 151 requests). Read them only when the shared status (or an ETag/cursor) says their domain moved, following `library/authority_pass.rs`; expected idle total under 50 per 15 minutes. Also find what wakes the fast interval every ~3 minutes while idle. Measure the same 15-minute window before/after.

### BIND-POLL-001 — Faster pickup of tablet connection requests

Status: `DONE` — the PC reads the bind log within ~1–2 s through the status long-poll (`7d80251`); accepted by the user 2026-09-26. The end-to-end "연결됨" still includes the collections publication debounce, now 5 s quiet / 60 s cap (`3a7a2eb`).

### WORKS-001 — Film / TV Works polish

Status: `DONE` — in-app check after `TMDB 새로고침` confirmed by the user 2026-09-26.

The Film/TV foundation is already implemented: TMDB Film/Series identity, posters/backdrops, season/episode structure, season posters and cached details exist. Do not restart that foundation.

Current remaining scope is deliberately small and Film-focused:
- clearer cast/director presentation;
- useful release-history / release-info presentation;
- related/connected works rail where provider semantics are trustworthy;
- keep provider scores visually secondary to personal state.

TV/anime season and episode structure is sufficient for now unless new concrete friction is reported.

## Closure checkpoint — 2026-09-26 — Catalog editions, Notes ledger, Collections releases and tablet manga tools

Closed at the user's confirmation during the 2026-09-25/26 sessions ("그거빼면 다 만족", "동작은 정상이야"). Source of truth: commits `3c78843`–`a227f2c` on `main`. Production Linux library is at schema v97 (migration 0097, applied 2026-09-25); the Windows PC has not been updated (`WIN-SYNC-001`). Android 0.8.26 is installed on the tablet. This records closure; it is not a Windows or full native audit. `MOBILE-BUG-002`, `MOBILE-PARITY-001` and `PC-POLL-001`, already `DONE` in the backlog, are archived here with their last text.

### Manga Catalog duplicate-edition checking

Status: `DONE` — `3c78843` (Android 0.8.18, migration 0097). The PC compares the whole Manga Catalog with the `catalog_review.rs` rules, auto-merges confident pairs (identical title, equal pages, same category and languages, shared artist/group; reported to the server as `keepBoth`, one edition group, nothing hidden) and uploads the uncertain ones; a human decision always wins and a veto splits only that pair. Mobile review: 카탈로그 필터 sheet → 도구 → 중복 판본 검토 (확인 필요 / 처리됨) with two actions, "같은 작품으로 묶기" (`keepBoth` = PC `confirm`) and "다른 작품" (`notDuplicate` = `falsePositive`), through a durable decision outbox. Production first run 2026-09-25: 1,358 automatic merges, about 97 uncertain pairs; the user confirmed the review screen shows and the merges were published. Merges reach mobile grouping after a catalog publication. Known gaps are kept as one follow-up line in the backlog (Future-work notes).

### Household ledger (가계부) in Notes

Status: `DONE` — `1992b5e` (0.8.19), `98deae3` (each subscription once in 다가오는 결제), `e094486` (income day, 0.8.20). Replaces the requested monthly subscription calculator (USER-REQ-20260924). Design `docs/research/budget-notes-design-20260925.md`: a pinned 가계부 note with hidden per-month notes synced through the encrypted notes; monthly income, recurring charges with any cycle, plans and entries; no categories, KRW only. The user used it on 2026-09-25/26 and the follow-ups asked were fixed. Not built: in-ledger entry search; merging two ledgers created offline.

### Collections release notifications and the tablet 신간 screen

Status: `DONE` — server `9c2b396` (release inbox, tablet tracking edits) and `1d39f05` (per-manga `releaseSchedule`), Android `f94dcc7` (0.8.21: 신간 chip/inbox in Collections, card badges, per-manga 신간 알림 switch and owned-volume count editable on the tablet), `c537353` (0.8.22: 신간 screen with 한국 정발 / 일본 tabs), `29d3eb4` (NEW badge). Collections only, shown inside the app (no push notifications); shared read state. Home placement waits for the Revisit rebuild. The PC-side state kept in `notes_state` (release sync, personal-edit v2 receipts) moves to a proper table under `PERF-ALL-001`.

### Tablet manga detail, MangaDex/Kakao connect and 원제

Status: `DONE` — `b99b4ff` (0.8.23: info beside the cover, top-bar showcase and 신간 toggles, Korean genre names); server `19528c1` and Android `a53969c` (0.8.24: search and connect MangaDex/Kakao from the tablet, applied by the PC); server `36131ff` and `2539709` (0.8.25: several Kakao groups of one series, PC dialog and tablet); `a227f2c` (0.8.26: Japanese title from MangaDex as 원제, shown under the title on the tablet). The user confirmed the behaviour 2026-09-26. The PC applies a tablet pick 10–60 s later; faster pickup is `BIND-POLL-001` (backlog, folded into `PERF-ALL-001`).

### USER-REQ-20260924 — delivered items

Status: `DONE` for the items below; the remaining items stay in the backlog entry. The user said on 2026-09-25 that these were implemented.
- Notes 동기화 is picked up by the PC immediately instead of the 5-minute notes poll (user-confirmed; the implementing commit was not identified in the log).
- Notes editor lifts above the keyboard (`2af8d1e`, 0.8.2). Remaining places where the keyboard still covers the editor are tracked in USER-REQ-20260926.
- Bottom navigation higher (`2af8d1e`, 0.8.2; 60 px in MOBILE-DESIGN-001).
- PC asset and video viewer: chrome auto-hides and stays off the image, Left/Right seek videos by 5 s, Space plays/pauses (`0d5cf46`, `dda5aa6`).
- Lightweight processing mode ("데이터 처리용 라이트모드") and system tray (`05b18b6`). Must be re-verified as features keep being added; that check is part of `PERF-ALL-001`.
- Battery: idle polling and background work cut in Android 0.8.6 (`f25ddd8`); further reduction is part of `PERF-ALL-001`.
- New-release notifications: see the section above.
- Monthly subscription calculator: replaced by the household ledger above.
- Notes v2 (`85aa109`, schema v96, Android 0.8.12–0.8.16), incl. secret notes; file and folder exchange between PC and tablet (`3627b70`, design `docs/archive/research/file-exchange-design-20260924.md`, 0.8.10–0.8.11, per-device exchange tokens, status read via `/v1/sync/status`; unverified: Windows, ≥1 GiB files and resume, the R2 `exchange/` lifecycle rule); Manga reader page slider and 이어읽기 removal (`2af8d1e`, `f6ac798`); Collector items (`066e3c3`, `8f877ef`, `e626c4e`; subfolder entry kept as double-tap by choice).

### MOBILE-BUG-002 — Mobile Catalog search does nothing

Status: `DONE` — fixed in `7d2bfa6`; accepted on the tablet 2026-09-24.

Search in the Android Catalog does not work. Reproduce first on the current APK: record the query, whether any request reaches the server (`searchMode=mobile` search-page path), the response, and whether the UI ignores it. Then fix the failing layer and verify search together with category inclusion, excluded tags and paging.

### MOBILE-PARITY-001 — Desktop features requested on mobile (2026-09-24)

Status: `DONE` — slices 1–4 implemented and deployed (APK 0.8.x); accepted on the tablet 2026-09-24.

The user chose these desktop features for Android, in this suggested order (smallest and safest first):
1. **Film details** (read-only): show `WORKS-001` cast, release info and related works in mobile Collections. Publish the Film snapshot block alongside the TV `series` block (`src-tauri/src/cloud/collections.rs`, `committed_series`), then render it; local related works open the local work.
2. **Personal Collection metadata edits** ([design](../archive/research/mobile-collection-personal-edits-design-20260924.md), decisions recorded 2026-09-24): my rating, Showcase membership and memo, through the `MOBILE-WRITE-002` durable intent / expected-revision / receipt model proven by bookmarks. Works with the PC off and appears on PC without a manual sync.
3. **Similarity review**: mobile shows the open review pairs and records `keep_existing` / `replace_existing` / `keep_both`; the PC applies file-level results. A decision must never delete or replace an original before the PC applies it under the existing ADR-0007 rules.
4. **Library Trash**: move assets to the Library Trash from mobile, and browse/restore it. This activates `MOBILE-003`: it must use the tombstone, grace-period, acknowledgement and recovery protocol, never immediate deletion. Emptying the trash stays PC-only unless separately decided.

Deferred but wanted on mobile later: character registration and reference-character management. Keep them PC-only until the user reopens them.

### PC-POLL-001 — Cut the desktop app's idle server polling

Status: `DONE` — implemented in `cf2075b`; re-measured 2026-09-25 (see below). Remaining pollers moved to `PC-POLL-002`.

Server access log, 15 min with the Linux desktop app idle (client 100.122.139.56): 1,606 requests (~6,400/h), all 200 — `/v1/sync/status` 502, `/v1/mobile-catalog/status` 334, asset/album/classification/bookmark change feeds ~167 each. The desktop sends no `If-None-Match`, although the server supports ETag/304 on these endpoints (`conditional.py`). Apply what Android 0.8.6 did (`f25ddd8`): one sync-status read per pass with ETag, fetch a domain feed only when its cursor moved, idle backoff (5 → 15 → 30 → 60 s, back to fast after local writes/focus/changes), share one status read across the React sync hooks (`useAssetAuthoritySync`, `useAlbumAuthoritySync`, `useClassificationAuthoritySync`, `useCatalogBookmarkSync`, …) and the native lightweight-mode ticks. Measure the same 15-minute idle window before/after. Note: tablet traffic reaches the server through the local proxy and is logged as 100.76.119.29 (tablet 0.8.5 → 0.8.6: 476 → 184 requests per 15 min, first 15 min after install).

After (`cf2075b`, Linux dev build, same 15-minute idle window, 2026-09-24 16:29–16:44 UTC): 151 requests (~600/h, −91%), 49 of them 304. `/v1/sync/status` 25 and `/v1/mobile-catalog/status` 25 (about one per minute once idle, as designed); the rest are pollers outside the coordinated pass (see `PC-POLL-002`). Three short returns to the 5 s interval (~every 3 min) coincided with the app's own uploads (character replica, saved X media, a media ticket); the source of that 3-minute cadence was not traced.

## Closure checkpoint — 2026-09-24 — Rust test runtime

### SIMILARITY-002B — PDQ mirror/rotation candidates

Status: `CLOSED` — closed 2026-09-24 at the user's decision after measurement; no matching change shipped. Commit `18f111b` added a read-only `pdq_mirror_audit` example and an exact mirrored fingerprint. Running it over the whole active library (8,574 eligible images) found **0** mirrored near-duplicates and **0** false positives at distance ≤ 20, and no near-symmetric images. The bit-level mirror approximation was unusable (median hamming 242/256, probably an off-by-one in the DCT frequency parity), so a historical scan would need re-decoding. Reopen only with a concrete mirrored repost; rotation was not measured.

### DEV-TEST-001 — Rust test suite runtime

Status: `DONE` — commit `38e411a` cut the full Rust suite from about 6 minutes to about 70 s: bundled SQLite built with `SQLITE_DEFAULT_MEMSTATUS=0` (the global memory-statistics mutex serialized test threads), test HTTP fixtures shut down explicitly instead of waiting for client/idle timeouts, and catalog-scale fixtures are `#[ignore]`d (run with `--ignored`). Previously measured: about 4–5 minutes of run time plus about a minute of linking.

## Closure checkpoint — 2026-09-23 (night) — Verification-only items

The user closed the remaining verification-only items as complete on 2026-09-23 without a separately recorded acceptance run. Their last backlog text is kept below for reference; reopen with a concrete failure rather than reusing these IDs.

### CLOUD-INGEST-002 — Cloud Capture를 server-native ingest로 전환

Status: `DONE` — closed 2026-09-23 at the user's confirmation. Previous: `VERIFY` — server-native Capture promotion is implemented under the activated Asset lifecycle authority; the old description of a wholly PC-mediated ingest path is superseded. See the [completed authority slices](lakomics-completed.md#cloud-post-001--completed-authority-slices) and [ADR-0038](../adr/0038-asset-lifecycle-authority.md).

Remaining scope is the specific PC-off Capture acceptance below, not another ingest implementation or authority activation. Reuse recorded evidence where it covers the exact flow; the lifecycle canary alone does not establish every Capture step. Preserve stable identity, idempotent retries, validation and recovery, and do not retire the inactive-authority PC fallback without checking its consumers. Character classification and other enrichment must not gate base-asset visibility.

Acceptance: save from the extension while every PC is off; the asset becomes a canonical, viewable mobile item exactly once, and a PC started later adopts the same asset without re-ingesting or duplicating it.

### CHAR-AUTO-006 — Show ingested assets before batch character classification finishes

Status: `DONE` — closed 2026-09-23 at the user's confirmation. Previous: `VERIFY`

User-visible problem (2026-09-13): when many images arrive together, they can remain absent from normal browsing until character classification for the batch finishes.

Desired contract:
- successful ingestion shows each normal asset in its ordinary series/folder gallery immediately;
- character analysis runs in the background and must not gate base-gallery publication;
- character-folder membership appears progressively as results commit;
- a slow or failed character job never hides an otherwise-valid ingested asset.

Implemented 2026-09-14: ordinary/series galleries coalesce same-scope refreshes
instead of discarding every in-flight read. Each completed read can publish while
classification continues; navigation and explicit mutations still invalidate old work.
Cloud capture ingestion now sends a native channel update after each local commit,
before acknowledgement and later downloads. Closed/stale UI listeners do not fail
an import or populate another library.

Regression coverage includes slow overlapping gallery reads, an app-level multi-file
import, a held/failed native character claim, and a fake-server assertion that local
publication precedes a failed ACK. Remaining acceptance is the real desktop browsing
experience on the user's library and native Windows verification.

### PORT-001 — Manga folder stored as a machine-specific path in shared library data

Status: `DONE` — closed 2026-09-23 at the user's confirmation. Previous: `VERIFY` — implemented 2026-09-23; native Windows and Linux checks remain.

Observed 2026-09-23 on the Linux host: Settings → General → 망가 폴더 shows `C:\lakomics\2군`. The value lives in `library_settings.manga_root` inside the library database, which Windows and Linux share, so an absolute path saved on one OS is shown and used on the other. This conflicts with the rule that machine-specific paths must not drive application behavior.

Direction: keep the manga root as a per-machine setting (like `character-runtime.json`), or store it relative to a known root with a per-OS override. Migrate the existing value without losing the Windows setting, and show a clear "not set on this PC" state instead of a foreign path. Verify on both Windows and Linux.

Implemented 2026-09-23: the app keeps the manga root per machine in `library-machine.json` (app config directory, keyed by `library_id`). A shared `library_settings.manga_root` is adopted and recorded for this machine only when it is an existing absolute directory here; otherwise Settings shows "이 PC에서는 설정되지 않음" with the other PC's path as a hint. Choosing or clearing the folder writes only this machine's entry; the shared column is left for machines that have not migrated. Remaining: open the app on Windows (value adopted, manga browsing unchanged) and on Linux (hint shown, choosing a local folder works).

### EXT-011 — 반원 수집 메뉴와 PC 브라우저 연결

Status: `DONE` — closed 2026-09-23 at the user's confirmation. Previous: `VERIFY`

Implementation exists. Keep only real-browser/Titanium/PC integration acceptance for the current menu direction; do not revive older radial/list-only designs.

### EXT-012 — X 번역 단순화·공유 게시물 저장·PC 임시저장

Status: `DONE` — closed 2026-09-23 at the user's confirmation. Previous: `VERIFY`

Implementation exists. Remaining scope is targeted real X/Titanium/Galaxy acceptance and concrete regressions only.

## Closure checkpoint — 2026-09-23 (evening) — Mobile 0.7, thumbnails and dependencies

Delivered and pushed on 2026-09-23 (`e54f3c5`, `623c517`, `b5a84bd`, `8582573`, prototypes `fb22d6c`). Device evidence and hashes are in `android/README.md`.

- **Android 0.7 browse-first redesign (0.7.0–0.7.3):** drill-down Library with segments, folder·character search, text-only recent folders, cover cards and albums as ordinary scopes; Collections with segments (AV waits for the PC), collapsed Showcase, chips, continuous scrolling and a turnable 3D cover viewer. The user tried 0.7.3 on the tablet and reported it working normally.
- **Thumbnail loading (0.7.4–0.7.6):** measured on the tablet (uncached ≈1.5–2.4 s each, R2 latency); ten visible loads and eight native transfers, prefetch ahead, and a Library-wide warm-up with a one-year cache age. First-view latency options remain in `MOBILE-PERF-002`.
- **Dependencies:** npm and Cargo lockfiles updated within existing ranges; Vitest 5 deferred (`DEPS-001`).
- **CHAR-AUTO-007 progress (not a closure):** stages 2b–2d delivered (`7f9d7be`, `d8546db`); the item stays active in the backlog.

## Closure checkpoint — 2026-09-23 — Similarity discovery and mobile tab switching

The user confirmed both items complete. This records that closure; it is not a new deployment or production-library audit.

### SIMILARITY-004 — Existing-library similarity discovery

Status: `DONE` — closed 2026-09-23 at the user's confirmation; committed as `20d99a6`.

The PC implementation compares a frozen snapshot of eligible assets in durable, resumable batches and records historical `similarity_reviews` (schema v90, `0090_historical_similarity.sql`). The existing Similarity Review UI shows scan progress and a recommended asset for historical pairs. Originals change only through the existing explicit similarity decision.

Evidence at commit time: frontend similarity/client suites **48/48**, Rust `similarity` tests **40 passed, 3 ignored**, and `db::tests` **68/68**, including the v90 migration test that preserves incoming reviews and Cloud Capture links. Active-library use is accepted on the user's confirmation, not on a separately recorded native run.

Original goal and acceptance, retained for reference:

- add an explicit bounded `기존 보관함 유사 이미지 찾기` operation;
- reuse current PDQ quality/aspect/distance policy and the existing Similarity Review UI;
- discover historical pairs without forcing fingerprint reindex;
- skip already reviewed/decided pairs and remain idempotent across retry/restart;
- run in resumable batches without blocking normal browsing or ingestion;
- keep originals unchanged until the user makes an existing explicit similarity decision.

Acceptance: two pre-existing near-duplicates produce exactly one review; rerun/restart does not duplicate it; unrelated or incompatible candidates stay excluded. Measure the current ~8k–10k scale before considering a metric index.

Follow-ups stay in the backlog: mobile Asset duplicate review, mirror/rotation matching (`SIMILARITY-002B`), and the metric-index gate (`PERF-SIMILARITY`).

### Mobile tab switching

Status: `DONE` — closed 2026-09-23 at the user's confirmation. This was the "Faster tab switching" request in the 2026-09-21 future-work notes (suggested sequence item 2). Implementation details and device evidence were not recorded in this closure.

## Closure checkpoint — 2026-09-20 — Authority scope split and product acceptance

This checkpoint records the user's scope decisions after a read-only source, Git and
delivery-record audit. It is not a new deployment, production audit or native acceptance.
`CLOUD-POST-001` remains active only for its explicitly separated residual scope;
`MEDIA-R2-001` and `CHAR-AUTO-001` are closed for the accepted current product scope.

### CLOUD-POST-001 — Completed authority slices

Status: `DONE` for the slices below, not for every future authority domain or cleanup.

- **Catalog bookmarks:** server authority, PC/Android durable intent and automatic
  convergence, including the runtime orchestration fix and production acceptance.
- **Albums:** authority-backed reads, PC reconciliation, Android membership writes and
  explicit conflict recovery; production activation and bidirectional membership
  acceptance are recorded. This does not claim Android structural editing.
- **Classifications:** server authority, client reconciliation and assignment flow,
  authority-backed tree reads, legacy-write fencing and adopted-client publication
  churn cleanup. Production activation and convergence are recorded.
- **Asset lifecycle:** server-owned normal/trash/tombstoned state, server-native Capture
  promotion and client adoption. ADR-0038 records production activation on 2026-09-19
  and the named lifecycle/device canary. Physical R2 garbage collection remains deferred.
- **Shared safety and client runtime:** per-domain identity/epoch/cursor/revision
  boundaries, durable queues where supported, idempotent commands, legacy-write fences,
  restore guards and automatic reconciliation for migrated domains.

Evidence: [ADR-0037](../adr/0037-server-authority-v2-replica-and-command-contract.md),
[ADR-0038](../adr/0038-asset-lifecycle-authority.md), authority cutover commit `0d5ab2d`,
and the dated bookmark/Album records below. Current PC runtime wires bookmark, Album,
Classification and Asset authority sync independently of remaining mobile publications.
The separately shipped mobile Character exclusion and PC acknowledgement are documented
in the [mobile Character contract](../agents/mobile-character-contract.md); they do not
transfer Character structures, reference management or inference authority to the server.

Remaining ownership decisions and safe publication/compatibility cleanup stay under
[CLOUD-POST-001](lakomics-backlog.md#cloud-post-001--서버-원천화-이후-클라이언트-구조-정리).
Do not interpret retained recovery/staging paths or PC-owned Character/Collection
publication as evidence that the completed core cutovers must be repeated.

### MEDIA-R2-001 — Current media delivery accepted

Status: `DONE` — the user is satisfied with current media performance and closes this
item at the delivered scope, rather than requiring the original expansion proposal.

Delivered: server-generated image/GIF/video-poster thumbnails at a maximum 512 px edge,
immutable derived thumbnail keys, improved video poster selection, source dimensions
and duration, historical metadata/thumbnail repair within its authorized scope, and
Android media caching. Deployment/device evidence remains in the dated
[MOBILE-UX-001 records](#closure-checkpoint--2026-10-10--backlog-reconciliation).
This closure does not override the narrower acceptance gaps recorded there.

**Not implemented and no longer required for this closure:** additional 256/1280/2048 px
variants, low-resolution motion/video derivatives, surface-size variant selection and
an expanded derivative cleanup lifecycle. The media contract remains `thumbnail` /
`original`; ordinary Viewer use can still fetch the original. Reopen a bounded
optimization only if a concrete latency, transfer or storage problem makes it useful;
do not automatically requeue the retired expansion under another ID.

### CHAR-AUTO-001 — Current accuracy-improvement pass

Status: `DONE` — closed for now at the user's request. This is a completed improvement
pass, not a claim that character recognition is solved or that all future mistakes
are acceptable.

Delivered scope:
- The existing incremental/quiet workflow, explicit supporting references and
  user-triggered historical refresh remain in place.
- Reference common-person inference and optional manual region correction reduce
  unnecessary person-selection work without replacing saved manual choices.
- Automatic confirmation still requires six distinct reference votes and a sixth
  distance at or below 0.16. A weak overlapping rival stops blocking only when its
  second distance is at least 0.05 worse than the winner's sixth distance; strong or
  close rivals and failed/missing competing evidence still block.
- The frozen evidence evaluator mirrors policy version 2 and retains version 1 replay.
  Manual judgments and self-reference protection remain authoritative.

Evidence from the implementation turn: 20 targeted Rust tests passed, with nine
external-environment cases ignored; 24 Python evaluator tests passed. Replaying the
reported image's eight saved candidates changed the result from unassigned to Monie
alone. A read-only pre-feedback/manual-label replay covered 869 pairs and added one
correct acceptance with no added false positives. The recent partition had only eight
pairs and usable PDQ fingerprints were absent, so this is not a general accuracy or
near-duplicate-screened holdout guarantee. Evaluator usage: [HOLDOUT.md](../../_tools/app/character-runtime/HOLDOUT.md).

Delivery limit: the latest local arbitration/reference changes were not established
as loaded in a running native app by these checks. A new native build/restart and
normal-use observation remain distinct from this product-scope closure; no production
reanalysis or classification writes were performed for the arbitration change, and no
new Windows acceptance is claimed.

Future false positives/negatives should be recorded as concrete cases in the living
backlog, with the asset, expected character, actual result and available evidence.
Continue improving this system when such cases arise; do not leave an indefinite
accuracy task active, weaken global gates from a single anecdote, restore a routine
review inbox, or start a full production backfill as an experiment.

### Historical CLOUD-POST-001 implementation checkpoints

Moved from the active item without rewriting the dated evidence. Statements such as
"not active" or "remaining" describe that checkpoint only; later activation and
acceptance records above and in the ADRs supersede them.

2026-09-15 product-direction checkpoint: the user confirmed a broader Server Authority v2 target covering near-parity PC/Android shared editing, short offline operation with durable local intent, server-native extension ingest, rebuildable PC/Android replicas, server-owned durable jobs with one automatic main PC worker, 30-day trash/history, server-side provider refresh/important notifications, and encrypted Notes sync while the USB-backed private vault stays local-only. The Android source audit and exact product decisions are recorded in [Server Authority v2 product decisions](../research/server-authority-v2-product-decisions-20260915.md). This checkpoint records requirements and migration inputs, not an approved implementation sequence.

2026-09-15 architecture checkpoint: the follow-up PC audit is recorded in [Server Authority v2 PC audit](../archive/research/server-authority-v2-pc-audit-20260915.md), and [ADR-0037](../adr/0037-server-authority-v2-replica-and-command-contract.md) proposes per-domain authority cursors/epochs, a small aggregate sync-status/wakeup layer, durable PC/Android replicas/outboxes, server-state recovery instead of whole-PC SQLite rollback, and a fence-first migration. The first implementation batch is safety substrate only; it must not activate another authority domain or mutate production data.

2026-09-15 Album authority 2A (server only): `server/lakomics-api/album_authority.py` adds the `albums` domain — typed `album_authority_state`/`album_authority_members`/receipts/changes/retention tables, a **paginated frozen** baseline (first page establishes `snapshotCursor`; a mutation in between returns `baselineChanged`; only the last membership page sets `complete`), a publisher-only activation that derives canonical state from the stored staged snapshot and fences the legacy writer in the same transaction, self-contained replayable change rows, `GET /v1/albums/{baseline,changes}` with explicit `cursorExpired`, and `PUT /v1/albums/commands` with the ADR-0037 envelope plus per-command compare-and-set. Album entity and membership revisions are separate lineages; a sibling-name collision returns `duplicateAlbumName`, not `revisionConflict`. The legacy snapshot gained an explicit camelCase `snapshotVersion`: 1 is the old display shape, 2 adds per-Album appearance, and 3 adds the canonical `memberships` collection built from every `asset_albums` relation regardless of Asset display status (trash preserves membership, so activation must see it). Only version 3 is authority-ready, and the PC publisher sends 3. A version-3 snapshot must state `memberships` explicitly. Activation retains trusted canonical relations whose Asset is not yet materialized on the server (notably local-trash membership); Album Asset reads continue to hide them through the committed-Asset join, while ordinary new membership adds still require a committed Asset. The baseline now also carries membership tombstone revisions, and the staging upload bound is 96 MiB, measured against the documented maxima. `PUT /v1/library/album-snapshot` calls the Safety Batch 0 fence inside its replacing transaction. Album authority is **not active**, no client adopts it, and PC/Android behavior is unchanged. Domain boundary: Album identity/name/hierarchy/appearance and Asset↔Album membership are authority; asset dimensions/dates/media metadata are not. Remaining: PC 2B outbox+receive and Android 2C. Exact scope and evidence: [ADR-0037](../adr/0037-server-authority-v2-replica-and-command-contract.md).

2026-09-15 Album authority PC 2B (client only; Album authority is still **not active** anywhere and the legacy publication path remains in charge): `library/album_authority.rs` adds the PC's durable Album replica state — `album_authority_sync` (adopted identity/epoch/contract/cursor), `album_authority_revisions` (confirmed Album entity revisions including tombstones), `album_authority_membership_revisions` (confirmed relation revisions, separately keyed so a rename cannot satisfy a membership compare-and-set) and `album_authority_outbox` (migration 0082). `library/album_reconciliation.rs` adds baseline adoption and ordered change replay; `cloud/client.rs` gains the `/v1/albums/{baseline,changes}` and `/v1/albums/commands` transport with coded 409 decoding. Two design differences from the bookmark pilot are deliberate: sync order is **flush-first** (`flush -> only when clean, receive`), because a received structural page must never overwrite a local edit the server has not accepted or rejected; and the queue is **strict FIFO with no coalescing**, because `create A -> rename A -> move A` are ordered dependent operations. Confirmed revisions and pending intent are kept apart — speculative revisions live only inside queued payloads. A remote apply never enqueues. Every local Album mutation now commits its intent in the same transaction as the effect, so a library that never adopts the authority is byte-identical to before. The restore guard covers the new domain, and the frontend runs the loop every 5 seconds with an immediate flush after each local Album mutation. A relation to an Asset this PC has not materialized still converges: the confirmed revision is always recorded and only the visible `asset_albums` row waits for its Asset, because failing such a page would stop the domain cursor forever on a correct relation. 2026-09-15 Album authority PC 2B.1 (review fixes, client only): multi-page change catch-up now measures progress against the cursor each page was *requested* from, so a catch-up longer than 100 changes converges instead of being rejected as a protocol error; withheld memberships whose Asset appears later are completed by an idempotent local projection on every clean cycle instead of waiting for a baseline that may never come; the `albums` metadata publication lane consumes its legacy generation locally after adoption instead of retrying the now-fenced `/v1/library/album-snapshot` forever (triggers, tables and route retained); and Album command acceptance is validated field-by-field against the stored payload while coded rejections are mapped by code rather than HTTP status, with an explicit protocol-integrity error for malformed or mismatched 200s.

Windows/Linux native and Android device verification of the Album contract remain unperformed.

2026-09-16 Album authority Android 2C-2 domain-boundary correction (documentation only; no code change, no active Album authority): the earlier 2C-2 framing — cutting Photo Picker, `LibraryDocumentsProvider` and the WebView Library from a classification-backed Album model to the Album replica — was wrong and is withdrawn. Classification and Album are **separate canonical domains**: `classification_entries` (migration 0001, `kind IN ('root','work','tag')`) and `albums` (migration 0008) are different tables with different schemas, hierarchies and ids; the desktop UI distinguishes `앨범에 추가` from `폴더로 이동`; and the WebView sidebar additionally renders Character/Group navigation that has no Album equivalent. The existing `class:<classification-id>` Photo Picker collections and DocumentsProvider directories are therefore the Classification domain exposed through Android collection/folder APIs, **not** a second canonical Album source. Album Authority governs only Albums and Album↔Asset membership, its readers are additive under their own `album:<album-id>` namespace, and Classification/Character navigation is never removed, replaced, renamed or retired by Album Authority work. When Album authority is inactive or unadopted, only Album-specific surfaces are absent. Also recorded: `/v1/library/album-media` reads the legacy display-oriented `album_replica` snapshot and is not the new authority read source, and Album membership alone cannot render Asset rows because the replica stores no content type/size/dates — Asset metadata keeps coming from the Asset projection and must not be duplicated into `library-replica.sqlite`.

2026-09-16 Album authority Android 2C-2 (device-accepted on isolated test server; no production activation): landed the authority-backed Album contents read `GET /v1/albums/assets` (active-authority gated, `desired_state=1` membership joined to committed Assets, deleted Album is `404 albumNotFound` not empty, strict deterministic cursor with the Album id bound in, Asset display metadata joined from the Asset domain rather than copied into the replica) and the additive Android Album readers — `AlbumCollections` (`album:` beside the untouched `class:`), Photo Picker membership merged onto already-eligible Assets, a separate `Albums` directory in `DocumentsProvider`, and a distinct WebView Albums section that renders nothing while authority is unadopted. `/v1/albums/assets` was added to `NetworkPolicy` only once a consumer existed; `/v1/albums/commands` is still not reachable from Android. Galaxy Tab acceptance against the isolated authority fixture covered WebView 40+5 pagination, Classification+Album coexistence, nested Album membership filtering, the main `com.lakomics.mobile.cloud` Photo Picker provider, a real HTTPS PNG selected and uploaded through Photo Picker, and SAF `Albums` navigation plus thumbnail and original-byte delivery (8,090 bytes, expected SHA-256) to a temporary receiver app. Device testing also found and fixed camelCase continuation decoding, constrained Album-dialog scrolling, and the portrait drawer's incorrect paused state. No production Album authority or production data was touched. Android Album writes and their outbox remain 2C-3; the legacy `album_replica` publication path is still unretired.

2026-09-16 Album authority Android 2C-3 (implementation complete locally; production authority/data unchanged): adds **membership-only** mobile Album editing from Viewer — single Asset ↔ existing Album add/remove, with no mobile structural Album editing yet. `library-replica.sqlite` v3 owns a durable FIFO `album_authority_outbox`; each real toggle commits optimistic membership state and its immutable `setAlbumMembership` intent atomically, same-state repeats enqueue nothing, lost responses retry the same stored payload/operation id, and semantic conflicts become durable `blocked` rows without silently reversing the user's choice. Each row also binds `libraryId`/epoch/contract: baseline/change replay only re-projects intents for the exact current authority, and a replacement authority blocks stale rows in the same transaction before they can appear in the new library. The unreleased intermediate v2 schema upgrades conservatively to v3 with non-sendable identity sentinels instead of guessing or deleting queued intent; unknown future schemas fail closed without deleting the outbox. Sync is flush-first and receives only with a clean queue; same-identity fresh baselines still replay pending desired states so cursor recovery cannot erase offline intent. Android `NetworkPolicy` opens exactly `PUT /v1/albums/commands`; Viewer exposes a hierarchical checkbox dialog with immediate optimistic state, `저장 대기`/`동기화 충돌`, and ~5 s local-status refresh; accepted writes trigger Photo Picker snapshot refresh. Galaxy Tab native write acceptance passed again on the final v3 code through an isolated `/data/local/tmp` Android SQLite/app-process harness plus a temporary PC test server: one identity-bound membership command was PUT once, accepted, removed from the outbox, and left confirmed revision 4; the main app/production Album data were not used as the fixture. The actual installed app also migrated its intermediate v2 database to v3 and cold-started without SQLite/missing-column errors. Remaining after 2C-3: structural Album editing on Android, conflict-resolution actions, legacy `album_replica` publication retirement, and optional manual Viewer-UI acceptance against a future isolated full-app fixture. Exact invariants/evidence: [ADR-0037](../adr/0037-server-authority-v2-replica-and-command-contract.md).

2026-09-16 Album authority Android 2C-4 (implementation + production device acceptance complete): blocked membership conflicts expose two explicit user actions. `서버 상태 사용` atomically discards the oldest blocker for that relation, restores confirmed authoritative membership and replays later pending immutable FIFO intents for local presentation. `내 선택 다시 적용` removes the blocker and creates a brand-new operation id/payload at the same FIFO position using the current authority identity and current confirmed membership revision; the rejected payload is never mutated or reused. Identity replacement and malformed conflict details fail closed. Verification before device acceptance: `AlbumReplicaTest` 301 checks, Viewer conflict frontend 7/7, full mobile frontend 154/154, Android release build/signing passed. The signed APK was then installed in place on the Galaxy Tab and both actions passed a real production stale-revision exercise: `서버 상태 사용` consumed a `409 revisionConflict` without issuing a replacement command or advancing cursor 7, while `내 선택 다시 적용` created a fresh command after a second conflict and advanced authority to cursor/revision 10 with the tablet's remove choice; PC reconciled it with outbox 0. The user restored the relation normally, leaving server and PC at cursor 11 / live membership revision 11 / outbox 0. Frontend actions were performed by the user; server logs and authoritative/PC state supplied backend evidence.

2026-09-16 Album authority production activation/canary: production was backed up with SQLite online backup (`quick_check=ok`), server Album authority code deployed, and a version-3 snapshot staged with 3 Albums / 39 canonical memberships / 31 display media rows. Activation initially exposed a real contract edge: 7 memberships referenced local-trash Assets intentionally absent from the committed server Asset replica. The activation guard was corrected to preserve trusted staged relations while display remains gated by committed Assets; focused server authority/Album-asset coverage passed 111 tests before deployment. Production activation then succeeded at epoch 1 / contract 1 / cursor 0. PC adopted the baseline (3 Album revisions, 39 membership revisions, outbox 0) and consumed the now-fenced legacy Album publication generation locally without post-activation snapshot PUTs. Android adopted the same authority through Tailscale Serve. A reversible real-production membership canary used one normal Asset in the `임시` Album: PC remove/add advanced cursor 0→2 and Android followed; Android remove/add advanced cursor 2→4 and PC followed. That initial canary restored the relation at revision 5 with 39 baseline memberships. Later 2C-4 production conflict acceptance advanced the same relation through revision 11 and restored it live again with PC outbox 0; server and PC now agree on 40 live canonical memberships because a separate `업로드용` relation was added independently at sequence 5. Frontend toggles were performed by the user; backend/server validation was read from authoritative state and logs. Legacy publication **retirement/removal** is still deferred even though its writer is fenced.


2026-09-16 Album authority Android 2C-1.3 (client only; no active Album authority, no Android Album writes): closes the remaining Scope H read-isolation gap. `adopted(scope)` already hid another connection's authority, but `status()`, `albums()` and `memberships()` were scope-unaware and returned the stored rows anyway, so a connection told "not adopted" could still read the previous connection's Albums, memberships and counts; an old in-flight baseline walk completing after a replacement made that observable. Every read now requires the scope explicitly — `State.status(scope)`, `State.albums(scope, liveOnly)`, `State.memberships(scope, liveOnly)`, plus `AlbumAuthoritySync.status(scope)`/`liveAlbums(scope)`/`liveMemberships(scope)` — with a private `owns(scope)` check performed inside the same lock as the row read it guards, so a replacement cannot land between the ownership check and the rows. A mismatched scope returns no rows and zero counts while the durable rows, tombstones included, stay in place; only an explicit replacement/reset clears them. `AlbumReplicaService.status()` resolves the configured scope once for both identity and counters. Verification: 190 AlbumReplicaTest checks (33 new Scope H checks), 39 AlbumReplicaScheduleTest checks, NetworkPolicy 266, DocumentTreePolicy 19, ThumbnailCache 19, MediaTransfer 22, TemporaryImagePolicy 23, NotesCrypto 4, PickerSnapshot unchanged, native compilation against android-35, `d8 --release` DEX, `git diff --check`; all four scope checks mutation-tested. Device verification remains unperformed.

2026-09-16 Album authority Android 2C-1.2 (client only; no active Album authority, no Android Album writes): three corrections to the 2C-1 substrate. (1) Arm generations are now real — tracking only "is polling armed" let a repeating task from a cancelled arm run after a re-arm, because the flag was true again for the newer arm; each armed timer carries a generation, validated under the same monitor that arms and disarms, with the callback also inside that monitor so the boundary is atomic rather than a narrowed window. (2) `ForegroundSchedule.restartAfter(invalidate)` invalidates *before* arming, because arming runs the immediate pass synchronously and arming first let the replacement connection's own reconciliation be invalidated by the clear that followed it — and since it had started, nothing was owed, so the new connection waited an interval. (3) A refused immediate pass is now owed rather than dropped: the immediate callback reports whether it started and `passFinished()` starts it when single-flight frees, so a resume or replacement connection reconciles as soon as possible. Separately, a successful changes page is bounded by the advertised authority cursor (the server returns 409 `cursorAhead` for `after > cursor`), closing an impossible 200 where an empty page claimed to continue past the authority and satisfied the `hasMore` rule because both sides were false. Verification: 157 AlbumReplicaTest checks, 39 AlbumReplicaScheduleTest checks, NetworkPolicy 266, DocumentTreePolicy 19, ThumbnailCache 19, MediaTransfer 22, TemporaryImagePolicy 23, NotesCrypto 4, PickerSnapshot unchanged, 137 mobile frontend tests, server album suite 63 passed, native compilation, `d8 --release` DEX, `git diff --check`; all rules mutation-tested. Device verification remains unperformed.

2026-09-16 Album authority Android 2C-1.1 (client only; no active Album authority, no Android Album writes): fixes a lifecycle defect in the 2C-1 foreground loop — `configure` called `AlbumReplicaService.reset()`, which stops polling, and configuring never pauses the activity, so Album reconciliation stayed stopped until the user backgrounded and resumed the app. Foreground state now lives in `ForegroundSchedule` (foregrounded, armed, cancel handle), `configure` uses `replaceConnection()` which restarts the schedule *without* an intervening stop (a stop means "left the foreground" and would leave the loop disarmed), `disconnect` still uses `reset()`, and a tick already dequeued after a cancellation is ignored by the state machine. Connection-race, scope-isolation, replica-clearing and single-flight behavior are unchanged. The changes page is also tightened: `nextAfter` must equal the last change's `sequence` (or the requested cursor when empty) and `hasMore` must equal `nextAfter < cursor`, matching the server's own derivation, so a page whose continuation disagrees with its rows cannot be committed; the engine keeps its separate progress guard for an empty page that claims more work without advancing. Verification: 137 AlbumReplicaTest checks, 27 new AlbumReplicaScheduleTest checks, NetworkPolicy 266, DocumentTreePolicy 19, ThumbnailCache 19, MediaTransfer 22, TemporaryImagePolicy 23, NotesCrypto 4, PickerSnapshot unchanged, 137 mobile frontend tests, native Java compilation, `d8 --release` DEX packaging and `git diff --check`. Device verification remains unperformed.

2026-09-16 Album authority Android 2C-1 (client only; Album authority is still **not active** anywhere, Android Album writes are still disabled, and no production data was touched): Android gains the first general-purpose **durable read-only Library replica** and uses Albums as its first domain. `library-replica.sqlite` is a separate app-private database (`notes.sqlite` is untouched) whose `PRAGMA user_version` 1 holds `album_authority` (the singleton adoption row; its presence *is* the adoption marker, so an unadopted install carries no row), `album_state` and `album_membership_state`. Both state tables retain tombstones — `deleted` and `desired_state=0` — because a later command must present the revision it observed rather than a fabricated one, and `desiredState=false` rows carry their own `entity_revision`. `AndroidReplicaDb` executes the shipped `ReplicaSchema` and owns the file location; `LibraryReplicaStore` owns every rule about what the replica holds (which rows are written, which are tombstoned, when the cursor moves, what one transaction contains) over a semantic `ReplicaDb` seam, so those rules run unchanged on a device and in the JVM check harness. `AlbumAuthoritySync` walks the **frozen paginated baseline** through `GET /v1/albums/baseline`, accumulating every page outside the live replica and installing it in one transaction only after the final membership page reports `complete`; it then applies ordered changes from `GET /v1/albums/changes`, checking strict contiguity against the stored cursor inside the same transaction that writes the page and advances the cursor. `GET /v1/sync/status` is validated before any domain is trusted (exact protocol version, `active == !domains.isEmpty()`, one library per server, unique domain names, positive epoch/contract and non-negative cursor). Recovery is by coded state, never by status: `cursorExpired`/`cursorAhead`/`baselineChanged` re-adopt a fresh baseline (safe here because 2C-1 has no write queue, so there is no unaccepted intent a baseline could overwrite), while `authorityInactive` and `authorityContractUnsupported` write nothing and `authorityLibraryMismatch` re-adopts on identity or epoch change. `NetworkPolicy` allows exactly three read-only paths — `GET /v1/sync/status`, `GET /v1/albums/baseline`, `GET /v1/albums/changes` — and `PUT /v1/albums/commands` stays blocked, so this build cannot issue an Album mutation even by mistake; the generic 4 MiB response limit is unchanged. `AlbumReplicaService` polls only while the app is foregrounded (immediate on resume, then ~5 s as the PC authority loops use), is single-flight, holds no wake lock and schedules no WorkManager job; a pass in flight when the connection changes is invalidated so it cannot report the replaced account's state. The replica is scoped by an opaque hash of endpoint+token following the existing native cache convention, and a connection/account change clears it without touching user media. The bridge gains one read-only `albumStatus` operation (adopted, libraryId, epoch, contractVersion, cursor, live/tombstone Album and membership counts, last reconciliation) and **no** Album mutation operation. **Picker, DocumentsProvider and the WebView Library still consume their previous sources**: `class:<classification-id>` Photo Picker albums, provider metadata caching and server-direct WebView reads are unchanged, and `album:<album-id>` is deliberately not added yet. Verification: 124 new native checks (`AlbumReplicaTest`, driven through a real local HTTP fixture and a real SQLite engine, including a mutation-tested atomicity and contiguity suite), NetworkPolicy 266, DocumentTreePolicy 19, ThumbnailCache 19, MediaTransfer 22, TemporaryImagePolicy 23, NotesCrypto 4, PickerSnapshot unchanged, 137 mobile frontend tests, and the shipped server's own `test_album_authority.py` (63 passed). As a cross-language contract check, the real server's baseline and change documents were fed through the shipped Java parser and engine validation. Android device/runtime verification, and every other mobile consumer cutover, remain unperformed.

2026-09-15 safety substrate landed: `server/lakomics-api/authority.py` reads the shipped `authority_domains` registry and provides the reusable legacy-write fence; `GET /v1/sync/status` reports active domains with per-domain epoch/contract/cursor and no global cursor; coded authority errors are defined for future routes; and the PC whole-database restore now refuses before any destructive step when a domain is active or its authority status cannot be read. Follow-up pass (2026-09-15): the guard covers **both** whole-database restore paths — the server-driven one and `Library::restore_backup` — through the shared `restore_snapshot_locked` plus the extensible `library/restore_guard.rs` probe list, and `sync_status` parsing now requires the exact supported protocol version and a self-consistent envelope instead of accepting any `protocolVersion >= 1`. No domain was activated, no legacy route was fenced, and the production bookmark authority schema/state is unchanged. Exact scope and evidence: [ADR-0037](../adr/0037-server-authority-v2-replica-and-command-contract.md). Album is the first structure domain to have its server contract and fence staged (2A above); classifications and asset membership follow the same shape.

First landed slice — Catalog bookmarks (`e3a5fb2`):
- PC now runs receive -> durable outbox flush -> optional receive automatically while a library is open, every 5 seconds plus online/focus recovery. A local PC bookmark mutation also attempts an immediate flush; failure leaves the durable intent queued for the background loop.
- Android Catalog watches the independent authority cursor every 5 seconds while active. A bookmark-only change refreshes list/detail bookmark state even when the immutable Catalog publication revision did not move.
- Real-use follow-up reproduced both missing directions before the fix: an Android removal existed on server sequence 4 while PC stayed at cursor 3, and a PC bookmark remained in a one-row outbox with no server row. With the fix live, normal runtime converged without manual operator commands to server/PC cursor 5, PC outbox 0, 264 live bookmarks and `quick_check=ok` on both databases; the user observed the tablet update.
- Five-second polling is the accepted baseline for this personal-state domain. SSE/WebSocket remains optional only if later domains show a concrete need for lower latency.

## Closure checkpoint — 2026-09-16 — Cloud diagnostics acceptance

### CLOUD-UI-001 — Durable Cloud status, diagnostics, and problem surface

Status: `DONE` — real-world failure and automatic recovery acceptance completed 2026-09-16.

- The production PC started from a clean state: no failed replication queue rows and no durable Cloud activity errors.
- The user temporarily changed the Cloud endpoint from `http://100.76.119.29:32146` to the unreachable `http://127.0.0.1:9`. The UI surfaced **2** synchronization problems, matching the two independently persisted failures: Cloud → PC capture transport and PC → Cloud metadata publication.
- Backend inspection confirmed `capture.last_error`/`problems=1` plus `replication.metadata_last_error`, while the asset replication queue still had **0 failed rows** and its existing **8 pending** rows were not converted into failures.
- After restoring the real endpoint, the next normal capture and metadata publication cycles succeeded automatically. Both durable errors cleared to `NULL`, problem counts returned to zero, and the user confirmed the `동기화 문제 2개` navigation indicator disappeared without a manual repair action.
- This closes the targeted acceptance requirement for durable problem surfacing and recovery. Future concrete Cloud failures should be treated as new regressions rather than reopening the completed full-backfill work.

## Closure checkpoint — 2026-09-15 — Server authority bookmark pilot

### CLOUD-AUTH-001 — staged server authority foundation

Status: `DONE` — B1/B3/B4/B5/B6/B7/B8.1 and the B8 production gate completed. There is intentionally no B2 artifact in the repository.

- Server authority now has stable library/epoch identity, revision-fenced idempotent bookmark commands, receipts, ordered changes, baseline/cursor recovery, 180-day retained replay history, explicit `cursorExpired`, and a 3 MiB / 200k-item baseline guard. PC B5 receive reconciliation and B6 durable outbox, plus Android/shared-web B7 durable intents, use the same server-owned state.
- The live role boundary is enforced at the server: the legacy shared token is client-only for catalog reads and ordinary bookmark mutations; publisher operations require a separately provisioned publisher credential. The PC stores that credential under the dedicated `Lakomics/CloudPublisher` OS-credential target. A live client probe returned 200 for status/snapshot and 401 for the publisher-only activation route.
- Before activation, the production catalog was republished from the current PC snapshot so the server baseline contained all **263** existing bookmarks. The encoded user snapshot was about **19.4 KiB**, far below the 3 MiB recovery bound. Authority activation then adopted epoch 1 / cursor 0 against that exact publication.
- Production backup `/home/linuxuser/lakomics-api/backups/b8-authority-20260915T053318Z/` contains the pre-rollout server code plus a **22,319,104-byte** SQLite online backup with `quick_check=ok`. `/home/linuxuser/lakomics-api/backups/b8-enable-20260915T063151Z/mobile_catalog.py` retains the pre-capability source for the final write-enable rollback point. The service finished `active/running` with `NRestarts=0`.
- `bookmarkWrite` is advertised only when an authority row exists. Final server verification passed **409/409** tests, and the deployed status returned `bookmarkWrite=true` after authority activation.
- Final pre-commit verification: mobile **136/136**; Rust bookmark **62 passed / 1 ignored**; Rust `cloud::` **102 passed / 1 ignored**; Rust credential **17 passed / 1 ignored**; `cargo check --lib` and `git diff --check` both clean. The signed Android build also passed NetworkPolicy 141, DocumentTree 19, ThumbnailCache 19, MediaTransfer 22, TemporaryImagePolicy 23 and NotesCrypto 4 before the device install.

### MOBILE-007 — Catalog bookmark changes across devices

Status: `DONE` — production two-direction canary and Galaxy Tab acceptance completed 2026-09-15.

- A freshly built signed Android **0.6.2 (18)** APK (SHA-256 `163277f659d0f6b050c68166b855320a203776c8f7b6a781776822039d5564aa`) was installed in place on the Galaxy Tab S11. Before write enable, the real Catalog detail showed the bookmark button present but disabled; after capability activation it became usable.
- Mobile → server → PC: the user bookmarked `kHentai/4190161`. The server committed sequence 1 / entity revision 1 and one receipt; PC B5 then advanced cursor 0→1, applied exactly one change, and kept the B6 outbox at zero.
- PC → server → mobile: the same item was temporarily removed through the real PC B6 outbox, producing sequence 2 / revision 2, then restored through the same path as sequence 3 / revision 3. The user confirmed the restored `북마크됨` state on the tablet. This preserves the user-created bookmark rather than leaving a synthetic canary state behind.
- Final canary convergence: server cursor **3**, three changes/receipts, desired state true at revision 3; PC cursor **3**, revision 3 and outbox **0**. Both production SQLite databases returned `quick_check=ok`. The live server snapshot contained **264** bookmarks (the 263 activation baseline plus the user's new bookmark).
- The canary also proved remote receive does not manufacture an outgoing intent: after replaying the PC-originated echo changes, PC caught up cursor 1→3 with the outbox still empty.

#### Real-use automatic-convergence follow-up — 2026-09-15

Normal use immediately exposed a gap that the operator-driven canary had hidden: B5 receive reconciliation and B6 outbox delivery existed, but the desktop runtime did not call them automatically, and Android watched Catalog publication revision rather than the independent bookmark authority cursor. The user observed both directions staying stale without manual intervention.

- Read-only diagnosis reproduced the exact split: Android had already committed removal sequence **4** for `kHentai/4190161` while PC remained at cursor **3**; separately, PC held one pending outbox row for `kHentai/4190800` while the server had no row for that work.
- Commit `e3a5fb2` added automatic desktop receive → flush → optional receive every five seconds plus online/focus recovery, an immediate flush attempt after local PC bookmark changes, and Android five-second `authorityCursor` observation independent of Catalog publication revision.
- With the fix live, those existing real user changes converged without operator B5/B6 commands: server and PC cursor **5**, PC outbox **0**, **264** live bookmarks on both sides, `4190161` removed and `4190800` present, with `quick_check=ok` on both databases. The user then confirmed the tablet reflected the remote state.
- Verification after the fix: affected desktop/client suites **101/101**, mobile focused cursor/bookmark tests **10/10**, full mobile suite **137/137**, TypeScript checks and mobile build passed. The replacement 0.6.2 APK passed the existing native policy/cache/crypto checks and was installed in place on the Galaxy Tab.

The next authority work is no longer another bookmark phase. Post-authority client simplification remains active backlog item `CLOUD-POST-001`; broader mobile write domains stay deferred until explicitly selected.

### PERF-NAV-001 — Folder/tab/image presentation latency

Status: `DONE` — archived 2026-09-15. The navigation/query optimization pass is implemented and the user observed a clear improvement in normal use. The synthetic optimization work should not remain an active verification item merely because future regressions are possible. If a new concrete slowdown appears, investigate that regression from fresh native timings rather than reopening the old optimization pass wholesale.

Reference: [desktop navigation measurements](../archive/performance/desktop-navigation-20260912.md).

## Closure checkpoint — 2026-09-13

- `NOTE-001B` closed as DONE by user acceptance.
- `LONG-003` current VeraCrypt-backed `비밀` workflow is accepted as complete; the older Lakomics-native encrypted-container proposal is superseded, not implemented.
- `LONG-004` Display / Shelf mode is accepted as complete.
- `LONG-002B` focused cover interaction is accepted; future AV work is acquisition/selection UX under active `LONG-001`.
- `CHAR-UI-001` through `CHAR-UI-012` plus `CHAR-AUTO-002` / `CHAR-AUTO-005` are closed for the current product scope after sustained use. Remaining character concerns are accuracy (`CHAR-AUTO-001`) and batch-ingest visibility (`CHAR-AUTO-006`).
- `8b9a209` fixed reference membership beyond the first five images and Linux asset-viewer video playback; both were user-verified before commit/push.

## Archived detailed item records

## CLOUD-006 — Full library cloud replication for mobile

Status: `DONE` — user accepted closure on 2026-09-06.

The major feature is implemented and already proved against the real library:

- prepare -> upload -> commit replication exists;
- retries, reconciliation, incremental replication, mobile APIs, and media tickets exist;
- the completed real-library backfill must not be rerun by default;
- Galaxy Tab browsing from the server replica has been verified.

Accepted closure criteria (user confirmation; no new operational run in this update):

- a paused supervisor must never start a new queued replica cycle;
- the current pause guard and regression test must be executed and verified in the real app;
- an in-flight cycle may finish, but no next cycle may begin while paused;
- paused state must survive restart with pending work unchanged;
- Resume must process the existing queued work once without reseeding/full backfill.

The repository-audit candidate `CLOUD-008` is absorbed into this item. Do not create a second long-lived Cloud pause feature after this closes.

Acceptance:

- focused supervisor timer/control-state tests pass;
- real pause -> wait -> restart -> resume passes with a queued item;
- idle incremental replication still works automatically;
- user confirmation closes this item; do not rerun the full backfill.

## BUG-013 — Asset viewer opens are never recorded

Status: `DONE`
Original scheduling note (completed): P1 correctness prerequisite after CLOUD-006 closure.

Original pre-fix audit evidence (not current behavior):

- `recordAssetOpened` exists through gateway, Tauri, Rust, schema, and tests;
- production viewer code has no caller;
- the audited live `asset_activity` rows had exposure history but zero recorded opens.

Original goal (implemented session semantics are recorded below):

- record one open per active asset transition in the full Asset Viewer;
- count initial viewer entry and next/previous/sibling navigation;
- do not count hover, selection, thumbnail visibility, preload, or Inspector-only interaction;
- deduplicate StrictMode/rerenders within one uninterrupted viewer session;
- close/reopen of the same asset is a new deliberate open;
- telemetry failure must never block viewer rendering.

No migration is required. Do not fabricate historical open data.

Implemented evidence:

- the full Asset Viewer records initial entry and active-asset navigation through the existing activity gateway;
- a viewer-session asset-ID set prevents rerender/StrictMode duplicates and resets on close;
- rejected or synchronously failing telemetry is isolated from viewer rendering;
- focused frontend coverage includes selection/non-viewer exclusion, previous/next and source-group navigation, close/reopen, StrictMode, and telemetry failure.

This is a prerequisite for activity-based `STATS-001B` and `IDEA-001` scoring.

## CATALOG-002A — Provider-aware identity contract

Parent item: legacy `CATALOG-002`
Status: `DONE`

Goal:

- make every public catalog identity explicitly `(provider, provider_work_id)` before persistent grouping or a second provider;
- keep the existing VCK/kHentai catalog database and numeric IDs unchanged internally;
- preserve existing bookmarks and reading progress, which are already provider-namespaced;
- legacy state without provider defaults to kHentai;
- do not introduce a generic plugin system.

This is the prerequisite for provider-safe groups and Heliotrope coexistence.

Completed evidence (2026-09-05):

- public Rust/TypeScript catalog work, detail, gallery, bookmark, progress, command, and thumbnail contracts now carry `(provider, providerWorkId)` explicitly;
- legacy search payloads without `provider` deserialize as `kHentai`, while the existing numeric VCK database IDs and provider-namespaced bookmark/progress rows remain unchanged;
- React keys and pending/open state use a composite provider-qualified key, with regression coverage proving equal provider work IDs do not collide;
- the `heliotrope` namespace is recognized for durable identity isolation, but search/detail/read paths fail closed without enabling Heliotrope network integration or migration.

## CATALOG-003 — Independent Japanese-language source

Status: `DONE`

Implemented and fixture-verified:

- typed Korean/Japanese ingestion on the existing authenticated VPS transport, with Korean legacy default and a Japanese response acknowledgement;
- provider/language-qualified `CrawlState` checkpoints and status, Korean legacy migration, independent resumable cursors, and a zero-boundary Japanese initial pass;
- atomic work/tag/checkpoint page commits, low-ID Japanese upserts, replay/rollback coverage, and canonical cross-language membership preservation;
- separate Settings progress/error/recovery, Japanese-only checkpoint reset, bounded manual initial pages, and automatic incremental updates only after initial completion;
- Korean default browsing and existing search/visibility/performance behavior preserved; no schema/index change or catalog replacement.

Operational gate verified: the production VPS language contract and Japanese
acknowledgement passed. The bounded real-source canary passed with exactly two
pages / 100 Japanese works on a verified SQLite backup's disposable copy,
including ID 4169846 below the prior global/Korean maximum 4169932. Independent
checkpoint progression, reopen/resume, replay idempotence, unchanged Korean
state, and both language memberships on 16 overlapping works were verified.
Post-canary SQLite quick-check passed and the original catalog SHA-256 was
unchanged. No active-catalog ingestion or broad initial crawl was run.
See [catalog troubleshooting](../agents/catalog-troubleshooting.md#bounded-real-source-canary-deployment-gate)
for the exact procedure and retained-backup requirement before active-catalog mutation.

Prerequisite: CATALOG-002A.

## CATALOG-004 — Advanced VCK-style query language + result hydration fix

Status: `DONE`

Before this completed batch, the implementation supported plain title text and one exact `namespace:value` form. The implemented result is recorded below; this is not pending work.

Target grammar is deliberately bounded:

- plain and quoted title terms;
- `namespace:value`;
- unary `-` / `NOT`;
- explicit `AND` / `OR`;
- parentheses;
- implicit AND between adjacent primaries;
- `id:<value>`;
- `category:<alias-or-code>`;
- `uploader:<value>`;
- `pages`, `pages>`, `pages>=`, `pages<`, `pages<=`.

Implementation:

- small Rust tokenizer/parser/AST/compiler adjacent to the current catalog query code;
- precedence: NOT > AND/implicit AND > OR;
- bound parameters only; user values are never interpolated into SQL;
- keep provider, language, expunged, category policy, and blocked-tag policy outside user syntax as mandatory/default predicates;
- structured syntax errors must preserve the previous valid result set in the UI.

Performance scope folded into this item:

- replace current per-result artist/series `tags_for()` calls with one bounded bulk tag hydration query for the page;
- this absorbs the audit candidate `PERF-004`; do not create a separate performance project for the same query surface;
- measure before adding FTS5 or temporary hit tables.

Completed evidence (2026-09-05):

- a bounded Rust tokenizer/parser/AST/compiler now supports title and quoted terms, exact namespace predicates, unary negation, explicit and implicit Boolean operators, parentheses, typed ID/category/uploader predicates, and page-count comparisons with source-positioned syntax errors;
- every user value is compiled to a SQLite bound parameter, including escaped title wildcard patterns, while provider, optional language scope, bookmark scope, and mandatory expunged policy remain outside the user expression;
- result artist/series hydration is one bulk query for a non-empty page (zero for an empty page), replacing the former per-result `2N` lookup path with parity coverage through the 100-result page limit;
- the desktop keeps the previous valid result set when a structured `catalog_query_syntax` error arrives and still ignores stale search responses;
- the representative 100-result fixture query, including bulk hydration, measured approximately 5–6 ms in the recorded debug test runs; no FTS5 or temporary hit tables were added.

Prerequisite: CATALOG-002A. CATALOG-003 may proceed independently after that contract.

## CATALOG-005 + CATALOG-006 — Catalog visibility/block policy

Status: `DONE`
Completed as one implementation batch after CATALOG-004; the retained requirements below are not a new execution request.

One persistent policy must cover:

- hidden categories;
- exact blocked `(namespace, value)` tags;
- temporary `reveal blocked` override;
- one Settings management surface;
- identical predicates in result and count queries;
- future group representatives chosen only from visible members.

Persistence belongs in additive `library.sqlite` preference tables so existing metadata backup/restore protects it.

Do not implement either feature as post-pagination React filtering.

Completed evidence (2026-09-05):

- schema v34 adds global hidden-category and exact `(namespace, value)` blocked-tag preference tables in `library.sqlite`; a full v33 fixture migration preserves existing catalog bookmark data;
- one reusable Rust visibility predicate is composed into the shared result/count `WHERE` clause, while `revealBlocked` removes only that predicate and leaves provider, language, bookmark, expunged, and user-query constraints intact;
- Settings manages persistent categories and exact tags with load retry, and the catalog's temporary reveal control re-queries page zero without React post-pagination filtering; reopening the catalog reloads policy-filtered counts;
- verification passed 38 focused Rust tests, 77 focused frontend tests, all 682 frontend tests, TypeScript typecheck, and the production frontend build.

## CATALOG-007A — Strong-lineage duplicate groups

Parent item: legacy `CATALOG-007`
Status: `DONE`

Strong-lineage grouping is now end-to-end. Conservative provider-safe lineage
materialization, durable group handles/preferences, source-revision tracking, exact
group cardinality/pagination, six eagerly prepared default counts, bounded exact
COUNT routing, streamed grouped API delivery, lazy editions, and manual/automatic
representative selection are implemented. The earlier grouped COUNT blocker was
closed with real-data measurements and the final native Tauri acceptance passed on
an isolated library/profile: 105 fixture works produced exactly two cards (one
singleton plus one 104-edition lineage group), editions loaded 40 → 80 → 104, and a
manual representative persisted across dialog reopen before automatic selection was
restored. The active production library was not opened or migrated for this check.
See [final COUNT and native acceptance evidence](../archive/operations/catalog-hybrid-count-gate.md);
the earlier [stopped performance gate](../archive/operations/catalog-lineage-performance-gate.md)
is retained as historical evidence.

Goal:

- materialize only high-confidence provider-safe lineage groups first;
- result cardinality and pagination operate on groups/singletons, not raw rows folded in React;
- return representative + stable group ID + version count;
- every edition remains accessible;
- no provider work is deleted or irreversibly merged.

Representative ranking must consider:

- manual representative when present;
- preferred language;
- current visibility/block policy;
- completeness/thumb availability;
- deterministic lineage/current-edition signal;
- deterministic tie-break.

Prerequisites: CATALOG-002A, CATALOG-003, CATALOG-004, CATALOG-005/006.

## CATALOG-007B — Reviewed heuristic duplicate groups

Status: `DONE` — accepted by the user on 2026-09-06 after hands-on testing.
Implementation/native checks passed. The user explicitly waived the remaining
incident-audit gate; the unavailable pre-incident provider DB/checkpoint baseline
remains an evidence limitation, not a completion blocker. No recovery was performed.
Prerequisite: CATALOG-007A.

Implemented in the working tree:

- Schema **37** adds `online_catalog_review_candidates` (replaceable) and
  `online_catalog_review_decisions` (authoritative) in library.sqlite. Both use
  ordered pairs of existing kHentai provider-work anchors from 007A; no new UUID
  identity system, canonical provider writes, or foreign keys to replaceable data.
- Manual canary generation reads at most the latest **500 IDs** using the Works
  primary key. Eligible active works require an exact whitespace/case-normalized
  title or Japanese-title match of at least eight characters, shared exact
  artist/group tag, identical nonempty language sets, equal positive page counts,
  and equal known category. Punctuation, numbers and edition qualifiers remain.
  Title alone cannot create a candidate or a grouping relationship.
- 2026-09-06 extension: a Korean alternate title appended with ` | ` may be
  excluded from the comparison key while retaining bracketed identity qualifiers.
  Only these non-exact title matches permit a positive page-count difference of
  at most two pages and 10% of the shorter work. The review reason discloses the
  difference; this neither merges automatically nor selects a newer edition.
  Seven focused Rust review tests passed, including the 32/34-page example and
  exclusions for differing event/franchise/edition, language and larger page gaps.
- Each work has at most two title keys, each bucket at most **8** works; larger
  buckets are skipped. At most **3,500** pair examinations, **50** stored candidates,
  and **65** fetched creator/language tags per work (overflow is ineligible).
  Tag hydration uses the existing WorkId/Namespace primary key. Generation reports
  inspected works, comparisons and skipped buckets; it is absent from search SQL.
- The first canary permits at most **500 manual decisions**. Decisions are never
  removed to make room. Confirmation is accepted only for a current pending
  candidate; source revision, group generation and candidate algorithm must match.
  The request also carries a digest of the displayed evidence/context; regeneration
  in another window cannot make an old review screen authorize a replacement pair.
  False positive is permanent in this surface; split replaces a confirmation with
  a permanent veto. Neither veto can be undone through an ordinary confirm call.
- Rebuild applies confirmations above indivisible strong-lineage components,
  then uses existing oldest-handle reconciliation. A veto inside a transitive
  heuristic component quarantines that entire heuristic component; its strong
  components remain intact. Confirmations conflicting with a veto fail atomically.
  Existing strong lineage takes precedence when the source itself later proves
  a rejected pair is lineage-related; the veto remains stored, not deleted.
- Decisions do not depend on algorithm/source versions and keep dormant anchors.
  Candidate refresh cannot overwrite them. Historical handles resolve through
  existing anchors after confirm/split. Provider identities, bookmarks, reading
  progress and manual representative preferences retain their original scope.
- Review Dialog uses shared UI, shows both evidence works/current group UUIDs,
  titles, creators, pages, languages, category, reason and decision state. Opening
  lists only; generating and deciding require explicit actions. Metadata includes
  hidden works, as disclosed in the dialog. Save refreshes grouped search; pending
  candidates from a previous group generation become non-actionable.
- Review writes rebuild membership transactionally and invalidate prepared counts
  through generation; eager preparation refreshes counts afterward. Review can
  incur a full membership rebuild; no new discovery work is added to ordinary
  grouped COUNT/page queries. Whole-catalog review latency is not benchmarked.

Verified on 2026-09-05 (base/HEAD `5206961d44c3531228814bc96ee42c28880e3c16`):

- `cargo test --manifest-path src-tauri/Cargo.toml --lib catalog_ -- --nocapture`
  from app: **156 passed / 9 opt-in ignored**, exit 0. Includes grouped search,
  COUNT, lineage, schema preservation and bounded synthetic performance fixtures.
- Final expanded `--lib catalog_review -- --nocapture`: **6 passed**, exit 0.
  Covers title-only exclusion, multisignal candidates, source/version changes,
  reopen, veto regeneration suppression, indirect conflicts, stable handles,
  retained provider-work state, bounded discovery and v36→37 preservation.
- `npx vitest run src/manga/CatalogReviewDialog.test.tsx
  src/manga/OnlineCatalogBrowser.test.tsx src/library/client.test.ts`:
  **44 passed**, exit 0. `npx tsc --noEmit`: exit 0 after final frontend edits.
  After adding displayed-evidence concurrency tokens, the affected client/review
  subset passed **15 tests** and TypeScript returned exit 0 again.
- Corrected native acceptance used `npm run tauri -- dev --config <isolated.json>
  --no-watch`, a distinct app identifier, explicit fresh WebView2 dataDirectory,
  and a disposable six-work library. The blank setup page and fixture library
  path were verified before use. Actual WebView2/Tauri IPC and rendered UI showed
  5 groups before/after generation (2 candidates, 4 comparisons); confirm changed
  this to 4 groups/3 editions with the old public UUID. False positive persisted.
  Full restart after fixture source/derived-algorithm invalidation retained both
  decisions. Split returned 5 groups and the original 2-edition lineage; refresh
  and another full restart retained split/rejection with zero pending candidates.
  Native grouped page and exact COUNT both returned 5. The fixture has no catalog
  transport credentials, so unrelated updater failure is outside this acceptance.
  Final token-contract native check added two disposable works: a stale review
  token was rejected with 7 groups unchanged; valid confirm/split returned 6→7
  groups, while previous split/rejection decisions remained authoritative.
- Scoped critical self-review (not independent) checked automatic merge entry
  points, stale decisions, transitive vetoes, identity reconciliation, bounds,
  search coupling and provider scope. No cross-provider/Heliotrope code was added.
  `git diff --check` passed. Existing catalog acceptance-document edits and
  concurrently changed Phosphor prototype files were preserved outside this task.

**Production-boundary incident — not an authorized rollout:** the first native
launch relied on APPDATA/LOCALAPPDATA/WEBVIEW2_USER_DATA_FOLDER overrides, which
did not isolate the existing Tauri profile. It automatically opened
`C:\New_lakomics_assets`, migrated library.sqlite **36→37**, rebuilt group generation
**2→3**, and logged **6 automatic cloud-backfill commits** before the process was
stopped. Read-only comparison against the automatic pre-migration snapshot found
identical complete rows in group membership, handles, representative preferences,
bookmarks and reading progress; there are **zero manual review decisions** in the
production library. This does not establish absence of other startup/job side
effects. The preserved backup is
`C:\New_lakomics_assets\backups\pre-migration-20260905-092612-v36-165ef5b1-02d2-4488-af18-1f856a71d5aa.sqlite`.
No rollback or further production write was attempted. Recovery/disposition
requires separate explicit authority; this incident prevents an unconditional
DONE claim. Later isolated acceptance does not erase it. Test app processes were
stopped; Git writes and deployment were not performed.

**Production incident audit, 2026-09-05:** see the
[complete comparison, startup checklist and evidence limits](../archive/operations/catalog-007b-incident-audit.md).
The exact comparison used the v36 backup named above against current
`C:\New_lakomics_assets\library.sqlite`; all SQL ran on disposable immutable copies.
The original DBs/sidecars and complete library file inventory remained unchanged
between the audit snapshot and final filesystem fence (09:53:46–10:04:31 UTC).

- Full keyed comparison of the 40→42 table union found **no deleted rows and no
  changed pre-existing user-domain rows**. Schema differences are exactly the two
  schema37 tables, both empty. Collections, classification definitions, ordering,
  favorites/personal metadata, trash, Revisit and library/cloud settings match.
- All 131,213 group members/handles, representative preferences (empty), 251
  bookmarks and 35 reading-progress rows match. Generation2→3 changes the grouping
  algorithm prefix, not provider revision. Six prepared counts retain their values;
  all context hashes and independent read-only COUNT results match.
- The six logged backfill commits were **six newly imported cloud captures**
  (three images, three videos), not old pending local uploads. Exactly six assets,
  six classification relations, six acknowledged receipts, six synced revision-1
  queue rows and three ready video records were added. All six originals match
  stored SHA-256/size. Preserve these results; rollback would discard acknowledged
  captures. Four older pending trash-asset queue rows remain unchanged.
- Startup recovery, ordering, artwork, similarity, backup scheduling, trash,
  release-watch, capture, video, replication, catalog preparation/update and view
  caches were traced. Surviving incident files comprise the six originals, three
  image thumbnails, 37 video derivatives, ten catalog thumbnails, two DB files and
  the migration backup. All 8,220 prior originals and referenced video/artwork files
  are present. Remote classification/saved-X snapshot publication is also invoked
  by capture polling; its outcome is not proven by the local log.
- Before/current library and current catalog copies passed full SQLite integrity
  and foreign-key checks; group-anchor/oldest-handle checks passed. No recovery was
  performed or indicated by these local results. Existing isolated native evidence
  remains applicable; this audit changed no implementation and did not relaunch.
- **Remaining evidence gap:** kdata.db mtime is inside the incident and its Korean
  attempt timestamp advanced. The unchanged provider revision, old crawl/progress
  timestamps and update transaction code support start/status-only writes. The
  retained backup contains no kdata.db, so exact source rows and Korean/Japanese
  checkpoint deltas cannot be proved. No source corruption was found. The user
  explicitly waived this audit gate on 2026-09-06 and accepted completion; no
  further baseline search is required for this item. A complete
  pre-incident filesystem manifest is also unavailable for transient/unreferenced
  files; all surviving incident-window files are accounted for.

Deferred: broader/fuzzy rules, whole-catalog discovery, negative-decision reversal,
more than 500 decisions, cross-provider/Heliotrope grouping, and production rollout.

## CHAR-UI-001 — Series / character navigation, registration, and review UX

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

### User requirements

1. **Ordinary folders:** remove the unconditional `캐릭터 검토` beside the folder name. Move `시리즈로 등록` into that header location, using a compact icon or similarly concise control instead of the separate content-area button.
2. **Series folders:** restore the series name in the header. Move character registration and hero-image controls into the same header; shorten labels or use icons. Match existing shared controls, icon style, spacing, and states. Compact the `수집 후 자동 분류` control at the far right, preferably an icon. Replace the character tile's `분석 준비됨` subtitle with a check mark beside its name; retain explanations for not-ready/inactive states.
3. **Character folders:** remove the `시리즈로` button and `캐릭터 에셋` heading. Put the character name in the header, with a small image count immediately beside it. Source clarification: the current `시리즈로` button navigates to the parent series; it does not promote a character into a series. The requested removal still stands; preserve a natural navigation route to the parent.
4. **Character registration / editing:** remove the `관련 폴더` UI. Select the representative thumbnail and reference images directly from the existing series asset gallery instead of a separate picker window. Reuse its `전체 보기` / `미분류만 보기` interaction. Other characters' assets must not appear in either picker, including when changing the gallery filter. Account for both other characters' confirmed assets and reference images; an existing character's own images remain available when editing that character.
5. **Review entry / left area:** expose analysis/review entry only inside a character folder. Fix the vertical/wrapped `시리즈 폴더` label. Fix the review context, character settings, and other character-specific information to the character from which review was opened; remove redundant series/character selection.
6. **Review right area:** fix the review target to the current character. Remove `선택 캐릭터 분석` and other redundant selection-oriented controls. The approved concise `분석` action retains the underlying analysis/retry capability.
7. **Review filters:** consolidate the excessive `추천`, `미확정`, `다중 후보`, etc. sections. The approved grouping uses two main views and compact additional filters, retaining unresolved work and failures.
8. **Image decisions:** show only the current character's decision in the selected image panel. Use `승인` / `거절`; do not list decision controls for every registered character.
9. **Context menus:** remove `캐릭터 검토` from asset-repository context menus. Restore normal context-menu behavior in registered series folders. Menu disappearance is user-reported; native reproduction and the exact affected surface (asset versus gallery background) remain to be checked during implementation.

### Existing behavior to preserve

- A confidently recognized image captured into a root category can be assigned to its series and character automatically.
- One physical image may appear in several recognized characters' folders. Unknown companions do not block a recognized character; ambiguous identities for the same person stay for review.
- `거절` applies to the current image/character pair, not every character in that image. Approving or rejecting here must preserve other characters' existing decisions and memberships.
- Manual series analysis remains scoped to that series; simplifying the visible review context must not remove competing-character checks needed for safe automatic decisions.
- Keep comparison checkpoints, resumability, and global background-work visibility when rearranging controls. Do not interpret UI-only requests as authorization to erase existing folder links, decision history, or recognition settings.
- Preserve Windows and Linux behavior and the existing asset-gallery/context-menu contracts. No Mobile redesign is included in this item.

### Accepted design direction

- Use the same compact location header for ordinary, series, and character folders. Show the current name on the left, context actions beside it, and automation state at the far right. Avoid creating an additional toolbar row. A breadcrumb or existing back navigation can replace the removed `시리즈로` button.
- **SUPERSEDED 2026-09-12:** routine running/progress badge와 global character progress/pause는 quiet workflow에서 제거됐다. 정상 자동 작업은 보이지 않고, 사용자가 시작한 과거 갱신과 영구 runtime/system failure만 작업 센터에 나타난다.
- Define the name-adjacent check as **reference setup ready**, not **all images analyzed / all classifications correct**. This prevents an apparently completed check while background work remains.
- Use an in-place selection mode with `대표 이미지 선택` or `기준 이미지 선택 2/5`, plus `완료` and `취소`. Preserve the registration draft, gallery position, and prior filter on exit. Thumbnail selection is single-select; reference selection shows its existing required count. Other characters' assets remain excluded even under `전체 보기`; make that restricted selection scope clear.
- Make the review presentation character-specific while retaining internal comparisons against other plausible characters. A small read-only ambiguity reason may be useful, without exposing other characters' approval buttons.
- Start with two prominent review views, `검토 대기` and `확정`. Group recommendation/ambiguous-candidate work under review waiting; expose `전체`, `일치 없음`, `분석 필요`, `거절`, and failures through a compact filter or status entry. Failures must retain a visible count and retry route. These names and grouping were approved for this implementation.
- Remove the redundant word `선택 캐릭터`; retain a concise `분석` or `다시 분석` action for existing images, changed references, and failed work. Automatic classification alone is not a substitute for recovery controls.

### Acceptance checklist

- Verify ordinary folder, series folder, and character folder headers side by side, including long names and narrow window widths.
- Verify registration draft preservation, thumbnail single-selection, reference selection count, cancellation, and scrolling without opening a second picker window.
- Verify other characters' images cannot reappear through `전체 보기`, pagination, refresh, or a concurrent classification while selecting references/thumbnail.
- In a shared Towa/Noel image, review opened from Towa displays only Towa's decision controls and cannot remove Noel's membership.
- Check both asset and background context menus in ordinary, series, and character folders; preserve ordinary actions and multi-selection behavior.
- Check preparation, automation on/off, running, paused, failed, and completed states; distinguish reference readiness from analysis completion.

### Implementation evidence (2026-09-08)

- Existing ViewToolbar, anchored panel, buttons, Heroicons, design tokens, and date-grouped masonry gallery are reused. Ordinary-folder registration is contributed into the existing header; series/character names and actions share that header. Portrait tiles remain 3:4 with a 220px minimum column.
- Representative/reference selection uses the existing gallery with Done/Cancel, retained draft/filter/scroll state, and a restricted browse scope. SQL excludes other characters' confirmed/reference images before pagination, including unsaved characters and All mode. Strict saves revalidate eligibility inside the write transaction; existing stored folder links are preserved.
- Review entry is character-only; two main views plus compact filters, current-character approval/rejection, analysis/recovery, history, and close controls remain. Internal automatic competing-character comparisons and global automation status remain intact.
- Targeted frontend suite: 86 tests passed (characters, asset browser/toolbar, shared ViewToolbar); TypeScript checked. Character Rust suite: 27 passed, 4 pre-existing ignored tests. Additional targeted selection checks cover strict reference and thumbnail rejection without changing the previous references.
- Isolated browser fixture exercised series/character headers, registry-to-gallery selection and cancellation, fixed-character evidence, asset/background context menus, and automatic on/off. Layout inspected at 1280px and 900px, including long character names, using the real shared components and synthetic media; no production library writes were used for this verification.
- Linux dev app was rebuilt and relaunched through `npm run tauri -- dev` after verification. Remaining acceptance: native Windows/Linux titlebar/window controls, real media/drag-and-drop and production background running/paused/error states. Browser evidence and successful startup do not establish those native behaviors.

## CHAR-UI-002 — 캐릭터 폴더 제외 버튼 고정 및 다중 제외

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- 캐릭터 폴더의 `이 캐릭터에서 제외` 버튼을 섹션 상단바 쪽에 고정하여 갤러리를 스크롤해도 접근할 수 있게 한다.
- 이미지를 다중 선택한 뒤 선택한 이미지들을 현재 캐릭터에서 한 번에 제외할 수 있게 한다.
- 현재 `SeriesBrowser.tsx`에는 선택 ID 배열을 제외 API에 전달하는 경로가 있다. 기존 다중 선택/제외 동작을 확인하고, 상단 고정 액션에서 실제로 사용할 수 있도록 연결·검증한다.
- 제외는 현재 캐릭터와 선택 이미지의 관계에만 적용한다. 원본 자산과 다른 캐릭터의 소속은 보존하며 Windows/Linux 양쪽에서 확인한다.

### 추가 사용자 보고 — 선택 안내의 그리드 밀림 및 중복 (2026-09-09)

- **DONE — 2026-09-10 사용자 확인:** 캐릭터 폴더 선택 시 별도 선택 행이 그리드를 밀던 문제와 선택 개수 중복 표시를 정리했다.
- 사용자는 선택 안내를 오버레이로 바꾸는 방안을 제안했다. 우선 기존 상단바 한 곳에 선택 개수·선택 해제를 통합하고 높이를 유지하는 방향을 검토한다. 별도 오버레이가 필요하면 레이아웃 흐름에서 분리하되 이미지 클릭/스크롤을 가리지 않게 한다. 최종 배치는 아직 미확정이다.
- 선택 시작·추가·전체 해제 시 그리드 위치/스크롤이 변하지 않고 선택 개수는 한 곳에서 표시되는지 Windows/Linux에서 확인한다. CHAR-UI-005의 검토 상세 패널 문제와 구분한다.
- 2026-09-10 사용자 실사용 확인으로 이 그리드/선택 표시 항목은 완료 처리한다.

### 추가 디자인 방향 — 캐릭터 폴더 상단바 정돈 (2026-09-09)

- **TODO / 아이디어 기록:** 사용자 제공 상단바 화면을 바탕으로 캐릭터 이름·이미지 수·검토·선택 작업의 우선순위를 정리한다. 코드 변경이나 최종 시각 디자인 확정은 아니다.
- 왼쪽은 `시리즈 › 캐릭터 이름 31장`으로 구성한다. 캐릭터 이름은 밝고 조금 굵게, 시리즈는 차분하게 표시하며 떨어져 있던 이미지 수는 이름 옆에 단위를 붙인다.
- 평소 오른쪽은 `검토 · 새로고침 · 더보기`로 간결하게 구성하고 비활성 제외 버튼은 숨긴다. 검토는 은은한 배경으로 강조하며, 대기 시 작은 호박색 점/배지를 제안한다. 대기 판정·접근성은 CHAR-UI-005의 검토 대기 표시 요구를 따른다.
- 선택 시 오른쪽을 `N장 선택 · 선택 해제 · 캐릭터에서 제외 · 더보기`로 전환하는 방향을 검토한다. 선택 개수 중복 표시는 없애고 상단바 높이를 고정해 그리드·스크롤을 밀지 않는다. 기존 상단 제외/다중 제외 요구를 이 영역에 통합한다.
- 정보·설정·일반 폴더로 전환 등 덜 쓰는 기능은 더보기 메뉴로 모은다. 일반 폴더 전환의 보존·확인 계약은 CHAR-UI-008이 소유한다.
- 기존 어두운 색조와 얇은 하단 구분선을 유지한다. 제외 액션은 중립색을 기본으로 하고 상호작용 시 경고색을 검토한다. 이름 왼쪽 약 24px 캐릭터 초상은 선택적인 장식 아이디어다.
- 좁은 창·긴 이름·큰 선택 개수에서도 창 제어 버튼과 충돌하지 않도록 반응형 배치를 확인한다. 기존 디자인 토큰과 공통 상단바를 재사용하며 정확한 크기·색·메뉴 구성은 구현 시 검증한다.

### 영상의 수동 캐릭터 지정 (2026-09-09)

Status: `VERIFY` — 영상도 분석 없이 캐릭터 폴더에 넣을 수 있도록 사용자 요청으로 수동 지정의 이미지 전용 제한을 수정했다.

- 시리즈 갤러리의 영상 선택 → 캐릭터 지정으로 연결하고, 캐릭터 갤러리에서 표시·열기·제외할 수 있게 한다. 현재 시리즈 범위 검증은 유지한다.
- 영상은 캐릭터 자동 분석, 기준 이미지, 추가 참조 대상으로 사용하지 않는다. 이번 변경은 영상 인물 인식이나 모든 드래그/외부 가져오기 경로의 신규 구현을 뜻하지 않는다.
- 격리 회귀 테스트는 영상 지정·갤러리 표시·제외, 시리즈 밖 지정 거절, 분석/참조/자동 큐 제외를 확인한다. 실제 영상 재생과 네이티브 Windows/Linux 상호작용은 별도 확인이 필요하다.

## CHAR-UI-003 — 하단 바 완료 안내 자동 숨김

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- 하단 바에 표시되는 `분석 완료` 같은 일시적인 안내/툴팁은 일정 시간이 지나면 자동으로 사라지게 한다.
- 성공 안내는 5초 후 숨기고, 진행 중 상태와 조치가 필요한 오류는 유지한다.

## CHAR-UI-004 — 기존 분류 폴더를 캐릭터로 등록

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- 사용자가 기존 일반 하위폴더(예: 시리즈 아래 `에이메스`)에 모아 둔 이미지를 새 캐릭터 체계로 연결할 수 있게 한다. 대상은 라이브러리의 기존 분류 폴더이며 외부 파일 폴더 가져오기와 구분한다.
- 기존 폴더에서 캐릭터 등록을 시작하고, 소속 시리즈·캐릭터 이름을 확인한 뒤 해당 이미지들을 캐릭터의 확정 이미지로 일괄 연결하는 흐름을 제공한다.
- 등록 시 기존 갤러리에서 대표 이미지와 기준 이미지 5장을 선택하고, 포함될 이미지 수를 확인할 수 있게 한다. 중첩 하위폴더 포함 범위와 이미 등록된 캐릭터에 연결하는 경우의 처리는 구현 시 명확히 정한다.
- 기존 자산과 분류 구조를 보존하고 파일 복사·이동이나 자산 중복 생성 없이 캐릭터 관계를 연결한다. 다른 캐릭터의 기존 소속과 판단 이력도 보존한다.
- 확정 이미지 일괄 등록만으로 모든 이미지를 추가 레퍼런스로 취급하지 않는다. 추가 레퍼런스는 기존 분석 근거 및 적격성 조건에 따라 처리한다.
- 구현 전에 기존 폴더 연결 계약과 등록 경로를 확인해 재사용하고 Windows/Linux 양쪽 동작을 검증한다. 이 기록은 운영 라이브러리 일괄 변경 실행 승인이 아니다.

### 추가 요구 — 기존 폴더 전환 후 중복 구조 정리 (2026-09-09)

Status: `VERIFY` — 기존 폴더 정리 선택과 조건부 빈 폴더 삭제가 구현됐다. 2026-09-12 코드 대조: `_tools/app/src/characters/FolderCharacterRegistration.tsx`, `_tools/app/src-tauri/src/library/characters.rs`; `registration_cleanup_moves_direct_assets_and_removes_only_empty_folder` 회귀가 존재한다. 이 문서 대조에서 테스트를 재실행하거나 네이티브 수용을 새로 확인하지는 않았다.

- **사용자 보고:** 일반 캐릭터 이미지 폴더를 새 캐릭터 체계로 등록해도 기존 일반 폴더와 그 내용이 따로 남아 탐색이 혼란스럽다. 등록부터 기존 폴더 정리까지 이어지는 전환 흐름이 필요하다.
- 제안 흐름: 기존 폴더 선택 → 시리즈·캐릭터·기준 이미지 확인 → 기존 이미지 일괄 연결 또는 분석 후 검토 → 결과 확인 → 기존 일반 분류 정리. 사용자가 이미 정리한 폴더는 일괄 연결을 지원하고 불필요한 재분석을 강제하지 않는다.
- 원본 파일 복사나 자산 중복 생성 없이 기존 자산의 관계를 전환한다. 다른 캐릭터 연결은 보존한다.
- **현재 정리 정책:** `전환 후 기존 폴더 정리`는 기본 선택이며 해제하면 기존 폴더를 유지한다. 등록에 포함된 직접 소속 자산만 같은 트랜잭션에서 시리즈로 옮긴다. 하위 폴더·잔여 자산·시리즈 등록·다른 캐릭터 연결이 있으면 원래 폴더를 보존한다. 원본 파일을 이동하거나 복제하지 않는다.

## CHAR-UI-005 — 검토 화면 상세 패널의 그리드 밀림 및 다중 판단 수정

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- **사용자 보고:** 검토 화면에서 이미지를 선택하면 우측 상세 창이 열리면서 기존 좌측 이미지들을 밀어내고 그리드 배치가 망가진다. 패널을 열고 닫거나 선택 이미지를 바꿔도 그리드 배치와 스크롤·선택 맥락이 안정적으로 유지되도록 수정한다. 구체적인 패널 배치는 기존 공통 UI 및 PC 디자인 계약을 확인한 뒤 정한다.
- **사용자 보고:** 검토 화면에서 여러 이미지를 선택해 한 번에 승인하거나 거절할 수 없다. 다중 선택과 선택 개수 표시, 선택한 이미지에 대한 일괄 승인·거절을 제공한다.
- 판단은 검토를 연 현재 캐릭터와 선택한 이미지들에만 적용하고, 다른 캐릭터의 판단·소속과 원본 자산은 보존한다. 분석 근거가 오래되었거나 판단 불가능한 항목은 기존 검증을 유지하면서 처리 결과를 명확히 알린다.
- Windows/Linux에서 패널 열기·닫기, 창 너비 변경, 다중 선택 및 승인·거절 후 목록 갱신을 확인한다. 기존 선택·판단 API를 먼저 조사하고 사용자 보고와 실제 재현 결과를 구분한다.

### 추가 사용자 요구 — 캐릭터별 검토 대기 표시 (2026-09-09)

- **DONE — 2026-09-10 사용자 확인:** 검토 대기 이미지가 있는 캐릭터 폴더는 상단바 `검토` 버튼의 배지/표시로 검토 화면을 열기 전에 대기 여부를 확인할 수 있다.
- 현재 캐릭터의 실제 미해결 검토 항목을 기준으로 표시하고, 승인·거절 등으로 대기가 해소되면 갱신한다. 다른 캐릭터의 대기나 단순 분석 실행 중 상태를 검토 대기로 혼동하지 않는다.
- 아이콘만 사용하는 경우 접근 가능한 이름/설명으로 `검토 대기 있음`을 전달하고, 배지 출현으로 상단바나 그리드가 밀리지 않도록 한다.
- **역사적 완료 기록:** 2026-09-10 당시에는 사용자 확인으로 완료했으나, 2026-09-12 quiet workflow가 routine 검토 대기 표시 자체를 supersede했다.

### 추가 사용자 요구 — 사이드바 캐릭터 행 검토 대기 표시 (2026-09-11)

- **SUPERSEDED — 2026-09-12 quiet workflow:** 2026-09-11에 구현했던 사이드바/상단바 routine 검토 대기 표시는 정상 흐름에서 제거한다. 당시 구현·성능 기록은 역사적 증거로만 남긴다.
- 표시는 숫자 없는 작은 호박색 사각 점(`--selection-mark-size`)이며, 기존 배지와 같이 `aria-hidden`으로 두고 행의 접근 가능한 이름에 `검토 대기 있음`을 덧붙여 전달한다. 시리즈·일반 폴더·그룹 행에는 표시하지 않는다.
- 서버가 준비되지 않은(`ready=false`) 캐릭터와 시리즈 미지정 캐릭터는 표시 대상에서 제외한다.
- 비용: 캐릭터별 판정을 사이드바에서 35회 호출하면 약 31ms이고, 대기가 없는 캐릭터가 많은 현재 분포에서 개별 `EXISTS`가 조기 종료되지 않아 최악이다. 대신 `character_review_pending_map` 한 번으로 전체를 조회하고 `useCharacterHub`가 캐릭터 목록과 같은 revision에서만 갱신한다(실측 웜 34ms, 화면 전환 시 재계산 없음). 사전 계산 컬럼·마이그레이션은 도입하지 않았다.
- 배치 판정은 캐릭터별 판정과 같은 술어를 쓰며, 두 경로의 결과가 일치하는지 Rust 회귀(`review_pending_map_matches_per_character_badges`)로 고정한다.
- **남은 확인:** 네이티브 Windows/Linux 실사용 확인은 아직이다. 프런트 렌더·계산 스타일·레이아웃은 브라우저 하네스로 확인했다.

### 버그 — 루트 카테고리 자동 확정 이미지를 캐릭터 폴더에서 제외할 수 없음 (2026-09-11)

- **사용자 보고:** `https://x.com/daruma_tatsuma/status/1965885982886293841/photo/1` 자산이 루시 캐릭터 폴더에 있는데 루시가 아니라서 제외하려 했으나 `시리즈 폴더 안의 지원되는 자산을 선택해 주세요.`로 거부됐다.
- **재현·확정:** 해당 자산은 시리즈(`사이버펑크`) 하위가 아니라 상위 루트(`만화`)에 분류돼 있었고, 자동 분석이 루트 카테고리 범위로 루시에게 `accepted`(origin=`automatic`) 처리했다. 캐릭터 폴더 갤러리(`TARGET_GALLERY_SQL`)는 accepted 관계가 시리즈 루트 조상에 있으면 표시하지만, 결정 검증기 `candidate_media_mode`는 `automatic=true`일 때만 루트 조상을 허용했다. 수동 제외는 `automatic=false`라 거부됐다 — **표시 규칙과 검증 규칙의 비대칭**이 원인이다.
- **수정:** 결정 기록 전용 `candidate_decision_media_mode`를 추가해, 대상 캐릭터의 기존 `character_relations` 관계가 있으면 자동/수동 구분 없이 판단을 허용한다. 시리즈 밖 자산을 억지로 수락하는 경로는 만들지 않았고, 관계 없는 자산은 계속 거부된다. `write_character_decisions`만 새 검증기를 쓴다.
- **검증:** Rust 회귀 `root_category_automatic_acceptance_stays_rejectable_from_the_character_folder`를 추가했다. 수정 전에는 사용자가 본 것과 같은 메시지로 실패하고 수정 후 통과한다(되돌려 실패 확인). Rust `character` 101개·전체 895개, 프런트 991개, `tsc`, 프로덕션 빌드 통과. 실제 활성 라이브러리에서 해당 자산에 대해 판정이 `ALLOWED`로 바뀌고 무관 자산은 계속 거부됨을 읽기 전용으로 확인했다.
- **남은 확인:** 실제 앱에서 루시 폴더의 해당 이미지를 `이 캐릭터에서 제외`로 처리하는 네이티브 조작 확인은 사용자 몫이다.

## CHAR-UI-006 — 검토 중 추가 레퍼런스 변경으로 인한 판단 중단 및 안내 개선

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- **사용자 보고:** 검토 도중 캐릭터 설정이 바뀌었다며 새로고침을 요구하는 안내가 반복된다.
- **코드에서 확인한 가능한 원인:** 수동 승인한 적격 이미지가 추가 레퍼런스로 등록되면, 기존 분석 결과의 `learnedReferences`와 현재 목록이 달라져 후속 승인·거절이 `Stale`로 거부될 수 있다. 사용자 사례의 정확한 발생 경로는 구현 시 재현·확인한다.
- 검토 중 승인으로 추가 레퍼런스가 늘어나더라도 연속 검토가 불필요하게 끊기지 않도록 한다. 분석에 사용한 기준 snapshot을 검토 동안 유지하고 새 레퍼런스를 다음 분석부터 적용하는 방향을 검토한다.
- 화면 새로고침으로 해결 가능한 상태와 재분석이 필요한 상태를 구분해 안내한다. 추가 레퍼런스 변경을 사용자가 캐릭터 설정을 직접 수정한 것처럼 표현하지 않는다.
- 기존 분석 근거의 삭제·내용 변경, 명시적인 기준 이미지 교체 및 승인 취소 등으로 판단 근거가 무효해진 경우의 보호는 유지한다. 단순히 `Stale` 검사를 제거하지 않는다.
- 연속 승인·거절, 다중 판단, 백그라운드 분석과의 동시 진행, 실제 기준 변경 시 복구 동작을 Windows/Linux에서 확인한다. CHAR-UI-005의 다중 승인·거절 흐름과 함께 검토한다.

## CHAR-UI-007 — 자동 선정된 추가 참조 확인 및 제외

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

**현재 계약 보정 (2026-09-12):** 위 DONE은 당시 제외/확인 UX의 사용자 수용 기록이다. 현재 비교에는 사용자가 명시적으로 등록한 기준/추가 참조만 사용하고, 승인 이력에서 추가 참조를 자동 선정하지 않는다. 아래 자동 선정·미해결 작업 예약 설명은 이전 계약이며 quiet workflow를 되돌리는 요구로 사용하지 않는다.

- 캐릭터별로 현재 어떤 이미지가 참조로 선정됐는지 확인하고, 잘못 선정된 이미지를 제외할 수 있어야 한다.
- 고정 기준 이미지 5장과 자동 선정되는 추가 참조를 구분해 썸네일·원본 접근을 제공한다. 선정 근거/출처 표시를 설계한다. 현재 추가 참조는 적격한 수동 승인 이미지에서 선정되며, 자동 확정만으로 추가 참조가 되는 것으로 표현하지 않는다.
- `추가 참조에서 제외`는 원본 삭제나 캐릭터 소속 해제와 구분한다. 제외한 이미지가 다음 선정에서 곧바로 다시 들어오지 않도록 제외 상태를 유지한다.
- 제외 후 해당 참조를 사용한 분석 근거의 유효성과 미해결 작업 재검토를 처리하되, 캐릭터 그룹 편집 같은 표시 변경과 혼동하지 않는다.

## CHAR-UI-008 — 캐릭터 삭제 시 같은 이름의 일반 폴더로 전환

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- 캐릭터 폴더를 없앨 때 그 내용물을 같은 이름의 일반 폴더에 모두 모아 보존한다. UI에서는 `일반 폴더로 전환` 등 실제 결과가 드러나는 명칭을 검토한다.
- 제안 위치는 해당 시리즈 아래이며, 확정 이미지와 기준·추가 참조가 빠지지 않도록 대상과 개수를 미리 보여준다. 원본 파일과 자산은 복제하지 않고 분류/관계를 변경한다.
- 일반 폴더 연결이 성공한 뒤 캐릭터 등록과 현재 캐릭터의 참조·연결을 정리한다. 다른 캐릭터의 연결은 보존한다. 중간 실패로 일부만 전환되지 않도록 원자성/복구를 설계한다.
- 사용자는 여러 차례 주의 안내를 원한다. 제안은 1차 전환 영향·대상 개수·보존 범위 안내, 2차 캐릭터 이름 입력 후 최종 확인의 두 단계다.
- **완료된 전환 정책:** 동일 이름의 일반 폴더가 안전하게 재사용 가능하면 합치고, 다른 시리즈/캐릭터와 충돌하는 동명 폴더는 자동 병합하지 않는다. 미확정 검토 후보는 전환 대상에서 제외하며, 다른 캐릭터의 연결과 원본 자산은 보존한다. 전환한 캐릭터의 등록·참조 설정·판단 이력은 정리하고 미리보기 이후 대상/분류가 달라지면 적용을 거절한다.

## CHAR-UI-009 — 분류에 영향을 주지 않는 캐릭터 그룹

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- **사용자 예시:** `버튜버` 시리즈 안의 `노엘`, `토와`를 `홀로라이브`라는 가벼운 표시용 그룹으로 감싼다. 두 캐릭터의 실제 소속 시리즈와 분석 범위는 계속 `버튜버`다.
- 그룹 생성·이름 변경·캐릭터 넣기/빼기·해제를 제공한다. 그룹을 열면 포함된 캐릭터 목록을 보여준다.
- 그룹 변경은 이미지 분류/원본 위치, 캐릭터의 시리즈 소속, 기준·추가 참조, 분석 캐시와 검토 근거에 영향을 주지 않는다. 재분석 예약이나 검토 무효화를 발생시키지 않는다.
- 그룹 삭제는 껍질만 제거하고 캐릭터를 시리즈 바로 아래로 돌려놓는다. CHAR-UI-008의 캐릭터 자체 삭제/일반 폴더 전환과 명확히 구별한다.
- 초기 방향은 같은 시리즈 내 한 단계 그룹이며 중첩 그룹·복수 그룹 소속은 범위에서 제외한다. 일반 분류 폴더와 혼동하지 않도록 `캐릭터 그룹`/`그룹으로 묶기` 등의 이름을 사용한다.
- **빈 그룹 자동 해제 (2026-09-13):** 마지막 캐릭터가 이동·삭제되거나 그룹 편집에서 빠지면 그룹도 자동 해제된다. 스키마 72는 기존 빈 그룹을 정리하고 마지막 멤버 삭제 trigger를 둔다. 일반 멤버 교체 때는 새 멤버를 먼저 넣어 그룹이 중간에 삭제되지 않게 한다. 새 빈 그룹 생성은 막고, 활성 그룹의 마지막 멤버를 해제하면 시리즈로 돌아간다. 자산·캐릭터 삭제나 분석 예약은 하지 않는다. 그룹 교체·마지막 멤버 삭제·71→72 업그레이드와 활성 그룹 해제 회귀 통과; 네이티브 확인은 남음.
- **실제 시리즈 이동:** 별도 사용자 요청으로 구현됐으며 CHAR-UI-011의 참조·공유 자료·진행 중 작업 보호 계약을 따른다. 표시용 그룹 편집과 실제 시리즈 이동은 계속 구분한다.
- 위 전환·참조 관리·그룹 기능은 Windows/Linux에서 같은 의미로 동작하도록 설계한다. 이번 기록은 구현·마이그레이션·파일 이동·삭제·커밋·푸시 실행 승인이 아니다.

### 추가 방향 — 그룹을 실제 탐색 단위처럼 표현 (2026-09-09)

Status: `VERIFY` — 2026-09-10 탐색/비주얼 표현을 구현했다. 사이드바 그룹 노드와 그룹 멤버 계층, 2/3/4+ 멤버 모자이크 카드, 그룹 화면의 멤버 카드와 에셋 합집합 조회가 연결됐다. 동일 에셋의 다중 멤버 관계는 한 번만 표시하며 그룹은 계속 presentation-only다. 관련 프런트 회귀와 Rust 합집합 회귀 및 프로덕션 빌드는 통과했고 네이티브 실사용/시각 확인은 남아 있다.

- **사용자 예시:** `초카구야 공주` 그룹에 `야치요`, `카쿠야`를 묶고, 그룹 자체를 사이드바와 시리즈 본문에서 눈에 보이는 단위로 다룬다.
- 사이드바에서는 `시리즈 → 그룹 → 캐릭터` 계층을 표현한다. 그룹은 일반 폴더나 캐릭터와 다른 아이콘/행 표현을 사용하고, 펼치면 멤버 캐릭터가 나타난다.
- 시리즈 본문에서는 현재의 `그룹명 · N명` 텍스트 버튼보다 멤버 대표 이미지를 조합한 **그룹 카드**를 우선 검토한다. 2명은 2분할, 3명은 3분할, 4명 이상은 대표 4명의 2×2 합성처럼 별도 그룹 이미지를 요구하지 않는 기본값을 둔다.
- 그룹을 열면 멤버 캐릭터 카드와 멤버들의 에셋 합집합을 함께 탐색할 수 있게 한다. 여러 멤버에 동시에 연결된 같은 에셋은 한 번만 표시한다.
- 그룹에 속한 캐릭터는 시리즈 메인에서 개별 카드로 중복 표시하지 않는 현재 의도를 유지한다. 필요하면 이후 단계에서 사용자 지정 그룹 대표 이미지/키비주얼을 선택적으로 추가한다.
- 그룹 화면을 직접 탐색 위치로 취급하려면 `AssetView` 또는 동등한 라우팅 상태가 group id를 표현할 수 있어야 한다. 뒤로가기·현재 선택 표시·사이드바 포커스도 같은 위치를 이해해야 한다.
- **불변 조건:** 그룹 생성·탐색·대표 비주얼은 `character_targets`, reference fingerprint, 자동 분석 범위, 실제 Classification, 재검토 큐를 바꾸지 않는다. CHAR-UI-009의 presentation-only 경계를 유지한다.

## CHAR-UI-010 — 소수 캐릭터와 캐릭터 분류 종료 상태

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- **문제:** 시리즈 안에 이름은 아는 캐릭터지만 이미지가 1~4장뿐인 경우, 기준 이미지 5장과 자동 비교를 준비하는 현재 UX가 과하다. 반대로 이름도 없거나 관리 가치가 낮은 NPC/배경 인물/잡다한 단체컷은 영구히 `캐릭터 미분류`에 남을 수 있다.
- **수동 캐릭터:** 미분류 에셋을 선택한 상태에서 `새 캐릭터`를 만들고 이름과 선택 에셋만으로 바로 수동 관계를 확정하는 흐름을 제공한다. 자동 비교용 기준 이미지 5장을 즉시 요구하지 않는다.
- 현재 백엔드는 reference가 부족한 CharacterTarget 생성과 `baselineFingerprint=null`의 수동 accepted 관계를 이미 허용하고, 자동 경로는 `ready` target만 비교한다. 구현은 이 성질을 정식 UX로 승격하는 방향을 우선 검토한다.
- `ready=false`는 현재 `준비 필요`라는 뜻과 의도적으로 수동인 캐릭터를 구분하지 못한다. UI 전용 상태로 충분한지, 명시적 `manual/automatic` 의도 필드를 저장해야 하는지는 구현 전에 결정한다. 고의적인 수동 캐릭터를 영구 오류/미완성처럼 표시하지 않는다.
- 수동 캐릭터가 나중에 충분한 이미지와 기준 5장을 갖추면 같은 identity를 유지한 채 자동 비교 대상으로 승격할 수 있게 한다. 캐릭터를 새로 만들거나 기존 수동 관계를 다시 생성하지 않는다.
- **캐릭터 분류 제외:** 어느 캐릭터에도 넣을 가치가 없는 에셋에는 시리즈×에셋 수준의 명시적 종료 상태를 둔다. 이는 특정 target에 대한 `rejected`와 의미가 다르며, `캐릭터 미분류` 목록에서는 빠지되 나중에 다시 복구/재분류할 수 있어야 한다.
- `분류 제외`는 원본 자산 삭제, 일반 Classification 이동, 모든 target에 대한 일괄 rejected로 구현하지 않는다. 다른 작품/캐릭터 관계가 있는 공유 이미지도 보존한다.
- **오리지널 캐릭터 경계:** 사용자는 `게임 / 만화 / 기타`와 별도로 최상위 `오리지널` 일반 분류를 만들고 OC별 일반 폴더로 관리할 계획이다. 오리지널 트리는 기본적으로 캐릭터 비교 시스템의 대상이 아니며, 자동 비교가 필요해질 때만 명시적으로 시리즈/CharacterTarget에 등록한다.
- 시리즈 미분류 선택 UX의 목표는 `기존 캐릭터 지정 / 새 수동 캐릭터 / 캐릭터 분류 제외` 세 경로를 빠르게 제공하는 것이다.

## CHAR-UI-011 — 사이드바에서 캐릭터를 다른 시리즈로 이동

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- **흐름:** 사이드바 캐릭터 우클릭 → `다른 시리즈로 이동…` → 등록된 대상 시리즈 선택 → 자료 수·공유 보관 위치 확인 → 이동. 시리즈 소속을 바꾸고 기존 그룹·일반 폴더 연결을 해제하며 새 위치로 탐색한다. 대상에 같은 이름의 다른 캐릭터가 있으면 거절한다.
- **공유 자료 수정:** 마커스 이동이 비활성화된 원인은 히사베스·로렌츠와 공유하는 일반 이미지 4장을 대상 시리즈에 넣으면 다른 캐릭터 화면에서 숨겨지는 보호 조건이었다. 이제 기존 폴더가 모든 연결에 적합하면 유지하고, 그렇지 않으면 대상 시리즈 또는 모든 연결을 보존할 수 있는 가장 가까운 공통 상위 폴더에 둔다. 마커스/라플라스처럼 형제 시리즈의 공유 이미지는 리버스에 보관해 양쪽 캐릭터·그룹에서 계속 표시한다. 확인창은 대상 시리즈 이동 수와 공유 자료 위치·이동 수를 나눠 표시한다.
- **보존·거절:** 같은 캐릭터 ID, 기준/추가 참조, 대표 이미지, 수동 판단·제외 이력과 원본 파일을 보존한다. 어느 캐릭터의 참조든 소속 시리즈 범위 안에 남아야 하며, 모두 보존할 위치가 없으면 이동을 막는다. 오래된 미리보기는 재확인을 요구하고 적용은 한 트랜잭션으로 처리한다.
- **분석 경계:** 미분류 스캔/과거 갱신/새 자동 작업을 시작하지 않는다. 이동 캐릭터의 기존 과거 갱신을 종료하고, 재배치 자산의 오래된 작업·claim과 해당 캐릭터의 오래된 명시적 스캔을 무효화한다. 대상 시리즈 자동 분류 설정, 명시적 제외와 무관한 대기 작업은 보존한다. 비게 된 그룹은 CHAR-UI-009에 따라 해제한다.
- **증거:** `_tools/app/src-tauri/src/library/character_series_move.rs`, `character_series_move_tests.rs`, `_tools/app/src/characters/CharacterSeriesMove.tsx` 및 테스트. Rust 10개·확인창 5개와 타입 검사 통과. 개발 바이너리 재빌드와 Vite의 변경 코드 제공은 확인했으나 실제 앱 내 이동 성공 증거로 취급하지 않는다.

## CHAR-UI-012 — 시리즈 일반 폴더 탐색과 폴더 단위 분류 제외

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- 시리즈 개요에서 일반 직계 하위 폴더를 캐릭터·그룹 카드와 함께 표시한다. 폴더 아이콘/하위 썸네일을 사용하며 전체 카드가 최대 두 행과 같은 페이지 번호를 공유한다. 캐릭터와 연결된 일반 폴더는 별도 카드로 중복 표시하지 않는다.
- 일반 폴더 더보기에서 `캐릭터 분류에서 제외` / `캐릭터 분류에 다시 포함`을 제공한다. 스키마 71의 폴더 제외는 하위에 상속되고, 전체 갤러리의 자산은 보존하면서 미분류·자동 인식·참조 후보에서 제외한다. 이미 실행 중인 해당 범위의 오래된 작업은 무효화한다.
- 일반 자산/캐릭터 갤러리의 공통 우클릭 메뉴는 `출처 복사`·앨범 추가를 공유한다. 여러 선택 자료의 출처는 중복을 제거해 줄바꿈으로 복사하며 출처가 없으면 비활성화한다. 기존 우클릭 즐겨찾기·폴더 이동·선택 전체/해제 항목을 정리했다. 캐릭터 자체의 시리즈 이동 메뉴는 CHAR-UI-011이다.
- Rust 폴더/제외·업그레이드 회귀와 SeriesBrowser/CharacterManagement/AssetBrowser 프런트 회귀가 소스에 있다. 이번 문서 갱신은 해당 테스트를 새로 실행하거나 기존 네이티브 검증 범위를 넓힌 기록이 아니다.

## CHAR-AUTO-005 — 명시적 갱신으로 기존 미분류 전체 확인

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- **동작:** 사용자가 갱신하면 해당 캐릭터의 등록 시리즈와 하위 일반 폴더 안에서 작업/admission 이력과 관계없이 적격 미분류의 ID·근거 포인터를 기존 refresh item에 확정한다. 상위 일반 폴더·형제 폴더·별도 등록된 하위 시리즈는 포함하지 않는다. 700장이 적격이면 즉시 전체 700장으로 안내한다. 원본 읽기·추론·모든 job 생성은 요청 시 하지 않고 기존 worker가 32장씩 공급한다. 참조 저장·캐릭터 등록·시리즈 이동은 갱신을 시작하지 않는다.
- **보호:** 폴더/자산 제외, 오리지널·휴지통·비이미지, 참조, 기존 수동 판단/분류 완료, 가장 가까운 시리즈 경계를 보존한다. 공급·claim 때 다시 검증하며 유효한 근거 재사용과 최종 저장 검증은 유지한다.
- **복구:** 동일 참조의 진행 중 요청은 합쳐지고 확정한 목록은 재시작·일시 정지·이후 수집에도 유지된다. 새 수집을 먼저 처리한다. 이전 cursor 요청을 자동으로 전체 갱신으로 확대하지 않는다. 이전 구현에서 예약된 상위 폴더 자료도 공급·분석 전 재검증에서 건너뛴다. 새 스키마는 없다.
- **범위 오류 수정 (2026-09-13):** 백합/카구야 갱신에 상위 만화 폴더 자료가 포함된다는 사용자 보고로, 신규 수집용 상위 폴더 추론을 명시적 과거 갱신에도 적용했던 오류를 수정했다. 요청·이전 cursor 발견·공급·분석 전 모두 같은 시리즈 subtree 경계를 사용한다. 신규 수집의 상위 폴더 추론은 유지한다. 수정 후 갱신 회귀 30 passed / 1 ignored, 신규 수집 상위 폴더 추론 회귀 2 passed / 1 ignored. 실행 중인 네이티브 앱 적용·운영 자료 재분석은 확인하거나 실행하지 않았다.
- **검증:** 이력 없는 700장 전부를 중복 없이 32장씩 공급하는 DB/큐 회귀, 제외·수동 판단·참조 보호, 재시작·이후 유입·일시 정지·새 수집 우선·진행 수량 회귀를 추가했다. 캐릭터 Rust 회귀 130 passed / 15 ignored; 동시 컬렉션 migration 73과 충돌한 기존 스키마 재개 테스트 2건은 제외했다. 마지막 범위 보호 보완을 포함한 refresh 검사 28 passed / 1 ignored, 프런트 4파일 46 passed, TypeScript 검사 통과. 700장 검사는 실제 모델 추론/운영 처리량 측정이 아니다.

## CHAR-AUTO-002 — 전체 진행률과 중복 재분석 성능/진단

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

- **현재 표시:** 실제 비교 중인 `시리즈 / 캐릭터`와 갱신 요청별 `처리 / 전체 · 남음 · 실패`를 보여준다. 요청한 캐릭터와 현재 경쟁 비교 중인 다른 캐릭터를 혼동하지 않는다. 새 이미지/수동 분석의 대기·처리 중 수는 따로 표시한다.
- **분모:** 이번 요청의 durable snapshot만 사용한다. 전역 누적 완료 수, 현재 한 이미지의 캐릭터 비교 수, 공급된 32장 큐를 전체 작업량으로 표시하지 않는다. 이전 cursor 요청의 전체가 미확정이면 `대상 확인 중`으로 표시한다.
- **복구:** 실패한 갱신은 이름·수량·재요청 안내를 유지하고, runtime 오류도 남은 수량을 가리지 않는다. 과거 갱신 pause/resume는 새 이미지 분석을 멈추지 않는다.
- **검증:** CHAR-AUTO-005와 함께 Rust 상태 집계·프런트 표시/제어를 검증했다. 아래 중복 분석 성능 기록은 과거 진단 자료이며 이번 UI 변경으로 해결됐다고 주장하지 않는다.

### 2026-09-09 실제 실행 관측 — Reverse / Marcus

- 관측은 실행 중인 Linux 개발 앱과 라이브러리를 **읽기 전용**으로 확인한 것이다. 값은 작업이 계속 진행되는 동안의 스냅샷이며 고정 benchmark가 아니다.
- Reverse 시리즈 subtree 조회는 약 **2,565장**이었다. 자동 비교 자격 범위와 subtree 집계는 완전히 같은 조건이 아니므로 아래 distinct asset 수와 1~2장 차이가 날 수 있다.
- 마커스 prediction evidence는 관측 후반에 **7,910행 / 2,567 distinct asset**, 평균 약 **3.08회/asset**이었다. evidence generation 분포도 generation 1~3에 약 2.5k씩 몰려 있어 대부분의 후보가 여러 번 재처리된 사실을 확인했다.
- `character_autotag_jobs`는 한 asset당 최신 job 한 행만 가지므로 당시 `completed≈2,608 / pending≈31 / processing≈1 / failed≈1`처럼 보였지만, `character_autotag_control.completed`는 7천 회 이상으로 증가해 실제 처리 횟수가 job 행 수보다 훨씬 컸다.
- 약 10초 표본에서는 누적 completed가 64 증가했고, 최신 마커스 evidence 300개가 약 48초 범위에 생성된 구간도 있었다. 완전 정지는 아니며 처리량은 구간별로 크게 변한다.
- 같은 시점 프로세스 표본에서 Lakomics Rust 프로세스가 약 한 코어를 포화시키고 Python worker CPU는 낮았다. 이 표본만으로 전체 런타임의 추론 병목을 단정하지 않으며, 현재 패스에서는 native 준비/검증 비용이 상당하다는 신호로 취급한다.

### 중복 작업과 파일 검증 비용의 조사 방향

- target insert/update, series 변경, manual decision 학습, 명시적 historical scan enrollment가 모두 reconsideration/queue에 영향을 준다. 특히 `queue_analyzed_character_assets(... Cause::Reconsideration)`와 `character_autotag_reconsideration` cursor가 같은 asset을 겹쳐 재등록하는지 원인별 generation/queue provenance를 계측한다.
- 우선순위는 **같은 입력·같은 target context를 불필요하게 여러 번 분석하지 않게 하는 것**이다. 단순히 worker를 빠르게 만들기 전에 중복 generation의 실제 원인을 제거한다.
- 현재 `compare_incremental_asset`은 후보마다 query 원본과 모든 reference를 `Source::capture`하여 전체 SHA-256을 계산하고 임시 snapshot을 만들며, 추론 뒤 `verify`에서 query/reference 전체를 다시 읽어 hash 검증한다. 마커스 기준 5장처럼 target fingerprint가 변하지 않는 reference도 후보마다 이 작업을 반복한다.
- reference snapshot/검증 결과를 target fingerprint + asset hash/identity 단위로 안전하게 재사용할 수 있는지 검토한다. reference 변경·외부 교체·캐시 identity 불일치 시 즉시 무효화해야 한다.
- query 원본의 최종 identity/hash fence와 Linux 외부 writer 방어를 약화시키는 최적화는 금지한다. 전체 재해시 횟수를 줄이려면 먼저 기존 source replacement 회귀와 Windows retained-handle 계약을 보존하는 대안을 설계하고 계측한다.
- 진단 UI/로그는 현재 작업이 `새 수집`, `수동 분석 후 enrollment`, `series reconsideration`, `retry` 중 어느 원인으로 실행되는지 식별할 수 있게 한다. 장시간 작업이 느린지, 반복 중인지 사용자가 구별할 수 있어야 한다.
- **Acceptance:** 동일 입력에서 기존 prediction/자동 relation 결과 동등성, 중복 작업 제거, restart/pause 복구, stale source 차단, Linux/Windows 안전성, 정확한 전체 진행률을 함께 확인한다.

## CHAR-AUTO-004 — 캐릭터 자동확정 기준 상향 (2026-09-11)

Status: `APPLIED` — `AUTOMATIC_REFERENCE_SUPPORT`를 3 → 4 → **6**으로 올렸다. 4는 사용자 실측 확인 후 6으로 대체했다. 측정 도구와 전체 근거는 아래에 남긴다.

### 최종 적용 (2026-09-11 2차)

- `AUTOMATIC_REFERENCE_SUPPORT = 6`. `character_scan.rs`의 상수 하나이며 `automatic_evidence`와 `character_incremental.rs` 중재가 함께 쓴다.
- **자동확정만** 조였다. 거리 임계값 `threshold`(0.2132)와 `required_references`(2), `baseline.json`, `runtime.py`, `learned_compare.py`는 그대로다. `BASELINE`·`extraction_fingerprint`가 변하지 않아 **재추출도 재비교도 없다**.
- 테스트 픽스처의 기준 이미지가 5장이라 support 6을 만들 수 없어, `add_learned_reference` 헬퍼로 학습 참조 1장을 추가했다. 갱신한 테스트: `arbitration_accepts_a_six_vote_region_even_when_best_crop_has_only_two_votes`(이름 변경), `arbitration_uses_latest_judgment_and_keeps_ambiguous_people_for_review`, `reference_image_blocks_only_its_own_target_and_keeps_other_people_for_review`.
- 검증: Rust `character` 101/101, 전체 `--lib` **895 passed / 0 failed / 28 ignored**, 디버그 빌드 성공.

### 4가 실패한 이유 (사용자 실측이 반증)

**support 2·3·4는 정답률이 사실상 같다.** 사람이 검토한 1,119건 전체 기준:

```
support  승인  거절   정답률
   2      67   367    15.4%
   3      29   186    13.5%
   4      20   125    13.8%   ← 4로 올려도 변화 없음
   5      65    82    44.2%
   6      32     1    97.0%   ← 여기서야 신뢰 가능
   7      51     2    96.2%
```

앞서 보고한 "3→4로 오답률 31.8%→22.1%"는 **자동확정된 것만** 본 값이었다. 검토 전체로는 13.5% → 13.8%로 무의미하다.

### 6의 대가 — 자동화가 크게 줄어든다

```
기준   자동확정   검토로   자동화율
 3      1,506     474    76.1%
 4      1,189     791    60.1%
 5        850   1,130    42.9%
 6        166   1,814     8.4%
```

**레퍼런스가 5장인 캐릭터는 support 6을 물리적으로 만들 수 없다.** 37명 중 **31명이 자동확정 정지** 상태가 된다(시노사와 히로 25장, 수나 8, 루시/카구야/에이메스 7, 파린 6만 가능). 사용자가 이 대가를 인지하고 6을 선택했다.

### 진짜 해법은 레퍼런스 확충 (사용자 가설, 데이터로 확인)

캐릭터별 상한과 정답률:

```
캐릭터           anchors learned 상한   s=5 정답률   s>=6 정답률
시노사와 히로        5      20    25      —         89% (39/44)
에이메스            5       2     7    100%        100% (81/81)
아리아              5       0     5    100% (21/21)   불가
마커스              5       0     5     94% (17/18)   불가
안조               5       0     5      2% (1/55)    불가
로렌츠              5       0     5     15% (2/13)   불가
```

**`시노사와 히로`가 5장 → 25장으로 늘려 89%를 달성**했다. 반면 `안조`는 5장뿐이라 s=5에서 2%이고 올릴 방법이 없다. 즉 **기준 상향보다 `추가 참조로 사용`으로 상한을 올리는 것이 근본 해법**이다. 현재 실제 등록은 30장뿐이다.

사용자가 제안한 운용: 초벌 5장으로 돌려 확실한 것만 확정 → 그중 일부를 추가 참조로 등록(최대 20장, 총 25장) → 재분석. `waifuc` `CCIPAction`과 같은 부트스트랩 방식이다.

### 남은 확인

- **네이티브 실사용 확인은 아직이다.** 다음 재분석부터 새 기준이 적용된다. 기존 자동확정은 소급되지 않는다.
- **31명의 자동확정 정지가 실제로 수용 가능한지.** 검토 부담이 크게 늘어난다. 필요하면 캐릭터별 기준(레퍼런스 상한에 맞춘 자동 결정)을 검토한다.
- s>=6 표본이 `에이메스`(81건)·`시노사와 히로`(44건)에 편중돼 있어, 다른 캐릭터에서 6이 정말 정확한지 미확인.
- `unmatched` 라벨이 승인 50 / 거절 2로 거의 없어 CCIP의 "모르겠다" 실패는 측정하지 못했다.
- 검출기 파라미터(`margin`/`detector_score`) 조정은 전체 재추출이 필요해 후순위다.
- 다음 후보(미승인): 통과 이미지를 저거리 조건으로 자동 참조 편입(waifuc `CCIPAction` 방식). 현재 20장 상한 관리가 함께 필요하다.

### 이전 적용 기록 (3 → 4, 이후 6으로 대체됨)

- `character_scan.rs`에 `AUTOMATIC_REFERENCE_SUPPORT` 상수를 추가하고 `automatic_evidence`와 `character_incremental.rs`의 중재 호출부가 이를 쓰도록 통일했다(이전에는 `3`이 두 곳에 흩어져 있었다).
- 검증: Rust `character` 101/101, 전체 `--lib` 895 passed / 0 failed / 28 ignored.

### 적용 근거 (실측)

측정 도구: `app/character-runtime/shadow_rule_replay.py` (읽기 전용, 신규). `character_autotag_predictions`에 저장된 `referenceDistances`만으로 규칙을 오프라인 재생한다. 재생 정확도는 저장된 `distance`와 3,000건 대조에서 전부 일치했다.

**앞선 보고의 precision 0.300은 오류였다.** 그 값은 *검토 추천 목록*을 잰 것이고, 실제 *자동확정*은 다르다.

```
자동확정 1,138건: 정답 776 / 나중에 사람이 거절 362 → precision 0.682
```

### 왜 임계값(`threshold`)이 아니라 이 상수인가

`threshold`는 **추천 범위와 자동확정을 동시에** 지배한다. 낮추면 승인했을 정답이 추천 목록에서 아예 사라져 복구할 수 없다. 반면 `AUTOMATIC_REFERENCE_SUPPORT`는 **검토 대기로만** 옮기므로 사용자가 되살릴 수 있다. 게다가 `threshold`를 바꾸면 `BASELINE` fingerprint가 달라져 Rust 상수 갱신과 증분 재비교가 필요하다.

### 함께 철회한 가설

- **margin 중재는 해롭다.** `T=0.14`에서 `M=0.00 → F1 0.617`, `M=0.05 → 0.573`으로 단조 감소. 경쟁 후보 253건 중 72.3%가 margin<0.05라 정답까지 걸러낸다.
- **캐릭터별 임계값은 이 데이터로는 이득이 없다.** in-sample 0.641이나 정직한 CV에서 0.599로 전역(0.606)보다 나쁘다. 캐릭터당 라벨 중앙값 8건(34명 중 17명이 8건 미만)이 원인이다.
- **임계값 전역 재튜닝(`T≈0.15`)은 채택하지 않았다.** CV F1 0.606으로 `support>=k`(0.620)보다 낮고, `BASELINE` 변경 비용이 따른다.

### 참고한 외부 사례

- CCIP 공식 문서가 "존재하지 않는 캐릭터를 배제하는 능력이 부족하고 가장 비슷한 범주를 강제 선택한다"는 한계를 명시한다 — 현재 `unmatched:recommended = 18:1`의 원인.
- `deepghs/imgutils`의 `map_clusters_to_reference`(임계값 이내 참조 **비율** 기반 판정, `same_threshold=0.5`), `ccip_merge`(정규화 평균 프로토타입)가 지원 기반 규칙의 근거다.
- `deepghs/waifuc`의 `CCIPAction`은 통과 이미지를 자동으로 키 특징 집합에 편입해 쓸수록 정확해진다. 현재는 수동 `추가 참조로 사용`만 있고 실제 등록은 30장뿐이다(미구현 후보).
- `cyber-meow/anime_screenshot_pipeline`은 OPTICS 클러스터링 후 참조 비율로 판정한다.
- Immich는 DBSCAN 코어 포인트(최소 밀집)로 근거 없는 신규 person 생성을 막는다.
- 모델은 이미 최상위다: `ccip-caformer_b36-24` F1 0.9409로 CCIP 공개 모델 중 1위이므로 교체 이득이 없다.

## NOTE-001A — Revision-safe server Notes foundation

Parent item: legacy `NOTE-001`
Status: `DONE` — encrypted API deployed; live HTTPS checks and verified SQLite backup completed.

Notes are a separate everyday text domain, not Asset metadata.

Initial server model:

- client-generated stable ID;
- versioned AES-256-GCM envelope; title/body and tombstone encrypted on PC;
- monotonically increasing revision;
- created/updated timestamps;
- tombstone deletion;
- cursor-paginated list;
- versioned JSON export/recovery.

Updates/deletes require expected revision and return conflict instead of last-write-wins.

Reuse the existing authenticated Cloud API and server SQLite patterns. Ensure server DB backup/recovery exists before real notes become relied upon.

2026-09-07 implementation: `server/lakomics-api/notes.py` provides authenticated paginated GET and revision-checked/idempotent PUT. Server tests cover authentication, vault separation, opaque storage, pagination and conflict retries. [ADR-0035](../adr/0035-encrypted-personal-notes.md) records the user's separate recovery-key decision. Deployment completed after user approval. Verified server backup: `/home/linuxuser/lakomics-api/backups/notes-20260907T084216Z/lakomics.sqlite3`. Live HTTPS encrypted PUT/GET/decryption, retry, stale revision 409, missing-auth 401, existing Collections and service health passed. The isolated test note was removed by exact vault/ID.

## NOTE-001B — Desktop Notes section

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.
Prerequisite: NOTE-001A.

Add a dedicated sidebar destination and list/editor with explicit unsaved/saving/saved/error/conflict states.

A conflict must offer a safe decision such as reload server copy or duplicate the local draft as a new note. React must never receive/store the Cloud bearer token.

2026-09-07 implementation: Notes below Revisit, list/editor, title/body search, pin, immediate encrypted local autosave, trash/restore, sync status, conflict-copy recovery, recovery-key setup and encrypted file backup/import. Schema 43 stores ciphertext and durable pending state; key stays in Windows Credential Store. Rust fixture tests cover wrong keys/tamper, local CAS, conflict preservation, atomic backup recovery and two-device encrypted exchange. Frontend tests cover in-flight edits, stale sync, save retry, editor flows, setup, navigation and close guards. Browser checks use an isolated in-memory UI fixture. Remaining: real Windows credential/dialog/close behavior, active-library migration approval, server backup and live sync acceptance. Mobile Notes is outside this PC task.

2026-09-07 deployment checkpoint: actual Windows Credential Store persistence across Library reopen, wrong-key rejection and cleanup passed an opt-in native test using a temporary library. Live server checks passed after approval. The pre-existing dev watcher had already applied schema 43 before that approval; the earlier no-production-change claim was incorrect. Its automatic v42 backup `pre-migration-20260907-080946-v42-9246ca7d-c8cc-48d9-a93b-3ddbb7dd1d2b.sqlite` passed quick_check. Current-state backup `before-notes-deployment-20260907-174041.sqlite` also passed. Active schema 43 quick_check is ok, with zero user Notes. Latest dev app is running. Remaining native UI acceptance: user key setup, file dialogs and close-during-edit through the actual Tauri window; native UI automation was unavailable.

### 추가 사용자 보고 — 입력마다 동기화 상태 문구가 반복 변경됨 (2026-09-09)

- **TODO / 재현 필요:** 메모 편집 우측의 `동기화`, `PC에 저장된 동기화 대기` 문구가 한 글자를 입력할 때마다 빠르게 바뀌어 산만하다.
- 표시 위치·폭을 안정적으로 유지하고 입력 중 상태 문구 전환을 묶거나 지연하는 방안을 검토한다. 정확한 표시 문구·전환 간격은 구현 시 결정한다.
- 표시 안정화를 위해 로컬 자동 저장을 늦추거나 저장 전 완료로 표시하지 않는다. 로컬 저장과 서버 동기화의 실제 상태를 구분하고, 오류·충돌·지속적인 오프라인 대기는 인지 가능하게 유지한다.
- 연속 입력·입력 중단·동기화 완료·실패/재시도에서 문구 깜빡임과 레이아웃 변화를 확인한다. 코드 변경 없이 사용자 보고만 기록한다.

## IDEA-001 — More varied Revisit mixes

Status: `DONE` — IDEA-001A and IDEA-001B are implemented. The user confirmed the Revisit themes and reshuffle behavior in the running development app on 2026-09-12. Windows native acceptance remains unverified.

The current creator/date/color themes consume BUG-013 deliberate opens and recorded exposures; legacy rediscovery/surprise records remain readable.
Mobile Home's classification/date/creator discovery improvements remain separate from the PC theme work below.

### IDEA-001A — Scoring, feedback, and cooldown correctness

Status: `DONE` (2026-09-08)
Prerequisite: BUG-013.

- version the daily slate algorithm;
- apply hard recent-exposure cooldown then explicit fallback tiers;
- use days since open/exposure, counts, collected age, favorite where available, and saved preference weights;
- add a small `덜 보기` feedback affordance;
- keep one deterministic complete slate transaction per local date/revision.

Implemented evidence: Revisit v2 applies a 14-day exposure / 30-day open strict cooldown with
3-day / 7-day fallback before an open fallback, then scores age since open/exposure, counts,
collected age and favorite state. Recommendation-type feedback reduces bundle frequency and
creator feedback down-ranks that creator, both clamped at -5. Creator bundles now contain one
creator rather than a mixed pool. Existing v1 daily bundle IDs are regenerated once into the v2
algorithm while same-day v2 slates remain deterministic. Rust Revisit tests pass 10/10, the full Revisit frontend passes 13/13, and TypeScript passes. No production library was opened for this work.

### IDEA-001B — 가벼운 다시보기 테마: 작가 / 과거 수집함 / 비슷한 색감

Status: `DONE` — 2026-09-12 사용자가 현재 Linux dev 앱에서 다시보기와 색감 재섞기가 정상 동작함을 확인하고 완료 처리를 요청했다. 구현·fixture/프런트 검증과 사용자 수용을 완료했으며 Windows 네이티브 수용은 별도로 미확인이다. 기존 IDEA-001A 추천/피드백 기반을 재사용한다.

**Goal:** 앱이 기준 이미지를 자동 선택해 비슷한 색감의 이미지·영상 포스터를 추천하고, 오늘의 테마를 `작가 다시보기 / 과거 수집함 / 비슷한 색감`으로 정리한다.

**Architecture:** Rust의 기존 `image` 디코더로 작은 썸네일의 색 분포를 비교한다. Library 인스턴스에 제한된 메모리 캐시를 두고, 오늘의 기본 묶음을 먼저 반환한 뒤 선택적 색감 묶음 하나를 준비한다. 기존 일일 slate 저장·재섞기·열람/노출 기록을 사용한다.

**Tech Stack:** 현재 React/TypeScript, Tauri/Rust, `image`, SQLite. 추가 패키지·AI 모델·외부 API 없음.

**Spec:** 이 항목의 아래 제품 계약과 비용 상한이 현재 설계다. 이전 AI 분위기 추천 제안과 위 후보 테마 목록을 대체하며, 별도 경쟁 백로그를 만들지 않는다.

**Execution:** 루트 `AGENTS.md`에 따라 현재 작업에서 직접 구현·검토한다. 하위 에이전트, 자동 커밋/브랜치 생성, 운영 데이터 일괄 분석은 포함하지 않는다.

#### 제품 계약과 비용 상한

- `작가 다시보기`: 기존 단일 작가 묶음을 유지한다. 작가 정보가 없으면 다른 작가의 자료를 억지로 합치지 않는다.
- `과거 수집함`: 기존 `date` 테마를 재사용하고 제목을 변경한다. 기존 같은 수집 월 기준 후보 중 최근 30일 자료를 제외하고, 설명은 `이맘때 수집한 오래된 자료`로 실제 규칙과 맞춘다. 새로운 날짜 탐색 UI를 만들지 않는다.
- `비슷한 색감`: 기준은 앱이 자동 선택한 이미지/GIF 썸네일이다. 후보에는 이미지/GIF와 **이미 준비된 영상 포스터**를 포함한다. 영상 내용·움직임·음악의 유사성으로 설명하지 않는다.
- 이미지를 올리거나 모델을 받지 않는다. 원본 이미지·영상, FFmpeg, 캐릭터 특징, PDQ 재색인을 호출하지 않는다. 색감 추천은 중복 판정/자동 분류/삭제에 영향을 주지 않는다.
- 썸네일을 최대 64×64로 줄여 색 분포를 만든다. 한 번에 파일 하나만 decode한다. 입력 파일 2 MiB 및 decode 2백만 픽셀 상한을 두고 손상·과대·누락 파일은 건너뛴다. 원본 fallback이나 썸네일 생성은 금지한다.
- 진입 또는 명시적 전체/색감 묶음 재섞기마다 **최대 64개 미계산 파일 / 작업 시작부터 500ms 중 먼저 도달한 쪽**에서 새 파일 내용 읽기·decode를 멈춘다. 이미 준비한 최대 512개 캐시의 DB/파일 metadata 검증과 매칭·저장은 이어서 수행한다. 500ms는 새 입력 준비 단계의 soft budget이며 전체 RPC 응답 시간이나 단일 decode의 실행 기한을 보장하지 않는다. 같은 방문 중 끝까지 돌리는 자동 반복은 없다.
- 캐시 최대 **512개 항목**, 색 특징과 식별 정보만 저장한다. decoded image는 저장하지 않는다. 라이브러리 종료/앱 재시작 시 버리고 DB 테이블·디스크 특징 파일을 추가하지 않는다. 재시작 후에도 기존에 저장한 당일 추천 묶음은 그대로 재사용한다.
- 입력 후보는 전체 DB에서 `ORDER BY RANDOM()`이나 OFFSET 없이 읽는다. 기존 날짜/ID 인덱스로 오래된 쪽과 최근 쪽 각각 최대 32개 keyset 페이지를 선택하고 다음 방문의 cursor는 메모리에 유지한다. 실패 항목도 페이지 cursor는 진행하며, 중복은 ID로 제거한다. 전체 후보를 한 번에 decode하거나 자동으로 끝까지 순회하지 않는다.
- 이 첫 버전은 준비된 작은 후보 집합에서 추천한다. 전체 라이브러리 최적 이웃 검색으로 표현하지 않는다. 색감이 충분히 가까운 이웃이 2개 미만이면 추천 묶음은 만들지 않고 고정 색감 칸에 안내를 표시한다.
- 오늘 테마는 최대 3개, 종류별 최대 1개다. 색감 묶음은 기준 1개 + 이웃 최대 11개, 다른 묶음은 기존 최대 20개다. 화면 재진입만으로 당일 목록을 계속 바꾸지 않는다.
- 기존 `덜 보기`, 숨김, 최근 열람/노출 회피, 동일 일일 slate 내 자산 중복 방지와 개인정보 표시 규칙을 유지한다. 색감 거리 기준은 후보 부족 때문에 느슨하게 풀지 않는다.
- 본 예산은 구현 시작값이며 측정 성능 보장이 아니다. CPU·시간이 초과하면 batch를 줄이고 추천 범위를 좁힌다. 전체 분석/새 모델로 범위를 늘리지 않는다.

#### Task 1 — 썸네일 색 특징과 거리 계산

**Files:** 새 `_tools/app/src-tauri/src/library/revisit_color.rs`; 모듈 선언은 `_tools/app/src-tauri/src/library/mod.rs`.

**Interfaces (새 내부 인터페이스):**

```rust
#[derive(Clone)]
pub(super) struct ColorSignature { pub bins: [f32; 100] }
pub(super) fn color_signature(image: &image::DynamicImage) -> Option<ColorSignature>;
pub(super) fn color_distance(a: &ColorSignature, b: &ColorSignature) -> f32;
```

- [x] 순수 색 fixture로 같은 팔레트/다른 크기, 빨강과 파랑, 저채도, 투명 배경, 단색 입력을 검사하는 회귀를 먼저 작성한다. 동일한 정상 descriptor의 거리는 0이고, 붉은 계열끼리의 거리가 붉은/푸른 계열보다 작아야 한다.
- [x] 기존 `image`만 사용한다. 최대 64×64 RGBA에서 투명 픽셀을 흰색에 합성한 후 HSV histogram을 정규화한다. 유채색은 hue 12 × saturation 2 × value 4 = 96 bin, 채도 0.15 미만은 value 4 bin을 사용한다. hue 경계는 인접 bin에 선형 분배한다. 표본이 없거나 하나의 bin이 95% 이상인 사실상 단색 자료는 기준에서 제외한다.
- [x] 거리는 `1.0 - sum(min(a[i], b[i]))`를 0..1로 clamp한다. 후보 cutoff는 우선 0.25로 시작하고, 색상 fixture 및 실제 수용에서 조정한다. 의미/피사체 유사도를 측정하는 값이나 정확도 퍼센트로 UI에 표시하지 않는다.
- [x] `_tools/app/src-tauri`에서 `cargo test --lib revisit_color`를 실행해 색 분포/경계 회귀를 확인한다. 전역 재포맷은 하지 않는다.

예시 검증식(테스트에서 빨강·파랑의 두 색 이상 패턴 fixture를 생성):

```rust
assert_eq!(color_distance(&warm, &warm), 0.0);
assert!(color_distance(&warm, &warm_resized) < color_distance(&warm, &cool));
assert!((0.0..=1.0).contains(&color_distance(&warm, &cool)));
```

#### Task 2 — 제한된 후보 읽기와 캐시 준비

**Files:** `revisit_color.rs`, `library/mod.rs`; 새 `revisit_color_tests.rs`를 `revisit_color.rs`의 test module로 연결한다.

**Interfaces:** `ColorSignature`를 소비한다. `Library`에 library-local `Arc<Mutex<ColorCache>>`와 단일 준비 작업 guard를 둔다. `ColorCache`는 최대 512개의 ready/failed 항목과 양방향 후보 cursor를 소유하며, private `prepare_color_candidates(&self) -> Result<(), LibraryError>`로 다음 제한 batch를 준비한다.

- [x] normal 자산의 ID, content hash, thumbnail 상대 경로만 짧은 DB lock 안에서 snapshot한다. video는 포스터 경로가 있는 항목만 받는다. `list_assets`를 호출해 불필요한 exact count를 만들지 않는다.
- [x] `open_library_media`의 canonical-root containment와 열린 파일 경계를 재사용한다. 이미지 I/O/decode 중에는 DB lock과 캐시 lock을 모두 풀어 둔다. 캐시 key는 asset ID + 원본 hash + 썸네일 상대 경로 + 열린 썸네일 파일의 길이/수정 시각으로 잡는다.
- [x] 캐시 재사용 시 현재 thumbnail metadata를 확인하고, 교체/삭제/휴지통 이동은 제거한다. 읽기 전후 metadata가 달라지면 이번 특징은 버린다. 추천 저장 직전에도 normal 상태와 원본 hash·thumbnail 경로를 다시 대조한다. 절대 파일 경로를 renderer에 보내지 않는다.
- [x] 같은 identity의 실패 항목은 같은 세션에서 반복 decode하지 않는다. identity가 바뀌면 다시 시도한다. 캐시 제한 초과 시 오래 사용하지 않은 항목을 제거한다. 여러 요청이 와도 준비 작업은 하나만 실행하고 다른 요청은 기존 slate를 유지한다.
- [x] 임시 라이브러리 fixture에서 65개 입력의 64개 상한, 513번째 캐시 항목의 상한, warm 요청의 decode 재호출 방지, 누락/변조/과대 파일, 영상 포스터 부재, 루트 외 경로, 라이브러리 간 캐시 격리를 확인한다. 단일 파일 실패는 정상 항목 준비를 중단하지 않아야 한다.

#### Task 3 — 자동 기준 선택과 기존 slate에 색감 묶음 연결

**Files:** `library/revisit.rs`, `library/revisit_color.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src/library/client.ts`, `src/library/types.ts` (모두 `_tools/app/` 아래).

**새 RPC 계약:**

```ts
prepareRevisitColorBundle(
  localDate: string, nowUtc: string, expectedRevision: number
): Promise<RevisitSlate | null>;
```

대응하는 Tauri command `prepare_revisit_color_bundle`은 기존 `spawn_blocking` 패턴을 사용한다. `null`은 진행 중 요청, 후보 부족 또는 obsolete revision으로 추가할 묶음이 없다는 뜻이다. 기존 `getRevisitSlate`는 이미지 decode를 기다리지 않는다.

- [x] 캐시의 최대 512개 ID에 한정해 normal 자산 metadata·activity를 조회하고 추천 점수를 계산한다. 색감 준비 경로에서 전체 `RecommendationContext::load`를 다시 호출하지 않는다. 준비된 descriptor 중 이미지/GIF의 기존 열람/노출 점수와 날짜 seed로 기준 후보를 최대 8개 고른다. 각 기준의 가까운 이웃을 찾고, 거리 기준을 통과한 이웃 수와 평균 거리가 좋은 후보를 선택한다. 색감 묶음 재섞기에서는 이전에 없던 기준/이웃과 새 자료 수를 우선하고 같은 구성의 순서 변경만으로 새 묶음을 만들지 않는다. 재섞기는 revision을 seed에 포함하며 이웃 정렬의 동점에도 적용한다.
- [x] 이웃은 색 거리 우선, 같은 거리에서는 기존 추천 점수와 안정적 ID 순으로 고른다. 기준 자신과 동일 content hash, 다른 당일 묶음의 자산, normal이 아닌 자산을 제외한다. 기존 cooldown을 적용하되 색 cutoff는 고정한다.
- [x] 준비 시작 전에 `color` 선호 값과 Task 4의 일일 포함 규칙을 확인한다. 제외된 날에는 파일 준비도 하지 않는다. 첫 응답의 작가/과거 묶음을 유지하고, 준비가 끝나면 색감 묶음을 끝에 한 번 추가한다. DB lock 재획득 후 `expectedRevision`과 당일 색감 묶음 부재를 확인하고, 기존 `save_daily_slate` 트랜잭션으로 slate revision을 증가시켜 저장한다. 중간 재섞기·날짜 변경 시 오래된 작업이 새 slate를 덮어쓰지 않는다.
- [x] 같은 날짜 색감 묶음이 이미 있으면 cache warm 작업도 생략한다. 명시적 색감 묶음 재섞기는 제한 batch를 한 번 더 허용해 재시작 후 빈 캐시를 복구하고 후보 cursor를 진행한다. 이전 묶음에 없던 자료를 우선 선택하며 새 자료를 포함하는 대안이 없으면 기존 묶음과 revision을 유지하고 화면에 안내한다. 전체 재섞기도 새 revision에서 제한 batch를 한 번 더 허용한다.
- [x] 순수 매칭 fixture와 임시 DB로 자동 기준 선택, 최소 이웃 수, 유사성이 약한 후보 생략, 이미지/포스터 혼합, 동일 hash 제외, 중복 호출/CAS, 휴지통 이동, 재섞기 중 늦은 응답을 검증한다. 캐시 실패가 기본 두 테마를 막으면 실패다.

#### Task 4 — 세 테마와 화면 상태 통합

**Files:** `library/revisit.rs`, `src/library/types.ts`, `src/revisit/TodayView.tsx`, `src/revisit/RevisitBundleCard.tsx`, `src/revisit/TodayView.test.tsx`, `src/library/client.test.ts` (모두 `_tools/app/` 아래).

- [x] 활성 kind는 `creator`, `date`, `color`로 제한하고 표시 이름은 합의한 세 가지를 사용한다. 과거 `rediscovery`/`surprise` 저장 기록과 선호 값은 삭제하지 않는다. 기존 TypeScript union은 과거 값도 읽을 수 있게 유지하고 `color`를 추가한다.
- [x] 알고리즘 prefix를 `revisit-v3-`로 올려 현재 날짜의 옛 slate만 기존 경로로 한 번 갱신한다. 완료된 과거 날짜 기록을 일괄 다시 만들지 않는다. 저장된 빈 slate는 prefix 판정의 예외로 재사용해 반복 재생성이 발생하지 않게 한다. 이후 같은 날짜 새 자료의 반영은 명시적 전체 재섞기로 처리한다.
- [x] 테마 종류별 한 묶음만 허용한다. `recommendation_type` weight -5는 제외하고, -1..-4는 날짜/revision seed로 일일 포함 빈도를 낮춘다(`seed % 5 < 5 + weight`). 작가 선호 점수, 노출/열람 cooldown은 기존 정책을 유지한다.
- [x] TodayView는 기본 slate를 먼저 보여준 뒤 색감이 없을 때 준비 RPC를 한 번 호출한다. 앱/라이브러리·날짜·요청 generation이 달라졌거나 이미 재섞기가 시작됐으면 응답을 버린다. cleanup으로 이전 컴포넌트 결과를 무효화한다. 백엔드 작업은 짧은 bounded batch를 마치며 자동 반복하지 않는다.
- [x] 색감 준비를 위한 전체 skeleton, 진행률, 모델/캐시 설정을 추가하지 않는다. 후보가 부족하면 고정 색감 칸에 이번 추천 묶음이 없다는 안내를 표시한다. 준비 실패 시 이미 표시한 카드와 기존 다시 섞기 동작을 유지한다.
- [x] 프런트 fixture로 두 카드 즉시 표시→색감 카드 추가, stale 응답 무시, 실패 시 화면 유지, 세 테마 제목, `덜 보기`, 클릭 후 기존 갤러리·영상 열기를 확인한다. 날짜/작가 둘러보기 탭은 그대로 유지한다.

#### Task 5 — 비용 측정과 완료 기준

- [x] 임시 썸네일 fixture 64개에서 최초/재진입의 decode 수, 파일 읽기 수, 준비 elapsed와 캐시 메모리를 측정한다. 기존 추천/색감 준비를 분리해 기록한다. API 호출·모델 로드·FFmpeg 호출은 0이어야 한다.
- [x] 기존 `RecommendationContext::load`가 전체 normal 자산/활동 행을 읽는 비용은 기존 병목으로 분리 측정한다. 색감 기능 때문에 그 전체 조회를 추가 반복하지 않는다. 이번 작업을 대규모 추천 SQL 최적화 완료로 보고하지 않는다.
- [x] Rust: `_tools/app/src-tauri`에서 `cargo test --lib revisit`. 프런트: `_tools/app`에서 `npm test -- src/revisit src/library/client.test.ts`, `node node_modules/typescript/bin/tsc --noEmit`. 변경과 직접 관련된 검증만 수행한다.
- [x] 2026-09-12 사용자가 현재 Linux dev에서 “다 잘되는거 확인”으로 다시보기와 색감 재섞기를 수용하고 완료 처리를 요청했다. 각 세부 동작의 독립 계측이나 Windows 네이티브 확인까지 수행한 것으로 확대하지 않는다. 별도 운영 데이터 쓰기 검증은 실행하지 않았다.
- [x] 결과를 이 항목에 반영한다. 코드만 구현했다고 `DONE`으로 닫지 않으며, 측정치와 테스트 결과는 실제 실행한 범위만 기록한다.


#### 2026-09-12 구현 및 검증 결과

- `revisit_color.rs`에 기존 썸네일 전용 HSV 특징, 거리 cutoff 0.25, 64개/500ms 준비 상한, 양방향 keyset 페이지, Library별 512개 ready/failed 캐시를 구현했다. 영상은 `thumbnail_relative_path`에 기존 포스터가 있는 경우만 읽는다. 순차 처리하며 원본 fallback·미디어 생성·추가 의존성·DB migration은 없다.
- 작은 입력은 확대하지 않고, 큰 입력은 nearest sampling으로 최대 64×64로 줄인다. 이는 투명 픽셀에 숨겨진 RGB가 보간 과정에서 주변 색에 섞이는 회귀를 막는다. HSV에서 흰 배경 alpha 합성과 hue 경계 분배를 적용한다.
- 기본 두 테마 조회와 선택적 `prepare_revisit_color_bundle`을 분리했다. revision 재확인 후 색감 하나를 추가하며, 준비가 실패하거나 가까운 이웃이 부족하면 기본 slate를 유지한다. 개별 재섞기도 slate revision을 올려 늦은 준비 결과가 덮어쓰지 못하게 한다.
- 저장된 색감 slate는 재준비하지 않는다. 색감만 재섞을 때는 현재 캐시를 사용하고 대안이 없으면 유지한다. 파일 내용은 준비할 때만 읽으며 캐시 재사용에도 DB와 파일 metadata 확인은 수행한다. 새 입력 예산을 다 써도 이미 준비한 유효 후보는 사용한다. 그 후보 안에서 가까운 이웃이 2개 미만이면 해당 방문에 색감 추천이 없을 수 있다.
- 처음 비용 검사에서 파일마다 DB 연결을 열던 경로가 예산을 소모하는 것을 발견해 batch 끝의 짧은 연결 하나로 합쳤다. 파일 I/O/decode 중 DB/cache guard를 유지하지 않는다.
- Rust: `_tools/app/src-tauri`에서 `cargo test --lib revisit -- --nocapture` **25 passed**. palette/resize/hue/alpha/gray/단색, 파일/픽셀 크기 상한, 65개 후보/64개 상한, 513번째 eviction, warm 재디코딩 방지, 누락/손상/교체/루트 외 경로와 Linux symlink, 캐시 격리, 영상 포스터 혼합, 최소 이웃/cutoff, busy/CAS/삭제된 후보, 기본 카드 보존/중복 방지, 선호/빈 slate/기존 버전 전환을 확인했다. 기존 무관한 컴파일 경고는 그대로다.
- 프런트: `_tools/app`에서 `npm test -- src/revisit src/library/client.test.ts` **7 files / 36 passed**, `node node_modules/typescript/bin/tsc --noEmit` 통과. 기본 카드 우선 표시, 색감 추가/실패, 전체·개별 재섞기 중 늦은 응답, gateway 변경/unmount, 저장된 색감 재사용, 덜 보기, 기존 묶음 열기 callback, 갤러리에서 이미지/영상 ID를 뷰어에 전달하는 경로를 확인했다. 갤러리/뷰어 전달 테스트는 mock 경계이며 실제 재생 증거가 아니다.
- 비용 fixture: Linux debug 테스트에서 임시 **32×32 PNG 썸네일 64개**. 기본 slate 생성 **35.26ms**, 최초 준비 **97.04ms / 내용 읽기 64 / decode 64**, 동일 후보 캐시 재사용 **23.40ms / 내용 읽기 0 / decode 0**. 64개 descriptor payload **25,600B**, identity 포함 entry payload **38,784B**(HashMap/allocator overhead 제외). 이 수치는 병렬 테스트 실행 중 측정한 작은 fixture이며 실제 라이브러리/큰 썸네일/Windows 성능으로 일반화하지 않는다. 별도 optional 준비 경로에 API·모델·FFmpeg 호출이 없음을 코드에서 확인했다.
- 기존 `RecommendationContext::load`의 전체 normal 자산·활동 조회는 기본 slate 생성에 남아 있다. 위 35.26ms는 64행 fixture 비용이고 대규모 추천 SQL 최적화 완료를 뜻하지 않는다. 색감 매칭은 캐시의 최대 512개 ID만 조회한다.
- 현재 작업에서 직접 코드/계약/변경 범위를 검토했으며 독립 리뷰나 네이티브 수용을 주장하지 않는다. 운영 라이브러리 쓰기, dev 앱 실행/재시작, Windows/Linux 실제 추천 감상 및 영상 재생은 수행하지 않았다. 남은 수용 후에 `DONE` 여부를 판단한다.


#### 2026-09-12 후속 UI — NieR 구획과 세로 3열

- 사용자 요청에 따라 `작가 다시보기 / 과거 수집함 / 비슷한 색감`을 좌→우 고정 3열로 배치한다. 같은 폭·높이의 긴 세로 칸, 얇은 상하/세로 경계, 아이보리 번호/제목으로 구획하며 hero+작은 카드 배치를 대체한다.
- 각 칸은 첫 이미지와 아래 작은 이미지 4장(최대 5장)을 원본 비율을 유지해 보여준다. 색감 칸 첫 이미지에는 `기준 이미지` 표시를 붙인다. 기존 묶음 열기·재섞기·덜 보기·숨김을 유지한다.
- 기존에는 optional 색감 결과가 null이거나 RPC가 실패하면 카드 자체를 생략했고 실패도 화면에서 구분되지 않았다. 이제 세 칸은 초기 로딩·후보 부족·실패·숨김에도 유지하며 칸 안에서 상태를 안내한다. null은 후보 부족 외에 선호/진행 중/오래된 revision도 포함하므로 특정 원인을 단정하지 않는 문구를 사용한다. 준비 batch·거리 cutoff·외부 비용 정책은 변경하지 않았다.
- 검증: `npm test -- src/revisit` **6 files / 23 passed**, TypeScript `--noEmit` 통과. 고정 칸, 준비→null 상태, 실패 안내, 늦은 응답과 기존 조작을 확인했다. agent-browser에서 임시 mock 이미지/게이트웨이로 **1440×1000**, **900×800** 배치 및 빈 색감 칸을 확인했다. 900px 화면에서 세 칸 약 217.7px씩·동일 높이 746px, 가로 overflow 없음. 실제 Tauri/운영 자료의 추천 결과나 재생을 검증한 것은 아니다.


#### 2026-09-12 색감 준비 마감 시간 수정

- 원인: `prepare_color_candidates`와 `current_colors`가 같은 시작 시각/500ms를 검사해, decode를 마친 직후 시간이 초과하면 검증 단계가 준비된 후보를 하나도 반환하지 않았다. 읽기 전용 실제 썸네일 64개 진단에서 계산 약 479ms → source 검사 포함 약 503ms → 매칭 전달 0개를 재현했다. 후보 내 색감 이웃은 최대 13개 있었으므로 자료 부족만의 문제가 아니었다.
- 수정: `current_colors()`에서 입력 준비 deadline 의존성을 제거했다. 새 파일은 여전히 64개/500ms에서 멈추고, 이미 준비한 최대 512개 캐시는 이미지 내용 재읽기/decode 없이 DB 상태·hash·경로 및 파일 metadata를 확인한 뒤 매칭으로 전달한다. 파일 안전 검사와 저장 직전 revision/상태 재확인은 유지한다.
- 회귀: 예산이 이미 만료된 시각을 넣어 새 내용 읽기/decode가 0회인지 확인하고, 준비한 6개 중 파일 삭제·휴지통 이동·hash 변경 3개를 제외한 유효 3개가 추천으로 저장되는지 검사했다. 수정 전 `0 != 3`으로 실패, 수정 후 통과.
- 검증: `_tools/app/src-tauri`에서 `cargo test --lib revisit` **26 passed**. 프런트/스키마/외부 모델/API 변경 없음. 운영 라이브러리 추천 생성 RPC를 별도로 실행하지 않았으며 Windows 네이티브 수용은 미확인이다.

---

#### 2026-09-12 색감 묶음 재섞기 수정

- 원인: 개별 색감 재섞기가 메모리 캐시만 읽어 앱 재시작 후 저장된 묶음을 그대로 반환했다. 캐시가 있어도 이전 기준 이미지만 제외하고 이웃을 고정 ID로 정렬해 같은 자료 구성의 반복이 가능했다.
- 수정: 명시적 색감 재섞기에도 기존 64개/500ms 준비 batch를 한 번 허용한다. 같은 cutoff 안에서 이전 묶음에 없던 기준/이웃을 우선하며 동점은 revision seed로 섞는다. 구성원 추가 없이 순서만 바뀌는 결과는 저장하지 않고, 대안이 없으면 기존 묶음을 유지했다는 안내를 표시한다. 추가 모델/API·전체 순회·원본 decode는 없다.
- 검증: `cargo test --lib revisit` **27 passed**. 24개 임시 썸네일에서 기존 캐시 및 재시작을 모사한 빈 캐시 모두 12개 묶음이 겹치지 않는 다른 12개로 교체됨을 확인했다. 전체 후보가 이미 표시된 12개뿐이면 묶음/revision이 유지된다. `npm test -- --run src/revisit/TodayView.test.tsx` **14 passed**, `npx tsc --noEmit` 통과. 반복 구성과 안내 부재 회귀는 수정 전 실패·수정 후 통과했다.
- 개발 watcher의 자동 빌드 후 실행 바이너리를 확인했다. 실제 사용자 자료에서 버튼을 눌러 추천을 저장하는 검증과 Windows 네이티브 수용은 수행하지 않았다.

#### 2026-09-12 사용자 수용 및 완료

- 색감 재섞기 수정이 적용된 dev 앱을 사용자가 직접 확인하고 “다 잘되는거 확인” 및 완료·커밋·푸시를 요청했다. IDEA-001B와 상위 IDEA-001을 `DONE`으로 전환한다.
- 앞선 미확인/VERIFY 기록은 각 검증 당시의 이력이다. 현재 사용자 수용은 Linux dev 범위이며 Windows 네이티브 검증이나 추가 성능 측정으로 해석하지 않는다.

## SIMILARITY-002A — EXIF orientation normalization before PDQ

Status: `DONE` (2026-09-08)

- normalize decoded image orientation from EXIF before generating the existing full + 5% crop PDQ fingerprints;
- preserve the current quality gate, distance threshold, crop tolerance, and Similarity Review decisions;
- add fixtures proving equivalent rotated-by-metadata images converge without increasing unrelated-image false positives.

Implemented evidence: the existing `image` decoder now applies EXIF orientation before PDQ and
new ingestion thumbnails use the same orientation. Display dimensions follow the oriented image.
Schema 47 clears only JPEG/JPEG-extension/WebP PDQ state so the existing bounded indexer lazily
recomputes old orientation-capable hashes instead of mixing old and new hash semantics; PNG/GIF
state is left alone. The actual EXIF-6 JPEG fixture converges at the existing PDQ <=20 threshold,
and the v46->v47 migration fixture passes. Quality 50, distance 20, 5% crop fingerprints and
Similarity Review decisions were not widened. The final Rust library regression is 774 passed / 0 failed / 18 explicit ignored. Czkawka remains a design/reference source only.

## MOBILE-001 — Direct authenticated native Android shell

Status: `DONE` — 2026-09-10 사용자 실사용 확인으로 완료 처리. 이 완료 판정은 현재 제품 범위에 대한 사용자 수용 기준이며, 아래 과거 follow-up 메모를 필수 미완료 항목으로 다시 열지 않는다.

The 2026-09-07 installed APK checkpoint, 0.3.3 (10), implements direct authenticated browsing, Keystore credentials,
lifecycle/back handling, pending Capture previews and a shared 1 GiB media cache with
usage/clear controls. Galaxy Tab browsing is in use; the earlier no-install checkpoint
is superseded. Earlier follow-up ideas included Android system Share quick-save, optional extension
update management, and broader provider/lifecycle acceptance; they no longer keep MOBILE-001 open. The extension's device-local
temporary save is implemented (EXT-006 below); it is not a general Android Share receiver.

Goal:

- establish the production Android client boundary without extension injection or `chrome.storage`;
- direct authenticated server client;
- Android secure token storage;
- classifications/assets/Revisit/media-ticket API parity sufficient for read-only browsing;
- reusable cache/auth/request-cancellation foundation for consumption UI and DocumentsProvider.
- an optional Extension Manager inside the same APK, while keeping the browser extension and Mobile library as independent runtimes;
- the manager may check versions, obtain a fixed-ID signed CRX, and hand the user into Titanium for install/update;
- signed-CRX adoption is gated by real Galaxy Tab verification: stable extension ID, update-over-existing behavior, browser restart, device reboot, and post-reboot usability;
- do not require a Titanium/Chromium rebuild, do not assume an external APK can call Chromium internal extension APIs, and do not assume silent install;
- retain unpacked SAF loading as a development/fallback route if the packed-extension gate fails.
- accept Android share intents for images/videos/screenshots so a system screenshot can be sent directly into Lakomics;
- provide a lightweight quick-save sheet with recent classifications plus permanent-save vs temporary/one-use storage choices;
- treat direct in-app screen capture (for example via MediaProjection) as an optional later enhancement; the first pass should rely on the system screenshot + Share flow.
- read-only access to server-stored pending Capture previews so a mobile client can show newly saved media while the desktop is offline;
- keep pending Capture identity/state separate from canonical Cloud Library Asset identity/state;
- reuse the existing authenticated pending-list/download boundary or a minimal mobile-safe adapter rather than exposing R2 object keys or credentials;
- define deterministic reconciliation after desktop processing so a pending Capture can disappear or be replaced when the canonical library result becomes observable.

Pending Capture visibility is a presentation/preview feature, not early admission into the canonical library. The local Lakomics library remains authoritative. The server must not promote a Capture into a canonical Asset merely so mobile can display it.

Do not change the stable browser X Collector merely to support the native client.

## MOBILE-004 — Approved portrait-first consumption UX

Status: `DONE` — 2026-09-10 사용자 실사용 확인으로 완료 처리.
Installed Home/Library supports full-aspect justified rows, three densities, continuous
cursor loading, progressive media viewing and retained state. Continue/이어보기 and
the idle scroll-hint section were removed at user request; sidebar buttons lead the
Home/Library controls, and the native app hides system bars. Home adds visited/daily
classifications and date/creator Revisit groups. User device use and visual acceptance
are recorded. Earlier cold/warm timing, large-video reliability and gesture/lifecycle
checks no longer keep MOBILE-004 open after the 2026-09-10 user completion confirmation. Do not restart the initial Home implementation.
Prerequisite for production integration: MOBILE-001. Pure layout/state algorithms may be developed/tested earlier.

Initial destinations:

- Home;
- Library.

Home order:

1. dominant canonical Recent gallery using `{type: "recent"}`;
2. visited classifications and daily classification covers;
3. secondary date/creator Revisit that must not delay first useful Recent paint.

Do not restore Continue/이어보기 cards without a new user request.

Gallery requirements:

- justified rows preserving every item’s full intrinsic aspect ratio;
- ragged final row allowed;
- video uses the same geometry with a clear marker;
- Large / Balanced / Compact target-row-height modes;
- density preference persisted on device;
- reflow should preserve the visual anchor where practical;
- bounded pagination/DOM.

State continuity:

- keep the previous useful grid until the new view’s first page commits;
- ignore stale/superseded requests;
- restore route/view, density, viewer sequence, and scroll position when returning;
- on foreground/visibility return, Home/Recent re-entry, or explicit refresh, silently refresh the first useful page instead of requiring a full page reload;
- reconcile changed server state in place so newly replicated canonical Assets appear without blanking the current grid or losing the visual anchor;
- portrait classification navigation is a drawer/sheet; landscape may use a persistent sidebar.

Pending Capture preview:

- Home/Recent may compose server-stored pending Captures with canonical Cloud Library results so media saved while the PC is offline becomes visible promptly;
- pending items must carry an explicit lightweight state such as `처리 대기` and must never count as canonical Asset/classification membership;
- ordering may use the server-received/capture time, but canonical Asset ordering remains authoritative once desktop ingestion finishes;
- after desktop processing, `Added` should converge to the canonical Asset without showing both copies;
- confirmed `ExactDuplicate` must not remain as a second pending tile once the existing canonical Asset is known;
- `ReviewPending` remains non-canonical and should be surfaced as review-needed or kept out of the ordinary canonical Recent stream until resolved;
- mobile does not independently reimplement the desktop duplicate/similarity decision; before desktop processing, a pending Capture may still later prove to be a duplicate.

Viewer requirements:

- image/video initially fit completely inside the usable Galaxy Tab viewport;
- contain/letterbox rather than crop;
- image pinch zoom only; pan only after zoom beyond fitted scale;
- fitted horizontal gesture belongs to previous/next;
- native video controls remain usable and do not trigger gallery swipes.

Progressive loading:

- reuse the already rendered thumbnail immediately;
- request original in the background;
- decode original before in-place replacement;
- never blank a useful thumbnail while loading;
- original failure leaves thumbnail/poster with non-destructive retry;
- preload at most previous and next image originals, deduplicated by asset/variant;
- do not preload neighboring video originals.

Remaining exclusions (Collections shipped separately in MOBILE-005):

- Online Manga Catalog;
- classification editing/bulk management;
- a third `display.webp` derivative;
- server/mobile write-back.

Device gate: pass all documented Galaxy Tab S11 portrait checks first, then landscape, and measure cold/warm first visual, original replacement, adjacent navigation, and video first frame before adding another derivative.

## MOBILE-002 — Read-only Android DocumentsProvider

Status: `DONE` — 2026-09-10 사용자 실사용 확인으로 완료 처리.
The main APK now contains both read-only DocumentsProvider and API33+ CloudMediaProvider,
with classification folders/albums, stable identities, complete metadata snapshots,
cancellation and a shared 1 GiB cache. Selected file transfers are bounded to 512 MiB.
The old PoC remains installed separately; it is not the sole Picker implementation.
Earlier SAF/multi-select/recipient/cancellation/provider-restart checks and the historical
Photo Picker empty-list observation are retained as diagnostic history, but no longer keep
MOBILE-002 open after the 2026-09-10 user completion confirmation. Samsung Gallery > albums > all
did show 임시보관 with three files.
Prerequisite: MOBILE-001. May proceed in parallel with MOBILE-004 after the native cache/auth boundary is stable.

Initial boundary:

- one read-only Lakomics root in Android system file picker;
- classification folders;
- stable asset document IDs;
- cached cursor metadata;
- thumbnail support;
- short-lived on-demand media-ticket download to app cache;
- cancellation/cleanup and `notifyChange` after refresh;
- no rename/move/delete/upload-on-close in the first version.

## MOBILE-005 — Read-only Collections on Android

Status: `DONE` — deployed, source-cover repair verified and Galaxy Tab presentation
accepted by the user on 2026-09-07. All 340 Collections have primary cover references;
2,332 volume/edition covers are published. APK 0.3.2 removed cover effects/black boxes
and duplicate volume captions; the installed APK recorded on 2026-09-07 was 0.3.3. Manga Catalog remains
separate work under MOBILE-006/007/008.

Goal: PC-off Collection browsing, with PC owning metadata/artwork and Android viewing only. Keep game package/hero, manga volume shelf and movie poster/backdrop distinctions. Preserve IDs, editions and manual Showcase ordering; do not import provider artwork into Assets or expose provider configuration/local paths.

- [x] Server (`server/lakomics-api/mobile_collections.py`, registration in `app.py`, focused isolated-DB tests): authenticated immutable artwork preparation, atomic complete Collection snapshot publication with compare-and-swap revision, paginated type/search/Showcase list, detail and short-lived artwork tickets. Unpublished, empty and failed states must differ. Old snapshot remains readable after failed publication.
- [x] PC (`app/src-tauri/src/cloud/collections.rs`, cloud client/command registration and targeted fixture tests): side-effect-free snapshot extraction from existing committed rows; no provider fetch, migration or lazy volume/artwork import. Omit local paths/raw bindings. Explicit publication uploads content-addressed artwork first, then complete metadata; interruption cannot publish an incomplete snapshot. Make the operation callable through an explicit PC control, not a new automatic polling loop.
- [x] Android/React (`android` native read allowlist/shared media cache, `app/mobile-client/Collections.tsx` and owning navigation): library/type/Showcase browsing, retained list state, cover-led detail and edition-aware volume appreciation; read-only controls only. Reuse PC presentation primitives where their runtime is compatible, otherwise match the existing material/geometry without importing Tauri/provider code.
- [x] Isolated server/PC fixtures, mobile navigation tests, TypeScript/build and browser layouts passed. Explicitly authorized deployment/publication and subsequent Galaxy Tab cover/volume viewing and user polish acceptance completed. Detailed historical checkpoints follow; their earlier pending gates are superseded by the final source-cover/device evidence.

Contract v1: GET `/v1/collections` accepts `type=game|manga|movie`, `q`, `showcase`, `limit<=48`, opaque `cursor`; replies `{ready,revision,publishedAt,items,nextCursor}`. GET `/v1/collections/{id}` replies `{revision,item}`. Public item uses the existing camelCase CollectionSummary display fields (without sourcePath), and detail adds camelCase volumes plus artwork descriptors `{id,kind,selected,thumbnailAvailable,originalAvailable}`. POST `/v1/collections/{id}/artworks/{artworkId}/media-ticket` takes `{variant:thumbnail|original}` and returns the existing Ticket shape. PC-only POST `/v1/collections/artworks/prepare` takes `{sha256,sizeBytes,contentType}`, returns `{objectKey,uploadUrl,requiredHeaders}` (null URL on an existing exact object). PC-only PUT `/v1/collections/replica` takes `{version:1,baseRevision:null|string,collections:[...]}`; private artwork variants are `{sha256,sizeBytes,contentType,objectKey}` under `work-artwork/mobile/<sha256>`. Server validates referenced objects before atomic publication and rejects stale baseRevision. No Android access to prepare/publish routes.

Verification checkpoint: 81 server tests (including 12 Collection cases), PC publisher
fixtures, PC TypeScript, 45 mobile tests, mobile TypeScript/Vite and Android build
passed. Native policy/cache/transfer and packaged asset/signature checks passed.
Browser fixtures covered type/list/detail/volume navigation at tablet and phone widths.
Final integration review was inline, not independent.

Deployment/publication was explicitly approved and completed. The first snapshot's
cover omissions were repaired in the later source-cover publication below; do not
repeat the first publication or treat its earlier device-pending note as current.
The 2026-09-07 APK 0.3.3 checkpoint retains the PC icon and user-accepted plain-cover/volume polish.
Source-cover repair completed (2026-09-07): publication revision `3b640e2627ad526d7b3a8764bca87adc6cc4f04796a9373881d5c3910a196898`; 340 works, 2,803 artwork records, 5,588 unique blobs (4,204 uploaded in this repair), 2,332 volume/edition covers. Full comparison with the preceding replica confirmed 261 recovered primary covers, all 79 existing selected covers retained, and every existing volume ID/number/edition/label/release field retained. Every current work and volume has a thumbnail reference. Type pagination had 181 game, 147 manga and 12 movie records with no duplicate IDs; representative original and thumbnail downloads passed SHA-256 checks. Service active/running, NRestarts=0. Galaxy Tab SM-X730 running installed APK 0.3.1 was woken and refreshed: the game grid loaded covers and a previously missing manga (Prison School) displayed its primary cover and ordered 28-volume shelf. No APK rebuild/install was needed. The operation opened the source DB READ_ONLY and wrote previews only to TEMP. Prior replica backup: `/home/linuxuser/lakomics-api/backups/collections-before-source-20260907T053812Z.json`. An interrupted preparation attempt left its TEMP preview directory; manual cleanup was blocked by automatic approval policy, and no workaround deletion was attempted. The successful attempt retained normal TempDir lifecycle cleanup.

## MOBILE-006 — Shared Manga Catalog browsing

Status: `DONE` — 2026-09-10 사용자 실사용 확인으로 완료 처리. Shared catalog browsing and the v2 performance/Reader server slice are
deployed. The current publication was upgraded in place to the v2 projection with unchanged
revision; production default search is now prepared server-side and the authenticated Reader
returns ordered validated page manifests. Android 0.4.3 uses a fullscreen one-page reader with
horizontal page navigation, screen-fit rendering, 1x–5x pinch zoom and bounded drag while
retaining device-local position, ±2 page prefetch, one-shot expired-manifest refresh and shared
native cover/page caching. Reader chrome appears only on a short tap. Selecting bookmark scope
forces Latest sort. Server evidence includes 16 Python catalog/replica tests, production-scale
timing and a real k-hentai/siam-cdn Reader canary. The prior APK/Galaxy Tab acceptance gate is
superseded by the 2026-09-10 user completion confirmation.

User scope: PC-style catalog design with minimal editing. Search preserves provider/work
identity, language scope, blocked tags/categories and confirmed edition groups. The legacy
upstream proxy is not the shared search contract. Reader is read-only; offline full-gallery
download and cross-device reading progress remain deferred.

## EXT-005 — Deep list navigation and folder ordering

Status: `DONE`

Window/list mode traverses the actual hierarchy beyond levels 2/3/4/5, with deeper
surfaces becoming darker. The save-check pop animation is removed. Settings embeds
the real list and supports hold/drag ordering within siblings, automatic persistence,
rollback on failure and keyboard ordering. Model/DOM/worker tests and browser checks
passed. Actual Galaxy Tab long-press reorder ergonomics remain a follow-up observation;
do not confuse the verified temporary-save long press with a full reorder device test.

## EXT-006 — Device-only temporary image saving

Status: `DONE` — core save and local album path verified; recipient compatibility is
tracked by MOBILE-002 rather than closed by this status.

The separate green root-list action opens APK 0.3.3, downloads directly and publishes
to `Pictures/Lakomics/임시보관/` without server upload. Real Titanium handoff, complete
MediaStore write and a test recipient's 30,320-byte read passed. Samsung Gallery's
all-albums view shows the folder; it need not appear among selected major albums.
The current implementation intentionally opens a save-progress Activity. Removing
that transition was discussed as a UX improvement, not implemented or committed.

## EXT-007 — Arca JPEG download URL optimization

Status: `DONE` — user confirmed extension 15.59 activation and improved speed.

Only `https://arca.live/` pages use the bounded JPEG optimization for both temporary
and permanent saves. Known positive width <=1280 keeps the selected JPEG URL without
forcing orig; explicit original requests, unknown/large widths and other formats
retain their prior handling. ArcaRefresher attribution/MIT notice is included.
34 focused URL/controller tests passed. User-observed improvement is not a numerical
throughput benchmark or proof of byte/quality equivalence for every source image.

## EXT-008 — First-open double activation

Status: `DONE` — 2026-09-10 사용자 확인. The local `idle -> armed -> opening -> list-open` controller has focused coverage proving a first gesture cannot open twice and release during asynchronous opening does not cancel/retrigger it. The prior Chromium/Titanium/Galaxy acceptance gate is superseded by this user completion confirmation; the preserved legacy `extension/` is not modified by this fix.

Legacy user report: the first extension-window invocation could double-handle a touch/tap. The new list-only client replaces the radial/touch-held path with a one-open-per-pointer state machine; keep device acceptance focused on first invocation, release/click-through, cancellation and immediate reopen.

## EXT-009 — GIF saving failure

Status: `DONE` — 2026-09-10 사용자 확인. GIF has an explicit `animated_gif` server/PC capture identity, URL/filename detection, server-only permanent-save semantics and Android temporary-intent eligibility. A Rust end-to-end fixture verified a real two-frame GIF reaches the Lakomics library as `MediaSummary::Gif` with byte-for-byte original content. Existing Android temporary storage accepts `image/gif` and copies the original file; the prior Titanium/Galaxy acceptance gate is superseded by this user completion confirmation. The preserved legacy `extension/` remains unchanged.

## EXT-010 — List-only slim extension and server-owned profile sync

Status: `DONE` — 2026-09-10 사용자 확인으로 목록형 확장 전환을 완료 처리. The earlier cross-device acceptance gate is superseded by this completion confirmation. 2026-09-09 local implementation includes the separate `extension-list/` package, server-issued scoped pairing/profile sync, a local QR pairing surface plus scan-to-pair bridge for PC → Galaxy Tab setup, list-native ordering/pins, minimal invocation state machine, server-first capture, and explicit GIF transport into the PC library. Focused extension tests, TypeScript and Rust GIF ingestion tests pass locally. The server portion is deployed to `laku-tokyo`: production `app.py` SHA-256 `4428342f29fc2ea978f06fb903202f076a6b0dc12f8578f2bcefcff5e6f966dc`, `capture_store.py` SHA-256 `d465e14f3d5fefe637defa48f05ff26184ed5b33be812f647d1c7ffce66a31a3`; pre-deploy code plus a 12,804,096-byte SQLite online backup are retained under `backups/extension-list-20260909-1615/` with `quick_check=ok`. Post-restart service is active with `NRestarts=0`, raw and Tailscale HTTPS health return 200, 489/489 existing captures were preserved, GIF/profile schemas are active, and an HTTPS pairing -> bootstrap -> revoke canary passed without exposing credentials. The VPS candidate's full `tests.test_capture_api` suite passed 49 tests in the production venv. The existing `extension/` remains available as the preserved fallback/reference implementation.

### Product goal

아래 EXT-010의 목표·단계·완료 기준은 2026-09-09 목록형 전환 당시 기록이다. 서버 소유 분류/프로필·페어링·저장 계약은 유지하지만, 반원/슬롯을 금지하는 옛 시각·입력 요구는 이후 구현된 EXT-011이 대체한다. 완료된 list-only 전환을 새 실행 계획으로 다시 잡지 않는다.

Create a **separate list-only collector extension** while leaving the current `extension/` implementation intact as the working reference/fallback. The new extension is not a radial mode with the donut hidden: it is a clean client whose normal job is only to detect media, open the classification list, submit a save, and reflect Lakomics-owned state.

The normal setup experience is one step:

`Lakomics -> Copy extension pairing link -> paste once in the new extension -> connected`

After pairing, classifications, pinned destinations, list ordering and portable collector preferences converge automatically through the Lakomics server. There is no normal UI for separate PC connection keys, localhost/Tailscale selection, Cloud Collector setup, manual portable-backup push/restore, donut layout, secondary-ring visibility, or local fallback-tree editing.

### Non-goals and preservation rules

- Do not modify, slim, or migrate the existing `extension/` in place. Build the new implementation under a separate directory, working name `extension-list/`.
- Do not delete the old extension, its current manifest identity, its portable backup, or its existing direct-PC path during this work.
- Do not introduce a new frontend framework, build system, ANN/vector service, or general account system merely for this extension.
- Preserve current site/source support where it remains useful: X, ordinary HTTPS pages, Arca, DCInside, image/video detection, X metadata, saved-state marking, optional X auto-like, temporary Android image save, and X translation.
- Do not carry radial-only behavior forward for compatibility. Radial layout, gesture hit-testing, dwell, rings, slot pages, hidden-secondary presentation and local donut trees are intentionally retired from the new extension.
- The new extension and the old collector must not both be enabled for real interaction acceptance in the same browser profile because both can intercept the same media gesture. They may coexist as installed packages, but one collector is enabled at a time during acceptance.

### Source-of-truth model

The Lakomics server owns portable extension state. The new extension owns only credentials, device/browser capabilities, ephemeral caches, pending offline mutations and other device-specific state.

Server-owned state:

- canonical Lakomics classification snapshot and classification revision;
- pinned/favorite classification destinations and their order;
- per-parent list/sibling ordering;
- portable collector preferences such as X auto-like and X Translate enabled state;
- profile schema version, profile revision and update timestamp;
- optional future portable list presentation fields only when they are real user preferences.

Device-local state:

- scoped extension bearer token and paired server origin;
- browser permission state and feature capability detection;
- Android temporary-save intent/capability and other genuinely device-local browser capabilities;
- translation provider secrets/API keys; portable non-secret translation preferences may sync;
- validated cached profile/classification snapshots;
- bounded offline profile-patch outbox and transient diagnostics.

Do not store bearer tokens, pairing secrets or external provider API keys inside the server profile document.

### Pairing and authentication contract

Normal setup uses **one pairing URL/string**, not separate server/token fields. Lakomics creates a short-lived single-use pairing secret on the server and presents a fragment-bearing HTTPS pairing URL. Desktop renders that URL as a local QR as well as a copyable link; the Android/Titanium bridge can scan/open it and exchange the secret without a second connection setting.

Target flow:

1. Lakomics desktop, authenticated with the existing server/admin credential, requests a pairing secret.
2. Server stores only a bounded/hashed pairing record with a short expiry and single-use state.
3. User pastes the one pairing URL into the new extension.
4. Extension exchanges the secret for a **scoped extension client token** and bootstrap metadata.
5. Extension stores the resulting server origin + client token locally and discards the pairing secret.
6. The client token grants only the extension capabilities required by this plan: extension bootstrap/profile read-write, classification read, capture creation/status needed by save confirmation, and saved-media state read. It is not the server administration token.
7. Revocation is per extension client without rotating the server's desktop/admin credential.

For development/migration only, a hidden/manual base-URL + token path may exist if required. It is not the normal product UI or acceptance path.

Production pairing/server origins should be HTTPS. Localhost exceptions are development-only and must not silently broaden production origin validation.

### Versioned server profile API

Add a small server-owned extension profile rather than reusing the current encrypted `extension-backup` blob as the live state. The existing backup endpoint remains migration/recovery material only.

Preferred contract:

- `GET /v1/extension/bootstrap` — authenticated capability/bootstrap response containing API/profile/classification revisions and the current profile/classification payloads when practical.
- `GET /v1/extension/profile` — current profile plus revision/ETag.
- `PATCH /v1/extension/profile` — partial user mutation with expected revision/If-Match semantics.
- Existing or revised `GET /v1/classifications` — canonical classification snapshot with a stable revision/ETag.
- Capture/saved-state endpoints required by the unified save path below.

Profile v1 semantics should be small and explicit, for example:

```json
{
  "schemaVersion": 1,
  "revision": 12,
  "pinnedClassificationIds": ["..."],
  "listOrder": {
    "__root__": ["..."],
    "<parent-id>": ["..."]
  },
  "preferences": {
    "autoLikeOnSave": true,
    "xTranslateEnabled": true
  }
}
```

Do not copy current radial layout, secondary usage buckets, hidden secondary IDs, local radial tree, touch-persistent state, or menu-mode selection into profile v1.

### Profile synchronization and conflict contract

The list should be usable immediately from the last validated cache, then revalidate against the server without blocking the first-open UI on a network round trip.

- On service-worker startup and after pairing, load bootstrap/profile/classifications.
- On list open, render the validated local snapshot immediately and trigger a bounded freshness check if needed.
- Use revision/ETag conditional reads so unchanged profile/classification state is cheap.
- User edits are sent as **partial patches**, not whole-profile replacement. Reordering one folder patches only that parent order; pin edits patch only pinned state.
- On revision conflict, refetch the latest profile, replay the user's still-valid local field patch onto it, and retry once. A second conflict is surfaced rather than looping indefinitely.
- Offline profile edits enter a bounded local outbox, coalesced by logical field/key. They retry on startup/connectivity/future interaction and are removed only after server acknowledgement.
- Removed classification IDs are ignored when rendering stored order/pins. Newly added siblings appear after explicitly ordered siblings. Do not silently remap IDs by name in the steady-state protocol; any old-extension migration remapping is a one-time migration concern.
- A profile update received from another paired device becomes visible on the next bounded refresh without a manual push/restore action.

### Classification/list model — no radial dependency

Create a list-native classification model. `list-collector.js` must no longer call `LakomicsRadial`, consume radial pages, or treat radial placement as sibling ordering.

Required list behavior:

- canonical parent/child relationships come directly from the server classification entries;
- arbitrary depth remains supported;
- root view presents ordered pinned shortcuts first, followed by canonical root classifications;
- a pinned item is a shortcut, not a move: opening it follows its real canonical children/breadcrumb and saving to it uses its real classification ID;
- per-parent `listOrder` controls visible sibling ordering only;
- removed IDs disappear safely; new siblings append after ordered live IDs;
- folder click enters the folder; leaf click selects; left-swipe saves with a resisted commit gesture, right-swipe goes back, and current-folder save plus keyboard accessibility remain available;
- ordering editor operates on the same list-native model and automatically PATCHes the server profile.

The fixed `임시 저장` action remains an action, never a classification and never part of ordering/profile data.

### Minimal invocation/input state machine

Preserve the familiar invocation semantics initially — mouse drag threshold and touch long-press — but reimplement them only as a **list-open trigger**, not a radial gesture session.

Target state machine:

`idle -> armed(pointer) -> opening -> list-open -> closed`

- A pointer can transition to `opening` at most once.
- While `opening` or `list-open`, subsequent pointer/click events from the opening gesture cannot open or activate the list again.
- Release after the list opens does not select/save anything by itself.
- A single one-shot click/context suppression guard may protect the underlying page after an opening gesture; radial dwell, radial hit-test, touch-held selection, SVG coordinate transforms and click-shield layers are not carried over.
- Loading classifications/profile is coalesced so simultaneous first-open events share one promise rather than mounting twice.

This state machine is the primary redesign surface for EXT-008 (first-open double activation). Reproduce the old failure first, then add a focused regression for one mount/one activation from the first gesture.

### Unified permanent-save route

The new extension's normal permanent-save transport is the **paired Lakomics server**. Remove the user-facing PC/Cloud/Remote routing matrix from the new client.

Target flow:

`media candidate -> classification ID -> authenticated server capture -> server stores/fetches safely -> PC Cloud Capture consumer imports when available`

- X, Arca, DCInside and generic public HTTPS image/video captures should converge through one versioned server capture contract.
- Extend/generalize the current server capture API rather than reintroducing direct-PC routing inside the new extension.
- Known sources keep source-specific host validation where useful. Generic web capture must reuse equivalent public-URL/SSRF protections: HTTPS, no credentials, public address validation/revalidation, bounded redirects, bounded bytes/time, and no browser-cookie forwarding.
- Audio/files, login-protected URLs, blob/HLS/DASH and other unsupported media fail explicitly in the slim client rather than silently invoking Android/browser downloads.
- Default save policy for the slim client is server-only for supported permanent media. Timeout/transport ambiguity uses bounded server confirmation; a failed server save is reported as failure and does not fall back to `chrome.downloads`.
- Server timeout/failure confirmation must remain bounded so an ambiguous response is resolved without submitting or reporting a duplicate capture.
- Temporary Android save remains intentionally device-local and bypasses the permanent server capture path.

### GIF contract / EXT-009

GIF support is a release gate for the new client, not an optional follow-up.

- Reproduce current GIF failure for permanent save and Android temporary save separately.
- Preserve animated GIF bytes/animation semantics. Do not flatten GIF to PNG/WebP or silently label it as ordinary video merely to pass transport validation.
- The server capture contract must represent GIF/animated image identity explicitly enough for the PC importer to restore the correct Lakomics media kind/content type.
- Source detection must not misclassify an animated GIF as a static image when the original URL/content type proves GIF.
- Permanent GIF saves stay on the server capture path; Android temporary save must preserve the original GIF extension/content semantics.
- Android temporary save should publish a valid animated GIF to MediaStore when the source is a public supported GIF, or return an explicit unsupported result if the native receiver cannot yet preserve it; silent static conversion is not acceptable.

### Saved-state and X behavior

Retain useful X-only behavior without pulling old architecture back in:

- X saved-media badges/index should read a server-backed authoritative state or revisioned snapshot plus a short-lived local recent-save overlay.
- Successful permanent capture should mark the relevant X media locally immediately, then converge with server/PC saved state.
- X auto-like remains optional and profile-controlled; it runs only after a successful relevant save and must never like the wrong outer/quoted post.
- X Translate remains a standalone optional content feature. Sync only non-secret enable/model preferences that are truly portable; provider credentials remain device-local.

### New extension source shape

Target a smaller, explicit module graph under `extension-list/`. Exact filenames may adjust during implementation, but the dependency direction should resemble:

```text
extension-list/
  manifest.json
  src/
    background.js              # message router only
    api-client.js              # paired server auth/request/ETag
    profile-store.js           # cache, outbox, merge/retry
    classification-tree.js     # canonical tree + pins/order
    save-client.js             # server capture + bounded confirmation
    content.js                 # minimal invocation controller
    list-collector.js          # list UI only
    x-source.js / x-gallery.js
    forum-source.js
    x-translate.js
    defaults.js                # genuinely device-local defaults only
  options/
    options.html/css/js        # pairing, status, minimal device prefs
  tests/
```

Do not copy `gesture.js`, radial `layout.js`, donut SVG rendering, radial options editor, secondary presentation logic or local donut tree into the new implementation.

The old generated MV3 worker remains untouched. Give the new extension its own deterministic bundle/generation entry if Titanium/Chromium compatibility still requires the tracked worker-bundle pattern. Do not hand-edit generated workers.

Audit the current mobile bridge/library prototype files before copying them. Default to excluding functionality already owned by the native Android app unless the new collector directly needs it.

### Extension identity and side-by-side safety

The new extension uses a distinct manifest name/identity/storage namespace so the old package remains installable as fallback. Do not reuse the old direct-PC authorization assumption (`nclkmjmmlcdaeomgadndeangccfidfbk`) as the new extension's security boundary; server-issued scoped credentials replace it for the new path.

During development, do not treat simultaneous activation of both collectors on the same page as supported. Browser acceptance enables one collector at a time. A later explicit coexistence feature would require a separate arbitration design.

### Legacy-state migration

Migration is subordinate to the clean architecture.

- Do not let the new runtime depend on legacy radial/local-tree/portable-backup formats.
- If the existing server-side `extension-backup` can be safely decoded client-side using already available legacy credentials, offer a **one-time optional import** of portable values that map cleanly to profile v1: `listOrder`, pinned IDs, auto-like and translate-enabled state.
- Ignore radial placement, hidden-secondary state, usage buckets and local donut tree during migration.
- If safe automatic import is not possible, keep the old extension unchanged and allow the user to establish pins/order once in the new profile. Do not broaden credential exposure to make migration automatic.

### Offline and failure behavior

- Pairing requires a reachable server and succeeds atomically or leaves no half-configured credential state.
- Once paired, cached classifications/profile may open offline with a visible stale/offline indication only when useful; normal browsing should not block on network timeouts.
- Offline profile edits are queued/coalesced locally and later reconciled; they do not disappear on service-worker suspension.
- Permanent server save failure is explicit. Bounded confirmation distinguishes a lost response from a real failure; the slim client does not start an Android/browser download as a substitute.
- Corrupt/invalid cached profile/classification data is discarded and refetched, never trusted as authoritative state.
- Pair/client revocation produces a clear “pair again” state without deleting unrelated browser downloads or old-extension data.

### Security contract

- Extension client tokens are scoped, revocable and stored only in extension-local credential storage.
- Pairing secrets are single-use and short-lived; logs/errors never include the secret or bearer token.
- Server profile payloads contain no credentials.
- Server capture keeps strict SSRF/public-host protections and bounded downloads; generic HTTPS support is not permission to create an open proxy.
- Page content never receives server credentials. List UI remains isolated from tokens; service-worker/background code owns authenticated requests.
- Browser translation provider keys remain local and are not synchronized through Lakomics profile APIs.

### Implementation phases and gates

#### Phase A — Freeze baseline and create the clean sibling package

- Record current `extension/` manifest/version and focused tests as reference evidence.
- Create `extension-list/` with a distinct manifest identity; copy only still-required source detectors/behaviors.
- Establish list-native model tests before porting settings or server sync.
- Gate: old `extension/` source has no functional diff from this phase; new package loads independently with no radial modules.

#### Phase B — Server pairing, scoped auth and profile/classification bootstrap

- Add server pairing/client-token storage and bootstrap/profile revision contracts.
- Add extension API client, local validated cache and profile patch outbox.
- Gate: a fresh browser profile pastes one pairing link and receives classifications + profile without any second connection setting; revoke/re-pair and offline-cache behavior are covered.

#### Phase C — List-native collector and synchronized pins/order

- Remove every `LakomicsRadial` dependency from the new list model.
- Implement root pinned shortcuts, canonical deep navigation and per-parent ordering.
- Auto-PATCH pin/order edits to the server; conflict retry uses the field-level patch contract.
- Gate: two paired extension instances converge on pin/order changes without manual backup push/restore; deep folders and newly added/removed classifications remain correct.

#### Phase D — Minimal invocation controller / EXT-008

- Port media candidate detection to the new content controller.
- Implement the one-open-per-pointer state machine and focused first-open double-activation regression.
- Gate: first touch/mouse invocation mounts exactly one list and release/click-through cannot cause a second activation or accidental save.

#### Phase E — Unified server capture, GIF fix and saved-state convergence

- Generalize the server capture route for supported sources/media while preserving validation bounds.
- Implement server-only slim save client for supported permanent media with bounded confirmation and explicit failure.
- Fix GIF semantics end to end and refresh saved-media/X markers.
- Gate: X/static image, public GIF, video, Arca image, DCInside supported media and generic public HTTPS image each take the intended route; unsupported/private cases fail explicitly without browser download; GIF remains animated.

#### Phase F — Options/settings diet and feature audit

- Replace the 900-line current-style options surface with pairing status, disconnect/re-pair, server/profile sync status, and only genuinely device-local controls that still need user choice.
- Keep X Translate credentials/settings only to the extent the retained translate feature requires them.
- Audit mobile bridge/prototype/patch/release-note carry-over before inclusion; do not copy dead files for familiarity.
- Gate: a new user can configure the extension without understanding PC vs Cloud vs Tailscale vs backup vs radial concepts.

#### Phase G — Cross-device/native acceptance and cutover readiness

- Chromium desktop and Titanium Android: pair, open list, deep navigation, pin/order sync, save, restart/reopen, offline cache/recovery.
- Galaxy Tab: first-open touch regression, temporary image/GIF behavior, list reorder ergonomics.
- Windows/Linux Lakomics: server-published classifications and Cloud Capture import remain compatible; no direct-PC requirement exists for the new extension.
- Only after these gates may the user decide whether the new package replaces the old installed collector. Do not delete the old implementation as part of acceptance.

### Acceptance scenarios

1. **Fresh install:** only one pairing link is entered; no other endpoint/token/layout setup is required.
2. **Second device:** pairing immediately reproduces the same classification tree, pins and sibling order.
3. **Cross-device edit:** pin/reorder on device A appears on device B after bounded refresh; concurrent revision conflict does not lose an unrelated field edit.
4. **Offline open:** previously validated list opens without waiting through a dead-server timeout; stale state is not misrepresented as a fresh server read.
5. **Deep hierarchy:** 5+ levels navigate using canonical parent IDs with correct breadcrumb/back behavior.
6. **First-open input:** exactly one list mounts from the first gesture; release/tap does not double-open or auto-select.
7. **Permanent save:** supported media uses one server route and the classification ID remains intact through later PC import.
8. **GIF:** permanent and temporary GIF behavior is explicitly verified; animation is preserved where supported and never silently flattened.
9. **Server capture failure:** bounded confirmation prevents duplicate capture; a real failure stays a server failure and never produces a browser/Android download or a false “Lakomics saved” result.
10. **Profile persistence:** browser/service-worker restart does not lose acknowledged pin/order state or pending offline profile edits.
11. **Revocation:** a revoked extension client cannot read/write profile or create captures and is prompted to pair again.
12. **Old extension preservation:** existing `extension/` remains buildable/usable as the reference fallback and is not silently migrated or overwritten.

### Verification discipline

Start with focused module tests rather than repeatedly running the entire extension suite. New coverage should emphasize contracts the old radial tests cannot prove:

- pairing parser/exchange and credential non-leakage;
- profile revision conflict/rebase and offline outbox persistence;
- list-native canonical tree ordering/pins without `LakomicsRadial`;
- one-open-per-pointer controller behavior;
- server capture source/media validation, timeout confirmation and GIF handling;
- options fresh-install flow requiring only one pairing input;
- package/bundle parity for the new manifest worker.

Browser/device acceptance is required for pointer/touch behavior and Android intent handling; Node/jsdom tests are not substitutes for Titanium/Galaxy native behavior. Server endpoint tests use isolated test DB/storage and do not deploy or mutate production captures without separate approval.

### Exit criteria before implementation is called complete

The work is complete only when the new package can be installed on a clean browser profile, paired with one Lakomics-generated link, and used without radial/local-tree/PC-remote/backup configuration; portable list state syncs automatically; normal saves use the unified server route; EXT-008 and EXT-009 have reproductions plus passing fixes; and the old extension remains untouched and available as fallback.

---

## LONG-002A — Type-aware presentation foundation and normal Works visual pass

Parent item: legacy `LONG-002`
Status: `DONE` — user accepted the Collection finishing checks on 2026-09-06.
Legacy LONG-002 remains `PARTIAL` only for the separate later focused-cover/Display
scope. Normal type-specific presentation and its user visual acceptance are complete.

2026-09-05 first reskin slice: Quiet Archive typography/fallback and Works depth tokens,
flat Collection captions, Manga cover baselines/shared support lines and below-cover release
captions, conditional edition controls, and Game hero/package calibration are implemented.
Existing CollectionOverlay/CollectionCard/GameCollectionDetail tests: 51 passed; TypeScript
check passed. Isolated browser fixtures covered mixed cover ratios, 20 volumes, multiple/single
editions, long Korean/Japanese titles, keyboard focus, and sparse Game art at 960/800px widths.
Native Tauri visual acceptance for that first slice was unverified; no active production
library was opened or mutated for that check. The later implementation below supersedes
its pending Game composition and type-specific tile wording.

Implemented follow-up (2026-09-06, `9a99ed5`):

- Game case dimensions follow the cover aspect ratio with bounded scaling, preserving
  the full image without exposed empty case areas; Manga shelf content wraps within
  the available width; Film posters use a transparent surround.
- Artwork candidates and galleries preserve portrait images. Only the candidate image
  row scrolls horizontally; selection/navigation actions stay in the dialog width.
- IGDB hero choices include both artworks and screenshots, with smaller candidate
  thumbnails; TMDB candidate thumbnails are also smaller. Live provider latency is
  not guaranteed by these changes.
- Collection cover/artwork viewers consume Back before leaving the work detail.
- Work information, editions, ownership, release status and management controls use
  the existing sidebar. Detail views omit the redundant work-type navigation; the
  library retains it. The notification button shares the search/add centerline.
- Game/Manga/Film cards show release dates below creator/company, formatted `YY.M.D`
  with a full-year fallback. Film metadata selects the earliest available TMDB release
  date; this does not imply every previously saved work has been refreshed.
- Existing `CollectionCard`, physical cover and artwork gallery components provide
  the type-specific presentation; do not add a second renderer just to introduce the
  planned `WorkTile`/`ArtworkStrip` names.

Verification: focused frontend/Rust checks and TypeScript passed during implementation.
The latest spacing-only adjustment was not agent browser-tested. The user accepted
clipping, portrait artwork, sidebar density and Back behavior on 2026-09-06;
this is user acceptance, not a new automated/native test run. Film/Series expansion remains WORKS-001, and
complete-cover interaction remains LONG-002B.

Shared presentation primitives should remain lightweight and type-aware:

- type-aware `WorkTile`;
- thin book/package presentation primitive where reuse is real;
- `ArtworkStrip`;
- `RelatedWorksRail`;
- `MetadataLine`;
- a small `collectionType -> presentation preset` mapping.

Ordinary grids prefer DOM/CSS and bounded static rendering. The approved closed game case may keep the current bounded 2D projection/canvas path for edge quality; this is not permission to introduce Three.js/WebGL or continuous pointer tracking.

### LONG-002A.1 — Manga Shelf Grid quality baseline

Implemented baseline; use the retained criteria below for final visual acceptance.

Normal manga detail:

- replace independent `CollectionVolumeGrid` tiles with an open shelf presentation;
- shelf is only a horizontal support/contact cue, not simulated furniture;
- cover front remains roughly 90–95% of perceived object;
- minimal book/page-edge depth;
- shared baseline and subtle contact shadow;
- routine state moves below/around the cover rather than obscuring artwork;
- hide edition controls when only one edition exists;
- prefer meaningful edition names over numbered implementation drawers;
- clicking a volume prioritizes cover appreciation with ordered previous/next.

This manga shelf is part of the normal type-specific detail preset. It is **not** the later LONG-004 global Display/Shelf mode.

### LONG-002A.2 — Game Exhibit refinement

The hero/package composition and artwork improvements above are implemented. Use the
following criteria for final refinement, rather than restarting the visual pass:

- reduce excessive hero vertical dominance so lower content enters the viewport earlier;
- make hero, package, title, and identity one coherent composition;
- use compact sentence-like metadata instead of field-box rhythm;
- personal rating outranks provider state/external scores;
- `ArtworkStrip` adapts gracefully to 1, 2, 3, or many screenshots instead of leaving a dead lower half;
- move `작품 관리` toward quiet overflow chrome;
- richer IGDB data is added only when it becomes structural UI such as release history, franchise/related works, or useful artwork.

### LONG-002A.3 — Type-specific Collection library `WorkTile`

Preserve the current Chrome 03b contextual shell and its icon-first search/settings behavior; do not recreate the retired horizontal toolbar.

At a glance:

- Game reads as a shallow package collection;
- Manga reads as shallow books/shelf library;
- Video reads as a flat poster archive.

Reduce redundant body headings when the contextual index/current location already communicates Collection -> Library/Showcase -> type, allowing artwork to begin sooner.

Do not turn the normal library into a decorative showcase.

## WORKS-002 — Simple manga ownership and Korean release notifications

Status: `DONE` — user accepted the Collection finishing checks on 2026-09-06.

Implemented (2026-09-06, `9a99ed5`):

- One current-owned count per edition; saving N records ownership of volumes 1..N.
  Physical/digital choices are absent from the UI. Schema v41 retains compatible
  volume ownership storage; decreasing the count, including zero, is atomic.
- Show latest released volume, missing count and next scheduled volume/date.
  Upcoming volumes are excluded from missing count; unavailable dates stay unknown.
- Korean publication tracking uses the connected Kakao series and an enabled release
  subscription. App startup/hourly checks query works due after 24 hours; this is
  app-running polling, not an OS push notification service.
- New provider volumes (including scheduled ones), date changes and scheduled-to-released
  transitions create persistent events. Opening a work does not acknowledge them;
  explicit confirmation clears the selected events.
- A grid cover badge, total inbox count and in-app discovery message expose unread
  events. Badge numbers count events, not distinct new volumes or missing volumes.
- Ownership only changes the missing count; it does not suppress release events.

Verification already recorded: TypeScript, three focused frontend tests and four Rust
tracking tests passed. The authorized v40 -> v41 active-library migration passed
SQLite quick-check with existing collection, volume, bookmark and release-event rows
preserved. This is migration evidence, not proof of real future-provider detection.

The user accepted the remaining Collection finishing checks on 2026-09-06. No new
native/provider test was run to mark this status. No reseeding or production-data
mutation is authorized by this item.

Known boundaries: Kakao must publish the information; MangaDex-only connections cannot
detect Korean releases. Publisher changes may create a separate series and are deliberately
deferred by the user. Publisher-announcement crawling, OS notifications and off-app polling
are not implemented or implicitly approved follow-up scope.

## LONG-002B — Focused complete-cover interaction

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.
snap and original-image view use actual registered AV cover surfaces and the existing case
renderer. Keyboard, missing-surface and privacy behavior are covered by the green 893-test
frontend suite, and the bundled Tauri app starts successfully. `PARTIAL` is retained for
subjective native visual acceptance with real user cover media. Initial stops change immediately without free-angle rotation; missing
artwork is never synthesized. See [execution evidence](../archive/research/av-covers-execution-plan-20260908.md).
Prerequisites: LONG-002A and truthful front/spine/back surfaces from LONG-001.

- activate side/back interaction only in focused/detail contexts;
- front remains default;
- snap to predictable front/side/back stops;
- keyboard and reduced-motion support;
- missing surfaces fall back to front-only/neutral thickness;
- never invent a fake illustrated spine from unrelated artwork.

## LONG-004 — Optional Display / Shelf mode

Status: `DONE` — 2026-09-13 current-product user acceptance; older native-only gates are historical unless explicitly reopened.

This remains real product scope, but it must not own a separate rendering system.

Implement only after LONG-002A is stable, as an opt-in view consuming the same presets, artwork roles, filters, and Showcase membership/order.

Potential views remain:

- bookshelf;
- DVD/video shelf;
- game package display;
- showcase cabinet.

Rules:

- normal productive grid remains available/default unless the user chooses otherwise;
- front artwork stays recognizable; shelf realism never forces spine-only browsing;
- bounded/virtualized rendering for larger sets;
- only view-mode preference persists, not transient object rotation;
- no room, furniture, lamp, wall, window, or heavy material simulation.

## LONG-003 — Private Vault (current product scope)

Status: `DONE` — 2026-09-13 user acceptance.

The shipped direction uses an externally mounted VeraCrypt/private volume. Lakomics discovers it, keeps portable metadata under `.lakomics`, exposes the conditional `비밀` destination, isolates external video playback, supports title/custom-thumbnail management, and reconciles the mounted vault.

### Superseded native-encryption proposal

The original wording below described a Lakomics-owned encrypted object/container format. That proposal is historical and **not required unfinished work**.

### LONG-003 — Superseded native-encryption proposal (historical wording)

Status: `HOLD`
Risk: CRITICAL/HIGH.

This is an encrypted private-media program, not an extension of normal Trash or AV metadata.

Do not put real user media into a Vault format until all of the following are independently resolved and tested:

1. threat model and leakage budget;
2. key lifecycle + user-held recovery path;
3. versioned authenticated-encryption/object format;
4. nonce/associated-data rules and known-answer/tamper tests;
5. wrong-key and corruption health behavior;
6. encrypted metadata/thumbnails and plaintext-cache rules;
7. interrupted copy/upload/atomic commit semantics;
8. independent security review.

Initial adoption is copy-in only; original normal media remains intact. Video authenticated chunks are a later phase after metadata/image recovery is proven.

---

# Historical review record

# REVIEW-20260909 — 병렬 리뷰 통합 수정 계획

Status: `VERIFY` — 2026-09-09 A–H 코드 수정과 I1 권한 판단 보강 반영. 격리 회귀/브라우저 검증 완료; 네이티브·운영 검증과 Android 성능 측정은 아래 실행 기록에 남김.

## 2026-09-09 실행 기록

작업 기준은 위 HEAD의 Linux 체크아웃과 사용자 승인 계획이다. 운영 자료를 수정하지 않고 임시 라이브러리·서버 DB·브라우저 합성 이미지로 검증했다. 아래는 소스 반영 상태이며 Windows/Android 배포 완료를 뜻하지 않는다.

- **A:** 첫 rename 전 복원 의도를 파일에 기록·동기화하고, 시작 시 migration/아트워크 정리보다 먼저 중단 흔적을 검사한다. 자식 프로세스 강제 종료 4개 지점에서 일반 재개가 중단되고 DB 메타데이터와 `work-artwork/fixture/` 바이트가 보존되는 테스트를 포함해 backup 17개 통과. Windows WAL/파일 교체 네이티브 검증은 남아 있다.
- **B:** 로컬 미디어 처리 끝까지 permit을 보유한다(12개 요청, 최대 6개; remote 예외/오류 반환 검증). 자산 갱신은 현재 범위의 ID를 500개씩 재검증하여 250장 선택 범위를 보존하고 삭제/필터 이탈은 반영한다. 새 첫 페이지가 기존 범위와 완전히 겹치지 않을 때 `처음부터 보기`로 이동한다. 실제 대량 디코딩 중 입력 응답은 네이티브 확인 필요.
- **C:** unmatched 경쟁 결과의 근거도 자동 확정 전에 검증한다. 자산별 트랜잭션에서 현재 적격 캐릭터 목록을 다시 확인한다. 수동 검토는 사용된 근거의 유효성을 유지하면서 승인으로 새로 늘어난 레퍼런스를 허용한다. 조회 명령은 blocking worker로 옮기고 자동 판단의 DB 잠금을 자산 단위로 줄였다. 변경된 경쟁 근거/연속 승인 회귀 통과. 느린 해싱의 잠금 시간과 실제 입력 지연 측정은 남아 있다.
- **D:** 상단 다중 제외(한 번에 200장), 성공 안내 5초 숨김(오류 유지), 고정 상세 영역과 다중 승인/거절, 기존 폴더 등록을 반영했다. 폴더 등록은 직접 소속을 기본으로 하며 하위 포함·개수·기존 캐릭터 연결·기준/대표 선택을 확인하고 한 트랜잭션으로 관계를 만든다. 개수 변경/중복 이름 충돌은 재확인을 요구한다. CHAR-UI-002~006의 원래 요구사항은 아래 항목이 소유한다.
- **E:** 정확 중복의 review/trash/누락·변조 원본을 구분하고 정상 원본 확인 전에 ACK하지 않는다. 교체는 기존 직접 분류 하나를 유지하며 승격과 outbox는 원자적이다. 영속 cursor와 실패 유예로 앞선 25건 실패 뒤의 정상 항목에 도달한다. 미해결 review는 반복 폴링에서도 ACK하지 않고 명시적 Keep existing 완료 후 재다운로드 없이 ACK한다. capture/queue 70개, similarity 20개, 추가 반복 review 1개 및 서버 cursor 테스트 통과.
- **F:** 로컬 자산별 revision을 증가시키고 동시 전송을 직렬화한다. 서버 `prepare`의 `metadata_revision`과 commit의 `expected_revision`/`commit_id`로 CAS 및 동일 요청 재시도를 보장한다. 복원된 클라이언트도 새 prepare에서 서버 revision을 얻으므로 복원된 로컬 정수에 서버 권한을 맡기지 않는다. 늦은 이전 commit 거절, 새 commit 유지, 재시도·복원·legacy 거절을 격리 서버에서 검증했다.
- **G:** 모바일 Reader 응답을 화면/작품/provider/publication 소유권에 묶는다. PC 네이티브 검색은 SQLite progress callback으로 이전 PAGE/COUNT를 중단하고 최신 요청이 최대 4개 슬롯 중 빈 슬롯을 기다리게 한다. 만화 실패 페이지 재시도는 현재 위치를 유지하고 온라인 작품 주소를 기존 해석 경로로 갱신한다. 요청 실패 시 재시도 버튼은 유지된다.
- **H:** Windows 일반 영상 도구 실행도 기존 제한 runner(출력 상한, 30분 deadline, Windows job 회수)를 사용한다. Linux FFmpeg timeout/cancel 네이티브 테스트 1개 통과. Windows 실제 자식 프로세스 회수 및 긴 정상 영상 검증은 남아 있다.
- **I1:** Android tree 자산 접근 판단에서 표시용 캐시 대신 인증된 서버의 현재 폴더 ancestry/membership을 확인하도록 보강했다. 서버 테스트는 자산이 하위에서 부모 폴더로 이동하면 옛 하위 권한이 사라지고 부모 권한은 유지됨을 검증한다. 수신 앱의 영속 tree/document grant 재현 및 APK 컴파일은 Android SDK/JDK/adb·기기가 없어 미검증이다.
- **I2/H1 측정:** Linux Chrome 152 headless, React/Vite 개발 모드, 1440×900, 준비된 합성 SVG 썸네일, CPU throttling 없이 각 규모를 mount 후 60회 스크롤했다. React Profiler commit duration 중앙값/p95는 1천 **9.2/11.0 ms**, 1만 **11.1/13.6 ms**, 5만 **11.6/13.4 ms**. 렌더된 타일 52/58/58개, 관측 JS heap 19.1/16.0/23.5 MiB(강제 GC 없는 시점 값, retained memory 비교가 아님). 1만→5만에서 이 측정은 전체 배열 탐색을 지배적 병목으로 입증하지 않아 알고리즘 교체는 하지 않았다. release/native/cold I/O 결과가 아니며 Android 캐시 1천/1만 miss·잠금 측정(H2)은 기기 준비 후 진행한다.

검증 명령과 범위:

- `cargo test --lib -- --test-threads=1`: 전체 실행 811 passed, 2 failed, 21 ignored. 실패 원인은 revision=1 고정 큐 생성과 테스트 연결에만 붙은 TEMP trigger였으며 수정했다. 이후 영향 범위 `cloud::` 70 passed/1 ignored, backup 17 passed, similarity 20 passed/1 ignored, `character_` 19 passed/4 ignored, 반복 review 1 passed로 재검증했다. 전체 suite를 최종 재실행한 것으로 표기하지 않는다. Linux FFmpeg opt-in timeout/cancel 테스트도 별도로 통과했다.
- 데스크톱 변경 영역 6파일 125 tests 통과 후 후속 수정 영역 PageViewer/OnlineCatalogBrowser 58 tests, AssetBrowser/automation 61 tests 통과. 모바일 Catalog 13 tests 및 데스크톱/모바일 TypeScript 검사 통과.
- 격리 서버 `tests.test_capture_api tests.test_replication_api tests.test_mobile_library_api` 132 tests 및 추가 pending cursor 1 test 통과.
- 브라우저: 넓은 검토 화면에서 선택 전후 타일 x/width 동일, 2장 선택→일괄 승인, 760px에서 가로 넘침 없음. 폴더 등록에서 대상 18장·기준 5장·대표 1장 요청 확인, JS 예외 없음. agent-browser CLI와 headful 실행이 불가하여 설치된 Chrome headless CDP로 확인했다. 독립 리뷰 에이전트 없이 변경 범위 검토와 React 체크리스트를 인라인으로 수행했다.

2026-09-09 dev 사용 중 끊김 후속: 실제 캐릭터 Python worker CPU 약 225%(12 logical CPU 중 2.25코어)를 관측했다. 메인 스레드 5초 샘플은 모두 poll 대기였으므로 해당 샘플로 사용자 끊김을 재현한 것은 아니다. 코드에서 남아 있던 캐릭터 조회/설정/레퍼런스/판단 이력/관계/상태/취소 명령과 자산 열람·노출 기록의 동기 잠금 대기를 blocking worker로 옮겼다. `cargo check --lib` 통과; dev 재빌드 후 실제 분석 중 조작 체감 확인은 남아 있다. 분석 모델·캐시 형식은 이 후속 수정 대상에 포함하지 않았다.

2026-09-09 동기화 문제 화면 후속: 진입 시 사용하는 클라우드 설정 조회와 설정/토큰 저장·삭제를 blocking worker로 옮겨 DB/자격 증명 대기가 GTK 메인 스레드를 막지 않게 했다. 실제 dev 로그에서 기존 8건이 revision 미지원 서버로 재시도 후 모두 실패하는 것을 확인했다. 구 서버 응답은 개별 자산 영구 실패 대신 현재 작업을 pending으로 되돌리고 복제를 paused로 전환하며 서버 업데이트 안내를 남긴다. 격리 8자산 테스트에서 4개 이하 prepare 후 중단·8개 pending·0개 failed를 확인했고 backfill 회귀 21개 통과, dev 재빌드/실행 완료. 서버 app.py 배포 후보 SHA-256 `d2740f972917306710e2c5c99412fc1c750d5f04234567e027b8167829eaaf08`; 기존 서버 검증 132개와 cursor 추가 1개 통과 결과를 재사용한다. 이 시점의 SSH 확인은 Tailscale 인증 대기였으며, 이후 인증·승인·배포 결과는 아래 운영 기록을 따른다.

2026-09-09 승인된 운영 반영 완료: Tailscale 인증 후 운영 `app.py`가 작업 기준 HEAD와 같은 SHA-256 `005b1156230d114ae1dc401c9d17ff1b5d2490f18deecf284f78065ed4e89715`임을 확인했다. `/home/linuxuser/lakomics-api/backups/review-revision-20260909/`에 코드 및 SQLite online backup(12,763,136 bytes, quick_check ok)을 만들었다. 검증된 후보를 원자 교체하고 `lakomics-api.service` 재시작 후 active/NRestarts=0, 배포 SHA 일치, revision 컬럼, DB quick_check, health 200을 확인했다. 인증된 pending cursor/분류/tree membership GET 200 및 무인증 401도 통과했다. 앱에서 기존 실패 8건 재시도와 동기화 계속을 실행했고 로컬 8건 synced, 서버 8건 committed 및 metadata_revision >= 1을 교차 검증했다. 잔여 pending 5건은 휴지통 이미지 4/영상 1로 전송 제외 상태이며 수정하지 않았다. 전체 라이브러리 시딩은 실행하지 않았다. 호환성 중단 뒤 사용할 `동기화 계속` 버튼과 정확한 일시정지 표기도 추가했으며 관련 UI 14 tests/TypeScript 통과, 실제 Linux 설정 화면 진입·버튼 실행 확인. Windows/Android의 나머지 게이트는 유지한다.

운영 반영 순서와 남은 게이트:

1. 서버 DB 백업 후 revision/CAS·pending cursor·tree membership API를 먼저 배포하고 격리 canary를 확인한다. 그 후 새 앱/Android를 반영한다. 구 서버는 revision을 반환하지 않으므로 새 앱은 명시적인 서버 업데이트 오류로 중단한다.
2. revision이 생긴 자산에 대한 구버전 클라이언트 commit은 409로 거절한다. 앱 롤백 시에도 서버 CAS guard는 유지해야 하며, 이를 제거하는 서버 롤백은 오래된 쓰기 보호를 잃는다. 최초 구현 검증 시점에는 운영 반영 전이었으며, 위 후속 기록에서 승인된 배포·백업·기존 실패 8건 재시도를 완료했다.
3. Windows/Linux Tauri의 실제 입력·디코딩·검토/등록과 Windows FFmpeg, Android 기기 권한 및 H2 성능 측정 후 해당 항목을 DONE으로 전환한다. 현재 코드/단위/브라우저 결과를 이 네이티브 게이트의 대체 증거로 사용하지 않는다.

## 기준과 완료 규칙

- 입력은 사용자가 전달한 정확성/코드 품질 리뷰(Q1–Q8, R1)와 성능/UX 리뷰(U1–U8, H1–H2)이다. 두 리뷰 모두 `0c61206218afaf9fe7775b241d49f98d7ae4e729` 기준의 정적 검토이며 실행 재현이나 새 성능 측정은 없다.
- 현재 계획 작성 HEAD는 `c3afe65ad54d680f6493714431744a1e8d332a0d`이며 이후 커밋 차이는 문서다. 기존 미커밋 CHAR-UI-002~006 기록을 보존한다. 각 배치 시작 시 실제 HEAD/작업 파일과 관련 코드를 다시 확인한다.
- Q3/U1은 동일 원인으로 통합한다. 총 결함 지적 15개, Android 권한 미확정 위험 1개, 성능 측정 가설 2개를 추적한다. 기존 캐릭터 UX 요청은 CHAR-UI-002~006의 요구사항을 참조하여 중복 관리하지 않는다.
- 각 결함은 먼저 최소 재현으로 성립 조건을 확인한다. 반례가 확인되면 근거를 기록해 수정 대상에서 제외한다. 해당 실패를 잡는 회귀 검증, 최소 수정, 영향받는 계약 검증 순서로 진행한다.
- 새 테스트는 아래의 현실적인 실패 시나리오를 기존 테스트 파일/fixture에 추가하는 범위로 제한한다. 광범위한 테스트·빌드를 모든 배치에 반복하지 않는다.
- 소스 수정 완료, 정적/단위 검증, 브라우저 검증, Windows/Linux/Android 네이티브 검증 및 운영 반영을 따로 보고한다. 필요한 네이티브 증거가 없으면 `VERIFY`로 남긴다.
- 운영 라이브러리 복구·자료 수정·재업로드, 배포·기기 설치 및 Git 쓰기는 별도 명시적 승인 범위다. 완료된 full backfill이나 카탈로그 DB 교체를 검증 수단으로 실행하지 않는다.

## 배치와 기본 실행 순서

기본 순서는 **A → B → C → D → E → F → G → H → I**다. 이는 이번 수정 작업의 순서이며 다른 제품 기능의 완료 상태를 변경하지 않는다. 각 배치는 아래 게이트를 충족한 후 완료 처리한다.

### A — 중단된 복원에서 DB와 아트워크 보존 (Q1)

- 소유 경로: `library/backup.rs`, `library/mod.rs`, `library/db.rs`, `library/work_artwork.rs`.
- 첫 rename 전 durable 복원 의도를 남기고, 라이브러리 시작 시 DB 생성·migration·파일 정리보다 먼저 복구 상태를 판별한다. 완전한 DB를 결정할 수 없으면 복구 오류로 중단하며 원본·임시 DB·아트워크를 보존한다.
- 복원 직전/첫 rename 뒤/교체 뒤/정리 전 강제 종료를 각각 다룬다. Windows/Linux의 파일 교체와 SQLite WAL/SHM 수명까지 포함한다.
- 게이트: 합성 라이브러리의 자식 프로세스를 지정 지점에서 종료 후 일반 `Library::open()`으로 재개한다. 빈 DB가 조용히 생성되지 않고, 메타데이터와 WorkArtwork 바이트가 보존되며 정상 복원·재시도도 통과해야 한다.

### B — 미디어 실행 상한과 자산 탐색 맥락 보존 (Q3/U1, U2)

- 소유 경로: `media_protocol.rs`, `AssetBrowser.tsx` 및 관련 테스트.
- 로컬 미디어 permit을 응답 처리 완료까지 보유하고 remote 예외를 유지한다. 목록 갱신에서는 첫 페이지 포함 여부와 선택/뷰어 자산의 유효성을 분리하며 현재 탐색 범위를 보존한다.
- 게이트 1: 제어 가능한 미디어 작업 12개에서 처리 구간 동시 실행이 최대 6개이며 오류·조기 반환 후에도 슬롯이 반환된다.
- 게이트 2: 자산 250개 이상에서 뒤쪽 자산을 선택·열고 수집/백그라운드 갱신을 발생시켜 선택·뷰어·기준 자산을 보존한다. 실제 삭제·필터 이탈은 정상 반영하고 무제한 전체 목록 재조회로 해결하지 않는다.
- 두 수정은 독립적으로 검증한다. 시각 확인은 브라우저로, 실제 디코딩·입력 응답은 Windows/Linux 네이티브로 구분한다.

### C — 캐릭터 근거·연속 검토·잠금 경계 정리 (Q7, U3, CHAR-UI-006)

- 소유 경로: `library/characters.rs`, `library/character_scan.rs`, `commands/characters.rs`, 자산 조회 명령, 캐릭터 UI/API.
- 자동 확정 전 accepted 결과뿐 아니라 unmatched/경쟁 결과의 전체 recognition context를 검증한다. 경쟁 캐릭터의 추가 레퍼런스가 바뀐 오래된 결과는 자동 확정이나 시리즈 이동에 사용할 수 없다.
- 수동 검토는 분석 당시의 유효한 근거 snapshot으로 이어갈 수 있게 하고, 승인으로 추가된 레퍼런스는 다음 분석에 반영하는 방향으로 설계한다. 근거 삭제·변조·명시적 기준 교체·승인 취소 등 실질적 무효화는 계속 차단한다. 수동 검토와 자동 확정의 유효성 정책을 명시해 검사를 일괄 완화하지 않는다.
- 먼저 느린 파일 읽기를 제어하는 fixture와 잠금 보유/대기 시간으로 차단 경로를 확인한다. 공용 DB 잠금을 기다리는 조회는 메인 스레드를 막지 않게 하고, 판단 적용의 잠금 범위를 줄인다. 잠금 밖 해싱을 도입할 경우 커밋 시 자료 revision과 파일 identity를 다시 확인하여 검사 후 변경 경쟁을 막는다.
- 게이트: A 추천/B 불일치 이후 B 레퍼런스 추가 시 옛 자동 배치가 무효이며 폴더도 이동하지 않는다. 신선한 서로 다른 인물 영역의 다중 캐릭터 확정은 유지한다. 연속 승인·거절과 실제 기준 변경 안내가 구분되고, 느린 검증 중 조회/입력 대기가 네이티브 이벤트 처리를 막지 않아야 한다.

### D — 캐릭터 화면과 기존 폴더 연결 (CHAR-UI-002~005)

- **역사적 설계 기록:** 당시에는 `SeriesBrowser`, `CharacterLab`, 공통 toolbar/panel/gallery 재사용을 전제로 했다. `CharacterLab` 정상 진입점은 2026-09-12 quiet workflow에서 제거되어 이 전제는 superseded다.
- D1: CHAR-UI-002 상단 고정 제외·일괄 제외, CHAR-UI-003 완료 안내 자동 숨김, CHAR-UI-005 상세 패널로 인한 그리드 밀림 및 다중 승인·거절을 처리한다.
- D2: CHAR-UI-004 기존 분류 폴더를 캐릭터로 등록한다. 시리즈·이름·대상 범위·개수를 확인하고 대표/기준 이미지를 기존 갤러리에서 선택한다. 파일·분류·다른 캐릭터 관계를 보존하며 반복 실행 시 중복 관계를 만들지 않는다.
- 게이트: 넓고 좁은 창에서 선택/스크롤을 유지한 패널 전환, 다중 판단 후 목록 갱신, 처리 불가 항목 안내, 안내 타이머 교체/해제를 확인한다. 기존 폴더 등록은 합성 자료로 직접/하위 범위와 기존 캐릭터 연결 충돌을 검증한다. 실제 사용자 폴더에 일괄 적용하는 것은 별도 작업이다.

### E — 수집 상태·유사 이미지 전환·수신 진행 보장 (Q2, Q4, Q5, Q8, U5)

- 소유 경로: `library/ingestion.rs`, `library/similarity.rs`, `cloud/captures.rs`, 필요한 capture client/server 계약 및 해당 테스트.
- E1: 해시 일치의 normal/review/trash/원본 누락 상태를 구분한다. 열린 review에는 review 결과와 관계를 유지하고, trash는 명시적 복원 경로를 제공한다. 정상 원본 확인 또는 안전한 복구 없이 완료/ACK하지 않는다.
- E2: 유사 이미지 교체의 단일 직접 분류 규칙을 적용하고, Keep both/Replace의 normal 승격·검토 완료·replication outbox 삽입을 같은 트랜잭션으로 처리한다. 결정 재실행의 멱등성을 보존한다.
- E3: 이미 수집한 항목의 ACK 재시도도 항목별 실패 경계 안으로 넣는다. 반복 실패 항목에는 재시도 유예와 공정한 순회를 제공하고, 정상 후속 항목을 처리할 수 있도록 서버 목록 제한/커서까지 확인한다.
- 게이트: 동일 유사 capture를 두 번 폴링해도 미해결 상태에서는 ACK하지 않는다. Keep existing/Keep both/Replace 및 거절/삭제 후 terminal ACK 정책을 확인한다. trash/원본 누락 재수집을 검사한다. 서로 다른 분류의 교체 후 직접 소속이 최대 하나이고, 승격 시 큐가 존재하며 rollback/재실행이 안전해야 한다. ACK 실패 A 다음 정상 B, 영구 실패 25건 다음 정상 1건도 제한된 폴링 횟수 안에 처리한다.
- 과거 다중 분류/누락 outbox는 별도 읽기 전용 진단 대상으로 둔다. 발견 즉시 unique 제약이나 전체 재업로드를 적용하지 않는다.

### F — 클라우드 자산 revision 순서 보장 (Q6)

- 소유 경로: 로컬 mutation/outbox, `cloud/backfill.rs`, replication client DTO 및 `server/lakomics-api` 자산 commit 계약.
- E의 상태 전환 계약 위에서 자산별 작업 직렬화/병합과 서버의 오래된 generation/revision 거절을 함께 설계한다. timeout 뒤 늦게 도착하는 요청, 재시작, DB 복원, 구버전 클라이언트 호환을 포함한다.
- 게이트: R1 전송을 지연하고 R2를 먼저 반영한 뒤 R1을 해제해도 서버는 R2를 유지한다. timeout·재시작·복원 이후에도 같은 보장이 성립하고 로컬 synced 상태가 서버 결과와 일치한다.
- 먼저 격리 서버/임시 DB로 검증한다. 실제 배포는 호환성·백업·되돌리기 계획이 준비된 후 별도 승인으로 진행한다. 앱 코드 수정만으로 운영 문제가 해소되었다고 보고하지 않는다.

### G — 카탈로그 요청 소유권과 페이지 재시도 (U4, U6, U7)

- 소유 경로: `app/mobile-client/Catalog.tsx`, `CatalogReader.tsx`, PC `OnlineCatalogBrowser.tsx`, `PageViewer.tsx`, 카탈로그 명령/query 경계.
- G1: 작품·검색·화면 활성 상태 변경 시 Reader 요청 취소 및 generation 무효화; 응답의 작품/provider/publication identity와 제목을 함께 관리한다.
- G2: 이전 네이티브 검색/COUNT를 취소할 수 있게 하고 최신 대기 요청이 결국 처리되도록 한다. 기존 작업 상한은 유지하며 슬롯 부족을 데이터 오류와 구분한다.
- G3: 실패한 만화 페이지만 재시도하고 위치·포커스를 유지한다. 만료 URL은 필요한 경우 기존 해석 경로로 갱신한다.
- 게이트: 지연된 A 읽기 응답이 B 상세/다른 탭에서 뷰어를 열지 않는다. COUNT 네 개가 막힌 상태의 다섯 번째 최신 검색이 수동 재입력 없이 처리되고 표시 조건과 결과가 일치한다. 첫 페이지 요청 실패 후 뷰어를 닫지 않고 복구된다. PC/Android 각각 해당 런타임 증거를 확보한다.

### H — Windows 영상 준비의 timeout/취소 (U8)

- 소유 경로: `library/video_media.rs`, 프로세스 실행 경계와 영상 준비 테스트.
- 기존 제한 실행 방식을 활용해 일반 영상 작업에도 종료 기한·취소·자식 프로세스 종료 및 회수를 적용한다. 기한 값은 작업 특성과 기존 Linux 정책을 확인해 소유 모듈에서 정한다.
- 게이트: 종료하지 않는 합성 프로세스가 기한 뒤 회수되고 해당 영상은 실패로 전환되며 다음 영상이 처리된다. 정상 긴 영상과 취소도 확인한다. Windows 네이티브 실행 증거가 없으면 완료 대신 `VERIFY`로 남긴다.

### I — Android 권한 재현 및 성능 측정 (R1, H1, H2)

- I1: 격리된 수신 앱에서 폴더 A의 영속 tree grant를 얻고 자산을 B로 이동한 후 옛 URI 접근을 시험한다. 별도 document grant를 구분한다. 재현되면 현재 membership/revision을 검증하는 권한 판단으로 수정한다. 보안 문제로 확인되면 남은 편의 기능보다 우선 처리한다.
- I2: 준비된 썸네일과 동일 화면에서 masonry 누적 1천/1만/5만 항목의 스크롤·React commit·메모리를 측정한다. Android는 캐시 1천/1만 파일에서 네트워크 변수를 통제해 miss 처리와 잠금 보유 시간을 비교한다.
- 게이트: 장치·빌드·자료 규모·cold/warm 조건과 측정 방법을 기록한다. 비용이 확인된 경우에만 범위 검색 인덱스나 캐시 정리 방식 개선을 선택한다. 미측정 가설을 확정 병목으로 승격하지 않는다.
- 리뷰의 선택적 UX 제안인 뷰어의 전체 결과 연속 탐색은 이번 결함 수정에서 보류한다. 현재 로드 범위 계약을 바꾸는 별도 제품 결정이다.

## 채택한 정책

- **유사 이미지 교체 위치:** 기존 이미지의 직접 분류를 유지하고, 기존 이미지가 미분류이면 후보의 요청 분류를 유지한다. 직접 분류가 이미 여러 개이면 조용히 하나를 선택하지 않고 거절한다. 기존 여러 소속 자료의 정리 규칙은 별도로 정한다.
- **완료 안내:** 5초 후 자동 숨김을 적용한다. 새 안내가 오면 타이머를 교체하고 진행 중 상태·조치가 필요한 오류에는 같은 자동 숨김을 적용하지 않는다.
- **기존 캐릭터 폴더 등록:** 직접 소속을 기본으로 하고 하위폴더 포함은 대상 수와 함께 명시적으로 선택한다. 기존 캐릭터가 있으면 새 중복 생성 대신 연결 대상을 선택한다.
- **DB 복원 후 replication revision:** 단순 증가 정수만으로 복원/구버전 요청을 처리하지 않는다. 서버 revision CAS와 자산별 로컬 직렬화를 사용하며 호환 전환은 위 F 실행 기록을 따른다.

## 리뷰 항목 대응표

| 원본 리뷰 | 작업 |
| --- | --- |
| Q1 | A |
| Q2, Q4, Q5, Q8 | E |
| Q3 / U1 (중복) | B |
| Q6 | F |
| Q7 / U3 | C |
| U2 | B |
| U4, U6, U7 | G |
| U5 | E |
| U8 | H |
| R1, H1, H2 | I |
| CHAR-UI-002~005 / CHAR-UI-006 | D / C |

---

# Historical audit / roadmap record

# Reconciled legacy status index — audit baseline

The 2026-09-05 repository audit classified the original 55 backlog items as **38 DONE, 8 PARTIAL, 4 TODO, 3 MERGE CANDIDATE, 2 OBSOLETE**. The active items above replace stale verbose wording; this index preserves the audit result.

## DONE

2026-09-06 follow-up (outside the original 55-item audit counts): catalog bookmark
entry now starts in Latest instead of retaining a restrictive day ranking. The
reported disappearance was filter visibility, not deleted bookmarks; the recorded
read-only inspection found 253 bookmarks intact. Focused catalog tests passed.

- CLOUD-001 — Cloud Capture batch drain
- CLOUD-004 — X media Cloud/VPS routing failure fallback corrected
- CLOUD-002 — Cloud inbound app integration
- CLOUD-005 — PC-independent saved-X-media snapshot
- BUG-001 — Collection entry error toast
- BUG-002 — Manga list scan failure from unsupported thumbnail
- BUG-004 — Video preview preparation reliability
- BUG-005 — Historical manga Collection entry error no longer reproducible
- VERIFY-001 — X -> VPS -> PC E2E verification
- UI-004 — Transition/preview flashing
- UI-007 — Video viewer controls
- BUG-003 — X drag-save native selection highlight
- BUG-006 — Sidebar counts after drag/drop move
- BUG-007 — Same-scope mutation scroll preservation
- NAV-001 — Shared back navigation
- UX-009 — Loading/error/retry/tooltip consistency
- UI-006 — Easier asset selection clearing
- UI-005 — Collection cover aspect/crop handling
- UI-001 — Similarity Review placement
- BUG-008 — Catalog viewer page-edge focus highlight
- BUG-009 — Video preview/selection conflict
- BUG-010 — Impossible future catalog dates
- BUG-011 — Drag-out re-entry import overlay
- UI-010 — Richer video previews
- BUG-012 — Stable custom overlay gallery scrollbar
- CATALOG-001 — Fragile catalog transport moved behind Japanese VPS
- MANGA-001 — Orphaned local manga recovery foundation and targeted cleanup
- UI-009 — VCK-inspired manga reader parity
- CLOUD-007 — Replica work recovery after video poster preparation
- EXT-001 — Extension settings reorganization
- EXT-002 — **Cloud-first** extension save policy (`Cloud -> PC -> browser download` where supported)
- EXT-003 — Same-X-post media grouping
- EXT-004 — Adaptive/hidden secondary donut tags
- PERF-001 — Current cache/media optimization policy
- PERF-003 — Collection artwork fast path
- PERF-002 — Intended per-scope view-state preservation
- OPS-001 — Backup/migration/settings portability
- UI-008 — Top-bar rework

## PARTIAL / TODO / MERGE CANDIDATE

These are detailed in active sections above:

- CATALOG-002 — provider-key foundation DONE; optional Heliotrope remains `TODO`
- CLOUD-UI-001 — `VERIFY`
- NOTE-001 — NOTE-001A server `DONE`; NOTE-001B desktop `PARTIAL`
- STATS-001 — `PARTIAL` split inventory/activity
- LONG-001 — `PARTIAL` implementation complete; provider/native/product acceptance remains
- LONG-002 — LONG-002A `DONE`; LONG-002B `PARTIAL` only for native visual acceptance
- LONG-003 — `TODO` in audit, intentionally `HOLD` here until security gate is approved
- LONG-004 — `MERGE CANDIDATE` consuming LONG-002 renderer

Later completions superseding the audit: CLOUD-006, BUG-013, CATALOG-003/004/005/006,
CATALOG-007A/B, IDEA-001/001A/001B, LONG-002A, WORKS-002, MOBILE-001/002/004/005/006 and EXT-005/006/007/008/009/010 are DONE.
IDEA-001B was user-accepted on 2026-09-12; its Windows acceptance remains unverified without reopening the completed product scope. New extension follow-ups EXT-011/012 remain VERIFY.
MOBILE-007/008 are the next catalog implementation sequence; MOBILE-003 remains HOLD.

## OBSOLETE / incident-only

### UI-003 — Replace Asset Repository scrollbar with a native/standard scrollbar

Status: `OBSOLETE`

Superseded by the later runtime-verified BUG-012 solution: the accepted implementation is the custom overlay scrollbar with native scroll ownership and stable reserved range. Do not reintroduce the older native-only request.

### CLOUD-003 — Long-video asynchronous Capture handling

Status: `OBSOLETE`

No validated incident currently requires an async redesign. Keep the current bounded synchronous path and ambiguous-timeout confirmation behavior. Reopen only if a reproducible long-video timeout race produces real failures.

---

# Newly promoted scope from the reconciliation

The audit was read-only, so it recorded several candidates without mutating this backlog. This reconciliation promotes only independent, evidence-backed scope:

- BUG-013 — real Asset viewer open recording;
- MOBILE-001 — native authenticated Android shell;
- MOBILE-002 — read-only DocumentsProvider;
- MOBILE-003 — global deletion/tombstone protocol, held until safe;
- MOBILE-004 — approved Mobile consumption UX;
- WORKS-001 — Video Works Film/Series + TV animation expansion.

2026-09-07 user-promoted similarity follow-up:

- SIMILARITY-002A — EXIF orientation normalization before PDQ;
- SIMILARITY-002B — mirror/flip/rotation-aware PDQ candidate search;
- SIMILARITY-003 — similar-video fingerprinting on the existing FFmpeg foundation;
- PERF-SIMILARITY — BK-tree/metric-index optimization held behind measured scale/latency gates.

Candidates intentionally absorbed rather than added as standalone backlog:

- `CLOUD-008` -> CLOUD-006 pause closure;
- `PERF-004` -> CATALOG-004 query/hydration batch;
- `DOC-001` -> completed by this 2026-09-05 truth-alignment rewrite.

---

# Dependency-safe master execution roadmap

2026-09-09: REVIEW-20260909 records implemented remediation and its remaining acceptance gates. The current-work summary at the top includes the subsequent character requests. The product dependency map below remains applicable to its existing feature lanes and must not reschedule completed prerequisites.

This is a dependency map, not a list of unfinished tasks: consult each active item status above and skip completed work. Historical audit-index statuses do not supersede later completion evidence.

This is the authoritative dependency order, not a prohibition on parallel work in independent subsystems. In particular, Collection presentation and pure Mobile layout/state work may proceed in parallel once worktree ownership is clear.

Completed prerequisites: CLOUD-006, BUG-013, CATALOG-002A/003/004/005/006/007A/007B,
IDEA-001/001B, LONG-002A and WORKS-002. Do not schedule them again.

2026-09-13 character/extension follow-ups: CHAR-UI-009/011/012 and EXT-011/012 retain their native acceptance gates. CHAR-AUTO-005 full historical unclassified discovery and CHAR-AUTO-002 work-center progress are implemented with native acceptance pending. These items have no prerequisite on the independent lanes below.

Remaining work, grouped by dependency rather than one mandatory serial queue:

1. **CLOUD-UI-001 and STATS-001A/B — native acceptance** of already implemented UI.
2. **NOTE-001B — finish desktop Notes acceptance and documented remaining work.** NOTE-001A revision-safe server is DONE; do not reimplement it.
3. **CATALOG-002B — optional Heliotrope coexistence.** Not a prerequisite for the
   existing-provider Mobile catalog lane.
4. **WORKS-001 — remaining related-work/richer Film presentation.** TV/season/episode
   structure already exists; do not restart that foundation.
5. **LONG-001 / LONG-002B acceptance → LONG-004 — AV relations/cover roles and focused
   full-cover interaction are implemented; finish real-media/native acceptance before optional
   Display mode using the same renderer.**
6. **LONG-003 — HOLD:** threat model/format/recovery approval before encrypted
   metadata/images, recovery/key rotation and later video chunks.

## Separately promoted Similarity order

S1. **SIMILARITY-002A EXIF orientation normalization — DONE**
- schema 47 safely reindexes orientation-capable stored hashes; current PDQ and review thresholds are preserved.

S2. **SIMILARITY-002B geometric-invariance candidates**
- after S1; validate false positives on real artwork before enabling broadly.

S3. **SIMILARITY-003 similar-video fingerprinting — implementation complete / accuracy gate open**
- bounded analysis and Similarity Review integration are implemented; next work is representative
  real-video calibration/holdout validation rather than another architecture prototype.

S4. **PERF-SIMILARITY BK-tree / metric index**
- HOLD until measured 100k+ / 250k+ scale or ingestion latency justifies it.

## Separately promoted Mobile production order

M1. **MOBILE-002 — DONE.** Recipient/Picker scope is closed by the 2026-09-10 user completion confirmation; earlier compatibility observations remain diagnostic history only.

M2. **MOBILE-001/004 — DONE.** The native shell and consumption UX are closed by the 2026-09-10 user completion confirmation; earlier measurement/share/update ideas do not keep these items open.

M3. **MOBILE-005 Collections — DONE.** Keep the deployed cover/volume implementation.

M4. **MOBILE-006 shared Manga Catalog reads — DONE.** Versioned replica, PC-style search/list/detail/bookmark filter, Reader endpoint, native cover/page cache and v2 latency projection are deployed. The 2026-09-10 user completion confirmation closes the prior Galaxy Tab/device acceptance gate.

M5. **MOBILE-007 bookmark changes:** after CLOUD-AUTH-001 authority and read identity/revision contract, with
idempotent retries, server acceptance, PC change reception and conflict semantics.

M6. **MOBILE-008 DB refresh requests:** additive server worker and request/status UI
deployed with APK 0.5.0 built; installation, live ingestion/native acceptance and full grouping/reconciliation remain.

M7. **MOBILE-003 global deletion — HOLD** until explicitly approved safe protocol.

## Parallelism note for the Collection lane

Remaining Works/Collection expansion has no blanket catalog/Notes dependency.
Use each item's actual prerequisites and preserve ownership of shared files.

The Manga Shelf Grid and Game/Film normal presentation baseline are implemented.
LONG-002A and WORKS-002 are user-accepted; do not restart the shelf reskin.
CLOUD-UI-001 and STATS-001A/B await native acceptance. WORKS-001 has the TV/season/episode
structure implemented, with related-work/richer Film surfaces still partial.


### Classification Authority Android write — single-Asset assignment (2026-09-18)

Android gains its first Classification *write*: from the mobile Viewer the user can assign one
Asset to a Classification or leave it unassigned. Structural Classification commands remain
unreachable from Android, and multi-Asset/batch assignment is deliberately not part of this batch.

**Replica schema v5.** `library-replica.sqlite` moves 4 → 5 and adds
`classification_assignment_outbox` (`seq` FIFO primary key, `operation_id` UNIQUE, command type,
asset id, nullable desired Classification id, library id, epoch, contract version, expected
assignment revision, the frozen payload, `pending`/`blocked` state, conflict code/detail, created
at). It is a second outbox rather than columns on the Album one because the two domains have
different command shapes, revision lineages and conflict rules. The upgrade is additive DDL, so it
needs no `ALTER`: a real v4 database filled with identity, cursor, live and tombstoned nodes,
assigned and authoritative-unassigned lineage, the immutable role, Album state and a pending Album
outbox row upgrades in place with every row intact, and the new table starts empty. The upgrade
*sequence* now has one definition (`ReplicaSchema.migrate`), which both the Android adapter and the
JVM harness drive, so the shipped sequence is what the check observes.

**Optimistic state is derived, not materialized.** `classification_assignment_state` remains only
the last server-confirmed lineage. That is load-bearing: a delete's assignment transition verifies
its affected count against those rows, so writing an optimistic value into them would make this
replica's lineage disagree with the authority's and refuse its next legitimate transition. The
visible value is composed on read by replaying one Asset's queued intents over its confirmed row,
so it is immediate, survives process death (the queue is durable), and cannot survive as a phantom
once the queue empties. Enqueueing never advances the confirmed revision; the successor expectation
is confirmed revision + that Asset's preceding pending state changes, and only that Asset's —
independent Assets keep independent lineages. A desired state equal to the current *visible* state
appends nothing. `null` is a real desired value, not the absence of one, so it is a nullable column
separate from the payload.

**Delivery.** `ClassificationAssignmentOutbox` sends only
`PUT /v1/classifications/authority/commands` and only the `setAssetClassification` payload frozen
at enqueue time; the native layer constructs the operation id, library, epoch, contract, command
name and expected revision, so the WebView can supply only an Asset id and a desired Classification
id. It re-proves the stored payload agrees with the row's own columns before sending, and validates
every accepted identity, the cursor/sequence semantics, and the returned assignment identity,
revision and desired value — a mismatched 200 is a protocol-integrity error that preserves the
intent rather than retiring the wrong row. A lost response or restart retries the byte-identical
payload and operation id.

**Revision-conflict rebase** matches the PC's semantics exactly: an *unaccepted* `revisionConflict`
on this desired-state scalar is rebased onto the authority's current assignment revision, preserving
the operation id and every other field and rebuilding the payload from the row's *own* frozen
identity; the pass stops so the retry is the next step, and the user's choice is never blocked. A
conflict body naming another Asset is refused as a protocol failure instead of rewriting a correct
expectation with a foreign revision. Structural/terminal codes (`classificationNotFound`) block
durably with the user's intent visible; identity mismatches block rather than guess a cross-identity
mapping; an unknown or transient code (notably `invalidClassificationAssignment`, a cross-domain
ordering state that resolves itself) stays pending with the identical payload.

**Foreground pass.** A small `ClassificationSyncPass` flushes then receives inside the existing
five-second foreground loop — no second scheduler, no wake lock, no WorkManager. Unlike the Album
pass it does *not* defer its receive while an intent is pending: Classification assignment is not
materialized, so a received page cannot hide a pending choice, and deferring would stall exactly the
identity-recovery case the reader exists to resolve. `NetworkPolicy` gains only
`PUT /v1/classifications/authority/commands`; `activate`, structural surfaces, malformed variants
and traversal/re-encoding forms stay denied.

**Editor.** `ClassificationAssignmentEditor` renders the native replica through the mobile Library's
existing Classification tree idiom — the same `.classification-index` container (which is also what
selects the existing portrait left-side full-height drawer treatment), `.tree-row`/`.tree-expander`/
`.tree-leaf`/`.tree-select` rows and `.classification-search` field — opened by one new icon action
in the Viewer toolbar. It offers exactly one Classification or an explicit `미분류`, seeds expansion
to the current Classification's ancestor path (kept local so Library navigation state is untouched),
and searches the local tree client-side with each result carrying its ancestry. A tap is the whole
operation: the picker closes once the native layer has durably recorded the intent, and a failed
enqueue keeps it open with the previous selection intact. Pending is quiet (`저장 대기`); a blocked
conflict is stronger. Character series/groups/characters and synthetic `character-group:*` navigation
ids are structurally impossible to assign because the picker projects only real Classification nodes.

**Verification.** `ClassificationAssignmentTest` 217 checks (v4→v5 upgrade on a real SQLite engine,
optimistic assignment, no-op and expected-revision composition, restart durability, scope isolation,
durable FIFO delivery, lost-response identity, the rebase and its refusal case, blocked/transient
rejections, malformed acceptances, no-op acceptance, identity-mismatch blocking, receive-cannot-hide
a pending choice, cursor advancement, restart between enqueue and flush, and other-device conflict
convergence), `AlbumReplicaTest` 303, `AlbumReplicaScheduleTest` 39, `ClassificationReplicaTest` 151
(the 2C "no write exists" invariant is replaced by "the assignment outbox is the only write surface",
asserted structurally), `NetworkPolicy` 340 and the other native checks unchanged; 181 mobile
frontend checks including 25 new editor/Viewer ones; `mobile:build` clean. Ten load-bearing
behaviours were mutation-tested and every mutation was killed. Browser preview verified the drawer,
search with breadcrumb, tap-to-assign-and-close and the pending→confirmed transition at portrait
tablet and phone widths. Windows build-script parity is by inspection; APK/device acceptance is
recorded separately.

### Classification Authority 2E — legacy dirty-mechanism retirement (2026-09-17)

Two separable commits: the Android release-build verification repair, then the 2E retirement.

**Android release-build repair (commit `4760908`).** `android/build.py` and `build.ps1` listed the
sources they compiled for the plain JVM by hand. Classification 2C made `LibraryReplicaStore` and
`ReplicaDb` reference `ClassificationReplica`, so the stale list stopped compiling and the documented
release build failed before packaging even though the shipped source was correct. Both scripts now
derive the set from the tree — replica sources importing neither the Android runtime nor `org.json` —
and compile and run `ClassificationReplicaTest` alongside the Album replica checks. The derived rule
is recorded in `android/README.md`.

- [x] Normal Android release build succeeds from a clean tree (no isolated-copy workaround).
- [x] APK contains `ClassificationReplica`/`ClassificationAuthoritySync`; no Classification write/outbox and no `authority/commands` string.
- [x] Album 302, schedule 39, Classification 151 replica checks run inside the build.

**2E retirement (commit `b9b9ac6`).**

- [x] Eliminated the write amplification: `project_assignment_impl` skips the write when the local relation already holds the authoritative value, and migration `0085` guards the Classification triggers from 0076 on the absence of the adoption row. Pre-adoption behaviour is byte-identical, and 0076 is untouched so old databases still upgrade.
- [x] Production measurement: the legacy Classification generation had been climbing ~357/minute; after 2E it was frozen for 60 s across repeated five-second sync passes, with `albums` (110) and `saved_x` (252) unchanged.
- [x] Retained the shared publication table and the `saved_x`/`albums` lanes, the fenced `PUT /v1/classifications` and its staging row, all compatibility reads with their Android/DocumentsProvider/Picker/extension consumers, and every historical migration.

Migration `0085` applied to the live PC library through the normal startup path, which took its own
`pre-migration-20260917-132918-v84-711bf03b-…` backup (`quick_check=ok`, authority epoch 1 / cursor 2
intact) as the rollback boundary. No server deployment was needed: 2E changes no server file.
Authority stayed epoch 1 / cursor 2 with outbox 0, the canary asset remained at its restored revision
3, and the fenced legacy writer re-returned `409 legacyWriterFenced` with staging unchanged at
revision 464.

### Classification Authority 2D — production activation and canary (2026-09-17)

User explicitly authorized production activation plus the reversible assignment canary. Production
Classification authority is now **active**: epoch 1 / contract 1 / starting cursor 0, under the same
canonical `libraryId` as the active `albums` (cursor 11) and `catalog-bookmarks` (cursor 12) domains.

- [x] Pre-activation online backup: `backups/classification-2d-20260917T114545Z/lakomics.sqlite3`, `24,825,856` bytes, SHA-256 `91df1c3b747a5d43c9af8051e6d499d42fe3a26c0c29393b1430288262d2e29b`, `quick_check=ok`, zero-violation `foreign_key_check`; deployed server sources and the systemd unit preserved alongside it.
- [x] Freshly staged v2 snapshot (not a reused digest): revision `464`, digest `83ad4705438467e28b9f460af11a7ddfb344c626b1339e0d01184ee3a9181b21`, 58 classifications / 8,936 assignments / 1 `originals` role; digest independently reproduced from PC canonical state and accepted by the server's own staging and activation validators.
- [x] No deployment required: deployed server sources were already byte-identical to the activation source and the deployed route/method set matched `main` exactly.
- [x] Activation accepted via the digest-bound publisher-authenticated route: epoch 1, contract 1, cursor 0, counts 58 / 8,936 / 1, `activatedAt 2026-09-17T12:19:50Z`.
- [x] Legacy writer fence confirmed in production: `PUT /v1/classifications` returns `409 legacyWriterFenced` and staging stayed at revision 464; no successful legacy publication after activation.
- [x] PC 2B.1 adoption: epoch 1 / contract 1 / cursor 0, 58 classification revisions and 8,936 assignment revisions confirmed, outbox zero throughout.
- [x] Android 2C adoption: APK 0.6.2 built from the activation source, installed in place on the Galaxy Tab; complete baseline fetched `2026-09-17T12:33:33Z`, then ordered-change polling to the same identity.
- [x] Reversible canary through the normal PC product drag path: asset `15e472db-…` moved `나히아 → 백합` (sequence 1, revision 2) and back to `나히아` (sequence 2, revision 3); one command, one cursor increment and one revision increment per step, outbox returned to zero each time, Android advanced `0 → 2`.
- [x] Final state: canary asset back at its original `ce594b93-…` classification, no multi-valued assignment, Album and bookmark cursors unchanged, server `quick_check=ok`, service active with `NRestarts=0`, health 200 on raw and Tailscale HTTPS paths.

No rollback was required. There is still no supported deactivation path, so the standing
post-activation rollback remains a full restore of the backup above after stopping
Classification-capable clients. Two follow-ups are recorded in ADR-0037: the PC receive loop
rewrites confirmed assignments each pass (legacy dirty-counter write amplification only), and the
`android/build.py`/`build.ps1` JVM check lists still omit the two new 2C classes.

### MOBILE-009 — Portrait UX, automatic publications and encrypted Notes (2026-09-13)

User approved implementation of the discussed scope. Execution order:
- [x] Durable PC Collection/character publication after 30s quiet, at most 5m while changing; retry after restart/offline. Publish PC folder order and preserve the actual character/group hierarchy. Mobile checks on entry/resume and every minute without interrupting readers.
- [x] Logo opens contextual sidebar; remove Home visited folders; compact portrait Collection controls; catalog count/refresh in header with search and compact filters below. Center landscape bottom navigation; connection state in Settings.
- [x] Manga/game imported overview hidden in mobile display; portrait metadata in content and landscape metadata in sidebar. Movie/TV metadata, season posters and paged episodes from the committed PC provider snapshot. Progressive full-resolution hero.
- [x] Asset viewer swipe navigation across images/videos without interfering with zoom or video controls.
- [x] Landscape Japanese spreads: cover alone, 2–3 onward, no gap, retain current page across rotation. Reuse unchanged image cache entries and prioritize visible media.
- [x] Android encrypted Notes with PC-compatible vault/key/envelope, durable local drafts, autosave, bidirectional revision sync and preserved conflicts.
- [x] Focused server/Rust/mobile/Java checks, frontend build and signed APK; browser/device/native evidence recorded separately. No Git mutations or device installation.

Implementation and local verification are complete. Server API modules were deployed with
source backups and authenticated HTTPS checks. APK 0.6.0 uses release DEX and explicitly
disables debugging, retaining the existing installation certificate. Updated desktop native
code must be running for automatic publication. Android device installation, actual
Keystore/SQLite offline-conflict acceptance, Windows native runtime and real-network image
timing remain unverified. See `android/README.md` for the artifact and evidence.


## Dropped 2026-09-24

Removed from the active backlog at the user's request: `AI-JEV-001` (Jev decision-model evaluation) and `DEV-ZED-001` (Zed IDE workflow evaluation). No work was done on either.
