# Character folders in Assets: merging, assignment and navigation

**Decision (2026-12-23)** — Use the V3 prototype for PC Assets and the large-series rule below. These are interaction requirements. The prototype used local sample data and made no changes to the library. The case studies below describe the original review.

## V3 workflow

Start from the image the user is looking at. Keep the gallery position, selection and unfinished form when switching tasks. Keep the current view visible while loading. A single **분류 관리** entry opens one window with three destinations.

| Destination | Behavior |
| --- | --- |
| 옮기기 | In a character or 기타 view, default to **이동**. **추가** keeps the source for a genuine co-appearance. Show the selection and which links change or stay. Offer recent destinations, search within the series, and separate group and series 기타 destinations. For a move, selecting a destination or pressing Enter opens a review with the source, destination, image count and any reference impact. Confirm once to apply or cancel to keep the selection. Adding a link keeps its single step. If a name is missing, carry the query and batch into creation. |
| 캐릭터 | A selector opens an existing character. Its adjacent **+** starts a new character in the same form. Inherit the current group when possible and allow another group, 그룹 없음 or a new group. Share name, portrait, linked images and reference controls. Use **만들고 옮기기** or **만들고 추가** according to the batch action. A duplicate on creation offers the existing character. A duplicate on rename opens **통합 검토** in place. This also works without a group or selected images. The **옮기기** tab requires selected images. Confirm **만들고 옮기기** before replacing links. |
| 그룹 | Create, rename or dissolve a group and select members. Show **선택한 2명을 [중국]으로 [그룹 이동]** with the actual count and a destination-dependent 로/으로. Review the source, destination and character count before confirming a transfer between groups or removal to 그룹 없음. Explain what happens to members and group 기타 before dissolving a group. |

- **Entry and return.** Support C, the selection bar and the image context menu. Offer only the current group’s 기타 shortcut in the image context menu. Keep both destinations in the picker. E targets the current group’s 기타 or falls back to the series 기타. Normal completion returns to the same gallery. **창 열어두기** supports the next batch. Provide **실행 취소** for a completed change while the affected state is still current. Retain explicit warnings for operations that also move files between scopes.
- **Series.** Put **이름 변경**, **상단에 고정** and **고정 해제** on the series row's context menu in the main Assets sidebar. Unpinning restores normal ordering. Omit the series tab and hero image control from classification management. Keep existing artwork intact. Remove the redundant title count, search icon and duplicate creation and overflow controls. Keep destination search and global keyboard search.
- **Review.** Use Home → **확인** for automatic classification, similar images, new character proposals, duplicate review and excluded images. Allow all series or a single series. Keep an immediate path to resolve a duplicate during editing. The picker and Home have different purposes.
- **Thumbnails.** Show only the selected reference check at rest. Toggle it by clicking the image. Reveal **…** on hover or focus. Right-click or **…** opens enlargement, representative-image selection and unlinking, with shared membership details when relevant. Keep the large portrait in the form.

### Correcting a misplaced reference

Only show the impact when a move removes an active source reference. Preview both counts and the resulting recognition modes in the form. A reference moved into a newly created character starts checked. Deselecting it changes the destination's references only. An addition keeps the source reference. Apply the source correction and destination change together, preserving unrelated links, reference regions and manual choices.

The simulated example moves two of 몰디르's six references to a new 페르히타. The counts become four and two. With the five-reference minimum, both are manual. This example is separate from the real zero-reference case below.

Keep prior automatic and manual classifications of other images unchanged. Do not infer causal impact or queue a retrospective review. The December 23 read-only audit found per-reference distances in 442 of 1,877 active automatic character assignments. S36 (1,065) and Claude (370) retained reference lists and aggregate results. Even a recorded match does not establish that removing one reference would have changed the decision.

## What prompted the review

In 리버스 → 전쟁, renaming 외형 · 검은 곱슬머리와 갈색 재킷 to 몰디르 hit a duplicate name. The original [PC editor](../../desktop/src/promotion.slint) blocked saving. The existing [suggestion merge](../../_tools/app/src-tauri/src/library/character_suggestions.rs) handles a suggested tag and an existing character. This case involves two registered characters.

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

**Group pictures.** One selection gets one action. **이동** replaces only the current source on every selected image. Keep other people and albums. If the source also appears, select that image separately and use **추가**. Do not split a batch automatically or add a per-image exception prompt.

