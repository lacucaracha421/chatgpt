# Lakomics backend and tablet frontend

This package holds three things:

- `src-tauri/` — the Rust backend that the [native PC app](../../desktop/README.md) links.
- `mobile-client/` — the React frontend of the [Android tablet](../../android/README.md).
- `src/` — React code the tablet imports, and names, dictionaries, sounds, fonts and art that the Rust and Slint crates embed by path. Before deleting a file here, search those crates too.

The PC-only React screens were [removed on 2026-12-24](../../docs/adr/0041-retire-tauri-react-client.md). See the [repository overview](../../README.md) and [document map](../../docs/README.md) for product behavior.

## Run and verify

Run npm in `_tools/app/` and direct Cargo commands in `_tools/app/src-tauri/`.
Run repository wrappers from the checkout root.

The pinned baselines are Node.js 24.19.0, npm 12.0.2, and Rust 1.98.0.
The existing Windows setup uses Node.js 26.10.0 with npm 11.19.1. The engine
ranges also allow that combination and subsequent releases in those major lines.
Keep the pinned versions for reproducible dependency updates. Use the existing
lockfile for checks and report the actual runtime when investigating differences.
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
| Shared `src/` or tablet behavior | `npm test -- <src-test-path>` or `npm run mobile:test -- <tablet-test-path>` |
| Type check without a build | `node node_modules/typescript/bin/tsc --noEmit` or add `-p tsconfig.mobile.json` for tablet |
| Tablet frontend for a requested APK | `npm run mobile:build` refreshes `android/assets/` before [native packaging](../../android/README.md) |

For targeted Rust tests and the full project check use the [repository wrappers](../../docs/agents/implementation.md#project-health-commands). The package's `npm run check` type-checks, runs both frontend test suites and builds the tablet frontend into `android/assets/`. It omits the native, server and collector suites.

## Shared behavior

MangaDex and Kakao release checks are server-owned, with separate provider-specific notification lists and explicit acknowledgement. Kakao alerts use the entered owned count and enabled subscription. Aladin connections are legacy records; reconnect through Kakao for current Korean-release tracking.

For ordinary Asset drops, [image ingestion](src-tauri/src/library/ingestion.rs) accepts JPEG, JFIF, PNG, GIF and WebP. [Local Manga import](src-tauri/src/library/manga_import.rs) has its own page formats, including AVIF, and separate rules for archive originals.

<a id="edge-x-image-collection"></a>
## Browser collection

The active [Lakomics Companion](../../extension-list/README.md) captures media through the paired server, translates text/images and processes YouTube subtitles. Its Arca picker uses PC-first/server-fallback reads; capture does not require a running PC.

## Library safety and backups

- Only one Lakomics process may use a library at a time.
- Moving an asset to the trash changes its library state. Its media file remains under `assets/` until the trash is purged.
- Automatic trash purge defaults to 30 days. It can be set from 1 to 3,650 days or disabled.
- Lakomics retains the seven most recent daily metadata backups.
- Metadata backups contain management data, not missing originals. Full-database restore is refused after server authority adoption; follow [current recovery guidance](../../docs/operations/pc-migration.md) for replica/bootstrap and media recovery.
- For a full media backup, close Lakomics and copy the entire library folder to another location.
- When using the library on multiple PCs, close Lakomics and wait for synchronization to finish before opening it on the next PC.

## Historical acceptance records

The following 2026-08-09 records describe older revisions and temporary Windows
fixtures. Their paths, test counts, screenshots, and timings are historical evidence,
not current setup commands, current library locations, or verification of `0c61206`.
Current feature acceptance is tracked in the [backlog](../../docs/roadmap/lakomics-backlog.md).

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
