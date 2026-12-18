# Lakomics Documentation Map

Start with the [repository overview](../README.md) for the product and applications.
The 2026-12-15 review aligned the active workspace, client and development
guides with the working tree. Earlier records retain their original dates,
revisions and evidence. Use source checks for the current checkout and
separate checks for installed clients or deployed services.

For a new session, start with [AGENTS.md](../AGENTS.md). It also lists repository-local development and design tools.

## Start by task

| Task | References |
| --- | --- |
| Shared UI and design review | [Graphite sidebar and control states](agents/graphite-workspace.md#left-sidebar-reference), [corners by role](agents/graphite-workspace.md#corners-by-role), [shared behavior](../DESIGN.md#12-foundation-pc-and-tablet), [PC interactions](agents/pc-design-reference.md) |
| Home and saved images | [Calendar and date panel](../DESIGN.md#home-accepted-2026-10-02), [PC Home](../_tools/app/src/home/), [tablet Home](../_tools/app/mobile-client/Home.tsx) |
| Manga browser and bookmarks | [Sources and indexes](agents/manga-index-contract.md), [Somi state](agents/somi-state-contract.md), [Catalog operations](agents/catalog-troubleshooting.md) |
| Desktop setup | [Desktop package](../_tools/app/README.md), [Windows](operations/windows-desktop.md), [Linux](operations/linux-desktop.md) |
| Android | [Build and capabilities](../android/README.md), [mobile direction](agents/mobile.md), [consumption UX](agents/mobile-consumption-ux.md) |
| Browser capture, translation and picker | [Active Companion collector](../extension-list/README.md), [Cloud Capture](agents/cloud-capture.md) |
| Cloud and domain authority | [Capture and sync](agents/cloud-capture.md), [authority product decisions](research/server-authority-v2-product-decisions-20260915.md), [ADR index](adr/README.md) |
| Works and AV | [Product boundaries](agents/lakomics-works-handoff-v2.md), [presentation](agents/works-viewer-design.md), [server inbox](research/av-inbox-server-20261009.md), [person profiles](research/av-person-profile-edit-20261009.md) |
| Archive (서고) | [Product scope](../README.md#archive-서고-pc-only), [desktop viewer](../_tools/app/src/archive/), [native index](../_tools/app/src-tauri/crates/lakomics-archive/) |
| Assets and characters | [Character folders, games and Extras](agents/character-folders.md), [PC design](agents/pc-design-reference.md), [quiet classification](research/character-classification-quiet-workflow-design-20260911.md), [mobile character contract](agents/mobile-character-contract.md) |
| Notes and ledger | [Accepted design](../DESIGN.md#notes-and-ledger-accepted-2026-10-02), [retained ledger contract](research/budget-notes-design-20260925.md) |
| Performance or recovery | [Measurement method](agents/implementation.md#performance-work), [catalog troubleshooting](agents/catalog-troubleshooting.md), [PC migration and recovery](operations/pc-migration.md) |
| Product audit | [Experience and reliability audit, 2026-12-12](research/lakomics-experience-audit-20261212.md) |
| UI and UX inspection | [120 task checks and public references](agents/ui-ux-audit.md) and [inspection results, 2026-12-12](research/lakomics-ui-ux-audit-20261212.md) |

## Product, design and architecture

Read applicable repository instructions and only the references needed for the task.
Separate implemented facts from authority to change them:

1. Current code, migrations, schemas and contracts define the inspected implementation.
2. [Repository instructions](../AGENTS.md), [domain vocabulary](../CONTEXT.md), [design language](../DESIGN.md) and the [Graphite workspace](agents/graphite-workspace.md) define repository and product rules. PC is the reference for shared tablet components.
3. [Accepted ADRs](adr/README.md) define architecture constraints. Proposed ADRs, including ADR-0037, remain proposals within their stated scope.
4. [PC design](agents/pc-design-reference.md), [Works presentation](agents/works-viewer-design.md) and relevant subsystem contracts define stable intent. Dated implementation sections are evidence for their recorded checkpoint.
5. The [backlog](roadmap/lakomics-backlog.md) records intended work; the [completed ledger](roadmap/lakomics-completed.md) and Git history record closure and provenance.

Device differences: [PC / Galaxy Tab feature parity](agents/feature-parity.md) (what exists on one client only, and the unification plan).

See also [domain conflict resolution](agents/domain.md), [implementation and review](agents/implementation.md)
and [portable user preferences](agents/user-preferences.md).

## Subsystem contracts and retained research

- [PC responsibilities](agents/pc-required-features.md), [mobile character publication](agents/mobile-character-contract.md), [manga index](agents/manga-index-contract.md) and [Somi state](agents/somi-state-contract.md).
- [Collection objects](research/collection-objects-design-20261004.md), [authority design](research/collection-authority-design-20260924.md) and [retained activation/runbook record](research/collection-authority-1b-plan-20261006.md). Consult current source and backlog before acting on dated batch sections.
- [Character reference deltas](research/character-reference-delta-reconsideration-design-20260911.md), [automation research direction](research/character-autonomy-and-jev-direction-20260921.md) and [mobile review design](research/mobile-character-review-design-20260924.md).
- [Release calendar](research/server-release-calendar-20261009.md) and [motion system](research/motion-system-20261004.md).

Research is scoped evidence or design input, not runtime activation or an execution queue.

## Operations and verification

Use the current [Windows](operations/windows-desktop.md), [Linux](operations/linux-desktop.md)
and [migration](operations/pc-migration.md) guides for commands and recovery boundaries.
Follow the [verification rules](../AGENTS.md#verification) for scope. From the repository root, use
[Windows Rust tests](../scripts/cargo-test.ps1) and [project checks](../scripts/check-project.ps1)
with PowerShell 7.2+ or the [Linux Rust tests](../scripts/cargo-test.sh) and
[project checks](../scripts/check-project.sh) with Bash. Run npm scripts in
`_tools/app/`. Follow the [Android guide](../android/README.md) for the
frontend bundle and native packaging sequence.

Measurement kits: [native desktop](../_tools/app/scripts/native-check/README.md),
[frontend](../_tools/app/scripts/perf/README.md), [Android device](../android/tools/PERFORMANCE.md)
and [local API](../server/lakomics-api/tools/PERFORMANCE.md).
Static checks, frontend fixtures, native acceptance, device checks and production sync
are separate evidence levels. Source versions do not establish installed or deployed
versions. Historical recovery records do not authorize a backfill or catalog replacement.

## Prototype references

These are specimens, not production code or blanket approval of every alternative.
Shared design rules and current screen references take precedence.

- Foundation and core screens: [foundation](prototypes/design-foundation-20260928/), [calm Asset grid](prototypes/assets-calm-20261002/), [Find priority](prototypes/find-priority-20261013/), [Notes/ledger](prototypes/notes-ledger-20261002/), [section controls](prototypes/section-bar-20261001/).
- Recent screen rounds: [classic Home calendar](prototypes/home-calendar-classic-20261018/), [cards](prototypes/gacha-cards-20261013/), [card back/pack](prototypes/card-back-pack-20261015/), [shelves](prototypes/spine-shelf-20261017/), [picker panel](prototypes/picker-panel-ux-20261021/), [favourite characters](prototypes/fav-characters-20261022/), [tablet structure](prototypes/tablet-structure-20261017/).
- Retained with limited or uncertain applicability: [Collection shortcuts](prototypes/collection-shortcuts-20261001/) and [Home/Find alternatives](prototypes/home-more-find-20261002/). Their presence does not establish an active navigation or layout decision.

Other retained specimens remain under `prototypes/`; use their local notes and the
backlog to establish scope. Superseded bundles are indexed in the archive below.

## Work tracking, brand and history

The [backlog](roadmap/lakomics-backlog.md) is the single active work queue.
Completed, superseded and historical entries belong in the [completed ledger](roadmap/lakomics-completed.md),
with existing anchors preserved; neither dated plans nor the archive create new tasks.

The [brand guide](brand/README.md) distinguishes the selected identity and production
assets from retained design studies.

Use the [historical archive index](archive/README.md) for superseded guides, concluded
operations and measurements, executed research/plans and older prototype bundles.
Archive paths, commands and versions are intentionally dated and are not current guidance.
