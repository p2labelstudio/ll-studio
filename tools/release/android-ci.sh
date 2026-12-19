#!/usr/bin/env bash
# Builds the Android APKs on Linux (GitHub Actions), like mobile/build.ps1 does on Windows:
#   tools/release/android-ci.sh community|official|play
# "play" builds the Google Play bundle (.aab) of the official app instead of APKs.
# Needs ANDROID_HOME with an NDK, Java 17, Rust with the Android targets and cargo-ndk.
# Signing: LL_STUDIO_SIGNING names a signing.properties (storeFile, storePassword, keyAlias,
# keyPassword); without it Gradle signs with the debug key.
# Output: dist/mobile/<edition>/LL-Studio-<abi>.apk, or dist/mobile/play/LL-Studio-play.aab
set -euo pipefail
cd "$(dirname "$0")/../.."
EDITION=${1:-community}
case "$EDITION" in
  community) CONFIG=tools/release/community.env ;;
  official|play) CONFIG=private/config/official.env ;;
  *) echo "Edition: community, official or play" >&2; exit 2 ;;
esac

# The server and update settings built into the app (none for community but updates).
export LL_SYNC_URL="" LL_SYNC_PREVIOUS_URL=""
while IFS='=' read -r key value; do
  case "$key" in LL_*) export "$key=$(echo "$value" | tr -d '\r' | xargs)" ;; esac
done < "$CONFIG"

export ANDROID_NDK_HOME=${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)}}
(cd mobile/core && cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -P 26 -o ../android/app/src/main/jniLibs build --release)

flavor="$(echo "${EDITION:0:1}" | tr a-z A-Z)${EDITION:1}"
out="dist/builds/$EDITION/android/release"
if [ "$EDITION" = play ]; then out="dist/builds/official/android/play"; fi
if [ "${GITHUB_ACTIONS:-}" = true ]; then out="dist/mobile/$EDITION"; fi
mkdir -p "$out"
if [ "$EDITION" = play ]; then
  (cd mobile/android && ./gradlew bundlePlayRelease --console=plain)
  cp mobile/android/app/build/outputs/bundle/playRelease/*.aab "$out/LL-Studio-play.aab"
  ls -l "$out"
  exit 0
fi
(cd mobile/android && ./gradlew "assemble${flavor}Release" --console=plain)

for apk in mobile/android/app/build/outputs/apk/"$EDITION"/release/*.apk; do
  abi=$(basename "$apk" .apk)
  abi=${abi#app-}; abi=${abi#"$EDITION"-}; abi=${abi%-release}
  cp "$apk" "$out/LL-Studio-$abi.apk"
done
ls -l "$out"
