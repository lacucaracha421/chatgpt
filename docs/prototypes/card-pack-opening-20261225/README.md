# Card pack opening (2026-12-25)

Mockup of the redesigned booster pack, card faces and opening sequence for the card collection. Claude built the 3D stage, pack print and interactions. Gemini (Antigravity, Neon) made the character art, card print and sounds. All art here is generated for the mockup and nothing comes from the production library.

## Open it

Serve the repository root, because WebGL cannot read images from `file://`:

```powershell
python -m http.server 8792 --bind 127.0.0.1
```

Then open `http://127.0.0.1:8792/docs/prototypes/card-pack-opening-20261225/index.html`.

## Flow

1. **Box**: drag a pack up out of the display box.
2. **Pack in hand**: it tilts with the pointer. Drag sideways to see the back. Drag along the top from left to right to tear it. The torn line follows the pointer.
3. **Open pack**: pull the cards up. They come out with their backs to the player and turn over together.
4. **Stack**: slide the cards aside from the lowest tier up. The edge of the next SSR shines while the top card moves.
5. **Last card**: stays covered. Peel any edge or corner to peek, and pull further to turn it.
6. **Reveal**: UR and LR dim the table and light the card from behind.
7. **Result**: pick the cards to keep. They go into an album page.

Every gesture also has a button. `연출 건너뛰기` jumps to the result. `prefers-reduced-motion` drops particles and the light sweep.

The `카드 디자인` tab shows all six tiers. Hover to tilt, click to enlarge and click again to flip.

`#tear`, `#peel-lr`, `#show-ur`, `#result`, `#cards-ssr` and similar anchors open one state. `?still` freezes it for a screenshot. The `시안용 결과` picker is only for the mockup.

## Other art

A script that sets `window.REAL = { cards, pack }` and `window.ART` (name to data URI) before `stage.js` replaces the sample art. Without a `cut` picture an SSR, UR or LR card shows full art. Copies made with library pictures stay in the ignored `.tmp/` folder and are never committed.

## Card face directions

`faces.js` holds three card face directions. Every tier has its own composition, lettering and material.

- A lettering (`type`): the name grows from a caption to the scenery behind the figure.
- B frame (`frame`): the window opens tier by tier until the figure steps out of it.
- C ink (`ink`): one ink, tinted inks, full colour with a spot plate, foil, gold on black, engraved gold.

The lettering direction was picked. A card with `en` sets it in Anton with the Korean name in reading size; `en` comes from the linked tag without its brackets. Korean-only names take a font per tier (user, 2026-12-25): Gasoek One for N and R, Partial Sans KR for SR, SSR and LR, Baekrokdang Goje slightly thickened for UR. The mockup loads them from the web, with Noto Serif KR standing in offline.

Font terms, read on 2026-12-25: Gasoek One and Baekrokdang Goje are under the SIL Open Font License, so the app can bundle them with their licence text. Partial Sans KR allows every commercial use and, per noonnu's summary, embedding in programs, but not redistributing the font file. The app is for the user's own use only and will not be redistributed (user, 2026-12-25), so the PC and tablet builds may include all three fonts. This repository is public, so keep the Partial Sans KR file out of it and place it locally at build time. Check the terms again before giving a build to anyone else.

`?face=type`, `serif`, `latin`, `quiet`, `frame`, `ink` and `now` still open the earlier faces.

## Files

| File | Content |
| --- | --- |
| `gl.js` | WebGL2 layer and shaders: foil pack, bending and peeling card, per-tier foils, mat, lights |
| `print.js` | Pack, display box, album page and mat print |
| `cards.js` | Card faces and back: `CardPrint.compose(card, images, scale)`, `CardPrint.back(scale)` |
| `stage.js` | Scene states, motion and input |
| `sound.js` | Synthesised sounds, no audio files |
| `img/` | Generated art. `*-cut` files have a transparent background |

The shaders use no library, so they can move to the PC app's `glow` pass (`desktop/src/gl_video.rs`). That port has not been tried.
