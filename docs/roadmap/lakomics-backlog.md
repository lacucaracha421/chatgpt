# Lakomics Backlog

Use the [tracking guide](../agents/issue-tracker.md) for new requests. See the [completed ledger](lakomics-completed.md) for delivered work. Entries before 2026-12-01 were discarded on 2026-12-20. This list carries no priority order from the earlier queue.

<a id="native-ui-001"></a>
## NATIVE-UI-001 — Shared native UI feasibility (2026-12-15)

`PARTIAL` — The [PC client decision](../adr/0040-rust-slint-primary-pc.md) is settled. See [the dated Windows results](lakomics-completed.md#windows-pilot) and [current gallery guide](../../desktop/README.md). Verify outstanding foreground minimize and restore, Explorer drop, audible playback and visible video frames on the target build. Linux acceptance and any tablet migration require separate evidence and scope.

<a id="game-browse-001"></a>
## GAME-BROWSE-001 — Browse games and characters from the parent gallery

`HOLD` · 2026-12-19 · Idea only. The preferred direction is to show all immediate groups above the asset grid when opening a parent such as Other Games. Keep the sidebar short and let people browse without remembering names. The layout and any visibility thresholds remain open.

- **One favourite character per game.** When nearly every saved image from a game features one character, make that character easy to reach without requiring a separate game folder and a nearly identical character view. Preserve the game association.
- **Minor characters with a known game.** Make it obvious how to assign a character filed under Other to a specific game without creating a dedicated character group. Explore showing the game name alongside its existing Other group and letting people choose the game directly.

<a id="favorite-characters-001"></a>
## FAVORITE-CHARACTERS-001 — Redesign the favorite characters screen in Collections (2026-12-25)

`PARTIAL` — Requested by the user. The old screen had four move arrows under every card, square thumbnails and a second rail, and a card opened the edit form instead of a profile. The user chose layout A of the [mockup](../prototypes/fav-characters-20261225/index.html): a portrait card grid with a profile panel and drag reordering. Leave out anything that tracks birthdays, such as upcoming lists or countdowns. The PC screen was built and passed the generated-data checks on 2026-12-25. Check it with the real list after the next install. The tablet follows.

<a id="theme-cassettepunk-001"></a>
## THEME-CASSETTEPUNK-001 — Pure Charcoal Cassettepunk theme & Top Deck shell (2026-12-02)

Status: `HOLD` — The [PC theme rounds](lakomics-completed.md#pc-theme) concluded on 2026-12-03. Only the deferred tablet review remains. On request, compare corresponding controls and the day sheet with [current Graphite](../agents/graphite-workspace.md), respecting touch sizing and portrait layout. Keep [Cassettepunk](../agents/theme-cassettepunk-spec.md) scoped to retained layouts. Recheck the earlier `designFoundation.test.ts` spacing warning in `collectionWork.css` against the current baseline before treating it as a defect.
