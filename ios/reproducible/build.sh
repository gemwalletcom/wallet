#!/usr/bin/env bash
set -euo pipefail

scripts="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$scripts/../.." && pwd)"
build_root="/Users/Shared/gem-wallet-ios-reproducible/checkout"
output="$root/ios/build/reproducible"
commit="$(git -C "$root" rev-parse --verify "${1:-HEAD}^{commit}")"

mkdir -p -m 700 "$(dirname "$build_root")"
exec 9>>"$build_root.lock"
if ! lockf -s -t 0 9; then
    echo "Another build is running in $build_root. Run this again when it has finished." >&2
    exit 1
fi

echo "Building Gem.app unsigned from $commit with $(xcodebuild -version | tr '\n' ' ')"

rm -rf "$build_root"
mkdir -m 700 "$build_root"
git -C "$root" archive --format=tar "$commit" | tar -xf - -C "$build_root"
git -C "$root" ls-tree -r "$commit" | awk '$2 == "commit" { print $3, $4 }' | while read -r pinned path; do
    git -C "$root/$path" archive --format=tar "$pinned" | tar -xf - -C "$build_root/$path"
done

cd "$build_root/ios"
PATH="$HOME/.cargo/bin:$PATH"
rustup target add aarch64-apple-ios
rustc="$(rustup which rustc)"
rust_sources="$("$rustc" --print sysroot)/lib/rustlib/src/rust"
rust_commit="$("$rustc" -vV | sed -n 's/^commit-hash: //p')"
rust_flags="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/Users/runner/.cargo --remap-path-prefix=$rust_sources=/rustc/$rust_commit"

build() {
    env -i HOME="$HOME" PATH="$PATH" USER="$USER" TMPDIR="${TMPDIR:-/tmp}" LANG=en_US.UTF-8 \
        ${DEVELOPER_DIR:+DEVELOPER_DIR="$DEVELOPER_DIR"} \
        RUSTC_WRAPPER="$scripts/rustc-wrapper.sh" GEM_RUSTC_FLAGS="$rust_flags" \
        XCODE_XCCONFIG_FILE="$root/ios/Release.xcconfig" \
        "$@" 9>&-
}

build just generate-stone release
build just archive-release

rm -rf "$output"
mkdir -p "$output"
cp -R build/DerivedData/Gem.xcarchive/Products/Applications/Gem.app "$output/"
cd "$root"
rm -rf "$build_root"
echo "$output/Gem.app"
