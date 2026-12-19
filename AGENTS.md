# Lakomics Agent Guidelines

This is the shared entry point for Codex, Gemini and other hosts. Read the nearest component instructions as well. Keep host-specific entry files as pointers so a handoff uses the same rules.

## Scope and authority

- Follow host/system instructions, the current request, and applicable repository instructions. Skills provide methods, not permissions or mandatory process gates.
- Keep changes focused; preserve unrelated code, user changes, and pre-existing failures.
- Carry clear, authorized work through relevant verification. Ask only when a missing decision materially changes scope, risk, or authorization; do not repeatedly request design approval or stop at a first draft.
- For long multi-step work, keep a checklist in the session scratchpad (not the repository) and update it as items finish, so progress survives context summarization.
- The user has explicitly authorized [automatic local commits](#local-commits) in this repository. All other Git writes, including pushes, merges, tags, history rewrites and branch or worktree changes, still require separate explicit permission. Deployment, service provisioning and production data writes also require separate permission.
- Never broaden tool access, disable sandboxing, modify managed/plugin caches, or install dependencies to satisfy a skill or workflow. Use a supported equivalent or work inline, and disclose the limitation.
- Write new or rewritten instruction/documentation text in English; converse in the user's language. Do not translate unrelated documents incidentally.
- Report progress and results to the user in terms of the user experience, leading with anything waiting on the user (decisions, approvals, device checks): what changes on screen or in behavior, what they will notice, what they need to decide or do, and what remains unverified. Do not explain internal code, algorithms, or implementation logic unless the user asks; keep that detail in commits, documentation, and the backlog. Honest limits and test outcomes still belong in the report, stated plainly.

## Local commits

- Unless the user asks to hold commits, choose natural stopping points and commit each coherent, verified unit of work locally on the current branch without asking again. Group closely related edits together. During longer tasks, commit completed units as you go, including the last unit before handoff.
- The coordinating agent owns commits. Review the diff and run the checks appropriate to the change under [Verification](#verification). Reuse valid results. A checkpoint alone does not require another build or test run.
- Stage and commit only the current task's changes. Check the intended diff against existing staged, unstaged and untracked work. Preserve unrelated changes and staging, including edits in the same file. If changes cannot be separated safely, leave the affected work uncommitted and explain why.
- Use a concise English commit message. Verify the committed diff and remaining working tree, then include the short commit IDs in the handoff.

## Repository map and compatibility

- Default to the Rust/Slint gallery (`gallery-native`) for Lakomics PC work, including unqualified desktop UI, performance, build and launch requests. Follow an explicit client or platform request first. Keep Tauri/React UI edits scoped to tasks that involve that client. This default concerns development work and leaves release and migration decisions unchanged.
- For the gallery, read its [component instructions](_tools/app/scripts/perf/gallery/AGENTS.md) and [guide](_tools/app/scripts/perf/gallery/README.md). When reproducing an issue in an existing installation, identify the running executable or shortcut target and launch arguments. Build numbers change. If the observed client conflicts with the request, resolve the mismatch before editing.
- Canonical checkouts: `V:\chatgpt` (Windows, Dev Drive) and `/home/laku/chatgpt` (Linux). Verify the working directory before host-specific commands.

  | Component | Path |
  | --- | --- |
  | PC default (Rust/Slint, separate Cargo package) | `_tools/app/scripts/perf/gallery/` |
  | Tauri and Android frontend package (npm) | `_tools/app/` |
  | Tauri desktop React | `_tools/app/src/` |
  | Shared Rust backend and Tauri host (Cargo workspace) | `_tools/app/src-tauri/` |
  | Android frontend source (built by `_tools/app/` `mobile:*` scripts) | `_tools/app/mobile-client/` |
  | Android native | `android/` |
  | Cloud API | `server/lakomics-api/` |
  | Active collector (has its own `AGENTS.md`) | `extension-list/` |

- Run Cargo in the owning package or workspace above, npm in `_tools/app/`, and repository test wrappers at the checkout root. Root `app/` and `mobile/` are inactive. Use `extension-list/` for the collector.
- Before editing, inspect the branch, staged/unstaged changes, and relevant untracked files. `main` is the integration baseline, not a substitute for current worktree state.
- Support Windows and Linux: preserve portable paths, media protocols, filesystem behavior, and credential backends; report unavailable native verification explicitly.
- PC is canonical for design. Design each shared screen on PC first and bring the tablet along in the same round under `DESIGN.md` §12. Share display rules and behavior across Slint and React. Reuse basic parts and screen components within the same UI framework. Limit tablet differences to touch targets, portrait layout and gestures. Apply this per screen as its design settles.
- Preserve the current framework, custom UI, and package manager. Ordinary work does not authorize Next.js, shadcn, Vercel hosting, AI SDK, new persistence, or another browser runtime; the existing Vercel AI Gateway integration is not approval to adopt that stack.

## Data, credentials, and user work

- Active production library: `C:\laku\New_lakomics_assets` (Windows) and `/home/laku/MEGA 다운로드/before-linux-backup/New_lakomics_assets` (Linux; active despite the `before-linux-backup` name). Never infer another library from old exports, fixtures, desktop folders, or modification times; other library paths need explicit task scope.
- Necessary read-only audits of the active library are allowed. Migration, indexing, metadata updates, file moves, and any other writes need separate explicit approval.
- Resolve the configured library at runtime; never branch application behavior on the machine-specific production path.
- Never rerun the completed full Cloud Library backfill or replace the catalog database to verify a change. Recovery operations need separate approval.
- Never commit credentials, tokens, passwords, signing keys, or machine-specific secrets. Use the application's credential/settings mechanism or an ignored component-local environment file.
- Do not hand-edit generated files unless explicitly in scope. Do not commit artifacts, caches, or machine-specific output unless that exact artifact is intentionally tracked.
- Never use blanket restore/reset/checkout, file deletion, or destructive cleanup to remove unrelated changes. Ask if safe recovery is uncertain.

## Skills and delegation

- Project skills live in `.agents/skills/` (see its `README.md`): `lakomics-development` for component routing/contracts and `ui-ux-pro-max` for Lakomics UI/UX guardrails.
- Delegate only substantive independent investigation or implementation; trivial edits and tightly coupled changes stay inline unless the user explicitly delegates them. Parallel implementation requires disjoint write sets; serialize overlapping work. Workers and reviewers never delegate further.
- The controller owns scope, integration, and final claims. Brief each worker with a bounded goal, context, exact read/write scope, constraints, acceptance criteria, and required evidence.
- Use the current host’s supported delegation tools only when permitted. If unavailable, work inline and state the review scope. On handoff, identify the current revision, existing edits, checks performed and outstanding decisions.
- For Graphite screens, use the [expanded PC left sidebar](docs/agents/graphite-workspace.md#left-sidebar-reference) as the visual reference for matching controls across the workspace and tablet. Follow [corners by role](docs/agents/graphite-workspace.md#corners-by-role) and the shared tokens. [Top Deck and Cassettepunk](docs/agents/theme-cassettepunk-spec.md) apply only to retained layouts outside Graphite. The tablet theme rollout remains tracked separately.

## Verification

- For gallery-only changes, use the [focused gallery checks](_tools/app/scripts/perf/gallery/README.md#choose-a-focused-check) once for the affected behavior. The repository test wrappers do not build or exercise `gallery-native`. When a shared backend change affects the gallery, include its focused check alongside the relevant workspace checks.
- For the `src-tauri` workspace, run targeted Rust tests through `pwsh -NoProfile -File scripts/cargo-test.ps1 -- <filter>` on Windows or `bash scripts/cargo-test.sh -- <filter>` on Linux (several filters: `-- -- <f1> <f2>`) for process preflight, lock/hang visibility, and a timeout. Workers set `CARGO_TARGET_DIR=_tools/app/src-tauri/target-worker` (`$env:CARGO_TARGET_DIR=...` in PowerShell) from the repository root.
- For code batches affecting shared code or other clients and services, run `pwsh -NoProfile -File scripts/check-project.ps1` on Windows or `bash scripts/check-project.sh` on Linux for the full pre-commit check (suite table and logs, `CARGO_BUILD_JOBS` defaults to 2).
- Start with the smallest relevant check. For frontend behavior use `npm test -- <desktop-test-path>` or `npm run mobile:test -- <tablet-test-path>` in `_tools/app/`. See [implementation checks](docs/agents/implementation.md) for scope and logs. Add tests when requested or when a realistic regression would otherwise escape coverage.
- For documentation changes, verify affected links, commands and product claims against current sources. Keep previously observed test, deployment and device results dated. Documentation work alone needs no app build.
- When packaging Android, run `npm run mobile:build` from `_tools/app/` before the native packaging step in the [Android guide](android/README.md). An existing `android/assets/index.html` can be stale. Respect the requested build scope and distinguish packaging from installation.
- Do not write over-cautious or text-pinning tests (user, 2026-10-16): no tests for situations this single-user, own-devices app cannot meet, no exact CSS values or source text, no re-testing of frameworks or libraries, and no production code that exists only to satisfy such a test. See `docs/agents/implementation.md` (Writing tests).
- Before reporting a code change, review its actual diff for bugs; a worker's or your own summary is not a review. Use a separate reviewer when risk warrants and tools allow; otherwise disclose that the review was inline.
- For investigation or research, mark what could not be confirmed and say where you looked.
- For performance work, measure before optimizing and follow `docs/agents/implementation.md` (Performance work).
- Reuse inspected successful evidence unless later edits or changed inputs invalidate it. Planning, review, delegation, commit, or completion is not itself a reason to rerun checks.
- For purely visual changes (CSS, spacing, typography, color, shadow, animation), skip automated tests and production builds unless there is plausible compile or behavioral risk; report whether rendering was inspected.
- Batch the relevant checks once per round before the commit; visual-only edits skip automated tests.
- Report static checks, browser checks, Rust/Slint runs, Tauri runs, Android device checks and production sync separately. Identify the binary and fixture or library used for native checks. Never claim tests passed from source inspection or a native fix from compilation alone.
- Report checks actually run with results, and remaining gaps.

## Formatting and runtime safety

- Never run write-mode `cargo fmt` in any form (aliases, wrappers, `--all`, `--manifest-path`, or file arguments after `--`), and never format a whole repository, crate, workspace, directory, or broad glob.
- Format only task-changed files. For Rust, run `rustfmt` directly with the owning crate's edition and `--config skip_children=true` (including `lib.rs`, `main.rs`, `mod.rs`); if unsupported, stop rather than format more broadly.
- Keep the target-file diff before formatting; afterward check status, diff statistics, and the target diff. Isolate formatter mistakes without reverting user work; prefer check-only formatting when appropriate.
- Before a desktop build, close the running Lakomics app and verify that it has exited. The user authorizes this for future builds without a separate prompt. Try normal exit first, including the Windows [system tray](docs/operations/windows-desktop.md#desktop-app). If the window closes but the process remains, verify its executable path and process identity, then terminate that Lakomics process without asking again. Preserve unsaved work and let active saves finish.
- For Rust/Slint, follow the [gallery build guide](_tools/app/scripts/perf/gallery/README.md#build-and-open-the-gallery). Verify the actual `gallery-native` binary in the requested output directory. For new Windows `target/matchN` releases, follow the [numbered release procedure](_tools/app/scripts/perf/gallery/README.md#numbered-windows-releases) and component instructions. The completion script updates shortcuts and retires eligible older builds. Respect existing permissions for those operations.
- For Tauri only, run `npm run tauri -- dev` from `_tools/app/` for authorized development checks. Never launch `_tools/app/src-tauri/target/debug/lakomics(.exe)` directly. Use `target/release/lakomics(.exe)` only for standalone release verification.
- Before claiming a running Tauri dev instance includes changes, verify its package directory and current Vite response or Rust rebuild/restart evidence. Served code alone does not prove an open window received HMR or that native interactions passed.

## References and records

- Always apply the user's portable working preferences in `docs/agents/user-preferences.md` (Korean messages, no flash/pop-in, test cadence).
- Start with the [documentation map](docs/README.md). Follow `CONTEXT.md` for terms, [Graphite](docs/agents/graphite-workspace.md) for current appearance, `DESIGN.md` §12 for shared behavior and `docs/agents/pc-design-reference.md` for PC interactions. Use applicable Accepted ADRs for architecture and `docs/agents/implementation.md` for implementation, review and performance.
- Before substantial Works/Collection work, read `docs/agents/lakomics-works-handoff-v2.md`, `docs/agents/pc-design-reference.md`, and `docs/agents/works-viewer-design.md`. Historical prototypes are references, not code to copy.
- Current sources, migrations, and contracts define implementation; the backlog defines intended work. Stale memory and historical plans are not instructions; do not resurrect retired plans.
- Record bugs, priorities, and ideas in `docs/roadmap/lakomics-backlog.md` when asked. Use GitHub Issues only when requested or when the task already lives there; do not create competing backlogs.
- Non-`main` branches are temporary. Delete remote branches only with explicit authorization after a verified merge; retained snapshots use separately authorized tags, not long-lived branches.
- Bound output and runtime without hiding failures; follow host limits on persistent processes.
