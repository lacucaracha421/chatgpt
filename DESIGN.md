# Lakomics Design Language

> Current PC navigation follows the Top Deck. Earlier Chrome 03b screen studies remain historical references.
> 상세 구현 기준은 `docs/agents/pc-design-reference.md`를 따른다. 매체별 Works 문법은 `docs/agents/works-viewer-design.md`를 따른다.
> Spacing, type, radius, colour roles and shared controls for **both PC and the Android tablet** are defined in section 12 (Foundation, decided 2026-09-28); where an older line below disagrees, section 12 wins.
> **Active PC visual theme rule (implemented 2026-12-03; Android tablet parity tracked under `THEME-CASSETTEPUNK-001`):** [Pure Charcoal Cassettepunk (`docs/agents/theme-cassettepunk-spec.md`)](docs/agents/theme-cassettepunk-spec.md) — Pure Charcoal neutral dark base (`#161616`), centered Top Deck navigation, Balanced finish, Vintage Cream active slabs, Burnt Orange / Calibrated Petrol Teal / Warm Ochre functional accents, reusable hardware primitives (`DatumRibbon`, `SignalDot`, `RecessedBay`, `.ui-reticle`), and minimal-text signal-first chrome. Follow that specification for all PC UI work and the deferred tablet parity pass.

Lakomics는 Windows와 Linux PC, Android tablet에서 장시간 사용하는 개인 미디어 아카이브다. 이미지·영상과 작품이 화면의 주인공이며, 앱 chrome은 자료를 찾고 정리하고 다시 감상하기 위한 조용한 도구여야 한다.

## 1. 핵심 인상

- 깔끔하고 밀도 높은 개인 아카이브.
- dark neutral 기반의 단정한 사각형, 얇은 선, 작은 반경.
- 작품과 자산의 색이 화면 분위기를 만들고 UI는 한발 물러난다.
- 기능만 남긴 무미건조한 도구도, 오래 보면 피로한 테마 장식도 피한다.
- NieR:Automata에서 참고한 것은 절제된 구획·버튼·표식이지 게임 HUD 복제가 아니다.
- mymind/Cosmos/Raindrop에서 참고한 것은 이미지 배치와 정돈감이다.
- Criterion/A24/Delicious Library의 소장감은 매체별 Collection 표현에만 제한적으로 쓴다.

## 2. 시각적 우선순위

1. 미디어와 작품 아트워크
2. 현재 위치와 선택 상태
3. 지금 작업에 필요한 조작
4. 메타데이터와 상태
5. 관리·provider·유지보수 기능

앱 chrome, 통계, 설명 문구가 자료보다 먼저 눈에 들어오면 실패다.

## 3. PC shell

