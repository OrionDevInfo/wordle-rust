# Wordle

Infinite Wordle in Rust (WebAssembly). Same rules as the original NYT game —
5 letters, 6 guesses, green/yellow/gray with correct duplicate-letter scoring —
but endless: after each game, hit **New game** for a fresh word.

Play: https://oriondevinfo.github.io/wordle-rust/

## Development

Requirements: Rust with the `wasm32-unknown-unknown` target and `wasm-pack`.

```sh
cargo test        # game logic tests (host)
./build.sh        # build static site into dist/
python3 -m http.server -d dist 8080
```

Deploys automatically to GitHub Pages on push to `main`.

## Layout

- `src/game.rs` — evaluation + game state (pure Rust, unit-tested)
- `src/words.rs` — embedded answer/guess word lists (`data/`)
- `src/ui.rs` — wasm DOM/keyboard layer
- `index.html`, `styles.css` — page shell and NYT-style theme
- `docs/superpowers/` — design doc and implementation plan
