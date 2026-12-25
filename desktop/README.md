<a id="windows-gallery-trial"></a>
# Lakomics PC gallery (Rust/Slint)

This guide covers `gallery-native`, the default [PC development target](../AGENTS.md#repository-map-and-compatibility). The [Windows pilot results](../docs/roadmap/shared-native-ui.md#windows-pilot-results) describe earlier measurements. Follow the [component instructions](AGENTS.md) for Windows releases.

The gallery targets Windows only and has its own Cargo package. The window starts at 1280 × 800 and can shrink to 960 × 600. Automated comparisons still use 1280 × 800. The full PC build without arguments reopens the last library read-only or asks for a folder. Use `--demo` for generated media. An explicit library path opens a read-only session by default. The optional `home-account` feature reuses the desktop backend for Home, Notes and Assets. Optional editors can write to the library. Follow the [data rules](../AGENTS.md#data-credentials-and-user-work).

## Choose a focused check

For changes confined to this gallery, run the affected checks once.
The repository suite checks Korean copy, builds this package and runs its unit tests (`-Suite pc-app`). It does not open the app.

| Change | Check |
| --- | --- |
| Korean UI text | `node check-ui-copy.mjs` from this directory |
| Layout or styling | Inspect the affected view |
| Wheel motion or continuous gallery paging | `--scroll-bench` with a fresh output directory |
| Home, gallery, inspector, search or navigation | `--desktop-check` with generated media |
| Keyboard composition, title editing, asset management or playback | `--pc-check` with generated media |
| Catalog queries, eligibility or real file reads | `--library-check` on an authorized library |

For an isolated dense shelf check, set the child process variable
`LAKOMICS_CHECK_SHELF_PREVIEW` to a new output directory and run
`--library-check` with a prepared test library. This mode only checks
the shelf. Use a fresh profile at scale 1 with an asset and at least
twelve games with covers in the first group. It saves the initial and
hovered views, then checks that 감상 opens the hovered game. The images
contain the fixture's titles and covers.

The [copy check](check-ui-copy.mjs) flags conversational endings and retired
terms in quoted Korean strings in the PC client, its local crates and the
shared Home editor. Use short state labels, action verbs on buttons and
written sentences for longer explanations. Follow the [shared vocabulary](../DESIGN.md).
Review composed text in context, especially warnings and destructive actions.
Use [BusyDelay](src/busy.slint) for transient progress text. Keep action
guards on the actual operation state so a delayed label never delays input.

Rebuild the native binary once when required. Reuse existing fixtures and
results for unchanged behavior. For shared changes and releases, follow the
[repository verification policy](../AGENTS.md#verification) alongside these checks.

In 설정 → 라이브러리 → 백업과 복원, save a local metadata backup or
publish a server recovery point. Restore the selected local snapshot or
the latest server copy with managed media. Whole-database recovery runs
only after shutdown. It rechecks library identity, the selected snapshot
or server, and the shared authority guards. Existing snapshots are listed
even when an adopted domain blocks replacement. Use
`LAKOMICS_CHECK_TOOLS=backups` with `--pc-check` for local fixture recovery.

Use `--choose-library` to open the folder picker even with a saved library.
Explicit `--library` paths always take precedence. An empty folder requires
confirmation to create a library. In 설정 → 라이브러리 → 라이브러리 변경,
select another folder. The normal save guard must allow shutdown before
a new process can open it. The new window keeps editor and decoder options.
A shortcut that names a library continues to open that library. Use
`LAKOMICS_CHECK_TOOLS=library` with `--pc-check` for isolated setup.

Use 설정 → 라이브러리 → 메타데이터 가져오기 to inspect a folder with
one V3 `lakomics-x-metadata*.json` file. Review skipped files before
importing. Import reuses classification paths and may replace an exact
duplicate's source and collection date. The last inspected folder is
available for another scan in the same library. For the isolated import
check, use `LAKOMICS_CHECK_TOOLS=metadata` with `--pc-check`.

For the following `--pc-check` cases, set `LAKOMICS_CHECK_TOOLS` to one
value per process. Use a fresh output folder and a disposable profile.
The exchange and upload checks use generated data without live transports.

| Selector | Behavior |
| --- | --- |
| `system` | Machine profile, idle timer, power saving and Windows tray |
| `archive` | Folder previews, nested image and video counts, the viewer and recursive video filtering |
| `picks` | Archive sources, exclusions and reset |
| `activity`, `jobs` | Task controls, job history, local backup and exclusive optimization |
| `gif` | GIF listing under the image filter, playback in the viewer and the app information page |
| `upkeep` | Automatic metadata backup and expired Trash removal, about 70 seconds after the start |
| `issues`, `uploads` | Sync notices and local queue recovery |
| `exchange-settings`, `exchange` | Credential and firewall prompts, device selection, drops and transfer history |
| `pet` | Separate window, playback, placement and activity feedback |

The `pet` case uses the check directory for settings. Optionally set
`LAKOMICS_CHECK_PET_ZIP` to a custom pet archive to exercise drag and drop
and selection. The two PC clients share the selected pet and playback
preferences. Use 설정 → 시스템 → 펫 설정 to preview a motion independently
of what the pet shows on the desktop.

Set `LAKOMICS_CHECK_WORKS=1` for the collection editor and shelf checks
within `--pc-check`. They use an isolated catalog with generated works and media.

Set `LAKOMICS_CHECK_MANGA_EDITS=1` for a focused `--pc-check` with a
generated offline catalog. It checks hidden categories, blocked tags and
access to temporarily revealed editions, saved representatives and sidebar
pins, local folders, covers, session resume, import and cleanup without changing a user
library. With `LAKOMICS_CHECK_MANGA_EDITS=setup`, the same check uses a
generated VCK source and a fresh destination to exercise initial catalog
installation, Japanese checkpoint reset and remote cache cleanup.
Use `pick` for offline catalog reading from Home, per-edition bookmarks,
position updates, unavailable pages, resume and privacy.
Use the value `review` for a two-pair catalog with independent decisions,
or `recovery` to exercise local bookmark recovery without a server.

With the full build, set `LAKOMICS_CHECK_RELEASES=1` for a focused
`--pc-check` of new-volume confirmations. It creates a temporary catalog,
times three individual confirmations and one bulk confirmation, and checks
that scheduled books stay in place without rebuilding the list. This
measures local response through the UI model, excluding server sync.

Set `LAKOMICS_CHECK_ARTISTS=1` for the artist path in `--pc-check`.
The generated catalog checks member counts, splitting a merged account,
the resulting merge dismissal and removing a direct assignment.

Set `LAKOMICS_CHECK_CLASSIFICATION=1` for the Assets management path in
`--pc-check`. Its generated series has 20 characters. The check follows
the pointer from a group into its members, verifies the gallery height,
checks cancellation for character creation and group transfer, then
confirms an image move and verifies the restored link after undo. It
also opens a merge review for an ungrouped character without a selection.

Set `LAKOMICS_CHECK_CLASSIFICATION=bench` instead to time a generated
series with 145 characters and 2,881 images. The check reports first entry
and five rounds of character navigation, opening the picker, moving one
ingested image and undoing that move. It checks both affected counts.
`saved` ends when the panel closes. `move` includes the save and ends
when the gallery and shelf models are ready. The check polls every 16 ms.
Use matched runs for comparisons. The generated thumbnails share one
design and the fixture has no prediction history or server session.

Set `LAKOMICS_CHECK_REVIEWS=1` for the Home classification path in
`--pc-check`. It measures opening the list, judging the final image,
pressing Enter to return to the updated list and returning to Home.
This path also imports a generated tag database, checks the counts and
applies a fresh recommendation after verifying a stale preview is refused.
This path checks per-character history progress and pause controls too.
For the optional runtime setup probe, also supply absolute paths in
`LAKOMICS_CHECK_RUNTIME_PYTHON` and `LAKOMICS_CHECK_RUNTIME_MODELS`.
Point the child process's `APPDATA` to `<new check directory>/runtime-profile`
and pass the absolute check directory. The probe checks the worker's
readiness reply and verifies that an invalid model directory leaves the
previous settings intact. It never installs Python or models.
The normal run covers the separate series entry and judgment history.

## Windows releases

Use PowerShell 7.2 or later. Choose [focused gallery checks](#choose-a-focused-check)
and only the [repository checks](../docs/agents/implementation.md#project-health-commands)
that cover the change. Follow the [PC verification policy](../AGENTS.md#verification)
for shared code. Reuse passing results for unchanged inputs. Always check the
staged executable before switching installations.

In `desktop/`, build the native PC app in its reusable Cargo directory.
Keep the installed copy running during compilation and isolated fixture
checks. A build leaves the installed copy unchanged.

```powershell
cargo build --release --locked --no-default-features --features home-account --bin gallery-native --target-dir target
if ($LASTEXITCODE) { throw "Build failed" }
```

For repeated changes to the PC app, keep the same command and `target/`.
The [package profile](Cargo.toml) reuses optimized desktop code between
builds. The first build populates the cache. Changes to generated Slint
components can invalidate more of it than a text edit. The shared backend
and dependencies keep their usual release settings.

When a change is headed for installation, use this binary for focused
checks and staging. The installer copies it without recompiling. An
experimental `cargo rustc` invocation with different flags can replace
the binary in `target/release`. In that case run the command above again
before staging.

For an authorized local update, verify exit before replacing the installed
copy. Use `-WaitForExit` to stage and check the build while the app is still
in use. Follow the [installation procedure](../docs/operations/windows-desktop.md#desktop-app)
for this machine. The script stages the release binary, FFmpeg, licenses and
Python runtimes from `target/release`. It carries forward the trusted libmpv
DLL, sample clips, window size and three shortcut variants from the installed
copy. Supply `-BootstrapFrom <trusted-release-directory>` only on first install.

```powershell
./install-pc.ps1 -InstallRoot 'V:\Lakomics' -Check desktop
```

Use `-Check pc` for the broader input and playback check. The script runs the
selected check on generated media before switching directories, verifies the
installed executable against the build and keeps the last installation in
`Previous`. The taskbar stays pointed at `PC/gallery-native.exe`. On first
install, verify any external shortcuts separately and preserve their arguments.
For rollback with the app closed, move the failed PC directory aside and
rename Previous to PC. The shortcuts inside it target the fixed PC path.

Only use `-RetirePrevious` when authorized to retire an existing managed
Previous copy. Unknown files block retirement. Keep unrelated files, user
data and backups outside these directories. A failed check leaves the current
PC intact. Successful installation checks discard their temporary media and logs. Inspect the reported staging path before removing any failed run.

## Build and open the gallery

From `desktop` in PowerShell 7.2 or later, build the
release binaries. Generate the fixture once in a new directory. It takes
about 363 MiB for 1,008 originals and their thumbnails. On Windows, place the
trusted `libmpv-2.dll` from the Lite Play release next to `gallery-native.exe`.
FFmpeg with libx264 on PATH is needed for clip generation and the offline
soundtrack check. Non-Windows builds retain silent FFmpeg fixture playback.

```powershell
cargo build --release --locked --all-features
if ($LASTEXITCODE) { throw "Build failed" }
$fixture = Join-Path (Resolve-Path target/release).Path 'gallery-fixture-v2'
if (!(Test-Path -LiteralPath $fixture)) {
    & .\target\release\gallery-fixture.exe $fixture
    if ($LASTEXITCODE) { throw "Fixture generation failed" }
}
if (!(Test-Path -LiteralPath target/release/gallery-clip.mp4)) {
    pwsh -NoProfile -File .\make-clip.ps1
    if ($LASTEXITCODE) { throw "Clip generation failed" }
}
& .\target\release\gallery-native.exe --fixture $fixture
```

When launched directly, the native app looks for `gallery-fixture-v2` beside
the executable. Without it, the app repeats 28 embedded image pairs.
Use the wheel or click a date to scroll. Double click a tile or select it and
press Enter. Hold Ctrl and scroll to zoom. Drag to pan, press Left or Right to
change images and press Escape to return. Tab toggles the thumbnail strip.
Zooming in hides the strip until you return to 100%. Right click a tile for
viewer, favorites and privacy actions. Resize the gallery to change the
number of columns while keeping the current date in view. Closing a normal
window saves its size in `gallery-window-size.txt` beside the executable.

## Manga workspace

In the full PC build, open 망가 in the sidebar or use Ctrl+Q. The catalog
starts with 주간 인기 in Korean. Somi opens with 추천순 and 1개월, since
its site has no weekly ranking.
Switch between daily, weekly and monthly
popularity, latest posts and views. Ctrl+Q or Ctrl+F opens the search palette. Press
Enter to submit a title or a desktop catalog expression. The palette
uses the imported suggestion list and Korean tag translations. Choose a
suggestion by click or with Up, Down and Enter. A frequent tag or artist
adds a separate filter. Select it again to clear it. Manga lists show
60 works per page. Use the footer or Page Up and Page Down to navigate.
For more than five pages, enter a page number and press Enter. Changing
filters returns to the top of page one. The scrollbar works like the
asset and collection scrollbars.

The installed catalog, grouping rules, preferred editions, language and
visibility predicates come from the desktop library. A single click on a
catalog or local title opens a centered popup above the current grid.
The cover stays visible while the details on the right scroll through tags,
editions and publication data. After reading past the first page, select
the resume card above the grid or the page number in the popup to continue.
The grid shows up to four recent editions present on the current results
page. These shortcuts clear when leaving Manga or entering privacy mode.
Escape, the close button or a click outside returns to the same position.
Choose 보기 → 중복 후보 검토 in an editable catalog to compare two editions,
confirm a link, exclude a false match or separate a confirmed pair.
This view includes hidden titles and shows prior decisions. Saving a
decision revalidates the displayed evidence and updates the catalog grid.
The sidebar groups pinned filters separately from frequent tags and
artists. Choose 모두 보기 for the full section and 접기 to collapse it.
With `--edit-manga`, use the pin next to a tag or artist to keep it at the top
or remove it from the pinned group. Open 북마크 → 전체 to browse catalog
and Somi bookmarks side by side. Each pane scrolls and pages independently.
Tab switches keyboard navigation between panes. Switch to either source in
the sidebar or collapsed toolbar. The app remembers this choice. The interactive
window checks existing thumbnail files first and fetches missing covers
through the desktop catalog transport. It shares the original desktop
`cache/remote-manga/catalog-thumbs` store, so a restart can reuse covers.
Library checks stay offline and never populate this cache.
Separate workers handle local files and downloads. The window reuses up
to 48 recent catalog and local covers until eviction or privacy mode (F8).

The 판본 strip shows covers, page counts and languages. Select a cover
to switch editions in the current list without changing the stored
representative. In edit mode choose 대표로 지정 to remember the displayed
edition for its group or 자동 선택 to clear the preference. With `--edit-manga` in interactive
library mode, the cover corner and details can add or remove the exact
catalog edition using the desktop bookmark transaction and outbox. The
flag is independent of asset editing. The optional PC sync session below
drains the outbox. Library checks never enable edits.

In an interactive library with `--edit-manga`, the PC checks the installed
catalog's automatic update schedule at startup and once a minute. In
설정 → 망가, toggle 자동 갱신 and choose a 1, 6 or 24 hour interval.
Both languages use the same setting as the Tauri app. The updater uses
the configured server and saved credentials. **한·일 갱신** in the title
bar requests both Korean and Japanese immediately, regardless of the
selected language or automatic schedule. Hover over the button to see the
last result in this session. Reading continues while updates run.

If there is no catalog, choose VCK 폴더에서 가져오기 on 카탈로그. In
설정 → 망가 → 카탈로그 관리, install or replace it from a VCK folder,
reset the Japanese checkpoint or clear the remote manga image cache.
Replacement, reset and cache deletion each have a separate confirmation.
These controls require `--edit-manga`.

In 설정 → 망가 → 숨김 관리, hide categories or block individual tags by
namespace and value. Right-click a detail tag to toggle its block.
보기 holds the catalog language and 숨김 포함, which also lists hidden editions for this visit. Leaving the manga
workspace or entering privacy mode resets this temporary view.

With `--edit-manga`, choose this PC's 망가 폴더 under 설정 → 라이브러리.
A path from a different machine is informational. The folder selection and
the scan are separate actions. In 망가 → 로컬 use 폴더 스캔 to index folders,
보기 → 썸네일 갱신 to refresh all covers, or the refresh icon on one cover to
update only that title. A failed refresh can be retried from its status row.
보기 → 폴더 정리 checks for missing folders. Select the entries to remove and
choose 백업 후 정리. The service rechecks the folder identity and missing
entries and takes a verified snapshot before removing local metadata.
It preserves files and catalog bookmarks.

Under 로컬 → 보기 → 북마크 복구, compare local titles with the installed catalog.
Register exact matches in one confirmed batch, including titles that are
already bookmarked. Choose a historical successor or a suggested work
individually. Linked entries leave the local list and stay out on rescan.
The source files and existing bookmarks remain intact. 원격 ID 확인 only
looks up unresolved IDs on the configured server and imports matching
catalog records. It does not register bookmarks.

Drop folders or ZIP/CBZ files on 로컬. Review the batch and choose 가져오기.
Folders move into the configured manga root. Archives are extracted and
their sources stay in place. The status bar can undo the last successful
batch, retry just the failures or send unchanged source archives to the
Recycle Bin explicitly. Closing it keeps the originals and ends undo.
A new successful batch replaces the previous undo action.

Open a catalog or local title and choose 읽기 or press Enter. The catalog
reader uses existing page files first, then the desktop resolver and its
configured source. Fetched pages and manifests stay in memory. 로컬 lists
indexed series by modification date. Select a folder on the left or from
전체 폴더 when the sidebar is collapsed. Sort by title, author or page count
and search by name or Korean initials. The PC manga root supplies covers
and pages. For a local title with a gallery number, use kHentai에서 열기
on the reader toolbar to open that original in the default browser.
The detail view checks local data immediately. In online mode,
leaving a catalog detail open for 250 ms starts preparing the first three
pages. The configured server can return those pages before it finishes the
full list. The reader keeps the catalog count until the complete list arrives.
Closing the detail or changing editions drops that preparation.
The manga reader uses Lite View's queue and cache with the manga page
decoder. Cached pages appear immediately
and the previous spread stays visible until both new pages are ready.
Once reading starts, catalog titles share a single manifest between six
workers and prepare up to seven following pages in single mode or eight in
spread mode. Local titles prepare one adjacent spread. Cache targets are
256 MiB for catalog titles and Somi and 128 MiB for local titles, with at least
two entries retained when available. Images held by the UI and active
decodes can use more memory.

All three sources share a reader that fills the app window. Moving the
pointer reveals the controls for 1.5 seconds. Only the controls fade out,
and the cursor stays visible. Move to the top or bottom edge or press Tab
to keep the controls visible. Move to either
side to reveal the available arrow there. The controls stay visible while
adjusting the slider or reading settings. Drag the title to move the window.
Reading starts right to left.
Use Left and Right, either half of the canvas, the wheel or Page Up and
Page Down to turn pages. While a spread loads, the wheel queues up to six
turns in order. Reversing direction cancels queued turns. A slower turn shows
the requested position in the bottom margin. Drag the bottom slider to preview a page number
and release to jump. V toggles two pages. The settings menu controls
direction, a separate cover, margin and gap. The interactive PC app saves
these choices with its view settings on exit.

T opens the page list. Select a thumbnail or use the arrow keys, Home,
End and Enter. Only the visible rows request previews. Browsing this list
does not save a reading position. Escape or mouse button 4 dismisses the
menu or list before leaving the reader. F8 clears both pages and previews
and cancels pending results.

소미 and the 소미 section of 북마크 use the desktop board and profile.
Select a period to rank posts by votes, or choose another order. A single
click on a post opens its saved page. Back returns directly to the list.
Deleted bookmarks stay removable without fetching their covers. The menu
offers 새 글 확인, 전체 목차 다시 점검 and 로그아웃. When a profile is
missing, 코네 로그인 opens the desktop sign-in window. Index pins are
read-only and the two bookmark sources are separate views.

Opening the board prepares the existing hidden transport without opening
a post. If a cover request discovers a new first post, the unfiltered
latest list refreshes while still at the top. Opening a post resolves the
saved position before requesting both sides of a spread together. Six
workers prepare up to seven more pages in single mode or eight in spread
mode. These requests require the post's existing unexpired page list.
They cannot open an article or advance the saved reading position.

The interactive PC build starts its own executable with `--somi-worker`
on demand. This internal mode runs the existing Kone transport and Somi
index in their Tauri event loop. The UI exchanges commands, bounded metadata
and image bytes over inherited pipes. Request IDs let image transfers finish
independently while edits stay ordered. Cookies and signed URLs stay in the
worker. Board access requires neither a TCP listener nor a profile copy.
Interactive operations can refresh board entries, availability, thumbnail
files and page counts. With `--edit-manga`, turning to a successfully
decoded page saves the reading position and the bookmark controls update
the desktop Somi index. The standalone worker has no active cloud library.
When PC sync is enabled, the parent reconciles saved posts and reading
positions for the existing signed-in profile. This does not open posts.

Set `LAKOMICS_CHECK_WORK_COVERS` to comma-separated collection IDs for
`--library-check` to decode specific covers at the new-volume shelf size.
It prints the dimensions without logging the titles or IDs.

Set `LAKOMICS_BENCH_LOAD=1` with `--library-check` to time loading only:
blank tiles and the time until none are blank for start, scrolling and folder
switches, then the reads behind the side panels. It is read-only and quits
when finished. Compare two builds only with the same optimization level.
Set it to `memory` to repeat scrolling, full-size pictures and videos in an
off-screen window. It prints a line after each round; watch the process from
outside, since memory should settle instead of growing with every round.

Set `LAKOMICS_CHECK_MANGA=1` for the full build's hidden `--library-check`
to exercise the installed catalog, saved works and local series. It uses
only existing thumbnails and prints aggregate results. Also set
`LAKOMICS_BENCH_MANGA=1` to time the first twelve covers on entry and
reload. Each Manga tiles line reports the source, visit, available cover
count and microseconds until all visible requests finish, including misses.
For the first local title with at least nine pages, the hidden window
repeats five opens and four forward turns per open in each mode. It waits
250 ms between turns for the first two runs and 60 ms for the next three.
Each Reader line gives the
spread flag, zero-based page, number of cached pages and microseconds
until the UI receives the decoded images. This excludes rendering and
display latency.

The generated `--desktop-check` covers navigation, suggestions, edition switching,
single and paired pages, direction changes, the page list, the Somi
period switch, direct return from a Somi post and privacy without opening
a real catalog or a signed-in session.

## Home calendar

Choose 홈 in the sidebar to browse local collection dates. The month grid
starts on Sunday and shows six weeks. The agenda lists releases, memo dates,
holidays and sample charges. It lists all releases for a day even
when the month grid only has room for a summary. Use the month heading to pick a year and month,
Page Up or Page Down to change months, Home for today and End for the most
recent saved day. Arrow keys move by day or week in the grid. The previous
and next saved day buttons skip dates without eligible images.

Open 저장한 이미지 or press Enter to browse the selected date. The small
chevron beside the count expands up to nine previews. Click a preview
to go directly to that image. The toolbar arrow returns to the
calendar. Escape and mouse Back close the innermost surface first. Press I
on Home to toggle the day panel and F8 to hide counts and previews.
Ctrl+Q accepts saved dates such as `2026-10-30` or `10월 30일`.

On a writable PC the received product code count opens 받은 품번 on the
AV shelf. Safe mode hides this row. With server sync enabled, 처리 대기
opens 연결 in Settings. Its count comes from the existing status watcher.
A dash means the count has not been established. Empty queues are omitted.

The generated gallery uses October 31, 2026 as today. Library mode uses the
PC's local date. Counts include only eligible images from the trial. The
sidebar opens release dates, manga releases and the album. Generated media
includes five example cards. With a real library, both album shortcuts show
the configured server. HTTPS is supported, as is a shared IPv4 address
when Windows routes it through the Tailscale adapter without an HTTP proxy.
Opening the album loads the kept cards. The Home card pack requests the
pack list instead. Each visit reads every page of one album revision and
shows each character at the highest matching tier, grouped by series. The
left list and the tier buttons filter the loaded cards. Only tiles near the
screen are painted, and about 240 faces stay in memory. Select a character
for other tiers, first draw, card back, original asset and character folder. 원화 보기 uses the local image or a
signed remote ticket when needed.

Card faces follow the finished React design (`_tools/app/src/cards` before 2026-12-24). `home_album/face.rs`
composes the 630 x 880 plate, backdrop and tier materials off the UI thread. N, R
and SR use a matte. SSR, UR and LR fill the card and lift a separated subject out of
the art. This PC's cutout cache is tried first, then the server's signed copy. A
failed separation keeps the illustration. Only UR and LR may leave the frame, and
only with clear room above the head. Lists use one half-size picture. The opened
card loads full-size layers for pointer light and parallax. Names, tier and serial
are live text. With asset editing enabled, trash and
restore move all copies of one tier. Pack mutations also require asset editing.
Choose 카드팩 to request the sealed packs and unfinished results from the
displayed origin. This also wakes the cutout job. Before connecting, the Home shortcut uses already loaded
day previews. Once connected, the wrapper uses up to seven images from the
server's daily cover, preferring local thumbnails. Safe mode hides this art.
Click a sealed thumbnail for the large preview. Tap the seal, press Enter or
Space, or drag the seal to the right to open the pack. A short, slow drag
snaps back without opening. The 개봉 button starts the same tear directly.
The Home pack takes about 70% of the free sidebar height, below the quick memo.
The five cards rise out of the wrapper and spread face down. Reduced motion
shows the results immediately. Turn individual cards, reveal all but the
best, or skip the animation. Resting on a hidden SR or better card hints at its
tier. 모두 공개 turns the lowest tier first, 200 ms apart. SR and above flash when
turned, and an LR card plays its own scene. The finished row lists tier counts
and new cards. Select cards and confirm the keep,
choose 나중에 or explicitly finish without keeping any. Opening and keeping
use separate retry IDs stored under the desktop configuration directory
before the request. The service owns the result. The local record contains
pack and retry IDs, never artwork or account credentials.

링크 보관 uses the original text note and its JSON list. Paste an HTTP(S)
address, drop browser text on the drop label or drag a Windows .url shortcut.
Titles and pictures use the existing preview service. Only 이미지를 에셋으로
imports a picture into 기타 and requires asset and memo editing. Removing the
link leaves the imported asset in place. Generated media does not fetch URLs.

In scratch mode the quick memo and date drafts stay in memory until exit.
Choose 원본 보기 to read existing notes, checklists and charges through
the desktop credential backend. 가계부 stays in the day panel whenever the
library has one. Open it for the selected month's income and spending, the
day's entries, upcoming payments this month and all active subscriptions. 금액 숨기기 also masks calendar and payment amounts.
Home omits secret, concealed and deleted notes.
The pilot cannot read the original browser's preferred quick memo ID and
uses the oldest visible text note titled 빠른 메모.

With `home-account`, append `--edit-memos` after `--library $root` to
enable editing. Choosing 원본 편집 on Home or opening 메모 at the bottom
of the sidebar requests the desktop writer lease for an existing current
library. If another app owns it, the session falls back to reading.
Quick and day memos save through the original encrypted store after
800 ms of inactivity or when leaving the field. The editing session
survives tab changes. 임시 메모 returns to the separate scratch drafts.
F8 hides the data. An unsaved form stays masked until you return with F8.

If 메모 cannot open a vault on an edit-enabled PC, 메모 암호화 설정
can retry the device credential store or register an existing 64-digit
recovery key. For a new vault, confirm separate storage before registration.
In 메모 관리 choose 복구키와 QR 보기. The mobile QR encodes only the recovery
key. An existing device PIN is required when its session is locked.
Back, F8, minimizing and a five-minute timeout hide the key and QR.
The copy action attempts to clear its own clipboard entry after 30 seconds.
The desktop check uses an isolated test response and a private clipboard.

Use 메모 관리 → 암호 메모 to create a device PIN or unlock protected
notes. PIN 다시 설정 requires the recovery key. These notes have their own
list, editor and trash. Reveal one value for ten seconds or copy it using
the same clipboard protection. Saving or going back from an edit returns
to this list. 지금 잠그기, leaving the workspace, F8, minimizing and five
minutes of inactivity clear the private view and close the PIN session.
The PIN stays on this device.

In 메모, search by text or filter by label, pin, archive or trash. Choose
새 메모 to write or switch to 할 일. Save explicitly or go back to save.
Use 섹션 to add, rename, reorder or remove Markdown sections. Copy a
section or move a line by selecting 옮기기 and then a destination. Drop a
file or choose 파일 경로 넣기 to insert its path without importing the file.
목록에서 내용 숨기기 keeps only the title in the note list. Use 내용 숨김
to find concealed notes and restore previews. Home, links and global search
exclude concealed notes. Secret notes and calendar storage stay separate.
메모 관리 also exports encrypted .lakonotes backups (including trash, up
to 64 MiB). Import adds copies and requires the same recovery key.
Open 가계부 for subscriptions and switch to its 가계부 tab to add or edit
spending and income. A confirmed charge keeps its link to the subscription
when moved to another month. Price changes retain the earlier price up to
the effective date. Open 충돌 검토 from a conflicted quick
memo or open the affected note. Keep the local copy while loading the
stored server version. Acknowledge an automatic conflict copy to edit it.
For subscriptions marked 변경 충돌, open the version to keep, then choose
이 구독만 남기기. The other versions are removed together. Existing payment
records remain intact.

With generated media and `home-account`, the sidebar opens a disposable
encrypted notebook. The desktop check exercises these editors there
without accessing a real account or syncing.

동기화 shows the configured origin before connecting. Approval syncs the
whole encrypted notes vault, then syncs after edits during this connection.
Desktop machine settings, the existing account and its send restrictions
apply. No account or sync action is triggered by `--library-check`.

오늘 할 것 opens unfiled images, image comparisons and pending character
confirmations. The unfiled preview also opens the full unfiled gallery.
Back returns to Home. Pending captures open the connection settings.

오늘의 픽 shows up to three distinct works from locally indexed weekly
manga and bookmarks. Narrow the source to either list. The combined view
falls back to collection manga when the catalog has no picks. Replace one
card or the whole row. Exclusions last until reset or exit. Click a card
to inspect its cached information or open its collection detail. Enter
opens the first card. 바로 읽기 opens the regular catalog reader. With
`--edit-manga`, change the bookmark for the displayed edition or turn a
page to save a new position. An unavailable page does not advance it.
Back returns to the same recommendations or the selected detail.
The Windows player defaults to ready videos from
실사 and 애니메이션 under 기타. 출처 설정 selects one or more video folders
including their descendants. The choice applies to both modes until exit.
Choose a minimum length for videos or an upper
limit for shorts. Both start at 60 seconds, with exactly 60 seconds counted
as a short. Hover a video recommendation to preview it. Swap or exclude
individual cards. Move through shorts with Up/Down, Left/Right or the wheel.
The history follows the current source and threshold. Drag the playback
and volume controls, use Space to pause, M to toggle sound and F to like.
전체 뷰어 opens the library item in the regular viewer. Back returns to the
pick. Video exclusions last for the current selection. The generated library
uses a sample clip. External archive folders are not connected.

### Archive

Press Ctrl+Q for 파일명 · 태그. Use Tab or click a scope to filter the
sidebar tree (연결 폴더) or the current folder cards (하위 폴더).
Press Enter to apply the text or Escape to discard the draft.

Use a chevron to expand or collapse a connected folder without changing
the current listing. Click its name to open it. The sidebar remembers
expanded branches during the session.

Choose 서고 → 보기 to switch between original aspect ratios (비율 맞춤),
equal cells (격자), a list (목록) or a folder preview (분할).
Use two to eight columns.
파일명 표시 controls media captions. Folders always keep their names.
The PC saves these three preferences separately from the asset grid.
With multiple connected folders, 전체 서고 opens a combined listing.
Folder cards show up to five previews and separate image and video counts
including subfolders. Under 보기, use 컴팩트 to reduce the space taken by folders or
접기 to hide the cards. Popular tag shortcuts below the cards include
library-wide counts. Use 태그 for the full list and 모든 태그 to clear the filter.

Right-click a file or folder and choose 태그 편집. Check existing tags,
clear ones to remove and enter additional names separated by commas.
For multiple items, 태그 추가 and 태그 빼기 change just the chosen tags.

The viewer toolbar can toggle favorites and edit tags. The item menu
opens the file location or external application, copies the item to
Assets, or moves the source to the Recycle Bin. Copying and removal
require confirmation. Videos resume away from the beginning and end.
Choose 처음부터 on the resume notice to restart and reset the position.

### Release calendar and new volumes

Home and Collections both link to 발매 캘린더 and 신간. In the interactive
desktop session, the calendar groups upcoming games, movies and anime by
month and date. The past week starts folded. Use 관심 for the wishlist,
the bookmark on a cover to change it, and the cover to see dates and
notices. The calendar uses the desktop backend's local or account data.

신간 shows watched manga by region. Filled spines show available unowned
volumes, dashed spines show upcoming releases and a plain outline marks
unknown dates. The number of owned volumes is separate. Use the arrow by
the date for additional volume information. Open a work and go back to
keep the current region, search and scroll position. Opening a work leaves
its notices unread. 확인 marks that work's notices read. 모두 확인 asks
for confirmation and includes both regions, even during a search.

Choose 일정 목록 for the local agenda. Read-only sessions open this agenda directly.
Filter by period and type. The default order
shows today and future dates first, then past releases starting with the most
recent. Releases share a date heading with a countdown for future dates.
Choose a row or press Enter to open that day. In the day panel, click
a title to open its work or its calendar icon to browse the dates for
that work. The panel scrolls separately
from the calendar and its release section can be collapsed. Escape or mouse
Back closes the list. Ctrl+Q also accepts work titles and volume numbers.

This local agenda reads dated Korean volumes from watched Kakao series beyond
the owned count, plus collection games and films with exact release dates
through today. It excludes AV, legacy gacha, the server wishlist, notices and
covers. Choosing an agenda row never acknowledges an alert or edits the library.

## Collection browser

Choose 컬렉션 to browse local games, manga and films. The first visit opens
the game shelf, grouped by 닌텐도 and PS · Xbox · PC. Games, films and
manga open in 책장. Other views remain available in the toolbar. Hover
over a game or film spine to preview the work in its row. Select 감상 to
open it directly. Click a spine to pull out its cover and
click the cover or press Enter to open the work. Click empty space or press
Escape to put it back. In 보기, adjust the row size from 5 to 12, group
games by device or year, films by decade or director, and AV by performer.
Use the group shortcuts above the shelf to jump to the first work in a
group. A cover raised by the pointer settles back once the pointer leaves.
Turn on 고른 작품만 펼치기 in 보기 to keep 책장 to spines until you pick a work.
Press Ctrl+Q, Ctrl+F or / to filter the current category in the
search palette. Sort, its direction and status are in the title bar. A narrow
window moves them into 보기.
In the viewer, drag the cover to see the spine and back.
Opening manga from the shelf shows the volume strip by default. Use
권별 선반 숨기기 to give the cover more room.
When several performers share a work, it appears under each name but counts
once in the total. Sort by edit time, release date, date added, title or rating.
Choose either direction. Missing release dates sort last. Drag 보기 → 내 별점 to
match a half-star score exactly, select 미평가 for unrated works, or choose
전체 to clear the filter. Each type keeps its own layout, spine size, grouping,
sort and direction. A change is saved at once and restored on the next launch.
Search text, status and the rating filter start cleared. Films use flat posters. AV has a
separate shelf and stays out of Home and general search.
Leaving the AV shelf for another workspace resets the category to games.
With asset editing and a connected account, open 최애 캐릭터 from the
collection sidebar. Filter by container or series in the title bar. Click a
card to read its profile on the right, and double-click it or choose 편집 to
change the profile. Drag a card to reorder it, or use its context menu or
Alt with an arrow key, Home or End. Only the visible positions move. Hidden
entries keep their positions.
Choose several asset characters across searches and add them together.
A profile with no associated works can suggest a work with the same name
as its series. Select the suggestion and save to link it. 에셋 폴더 열기
opens the linked character inside its series.

Use 대표 이미지 변경 from a profile to choose from linked images.
A manually registered character accepts a file, Explorer drop or pasted
image instead. Move the picture vertically or use the slider and choose
바꾸기. A dedicated import is stored separately from gallery listings as
soon as the file is chosen. Cancel leaves the profile unchanged.
The editing check exercises a generated Favorites document offline.

Select manga and open 카카오 연결 점검 from the sidebar with editing
enabled. Browse unlinked works, missing volume ranges and exclusions.
Choose a work to edit its query and select series for connection. Excluding
a work preserves its volume range. Choose 다시 점검 in 제외 to restore it.

Open 받은 품번 in the AV shelf title bar to review received codes. Correct
failed codes, retry, open a LibreDMM source, step through found candidates
or confirm disposal. The list refreshes every five seconds while open.
Background reception and local queue processing use the existing idle
worker in writable sessions with `--sync-server`. They pause with idle work.
Choose 작품 선택 to create a work or search existing AV works. A different
product code prevents applying the candidate to that work. Check the
proposed changes, add genres and choose whether to link or create each
performer. Existing values are kept unless selected. Open 재킷 분할
to preview the selected jacket and move either guide by dragging or
one pixel at a time. Choose which faces to keep, use or remove. Confirm the summary
to apply. The PC check uses generated inbox rows and color charts offline.

On the AV shelf, 추가 registers a title and optional note without searching
an external provider. 배우 stays available beside it. Use 표지·전시 →
재킷 이미지 to preview JPEG, PNG or WebP files for individual faces.
Saving rechecks the file contents and the work revision. 선택 해제 clears
the selected face without deleting the original image. In 작품 정보,
choose 품번·출연자 편집 to update the code, label and series or edit credits.
Search for an existing performer or add one, reorder the credits and edit
the name shown on this work only. Existing director credits stay editable.
New credits are for performers only, matching the Tauri panel.
On the AV detail panel, copy the product code beside its value. Expand
관련 작품 for the same series, label and cast. Back returns from a linked
work to the previous one even when shelf filters exclude the target.
The performer page filters solo or joint appearances and orders works
by release date independently of the people index. The portrait and
its picker identify the selected source, including the Commons credit
and license when supplied. 원본 opens a validated HTTP(S) source.

Open 내 기록 in an existing work to update the play, viewing or collecting
status. A game can also record its owned device separately from the release
platforms. Choose 미입력 to clear either field. Each click saves one field.

The sidebar shows counts by type and opens 발매 캘린더 without leaving
the shelf. Select 쇼케이스 in the sidebar (in 보기 when collapsed) to see
only exhibited works of the current type in their saved order. The wall
shows 3 by 3 or 4 by 4 covers per page. Back returns from a work to the wall
and then to the original filtered list. When collapsed, the type filters move to the toolbar. Press Ctrl+Q
for shelf search, then choose 전체 검색 to search all destinations. A work
in the global search results opens its details. In Home, choose a release in the day
panel and then 작품 정보 to see that work.

In a normal `--library` session, opening Collections starts one background
pass over the current catalog. Leaving Collections cancels unfinished work.
Visible tiles can load independently. For games, manga and AV, the PC saves
the front cover, spine and two views of the model (angled and straight).
It also saves individual spines for the manga edition on the shelf.
Flat mode reads the front cover alone. The detail viewer renders the
artwork at full resolution on demand. The wide artwork behind a game or
movie is saved decoded, so it appears together with the page. Works without
one show a blur of their shelf cover.

The cache stores unencrypted RGBA previews, including AV, outside the library
under `%LOCALAPPDATA%\Lakomics\CollectionPreviews`.
Privacy mode hides works but leaves the files on disk. Reopening Collections
refreshes the catalog. Previews are reused only when print metadata and
source paths, sizes and modification times match. Removed titles may leave
unused files. The directory is disposable while the app is closed.

Run `gallery-native.exe --prepare-collection "<absolute library directory>"`
to build and verify all eligible previews before opening the window. This
reads the catalog and writes only to the PC cache. The command reports
counts per category and fails if a preview cannot be prepared. Fixtures and
`--library-check` bypass the disk cache.

Click a tile to open the full work view. Each viewer opens with the
bottom shelf collapsed. Use the button at the foot of the information
panel to show or hide it. The manga shelf shows covers from the current
work and edition. Other shelves show nearby works. Left and Right move
between works unless the manga cover shelf is open, in which case they
move between volumes. The information panel hides summaries whose letters
are mostly ASCII Latin.
Stored descriptions and jacket artwork remain unchanged.
Drag a book or case horizontally to turn it, even when open. Turning
stops at the back, 180 degrees from the front in either direction.
Reverse the drag to turn back. Click a case to open or close it.
Nintendo games use the red cartridge case. Other games and AV use the
blue disc case. The liner uses a center crop across both panels and the
spine, preferring alternate local artwork over the backdrop. Use the wheel
to zoom from 0.6× to 2.5×. Choose 정면으로 or press 0 to restore the front
at its normal size. F toggles 집중 감상, I toggles the information panel
and B switches between 스튜디오 and 아트워크. The artwork uses the selected
local hero or film backdrop, falling back to a soft cover background.
For a closed book or film, click the cover to enlarge it, then zoom and drag to pan.
For manga, press Space to open the book. Click the open spread
or press Space to return to the previous angle. Use the arrows beside
the volume number in 작품 정보 to switch volumes without leaving the work.
With a book or case open, mouse Back returns directly to the screen
that opened the viewer. Escape closes the book or case first. An enlarged
image still closes before the viewer. Selecting a release date opens
that day on Home. F8 clears the collection and detail
models and cancels pending covers.

The pilot shows public fields and locally managed artwork. If no
artwork is selected it can use a manga volume front or an eligible linked
asset thumbnail. It skips external source paths, private notes and
legacy gacha records. Missing covers leave the title and details available.
No changes are written to the collection.

### Right-bound paperbacks

The manga toolbar offers 책장 for a row of spines, 모델링 for angled books
that face forward on hover, and 평면 for flat front covers.
The default 책장 view groups spines by work using the
[desktop shelf layout](../_tools/app/src/collections/mangaShelfLayout.ts).
Long runs continue on the next board. The first available edition appears
on the shelf. When ownership is recorded, unowned volumes are dimmed.
Use 보기 to change book size. Click a spine to pull out the front cover,
then click the cover to open that volume or press Escape to put it back.
Click a title to open the first volume of its run.

The viewer lists linked covers in reading order within the local volume
range. Use the edition buttons above the volume number to switch printings.
Scroll the cover shelf or use its side arrows to browse longer series.
Only nearby covers and shelf rows are loaded. Switching manga views retains
up to 32 MiB of recent spine pixels until the collection is closed or refiltered.
Works without linked volumes use their representative image. The viewer pairs each
volume with its own ISBN, preferring Kakao over Aladin, and reads local
side and back scans independently. It never downloads scans. When artwork
moves between works, its original storage folder is eligible only if the
old collection no longer exists and the filename matches the linked ID.

The [desktop dimensions](../_tools/app/src/collections/mangaDimensions.ts)
provide the default 14 mm spine at 182 mm height. The viewer uses the
scan aspect ratio when available. The paper block, fore-edge and cover
follow the [bookbinding diagram](https://taiyoushuppan.co.jp/doujin/howto/vocabularybui1.php).
Missing scans use the volume cover and public work metadata. The open
spread is a title page and monochrome illustration derived from the cover.
It does not read or display story pages.

### Fallback back covers

A readable back scan takes priority. Otherwise the viewer fits the selected
hero or front cover to the jacket, adds the public overview when present,
and prints up to three distinct local screenshots from that title. Missing
fields collapse so that the art can use the space. The date stamp shows
the catalog release date. The viewer does not infer a barcode, age rating,
player count or hardware requirements.

The pale lower panel follows the layout of
[Switch 2](https://media.karousell.com/media/photos/products/2025/12/29/nintendo_switch_2_games__mario_1766991353_00bf37f3_progressive.jpg)
and [PS5](https://media.karousell.com/media/photos/products/2026/5/10/pragmata__ps5_game_r3_1778412574_a6e27b4c_progressive.jpg)
packages. The [PC example](https://i.ebayimg.com/images/g/HZQAAeSwjNRpG1rO/s-l1200.jpg)
uses a dark credit area. These photos guide the layout only. The viewer
uses local files and never saves the generated jacket to the library.

### Fallback spine references

A readable local spine scan takes priority. The fallback uses the
[original desktop marks](../_tools/app/src/collections/case/marks/) on both the
shelf and the rotating model. The following photographs informed the layout.

- [Switch](https://media.karousell.com/media/photos/products/2026/3/28/used_nintendo_switch_games_28__1774656514_64350ab2_progressive.jpg)
  uses a red field. The [Korean Switch 2 editions](https://imgur.com/9hEZ2HS)
  use artwork below the console mark, upright Hangul and rotated Latin text.
  Both templates keep the original desktop Nintendo footer.
- [PS4 and PS5 cases](https://www.carousell.sg/p/selling-ps4-ps5-games-1304403001/)
  show tall blue and white platform bands and artwork specific to each title.
- [Boxed PC games](https://forum.donanimhaber.com/koleksiyoncular-icin-kutulu-eski-pc-oyunlari--151790142)
  use a compact platform block and small publisher credit. Lakomics retains
  its Steam mark for PC as a design convention. This does not verify a store
  purchase or physical disc format.

The photographs are visual references only. The app uses the local cover
edge and catalog text without fetching images or inventing ratings or serials.

## Graphite workspace

The pilot shares PC color, typography, spacing and control roles in
`src/graphite.slint`. Keep the 32 px sidebar rows distinct from 28 px
toolbar actions. Use the same roles for the calendar, gallery and collection.

For visual comparison, set `$env:LAKOMICS_COMPARE_PC = '1'` in a temporary
PowerShell session before running the generated `--desktop-check` below.
It adds PNGs of Assets, the inspector, Home, the collection and a work at
1120 × 705 and 1360 × 820 logical pixels. Compare with the desktop preview
at those sizes. The two fixtures have different content. Judge alignment,
density and hierarchy separately from the particular covers and dates.

The Windows trial opens in Assets. Use the icon by the brand to collapse
the index or drag its right edge to resize it. Use the arrow beside a
folder to fold its children. With keyboard focus in the tree, use Up and
Down to move, Left and Right to fold or expand, and Enter to select.
Ordinary folders open with direct members. Folders containing registered series initially
include descendants. Use 하위 폴더 포함 or 이 폴더만 above the gallery to
change the scope. In a series parent, 이 폴더만 limits the grid to assets
assigned directly to the parent. The character strip and scope controls
stay in place so you can still navigate to characters in child series.
A series with character groups opens with everything. There 이 폴더만 leaves
only images that belong to no group and sit directly in the folder, including
those of ungrouped characters.
The media switch (전체, 이미지, 영상) stays in the title bar when browsing
folders. In empty results, 필터 초기화 clears the search and
result filters within the current location, preserving sort and rating.
Select 전체 in the sidebar to reset the location and filters. The four
sidebar counts show all eligible assets, artists, albums and unfiled
assets across pages. They follow the rating filter and stay in place
while you browse folders or search. Use Ctrl+Q to find a folder inside
a folded branch. The arrows by the folder heading collapse or expand
the tree. Subfolder covers and the parent link sit above the gallery.
Default series rows use a disclosure arrow or a dot. Custom icons and colors take
precedence in the tree. With the rating filter off, the index includes
empty folders and albums.

Opening a registered series shows the character shelf in place of the
ordinary subfolder strip. Select a group or a character to scope the
gallery. Back returns from a character to its group, then to the series.
Use the strip below the covers for all items, unassigned items, extras,
items needing review or exclusions. Counts reflect the series before
applying additional gallery filters.

In both folders and series, scrolling down moves the covers out of view
and keeps the scope controls above the gallery. Use the arrow at the
right of that row to see the covers at your current position. Scrolling
again hides them. Returning to the top restores the full shelf.

Open 설정 with Ctrl+, in a library. 정보 lists the native package version and
keyboard shortcuts. 화면 → 앱 배율 changes the entire application from 80%
to 150%. The window keeps its physical size. When the minimum layout limits
magnification, the hint shows the effective percentage. Enlarge the window
to restore the selected percentage or choose 100% to reset.

An interactive library window saves the app zoom, layout, column count, date
headings, sort, video duration, information dock and sidebar preferences
when closing. Folder and album branches are restored for the same library.
Use an album arrow to fold its children. The overview and search still show
matching children. The pilot stores them under the user's configuration
directory in `com.lakomics.desktop/native-asset-view-v1.json`. Choose
라이트 모드 or 다크 모드 under 설정 → 화면. The default theme is dark.
Enable 다음 실행에도 모드 유지 under 설정 → 시스템 to restore the privacy
and rating filters before the first library frame. Turning it off omits
both flags from the next save. Search text stays local to the session.

With asset editing enabled, drag a row to change its position among
siblings. On the shelf, hold for 250 ms before dragging. Drag immediately
to scroll. Escape cancels a drag. With keyboard focus on a folder, hold
Alt and use the direction keys along the list or Home and End to reorder.
The operation keeps children with their parent and never moves files.
The pilot saves the order in the library's picker display settings. The
original desktop app can publish its own locally stored order again.

- Choose 작가 or 앨범 to browse covers. Click a cover or a sidebar entry
  to open its gallery. Back (mouse button 4) or Escape returns to the
  filtered list. Press it again to return to all assets. The toolbar arrow
  also goes back. On the artist overview, 다시 고르기 changes the featured
  artists. The editable Windows build uses the desktop daily selection
  and artist thresholds. The sample and general rating views use only
  the eligible rows available to them. Open 작가 편집 for per-account
  counts and separate groups for direct and source-based assignments.
  Choose 계정 분리 or 지정 해제 and confirm the selected row. Splitting a
  member keeps it separate in merge suggestions and preserves original credits.
- Ctrl+Q opens the search palette. If it opens on the current view, press
  Ctrl+Q again or choose 전체 검색 for global search. Enter applies a local
  query. Clear the text and press Enter to remove that query.
- Global search includes Assets, folders, artists, albums, tags, saved
  dates, releases, collections, available note titles and menu destinations.
  Use Tab to change scope, arrows to choose a result and Enter to open it.
  Choose the asset search row to search all eligible pages.
  Korean initials and earlier artist credits or account handles work in
  the palette. Searching notes never opens a vault or searches note bodies.
  An empty query shows up to five recent destinations from the current
  library. Only identifiers are saved. Each result must still be visible.
  Escape or mouse Back dismisses search without changing the current view.
- In a library, use 전체 or 폴더·캐릭터 to open a character, a group or its
  미등록 bucket. The second line shows the series and group path. Add the
  series or group name to narrow the results, for example `주인공 푸른 하늘`.
  Both `미등록` and `기타` find existing buckets. A group with only a bucket
  opens at the group level. 전체 shows up to six matching buckets among the
  first 15 results. Use 폴더·캐릭터 and add the group name to narrow a long
  list. The general rating filter hides destinations without eligible images.
- Ctrl+F opens the same palette for the current overview or gallery. Album galleries include children by default.
  Choose 이 앨범만 for direct membership. 정리함 lists images without a
  folder assignment. Selecting a folder there opens that folder in Assets.
  Workspaces beyond Home, Assets and Collections remain unavailable.
- A plain click focuses an image and anchors the next range. Ctrl+click
  toggles a check, Shift+click checks a range and Ctrl+Shift+click adds
  a range. Use Space to toggle the focused item. Move with the arrow keys
  and hold Shift to extend. A second outline marks the focused image in
  a range. Ctrl+A checks the items loaded so far. The selection bar says
  불러온 항목 when all loaded items are checked and more are available.
- Right-click a checked item to act on the selection or any other item to
  act on it alone. Shift+F10 opens the same menu at the focused item.
  Copy collects distinct source URLs in gallery order, one per line. Opening
  information for another item leaves the checks intact.
- Choose 선택 감상 in the floating bar to browse checked images in gallery
  order. Arrows, the wheel and thumbnail strip follow the same selection.
  Closing the viewer retains the checks. Clear them with Escape, the
  close icon or a click on empty gallery space. Loading more preserves the selection.
- Small date groups share a row when they fit in either layout. Each
  date keeps its own heading. The footer centers the total matching the
  current view across all batches. F5 refreshes the loaded range and counts.
- 필터 offers date, likes and random order, aspect and video duration
  filters, privacy, the general rating filter and favorites. 설정 → 화면
  holds masonry or equal-height rows, the column count and date headings. Choose a duration to
  show only matching videos. The image tab suspends that condition.
  The filter chip clears both aspect and duration.
  Likes and random order suppress date breaks. A session keeps its random
  order across pages until you choose 다시 섞기. The sort and rating chips clear independently. The bottom slider sets 3 to 12 thumbnails per row.
- Drag the right edge of the gallery to scrub through the loaded range.
  Select an item and press I to toggle the information dock. It shows the
  file, dates, folder paths, post source and eligible artist image count
  when available. Copy the source URL or choose 작가 페이지 to open the
  linked artist. Choose a folder path to navigate there. With several items
  checked, the dock summarizes media types and known sizes. Select a row
  to start viewing the checked set there. F8 clears details and search.
- The 같은 게시물 section appears when at least two eligible images share
  an X or Twitter post ID. Choose a thumbnail to browse just that post, even
  if the other images fall outside the current filters or page. Closing the
  viewer returns to the previous list, selection and checked items.
- Expand 자동 태그 and select a tag to narrow this gallery. Ctrl+Q also
  finds tags by their Korean labels or original names. Enter includes the
  highlighted tag and Shift+Enter excludes it. The count in search covers
  the eligible library before the current gallery filters.
- In an editable library choose 자동 태그 → 편집 on an image. Search the
  imported vocabulary in Korean or English and choose a result, or press
  Enter to add the first match. The × next to a tag removes it from that
  image. 되돌리기 restores the most recent removal in this editor, preserving
  whether it was a prediction or a manual addition. Safe mode limits
  suggestions to tags already visible in the eligible gallery.
- Combine up to eight tags. Every condition must match. Click + or − to
  switch modes, × to remove a tag or 검색 해제 to clear the tags while
  keeping the text query. These controls only filter the current session.
- Hover over an image's magnifier for 150 ms to preview the original in the
  gallery. Move away to dismiss it. P toggles a centered preview of the
  focused image. Escape closes either preview without changing the selection.
  Back (mouse button 4) dismisses the topmost panel first, then
  the viewer. The Windows desktop check sends XBUTTON1 press and release
  messages to its own generated trial window.
- When a source is present, open its HTTP or HTTPS link from the viewer
  toolbar or the 게시물 label in the inspector. Linked works show their
  title, type, public overview and available credits. Choose a title for
  work details. Personal collection notes are not included.
- Press T or choose 번역 when the current image has a saved translation.
  The information dock lists the original and Korean text. Lines with
  coordinates also appear on the image. Select a line to highlight it.
  The viewer reads cached translations first. A connected, writable
  session checks the server for changes once per image per visit. While
  stepping, it waits 300 ms before checking. Errors leave the cached text
  available. An explicit missing result clears it. No new job is submitted.
- Move the pointer to the viewer edges for the title, navigation and thumbnail
  strip. Click a thumbnail or drag the strip to center a nearby image.
  Tab enables or disables the strip. Ctrl+wheel zooms at the pointer.
  Navigate with Left and Right, then press Escape to return.
- This build uses the Pretendard family when installed. Font bundling and
  the remaining workspaces are still open.

Drop one local JPEG, PNG or WebP image on the unmasked gallery to preview
it in memory. On Windows, MP4, WebM, MOV and MKV files can also open
temporarily. In an editable gallery, choose 미리보기 in the drop prompt.
Space pauses or resumes. M toggles sound for clips with audio. Escape or
mouse Back closes the preview. F8 closes it and masks the gallery.
This action does not copy files, import assets or change the catalog.

## Shared Lite engines

The source of truth for both consumers is `crates/lite-image` and
`crates/lite-player` here. The separate Lite Suite checkout uses local
directory junctions at the corresponding `crates` paths. To reconnect
after moving checkouts, set `$gallery` to this directory and run the
following from the Lite Suite workspace for missing links only. Existing
Windows setups may use a local compatibility junction at the former
`_tools/app/scripts/perf/gallery/crates` pointing to `desktop/crates`.
That folder holds only the junction and its ignore file. Keep it while a
Lite Suite link still goes through it.

```powershell
foreach ($name in 'lite-image', 'lite-player') {
    $dir = Join-Path 'crates' $name
    $source = (Resolve-Path (Join-Path $gallery "crates/$name")).Path
    if (!(Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Junction -Path $dir -Target $source
    }
}
cargo build --release --locked -p lite-view -p lite-play
```

The gallery supplies checked bytes and ordered indices to the shared
decoder. It retains one 128 MiB cache with up to two images ahead and one
behind. A large current image can exceed the budget. Hiding or closing
the viewer invalidates pending decodes. Lite View supplies its own file
and archive reader, animation support and display format.

On Windows, the pilot uses libmpv to draw into one OpenGL texture in the
Slint window, limiting the long edge to 1280 px. By default, the gallery
requests direct NVDEC with CUDA and OpenGL interop for all codecs.
On the test PC, optional NVDEC copy mode opened 4K
HEVC sooner and left a smaller working set just after closing, but it
required more committed memory during playback. See the
[measurements](../docs/roadmap/shared-native-ui.md#4k-hevc-playback-on-windows).

A software worker with one pending frame handles unsupported renderers.
Windows can reclaim unused heap pages after 300 ms without another open.
The player and its texture are released on close.
Lite Play keeps its own window and output settings. Playback starts muted.
Load the trusted DLL from beside the pilot executable. Build both consumers
after changing shared code.

To request a different decoder policy for this launch, put one of the
following options before `--library`, `--fixture` or a playback check.
The option applies to this launch only. Hardware decoding can fall back
to software on unsupported media or devices.

| Option | Windows playback |
| --- | --- |
| `--video-decoder balanced` | Use D3D11VA copy for HEVC, VP9 and AV1 and software for other codecs |
| `--video-decoder d3d11va-copy` | Decode on the GPU and copy frames through system memory |
| `--video-decoder nvdec-copy` | Try NVDEC copy first for HEVC, VP9 and AV1 with D3D11VA copy as fallback |
| `--video-decoder nvdec` | Request NVIDIA decoding with CUDA and OpenGL interop (default) |
| `--video-decoder no` | Decode on the CPU and present with OpenGL |

For a diagnostic run set `LAKOMICS_VIDEO_TRACE=1` in the child environment
to print the requested policy, observed decoder, renderer, texture size
and elapsed time on texture creation. A pending observation is inconclusive.
This measures preparation inside the app. Use a visible marker to time
presentation. Set `LAKOMICS_VIDEO_SOFTWARE=1` for the fallback check.
Leave both variables unset for normal use.

## Browse a local library

Only use the active library with the owner's permission. Supply its absolute
root directory at launch. WAL catalogs require existing shared memory and
WAL files. The reader refuses to create them. Keep the shipping app closed
for memo or asset editing so it does not hold the writer lease. The synthetic fixture
is optional in this mode.

```powershell
& .\target\release\gallery-native.exe --library $root
```

With `home-account`, append `--edit-assets` to enable catalog changes.
It is independent of `--edit-memos`. Both flags are ignored by automated
library checks. The context menu offers source copying, album membership,
information and trash. Delete opens the trash confirmation. Choose 되돌리기
on the notification to restore the batch. F toggles likes and C opens
character assignment for the checked set or focused item. The selection bar
also offers folder moves and artist assignment. Search the destination list,
select a row, then confirm. A folder move replaces existing folder links.
For multiple characters the first determines the series folder. The
desktop library validates the operation and queues applicable changes
for later sync.

### PC sync and Companion

For an authorized, writable library, add `--sync-server` after the library
path alongside `--edit-assets`. Without both flags, fixture runs, library
checks and regular read-only sessions never start these services.

```powershell
& .\target\release\gallery-native.exe --library $root --edit-assets --edit-manga --edit-memos --sync-server
```

This can immediately send pending changes, including trash moves, and
apply remote updates. It uses the existing PC settings, credentials and
sync holds. It handles incremental uploads, incoming captures, metadata,
albums, classifications, collections, catalog bookmarks, pins and Somi
state. A previously running upload queue resumes when sending is allowed.
A paused queue stays paused. In 설정 → 연결 → 업로드 점검·복구, the
preflight is read-only. Starting a full upload or recovering missing queue
entries requires explicit confirmation. Use the task center to pause or
resume work. The encrypted notes and finance vault still requires
confirmation of its server in Home.

The sidebar's 전송 view uses the existing exchange service and separate
Windows credential. Choose a peer before dropping files or folders. The
sender archives folders as ZIP files. Incoming files are saved under
`Lakomics` in the Windows Downloads folder. 설정 → 시스템 → 전용 키·직접 수신
shows the server and private-network status. The firewall action applies
to the running executable and requests Windows administrator approval.
The fixture checks cancel these prompts without changing credentials or
firewall rules.

Use 설정 → 연결 → 주소와 키 to manage the saved server, its connection
and publisher keys, and to check the connection. The UI shows credential
presence only. 받기·송신 separates capture receipt and library replication
from this PC's send hold. The hold takes effect immediately. Releasing it
takes effect after restarting the app.

점검·게시 runs explicit jobs against the saved endpoint. Collection
verification receives pending changes and publishes the collection before
checking for loss. Its report opens only from the app-local
`collection-authority` folder. The two mobile actions publish character
views or a catalog snapshot. These operations respect the send hold and
do not change the automatic publication schedule.

Companion uses the same paired key and loopback address
(`127.0.0.1:32145`). The picker reads the window's privacy and rating
filters on demand and stays locked if the window cannot answer. Close
other desktop instances before opening the library. Use 상태 to check
the server and local listener separately or choose 지금 동기화 to retry.
A listening PC does not establish that a browser is paired.

When the library shows 실시간 연결됨, the desktop holds a server status
request open. A change wakes the regular sync pass. If the server cannot
hold requests, periodic reconciliation continues. Completed assets appear
individually in the current grid when its filters and selection allow it.
A video can appear before its poster finishes. Original download times
depend on the network and file size.

Port only features that are enabled in the original PC app. Natural language
image search is disabled there and remains out of scope.

Open 유사 이미지 검토 or 휴지통 from the sidebar ellipsis or the command
palette. Image review uses pairs that the gallery can display. Compare them
side by side, alternate between them or drag the divider. Decisions
require asset editing.

In 휴지통, restore assets individually or in batches. Emptying the trash
requires confirmation of the entire unfiltered list, including unloaded
pages. Collection restores are queued for desktop sync. The 메모 tab uses
the same account and editing permissions as the note board.

With editing enabled, the viewer heart toggles a favorite. Confirming
trash moves to the next image and keeps the undo action. On Windows, right-click
a playing or paused video and choose 이 프레임을 썸네일로 to save a custom
poster at the current playback position. The desktop frame extractor needs
FFmpeg. Temporary drops and same-post previews do not offer this command.

The 작가 overview separates main, other, single-image, hidden and reposting
artists. Open an artist's menu for account statistics, renaming, pinning,
visibility, repost status and merging. Outside the main shelf, sort by name,
latest save or image count. 작가 설정 controls the total and recent thresholds.
Its excluded folder list applies immediately to the selected folder and
its descendants. Files stay in place. Close the list to refresh the overview.
Filter merge suggestions by handle, name or uncertain matches. Source-based
assignment confirms the eligible count again at save time. The rating
filter suppresses unfiltered management data.

When available, 다시보기 on the artist page shows saves from this date in
an earlier year and images unseen for over a year. Open a thumbnail to
browse its set and close the viewer to return to the artist.

In an editable library with the rating filter off, 설정 › 라이브러리 › 시리즈
관리 lists the registered series and finds folders to register. 등록 해제
shows what moves before saving. In the right-click menu of a series, 그룹
만들기 names a group and picks its members from the characters without one.
Drop images on a group in the sidebar to put them in its 기타, for at most
200 at a time. Images from elsewhere also move into the series folder.
Right-click a character or
group anywhere for the same menu. 편집 opens one window for the name,
portrait, group and references. Its 더보기 menu holds automatic recognition,
tag names, moving to another series and conversion to a folder. The last
two show a preview before saving. Conversion also requires the character
name. Drag siblings of the same kind to reorder them.

In a child folder menu, 캐릭터로 만들기 offers a new or existing character,
an optional portrait, descendant inclusion and folder cleanup. Under a
series, 그룹으로 정리 previews the destination and affected assets. When
converting a top-level series to a container, choose a child series for
each character. Review the shared images and any loss of references or
automatic recognition before applying. A child series created during
selection remains available even if you cancel conversion.

Open 자동 태그 이름 from a character's menu to unlink a name or restore a
previously removed link. Review the affected recommendations before
unlinking.

Every assignment uses 분류 관리: the series toolbar, image menu, selection
bar, information panel and viewer all open it, and C is its shortcut. Pick
a destination and the change applies at once. 실행 취소 restores the earlier
links, including the folder of an image that came from another series. 추가
keeps the original link. The viewer stays on its image. E uses the current
group's 기타, falling back to the series 기타 when there is no group.

To merge two characters in the same series, choose the source in
캐릭터 and enter the existing character’s name. Open 통합 검토 and
check the surviving character and final group. An ungrouped source
defaults to the existing character’s group. You can change the final
group before confirming. No image selection is required.

In the inspector or character selection bar, use 오분류 수정 to correct
a mistake. Removing a link alone records no negative judgment. Remove
or replace active references in character settings first.

A 기타 bucket appears once something is assigned to it. Choose a name that
the automatic tags read there to review its images and register a character.
To turn other images from 기타 into a character, select them and create the
character in 분류 관리. Five or more references enable recognition. The
result offers a separate refresh for older unclassified images when
recognition is enabled.

For characters with automatic recognition enabled,
open a reference to inspect the detected people and select the intended
person. Suggested references can be reviewed before saving. Automatic
reinforcement can be acknowledged or undone while its record is current.

Use 시리즈 만들기 above a top-level folder or container to create and open
a child series. The folder and its series registration are saved together.
In 캐릭터 만들기, 레퍼런스로 등록 checks the selected images before saving.
Cycle between images to choose people. Shared images require a person
selection. Taken regions are unavailable.

For new images, see [active classification](../docs/agents/character-folders.md#active-classification).
The confirmation overview counts candidates. 추가 후보 expands the lower
priority suggestions. In 자동 분류 확인, the remaining count is photos.
Choose a name above the image to switch candidates and reference pictures.
Use A/D for rejected/accepted and W for an incorrect detected region.
When a move warning appears, both D and the available W action move the photo into the series. Z cannot undo that move. S skips all
remaining candidates on the photo for this pass without saving a decision.
The next candidate on the same photo needs no Enter. Enter switches
to a suggested new scope or closes the final review summary.
판정 기록 revisits decisions from the open review session.
Z clears an eligible decision only if it is still current for that image
and character.

캐릭터 제안 holds both kinds of suggestion. 이름 lists names from automatic
tags and 외형 lists sets of similar images. They share the 숨긴 제안 list.
The configured desktop worker compares appearances
and names while the initial tag candidates are available. Review additional
images, merge related groups, and register a new character or append to an
existing one. Manually postponed sets are remembered in the native view
settings for that scope. Changing the set of images allows a new review.

The automatic analysis panel uses the configured desktop character runtime.
In an editable PC session an idle gallery starts the existing character
queue when a series and desktop runtime are configured. This respects
the saved pause setting. The trial does not install models. Opening an
asset or switching to privacy suspends the idle worker until the next
idle session. Home and Assets reuse the same edit lease.

If an existing artist-style ranking contains a suggestion for an unknown
artist, the inspector shows the score and up to three eligible reference
images. Open one to view the references, then close to return. 작가로 지정
assigns the candidate and 아님 dismisses that suggestion. Filter 작가 미상 by
추천 있음 to browse the existing ranking. Review groups by suggested artist,
compare references and apply or dismiss the checked images on a page.
With asset editing enabled, opening an unknown artist or its inspector
checks the ranking against the library. If imported features are available,
the desktop worker refreshes stale results in the background. Use 새 추천 보기
to adopt new results without replacing an active selection automatically.

Use the plus button next to 폴더 or 앨범 for a new root. Right-click a
row to create a child, rename, move, change appearance or confirm deletion.
Folder menus also support pinning and eligible top-level folders can become
containers. Empty entries stay visible with the rating filter off.

Drag checked items or one unchecked item to a folder or a subfolder cover
to replace folder assignments. Drag to an album row to add membership,
or onto 앨범 to choose the destination. Confirm the destination before
saving. Dropping local files from Explorer offers an import to the current
folder or the unfiled list. The original files stay in place. The result
separates additions, exact duplicates, pending reviews and failures.
Open an existing duplicate in a temporary viewer and go Back to the
result. Retry one failed file or the failed group in the original folder.
Only the pending report retains retry paths. Closing it discards them.
On Windows, drag a selection past the window boundary to copy originals
to Explorer. The desktop staging guard discards a cancelled batch and
retains successful drops for applications that access files asynchronously.

In the information dock for one item, choose the pencil beside the artist to
edit the source creator's name, handle and URL. Tab cycles through the
fields and actions. Enter saves and Escape cancels. The publication date
and assigned artist are independent of these fields. If the underlying
creator fields changed while the form was open, reopen it before saving.

- The gallery starts visible. Press F8 to hide it and F8 again to reveal it. The gallery
  reads batches of 168 assets. Scrolling near the bottom or approaching the
  last item in the viewer requests more automatically. Ctrl+Page Down and
  Ctrl+Page Up move by one viewport. The gallery
  includes JPEG, PNG and WebP images with standard thumbnails and ready
  MP4, WebM and MOV clips with a duration and a standard or custom poster.
  The gallery also marks videos waiting for a poster or still processing.
  An editable session prepares pending videos one at a time when idle.
  Existing failures still require 다시 시도. Choose 미리보기 준비 to request
  a specific pending clip. Read-only sessions do not start automatic jobs.
  An editable session with a sync connection also checks hourly for new
  volumes of works linked to MangaDex. Each work is checked once a day.
  The server checks Kakao.
  With 유휴 시간에 에셋 정리 enabled, leave Home or Assets open and switch
  away from the window for two minutes. The PC checks the original desktop
  inbox using its saved folder and performance profile (five minutes on
  Main, one hour on Laptop). The external tagger keeps its own schedule.
  Unchanged exports are skipped. When tagger review is enabled, new PixAI
  recommendations join 확인 without replacing saved decisions. The existing
  recognition worker handles eligible images and respects its pause setting.
  Home and the open series refresh after background results arrive.
  In 자동 태그, 파일 가져오기 imports one SQLite or DB export without
  configuring a folder. The latest import shows the model, image and tag
  counts, and skipped unregistered images. Under 캐릭터 태그 추천, choose
  미리보기 for per-character counts. 적용 adds those recommendations to
  확인 only if the preview is still current.
  Favorite covers are excluded. All ratings are visible on startup.
  Enable NSFW 필터 in 필터 to limit Assets to general-rated images. This
  excludes unrated media and videos. Home calendar dates still open images.
- On Windows, hover over a video for 160 ms for muted playback in the
  tile. Moving away, scrolling or pressing Escape ends the preview.
  Double-click to open the viewer. Video tiles and the filmstrip use
  the same gallery and checked-item order as images. In the Windows viewer,
  hover over the timeline to preview a prepared frame. Click or release
  the slider to seek, including while paused. Left and Right move five
  seconds within a video. Use the on-screen arrows or filmstrip for
  neighboring assets. The bottom row includes playback time, volume for
  clips with sound, and fullscreen. Escape or Back leaves fullscreen first.
- Press Ctrl+F, type part of a title, filename, creator name or handle and
  press Enter. The search covers all eligible pages. The favorites filter
  and date order apply together with the search. Clear the field to remove
  the search term. The empty view also offers to reset all filters.
- Folder counts include descendants and count each eligible asset once.
  Opening the library loads this index for the session. Reopen to refresh
  the index. A folder can have no direct members and still contain images
  in child folders.
- The list and eligibility refresh on each page or filter request. F5 rechecks
  the current ID and reloads its title. If the record becomes unavailable
  or no longer qualifies, the session hides the images. The title editor
  is disabled in library mode.
- The separate command below checks the gallery without showing a window or
  saving any media. It visits each date on page one and opens an original
  on the first, middle and last dates when an image is available, refreshes its title, checks the offset
  and clears the image models. It also checks continuous scrolling and viewer navigation when available,
  video and rating filters, title search, favorites and oldest first. Only aggregate results go to the
  console. The check compares the first available folder, artist and album
  against their page counts, checks cover loading and visits the unfiled page.
  It also checks details, artist search, tag counts and exact tag membership
  when available. On the first page with the initial sort it opens a sibling
  if one is present and checks the restored selection. It also compares the
  most recent saved day with the gallery and opens its first available preview.
  It resolves one eligible local video and short when available, without
  starting playback or printing their names. It checks the offline manga
  query and local album configuration without accessing account credentials.
  Timing covers readiness of the hidden model before presentation.
- For a library where every game has a local cover, set
  `$env:LAKOMICS_CHECK_GAME_COVERS = '1'` before the check to verify every
  game cover and projected case in batches of 12. This includes replacement
  covers whose file names differ from the saved artwork IDs. It also opens up
  to 40 games and reports when each backdrop appeared. That part skips the PC
  preview cache unless `$env:LAKOMICS_CHECK_PREVIEWS = '1'` is set. Use
  `Remove-Item Env:LAKOMICS_CHECK_GAME_COVERS` afterward to return to the
  default sample check.

```powershell
& .\target\release\gallery-native.exe --library-check $root | Out-Host
if ($LASTEXITCODE) { throw "Read-only library check failed" }
```

## Try the mixed gallery

In the initial order the third tile stays masked. The fifth plays a four-second H.264 clip
on a loop. Click the video or press Space to pause or resume. F8 hides
all media and stops playback. Turning privacy off starts an open clip from
the beginning. The third tile remains masked.

In the viewer, click a title or press F2 to edit it. Press Enter to keep
the change in memory or Escape to cancel. F5 simulates a metadata update
for the open item. Try it while composing a title or while zoomed in. A
manual title takes precedence over future refreshes until the window closes.

To add an optional soundtrack on Windows, run `pwsh -NoProfile -File .\make-sound-clip.ps1`
once after generating the original clip. Reopen the gallery. Press M or use
the sound button to mute or unmute the clip. Each opening starts with sound. Moving focus
to another window or minimizing pauses the clip until playback is requested.

Run the focused check from the trial directory after closing the interactive window.

```powershell
$pc = Join-Path ([IO.Path]::GetTempPath()) ("pc-check-" + [guid]::NewGuid().ToString("N"))
& .\target\release\gallery-native.exe --pc-check $pc | Out-Host
if ($LASTEXITCODE -or !(Test-Path "$pc/complete.txt")) { throw "PC check incomplete" }
Get-ChildItem $pc
```

The check replays Korean preedit and commit events in the title editor and
the Ctrl+Q field, then opens a matching folder. It uses the same pinned
Slint core as the renderer. Recheck the event mapping on Slint
upgrades. The user separately confirmed Korean input in the Windows trial
on 2026-12-15.
The snapshots cover the gallery, masked item, composition, saved title,
hover preview, paused video and private gallery. The Windows check also
sends a local video drop event, verifies pause, Back and F8 and opens two
clips from a disposable catalog under the snapshot directory. Playback checks count updates to the image
in the viewer. They cannot measure delivery to the display.

With `home-account` the PC check also creates an isolated catalog under the
snapshot directory. It adds two generated images to an album through the
picker, checks the saved membership, cancels a trash confirmation and
then verifies trash and undo on both items. It checks image review across
privacy mode, keeps both images and restores the two
assets from the trash after dismissing the empty confirmation. The fixture
also exercises artist suggestions, a character decision and undo, cancelled
file staging and a retry after video poster preparation fails.

## Check desktop interactions

Use a new directory for the generated screenshots and temporary size file.

```powershell
$desktop = Join-Path ([IO.Path]::GetTempPath()) ("desktop-" + [guid]::NewGuid().ToString("N"))
& .\target\release\gallery-native.exe --desktop-check $desktop | Out-Host
if ($LASTEXITCODE -or !(Test-Path "$desktop/complete.txt")) { throw "Desktop check incomplete" }
```

The check exercises artist search and return, album scope, unfiled assets,
sidebar counts, subfolder covers, parent navigation, the scrubber, range and
page selection, context targets, source deduplication, viewing checked items,
compact dates in both layouts, opening the linked artist, Ctrl+Q search,
post navigation outside a filtered list, tag inclusion and exclusion,
the gallery filter, context menu, thumbnail strip, empty state, layout,
combined filters, privacy, resize and size restore. The source copy check
uses an in-memory clipboard and leaves the system clipboard untouched.
The check also exercises a generated preview and a view preference round trip.
With `home-account`, the PC check uses a disposable catalog for folder and
album drops, importing a generated file and creating an empty album.
The same check registers, unregisters and re-registers a series, creates
and groups characters, opens the shared character menu and edit window,
moves an image to 기타 and tests creation and link removal in 분류 관리. Ctrl+Q checks cover
two characters with the same name in different series, parent navigation,
groups and a specific 미등록 bucket. The fixture checks the restricted
search directory with one rated image. Other steps preview a container
conversion, unlink and restore a tag, toggle folder exclusion and open the
artist anniversary viewer.
Verify a physical Explorer drag separately.

## Check restore and optional audio

With the soundtrack generated, use the following commands. The audio check
decodes four seconds of PCM without opening an output device. The restore
check uses a second small test window in the same process for focus transfer.
It checks the model on the first restored render and then saves snapshots.

```powershell
& .\target\release\gallery-native.exe --audio-check | Out-Host
if ($LASTEXITCODE) { throw "Audio check failed" }
$restore = Join-Path ([IO.Path]::GetTempPath()) ("restore-" + [guid]::NewGuid().ToString("N"))
& .\target\release\gallery-native.exe --resume-check $restore | Out-Host
if ($LASTEXITCODE -or !(Test-Path "$restore/complete.txt")) { throw "Restore check incomplete" }
```

## Check wheel motion and continuous paging

Run the native trial with a fresh directory. It creates a local catalog
with 40 batches of generated thumbnails and makes three passes.

```powershell
$out = Join-Path ([IO.Path]::GetTempPath()) ("scroll-" + [guid]::NewGuid().ToString("N"))
& .\target\release\gallery-native.exe --scroll-bench $out | Out-Host
if ($LASTEXITCODE) { throw "Scroll benchmark failed" }
```

Each pass sends ten wheel steps and checks the final 600 logical pixels
of travel. `wheel.csv` records offsets after rendering. These samples do
not measure display presentation. Windows reduced motion disables easing.
The trial then jumps near each batch boundary, checks for scroll drift
and compares the final date groups with a full layout. In `scroll.csv`,
`appendUs` measures the UI work to append a batch and `arranged` counts
items laid out. `waitMs` also includes the trigger delay, query and polling.

## Sample visible scroll steps

Use `observe.ps1` for a separate run with a small binary step indicator.
The probe samples a single scan line in that marker while a trial window is
in front. It checks the executable and window ownership, and saves only
timestamps, step numbers and process identifiers. Keep the trial unobscured.

```powershell
$out = Join-Path ([IO.Path]::GetTempPath()) ("steps-" + [guid]::NewGuid().ToString("N"))
pwsh -NoProfile -File .\observe.ps1 -Fixture $fixture -Output $out
if ($LASTEXITCODE) { throw "Step observation failed" }
```

`observed.csv` counts distinct steps sampled out of 840 per pass. The
compositor wait and screen read can skip steps or affect rendering. Do not
infer dropped frames, presentation rate or gallery image readiness from this
sample. Keep the measurements separate from the uninstrumented run.
When the default native executable is already open, `-NextBuild` selects
`target/pc-next/release/gallery-native.exe` built using
`--target-dir target/pc-next`.

## Measure private memory

The benchmark keeps all 1,008 items as images. Neither masking nor video
playback is part of that measurement. The WebView2 comparison host was
removed with the web screens it measured. Its last revision is `b6dd015c`.

Close the interactive trial first. Use the same directory and shell as above.
Keep the test window visible and avoid other input. The reference run used 150% display scaling.

```powershell
$out = Join-Path ([IO.Path]::GetTempPath()) ("windows-" + [guid]::NewGuid().ToString("N"))
pwsh -NoProfile -File .\measure.ps1 -Fixture $fixture -Output $out
if ($LASTEXITCODE) { throw "Measurement failed" }
Get-Content (Join-Path $out 'summary.json')
```

- Each measurement needs a new output directory.
- The gallery makes three passes through 36 days. It scrolls to the last day,
  returns to item 321, opens and zooms it, advances to 322, zooms again, then
  closes the viewer. It checks the scroll position and resets to the top.
- `summary.json` aggregates process tree private bytes sampled every 250 ms
  from first thumbnail readiness through six seconds of final idle time.
  Unrelated processes are excluded. A peak between samples may be missed.
- `native/` contains `phase.log` and `samples.csv`. `native/journey.csv`
  reports cumulative thumbnail decodes and interaction timings.

## Inspect the native view

From the desktop directory, run the shorter input check separately to avoid
including screenshot allocations in the memory comparison. It uses the same
automatic fixture lookup as a direct launch and exercises zoom and drag.

```powershell
$shots = Join-Path ([IO.Path]::GetTempPath()) ("native-shots-" + [guid]::NewGuid().ToString("N"))
& .\target\release\gallery-native.exe --check $shots | Out-Host
if ($LASTEXITCODE) { throw "Native trial failed" }
Get-ChildItem $shots
```

Inspect `gallery.jpg` and `viewer.jpg` for missing tiles, text and cropping.
