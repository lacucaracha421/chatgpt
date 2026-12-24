# Windows desktop development

For PC work, start with the [Rust/Slint gallery](../../desktop/README.md). Before a build, follow [Desktop app](#desktop-app) below.

## Checks from the repository root

The following wrappers cover the Tauri workspace and repository suites. For `gallery-native`, use the [focused gallery checks](../../desktop/README.md#choose-a-focused-check).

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

- Leave the installed Lakomics app running for separate builds and isolated tests. Use generated libraries for edits and keep the production writer with the installed app. For an authorized Rust/Slint update, `install-pc.ps1 -WaitForExit` can check the staged copy and wait for exit before switching installations. Preserve unsaved work and allow saves to finish. If closing for replacement leaves the native app in the system tray, use **완전 종료**. Verify exit before switching.
### Rust/Slint gallery

Run Cargo from `desktop/`. Follow the [component instructions](../../desktop/AGENTS.md) and [Windows release procedure](../../desktop/README.md#windows-releases). The local Windows install root is `V:\Lakomics`. The taskbar shortcut opens `V:\Lakomics\PC\gallery-native.exe` with the saved decoder, library and edit options. Preserve those arguments on updates. Use [generated media](../../desktop/README.md#build-and-open-the-gallery) for runtime checks. Keep the backup of the pre-migration build separate from normal release rotation.

### Retired Tauri desktop

The Tauri client's screens were [removed on 2026-12-24](../adr/0041-retire-tauri-react-client.md). Its launch, packaging and measurement scripts followed. The Startup-folder shortcut `Lakomics.lnk` runs `C:\laku\autostart\start-lakomics.vbs` (outside the repository). Since 2026-12-24 that script waits up to 3 minutes for `V:` and starts `V:\Lakomics\PC\gallery-native.exe` with the taskbar shortcut's options. Update both when those options change.

Rust formatting rules from `AGENTS.md` apply unchanged (`rustfmt` per changed file, never write-mode `cargo fmt`).

## Server tests

The Windows runner uses `server/lakomics-api/.venv/Scripts/python.exe`. Set `SERVER_PYTHON` to the absolute path of another prepared interpreter if needed. A focused check from `server/lakomics-api` is `.\.venv\Scripts\python.exe -B -m unittest tests.test_asset_search_performance`. Large benchmarks are opt-in.

On 2026-12-12 the Windows sandbox denied a hard link in the server's temporary catalog fixture (`os.link`, WinError 5, `tests.test_manga_index`). A targeted reproduction is `.\.venv\Scripts\python.exe -B -m unittest -f tests.test_manga_index`. Rust artwork imports can fall back to a copy when hard links fail. A test expecting subsequent edits to propagate through a link may therefore fail in this session. Check each traceback before assigning the same cause to other failures. Keep the original checks and host restrictions in place.

The Cloud API is developed and tested on Windows. The production host still runs Linux. Follow the [server test guide](../../server/lakomics-api/tests/README.md) for media tools, storage and the Windows test runner.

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
