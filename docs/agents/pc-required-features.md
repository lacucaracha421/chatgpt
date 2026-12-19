# What still needs the PC

> This page describes PC responsibilities. For a particular interface, check the [owning client](../../.agents/skills/lakomics-development/SKILL.md#choose-the-pc-client). The [feature comparison](feature-parity.md) records Tauri and tablet evidence.

The 2026-10-22 checkpoint used `2e8db984` and Android 0.9.140 (277).
The Manga, Somi and Collection notes reflect the 2026-12-15 working tree.
See the [completed ledger](../roadmap/lakomics-completed.md) for recorded rollout
evidence. This source review did not verify installed clients or a live server.

## PC-only work

- Character registration/reference management, recognition, learning, member runs, new-character suggestions and deep character management. Favourite-character manual entries are a separate shared feature.
- Classification folder move/delete and deep tree reorganization. With folder editing enabled, the tablet can create top-level and child folders, rename ordinary folders and edit their icons and colors.
- Artist merge/detach, auto-tag management, similarity computation and review application, catalog baseline publication and duplicate-edition application.
- Local file/folder import, manga folder/ZIP/CBZ import, local manga access and native drag-out; original video derivatives/transcoding and local analysis jobs.
- Archive (서고) root management, local indexing and playback of linked external files.
- Local jacket import and cropping, local portrait files and Wikimedia portrait tools. Tablet supports [cropping a portrait from an existing cover](../../_tools/app/mobile-client/AvPortraitCrop.tsx).
- Desktop pet selection, local ZIP import and the optional response to ongoing Lakomics jobs in [pet settings](../../_tools/app/src/pet/DesktopPetSettings.tsx).
- Metadata backup/recovery tools, subject to authority-aware fencing: adopted server authority refuses whole-database snapshot restore. See [PC migration](../operations/pc-migration.md).

Natural-language search is paused (`7b9e092e`); retained Python workers/routes do not make it an available PC feature.

## Shared tools that work with the PC off

- Server-first Companion capture and Asset lifecycle, shared library browsing/search/media tickets, Asset classification, Likes, Trash/restore, Album creation/rename/membership and supported folder management.
- Collections authority: create/edit Works, rating/memo/Showcase/status/platform/ownership, artwork/bindings and Trash through supported commands. Remaining publisher-only operations stay fenced.
- Server AV inbox lookup/apply, StashDB people/portraits and supported performer profile edits; these are not a PC-only projection.
- Server MangaDex/Kakao bindings and release checks, per-provider notification acknowledgement, release calendar and wishlist; the calendar/wishlist fallback remains recorded in the backlog. Aladin is legacy.
- Curated favourite characters, manual name entries, related Works and later Asset-character links. Cover-only media stays out of ordinary Asset lists/counts/search/Home; existing Assets reused as covers stay ordinary. Recognition remains PC-owned.
- Encrypted Notes/ledger, Home calendar/day memo, cards/card album, catalog bookmarks/server refresh, and device transfer (direct where reachable, otherwise server relay).
- [Somi](somi-state-contract.md) uses a separate kone login per device. The tablet can browse and read posts, keep bookmarks and page positions locally, and reconcile metadata with the server. The [combined bookmark view](manga-index-contract.md#sources-and-bookmarks) keeps catalog and Somi data separate. 로컬 remains PC only.
- [Character browsing](lakomics-works-handoff-v2.md#collection-browsing-and-showcase) and [viewer background selection](works-viewer-design.md#viewer-background) used shared React components in the Tauri and tablet review. The character index relies on available character data. Recognition and publication still require the PC.

## Publication and delayed application

The PC still publishes the character tree/review data, artists/display tags,
similarity and catalog duplicate candidates, and the initial catalog baseline.
Character review/exclusions, artist overlays and similarity/catalog decisions can
be recorded on tablet before the PC applies its local work. New server Assets are
materialized locally when the PC runs. Fresh PC-only changes need publication
before server reads, including the Arca picker, can show them.

The old Home AV-pick lane is retired. Home upcoming and AV lookup have server-owned
paths; do not infer current ownership from older publication-lane counts.

## Historical guidance and limits

The removed `extension/` routing modes, automatic download fallback and
`/v1/extension-backup` envelope are historical. The active collector is
[extension-list/](../../extension-list/README.md), with pairing/profile settings
and explicit temporary downloads. Its Arca picker separately uses PC-first/server-fallback reads.

Production domain activation, older credential-role exposure and recipient Photo
Picker compatibility were not rechecked here. Current source/migrations/contracts
define supported commands; [ADR-0037](../adr/0037-server-authority-v2-replica-and-command-contract.md)
remains Proposed for its generic architecture.
