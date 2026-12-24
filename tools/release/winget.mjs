// Writes the winget listing of a published release: the three files winget-pkgs wants, in
// <out>/manifests/p/P2Label/<app>/<version>/.
//   node tools/release/winget.mjs 0.13.0 [--edition official|community] [--out folder] [--setup file]
// The installer is downloaded to take its hash, so run it after the release is out. --setup takes
// the hash of a local file instead, to try the listing before that.
// Then: winget validate --manifest <that folder>, and a pull request to microsoft/winget-pkgs
// with one edition and one version in it.
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { releases } from "./notes.mjs";

const arg = (name) => {
  const i = process.argv.indexOf(`--${name}`);
  return i > 0 ? process.argv[i + 1] : undefined;
};
const version = process.argv[2];
const edition = arg("edition") ?? "official";
if (!/^\d+\.\d+\.\d+$/.test(version ?? "") || !["official", "community"].includes(edition)) {
  console.error("Usage: node tools/release/winget.mjs X.Y.Z [--edition official|community] [--out folder] [--setup file]");
  process.exit(2);
}
const community = edition === "community";
const app = community ? "LLStudio.Community" : "LLStudio";
const id = `P2Label.${app}`;
const name = community ? "LL Studio Community" : "LL Studio";
const url = `https://dl.p2label.com/${edition}/${version}/LL-Studio-Setup.exe`;

let data;
if (arg("setup")) data = readFileSync(arg("setup"));
else {
  const reply = await fetch(url);
  if (!reply.ok) throw new Error(`${url}: ${reply.status}. Is ${version} released?`);
  data = Buffer.from(await reply.arrayBuffer());
}
const sha256 = createHash("sha256").update(data).digest("hex").toUpperCase();
const date = releases().find((r) => r.version === version)?.date;
if (!date) throw new Error(`CHANGELOG.md has no ${version} with a date`);

const schema = "1.10.0";
const file = (type, body) => `# yaml-language-server: $schema=https://aka.ms/winget-manifest.${type}.${schema}.schema.json

PackageIdentifier: ${id}
PackageVersion: ${version}
${body.trim()}
ManifestType: ${type}
ManifestVersion: ${schema}
`;
const files = {
  [`${id}.yaml`]: file("version", "DefaultLocale: en-US"),
  // The app updates itself, so "winget upgrade --all" leaves it alone. Exit code 7: it is open.
  [`${id}.installer.yaml`]: file("installer", `
InstallerLocale: en-US
Platform:
- Windows.Desktop
MinimumOSVersion: 10.0.0.0
InstallerType: inno
Scope: user
InstallModes:
- interactive
- silent
- silentWithProgress
UpgradeBehavior: install
RequireExplicitUpgrade: true
ExpectedReturnCodes:
- InstallerReturnCode: 7
  ReturnResponse: packageInUse
ProductCode: ${community ? "LLStudioCommunity" : "LLStudio"}_is1
ReleaseDate: ${date}
Installers:
- Architecture: x64
  InstallerUrl: ${url}
  InstallerSha256: ${sha256}`),
  [`${id}.locale.en-US.yaml`]: file("defaultLocale", `
PackageLocale: en-US
Publisher: P2Label
PublisherUrl: https://p2label.com
PublisherSupportUrl: https://p2label.com/contact
PrivacyUrl: https://p2label.com/privacy
PackageName: ${name}
PackageUrl: ${community ? "https://github.com/p2labelstudio/ll-studio" : "https://p2label.com"}
License: ${community ? "AGPL-3.0-only" : "Proprietary"}
LicenseUrl: ${community ? "https://github.com/p2labelstudio/ll-studio/blob/main/LICENSE" : "https://p2label.com/terms"}
ShortDescription: Design labels and print them on label printers.
Description: |-
  LL Studio designs labels and prints them: barcodes, QR codes, tables, pictures, and one label for every row of a CSV or Excel file.
  It prints on thermal label printers over USB, the network and Bluetooth, with or without the printer's Windows driver, and opens BarTender (.btw) and Weida (.wdfx) label files.
  ${community
    ? "This is the open-source edition. It works on its own, with your own server, or with an LL Studio Cloud account."
    : "Sign in to share labels and printers between your computers and phones. There is a free plan, and paid plans for more print stations and people."}
Tags:
- barcode
- label
- label-design
- label-printer
- qr-code
- thermal-printer
- tspl
- zpl
ReleaseNotesUrl: https://p2label.com/changelog`),
};
const dir = join(arg("out") ?? "winget", "manifests", "p", "P2Label", ...app.split("."), version);
mkdirSync(dir, { recursive: true });
for (const [name, text] of Object.entries(files)) writeFileSync(join(dir, name), text);
console.log(dir);
