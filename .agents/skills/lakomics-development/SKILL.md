---
name: lakomics-development
description: Route Lakomics development, debugging, builds and verification to the right client and shared backend. Default PC work to Rust/Slint (gallery-native). Also covers Tauri/React, Android, Companion, Cloud, Works and data authority.
---

# Lakomics Development

Read the [repository instructions](../../../AGENTS.md) and nearest component instructions first. Paths start at the checkout root unless a table names a base directory. This skill grants no operational permissions.

## Choose the PC client

[Rust/Slint](../../../docs/adr/0040-rust-slint-primary-pc.md) (`gallery-native`) is the primary PC client. Retain Tauri for feature maintenance and compatibility. Honor explicit client and platform requests. For a running or installed copy, check the process path or shortcut target and launch arguments before attributing behavior to a build.

Read the [gallery instructions](../../../_tools/app/scripts/perf/gallery/AGENTS.md) and [gallery guide](../../../_tools/app/scripts/perf/gallery/README.md). Follow callbacks from [ui.slint](../../../_tools/app/scripts/perf/gallery/src/ui.slint) into Rust and check [native.rs](../../../_tools/app/scripts/perf/gallery/src/native.rs) for startup. The `home-account` feature links the `lakomics` package from `_tools/app/src-tauri/`. Trace actual `app_lib` calls before changing shared behavior. A backend dependency alone does not require a Tauri UI edit.

| PC feature | Start under `_tools/app/scripts/perf/gallery/src/` | Related contract or implementation |
| --- | --- | --- |
| Home and gallery | `home.rs`, `gallery.rs`, `layout.rs` | [Graphite](../../../docs/agents/graphite-workspace.md) |
| Characters, games and Extras | `index_tree.rs`, `asset_actions/picker.rs`, `extras.rs` | [Character folders and shared rules](../../../docs/agents/character-folders.md) |
| Works and Collections | `works.rs`, `library/works.rs` | Read the Works references below before substantial changes |
| Manga and Somi | `comics.rs`, `comics/somi.rs` | [Native manga backend](../../../_tools/app/src-tauri/src/library/native_manga.rs), [manga index](../../../docs/agents/manga-index-contract.md), [Somi state](../../../docs/agents/somi-state-contract.md) |
| Archive | `archive.rs`, `archive.slint` | [PC scope](../../../README.md#archive-서고-pc-only), `_tools/app/src-tauri/crates/lakomics-archive/` |

## Locate shared code and other clients

| Area | Active sources | Start with |
| --- | --- | --- |
| Shared Rust backend and Tauri host | `_tools/app/src-tauri/` | Owning module, callers, migrations and tests |
| Tauri desktop frontend | `_tools/app/src/` | `_tools/app/README.md`, `docs/agents/implementation.md` |
| Android frontend | `_tools/app/mobile-client/` | `android/README.md`, `docs/agents/mobile.md` |
| Android native | `android/src/` | `android/README.md`, native bridge and provider tests |
| Browser collector | `extension-list/` | `extension-list/AGENTS.md`, `extension-list/README.md` |
| Cloud API | `server/lakomics-api/` | `docs/agents/cloud-capture.md`, relevant authority modules and tests |
| React Works and Collections | `_tools/app/src/collections/` | Tablet `_tools/app/mobile-client/Collections.tsx` |
| React manga and Somi | `_tools/app/src/manga/`, `_tools/app/src-tauri/src/somi/` | Tablet `Catalog.tsx` and `Somi.tsx` under `_tools/app/mobile-client/` |
| Tauri Archive | `_tools/app/src/archive/` | Shared Archive index listed above |

Ignore obsolete references to root `app/`, `mobile/`, `extension/` and `_tools/lakomics-cloudmedia-poc/`.

## Load only relevant context

Choose references from the [documentation map](../../../docs/README.md).

- Product vocabulary: `CONTEXT.md`; accepted architectural decisions: `docs/adr/README.md` and relevant Accepted ADRs.
- For Rust/Slint UI, use [lakomics-ui](../lakomics-ui/SKILL.md). For other clients, use [shared design rules](../../../DESIGN.md#12-foundation-pc-and-tablet) and the relevant client guide.
- Substantial Works/Collection changes: `docs/agents/lakomics-works-handoff-v2.md`, `docs/agents/pc-design-reference.md`, `docs/agents/works-viewer-design.md`. Historical prototype HTML is not production code to copy.
- Catalog operations: `docs/agents/catalog-troubleshooting.md`.
- Windows (main development PC): `docs/operations/windows-desktop.md`; Linux: `docs/operations/linux-desktop.md`; backup and migration: `docs/operations/pc-migration.md`.
- Pending work: `docs/roadmap/lakomics-backlog.md`. Intended work is not implemented behavior; dated acceptance covers only its recorded revision and inputs.

## Trace the requested behavior

For an ordinary UI edit, stay in the affected component. For persistence or cross-client behavior, trace as needed:

`UI -> Slint callback, client bridge or HTTP route -> domain handler -> transaction/state -> read projection or replica -> UI refresh`

Inspect callers, schemas, migrations, and tests before changing a contract. For authority work, identify activation/fences, library/epoch identity, entity versus assignment revisions, receipts/idempotency, outbox delivery, changes/baselines, deletion semantics, and legacy read/write fallbacks. Confirm reachability before labeling a fallback an authority violation. Check the [ADR index](../../../docs/adr/README.md) for recorded production activation and its scope. In an activated domain every write goes through authority commands or is fenced with a clear message; never add a local-only write path.

Do not branch application behavior on user-editable names or machine-specific paths. Resolve configured paths and stable identifiers. Keep filesystem, SQLite, media processing, and native credentials behind their owning interfaces.

## Select the method and evidence

Choose checks by [affected client](../../../AGENTS.md#verification). The [gallery checks](../../../_tools/app/scripts/perf/gallery/README.md#choose-a-focused-check) run separately from the [repository suites](../../../docs/agents/implementation.md#project-health-commands). Use the [numbered release guide](../../../_tools/app/scripts/perf/gallery/README.md#numbered-windows-releases) for Windows `target/matchN` builds and the [Android guide](../../../android/README.md#build) for tablet packages.

Use generated media where possible. Follow [data boundaries](../../../AGENTS.md#data-credentials-and-user-work) for real libraries.
