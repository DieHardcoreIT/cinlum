#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
: "${RUSTUP_TOOLCHAIN:=1.100.1}"
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal \
  --target aarch64-linux-android --target x86_64-linux-android

# Hosted runners install the SDK without always adding sdkmanager to PATH.
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/usr/local/lib/android/sdk}}"
sdkmanager_bin="$(command -v sdkmanager || true)"
if [[ -z "$sdkmanager_bin" ]]; then
  sdkmanager_bin="$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager"
fi
[[ -x "$sdkmanager_bin" ]] || { echo "Android sdkmanager is missing under $ANDROID_HOME" >&2; exit 1; }
"$sdkmanager_bin" --sdk_root="$ANDROID_HOME" \
  "platforms;android-36" "build-tools;36.0.0" "ndk;28.2.13676358"

if [[ -n "${GITHUB_ENV:-}" ]]; then
  printf 'ANDROID_HOME=%s\nANDROID_SDK_ROOT=%s\nANDROID_NDK_HOME=%s/ndk/28.2.13676358\n' \
    "$ANDROID_HOME" "$ANDROID_HOME" "$ANDROID_HOME" >> "$GITHUB_ENV"
fi
if [[ -n "${GITHUB_PATH:-}" ]]; then
  printf '%s\n' "$(dirname "$sdkmanager_bin")" "$ANDROID_HOME/platform-tools" "$ANDROID_HOME/emulator" >> "$GITHUB_PATH"
fi
