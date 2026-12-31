// Sends a listing that packaging/windows/test-winget.ps1 has just tried to winget: one commit with
// its three files on a branch of our copy of microsoft/winget-pkgs, and a pull request.
//   node tools/release/winget-send.mjs 0.15.1 [--edition official|community] [--in listing]
// It does nothing when that version was already sent, so it can be run again.
// WINGET_TOKEN: a classic GitHub token with only "public_repo" (GitHub lets no other kind open a
// pull request in someone else's repository), of the account that has the copy and has accepted
// Microsoft's contributor agreement. WINGET_REPO names another repository, to try the script.
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : undefined;
};
const version = process.argv[2];
const edition = arg("edition") ?? "official";
if (!/^\d+\.\d+\.\d+$/.test(version ?? "") || !["official", "community"].includes(edition)) {
  console.error("Usage: node tools/release/winget-send.mjs X.Y.Z [--edition official|community] [--in folder]");
  process.exit(2);
}
const token = process.env.WINGET_TOKEN;
if (!token) throw new Error("WINGET_TOKEN is not set");
const target = process.env.WINGET_REPO || "microsoft/winget-pkgs";
const community = edition === "community";
const id = community ? "P2Label.LLStudio.Community" : "P2Label.LLStudio";
const name = community ? "LL Studio Community" : "LL Studio";
const folder = ["manifests", "p", ...id.split("."), version].join("/");
const branch = `${id}-${version}`;

async function github(path, body) {
  const reply = await fetch(`https://api.github.com/${path}`, {
    method: body ? "POST" : "GET",
    headers: { authorization: `Bearer ${token}`, accept: "application/vnd.github+json", "user-agent": "ll-studio-release" },
    body: body && JSON.stringify(body),
  });
  if (reply.status === 404 && !body) return null;
  if (!reply.ok) throw new Error(`${path}: ${reply.status} ${await reply.text()}`);
  return reply.json();
}

const files = readdirSync(join(arg("in") ?? "listing", folder)).sort();
if (files.join() !== [`${id}.installer.yaml`, `${id}.locale.en-US.yaml`, `${id}.yaml`].join()) {
  throw new Error(`Expected the three files of ${id} ${version}, found ${files.join(", ") || "none"}`);
}

const { login } = await github("user");
const fork = `${login}/${target.split("/")[1]}`;
const head = encodeURIComponent(`${login}:${branch}`);
const [sent] = await github(`repos/${target}/pulls?state=all&head=${head}`);
if (sent) {
  console.log(`${id} ${version} was already sent: ${sent.html_url}`);
  process.exit(0);
}
if (await github(`repos/${target}/contents/${folder}`)) {
  console.log(`winget already has ${id} ${version}`);
  process.exit(0);
}

// The copy's own main branch is the start, however old it is: the change only adds files, and
// bringing the copy up to date would need a token that may also change workflows.
let ref = await github(`repos/${fork}/git/ref/heads/${branch}`);
if (!ref) {
  const { default_branch } = await github(`repos/${fork}`);
  const parent = (await github(`repos/${fork}/git/ref/heads/${default_branch}`)).object.sha;
  const tree = await Promise.all(files.map(async (file) => {
    const content = readFileSync(join(arg("in") ?? "listing", folder, file)).toString("base64");
    const blob = await github(`repos/${fork}/git/blobs`, { encoding: "base64", content });
    return { path: `${folder}/${file}`, mode: "100644", type: "blob", sha: blob.sha };
  }));
  const base = await github(`repos/${fork}/git/commits/${parent}`);
  const { sha } = await github(`repos/${fork}/git/trees`, { base_tree: base.tree.sha, tree });
  const commit = await github(`repos/${fork}/git/commits`, { message: `Update: ${id} to ${version}`, tree: sha, parents: [parent] });
  ref = await github(`repos/${fork}/git/refs`, { ref: `refs/heads/${branch}`, sha: commit.sha });
}

const { default_branch: into } = await github(`repos/${target}`);
const pull = await github(`repos/${target}/pulls`, {
  title: `Update: ${id} to ${version}`,
  head: `${login}:${branch}`,
  base: into,
  body: `## 📖 Description
Updates ${name} (\`${id}\`) to ${version}. Sent by its publisher's release workflow.

## ✅ Checklist

- [x] Signed the [Contributor License Agreement](https://cla.opensource.microsoft.com)
- [ ] Linked to an issue (if applicable)

## 📦 Manifest Checklist

- [x] Checked that there aren't other open [pull requests](https://github.com/microsoft/winget-pkgs/pulls) for the same manifest update/change
- [x] This PR only modifies one (1) manifest
- [x] Validated manifest locally with \`winget validate --manifest <path>\`
- [x] Tested manifest locally with \`winget install --manifest <path>\` (on a clean GitHub Actions Windows runner: install, listed by Windows, uninstall)
- [x] Manifest conforms to the [1.28 schema](https://github.com/microsoft/winget-pkgs/tree/master/doc/manifest/schema/1.28.0)
`,
});
console.log(`Sent ${id} ${version}: ${pull.html_url}`);
