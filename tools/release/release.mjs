// Starts a release: one command, then GitHub builds and publishes everything.
//   node tools/release/release.mjs 0.9.0 [--no-push]
//
// 1. CHANGELOG.md: the "Unreleased" section becomes "0.9.0 (today)"; a new empty
//    "Unreleased" goes above it. Write the notes there before running this.
// 2. The version goes into Cargo.toml, the Android app (versionName, versionCode + 1) and,
//    when private/ is checked out, the official desktop app; the lock files follow.
// 3. Commits and tags v0.9.0 in this repository (and private/), then pushes them. The tag
//    starts .github/workflows/release.yml: the community builds, the GitHub release with
//    these notes, dl.p2label.com/community and the website; in private/, the official
//    builds and dl.p2label.com/official.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { changelogPath, releases } from "./notes.mjs";

const root = fileURLToPath(new URL("../..", import.meta.url));
const priv = join(root, "private");
const hasPrivate = existsSync(join(priv, ".git"));
const version = process.argv[2];
const push = !process.argv.includes("--no-push");
if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) {
  console.error("Usage: node tools/release/release.mjs X.Y.Z [--no-push]");
  process.exit(2);
}

const run = (cmd, args, cwd = root) => execFileSync(cmd, args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] }).trim();
const git = (args, cwd = root) => run("git", args, cwd);
const fail = (message) => {
  console.error(message);
  process.exit(1);
};

// Clean trees on main, so the release is exactly what is committed.
for (const dir of hasPrivate ? [root, priv] : [root]) {
  if (git(["status", "--porcelain", "--untracked-files=no"], dir)) fail(`${dir} has uncommitted changes`);
  if (git(["branch", "--show-current"], dir) !== "main") fail(`${dir} is not on main`);
  if (git(["tag", "--list", `v${version}`], dir)) fail(`v${version} already exists in ${dir}`);
}

// Newer than the current version.
const cargoPath = join(root, "Cargo.toml");
const cargo = readFileSync(cargoPath, "utf8");
const current = /^version = "(\d+\.\d+\.\d+)"/m.exec(cargo)[1];
const compare = (a, b) => {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  return x.map((n, i) => n - y[i]).find((d) => d !== 0) ?? 0;
};
if (compare(version, current) <= 0) fail(`${version} is not newer than ${current}`);

// The changelog: Unreleased becomes this version.
const changelog = readFileSync(changelogPath, "utf8");
const unreleased = releases(changelog).find((r) => r.version === "Unreleased");
if (!unreleased?.body) fail('CHANGELOG.md: write the notes under "## Unreleased" first (summary line, then the changes)');
const today = new Date().toISOString().slice(0, 10);
writeFileSync(changelogPath, changelog.replace(/^## Unreleased\s*$/m, `## Unreleased\n\n## ${version} (${today})`));

// Versions.
const setVersion = (path, from, to) => {
  const text = readFileSync(path, "utf8");
  if (!from.test(text)) fail(`No version in ${path}`);
  writeFileSync(path, text.replace(from, to));
};
setVersion(cargoPath, /^version = "\d+\.\d+\.\d+"/m, `version = "${version}"`);
const gradle = join(root, "mobile/android/app/build.gradle.kts");
const code = Number(/versionCode = (\d+)/.exec(readFileSync(gradle, "utf8"))[1]) + 1;
setVersion(gradle, /versionCode = \d+/, `versionCode = ${code}`);
setVersion(gradle, /versionName = "[^"]+"/, `versionName = "${version}"`);
if (hasPrivate) setVersion(join(priv, "desktop/Cargo.toml"), /^version = "\d+\.\d+\.\d+"/m, `version = "${version}"`);
for (const dir of [root, join(root, "mobile/core"), ...(hasPrivate ? [join(priv, "desktop")] : [])]) {
  run("cargo", ["update", "--workspace", "--offline"], dir);
}

// Commit and tag; the public tag first, since the private build checks it out.
git(["add", "-A"]);
git(["commit", "-m", `Release ${version}`]);
git(["tag", "-a", `v${version}`, "-m", `LL Studio ${version}`]);
if (hasPrivate) {
  git(["add", "-A"], priv);
  git(["commit", "-m", `Release ${version}`], priv);
  git(["tag", "-a", `v${version}`, "-m", `LL Studio ${version}`], priv);
}
if (push) {
  git(["push", "origin", "main", `v${version}`]);
  if (hasPrivate) git(["push", "origin", "main", `v${version}`], priv);
  console.log(`Released v${version}: GitHub builds and publishes it now (Actions tab of both repositories).`);
} else {
  console.log(`Tagged v${version} (Android versionCode ${code}); push main and the tag in both repositories to publish.`);
}
