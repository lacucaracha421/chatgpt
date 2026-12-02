import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

if (process.platform === "win32") {
  const pathKey = Object.keys(process.env).find(
    (key) => key.toLowerCase() === "path",
  );
  if (pathKey) {
    process.env[pathKey] = process.env[pathKey].replaceAll('"', "");
  }
}

const rawArgs = process.argv.slice(2);
const tauriArgs = [...rawArgs];
// Default `tauri build` to only the main desktop binary (`lakomics`), skipping the 7 CLI
// probe/migration binaries under `src/bin/` unless the caller explicitly overrides targets.
if (tauriArgs[0] === "build") {
  const dashIndex = tauriArgs.indexOf("--");
  const cargoArgs = dashIndex >= 0 ? tauriArgs.slice(dashIndex + 1) : [];
  const hasTargetOverride = cargoArgs.some(
    (arg) =>
      arg === "--bin" ||
      arg.startsWith("--bin=") ||
      arg === "--bins" ||
      arg === "--all-targets" ||
      arg === "--examples",
  );
  if (!hasTargetOverride) {
    if (dashIndex >= 0) {
      tauriArgs.splice(dashIndex + 1, 0, "--bin", "lakomics");
    } else {
      tauriArgs.push("--", "--bin", "lakomics");
    }
  }
}

const cliPath = fileURLToPath(
  new URL("../node_modules/@tauri-apps/cli/tauri.js", import.meta.url),
);
const child = spawn(process.execPath, [cliPath, ...tauriArgs], {
  env: process.env,
  stdio: "inherit",
});

child.on("error", (error) => {
  console.error(`Failed to start the Tauri CLI: ${error.message}`);
  process.exitCode = 1;
});
child.on("exit", (code) => {
  process.exitCode = code ?? 1;
});
