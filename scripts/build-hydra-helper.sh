#!/bin/sh
# Builds operandi-hydra, the Hydra renderer kit's helper (kits/hydra), and
# lays the kit out in development/hydra/kit/hydra, ready to run, test or
# bundle into the app.
#
#   scripts/build-hydra-helper.sh
#
# OpenUSD comes prebuilt from Blender's library pack, the same download
# scripts/build-cycles.sh makes (development/cycles/src/lib/<platform>).
# A worktree without its own download uses the main checkout's.
# OPERANDI_LIBRARY_PACK=<folder> points somewhere else. The helper shares
# the OpenUSD libraries scripts/build-usd.sh gathers (development/usd/
# install/lib), which this builds once when they're missing.
#
# The kit folder holds:
#   bin/macos-aarch64/operandi-hydra   the helper
#   usd-plugins/                       Storm's and Hio's plugin descriptions
#   materialx/libraries/               MaterialX's standard library
#   lib -> development/usd/install/lib (a link: the app bundle uses its own
#                                       Frameworks copy instead)
#
# macOS only for now (Windows and Linux come with Hydra step H5).
set -eu
cd "$(dirname "$0")/.."
HERE="$PWD"
case "$(uname)" in
    Darwin) PLATFORM=macos_$(uname -m | sed 's/x86_64/x64/') ;;
    *) echo "build-hydra-helper.sh supports macOS for now"; exit 1 ;;
esac
KIT_PLATFORM=macos-$(uname -m | sed 's/arm64/aarch64/')

PACK="${OPERANDI_LIBRARY_PACK:-}"
if [ -z "$PACK" ]; then
    for root in "$HERE" "$(cd "$(git rev-parse --git-common-dir)/.." && pwd)"; do
        if [ -d "$root/development/cycles/src/lib/$PLATFORM/usd" ]; then
            PACK="$root/development/cycles/src/lib/$PLATFORM"
            break
        fi
    done
fi
[ -n "$PACK" ] && [ -d "$PACK/usd" ] || {
    echo "Blender's library pack wasn't found: run scripts/build-cycles.sh once, or set OPERANDI_LIBRARY_PACK"
    exit 1
}
[ -f development/usd/install/lib/libusd_ms.dylib ] || scripts/build-usd.sh

ROOT="$HERE/development/hydra"
BUILD="$ROOT/build"
KIT="$ROOT/kit/hydra"
GENERATOR=""
command -v ninja >/dev/null 2>&1 && GENERATOR="-G Ninja"
# shellcheck disable=SC2086
cmake -S kits/hydra/helper -B "$BUILD" $GENERATOR \
    -DCMAKE_BUILD_TYPE=Release \
    -DLIBRARY_PACK="$PACK"
cmake --build "$BUILD" --config Release --target operandi-hydra

rm -rf "$KIT"
mkdir -p "$KIT/bin/$KIT_PLATFORM" "$KIT/materialx"
cp "$BUILD/operandi-hydra" "$KIT/bin/$KIT_PLATFORM/operandi-hydra"
# The build folder's search paths point into the pack; the kit's own say
# "the app's Frameworks" or "lib/ beside bin/".
for rpath in $(otool -l "$KIT/bin/$KIT_PLATFORM/operandi-hydra" | awk '/LC_RPATH/{getline; getline; print $2}'); do
    install_name_tool -delete_rpath "$rpath" "$KIT/bin/$KIT_PLATFORM/operandi-hydra" 2>/dev/null || true
done
install_name_tool -add_rpath "@executable_path/../../../../../Frameworks" "$KIT/bin/$KIT_PLATFORM/operandi-hydra"
install_name_tool -add_rpath "@executable_path/../../lib" "$KIT/bin/$KIT_PLATFORM/operandi-hydra"
strip -x "$KIT/bin/$KIT_PLATFORM/operandi-hydra"
codesign --force --sign - "$KIT/bin/$KIT_PLATFORM/operandi-hydra" 2>/dev/null || true
cp -R "$PACK/usd/plugin/usd" "$KIT/usd-plugins"
cp -R "$PACK/materialx/libraries" "$KIT/materialx/libraries"
ln -s "$HERE/development/usd/install/lib" "$KIT/lib"
[ -f kits/hydra/kit.toml ] && cp kits/hydra/kit.toml "$KIT/kit.toml"
cp kits/hydra/LICENSE "$KIT/LICENSE"
echo "Built $KIT"
