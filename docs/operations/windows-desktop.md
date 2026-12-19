# Windows desktop development

For PC work, start with the [Rust/Slint gallery](../../_tools/app/scripts/perf/gallery/README.md). Before a build, follow [Desktop app](#desktop-app) below.

## Checks from the repository root

The following wrappers cover the Tauri workspace and repository suites. For `gallery-native`, use the [focused gallery checks](../../_tools/app/scripts/perf/gallery/README.md#choose-a-focused-check).

Use PowerShell 7.2 or later (`pwsh`) for the scripts below. In the December 2026 Windows session, Git Bash failed during initialization and Windows PowerShell 5.1 could not authorize the script. PowerShell 7 ran the targeted Rust tests and Vitest workers ran normally. Preserve host security settings.

```powershell
pwsh -NoProfile -File scripts/cargo-test.ps1 -- -p lakomics-archive --lib
pwsh -NoProfile -File scripts/check-project.ps1
```

For a subset, run `./scripts/check-project.ps1 -Suite pc-tsc,tablet-tsc` inside PowerShell 7. The full command runs all eight groups. See [verification and log handling](../agents/implementation.md#project-health-commands). The ignored `.tmp/check-project/` and `.tmp/cargo-test/` directories retain logs across shell sessions. Use `npm.cmd` in PowerShell to avoid shell-specific script resolution.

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

- Before a desktop build, close the running Lakomics app. If closing the window leaves it in the system tray, use the tray menu's **종료** action. Preserve unsaved work and allow saves to finish. If a background process remains after normal exit, verify its executable path, PID and start time, then terminate that Lakomics process without another prompt. Verify exit before building. Leave the app closed unless a launch is requested or needed for an authorized runtime check.
### Rust/Slint gallery

Use PowerShell in `_tools/app/scripts/perf/gallery/`. Follow the [build and fixture instructions](../../_tools/app/scripts/perf/gallery/README.md#build-and-open-the-gallery) for `gallery-native.exe`. For numbered builds, follow the [component instructions](../../_tools/app/scripts/perf/gallery/AGENTS.md) and [release procedure](../../_tools/app/scripts/perf/gallery/README.md#numbered-windows-releases). Check the requested binary and any affected shortcut targets and arguments. A shortcut may select a different decoder or an older build.

### Tauri desktop

- For Tauri development run `npm.cmd run tauri -- dev` in `_tools/app/`. Tauri starts Vite on port 1420. Never launch `target\debug\lakomics.exe` directly. Check the package directory, served frontend and native restart before attributing behavior to an edit.
- For a requested Tauri release run `npm.cmd run tauri -- build` in `_tools/app/`. The [Tauri wrapper](../../_tools/app/scripts/run-tauri.mjs) selects the main binary and [Tauri configuration](../../_tools/app/src-tauri/tauri.conf.json) runs the frontend build. Wait for the command to exit and verify the requested artifacts under `src-tauri/target/release/` and `bundle/` there, allowing for a custom `CARGO_TARGET_DIR`. Report installation or restart separately. A running instance keeps its loaded code.
- The desktop shortcut "라쿠믹스 릴리즈 빌드" was used for pushed `main`. A local source build needs no Git write. Check the shortcut target before relying on which checkout it builds.
- In the earlier Tauri setup, the Startup-folder shortcut `Lakomics.lnk` ran `C:\laku\autostart\start-lakomics.vbs`
  (outside the repository), which waits up to 3 minutes for `V:` to attach and then starts the release
  build. A second launch of the same build kind exits at once and brings the running window forward
  (`src-tauri/src/single_instance.rs`); dev and release builds do not block each other.
- Rust formatting rules from `AGENTS.md` apply unchanged (`rustfmt` per changed file, never write-mode
  `cargo fmt`).

For a browser preview with fixtures, use a dedicated PowerShell session in `_tools/app/`. The `dev:preview` npm script uses POSIX environment syntax. Its PowerShell equivalent below keeps `LAKOMICS_PREVIEW` local to the preview and restores the prior setting on exit.

```powershell
$previousPreview = $env:LAKOMICS_PREVIEW
try {
    $env:LAKOMICS_PREVIEW = '1'
    npm.cmd run dev -- --port 1430 --strictPort
    if ($LASTEXITCODE) { throw 'Vite preview failed' }
} finally { $env:LAKOMICS_PREVIEW = $previousPreview }
```

The [preview configuration](../../_tools/app/vite.config.ts) replaces Tauri calls with browser fixtures. Keep this flag unset for native development and release builds.

## Server tests

The Windows runner uses `server/lakomics-api/.venv/Scripts/python.exe`. Set `SERVER_PYTHON` to the absolute path of another prepared interpreter if needed. A focused check from `server/lakomics-api` is `.\.venv\Scripts\python.exe -B -m unittest tests.test_asset_search_performance`. Large benchmarks are opt-in.

On 2026-12-12 the Windows sandbox denied a hard link in the server's temporary catalog fixture (`os.link`, WinError 5, `tests.test_manga_index`). A targeted reproduction is `.\.venv\Scripts\python.exe -B -m unittest -f tests.test_manga_index`. Rust artwork imports can fall back to a copy when hard links fail. A test expecting subsequent edits to propagate through a link may therefore fail in this session. Check each traceback before assigning the same cause to other failures. Keep the original checks and host restrictions in place.

For an existing WSL environment, the [server test guide](../../server/lakomics-api/tests/README.md) applies in the Linux checkout or mounted repository. Windows and WSL may have different codec support. Report the interpreter used and any failures separately.

## Android builds

Locate the SDK and Java installation explicitly if they are absent from PATH. A sandbox may redirect `LOCALAPPDATA`. Verify the SDK location against the user profile before assuming it is missing.
From the repository root in PowerShell 7, verify the local paths before building. Rebuild the frontend first because `android/build.py` packages the existing contents of `android/assets`.

```powershell
$python = (Get-Command python.exe -ErrorAction Stop).Source
$sdk = $env:ANDROID_SDK_ROOT
if (!$sdk) { $sdk = Join-Path $env:USERPROFILE 'AppData/Local/Android/Sdk' }
if (!(Test-Path -LiteralPath (Join-Path $sdk 'platforms/android-35/android.jar'))) { throw 'Check ANDROID_SDK_ROOT and SDK 35' }
$jdk = $env:JAVA_HOME
if (!$jdk -or !(Test-Path -LiteralPath (Join-Path $jdk 'bin/javac.exe'))) { throw 'Set JAVA_HOME to the installed JDK' }
Push-Location -LiteralPath _tools/app
try {
    npm.cmd run mobile:build
    if ($LASTEXITCODE) { throw 'Mobile frontend build failed' }
} finally { Pop-Location }
& $python android/build.py --sdk-root $sdk --java-home $jdk
if ($LASTEXITCODE) { throw 'APK packaging failed' }
```

The ignored local signing keystore is `android/build/debug.keystore`. For an authorized device check, use `platform-tools/adb.exe` under the verified SDK root. The wireless debugging port can change.
