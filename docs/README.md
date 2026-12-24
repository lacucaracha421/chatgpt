# Lakomics Documentation Map

Start with [AGENTS.md](../AGENTS.md) for permissions and working rules. Choose the client below, then open the relevant task reference. See the [product overview](../README.md) for terminology and features.

| Client | Development entry | Evidence |
| --- | --- | --- |
| [Primary PC app (Rust/Slint)](adr/0040-rust-slint-primary-pc.md) | [Gallery instructions](../desktop/AGENTS.md), [feature locations](../.agents/skills/lakomics-development/SKILL.md#choose-the-pc-client), [Slint UI](../.agents/skills/lakomics-ui/SKILL.md) | [Focused checks](../desktop/README.md#choose-a-focused-check), [Windows releases](../desktop/README.md#windows-releases) |
| Tauri maintenance and compatibility | [Tauri package](../_tools/app/README.md), [Windows](operations/windows-desktop.md#tauri-desktop) | [Repository checks](agents/implementation.md#project-health-commands) |
| Android tablet | [Build and capabilities](../android/README.md), [mobile direction](agents/mobile.md), [consumption UX](agents/mobile-consumption-ux.md) | [Device checks](../android/tools/PERFORMANCE.md) |
| Companion and server | [Collector rules](../extension-list/AGENTS.md), [Cloud Capture](agents/cloud-capture.md) | [Collector verification](../extension-list/README.md#verification), [local API](../server/lakomics-api/tools/PERFORMANCE.md) |

## Start by task

| Task | References |
| --- | --- |
| Port a Tauri feature to the native PC app | [Scope, evidence and resuming work](agents/pc-feature-ports.md), [current differences](agents/pc-client-comparison.md) |
| Shared UI and design review | [Graphite sidebar and control states](agents/graphite-workspace.md#left-sidebar-reference), [corners by role](agents/graphite-workspace.md#corners-by-role), [shared behavior](../DESIGN.md#12-foundation-pc-and-tablet), [PC interactions](agents/pc-design-reference.md) |
| Home and saved images | [Calendar and date panel](../DESIGN.md#home-accepted-2026-10-02), [Slint Home](../desktop/src/home.rs), [Tauri Home](../_tools/app/src/home/), [tablet Home](../_tools/app/mobile-client/Home.tsx) |
| Manga browser and bookmarks | [Sources and indexes](agents/manga-index-contract.md), [Somi state](agents/somi-state-contract.md), [Catalog operations](agents/catalog-troubleshooting.md) |
| Browser capture, translation and picker | [Active Companion collector](../extension-list/README.md), [Cloud Capture](agents/cloud-capture.md) |
| Cloud and domain authority | [Capture and sync](agents/cloud-capture.md), [authority product decisions](research/server-authority-v2-product-decisions-20260915.md), [ADR index](adr/README.md) |
| Works and AV | [Product boundaries](agents/lakomics-works-handoff-v2.md), [presentation](agents/works-viewer-design.md), [server inbox](research/av-inbox-server-20261009.md), [person profiles](research/av-person-profile-edit-20261009.md) |
| Archive (서고) | [Product scope](../README.md#archive-서고-pc-only), [Slint viewer](../desktop/src/archive.rs), [Tauri viewer](../_tools/app/src/archive/), [native index](../_tools/app/src-tauri/crates/lakomics-archive/) |
| Assets and characters | [Character folders, games and Extras](agents/character-folders.md), [PC design](agents/pc-design-reference.md), [quiet classification](research/character-classification-quiet-workflow-design-20260911.md), [mobile character contract](agents/mobile-character-contract.md) |
| Notes and ledger | [Accepted design](../DESIGN.md#notes-and-ledger-accepted-2026-10-02), [retained ledger contract](research/budget-notes-design-20260925.md) |
| Performance or recovery | [Measurement method](agents/implementation.md#performance-work), [catalog troubleshooting](agents/catalog-troubleshooting.md), [PC migration and recovery](operations/pc-migration.md) |
| UI and UX inspection | [Task checks and references](agents/ui-ux-audit.md), [component ownership](agents/implementation.md#client-ui) |

## Product, design and architecture

Use [CONTEXT.md](../CONTEXT.md) for vocabulary, [DESIGN.md](../DESIGN.md) for shared behavior, [Graphite](agents/graphite-workspace.md) for appearance and [PC design](agents/pc-design-reference.md) for interactions. Follow [user preferences](agents/user-preferences.md) for communication and workflow.

For architecture, check [ADR status](adr/README.md). For a mismatch between a record and the current client, follow [conflict resolution](agents/domain.md#authority-and-conflicts). Confirm behavior from the affected source and build.

## Subsystem contracts and retained research

- [PC responsibilities](agents/pc-required-features.md), [mobile character publication](agents/mobile-character-contract.md), [manga index](agents/manga-index-contract.md) and [Somi state](agents/somi-state-contract.md).
- [Collection objects](research/collection-objects-design-20261004.md), [authority design](research/collection-authority-design-20260924.md) and [retained activation/runbook record](research/collection-authority-1b-plan-20261006.md). Consult current source and backlog before acting on dated batch sections.
- [Character reference deltas](research/character-reference-delta-reconsideration-design-20260911.md), [automation research direction](research/character-autonomy-and-jev-direction-20260921.md) and [mobile review design](research/mobile-character-review-design-20260924.md).
- [Release calendar](research/server-release-calendar-20261009.md) and [motion system](research/motion-system-20261004.md).

Research is scoped evidence or design input, not runtime activation or an execution queue.

## Operations and verification

Use [verification by scope](../AGENTS.md#verification) and [implementation checks](agents/implementation.md#project-health-commands). The full project check builds the Slint package and runs its unit tests without opening it. For shared backend changes, include affected gallery behavior. See [performance measurements](agents/implementation.md#how-to-measure) for the individual kits.

Both PC clients and the [Cloud API](../server/lakomics-api/tests/README.md) target Windows only. The production API still runs on a Linux host and has to keep working there. Follow [Windows](operations/windows-desktop.md) and [migration](operations/pc-migration.md) instructions for the selected client. Installed builds, deployments and production sync require separate evidence. A recovery record grants no permission to backfill or replace a catalog.

### Specialist guides

- For performance, match the target to the [Rust/Slint gallery](../desktop/README.md#choose-a-focused-check), [Tauri and backend probes](../_tools/app/scripts/perf/README.md), [tablet measurements](../android/tools/PERFORMANCE.md) or [local API kit](../server/lakomics-api/tools/PERFORMANCE.md).
- For character recognition, start with the [runtime](../_tools/app/character-runtime/README.md), [classifier](../_tools/app/character-runtime/CLASSIFIER.md) and [holdout](../_tools/app/character-runtime/HOLDOUT.md). [Natural-language search](../_tools/app/nl-search-runtime/README.md) is paused independently.
- For server work, use [test setup](../server/lakomics-api/tests/README.md), the [offline Collection baseline](../server/lakomics-api/tools/COLLECTION_BASELINE.md), [tag search](../server/lakomics-api/ASSET_SEARCH.md) and [thumbnail upload](../server/lakomics-api/THUMBNAIL_UPLOAD.md). The [query plan audit](../server/lakomics-api/tools/QUERY_PLAN_AUDIT.md) records October 2026 results.
- For Companion, check [browser actions](../extension-list/README.md#image-translation-and-browser-menus), [provider data flows](../PRIVACY.md#optional-providers) and the optional [local speech service](../_tools/asr/README.md).

## Dated comparisons and audits

| Record | What it establishes |
| --- | --- |
| [Windows pilot](roadmap/shared-native-ui.md#windows-pilot-results) | Native UI measurements and decisions under the recorded conditions. See the [gallery guide](../desktop/README.md) for current commands. |
| [PC and tablet comparison](agents/feature-parity.md#current-source-status) | Tauri and tablet observations at the cited revisions. Check Slint separately before deciding a feature is missing. |
| [Product audit](research/lakomics-experience-audit-20261212.md) and [UX findings](research/lakomics-ui-ux-audit-20261212.md) | Findings from 2026-12-12. Use the [UX checklist](agents/ui-ux-audit.md) to inspect a current screen. |

## Prototype references

These are specimens, not production code or blanket approval of every alternative.
Shared design rules and current screen references take precedence.

- Foundation and core screens: [foundation](prototypes/design-foundation-20260928/), [calm Asset grid](prototypes/assets-calm-20261002/), [Find priority](prototypes/find-priority-20261013/), [Notes/ledger](prototypes/notes-ledger-20261002/), [section controls](prototypes/section-bar-20261001/).
- Recent screen rounds: [classic Home calendar](prototypes/home-calendar-classic-20261018/), [cards](prototypes/gacha-cards-20261013/), [card back/pack](prototypes/card-back-pack-20261015/), [shelves](prototypes/spine-shelf-20261017/), [picker panel](prototypes/picker-panel-ux-20261021/), [favourite characters](prototypes/fav-characters-20261022/), [tablet structure](prototypes/tablet-structure-20261017/).
- Retained with limited or uncertain applicability: [Collection shortcuts](prototypes/collection-shortcuts-20261001/) and [Home/Find alternatives](prototypes/home-more-find-20261002/). Their presence does not establish an active navigation or layout decision.

Other retained specimens remain under `prototypes/`; use their local notes and the
backlog to establish scope. Superseded bundles are indexed in the archive below.

## Work tracking, brand and history

Follow the [tracking rules](agents/issue-tracker.md). The [backlog](roadmap/lakomics-backlog.md) is the single active work queue.
The [completed ledger](roadmap/lakomics-completed.md) and backlog start on 2026-12-01. Earlier references in dated documents describe their original context and carry no current priority.

The [brand guide](brand/README.md) distinguishes the selected identity and production
assets from retained design studies.

Use the [historical archive index](archive/README.md) for superseded guides, concluded
operations and measurements, executed research/plans and older prototype bundles.
Archive paths, commands and versions are intentionally dated and are not current guidance.
