# Mooncurse status prototype

Open index.html directly. Keep all four runtime files together. No server, network requests, dependencies or save data are required. Selene is an original adult character aged 29. The portrait is AI generated.

- The initial view shows Eros. Left and right change pages. Up and down select rows. Click or tap a row to inspect its source. Enter toggles the displayed curse when available. Reset and reload return to the opening state.
- status.js owns the sample stats, curses and temporary selection. Positive and negative changes share the same pink color. The sign indicates direction. Sealing a curse removes every modifier it contributes across both stat pages. The curse page lists potential effects even while sealed.
- Reference check: sealing the first curse changes excitement from 72 to 48 and sensitivity from 71 to 55. The third trades mental strength and resistance for magic power and corruption.
- Game integration is open. Replace the sample state with the game's character data and route sealing through its action rules. The demo assumes free reversible sealing and one source per affected stat in the detail panel. If effects stack, list all sources there and use stable IDs instead of localized labels. Time, floor, level and curse ranks are illustrative. No combat, progression, save system or engine choice is implied.
