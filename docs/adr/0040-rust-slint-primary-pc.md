# ADR 0040 — Rust/Slint is the primary Lakomics PC client

**Accepted 2026-12-20 by the user.** The decision to maintain the Tauri desktop is superseded by [ADR 0041](0041-retire-tauri-react-client.md). Partially supersedes [ADR 0017](0017-tauri-desktop-with-a-small-rust-core.md) on the choice of desktop UI. Clarifies [custom controls](0024-evolve-existing-ui-system-without-shadcn.md) and [PC navigation](0034-current-pc-archive-shell-and-browsing-defaults.md).

## Decision

Use the Rust/Slint [gallery-native app](../../desktop/README.md) for new PC features, interaction design, performance work and ordinary PC builds. The package moved from its [pilot location](../roadmap/shared-native-ui.md) to `desktop/`.

Keep the [Tauri desktop](../../_tools/app/README.md) for maintenance of existing features and compatibility. Scope Tauri UI changes to that client. Preserve the Rust services used by both clients, including the library interfaces in `src-tauri`. Follow the actual callers when assessing impact.

## Consequences

- Keep the [Graphite](../agents/graphite-workspace.md) appearance and [shared behavior](../../DESIGN.md#12-foundation-pc-and-tablet) in the controls of each framework. The Android client and server authority decisions retain their existing scope.
- Check the affected client on the target platform. The [gallery checks](../../desktop/README.md#choose-a-focused-check) and [repository suites](../agents/implementation.md#project-health-commands) exercise different code. A Tauri feature list or test result cannot establish Slint coverage.
- This decision sets product direction. Installation, release rollout, data migration and removal of an existing client remain separate actions. Historical measurements keep their original dates and conditions.
