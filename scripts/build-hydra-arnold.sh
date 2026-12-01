#!/bin/sh
# Builds Autodesk's Arnold Hydra render delegate (arnold-usd, Apache-2.0)
# against the OpenUSD the Hydra kit's helper uses (Blender's library pack)
# and installs it on the kit's plugin path, so `operandi-hydra list` and
# Operandi's Renderer choice offer Arnold.
#
#   ARNOLD_SDK=~/Developer/Arnold-7.5.4.2-darwin scripts/build-hydra-arnold.sh
#
# Arnold itself is closed source: it is never shipped with Operandi. Each
# user downloads the Arnold SDK from Autodesk (docs/guide/src/rendering/
# hydra.md, "Arnold"). This builds only the plug-in that connects it:
#
#   development/arnold-usd/src     arnold-usd at ARNOLD_USD_TAG (git-ignored)
#   development/arnold-usd/build   its build folder
#   development/hydra/kit/hydra/usd-plugins/hdArnold/       the render delegate
#   development/hydra/kit/hydra/usd-plugins/nodeRegistryArnold/  its shader registry
#
# The plug-ins load libai.dylib from ARNOLD_SDK/bin, where they were built
# (their search path points there), so the SDK must stay in place. Run
# scripts/build-hydra-helper.sh first (it lays out the kit; rerunning it
# removes the Arnold plug-ins: run this again, or let scripts/bundle-dev.sh
# put them back from development/arnold-usd/install).
#
# macOS only for now (Linux and Windows: the same steps, not yet tried).
set -eu
cd "$(dirname "$0")/.."
HERE="$PWD"

[ "$(uname)" = Darwin ] || { echo "build-hydra-arnold.sh: macOS only for now"; exit 1; }
ARNOLD_SDK="${ARNOLD_SDK:-}"
[ -n "$ARNOLD_SDK" ] && [ -f "$ARNOLD_SDK/bin/libai.dylib" ] && [ -f "$ARNOLD_SDK/include/ai.h" ] || {
    echo "Set ARNOLD_SDK to the unpacked Arnold SDK (the folder with bin/libai.dylib and include/ai.h)."
    echo "It's a free download from Autodesk; see docs/guide/src/rendering/hydra.md, \"Arnold\"."
    exit 1
}
ARNOLD_SDK="$(cd "$ARNOLD_SDK" && pwd)"
SDK_VERSION="$(awk '/define AI_VERSION_(ARCH|MAJOR|MINOR)_NUM/{printf "%s.", $3} /define AI_VERSION_FIX/{gsub(/"/, "", $3); print $3}' "$ARNOLD_SDK/include/ai_version.h")"
# arnold-usd tags follow Arnold releases; the newest one for this SDK's
# minor version builds against OpenUSD 26.08 (Arnold-7.5.0.0's doesn't:
# HdRendererPlugin::IsSupported changed).
ARNOLD_USD_TAG="${ARNOLD_USD_TAG:-Arnold-7.5.4.0}"
echo "Arnold SDK $SDK_VERSION, arnold-usd $ARNOLD_USD_TAG"

PLATFORM=macos_$(uname -m | sed 's/x86_64/x64/')
PACK="${OPERANDI_LIBRARY_PACK:-}"
if [ -z "$PACK" ]; then
    for root in "$PWD" "$(cd "$(git rev-parse --git-common-dir)/.." && pwd)"; do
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
KIT="$HERE/development/hydra/kit/hydra"
[ -d "$KIT/usd-plugins" ] || { echo "Build the Hydra kit first: scripts/build-hydra-helper.sh"; exit 1; }

SRC=development/arnold-usd/src
BUILD=development/arnold-usd/build
if [ "$(git -C "$SRC" describe --tags --exact-match 2>/dev/null || true)" != "$ARNOLD_USD_TAG" ]; then
    rm -rf "$SRC" "$BUILD"
    git clone -q --depth 1 --branch "$ARNOLD_USD_TAG" https://github.com/Autodesk/arnold-usd.git "$SRC"
fi

PYTHON_INCLUDE="$(ls -d "$PACK"/python/include/python3* | head -1)"
PYTHON_VERSION="$(basename "$PYTHON_INCLUDE" | sed 's/^python//')"
# Only the render delegate and its shader registry: no schemas (they need
# usdGenSchema), no procedural, no usdImaging adapters, no bundle.
# Blender's oneTBB is newer than arnold-usd's FindTBB understands, so TBB
# is named outright. OpenUSD's headers refer to Python; like libusd_ms,
# the plug-ins leave those symbols to the program that loads them (the
# helper carries the pack's Python), hence dynamic_lookup. Depth comes
# back normalised, as Storm gives it, so the live view can put Operandi's
# grid and handles behind Arnold's surfaces.
cmake -S "$SRC" -B "$BUILD" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DUSD_LOCATION="$PACK/usd" -DUSD_MONOLITHIC_BUILD=ON \
    -DARNOLD_LOCATION="$ARNOLD_SDK" \
    -DTBB_FOUND=ON -DTBB_INCLUDE_DIRS="$PACK/tbb/include" -DTBB_LIBRARIES="$PACK/tbb/lib/libtbb.dylib" \
    -DPython3_INCLUDE_DIR="$PYTHON_INCLUDE" \
    -DPython3_LIBRARY="$PACK/python/lib/libpython$PYTHON_VERSION.a" \
    -DPython3_EXECUTABLE="$PACK/python/bin/python$PYTHON_VERSION" \
    -DBUILD_SCHEMAS=OFF -DBUILD_PROCEDURAL=OFF -DBUILD_USD_IMAGING_PLUGIN=OFF \
    -DBUILD_BUNDLE=OFF -DBUILD_DOCS=OFF -DBUILD_TESTSUITE=OFF -DBUILD_UNIT_TESTS=OFF \
    -DCMAKE_SHARED_LINKER_FLAGS="-undefined dynamic_lookup" \
    -DHYDRA_NORMALIZE_DEPTH=ON \
    -DCMAKE_INSTALL_PREFIX="$HERE/development/arnold-usd/install"
cmake --build "$BUILD"
rm -rf development/arnold-usd/install
cmake --install "$BUILD" >/dev/null

# The installed plug-ins are made ready here, once, so that
# scripts/bundle-dev.sh can copy them into a freshly laid-out kit (which
# build-hydra-helper.sh starts over) without the SDK being named again.
INSTALL=development/arnold-usd/install/plugin
for lib in "$INSTALL"/*Arnold*.dylib; do
    # Find libusd_ms where the helper does, and libai in the user's SDK.
    install_name_tool -add_rpath "$ARNOLD_SDK/bin" "$lib" 2>/dev/null || true
    codesign --force --sign - "$lib" 2>/dev/null || true
done
cp "$SRC/LICENSE.md" "$INSTALL/arnold-usd-LICENSE.md"
for plugin in hdArnold nodeRegistryArnold; do
    rm -rf "$KIT/usd-plugins/$plugin" "$KIT/usd-plugins/$plugin.dylib"
done
cp -R "$INSTALL"/. "$KIT/usd-plugins/"
echo "Installed Arnold's Hydra plug-ins into $KIT/usd-plugins"
