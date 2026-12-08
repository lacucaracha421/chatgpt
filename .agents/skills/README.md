# Lakomics Project Skills

This is the project-local skill collection for Lakomics. `AGENTS.md` remains the common policy authority, subject to host instructions and the current request.

## Available skills

| Skill | Use when | Do not treat it as |
| --- | --- | --- |
| [lakomics-development](lakomics-development/SKILL.md) | Locating component contracts, references, and checks | A replacement for current code, accepted ADRs, or product documentation |
| [ui-ux-pro-max](ui-ux-pro-max/SKILL.md) | Designing, implementing, or reviewing Lakomics UI/UX, accessibility, interaction, and visual polish | Permission to replace the product design system, install UI frameworks, or edit during a review |

## Maintenance

- Skills live in `.agents/skills/<name>/SKILL.md`. Paths inside a skill's Markdown links resolve relative to that skill; repository paths resolve from the checkout root.
- `lakomics-development` is project-specific guidance derived from repository instructions and documentation.
- `ui-ux-pro-max` is adapted from [nextlevelbuilder/ui-ux-pro-max-skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/tree/de5f12b400775997d213524ef02a7c7d2746806f) (MIT terms in [LICENSE-UI-UX-PRO-MAX.txt](LICENSE-UI-UX-PRO-MAX.txt)) and tailored to Lakomics's design language.
