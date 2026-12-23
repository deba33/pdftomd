#!/usr/bin/env sh
# Downloads the PDFium build that matches pdfium-render's `pdfium_8179` feature
# into vendor/pdfium/. Run once after cloning: sh scripts/fetch-pdfium.sh
set -eu
VERSION="8179"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/vendor/pdfium"
URL="https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F${VERSION}/pdfium-win-x64.tgz"
mkdir -p "$DEST"
curl -fsSL "$URL" -o "$DEST/pdfium.tgz"
tar -xzf "$DEST/pdfium.tgz" -C "$DEST"
rm "$DEST/pdfium.tgz"
echo "PDFium chromium/${VERSION} installed in $DEST"
