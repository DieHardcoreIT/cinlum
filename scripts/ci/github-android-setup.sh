#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
: "${RUSTUP_TOOLCHAIN:=1.100.1}"
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal \
  --target aarch64-linux-android --target x86_64-linux-android

# The GitHub Android SDK already accepts its licenses. New SDK packages remain explicit.
sdkmanager "platforms;android-36" "build-tools;36.0.0" "ndk;28.2.13676358"
