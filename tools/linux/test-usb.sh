#!/bin/bash
# Prints on a USB printer that exists only in software (usb_printer.py), through Linux's own
# printer driver, and looks at what arrives. For a throwaway machine (GitHub's runners); needs sudo.
#   bash tools/linux/test-usb.sh path/to/ll-studio "$HOME/.local/share/Label Studio"
#   bash tools/linux/test-usb.sh ll-studio-community "$HOME/snap/ll-studio-community/common/data/Label Studio"
set -euo pipefail
cd "$(dirname "$0")/../.."
APP=$1
DATA=$2
WORK=$HOME/ll-usb-test
fail() { echo "FAILED: $*"; exit 1; }

mkdir -p "$DATA" "$WORK"
cp examples/4x6.json "$WORK/"
sudo python3 tools/linux/usb_printer.py "$WORK/arrived" &
trap 'sudo pkill -f usb_printer.py || true' EXIT
for _ in $(seq 40); do [ -e /dev/usb/lp0 ] && break; sleep 0.5; done
[ -e /dev/usb/lp0 ] || fail "the kernel shows no USB printer"
sleep 1 # its permissions are set just after it appears
ls -l /dev/usb/lp0
echo '[{"name":"TSPL-1","address":"usb://2d37:83d7/A177"}]' > "$DATA/printers.json"
"$APP" printers

# Without the "lp" group Linux refuses, and the app says what to do.
if "$APP" print "$WORK/4x6.json" --printer TSPL-1 2> "$WORK/refused"; then fail "it printed without permission"; fi
cat "$WORK/refused"
grep -q "usermod -aG lp" "$WORK/refused" || fail "it says how to get permission"

sudo usermod -aG lp "$USER"
sg lp -c "'$APP' print '$WORK/4x6.json' --printer TSPL-1"
sudo gpasswd -d "$USER" lp > /dev/null
sleep 1
size=$(stat -c %s "$WORK/arrived")
echo "$size bytes arrived"
head -c 200 "$WORK/arrived" | grep -aq SIZE || fail "the label arrives at the printer"
tail -c 40 "$WORK/arrived" | grep -aq PRINT || fail "the label arrives whole"

# Unplugged: a clear message, and nothing is lost silently.
sudo pkill -f usb_printer.py
for _ in $(seq 20); do [ -e /dev/usb/lp0 ] || break; sleep 0.5; done
if "$APP" print "$WORK/4x6.json" --printer TSPL-1 2> "$WORK/gone"; then fail "it printed on a printer that is gone"; fi
cat "$WORK/gone"
grep -q "not connected" "$WORK/gone" || fail "it says the printer is not connected"
echo "ok  prints on a USB printer"
