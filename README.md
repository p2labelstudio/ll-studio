<p align="center">
  <img src="assets/brand/mark.svg" width="88" alt="LL Studio logo">
</p>

<h1 align="center">LL Studio</h1>

<p align="center">
  Design labels once, print them from anywhere.<br>
  <a href="https://p2label.com">Website</a> ·
  <a href="https://github.com/p2labelstudio/ll-studio/releases/latest">Download</a> ·
  <a href="https://p2label.com/docs">Docs</a> ·
  <a href="https://p2label.com/changelog">What's new</a> ·
  <a href="https://www.linkedin.com/company/p2label/">LinkedIn</a>
</p>

<p align="center">
  <!-- Google Play (official app): show once the listing is public.
  <a href="https://play.google.com/store/apps/details?id=com.p2label.llstudio"><img src="https://play.google.com/intl/en_us/badges/static/images/badges/en_badge_web_generic.png" height="58" alt="Get it on Google Play" style="margin:-9px -8px"></a>
  -->
  <!-- Orion Store: show again once LL Studio is back in its catalogue (also orionLive in website/lib/site.ts).
  <a href="https://rookieenough.github.io/Orion-Data/app/?id=ll-studio"><img src="https://raw.githubusercontent.com/RookieEnough/Orion-Store/main/assets/orion-badge.png" height="40" alt="Get it on Orion Store"></a>
  -->
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/p2labelstudio/ll-studio"><img src="https://raw.githubusercontent.com/ImranR98/Obtainium/main/assets/graphics/badge_obtainium.png" height="40" alt="Get it on Obtainium"></a>
</p>

<p align="center">
  <a href="https://www.producthunt.com/posts/ll-studio"><img src="https://api.producthunt.com/widgets/embed-image/v1/follow.svg?post_id=1347335&theme=dark" width="222" height="48" alt="Follow LL Studio on Product Hunt"></a>&nbsp;&nbsp;
  <a href="https://postyourstartup.com/startup/ll-studio?ref=badge"><img src="https://postyourstartup.com/api/badge/ll-studio?theme=dark" width="185" height="48" alt="Featured on PostYourStartup"></a>&nbsp;&nbsp;
  <a href="https://www.nxgntools.com/tools/ll-studio?utm_source=ll-studio"><img src="https://www.nxgntools.com/api/embed/ll-studio?type=FIND_US_ON" width="260" height="48" alt="Find us on NxGn Tools"></a>
</p>

A label designer and printing tool for thermal label printers, on Windows, Linux and
Android (macOS and iPhone build from this source too). It opens and saves **BarTender
(.btw)** and **Weida (.wdfx)** templates natively, merges CSV/Excel data, and prints in the
printer's own language (TSPL, ZPL, ESC/POS, Dothantech and more), over Bluetooth, USB, the
network or any Windows driver.

