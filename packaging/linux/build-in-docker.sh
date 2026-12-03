#!/usr/bin/env bash
# Build the Linux release the way the `Release` workflow does, on the owner's machine and inside the
# same `ubuntu:24.04` image: the binary and the `.deb` land in `dist/`. Needs docker only.
#
#   bash packaging/linux/build-in-docker.sh
#
# The cargo registry and the target directory live in docker volumes named after the base image
# (`photocat-cargo-24.04`, `photocat-target-24.04`), so a second run reuses what the first one
# compiled, nothing root-owned appears in the working tree, and a build cached against another base
# image can never be picked up (`docker volume rm photocat-target-24.04` starts from scratch).
set -euo pipefail

ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
mkdir -p "$ROOT/dist"

docker run --rm \
  -e VERSION="$VERSION" \
  -e RUSTUP_HOME=/cargo/rustup \
  -e CARGO_HOME=/cargo \
  -e CARGO_TARGET_DIR=/target \
  -v "$ROOT":/src:ro \
  -v "$ROOT/dist":/out \
  -v photocat-cargo-24.04:/cargo \
  -v photocat-target-24.04:/target \
  ubuntu:24.04 \
  bash -euo pipefail -c '
    bash /src/packaging/linux/install-deps.sh
    bash /src/packaging/check.sh
    if ! command -v cargo >/dev/null; then
      curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --profile minimal --default-toolchain stable
    fi
    export PATH=/cargo/bin:$PATH
    cd /src
    cargo build --release --locked
    strip /target/release/photocat
    /target/release/photocat --help >/dev/null
    /target/release/photocat doctor
    bash packaging/linux/make-deb.sh /target/release/photocat "$VERSION" /out
    name="photocat-$VERSION-linux-x86_64"
    rm -rf "/tmp/$name" && mkdir -p "/tmp/$name"
    install -m755 /target/release/photocat "/tmp/$name/photocat"
    cp LICENSE NOTICE packaging/linux/README.txt packaging/photocat.1 "/tmp/$name/"
    tar -czf "/out/$name.tar.gz" -C /tmp "$name"
  '

ls -la "$ROOT/dist"
