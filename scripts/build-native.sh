#!/usr/bin/env bash
# Builds the Rust simulation as a native plugin and copies it into Unity.
# Usage: scripts/build-native.sh [--debug]
# Unity keeps native plugins loaded until the editor quits, so restart Unity
# after rebuilding.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
profile=release
cargo_flags=(--release)
if [[ "${1:-}" == "--debug" ]]; then
  profile=debug
  cargo_flags=()
fi

cd "$root"
cargo build -p theomachy-ffi "${cargo_flags[@]}"

case "$(uname -s)" in
  Darwin)
    lib="libtheomachy_ffi.dylib"
    dest="unity/Assets/Plugins/macOS"
    ;;
  Linux)
    lib="libtheomachy_ffi.so"
    dest="unity/Assets/Plugins/x86_64"
    ;;
  MINGW*|MSYS*|CYGWIN*)
    lib="theomachy_ffi.dll"
    dest="unity/Assets/Plugins/x86_64"
    ;;
  *)
    echo "Unsupported OS: $(uname -s)" >&2
    exit 1
    ;;
esac

mkdir -p "$dest"
cp "target/$profile/$lib" "$dest/$lib"
echo "Copied $lib to $dest. Restart Unity if it was open."
