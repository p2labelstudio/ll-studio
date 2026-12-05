# Contributing to LL Studio

Thank you for helping. Bug reports, fixes, printer support and translations are all
welcome. Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).

## Where to start

- **A question, or an idea to talk through:** [Discussions](https://github.com/p2labelstudio/ll-studio/discussions).
- **Something broken, a printer to support, a feature:** [open an issue](https://github.com/p2labelstudio/ll-studio/issues/new/choose);
  the forms ask for what we need.
- **Looking for something to work on:** issues labelled
  [good first issue](https://github.com/p2labelstudio/ll-studio/labels/good%20first%20issue)
  are small and well described; [help wanted](https://github.com/p2labelstudio/ll-studio/labels/help%20wanted)
  ones are bigger. Say in the issue that you are taking it, so nobody does it twice.
- **A security problem:** never in public; see [SECURITY.md](SECURITY.md).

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

## How a pull request goes

1. **Open it** from a branch of your fork. Draft pull requests are welcome for early
   feedback. The template asks what changed and how you tested it.
2. **Sign the CLA** when the bot asks: one comment, once for all your pull requests.
3. **Checks run.** Only those for the parts you changed (desktop, Android, server or
   website). For a first-time contributor, a maintainer starts them with one click.
   The pull request is labelled by area automatically.
4. **Review.** A maintainer replies within a few days. Suggestions are just that; ask if
   anything is unclear. Push more commits to the same branch; there is no need to squash
   or force-push.
5. **Merge.** We squash-merge: your pull request becomes one commit on `main`, titled with
   the pull request's title, with you as its author. Your branch is deleted afterwards.
   Changes ship in the next release, and the changelog notes them.

## Labels

| Label | Meaning |
|---|---|
| `triage` | New; a maintainer will look at it |
| `bug`, `enhancement`, `printer support` | What kind of issue it is |
| `needs info` | We are waiting for details from the person who opened it |
| `good first issue`, `help wanted` | Open for contributors |
| `area: …` | Which part of LL Studio a pull request touches (set automatically) |

## Code style

- Rust: `cargo fmt`, no new warnings.
- Kotlin and Swift: follow the surrounding code.
- Messages people read are short, plain English, without jargon.

## Licence

By contributing you agree your contribution is licensed under the AGPL-3.0-only and the
CLA. The name "LL Studio" and the logo are trademarks ([TRADEMARKS.md](TRADEMARKS.md)).
