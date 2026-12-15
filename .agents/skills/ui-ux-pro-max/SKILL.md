---
name: ui-ux-pro-max
description: Design, implement, or review Lakomics UI/UX using its existing media-first design language. Use for layout, typography, accessibility, keyboard/touch interaction, navigation, responsive behavior, UI states, and visual polish on Desktop or Android; not backend-only work.
---

# UI/UX Pro Max — Lakomics Edition

Adapted from Next Level Builder's UI/UX Pro Max. Follow the current request and applicable repository instructions; this skill is a method, not authority to redesign the product. Repository paths below resolve from the checkout root; Markdown links resolve from this file.

## Choose the scope

- **Review/audit:** inspect the requested surface or diff read-only. Report concrete issues with file/line or rendered-state evidence, user impact, and the smallest useful correction. Separate observed defects from design suggestions. Do not repair unless asked.
- **Design:** propose the hierarchy, relevant states, interactions, and existing components/tokens to reuse. A small change needs only a short explanation, not a new design document or approval ritual.
- **Implement/polish:** complete the requested improvement in the owning UI. Preserve feature state, data contracts, and unrelated work; do not redesign neighboring screens.

Prioritize blocked tasks, accessibility, data-loss risks, and misleading states before visual polish. Do not activate this workflow for backend-only tasks.

## Ground the work in Lakomics

Start with [the documentation map](../../../docs/README.md), then load only what the task needs:

