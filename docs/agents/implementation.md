# Implementation Guidelines

Lakomics를 구현하거나 수정할 때 다음 규칙을 적용합니다.

## 작업 경로

Use the [repository map](../../AGENTS.md#repository-map-and-compatibility) for package roots. Start PC work in the [Rust/Slint gallery](../../desktop/README.md). Follow its callbacks to the shared Rust backend where applicable. The Tauri host and its React UI have separate entry points. Check paths in scripts and documentation when moving files.

## 하드코딩

- 상위 분류 이름, 태그 이름, 저장 경로처럼 사용자가 바꿀 수 있는 값으로 앱 동작을 분기하지 않습니다.
- 반복되는 간격, 색상, 글꼴 크기, 모서리, 그림자, 레이어 순서는 디자인 토큰에서 가져옵니다.
- 포트, 파일 크기 제한, 시간 제한처럼 환경이나 정책에 따라 달라질 수 있는 값은 그 값을 소유한 Module 한곳에서 정의합니다.
- 같은 숫자나 문자열이 우연히 두 번 등장했다는 이유만으로 공통 상수를 만들지는 않습니다. 하나의 의미가 여러 곳에서 반복될 때만 이름을 붙입니다.

## Client UI

- **Rust/Slint** — Start with [ui.slint](../../desktop/src/ui.slint). Follow imports to the control, inspect the Rust callback and state owner, and use the [Slint role definitions](../../desktop/src/graphite.slint). The [sidebar](../../desktop/src/sidebar.slint) shows how the focus ring, keyboard input and accessible actions work together.
- **Tauri and tablet React** — Share rules and [components](../../_tools/app/src/shared/ui/) through the [tablet exports](../../_tools/app/mobile-client/ui.tsx). Use [base tokens](../../_tools/app/src/styles/tokens.css), [controls](../../_tools/app/src/styles/controls.css), [Graphite tokens](../../_tools/app/src/styles/graphite-tokens.css) and [tablet overrides](../../_tools/app/mobile-client/graphite.css). Check stylesheet order in [main.tsx](../../_tools/app/mobile-client/main.tsx). Screen CSS handles placement. When migrating legacy `Toggle` or `TextField`, use `Checkbox` or `TextInput` respectively.
- Keep [shared behavior](../../DESIGN.md#what-pc-and-tablet-share-user-2026-09-30) aligned through the same user actions and results. Preserve each client's feature and permission boundaries.

## 공통 UI

For Graphite, use the [expanded left sidebar](graphite-workspace.md#left-sidebar-reference) as the visual reference for equivalent controls. Follow [corners by role](graphite-workspace.md#corners-by-role) and the [shared foundation](../../DESIGN.md#12-foundation-pc-and-tablet). Check the actual background, clipping layer and token scope when a portal or screen override changes the result.

- 우클릭 메뉴, 팝오버, 대화상자, 알림, 버튼, 입력란은 공통 UI Module의 Interface를 사용합니다.
- 같은 목적의 UI를 새로 만들 때 간격, 색상, 키보드 조작, 포커스 처리, 열고 닫는 동작을 복사하지 않습니다.
- 기존 공통 UI로 표현할 수 없으면 먼저 그 Interface에 필요한 변형을 추가하고, 특정 화면 전용 구현은 실제로 동작이 다를 때만 만듭니다.
- 공통 UI를 바꾸면 그 UI를 사용하는 모든 화면에 같은 결과가 나타나야 합니다.

## No flash on change

Apply the [no-flash rule](../../DESIGN.md#no-flash-on-change) in the affected renderer.

**For tab and main screen changes**, inspect the handoff as well as the final state. Check for even a single black or empty frame. When the timing is hard to see, inspect a recording frame by frame. A still image after navigation cannot verify the handoff.

**Rust/Slint** — Keep the current model and visible media until the replacement is ready. Ensure a late callback cannot apply a previous request. Inspect the affected window, including the return path when relevant.

**React clients**

- A filter, scope, sort, folder or item change keeps the current content until the next first page/result arrives, then swaps once; stale content is `inert`, not dimmed. Do not reset list/page/data state to empty on such a change, and do not remount the view through a changing `key`.
- Show skeletons only on first load. Use [StableImage](../../_tools/app/src/shared/ui/StableImage.tsx) to display the element that decoded the new image. WebKitGTK can flash when a visible element switches to a preloaded `lakomics://` URL. Inline visibility keeps the loading slot hidden even when component classes override `hidden`. Hold the last good frame during video seeks.
- Keep folder changes on PC immediate once ready. For filters and searches, preserve the [shared transitions](../../_tools/app/src/shared/motion/viewSwap.ts) where specified. Follow the [motion rules](../../DESIGN.md#10-motion과-성능) for the tablet folder fade. A transition must preserve visible content until the replacement is ready. Respect reduced motion.
- `src/shared/noFlash.test.ts` ratchets the patterns that caused past flashes (resets to empty, `<img hidden>`); a new occurrence fails. A deliberate reset (a different screen's first load, unmount) carries a `no-flash-ok: <reason>` comment on the same line. Lower the baseline with `UPDATE_NOFLASH_BASELINE=1` when a count goes down.
- Inspect transitions in the affected client. Slint renders its own views. Tauri uses WebView2 on Windows. Browser and jsdom checks can miss native flashes.

## Module 설계

- 파일 저장, SQLite, 중복 검사, 썸네일 작업은 라이브러리 Module 안에 숨기고 화면에서 직접 처리하지 않습니다.
- Module은 작은 Interface 뒤에 관련 복잡성을 모으는 깊은 구조로 만듭니다.
- 한 가지 Implementation만 있고 달라질 이유도 없는 코드에는 미리 Adapter나 설정 계층을 만들지 않습니다.
- 두 번째 실제 사용처가 생기기 전에는 추측으로 공통화하지 않습니다. 같은 목적이 확인되면 복사본을 늘리지 말고 공통 Module로 올립니다.

## 변경 확인

- 새 화면을 만들기 전에 기존 공통 UI와 디자인 토큰으로 만들 수 있는지 확인합니다.
- 같은 기능을 복사한 코드가 생기지 않았는지 검색합니다.
- 공통 UI의 키보드 조작, 포커스, 간격과 색상이 기존 화면과 일치하는지 확인합니다.
- 사용자 설정값을 이름이나 위치로 추측하지 않고 저장된 식별자와 자료형으로 처리하는지 확인합니다.

## Review scope

A review is read-only unless its task explicitly authorizes repairs. Follow this scope contract for delegated and inline reviews alike.

1. Establish the requested scope: named commit(s), branch/PR, or the current task including working changes. Record the checkout, HEAD, task paths, and exclusions. For a task review, include relevant committed, staged, unstaged, and untracked changes, not just the latest commit.
2. Select BASE from the user's explicit range, the recorded task-start commit, or the merge-base with the verified integration target. Do not use `HEAD~1` or the current branch's remote-tracking branch as a guessed task base. If BASE is unresolved, inspect the working changes and report the missing committed coverage; do not claim a complete task review.
3. Inspect each applicable layer below, then the combined final tracked state. Staged/unstaged edits can cancel each other, so the combined diff alone is not enough. For an explicitly commit-only review, exclude working changes and say so rather than silently expanding the request.

```text
git status --short --untracked-files=all
git diff BASE HEAD -- <task paths>          # committed task changes
git diff --cached HEAD -- <task paths>      # staged changes
git diff -- <task paths>                    # unstaged changes
git diff BASE -- <task paths>               # combined tracked working state
git ls-files --others --exclude-standard -- <task paths>
```

Replace BASE/HEAD with verified revisions and quote paths for the actual shell; use literal pathspecs for filenames containing wildcard characters. When processing filenames programmatically, use NUL-delimited Git output. Read relevant untracked files directly: ordinary `git diff` does not include their contents. Do not stage files just to review them or read ignored secrets/generated output without a concrete authorized need.

4. Inspect surrounding code and contracts needed to evaluate the changes. Separate task-owned work from pre-existing or concurrent edits; do not silently attribute the whole dirty tree to one agent. Include renames/deletions and their dependent references.
5. Review inline by default. When independent review is permitted and the risk warrants it, supply the reviewer with the requirements, exact BASE/HEAD, included paths/layers, relevant untracked files, exclusions and evidence. Identify the review scope and whether it was independent.
6. At the end recheck HEAD/status and relevant file contents (or hashes) against the review snapshot. If they changed during review, revisit only the affected findings and evidence. A clean status alone does not prove an unchanged snapshot.

Use read-only Git inspection such as `show`, `log`, and `diff`; no fetch, checkout, worktree creation, index changes, or test-generated writes in a strictly read-only review. Missing historical objects are a coverage limit, not permission to fetch or mutate.

## Writing tests

Before adding a case, identify the user action or supported input, the regression it could expose and the gap in existing coverage. Start with the smallest relevant existing check. Prefer one representative case per distinct risk. The cleanup in `57358118` records the original 2026-10-16 decision. Skip the following patterns.

- **Impossible situations.** Hostile input on purely local paths, absurd sizes or counts the product never produces (`u64::MAX` cursors, trillion-won amounts, 20-digit ids), clocks jumping years, malformed responses from our own server that its validation already refuses (for example classification parent cycles), or the same corrupt-storage case repeated in every file. One representative fallback case is enough.
- **Text pins.** Exact CSS values, durations, easing curves, class names, generated script text, or "this source file contains `<Component`" checks. They break on harmless edits and catch no bug. Test the behaviour instead, or nothing.
- **Framework re-tests.** React rendering, serde/pydantic validation matrices, OpenAPI schema output, Python integer size, Rust `Drop` on panic, OS timers.
- **Duplicate matrices.** The same rejection table copied across routes that share one parser; test the shared parser once and keep only route-specific cases.
- **Defensive code for such tests.** Production branches whose only trigger is an impossible situation.

Keep shared tests in one suite. For example, run the scrubber tests in `src/shared/ui/scrubber/` for changes to the shared controls, including changes made for the tablet. Cover tablet-specific gestures in the tablet suite. Share server setup through fixtures without test methods. Repeat a scenario only when a different execution path matters, such as serving a cached response after a write.

For the maintenance-only Tauri UI, keep a representative flow for each supported task and the regressions that can lose work or expose private content. Check a validation rule at its owner. At other layers, cover how a real request reaches that rule and how the client handles rejection. Use a few representative inputs, expanding only for distinct risks. Preserve independent checks at trust boundaries. Test count is not a target.

Keep coverage for real risks such as data loss, recovery, sync conflicts, credentials, untrusted file paths, server access control and blanking during navigation. Exercise failures with safe fixtures. For purely visual changes, inspect the rendered view when practical and report the scope. Avoid new checks that pin source text or styling. Existing guards can require baseline updates even for a decrease, as in the no-flash check above.

## Verification evidence

`AGENTS.md` owns the verification policy. For each material claim, keep the command or manual check, its scope, the observed result, and the revision or inputs it covered; the task conversation is enough, no permanent ledger is required.

## Project health commands

For Rust/Slint, choose a [focused gallery check](../../desktop/README.md#choose-a-focused-check) in `desktop/`. The commands below run from the repository root. Only the full check and `pc-app` build `gallery-native`, and neither opens it. For shared changes, follow [verification](../../AGENTS.md#verification) for both scopes.

| Scope | Windows (PowerShell 7.2+) |
| --- | --- |
| Targeted Rust in `src-tauri` | `pwsh -NoProfile -File scripts/cargo-test.ps1 -- <filter>` |
| Rust/Slint build and unit tests | `./scripts/check-project.ps1 -Suite pc-app` |
| Tauri frontend | `./scripts/check-project.ps1 -Suite pc-vitest,pc-tsc` |
| Android frontend | `./scripts/check-project.ps1 -Suite tablet-vitest,tablet-tsc` |
| Cloud API | `./scripts/check-project.ps1 -Suite server` |
| Browser collector | `./scripts/check-project.ps1 -Suite collector` |
| Optional PC preset when all three suites apply | `./scripts/check-project.ps1 -PCRelease` |
| Full project | `pwsh -NoProfile -File scripts/check-project.ps1` |

For PC work, follow the [verification policy](../../AGENTS.md#verification). Select only affected checks, including for releases. For example, use `./scripts/check-project.ps1 -Suite ui-copy` for Korean copy and the targeted Rust wrapper for a shared backend change. If a PC change affects server behavior or an API contract, select the relevant server tests. The `-Suite server` option runs the entire server suite.

The optional PC preset selects `ui-copy`, `rust` and `perf`, including the full shared Rust library suite. The preset does not build the Slint app, and the runner never changes the installation. Keep the [native executable check](../../desktop/README.md#windows-releases) before replacing an installation.

The targeted wrapper checks concurrent processes, reports lock waits and slow tests, and enforces a timeout. Pass multiple filters after `-- --`. See `AGENTS.md` for the worker target directory and verification cadence.

The full runner checks [Korean PC copy](../../desktop/check-ui-copy.mjs) and runs Tauri frontend and tablet Vitest, both TypeScript checks, workspace Rust library tests, the Slint app build and unit tests, [server discovery](../../server/lakomics-api/tests/README.md), performance kit tests and collector tests. It continues after a failed suite, prints exit codes and durations, and returns a nonzero exit code on failure. It keeps stdout and stderr separately under `.tmp/check-project/`. Targeted Rust logs go to `.tmp/cargo-test/`. In PowerShell 7, `./scripts/check-project.ps1 -Suite ui-copy,perf,collector` selects only those groups. A subset provides evidence only for those groups.

The default timeout is 900 seconds per group (`CHECK_TIMEOUT_SECONDS`), and at least 2,400 for `pc-app`. Both scripts warn below 20 GiB free and default to two Cargo jobs. Set `SERVER_PYTHON` to override `server/lakomics-api/.venv/Scripts/python.exe`. The scripts use installed dependencies and the working tree, including current edits. Native UI, device and production checks need separate evidence.

## Performance work

1. Reproduce the reported interaction before changing code. Distinguish first entry, return visits and refresh. Measure repeated runs under matched conditions on the target platform when available. If the target is unavailable, state the limit and use a representative fixture for the part it can measure.
2. Choose a metric that is deterministic enough to compare run to run: render/commit counts per interaction, function or query counts, layout recalculations, bytes transferred, or instruction counts. Wall-clock milliseconds are what users feel and belong in the report, but they are too noisy to be a pass/fail gate on their own.
3. Confirm the metric moves with real latency on that path before relying on it; drop a metric that does not.
4. Add a regression check only for a credible gap with a stable metric. Keep existing thresholds tight and justify any deliberate change to them.
5. Report before/after numbers with platform and conditions. Browser or fixture numbers do not prove Rust/Slint, native Tauri or Galaxy Tab performance.

### How to measure

For Rust/Slint, use the gallery's [scroll and paging benchmark](../../desktop/README.md#check-wheel-motion-and-continuous-paging), [visible step sampling](../../desktop/README.md#sample-visible-scroll-steps) or [memory comparison](../../desktop/README.md#compare-private-memory) as relevant.

Use the [PC render kit](../../_tools/app/scripts/perf/README.md), [tablet/device kit](../../android/tools/PERFORMANCE.md) and [local API kit](../../server/lakomics-api/tools/PERFORMANCE.md). Run these PowerShell commands from the repository root.

```powershell
Push-Location -LiteralPath _tools/app
try {
    node scripts/perf/run.mjs --out "$env:TEMP/pc-perf.json"
    npm.cmd run mobile:test -- --maxWorkers=2 --reporter=verbose mobile-client/perf.test.ts mobile-client/Collections.perf.test.tsx mobile-client/thumbnailWarm.perf.test.ts
} finally { Pop-Location }
Push-Location -LiteralPath server/lakomics-api
try {
    .\.venv\Scripts\python.exe -X utf8 tools/poll_benchmark.py --runs 200 --json "$env:TEMP/server-perf.json"
} finally { Pop-Location }
```

For a Windows release session follow the [Windows setup and cleanup steps](../../_tools/app/scripts/perf/README.md#windows-session-release-app-on-the-main-pc) for the opt-in timing log and WebView2 DevTools. In a second PowerShell session in `_tools/app/`, run `node scripts/perf/windows-session.mjs --seconds 30 --cpu-profile --scroll`.

The React render kit accepts `--baseline <previous-json>` for descriptive deltas. PC/tablet counters describe
mocked render/request/bridge work; Android logs measure media operation phases and DOM
commit; server bytes/request counts accompany in-process median/p95. None substitutes
for latency on the target platform. Unsupported measurements are not zero, failed
scenarios are not wins, and timing alone is not a gate. Match fixture, build, display,
cache and power conditions, show that the chosen count tracks native latency, then
add only justified tighten-only thresholds.
