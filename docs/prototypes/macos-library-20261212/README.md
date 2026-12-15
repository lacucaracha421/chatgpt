# Lakomics on desktop · macOS design study

## Graphite study

Open the [refined workspace](refined.html). The earlier [four-screen prototype](workspace.html) and [collection study](library.html) remain available for comparison. The browser supplies the window frame. This variant starts in Collection with a graphite accent and uses the same local fixtures. No native window or account settings change.

| Decision | Rationale | Try it |
| --- | --- | --- |
| Reduce the number of surfaces | [Apple’s toolbar guidance](https://developer.apple.com/design/human-interface-guidelines/toolbars) favors familiar symbols and grouping commands by purpose. [Materials](https://developer.apple.com/design/human-interface-guidelines/materials) reserves glass for navigation and controls. | Compare the single toolbar against the earlier preview. The month heading now controls the Home calendar. Manga has one sort menu. The content uses solid surfaces. |
| Separate navigation and inspection | [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars) and [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views) inform disclosure controls, thin dividers, current selections and adjustable panes. | Click a sidebar section heading. Drag either divider, use arrow keys on a focused divider, or double-click to restore its width. S toggles navigation and I toggles information. |
| Show the information needed for each task | [Designing for macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos) emphasizes using the available space and supporting keyboard input. [Collections](https://developer.apple.com/design/human-interface-guidelines/collections) calls for care when changing layouts during selection. | [Home](refined.html#home) keeps the calendar and day notes together. [Assets](refined.html#assets) opens with more image space. [Collection](refined.html#collection) shows volume navigation beside the record. [Manga](refined.html#manga) keeps the grid in place on selection. |
| Support quick return to reading | This is a Lakomics design choice. In this study, a fictional reading position starts on the third page. The reader remembers unfinished samples in memory per source. | Click a preview page or resume the most recent work, turn a page and use Escape. On a catalog cover, double-click or press Enter to read. |

The study approximates desktop layout and interaction in HTML. It does not implement a macOS menu bar, system materials or native AppKit window behavior. Work counts, example dates, and reading progress illustrate placement. The private launcher stays outside the repository.

## Four connected workspaces

Open the [interactive desktop](workspace.html). The four first sidebar entries stay put. The next group changes with the workspace. The toolbar keeps area history, search and the inspector in the same places. Use the magnifier in the sidebar or Ctrl Q to find a destination. Ctrl F filters the open area or opens the global search on Home. The sidebar footer switches appearance and opens the shortcut guide. Click its colored circle to show the accent choices. Compare [Graphite](workspace.html?accent=graphite#collection), [Forest](workspace.html?accent=forest#collection), [Plum](workspace.html?accent=plum#collection) and [Terracotta](workspace.html?accent=clay#collection) against the original blue. Each custom palette uses separate values for solid controls, text and selection outlines in light and dark appearances. These are Lakomics color studies inspired by [Apple’s color guidance](https://developer.apple.com/design/human-interface-guidelines/color).

| Destination | On the main surface | One step away |
| --- | --- | --- |
| [Home](workspace.html#home) | December 2026 calendar, release covers, notes, payments and spending. Switch to the agenda for an ordered list. | Select a date for the daily note and releases. Use the right panel for review tasks, cards, transfer preview, picks and the quick note. Sidebar shortcuts open releases and new volumes. |
| [Assets](workspace.html#assets) | Browse images and video stills by day. Change size, layout, sort or privacy in the toolbar and footer. Choose a folder, artist or album on the left. | Select with Space, Ctrl or Shift. Drag to a folder to move or to an album to add. The inspector changes from metadata to batch actions. Enter opens the filmstrip. F toggles a favorite. |
| [Collection](workspace.html#collection) | Browse cross-media covers, showcase, games, comics and movies. Choose grid, bookshelf or list. Keep ratings, status, platform and notes beside the selection. | Space shows the cover. Enter or double click opens the work. Mark physical and digital copies below a comic. The sidebar leads to characters, upcoming releases, new volumes and matching review. The plus menu groups metadata sources and manual entry. |
| [Manga](workspace.html#manga) | Choose the catalog, bookmarks, local folders or Somi. Pins, tags and artists narrow the catalog. Local import uses a sample archive. | Click a catalog cover for editions, previews and tags. Read with a double click or the reader button. V changes spread mode. T opens thumbnails. The initial direction is right to left. Escape goes back. |

Collection comics track individual volumes. Manga handles discovery and reading. The two views have separate navigation and records. The same key can serve different purposes across workspaces. Space keeps its selection behavior in Assets.

### Scope

The browser uses fictional data and three original illustration sheets. A separate local launcher can supply a read-only selection of existing thumbnail and cover URLs with limited metadata. Its data and paths stay outside this directory. Groupings, sample dates, short labels, review suggestions, and links are illustrative. A missing ownership record starts unmarked. Each fictional manga reuses part of the same eight-page excerpt. Refreshing clears changes.

The study places controls and demonstrates common interactions. Video playback, login, file operations, network lookups, catalog recovery, live synchronization, artist merging and advanced classification management are outside the simulation. AV has an empty entry. The transfer and import flows are previews. No operation writes to a Lakomics library.

## Earlier reference study

Open [the reference board](index.html). Click a screenshot to enlarge it or follow the adjacent link to a matching [interactive collection](library.html). The reference board displays six public screenshots from their respective publishers and needs a network connection for those images. The library works locally. It uses a single sheet of twelve fictional cover illustrations created for this study. No production library, app settings or network services are connected.

## What to compare

| Task | Reference and observation | Prototype decision |
| --- | --- | --- |
| Browse many covers | [Photos](https://support.apple.com/ko-kr/guide/photos/pht23b129fed/mac) gives the library a large canvas. [Apple Books](https://support.apple.com/ko-kr/guide/books/abd656cd9034/mac) pairs artwork with concise identification. | [Open the gallery](library.html?mode=grid). Change thumbnail size or narrow the collection to [comics](library.html?mode=books). The artwork retains its aspect ratio. |
| Review several works | [Finder](https://support.apple.com/ko-kr/guide/mac-help/mchl1e4644c2/mac) presents details next to the selection. [Lyn](https://www.lynapp.com/) combines browsing and an editable inspector. | [Open the inspector](library.html?mode=inspect). Select a cover once, rate it and edit its memo. Try [list view](library.html?mode=list) with the same fields to compare density. |
| Look closely, then return | [Quick Look](https://support.apple.com/ko-kr/guide/mac-help/mh14119/mac) uses Space to preview in context. [Pixea](https://www.imagetasks.com/pixea/) leaves a strip of nearby images available. | Try a [light preview](library.html?mode=quick) or a [dark viewer](library.html?mode=cinema). Step through works, then close with Escape. The grid keeps its place and selects the last work viewed. |

## First direction to evaluate

Start with the gallery and an optional inspector. Use the list for repeated edits. Open a cover in the same window with Space, Enter or a double click. The default mockup opens the inspector on larger screens so both browsing and recording are visible. A narrow window can hide the sidebar and place the inspector over the gallery.

- [Designing for macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos/) informs the adjustable density, keyboard shortcuts and ability to hide secondary panes.
- [Sidebars](https://developer.apple.com/design/human-interface-guidelines/sidebars) and [Split views](https://developer.apple.com/design/human-interface-guidelines/split-views) inform the separation of location, content and selection. The sidebar changes the scope. The right panel changes with selection.
- [Toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars) and [Apple’s design system session](https://developer.apple.com/videos/play/wwdc2025/356/) inform the grouping of history and view controls. The variable size control stays near the gallery.
- [Materials](https://developer.apple.com/design/human-interface-guidelines/materials) informs the translucent navigation surfaces. The covers and editable fields have solid backgrounds for readability. [Apple Design Resources](https://developer.apple.com/design/resources/) is the reference for a future native implementation.

## Limits

This is a browser prototype, with simulated window controls and a CSS approximation of Mac materials. The traffic lights return to the board, minimize to a restore button and expand the mock window. Shortcuts are shown under the question mark in the sidebar. Records reset on reload. The first study covers the collection, its inspector and the cover viewer. It does not change the installed product, prescribe a migration for the other screens or test native AppKit behavior.
