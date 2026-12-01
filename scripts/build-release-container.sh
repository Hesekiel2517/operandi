#!/bin/sh
# Builds the Linux release inside an older Linux (Rocky Linux 8, glibc 2.28)
# with podman, so the AppImage also runs on older distributions. Same output
# as scripts/build-release.sh on Linux. Needs podman (sudo apt install podman).
#
# The container's Cycles build goes in development/cycles-rocky8 and its
# Rust build in target-rocky8, beside the normal ones; the Cycles download
# (development/cycles/src) is shared.
set -eu
cd "$(dirname "$0")/.."
# The image is tagged with its Containerfile's checksum, so checkouts on
# different branches (one with the GPU compilers, one without) never swap
# each other's image under one shared name.
IMAGE="operandi-linux-build:rocky8-$(cksum < scripts/linux-build-container/Containerfile | cut -d' ' -f1)"
podman build -t "$IMAGE" scripts/linux-build-container
OUTPUT="${OPERANDI_RELEASE_OUTPUT:-$HOME/Developer/Operandi-Builds}"
mkdir -p "$OUTPUT" "$HOME/.cache/operandi-container-cargo" "$HOME/.cache/operandi-container-rustup"
# A linked worktree's .git is a file pointing into the main checkout's .git
# folder; mount that folder at the same path so git works in the container.
COMMON=$(cd "$(git rev-parse --git-common-dir)" && pwd)
GIT_MOUNT=
[ "$COMMON" = "$PWD/.git" ] || GIT_MOUNT="-v $COMMON:$COMMON:z"
# The repo is mounted at /src and the output folder at /out. Cargo's
# download cache stays on the host between runs.
# OPERANDI_DEFAULT_UPDATE_CHANNEL (test builds) is passed through when set.
# shellcheck disable=SC2086
podman run --rm \
    -v "$PWD:/src:Z" -v "$OUTPUT:/out:Z" $GIT_MOUNT \
    -v "$HOME/.cache/operandi-container-cargo:/root/.cargo/registry:Z" \
    -v "$HOME/.cache/operandi-container-rustup:/root/.rustup:Z" \
    -w /src \
    -e OPERANDI_CYCLES_OUT=development/cycles-rocky8 \
    -e CARGO_TARGET_DIR=/src/target-rocky8 \
    -e OPERANDI_RELEASE_OUTPUT=/out \
    -e OPERANDI_CYCLES_GPU="${OPERANDI_CYCLES_GPU:-require}" \
    ${OPERANDI_DEFAULT_UPDATE_CHANNEL:+-e OPERANDI_DEFAULT_UPDATE_CHANNEL="$OPERANDI_DEFAULT_UPDATE_CHANNEL"} \
    "$IMAGE" scripts/build-release.sh
