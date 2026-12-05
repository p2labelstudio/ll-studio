# LL Studio for iPhone

A SwiftUI app over the same Rust engine as the Android and desktop apps:

- your labels (and the ones synced from your PC), a simple editor with a live preview;
- Bluetooth LE label printers (TSPL, ZPL, ESC/POS, Dothantech with its pacing);
- sign-in to LL Studio Cloud or your own server, password reset by email code.

```
Sources/CLabelCore/   the engine's C interface (mobile/core/src/ffi.rs)
Sources/LLCore/       Swift wrapper: engine and account calls, networking for the engine
Sources/LLStudio/     the app: Model.swift, Views.swift, BlePrinter.swift
Tests/LLCoreTests/    wrapper tests against the real engine
project.yml           Xcode project (XcodeGen)      xtool.yml   xtool config
scripts/              build-core.sh (engine for iPhone), test-linux.sh
```

## What is tested where

| | Where it ran |
|---|---|
| Engine for iPhone (`aarch64-apple-ios` static library) | Builds on Windows: `cargo rustc --release --lib --target aarch64-apple-ios --crate-type staticlib` in `mobile/core` |
| Swift wrapper + engine (make, render, encode, account calls) | Linux in Docker: `sh scripts/test-linux.sh` (3 tests pass) |
| SwiftUI app and Bluetooth | Needs Apple's SDK: a Mac, a Mac runner in CI, or xtool (below) |

There is no iPhone simulator outside macOS, so the app itself cannot be run on Windows.

## Install it on your iPhone

Pick one. All three need a free Apple ID; apps signed with a free Apple ID run for
7 days, then you install again (a paid developer account removes that limit).

### A. Build in GitHub Actions, install with Sideloadly (Windows, no Mac)

1. Push the repository to GitHub (private is fine).
2. Actions › iOS › Run workflow. When it finishes, download the artifact
   `LLStudio-unsigned-ipa`.
3. On Windows install iTunes (Apple's version, not the Microsoft Store one) and
   Sideloadly (sideloadly.io). Connect the iPhone by USB and trust the computer.
4. Drag the `.ipa` into Sideloadly, enter your Apple ID, Start.
5. On the iPhone: Settings › General › VPN & Device Management › trust your Apple ID.
   iOS 16 and later also need Settings › Privacy & Security › Developer Mode › On.

### B. Build and install from WSL with xtool (no Mac, no CI)

xtool (xtool.sh) builds SwiftPM apps on Linux with Apple's SDK taken from Xcode.

1. Download `Xcode_16.xip` from developer.apple.com/download (free Apple ID).
2. In WSL: install Swift 6 and xtool (see xtool.sh), then `xtool setup` and give it the
   `.xip`.
3. Pass the iPhone into WSL with usbipd-win (`usbipd bind`, `usbipd attach --wsl`).
4. `sh scripts/build-core.sh` (engine), then in `mobile/ios`: `xtool dev`. It signs with
   your Apple ID and installs.

### C. On a Mac with Xcode

```sh
sh scripts/build-core.sh        # build/core/LabelCore.xcframework
brew install xcodegen && xcodegen
open LLStudio.xcodeproj         # pick your team under Signing, choose the iPhone, Run
```

## Trying it

1. Account: choose **Your own server** and enter your community server's address
   (for example `http://192.168.1.20:3210`; the iPhone asks to allow local network
   access), or LL Studio Cloud in the official build.
2. Labels: + makes a label; labels synced from your PC appear after a pull to refresh.
3. Printers: Search, pick your printer, choose its language. Then open a label and Print.
