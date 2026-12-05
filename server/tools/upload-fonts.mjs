// Puts the fonts in sync/fonts (see fetch-fonts.sh) on the sync service.
//   node tools/upload-fonts.mjs          the dev deployment
//   node tools/upload-fonts.mjs --prod   the production deployment
import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const prod = process.argv.includes("--prod");

function run(fn, args = {}) {
  // The CLI is run with node directly so the JSON argument reaches it unchanged.
  const cli = join(root, "node_modules", "convex", "bin", "main.js");
  const out = execFileSync(process.execPath, [cli, "run", ...(prod ? ["--prod"] : []), fn, JSON.stringify(args)], {
    cwd: root,
    encoding: "utf8",
  });
  return JSON.parse(out.trim() || "null");
}

const manifest = readFileSync(join(root, "fonts", "manifest.tsv"), "utf8")
  .split("\n")
  .filter(Boolean)
  .map((line) => {
    const [family, group, file] = line.split("\t");
    return { family, group, file };
  });

const have = new Map(run("fonts:files").map((f) => [f.file, f.size]));
for (const font of manifest) {
  const path = join(root, "fonts", font.file);
  const size = statSync(path).size;
  if (have.get(font.file) === size) continue;
  const url = run("fonts:uploadUrl");
  const res = await fetch(url, { method: "POST", headers: { "Content-Type": "font/ttf" }, body: readFileSync(path) });
  if (!res.ok) throw new Error(`${font.file}: upload failed (${res.status})`);
  const { storageId } = await res.json();
  run("fonts:put", { ...font, storageId, size });
  console.log(`${font.family}: ${font.file} (${Math.round(size / 1024)} KB)`);
}
console.log(`${manifest.length} files in the library`);
