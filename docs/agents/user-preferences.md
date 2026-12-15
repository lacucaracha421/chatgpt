# User working preferences

Status: current. Portable preferences the user stated in earlier sessions, for any agent or machine (local, cloud, a new PC). Machine-specific setup, access details and personal notes stay out of the repository. Where a rule is already codified elsewhere, this page links to it instead of repeating it.

## Communication

- Address the user as 라쿠님 in concise, friendly Korean (해요체). Keep code identifiers, commands and paths intact. Write repository instructions, documentation and commit messages in English.
- Report in user-experience terms (see `AGENTS.md`); lead with anything waiting on the user.
- When a screen issue is reported, distinguish the affected work from untouched areas. Record follow-ups in the existing backlog when requested.
- When guiding the user through commands they run themselves, reply to each pasted output with only the next commands; add one short warning only if something looks wrong.
- Keep a short session checklist for multiple requests. Group related tasks and preserve later corrections. Follow the user's direction on parallel work and keep write scopes separate. Update the [backlog](../roadmap/lakomics-backlog.md) when asked.
- If the host offers push notifications, send one short Korean line when a final report is ready or a decision/approval is needed, not for routine progress.
- Before planning, large idea generation or hard architecture decisions, say in one line that a higher reasoning effort would help; the user switches it by hand.

## Runs and verification

- The user authorizes automatic local commits as each unit of work is ready. Follow [Local commits](../../AGENTS.md#local-commits) for timing, scope and reporting. Ask separately before pushing.
- Keep test runs short: compile check plus the directly related tests for small fixes; no tests for purely visual edits. For code batches run the full project check in `AGENTS.md` once before committing. It covers both desktop and tablet. Purely visual changes follow the rendering rule in `AGENTS.md`.
- No over-cautious tests (2026-10-16): skip tests for situations this app cannot meet, exact CSS/source-text pins, and framework re-tests; see `docs/agents/implementation.md` (Writing tests).
- Do not start a release build after every fix; build when the user asks or a batch is ready to try.
- Watch long background jobs (builds, test suites, workers) for errors and report failures immediately; never mask an exit code.

## Interface feel

- **No flash on change** and the rest of the shared UI rules: `DESIGN.md` §12 (keep old content until the new is ready, swap in one step; skeleton only on first load).
- **Nothing pops in from nothing.** Unless speed is the point (scrubbing, typing, rapid viewer navigation), new panels, sections, menus and tab content ease in (short fade/rise, roughly 150–250 ms, reduced motion respected); tab entrance motion plays on every visit.
- **Busy labels only after ~400 ms** ("~ 중" text such as 불러오는 중, 확인 중): quick work shows nothing; once shown, keep the label briefly so it never blinks. Use the shared delayed-busy helper.
- For matching controls use the [expanded Graphite left sidebar](graphite-workspace.md#left-sidebar-reference). Preserve its spacing, neutral selection, Pretendard labels and role-based corners. Avoid colored edge stripes for state.
- PC is canonical; the tablet follows in the same round with shared components: `AGENTS.md`, `DESIGN.md` §12.
- Use plain HTML in `docs/prototypes/<topic>-<date>/` for repository mockups. Load the real tokens and controls, apply the intended design scope and check the render before showing it.

## Product usage

- The user rarely continues where they left off: no "이어 읽기 / 이어 보기 / On Deck" sections; prefer new arrivals, upcoming and attention items.
- Keep 망가 focused on one-off reading. Bookmarks reopen titles. Preserve existing saved reader positions and [Somi state](somi-state-contract.md). Do not introduce followed series, chapter alerts or a progress dashboard.
