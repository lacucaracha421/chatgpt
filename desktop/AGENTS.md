# Lakomics desktop

Follow the repository [AGENTS.md](../AGENTS.md). This is the primary Rust/Slint
PC app. Develop, test and release it on Windows only. Run Cargo here. Keep the shared backend in `../_tools/app/src-tauri/`.

- When porting an existing Tauri feature, follow the [PC feature port guide](../docs/agents/pc-feature-ports.md).
- Use one `target/` for development and the [focused checks](README.md#choose-a-focused-check).
  Keep experiments, logs and generated checks outside the source tree. Never
  use a build or scratch directory as the only home of a library backup.
- Leave the installed app running for separate builds and fixture checks.
  Verify exit before replacing it. For an authorized install,
  follow [Windows releases](README.md#windows-releases). Preserve the fixed
  shortcut target and launch options. Do not create numbered releases.
- Keep the installed app and the last good version separate from Cargo.
  Verify the installed executable before reporting an update.
