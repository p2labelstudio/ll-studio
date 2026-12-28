# Cloud sync

One account keeps the phone app and the desktop app in step: labels the user chooses,
printers, data files, print history and settings. The account is also the licence: both
apps open only once an account is signed in (the command line too). Every account is on
the `free` plan for now; the service reports the plan (`plan` on `users`, returned by
`accounts:me` and `sync:summary`) so paid plans can be added on the server later.

The service is Convex for now (`sync/`). It is expected to move to another backend
when licensing arrives, so everything that knows about Convex is in two places:
`sync/` (the service) and `src/sync.rs` (the client). The apps only call the client.

## What syncs

| Kind | What | When |
|---|---|---|
| `template` | A saved label, as its `.lsp` file | Every new label, unless the device is set to keep new labels to itself; a label can be taken out again |
| `printer` | A printer the user added | Always. The PC shares network, Bluetooth LE and AirPrint printers; serial and USB printers stay on their machine |
| `data` | A spreadsheet that labels were printed from | Always; the desktop lists them on the Data tab |
| `history` | One line per print job, with the device it came from | Always; the newest 2000 are kept |
| `settings` | Theme and language (the desktop shares light/dark) | Always |

## How it works

Every document has an id, the time it last changed (set by the device) and, on the
server, a revision number that goes up by one with each accepted change in the account.

1. **Outgoing.** The device collects what changed since the cloud last had it: labels
   whose library revision differs from the revision last uploaded, deletions, and
   documents marked dirty in the local store.
2. **Exchange.** It pushes them (large ones as uploaded files), then asks for
   everything after the last revision it has seen.
3. **Apply.** It stores what arrived and remembers the newest revision.

The newest change to a document wins. A device that pushes an older change is told
`stale` and picks the newer copy up in the same sync. A label edited on a device after
the incoming change keeps its local form and is uploaded next time.

Deleting a cloud label deletes it on the other devices. Taking a label *out* of the
cloud removes the cloud copy and leaves the other devices' copies in place as local
labels.

The three steps are separate functions (`Cloud::outgoing`, `exchange`, `apply`) so the
template library is never locked during network calls. The desktop runs `exchange` on a
worker thread; the phone runs it off the engine's thread.

## Teams: the workspace

Labels, printers and data files belong to the organization, not the person
(`server/convex/workspace.ts`, the `orgdocs` table); settings and print history stay with the
account (`sync.ts`, the `docs` table). Every sync starts with `workspace:open`, which says which
workspace the account is in (`scope`, "organization:role") and moves in what members synced
before. Then the app pushes and pulls `workspace:*` with the organization's own revisions, and
`sync:*` with `own` for the rest.

- **Access.** An item without `access` is everyone's. With it, only the owner, admins and the
  people listed get it; for others `pull` answers `gone` and the app drops its copy. Only owners
  and admins set it (`workspace:setAccess`). Printers that devices offer (relay.ts) have rules too.
- **Another team or role.** When `scope` changes the app fetches everything again and removes what
  it got before and no longer gets. A label edited offline and never sent stays as a local one.
- **Trash.** A deleted item keeps its body and file for 30 days; owners and admins restore it.
- **Older apps** keep using `sync:*`: their changes are passed on to the workspace, and changes to
  documents they know are mirrored back. An app on an older server syncs as it did before.

`node server/test/workspace.mjs <url>` checks all of this against a throwaway server.

## The service (`sync/`)

```
sync/convex/schema.ts     users, sessions, docs
sync/convex/auth.ts       sign-up and sign-in (scrypt password hashes; Node runtime)
sync/convex/accounts.ts   sessions, sign-out, delete account
sync/convex/sync.ts       pull, push, uploadUrl, summary
sync/convex/fonts.ts      the font library (list; files put there by tools/upload-fonts.mjs)
sync/convex/relay.ts      printing through another device (hosts, jobs)
sync/test/smoke.mjs       end-to-end check over HTTP, as the apps use it
```

```powershell
cd sync
npm install
npx convex dev --once      # deploy to the dev deployment in .env.local
npm test                   # runs the smoke test against it
```

Sign-in gives a random session token; the service stores only its SHA-256. Five wrong
passwords in a row lock sign-in for fifteen minutes. The apps call the service's HTTP
API (`/api/query`, `/api/mutation`, `/api/action`), so no Convex client library is
needed on either platform.

The community edition has no built-in service: people sign in to their own server
(`server/`, see its README). A build can set a default with `LL_SYNC_URL` at build time,
and `LABEL_STUDIO_SYNC_URL` overrides it at run time.

## The font library

`sync/tools/fonts.txt` lists the families; `sh tools/fetch-fonts.sh` downloads them from
the Google Fonts repository into `sync/fonts` (not in git), and
`node tools/upload-fonts.mjs [--prod]` puts new or changed files on the service. The apps
list them with `fonts:list` and download a family when the user adds it
(`src/fontlib.rs`), into `%LOCALAPPDATA%\Label Studio\Fonts` on the PC and the app's
`Fonts` folder on the phone.

## Printing through another device

Every signed-in device can print on the printers of the team's other devices (one's own and
teammates', unless restricted): a
phone on the PC's USB printer, the PC on a phone's Bluetooth printer.

- **Host.** While LL Studio is open, each device checks in with `relay:publish`, listing
  the printers it reaches itself, and receives the jobs waiting for it. It checks in every
  2.5 s for ten minutes after anyone on the account looks at or uses a remote printer
  (`users.relayActive`), and every 15 s otherwise. A device that has not checked in for
  45 s shows as offline. A phone offers only printers added or printed to on that phone
  (printer lists sync between phones, but a synced Bluetooth printer may be elsewhere);
  the PC offers its Windows and direct printers except PDF, XPS, OneNote and fax. Each
  side can turn sharing off (PC: Profile › Account; phone: Printers).
- **Sender.** The printer lists show "On your other devices", grouped by device. A print
  uploads the label as one self-contained project (data and pictures included) with the
  records and copies, through `relay:send`, then follows `relay:job` until it is done,
  failed or cancelled. A print to an offline device waits up to 30 minutes.
- **Printing.** The host prints with its own printer settings (language, resolution,
  offsets) and reports the result with `relay:finish`; the stored label is then deleted.
  Fonts installed only on the sender fall back on the host.

`node tools/relay-smoke.mjs <deployment url>` checks the whole exchange with a throwaway
account. The client is `src/sync/relay.rs`; the PC side is `src/app/relay.rs`.

## The client

- `src/sync.rs`: `Cloud` (account, local document store, the three sync steps) behind
  an `Http` trait. Tests run two devices against an in-memory stand-in for the service;
  `sync::tests::live` (ignored by default) runs against the real one.
- Desktop: `src/app/cloud.rs` (the Account tab under the profile icon, automatic sync a few
  seconds after a change and every five minutes). State is in
  `%LOCALAPPDATA%\Label Studio\Cloud`.
- Phone: `mobile/core/src/cloud.rs` (JNI; HTTP through Android's own stack in
  `Net.kt`) and `AppState.kt`. State is in the app's private storage.

## Moving to another backend

Implement the same six calls (`signUp`, `signIn`, `signOut`, `deleteAccount`, `push`,
`pull`, plus `uploadUrl` and `summary`) with the same request and reply shapes, or
change the `call`, `upload` and `exchange` functions in `src/sync.rs`. The local store,
the library bookkeeping and both apps' screens stay as they are.
