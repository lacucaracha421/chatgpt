# Character folders, games and Extras in Lakomics

This guide describes the Windows Rust gallery and its shared library rules. The 2026-12-19 browsing examples use PC build `match97` and its older label 기타 for the current 미등록 bucket. The active classification section covers the subsequent implementation. The proposed navigation changes remain on hold.

## Start with the user's task

Someone who collects pictures from many games may care about just one character in each game. They may also know which game a minor character belongs to without knowing the character's name or wanting to maintain a profile. Both are normal ways to collect.

In the current library, **Other Games (기타 게임)** is a folder registered as a series. Each game immediately below it in the sidebar is a **character group**. Expanding the series shows the games. Opening a game shows the images associated with its members. A group can exist with only an Extras bucket. The word “Other” in the parent name has no special behavior.

Here is a fictional collection using that structure. Indentation shows ownership. Only the series and game groups in this example appear as rows in the folder tree.

```text
Other Games (기타 게임)                 real folder registered as a series
├── Game A                             group
│   ├── Mira                           named character
│   └── Extras (기타)                  unnamed images assigned to Game A
├── Game B                             group
│   └── Extras (기타)                  no named characters yet
├── Ren                                character outside any group
└── Extras (기타)                      series-level bucket, no game selected
```

Mira's gallery answers “show me Mira.” Game A answers “show me everything assigned to this group, including its Extras.” The series answers “show me everything filed here, even images I have yet to organize.” These views can contain the same stored asset.

## What the objects mean

| Object | What it owns or represents | Consequence for the user |
| --- | --- | --- |
| Asset (에셋) | A library item with a stable identity and media file | It can appear in multiple galleries without making another copy. |
| Classification folder (폴더) | A node in the actual folder hierarchy. Assets have links to folders. | The user can file assets here and browse the subtree. The hierarchy is separate from directories on disk. |
| Registered series (시리즈) | A role attached to an existing classification folder | Registration enables characters, groups and series views. It preserves the folder and its children. A series can represent one game or several. |
| Character group (그룹) | A named set of targets within one series | It can represent a game, faction or other grouping. Its row opens a filtered series view. A group has no independent folder assignment for an asset and cannot contain another group. |
| Named character (캐릭터) | An identity in a series, optionally in one group, with a display name, membership and optional recognition data | A “character folder” usually means this character's gallery. The character can be managed manually. One image may feature multiple characters. |
| Extras (기타) | A special manual target for one series or one group | Each owner can have at most one. It holds images without inventing a person. It never serves as a recognition target or a source of training references. |
| Favourite character profile | A separate feature in Collections | Editing a favourite profile and correcting who appears in an asset are different operations. |

**Game affiliation currently follows the character or the Extras bucket.** If Mira moves from Game A to Game B within this series, images linked through Mira can now appear in Game B. Another character in the same image may still place it in Game A. Changing the group does not move the underlying file or rewrite the ordinary folder tree.

## How to browse today

1. In Assets, expand the registered folder in the left sidebar. Character groups appear as child rows alongside the real folder hierarchy. The sidebar's folder finder searches names in this combined list, including collapsed branches. With focus in the folder index, Ctrl+F opens the finder and Esc closes it.
2. Select the series itself to browse its scope. The gallery already has a horizontal shelf above the grid. At the series level it can show group cards, ungrouped characters, series Extras and ordinary child folders. The shelf can also show proposals while organizing images.
3. Select a group in the sidebar or shelf to open that group within the same series. Use **그룹 전체** for the group as a whole, or select a member or its Extras to narrow the grid. Use **분류 관리** to find a person by name when assigning images.

Real folders and group rows share a visual style but support different actions. A real folder is a file drop destination and can be pinned as a folder. The group row supports group editing and ordering. Dropping a file onto a group row is not a way to establish game membership. A right-click on a group opens its group controls.

### The meaning of each view

| View | What qualifies |
| --- | --- |
| All (전체) | Eligible assets filed in the series folder or its descendants, including items with no character assignment. |
| Unorganized (미정리) | Items in scope with no membership or reference for this series. Nested series, blocked folders and series exclusions are left out of this work queue. |
| Extras tab (기타) | A combined view of accepted Extras assignments from the series and all its groups, subject to scope and exclusions. It is not a single destination. |
| Extras card inside Game A | Only Game A's own bucket. This is the clearest place to start a correction or promotion when more than one bucket exists. |
| Review (확인) | Pending tag decisions and unresolved partial results. A pending tag can bring an image from outside the series subtree to review. |

