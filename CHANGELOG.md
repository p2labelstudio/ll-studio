# Changelog

What changed in each LL Studio release. The first line under a version is the summary the
apps show on their update bar; the rest is shown on GitHub and at p2label.com/changelog.
Write new changes under "Unreleased"; `node tools/release/release.mjs X.Y.Z` turns that
section into the release.

## Unreleased

## 0.8.0 (2026-12-05)

LL Studio now lives at p2label.com, keeps itself up to date, and is open source.

- **Updates in the app.** LL Studio checks for new versions once a day and installs them
  when you say so. Every update is signed; the app installs nothing whose signature does
  not match.
- **Connect printers from the Printers screen (Android).** Bluetooth and USB printers have
  a Connect button, so the phone is ready before you print, and a Disconnect button.
- **Forgot your password?** Ask for a reset code by email from the sign-in screen.
- **Team invitations by email.** Inviting someone sends them the link and code.
- **New home: p2label.com.** Accounts, sync and printing through your other devices run
  on LL Studio Cloud at api.p2label.com; your account page is app.p2label.com. Installed
  apps move over by themselves.
- **Linux.** A Linux build for x86-64 (Debian 12, Ubuntu 22.04 and newer).
- **Open source.** The community edition (apps and a server you run yourself) is on
  GitHub under the AGPL-3.0.
