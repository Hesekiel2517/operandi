#!/bin/sh
# Packs the zip Operandi installs with `operandi.kit.install path:{<zip>}`:
#
#   ./package.sh [output folder]      (default: dist/)
#
# Writes <id>-<version>.zip with the kit at its top. The kit is pure
# Python, so one zip serves every platform. Needs no Operandi checkout; it
# packs the same way as Operandi's scripts/package-kit.sh.
set -eu
KIT=$(cd "$(dirname "$0")" && pwd)
OUT=${1:-$KIT/dist}
field() {
    sed -n "s/^$1 *= *\"\(.*\)\"/\1/p" "$KIT/kit.toml" | head -n 1
}
ID=$(field id)
VERSION=$(field version)
[ -n "$ID" ] && [ -n "$VERSION" ] || { echo "kit.toml needs id and version" >&2; exit 1; }
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
ZIP="$OUT/$ID-$VERSION.zip"
rm -f "$ZIP"
# The kit's own files: no dot files, no build output, no tests, no caches.
(cd "$KIT" && zip -q -r -X "$ZIP" . \
    -x '.*' -x '*/.*' -x 'dist/*' -x 'tests/*' -x 'package.sh' -x '*/__pycache__/*')
echo "Packed $ZIP"
