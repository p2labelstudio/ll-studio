#!/bin/sh
# First-time setup: makes the secret this server's admin key is derived from, and writes
# both to .env (keep that file private and backed up). Run once, then `docker compose up -d`.
set -e
cd "$(dirname "$0")"
if [ -f .env ] && grep -q '^ADMIN_KEY=' .env; then
  echo ".env already has a key; nothing to do."
  exit 0
fi
IMAGE="ghcr.io/convex/convex-backend:${CONVEX_VERSION:-latest}"
SECRET=$(od -An -N32 -tx1 /dev/urandom | tr -d ' \n')
NAME=llstudio
KEY=$(docker run --rm --entrypoint ./generate_key "$IMAGE" "$NAME" "$SECRET")
# The address your devices reach this machine at: file links (labels, fonts) use it.
IP=$( (ip route get 1.1.1.1 2>/dev/null | awk '{for(i=1;i<=NF;i++) if($i=="src") print $(i+1)}') || true)
if [ -z "$IP" ] && [ "$(uname -s)" = Darwin ]; then IP=$(ipconfig getifaddr en0 2>/dev/null || true); fi
[ -z "$IP" ] && IP=$( (hostname -I 2>/dev/null | awk '{print $1}') || true)
# Only a plain IPv4 address; anything else (a tool's error text) falls back to this machine.
case "$IP" in "" | *[!0-9.]*) IP=127.0.0.1 ;; esac
cat >> .env <<ENV
INSTANCE_NAME=$NAME
INSTANCE_SECRET=$SECRET
ADMIN_KEY=$KEY
PUBLIC_URL=http://$IP:3210
PUBLIC_SITE_URL=http://$IP:3211
ENV
echo "Wrote .env (devices will use http://$IP:3210). Start the server with: docker compose up -d"