Use the [Top Deck](docs/agents/theme-cassettepunk-spec.md#3-shell--navigation-architecture-top-deck) for PC navigation. Its channels are 홈, 에셋, 컬렉션, 망가, 서고, 메모 and 전송. The selected channel keeps its cream slab when a section inside the area changes. Use `--font-mono` for the channel codes.

- Use the contextual index for Asset classifications and Albums, Manga sources and Archive folders. Collections use the full content width without a sidebar; 쇼케이스 and 발매 캘린더 (manga: 신간) sit in the section bar's one row (see Collections shortcuts below) and open the existing PC views. Collection types, Asset kinds, Manga sources and Notes kinds use the shared section bar. Collections have no Library/Showcase mode. Manga can hide its sidebar from its header and restore it from the top bar; remember the choice per area and keep catalog search reachable.
- **Section bar (user, 2026-10-01):** the shared bar sits at the start of the list and scrolls away on both PC and tablet. Once off screen, the top-bar title reads `<area> · <section> ⌄`. On PC, resting the pointer on the top bar for 150 ms drops the bar below it; it closes 300 ms after the pointer leaves both the top bar and the section bar. Clicking the title toggles it. Sort/view controls remain at the bar's right. Merging the section bar into the top bar as one row was considered and declined; scroll-direction auto-hide remains rejected.
- **Tablet shade (user, 2026-10-01):** pull down the top bar or tap its title to reveal the section bar; picking a section or scrolling the list closes it. The pull-down shade is retained without bounce. Collections shortcuts (쇼케이스, 발매 캘린더 / 신간) are icon + count buttons in the same row (see Collections shortcuts below; this replaced the former second shortcut row on 2026-10-02) and travel with the bar in the shade; on PC they open existing views rather than tablet overlays. References: `docs/prototypes/section-bar-20261001/README.md` and `docs/prototypes/collection-shortcuts-20261001/README.md`.
- **Collections shortcuts (amended 2026-10-22):** one section-bar row on PC and tablet: type tabs, 쇼케이스, 캐릭터 (no count), and 발매 캘린더 or 신간 where supported. A single 보기 menu owns sort, personal-rating filter, layout and density/spine size. This supersedes the second shortcut row and separate sort/rating controls.
- 본문 위에는 얇은 위치/창 영역만 남기고 예전의 전체 수평 toolbar를 중복하지 않는다.
- 검색은 평소 돋보기 아이콘만 보인다. 검색을 지원하는 화면에서만 실제 입력 surface를 연다.
- The Asset toolbar holds the title, search and 보기; sort and tile size belong inside 보기. Opening this menu preserves gallery geometry, scroll and selection. The information panel is a separate docked surface (§7).
- 화면별 정렬·필터·관리 기능은 그 문맥에 가장 가까운 인덱스나 임시 surface에 둔다. 빈 toolbar를 유지하기 위해 기능을 복제하지 않는다.
- 창 제어는 한 곳에만 둔다. 입력·메뉴·슬라이더가 native drag region으로 오인되지 않아야 한다.
- **Top bar (2026-10-02):** no square mark before any screen title. Index section labels and selection marks retain their own roles.
- Anchor 더보기 to its Top Deck trigger. Outside click and Escape close the panel.
- **찾기 (Ctrl+Q):** Rank names by the current area: Assets prioritizes characters/folders/Albums, tags and artists; Collections prioritizes Works (current type first); Manga prioritizes manga Works; Notes prioritizes notes; the menu area prioritizes menus. Keep scope chips and five-item recent history. An empty query shows supported screen search, attention actions and recent items. See [Find priority](docs/prototypes/find-priority-20261013/README.md).

<a id="home-accepted-2026-10-02"></a>
### Home (amended 2026-10-22)

- Use compact daily tools and a Sunday–Saturday month calendar. A day memo shows as the first bar in its cell (its first line, on the calendar memo face). The selected day shows saves/releases, a memo and ledger entry/edit controls; the month total respects privacy hiding. Subscriptions and wishlist start folded.
- Daily cards and Transfer share the compact side column on PC; tablet adapts the same pieces for touch and portrait. Quick memo remains available; kept links are reached through More/Find.
- The separate release calendar keeps its same-day cover blocks (see Release calendars below); Home uses the month grid. Korean lunar/election holidays are supplied for 2026–2027.
- Collectible cards belong to their album/Trash, independent of Asset Like. Favourite characters belong beside Showcase, with ordered covers, profiles, related Works and gathered Assets; manual entries and cover-only images do not become another Work type or ordinary Asset gallery content.
- Keep attention actions available without restoring Continue/On Deck or a dominant Recent/revisit gallery. Current source is not a new device acceptance record.

## 4. 표면과 형태

카드보다 **명도 차이 → 1px separator → 간격 → typography** 순으로 계층을 만든다.

- Radius has four steps (section 12): 0 media tiles and floating menus/dialogs · 2 marks (badges, checkboxes, covers, 5px menu marks) · 4 controls and rows · 8 tablet bottom sheets.
- dialog: 필요할 때만 더 큰 surface와 shadow.
- shadow는 실제로 떠 있는 menu/dialog/drag preview와 의미 있는 collectible object에만 쓴다.
- 일반 grid tile, toolbar, settings row, sidebar section에 장식용 shadow를 퍼뜨리지 않는다.
- glassmorphism, 장식용 gradient, 큰 rounded card, pill 모양 배지·버튼, 강한 glow는 사용하지 않는다. The one round control is the toggle switch (section 12).
- NieR-motif exception: current-location selection may use square corners, a hard 1px ivory echo offset 3px right/down, and a small dark square mark at the right end of the selected row. There is no ivory square cursor outside or to the left of the row. The echo masks its interior with the actual panel background; blurred/decorative shadows remain banned. Index section labels may use a small square and a fading 1px hairline.

## 5. Typography와 색

- Font (2026-09-28, replaces SUIT + Barlow): Pretendard for Korean and Latin text on PC and tablet. Japanese keeps Yu Gothic UI/Meiryo as fallback.
- Ordinary UI numbers use Pretendard (user, 2026-09-29; Rajdhani retired): large standalone numbers take the `number` type role, and every numeric role uses tabular figures.
- 폰트 파일과 라이선스를 앱에 포함해 오프라인에서도 표시한다. Segoe UI/Malgun Gothic은 폴백으로 유지한다.
- Type sizes follow the four roles in section 12 (PC title 20 · body 15 · meta 12 · number 24). The 2026-09-08 sizes 13/16/18 are legacy and are removed as screens migrate.
- 설정 → 일반의 앱 전체 배율은 80·90·100·110·125·150%를 지원하며 기본값은 100%다. WebView 배율로 모든 UI와 미디어를 함께 조절하고, 이 PC의 UI 설정에 저장해 다음 실행에도 적용한다.
- monospace는 경로·ID·timestamp 같은 실제 기술 값에만 제한한다.
- 사용자 폴더/앨범 이름을 uppercase로 바꾸지 않는다.
- dark neutral surface가 기본이며, accent는 선택·primary·checked/on·NEW에만 쓴다. Focus는 blue `--color-focus`다.

## 6. 선택과 컨트롤

선택의 역할을 구분한다.

- **Current location / slab**: the most specific navigation location uses `--color-sidebar-selection` / `--color-accent` with `--color-on-accent`, square corners, and `--selection-echo` (`--selection-echo-surface` on the standalone Settings surface). A selected row carries its own small dark mark (`--selection-mark-size`) at the right end; never add a separate ivory square to the left of or outside the row. Retain existing inner markers such as Classification tree icons. Blurred/decorative selection shadows remain banned.
- **Parent context / tint**: when a parent level and a more specific child are both current, only the child keeps the slab. Within a screen the parent (for example, a Notes scope) uses `--color-selection-context` with `--color-selection-context-text`; hover uses `--color-selection-context-hover`; no echo or mark. Collection type, `신간`, `발매 캘린더` and update-provider destinations remain slabs.
- **Index section labels**: follow §12's faint `meta` role and add a 5px square (`--color-section-mark`) followed by a fading 1px hairline (`--section-label-rule`).
- **복수 선택 필터**: 중성 회색 면, 반복 사각 표식 없음. 누런/올리브 selection은 사용하지 않는다.
- **Asset selection (2026-10-02):** use the shared selected-image treatment and a check only on selected tiles. Do not show a select circle, including on hover (`f901c437` supersedes the first calm-grid mockup). Keep keyboard focus separate from selection.
- keyboard focus는 selection과 별도 상태다. focus가 이동했다고 선택으로 보이거나, 선택 때문에 focus가 사라지면 안 된다.
- 일반 icon action은 quiet하게 두고, 한 화면에 강한 primary surface를 여러 개 만들지 않는다.

아이콘은 선 기반·기하학적 형태를 우선하고 stroke, optical size, baseline을 일관되게 맞춘다. 사용자 지정 Classification icon/color는 제품 데이터이므로 전역 미학을 이유로 덮어쓰지 않는다.

## 7. Gallery와 자산 정보

PC 자산 기본 보기는 **수집일별 masonry/waterfall**이다. justified row는 대체 보기로 남긴다.

- Preserve intrinsic image ratios. Tiles show the image only: no filename, creator or timestamp caption, including on hover; metadata belongs in the information panel and accessible descriptions.
- The only routine media badge is video duration, such as `▶ 0:42`; hide it on very small tiles. The heart appears on hover and remains visible in the likes view; selection keeps its check (§6).
- Date headings are small muted text without a rule; counts appear on hover. Use the same local `collectedAt` date for grouping and sorting, and show the date in the scrubber bubble.
- Sidebar counts appear for selected or hovered entries; folder-group add/more controls appear on hover. Show the folder shelf only at a folder's top level, never stacked above date headings.
- The information panel docks beside the grid and pushes it aside; `I` toggles it. Preserve scroll/selection while the visible tiles move into place (§10).
- **Information panel contents (user, 2026-10-05):** the image comes first, alone and at the panel's full width (its own aspect ratio, height capped, never cropped; a video shows its still and length; the privacy mask applies). Then the artist (name, handle, 작가 페이지) and the record under a `기록` section label as hairline rows with tabular values (게시물, 게시, 파일, 가져옴, 폴더), then the tags. Inside the viewer the panel leaves the image out. The tablet's gallery info sheet follows the same order with touch sizing.
- **Series and character folders (user, 2026-10-05)** use the plain-folder pieces: a click focuses, the docked panel and its remembered state are shared, the viewer and tile controls are the same, and date headings stay off under the series shelf. Character-only actions (이 캐릭터에서 빼기, 분류 다시 시작) plug into the selection bar and viewer. Tablet character galleries have the plain gallery's selection mode.
- The heart and membership in the designated 마음에 들어요 album are the same state on PC and tablet. Adding/removing membership sets/clears the heart; the designated album cannot be deleted. A same-named ordinary album does not acquire that role. Each tile heart acts on that tile even when other assets are selected.
- Dense scrolling has no hover scale, pointer-tracked tile transform or decorative per-tile shadow.

Reference: [accepted calm Asset grid](docs/prototypes/assets-calm-20261002/README.md), with the later selection correction in `f901c437` and likes-album contract in `45d4e4e1` / `260bdc6b`.

## 8. Collection / Works의 물성

모든 매체를 같은 카드 효과로 만들지 않는다.

- **게임**: 접합부가 보이는 닫힌 neutral case. 앞표지가 주인공이며 플랫폼 띠·가짜 책등·가짜 뒷표지를 만들지 않는다.
- **Manga:** use the approved Paperback FINAL thin paperback model; lists use static renders and the appreciation view has one live book. Keep volume order, the selected volume's small lift and the unobstructed bottom cover strip. A shelf is a support cue, not furniture (for 책장, see the 2026-10-23 amendment below).
- **Manga 책장 and shelf detail (user, 2026-10-23; supersedes the "support cue, not furniture" and "no invented/illustrated spine" rules for 책장):** manga volume spines use real proportions (tall and narrow, height from the trim size). Where the bookstore has a real spine/back scan for that volume, use it, normalised (edges and watermark trimmed, white point, shared light and shadow); otherwise synthesise a printed tankōbon spine from the cover (publisher label block, vertical title, volume-number emblem, art cut-in, author, publisher mark; series colour sampled from the cover, one frame per publisher so a run reads as a set). Back covers are never synthesised: a pulled-out volume flips to its back only when a real scan exists. Shelves of every kind may show physical detail (board thickness and front edge, under-shelf light, lit spine tops, foot shadows, case-rim and sleeve reflections). Per-kind room furniture and a whole-wall room view stay out (round 1 of `docs/prototypes/collection-exhibit-20261023/` rejected).
- **Manga layouts (user, 2026-10-01, PC and tablet):** 보기 has 격자 (grid), 선반 (one paperback book case per work, like game/film shelf cases, with the title printed on a matte paper spine), and 책장 (per-work volume-spine rows, layout value `bookcase`). Default: 선반. The volume-spine rows belong to 책장, not 선반.
- **Shelf case proportion (user, 2026-10-01):** depth follows the face height at about 8%, rather than a fixed 22px. Keep spine marks (including PS5/Switch heads) and spine text in real package proportions as cases shrink on the tablet.
- **영화/영상**: 일반 목록은 평면 poster archive다. 게임 케이스나 책 물성을 강제하지 않는다.
- **상세**: 원본 hero/backdrop 뒤에 표지를 겹치고 하단을 넓게 fade한다. 표지에는 fade를 걸지 않는다.
- For ordinary game/film detail, keep original artwork roles and collapse a missing hero to compact information. The accepted manga/AV work stage is an explicit exception: a faint, blurred version of the shown manga volume cover or AV jacket sits behind the object (option A, 2026-10-02), with the object kept crisp and dominant.
- **Work-stage zoom (2026-10-02):** PC wheel and tablet pinch zoom the object from 0.6× to 2.5×; keep drag-to-turn and reset through 정면으로. Tablet one-finger vertical dragging scrolls the page without fling. Clicking empty stage space closes an open case.

물성은 library grid < Detail < Showcase 순으로 강해질 수 있지만, ordinary UI와 Asset tile에는 전염시키지 않는다. 쇼케이스는 매체별로 사용자가 고른 표지만 촘촘히 전시하며 9개까지 3×3, 10개부터 4×4, 16개 초과는 다음 페이지로 이어진다.

## 9. Floating surface와 tooltip

- menu, context menu, popover, 보기 설정과 dialog는 §12를 따른다: radius 0의 square surface와 NieR corner brackets, 같은 얇은 경계 언어를 쓴다.
- 파괴적 확인은 dialog, 즉시 선택은 menu/popover로 역할을 나눈다.
- 커서를 올리거나 키보드 focus를 옮겼을 때 뜨는 tooltip은 사용하지 않는다. 공통 tooltip과 HTML `title` 말풍선 모두 포함한다.
- 아이콘 버튼의 `aria-label`과 키보드 조작은 유지한다. 추가 설명은 필요하면 `aria-description`으로 제공하고, 화면에서 필요한 안내는 실제 내용이나 클릭해서 여는 surface에 둔다. A necessary explanation goes behind a single ⓘ help button at one side (section 12, Words).
- nested menu/popover를 부모 panel의 바깥 클릭으로 오인하지 않는다.
- Esc는 가장 안쪽 surface부터 한 단계씩 닫고 같은 입력이 뒤의 선택 해제·viewer 종료까지 연쇄되지 않게 한다.
- 마우스 뒤로가기와 Esc의 화면 이동 기록은 현재 탭 안으로 제한한다. 주요 탭 전환은 뒤로가기 기록에 넣지 않으며, 같은 탭에서 돌아갈 화면이나 닫을 surface가 없으면 현재 화면을 유지한다.

## 10. Motion과 성능

- Motion은 90/140/200 ms 역할을 따른다: 작은 feedback, open/close, screen transition 순서이며 `--ease-standard`와 no bounce를 쓴다. The accepted motion set below (2026-10-02) adds longer screen-level moves.
- No bounce or overshoot and no looping decoration. A critically damped spring (no overshoot) is allowed where the accepted set names it; entrance motion is limited to a list's first load and to tiles arriving by refresh (First appearance, below).
- **Exception (user, 2026-10-05): the "toggle pop".** Turning ON an affection toggle — 좋아요 heart, bookmark / 관심, 쇼케이스, AV favorite — squashes the icon, overshoots and settles (~420 ms on `--spring-gentle`) with six dots bursting ~15 px in the on colour; turning OFF only dips (~180 ms, no burst). It plays only when the control actually shows the new state after a user action, never on load or refresh, and not under reduced motion. Shared helper: `src/shared/motion/togglePop.ts`. No other control may overshoot.
- **Exception (user, 2026-10-18): the Home 전송 icon.** The 전송 tile on Home (PC and tablet) shows only its icon, with no list of sends. While a send is on its way the icon becomes a spinning arrow (1.2 s per turn, shown only after 400 ms). A failure that happens while Home is open shakes the warning mark once (about 3 px, 420 ms) and warms the tile face toward the danger colour (900 ms). After that the mark stays still with the one line 보내지 못했습니다, and the reason is in the tile's name and tooltip. A send waiting for the receiver shows a still clock. With reduced motion, the icons do not move. Shared piece: `src/home/TransferMark.tsx`.
- **Accepted motion set (user, 2026-10-02; choices "ABAD+ABAB" in `docs/prototypes/motion-2026-10-02.html`, PC and tablet):**
  - Curves: `--ease-standard` for small feedback and open/close; `--ease-sheet` = `cubic-bezier(.32,.72,0,1)` for screen and sheet moves; `--ease-spring` = a critically damped spring sampled as CSS `linear()` (fallback `cubic-bezier(.22,1,.36,1)`).
  - Area/tab switch (A): the old view stays until the new one is ready (no blank), then the new view replaces it at once without cross-dissolve or rise (user 2026-10-04: overlap looked like an afterimage).
  - Folder to folder (amended 2026-10-22): keep the old folder and shelf until the new first screen is ready. PC swaps in one step. The later tablet gallery exception (2026-10-21, `364ddcce`) uses a short fade only; no slide, resize or empty flash.
  - First appearance (B): on a list's first load only, tiles rise 8 px and scale 0.98 → 1 over 560 ms (`--ease-spring`), staggered 24 ms (at most 18 steps). Revisits, filters, sorts, scope changes and paging do not animate. **Arrivals (user 2026-10-13):** after a refresh in the same scope, tiles whose asset id was not in the previous render fade in alone (200 ms, `--ease-out`, opacity only, no rise or scale) once their thumbnail is ready; tiles already on screen stay untouched, a tile scrolled out and back never replays, and paged-in tiles (after the old items while a next page existed, before them while a previous page existed) do not fade. A scope, filter or sort change restarts the baseline silently. Reduced motion shows arrivals at once. Shared helper: `src/shared/motion/arrivalFade.ts` (PC `AssetGallery`, tablet `Gallery`).
  - Viewer open/close (A): the tapped tile grows into the viewer (open 380 ms, close about 320 ms, `--ease-sheet`); closing shrinks into the tile of the asset shown last.
  - Viewer strip (D+A): the current item sits in a fixed centre slot and the strip slides beneath it with the critically damped spring; next/previous, tapping a neighbour, dragging (with inertia and snap) and the wheel all move it. Thumbnails keep their real aspect ratio. The strip is slim at rest and grows about 2× when the pointer nears it (PC) or after a swipe up (tablet). The main image changes only when the new image is ready.
  - Viewer overlays on PC (user, 2026-10-13): each overlay appears only when the pointer is in its own zone — the top bar at the top, the previous/next arrows at the left and right edges, the film strip at the bottom (the band where it grows) — and fades out (opacity, as before) when the pointer leaves the zone or rests in it for the usual idle delay. Moving the mouse around the centre shows only the asset. Keyboard focus inside an overlay, the pointer resting on it, or an open menu or character panel (top bar) keeps it shown; the docked information panel is unaffected and a paused video's strip stays. The zone sizes live in `src/shared/viewer/viewerZones.ts` (top and bottom 15% of the stage height, at least 96 px and 210 px; sides 12% of the width, at least 96 px). The tablet is unchanged: a tap toggles the controls.
  - Video (B, revised 2026-10-03, user): the strip keeps the same place and size for images and videos, so scrubbing across them never moves it. A video's control bar sits directly above the strip while the strip shows, and drops to the bottom edge when the strip hides while playing (the control bar still hides after about 2 s idle). Only the control bar moves.
  - Collection shelf pick/put-down (A): 360 ms with `--ease-sheet`. **책장 (spine bookcase, user 2026-10-17):** the first click pulls the case out of its slot toward the viewer in one move (520 ms, `--ease-sheet`): it slides forward and up to about 1.28x its spine height, 12 px off the plank, while it turns from edge-on to its front (the turn starts 60 ms later, as a real case clears its neighbours). The empty slot stays. The pulled-out case is the work screen's 3D case: dragging turns it, a click (not the end of a drag) opens the work with the hero move from where it is held, keeping its angle. Esc or a click elsewhere puts it back (turns edge-on in 360 ms, slides into the slot in 440 ms). The spine stays on the shelf until the case has painted its faces (capped at 350 ms) and returns in the same frame the case goes, so neither swap shows a blank. Only the way back from the work screen finds the case still out; another area or type tab shows every case on the shelf. Reduced motion swaps at once.
- Sidebar/panel motion explains spatial relationships. The Asset information dock slides in 200 ms and visible tiles glide to their new positions; hover controls fade in 90 ms. Home attention rows expand/collapse in 140 ms; refreshes retain content. Reduced motion switches immediately.
- gallery scroll 중 레이아웃 재계산·shadow·transform을 매 프레임 추가하지 않는다.
- 게임 case/만화 cover의 작은 lift·depth는 수집품 감상이라는 의미가 있을 때만 제한적으로 허용한다.
- reduced motion과 keyboard path를 깨지 않는다.
- 공통 모델·단일 렌더러·상한 있는 캐시를 공유한다. 타일마다 3D 컨텍스트를 만들지 않고, 화면 밖 작업은 취소하고 유휴 상태에서는 그리기를 멈춘다.

## 11. 피해야 할 것

- 기존 화면을 다시 SaaS dashboard/card wall로 감싸기.
- 빈 공간을 채우기 위한 설명문, 통계 카드, 장식 panel.
- 모든 곳에 아이보리/베이지를 칠해 NieR 테마처럼 만들기.
- fake retro, scanline, 기계 HUD, 과도한 Persona식 장식.
- media 비율을 희생하는 획일적 crop.
- Avoid duplicate actions across the Top Deck, local index and content header.
- prototype 수치·가상 데이터·임시 레이블을 production contract로 하드코딩.

디자인 판단이 애매하면 **alignment, hierarchy, state clarity, media visibility**를 장식보다 우선한다.

## 12. Foundation (PC and tablet)

Decided with the user on 2026-09-28 from `docs/prototypes/design-foundation-20260928/` (`index.html`, `part2.html`). PC and the Android tablet share one foundation; they differ only in size. Values are tokens in `_tools/app/src/styles/tokens.css` (PC) with tablet overrides in `_tools/app/mobile-client/mobile.css`; shared control styles live in `_tools/app/src/styles/controls.css`. Use the role tokens, never raw numbers.

**PC first, tablet follows (user, 2026-09-29).** The PC is canonical. A screen is (re)designed on the PC first from the shared components; anything it lacks becomes a new shared component or variant, not a screen-local copy; the tablet then ports the finished screen with the same components and differs only where the tablet needs it (touch targets, portrait width, gestures, bottom sheets). When one client changes a shared screen, the other follows in the same round. On the tablet the foundation CSS (`mobile.css`, which imports tokens and controls) is loaded before any screen stylesheet (`mobile-client/main.tsx`), as on the PC, so a screen rule wins over a shared rule of equal specificity; screen CSS positions shared components but does not restyle their colour or size.

### Direction

Decided 2026-09-28 from `part4.html` (option B): **Swiss order, macOS manners, NieR signature.**

- **Swiss order (structure):** strict left alignment and grid, strong size contrast (large numbers, small quiet meta), hairline dividers instead of boxes, one accent colour. Works in the dark theme: slightly warm off-white text, ivory as the single accent.
- **macOS manners (behaviour, never the skin):** dense tidy menus with faint shortcut hints on the right, almost no explanatory text, short soft motion, full keyboard control, settings apply immediately. No traffic-light buttons, translucency, blue selection or SF look-alikes.
- **NieR signature (fixed sizes):** the current-location selection (ivory slab, dark square mark at the right end, 3px echo), section labels (5px square + fading 1px hairline), and floating menus/dialogs (small corner brackets). The segmented control is an explicit exception: its selected thumb also uses the ivory slab and echo. Nowhere else — no beige game palette, wide-tracked caps, per-item squares or frames on buttons, chips and cards. The fuller game-style version (option C) was tried and rejected.

### Spacing

Steps are **4 · 8 · 12 · 16 · 24 · 32** (`--space-1/2/3/4/6/8`). The closer the relationship, the smaller the step.

| Step | Use |
| --- | --- |
| 4 | icon↔text, badge↔badge, title↔its meta line |
| 8 | groups within one row, list items |
| 12 | vertical padding in rows and cards, cover↔text |
| 16 | horizontal padding in rows and cards, PC screen side gutter |
| 24 | between sections, tablet screen side gutter |
| 32 | large top/bottom page space, around empty states |

6, 10, 14, 18 and 20 are off-scale (`--space-compact` and `--space-5` are legacy). 1px lines and 2px media-tile gaps are lines, not spacing. Rows are separated by a 1px line, not extra space.

### Type

Four roles; emphasis comes from weight (600) and colour, not from another size.

| Role | PC | Tablet | Use |
| --- | --- | --- | --- |
| title (`--type-title`) | 20 | 22 | screen and detail titles |
| body (`--type-body`) | 15 | 17 | labels, item titles, buttons, inputs |
| meta (`--type-meta`) | 12 | 13 | dates, counts, captions, section names, badge text |
| number (`--type-number`) | 24 | 28 | large standalone numbers, Pretendard tabular |

Section names use meta in `--color-faint`. Only showcase/detail hero titles over artwork may be larger. A screen that shows a size outside its device's four roles breaks the rule.

### Radius

0 media tiles, edge-attached surfaces, and menus/popovers/dialogs (they carry the corner brackets) · 2 marks (badges, checkboxes, covers, 5px menu marks; not selection slabs) · 4 buttons, inputs, row cards · 8 tablet bottom sheets (top corners only). 50% only for content that is itself round (a performer face). No pill shapes except the toggle switch.

### Colour roles

Colour values stay as they are; this fixes where they may appear.

- `--color-accent` (ivory): selection, the primary button, checked/on state, NEW. Never decoration.
- `--color-focus` (blue): keyboard focus and the active text input only.
- `--color-danger`: delete, failure, errors. `--color-success`: completed/synced states.
- Surfaces: `--color-bg` page, `--color-sidebar` index/panels, `--color-surface` rows and inputs, `--color-surface-elevated` menus and badges. Text: `--color-text`, `--color-muted` (meta, icons), `--color-faint` (section names, hints).
- Platform brand colours only inside platform badges; work colours only in artwork.

### No coloured edge stripes

Do not mark state with a coloured bar along one edge of a block (an accent underline under a chip or button, a left accent bar on a row or card, a top stripe on a panel); the user rejects it as generic AI-looking UI (2026-09-28). Show selection with a face change, text weight/colour, or the existing NieR selection marks.

### Words

Leave out text the screen does not need: explanations, captions that restate what is visible, type/status labels, instructions and filler. Content, names, numbers and icons carry the screen. When an explanation is really necessary, put it behind one help button (ⓘ, icon button) at one side of the screen or section; it opens a small popover on click or tap. It is never a hover tooltip (section 9) and never an always-visible paragraph.

**One term per meaning (user, 2026-10-05; PC and tablet, labels, `aria-label`s, menus, toasts and empty text):**

| Meaning | Wording | Not |
| --- | --- | --- |
| Move to the trash (restorable) | 휴지통으로 | 삭제, 버리기, 휴지통으로 이동/보내기, 메모를 휴지통으로 |
| Delete for good (inside 휴지통) | 영구 삭제, 휴지통 비우기 | 삭제 alone for a trashed item |
| Bring an item back from the trash (assets, collections, memos) | 복원; the countdown reads `N일 후 영구 삭제` | 되살리기, 영구 삭제까지 N일 |
| The user's own score | 내 별점 (average: 내 별점 평균) | 평점, 별점, 내 평점, 내 점수; provider scores keep `IGDB 평점` / `TMDB 평점` / `외부 평점` |
| Pin | 고정 / 고정 해제 (state 고정됨) | 핀, 즐겨찾기 for pins |
| Heart on an asset | 좋아요 (one label, `aria-pressed` carries the state) | 즐겨찾기, 좋아요 취소; the AV performer star stays 즐겨찾기 |
| A search that matched nothing | 검색 결과 없음 (a hint line under it may differ per screen) | 검색 결과가 없습니다/없어요, 일치하는 … 없습니다 |
| Reload the current view | 새로고침 | 새로 고침, 다시 불러오기, 리로드; provider data updates keep `갱신` / `<provider> 새로고침` |
| Retry after an error | 다시 시도 | 다시 불러오기, 다시 확인, 새로고침 |
| Review of similar images (the queue; 확인 is character confirmation only) | 유사 이미지 검토 (top-bar status trigger `유사 N`) | 유사 검토, 확인 N for this queue |
| Sync with the server now (Settings server row, memos) | 지금 동기화 | 지금 받기, 새로 받기; provider, catalog and calendar data keep `지금 갱신` |
| Sync status lines (상태 panel 서버 동기화, Settings › 연결) | what happened from the user's side, then the next step when there is one: `서버가 거절해 멈춘 변경 N개`, `취소된 변경 N개 · 앨범이 삭제됨`, `서버에 연결할 수 없음 · 자동 재시도`, `보내기 보류 중 · 이 PC의 변경은 보류를 풀면 보냄`, `동기화됨` | 서버 상태가 우선함, `최근: …`, 미적용, 막힌 변경, `· 문제 없음`, `~습니다` endings |

**빼기 vs 제거 (and 제외):** 빼기 takes an item out of a set while the item itself remains — album, character, collection, 쇼케이스 and 관심 목록 membership, filter and scope chips, tags and labels on an item (`이 앨범에서 빼기`, `이 캐릭터에서 빼기`, `태그 필터 빼기`). 제거 removes a thing that then no longer exists in that place — a reference, a link or binding, an artwork choice (`레퍼런스 1 제거`, `참조에서 제거`, `연결 제거`). 제외 is kept for a standing rule that keeps something out of an automatic process or a search (`캐릭터 분류에서 제외`, `자동 인식 끄기`, a tag filter's 제외 mode, 작가 제외 폴더). A filter reset is `필터 초기화`. `src/shared/sharedPieces.test.ts` fails on the retired wordings.

### One cue for thin elements

Large blocks (cards, dialogs, the primary button) may combine a face and a border. **Thin or small elements use one cue — a face or a line, never both.** This is why inputs are face-only and compact buttons have neither.

### Controls

| Control | PC | Tablet | Shape |
| --- | --- | --- | --- |
| Button (`--control-height`) | 32 | 44 | primary (ivory, one per screen or dialog), secondary (face + border), ghost (text only), danger (red text, faint red border); icon buttons are square |
| Compact button (`--control-height-compact`) | 28 | 36, 44 hit area | toolbars and list headers: no face or border, weight 400, `--color-muted` text with a 16px icon; a face appears only on hover/press |
| Text input, search, select | 32 | 44 | face only (`--color-surface`), no border, no resting underline; while typing, a 2px `--color-focus` bottom line and square bottom corners; label above in meta; error = red border and one meta line below |
| Checkbox (`--checkbox-size`) | 16 | 20 | square mark: 1.5px border, radius 2; checked = accent border with an inner solid accent square |
| Toggle switch | 32×18 | 40×22 | round track and round knob (the one round control); on = accent track, dark knob |
| Badge (`--badge-height`) | 20 | 24 | radius 2, padding 0 8, icon 14/16, gap 4, weight 600 meta text; variants: plain (`--color-surface-elevated` + muted text), icon-only (square), count (tabular), scrim (over media), corner (count on an icon), accent (NEW), danger; a tappable tablet badge keeps an invisible 44 hit area |
| Segmented control | control height | control height | 2–4 filters of the same list; surface track with a sliding ivory thumb, radius 4, selected text weight 600 |
| Tabs | control height | control height | switch to different content; the selected tab is brighter text at weight 600 (no underline or colour stripe) |

Use a toggle for a single setting that applies immediately; use checkboxes to pick several items that a button then applies.

### Floating surfaces

| Need | PC | Tablet |
| --- | --- | --- |
| Immediate choice (sort, view, more) | menu/popover next to its button | bottom sheet (thumb reach, swipe down to close) |
| Hard-to-undo confirmation, multi-field settings | dialog | dialog (delete confirmations only) |
| Full screen | viewer, reader, note editor only | same |

- **Tablet bottom overlay (user, 2026-10-01):** Collections shortcuts open a surface rising from the bottom, leaving about 36px at the top of the screen visible and dimmed. Swipe down, tap outside, ✕ or Back closes it; the underlying list keeps its position. A work opened from the overlay stacks above it and returns to it on Back. The former fold rows above the list are removed.

Menus, popovers and dialogs are square (radius 0) with the NieR corner brackets: 8px L-shapes in `--color-accent`, 2px thick, just inside the 1px border at the top-left and bottom-right corners (drawn as backgrounds so scrolling dialogs do not clip them). A menu may start with a section label (5px square + hairline); items carry a 16px icon, the current choice is weight 600 with a 5px accent square at the right (no slab inside menus), shortcuts sit right-aligned in `--color-faint`, and a related toggle (e.g. newest/oldest) may sit as a segmented control at the bottom. A destructive dialog shows what it affects (up to two overlapping thumbnails) beside a short title; the verb is the button label ("휴지통으로"). Menus open in 140 ms (fade + 4px rise), no bounce.

### States

- **Loading:** skeleton blocks in the shape of the content, `color-mix` of surface toward the page background, breathing slowly (opacity .55 → 1, 2.4 s); they fade in only after 300 ms so fast loads show nothing; with reduced motion they are static. No "…불러오는 중" text and no spinners in content areas.
- **Launch (user, 2026-10-05):** on app start, PC and tablet show one shared splash (`src/shared/launch/LaunchSplash.tsx`) instead of Home's first-load skeleton: the Lakomics mark (88×96, `--color-accent`) centred on `--color-bg`, painted by `index.html` before any script runs. It stays until the first screen is ready — Home's first-load data and its on-screen images (images at most 1.5 s), or the setup / connection screen — with an 8 s cap from page start, then fades once (`--motion-screen`; reduced motion snaps). A start slower than 3 s shows the thin loading line under the mark; no text, no spinner. Never shown again in the same run. On Android 12+ the system splash shows the same mark at the same size.
- **Empty:** a faint 32px icon and one line ("이미지 없음"); one button only when there is a real next step. Use `EmptyState` (`title`, optional `icon`, one `hint` line, one `action`); inside a list, picker, palette or section use its `inline` form (one faint meta line). No search results read "검색 결과 없음" on both clients.
- **Error:** one line and "다시 시도"; codes and explanations go behind the ⓘ help button.

### No flash on change

Rule (user, 2026-09-29): content never blanks, flickers or jumps while it changes.

- Switching a filter, scope, sort, folder or item keeps the current content on screen until the next content is ready, then swaps in one step. A skeleton appears only on a screen's first load, when there is nothing to keep showing. Stale content is non-interactive (`inert`) while it waits and is never dimmed.
- Images: the element that loaded and decoded the next image is the one shown (two-slot swap, see `StableImage`); never swap `src` on the visible `<img>` — WebKitGTK does not reuse a preloaded `lakomics://` image and flashes blank. Hide a loading element with inline style, not the `hidden` attribute (component classes override it).
- Video seeks hold the last good frame until the final seek lands.
- No fade or slide on content switches; motion belongs to controls (a segmented thumb may slide, the list under it switches at once). Area/tab switches keep the old view until the new one is ready, then swap atomically without cross-dissolve or rise (user 2026-10-04, §10). Exceptions are the accepted first-load appearance and viewer open/close zoom in §10; each still keeps the old content until the new content is ready.
- New views must follow this; `src/shared/noFlash.test.ts` fails on new resets to empty or `<img hidden>` (checklist in `docs/agents/implementation.md`).

### Dates and numbers

Dot notation: current year `10.4`, other years `2025.9.28`, no zero padding; times are 24-hour `21:45`; "오늘 21:45" is written as just `21:45` in a dated group and `어제 21:45` for yesterday — no other relative times ("3분 전"). Days left `D-6`; past dates show the date only. Counts use thousands separators (`1,284`) and a unit without a space (`23장`, `17권`). Date group headings may use the longer `9월 28일 (일)`; period headings keep their words (`2026년 10월`, `10월 중`, `2027 Q1`), and a month heading drops the current year (`10월`, both clients). Media lengths read `0:17`, `12:05`, `1:02:03`. Use the shared formatters in `src/shared/displayDate.ts` (`displayDate`, `displayTime`, `displayDateTime`, `daysUntil`, `ddayLabel`, `displayDuration`, `displayCount`) and the `DDay` component (`src/shared/ui/DDay.tsx`: a badge on shelves and rows, accent on the day; a quiet text form beside a date heading); `src/shared/sharedPieces.test.ts` fails on new hand-built dates or D-days.

Release calendars (PC and tablet, 2026-09-29): covers released on the same day sit under one date heading (`9.29  D-1`, a hairline under it), up to four per day block, so single-cover days still pack into the row; the bookmark is an icon only on the cover's top-right corner (outline white with a soft shadow; filled accent when on; no button face). Home’s Sun–Sat month grid (2026-10) separately combines saves/releases, day memo and ledger actions. Home requires exact dates; month/quarter-only dates retain their period label in the separate calendar. Today reads `오늘`; future exact dates use `D-6`, and past entries use the date. Wishlist entries for ports track their port platforms only.

### Feedback and motion

- **Press (tablet):** the face darkens to `--color-surface-pressed` while pressed and returns immediately on release; no scaling, no lingering pressed state. **Hover (PC):** the face lightens. Keyboard focus is a separate blue outline.
- **Selected chips:** `--color-filter-selected` face and weight 600; unselected text is muted. Segmented controls use the ivory sliding thumb described above.
- **Segmented drag exception:** the selected thumb lifts to scale 1.04 while it is dragged; this is the only scaling press feedback in the foundation.
- **Motion:** 90 ms small feedback (press, colour), 140 ms open/close (menus, sheets, popovers), 200 ms screen transitions; `--ease-standard`; no bounce, no looping decoration except the skeleton breathing. The accepted motion set in §10 (2026-10-02) defines the longer area switch, first-load appearance, viewer zoom, viewer strip, video strip and shelf pick motions.
- **Segment switch:** changing a segmented filter (e.g. 전체/게임/영화/애니, 관심) slides the list 16 px in from the side of the chosen segment and fades it from 0.5 in 200 ms, on both clients (tablet `useSegmentMotion`, PC the same values). Exception (user 2026-10-13): the series 미분류/전체 scope switch in 에셋 swaps in one quiet step once the new page is ready, like folder-to-folder moves.
- **Side panels (2026-10-02):** the Asset information panel docks beside the grid and pushes it aside, replacing the former overlay rule. It slides in 200 ms while visible tiles glide into place; a viewer panel also pushes its single image aside. Hover controls fade in 90 ms. Home attention rows expand/collapse in 140 ms. Reduced motion switches instantly, and refreshes never blank content.
- **Shared list scrubber (2026-10-02):** PC Assets, Collections grids/shelves, local Manga and online catalog/bookmarks use the same scrubber as the tablet, owned by `src/shared/ui/scrubber/`. A thin bar grows on use with a date/position bubble and hides shortly after release. PC Asset labels currently use loaded tiles; a full PC month TOC is not implemented.
- **Tablet scrubber:** a tap on the bottom band shows the date scrubber at the current position (it hides after about 2.6 s); dragging scrubs. The bar rises in with a slight settle (a small overshoot, the one approved exception to "no bounce", user 2026-09-29), the date bubble grows from the thumb and the list dims; leaving reverses it. The bubble stays on screen at both ends and its pointer follows the thumb.
- **Toasts:** success is shown in place (the changed row briefly tints toward `--color-success` and a check fades) — no success toast, except "되돌리기" after an undoable action (e.g. moving to the trash). Failures always show a one-line toast with "다시 시도".

### Theme

The default is the current dark neutral ("먹색") with the ivory accent. A light "종이" theme (`#f3f1ec` page, ink-dark selection instead of ivory) is a later Settings option; colours stay token-driven so themes only swap token values (see `part4.html` for the tried palettes).

### Notes and ledger (accepted 2026-10-02)

Reference: [accepted Notes / Ledger design](docs/prototypes/notes-ledger-20261002/README.md). Note kinds are 메모 (글 / 할 일), 가계부 and 암호 메모; the former checklist kind opens as 할 일.

- **메모:** one editing surface, with the caret at the end on open; no Markdown rendering, clickable Markdown links or separate read/edit mode. 글 uses plain lines without done circles; 할 일 has a done circle per item and folds completed items into 완료 N. Switching to 글 removes done marks; undo restores them. Old Markdown remains literal text.
- **Sections (revised 2026-10-03, user):** 글 is a plain memo: the untitled top part and each section body are one free text field each, with no per-line rows, plus button or line move menu. A separate 섹션 추가 button adds a named section (it opens its name for editing, then the caret goes to its body); there is no 섹션으로 만들기 or 섹션 풀기. Show section chips only with at least two named sections; a chip filters to one section. Reorder sections by dragging their titles or with 위로/아래로 in the section menu (이름 바꾸기, 위로, 아래로, 섹션 삭제). 할 일 keeps item rows (done circle per item, Enter at an item's end and a plus-only add row add items, Backspace on an empty item joins upward without deleting a section title) and gets the same 섹션 추가 button.
- **Moving and copying:** in 할 일, items move between sections with a hover move icon on PC and a long press on the tablet. Copy in 글 copies the whole section; in 할 일 it copies open items as a plain list. Both PC and tablet write directly in the note; there is no bottom quick-add field (tablet field removed 2026-10-03, user).
- **Compatibility:** the shared `src/notes/memo/` editor keeps a text body for sections and task marks; legacy checklist notes save as text on their first edit. Concurrent cross-device edits may retain conflict copies; there is no per-item merge of memo text.
- **가계부:** show 예산 → 고정 → 쓴 돈 → 남은 돈 with a budget meter and a selected wishlist item's effect, then this month's upcoming charges as a dated strip. Everyday spending is manual, with a one-line input; no external import.
- **Subscriptions:** show cycle tags, next charge and yearly cost per month. The detail dialog covers cycle, trial/first charge, price history, reminders and cancellation through the paid period. Confirmed or skipped charges leave upcoming/reminder rows; a moved confirmed charge counts only in its spending-entry month. Reminders are in-app; native notifications remain future work.
- **Wishlist:** price, where, priority and optional target month, plus 이번 달에 사면 남는 돈. 샀음 creates spending; 안 사기로 한 것 stays folded with restore/delete actions.

### Shared components first

Buttons, inputs, checkboxes, toggles, badges, segmented controls and tabs always come from the shared components in `_tools/app/src/shared/ui/` (used by both PC and tablet): `Button` (including `variant="quiet"`), `TextInput`/`Field`, `Checkbox`, `Switch`, `Badge`, `SegmentedControl`, `Tabs`. The small pieces are shared the same way (the tablet imports them through `mobile-client/ui.tsx`):

| Piece | Component | Use |
| --- | --- | --- |
| Count and media badges | `Badge` / `CountBadge` | `count` on tabs, rows and menus (tabular, `1,284`); `scrim` over media (`▶ 0:17`, `+15`, `24p`, `23장`); `corner` for a count pinned to an icon (rail 더보기/전송, tablet header; `99+` cap; `--badge-corner-height` 16 / 20); `accent` for NEW |
| Section label | `SectionLabel` | 5px square, title, optional `count` + `unit` (`1년 전 오늘 8장`), optional 16px `icon`, trailing `actions` or open chevron; the count is never written into the title |
| Empty and no result | `EmptyState` | block or `inline`, see States |
| Loading placeholder | `Skeleton` | one block per content shape; `label={null}` for siblings a parent already announces |
| Dates, D-day, durations | `displayDate.ts`, `DDay` | see Dates and numbers |

A screen's CSS may position these pieces (margin, absolute placement) but does not restyle their colour, size or type. If a screen needs a shape they lack, add a variant to the shared component instead of styling a local copy. Screen-specific controls are allowed only for surfaces designed as their own object — the media viewer, the manga reader, Works covers and cases, and the NieR selection marks — and the code says why. The older `Toggle` (a checkbox) and `TextField` are legacy; screens move to `Checkbox` and `TextInput` when they are migrated.

### What PC and tablet share (user, 2026-09-30)

Sharing is decided per layer, not per screen:

| Layer | Rule |
| --- | --- |
| Rules and wording: dates, D-day, sorting, grouping, labels, captions, counts | Always one shared module under `_tools/app/src/`; the tablet imports it and keeps no copy |
| Basic parts: buttons, badges, shelf cards, tiles, selection marks, empty states, skeletons | Always the shared component; the clients differ only through size tokens |
| Screen pieces: info panel contents, filmstrip, folder shelf, selection bar, toolbars | Shared by default; each client arranges them in its own layout |
| Screen frame and input: portrait layout, bottom sheets, long-press, swipe, bottom navigation | Tablet-owned |
| Data access: PC local library commands, tablet server reads | Separate per client; a shared piece takes plain data as props |

- A shared piece does not branch on the client. Differences are absorbed by size tokens and by the layout that places the piece; when that is not enough, that part stays tablet-owned rather than growing a "tablet mode" inside a PC component.
- Both clients are mid-redesign, so this applies **round by round**: a screen adopts the layers when its redesign round reaches it (PC first, tablet in the same round). Screens not yet redesigned on the PC are not refactored for sharing ahead of their round, and a PC design that is still changing is shared only once it is decided. Tablet copies made in earlier rounds are replaced when a later round touches the same piece, not in a separate sweep.
- While the tablet is still catching up, a tablet screen may trail the PC; it may not gain a **new** copy of a PC rule or basic part.

### Icons and rows

- Heroicons outline, stroke 1.5. Sizes 16 (inside badges and buttons), 20 (PC default: rows, toolbars), 24 (tablet default: top and bottom bars). Solid icons only for an on state (heart, pin). Icons follow text colour: muted at rest, bright when pressed or selected.
- List rows: PC one line 32 · two lines 48; tablet one line 48 · two lines 64. Rows with a cover use the two-line height.
- Touch targets on the tablet are at least 44.

### Rollout

The foundation applies to new and redesigned screens now (Home, Settings and the release calendar first). Existing screens are migrated screen by screen, checking wrapping and truncation on the device; there is no big-bang restyle. A style test (`src/styles/designFoundation.test.ts`) fails when a CSS file gains off-scale spacing, off-role font sizes or pill radii beyond its recorded baseline; lower the baseline when a screen is cleaned up.
