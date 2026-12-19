# Lakomics UI and UX inspection guide

Choose the applicable checks from this set of 120 for the path under review. Use the [Graphite sidebar](graphite-workspace.md#left-sidebar-reference) for visual consistency and [shared behavior](../../DESIGN.md#12-foundation-pc-and-tablet) for interaction. Check for clipped labels, obscured controls, lost selection and flashes from entry through return. The [Cassettepunk reference](theme-cassettepunk-spec.md) applies to retained screens only.

## How to run a review

1. Record revision and local changes, host, window, scaling, device, data and input. Name the task and the expected result. Trace all user interfaces involved, including the Companion, permissions and sync messages.
2. Walk the usual route first. Repeat the relevant part using keys or touch. Compare initial entry with a return. Use realistic long names, an empty state and a recoverable failure where the task supports them. Use isolated data for edits, interruption, retries and recovery.
3. On PC include the supported minimum window and a regular window. On tablet check portrait, landscape and system Back. Review the equivalent feature only where supported. A responsive preview cannot establish native focus, scaling, touch, device timing or assistive technology behavior.
4. Log each ID against a named case. Record **observed issue**, **source finding**, **verified sample**, **partial**, **untested** or **inapplicable** with evidence. A pass covers the named sample only. Keep observations distinct from suspected impact. Include the shortest reproduction, expected outcome, user cost, smallest correction and retest.
5. Rank by actual impact. **P0** means demonstrated loss or unintended disclosure. **P1** means a blocked route, wrong target or misleading completion with consequential risk. **P2** means a substantial obstacle with a workaround. **P3** means minor friction. Each row gives a starting priority if it fails. Record unknown frequency as unknown. Keep implementation tracking in the [existing backlog](../roadmap/lakomics-backlog.md).

The IDs and pass conditions below are local applications of published guidance. They do not certify accessibility or require a component library. Use the specific success criterion and its exceptions for a WCAG assessment. APG describes interaction patterns. Vendor advice is guidance for the matching platform or a transferable design principle. **L** marks a specific local convention. Use the current [PC references](pc-design-reference.md), [tablet contract](mobile-consumption-ux.md) and [preferences](user-preferences.md) when examples differ.

## Source key

| Key | Reference and scope |
| --- | --- |
| H1–H10 | [Nielsen Norman Group heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/) by published number and [evaluation workbook](https://media.nngroup.com/media/articles/attachments/Heuristic_Evaluation_Workbook_-_Nielsen_Norman_Group.pdf). Use for status, language, control, consistency, prevention, recognition, efficiency, relevance, recovery and help. |
| W | [WCAG 2.2](https://www.w3.org/TR/WCAG22/) followed by criterion number. See [text](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum), [control contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) and [target size with exceptions](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html). |
| AP | W3C ARIA Authoring Practices for [modal dialogs](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/), [menus](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/), [tabs](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/), [comboboxes](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/), [listboxes](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/), [buttons](https://www.w3.org/WAI/ARIA/apg/patterns/button/) and [sliders](https://www.w3.org/WAI/ARIA/apg/patterns/slider/). |
| MS | Microsoft Windows [keyboard interactions](https://learn.microsoft.com/en-us/windows/apps/develop/input/keyboard-interactions), [motion](https://learn.microsoft.com/en-us/windows/apps/design/motion/), [connected animation](https://learn.microsoft.com/en-us/windows/apps/develop/motion/connected-animation) and [page transitions](https://learn.microsoft.com/ko-kr/windows/apps/design/motion/page-transitions). |
| AH | Apple HIG on [loading](https://developer.apple.com/design/human-interface-guidelines/loading), [feedback](https://developer.apple.com/design/human-interface-guidelines/feedback) and [motion](https://developer.apple.com/design/human-interface-guidelines/motion). |
| GA | Google Android and Material guidance on [canonical layouts](https://developer.android.com/develop/adaptive-apps/guides/canonical-layouts), [navigation](https://developer.android.com/guide/navigation/principles) and [accessible targets](https://developer.android.com/guide/topics/ui/accessibility/apps). |
| C | IBM Carbon patterns for [search](https://www.carbondesignsystem.com/building-blocks/core/patterns/search), [loading](https://www.carbondesignsystem.com/building-blocks/core/patterns/loading), [empty states](https://www.carbondesignsystem.com/building-blocks/core/patterns/empty-states), [forms](https://www.carbondesignsystem.com/building-blocks/core/patterns/forms) and [notifications](https://www.carbondesignsystem.com/building-blocks/core/patterns/notifications). |
| G | Google web.dev on [interaction to next paint](https://web.dev/articles/inp) and [unexpected layout shifts](https://web.dev/articles/cls). Use their distinctions between feedback, completion and stability. A short trace is not a field metric. |
| L | [Lakomics design §10 and §12](../../DESIGN.md), [task preferences](user-preferences.md), [Works presentation](works-viewer-design.md), [feature responsibilities](feature-parity.md) and [measurement method](implementation.md#performance-work). |

## N · Orientation and return paths

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| N01 | Enter each top area from Home | Current area is visible and exposed programmatically | H1, W4.1.2 | P2 |
| N02 | Move from folder to child, then to parent | Title, contents and breadcrumb refer to the same location | H2, H4 | P1 |
| N03 | Compare primary destinations across screens | Frequent destinations stay in a predictable order | H4, W3.2.3 | P2 |
| N04 | Open a work from a shelf and go back | Return reaches the originating shelf and item | GA, MS | P2 |
| N05 | Open an Asset and exit after browsing | Scroll and keyboard context remain usable in the grid | H3, MS | P2 |
| N06 | Press Escape inside two layers | Only the top layer closes, preserving underlying context | AP, L | P1 |
| N07 | Use system Back from a tablet detail | The immediately preceding task reappears before app exit | GA | P1 |
| N08 | Compare equivalent PC and tablet actions | Terminology and action meanings agree for shared tasks | H4, L | P2 |
| N09 | Follow a shortcut or notification into a task | The destination identifies the item and offers a way back | GA, H3 | P2 |
| N10 | Seek help for a hidden or unfamiliar operation | An actionable cue or help is available in context | H10 | P3 |

## K · Keyboard, focus and semantics

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| K01 | Reach and invoke the primary action without a pointer | The task works with keys alone | W2.1.1, MS | P1 |
| K02 | Tab and reverse through a screen | Order follows the task without unreachable stops or traps | W2.4.3, W2.1.2 | P1 |
| K03 | Move focus near a sticky edge | Focus is visible and never completely covered | W2.4.7, W2.4.11 | P2 |
| K04 | Open a modal from a populated page | Focus enters meaningful content or a safe control inside | AP | P1 |
| K05 | Tab past both ends of the modal | Focus stays inside and the background cannot be operated | AP | P1 |
| K06 | Cancel the modal | Focus returns to the opener or a logical successor | AP | P2 |
| K07 | Open a menu by key, move and cancel | Expanded state, focus and keyboard dismissal agree | AP | P2 |
| K08 | Change a tab or equivalent composite by key | Current choice, focus and visible panel match its pattern | AP | P2 |
| K09 | Inspect names of icon buttons and inputs in the accessibility tree | Each action has a meaningful name including the visible label | W4.1.2, W2.5.3 | P1 |
| K10 | Read headings, regions and item groups with assistive technology | Order and relationships preserve meaning | W1.3.1, W1.3.2 | P2 |

## S · Find, filter and discovery

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| S01 | Invoke Ctrl+Q from a listing | Query field is ready for typing and scope is clear | MS, C | P2 |
| S02 | Type Korean text using composition and confirm a syllable | Confirmation does not prematurely open a result | H5, MS | P1 |
| S03 | Search for 마 and highlight 마음에 들어요 | Every matched and unmatched glyph stays legible on selection | W1.4.3, C | P1 |
| S04 | Arrow through results, then Tab | Keyboard focus, selection model and announced result stay coherent | AP | P2 |
| S05 | Activate a result by key and by pointer | Each method opens the indicated item once | H4, AP | P1 |
| S06 | Change the search scope while typing | Query survives and results reflect the active scope | C, H3 | P2 |
| S07 | Request more results in a group | The group and remaining extent are clear and reachable | C, H1 | P3 |
| S08 | Enter a query with no matches | The empty result is explicit and a route to revise it is clear | C, H9 | P2 |
| S09 | Replace a slow query with a newer one | A late response cannot replace the intended result | H1, H5 | P1 |
| S10 | Remove one applied search chip | The remaining filters and results stay consistent | H3, C | P2 |

## V · Legibility and comprehension

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| V01 | Measure normal labels on their actual backgrounds | Eligible ordinary text reaches 4.5 to 1 including secondary information | W1.4.3 | P2 |
| V02 | Measure large headings on representative backgrounds | Large text reaches 3 to 1 at 18 pt or 14 pt bold. Use V01 for smaller text | W1.4.3 | P2 |
| V03 | Inspect required control and state indicators | Necessary non-text cues reach 3 to 1 against adjacent colors where applicable | W1.4.11 | P2 |
| V04 | Compare current, selected, failed and disabled states in grayscale | Meaning survives without hue alone | W1.4.1 | P2 |
| V05 | Open a long Korean or Japanese name | The distinguishing text can be recovered from the item or detail | H6, L | P2 |
| V06 | Read a multiline work memo in a narrow window | Text wraps and the last line is reachable | W1.4.10, L | P2 |
| V07 | Compare dates, quantities and progress across a list and detail | Units and precision agree, unknown values stay unknown | H2, L | P2 |
| V08 | Inspect meaningful covers and decorative icons in the accessibility tree | The item is identifiable without duplicate noise | W1.1.1 | P2 |
| V09 | Increase text size to 200 percent in web content | Text and actions remain available, subject to criterion exceptions | W1.4.4 | P1 |
| V10 | Read a failure without technical context | Plain language identifies the task and a safe next action | H9, C | P2 |

## T · Target size and adaptive layout

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| T01 | Use PC at 960 × 640 and a regular size | Navigation and essential actions remain reachable without resizing | H7, L | P1 |
| T02 | Open a menu or picker near a window edge | It stays usable or scrolls to its last item | H3, L | P2 |
| T03 | Rotate or resize a tablet during a task | Item, editing context and route survive the change | GA, W1.3.4 | P2 |
| T04 | Open the software keyboard near the bottom | Field, confirmation and cancel remain reachable | GA, W2.4.11 | P1 |
| T05 | Inspect system insets and edge gestures | Content and taps avoid interception by system bars | GA | P2 |
| T06 | Measure adjacent web targets, including icon controls | At least 24 × 24 CSS px or a documented WCAG exception including spacing | W2.5.8 | P2 |
| T07 | Measure tablet hit regions, including compact controls | Check the local 44 minimum separately from Android's recommended 48 × 48 dp | GA, L | P2 |
| T08 | Perform a drag task without dragging | A pointer alternative exists where dragging is nonessential | W2.5.7 | P2 |
| T09 | Replace a swipe or pinch with a simple control | A single-pointer path exists for nonessential gestures | W2.5.1 | P2 |
| T10 | Press a control and move away before release | A mistaken press can be aborted or reversed where applicable | W2.5.2 | P1 |

## M · Motion and visual continuity

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| M01 | Record a Collection detail opening | Header appears once with no intermediate shell flash | MS, L | P2 |
| M02 | Return from detail by Back and Escape | The previous header never reappears after the shelf takes over | MS, L | P2 |
| M03 | Follow a shared cover in both directions | Recognizable art remains continuous without an unintended crop or double image | MS, L | P2 |
| M04 | Switch tabs or main screens and return. Also check folder or filter changes where relevant. | The previous view stays visible until the next is ready. Tabs and main screens swap immediately with no black or empty frame. | AH, L | P2 |
| M05 | Try selecting during that switch | No action can target stale content under a new label | H5, L | P1 |
| M06 | Move quickly through large images | A previously decoded image bridges loading without a blank | AH, L | P2 |
| M07 | Seek several times in a video | The last good frame holds until the final seek lands | AH, L | P2 |
| M08 | Enable reduced motion and repeat a detail transition | Optional movement stops, meaning and navigation remain intact | AH, W2.3.3 AAA, L | P2 |
| M09 | Revisit an already warm grid | Unnecessary replay does not delay access to tiles | AH, H7 | P3 |
| M10 | Watch for late images or counters while aiming at a control | The intended hit region stays put | G, H5 | P1 |

## P · Latency and repeated work

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| P01 | Trace an input through the first visual response | Record a distinct acknowledgement time before judging completion | G, H1 | P2 |
| P02 | Measure a first visit and a warm return to the same item | Record comparable usable-content times and explain extra waits | G, L | P2 |
| P03 | Type while a background job is active | Input and independent navigation stay usable | AH, H7 | P2 |
| P04 | Open a fresh view once fast and once slowly | Local content placeholder waits 300 ms on first load, with launch handled separately | C, L | P3 |
| P05 | Compare short and sustained operations | Transient busy text avoids a blink and sustained work becomes legible around 400 ms | AH, L | P3 |
| P06 | Observe a long import or upload | Progress reports real work or an honest indeterminate state | C, H1 | P2 |
| P07 | Scroll across a page boundary as an index arrives | One required page produces one effective request unless a retry is justified | H7, L | P2 |
| P08 | Follow one sync change to all visible indicators | Equivalent reads are shared and later real changes still refresh | H7, L | P3 |
| P09 | Return to an unchanged large listing | Unchanged work is reused while changed content invalidates stale data | H7, L | P2 |
| P10 | Leave during a slow task | Abandoned work cannot freeze the next screen or replace its state | AH, H3 | P2 |

## F · Feedback and empty states

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| F01 | Open an unconfigured or empty library area | Explain the missing content and provide a real first step | C, H10 | P2 |
| F02 | Fail a list read on initial load | The user sees a load failure distinct from a valid empty list | C, H9 | P1 |
| F03 | Refresh populated data while offline | Stale data is recognizable and recovery is available | H1, C | P1 |
| F04 | Save while disconnected | Pending, received and confirmed states reflect actual durability | AH, H1 | P1 |
| F05 | Trigger success immediately after failure | The original error and its recovery action remain accessible | C, H9 | P1 |
| F06 | Act from a shortcut in Settings | Outcome and next step are visible where the operation began | H1, AH | P2 |
| F07 | Wait on a disabled primary action | The prerequisite or reason for waiting is understandable | H6, H10 | P2 |
| F08 | Listen to a status update without changing focus | Assistive technology receives relevant updates without repeated chatter | W4.1.3 | P2 |
| F09 | Finish one item in a review queue | Next item and remaining count reconcile without a manual reload | H1, H7 | P2 |
| F10 | Make a bulk operation partly fail | Successful and failed items are distinguishable with a recovery path | C, H9 | P1 |

## E · Editing and error prevention

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| E01 | Fill an editor after placeholder text disappears | Purpose, units and constraints stay available | W3.3.2, C | P2 |
| E02 | Submit a plausible invalid amount or date | Specific correction is offered near the relevant input | W3.3.1, W3.3.3 | P2 |
| E03 | Edit a note, then immediately switch records | The last change is retained or recovery is explicit | H5, H3 | P1 |
| E04 | Add a multiline work memo and close the viewer | All lines reach the save operation once the edit settles | H5, L | P1 |
| E05 | Escape from an inline editor within another view | The inner edit cancels first without leaving the task | H3, MS | P2 |
| E06 | Activate a pending destructive or save control twice | Duplicate effects are prevented or safely reconciled | H5 | P1 |
| E07 | Select all in a partially loaded list | The label, count and affected set describe the same scope | H5, H1 | P1 |
| E08 | Start a destructive operation and inspect Cancel | Cancellation is genuine, or the UI clearly marks an irreversible step | H3, H5 | P1 |
| E09 | Remove a ledger row or other important record | Confirmation, review or a practical undo protects the user | H5, W3.3.4 | P1 |
| E10 | Leave an editor with a failed save | Entered content survives the correction or retry path | H9, C | P1 |

## R · Recovery and transfer

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| R01 | Find a failed send from Home | The original item, failure and retry are available together | H9, C | P1 |
| R02 | Reconnect during device discovery | Promised recovery occurs or a working retry retains the selection | H9, H1 | P2 |
| R03 | Retry a transfer after interruption | No duplicate delivery or false success occurs | H5, H1 | P1 |
| R04 | Reopen an interrupted capture | The original intent and retry scope remain identifiable | H6, H9 | P1 |
| R05 | Fail a refresh after a successful review decision | The committed decision cannot be applied a second time | H5, H9 | P1 |
| R06 | Restore an item from Trash | The item and destination can be identified before and after | H3, H1 | P1 |
| R07 | Encounter an unavailable external folder | The last valid location stays clear and retry or back works | H9, H3 | P1 |
| R08 | Inspect privacy-sensitive prompts before reveal | A deliberate action is required and ordinary feedback hides sensitive values | H5, L | P1 |
| R09 | Meet a permission or connection prerequisite | The prompt identifies why it is needed and what to do next | H10, H9 | P2 |
| R10 | Try a supported offline edit then reopen after reconnecting | The user can distinguish queued, reconciled and conflicting changes | H1, H9 | P1 |

## D · Media, reading and control

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| D01 | Open a grid tile with a known title | Viewer content and title match the chosen item | H2, H5 | P1 |
| D02 | Move to previous and next by keyboard | Direction and focused control are perceptible | MS, W2.4.7 | P2 |
| D03 | Leave focus on reader controls while idle | Essential focused controls remain visible through auto-hide | W2.4.7, H3 | P2 |
| D04 | Zoom a tablet image or page without multitouch | Enlarge and return to fit have an accessible alternative | W2.5.1, W2.1.1 | P2 |
| D05 | Open a portrait image in landscape and vice versa | Full-view proportions remain correct and navigation is reachable | GA, L | P2 |
| D06 | Encounter incomplete or failed media | Failure is distinguishable from an indefinitely loading original | C, H9 | P2 |
| D07 | Scrub playback by keyboard | The seek control exposes its value and supports adjustment | AP, W4.1.2 | P2 |
| D08 | Reach a manga page boundary | Position is meaningful and available navigation is clear | H1, H6 | P2 |
| D09 | Bookmark and revisit a catalog entry | The intended title is recoverable without repeating discovery | H6, L | P2 |
| D10 | Compare alternate work types in detail | The title and available actions reflect the selected type | H2, L | P2 |

## W · Workflow efficiency and consistency

| ID | Exercise | Expected outcome | Basis | Risk |
| --- | --- | --- | --- | --- |
| W01 | Count actions from Home to a frequent task | No redundant choice is required to enter the task | H7, H8 | P3 |
| W02 | Process two consecutive review pairs | One decision advances one pair without revisiting the queue | H7 | P2 |
| W03 | Open a folder with covers and count data requests | Each repeated request has a distinct user purpose | H7, L | P3 |
| W04 | Apply a batch classification or move | Destination and affected count remain visible before commitment | H5, H6 | P1 |
| W05 | Use an equivalent command from different entry points | Same command has consistent effect and feedback | H4 | P2 |
| W06 | Repeat a common action with a shortcut | Shortcut saves steps without interfering with text input | H7, MS | P2 |
| W07 | Select a destination through the Companion picker | Choice, active row and saved destination are identifiable | AP, H1 | P2 |
| W08 | Capture the same item again | Existing, pending and newly stored items can be distinguished | H5, H1 | P2 |
| W09 | Hand off from capture to library to tablet | The same item and classification reach the intended view once | H4, H1 | P1 |
| W10 | Retry only failed items in a batch | No repeated file picking or repeat work for successes | H7, H9 | P2 |

## Review record

Keep a dated result beside the other research. For example, S03 uses the selected album in Find. Capture the text and background of both the matched syllable and the rest of the label. Report the input method and measured contrast with the screenshot. A corrected preview and an installed desktop application require separate evidence.
