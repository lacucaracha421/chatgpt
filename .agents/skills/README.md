# Lakomics Project Skills

This is the project-local skill collection for Lakomics. `AGENTS.md` remains the common policy authority, subject to host instructions and the current request.

## Available skills

| Skill | Use when | Do not treat it as |
| --- | --- | --- |
| [lakomics-development](lakomics-development/SKILL.md) | Locating component contracts, references, and checks | A replacement for current code, accepted ADRs, or product documentation |
| [lakomics-ui](lakomics-ui/SKILL.md) | Designing, implementing or reviewing the Rust/Slint PC interface | A general web design skill or permission to edit during a review |

## Maintenance

- Skills live in `.agents/skills/<name>/SKILL.md`. Paths inside a skill's Markdown links resolve relative to that skill; repository paths resolve from the checkout root.
- `lakomics-development` is project-specific guidance derived from repository instructions and documentation.
- `lakomics-ui` retains the [adaptation history](lakomics-ui/PROVENANCE.md) of [nextlevelbuilder/ui-ux-pro-max-skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/tree/de5f12b400775997d213524ef02a7c7d2746806f) (MIT terms in [LICENSE-UI-UX-PRO-MAX.txt](LICENSE-UI-UX-PRO-MAX.txt)) and uses Lakomics's existing design language.
