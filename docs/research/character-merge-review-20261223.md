# Character folders in Assets: merging, assignment and navigation

**Status (2026-12-23)** — Interactive prototype reviewed. Collect feedback from normal use before deciding what to implement. No characters were merged.

## What prompted the review

In 리버스 → 전쟁, renaming 외형 · 검은 곱슬머리와 갈색 재킷 to 몰디르 hits a duplicate name. The [PC editor](../../desktop/src/promotion.slint) blocks saving. The existing [suggestion merge](../../_tools/app/src-tauri/src/library/character_suggestions.rs) handles a suggested tag and an existing character. This case involves two registered characters.

## Prototype flow

1. Offer **통합 검토** beside the duplicate warning. The user can return to editing without merging.
2. Show both characters with their current groups, image counts, reference counts and expandable thumbnails. Selecting **남길 캐릭터** determines which record, cover and settings survive. The arrow points to that record.
3. Keep **최종 이름** and **최종 그룹** independent of that choice. Default to the existing 몰디르 record and the edited folder's group, 전쟁. Allow 그룹 없음 and any group in the series.
4. Preview the final path, incoming image count and unique total. Keeping the existing record adds six images. Keeping the edited record adds two. Both routes yield 리버스 → 전쟁 → 몰디르 with the defaults. **8장 통합** simulates the result. **선택 변경** returns to the choices.

## Read-only case study

| Measure | Edited character in 전쟁 | Existing 몰디르 in 그룹 없음 | Projected result |
| --- | ---: | ---: | ---: |
| Manually confirmed images | 6 | 2 | 8 |
| Registered or learned references | 0 | 0 | 0 |
| Estimated candidates for automatic reference selection | 3 | 1 | 4 |
| Recognition mode | Manual | Manual | Manual |

The eight images had distinct content. Two had multiple detected regions and two had only a whole-image region. The remaining four passed the initial checks against stored evidence. The prototype displayed four safety-rated thumbnails. Display eligibility and reference eligibility are separate checks.

The [background selection logic](../../_tools/app/src-tauri/src/library/character_reference_reinforcement.rs) needs enough eligible images to fill all five initial reference slots. With the evidence observed here, the combined character would stay in manual mode. Candidate counts can change as evidence changes. The background worker was not run for this projection.

## Proposed rules for review

| Data | Proposed handling |
| --- | --- |
| Confirmed assignments | Preserve manual confirmations from both records. Count a shared image once. Preserve unrelated group-picture memberships, album links and original files. |
| Corrections and estimates | Preserve rejection history, including corrections involving other characters. Give a manual confirmation precedence over a conflicting rejection for the merged identity. Reassess pending estimates against the merged character. |
| References | Combine distinct references from both records. Preserve selected person regions, user selections and exclusions. Keep linked images separate from registered references. |
| Automatic recognition | Apply the existing eligibility checks after combining the evidence. Changing the surviving record alone should not change the evidence retained. |

Suggested additional preview line for this case: **수동 분류 · 자동 보강 후보 4/5장**. Show a change in recognition mode when expected. Avoid an extra confirmation step for routine merges.

## Moving selected assets between character folders

**Reported issue.** Creating 페르히타 from two selected images in 리버스 → 중국 left both images in 중국. The December 23 audit found two manual assignments on each image, one to 외형 · 흑발·붉은 리본과 붉은 눈 and one to 페르히타. Both images appeared to show one person. The user wanted to move these two images and leave the rest of the original character folder alone.

**Requested default.** When correcting a character or creating one from a selection, move every selected asset out of the mistaken character assignment. The old group should stop showing those assets when no valid membership remains there. Keep album membership independent so an asset can still belong to multiple albums.

**Group pictures.** Preserve genuine co-appearances for 단체 그림. Keep the distinction between replacing a mistaken assignment and identifying another person in the same image. The interaction for that distinction remains open.

The December 23 read-only audit found 1,723 assets linked to multiple characters within the current series scope, including 521 in 리버스. Of the 65 prioritized for review, 40 had a solo signal and 25 had fewer tagged people than linked characters. Of those 65, 28 had reference or learning links. These signals guide review and cannot establish which links to remove. No bulk correction is proposed.

## Browsing a series with 20 or more characters

**Proposed PC interaction.** In the [series view](../../desktop/src/series.slint), the example 리버스 screen showed 133 characters and a persistent thumbnail row ending in +120. At **20 characters or more** in a series, keep the group row visible and hide the character row by default. Hovering over a group should reveal only its characters directly below the group row, without opening the group. Below 20, retain the current layout.

During review, check whether the pointer can reach a revealed character without the row closing or the grid jumping. Keep the 인물 view available to reach the full list, including characters without a group.

## Follow-up after use

For each reported issue, capture the starting folder, action, expected outcome and observed result. Group related issues before revising the flow.

Open decisions include how to handle a reference selected on one side and excluded on the other, and how to preserve user choices if the combined set exceeds the [25-reference limit](../../_tools/app/src-tauri/src/library/characters.rs).