These counts do not form a partition. A picture of Mira and a second character in Game A counts once for each character and once for the group. A crossover can appear in two groups. An image filed only in the parent can contribute to All without contributing to any group. Visibility settings and active filters can further narrow results.

For precise membership, the Rust character gallery combines accepted links, asset-backed reference images and learned references, deduplicated by character and asset. References alone need a folder link within the series subtree. An accepted link can also qualify when the image is filed in an ancestor folder. Group galleries take the distinct union of their members' eligible images, including group Extras. A series total therefore cannot be reconstructed by adding the rows below it.

## How images get classified

| User intent | Current route and result |
| --- | --- |
| Save a picture for later | Import it into the library. An import without a folder, such as a direct Lite Clip save, has no game assignment. Filing it in the series brings it into that folder's scope. |
| Track just one favourite from Game A | Create or use Game A as a group and add Mira to it. Select images and use **분류 관리** to assign Mira. The same images become reachable through Game A. A separate real folder for Mira is unnecessary. |
| Know the game but want no named character | Create a group with **그룹 만들기** if needed. It may start with only Extras. In **분류 관리**, check the destination path and choose **Other Games → Game B → 기타**. The window offers a bucket before it exists and creates it on assignment. |
| Know only the broader series | Use **Other Games → 기타** to deliberately set the image aside at series level. Leave it in **미정리** if it still needs attention. |
| Correct a series-level Extras assignment | Open the specific source bucket and use **옮기기** to choose the intended destination. Check the full path. A shortcut that sends an image to Extras derives its destination from the current context or source character. |
| Remove an association without teaching a negative | Use **이 캐릭터에서 빼기**, **기타에서 빼기** or **연결 해제**. Removing a link preserves the asset. A wrong identification and an ordinary unlink carry different review meanings. |

### Active classification

The [first-import policy](../../_tools/app/src-tauri/src/library/character_active.rs) uses the existing automatic analysis owner. A specific series limits comparisons to that series. With 넓은 폴더 인식 enabled, saving directly to a broader folder such as a game category allows the enabled series under it. An excluded folder, an original, a disabled series or an image with no folder is outside this route. Only generation-one ingestion evidence recorded under this policy can take the new route. Images already in a broad folder take the same route once, described below.

- A linked PixAI name scoring at least 0.85 and a positive appearance recommendation for a detected person can connect the image to that character. Separate people can all qualify. A full-image fallback cannot identify a person.
- Overlapping person matches stay pending. A collision involving different series keeps the proposed names for review. The regular check list groups candidates by photo within the selected scope. Switching candidates changes the displayed references. Holding the photo skips it for this pass without recording a rejection.
- When linked names identify one series but no person qualifies, use that series' 미등록. Without a linked name, a copyright tag at 0.85 or higher can identify a series if the same tag scores at least 0.85 on three distinct reference images and identifies only one series. All usable work tags must agree. Otherwise the existing unmatched rules apply, including an optional category fallback.
- A late automatic tag inbox import with recommendations enabled can complete the same decision, including after an automatic fallback. The worker rechecks the image identity, current scope, existing decisions and reference fingerprints. Manual corrections and rejections take precedence. Use 오분류 수정 for a wrong link.

The idle organizer gives older images in a broad folder one such pass when that folder has a fallback series and 넓은 폴더 인식 is on. It discards their old machine evidence and queues up to 32 at a time, one folder after another. Images with an accepted character, a manual placement, a completed review or an open recommendation are left alone. In a broad folder, rejecting a character only rules out that character. A dismissed series is never used as the destination. The [selection query](../../_tools/app/src-tauri/src/library/character_broad_backlog.sql) holds the exact conditions.

Automatic filing changes the classification link and records the initial folder. The original file stays in place. A virtual group is reached through its members. It is never the destination of a folder move.

### Reading the assignment window

**분류 관리** is the only assignment window. It shows a path so that identically named characters and Extras buckets can be distinguished. Recommended and recent choices can appear separately.

A choice applies at once and can be undone. To link several characters, use **추가** once for each. Assigning an image across series moves it to that series' folder, and undo returns it. Reordering a group inside the same series only changes presentation.