| Surface | References and ownership |
| --- | --- |
| Visual language | [Graphite sidebar, corners and states](../../../docs/agents/graphite-workspace.md#left-sidebar-reference), [shared behavior](../../../DESIGN.md#12-foundation-pc-and-tablet) and [Graphite tokens](../../../_tools/app/src/styles/graphite-tokens.css) |
| Desktop | [PC design reference](../../../docs/agents/pc-design-reference.md), [implementation rules](../../../docs/agents/implementation.md); `_tools/app/src/` |
| Android | [Mobile direction](../../../docs/agents/mobile.md), [consumption UX](../../../docs/agents/mobile-consumption-ux.md), [Android README](../../../android/README.md); `_tools/app/mobile-client/` and `android/` |
| Substantial Works/Collection changes | [Works handoff](../../../docs/agents/lakomics-works-handoff-v2.md), [PC design reference](../../../docs/agents/pc-design-reference.md), [Works viewer design](../../../docs/agents/works-viewer-design.md) |
| Terminology or authority-sensitive actions | [CONTEXT.md](../../../CONTEXT.md), the owning contracts and relevant Accepted ADRs |

Inspect the affected component, state owner and styles. Start with `_tools/app/src/shared/ui/` and `src/styles/controls.css` under the app package. Follow the base tokens, Graphite scope and client overrides through to the rendered control. Tablet reuses the shared foundation through `mobile-client/ui.tsx`, `mobile.css` and `graphite.css`. Current sources show implemented behavior. Design references describe intent.

## Preserve the product identity

These are guardrails summarized from the current design references, not a second token system. Read those references when exact values or behavior matter.

- Media and artwork dominate. Keep chrome quiet, dense, dark-neutral, and rectangular. Build hierarchy with surface value, separators, spacing, and typography before containers or decoration.
- Use the expanded Graphite left sidebar as the reference for corresponding rows, controls and selection states. Match [corners by role](../../../docs/agents/graphite-workspace.md#corners-by-role). Keep destinations in the index and actions in the [contextual toolbar](../../../docs/agents/graphite-workspace.md#toolbar). Check collapsed access where the controls move.
- Use the bundled Pretendard family for UI text and ordinary numbers, tabular digits for counts and the shared Japanese fallback. Use the client type roles and named spacing tokens. Keep specialized spine and technical fonts within their existing roles.
- Preserve distinct current-location, multi-filter, asset-selection, hover, pressed, disabled, and keyboard-focus states. Asset selection belongs on the image with its small marker, not a new border or metadata layout change.
- No hover/focus tooltips, including HTML `title`. Keep accessible names and keyboard operation. Expose necessary explanations and full truncated values in visible content or a click/keyboard-operated disclosure, not a hover-only substitute.
- No decorative gradients, glassmorphism, large rounded cards, glowing accents, routine shadows, springs, bounce, or gallery entrance choreography. Motion follows §12: 90 ms feedback, 140 ms open/close, 200 ms screen and segment transitions, `--ease-standard`, no overshoot; reduced motion turns it off.
- Preserve intrinsic media ratios and stable loading geometry. A grid layout difference between PC and tablet is allowed only when it serves touch or portrait width; record it as a tablet difference.
- Keep Works physicality type-specific: games use the approved neutral case; manga follows Paperback FINAL and bounded cached list rendering; ordinary video listings remain flat posters. Do not spread collectible effects into Asset tiles or ordinary controls.
- PC is canonical: design the screen on the PC first with shared components (build anything missing as a new shared component or variant), then bring the tablet along in the same round. The tablet differs only for touch targets (≥44), portrait width, gestures, bottom sheets, safe areas and system Back. Visual alignment does not add management features or write authority.
- Preserve the current React/Tauri/Android architecture and custom UI. No implicit Next.js, shadcn, Tailwind migration, GSAP, new icon/font package, persistence layer, or browser runtime.

## Work from a user task to a complete interaction

1. Identify what the person is trying to do, the affected surface, input method, and what must stay stable. Infer these from the request and code; ask only about a material unresolved decision.
2. Trace the shortest successful path. Keep the primary action recognizable and secondary controls near their context, without duplicating them across rail, index, and content.
3. Cover relevant states: initial loading, empty library versus no results, partial content, failure/retry, offline/stale data, selection, and disabled/unavailable actions. Do not invent timestamps, counts, progress, or successful persistence.
4. Preserve scroll, selection, query, and focus when opening transient controls or returning from a viewer. Nested Esc closes one innermost surface and does not cascade into deselection or viewer exit. Restore focus to a valid opener; non-modal panels must not trap focus or resize the gallery just by opening.
5. Reuse shared menus, dialogs, inputs, and panels before creating feature-local equivalents. Keep state in its existing owner. Destructive actions need clear scope and the established confirmation/recovery behavior.
6. Use concise, consistent product vocabulary. Label actions by their result; make errors explain a safe next step without leaking paths, credentials, or raw transport errors. Follow the existing UI language/localization conventions.

## Focused quality checks

Apply only the rows relevant to the changed surface; do not turn a spacing fix into a whole-app audit.

| Concern | Check |
| --- | --- |
| Accessibility | Semantic buttons/inputs, visible labels and accessible names, meaningful image alternatives, logical reading/tab order, visible unobscured focus, and no color-only meaning. Verify applicable contrast, typically 4.5:1 for normal text and 3:1 for large text; do not claim WCAG compliance from a checklist. |
| Keyboard/pointer/touch | Check a complete keyboard path and visible alternatives to gestures. Preserve the [PC measurements](../../../docs/agents/graphite-workspace.md#local-measurements) and tablet hit areas of at least 44 CSS px, including compact controls. |
| Layout/text | Inspect the affected [Graphite viewports](../../../docs/agents/graphite-workspace.md#review) and relevant tablet orientations. Check long Korean or Japanese labels, wrapping, scaling, safe areas and floating surfaces. Preserve navigation at narrow widths. |
| State/feedback | Differentiate no results, unavailable data, stale/offline content, and errors. Make asynchronous work and recoverable failures legible without moving focus or flooding live announcements. Preserve accurate pending/confirmed semantics. |
| Performance/motion | Preserve virtualization, thumbnail-to-original loading, cancellation, and bounded caches. No tile-by-tile live 3D contexts or per-frame gallery layout/shadow work. Respect reduced motion. Loading uses the shared §12 skeleton (content-shaped, slow breathing, appears after 300 ms); no spinners in content areas. |
| Native integration | Keep native drag regions away from interactive controls, one set of window controls, supported media protocols, and Windows/Linux portability. Browser mocks do not establish native or Android device correctness. |

## Verify and report proportionately

For purely visual edits, inspect the affected rendering and report the states and viewport checked. Skip automated tests and production builds unless the change carries compile or behavioral risk. Reuse evidence for unchanged inputs. If rendering is unavailable, state the limitation. Use available supported tools and respect host limits on persistent processes.

For interaction or component-logic changes, use the nearest existing tests and add realistic missing regression coverage. Separate source inspection, static checks, browser fixtures, native Tauri, Android device, and production evidence. Do not test by modifying the active library without separate approval.

Report what changed or was found, the task paths, evidence actually observed, and remaining gaps. A review does not imply repairs; installation does not prove host activation; screenshots alone do not prove keyboard, accessibility, or native behavior.

See [provenance and adaptation notes](PROVENANCE.md) and [MIT license](../LICENSE-UI-UX-PRO-MAX.txt).
