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
- The shared Rust library in `_tools/app/src-tauri`. Tauri remains only for the Somi worker, which `gallery-native --somi-worker` starts.
- Paused natural-language search (`library/nl_search*`), database migrations and tables of retired features.

## Rust host removal

Done on 2026-12-25. The `lakomics` executable, its commands, windows and media protocol are gone, together with library functions no remaining entry point reaches and code for systems other than Windows. Features removed with them include the Claude character judging, manual character scans and the write side of two finished migrations. The last revision with that code is `624dd73c`.

Helpers that only tests of live code need are marked `#[cfg(test)]`.

## How to remove code here

1. Start from what runs: entry points, shortcuts and processes. Follow the whole import graph instead of judging one file at a time.
2. Search for readers outside the language: `include_str!`, Slint imports, build scripts, tests that open files by path.
3. When unsure, keep the file. A leftover file costs less than a missing one.
4. A test that is the only caller does not keep code alive. Remove both.
5. Remove one coherent group, run the type checks and tests of the remaining clients, commit, then search again. Each pass exposes more.
6. Delete instead of commenting out. The last revision with these screens is `195bc2a1`.
7. For Rust, narrow unused `pub` items to `pub(crate)` in a scratch copy and let the compiler list what is dead. Check the plain library build as well as the test build, because some code is replaced in tests.
