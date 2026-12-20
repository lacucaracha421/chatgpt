import { spawn } from "node:child_process";
import { mkdir, mkdtemp, rm, stat } from "node:fs/promises";
import { existsSync } from "node:fs";
import { build, preview } from "vite";
import { previewMediaPlugin } from "../src/preview/mediaPlugin.ts";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import path from "node:path";

const supportedViews = [
  "home", "assets", "assets-folder", "artists", "albums", "collections",
  "collection-detail", "calendar", "manga", "manga-catalog", "archive", "notes", "settings",
];
const views = process.argv.length > 2 ? process.argv.slice(2) : supportedViews;
if (views.some(view => !supportedViews.includes(view))) throw new Error("Unknown preview view");
const roots = [process.env.ProgramFiles, process.env["ProgramFiles(x86)"], process.env.LOCALAPPDATA].filter(Boolean);
const browser = ["Google/Chrome/Application/chrome.exe", "Chromium/Application/chrome.exe"]
  .flatMap(exe => roots.map(root => path.join(root, exe)))
  .find(exe => existsSync(exe));
if (!browser) throw new Error("Preview requires Chrome or Chromium");
const outputDir = fileURLToPath(new URL("../../../.tmp/preview-shots/", import.meta.url));
const repoRoot = fileURLToPath(new URL("../../../", import.meta.url));
const packageRoot = path.dirname(fileURLToPath(new URL("../package.json", import.meta.url)));
await mkdir(outputDir, { recursive: true });

const scratch = await mkdtemp(path.join(tmpdir(), "lakomics-preview-"));
const chromeProfile = path.join(scratch, "profile");
const outDir = path.join(scratch, "fixture");
let server;
const files = [];
try {
  // Keep fixture assets separate from both the dev server and release output.
  process.env.LAKOMICS_PREVIEW = "1";
  await build({ root: packageRoot, logLevel: "warn", build: { outDir, emptyOutDir: false, minify: false, reportCompressedSize: false } });
  const media = previewMediaPlugin();
  server = await preview({
    configFile: false,
    build: { outDir },
    preview: { host: "127.0.0.1", port: 1430 },
    plugins: [{ name: media.name, configurePreviewServer: media.configureServer }],
  });
  const baseUrl = server.resolvedUrls.local[0];
  for (const view of views) {
    const file = path.join(outputDir, `${view}.png`);
    const params = new URLSearchParams({ view });
    if (view === "assets") params.set("panel", "info");
    const started = Date.now();
    const log = await run(browser, [
      "--headless=new",
      "--hide-scrollbars",
      "--window-size=1440,900",
      "--virtual-time-budget=4000",
      "--disable-gpu",
      "--no-first-run",
      "--disable-background-networking",
      "--disable-extensions",
      `--user-data-dir=${chromeProfile}`,
      `--screenshot=${file}`,
      `${baseUrl}?${params.toString()}`,
    ]);
    const shot = await stat(file).catch(() => null);
    if (!shot?.size || shot.mtimeMs < started) throw new Error(`Screenshot missing for ${view}.\n${log}`);
    files.push(file);
  }
} finally {
  await server?.close();
  if (path.dirname(path.resolve(scratch)) === path.resolve(tmpdir())
      && path.basename(scratch).startsWith("lakomics-preview-")) {
    await rm(scratch, { recursive: true, force: true, maxRetries: 5 });
  }
}

for (const file of files) console.log(path.relative(repoRoot, file));

function run(command, args) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { windowsHide: true, timeout: 45000, stdio: ["ignore", "pipe", "pipe"] });
    let output = "";
    child.stdout.on("data", chunk => { output += chunk; });
    child.stderr.on("data", chunk => { output += chunk; });
    child.once("error", reject);
    child.once("close", code => code === 0 ? resolve(output) : reject(new Error(`${command} exited with ${code}.\n${output}`)));
  });
}
