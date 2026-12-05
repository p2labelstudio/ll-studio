# LL Studio

A label designer and printing tool for thermal label printers, on Windows, Linux, Android
and iPhone. It opens and saves **BarTender (.btw)** and **Weida (.wdfx)** templates
natively, merges CSV/Excel data, and prints in the printer's own language (TSPL, ZPL,
ESC/POS, Dothantech and more), over Bluetooth, USB, the network or any Windows driver.

This is the **community edition**: free and open source (AGPL-3.0). It works without an
account. With your own [community server](server/README.md) (Docker, five minutes) your
PCs and phones stay in sync, one device prints on another's printer, and your team
shares a label library, with no limits.

| | Community edition | LL Studio Cloud |
|---|---|---|
| Designer, all printer drivers, BarTender/Weida import, CSV/Excel printing | Yes | Yes |
| Sync, printing through your other devices, a shared team library | With your own server | Included, nothing to run |
| Printers, devices, labels | Unlimited | By plan |
| Roles, activity and print logs, database import, live Google Sheets and shop orders, scheduled printing, Print API, single sign-on | No | Business and up |

## Highlights

- **Ready-made templates.** 285 designs in 16 subjects (shipping, retail and price,
  food, jewellery, clothing, cable, storage, office, asset tags, warehouse, electrical,
  laboratory, school, round labels…), each drawn for its stock size. Templates ›
  Ready-made; the same catalogue is in the phone app (`src/catalog.rs`).
- **Account (optional).** Sign in to your own server (or LL Studio Cloud) and chosen
  labels, printers, print history, data files and the light/dark setting stay the same
  on every PC and phone. Templates › Account. See [docs/SYNC.md](docs/SYNC.md).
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

Run `dist\LL Studio.exe`, or drop a `.btw`, `.wdfx`, `.lsp` or data file onto the window.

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
.\build.ps1                           # Windows: tests, release build, dist\community\
sh tools/linux/build.sh               # Linux (in Docker, from any OS): dist/linux/community/
.\mobile\build.ps1                    # Android APKs: dist\mobile\community\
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
mobile/                            phone core (Rust), the Android app, the iPhone app
server/                            the community server (self-hosted Convex, Docker)
website/                           the website (Next.js)
tools/linux/                       Linux build (Docker) and smoke test
```

`src/main.rs` runs the community edition. Other editions are separate programs built
on this library through `app::ext::Extension` (desktop) and the `Edition` interface
(Android); they are not part of this repository.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Support for more printers is the most welcome
contribution. Security problems: [SECURITY.md](SECURITY.md).

## Licence

[AGPL-3.0](LICENSE) (AGPL-3.0-only). "LL Studio" and its logo are trademarks and are not
covered by the licence; see [TRADEMARKS.md](TRADEMARKS.md). Icons from [Lucide](https://lucide.dev) (ISC), see `assets/icons/LICENSE`.
