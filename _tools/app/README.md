# Lakomics

This guide covers the Tauri client retained for maintenance and compatibility, and the npm package. For the primary PC client, open the [Rust/Slint gallery guide](scripts/perf/gallery/README.md). The gallery uses a separate Cargo package and its own checks.

Lakomics is a local-first media library with Windows and Linux desktop implementations, built with React/TypeScript, Vite, Tauri 2, and Rust. It manages assets, classifications, albums, typed Works/Collections, and an independent Online Catalog.

The run instructions and workspace summary reflect the 2026-12-15 source tree. The earlier 2026-10-22 review covered `2e8db984`. See the [repository overview](../../README.md), [document map](../../docs/README.md), and [living backlog](../../docs/roadmap/lakomics-backlog.md) for other clients and remaining acceptance checks.

## Run and verify

Run npm in `_tools/app/` and direct Cargo commands in `_tools/app/src-tauri/`.
Run repository wrappers from the checkout root. Historical `app/` paths below
describe earlier checkouts.

The pinned baselines are Node.js 24.19.0, npm 12.0.2, and Rust 1.98.0.
The existing Windows setup uses Node.js 26.10.0 with npm 11.19.1. The engine
ranges also allow that combination and subsequent releases in those major lines.
Keep the pinned versions for reproducible dependency updates. Use the existing
lockfile for checks and report the actual runtime when investigating differences.
Windows uses WebView2 and Windows build prerequisites. Linux uses GTK 3 and
WebKitGTK 4.1; follow the [Linux setup guide](../../docs/operations/linux-desktop.md)
for distribution packages, system FFmpeg/ffprobe, filesystem requirements, and
platform verification limits. The Windows FFmpeg commands below apply only to Windows.
The repository pins the Node.js baseline in `../../.node-version`, the npm baseline in
`package.json`, and the Rust toolchain in `rust-toolchain.toml`.

Check the pinned Windows LGPL FFmpeg sidecars from the repository root. On a new installation, the same script without `-VerifyOnly` downloads and installs the pinned files when setup is in scope.

```powershell
pwsh -NoProfile -File scripts/fetch-ffmpeg-windows.ps1 -VerifyOnly
```

Do not infer a test library from an old machine path. Use only a disposable fixture/library explicitly placed in task scope. The active production-library boundary and separate write approval are defined in `../../AGENTS.md`.

Choose commands from [package.json](package.json) for the task. Use `npm.cmd` in PowerShell. Reserve `npm ci` for authorized setup. For checks, use the installed dependencies.

| Task in `_tools/app/` | Command |
| --- | --- |
| Desktop or tablet behavior | `npm test -- <desktop-test-path>` or `npm run mobile:test -- <tablet-test-path>` |
| Type check without a build | `node node_modules/typescript/bin/tsc --noEmit` or add `-p tsconfig.mobile.json` for tablet |
| Native development | `npm run tauri -- dev` starts Vite and the native app. Never start the debug executable directly. |
| Desktop frontend bundle | `npm run build` writes `dist/` |
| Desktop release when requested | `npm run tauri -- build` runs the frontend build and packages the desktop app |
| Tablet frontend for a requested APK | `npm run mobile:build` refreshes `android/assets/` before [native packaging](../../android/README.md) |

