#!/usr/bin/env sh
set -e
# Prefer rustup's toolchain over a system rustc that lacks the wasm target.
if command -v rustup >/dev/null 2>&1; then
  PATH="$(dirname "$(rustup which cargo)"):$HOME/.cargo/bin:$PATH"
  export PATH
fi
wasm-pack build --target web --release --out-dir pkg
rm -rf dist
mkdir -p dist/pkg
cp index.html styles.css favicon.svg favicon-32.png apple-touch-icon.png og.png dist/
cp pkg/wordle_rust.js pkg/wordle_rust_bg.wasm dist/pkg/
