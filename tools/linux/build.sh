#!/bin/sh
# Builds the Linux desktop app in Docker (works from Windows, macOS or Linux):
#   sh tools/linux/build.sh            community edition  -> dist/builds/community/linux/
#   sh tools/linux/build.sh official   official edition (needs private/) -> dist/builds/official/linux/
# The Cargo cache and target folder live in Docker volumes, so rebuilds are quick.
set -e
cd "$(dirname "$0")/../.."
EDITION=${1:-community}
EXTRA=""
if [ "$EDITION" = official ] && [ -f private/config/linux-packages.txt ]; then
  EXTRA=$(cat private/config/linux-packages.txt)
fi
docker build -q --build-arg EXTRA="$EXTRA" -t "llstudio-linux-build-$EDITION" tools/linux >/dev/null
if [ "$EDITION" = official ]; then
  URL=$(sed -n 's/^LL_SYNC_URL=//p' private/config/official.env)
  PREVIOUS=$(sed -n 's/^LL_SYNC_PREVIOUS_URL=//p' private/config/official.env)
  UPDATES=private/config/official.env
  CRATE=private/desktop
  BIN=ll-studio
else
  URL=""
  PREVIOUS=""
  UPDATES=tools/release/community.env
  CRATE=.
  BIN=label-studio
fi
# Made here, not in the container, so the folder belongs to this user (on a Linux host the
# container would create it as root and copying the PDF engine in below would fail).
OUT="dist/builds/$EDITION/linux"
if [ "$GITHUB_ACTIONS" = "true" ]; then OUT="dist/linux/$EDITION"; fi
mkdir -p "$OUT"
MSYS_NO_PATHCONV=1 docker run --rm \
  -v "$(pwd):/src" \
  -v llstudio-cargo:/usr/local/cargo/registry \
  -v "llstudio-target-$EDITION:/target" \
  -e CARGO_TARGET_DIR=/target -e LL_SYNC_URL="$URL" -e LL_SYNC_PREVIOUS_URL="$PREVIOUS" -e LL_UPDATE_URL="$(sed -n 's/^LL_UPDATE_URL=//p' $UPDATES)" -e LL_UPDATE_KEY="$(sed -n 's/^LL_UPDATE_KEY=//p' $UPDATES)" \
  -w "/src/$CRATE" "llstudio-linux-build-$EDITION" \
  sh -c "cargo build --release --locked --bin $BIN && mkdir -p /src/$OUT && cp /target/release/$BIN /src/$OUT/ll-studio"
# The PDF engine ships next to the app.
[ -f vendor/pdfium/linux-x64/lib/libpdfium.so ] || bash tools/fetch-pdfium.sh
cp vendor/pdfium/linux-x64/lib/libpdfium.so "$OUT/"
echo "Built $OUT/ll-studio"
