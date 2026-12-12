# Lakomics experience and reliability audit

Planned 2026-12-12 on Windows, main at `252750f0`. This is an audit of the
working product and its maintenance workflow. The [backlog](../roadmap/lakomics-backlog.md)
remains the work queue. Older measurements are historical comparisons only.

See the [latest results](#gallery-and-workflow-results) for the tablet changes,
PC work memo, measurement tools and daily workflows. The [first follow-up](#follow-up-on-2026-12-12)
covers PC Home, sync status and the installed Galaxy Tab build. Earlier sections
record what was observed at each stage.

## Scope and evidence

Cover the desktop, Galaxy Tab, Companion and Cloud API. Start with everyday
tasks on PC. Compare equivalent tablet tasks, allowing for gestures, touch
targets, orientation and device responsibilities. Include the server and the
collector wherever work crosses a device or a process.

Document observations before proposing changes. Keep application code,
running user sessions, credentials and production data intact. Exercise writes,
interruption and recovery only with isolated fixtures. No deployment, app
restart, cache reset, library migration, backfill or destructive live checks.
Exclude the untracked prototype folders and writing guide present at baseline.

Use separate evidence labels for source, automated fixture, rendered preview,
native PC, device and production sync. Record revision, runtime, sample size,
cache state when known, and missing coverage. Never substitute a mock timing
for a person's wait. A candidate requires a reproduction or measurement before
it becomes a confirmed user impact. Record blocked and untested cases explicitly.

## Execution order

| Pass | What to examine | Evidence to collect |
| --- | --- | --- |
| 1. Response and stability | Launch, area and folder changes, Find, first thumbnail, full image, rapid navigation, viewer exit and scrolling. Compare first visit and return. | Time to first feedback and usable content, slow samples and cancellations. Pair with render, request and decode counts where available. Look for blank frames, shifting tiles and late results. |
| 2. Interface | Home, Assets, Collections, Manga, Archive, Notes, Transfer, Find and More. Include settings, review, trash, cards, viewers and contextual panels. | Inspect normal and narrow PC layouts, then tablet portrait and landscape. Check clipping, reading order, terminology, contrast, focus, touch, Back, loading, empty and failure states. Record the exact viewport and state. |
| 3. Daily work | Follow the journeys below across screens. Look for repeated decisions, redundant entry, duplicate commands, unnecessary waits and automation opportunities. | Record actions, waits, repeated work, requests and lost context. Separate intentional confirmations from avoidable repetition. |
| 4. Trust and recovery | Capture deduplication, search and classification, saved state, offline replay, transfer retry, deletion and restore, backup coverage and private information in feedback. | Trace a change to its durable result and the next read. Use existing isolated tests for interruption and retries. Distinguish queued, failed, confirmed and stale states. |
| 5. Resource use | Background activity during browsing, idle CPU and memory, redundant reads, cache growth, network traffic and battery. | Sample the available processes and local API, inspect bounds and cancellation. Longer runs, representative data and device power readings are required for trends. |
| 6. Maintenance | Shared PC and tablet behavior, duplicate implementations, obsolete entry points, check reliability, stale guidance and manual build steps. | Trace specific reachable examples or broken commands. Record how each affects work and the smallest useful improvement. |

## Journeys

| Journey | Check for success |
| --- | --- |
| Companion capture → PC classification → tablet | The saved item appears once with the intended classification. Pending work remains identifiable. |
| Find or filter → asset → next → return | The expected item opens. Results, position, selection and keyboard context survive the return. |
| Import → character or similarity review → organize | Previous decisions stick and partial failures can be retried separately. |
| Collection shelf → work → related work → back | Each return restores the expected place without duplicate reads or a blank shelf. |
| Manga → reader → bookmark → reopen | The chosen item reopens and changing pages preserves orientation and context. |
| Archive → browse → play | External files remain distinguishable from managed Assets. Unavailable sources have a safe recovery path. |
| PC note → tablet edit → refresh | Pending edits remain visible. A failed sync cannot silently report success. |
| Transfer → interruption → retry | The recipient can distinguish partial and completed files. Retrying does not duplicate delivery. |
| Background work → foreground browsing | The gallery remains interactive and finished or cancelled work stops consuming resources. |

## Reporting and prioritization

Group findings by user impact, likely frequency, expected benefit and estimated
effort. Address loss or misleading success before blocked tasks, repeated daily
friction and cosmetic polish. For each finding include the reproduction, actual
result, evidence and next check or smallest correction. Keep unknown frequency
unknown. Close a pass only for the surfaces and evidence actually examined.

Use the [measurement guide](../agents/implementation.md#performance-work),
[PC harness](../../_tools/app/scripts/perf/README.md),
[tablet kit](../../android/tools/PERFORMANCE.md) and
[API kit](../../server/lakomics-api/tools/PERFORMANCE.md). Compare with the
[November audit](perf-audit-heavy-load-20261110.md) only where conditions match.

## First pass on 2026-12-12

The first pass covered all six areas with the evidence available on this host.
This is a partial product audit. No repair or live data operation was performed.
The strongest user-facing finding is the missing Home memo at the minimum
supported window. The strongest example of repeated work is the six local
health reads from one Asset event. The first pass found three problems with
local measurement and preview tools.

### Findings by priority

| ID | Observation and evidence | Exposure and likely benefit | Smallest useful action and effort estimate |
| --- | --- | --- | --- |
| A1 | **Blocked control.** PC Home hides the quick memo and almost all selected-day detail at 960 × 640 with six attention rows. A wheel gesture did not expose them. Rendered preview and source. | High impact when the window is short and the list is populated. Restores access without resizing. | Allow the right column to scroll when necessary, preserving the fixed calendar. Check wheel and keyboard reachability at both sizes. Small. |
| A2 | **Repeated local work.** One simulated native Asset change produced six calls to the same sync health command. An album or classification change produced two each. Fixture and source. | Repeats on those events with both consumers mounted. Fewer redundant local reads are possible. Latency benefit is unknown. | Measure a real event, then consider sharing one read per library and event burst. Preserve later changes and explicit refresh. Medium. |
| A3 | **Performance candidate.** On 9,200 synthetic Assets, the unfiltered month index took 103.1 ms at the median and 141.7 ms at p95. The ordinary page took 9.8 and 13.3 ms. Local API only. | Relevant to date navigation on full listings. First-page delay remains unproven. | Measure time to visible tiles and to a usable date scrubber separately on the tablet before changing this path. Measurement is small, optimization effort unknown. |
| A4 | **Reading friction.** A work memo continues beyond the visible field on both PC widths. The right edge cuts through the text without indicating how much remains. Rendered preview and source. | Long memos require moving the caret to read the end. No evidence of lost text. | Offer a wrapped read view or an expandable field while preserving edit and save behavior. Small to medium. |
| A5 | **Broken report.** The documented PC measurement wrapper exits with `invalid measurement: home-first-entry`. Raw tests passed. | Blocks repeatable PC comparisons on this revision. | Recognize both Home records, keep their counts distinct from render statistics and report missing thumbnail coverage. Small. |
| A6 | **Broken preview.** Opening Archive blanks the ordinary preview. Missing root and tag lists were isolated using synthetic responses. | Blocks UI checks of Archive and any later step in the same preview session. Native app failure was not reproduced. | Supply both typed list responses in the preview. Add an Archive navigation step to the preview recipe. Small. |
| A7 | **Misleading preview count.** Similarity review shows two pending pairs and an empty list at the same time. | Makes it impossible to evaluate real decision flow from this preview. | Keep the fixture count and items consistent. Small. |

Frequency in personal use was not measured. Effort estimates describe scope,
not implementation commitments. A5–A7 are testing issues. A1 deserves the first
product fix. A2 and A3 deserve native measurements before any optimization.

### Reproduction and attribution

- **A1.** Open the PC Home preview with six items under 오늘 할 것. At the
  [configured minimum](../../_tools/app/src-tauri/tauri.conf.json#L19), the right
  column is 592 px high and contains 711 px of content. Its scroll position was
  zero before and after a 500 px wheel input over the list. Selected-day content
  had 8 px of client height for 80 px of content. The memo text area started at
  y = 671 with the viewport ending at 640. At 1440 × 900 the same text area
  occupied y = 743–888. See [Home layout](../../_tools/app/src/home/home.css#L9)
  and the [day column](../../_tools/app/src/home/HomeView.tsx#L474).
- **A2.** The [event scenario](../../_tools/app/src/app/App.perf.test.tsx#L397)
  sends one event after settling. The [Asset relay](../../_tools/app/src/app/useAssetAuthoritySync.ts#L14)
  dispatches three notifications. [Home](../../_tools/app/src/home/HomeView.tsx#L299)
  and the [status area](../../_tools/app/src/app/CloudStatusCenter.tsx#L8) each
  [listen to all three](../../_tools/app/src/app/useCloudProblems.ts#L62).
  The [native command](../../_tools/app/src-tauri/src/commands.rs#L3065)
  reads local state. These six mock calls do not represent six network requests.
  Separately, one folder selection made three list calls. Without arguments
  and cursors, those cannot be classified as duplicates. Ten keystrokes caused
  two saves, consistent with the [leading and final save contract](../../_tools/app/src/notes/NotesTyping.test.tsx#L36).
- **A3.** The [server month index](../../server/lakomics-api/asset_list_query.py#L70)
  walks matching dates and IDs in order. A filtered index measured 10.4 ms at
  the median and 12.2 ms at p95. The [tablet](../../_tools/app/mobile-client/App.tsx#L396)
  starts the page and index reads together and [applies the index later](../../_tools/app/mobile-client/assetToc.ts#L134).
  No production request or device wait was measured.
- **A4.** Open the game detail from the shelf. The [record field](../../_tools/app/src/collections/work/WorkRecord.tsx#L117)
  is a single line in a [fixed side panel](../../_tools/app/src/collections/work/collectionWork.css).
  Both the direct detail preview and a shelf visit showed the cut-off text.
- **A5.** [Home entry and revisit](../../_tools/app/src/app/App.perf.test.tsx#L488)
  emit read counts. The [parser](../../_tools/app/scripts/perf/report.mjs)
  special-cases only thumbnail scrolling before requiring render counters.
  The direct verbose run reported zero Home thumbnails. The revisit equality
  check can therefore compare two absent images. It verifies the retained
  Home node but cannot establish that an image never flashes.
- **A6.** In the regular preview choose 서고. The [fallback](../../_tools/app/src/preview/fixtures.ts#L561)
  returns null for both [list commands](../../_tools/app/src/archive/api.ts#L43).
  Returning an empty roots array only exposed the same problem in
  [the tag list](../../_tools/app/src/archive/ArchiveSidebar.tsx#L112).
  An in-memory preview override returning both empty arrays rendered the connection
  prompt at both sizes. The [native roots](../../_tools/app/src-tauri/src/commands/archive.rs#L24)
  and [tags](../../_tools/app/src-tauri/src/commands/archive.rs#L111) return lists on success.
- **A7.** More → Similarity review shows a count of two. The
  [preview response](../../_tools/app/src/preview/fixtures.ts#L484) pairs that
  count with an empty array. No live queue mismatch was established.

### Coverage and observations

| Journey | Evidence collected | Still open |
| --- | --- | --- |
| Capture and classification | Companion save intent, timeout confirmation and safe errors. PC capture poll and file drop tests. | Save from a real supported site, then confirm the same identity on the tablet. |
| Find and view | In a PC folder at scroll position 750, double-click opened image 13, Right opened 14 and Escape returned to 750 with tile focus. Searching for 리버스 and dismissing Find preserved the position and tile focus. | Native decode and paint timing, long libraries and rapid changes. |
| Import and review | Fixture tests cover mixed import results, queued drops, a pending review decision and a late result when switching media types. | A populated rendered review queue, classification quality and a real batch under foreground use. |
| Collection | PC game shelf selection, Enter, work view, Escape and return to shelf. Tests cover retaining the previous work while the next cover loads. | Related-work traversal, physical GPU costs and personal edits across devices. |
| Manga | A PC local item opened in the reader and Escape returned to the list. Tablet tests cover page jumps, cancellation, masking and bookmark intent recovery after a lost reply or restart. | A bookmarked online item reopened on another device. |
| Archive | Empty prompt with test responses. Component tests cover masking, viewer-first Back, playback fallback and confirmation before recycle. | Actual external media, unavailable drive and OS player behavior. |
| Notes | Desktop and tablet previews. Tests cover edits during save, stale draft recovery, a retained failed draft and retry. | Concurrent live edits, reconnect and end-to-end saved status. |
| Transfer | PC and tablet previews. Local server tests cover acknowledgement, reuse of the same transfer ID and cleanup retry. | A mid-transfer disconnect and reconnect over direct and fallback routes. |
| Background work | PC process sample, simulated idle counts, cached tablet warm-up, local API profile. | Sustained use under load, cache growth, real battery cost and foreground interference. |

**Rendered coverage.** Windows Edge headless, isolated profiles, current Vite
fixtures. PC at 1440 × 900 and 960 × 640 covered Home, Assets, folder and
character views, artists, albums, Collections, work, calendar, Manga, Notes,
Transfer, More, Settings, trash, similarity review, card results and the
supplemented empty Archive. Viewer and Find were exercised at 1440 × 900.
Tablet previews at 800 × 1280 and 1280 × 800 covered populated Home, asset
folders and full list, Collections, Catalog, Notes, More and Transfer.
Offline Home was inspected in portrait. Early splash frames were discarded.
The Notes preview needed separate Vite caches after a development module
request failed. Local previews do not reproduce WebView timing, real touch,
Android system Back or native playback.

**Resources.** The existing Windows release binary dated December 8 had no
active session measurement port. It was left running. Across 31 samples over
30.58 seconds, its seven processes including WebView2 used about 0.29% of
whole-machine CPU. Summed private memory ranged from 702.4 to 702.8 MiB.
Window visibility and user activity were uncontrolled. This sample cannot
establish a leak, idle baseline or the performance of the current checkout.
The December 1 timing file contained no completed interaction samples. The
November 21 log predates the current design and was excluded as a baseline.

The simulated PC idle minute recorded zero React commits, with 12 character
status checks, 6 review checks, 4 capture checks and 1 backfill check.
The tablet shelf fixture recorded 120 status and release reads per simulated
hour without live signals and 12 with them. The warm-up fixture made 9,300
thumbnail calls for an empty cache and none for the fully cached pass.
A failed page resumed at item 4,000. These are counts under fixture conditions.

**Recovery boundaries.** The [migration guide](../operations/pc-migration.md)
separates managed files, external sources, device setup and server-owned data.
A local library copy alone does not demonstrate a full restore. No restore,
live file audit, library mutation, production sync or backup validation ran.

### Verification ledger

Windows, Node 26.10.0, Python 3.14.8. The tests below are existing focused
checks. The 374 passes exclude the failed wrapper and the API timing workload.

| Evidence | Result |
| --- | --- |
| PC raw performance suite | 24 passed with `LAKOMICS_PERF=1` and verbose Vitest output. The wrapper failed separately as described in A5. |
| PC interaction and recovery | 84 passed across eight suites. Another 78 passed across five navigation, import, privacy, work and reader suites. |
| Tablet performance and behavior | 12 performance checks, 104 sync and interaction checks and 56 privacy, reader, Back and review checks passed in jsdom. |
| Companion | 13 save-contract tests passed in `tests/api-save.test.mjs`. |
| Local API | Three transfer tests passed using temporary storage. The benchmark completed 33 cases (28 HTTP 200, five HTTP 304), 20 warm-ups and 200 timed runs per case on dataset version 2. |

The test environment warned about unavailable canvas or local storage APIs
in some jsdom runs and the API client emitted a deprecation warning. Timing
samples use local generated data with no network or production storage.
Raw logs, case results and preview captures are local to
`.tmp/experience-audit-20261212/` and excluded from source control.

**Remaining acceptance.** No Android device was attached through ADB. Linux,
a current instrumented Windows build, sustained GPU and battery use, live
cross-device consistency, full accessibility testing and an isolated restore
exercise remain open. The maintenance pass focused on reproducible measurement
and preview failures. It did not establish unused features or app-wide code
duplication. Review was inline.

## Follow-up on 2026-12-12

**A1 and A2 were corrected in the PC working tree.** The running Windows
release was left intact. A3 was investigated on a Galaxy Tab. A4–A7 remain
open. No Android release, server change, installation or deployment was made.

### PC fixes and evidence

- **A1 · Home.** The right column scrolls when the content exceeds its height.
  The calendar stays in place. The selected-day section keeps its natural
  height up to the existing cap. With six attention rows at 960 × 640, the
  day slot went from 8 to 80 px. The same wheel input moved the right column
  by 191 px and brought the full quick memo into view at y = 552–628. Enter
  from the selected date and Tab through the controls reached both visible
  memo fields. At 1440 × 900 the right column still fit without scrolling.
  Evidence comes from rendered Edge previews at the same sizes as the initial
  observations.
- **A2 · Sync status.** Consumers on the same gateway and library now share the
  read scheduled by a single burst of events. A later change can still request
  new data while a previous read is running. A delayed earlier reply did not
  overwrite the newer state in the focused regression test.

| One simulated native notification | Prior local reads | Current local reads |
| --- | ---: | ---: |
| Asset change | 6 | 1 |
| Album change | 2 | 1 |
| Classification change | 2 | 1 |
| Catalog bookmark change | 0 | 0 |

The count uses the same event scenario in the desktop performance suite before
and after the edit. A regression check now guards the single Asset read.
TypeScript passed with no emit. All 18 selected tests passed across the PC
performance, sync, Home and status suites. The existing report wrapper was
bypassed using raw Vitest output. No Windows latency reduction was measured.
Review was inline. The December 8 running binary does not contain these edits.

### Galaxy Tab observation

The tablet became available after the first pass. The installed 0.9.177
(build 314) ran in portrait on a Galaxy Tab S11, 1600 × 2560, unplugged,
with the existing cache. The device was at 41% when checked. The app was
returned to Home after navigation. No library item was edited or deleted.

- **Launch.** One Android cold process launch reported 320 ms in
  `am start -W` TotalTime. This measures activity startup. It does not
  establish when Home images finished loading. The first five seconds
  included 4 janky frames among 147 app frames.
- **Assets.** The All Assets list showed 11,101 items. Three repeat openings
  from the folder root produced 3 janky frames among 682 app frames. One
  separate upward swipe produced 1 among 258. These are Android `gfxinfo`
  deltas. WebView rendering and image readiness require additional evidence.
- **Visual transition.** The time between the first large visible change and
  a nearly settled gallery was 533, 533 and 531 ms on the host video stream.
  These descriptive values include recording and transport variability.
  A preliminary capture timed out and was excluded. All three usable samples
  were revisits. Neither cold thumbnail cost nor a network round trip can be
  inferred from this interval.

The capture streamed 480 × 768 frames through ADB. The host sampled the
central gallery as a 40 × 64 grayscale grid, excluding header and navigation
rows. The interval starts when mean absolute luminance difference from the
initial frame exceeds 5 and ends when the difference from the final frame
falls to 5 or less on a 0–255 scale. Only aggregate values were retained.
The timestamps reflect host frame arrival, not device presentation.

**Interpretation.** The [tablet gallery](../../_tools/app/mobile-client/Gallery.tsx#L129)
uses the [shared entrance animation](../../_tools/app/src/shared/motion/useFirstAppearance.ts#L45).
In an isolated tablet preview, all ten visible image elements had completed
loading at the 498 ms observation. Seven tiles had opacity above 0.95 then,
and all ten exceeded it at 579 ms. With reduced motion in the separate
preview, no such animations ran. Device motion preferences were untouched.
This suggests a visible contribution from the entrance animation. It does
not assign the measured tablet interval to one cause. Neither the animation
nor the API was changed. A matched on-device comparison of thumbnail readiness,
date navigation readiness and motion remains necessary to attribute A3.

The ignored local audit directory contains the before and after PC logs,
preview captures, Android frame counts and aggregate transition samples.

## Gallery and workflow results

This second round on 2026-12-12 addressed A3 on the tablet client, A4 on PC,
and A5–A7 in development tools. Two more issues appeared when following the
same gallery beyond its first screen. All changes are local. The installed
apps and Cloud API remain unchanged.

### Returning to All Assets

The tablet now checks the list version before requesting a first page and
month index for a cached view. A matching page can reuse the loaded ranges
and index. A missing index or changed time zone offset requests a new index.
A changed version reloads the page and index. First visits and forced
refreshes still start both together. The first visit keeps the entrance
animation. A verified return keeps the screen transition and skips the
additional animation on each tile.

| Observed behavior | Earlier | Current |
| --- | --- | --- |
| A3 · Return with unchanged data | Version check plus first page and index | Version check only |
| A3 · Ten visible tiles ready on return, three samples | 733, 725, 736 ms | 184, 175, 174 ms |
| A8 · Requests for the same next 40 items across opening and scrolling | 2 | 1 |
| A9 · Leave at 5,220 px, go back to the root, reopen at the same width | 5,334 px | 5,220 px |

**Method.** Windows Edge headless, tablet demo at 674 × 1078 CSS pixels,
120 synthetic items, normal motion, warm return from the folder root.
The comparison loaded the original tablet App and Gallery from `252750f0`
in memory and then used the working tree. Each run included an initial
entry followed by three returns. The interval starts on the All Assets
click and ends at the first animation frame with all ten in-view images
loaded and each tile above 0.95 opacity. The median moved from 733 to 175 ms.
The first entry remained close to 590 ms in both runs. The demo simulates
transport delay. Local tile opacity and image readiness cannot measure
screen presentation, device network time or a real cold start.

**A8 · Duplicate page.** The cursor prefetch started on entry, was discarded
when the month index arrived, then ran again at a scroll offset of 2,610 px.
Speculative work now waits for the optional index. A scroll can still request
data immediately. Tests cover manual pagination without an index, a jump to
another month, a cached return and a changed library.

**A9 · Lost reading position.** After six 870 px scrolls, the gallery restored
the offset against a provisional 600 px layout and adjusted it again at the
measured width of 616 px. Restoration now uses the measured layout. The final
before-leaving and after-return screenshots have identical SHA-256 hashes.
This check covers the same orientation and content.

The original month-index query still has a cost on first access. A separate
local probe with 9,200 synthetic rows, three warm-ups and 15 samples measured
a median of 100.6 ms. Obtaining the 9,016 matching IDs and dates alone took
roughly 70–79 ms. Avoiding redundant requests on the client preserves the
server's ordering and visibility rules. Cold date navigation on the tablet
still needs independent timing.

### Daily tasks and PC tools

| Task | Steps and outcome | Decision |
| --- | --- | --- |
| PC folder selection | One click on Games issued one direct content request for up to 100 items and one cover request for each of two different child folders. | Keep the three distinct reads. Measure folders missing many covers before considering a batch read. |
| PC viewer | Double-click item 13, press Right three times in quick succession, then Escape. All 117 sampled animation frames during navigation had a loaded, visible media image element. Focus returned to the grid at 750 px. | No blank element was reproduced. The check cannot detect every compositor frame or measure original-file decode on a native disk. |
| A4 · Work memo | The existing 38-character memo wrapped to two lines at both 1440 × 900 and 960 × 640. Adding two lines expanded it from 45 to 90 px without horizontal overflow. | The editor grows to ten lines and allows scrolling. The close-during-save test now sends a multiline edit. The tablet already supports multiline memos. |
| A5 · PC report | Both Home scenarios now appear in the normal report. It emitted 33 measurements including 406 thumbnail mounts, 137 distinct URLs and zero unversioned mounts in the scroll test. | Report thumbnail retention as unavailable when Home contains no image. Mount counts alone cannot establish duplicate downloads. |
| A6 · Archive | Open Archive from Home at 1440 × 900 or use the new direct preview at 960 × 640. Both showed the empty folder prompt. | The preview supplies empty roots and tags. Real external storage remains untested. |
| A7 · Similarity | Open More, choose similarity review, then choose Keep both once per pair. The next pair appeared automatically. Both counts moved from 2 to 1 to 0. | Keep one decision per pair. Only the synthetic queue changes. |
| Transfer failure | In the failed-send fixture, Home → Details exposed the original item, failure reason and Retry control without picking a file again. | The preview stops at the recovery control. Live redelivery and acknowledgement remain unverified. |
| Notes | The existing ten-character scenario caused two saves, corresponding to the first edit and the final state. | Retain both saves. Mocked save responses cannot establish durable cross-device storage. |

### Verification and limits

- PC and tablet TypeScript checks passed. The PC viewer, stable image and work
  memo suites passed 83 tests. The report parser passed 3 tests and the
  standard performance runner completed with a zero exit code.
- Tablet runs passed 204 gallery, app, viewer and thumbnail tests, 129 tests
  after the pagination change and 18 after the return-position change.
  These runs overlap. The regression for the initial width failed before
  the fix and passed after it. Changes were reviewed inline.
- Local evidence includes `revisit-original.log`, `daily.log`, `cursor-trace.log`,
  `final-gallery.log`, `folder-reads.log`, `pc-after-tools.json` and the
  comparison gallery in `.tmp/experience-audit-20261212/`.
- The active Windows release was built on December 8 and the tablet still
  reported 0.9.177 (314). Neither contains this round. Native comparison
  requires current builds. The next device pass should separate first visible
  tiles, usable date navigation and motion completion, then verify a return
  after scrolling in the same orientation. Linux, sustained load, external
  drives, live capture, transfer, sync and a full restore remain open.

### PC follow-up from release testing

- **A10 · Find.** With Ctrl+Q and the query 마, the matched syllable in
  마음에 들어요 had the same cream color as the selected row. It now uses
  the row's dark text color and an underline. Pointer and arrow-key selection
  were checked in the desktop preview.
- **A11 · Work title bar.** On return from a game, a captured frame exposed
  the Top Deck between two frames of the black viewer bar. The viewer and
  navigation now share one background snapshot. Only the sidebar toggle
  needs independent pane snapshots. Opening and returning by Back or Escape
  no longer showed the stray menu frame in the sampled Edge previews at
  1344 × 840 and 1440 × 900. Reduced motion was also checked at 1344 × 840.
- **A12 · Cover.** Showing the same generated artwork on the shelf and in the
  viewer isolated a double image during shrink. The detailed cover now stays
  through the first 240 ms of the existing 340 ms move, then blends into the
  card over the remaining 100 ms. The local comparison is
  `.tmp/experience-audit-20261212/collection-return.png`.

These visual corrections followed the Windows release build. They have not
been tested in a rebuilt native app.
