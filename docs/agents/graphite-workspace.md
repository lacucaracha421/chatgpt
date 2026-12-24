# Graphite workspace

Approved on 2026-12-13 for the Lakomics PC workspace and its shared tablet components. The left sidebar became the visual reference on 2026-12-15. This guide governs Graphite appearance wherever older foundation, Top Deck or Cassettepunk examples differ. Keep the shared [foundation](../../DESIGN.md#12-foundation-pc-and-tablet) for behavior, accessibility, motion and reuse.

## Client references

The Rust/Slint PC client uses [graphite.slint](../../desktop/src/graphite.slint) and [sidebar.slint](../../desktop/src/sidebar.slint). Compare the rendered role, interaction and clipping. CSS names, selectors, portals and computed styles below refer to the React clients. Use [Graphite CSS tokens](../../_tools/app/src/styles/graphite-tokens.css) there and [tablet overrides](../../_tools/app/mobile-client/graphite.css) for touch sizing.

## Left sidebar reference

Use the **expanded PC left sidebar** as the reference for controls throughout the app. Compare a new row with **망가 → 북마크**, a tree with **에셋 → folders**, and a filter with **북마크 → 전체 / 카탈로그 / 소미**. Match equivalent controls in the main view, right sidebar, settings and floating menus. Each surface keeps its background, content density and navigation behavior.

### Rows and states

| Part | Default PC treatment |
| --- | --- |
| Destination or action row | 32 px high for one line, 7 px corners, transparent at rest. Allow height to grow for a supported second line. Keep a 2 px gap between adjacent navigation rows. |
| Alignment | Use 12 px horizontal padding for standard links and 10 px (`--graphite-inset-row`) for compact icon lists such as Manga. Keep one inset within a group. Leave 8 px between a 16–17 px line icon and its label. Preserve tree indentation. |
| Label and count | Use `--type-label` (13 px) at regular weight. Align counts at the trailing edge in `--type-meta` (12 px), muted with tabular digits. Shorten the label first. Reserve room for actions that appear on hover. |
| Group heading | Use `--type-caption` (11 px), weight 600 and `--color-muted`. Leave 12 px above and 4 px below. Separate groups with space. Use a 1 px divider only at a distinct boundary. |
| Hover and press | Use `--color-surface-hover` and `--color-surface-pressed` for rows. Keep the row's size, radius, label position and icon alignment fixed. |
| Current destination | Use one continuous `--color-selected` fill, `--color-text` and weight 600. Preserve selection on hover. Omit offset shadows, corner brackets, extra dots, edge stripes and trailing selection squares. |
| Keyboard focus | Show the shared `:focus-visible` outline in `--color-focus` even on the selected row. Keep selection independent of focus. A disabled control keeps its geometry and has no hover or press feedback. |

Highlight the current item once per navigation group. In **망가 → 북마크 → 소미**, the area shortcut, destination row and source filter answer different questions. Keep each selection visible. Within one folder tree, highlight the selected folder and use indentation and disclosure controls to show its ancestors. Preserve the separate check treatment for selected media.

The area shortcuts at the top use a stacked icon and caption (46 px high, selected weight 650). Compact Asset destinations are 30 px high. All keep the same control corners. Use the workspace rules (`styles/graphite.css`, removed 2026-12-24) and Manga source list (`manga/mangaGraphite.css`, removed 2026-12-24) as working examples.

### Corners by role

Choose the role first. Use the [owning client's tokens](#client-references) in shared components. Pixel values below describe the target at default scale. Existing screen overrides may still differ.

| Role | Radius | Examples |
| --- | --- | --- |
| Joined edges | 0 | Calendar grid cells, flush pane edges and full-screen surfaces |
| Flat media | `--radius-tile` · 3 px | Gallery thumbnails and small flat previews |
| Small marks | `--radius-mark` · 5 px | Badges, checkboxes and small indicators |
| Framed media | `--radius-sm` · 6 px | Manga cover frame and its image clip |
| **Interactive controls** | **`--radius-control` · 7 px** | Sidebar and inspector rows, buttons, icon actions, inputs, search, filter chips, segmented tracks and menu rows |
| Floating containers | `--radius-dialog` · 12 px | Menus, anchored panels, dialogs and the exposed top corners of tablet sheets |
| Circular shapes | 50% or the component's native shape | Portraits, status dots, calendar date markers and switch knobs. Keep capsule tracks for switches. |

- A 12 px menu contains 7 px choices. A clickable cover keeps its media shape. An ordinary row with a portrait keeps 7 px corners around a circular image. Preserve the silhouettes of physical books, cases and viewer content.
- Keep the same radius in every state. Let image clips, selection overlays and focus treatments follow the outer shape. Leave the inset thumb geometry to the shared segmented control on each device.
- Use `--radius-control` for new rows, including selected rows. Existing `--radius-selection` (6 px) and `--radius-md` (8 px) are retained for specific components. Avoid choosing either as a local adjustment to a 7 px control.
- When updating a mismatched control, correct the shared component or remove its local override. Screen CSS handles placement. Check both clients and portaled menus, which can inherit a different token scope. Keep unrelated screens outside the change.

## Integrating a mockup

Use the approved mockup for the design of the requested screen. Use the running app for shared controls and supported workflows. Give explicit user decisions priority in both areas.

| Area | Implementation and review |
| --- | --- |
| Shared workspace | Reuse the existing [PC sidebar](../../desktop/src/sidebar.slint) and window controls. Keep the Lakomics logo, tab order, selection treatment, saved width and collapse behavior consistent with Home and Assets. A standalone mockup may show only the tabs in its brief. |
| Screen content | Match the arrangement, relative sizes, spacing, image proportions and interaction of the main elements. Carry these through to the local sidebar, detail views and related windows. Adopting a few controls alone leaves the layout unfinished. |
| Existing workflows | Trace how users reach each action before and after the change. Consolidate duplicate entry points only when their behavior and scope match. Keep distinct actions, shortcuts, editing, links and return paths accessible even when the mockup omits them. |

For Collections, retain the existing book spines and case interaction while matching the approved shelf and detail layout. For Archive, keep file and tag search, tree filtering and child folder filtering as distinct scopes in the same palette.

During [review](#review), compare captures at the same window size, scale and equivalent content state. Switch between the affected tabs and Home or Assets to catch shifting controls. Check the changed paths with representative data and verify that opening a detail and returning preserves the user's place. Distinguish a difference caused by test data from a layout mismatch.

## Start with the content

Use the Assets workspace as the reference for density and alignment. Review the dark appearance first. Keep the neutral surfaces and semantic colors from the [client references](#client-references). Covers, photos and reading surfaces carry the visual emphasis. Use spacing to group information before adding a divider or a background. Give selected controls one clear highlight. Keep keyboard focus visible.

| Area | Reference | Apply in Lakomics |
| --- | --- | --- |
| Assets and Archive | Finder | A stable index, a clear location, common view controls and contextual search |
| Collections and Manga | Music | Cover hierarchy and readable metadata. Keep Lakomics shelves, cases and direct 3D interaction |
| Image review | Photos | Large previews with each column of facts under its own image |
| Notes | Notes | A compact index and a clear distinction between the list and the editor |
| Home | Calendar | Date navigation, a calendar and details for the selected day |
| Settings | System Settings | Related rows together with consistent labels and control alignment |

## Toolbar

Place the title, count and current scope on the left. Align related controls on the right in the order **filter or layout → view options → add**. Omit actions that do not apply. Keep window controls and global status separate. Reserve enough room to drag the window. A source switch can take the title position when its sidebar is collapsed.

- Aim for at most three functional groups. Keep common actions visible. Put secondary options in the existing menu. Preserve focus and predictable tab order when the window narrows.
- Use the shared segmented control for choices that change the current view, such as media type, time range and note kind. Use a selected icon button for each spatial layout. Use the sidebar for independent destinations.
- Keep the grid symbol for grid layout and use sliders for view options. Where layout shortcuts are visible, omit the duplicate picker from the adjacent menu. Restore that picker in the menu whenever the toolbar cannot fit the shortcuts. Keep size, rating and sort controls available.
- Place the area shortcuts directly below the logo on every tab. Use Ctrl+Q for browsing searches across the native PC workspace. Put scope choices, text entry and suggestions in the same [palette](../../desktop/src/palette.slint). Omit search fields and magnifying-glass shortcuts from toolbars, sidebars and lists, including those in approved mockups. Preserve the active filter and its clear action. Keep editing and assignment controls in the dialogs that own those actions.
- Keep the title and controls on a single row. Let a long name truncate before hiding essential actions. Keep action labels intact when an error message wraps. Counts should identify what is being counted.

## Where a control goes

Approved on 2026-12-24. Decide by how often the choice changes, then keep it in one place only.

| How often | Place | Examples |
| --- | --- | --- |
| Changes while browsing | Title bar | Sort and its direction, status, popularity period, media type, favorites, tags, shelf mode |
| Changes now and then | The 보기 menu, or the 필터 panel in Assets | Grouping, rating, size, folder shape, catalog language, hidden editions, maintenance commands |
| Set once | 설정, under its own topic | Asset layout, date headings, theme, app zoom, hover previews, automation |

- Name the menu 보기 on every screen and place it before the information button and the window controls. Open its panel below the title bar, 128 px from the right edge.
- Show the active state in the bar when a choice inside the menu narrows the list or changes its source: a clear button, or the value next to 보기.
- When a narrow window drops sort or status from the title bar, the 보기 menu shows it. Never show the same choice in both.
- Settings has no page for frequently used items. Each row belongs to one topic page.

## Buttons, fields and selection

Use the shared parts in [controls.slint](../../desktop/src/controls.slint). Do not set a background, radius or label color on a single button.

| Part | Use |
| --- | --- |
| `Action { primary: true }` | The one action a window is for: save, add, apply. At most one is visible per window |
| `Action { filled: true }` | Ordinary actions in pages and dialogs, including cancel, close and retry |
| `Action` | Title bar tools, menu rows, icon buttons and repeated row actions |
| `Action { destructive: true }` | Deleting, moving to Trash and disconnecting. Add `primary` for the confirming button |
| `Action { checkable: true; active: … }` | A choice that stays on. `active` never marks an ordinary button as important |
| `TextField` | Every single-line input. `search` adds the lens and the clear button |
| `Tick` | Every selection mark on a tile or row, in one neutral color |
| `StudioSelect`, `SegmentTrack` | A list of more than three choices, and two or three choices that fit side by side |
| `ContextCommand` | Rows of a menu, aligned left |

- Title bar controls are 28 px high. All other buttons, fields and rows are 32 px high. Reader and video controls over media keep their own sizes.
- Left-align the rows of a rail or list with `leading`. In a menu without icons or checkmarks, set `flush` on every row so the labels share one edge.
- Use the long arrow (`M7 2L1 8L7 14 M1 8H15`) to leave a screen. The chevron means previous and next, or an item that opens.
- Show selection with fill, weight or a neutral frame. Do not use colored underlines or edge stripes.
- Size a labelled button from `text-width` when the text can change. Shorten the label or drop the icon before a label is cut. The accessible label keeps the full name.

## Local measurements

These are Lakomics CSS pixels at default PC scale. Use workspace styles (`styles/graphite.css`, removed 2026-12-24) and role tokens. Apple provides design guidance and does not prescribe these measurements.

| Role | PC target |
| --- | --- |
| Title row | 52 px including the divider |
| Screen heading | Pretendard Variable, 16 px, weight 650 |
| Body | 14 px, weight 400 |
| Toolbar labels | 13 px, weight 500, selected segment 600 |
| Counts and metadata | 12 px with tabular digits where values change |
| Captions | 11 px for secondary detail |
| Toolbar button and segment | 28 px high. The segment track includes padding and a border around this hit area |
| Spacing | Use the shared 4, 8, 12, 16 and 24 px steps for layout. Use the named Graphite gap and inset tokens for compact controls and lists. |

Use the same labels, selection states, control order and shared components on tablet where the feature exists. Keep [tablet sizing](../../_tools/app/mobile-client/graphite.css), touch targets, bottom navigation, portrait scrolling and gestures.

## Review

Inspect the affected Slint window at a representative size. Its preferred size is 1280 × 800. Check the 960 × 600 minimum when layout or overflow is at risk. For the React PC preview, compare 1120 × 705 and 1360 × 820. Start with the sidebar open. Compare the same role side by side at rest, on hover, selected and with keyboard focus. Inspect the computed radius, height, padding, label baseline and fill if they differ. Check the visible background and its clipping layer. A matching token on the wrapper alone can hide a different inner radius.

Check a collapsed sidebar or a narrow toolbar when it changes which controls are available. Verify focus return and overflow in the affected workflow. Run the focused behavior tests for changed interactions. For styling alone, inspect the rendered view.

Apple references include [Toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars), [Segmented controls](https://developer.apple.com/design/human-interface-guidelines/segmented-controls) and [Search fields](https://developer.apple.com/design/human-interface-guidelines/search-fields).
