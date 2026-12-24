#!/bin/bash
# Prints to a USB printer the Linux kernel only pretends to have, and compares what arrives.
# For a throwaway machine (GitHub's runners); needs sudo.
#   bash tools/linux/test-usb.sh path/to/ll-studio "$HOME/.local/share/Label Studio"
#   bash tools/linux/test-usb.sh ll-studio-community "$HOME/snap/ll-studio-community/common/data/Label Studio"
set -euo pipefail
cd "$(dirname "$0")/../.."
APP=$1
DATA=$2
fail() { echo "FAILED: $*"; exit 1; }

if [ ! -e /dev/g_printer0 ]; then
  sudo apt-get install -y "linux-modules-extra-$(uname -r)" > /dev/null
  sudo modprobe dummy_hcd
  sudo modprobe usblp
  sudo modprobe g_printer idVendor=0x2d37 idProduct=0x83d7 iSerialNum=A177 "iPNPstring=MFG:Test;MDL:TSPL-1;CMD:TSPL;"
  sleep 3
fi
[ -e /dev/usb/lp0 ] || fail "the kernel shows no USB printer"
ls -l /dev/usb/lp0
SERIAL=$(cat /sys/bus/usb/devices/*:1.0/usbmisc/lp0/../../../serial 2>/dev/null || true)
echo "serial: ${SERIAL:-none}; id: $(cat /sys/bus/usb/devices/*:1.0/ieee1284_id)"

mkdir -p "$DATA" "$HOME/ll-usb-test"
[ -n "$SERIAL" ] || fail "the pretend printer has a serial number"
echo "[{\"name\":\"TSPL-1\",\"address\":\"usb://2d37:83d7/$SERIAL\"}]" > "$DATA/printers.json"
cp examples/4x6.json "$HOME/ll-usb-test/"
"$APP" printers

# Without the "lp" group Linux refuses, and the app says what to do.
if "$APP" print "$HOME/ll-usb-test/4x6.json" --printer TSPL-1 2> "$HOME/ll-usb-test/refused"; then fail "printing without permission"; fi
cat "$HOME/ll-usb-test/refused"
grep -q "usermod -aG lp" "$HOME/ll-usb-test/refused" || fail "it says how to get permission"

sudo sh -c "timeout 60 cat /dev/g_printer0 > '$HOME/ll-usb-test/arrived'" &
sleep 1
sudo usermod -aG lp "$USER"
sg lp -c "'$APP' print '$HOME/ll-usb-test/4x6.json' --printer TSPL-1"
sleep 3
sudo pkill -f "cat /dev/g_printer0" || true
wait || true
size=$(stat -c %s "$HOME/ll-usb-test/arrived")
echo "$size bytes arrived"
head -c 60 "$HOME/ll-usb-test/arrived" | strings
[ "$size" -gt 1000 ] && head -c 200 "$HOME/ll-usb-test/arrived" | grep -aq SIZE || fail "the label arrives at the printer"
tail -c 40 "$HOME/ll-usb-test/arrived" | grep -aq PRINT || fail "the label arrives whole"
sudo gpasswd -d "$USER" lp > /dev/null
echo "ok  prints on a USB printer"
