#!/bin/sh
# Linux smoke test (run inside WSL or any Linux with the repository mounted at $1):
# the command line renders a label and makes printer data, then the window opens under
# X11 and is captured to dist/linux/gui-<edition>.png.
#   sh tools/linux/smoke.sh /mnt/d/path/to/label-creator-printer [community|official]
D=${1:?repository path}
E=${2:-community}
B=$D/dist/linux/$E/ll-studio
$B render "$D/examples/4x6.json" /tmp/ll-$E.png --dpi 150 && echo "render ok"
$B prn "$D/examples/data-label.json" /tmp/ll-$E.prn --lang tspl && echo "printer data ok"
export DISPLAY=${DISPLAY:-:0}
unset WAYLAND_DISPLAY
export LABEL_STUDIO_CLOUD=/tmp/llcloud-$E
cd "$D/dist/linux/$E" && ./ll-studio > /tmp/ll-gui-$E.log 2>&1 &
PID=$!
sleep 12
WIN=$(xwininfo -root -tree | grep -i "LL Studio" | head -1 | awk '{print $1}')
[ -n "$WIN" ] && import -window "$WIN" "$D/dist/linux/gui-$E.png" && echo "window captured: dist/linux/gui-$E.png"
kill $PID 2>/dev/null
