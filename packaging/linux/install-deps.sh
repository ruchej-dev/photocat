#!/usr/bin/env bash
# Everything the Linux release needs on `ubuntu:24.04`, which is the base image the `Release`
# workflow uses.
#
# Why that base and not the oldest LTS: the floor is set by the prebuilt ONNX Runtime that `ort`
# downloads, and that build refers to `__isoc23_strtol` and `_M_replace_cold` — glibc 2.38 and the
# libstdc++ of GCC 13. Linking it on Ubuntu 22.04 (glibc 2.35, GCC 12) stops with both symbols
# undefined (measured 2026-11-29), so the oldest base that links it at all is Ubuntu 24.04, and its
# glibc 2.39 becomes the floor of the binary: Ubuntu 24.04+, Debian 13+, Linux Mint 22+.
#
# Why libjpeg-turbo from source: the `turbojpeg` crate asks for libjpeg-turbo 3.0 or newer (the
# DCT-scaled decode of the full-screen viewer, ADR 0028), and neither Ubuntu 22.04 (2.1.2) nor
# 24.04 (2.1.5) has it — 3.x comes with the 25.04 generation. The pinned 3.2.1 is linked
# **statically**, so the `.deb` needs no `libturbojpeg` and the binary starts wherever glibc is new
# enough. The Arch package, built by `makepkg` from source, uses the distribution's own `turbojpeg`,
# which is 3.x there.
#
#   bash packaging/linux/install-deps.sh           # as root, in a container
#   SUDO=sudo bash packaging/linux/install-deps.sh # on a normal machine
set -euo pipefail

# The version is pinned and its checksum verified: a release build must not depend on whatever the
# download of the day is.
LJT_VERSION=3.2.1
LJT_SHA256=c27ad72a68da151177929aa969ae773a2da5ac2af9ce946079314fdac8cece7f

SUDO=${SUDO:-}
apt() { $SUDO env DEBIAN_FRONTEND=noninteractive apt-get "$@"; }

apt update
apt install -y --no-install-recommends \
  build-essential pkg-config curl ca-certificates file dpkg-dev cmake nasm man-db \
  desktop-file-utils \
  libasound2-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcb-randr0-dev \
  clang lld

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
curl -fsSL -o "$TMP/libjpeg-turbo.tar.gz" \
  "https://github.com/libjpeg-turbo/libjpeg-turbo/releases/download/$LJT_VERSION/libjpeg-turbo-$LJT_VERSION.tar.gz"
echo "$LJT_SHA256  $TMP/libjpeg-turbo.tar.gz" | sha256sum -c -
tar -xzf "$TMP/libjpeg-turbo.tar.gz" -C "$TMP"
cmake -S "$TMP/libjpeg-turbo-$LJT_VERSION" -B "$TMP/build" \
  -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX=/usr/local \
  -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
  -DENABLE_SHARED=OFF -DENABLE_STATIC=ON -DWITH_JAVA=OFF
cmake --build "$TMP/build" -j"$(nproc)"
$SUDO cmake --install "$TMP/build"
$SUDO ldconfig
echo "libturbojpeg $(pkg-config --modversion libturbojpeg) for the build"
