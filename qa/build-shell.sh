#!/bin/bash
# Build the full macOS shell: Rust core (staticlib, whisper+Metal) then the Swift package.
# Toolchain quirks: rustup is user-local; whisper.cpp needs the vendored CMake.
set -euo pipefail
cd "$(dirname "$0")/.."
source ~/.cargo/env
# Match the minimum supported macOS instead of inheriting this build Mac’s OS.
export MACOSX_DEPLOYMENT_TARGET=14.0
export CMAKE="${CMAKE:-$PWD/tools/cmake-local/cmake-3.31.7-macos-universal/CMake.app/Contents/bin/cmake}"
qa/whisper-cache-guard.sh "${CARGO_TARGET_DIR:-target}" "$MACOSX_DEPLOYMENT_TARGET"
cargo build --release -p cadence-ffi --features whisper
# SwiftPM does not track the external staticlib: a fresh libcadence_ffi.a with unchanged
# Swift sources would NOT relink, silently shipping the old core. Force the link step.
BIN=platform-macos/.build/release/cadence
if [[ -f "$BIN" && target/release/libcadence_ffi.a -nt "$BIN" ]]; then
    rm -f "$BIN"
fi
# SwiftPM records the minimum macOS as the SDK version. macOS trusts that number: with 14.0 or
# 26.0 in it, Apple's Translation says its languages are "not installed" even when they are.
SDK="$(xcrun --sdk macosx --show-sdk-version)"
( cd platform-macos && swift build -c release -Xlinker -platform_version -Xlinker macos \
    -Xlinker "$MACOSX_DEPLOYMENT_TARGET" -Xlinker "$SDK" )
otool -l "$BIN" | grep -qE "^ +sdk ${SDK//./\\.}\$" || { echo "$BIN does not record SDK $SDK; translation would fail" >&2; exit 1; }
echo "shell binary: platform-macos/.build/release/cadence"
