#!/usr/bin/env bash
set -euxo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

source "$script_dir/versions.sh"
toolchain_file="$script_dir/../../rust-toolchain.toml"
rust_version="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$toolchain_file")"
rust_components="$(sed -n 's/^components = \[\(.*\)\]$/\1/p' "$toolchain_file" | tr -d '" ')"

if ! command -v rustup >/dev/null 2>&1; then
    curl -sfL "$RUSTUP_URL" -o /tmp/rustup-init
    echo "$RUSTUP_SHA256  /tmp/rustup-init" | sha256sum -c -
    chmod +x /tmp/rustup-init
    /tmp/rustup-init -y --profile minimal --default-toolchain none
    rm /tmp/rustup-init
fi

source "$HOME/.cargo/env"
rustup toolchain install "$rust_version" --profile minimal --component "$rust_components"
rustup default "$rust_version"
rustup target add \
  aarch64-linux-android \
  armv7-linux-androideabi

cargo install --locked "cargo-ndk@$CARGO_NDK_VERSION"
