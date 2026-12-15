# Active extension development

Root `AGENTS.md` applies. `extension-list/` is the user's current and active Lakomics browser extension.

## Scope boundary

- For ordinary requests about “the extension”, “the list extension”, collection UI, classification picker, X/forum capture, pairing, or extension UX, modify `extension-list/` only.
- The legacy `extension/` tree was removed on 2026-09-26; do not recreate or mirror changes into it.
- The active extension consumes the live classification tree supplied by Lakomics/server; do not hardcode app classifications unless an offline contract specifically requires it.
- Keep `icons/` self-contained inside this directory and keep manifest icon paths relative to `extension-list/`.
- Preserve the browser's native context menu and keyboard shortcuts. Keep image translation independently configurable, including its own site exclusions. Route the chosen image to its originating frame. See [Image translation and browser menus](README.md#image-translation-and-browser-menus).
- Edit the source directory. Treat [slim output](README.md#source-and-slim-packages) as generated. Building a copy leaves the browser's loaded path unchanged. Switch the installed copy or publish a package only when the user explicitly requests that action.

## Verification

- From `extension-list/`, use `node --test tests/<file>.test.mjs` for a focused check and `npm test` for the collector suite. See [verification](README.md#verification) for fixture coverage.
- `manifest.json` is the active extension version and entrypoint source of truth.
- Do not commit connection secrets, tokens, or machine-specific credentials.
