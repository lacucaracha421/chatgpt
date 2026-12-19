# Lakomics completed work

This ledger covers work since 2026-12-01. Keep open requests in the [backlog](lakomics-backlog.md).

<a id="windows-pilot"></a>
## Windows pilot through 2026-12-16

[PC first, then tablet](shared-native-ui.md#windows-pilot-results). Both Windows trials preserved the return position across three passes over 1,008 image pairs. The Rust gallery used less private memory in this trial. The [mixed gallery check](shared-native-ui.md#mixed-gallery-follow-up-on-windows) covers masking, silent playback, Korean composition replay and local title refresh. The user confirmed Korean input on Windows. [Window restore](shared-native-ui.md#windows-restore-and-observation-checks) and the [read-only library check](shared-native-ui.md#read-only-library-trial) passed. The [desktop controls](shared-native-ui.md#desktop-gallery-controls-and-paging) now cover paged search, favorites, date order, resizing, a context menu and a thumbnail strip. The [Graphite Assets workspace](shared-native-ui.md#graphite-assets-workspace) adds folder scope, information, layout, density and viewer controls. [Artist and album indices](shared-native-ui.md#artists-albums-and-unfiled-assets) support search, cover navigation and return. The unfiled gallery is read-only. [Gallery selection and date grouping](shared-native-ui.md#gallery-selection-and-date-grouping) let users browse selected images and fit small groups on a single row. The [information dock and search](shared-native-ui.md#information-dock-and-search) connect post details, artist pages and search across Assets. [Same-post images and automatic tags](shared-native-ui.md#same-post-images-and-automatic-tags) support post navigation, tag search and combined include and exclude filters. The [Home calendar](shared-native-ui.md#home-calendar-and-saved-days) links month and list views to saved-day galleries, search and the viewer. The [release calendar](shared-native-ui.md#home-release-calendar) adds dated local releases, filters, work schedules and search. The [collection grid](shared-native-ui.md#collection-grid-and-work-details) opens local covers, details and related dates. The [Graphite comparison](shared-native-ui.md#graphite-screen-comparison) covers Home, Assets and Collections at two window sizes.

[ADR 0040](../adr/0040-rust-slint-primary-pc.md) records the subsequent PC decision. The [remaining checks](lakomics-backlog.md#native-ui-001) still need evidence on the target build.

<a id="usb-retirement"></a>
## USB Private Vault retirement (2026-12-08)

Commit `62f5b02d` removed the desktop implementation and tablet UI. The outstanding vault audit and encrypted Trash placement question no longer apply. The removal does not establish that the previous checks passed.

<a id="pc-theme"></a>
## Cassettepunk PC rollout through 2026-12-03

The four rounds below describe the Tauri client at that date. Use [Graphite](../agents/graphite-workspace.md) for current screens and [Cassettepunk](../agents/theme-cassettepunk-spec.md) for retained layouts. [Tablet review](lakomics-backlog.md#theme-cassettepunk-001) is deferred.

- **Approved direction (2026-12-02):** **Pure Charcoal (`#161616` / `#1d1d1d` / `#101010`, 0% hue cast)** dark base (superseded the earlier Warm Cast-Iron draft because brown/orange cast in the dark base caused eye strain), **Top Deck** horizontal channel navigation (`01 홈`..`07 전송` + conditional `USB 비밀`, `찾기 Ctrl+Q`, `더보기`), and **Balanced (`균형`)** hardware finish.
- **Completed on PC (2026-12-03):**
  - **Round 1 (`a2e96aa0`):** Core Pure Charcoal tokens & tactile keycap controls (`tokens.css`, `controls.css`, `shared-base.css`, `chrome.css`), reusable primitives (`DatumRibbon`, `SignalDot`, `RecessedBay`, `.ui-reticle`), Top Deck shell, and fit-height Home screen (no outer scroll on desktop, no secondary Home date toolbar, compact right column, quiet `#202020` calendar grid, `TodayPickView`).
  - **Round 2 (`80a88b5c`):** Exact 50% window-center Top Deck channel alignment (`>= 1180px`), plus `#101010` optical media wells and `.ui-reticle` hover/selection brackets across `에셋`, `서고`, and USB `비밀` (Warm Ochre vault accents).
  - **Round 3 (`9fa601ee`):** `컬렉션` (`#101010` well, matte charcoal shelf planks, Warm Ochre NEW/favorite accents) and `망가` (`#101010` cover well, `.ui-reticle` hover brackets, monospace page badges, Warm Ochre bookmarks).
  - **Round 4 (2026-12-03):** `메모` (raised `#1d1d1d` cards, Burnt Orange selection, Warm Ochre pins, Petrol Teal sync indicators, recessed inputs), `전송` (`SignalDot` status, `RecessedBay` teal drop veil, Petrol Teal progress/done marks), `유사 검토` (`#101010` comparison wells, Burnt Orange deciding clue & wipe knob hover, Petrol Teal scan bar), `휴지통` (panel cards, `#101010` thumbnail wells, Burnt Orange selection), and `설정` (`#121212` rail, Inverted Vintage Cream active slab + Burnt Orange notch, recessed token/kbd controls).
