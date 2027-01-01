# Wordle

Infinite Wordle in Rust (WebAssembly). Same rules as the original NYT game —
6 guesses, green/yellow/gray with correct duplicate-letter scoring — but
endless: after each game, hit **New game** for a fresh word. Pick 5-, 6- or
7-letter words from the selector in the header; toggle "Words left" to see how
many answers fit your clues.

Modes: **Endless** (with an optional hint timer that disables one unneeded,
untried letter every 30s or 1/2/3/5 min), **Daily** (a 5-, 6- and 7-letter word
per local day, same for every player, each saved separately for the day) and
**Timed** (1/2/3/5-minute limit that starts with your first guess; running out
loses). A WordReference EN→FR link appears after each game. Streaks, averages
and bests are kept per length and mode (daily history is stored in the browser).

**Hard mode** can be toggled in any mode: revealed greens are locked in place,
yellows must be reused and grays are blocked as you type. It can be switched on
mid-game only if your earlier guesses already respected the clues, and can't be
switched off until the game ends. **Dark mode** defaults to on before 8am and
after 5pm and can always be toggled (choice remembered).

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
- `src/words.rs` — embedded 5/6/7-letter answer and guess word lists (`data/`)
- `src/ui.rs` — wasm DOM/keyboard layer
- `index.html`, `styles.css` — page shell and NYT-style theme
- `docs/superpowers/` — design doc and implementation plan
