#!/bin/sh
# Runs inside the deploy container: pushes the functions, then the server settings.
set -e
npx convex deploy -y
for name in SIGNUPS INVITE_LINK_BASE SMTP_URL RESEND_API_KEY EMAIL_FROM; do
  value=$(printenv "$name" || true)
  if [ -n "$value" ]; then
    npx convex env set "$name" "$value" >/dev/null
  else
    npx convex env remove "$name" >/dev/null 2>&1 || true
  fi
done
echo "LL Studio server is ready."
