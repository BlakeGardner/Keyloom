#!/bin/sh
# Run a command for the spike inside its podman container, e.g.
#   ./in-container.sh cargo build
#   ./in-container.sh cargo test
# The image is built on first use. The Keyloom checkout is mounted at
# its own path (the spike compiles files from ../../src), the host's
# Rust toolchain read-only, and cargo's download cache so crates are
# fetched once. Nothing is installed on the host.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
toolchain=$(rustc --print sysroot)

# The distribution to build on, and so which GTK. Each has its own
# image and its own target directory: their builds do not mix.
base=${SPIKE_BASE:-docker.io/library/debian:sid}
tag=$(printf %s "$base" | sed 's|.*/||; s|[^A-Za-z0-9]|-|g')
image=keyloom-gtk-spike-$tag
case $base in
    *ubuntu:24.04) fonts=fonts-cantarell ;;
    *) fonts=fonts-adwaita ;;
esac

# Cached after the first build; rebuilt when the Containerfile changes.
podman build --quiet --tag "$image" \
    --build-arg "BASE=$base" --build-arg "FONTS=$fonts" \
    --file "$here/Containerfile" "$here" >/dev/null

mkdir -p "${CARGO_HOME:-$HOME/.cargo}/registry"
exec podman run --rm \
    --volume "$repo:$repo" \
    --volume "$toolchain:/opt/rust:ro" \
    --volume "${CARGO_HOME:-$HOME/.cargo}/registry:/cargo/registry" \
    --env CARGO_HOME=/cargo \
    --env "CARGO_TARGET_DIR=$here/target/$tag" \
    --env PATH=/opt/rust/bin:/usr/local/bin:/usr/bin:/bin \
    --tmpfs /run/spike:mode=0700 \
    --env XDG_RUNTIME_DIR=/run/spike \
    --workdir "$here" \
    "$image" "$@"
