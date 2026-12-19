---
name: lakomics-ui
description: Design, implement or review the Lakomics Rust/Slint PC interface in gallery-native. Use for layout, styling, keyboard interaction, focus, motion and accessibility in this client.
---

# Lakomics PC UI

Use [lakomics-development](../lakomics-development/SKILL.md#choose-the-pc-client) to locate the feature. Keep reviews read-only unless repairs are requested.

## Find the control

- Start in [ui.slint](../../../_tools/app/scripts/perf/gallery/src/ui.slint). Follow the component import and its callback to the Rust owner. Check both the visible control and its input handling.
- Compare the same role in the expanded [sidebar](../../../_tools/app/scripts/perf/gallery/src/sidebar.slint). Reuse [Graphite](../../../_tools/app/scripts/perf/gallery/src/graphite.slint) and the [role rules](../../../docs/agents/graphite-workspace.md#corners-by-role). Inspect the surface that draws and clips the control.
- Follow [shared behavior](../../../DESIGN.md#12-foundation-pc-and-tablet) and [PC interactions](../../../docs/agents/pc-design-reference.md). Use Slint components for PC controls.

## Check the changed interaction

- For controls, distinguish hover, selection and keyboard focus. Verify the accessible role, label, enabled state and action. Escape closes the innermost surface and returns focus to a usable control.
- For navigation, preserve scroll, selection and search when returning. Keep existing content visible until its replacement is ready. Respect reduced motion.
- Inspect the affected Slint view at a relevant size. For behavior changes, select the [focused gallery check](../../../_tools/app/scripts/perf/gallery/README.md#choose-a-focused-check). Use the [UX checklist](../../../docs/agents/ui-ux-audit.md) for specific risks. Report the interaction observed and any limits.

[Adaptation history](PROVENANCE.md) · [MIT license](../LICENSE-UI-UX-PRO-MAX.txt)
