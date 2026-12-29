#!/usr/bin/env bash
set -euo pipefail

channel="${1:?usage: build.sh <channel>}"
variant="${channel^}Release"

case "$channel" in
    google) gradle_arguments=(":app:bundle$variant") ;;
    *) gradle_arguments=(-PuseLegacyPackaging=true ":app:assemble$variant") ;;
esac

source "$HOME/.cargo/env"

export BUILD_MODE=release
export ANDROID_NDK_HOME="${NDK_PATH:?NDK_PATH must point to the Android NDK}"
export CARGO_NET_GIT_FETCH_WITH_CLI=true

touch local.properties

rm -rf "$HOME/.gradle/caches/transforms-"*
"${GRADLE_COMMAND:-gradle}" --no-daemon --console plain -Pchannel="$channel" "${gradle_arguments[@]}"
