# LL Studio for Android

A native Android app (Kotlin + Jetpack Compose) on the **same Rust engine** as the
desktop app, so labels open, look and print the same on both:

- `core/`: the `labelcore` library: a thin JNI layer over the `label-studio` crate
  (template library and search, BarTender `.btw` / Weida `.wdfx` import, rendering,
  TSPL / ZPL / ESC-POS encoding). `engine.rs` is plain Rust with tests that run on the
  desktop (`cargo test` in `mobile/core`).
- `android/`: the app. No navigation, ViewModel or image libraries; Compose and
  Material 3 only. Release APKs are R8-shrunk and split per CPU type (≈ 6 MB on
  arm64).
- `tools/icons.py`: converts the desktop's Lucide icons into Android vector drawables,
  so both apps share one icon set.

## What it does

- **Home**: New label (blank, ready-made, from a picture, from a file), the last label
  with Edit / Print / Share, and tiles for Excel, PDF, Import, Shipping labels, Serial
  labels, Image and Scan.
- **Templates**: the ready-made catalogue (285 designs by subject, search, stars, quick
  look) and **My labels** (search across names, tags, label text and data; star, share,
  keep in the cloud, rename, duplicate, delete). Imports `.lsp`, BarTender `.btw` and
  Weida `.wdfx`.
- **New label**: rectangle or circle, size presets, labels across (2–6 with a gap).
- **Editor**: text, barcode, QR, picture, clipart (387 line drawings), shapes, line,
  table, border, date, time, arc text, counter, signature, scan a code, scan text from a
  photo, voice. Tap to select, drag to move, handle to resize, properties sheet, undo
  and redo.
- **Serial labels**: counters in numbers, decimals, letters, letters + numbers, hex or
  custom characters, with start, step, prefix, suffix and padding; a barcode can share
  the text's counter.
- **Excel**: sheet and column choice, a copies-per-row column, one label per row; the
  file is kept under Data files.
- **PDF and shipping labels**: page preview, detected sections, manual crop, rotate,
  black-and-white or halftone, output size. PDFs, spreadsheets and pictures can also be
  opened with or shared to the app.
- **Image**: Black & White, Photo, Photo (Bold) and Dots print modes.
- **Printers**: Bluetooth LE (no pairing), classic Bluetooth, Wi-Fi (port 9100), USB
  OTG and AirPrint; TSPL, ZPL, ESC/POS, Dothantech and the experimental Niimbot,
  Phomemo and cat-printer languages. Darkness, speed, gap, orientation, copies.
- **Account and sync** with the desktop app (see `docs/SYNC.md`), print history, data
  files, language, light/dark, help guides and a first-run tour.

Engine calls beyond the first set go through one JNI method, `Core.call(name, json)`
(`core/src/api.rs`); account and sync through `Core.cloud` (`core/src/cloud.rs`).

## Build

```powershell
mobile\build.ps1            # release APKs into dist\builds\community\android\release\
mobile\build.ps1 -Debug
```

This needs the Android SDK (`ANDROID_HOME`, default `C:\Dev\android`) with an NDK, JDK 17,
the Rust Android targets (`rustup target add aarch64-linux-android
armv7-linux-androideabi x86_64-linux-android`) and `cargo install cargo-ndk`.

Release APKs are signed with the LL Studio release key, which is kept outside the
repository: `%USERPROFILE%\.ll-studio\signing\ll-studio-release.jks`, with its passwords
in `signing.properties` beside it (or the file `LL_STUDIO_SIGNING` names). Back both up:
every update must be signed with the same key, or phones refuse to install it. Without
the key on a machine, release builds fall back to the debug key and say so.

Phones that had a build signed with the debug key (0.2.0 and earlier) must uninstall it
once before installing a release-key build; labels not kept in the cloud are lost then.

## Not yet

- Translations cover the navigation and tool names in eleven Indian languages; guides
  and longer explanations are English only.
- Shipping-label cropping finds the label by the page's blank bands; it has not been
  tuned against real Amazon, Flipkart and Meesho PDFs.
- Fonts for Indian scripts: the label engine draws text without shaping, so Devanagari,
  Bengali and other scripts would print with broken conjuncts. The font library holds
  Latin, barcode and emoji fonts until shaping is added.
