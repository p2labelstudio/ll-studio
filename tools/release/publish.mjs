// Publishes a release that the apps' updater installs: uploads the built files to the
// downloads bucket (Cloudflare R2), then writes the edition's manifest (latest.json) and
// signs it (latest.json.sig) with the release key. Apps install nothing whose manifest
// signature or file hashes do not match.
//
//   node tools/release/publish.mjs --edition community --version 0.8.0 [--notes "What changed"] \
//     --windows dist/community --linux dist/linux/community --android dist/mobile/community [--dry-run]
//
// Needs CLOUDFLARE_API_TOKEN (and CLOUDFLARE_ACCOUNT_ID) for wrangler, and the signing key
// (LL_UPDATE_SIGNING_KEY, default ~/.ll-studio/signing/update-ed25519.pem). Settings:
// LL_DOWNLOADS_BUCKET (default llstudio-downloads), LL_DOWNLOADS_URL (https://dl.p2label.com).
import { createHash, createPrivateKey, createPublicKey, sign, verify } from "node:crypto";
import { chmodSync, existsSync, readdirSync, readFileSync, statSync, writeFileSync, mkdtempSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, basename } from "node:path";
import { spawnSync } from "node:child_process";
import { notes as changelogNotes } from "./notes.mjs";

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : undefined;
};
const edition = arg("edition");
const version = arg("version");
// The notes: --notes, or the version's section of CHANGELOG.md (its first line is the
// summary the apps show on their update bar).
const notes = arg("notes") ?? changelogNotes(version ?? "") ?? "";
const dry = process.argv.includes("--dry-run");
if (!["community", "official"].includes(edition) || !/^\d+\.\d+\.\d+$/.test(version ?? "")) {
  console.error("Usage: node tools/release/publish.mjs --edition community|official --version X.Y.Z [--notes …] [--windows dir] [--linux dir] [--android dir] [--dry-run]");
  process.exit(2);
}
const bucket = process.env.LL_DOWNLOADS_BUCKET ?? "llstudio-downloads";
const base = (process.env.LL_DOWNLOADS_URL ?? "https://dl.p2label.com").replace(/\/$/, "");
const keyFile = process.env.LL_UPDATE_SIGNING_KEY ?? join(homedir(), ".ll-studio", "signing", "update-ed25519.pem");

// Which built files belong to which platform.
const platforms = [];
const windows = arg("windows");
if (windows) platforms.push(["windows-x64", windows, (n) => n === "LL Studio.exe" || n === "pdfium.dll"]);
const linux = arg("linux");
if (linux) platforms.push(["linux-x64", linux, (n) => n === "ll-studio" || n === "libpdfium.so"]);
const android = arg("android");

const files = {};
const uploads = [];
const hashOf = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
function add(platform, path) {
  const name = basename(path);
  const key = `${edition}/${version}/${name}`;
  files[platform] ??= [];
  files[platform].push({ name, url: `${base}/${key.split("/").map(encodeURIComponent).join("/")}`, sha256: hashOf(path), size: statSync(path).size });
  uploads.push({ path, key, latest: `${edition}/latest/${name}` });
}
for (const [platform, dir, wanted] of platforms) {
  const found = readdirSync(dir).filter(wanted);
  if (!found.some((n) => n === "LL Studio.exe" || n === "ll-studio")) throw new Error(`No app in ${dir}`);
  for (const n of found) add(platform, join(dir, n));
}
if (android) {
  for (const n of readdirSync(android).filter((n) => /^LL-Studio-.+\.apk$/.test(n))) {
    add(`android-${n.replace(/^LL-Studio-|\.apk$/g, "")}`, join(android, n));
  }
}
if (!uploads.length) throw new Error("Nothing to publish: give --windows, --linux or --android");

