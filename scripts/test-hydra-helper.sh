#!/bin/sh
# Smoke test for the Hydra kit's helper (scripts/build-hydra-helper.sh
# first): renders kits/hydra/helper/tests/cube.usda with Storm to EXR and
# PNG and checks the pictures aren't blank and the cube is red.
#
#   scripts/test-hydra-helper.sh
set -eu
cd "$(dirname "$0")/.."
EXE=""
case "$(uname)" in
    Darwin) KIT_PLATFORM=macos-$(uname -m | sed 's/arm64/aarch64/') ;;
    MINGW* | MSYS* | CYGWIN*) KIT_PLATFORM=windows-x86_64; EXE=.exe ;;
    *) KIT_PLATFORM=$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m) ;;
esac
HELPER=development/hydra/kit/hydra/bin/$KIT_PLATFORM/operandi-hydra$EXE
[ -x "$HELPER" ] || { echo "Build the helper first: scripts/build-hydra-helper.sh"; exit 1; }
OUT="${TMPDIR:-/tmp}/operandi-hydra-smoke-$$"
mkdir -p "$OUT"
trap 'rm -rf "$OUT"' EXIT

for ext in exr png; do
    "$HELPER" usd kits/hydra/helper/tests/cube.usda "$OUT/cube.$ext" --width 160 --height 120
    stats=$("$HELPER" stats "$OUT/cube.$ext")
    echo "cube.$ext: $stats"
    # size W H covered F mean R G B centre R G B A
    echo "$stats" | awk -v ext="$ext" '{
        if ($2 != 160 || $3 != 120) { print ext ": wrong size"; exit 1 }
        if ($5 < 0.3) { print ext ": almost nothing drawn"; exit 1 }
        if ($6 + $7 + $8 < 0.03) { print ext ": the picture is black"; exit 1 }
        if (!($10 > $11 * 2 && $10 > 0.05)) { print ext ": the cube in the middle isn'"'"'t red"; exit 1 }
    }'
done
echo "Hydra helper smoke test passed"
