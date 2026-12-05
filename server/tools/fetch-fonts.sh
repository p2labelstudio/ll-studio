#!/bin/sh
# Downloads the font library's fonts (open licences) from the Google Fonts repository
# into sync/fonts, with manifest.tsv listing family, group, file and licence folder.
# Then `node tools/upload-fonts.mjs` puts them on the sync service.
set -e
here=$(cd "$(dirname "$0")/.." && pwd)
out="$here/fonts"
mkdir -p "$out"
cd "$out"
: > manifest.tsv
while IFS='|' read -r fam dir group; do
  [ -z "$fam" ] && continue
  names=""
  for lic in ofl apache ufl; do
    names=$(curl -s "https://api.github.com/repos/google/fonts/contents/$lic/$dir" | grep -oE '"name": "[^"]+\.ttf"' | sed 's/"name": "//;s/"$//')
    [ -n "$names" ] && break
  done
  if [ -z "$names" ]; then echo "missing: $fam" >&2; continue; fi
  # Regular and Bold where the family has separate files, else its upright variable file.
  pick=$(echo "$names" | grep -E -- '-(Regular|Bold)\.ttf$' || true)
  [ -z "$pick" ] && pick=$(echo "$names" | grep -v -i italic | head -1)
  for f in $pick; do
    url_name=$(echo "$f" | sed 's/\[/%5B/g;s/\]/%5D/g')
    [ -s "$f" ] || curl -s -f -L -o "$f" "https://raw.githubusercontent.com/google/fonts/main/$lic/$dir/$url_name"
    printf '%s\t%s\t%s\t%s\n' "$fam" "$group" "$f" "$lic" >> manifest.tsv
  done
  echo "$fam"
done < "$here/tools/fonts.txt"
