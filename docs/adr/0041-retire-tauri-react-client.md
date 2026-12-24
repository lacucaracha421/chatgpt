# ADR 0041 — Retire the Tauri React client

**Accepted 2026-12-24 by the user.** Supersedes the part of [ADR 0040](0040-rust-slint-primary-pc.md) that kept the Tauri desktop for maintenance.

## Decision

Remove the PC-only React screens, their tests and the browser preview from `_tools/app/src`. The native [gallery app](../../desktop/README.md) is the only PC client.

Evidence on 2026-12-24:

- The taskbar shortcut and the running process are `gallery-native.exe`. The old release executable no longer exists, and the native app serves the collector's local port.
- The [client comparison](../agents/pc-client-comparison.md) found no missing feature that needs a port. It compared source and did not open either window.
- Removal followed the import graph from the tablet entry, plus the files that Rust, Slint and Android read by path.

## What stays

- React code the tablet imports, until the tablet itself is rebuilt or replaced.
- Names, dictionaries, sounds, fonts and pet art in `_tools/app/src` that the Rust and Slint crates embed.
- The Rust host in `_tools/app/src-tauri`. The native app's Somi worker still runs on Tauri. Unused commands and windows are a separate cleanup.

## How to remove code here

1. Start from what runs: entry points, shortcuts and processes. Follow the whole import graph instead of judging one file at a time.
2. Search for readers outside the language: `include_str!`, Slint imports, build scripts, tests that open files by path.
3. When unsure, keep the file. A leftover file costs less than a missing one.
4. A test that is the only caller does not keep code alive. Remove both.
5. Remove one coherent group, run the type checks and tests of the remaining clients, commit, then search again. Each pass exposes more.
6. Delete instead of commenting out. The last revision with these screens is `195bc2a1`.
