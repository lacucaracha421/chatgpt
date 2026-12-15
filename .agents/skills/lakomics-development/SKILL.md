---
name: lakomics-development
description: Locate the active Lakomics component, trace cross-client and authority boundaries, and choose task-specific documentation and checks. Use for substantive Desktop, Android, Collector, Cloud, or Works development.
---

# Lakomics Development

Repository paths below are relative to the checkout root. Read applicable `AGENTS.md` instructions first. This skill routes work; it does not duplicate product specifications or grant operational permissions.

## Locate the owner

| Area | Active sources | Start with |
| --- | --- | --- |
| Desktop frontend | `_tools/app/src/` | `_tools/app/README.md`, `docs/agents/implementation.md` |
| Desktop native | `_tools/app/src-tauri/` | Owning Rust module, migrations, tests, platform guide |
| Android frontend | `_tools/app/mobile-client/` | `android/README.md`, `docs/agents/mobile.md` |
| Android native | `android/src/` | `android/README.md`, native bridge and provider tests |
| Browser collector | `extension-list/` | `extension-list/AGENTS.md`, `extension-list/README.md` |
| Cloud API | `server/lakomics-api/` | `docs/agents/cloud-capture.md`, relevant authority modules and tests |
| Works / Collection | `_tools/app/src/collections/` and the corresponding tablet screens | References below before substantial changes |
| Manga and Somi | `_tools/app/src/manga/`, `_tools/app/src-tauri/src/somi/`, tablet `Catalog.tsx` and `Somi.tsx` | [Manga index](../../../docs/agents/manga-index-contract.md), [Somi state](../../../docs/agents/somi-state-contract.md) |
| Archive | `_tools/app/src/archive/`, `_tools/app/src-tauri/crates/lakomics-archive/` | [External folders on PC](../../../README.md#archive-서고-pc-only) |

Root `app/` is not the desktop package. Root `mobile/` is not the Android-bundled React client. The legacy `extension/` collector was removed on 2026-09-26; `extension-list/` is the only collector. The Photo Picker PoC `_tools/lakomics-cloudmedia-poc/` was removed on 2026-10-17. Do not redirect an active task to these paths based on an old document.

## Load only relevant context

Use `docs/README.md` as the map:

- Product vocabulary: `CONTEXT.md`; accepted architectural decisions: `docs/adr/README.md` and relevant Accepted ADRs.
- For UI, match the [Graphite sidebar and role tokens](../../../docs/agents/graphite-workspace.md#left-sidebar-reference). Use `DESIGN.md` §12 for shared behavior and `docs/agents/pc-design-reference.md` for interactions. Start with PC and bring supported tablet screens along using the same components.
- Substantial Works/Collection changes: `docs/agents/lakomics-works-handoff-v2.md`, `docs/agents/pc-design-reference.md`, `docs/agents/works-viewer-design.md`. Historical prototype HTML is not production code to copy.
- Catalog operations: `docs/agents/catalog-troubleshooting.md`.
- Windows (main development PC): `docs/operations/windows-desktop.md`; Linux: `docs/operations/linux-desktop.md`; backup and migration: `docs/operations/pc-migration.md`.
- Pending work: `docs/roadmap/lakomics-backlog.md`. Intended work is not implemented behavior; dated acceptance covers only its recorded revision and inputs.

## Trace the requested behavior

For an ordinary UI edit, stay in the affected component. For persistence or cross-client behavior, trace as needed:

`UI -> client/bridge -> native command or HTTP route -> domain handler -> transaction/state -> read projection or replica -> UI refresh`

Inspect callers, schemas, migrations, and tests before changing a contract. For authority work, identify activation/fences, library/epoch identity, entity versus assignment revisions, receipts/idempotency, outbox delivery, changes/baselines, deletion semantics, and legacy read/write fallbacks. Confirm reachability before labeling a fallback an authority violation. Do not assume production activation from source presence; the activated domains are recorded in `docs/adr/README.md` (Asset lifecycle since 2026-09-19, Collections since 2026-10-06). In an activated domain every write goes through authority commands or is fenced with a clear message; never add a local-only write path.

Do not branch application behavior on user-editable names or machine-specific paths. Resolve configured paths and stable identifiers. Keep filesystem, SQLite, media processing, and native credentials behind their owning interfaces.

## Select the method and evidence

- Follow `AGENTS.md` for scope control, verification, and delegation, and use [ui-ux-pro-max](../ui-ux-pro-max/SKILL.md) for Lakomics UI/UX guardrails.

Use [repository checks](../../../AGENTS.md#verification) and the [implementation guide](../../../docs/agents/implementation.md). Run npm commands from `_tools/app/` and direct Cargo commands from `_tools/app/src-tauri/`. Run targeted Rust tests through the repository's `scripts/cargo-test.ps1` or `scripts/cargo-test.sh` from the checkout root. Use `npm run tauri -- dev` for authorized native development checks. Never launch the debug binary directly.

For Android packaging, regenerate the React bundle with `npm run mobile:build` in `_tools/app/` before following the [native packaging steps](../../../android/README.md). Check the requested artifact separately from any installation or device check.

Preserve Windows/Linux portability and distinguish static, browser, native desktop, Android device, and production evidence. Existing dev windows must be tied to the current frontend/native build before claiming they show a change. Never test by modifying the active production library or repeating a backfill without separate authorization.

## Efficient execution

Search symbols before guessing paths; batch known related reads and independent searches. With a remote bridge, reuse a session only if the tool supports it. Bound output and long-running checks without hiding exit status or failure context. Keep dev servers in supported dedicated sessions; do not bypass a tool's prohibition on persistent processes.

Before reporting completion, inspect the task diff for unrelated changes, check supplied evidence, and name any blocked or unverified behavior. Keep new or rewritten instruction documents in English.
