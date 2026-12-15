#!/bin/sh
sysroot=$("$1" --print sysroot)
commit=$("$1" -vV | sed -n 's/^commit-hash: //p')
exec "$@" --remap-path-prefix="${CARGO_HOME:-$HOME/.cargo}=/cargo" --remap-path-prefix="$sysroot/lib/rustlib/src/rust=/rustc/$commit"