The December 23 read-only audit found 1,723 assets linked to multiple characters within the current series scope, including 521 in 리버스. Of the 65 prioritized for review, 40 had a solo signal and 25 had fewer tagged people than linked characters. Of those 65, 28 had reference or learning links. These signals guide review and cannot establish which links to remove. No bulk correction is proposed.

## Browsing a series with 20 or more characters

**Approved PC interaction.** In the [series view](../../desktop/src/series.slint), the example 리버스 screen showed 133 characters and a persistent thumbnail row ending in +120. At **20 characters or more** in a series, keep the group row visible and hide the character row by default. Hovering over or focusing a group reveals only its members directly below the group row, without opening the group. Below 20, retain the current layout.

Allow the pointer to reach the revealed characters without closing the row or moving the gallery. Keep **인물** available for the full list, including characters without a group.

## Merge constraints

The PC editor stops before writing if the combined set exceeds the [25-reference limit](../../_tools/app/src-tauri/src/library/characters.rs), a reference conflicts with an exclusion, or the two records specify different person regions for the same image. Resolve the conflict on the original records and reopen the preview. Automatic selection between conflicting choices remains undecided.

## PC integration status (2026-12-23)

The [Slint panel](../../desktop/src/classification.slint) and its [controller](../../desktop/src/asset_actions/classification.rs) use the [native editor](../../_tools/app/src-tauri/src/library/home_editor/assignments.rs). The PC workflow is scoped to a registered series. No production records were changed during development.

- **Selection.** C opens the panel for the current selection. E uses the current group's 기타 when available and the series 기타 otherwise. The context menu also offers each destination explicitly. Recent destinations appear first within the session. After a move or addition, **창 열어두기** leaves a small control over the gallery for selecting the next batch.
- **Group changes.** The group list and open form share the updated destinations. Move any images in a group's 기타 before dissolving the group. Members become ungrouped. Undo is available for a member transfer while the matching group state is current.
- **Review scope.** Home → **확인** retains automatic decisions and proposals. The similarity picker accepts all series or a single series. A pair belongs to that scope if either image is in the series or its descendants, stopping at a nested registered series. For exclusions, choose a series to open its filtered gallery and restore items through the image menu.

- **Reference correction.** Read `referenceCorrection` from `choices`. Only after showing the impact of a move, send its revision as `source.referenceRevision`. [Creation](../../_tools/app/src-tauri/src/library/home_editor/assignments/creation.rs) takes the same source under `replaceFrom` with the original asset IDs. Omit the source for additions. Without the revision, a protected move still fails.
- **Group transfer.** Send `from`, `to` and `targets` to [`group-transfer`](../../_tools/app/src-tauri/src/library/home_editor/series/groups.rs). An empty group ID means ungrouped. The returned inverse goes to the same operation and checks both affected group revisions.
- **Move and add.** [`MemoEditor::assign_in_series`](../../_tools/app/src-tauri/src/library/home_editor/assignments/undo.rs) accepts one destination and up to 200 images. It can resolve an empty 기타 within the transaction. Keep the optional receipt in memory and pass it to `undo_assignment` once. A later correction invalidates the receipt. Creation, merging and cross-series file moves do not return this receipt.
- **Duplicate review.** Use [`merge-preview`](../../_tools/app/src-tauri/src/library/home_editor/assignments/merging.rs) with `seriesId`, `keepId`, `otherId`, `displayName` and an explicit `groupId` (null for ungrouped). Submit the same choices plus the returned `preview` to `merge-characters`. A changed preview requires a fresh review. Creation with a duplicate name should offer the existing character without merging.

### Verification on 2026-12-23

Temporary-library tests covered correction from six references to four, rollback after an invalid group selection, group transfer and reversal, duplicate merging with shared images and conflicting decisions, and undo after moving to 기타.

The Windows `gallery-native` release-profile test build passed the generated `--pc-check` and the [focused classification check](../../desktop/src/pc_check/classification.rs). The pointer moved from the group chip into the four-person preview and opened a character without shifting the gallery. Switching tabs preserved the name and selection. Moving an image and undoing restored its original relation. The general check exercised group creation, the draft's updated group list and Home's similarity scope picker. The generated `--desktop-check` passed before the Home picker switched to a read-only query.

The sidebar actions were checked in source. The native checks did not apply a real duplicate merge or replay a six-reference correction through the UI. The review data above remains observational. No installed executable was replaced.
