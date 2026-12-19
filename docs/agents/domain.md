# Domain Docs

Lakomics distinguishes current rules and plans from intentionally retained history. Retired implementation plans live in Git history; labeled investigations, ADRs, measurements, and rollout/migration evidence may remain in the tree without becoming current instructions.

## Before work

Use [AGENTS.md](../../AGENTS.md) for permissions and the [documentation map](../README.md) to select the client and subsystem. Read the references needed for the requested behavior. Use this page when sources disagree.

## Current repository document structure

```text
/
├── AGENTS.md
├── CONTEXT.md
├── DESIGN.md
└── docs/
    ├── README.md
    ├── agents/       # current subsystem and implementation references
    ├── adr/          # architecture decisions, including superseded history
    ├── operations/   # platform, backup and recovery instructions
    ├── archive/      # historical evidence with dated paths and measurements
    ├── research/     # investigations and dated evidence
    ├── prototypes/   # explicitly retained visual references
    └── roadmap/      # living backlog / bug log
```

## Authority and conflicts

- First identify the client, platform and revision. A Tauri screen, a Slint window and a tablet view may expose different paths to the same backend. Preserve the scope of older comparisons.
- Current checkout code, migrations, schemas, and type/interfaces describe implemented behavior; `main` is the integration baseline, not a substitute for inspecting in-progress task changes. Code is evidence, not authorization to change data or override repository policy.
- `AGENTS.md`, `CONTEXT.md`, and `DESIGN.md` define current repository and product rules.
- Accepted ADRs are active architecture constraints. Superseded ADRs are history only.
- Current `docs/agents/` references define stable subsystem intent, but must still be checked against current code for implementation facts.
- `docs/roadmap/lakomics-backlog.md` is planning state. `TODO`, `HOLD`, or `IN PROGRESS` items are not implemented merely because they are documented.
- Retired dated plans/specs are historical evidence, not executable task lists. Retrieve them from Git history only when needed; preserve explicitly retained investigation/rollout records as history.

If documentation and code disagree, do not silently implement the older description. Verify the current behavior and update the current reference in the same change when appropriate.

## ADR status

Use `docs/adr/README.md` as the status index.

- `Accepted`: current decision
- `Superseded`: historical decision replaced by a later one
- `Proposed` records await a decision.
- `Retired` records preserve prior scope, including the USB Private Vault.
- For a partly superseded decision, follow its remaining scope and the linked replacement.

Do not delete superseded ADRs merely to simplify the tree. Preserve intentionally retained investigations, completed rollout evidence, and migration records as well. A plan can be retired through a scoped documentation decision, not automatic cleanup at task completion.
