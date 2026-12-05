# Contributing to LL Studio

Thank you for helping. Bug reports, fixes, printer support and translations are all
welcome.

## Before you start

- **Sign the Contributor Licence Agreement** ([CLA.md](CLA.md)) the first time you open a
  pull request; a bot asks you. It lets the project ship your code in every edition of
  LL Studio, including the ones that are not open source, while you keep your copyright.
- For anything larger than a fix, open an issue first so we can agree on the approach.
- Keep pull requests to one change, with tests.

## Building and testing

See "Building" in the [README](README.md). Before you send a change:

```sh
cargo test                              # desktop app and library
(cd mobile/core && cargo test)          # phone engine
(cd server && npm run typecheck)        # community server
```

The BarTender sample documents used by some format tests are not in this repository;
those tests say they were skipped. Do not add documents you did not make yourself or
that hold someone else's data.

## Adding a printer

The most useful contribution. A printer needs:

1. Its **language**: the bytes for one page. Look in `src/print/lang.rs` (TSPL, ZPL,
   ESC/POS) and the phone engine's encoders (`mobile/core/src/engine.rs`, `encode`).
2. Its **link**: Bluetooth LE service and write characteristic (add them to the list in
   `mobile/android/.../print/Ble.kt` and `mobile/ios/Sources/LLStudio/BlePrinter.swift`),
   USB, serial or network.
3. **Pacing**, if it drops data when sent too fast (see the Dothantech notes in
   `Ble.kt`).
4. A **test**: capture what the vendor's app sends (Android "Bluetooth HCI snoop log",
   then Wireshark), and add a test that encodes the same label and compares the bytes.
   No hardware is needed to run it.

Please add the printer to the supported list on the website (`website/app/printers`).

## Code style

- Rust: `cargo fmt`, no new warnings.
- Kotlin and Swift: follow the surrounding code.
- Messages people read are short, plain English, without jargon.

## Licence

By contributing you agree your contribution is licensed under the AGPL-3.0-only and the
CLA. The name "LL Studio" and the logo are trademarks ([TRADEMARKS.md](TRADEMARKS.md)).
