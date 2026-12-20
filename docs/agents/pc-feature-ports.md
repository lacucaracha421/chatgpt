# Port a Tauri feature to the native PC app

Use this guide for requested Windows PC ports to `gallery-native`. The [repository rules](../../AGENTS.md) and [desktop instructions](../../desktop/AGENTS.md) govern permissions, builds and commits.

## Define the run

- Name the requested outcomes in order. An audit number helps locate evidence. Include the action and expected result so another session can resume without the audit.
- Give each unit one user flow, or two closely related flows that share setup and can be verified together. Respect the requested order and dependencies. Where the order is open, prioritize blocked daily tasks and prefer a small flow with an existing backend and a safe fixture.
- For a Persistent run, work through the named units without pausing for routine decisions. Finish when the authorized outcomes are verified or the remaining work is genuinely blocked. Do not expand to the rest of an audit.

## Check the gap before editing

Inspect the current revision and local edits. Trace only the selected flow from its entry point through the handler to its visible result. Compare [Tauri](../../_tools/app/src/), [Rust/Slint](../../desktop/src/) and the [shared backend](../../_tools/app/src-tauri/) as needed. Check feature switches, launch options, permissions and alternate ways to finish the task.

| Finding | Action |
| --- | --- |
| Available in both clients | Record the working route and skip duplicate implementation. |
| Partly available | Describe the missing step and preserve the working path. |
| Available only in Tauri | Define the smallest observable result and how to check it. |
| Paused, restricted or intentionally different | Preserve the current policy unless the requested outcome changes it. Record the reason. |
| Evidence is insufficient | Check a safe fixture or trace the unresolved condition. Keep uncertainty explicit. |

For example, check the [scene search switch](../../_tools/app/nl-search-runtime/enabled.json) and its [runtime rules](../../_tools/app/nl-search-runtime/README.md) before relying on a registered search command.

### Example of a bounded first unit

Suppose the request is to open a character from Ctrl+Q. Trace [Tauri destinations](../../_tools/app/src/layout/navigationEntries.tsx) and [native search](../../desktop/src/find.rs). With two series containing characters of the same name, search for that name, distinguish the results by series, press Enter and verify the selected character's gallery. Keep the existing visibility rules. Track group and Extras destinations separately if they remain unverified.

## Implement and verify each unit

1. Write one acceptance check in the session scratchpad. Name the starting state, action and expected result. Include reopening only when persistence is part of the flow.
2. Reuse native navigation, controls and shared services. Keep unrelated cleanup out. If a shared contract must change, check existing callers, preserve compatibility and include the affected suites. Follow the [shared UI rules](../../DESIGN.md#12-foundation-pc-and-tablet) for shared screens.
3. Use an isolated fixture and settings for state changes. Follow the [focused gallery checks](../../desktop/README.md#choose-a-focused-check) and [repository verification rules](../../AGENTS.md#verification). Reuse valid results. A build alone cannot establish the visible outcome.
4. Review the actual diff. [Commit each verified unit locally](../../AGENTS.md#local-commits), check the committed paths and remaining edits, then continue with the next requested unit. Installation, deployment and production writes retain their separate permission boundaries.

## Work with Gemini

When collaboration is requested or appropriate, group the meaningful design decisions, wording or uncertain cases into one short brief through the quota-aware `gemini-collaboration` skill. Use synthetic examples. Keep source, logs, private data and chat history local. Check proposals against the actual clients. The coordinating agent owns implementation, review, verification and commits. If consultation is unavailable, follow the skill's fallback and report who contributed.

## Resume without repeating work

On a repeated failure, isolate the cause and change the approach. If a decision, permission or technical dependency blocks one unit, identify the exact missing input. Continue independent authorized work when safe. Keep incomplete edits separate from verified commits.

Update these five lines in the session scratchpad after a commit, a skipped item or a blocker. Include them in a handoff if the session changes.

```text
Revision and outcome — commit or current HEAD, flow, result
Evidence — source paths, checks, binary and fixture if run
Unverified — remaining behavior or environment
Blocked — reason and affected units, if any
Next — next authorized action and relevant local edits
```

On resume, compare the checkpoint with HEAD and the working tree. Recheck changed assumptions and invalidated results. Keep the existing [backlog](../roadmap/lakomics-backlog.md) as the product record.
