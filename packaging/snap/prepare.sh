#!/bin/sh
# Puts everything snapcraft needs into snap/ (ignored by Git):
#   sh packaging/snap/prepare.sh community dist/linux/community && snapcraft
# The folder holds the built app: ll-studio and libpdfium.so.
set -eu
cd "$(dirname "$0")/../.."
EDITION=$1
BUILT=$2
VERSION=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml | head -1)
if [ "$EDITION" = official ]; then
  NAME=ll-studio TITLE="LL Studio" LICENSE=Proprietary # "proprietary", which snapcraft suggests, is refused by snap pack
  TEXT=""
  # Databases over ODBC.
  EXTRA="      - libodbc2"
else
  NAME=ll-studio-community TITLE="LL Studio Community" LICENSE=AGPL-3.0-only
  TEXT="
  This is the open-source edition. It works on its own or with your own server."
  EXTRA=""
fi
rm -rf snap
APP=snap/local/app
mkdir -p "$APP/share/applications" "$APP/share/icons"
cp "$BUILT/ll-studio" "$BUILT/libpdfium.so" "$APP/"
chmod 755 "$APP/ll-studio"
cp assets/app-icon.png snap/local/icon.png
cp assets/app-icon.png "$APP/share/icons/ll-studio.png"
sed "s/@NAME@/$NAME/; s/^Name=.*/Name=$TITLE/" packaging/snap/ll-studio.desktop > "$APP/share/applications/ll-studio.desktop"
NAME=$NAME TITLE=$TITLE VERSION=$VERSION LICENSE=$LICENSE TEXT=$TEXT EXTRA=$EXTRA awk '
  /^@EDITION_TEXT@$/ { if (ENVIRON["TEXT"] != "") print ENVIRON["TEXT"]; next }
  /^@EXTRA_PACKAGES@$/ { if (ENVIRON["EXTRA"] != "") print ENVIRON["EXTRA"]; next }
  { gsub(/@NAME@/, ENVIRON["NAME"]); gsub(/@TITLE@/, ENVIRON["TITLE"]); gsub(/@VERSION@/, ENVIRON["VERSION"]); gsub(/@LICENSE@/, ENVIRON["LICENSE"]); print }
' packaging/snap/snapcraft.yaml.in > snap/snapcraft.yaml
echo "Ready: snap/snapcraft.yaml ($NAME $VERSION)"
