// Run from _tools/app. Only locally generated media and the preview bridge are served.
import { execFile, execFileSync } from "node:child_process";
import { createReadStream, existsSync } from "node:fs";
import { mkdtemp, readdir, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { isAbsolute, join } from "node:path";
import { parseArgs, promisify } from "node:util";
import { build, preview } from "vite";

const root = "scripts/perf/gallery";
const host = join(root, "target/release/gallery-trial.exe");
if (!existsSync(host)) throw new Error("Build the Windows trial host first.");
const { values: { fixture, report } } = parseArgs({
  options: { fixture: { type: "string" }, report: { type: "string" } },
});
const matched = fixture !== undefined || report !== undefined;
if (matched && (!fixture || !isAbsolute(fixture) || !report || !isAbsolute(report))) {
  throw new Error("Supply both --fixture and --report with absolute directory paths.");
}
if (matched && (await readdir(report)).length) throw new Error("Use an empty report directory.");
const output = report ?? await mkdtemp(join(tmpdir(), "lakomics-gallery-"));
console.log(output);
const web = join(output, "web");
const media = fixture ?? join(output, "media");
if (!matched) execFileSync(host, ["prepare", media], { timeout: 60000 });
const files = new Set((await readdir(media, { withFileTypes: true })).filter(f => f.isFile()).map(f => f.name));
for (let i = 0; i < (matched ? 1008 : 28); i++) {
  for (const kind of ["thumbnail", "asset"]) {
    if (!files.has(kind + "-" + i + ".jpg")) throw new Error("Incomplete fixture at " + kind + " " + i);
  }
}
const delivered = { thumbnail: new Set(), asset: new Set(), preview: new Set() };
process.env.LAKOMICS_PREVIEW = "1";
await build({
  logLevel: "error",
  define: {
    __GALLERY_MATCHED__: JSON.stringify(matched),
    __GALLERY_PROBE__: JSON.stringify(matched && process.env.LAKOMICS_GALLERY_PROBE === "1"),
  },
  build: { outDir: web, emptyOutDir: false },
  plugins: [{
    name: "gallery-journey",
    enforce: "pre",
    transform(source, id) {
      if (id.endsWith("/src/main.tsx")) return 'import "/scripts/perf/gallery/journey.js";\n' + source;
    },
  }],
});

const server = await preview({
  build: { outDir: web },
  preview: { host: "127.0.0.1", port: 0, open: false },
  plugins: [{
    name: "trial-media",
    configurePreviewServer(server) {
      server.middlewares.use("/preview-media", (req, res) => {
        const match = req.url.match(/^\/(thumbnail|asset|preview)\/asset-(\d{3,4})(?:\/|$)/);
        const id = Number(match?.[2]);
        if (!match || id < 1 || id > 1008) return res.writeHead(404).end();
        const kind = match[1];
        const index = matched ? id - 1 : (id - 1) % 28;
        res.once("finish", () => delivered[kind].add(id));
        // There is no separately encoded screen-size tier in the shared fixture.
        if (kind === "preview") {
          return res.writeHead(302, { Location: "/preview-media/asset/asset-" + match[2] }).end();
        }
        res.writeHead(200, { "Content-Type": "image/jpeg", "Cache-Control": "public, max-age=3600" });
        const file = createReadStream(join(media, kind + "-" + index + ".jpg"));
        file.on("error", e => res.destroy(e));
        res.on("close", () => file.destroy());
        file.pipe(res);
      });
    },
  }],
});
try {
  const revision = execFileSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).trim();
  const port = server.httpServer.address().port;
  const args = [String(port), join(output, "profile")];
  if (matched) args.push(join(output, "phase.log"));
  const { stdout } = await promisify(execFile)(host, args, { encoding: "utf8", timeout: 175000 });
  if (!stdout.trim()) throw new Error("Window closed or timed out before the trial finished.");
  const result = JSON.parse(stdout);
  const uniqueIdsServed = Object.fromEntries(Object.entries(delivered).map(([k, set]) => [k, set.size]));
  const record = { revision, matched, uniqueIdsServed, ...result };
  await writeFile(join(output, "baseline.json"), JSON.stringify(record, null, 2), { flag: "wx" });
  if (result.error) throw new Error(JSON.stringify(record));
  console.log(JSON.stringify(record));
} finally {
  await server.close();
}