For a browser fixture use `npm run dev:preview` in a POSIX shell. On Windows see the [PowerShell preview instructions](../../docs/operations/windows-desktop.md#desktop-app). A fixture cannot verify native behavior.

For targeted Rust tests and the full project check use the [repository wrappers](../../docs/agents/implementation.md#project-health-commands). The package's `npm run check` runs both frontend test suites and builds the desktop frontend. It omits the native, server and collector suites.

## Current daily-use behavior

- The [Graphite workspace](../../docs/agents/graphite-workspace.md) opens on **Home**. The left sidebar holds global search, Home, Assets, Collections, Manga and Archive, with Notes, Transfer, status and More below the current index.
- On Home, select the month heading to jump to a year and month. Quick memo and the card pack share the left sidebar. The right panel shows the selected day, including a link to images saved that day, and 오늘의 픽 when privacy mode permits.
- Manga sources appear in the order 카탈로그, 소미, 로컬, 북마크. Bookmarks remember 전체, 카탈로그 or 소미. 전체 shows both sources side by side. A × before a Somi bookmark title marks a post known to be unavailable.
- The Asset browser supports waterfall and equal-height rows, image-only tiles and preview density. The 날짜 구분 switch groups chronological galleries by collection day, including the organizer and results below folder shelves. Like, random and description results keep their own order. See [the PC design reference](../../docs/agents/pc-design-reference.md) for navigation and the remembered information dock.
- Click to select one asset, Ctrl-click to toggle, Shift-click for a loaded range, and Ctrl+A to select only currently loaded assets. Escape clears selection; arrow keys move focus; Delete moves the selection to Trash.
- Double-click or press Enter to open the full-screen viewer. Left and Right move through the currently loaded order, and Escape closes the viewer.
- The information dock shows Asset metadata or a selection summary, supports classification changes, and remembers whether the user left it open.
- Drop files anywhere in an ordinary asset view. A concrete classification view adds that classification; All assets, Unsorted, Recent, and Favorites ingest into Unsorted. Incoming files are copied, and user source files are never moved or deleted.
- A completed media drop reports added, exact duplicate, similar-image review, and failure counts. Exact duplicates can open the existing asset. Similar images stay outside ordinary asset views until reviewed. Videos use exact duplicate detection at import and have a separate [video comparison view](src/similarity/video/VideoSimilarityPanel.tsx).
- MP4, WebM, and MOV videos are registered immediately, then prepared one at a time in the background. Lakomics creates a poster and up to 240 WebP scrub frames. Web-compatible H.264/AAC MP4/MOV and VP8/VP9/AV1 WebM files play from the managed original; incompatible media receives an H.264/AAC proxy capped at 1080p/30fps without upscaling.
- A ready video tile starts muted playback after a short [hover delay](src/video/VideoTileMedia.tsx). Only one tile previews at a time. Leaving the cell releases its source. The tile progress strip shows discrete scrub frames and seeks when the pointer settles.
- Double-click or press Enter on a video to use the full viewer with play/pause, current and total time, seeking and timeline preview, mute/volume, fullscreen, and previous/next navigation. Space toggles playback unless a control owns keyboard focus.
- The Similar image review entry compares the existing and incoming images with public metadata. Choose Keep existing, Replace with new image, or Keep both. Existing-image replacement transfers its favorite and classifications while preserving the incoming image's source and collected date.
- Existing images are prepared for similarity checks in non-blocking batches. The status bar reports remaining work and any images whose perceptual hash could not be prepared.
- Drag assets onto a classification to move their single direct classification, or drag classifications to reorganize the tree. Dragging selected assets out uses native copy semantics and original names with collision suffixes. Windows uses OLE; Linux uses GTK file URIs and independent staging copies. Linux recipient acceptance remains pending; see the [platform guide](../../docs/operations/linux-desktop.md#linux-drag-out-follow-up-2026-09-09).
- The Work panel (작업) shows running/queued imports, media preparation, character work and synchronization; it is not a permanent activity history.

MangaDex and Kakao release checks are server-owned, with separate provider-specific notification lists and explicit acknowledgement. Kakao alerts use the entered owned count and enabled subscription. Aladin connections are legacy records; reconnect through Kakao for current Korean-release tracking.

For ordinary Asset drops, [image ingestion](src-tauri/src/library/ingestion.rs) accepts JPEG, JFIF, PNG, GIF and WebP. [Local Manga import](src-tauri/src/library/manga_import.rs) has its own page formats, including AVIF, and separate rules for archive originals.

<a id="edge-x-image-collection"></a>
## Browser collection

The active [Lakomics Companion](../../extension-list/README.md) captures media through the paired server, translates text/images and processes YouTube subtitles. Its Arca picker uses PC-first/server-fallback reads; capture does not require a running PC.

## Historical acceptance records

The following 2026-08-09 records describe older revisions and temporary Windows
fixtures. Their paths, test counts, screenshots, and timings are historical evidence,
not current setup commands, current library locations, or verification of `0c61206`.
Current platform evidence is in the [Linux guide](../../docs/operations/linux-desktop.md)
and feature acceptance is tracked in the [backlog](../../docs/roadmap/lakomics-backlog.md).

### Similar image review acceptance

Verified on 2026-08-09 with the temporary library at
`C:\Users\namwoojun\Desktop\test`:

```powershell
cd C:\chatgpt\.worktrees\daily-use-ui\app
npm.cmd run check
cd src-tauri
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo test candidate_search_scans_fifty_thousand_hashes --release -- --ignored --nocapture
cd ..
npm.cmd run tauri build -- --debug --no-bundle
```

- The four-file ingestion fixture produced two added images, one exact duplicate, one review-pending image, and no failures. The drop orchestration and result actions are covered by frontend integration tests; the same files were exercised through the real Windows library and review UI.
- All 189 frontend tests passed, the TypeScript/Vite production build completed, and the Rust suite passed 88 unit tests, 12 integration tests, and one compile-fail doctest (with the dedicated performance test ignored in the ordinary run).
- The sidebar queue count, 960×650 single-column layout, maximized two-column layout, all three decisions, and unresolved-review restart persistence were exercised in the Windows app.
- Keep existing removed only the managed candidate. Replace moved the existing asset to Trash and transferred its favorite and classification while retaining the candidate source and collected date. Keep both left both assets normal.
- Every external acceptance source remained present after ingestion and all three decisions.
- The 50,000-row candidate scan completed in 40.9844 ms in the release measurement.
- `.acceptance\similarity-result.png` records the four result counters and actions.
- `.acceptance\similarity-review-normal.png` records the maximized side-by-side comparison.
- `.acceptance\similarity-review-narrow.png` records the 960×650 stacked comparison without horizontal clipping.

### Eagle compact UI acceptance

Verified on 2026-08-09 with the temporary library at
`C:\Users\namwoojun\Desktop\test`:

```powershell
cd C:\chatgpt\.worktrees\daily-use-ui\app
npm.cmd run tauri dev
npm.cmd run check
```

- All 176 frontend tests passed and the TypeScript/Vite production build completed successfully.
- `.acceptance\eagle-compact-normal.png` records the normal desktop layout.
- `.acceptance\eagle-compact-narrow.png` records the 960×650 layout with the inspector open.
- `.acceptance\eagle-compact-drop.png` records the native Explorer drop indicator.
- Single and multi-file incoming drops were exercised over the gallery, sidebar, and inspector. Exact duplicates did not create a new asset.
- Dragging an asset to `.acceptance\output\run-eagle-compact-20260809-123822` produced a byte-identical copy while the managed original remained in the library.

### Windows drag-out acceptance

Verified on 2026-08-09 with the library at
`C:\Users\namwoojun\Desktop\test` and Windows File Explorer:

- Single output: `.acceptance\output\run-fix-20260809-0046\HPMhSEIbkAAc_sg.jpg`.
- Multi-output: `.acceptance\output\run-multi-20260809-0047` contains two selected files with their original names.
- Duplicate names: `.acceptance\output\run-duplicate-all-20260809-0054` contains both `HPMhSEIbkAAc_sg.jpg` and `HPMhSEIbkAAc_sg (2).jpg`.
- Cancel output: `.acceptance\output\run-cancel-20260809-0055` remained empty and `.drag-out` had no staged child.
- All four managed asset files remained present and matched their recorded SHA-256 hashes after successful drops.
- Restart removed the deliberately created `.drag-out\stale-acceptance` directory.

## Library safety and backups

- Only one Lakomics process may use a library at a time.
- Moving an asset to the trash changes its library state. Its media file remains under `assets/` until the trash is purged.
- Automatic trash purge defaults to 30 days. It can be set from 1 to 3,650 days or disabled.
- Lakomics retains the seven most recent daily metadata backups.
- Metadata backups contain management data, not missing originals. Full-database restore is refused after server authority adoption; follow [current recovery guidance](../../docs/operations/pc-migration.md) for replica/bootstrap and media recovery.
- For a full media backup, close Lakomics and copy the entire library folder to another location.
- When using the library on multiple PCs, close Lakomics and wait for synchronization to finish before opening it on the next PC.