// The website's Windows download: one zip of the app folder, at a fixed address
// (<edition>/latest/LL-Studio-windows-x64.zip). The updater uses the separate files instead.
const downloads = [];
if (windows) {
  const dir = mkdtempSync(join(tmpdir(), "ll-zip-"));
  const zip = join(dir, "LL-Studio-windows-x64.zip");
  const names = readdirSync(windows).filter((n) => n === "LL Studio.exe" || n === "pdfium.dll");
  // Windows' own tar.exe (bsdtar, not Git's GNU tar) writes zips with -a; elsewhere use zip.
  const r = process.platform === "win32"
    ? spawnSync(join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe"), ["-a", "-c", "-f", zip, "-C", windows, ...names], { stdio: "inherit" })
    : spawnSync("zip", ["-j", "-q", zip, ...names.map((n) => join(windows, n))], { stdio: "inherit" });
  if (r.status !== 0) throw new Error("Could not make the Windows zip");
  downloads.push({ path: zip, key: `${edition}/${version}/LL-Studio-windows-x64.zip`, latest: `${edition}/latest/LL-Studio-windows-x64.zip` });
  // The installer (packaging/windows/build.ps1), for the website and winget. The versioned file
  // never changes: winget refuses one whose hash is not the one it was told.
  const setup = join(windows, "LL-Studio-Setup.exe");
  if (existsSync(setup)) downloads.push({ path: setup, key: `${edition}/${version}/LL-Studio-Setup.exe`, latest: `${edition}/latest/LL-Studio-Setup.exe` });
  else if (!dry) throw new Error(`No installer in ${windows}`);
}
// The Linux download: the program and the PDF engine it loads from its own folder, in one
// .tar.gz that keeps the program executable.
if (linux) {
  const dir = mkdtempSync(join(tmpdir(), "ll-tar-"));
  const tgz = join(dir, "LL-Studio-linux-x64.tar.gz");
  // Build artifacts arrive without the executable bit. (Windows' tar cannot record it: publish
  // Linux builds from Linux, as the release workflows do.)
  if (process.platform !== "win32") chmodSync(join(linux, "ll-studio"), 0o755);
  const tar = process.platform === "win32" ? join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe") : "tar";
  const r = spawnSync(tar, ["-c", "-z", "-f", tgz, "-C", linux, "ll-studio", "libpdfium.so"], { stdio: "inherit" });
  if (r.status !== 0) throw new Error("Could not make the Linux archive");
  downloads.push({ path: tgz, key: `${edition}/${version}/LL-Studio-linux-x64.tar.gz`, latest: `${edition}/latest/LL-Studio-linux-x64.tar.gz` });
}

// The release key; its public half must be the one the apps were built with.
if (!existsSync(keyFile)) throw new Error(`No signing key at ${keyFile}`);
const privateKey = createPrivateKey(readFileSync(keyFile));
const publicRaw = createPublicKey(privateKey).export({ type: "spki", format: "der" }).subarray(-32).toString("base64");
const configured = readFileSync(new URL(edition === "official" ? "../../private/config/official.env" : "./community.env", import.meta.url), "utf8")
  .match(/^LL_UPDATE_KEY=(.+)$/m)?.[1]?.trim();
if (configured !== publicRaw) throw new Error("This signing key is not the one the apps trust (LL_UPDATE_KEY)");

// Never go backwards: the apps only install a newer version anyway.
const current = await fetch(`${base}/${edition}/latest.json`).then((r) => (r.ok ? r.json() : null)).catch(() => null);
const parts = (v) => v.split(".").map(Number);
const older = (a, b) => { for (let i = 0; i < 3; i++) if (parts(a)[i] !== parts(b)[i]) return parts(a)[i] < parts(b)[i]; return false; };
if (current?.version && !older(current.version, version) && !process.argv.includes("--force")) {
  throw new Error(`${edition} ${current.version} is already published; give a newer version (or --force)`);
}

const manifest = Buffer.from(JSON.stringify({ version, notes, published: new Date().toISOString(), files }, null, 2));
const signature = sign(null, manifest, privateKey).toString("base64");
if (!verify(null, manifest, createPublicKey(privateKey), Buffer.from(signature, "base64"))) throw new Error("Signing failed");
const out = mkdtempSync(join(tmpdir(), "ll-release-"));
writeFileSync(join(out, "latest.json"), manifest);
writeFileSync(join(out, "latest.json.sig"), signature);

function put(path, key, extra = []) {
  console.log(`${dry ? "would upload" : "uploading"} ${key}`);
  if (dry) return;
  // npx is a .cmd on Windows, so it runs through the shell: quote every argument there, or
  // "LL Studio.exe" and paths with spaces fall apart.
  const win = process.platform === "win32";
  const args = ["--yes", "wrangler", "r2", "object", "put", `${bucket}/${key}`, "--file", path, "--remote", ...extra];
  const r = spawnSync("npx", win ? args.map((a) => `"${a}"`) : args, { stdio: "inherit", shell: win });
  if (r.status !== 0) throw new Error(`Upload of ${key} failed`);
}
// Files first, manifest last: an app never sees a manifest whose files are missing.
for (const u of [...uploads, ...downloads]) {
  put(u.path, u.key);
  put(u.path, u.latest, ["--cache-control", "no-cache"]);
}
put(join(out, "latest.json"), `${edition}/${version}/release.json`);
put(join(out, "latest.json.sig"), `${edition}/latest.json.sig`, ["--cache-control", "no-cache", "--content-type", "text/plain"]);
put(join(out, "latest.json"), `${edition}/latest.json`, ["--cache-control", "no-cache", "--content-type", "application/json"]);
console.log(`${dry ? "Checked" : "Published"} LL Studio ${edition} ${version}: ${Object.keys(files).join(", ")}`);
