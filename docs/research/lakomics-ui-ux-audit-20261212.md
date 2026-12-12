# Lakomics UI and UX inspection · 2026-12-12

Windows checkout on main at `252750f0` including the uncommitted [experience audit changes](lakomics-experience-audit-20261212.md). Scope covers user tasks on desktop, tablet and Companion, including observable effects of remote work. Overall art direction, palette preferences and branding are excluded. This inspection records the baseline. The [repair pass](#repair-pass) below records the subsequent fixes and verification limits. The [120-check guide](../agents/ui-ux-audit.md) supplies the test actions, source keys and criteria. The [backlog](../roadmap/lakomics-backlog.md) remains the work queue.

## How to read the results

A failure can affect several checks. A check may also expose different failures on different clients. Count unique findings and checks separately. Priorities describe likely consequences. Frequency in normal use is unknown. No real deletion, irreversible assignment, disclosure or production data loss was observed.

**Evidence** — B means rendered Edge preview with synthetic data, J means isolated component or DOM reproduction, T means an existing automated test, S means code inspection only. Earlier evidence is identified as A1–A12 or “earlier” and is scoped to the [previous audit](lakomics-experience-audit-20261212.md). A local failure simulation establishes the UI response to that condition. It cannot establish how often that condition occurs.

**Path key** — PC is [desktop React](../../_tools/app/src/), Tab is [tablet React](../../_tools/app/mobile-client/), Android is the [native client](../../android/src/com/lakomics/mobile/) and Ext is [Companion](../../extension-list/). Locations below refer to the inspected working files. Line numbers can change. The reproduction and acceptance condition are the durable reference.

## Coverage at a glance

The 120 checks produced 31 distinct findings. **22 were reproduced** in a rendered preview or isolated component. **9 are source findings**, including two supported by tests of adjacent behavior. Of the nine P1 findings, seven were reproduced. U05 and U07 require safe confirmation of the complete removal or disconnect sequence. P0 was not established.

| Count | Unit | Interpretation |
| --- | --- | --- |
| 9 / 21 / 1 | Findings | P1 / P2 / P3 |
| 37 / 12 | Checks | Observed issues / source findings |
| 47 | Checks | Verified for the named sample |
| 21 / 3 | Checks | Partial evidence / untested |

The [per-check record](#per-check-record) maps every guide ID to evidence. A single example can uncover a defect without proving that all uses of a feature are affected. There is no overall pass percentage.

## Findings

Start with retaining drafts, preventing wrong assignments and keeping destructive retry explicit. Then address recovery, keyboard access and readability. Each proposed correction includes a condition to retest.

| Ref | Priority | Client | Checks | Evidence | Reproduction and observed consequence | Correction and retest | Location |
| --- | --- | --- | --- | --- | --- | --- | --- |
| U01 | P1 | PC | E04 E10 | J | Edit a work memo and close before the 600 ms timer fires. Reject the last save, then reopen. The callback received the new text once, but only the old text returned with no warning or retry. | Retain the failed draft by work and expose Retry. Reopen after a rejected save and recover the last edit. | `collections/work/WorkRecord.tsx:60–72,104–108`, `work/useWorkRecord.ts:24–35` under `collections` |
| U02 | P1 | PC | K01 S04 S05 W04 | J | From the character assignment search with 카즈사 and 요시미 in one series, Tab twice to 요시미 and press Enter. The callback received 카즈사, the stale highlight. No real assignment was performed. | Let the focused row win, or keep focus in the search field with one announced active option. Tab and Enter must choose 요시미 exactly once. | `characters/CharacterAssignPicker.tsx:138–140,174–206`, `assets/AssetBrowser.tsx:719` |
| U03 | P1 | PC | N02 M05 R07 | J | Open a populated Archive root, enter FolderB and fail its listing. The breadcrumb shows FolderB, but Ctrl+click on the old 0.jpg still selects it. No trash operation was attempted. | Commit location and listing together or freeze the old grid. Leave a persistent error with Retry. A selection must never target the previous folder under the new path. | `archive/ArchiveBrowser.tsx:316–355,507–516,796–822,1109,1311–1313` |
| U04 | P1 | PC | F02 F09 R05 W02 | J | Fail the first similarity read. The screen says there is nothing to review. Separately, accept Keep both and fail the following read. The previous pair becomes actionable again. | Separate failed reads from empty queues. Lock a committed pair and retry only the list read. Retest successful decision plus failed refresh. | `similarity/SimilarityReviewBrowser.tsx:62–87,129–140,184–209` |
| U05 | P1 | PC | E09 | S | Delete an existing ledger entry, recurring payment or plan in its editor. The removal handler applies directly. The note edit undo path does not cover these individual removals. | Provide scoped Undo or a review step showing the amount and item. Retest a removal without touching unrelated rows. | `notes/ledger/LedgerView.tsx:81,222–225,273,277`, `LedgerEditors.tsx:76,105` in the same folder, `notes/NotesView.tsx:293–309` |
| U06 | P1 | Tab | N07 E10 | B + S | Open 먼 바다의 기억 → 메모 쓰기, type draft-test and dispatch the tablet Back event. Reopening returns an empty draft. Separately reject local queue storage on Save. The error 기기에 저장하지 못했습니다 appears, but the editor closes and reopening loses save-test. | Keep a dirty draft or ask before discard. Close after durable local enqueue only. Verify both Back and storage rejection leave recoverable text. | `App.tsx:828`, `Collections.tsx:597,608`, `CollectionPersonal.tsx:156,169–178`, `useCollectionEdits.ts:109–119` |
| U07 | P1 | Tab + Android | E08 R03 | S | While transfers are pending, one tap on 연결 해제 invokes a connection reset that cancels active sends and clears the persisted send queue. No warning describes the scope. Original file deletion is not indicated. | Show the pending count and consequence, with a safe return to Transfer. Verify cancel preserves the queue in an isolated native fixture. | Tab `Settings.tsx:73–78`, Android `MainActivity.java:438`, `ExchangeService.java:237–253` |
| U08 | P1 | Ext | E08 F10 W05 | J + S | Simulate a failed server subtitle clear, cancel its confirmation, then use the remaining generic save retry. A second clear request was sent with the warning hidden. During a pending call Cancel also hides the panel without stopping the call. Local cleanup precedes the fallible remote step in source. | Require a fresh action-specific confirmation for destructive retry. Distinguish dismissing from aborting and report local and remote results separately. | `options/options.js:22–35,58,164–173,195–212,540`, `src/youtube/service.js:143–155,529–531`, `src/youtube/server-cache.js:60–68` |
| U09 | P1 | Ext | F05 R04 | J | Start two saves. An offline failure offers retry until a second success replaces it 100 ms later. Even alone the retry and destination were gone at nine seconds when reopening the collector. | Keep failures by item and destination until retried or dismissed. Verify a later success and a delayed return preserve both. | `src/content.js:797–819,849–878` |
| U10 | P2 | PC | E07 | J | In Archive with 60 of 62 records loaded, Ctrl+click one and choose 모두 선택. The count becomes 60. The label omits the loaded-only scope. | Name the loaded scope and count or extend selection to the entire result. Test before loading the final page. | `archive/ArchiveBrowser.tsx:65,331,519,1026–1034,1381` |
| U11 | P2 | PC | N06 E05 | B | In 취미 가계부 select 예산, focus 매달 수입 and press Escape. The whole ledger closes to the Notes list. | Handle the innermost edit first. The first Escape should return to the open ledger. | `notes/NotesView.tsx:167,305`, `notes/ledger/LedgerView.tsx:31–35,93,117,236` |
| U12 | P2 | PC + Tab | K02 K03 K04 K05 K06 | B + S | In Notes open 보기 → 복구키 보기. Focus stays on the trigger and Tab visits three background notes. Escape leaves focus on the last card. On tablet, open Trash or Transfer through More. Tab reaches Home search, More and previous month behind the layer. Tablet similarity shares the risk in source. No key was revealed. | Put focus inside the visible dialog, contain both Tab directions and restore the logical opener. Retest with background content. | PC `notes/NotesView.tsx:231,249,304`, Tab `App.tsx:1319,1340–1350`, `TrashLayer.tsx:54`, `Exchange.tsx:118`, `SimilarityReview.tsx:226` |
| U13 | P2 | PC | F06 V10 W05 | B + S | Fail QR 연결 in Settings → 자주 쓰는 것. The request fails with no alert there. Opening 연결 reveals the error. PC link shares the handler and sync feedback also lives in the other section. | Surface the result in the initiating row and offer recovery there. Verify failure without changing sections. | `settings/SettingsView.tsx:211–219,314–322,381–386,477–493,531–551,593` |
| U14 | P2 | PC + Tab | V01 S08 | B | At 960 × 640, Find's no-result message measured 3.16 to 1 and the similarity decision warning 3.30 to 1. The tablet Settings mode description measured 3.40 to 1. These small, informative labels fall below 4.5 to 1. | Use an existing higher-contrast text role on those surfaces. Keep the theme, then measure normal, hover and selected states. | `.command-palette__empty`, `.similarity-review__action-hint`, `.settings-view__status`. See the contrast samples below. |
| U15 | P2 | PC | K01 K02 D06 | B + T | Without overview, the manga reader prevents Tab and Shift+Tab, including from the slider. In the reader preview, three Tabs left focus on Back. Ordinary sequential access to Retry and toolbar controls is blocked. Escape can still exit. | Reveal the controls on keyboard traversal, keep page shortcuts and let users reach Retry. Check both directions with a failed page. | `manga/PageViewer.tsx:290,321–334,368–379`, `manga/PageViewer.test.tsx:238–255,300` |
| U16 | P2 | PC | D06 V10 | J + S | Simulate a video error before the first frame on the prepared Asset player path. After 450 ms the poster and 0:00 / 1:40 remained with no failure or retry. | Show a playback error and a recoverable action while preserving context. Retest with a native sample that fails to decode. | `video/VideoPlayer.tsx:244,313,332`, `assets/AssetViewer.tsx:540–543` |
| U17 | P2 | PC + Tab | T08 T10 | S + T | Press a daily pack and abort a short tear. The visual reset can follow an already started opening request. The full-screen tear has a keyboard shortcut but lacks a simple tap equivalent. A consumed pack was not demonstrated. | Start commitment at confirmed activation and provide a single press route. Verify one draw per confirmed action and none on aborted input. | PC `cards/BoosterPack.tsx:51–62,73–76`, `cards/PackOpening.tsx:65–82,252–254`, `cards/DailyCard.tsx:80–85,120–121` |
| U18 | P2 | Android | F07 R02 | S | Share files while destination discovery is offline. Before a batch exists the screen promises an automatic retry, but the listener refreshes an existing batch only. Send can remain unavailable after reconnect. | Retry lookup on reconnect or provide an explicit retry that preserves the chosen files. Test before and after batch creation separately. | `ExchangeShareActivity.java:42–43,93–94,160–173,187,215–217,254–258,276` |
| U19 | P2 | Tab | F03 F07 | S | Reject the initial cache status request. An error can coexist with 사용량 확인 중… because cache data remains undefined and the row has no retry. | End busy feedback on failure, offer Retry and replace it with measured usage on success. | `Settings.tsx:34–41,60–61,107–113`, Android `MainActivity.java:223,398` |
| U20 | P2 | Tab | F01 S08 | B | Filter Notes by 보기 → 고정 and then 암호 with three pinned ordinary records. The result says 아직 메모가 없습니다, suggesting the library is empty. | Distinguish an empty filter from no records. Offer to clear the filter and show the existing notes. | `Notes.tsx:234–240,296,307,318` |
| U21 | P2 | Tab | K03 D02 D03 | B + S | Tab to 이전 자산 in the viewer. Its focused container measures 1 × 1 with a 50 percent inset clip. In the catalog reader source the header can also hide after 3.5 s with a focused action. | Reveal navigation on keyboard focus and keep the focused bar visible. Test idle focus separately in the reader. | `Viewer.tsx:487`, `Viewer.css:264–274`, `CatalogReader.tsx:93,129,132`, `CatalogReader.css:9–12` |
| U22 | P2 | Tab | T09 D04 | S | In the image viewer or manga reader the enlargement path requires two simultaneous contacts. Reset alone cannot enlarge an image. | Offer zoom in, zoom out and fit with one pointer and a keyboard. Retest without a pinch. | `Viewer.tsx:380–390,417–425,443–446`, `CatalogReader.tsx:95–108,129–135` |
| U23 | P2 | Tab | T07 | B | In 캐릭터 분류 아이디어 the two remove-label buttons measured 32 × 32 and add-label height was 36. A probe 18 CSS px below center missed the buttons. This falls short of the local 44 target. | Extend hit regions without overlap. Check real touch bounds separately in Android dp. | `Notes.tsx:60,65,288`, `notes.css:68–70`, `mobile.css:30,57` |
| U24 | P2 | Tab | F10 W10 | S + T | Partly fail a batch classification. Standard results give counts and the first reason. The recent-folder retry reuses the full eligible set, including successes. The album workflow already retries only failures. | Preserve failed IDs with reasons and retry just that set. Retest three items with the middle one failing. | `ClassificationBatchSheet.tsx:48–100`, `ClassificationBatchSheet.test.tsx:35–45`, `AlbumBatchSheet.test.tsx:59–80` |
| U25 | P3 | Tab | S04 | B | Find from Catalog, type a, press Down and Tab past the seven scopes. Focus lands on 작가 while the input still identifies the other result as active. Both options are Tab stops. | Use a single keyboard model. If focus stays in the field, remove ordinary rows from the Tab sequence and keep expansion accessible. Verify the announced row. | `FindSheet.tsx:87–102` |
| U26 | P2 | Ext | K06 W05 | J | Activate 원문만 보기 while it has focus. The replacement 번역 보기 appears, but focus falls to the document body. | Reuse the control or restore focus after the update. Verify both translation directions using keys. | `src/context-menu/page.js:386,408,515–526`, `src/context-menu/surfaces.js:165–175` |
| U27 | P2 | Ext | S04 W07 | J | In the Arca picker search 라플라스 and press Down. Highlight moves from g1 to c1, focus remains in the field and neither row is linked as the active descendant. | Use an announced active row or real focus. Retest movement and activation separately from saved selection. | `src/picker/panel.js:357–361,370–392,403–420` |
| U28 | P2 | Ext | F06 R04 | S | Fail the cache clear in X quick translation. The panel lacks a scoped failure result. | Show the failed action where it began and offer a clear recovery path. Test one failed request. | `src/x-translate.js:42–48,753–761` |
| U29 | P2 | Ext | F08 F10 | S | A YouTube partial failure uses a plain transient message for six seconds without a live status role. Assistive announcement was not verified. | Use status semantics appropriate to the failure and keep the retry route discoverable. Verify with a screen reader. | `src/youtube/content.js:1053–1066,1387–1404` |
| U30 | P2 | Ext | F04 W08 W09 | J | A repeated capture displays 이미 있음 · 게임 for both pending and imported duplicates. Only the accessible label distinguishes PC 수신 대기 and PC 반영 완료. | Make handoff status visibly retrievable. Retest new capture, pending duplicate and received duplicate together. | `src/content.js:244–250,797–809,856–859`, `src/save-client.js:274–279` |
| U31 | P2 | PC | T06 | B | In Assets the 게임 접기 target measured 16 × 16 CSS px. At 9 and 11 px either side of its center a hit selects the folder row, a different action. The 24 px spacing circle intersects the row. | Reserve a larger independent hit region or separate the targets. Check equivalent controls before making a conformance claim. | `classification/ClassificationSidebar.tsx:953–967,993` |

## Evidence ledger

### Rendered and measured

- Headless Edge, isolated preview profile on Windows. Desktop default and narrow samples at 1440 × 900 and 960 × 640 CSS px. Tablet demo at 674 × 1078, 1078 × 674 and 800 × 1280. A 720 × 450 layout probe and doubled text on Home are diagnostic only. Resizing a viewport cannot emulate system scaling, safe areas or a hardware display.
- 73 preview screenshots include intermediate steps, repeated views and navigation attempts. The 50 accessibility tree snapshots included four setup or unchanged shelf attempts, excluded from the name sample. For the other 46, 1,916 occurrences of buttons, text inputs, search boxes, links, comboboxes, tabs, sliders, options, menu items, checkboxes, switches, radios and spin buttons had nonempty accessible names. Repeated controls count again. This checks presence only. A name can be inaccurate, and a custom unexposed control will be missed.
- Desktop walkthrough covered Home, Assets root, folder, character series, albums, artists and profile, game, movie and manga shelves, calendar and work, manga listing and reader, Archive, Notes and ledger, all seven Settings sections, More, Find and similarity. Earlier cases add import, cards, status, transfer, trash and viewer return. Tablet walkthrough covered Home, More, asset navigation and viewer in two orientations, Collection shelf, work and memo, Catalog, Notes and labels, Find, Trash, Transfer and Settings. Companion coverage was DOM and source only. Remote tasks were inspected through their interfaces and local test responses.
- A modal focus result used the visible layer and actual focused control. Hidden pre-mounted tablet panels are excluded. A tablet work on the shelf requires two activations, first pick then open. The initial shelf-only attempts are not defects. The Back simulation dispatched the same UI event used by the tablet bridge. For U06 the rejected storage write was confined to the demo's Collection queue. U13 used a failed preview pairing command observed before the missing inline feedback. No active application settings were changed.
- No uncaught page exception was recorded in the screenshot logs. One Vite resize warning occurred between tablet and PC probes. Missing preview favicons were also logged. Neither was tied to an observed task failure. The default tablet demo showed some unavailable preview data. No live-service defect is inferred.
- Local evidence on the inspection machine is under `.tmp/experience-audit-20261212/`. Files `uxa` through `uxg` have scripts, logs, JSON and companion evidence JSON. The scripts are disposable capture records. Use the recorded state and task steps if the generated titles change. Selected captures include `ub-key`, `ub-ledger-start`, `ub-ledger-esc`, `uf-qrcode`, `uf-cause`, `ug-new`, `ug-again`, `ug-save`, `ug-retry`, `ue-filter`, `ud-trash`, `uc-tags`, `ud-nomatch` and `ub-review`, all PNG. The evidence is local and excluded from the product.

### Contrast samples

Use the computed text and opaque background on a visible, informative label. Calculate relative luminance in sRGB, then divide the brighter luminance plus 0.05 by the darker plus 0.05. Judge unrounded values. The table rounds for reading. Exclude inactive controls, hidden nodes, translucent stacks, decorative images and moving selector backgrounds from automated conclusions. The selected-match reading uses the earlier A10 measurement. See [WCAG 2.2 text guidance](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum) and [non-text guidance](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html).

| Sample | Foreground / background | Ratio | Result |
| --- | --- | --- | --- |
| Ctrl+Q selected match after A10 | #141414 / #f0eee3 | 15.83 | Legible in the tested selection |
| PC no-result explanation, 12 px | #6b6b6b / #1d1d1d | 3.16 | U14 |
| PC similarity consequence, 12 px | #6b6b6b / #191919 | 3.30 | U14 |
| Tablet Settings filter explanation, 13 px | #6b6b6b / #161616 | 3.40 | U14 |
| PC and tablet Home month heading | #f0eee3 / #161616 | 15.55 | Clears the stricter ordinary-text threshold |
| PC keyboard outline on current Assets tab | #e3602d / #f0eee3 and #101010 | 3.02 and 5.42 | Clears 3 to 1 on both sides |

### Tests and limits

- Desktop tests passed in groups of 49, 9, 13 and 12. They covered command search, character picker, tag filters, delayed busy feedback, view swaps, search previews, selection, status, Settings, rejection handling, ledger, cards, reader, video, bookmarks and work forms. The two filtered groups skipped 175 and 172 unrelated cases. A passing test can preserve a usability issue, as with the manga Tab block.
- Tablet tests passed in groups of 41 and 11 across Settings, Find, More, Trash, album and classification batches, personal edits and conflict handling. Android plain JVM tests passed for ExchangeTransfer (115 checks) and ExchangeRefreshState. These include an interrupted synthetic publication, journal reload and delayed acknowledgement. No OS file operation was tested. Node runs reported unavailable localStorage and a tablet canvas warning.
- Companion passed 12 selected test files and five controller checks. Separate in-memory probes exercised Options confirmation, two-save feedback, delayed return, translation, pending duplicates and picker navigation. The toolbar opens Options, with no popup. The disabled-by-default X gallery launcher was not treated as a normal entry. No live site or browser extension installation was used.
- Source and test review included the supported sharing and sync paths. No live library mutation, server reset, transfer, credential disclosure, device install, upload or deployment was performed. No new native release or package was necessary for this inspection.

## Per-check record

Read with the [inspection guide](../agents/ui-ux-audit.md). **I** means observed issue, **S** source finding, **V** verified sample, **P** partial evidence and **U** untested. Evidence types are listed separately. When results differ, the row highlights the most consequential reproduced problem or applicable source risk. A partial observation about an adjacent task does not establish that the entire check failed.

### N · Orientation and return paths

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| N01 | V | B | Current markers followed PC top areas and tablet bottom destinations. More owns PC Settings and review. |
| N02 | I | J | U03 Archive switches the breadcrumb before a replacement listing commits. |
| N03 | V | B | PC primary navigation retained its order on listings and Settings. Tablet bottom destinations stayed ordered. |
| N04 | V | B | A11 and A12 returned to the game shelf by Back and Escape. Related-work chains remain outside that sample. |
| N05 | V | B | Earlier Asset case returned to grid focus at 750 px after Right and Escape. |
| N06 | I | B | U11 Escape closed the Notes task behind an inline form. |
| N07 | I | B | U06 Simulated tablet Back dismissed an edited sheet without retaining its draft. Physical Back remains unverified. |
| N08 | P | B | Shared Assets and Notes actions compared. PC 망가 and tablet 카탈로그 have overlapping but different scope. No renaming assumed. |
| N09 | V | B | Earlier failed-send Home details exposed the original transfer and Retry. |
| N10 | V | B | Find showed the scope and activation shortcuts. Empty Archive offered a folder action. |

### K · Keyboard, focus and semantics

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| K01 | I | J+T | U02 Wrong keyboard assignment. U15 Sequential reader navigation blocked. |
| K02 | I | B | U12 Modal traversal reaches background content. U15 Three Tabs stayed on the reader Back control. |
| K03 | I | B | U21 Focus reached a clipped previous button. U12 Also reached controls obscured by a modal. |
| K04 | I | B | U12 PC recovery prompt retained trigger focus and tablet Trash opened with body focus. |
| K05 | I | B | U12 Tab escaped the visible modal content in both clients. |
| K06 | I | B+J | U12 Escape retained the background card. U26 Translation lost its control. PC Find returned to its clicked opener. |
| K07 | P | B+T | More opened with focus on similarity, then Tab reached unclassified. Companion menu source handles keys. Full expanded-state announcement untested. |
| K08 | P | B+T | PC Find scope advanced and reversed while preserving input. Other composite keyboard patterns were sampled only. |
| K09 | P | B | 1,916 exposed control occurrences had names. Meaning, visible-label inclusion and missing roles need manual review. |
| K10 | U | — | No screen reader traversal was performed. |

### S · Find, filter and discovery

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| S01 | V | B | Ctrl+Q put focus on the search combobox in Home and automatic jobs. |
| S02 | V | T | PC CommandPalette ignored composition events. Scene preview waited for composition to finish. Tablet Find tests covered IME guards. Native IME unverified. |
| S03 | V | B | Earlier A10 reproduced 마 and checked the selected album by pointer and arrows. See contrast samples. |
| S04 | I | B+J | U02 Character assignment, U25 tablet Find and U27 Arca picker expose divergent active rows or targets. |
| S05 | I | J | U02 Enter invoked the wrong assignment. Ordinary PC Find best-match tests passed. |
| S06 | V | B+T | With 마 entered, Tab changed to works and the input stayed focused. Reverse scope was covered in tests. |
| S07 | V | T | CommandPalette.test.tsx:103 expanded a five-item group by keyboard without dismissing Find. |
| S08 | I | B | PC Find showed a revision path but low-contrast feedback in U14. U20 Filtered tablet Notes said no records. |
| S09 | V | T | CommandPalette.description.test.tsx:118 ignored the obsolete response. |
| S10 | V | T | autoTagFilterUi.test.tsx:12 removed one included tag and retained the other one. |

### V · Legibility and comprehension

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| V01 | I | B | U14 Small secondary labels measured 3.16–3.40 to 1. |
| V02 | V | B | Home month titles exceeded 4.5 to 1 on both clients even without relying on the large-text allowance. |
| V03 | V | B | The selected PC Assets tab focus outline cleared 3 to 1 against its face and surround. |
| V04 | P | B | Grayscale retained the current area and folder by lightness. Failed, disabled and multi-select states need separate review. |
| V05 | P | S | MangaDetail.tsx:107–111 and MangaDetail.css:27 expose wrapping original titles. CollectionEditDialog.tsx:122 exposes the full title. Long device-specific truncation untested. |
| V06 | V | B | A4 wrapped at both PC widths and grew from 45 to 90 px for the longer edit. |
| V07 | P | B | Release dates and calendar headings inspected. Exact reconciliation of uncertain release periods across clients untested. |
| V08 | P | B | The asset and book surfaces exposed names. The name sample cannot establish useful alternatives or absence of duplicate narration. |
| V09 | P | B | Doubled 111 text-bearing Home elements at 1440 × 900. Dense attention rows truncate. This is a stress probe, not supported OS text scaling. |
| V10 | I | B+J | U13 A failed link gave no initiating message. U16 Playback error left a poster without the next step. |

### T · Target size and adaptive layout

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| T01 | V | B | A1 quick memo reachable after the earlier fix. Narrow PC navigation, Archive folder action and ledger editor were available. |
| T02 | V | B | PC More and Notes view menu opened at 960 × 640 and the final recovery action could be reached. |
| T03 | V | B | The fifth tablet Asset stayed current through the 674 × 1078 to 1078 × 674 viewport switch. Physical rotation unverified. |
| T04 | U | — | No live software keyboard or IME inset test. |
| T05 | U | — | No OS bar or edge gesture test. |
| T06 | I | B | U31 A 16 px toggle touches an independently clickable row. Other WCAG exceptions were not adjudicated. |
| T07 | I | B | U23 Tablet label buttons miss at an 18 px offset. Android dp measurement remains separate. |
| T08 | S | S | U17 The pack tear lacks a simple pointer alternative in the inspected route. |
| T09 | S | S | U22 Zoom enlargement requires simultaneous contacts. |
| T10 | S | S+T | U17 A reset gesture can follow a request already started by pressing. |

### M · Motion and visual continuity

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| M01 | V | B | A11 sampled the Collection header during game entry without another visible shell flash after the prior change. |
| M02 | V | B | A11 sampled both return actions at 1344 × 840 and 1440 × 900. |
| M03 | V | B | A12 compared the same fixture artwork on shelf and detail in both directions. |
| M04 | V | T | Search preview retained the previous strip until replacement. Bookmark switching retained the prior cards. |
| M05 | I | J | U03 Old Archive content remained actionable after a failed switch. |
| M06 | V | B | Earlier rapid viewer run had visible media in all 117 sampled animation frames. Physical presentation not measured. |
| M07 | V | T | VideoPlayer.test.tsx:93 covered frame retention. Real decode and native seeks remain unverified. |
| M08 | V | B | Earlier reduced-motion Collection return was inspected in Edge. No full OS preference test. |
| M09 | V | B | A3 Warm tablet gallery return avoided replaying the tile entrance. |
| M10 | P | B | Gallery return matched the reference frame in A9. No feature-wide measure of moving targets during late content. |

### P · Latency and repeated work

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| P01 | V | B | One warm 1440 × 900 folder sample reached a focused Find input at the next animation callback in 63.6 ms after programmatic click. This is a readiness proxy only. |
| P02 | V | B | A3 Tablet demo first entry near 590 ms and warm median 175 ms over three returns. Device timing unverified. |
| P03 | P | B | Find accepted 설정 with an automatic job shown running. The preview simulates job state without real CPU or disk load. |
| P04 | P | S | The 300 ms skeleton token is used in styles/controls.css:873. No paired slow and fast trace for ordinary first loads. |
| P05 | P | T | BusyLabel and shared/delayedBusy.ts:4 wait 600 ms and hold 400 ms. Preferences suggest roughly 400 ms before display. Local timing drift needs a perceived-delay comparison. |
| P06 | P | B+S | Transfer progress was visible. Tab ClassificationBatchSheet.tsx:62–73 advances by processed chunk. Live upload accuracy was not tested. |
| P07 | V | B | A8 The same next 40 items were requested once after the earlier tablet correction. |
| P08 | V | T | A2 The event fixtures reduced six Asset health reads to one, and two album or classification reads to one. |
| P09 | V | B+T | A3 Same-version warm return reused data. The changed-version fixture refreshed the page and index. |
| P10 | V | T | shared/motion/viewSwap.test.ts:52 suppressed a superseded commit. Search tests ignored stale responses. |

### F · Feedback and empty states

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| F01 | I | B | U20 Filtered Notes look like an empty library. Archive genuinely empty showed the expected setup prompt. |
| F02 | I | J | U04 A failed initial review read masqueraded as an empty queue. |
| F03 | S | S | U19 Failed tablet cache lookup can leave busy text. Tab AvInbox.tsx:100–104 names offline and cached states in its own context. |
| F04 | I | T+J | U30 Pending and imported duplicates look the same in Companion. Tablet work edit timeout retained pending state on remount. |
| F05 | I | J | U09 A later capture success erased the earlier retry. |
| F06 | I | B+S | U13 QR failure only appeared in another section. U28 X clear failure lacks feedback. |
| F07 | S | S | U18 Receiver discovery lacks usable retry. U19 Cache checking can continue after failure. |
| F08 | S | S | U29 Partial failure lacks status semantics. Actual screen reader delivery untested. |
| F09 | I | B+J | U04 Failed refresh re-enabled the committed pair. Earlier A7 success advanced from two to one to zero. |
| F10 | I | J+S | U08 Companion local and remote cleanup can diverge. U24 Classification lacks per-item recovery. U29 Partial feedback is transient. |

### E · Editing and error prevention

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| E01 | V | B | Income labels, currency and day units remained visible during entry. |
| E02 | V | B | In income editor, Save with day 32 preserved the input and explained the range 1–31 and shorter months. |
| E03 | P | T | Earlier Notes tests covered edits during save and stale draft recovery. No new cross-device simultaneous edit. |
| E04 | P | T+J | A4 and U01 delivered the last memo text to the save callback. A failed save still loses the draft on close. |
| E05 | I | B | U11 The first Escape left the ledger entirely. |
| E06 | V | T | OnlineCatalogBrowser.test.tsx:640 guards pending bookmark changes. PC selection and Companion AV actions also guard pending work. |
| E07 | I | J | U10 Select all marked 60 of 62 in the simulated Archive listing. |
| E08 | I | J+S | U08 Cancel could hide a pending clear and leave a destructive retry. U07 Disconnect has no queue warning. |
| E09 | S | S | U05 Ledger removal has no per-item recovery step. Separate Settings credential deletion and restore have confirmation tests. |
| E10 | I | J+B | U01 Closing PC work and U06 tablet local storage rejection lost the editable draft. Open Notes retry is a distinct route. |

### R · Recovery and transfer

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| R01 | V | B | Earlier failed-send details exposed the item, error and retry without reselecting a file. |
| R02 | S | S | U18 Receiver discovery runs once before an outgoing batch exists. |
| R03 | S | T+S | U07 Disconnect clears the queue. Receiver-only ExchangeTransferTest.java:225–248 recovered one simulated publication and delayed acknowledgement. |
| R04 | I | J | U09 The failed collector save lost its destination and retry. U28 X clear feedback is source only. |
| R05 | I | J | U04 A failed reread made the previously accepted decision available again. |
| R06 | P | T | TrashLayer tests verified successful restore and retry. Original destination and actual filesystem appearance were not confirmed. |
| R07 | I | J | U03 Rejected FolderB read preserved selectable items from another folder. Physical drive removal untested. |
| R08 | V | B+T | Recovery prompt required a separate reveal. Private search and masking tests passed. Sensitive content was never revealed. |
| R09 | P | B+T | Empty Archive provided a folder step and connection form tests retained failed input. Native prompts untested. |
| R10 | V | T | CollectionPersonal.test.tsx:74–87,124–144 and collectionEdits.test.ts:157–168,191–210 preserved pending intent on a timeout and handled conflicts. Synthetic only. |

### D · Media, reading and control

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| D01 | V | B | Earlier grid item 13 opened the expected media. Tablet shelf selection opened 먼 바다의 기억. |
| D02 | I | B | U21 Hidden previous control reached by Tab. PC rapid navigation remained operable. |
| D03 | S | S | U21 Catalog header auto-hide lacks a focus guard. The viewer clipping case was separately rendered. |
| D04 | S | S | U22 No single-contact enlargement control in the inspected image and catalog reader paths. |
| D05 | P | B | Tablet media stayed in frame after changing aspect. Both intrinsic image orientations and native fullscreen were not verified. |
| D06 | I | J+T | U16 Video failure retained the poster. U15 Manga has a retry control but sequential access is blocked. |
| D07 | V | T | VideoPlayer.test.tsx:248,270 covered keyboard seeks and focus routing. Value exposed by video/VideoPlayer.tsx:349–363. |
| D08 | V | T | MangaViewer.test.tsx:98,141 covered page bounds and the odd final spread. |
| D09 | V | T | OnlineCatalogBrowser.test.tsx:338,640,1031 covered bookmark scope, duplicate prevention and keeping prior cards. Cross-device reopen unverified. |
| D10 | V | T+S | CollectionEditDialog.test.tsx:130,186 covered volume ranges and film fields. CollectionWorkScreen.tsx:69–85 branches by type. |

### W · Workflow efficiency and consistency

| ID | Result | Evidence | Sample and limit |
| --- | --- | --- | --- |
| W01 | V | B | From Home, Find and Transfer each have a direct entry on PC. More exposes review in two steps. |
| W02 | V | B | Earlier A7 took two Keep both actions for two pairs with automatic advance. The refresh failure is U04. |
| W03 | V | B | Earlier Games folder trace had one content request and two distinct child-cover requests. |
| W04 | I | J+T | U02 Assignment can target the wrong character. Selection count and pending guard passed in separate bulk-selection tests. |
| W05 | I | J+B | U08 A generic retry performs a specific deletion. U13 Feedback depends on entry section. U26 Translation loses the return focus. |
| W06 | P | B+T | Ctrl+Q reached the field and composing-key tests passed. Shortcut conflicts across other editable contexts remain untested. |
| W07 | I | J | U27 Picker highlight changes without a programmatically linked active row. |
| W08 | I | J | U30 Duplicate captions do not distinguish PC application status visually. |
| W09 | P | J+S | U30 Status ambiguity confirmed. Ext src/background.js:151–152 and src/save-client.js:204–210,249–287 carry the request identity and classification. No live end-to-end handoff. |
| W10 | S | S+T | U24 Classification retry repeats successes. AlbumBatchSheet.test.tsx:59–80 retried the failed middle item alone. |

## Repair pass

The 31 IDs below describe changes in the same working tree after the inspection. The original findings and 120 check results are a baseline. They retain the pre-change results and line references. A repair here means the affected path was changed. Device acceptance remains separate.

### P1 · Prevent loss and wrong actions

| ID | Behavior after the repair | Evidence from this pass |
| --- | --- | --- |
| U01 | A failed PC memo stays with its work in the current library session. Closing the viewer or hiding Info flushes pending text. A failure outside the visible editor raises a notice. Reopen Info to retry. | Components covered ordering, rejection on exit, switching works, retry and hidden Info. Edge showed the failed-save notice with Info closed and restored the typed text. Exit, reload or library change discards unsaved in-memory text. |
| U02 | Enter activates the focused character. Arrow movement in the search input updates the active option. Composition input does not confirm a row. | Picker keyboard tests, including Tab then Enter. |
| U03 | Archive distinguishes a failed folder from an empty one, blocks actions on stale content and offers a retry. Refresh removes selections no longer listed. | Folder failure and refresh tests. A favorite change followed by copy retained only the visible selection. |
| U04 | Image and video review distinguish a failed read from an empty list. If the decision succeeded, retry fetches the next list without repeating the decision. | Component tests for initial failure and refresh after a decision. |
| U05 | Deleting a saved entry, subscription or plan asks for confirmation using the saved item and amount. Cancel returns to the editor. | Desktop ledger and tablet Home and Notes tests, including Android Back dispatched to the inner prompt. |
| U06 | Tablet Back or Cancel asks before discarding an edited memo. Failed local writes keep memo and owned-volume drafts open. A refresh while editing preserves the original comparison value. | Edge retained typed text through Back, a simulated storage failure and successful retry. Component tests covered a newer PC value arriving while editing. |
| U07 | Disconnect and replacement show the effect on queue and cache, a transfer count when known, and a route to inspect transfers. Historical failures without a local retry are excluded. | Edge showed one pending transfer. Inspecting it and returning restored the disconnect button. Settings mocks checked cancellation and explicit confirmation. No native reset was performed. |
| U08 | Companion cleanup retries stay inside the matching confirmation. A sent request cannot be dismissed as if cancelled. Local and server cleanup results are distinguished. | Options and subtitle service tests using simulated failure. |
| U09 | Each failed capture retains its destination, item and available retry independently of later successful saves until retried, dismissed or the page is left. | Two-save DOM test and item-specific retry checks. No persistent queue added. |

### P2 · Recovery, control and legibility

| ID | Behavior after the repair | Evidence from this pass |
| --- | --- | --- |
| U10 | Archive labels a partial selection with the loaded count. | Component test with more items on the next page. |
| U11 | Escape cancels the current ledger edit before closing the ledger. Cancel restores its trigger. | Edge returned focus from monthly income to the budget button. Component tests covered inline cancellation. |
| U12 | The PC recovery dialog and tablet Trash, Transfer and similarity layers keep focus inside and return to their opener. A dismissed arrival notice falls back to the active tab. | Edge Tab and Shift+Tab stayed inside each layer. Closing returned to View or More. Component tests covered the transient opener. The recovery key was not revealed. |
| U13 | Settings shows pairing, copying and sync feedback at the action that started it. | Edge simulated a failed QR request and showed Retry under the tablet row. Component tests covered connection feedback. |
| U14 | Informative labels use the existing muted text role. | Edge measured Find empty text at 5.99 to 1, the similarity warning at 6.25 to 1 and the tablet Settings mode description at 6.43 to 1. Original samples were 3.16, 3.30 and 3.40 to 1 respectively. |
| U15 | Tab reaches manga controls and keeps them visible. Slider arrows stay with the slider. | Reader tests and Edge Tab traversal. |
| U16 | The PC video player offers retry for source, media and play failures. Retry restores the chosen time and repeats a requested play without starting a metadata-only load. | Player and asset viewer tests with simulated failures. Native decoder behavior remains unverified. |
| U17 | A tap, keyboard activation or completed tear opens a pack. Pressing or cancelling a drag does not request a draw. | Pack and client tests for cancelled gestures and a subsequent activation. |
| U18 | Android share retries device discovery with the original file selection. Peer cancellation ends progress. Direct delivery and server receipt have distinct results. | Source review and Android 35 Java compilation. Test a real handoff with disposable files on a device. |
| U19 | A failed initial cache read ends the busy state and exposes retry. | Settings test for failure followed by measured usage. |
| U20 | Empty filtered Notes explains the filter and offers a reset. | Edge showed the reset after combining pinned and secret filters. Notes tests covered clearing it. |
| U21 | Keyboard focus reveals tablet previous and next image actions. Reader controls remain visible during keyboard use. | Edge measured a focused navigation button at 44 × 44 CSS px and retained reader controls past the idle delay. |
| U22 | Images and catalog pages have zoom out, fit and zoom in actions alongside pinch. | Viewer and reader tests. Edge showed enlarged content after a single click, with portrait and landscape layouts inspected. |
| U23 | Tablet label actions have larger independent hit areas. | Edge measured 44 × 44 CSS px remove buttons and a 44 CSS px high add button. Native touch bounds need device confirmation. |
| U24 | Batch classification shows failures by original selection position and reason. Retry targets only failed, editable items. | Normal and recent-destination tests, including one failure among three. |
| U26 | Translation mode changes restore keyboard focus to the corresponding action. | Companion DOM tests. |
| U27 | The Arca search field exposes the active tree row. Enter returns focus to the folder selector. | Picker keyboard tests at 800 and 1440 CSS px. |
| U28 | X cache errors remain next to the clear control with a retry action. | Simulated failure in Companion tests. |
| U29 | A partial subtitle failure leaves a retry button in the player after the message disappears. | YouTube integration tests. Screen reader announcements still need a live check. |
| U30 | Capture feedback distinguishes an existing server record from the PC receipt state. | Tests distinguish new, pending duplicate and imported duplicate results. |
| U31 | The desktop folder toggle has its own 24 × 24 CSS px hit area. | Edge measurement and pointer hit checks on both sides of the center. |

### P3 · Find navigation

| ID | Behavior after the repair | Evidence from this pass |
| --- | --- | --- |
| U25 | Tablet Find keeps the active result on the input. Ordinary results no longer add a second Tab route. | Edge traversed the seven scopes, retry and close before returning to the field. Component checks covered the active row. |

### Verification boundaries

- Desktop and tablet TypeScript checks passed. Targeted suites included 125 work and overlay tests, 102 manga and card tests and 80 video and asset viewer tests. These are separate runs. Other paths above used focused tests and review. DOM test environments reported missing media and canvas implementations.
- The initial Companion run passed 1,183 of 1,185 cases. Two tests depended on a source comment. After switching to the existing test interface, all 175 tests in the affected files passed. Three focused picker checks passed after the focus follow-up. The subsequent pre-commit run passed all 1,185 Companion tests.
- Windows release 0.2.0 was rebuilt with `npm run tauri -- build --no-bundle`. The executable changed. No new MSI or setup executable was generated. The native release was not launched for this pass.
- Edge previews used synthetic data and simulated failures. Java compilation produced no installed APK. No live extension reload, production transfer, server cleanup or production library edit was used for verification. The native, assistive technology and live-service checks under [remaining acceptance](#remaining-acceptance) are still open.

### Pre-commit verification

The Windows project check ran once. The first PC run had six failures, and the tablet run had three. Four character picker tests and three tablet Trash tests assumed the old location of the controls. Those cases passed after updating the test scopes. The image review retry label now uses the shared wording, and its behavior and wording checks passed. Both TypeScript checks passed. Only affected tests were rerun after corrections.

The following client checks still failed outside the changed code. CSS counts matched the starting revision `252750f0` for every file above the recorded limits. Three Rust performance checks reproduced with the same measurements when run separately from the suite, one at a time. The Rust sources and thresholds were unchanged.

| Check | Observed | Limit |
| --- | --- | --- |
| Design foundation | Existing exceptions in `todayPick.css`, `Catalog.css` and `collectionShelf.css` | Recorded per-file counts |
| Album listing | 3,352 SQLite VM steps | 3,200 |
| Classification lookup for an asset | 1,620 SQLite VM steps | 1,500 |
| Idle character processing | 55 database connections over five simulated minutes | 40 over five minutes |

The server suite ran 2,734 tests on Windows and reported 61 failures, 83 errors and 84 skips. The largest groups were catalog pruning, media encoding and thumbnail handling. Of the errors, 44 referenced the unavailable `os.O_DIRECTORY`. The other causes were not all established. This change set contains no server code. The performance reporting suite passed all 11 checks.

The Windows executable predates the final retry label adjustment. The pre-commit run did not exercise the installed user interfaces.

## Remaining acceptance

At the original inspection, the connected Galaxy Tab SM-X730 was dozing with the lock screen active. Its installed version was 0.9.177 (314), with a 1600 × 2560 panel and a density override of 380. No device state was changed. The earlier Windows release was running during inspection. It was closed normally before the repair build. K10, T04 and T05 remain untested.

1. On a current Windows release and Linux WebKitGTK, repeat Find, Collection cover and header transitions, selector keys, nested Escape, target spacing, text scaling and reader focus. Use an isolated library for draft rejection, wrong-target and playback recovery checks.
2. On a tablet build matching this revision, test a hardware keyboard, TalkBack, IME insets, system gestures, orientation and real touch regions. Check the native share target lookup before a batch exists. Disconnect only an isolated test pairing with disposable queued files.
3. With dedicated test accounts and a controlled endpoint, trace a single authorized capture through classification, PC import and tablet visibility. Interrupt only a synthetic transfer and verify one delivery. Exercise the live extension UI separately in an isolated profile.
4. Check representative screen reader traversal and announcement behavior on PC and tablet. Time actual foreground input under load. Record physical display presentation separately from browser readiness. Retest the specific failed route after a correction. Keep existing visual identity out of the score.
