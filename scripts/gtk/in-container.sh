#!/bin/sh
# Run a command in the container that has what the GTK interface needs
# to build and to be tested, so none of it has to be installed on the
# machine: the GTK and libadwaita headers, and a compositor that draws
# to no screen. For example:
#   scripts/gtk/in-container.sh cargo clippy --no-default-features --features gtk --all-targets
#   scripts/gtk/in-container.sh scripts/gtk/test.sh
#
# The image is built on first use. The checkout is mounted at its own
# path, the host's Rust toolchain read-only, and cargo's download cache
# so crates are fetched once. Nothing is installed on the host.
#
# GTK_BASE picks the distribution, and so which GTK:
#   GTK_BASE=docker.io/library/ubuntu:24.04 scripts/gtk/in-container.sh ...
# is the oldest release Keyloom is packaged for (GTK 4.14, libadwaita
# 1.5). The default is Debian unstable, the newest.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
toolchain=$(rustc --print sysroot)

# Each distribution has its own image and its own target directory:
# their builds do not mix, nor with the host's.
base=${GTK_BASE:-docker.io/library/debian:sid}
tag=$(printf %s "$base" | sed 's|.*/||; s|[^A-Za-z0-9]|-|g')
image=keyloom-gtk-$tag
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
    --env "CARGO_TARGET_DIR=$repo/target/gtk/$tag" \
    --env PATH=/opt/rust/bin:/usr/local/bin:/usr/bin:/bin \
    --tmpfs /run/keyloom:mode=0700 \
    --env XDG_RUNTIME_DIR=/run/keyloom \
    --workdir "$repo" \
    "$image" "$@"
