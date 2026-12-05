# LL Studio community server

Your own server for LL Studio: keeps your PCs and phones in sync, lets one device print
on another device's printer, and gives your team a shared label library. It runs on
**self-hosted Convex** (open source, in Docker) on any machine you control: a spare PC,
a NAS, a Raspberry Pi 4/5, or a small cloud server.

The apps work without any server too (designing and printing need none). A server adds
sync, remote printing and a team.

| | Community server (this) | LL Studio Cloud |
|---|---|---|
| Price | Free (AGPL-3.0) | Paid plans |
| Runs on | Your hardware | Ours, nothing to set up |
| Printers, devices, labels | Unlimited | By plan |
| Sync, printing through other devices, shared library | Yes | Yes |
| Team | Owner and editors | Roles (admin, editor, print-only) |
| Activity log, audit, SSO, Print API, integrations | No | Business and up |

## Start it (5 minutes)

You need Docker (Docker Desktop on Windows and macOS, Docker Engine on Linux). No clone
needed: two files from this folder are enough.

```sh
mkdir llstudio-server && cd llstudio-server
curl -fsSLO https://raw.githubusercontent.com/p2labelstudio/ll-studio/main/server/docker/docker-compose.yml
curl -fsSLO https://raw.githubusercontent.com/p2labelstudio/ll-studio/main/server/docker/setup.sh
sh setup.sh           # once: makes the server's secret key in .env
docker compose up -d  # starts the server and installs the LL Studio functions
```

On Windows (PowerShell) download `setup.ps1` instead of `setup.sh` (with `iwr <url> -OutFile
setup.ps1`) and run `.\setup.ps1`. From a clone of the repository, the same commands work in
`server/docker`; add `--build` to `docker compose up -d` to build the image from your source.

`docker compose` pulls two images: the Convex backend and
`ghcr.io/p2labelstudio/ll-studio-server` (x86-64 and ARM64), which installs the LL Studio
functions into it and exits. `docker compose logs deploy` ends with
`LL Studio server is ready.` The image is built from this folder by
`.github/workflows/server-image.yml`: `:latest` and `:<version>` for releases, `:edge` for
`main`.

In the app, sign in with **Your own server** and enter `http://<this machine's address>:3210`.
The first account made on a new server becomes its owner. After that only people you
invite (in the app: Account › Team › Invite) can make an account.

Keep `.env` private and backed up: it holds the key that controls the server.

## Settings

Put these in `.env` (next to `docker-compose.yml`) and run `docker compose up -d` again:

| Setting | What it does |
|---|---|
| `SIGNUPS=invite` | Default. The first account, then only invited addresses. `open`: anyone who reaches the server. `closed`: nobody (use `auth:createAccount` below). |
| `PUBLIC_URL=http://192.168.1.20:3210` | The address devices use. Setup writes this machine's network address; change it for HTTPS or a tunnel (see below). Label files are downloaded from it, so `127.0.0.1` only works for apps on the same machine. |
| `PUBLIC_SITE_URL=http://192.168.1.20:3211` | The same for the HTTP endpoints on port 3211. |
| `SMTP_URL=smtps://user:pass@mail.example.com:465` | Sends invitations and password-reset codes. Or `RESEND_API_KEY=…`. |
| `EMAIL_FROM=LL Studio <labels@example.com>` | The sender address (needed with either of the above). |
| `INVITE_LINK_BASE=https://…` | Optional: invitations include a link instead of only a code. |
| `POSTGRES_URL=postgres://…` | Optional: keep the data in Postgres instead of the built-in SQLite. |
| `LLSTUDIO_VERSION=0.8.0` | Pin the LL Studio functions to a release instead of `latest`. |
| `CONVEX_VERSION=…` | Pin the Convex version instead of `latest`. |

The Convex dashboard (browse data, logs, settings) is optional:
`docker compose --profile dashboard up -d`, then open `http://<machine>:6791` and paste
`ADMIN_KEY` from `.env`.

## Reaching it from outside your network

The simplest safe options, with no ports opened on your router:

- **Tailscale**: install it on the server and on each device; use the server's Tailscale
  address (`http://100.x.y.z:3210`).
- **Cloudflare Tunnel**: `cloudflared tunnel --url http://localhost:3210` (and one for
  3211), then set `PUBLIC_URL`/`PUBLIC_SITE_URL` to the tunnel addresses.
- **A reverse proxy with HTTPS** (Caddy, nginx, Traefik) in front of ports 3210 and 3211.

## The owner's tools

Run from `server/` with the address and key in `.env.local`:

```sh
printf "CONVEX_SELF_HOSTED_URL=http://127.0.0.1:3210\nCONVEX_SELF_HOSTED_ADMIN_KEY=<ADMIN_KEY from .env>\n" > .env.local
npm install
npx convex run admin:accounts                                              # everyone on the server
npx convex run auth:setPasswordAdmin '{"email":"a@b.c","password":"…"}'     # reset a password
npx convex run auth:createAccount '{"email":"a@b.c","password":"…"}'        # add someone
npx convex run admin:addToTeam '{"email":"a@b.c","teamOf":"owner@b.c"}'     # put them in your team
npx convex run admin:setDisabled '{"email":"a@b.c","disabled":true}'        # lock someone out
```

## Moving to LL Studio Cloud

When running your own server stops being worth it (more people, more sites, or you
want roles, logs, live data and the Print API), move to LL Studio Cloud:

- **Just you, or each person on their own:** in LL Studio choose Account › Sign out,
  then LL Studio Cloud, and create an account. Everything on that device (labels kept
  in the cloud, printers, settings, data files) goes up with the next sync; do the
  same on your other devices.
- **The whole team, with the shared library and everyone in it:** export the server
  and send the file to LL Studio support (see the website):

  ```sh
  npx convex export --include-file-storage --path llstudio-export.zip
  ```

  Everyone keeps their address and password; the team starts the Cloud trial. People
  whose address already has a Cloud account keep that account and join the team from
  there. Nothing changes on your server: keep it until everyone has signed in to Cloud.

## Backups and upgrades

- **Back up:** `npx convex export --path backup.zip` (data and files), or copy the
  `llstudio_data` Docker volume while the server is stopped. Restore with
  `npx convex import backup.zip`.
- **Upgrade:** `docker compose pull && docker compose up -d`. The deploy step installs the
  new functions; your data stays. From a clone: `git pull`, then
  `docker compose up -d --build`.

## Fonts

The apps can download open-licence fonts from the server. To fill the library:
`sh tools/fetch-fonts.sh` (downloads the families in `tools/fonts.txt`), then
`node tools/upload-fonts.mjs`.

## Tests

With a disposable server running (`docker compose up -d`), from `server/`:

```sh
npm test    # sync, the community rules, printing through another device
```

## Licence

AGPL-3.0-only, like the rest of LL Studio. The Convex backend it runs on is
licensed by Convex (FSL-1.1-Apache-2.0).
