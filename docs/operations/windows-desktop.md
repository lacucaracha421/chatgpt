# Windows desktop development

## Checks from the repository root

Use PowerShell 7.2 or later (`pwsh`) for the scripts below. In the December 2026 Windows session, Git Bash failed during initialization and Windows PowerShell 5.1 could not authorize the script. PowerShell 7 ran the targeted Rust tests and Vitest workers ran normally. Preserve host security settings.

```powershell
pwsh -NoProfile -File scripts/cargo-test.ps1 -- -p lakomics-archive --lib
pwsh -NoProfile -File scripts/check-project.ps1
```

For a subset, run `./scripts/check-project.ps1 -Suite pc-tsc,tablet-tsc` inside PowerShell 7. The full command runs all eight groups. See [verification and log handling](../agents/implementation.md#project-health-commands). The ignored `.tmp/check-project/` and `.tmp/cargo-test/` directories retain logs across shell sessions. Use `npm.cmd` in PowerShell to avoid shell-specific script resolution.

The main development PC runs Windows 11 since the 2026-10-04 move from Linux. This page records how
work is done there; the application itself is the same React/Vite + Tauri app as on Linux
(`linux-desktop.md`).

## Paths

- Checkout: `V:\chatgpt` on a ReFS Dev Drive (`V:` is a dynamic VHDX remounted at boot). The older
  copy at `C:\laku\chatgpt` is a migration backup; do not work there.
- Active production library: `C:\laku\New_lakomics_assets`. The application resolves the configured
  library at runtime; never hard-code this path.

## Shells and Git

- Run Git directly in PowerShell. Use Git Bash for POSIX scripts where the host supports it.
- Use UTF-8 without a BOM for source and documentation. When piping Korean text to a native executable set `$OutputEncoding = [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)` in the current session. Follow the line endings in `.gitattributes`.
- `ssh` to the Cloud API host works from Windows OpenSSH (PowerShell); Git Bash's `ssh` has no known
  host entry for it. Tailscale SSH periodically asks for a browser check, which the user approves in
  their own terminal.

## Desktop app

- Dev run: `npm run tauri -- dev` from `_tools/app/`. Never launch `target\debug\lakomics.exe`
  directly.
- Release build: the user builds pushed `main` with the desktop shortcut "라쿠믹스 릴리즈 빌드"; the
  running release (`target\release\lakomics.exe`) does not pick up source changes. Rebuild only when
  asked.
- Login start: the Startup-folder shortcut `Lakomics.lnk` runs `C:\laku\autostart\start-lakomics.vbs`
  (outside the repository), which waits up to 3 minutes for `V:` to attach and then starts the release
  build. A second launch of the same build kind exits at once and brings the running window forward
  (`src-tauri/src/single_instance.rs`); dev and release builds do not block each other.
- Rust formatting rules from `AGENTS.md` apply unchanged (`rustfmt` per changed file, never write-mode
  `cargo fmt`).

## Server tests

The Windows runner uses `server/lakomics-api/.venv/Scripts/python.exe`. Set `SERVER_PYTHON` to the absolute path of another prepared interpreter if needed. A focused check from `server/lakomics-api` is `.\.venv\Scripts\python.exe -B -m unittest tests.test_asset_search_performance`. Large benchmarks are opt-in.

On 2026-12-12 the Windows sandbox denied a hard link in the server's temporary catalog fixture (`os.link`, WinError 5, `tests.test_manga_index`). A targeted reproduction is `.\.venv\Scripts\python.exe -B -m unittest -f tests.test_manga_index`. Rust artwork imports can fall back to a copy when hard links fail. A test expecting subsequent edits to propagate through a link may therefore fail in this session. Check each traceback before assigning the same cause to other failures. Keep the original checks and host restrictions in place.

For an existing WSL environment, the [server test guide](../../server/lakomics-api/tests/README.md) applies in the Linux checkout or mounted repository. Windows and WSL may have different codec support. Report the interpreter used and any failures separately.

## Android builds

Locate the SDK and Java installation explicitly if they are absent from PATH. A sandbox may redirect `LOCALAPPDATA`. Verify the SDK location against the user profile before assuming it is missing.
From the repository root in PowerShell 7, verify the local paths before building. Rebuild the frontend first because `android/build.py` packages the existing contents of `android/assets`.

```powershell
$env:PYTHON = (Get-Command python.exe).Source
$sdk = Join-Path $env:USERPROFILE 'AppData/Local/Android/Sdk'
$jdk = 'C:/Program Files/Eclipse Adoptium/jdk-21.0.12.101-hotspot'
Push-Location -LiteralPath _tools/app
try {
    npm.cmd run mobile:build
    if ($LASTEXITCODE) { throw 'Mobile frontend build failed' }
} finally { Pop-Location }
& $env:PYTHON android/build.py --sdk-root $sdk --java-home $jdk
```

The ignored local signing keystore is `android/build/debug.keystore`. For an authorized device check, use `platform-tools/adb.exe` under the verified SDK root. The wireless debugging port can change.
