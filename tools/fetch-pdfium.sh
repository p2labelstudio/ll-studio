#!/usr/bin/env bash
# Fetches PDFium (the PDF engine of Chrome, BSD licence) for opening PDF pages on the
# desktop. pdfium-render 0.8.31 needs build 7123. Usage: tools/fetch-pdfium.sh
set -euo pipefail
cd "$(dirname "$0")/.."
build=7123
for platform in win-x64 linux-x64 mac-x64 mac-arm64; do
  mkdir -p "vendor/pdfium/$platform"
  curl -sSL "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F$build/pdfium-$platform.tgz" | tar -xz -C "vendor/pdfium/$platform"
done
echo "PDFium $build in vendor/pdfium/"
