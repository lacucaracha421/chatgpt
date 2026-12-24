# Tauri and Rust/Slint feature comparison

Source comparison at `6da73f51` (2026-12-24). It lists what the Tauri client does that `gallery-native` does not, or does differently. Use the [port guide](pc-feature-ports.md) to work on a row. Recheck the current source before relying on one.

## Method

The React client calls 473 of the registered Tauri commands. For each, the shared functions it reaches were compared with those used by the native bridge (`library/home_editor/`, the other `native` modules and `desktop/src/`). 366 share a function. The other 107 were checked by name and visible label. Most read the same data through a native query or run as part of a native bridge operation.

This does not compare every option inside a shared screen, and neither window was opened for it. A shared function does not prove the same behavior.

## Automatic work

The Tauri window starts these on timers. The native window did not start the first four until this change.

| Work | Rust/Slint |
| --- | --- |
| Daily metadata backup | Hourly check from one minute after launch ([upkeep](../../desktop/src/pc_tools/jobs.rs)) |
| Trash items past their retention | Same check |
| LaunchBox game metadata | Paused on 2026-12-25 by `LAUNCHBOX_AUTO` in [auto_jobs.rs](../../_tools/app/src-tauri/src/auto_jobs.rs), because no screen uses it. Manual run only |
| Superseded character evidence | Weekly, when inactive. Tauri repeats it weekly as well |
| Duplicate image hashes, character publication, server sync, catalogs, release checks | Present in the native sync and background modules |

The native pass requires the server connection option that also enables saving.

## Features

| Feature | Rust/Slint | Decision |
| --- | --- | --- |
| Animated GIF in Assets | Listed and played in the viewer since this change. It was missing from every list before | None |
| Archive GIF | Uses the archive viewer. Animation not checked | Check on request |
| Restore a metadata snapshot into a server-linked library | Blocked on purpose | Needs a recovery procedure |
| Database optimization | Manual in both, under 자동 작업 | None |
| Local book folder import, legacy package migration, collection source folder | No entry in either client. Only the commands remain | Candidates for removal |

## Shared but different

- The native sidebar has no global search field. Search is in Ctrl+Q.
- The desktop pet, theme and window settings are stored per client. The selected pet is shared.
- Settings that Tauri keeps on separate pages are grouped under 자동 작업, 동기화 문제 and 백업과 복원 in the native client.
