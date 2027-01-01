#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# Adapted from DisplayCaps v1.0.0 scripts/build-portable.sh: the bundle's crates and the three
# libraries' system dependencies.
# Release build for packaging: the `icecaps` CLI and libicecaps.so.1 built in an Ubuntu 24.04
# container (glibc 2.39), so they run in the freedesktop 24.08 Flatpak runtime and in core24 snaps.
# Also collects the Ubuntu libraries a core24 snap must stage, and the files they read at run time
# (snap-data/, as in AudioCaps' build-portable.sh). Output: target/portable/.
# ICECAPS_VERSION, when set, names the build (a preview: .github/workflows/preview.yml). Paths inside
# the container are /src and /cargo, so no host or runner path reaches the binaries.
# Lab guest (or the preview workflow's runner):
#   icesuite lab run 'bash scripts/build-portable.sh'
set -euo pipefail
cd "$(dirname "$0")"
img=docker.io/library/ubuntu:24.04
toolchain="$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)"
cache="$HOME/.cache/icecaps-portable"
mkdir -p target/portable "$cache/cargo" "$cache/rustup"
# Host networking: the guest's rootless podman network stalls on apt.
podman run --rm --network=host --userns=keep-id -u 0 \
  -v "$PWD:/src:Z" -v "$cache/cargo:/cargo:Z" -v "$cache/rustup:/rustup:Z" \
  -e CARGO_HOME=/cargo -e RUSTUP_HOME=/rustup -e CARGO_TARGET_DIR=/src/target/portable/build \
  -e CARGO_PROFILE_RELEASE_STRIP=none -e CARGO_PROFILE_RELEASE_DEBUG=1 -e TOOLCHAIN="$toolchain" -e HOST_UID="$(id -u)" -e HOST_GID="$(id -g)" \
  ${ICECAPS_VERSION:+-e ICECAPS_VERSION="$ICECAPS_VERSION"} ${ICECAPS_SYSLIBS:+-e ICECAPS_SYSLIBS="$ICECAPS_SYSLIBS"} \
  "$img" bash -euo pipefail -c '
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq --no-install-recommends ca-certificates curl git build-essential pkg-config \
      clang libclang-dev libasound2-dev libpipewire-0.3-dev libspa-0.2-dev libpulse-dev \
      libjack-jackd2-dev libdbus-1-dev libdrm-dev libwayland-dev libxcb1-dev libxcb-randr0-dev libudev-dev \
      libpipewire-0.3-modules libspa-0.2-modules libasound2-data >/dev/null
    if [ ! -x /cargo/bin/cargo ]; then
      curl -sSf https://sh.rustup.rs | sh -s -- -y -q --no-modify-path --profile minimal --default-toolchain "$TOOLCHAIN"
    fi
    export PATH=/cargo/bin:$PATH
    cd /src
    cat > /tmp/asan-cc <<X
#!/bin/bash
case "\$*" in *syslibs*.c*|*stand-ins.S*) exec cc "\$@" ;; *libicecaps*.so*) exec cc -fsanitize=address "\$@" ;; *) exec cc "\$@" ;; esac
X
    chmod +x /tmp/asan-cc
    export ICECAPS_CC=/tmp/asan-cc RUSTC_BOOTSTRAP=1 RUSTFLAGS=-Zsanitizer=address CARGO_TARGET_DIR=/src/target/portable/build-asan
    cargo build -q --release --locked --target x86_64-unknown-linux-gnu -p icecaps-ffi
    cp $CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/libicecaps.so /src/target/portable/libicecaps.so.1
    chown -R "$HOST_UID:$HOST_GID" /src/target/portable; exit 0
    out=/src/target/portable
    cp "$CARGO_TARGET_DIR/release/icecaps" "$out/"
    cp "$CARGO_TARGET_DIR/release/libicecaps.so" "$out/libicecaps.so.1"
    cp include/icecaps.h include/audiocaps.h include/displaycaps.h include/inputcaps.h "$out/"
    readelf -d "$out/libicecaps.so.1" | sed -n "s/.*SONAME.*\[\(.*\)\]/\1/p" > "$out/soname.txt"
    # IceCaps opens four libraries itself instead of linking them, so ldd has to be asked about them too.
    opened="$(sed -n "s/^ *\[LIB_.*\] = \"\(.*\)\",$/\/usr\/lib\/x86_64-linux-gnu\/\1/p" crates/icecaps-ffi/syslibs/syslibs.c)"
    [ "$(echo "$opened" | wc -l)" = 4 ]
    { echo "$opened" | sed "s/^/opened => /"; ldd "$out/icecaps" "$out/libicecaps.so.1" $opened; } | awk "/=> \\//{print \$3}" | sed "s/^\/lib\//\/usr\/lib\//" | sort -u > "$out/needed-libs.txt"
    objdump -T "$out/icecaps" "$out/libicecaps.so.1" | grep -o "GLIBC_[0-9.]*" | sort -uV | tail -1 > "$out/glibc.txt"
    rm -rf "$out/ubuntu-libs"; mkdir -p "$out/ubuntu-libs"
    xargs -a "$out/needed-libs.txt" cp -L -t "$out/ubuntu-libs/"
    # Without these PipeWire cannot even start its loop inside a core24 snap, and ALSA has no configuration.
    # (The freedesktop Flatpak runtime ships them all.)
    rm -rf "$out/snap-data"; d="$out/snap-data"
    mkdir -p "$d/usr/lib/x86_64-linux-gnu/spa-0.2" "$d/usr/share/pipewire"
    cp -a /usr/lib/x86_64-linux-gnu/pipewire-0.3 "$d/usr/lib/x86_64-linux-gnu/"
    cp -a /usr/lib/x86_64-linux-gnu/spa-0.2/support "$d/usr/lib/x86_64-linux-gnu/spa-0.2/"
    # client.conf ships in pipewire-bin (with the tools); take only the file.
    (cd /tmp && apt-get download -qq pipewire-bin && dpkg-deb -x pipewire-bin_*.deb pw)
    cp -a /tmp/pw/usr/share/pipewire/client.conf "$d/usr/share/pipewire/"
    cp -a /usr/share/alsa "$d/usr/share/"
    chown -R "$HOST_UID:$HOST_GID" "$out"
  '
echo "portable: $(ls target/portable | tr '\n' ' '); soname $(cat target/portable/soname.txt); needs $(cat target/portable/glibc.txt)"
