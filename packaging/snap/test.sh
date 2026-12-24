#!/bin/bash
# Installs a built snap and uses it. For a throwaway machine (GitHub's runners), with xvfb:
#   bash packaging/snap/test.sh ll-studio-community_0.13.0_amd64.snap
set -euo pipefail
cd "$(dirname "$0")/../.."
FILE=$(realpath "$1")
NAME=$(basename "$FILE" | cut -d_ -f1)
ok() { echo "ok  $*"; }
fail() { echo "FAILED: $*"; exit 1; }

sudo snap install --dangerous "$FILE"
sudo snap connect "$NAME:gpu-2404" mesa-2404:gpu-2404
snap connections "$NAME"
if [ "$NAME" = ll-studio-community ]; then
  # The official app asks for an account before it works from the command line.
  OUT=$HOME/ll-snap-test
  mkdir -p "$OUT"
  cp examples/4x6.json "$OUT/"
  "$NAME" render "$OUT/4x6.json" "$OUT/4x6.png" --dpi 150
  file "$OUT/4x6.png" | grep -q "PNG image" || fail "draws a label"
  ok "opens and writes files in the home folder"
fi

DATA=$HOME/snap/$NAME/common/data/Label\ Studio/Cloud
LOG=$(mktemp)
xvfb-run -a "$NAME" > "$LOG" 2>&1 &
for _ in $(seq 60); do [ -s "$DATA/running.txt" ] && break; sleep 1; done
sleep 5
cat "$LOG"
[ -s "$DATA/running.txt" ] || fail "the window opens"
kill -0 "$(cut -d' ' -f3 "$DATA/running.txt")" || fail "it stays open"
ok "the window opens and stays open"
kill "$(cut -d' ' -f3 "$DATA/running.txt")"
wait || true

if [ "$NAME" = ll-studio-community ]; then
  # Real USB printers sit under /sys/devices/pci…, which the permission covers; the kernel's
  # pretend one (tools/linux/test-usb.sh) does not, so it is allowed here by hand.
  sudo snap connect "$NAME:raw-usb"
  PROFILE=/var/lib/snapd/apparmor/profiles/snap.$NAME.$NAME
  sudo sed -i '$ d' "$PROFILE"
  printf '/sys/devices/platform/dummy_hcd** r,\n}\n' | sudo tee -a "$PROFILE" > /dev/null
  sudo apparmor_parser -r "$PROFILE"
  bash tools/linux/test-usb.sh "$NAME" "$HOME/snap/$NAME/common/data/Label Studio"
fi
