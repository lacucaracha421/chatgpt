# Lakomics Agent Guidelines

This is the shared entry point for Codex, Gemini and other hosts. Read the nearest component instructions as well. Keep host-specific entry files as pointers so a handoff uses the same rules.

## Scope and authority

- Follow host and system instructions, the current request and applicable project instructions. Skills grant no permissions and impose no approval gates.
- Keep changes focused. Preserve user work and distinguish pre-existing failures from regressions.
- Complete authorized work through [verification](#verification). Ask about material choices or missing permissions and proceed with independent work while waiting.
- For long multi-step work, keep a checklist in the session scratchpad (not the repository) and update it as items finish, so progress survives context summarization.
- The user authorizes [automatic local commits](#local-commits) in this repository. Obtain separate explicit permission for every other Git write (including push, merge, tag, history, branch and worktree changes), deployment, service provisioning and production data writes.
- Never broaden tool access, disable sandboxing, modify managed/plugin caches, or install dependencies to satisfy a skill or workflow. Use a supported equivalent or work inline, and disclose the limitation.
- Write new or revised repository instructions, documentation and commit messages in English. Leave unrelated documents in their original language.
- Follow the [portable preferences](docs/agents/user-preferences.md) for Korean communication, verification and screen transitions. Lead with pending decisions, approvals or device checks. Describe visible changes and keep implementation details in project records unless requested.

## Local commits

- Commit each coherent, verified unit on the current branch as you go, including the final unit, unless the user asks to hold commits.
- The coordinating agent reviews the diff, applies the [checks for the affected client](#verification) and owns commits.
- Stage and commit only the current task's changes. Check the intended diff against existing staged, unstaged and untracked work. Preserve unrelated changes and staging, including edits in the same file. If changes cannot be separated safely, leave the affected work uncommitted and explain why.
- Keep commit messages concise. Verify the committed diff and remaining working tree. Include short commit IDs in the handoff.

## Repository map and compatibility

- [Rust/Slint is the primary Lakomics PC app](docs/adr/0040-rust-slint-primary-pc.md). Use `gallery-native` for PC features, performance, builds and launches. Maintain the Tauri client for existing features and compatibility. Honor explicit client and platform requests. Keep shared Rust services available to both.
- For the gallery, read its [component instructions](desktop/AGENTS.md) and [guide](desktop/README.md). When reproducing an issue in an existing installation, identify the running executable or shortcut target and launch arguments. Build numbers change. If the observed client conflicts with the request, resolve the mismatch before editing.
- The Windows checkout is `V:\chatgpt` (Dev Drive). Verify the working directory before host-specific commands.

  | Component | Path |
  | --- | --- |
  | PC default (Rust/Slint, separate Cargo package) | `desktop/` |
  | Tauri and Android frontend package (npm) | `_tools/app/` |
  | Tauri desktop React | `_tools/app/src/` |
  | Shared Rust backend and Tauri host (Cargo workspace) | `_tools/app/src-tauri/` |
  | Android frontend source (built by `_tools/app/` `mobile:*` scripts) | `_tools/app/mobile-client/` |
  | Android native | `android/` |
  | Cloud API | `server/lakomics-api/` |
  | Active collector (has its own `AGENTS.md`) | `extension-list/` |

- Run Cargo in the owning package or workspace above, npm in `_tools/app/`, and repository test wrappers at the checkout root. Root `app/` and `mobile/` are inactive. Use `extension-list/` for the collector.
- Before editing, inspect the branch, staged/unstaged changes, and relevant untracked files. `main` is the integration baseline, not a substitute for current worktree state.
- Support Windows only for both PC clients and the Cloud API. Develop, verify and package them on Windows. Linux and WSL checks are retired. The production API still runs on a Linux host. Until it moves, keep the API able to start and work there. Keep Android and browser collector targets in scope for their own features. Preserve existing data and the shared client protocols.
- PC is canonical for design. Design each shared screen on PC first and bring the tablet along in the same round under `DESIGN.md` §12. Share display rules and behavior across Slint and React. Reuse basic parts and screen components within the same UI framework. Limit tablet differences to touch targets, portrait layout and gestures. Apply this per screen as its design settles.
- Preserve the current framework, custom UI, and package manager. Ordinary work does not authorize Next.js, shadcn, Vercel hosting, AI SDK, new persistence, or another browser runtime; the existing Vercel AI Gateway integration is not approval to adopt that stack.

## Data, credentials, and user work

- Active production library: `C:\laku\New_lakomics_assets` (Windows). Treat former Linux libraries and backups as out of scope. Never infer another library from old exports, fixtures, desktop folders, or modification times; other library paths need explicit task scope.
- Necessary read-only audits of the active library are allowed. Migration, indexing, metadata updates, file moves, and any other writes need separate explicit approval.
- Resolve the configured library at runtime; never branch application behavior on the machine-specific production path.
- Never rerun the completed full Cloud Library backfill or replace the catalog database to verify a change. Recovery operations need separate approval.
- Never commit credentials, tokens, passwords, signing keys, or machine-specific secrets. Use the application's credential/settings mechanism or an ignored component-local environment file.
- Do not hand-edit generated files unless explicitly in scope. Do not commit artifacts, caches, or machine-specific output unless that exact artifact is intentionally tracked.
- Never use blanket restore/reset/checkout, file deletion, or destructive cleanup to remove unrelated changes. Ask if safe recovery is uncertain.

## Skills and delegation

- Use [lakomics-development](.agents/skills/lakomics-development/SKILL.md) to locate components and contracts, and [lakomics-ui](.agents/skills/lakomics-ui/SKILL.md) for the Rust/Slint interface. See the [project skill index](.agents/skills/README.md).
- When delegation is permitted, assign only independent, substantive work. Parallel edits require disjoint write sets. Serialize overlapping changes. Workers and reviewers never delegate further.
- The controller owns scope, integration, and final claims. Brief each worker with a bounded goal, context, exact read/write scope, constraints, acceptance criteria, and required evidence.
- Use supported host tools only. If delegation is unavailable, work inline and state the review scope, subject to [UI/UX ownership](#uiux-ownership). Include the revision, existing edits, checks and outstanding decisions in handoffs.
- For Graphite screens, use the [expanded PC left sidebar](docs/agents/graphite-workspace.md#left-sidebar-reference) as the visual reference for matching controls across the workspace and tablet. Follow [corners by role](docs/agents/graphite-workspace.md#corners-by-role) and the shared tokens. [Top Deck and Cassettepunk](docs/agents/theme-cassettepunk-spec.md) apply only to retained layouts outside Graphite. The tablet theme rollout remains tracked separately.

### UI/UX ownership

- Route UI/UX work to Gemini by default, including the visible part of mixed tasks. Gemini owns user flows, layout, styling, copy, interaction, accessibility, UI implementation and visual revisions. Apply the PC-first and tablet rules above. Keep review-only requests read-only.
- When Codex coordinates, agree on data, events and screen states before editing. Codex handles backend and domain logic, integration, final review, client checks and commits. Give Gemini the affected UI files and observable acceptance criteria. Request the changed paths, visual evidence where practical and any unverified states. Return design fixes to Gemini.
- Prefer Antigravity CLI (`agy`) with Orchestrator selected when available. Use a supported workspace editing session with the assigned scope and existing quota safeguards. A Gemini lead session handles UI/UX directly. Do not recursively launch agents. The `gemini-collaboration` consultation helper accepts synthetic briefs only and cannot implement repository changes.
- If Gemini cannot edit, continue independent work and report the blocker. Leave UI/UX changes pending for Gemini unless the user authorizes a substitute. Distinguish consultation, implementation and verification in the handoff.

### Integrating UI mockups

- The coordinating agent owns the fit with Lakomics, including work produced by another designer or agent. Before implementation, identify what the user wants to keep, what defines the approved design and which controls belong to the whole app. Resolve routine differences using the working product and the user's stated priorities.
- Apply the [mockup integration guide](docs/agents/graphite-workspace.md#integrating-a-mockup). Preserve shared navigation and existing capabilities unless the user explicitly changes them. Reproduce the approved screen's visual hierarchy, proportions and interactions. A request for closer visual fidelity leaves prior exceptions in force.
- Compare the running result with both the mockup and adjacent Lakomics screens. Correct visible drift and missing workflows before handoff. Explain intentional differences and any gaps in verification.

## Verification

Start with the smallest relevant check and reuse valid results while inputs and conditions match.

- For purely visual changes, inspect the rendering where practical and skip automated tests and production builds unless there is a credible compile or behavior risk.
- For gallery-only changes, use the [focused gallery checks](desktop/README.md#choose-a-focused-check). The full project check builds `gallery-native` and runs its unit tests, without opening the app. When a shared backend change affects the gallery, include its check alongside the relevant workspace checks.
- For routine changes, run the affected tests and type checks. Use the [repository wrappers](docs/agents/implementation.md#project-health-commands) for targeted `src-tauri` tests or selected suites. Workers set `CARGO_TARGET_DIR` to the checkout's `_tools/app/src-tauri/target-worker`.
- For PC work, including releases, run only checks relevant to the changed behavior. Trace shared code to identify affected clients. Run targeted server tests only when server behavior or a shared API contract is affected. Skip unrelated suites even for broad PC changes. Run the full server or project suite for PC work only on explicit request.
- Before a native PC release, follow the [native release checks](desktop/README.md#windows-releases). Keep the staged executable check before installation. Use `-PCRelease` only when all three [repository suites](docs/agents/implementation.md#project-health-commands) apply.
- For non-PC work, run the full project check before committing broad changes, cross-client changes or changes with uncertain impact. For non-PC releases, keep the full project check and the target's packaging checks.
- For React behavior run `npm test -- <desktop-test-path>` or `npm run mobile:test -- <tablet-test-path>` in `_tools/app/`. Add tests on request or for a [realistic regression gap](docs/agents/implementation.md#writing-tests).
- For documentation changes, verify affected links, commands and product claims against current sources. Keep previously observed test, deployment and device results dated. Documentation work alone needs no app build.
- When packaging Android, run `npm run mobile:build` from `_tools/app/` before the native packaging step in the [Android guide](android/README.md). An existing `android/assets/index.html` can be stale. Respect the requested build scope and distinguish packaging from installation.
- Review the actual [task diff](docs/agents/implementation.md#review-scope) for bugs. Use independent review when warranted and permitted. Otherwise disclose inline review.
- For investigation or research, mark what could not be confirmed and say where you looked.
- For performance work, measure before optimizing and follow `docs/agents/implementation.md` (Performance work).
- Report results and gaps by evidence type. Distinguish static and browser checks from Rust/Slint, Tauri, Android device and production sync results. For native checks identify the binary and fixture or library. Source inspection cannot establish test success. Compilation alone cannot establish a runtime fix.

## Formatting and runtime safety

- Never run write-mode `cargo fmt` in any form (aliases, wrappers, `--all`, `--manifest-path`, or file arguments after `--`), and never format a whole repository, crate, workspace, directory, or broad glob.
- Format only task-changed files. For Rust, run `rustfmt` directly with the owning crate's edition and `--config skip_children=true` (including `lib.rs`, `main.rs`, `mod.rs`); if unsupported, stop rather than format more broadly.
- Keep the target-file diff before formatting; afterward check status, diff statistics, and the target diff. Isolate formatter mistakes without reverting user work; prefer check-only formatting when appropriate.
- Keep the installed Lakomics app running during separate builds and isolated checks. Close it only for an authorized installation switch. Preserve unsaved work and let active saves finish. Follow the Windows [desktop procedure](docs/operations/windows-desktop.md#desktop-app) and verify exit before replacement.
- For Rust/Slint, work in `desktop/` and reuse its Cargo `target/`. Follow the [gallery build guide](desktop/README.md#build-and-open-the-gallery) and [Windows release procedure](desktop/README.md#windows-releases). Use a stable application directory outside the checkout. Do not create numbered build directories. Verify the installed binary and preserve shortcut arguments. A build alone does not authorize replacing an installation.
- For Tauri only, run `npm run tauri -- dev` from `_tools/app/` for authorized development checks. Never launch `_tools/app/src-tauri/target/debug/lakomics(.exe)` directly. Use `target/release/lakomics(.exe)` only for standalone release verification.
- Before claiming a running Tauri dev instance includes changes, verify its package directory and current Vite response or Rust rebuild/restart evidence. Served code alone does not prove an open window received HMR or that native interactions passed.

## References and records

- Start with the [documentation map](docs/README.md). Follow `CONTEXT.md` for terms, [Graphite](docs/agents/graphite-workspace.md) for current appearance, `DESIGN.md` §12 for shared behavior and `docs/agents/pc-design-reference.md` for PC interactions. Use applicable Accepted ADRs for architecture and `docs/agents/implementation.md` for implementation, review and performance.
- Before substantial Works/Collection work, read `docs/agents/lakomics-works-handoff-v2.md`, `docs/agents/pc-design-reference.md`, and `docs/agents/works-viewer-design.md`. Historical prototypes are references, not code to copy.
- Current sources, migrations, and contracts define implementation; the backlog defines intended work. Stale memory and historical plans are not instructions; do not resurrect retired plans.
- Record bugs, priorities, and ideas in `docs/roadmap/lakomics-backlog.md` when asked. Use GitHub Issues only when requested or when the task already lives there; do not create competing backlogs.
- Non-`main` branches are temporary. Delete remote branches only with explicit authorization after a verified merge; retained snapshots use separately authorized tags, not long-lived branches.
- Bound output and runtime without hiding failures; follow host limits on persistent processes.
