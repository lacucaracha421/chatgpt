# Lakomics Design Theme Rule — Pure Charcoal Cassettepunk

> Status: **Active PC theme (implemented 2026-12-03)** — Android tablet parity deferred and tracked under [`THEME-CASSETTEPUNK-001`](../roadmap/lakomics-backlog.md#theme-cassettepunk-001).
> Scope: governs Lakomics PC (canonical, fully rolled out across Rounds 1–4) and the planned Android tablet parity pass (`DESIGN.md` §12 shared palette/controls, with touch/portrait navigation adaptation). Any new screen or UI edit on PC MUST follow this rule verbatim.

---

## 1. Core Identity & Non-Negotiables

Lakomics uses a **Pure Charcoal Cassettepunk** aesthetic inspired by **ARC Raiders** and **Starfield** industrial hardware (calibrated for 6+ hour daily desktop comfort):

- **Calm optical-neutral dark base + crisp analog hardware craft.**
- **85 / 10 / 5 color budget:**
  - **85% Pure Charcoal** (100% neutral `R=G=B` dark surfaces — zero warm brown, orange, or blue cast so artwork, manga covers, and videos display with reference-monitor color accuracy and minimal eye fatigue).
  - **10% Inverted Vintage Cream** (primary foreground typography and active selection slabs).
  - **5% Precision Signal Pigments** (Burnt Orange, Calibrated Petrol Teal, Warm Ochre — strictly functional, never decorative wallpaper).
- **Finish level: Balanced (`균형`).** Subtle machined bevels and tactile physical feedback without noisy CRT scanlines, heavy film grain, or wireframe clutter.

### Strictly Forbidden ("No AI-Slop" Rule)

- **No orange, brown, or sepia cast** in dark background, panel, border, or muted-text surfaces.
- **No glassmorphism** (frosted blur panels, floating translucent pill docks).
- **No decorative purple/pink/rainbow gradients** or ambient neon drop-shadow glows.
- **No large rounded SaaS cards** (`border-radius > 4px` on desktop controls/cards) or pill-shaped buttons/badges.
- **No repeated multi-color stripes** on cards, rows, or sub-panels (the 4-color cassette datum ribbon appears **once** at the window top edge).
- **No glaring bright white grid lines** or full-box bright outlines on dense grids such as the Home calendar.
- **No explanatory prose, helper subtitles, onboarding hints, or decorative telemetry strings.** The user already knows how Lakomics works; never explain UI mechanics in text where a color, LED dot, or symbol suffices.

---

## 2. Color & Elevation System

### 2.1 4-Step Physical Elevation Ladder (Pure Charcoal — 0% Hue Cast)

| Role | Token intent | Hex | Usage |
| --- | --- | --- | --- |
| Outer frame | `--outer-bg` | `#0b0b0b` | Window outer surround / deepest backdrop |
| Recessed well | `--well` | `#101010` | Gallery optical canvas, recessed channel deck, drop bays, memo/search inputs |
| Calendar cell | `--cal-bg` | `#121212` | Home month calendar cell base |
| Main chassis | `--bg` | `#161616` | Main workspace surface, toolbar bar, secondary rows |
| Raised panel | `--panel` | `#1d1d1d` | Top deck bar, sidebars, right utility column, dialogs, popovers |
| Keycap / active hover | `--plate-hi` | `#262626` | Interactive buttons, hovered cards/rows |
| Keycap hover | `--plate-hover` | `#2f2f2f` | Button hover state |
| Keycap depressed | `--plate-press` | `#131313` | Active/pressed keycap state |

### 2.2 Hairlines & Light Physics

| Role | Value | Rule |
| --- | --- | --- |
| Calendar inner grid | `#202020` | Whisper-quiet divider (`border: 0` first on `<button>` cells, then `1px` right/bottom only) |
| Quiet structural seam | `#282828` | Panel dividers, calendar outer frame, section rules |
| Crisp interactive seam | `#3b3b3b` | Keycap buttons, top deck border, focused container seams |
| Hover border | `#545454` | Hovered buttons and focusable controls |
| Top catchlight | `rgba(240, 238, 227, 0.055)` / `0.11` | `inset 0 1px 0` top anodized bevel on raised panels and keycaps |
| Recessed shadow | `inset 0 1px 3px rgba(0, 0, 0, 0.5)` | Recessed troughs (channel deck, memo textarea, drop bay) |
| Micro-grain | `opacity: 0.024` max | Optional subtle matte powder-coat on outer app shell only; never over media |

### 2.3 Foreground Typography (Inverted Vintage Cream)

- **Primary text & active slab fill:** `#f0eee3` (~15.7:1 AAA on `#161616`)
- **Secondary body text:** `#cbc9c0` (~11.3:1 AAA)
- **Muted metadata / labels:** `#9a9a9a` (~6.8:1 AA+ — pure neutral, no brown haze)
- **Dim micro-indices / inactive icons:** `#6b6b6b`
- **Dark ink on Cream / Orange / Ochre slabs:** `#141414`

### 2.4 Precision Signal Pigments (Functional Roles Only)

| Pigment | Hex (Fill / Hover / Tint) | Exclusive Functional Role |
| --- | --- | --- |
| **Burnt Cassette Orange** | `#e3602d` / `#f0713f` / `rgba(227,96,45,0.13)` | Primary CTA, Today date badge, `오늘의 픽` (hot/NSFW mode), active item marker, pending review pip |
| **Calibrated Petrol Teal** | `#2ba1bc` (text/LED) · `#14667a` (button fill) / `rgba(43,161,188,0.13)` | `전송` (Transfer), VPS/cloud sync LED & badges, secondary telemetry/counts. Lifted from `#0d6f89` so dark-mode contrast reaches `>= 6.0:1`. |
| **Warm Ochre** | `#dfb346` / `rgba(223,179,70,0.13)` | `신간` (NEW releases), bookmarks/stars, `오늘의 카드` highlight, conditional USB `비밀` vault tab |
| **Weekend / Utility** | Sun `#e57364` · Sat `#68abc4` · Memo `#5ca67a` · Danger `#df574c` | Harmonized low-glare calendar weekends, memo indicators, destructive actions |

---

## 3. Shell & Navigation Architecture (Top Deck)

PC transitions from the legacy left area rail to a unified **Top Deck** shell to maximize horizontal space for the Home calendar, Asset gallery, Collection bookshelves, and Archive browser:

1. **Single 3px Cassette Datum Ribbon:** sits across the top window edge (`Cream 3.4fr · Ochre 0.9fr · Orange 1.3fr · Teal 1.3fr`). Never duplicated elsewhere.
2. **Single 46px Top Deck Header (`#1d1d1d`):**
   - **Left:** Cassette reel emblem + `LAKOMICS` wordmark (returns to Home).
   - **Center (Recessed Channel Deck, `#101010`):** Centered at exact 50% of the window width (`>= 1180px`, fallback auto-margin below `1180px`), holding all real top-level areas in one horizontal mechanical bar:
     `01 홈` · `02 에셋` · `03 컬렉션` · `04 망가` · `05 서고` · `06 메모` · `07 전송` (+ conditional `USB 비밀` in Ochre when the USB vault is mounted).
     - Active tab renders as a solid **Vintage Cream (`#f0eee3`) slab** with `#141414` bold text and **Burnt Orange** index (`01`..`07`, rendered via `data-code` CSS pseudo-element so accessible button labels remain clean Korean names).
     - Unseen received-file count on `전송` renders as a compact Petrol Teal badge.
   - **Right Tail:**
     - `찾기` recessed trigger displaying `Ctrl Q` keycap (opens the Command Palette; `Ctrl+Q` remains global).
     - `더보기` keycap button (orange pip when review queues > 0) opening a crisp drop-down popover for `유사 이미지 검토`, `미분류`, `아티스트`, `링크 보관`, `휴지통`, `설정`, and `절약 모드`.
     - Lightweight mode badge, Cloud status center, and native window controls integrated as a right-aligned sibling outside `<nav aria-label="주요 영역">`.
3. **Contextual Sidebars:** Only areas that own deep trees/lists (`에셋`, `망가`, `서고`, `메모`, `설정`) render a left index sidebar (`#1d1d1d`, right seam `#282828`). `홈`, `컬렉션`, `전송`, and `비밀` use full horizontal width.
4. **Tablet Parity (`DESIGN.md` §12):** Android tablet shares the exact Pure Charcoal palette, Cream active slabs, signal pigments, and control styling; navigation adapts to portrait touch ergonomics (bottom/top compact nav + pull-down section shade) rather than cramming 8 desktop tabs into a narrow phone/portrait bar.

---

## 4. Minimal-Text & Signal-First Rule (Expert Single-User Ergonomics)

The user already knows the program's structure and workflows. **Write text ONLY where strictly necessary** (user content such as titles, dates, counts, notes, folder names, and genuinely ambiguous or destructive actions); communicate everything else through **color, LED pips, spatial grouping, or geometric symbols**:

- **No explanatory copy:** Omit screen descriptions, section subtitles, drop-zone instructions, footer telemetry banners, and "how to use" hints.
- **Color & symbols over words:**
  - Sync / connection / ready state → **Petrol Teal LED dot** (or subtle state color) rather than verbose `"동기화 완료"` / `"SYNC OK"` / `"READY"` banners.
  - Pending review / attention / hot mode → **Burnt Orange dot, badge count, or bar** rather than multi-word warning labels.
  - New releases / bookmarks / USB vault → **Warm Ochre mark / star / lock symbol**.
  - Routine controls (transfer bay, view switch, sort, privacy mask, refresh) → crisp **geometric icon** or a single concise word at most; keep `aria-label` / hover tooltip only for disambiguation when needed.
- **Typography dual-voice (where text IS required):**
  - **Korean/Latin content & essential labels:** `Pretendard` (with offline bundled fonts and `Malgun Gothic` / system fallback).
  - **Numbers & compact codes:** Tabular monospace (`Cascadia Mono`, `JetBrains Mono`, `Consolas`, `font-variant-numeric: tabular-nums`) strictly for numeric counts, dates, durations, amounts, and shortcut keys (`Ctrl Q`).
  - Never uppercase user-created folder, album, or work names.

---

## 5. Tactile Controls & Screen-Specific Craft Rules

- **Geometry:** `2px` radius on chips/badges/media frames, `3px` on buttons/inputs/containers. Zero pill buttons.
- **Keycap Buttons:** Raised `#262626` plate, `1px` `#3b3b3b` border, top `1px` catchlight, `1px` bottom shadow lip, and physical `translateY(1px)` press detent.
- **Mechanical Segmented Selectors:** Recessed `#101010` trough holding flush equal-width buttons; selected option turns into a crisp **Cream** slab (or **Burnt Orange** for hot modes such as `쇼츠`).
- **Home 2-Column Balance, Fit-Height Viewport & Quiet Calendar:**
  - Desktop Home (`> 780px`) fits 100% of the viewport height with no outer page scroll (`overflow: hidden` and equal `repeat(6, minmax(0, 1fr))` calendar rows) and omits the secondary `ViewToolbar` date strip below the Top Deck.
  - Left column: spacious month calendar with `#121212` cells and `#202020` internal hairlines (always reset `border: 0` on `<button>` cells so native borders never leak).
  - Selected day: `#1f1f1f` surface + `2px` top Cream bar + subtle `rgba(240, 238, 227, 0.22)` outline — never a bright white 4-sided box.
  - Today cell: Burnt Orange date chip (`#e3602d` with `#141414` bold numerals) + ultra-subtle `5.5%` top orange wash.
  - Right column (`264–312px` slim panel, matched cleanly to calendar height): `오늘의 카드` + compact `88×88` recessed `전송` drop bay (`RecessedBay`, Petrol Teal corner registration marks, and `SignalDot` LED — no verbose instruction text) → `오늘의 픽` 3-segment selector → compact `오늘 할 것` rows (`SignalDot` + short label + tabular count) → selected-day memo & releases (PC Home omits the redundant date header, ledger, all-subscriptions, and wishlist sections while keeping their exports in `HomeDay.tsx` for the tablet day sheet) → `빠른 메모` recessed textarea filling remaining height.
- **Shared Hardware Primitives (`_tools/app/src/shared/ui/` & `controls.css`):**
  - `DatumRibbon` — single `3px` 4-color strip at the window top edge.
  - `SignalDot` — `6px` LED status indicator (`orange`, `teal`, `ochre`, `moss`, `danger`, `muted`) used in Home attention/transfer, Exchange status, and Top Deck indicators.
  - `RecessedBay` — `#101010` recessed hardware slot with optional diagonal corner brackets (`HomeTransfer` drop bay, `ExchangeView` drag-drop veil).
  - `.ui-reticle` — corner viewfinder brackets (`⌜ ⌝ ⌞ ⌟`) invisible at rest, appearing on hover (Cream) and selection (Burnt Orange) across Assets, Archive, Vault, and Manga covers.
- **Media Galleries (`에셋`, `서고`, `비밀`, `망가`):**
  - Canvas sits on `#101010` neutral well.
  - Artwork tiles stay **clean and borderless at rest** (no captions cluttering the image unless required by view mode).
  - Precision **corner viewfinder brackets (`⌜ ⌝ ⌞ ⌟`)** appear ONLY on hover (Cream) or selection (Burnt Orange).
- **Collections (`컬렉션`):**
  - Preserve real-proportion physical manga/game/movie/AV shelves (`DESIGN.md` §8), resting on matte charcoal shelves (`#111111 → #1e1e1e`, ledge `#2c2c2c`) inside a `#101010` well so printed cover/spine colors stand out with zero color cast.
- **Utility & Secondary Workspaces (`메모`, `전송`, `유사 검토`, `휴지통`, `설정`):**
  - `메모`: raised `#1d1d1d` note cards with Burnt Orange selection, Warm Ochre pins, Petrol Teal sync indicators, and `#101010` recessed key/PIN/secret inputs.
  - `전송`: Petrol Teal transfer bars, delivered marks, `SignalDot` connection status, and `RecessedBay` teal drop veil.
  - `유사 검토` & `휴지통`: `#101010` optical comparison/thumbnail wells, Burnt Orange deciding clue chevron & card selection, Petrol Teal scan progress.
  - `설정`: `#121212` side rail with Inverted Vintage Cream active slab + `3px` Burnt Orange left notch, `#101010` recessed token inputs and `<kbd>` keycaps.
- **Zero-Flash & Reduced Motion:** Preserve Lakomics's strict no-flash/no-pop-in media rules; keep control transitions crisp (`50–90ms`) and respect `prefers-reduced-motion`.

---

## 6. Reference Prototype

- Approved interactive full-tabs specimen (session artifact): `lakomics-full-tabs-cast-iron.html` (Pure Charcoal default, Top Deck, Balanced finish, covering `홈`, `오늘의 픽`, `에셋`, `컬렉션`, `망가`, `서고`, `메모/가계부`, `전송`, `비밀`, `찾기 Ctrl+Q`, and `더보기`).
