# Native UI plan for Lakomics, starting on PC

**Windows pilot · 2026-12-15 · [Backlog](lakomics-backlog.md#native-ui-001)**

This record preserves the pilot decision and measurements. For current PC development, follow the [client selection rules](../../AGENTS.md#repository-map-and-compatibility) and [gallery guide](../../_tools/app/scripts/perf/gallery/README.md). [ADR 0040](../adr/0040-rust-slint-primary-pc.md) selected Rust/Slint as the primary PC client on 2026-12-20. The adoption questions below record the earlier evaluation. Android migration and deployment remain separate decisions.

**Decision on 2026-12-15.** Develop the native gallery and viewer on PC first.
Start with Windows on the main PC, then check Linux. Leave the Galaxy Tab app in place
until the desktop trial has demonstrated a benefit. Keep the shared UI goal.

The first question is whether scrolling through a large gallery, opening an
original and returning to the same spot feels smoother on the PC without losing
any of the current controls. The first deliverable is a reproducible Windows
baseline and the matching interaction sequence for the Rust prototype.

At that checkpoint [ADR 0017](../adr/0017-tauri-desktop-with-a-small-rust-core.md) governed the shipping desktop. The Slint experiment left production adoption, migration and rollout open.

## Windows pilot results

The [Windows trial](../../_tools/app/scripts/perf/gallery/README.md) on 2026-12-15
used PC sources at `0538c4cc` plus the local trial files. The first measurement
with 28 repeated image pairs has been superseded. Both hosts now read the same
1,008 distinct synthetic JPEGs and 1,008 distinct thumbnails from disk. SHA-256
checks confirmed uniqueness within each set. The fixture covers seven sizes,
six columns and 36 dates at 1280 × 800 logical pixels and 150% display scaling.

### Private memory in MiB

The sampler ran the Rust release build first, then the WebView2 preview.
Each host stayed open for three passes. Every 250 ms the sampler summed private
bytes for the trial process and its descendants. It recorded 190 samples of
one Rust process and 198 samples of seven processes for Wry and WebView2.
The Node server and unrelated applications were excluded.

| Phase | React in WebView2 | Rust with Slint 1.19.1 and FemtoVG |
| --- | ---: | ---: |
| First 2.5 seconds after thumbnail readiness, median | 416.18 | 164.81 |
| Viewer peaks in pass order | 1,245.34 / 1,293.49 / 1,340.29 | 388.00 / 392.42 / 392.77 |
| Median of the three peaks | 1,293.49 | 392.42 |
| First 2.5 seconds after closing, median in each pass | 1,228.99 / 1,257.04 / 1,321.83 | 294.14 / 291.58 / 287.91 |
| Final six seconds at the top, median | 878.64 | 293.07 |
| Last sample | 787.55 | 293.07 |

Both hosts reached their highest sampled value in the third viewer pass.
The WebView2 reading fell during the final idle period. Rust stayed above its
initial level after the first pass and had similar readings on subsequent returns.
These are private allocations. Physical RAM use and GPU memory were not measured.
The browser preview includes a wider app shell and its helper processes. The
native prototype contains only the gallery and viewer. This short comparison
cannot predict memory savings in the shipping app or establish a leak.

### Interaction checks

All six passes reached 36,000 pixels, scrolled back to 11,520, opened item 321,
zoomed, advanced to 322, zoomed again and returned with zero scroll drift.
The two originals measured 2800 × 2100 and 2160 × 2880. The separate native
input check also exercised dragging while zoomed. Both screenshots were inspected.

- The preview server delivered 1,008 distinct thumbnail IDs and six original
  IDs across the run. Five distinct preview IDs redirected to originals.
  The browser controls its own cache. Delivery counts do not count decodes.
- The native gallery kept up to four days of thumbnails in its model and
  decoded 1,680 thumbnails per pass, including revisits. The viewer decoded
  six originals per pass with adjacent preloading and released its image
  references on close. Renderer and allocator caches can outlive these references.
- Browser animation callbacks had an 8.4 ms p95 on all three passes. The 840
  steps paced by Slint took a median 7.016 s (6.990–7.018 s). Both clocks
  stop before confirmed presentation. PresentMon previously exited with code 1
  without supplying frame records. The cause remains unconfirmed.

### Mixed gallery follow-up on Windows

The [native check](../../_tools/app/scripts/perf/gallery/README.md#try-the-mixed-gallery)
ran on 2026-12-15 after the private memory comparison. The table above covers
the earlier image workload. It does not include video decoding or title edits.

| Action | Observed in the isolated Rust release build |
| --- | --- |
| Open an image next to a masked tile | The third tile had no thumbnail or prefetched original. Its viewer hid the title and media. Global privacy cleared the gallery and viewer image models during loading. Turning privacy off restored the open photo and kept the third tile hidden. |
| Play the fifth tile | FFmpeg delivered a muted 1280 × 720 H.264 clip at a nominal 24 fps. The frame counter stopped during pause, resumed and crossed the 96-frame loop boundary. Privacy cleared the video frame. Reopening and switching to a photo succeeded. |
| Refresh while zoomed in and while composing a title | The active item, 125% zoom and draft survived. The Slint text field accepted Korean composition events. Saving kept the manual title through another refresh. Escape canceled the next edit without closing the viewer. Titles live only for this session. |
| Repeat the image checks | The drag and zoom check passed. All three full image passes loaded 1,008 distinct thumbnails and returned to 11,520 pixels. |

Six native snapshots were inspected. The automated keyboard check replays
input at the Slint boundary. On 2026-12-15 the user confirmed Korean input in the Windows trial.

### Windows restore and observation checks

On 2026-12-15 the native window was minimized and restored three times using a
second test window for focus transfer. The private gallery retained its offset
and empty image models. The masked viewer stayed hidden. The video paused at
frame four and continued only after Space. The checks inspected the model at
the first restored render, then captured the three views for visual review.
This covers window minimization. System sleep and process suspension remain open.

A second fixture adds an optional soundtrack. Four seconds of non-silent PCM
decoded successfully. The audio device, audible playback and sync were not tested.

PresentMon 2.3.1 reported access denied when starting the trace session (exit 6).
No permissions changed. A separate [desktop sampling run](../../_tools/app/scripts/perf/gallery/README.md#sample-visible-scroll-steps)
read an opt-in step marker in each foreground window. Out of 840 steps per pass
it observed 421, 421 and 419 distinct step IDs for Rust and 423, 422 and 425
for WebView2. All passes reached 840. The reader skips intermediate states
and the marker can update independently of image readiness. These counts
cannot establish frame rate, dropped frames or a performance winner.

### Read-only library trial

With the owner's permission the [opt-in library session](../../_tools/app/scripts/perf/gallery/README.md#browse-a-local-library)
read 1,008 recent general-rated images across 86 local dates on 2026-12-15.
The gallery now uses the catalog dimensions and actual date groups. It starts
masked and disables edits. It reads the current title and eligibility by ID
on request. This first version needed a relaunch to update its list.

The hidden Windows check decoded all 1,008 thumbnails, opened and refreshed
three originals across the date range, retained each scroll offset and cleared
the image models on return to privacy mode. The main database, WAL and shared
memory files had unchanged sizes and modification times before and after.
The check displayed no library content and produced no screenshots. Native
visual inspection used synthetic content. The earlier memory comparison used
the generated gallery and does not measure this library session.

### Desktop gallery controls and paging

The second Windows trial on 2026-12-15 replaces the initial 1,008 item limit
with pages of up to 168 eligible images. Each page request applies the current
search, favorites filter and date order across the eligible catalog. A page
reflects the data at query time. Concurrent edits can shift the next boundary.
This version keeps the same general rating restriction and read-only contract.

Three hidden runs each decoded the first 168 thumbnails across 33 dates,
opened and refreshed three originals, loaded the next 168 records and returned.
Title search, seven favorites and ascending dates passed. The median time to
prepare the first page was 76 ms (75–155 ms). Page two took 33 ms (32–99 ms).
The check polls every 16 ms and excludes startup and screen presentation.
Database, WAL and shared memory file sizes and modification times stayed unchanged.

The [desktop check](../../_tools/app/scripts/perf/gallery/README.md#check-desktop-interactions)
used generated pictures for the context menu, thumbnail navigation, search,
combined filters, empty results, privacy, date retention at 960 × 600 and
saved size restore. A generated file exercised the drop handler. A physical
Explorer drop remains unverified. The Windows restore check passed with the
trial in the foreground. Starting in the background can block the initial
activation before the check reaches minimize. The three 1,008 image passes returned to
11,520 pixels. Scroll time was 6.996 s at the median (6.990–7.182 s).
These results use the renderer callback clock described above.

### Graphite Assets workspace

On 2026-12-15 the Windows trial took its next reference from the shipping
React Assets screen in local preview mode. Both renderers used the same
generated pictures at 1280 × 800. Visual review covered the index, title row,
selection, information dock, view menu and viewer. The [Graphite trial guide](../../_tools/app/scripts/perf/gallery/README.md#graphite-workspace)
lists controls and shortcuts. The trial stays separate from the shipping app.

- The desktop check exercised direct folder membership and descendants, the
  date scrubber, density, layout, aspect and sort controls, privacy in the
  dock, search, strip navigation and resize down to 960 × 600.
- The hidden library check found 34 eligible folders. The first folder's
  descendant count agreed with the returned page. All 168 thumbnails and
  three originals on page one passed, as did paging and search. The database
  and both WAL sidecars retained their sizes and modification times.
- Three passes over the same 1,008 generated pairs returned to 11,520 pixels.
  The median renderer-paced scroll time was 9.598 s with individual rounded
  clips and 7.011 s (6.997–7.056 s) after removing them. The preceding trial
  took 6.996 s. Keep square thumbnail corners until the renderer can match
  the PC treatment without the extra layers.
- The new window passed size restore. The foreground prerequisite for the
  separate minimize check failed before minimization. Recheck it with the
  trial active. Audible output and a real Explorer drop remain unverified.

### Mixed media in the PC gallery

The Windows pilot now lists prepared local videos alongside images. The
media switch and view menu combine video duration, aspect and sort order.
The optional NSFW filter limits the gallery, folders, artist and album
indices and related media to general-rated images. It starts off. Home's
saved-image calendar retains its image scope. Video tiles play muted on
hover and use the shared player in the viewer. Seeking from a tile and
retrying media preparation remain outside this step.

### Artists, albums and unfiled assets

The Windows trial adds two searchable indices and an unfiled gallery.
Artist and album cards share the sidebar's selection. Back returns from a
gallery to its filtered index. The artist feature follows list order and
shows the first and last eligible save dates. Daily recommendations, the
main artist threshold, pin editing and classification actions remain open.
The results below used the earlier general-rated image scope.

On 2026-12-15 the bundled SQLite engine repeatedly scanned excluded assets
when listing artists through the scope view. The index now gathers excluded
IDs once and applies the known artist rules from migration 0111. The detail
gallery still reads the view. Two runs per query against the same Windows
catalog returned the same 2,444 cover candidates in the same order with
matching group IDs, labels, accounts and counts. Query time went from
5.091 and 5.410 seconds to 0.313 seconds in both runs. SQLite VM steps
fell from 307,332,684 to 4,880,979. These measurements cover the read-only
query. Display timing remains unverified.

The hidden Windows check loaded 1,730 artists and two albums. The first
gallery in each index matched its count up to the page limit. No eligible
unfiled images were present. The generated desktop check covered a populated
unfiled gallery, artist search and return, privacy and direct album membership.

### Gallery selection and date grouping

The standalone Windows gallery distinguishes the focused image from checked
images. A plain click sets the anchor. Ctrl, Shift, Space and the arrow keys
follow the PC selection gestures. Select all applies to the loaded page.
The trial offers a read-only viewer for the checked items. It keeps the
selection and scroll position when closed. Folder moves, assignments and
deletion remain outside the trial.

Masonry and equal-height layouts now fit adjacent dates on one row when
space allows. Each heading keeps its own date and item range. The desktop
check clicks into the second group in both layouts and verifies the selected
image. It also checks a nonconsecutive selection containing a masked item.

On 2026-12-15 both Windows executables loaded all 1,008 thumbnails and
returned to 11,520 pixels on all three passes over the same fixture. The
new build took 9.548 seconds at the median (9.548–9.603) for the scroll
phase. The preceding artist and album build took 10.881 seconds
(10.877–10.908) in the same session. These timings use the renderer clock.
The hidden library check also covered 168 images across 33 dates.

### Information dock and search

The Windows trial loads post details, folder paths and the linked artist's
eligible image count when the information dock is open. The artist button
opens that artist by ID. The source button copies a web address without
opening a browser. Changing selection or hiding the gallery clears old details.

Ctrl+Q searches folders, artists, albums and menu destinations in Assets.
The asset search row applies the query to all eligible images across pages.
Ctrl+F filters the current list. F8 dismisses the search and masks the gallery.

The hidden Windows library check loaded the first item's details and compared
an artist result with the gallery count. The generated gallery exercises
Korean composition, keyboard selection, copying to a private test clipboard,
artist navigation and masking. System clipboard integration and physical
keyboard input in the new search field still need interactive verification.

### Same-post images and automatic tags

The Windows inspector groups eligible images by the numeric status ID of
HTTPS posts on x.com and twitter.com. It shows the current image among the
thumbnails. Opening one temporarily limits the viewer to that post in
collection order. Closing it restores the page, focus and checked items.

Select a displayed tag to filter the current gallery or search for it in
Ctrl+Q. Include and exclude up to eight exact tag keys across pages. The
inspector, search counts and gallery use the same visible tags, including
manual additions and removals. Inferred character tags require at least
85% confidence and no confirmed identity. General labels use the shared PC
dictionary. Character names retain their original qualifiers in this trial.

Windows checks opened a second original from a real post in a hidden window
and compared a tag count with the filtered page. Generated media covered
filter combinations, navigation outside a one-image result, privacy and
restoration of checked items.

### Asset management in the native PC pilot

As of 2026-12-16 the native gallery and viewer request successive batches
of 168 items from the last sort key. Extending the list keeps the current
selection, scroll anchor, viewer session and decoded images near the
viewport. The interactive pilot saves view preferences on close, excluding
searches, privacy and rating filters.

Use Ctrl+Q to find a folder or the arrows to expand and fold branches.
The tree honors custom icons and colors. Registered series use a group
icon by default in the tree and on the shelf. The gallery shows
immediate subfolders and a parent link. The information dock links to
folder paths and can summarize the checked set. A context menu targets
the checked set only when opened on a checked item. Opening information
on a different item preserves the set.

The optional `--edit-assets` switch enables confirmed changes to album
membership, likes, folder assignment, character and artist assignments
and trash. It also enables sibling sorting in the tree and shelf, and
editing the source creator's name, handle and URL in the information dock.
Folder and album menus support creation, renaming, relocation, appearance
and deletion. Folders also support pins and container conversion. Users can
drag a selection to replace folder assignments or add album membership.
A separate file drop offers preview or confirmed desktop ingestion.
Sorting and pinning update the library's picker display settings. The original desktop
app can republish a different order from its local preferences.
The pilot uses the existing desktop library lease and mutation
paths. Choosing characters can move the files into the first character’s
series. Keep generated edit checks separate from the active library.
The ordinary library launch and the live catalog check remain read-only
for assets.

### Home calendar and saved days

The Windows pilot links Home and Assets through a saved day. The calendar
uses six Sunday-first weeks and eight levels of saved-image activity. Its
agenda includes days with releases, holidays, draft notes and sample
charges. Expand the saved count in the day panel for the monthly total
and up to nine previews. Ctrl+Q finds saved dates in Korean and ISO date
notation.

Counts and galleries share the same local date and eligibility rules. As
of 2026-12-16 the PC image gallery includes all model ratings and unrated
images. The library opens visible. F8 still toggles privacy and explicit search filters still apply.
Opening a preview resolves the image by ID in the freshly loaded page.
Closing the viewer returns to that date's gallery, then Back restores the
calendar selection. Privacy clears the calendar and preview models.
Dated holiday entries follow the existing 2026 and 2027 PC tables.

### Home release calendar

Home displays local cover thumbnails in both views. The grid shows an
overflow count and the agenda expands the rows, including dates with no
saved images. The scrollable day panel
lists all releases on that date. A work opens its other dated releases by
collection ID. The sidebar offers period and type filters. Searching by
title or volume in Ctrl+Q opens the corresponding date. Privacy discards
the release list and the underlying Home snapshot.

The Windows pilot reads local watched Kakao volumes beyond the owned
count and exact dates through today for collection games and films.
It cannot establish the active server account's wishlist from the local
catalog. No read receipts or catalog changes are sent.

The sidebar separates scratch drafts from account notes. The day panel
offers a collapsible ledger with monthly totals, daily records, active
subscriptions and amount masking. The optional `home-account` build uses
the desktop credential backend on explicit requests. With `--edit-memos`,
choosing 원본 편집 or opening 메모 requests the desktop writer lease without
starting catalog maintenance. Sync requires separate approval of the
configured origin. Home and Notes omit secret and concealed notes.

The sidebar opens a searchable Notes workspace with labels, pinning, tasks,
archive and trash recovery. The ledger supports monthly income and expenses,
charge confirmation and subscription changes including trials, price history
and cancellation. Home and Notes share the encrypted store. The generated
desktop check uses a separate temporary vault. Conflict resolution and
secret notes still require the original client.

The user approves the configured server before loading album pages. Windows also accepts HTTP
for shared IPv4 addresses routed through the Tailscale adapter with no
configured proxy environment variables. Reading daily pack
state can change server records and stays outside this read-only integration.

Local attention counts open browsable review queues. Original queue
decisions, server-only pending jobs and the separate recognition cache are
not connected. Today's Pick uses the installed weekly manga catalog,
bookmarks, cached cover images and local videos. Reading online manga and
playing from external archive roots remain outside the pilot.

### Collection grid and work details

The read-only Windows browser opens the game shelf first. The sidebar
lists games, manga, films and the combined view, with a shortcut to the
release calendar. The view menu groups game cases by device, sorts by
recent edit or title and adjusts the number of items per row. It fetches
covers for visible rows and one row on either side. Matching covers stay
available when the order changes.
Details show the public overview, credits, available metadata and local
release dates. The cover can be enlarged, zoomed and panned. A dated entry
returns to Home. Search and individual release schedules can open a work
directly by its collection ID.

The browser accepts local collection artwork at managed paths. Where no
artwork is selected, it can use the first eligible volume front or an asset
thumbnail subject to the existing gallery eligibility check. It never
opens external source paths or requests remote artwork. Editing, AV,
personal notes, full manga shelves and Showcase remain outside the pilot.

### Graphite screen comparison

Compare the [Windows pilot](../../_tools/app/scripts/perf/gallery/README.md#graphite-workspace)
with the desktop preview at the same logical window sizes. Both the index
and day panel now follow the PC row and toolbar dimensions. The month grid
shows release titles where space allows. Opening a work from the grid
keeps adjacent covers below the full work view and puts the facts in a
separate scrolling panel. The stage displays the selected local hero or
film backdrop when available and otherwise uses a small blurred cover.
Only the active book or game case turns. A worker projects its front
and side from the cover and the requested horizontal angle, up to 58
degrees in either direction. The shelf uses static images. The front
opens separately for inspection, and film posters stay flat. The lower
strip navigates adjacent works, including for manga. A volume shelf,
back artwork and opening the case remain outside this trial.

### Lite View and Lite Play comparison on Windows

On 2026-12-16 the Rust pilot at `d3c3d389` and byte-identical copies of the
local Lite releases opened the same generated files in 1920 × 1200 client
areas at 150% scaling. The release SHA-256 prefixes were `01f06db80b547750`
(pilot), `88038c51e4f2c68f` (Lite View) and `ef27420e733c26fa` (Lite Play).
The gallery stayed open. Four runs per path alternated which viewer went
first. The smaller Lite View cache was a separate four-run follow-up.

| Path | First display | Next image median / p95 | Combined private memory | Increase over gallery |
| --- | ---: | ---: | ---: | ---: |
| Pilot image viewer | 44 ms | 25.4 / 29.5 ms | 411 MiB | 231 MiB |
| Lite View, 512 MiB, 4 ahead / 2 behind | 292 ms | 10.7 / 15.5 ms | 814 MiB | 637 MiB |
| Lite View, 128 MiB, 2 ahead / 1 behind | 294 ms | 11.0 / 15.5 ms | 432 MiB | 255 MiB |
| Pilot video with FFmpeg | 113 ms | — | 296 MiB | 118 MiB |
| Lite Play with libmpv | 734 ms | — | 384 MiB | 207 MiB |

First display runs from Enter in the pilot or process launch for Lite until
a center pixel identifies the original image or video. The JPEG marker is
absent from the preview. Next-image times pool 13 Right presses per run
spaced 320 ms apart over a set of 20 JPEGs at 2400 × 3200. Other figures
are run medians. Private bytes include the gallery and helper processes at
the end of navigation or playback. Each increase uses that run's baseline.
These measurements exclude GPU allocations and do not establish input
latency at the physical display. Pixel sampling ran about every 8 ms,
so small differences fall below measurement resolution. The Windows file
cache was not flushed between runs.

The silent H.264 source was 1080p24. The pilot converted to 720p24. Lite Play
had hardware decoding and high quality output enabled. Both showed about
24 marker changes per second over four seconds. During playback, the pilot
with FFmpeg used about 0.65 CPU seconds per second and Lite Play alone
about 0.01. The CPU sample excludes GPU work and has limited timer precision.

A separate test sent the target path to an existing Lite window after
playing or viewing another file. With four handoffs of the same target,
Lite View at 128 MiB took 41, 33, 9 and 9 ms. Lite Play took 351, 74, 91
and 75 ms. Later handoffs can benefit from caching. Reusing a window
also retains its process memory. With the standalone window closed, the
gallery returned to about 176 MiB. After closing the pilot image viewer,
private memory was still 322 MiB at 800 ms, with 170 MiB in the working
set. This short sample cannot determine long-term retention.

### First shared Lite build on Windows

The [pilot and standalone applications](../../_tools/app/scripts/perf/gallery/README.md#shared-lite-engines)
now build from the same image loader and libmpv bindings. Lakomics owns the
order and access checks. The library query remains restricted to eligible
images. Windows users can preview a local MP4, WebM or MKV by dropping it
into the unlocked gallery. This does not import the file or enumerate its
folder. The standalone apps keep their own controls and display backends.

The integrated release at `8881080e` (SHA-256 prefix `08bb869bfc1175dc`) ran the same files and marker
probe as the comparison above. Four completed runs per medium used the
same client size, warm file caches and 320 ms interval. An interrupted
sample or focus pause was discarded. The baseline is from the earlier
four runs. No external viewer or FFmpeg child ran during playback.

| Integrated path | First display | Next image median / p95 | Private memory | After closing |
| --- | ---: | ---: | ---: | ---: |
| Image, 128 MiB cache | 60 ms | 19.9 / 24.3 ms | 423 MiB | 335 MiB |
| Video, in-process libmpv | 295 ms | — | 281 MiB | 204 MiB |

Image navigation changed by less than the probe's sampling interval.
Opening the first original took longer. Private memory after 13 steps
was 12 MiB higher than the earlier internal viewer. The 128 MiB budget
applies to decoded originals only.

The embedded surface uses CPU pixels with a 1280 px long edge. Rendering
in the Slint window differs from the standalone GPU output. The embedded
path showed 23.85 marker changes per second and used 0.63 CPU seconds per
second including the gallery. In a separate two-run test, copying hardware
decoded frames back to the CPU took about 482 ms to open and 365 MiB while
playing. That build used software decoding and a CPU output surface.

### Direct GPU output on Windows

The [Windows pilot](../../_tools/app/scripts/perf/gallery/README.md#shared-lite-engines)
now presents a borrowed OpenGL texture in the Slint window. The long edge
remains 1280 px. Decoding still runs on the CPU. The standalone Lite Play
window continues to use its own output and decoding settings.

A diagnostic trace of the first OpenGL attempt showed a 215 ms wait
between video configuration and a missed render deadline. Waiting for
display dimensions before accepting the first frame delayed playback.
The renderer now accepts the first frame immediately, holding a provisional
texture off screen until the display size arrives or another frame is ready.
The photo loader converts ordinary YCbCr JPEGs
directly into the final RGBA buffer. A 2400 × 3200 JPEG produced identical
bytes in both loaders. An intermediate RGB upload path slowed navigation
and was discarded.

On a GeForce RTX 5070 Ti, we compared the previous integrated build
(`08bb869bfc1175dc`) with the direct photo path (`e513a73ea7ab4600`)
and the final video path (`e5652cd0e1b4e37a`, commit `f343ecd1`).
The last change affected only first-frame presentation of video. Each
result uses three completed runs with the same 1920 × 1200 client and
marker probe described above. Interrupted playback was excluded. One
interrupted OpenGL run first displayed at 192 ms. Baseline and final
runs were collected separately in this session. Next-image timings
pool 39 steps per build. Private memory excludes GPU allocations.

| Path | First display | Next median / p95 | Private memory | After closing |
| --- | ---: | ---: | ---: | ---: |
| Previous photo | 62.5 ms | 20.8 / 25.4 ms | 420 MiB | 332 MiB |
| Direct RGBA photo | 46.2 ms | 22.5 / 33.2 ms | 424 MiB | 335 MiB |
| Previous video | 297 ms | — | 283 MiB | 205 MiB |
| OpenGL video | 124 ms | — | 339 MiB | 264 MiB |

The three OpenGL first displays took 117, 144 and 124 ms. The video
marker changed 23.99 times per second compared with 23.96 before.
CPU time fell from 0.457 to 0.312 seconds per second including the
gallery. CPU time varied across runs. Video private bytes increased
both during playback and 800 ms after closing. The working set during
playback fell from 224 to 202 MiB. The next photo median changed by
less than one sampling interval, but the slower steps warrant tracking.

### Hardware decoding and closing the Windows viewer

Both builds ran on the same RTX 5070 Ti
at 1920 × 1200 and 150% scaling. Each build opened a generated 24 fps
clip three times for H.264 or twice for HEVC in one process per clip.
A visible marker timed Enter to first video and Escape to gallery.
CPU time includes the gallery. The marker changed about 24 times per
second in each run. The preview texture remained 1280 × 720.

| Clip and build | First open | Median close | Median CPU seconds per second | Private MiB after final close (0.8 s / 3 s) | Working set MiB at 3 s |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1080p H.264, previous | 120 ms | 225 ms | 0.273 | 321 / 302 | 152 |
| 1080p H.264, current CPU decode | 163 ms | 15 ms | 0.233 | 213 / 180 | 152 |
| 4K HEVC, previous | 263 ms | 227 ms | 0.699 | 444 / 444 | 223 |
| 4K HEVC, current D3D11VA copy | 385 ms | 48 ms | 0.386 | 398 / 313 | 248 |

Private bytes started near 180 MiB. After HEVC playback the process
retained about 134 MiB above that starting point and its working set
exceeded the previous build by 25 MiB. GPU memory was not measured
separately. Reopening HEVC took 289 ms versus 130 ms
previously. This small sample compares complete builds, including the
change to bilinear scaling. Check fine detail on real footage before
adopting that quality setting in the installed client.

That build kept H.264 on CPU decode because forced hardware decoding
added startup cost in the initial trials. HEVC, VP9 and AV1 requested
D3D11VA copy. Only HEVC was measured in this group. NVDEC remains an
option for comparing direct NVIDIA interop.

### 4K HEVC playback on Windows

On 2026-12-16, the PC pilot returned to D3D11VA copy for HEVC, VP9
and AV1 to limit memory use during playback. H.264 stays on the CPU.
The NVDEC copy policy measured below is available with
`--video-decoder nvdec-copy`. Standalone Lite Play is unchanged.

The Windows trial used a generated 3840 × 2160 HEVC Main 8-bit clip at
24 fps on an RTX 5070 Ti. The window was 1920 × 1200 at 150% scaling.
Both builds used the same 1280 × 720 OpenGL output and bundled DLL.
Each build ran in three fresh processes with three opens per process.
Medians use complete runs with the expected decoder and visible marker.
The marker changed 23.8 to 24.2 times per second. The first display
starts at Enter and ends with the first visible video marker.

| Measurement | Default D3D11VA copy | Optional NVDEC copy |
| --- | ---: | ---: |
| First open | 290 ms | 181 ms |
| Reopen | 260 ms | 155 ms |
| Escape to gallery | 48 ms | 57 ms |
| Process CPU seconds per second | 0.344 | 0.273 |
| Playing, working set / private MiB | 440 / 602 | 445 / 1189 |
| 0.8 s after close, working set / private MiB | 262 / 391 | 174 / 448 |
| 3 s after last close, working set / private MiB | 263 / 380 | 176 / 428 |

In a longer observation of two processes per build, the working set
and private bytes at four seconds were 246 / 306 MiB with D3D11VA copy
and 166 / 196 MiB with NVDEC copy. By twelve seconds D3D11VA copy reached
150 / 189 MiB and NVDEC copy held at 166 / 196 MiB. NVDEC copy improved
opening time and early RAM recovery. Committed memory rises during
playback and can take several seconds to fall. One close took 158 ms.
The default favors lower commit pressure during playback. GPU memory,
other adapters, VP9, AV1 and HDR remain unmeasured.

**Keep the trial on Windows.** Obtain a common presentation trace and check
the installed client separately. Linux and tablet verification remain open.

## If another request arrives during the trial

The trial can start without clearing the rest of the backlog. The following
rules apply to changes in the shipping app. The prototype has a separate scope.

| When a request arrives | Work in the shipping app | Carry forward |
| --- | --- | --- |
| A bug, lost state, incorrect results, privacy issue or blocked workflow | Fix it now in the affected client. Cover the reported action at the smallest useful level. | Keep the observable outcome and a representative input. |
| A new product rule, filter or sort order | Keep one owner. Use the current shared TypeScript module for both clients where appropriate. Keep server decisions on the server. | Capture the input, expected order or state and existing contract. Extract pure Rust only when it serves a real caller. |
| Expensive file, image or query work | Measure first. Improve the responsible layer, reusing desktop Rust where applicable. | Keep platform handles outside reusable logic when the change already touches that boundary. |
| A new screen or a usability correction | Deliver the PC design and supported tablet adaptation together. Reuse current components. | Preserve the user action, layout intent and accessibility behavior. |
| Optional framework cleanup or a large decorative rework | Defer speculative work whose only payoff depends on a future UI. Continue requested design work. | Reconsider at the next decision point. |

For example, if the viewer returns to the wrong photo after a filter change, fix
the current viewer first. Preserve the expected Asset ID and scroll position in
the relevant scenario. A native viewer must pass that scenario before it replaces
the current one. There is no need to port the entire filter system to fix it.

**Avoid maintaining two products.** Keep the production app moving while the
trial answers a fixed question.

- At the start, record the reference build, relevant uncommitted changes, one
  workflow, a primary metric, a minimum useful improvement, an effort limit and
  a review date in the [backlog item](lakomics-backlog.md#native-ui-001).
  Freeze the comparison scope. A new feature request stays with the current app.
- During the trial, link only relevant fixes to that item. Record the revision,
  expected behavior and platform still to verify. If a fix invalidates the
  comparison, document why and repeat only the affected measurements on both sides.
- At the effort limit or review date, whichever comes first, decide whether to
  proceed, pause for a specific missing result or stop. Do not expand a running
  trial. Before switching, compare with the latest shipping behavior and verify
  that its fixes survived. Revisit the decision if the current app closed the gap.

## What can actually be shared

The initial inspection on 2026-12-15 included uncommitted edits. Record the
revision that actually produced the measured PC build. An existing release
executable or the HEAD observed during planning cannot establish that match.

| Layer | Proposed boundary |
| --- | --- |
| Common behavior | Selection by stable ID, grouping, display rules, scroll anchors, viewer navigation, zoom math and thumbnail priorities. Preserve existing IDs, order, visibility and [Asset authority](../adr/0038-asset-lifecycle-authority.md). |
| Common presentation | Develop cards, selection marks, loading states, gallery rows and viewer controls on PC under [Graphite](../agents/graphite-workspace.md) and [shared design rules](../../DESIGN.md#12-foundation-pc-and-tablet). Keep pointer bindings, window handles and file paths out of the component interfaces. Reuse these components when the tablet trial begins. |
| Desktop integration | Reuse suitable Rust services behind narrow interfaces. Separate Tauri commands, windows, tray, local file access, drag out, keyboard and mouse bindings from shared behavior. Verify Windows and Linux separately. |
| Android integration | Retain Java services where useful. Adapt the existing [activity](../../android/src/com/lakomics/mobile/MainActivity.java), media access, secure settings, document and share entry points, system back, rotation and background recovery. Map gestures to shared actions. |
| Outside the first UI change | Keep sync, schemas, cloud API, extension, catalog login and transport, and pet window behavior intact. A native main screen can still coexist with specialized WebViews. |

Today the [PC gallery](../../_tools/app/src/assets/AssetGallery.tsx) and
[tablet gallery](../../_tools/app/mobile-client/Gallery.tsx) share presentation
and selection helpers. The [PC viewer](../../_tools/app/src/assets/AssetViewer.tsx)
and [tablet viewer](../../_tools/app/mobile-client/Viewer.tsx) depend on their
current hosts. Inventory these paths before extracting anything. Avoid making
the prototype depend on a running Tauri window or an Android JavaScript bridge.

## Phase 1. Windows development

1. **Record the current experience.** Use the PC gallery with date groups.
   Start with scroll frame time at the 95th percentile and record the number
   of frames over the display budget. Define a useful improvement before the
   comparison. Keep time to a sharp image and memory after return as safeguards.
   The [Windows recorder](../../_tools/app/scripts/perf/windows-session.mjs)
   attaches to a running WebView2 session. Verify an isolated test profile and
   library before launching a measurement build. Keep the user's session intact.
   Prepare a disposable
   library with synthetic or cleared media, stable IDs, mixed aspect ratios, dates,
   a masked item and a short video. Match the reported workload in list length,
   image dimensions and thumbnail availability. Cross the loading boundary.
   Record the fixture version, device, build, cache state and reference captures.
   If the bottleneck lies in a query, network wait or decode path shared by both
   designs, fix that first and reassess the need for a UI change.
2. **Check toolkit feasibility on PC.** Start with [Slint](https://slint.dev/faqs)
   and Rust. Verify window scaling, text rendering, Korean input, keyboard focus,
   wheel zoom and a playable video surface before investing in visual polish. Check the
   applicable license and distribution terms. Use [egui with eframe](https://github.com/emilk/egui/blob/main/crates/eframe/README.md)
   as a focused alternative if a required capability fails. Keep evidence of
   the blocker instead of building two complete pilots.
3. **Build one isolated journey.** Use a separate desktop executable
   and temporary storage. Keep the installed clients, real accounts,
   production library and sync untouched. Feed the same ordered records and
   media sizes to both renderers. Start with one gallery layout. Scroll across
   a page boundary, select a tile, open the viewer, zoom and pan, move to the
   next item, then return to the same position. Include video play, pause and
   resume. Use a local replay of a metadata refresh while the viewer is open.
4. **Compare and decide.** Run the same journey in both PC versions. Review the
   results below before expanding scope. A working demo establishes feasibility
   for this journey only. Record how much platform code and duplicated UI work
   the trial required, including any changes needed to keep up with a real fix.

## Phase 2. Linux desktop verification

Reuse the Windows components, fixture and interaction sequence. Check native
file access, display scaling, fonts, video playback and keyboard behavior on
Linux. Compare against the existing Linux client on the same machine. Keep any
unavailable checks open without blocking Windows development. Record a desktop
decision before starting the tablet port.

## Phase 3. Tablet reuse

Only after the PC trial justifies continuing, measure the existing Galaxy Tab
client and bring over the same gallery and viewer in a separate test package.
For [Slint on Android](https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/android/),
verify NativeActivity integration, lifecycle and media access first. Adapt the
portrait layout, touch targets and gestures. Test Korean composition, pinch zoom,
video and resume on the device. Keep the existing tablet client available.
If the port needs a second implementation of the gallery, revisit the sharing
strategy before extending it to other screens.

## Evidence for each phase

Use the [measurement rules](../agents/implementation.md#performance-work) and
[Windows](../../_tools/app/scripts/perf/README.md),
[Linux](../../_tools/app/scripts/native-check/README.md) and
[Android](../../android/tools/PERFORMANCE.md) kits where applicable. Existing
WebView counters can explain the current app. Measure presented frames with
the same system tool for both renderers. Do not compare browser animation
callbacks with native frame presentation or synthetic scrolling with wheel input.

- Compare release builds on the same device, with the same viewport, display
  scaling, refresh rate, power conditions, media quality and input sequence.
  Separate cold start, warm return and refresh. Repeat each matched scenario
  at least three times and report the median and range. Investigate noisy results.
- Measure time to usable tiles and a sharp viewer image, slow frames during
  scrolling, decoded images and outstanding requests, and memory after returning
  from the viewer. Count helper processes. Compare memory within each platform
  using the same measurement method. Measure battery separately if it drives the decision.
- Check the selected ID, ordering, masking on first paint and resume, stable
  thumbnails without flashes, return position and keyboard focus. On desktop
  try keyboard navigation, wheel zoom and context actions. On tablet try long
  press, pinch, swipe, rotation, system back, background return and Korean input.
  Verify that a harmless refresh keeps the visible item open.
- Keep one short result per device and scenario with both revisions, baseline,
  candidate, spread, remaining interaction gaps and the decision. Mark untested
  platforms explicitly. Browser tests cannot establish device performance.

## Decision and recovery

| Evidence | Next action |
| --- | --- |
| The current phase meets its goal beyond run variation without losing required behavior | Proceed to the next phase. A good Windows result supports Linux verification. Only device evidence can establish tablet reuse. |
| Evidence for the current phase is missing or an interaction fails | Keep the existing client. Record the gap and what would justify resuming that phase. Later platforms are outside the current decision. |
| Gains are negligible or the same fix improves the current app | Stop expanding the trial. Retain useful measurements, fixtures and independently valuable fixes. |
| Desktop and tablet evidence supports adoption | Propose a revision to ADR 0017 and estimate the rollout effort from the pilot, including platform code and ongoing fixes. |

If adopted, move the gallery and viewer together first. Follow with reusable
shelves and Home, then evaluate reader, editor and catalog workflows individually
against [client parity](../agents/feature-parity.md). Preserve PC-only functions.
Keep the current launch path available during each transition. Verify switching
back with disposable data before any rollout. A UI rollback must leave library
data, IDs, credentials and sync history intact. Any necessary change to data
ownership or storage needs its own migration and recovery decision.

Retire a previous screen only after both clients meet the current behavior,
recent fixes are reconciled, and the fallback has been exercised. Remove obsolete
rendering dependencies only when their last real consumer has moved.
