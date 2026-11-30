#!/usr/bin/env sh
# Builds a Terrazzo Panel plugin into a Wasm component.
#
#   ./scripts/build-plugin.sh gotify-inbox
#
# Why `wasm32-unknown-unknown` and not `wasm32-wasip1`:
# building for wasip1 links `wasi_snapshot_preview1`, so the resulting component
# imports `wasi:cli/*` and `wasi:filesystem/*`. That is ambient authority the
# sandbox deliberately denies — the host does not provide those imports at all.
# A plugin may only import `terrazzo-works:plugin/{types,host}`.
set -eu

PLUGIN="${1:?usage: build-plugin.sh <plugin-dir-name>}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIR="$ROOT/$PLUGIN"

[ -f "$DIR/plugin.json" ] || { echo "no plugin.json in $DIR" >&2; exit 1; }

cd "$DIR"
echo "==> building $PLUGIN (wasm32-unknown-unknown, release)"
cargo build --release --target wasm32-unknown-unknown

WASM="target/wasm32-unknown-unknown/release/$(echo "$PLUGIN" | tr '-' '_').wasm"
[ -f "$WASM" ] || { echo "expected module at $WASM" >&2; exit 1; }

echo "==> componentizing"
wasm-tools component new "$WASM" -o plugin.wasm
wasm-tools validate plugin.wasm

echo "==> imports of plugin.wasm (must only be terrazzo-works:plugin/*)"
wasm-tools component wit plugin.wasm | sed -n '1,12p'

echo "==> ok: $DIR/plugin.wasm"
