// Local release check. Reads no network endpoints and never modifies dist.
import { createHash, verify } from "node:crypto";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";

const root = fileURLToPath(new URL("../../", import.meta.url));
const current = process.argv[2] ? resolve(process.argv[2]) : join(root, "dist/current");
const version = readFileSync(join(current, "VERSION.txt"), "utf8").trim();
assert.match(version, /^\d+\.\d+\.\d+$/);
const platforms = {
  "windows-x64": ["windows", "LL Studio.exe", "pdfium.dll"],
  "linux-x64": ["linux", "ll-studio", "libpdfium.so"],
  ...Object.fromEntries(["arm64-v8a", "armeabi-v7a", "x86_64", "universal"].map(abi =>
    ["android-" + abi, ["android", "LL-Studio-" + abi + ".apk"]])),
};
for (const [edition, config] of [["community", "tools/release/community.env"], ["official", "private/config/official.env"]]) {
  const folder = join(current, edition);
  const manifest = join(folder, "verification/latest.json");
  const data = readFileSync(manifest);
  const sig = Buffer.from(readFileSync(manifest + ".sig", "utf8").trim(), "base64");
  const key = readFileSync(join(root, config), "utf8").match(/^LL_UPDATE_KEY=(.+)$/m)?.[1].trim();
  assert.ok(key, "Missing updater public key for " + edition);
  assert.ok(verify(null, data, { key: { kty: "OKP", crv: "Ed25519", x: Buffer.from(key, "base64").toString("base64url") }, format: "jwk" }, sig), edition + " signature failed");
  const release = JSON.parse(data);
  assert.equal(release.version, version, edition + " version mismatch");
  assert.deepEqual(Object.keys(release.files).sort(), Object.keys(platforms).sort());
  for (const [platform, [os, ...names]] of Object.entries(platforms)) {
    const records = release.files[platform];
    assert.deepEqual(records.map(f => f.name).sort(), names.sort());
    for (const { name, size, sha256 } of records) {
      const file = readFileSync(join(folder, os, name));
      assert.equal(file.length, size, name + " size mismatch");
      assert.equal(createHash("sha256").update(file).digest("hex"), sha256, name + " hash mismatch");
    }
  }
  console.log(edition, version, "signed updater manifest and 8 files verified");
}
