// Reads CHANGELOG.md: the release notes of one version, or every release.
//   node tools/release/notes.mjs 0.8.0     prints the notes of 0.8.0 (exits 1 if there are none)
// Also imported by publish.mjs and the release workflows.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const changelogPath = fileURLToPath(new URL("../../CHANGELOG.md", import.meta.url));

/** Every section: { version, date, body } in file order ("Unreleased" has no date). */
export function releases(text = readFileSync(changelogPath, "utf8")) {
  const out = [];
  let current = null;
  for (const line of text.replace(/\r\n/g, "\n").split("\n")) {
    const h = /^## (\S+)(?: \((\d{4}-\d{2}-\d{2})\))?\s*$/.exec(line);
    if (h) {
      current = { version: h[1], date: h[2] ?? "", lines: [] };
      out.push(current);
    } else if (current) current.lines.push(line);
  }
  return out.map(({ version, date, lines }) => ({ version, date, body: lines.join("\n").trim() }));
}

/** The notes of `version`, or null when CHANGELOG.md has no (or an empty) section for it. */
export function notes(version) {
  const r = releases().find((r) => r.version === version);
  return r?.body ? r.body : null;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const version = process.argv[2];
  const text = version ? notes(version) : null;
  if (!text) {
    console.error(`CHANGELOG.md has no notes for ${version ?? "(no version given)"}`);
    process.exit(1);
  }
  console.log(text);
}