This is the **community edition**: free and open source (AGPL-3.0). It works without an
account. With your own [community server](#run-your-own-server) (Docker, five minutes)
your PCs and phones stay in sync, one device prints on another's printer, and your team
shares a label library, with no limits.

<p align="center">
  <a href="https://www.youtube.com/watch?v=-O-mYKZFXUQ"><img src="assets/media/ll-studio-tour.jpg" width="720" alt="Watch a 55-second tour of LL Studio on YouTube"></a><br>
  <a href="https://www.youtube.com/watch?v=-O-mYKZFXUQ"><b>▶ Watch the 55-second tour on YouTube</b></a> · <a href="assets/media/ll-studio-tour.mp4">or download the video</a><br>
  <sub>The tour covers LL Studio Cloud as well: live data, the Business plan and the official apps' database connections are not part of this edition.</sub>
</p>

| The designer | Printing with data |
|---|---|
| ![The label designer on Windows](website/public/shots/pc-designer.png) | ![The print panel stepping through spreadsheet records](website/public/shots/pc-print.png) |
| **Spreadsheet data** | **Ready-made templates** |
| ![A spreadsheet of products, with the records to print ticked](website/public/shots/pc-data.png) | ![The ready-made template catalogue](website/public/shots/pc-templates.png) |
| **Your printers, every device** | **Light or dark** |
| ![Printers on this PC and on the other devices](website/public/shots/pc-devices.png) | ![The designer in the dark theme](website/public/shots/pc-designer-dark.png) |

### Dark theme

One click on the moon in the top bar; the setting follows you to your other devices.

| Printing | Data | Templates |
|---|---|---|
| ![The print panel in the dark theme](website/public/shots/pc-print-dark.png) | ![Spreadsheet data in the dark theme](website/public/shots/pc-data-dark.png) | ![Templates in the dark theme](website/public/shots/pc-templates-dark.png) |

### Android

<p align="center">
  <img src="website/public/shots/phone-home.png" width="160" alt="The Android app: home">
  <img src="website/public/shots/phone-print.png" width="160" alt="The Android app: printing a label">
  <img src="website/public/shots/phone-data.png" width="160" alt="The Android app: printing from spreadsheet data">
  <img src="website/public/shots/phone-shipping.png" width="160" alt="The Android app: a shipping label from a PDF">
  <img src="website/public/shots/phone-printers.png" width="160" alt="The Android app: Bluetooth and USB printers">
</p>

Find LL Studio on [G2](https://www.g2.com/products/ll-studio/reviews), [Capterra](https://www.capterra.com/p/10307537/LL-Studio/), [GetApp](https://www.getapp.com/all-software/a/ll-studio/), [Software Advice](https://www.softwareadvice.com/product/814863-LL-Studio/), [Product Hunt](https://www.producthunt.com/posts/ll-studio), [AlternativeTo](https://alternativeto.net/software/ll-studio/), [SaaSHub](https://www.saashub.com/ll-studio) and [YouTube](https://www.youtube.com/@P2Label-ll-studio). Using it? A [short review on G2](https://www.g2.com/products/ll-studio/take_survey) helps other people find it.

## Download

Every release is on [GitHub releases](https://github.com/p2labelstudio/ll-studio/releases/latest),
built and signed by GitHub Actions from this repository.

| Platform | File | |
|---|---|---|
| Windows 10/11 | `LL-Studio-community-<version>-windows-x64-setup.exe` | Installs for you, no administrator needed |
| Windows, without installing | `LL-Studio-community-<version>-windows-x64.zip` | Unzip, run `LL Studio.exe` |
| Linux (x86-64) | `LL-Studio-community-<version>-linux-x64.tar.gz` | Unpack, run `./ll-studio` (Ubuntu 24.04, Debian 12, Fedora 38 or newer) |
| Android 8.0+ | `LL-Studio-community-<version>-android-universal.apk` | Allow installs from your browser |

The apps update themselves; updates are signed and the apps refuse unsigned ones. The
official builds for LL Studio Cloud are on [p2label.com/download](https://p2label.com/download).

| | Community edition | LL Studio Cloud |
|---|---|---|
| Designer, all printer drivers, BarTender/Weida import, CSV/Excel printing | Yes | Yes |
| Sync, printing through your other devices, a shared team library | With your own server | Included, nothing to run |
| Printers, devices, labels | Unlimited | By plan |
| Roles, activity and print logs, database import, live Google Sheets and shop orders, scheduled printing, Print API, single sign-on | No | Business and up |

## Run your own server

Any machine with Docker (a PC, NAS, Raspberry Pi 4/5 or small cloud server):

```sh
mkdir llstudio-server && cd llstudio-server
curl -fsSLO https://raw.githubusercontent.com/p2labelstudio/ll-studio/main/server/docker/docker-compose.yml
curl -fsSLO https://raw.githubusercontent.com/p2labelstudio/ll-studio/main/server/docker/setup.sh
sh setup.sh && docker compose up -d
```

In the app choose **Your own server** and enter the address setup printed; the first
account becomes the owner. The image, `ghcr.io/p2labelstudio/ll-studio-server` (x86-64 and
ARM64), is built from [`server/`](server/) by GitHub Actions. Windows, settings, HTTPS,
backups and upgrades: [server/README.md](server/README.md) or
[p2label.com/docs](https://p2label.com/docs).

## Highlights

- **Ready-made templates.** 285 designs in 16 subjects (shipping, retail and price,
  food, jewellery, clothing, cable, storage, office, asset tags, warehouse, electrical,
  laboratory, school, round labels…), each drawn for its stock size. Templates ›
  Ready-made; the same catalogue is in the phone app (`src/catalog.rs`).
- **Account (optional).** Sign in to your own server (or LL Studio Cloud) and chosen
  labels, printers, print history, data files and the light/dark setting stay the same
  on every PC and phone. Profile › Account. See [docs/SYNC.md](docs/SYNC.md).
- **Borders and fonts.** 33 border styles in seven groups (Insert › border button), and
  a font library of open-licence fonts added with one click (Font › Get more fonts…).

- **Native BarTender files.** Reads `.btw` documents directly (text, paragraph text,
  Code 128 and QR codes with readable text, tables, pictures, shapes, reference points,
  printer-font metrics). Edits to existing objects (values, position, size, font size)
  save back into the original document. See [docs/BTW_FORMAT.md](docs/BTW_FORMAT.md).
- **Prints by itself.** Raw TSPL / ZPL / ESC/POS jobs through the Windows spooler, with
  darkness, speed and label gap set on the printer. Any other printer uses its Windows
  driver. Jobs are tracked until the spooler hands them over, so offline / out-of-paper
  is reported instead of a vague "submitted".
- **Designer.** Direct manipulation with smart snapping, rulers, multi-select, groups,
  alignment/distribution, layers, undo per action, copy/paste between labels, dark mode.
- **Data.** CSV, Excel (xls/xlsx/xlsb/ods) or typed values. Fields:
  `{{Column}}`, `{{#}}`, `{{serial:0001}}`, `{{serial:0010/10}}`, `{{count:a,A}}`
  (counters in numbers, decimals, letters, hex, mixed or your own characters), `{{date}}`,
  `{{date+90d:%d.%m.%Y}}`, `{{time}}`. Counters and dates work without a data file.
- **Codes.** Code 128, Code 39, Code 93, ITF-25, ITF-14, EAN-13/8, UPC-A/E, Codabar,
  Data Matrix, PDF417, Aztec and QR, drawn in whole printer dots. Every symbology is
  verified to scan at 203 and 300 dpi.

## Using it

Run `dist\builds\community\windows\LL Studio.exe`, or drop a `.btw`, `.wdfx`, `.lsp` or data file onto the window.

**Printing one by one.** Print opens as a panel beside the label, which stays on screen as the
preview. Step through records with the arrows beside the label (or Page Up / Page Down) and
press **Print record N**, Enter or Ctrl+P; with *Go to the next record after printing* on,
the next record is shown after each successful print.

| Action | Keys |
|---|---|
| New / open / save / save as | Ctrl+N / Ctrl+O / Ctrl+S / Ctrl+Shift+S |
| Open the Print panel / print the current record | Ctrl+P, then Ctrl+P or Enter |
| Add text, barcode, QR, shape, line, image, date | T, B, Q, R, L, I, D |
| Undo / redo | Ctrl+Z / Ctrl+Y |
| Copy, cut, paste, duplicate, delete | Ctrl+C, X, V, D, Del |
| Group / ungroup, lock, rotate 90° | Ctrl+G / Ctrl+Shift+G, Ctrl+L, Ctrl+R |
| Stacking | Ctrl+] / Ctrl+[ (with Shift: to front / back) |
| Nudge | Arrows (0.1 mm), Shift+Arrows (1 mm) |
| Zoom / fit / 100 % | Ctrl+wheel or Ctrl+= / Ctrl+- , Ctrl+0, Ctrl+1 |
| Pan | Wheel, middle-drag or Space+drag |
| Previous / next record | Page Up / Page Down |

Hold **Alt** while dragging to move freely without snapping; **Shift** keeps proportions
while resizing and locks movement to one axis.

### Saving formats

| Format | Use |
|---|---|
| `.lsp` | LL Studio project (JSON). Everything round-trips, data and images embedded. |
| `.wdfx` | Weida template. Weida fields are mapped; LL Studio-only settings use `labelStudio*` extension fields. |
| `.btw` | Updates the BarTender document it was opened from. Adding, deleting or restacking objects is refused with an explanation rather than writing a file BarTender might reject. |

## Command line

```
label-studio inspect FILE
label-studio render FILE OUT.png [--page N] [--dpi D]
label-studio convert FILE OUT.(lsp|wdfx|btw)
label-studio printers
label-studio prn FILE OUT.prn --lang tspl|zpl|escpos [--dpi D] [--copies N] [--pages A-B|all]
label-studio print FILE --printer NAME [--copies N] [--pages A-B|all]
```

## Building

Rust stable. Tests that need the BarTender sample documents (not in this repository)
say they were skipped; see `src/fixtures.rs`.

```sh
cargo test                            # library, format, scan and off-screen UI tests
cargo run --release --bin bench       # compatibility + performance benchmark
.\build.ps1                           # Windows: tests, release build, dist\builds\community\windows\
sh tools/linux/build.sh               # Linux (in Docker, from any OS): dist/builds/community/linux/
.\mobile\build.ps1                    # Android APKs: dist\builds\community\android\release\
sh mobile/ios/scripts/test-linux.sh   # iPhone engine and Swift wrapper tests (Docker)
```

macOS and the iPhone app build on a Mac (see `.github/workflows/desktop.yml`,
`.github/workflows/ios.yml` and [mobile/ios/README.md](mobile/ios/README.md)).

| Part | Where | Tests |
|---|---|---|
| Desktop app (Windows, Linux, macOS) | `src/` | `cargo test` |
| Phone engine (Android JNI, iOS C interface) | `mobile/core/` | `cargo test` in `mobile/core` |
| Android app | `mobile/android/` | `gradlew :app:compileCommunityDebugKotlin` |
| iPhone app | `mobile/ios/` | `scripts/test-linux.sh`, or `swift test` on a Mac |
| Community server | `server/` | `npm test` with a local server (`server/README.md`) |
| Website | `website/` | `npm run build` |

Full guides, including the Android toolchain: [p2label.com/docs/build](https://p2label.com/docs/build).

## Releases and your own builds

GitHub Actions does the work, and only for what a push touches: the desktop, Android,
server and website checks each run when their folder changes, and a website change on
`main` deploys it. A release is one command:

```sh
# write the notes under "## Unreleased" in CHANGELOG.md, then
node tools/release/release.mjs 1.2.3
```

It sets the version everywhere, tags `v1.2.3` and pushes; the tag builds Windows, Linux and
Android, publishes the GitHub release with the notes, the signed updates the apps install,
and the server image. A fork that ships its own builds sets its own update address and
signing key in `tools/release/community.env` and its own secrets: see
[p2label.com/docs/publish](https://p2label.com/docs/publish).

## Project layout

```
src/
  model.rs, data.rs                document model, data merge
  render.rs, fonts.rs              raster renderer, installed-font index
  formats/                         btw.rs (BarTender), wdfx.rs (Weida), project files
  print/                           spool.rs (Windows spooler), lang.rs (TSPL/ZPL/ESC-POS), gdi.rs
  app/                             editor UI (egui): canvas, inspector, sidebar, data, print, start
  bin/bench.rs                     benchmark
  app/ext.rs                       extension points other editions plug into
  desktop.rs                       the program: command line and window
docs/                              format notes, benchmark scorecard, sync
assets/brand/                      the logo and app icons (see TRADEMARKS.md)
.github/workflows/                 checks, releases, the server image, the website
mobile/                            phone core (Rust), the Android app, the iPhone app
server/                            the community server (self-hosted Convex, Docker)
website/                           the website (Next.js)
packaging/                         the Windows installer and the Snap package
tools/linux/                       Linux build (Docker), smoke test and USB printing test
```

`src/main.rs` runs the community edition. Other editions are separate programs built
on this library through `app::ext::Extension` (desktop) and the `Edition` interface
(Android); they are not part of this repository.

## Contributing

Contributions are welcome, and support for more printers most of all.
[CONTRIBUTING.md](CONTRIBUTING.md) explains how a pull request goes from first commit to
release. Questions and ideas go to
[Discussions](https://github.com/p2labelstudio/ll-studio/discussions), bugs and printer
requests to [issues](https://github.com/p2labelstudio/ll-studio/issues/new/choose), and
small tasks to start with are labelled
[good first issue](https://github.com/p2labelstudio/ll-studio/labels/good%20first%20issue).
Security problems: [SECURITY.md](SECURITY.md). Everyone follows the
[code of conduct](CODE_OF_CONDUCT.md).

## Licence

[AGPL-3.0](LICENSE) (AGPL-3.0-only). "LL Studio" and its logo are trademarks and are not
covered by the licence; see [TRADEMARKS.md](TRADEMARKS.md). Icons from [Lucide](https://lucide.dev) (ISC), see `assets/icons/LICENSE`.

## Star history

<a href="https://star-history.com/#p2labelstudio/ll-studio&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=p2labelstudio/ll-studio&type=Date&theme=dark">
    <img alt="Star history of LL Studio" src="https://api.star-history.com/svg?repos=p2labelstudio/ll-studio&type=Date">
  </picture>
</a>

## Thanks

[ZPLab](https://github.com/u8array/ZPLab) by u8array, an open ZPL label designer, showed us
what LL Studio was missing for Zebra printers. Thank you.
