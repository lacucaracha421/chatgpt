# Graphite workspace

Approved on 2026-12-13 for the Lakomics PC workspace and its shared tablet components. This guide takes precedence over earlier Top Deck and Cassettepunk presentation examples on Graphite screens. Keep the existing product behavior, viewer mechanics, accessibility, motion and data contracts.

## Start with the content

Use the Assets workspace as the reference for density and alignment. Review the dark appearance first. Keep the neutral surfaces and semantic colors from [Graphite tokens](../../_tools/app/src/styles/graphite-tokens.css). Covers, photos and reading surfaces carry the visual emphasis. Use spacing to group information before adding a divider or a background. Give selected controls one clear highlight. Keep keyboard focus visible.

| Area | Reference | Apply in Lakomics |
| --- | --- | --- |
| Assets and Archive | Finder | A stable index, a clear location, common view controls and contextual search |
| Collections and Manga | Music | Cover hierarchy and readable metadata. Keep Lakomics shelves, cases and direct 3D interaction |
| Image review | Photos | Large previews with each column of facts under its own image |
| Notes | Notes | A compact index and a clear distinction between the list and the editor |
| Home | Calendar | Date navigation, a calendar and details for the selected day |
| Settings | System Settings | Related rows together with consistent labels and control alignment |

## Toolbar

Place the title, count and current scope on the left. Align related controls on the right in the order **filter or layout → view options → contextual search → add**. Omit actions that do not apply. Keep window controls and global status separate. Reserve enough room to drag the window. A source switch can take the title position when its sidebar is collapsed.

- Aim for at most three functional groups. Keep common actions visible. Put secondary options in the existing menu. Preserve focus and predictable tab order when the window narrows.
- Use the shared segmented control for choices that change the current view, such as media type, time range and note kind. Use a selected icon button for each spatial layout. Use the sidebar for independent destinations.
- Keep the grid symbol for grid layout and use sliders for view options. Where layout shortcuts are visible, omit the duplicate picker from the adjacent menu. Restore that picker in the menu whenever the toolbar cannot fit the shortcuts. Keep size, rating and sort controls available.
- Keep global search in the sidebar and on Ctrl+Q. Put a search for the current content near the trailing edge. An inline field can narrow when the window shrinks. Keep its scope, clear action and keyboard behavior intact.
- Keep the title and controls on a single row. Let a long name truncate before hiding essential actions. Keep action labels intact when an error message wraps. Counts should identify what is being counted.

## Local measurements

These are Lakomics CSS pixels at default PC scale. Use [workspace styles](../../_tools/app/src/styles/graphite.css) and role tokens. Apple provides design guidance and does not prescribe these measurements.

| Role | PC target |
| --- | --- |
| Title row | 52 px including the divider |
| Screen heading | Pretendard Variable, 16 px, weight 650 |
| Body | 14 px, weight 400 |
| Toolbar labels | 13 px, weight 500, selected segment 600 |
| Counts and metadata | 12 px with tabular digits where values change |
| Captions | 11 px for secondary detail |
| Standard button and segment | 28 px high. The segment track includes padding and a border around this hit area |
| Control corners | 7 px radius |
| Spacing | 4, 8, 12, 16 and 24 px by role |

Use the same labels, selection states, control order and shared components on tablet where the feature exists. Keep [tablet sizing](../../_tools/app/mobile-client/graphite.css), touch targets, bottom navigation, portrait scrolling and gestures.

## Review

Compare affected views at 1120 × 705 and 1360 × 820 in the PC preview. Check a collapsed sidebar or a narrow toolbar when it changes which controls are available. Verify the active selection, label alignment, focus return and overflow in the affected workflow. Run the focused behavior tests for changed interactions. For styling alone, inspect the rendered view.

Apple references include [Toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars), [Segmented controls](https://developer.apple.com/design/human-interface-guidelines/segmented-controls) and [Search fields](https://developer.apple.com/design/human-interface-guidelines/search-fields).