**An important limit for crossover art.** Accepting a named character clears that image's Extras membership in the same series, even if the character belongs to a different group. This is a neutral removal. For example, an image filed in Game B's Extras can lose that route when Mira from Game A is accepted. The current model cannot promise an independent, lasting game label through Extras. This matters if a future design offers a direct game picker.

### From Extras to a named character

Open a specific Extras bucket, select the relevant images and create the character in **분류 관리**, or choose a suggested name above the grid. Promotion creates a character, accepts the selected images, and removes them from Extras in one transaction. Other images stay in the bucket. A group bucket initially passes its group to the new character. A series bucket initially creates an ungrouped character.

The dialog also lets the user choose a different group. That change runs after creation. If creation fails, the original state is preserved. If only the group change fails, the character already exists and the app reports that outcome. Check its group before trying again.

Two separate rules use the number five.

- **Suggestion.** An unlinked, non-ignored PixAI character tag scoring at least 0.85 on five distinct eligible images in the same bucket can produce a suggestion. The suggestion does not create a character. An unnamed look-alike group from 외형 비교 also needs five images before the PC app proposes it. Smaller groups stay available to merge into a larger one.
- **Recognition after promotion.** Five or more chosen references enable recognition for the new character. Fewer references produce a manual character. Promotion alone does not schedule a historical comparison. Refreshing older unorganized images is a separate action.

Named characters can have artwork, references and mappings to automatic tag names. The organizer supports new-character proposals, linking a proposal to an existing character, and confirming automatic decisions. A suggestion, an accepted assignment and a reference serve different purposes. A user can keep a small collection manual.

### Structural changes

- A character can leave a group without leaving its series. Removing the last named member keeps the group if its Extras still holds images. If both are empty, the group can disappear.
- Explicit group dissolution preserves the named characters. It is blocked while the group's Extras contains images. Reassign or remove those links first.
- Moving a named character to another series, converting it to an ordinary folder and unregistering a series are separate management actions. Unregistering preserves folders and images. Extras cannot itself be converted to a folder, moved to another series as a character or mapped to a recognition tag.
- PC owns character structure and recognition. The tablet consumes a published view with distinct series, group, character and folder identities. It has its own supported correction flows. A PC sidebar change alone does not establish tablet behavior or prove that new data has been published.

## Proposed experience — on hold

The preferred direction in [GAME-BROWSE-001](../roadmap/lakomics-backlog.md#game-browse-001--browse-games-and-characters-from-the-parent-gallery) is to make the **parent gallery the reliable place to browse every immediate group**. The existing shelf is a starting point. The proposed change is to let the sidebar stay short while the parent remains complete and easy to scan, even for a user who has forgotten a game's name.

| Situation | Design outcome to explore |
| --- | --- |
| Dozens of small games | Open Other Games and browse the entire set above the grid. Offer search as a shortcut. Keep the selected destination visible when returning from a viewer. |
| One favourite dominates a game | Offer a direct route to Mira while keeping Game A visible as context. Preserve access to Game A's other images, including Extras. |
| Only minor characters from a game | Let the user choose Game B directly and show the destination as **Game B → 기타** before saving. Make the game visible again when browsing the image. |
| A minor character becomes a favourite | Keep the existing promotion flow and retain the game association. |

The main unresolved question is what “assign to a game” should guarantee. If it means “put this unnamed image in that game's Extras,” the existing model can support a clearer picker. If it means “keep this game attached even after another character is recognized,” the design needs an independent association or another explicit rule. Decide this before changing classification behavior.

No sidebar threshold, ranking rule, automatic regrouping or new game entity has been approved. A visibility change should preserve existing identities, memberships, search access and user order. Test the design with an Extras-only game, a game with one named character plus Extras, and a crossover image.

## Evidence and scope

The description above follows the Rust sidebar, series shelf, gallery queries, character picker and shared group and promotion rules. A read-only check on 2026-12-19 found nine groups under Other Games, including one with no named characters and another with one. The example names and arrangement are illustrative. This was a documentation review, not a fresh interaction test or a device sync check.

Optional references for maintainers are the [sidebar](../../desktop/src/index_tree.rs), [series membership queries](../../desktop/src/library/series.rs), [assignment window](../../desktop/src/asset_actions/classification.rs), [group rules](../../_tools/app/src-tauri/src/library/character_groups.rs), [Extras rules](../../_tools/app/src-tauri/src/library/character_extras.rs) and [tablet contract](mobile-character-contract.md).
