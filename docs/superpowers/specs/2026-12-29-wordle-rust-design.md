# Infinite Wordle in Rust — Design

## Intent

A browser Wordle clone, in English, playable endlessly: after each finished
game a "New game" button starts a fresh round with a new 5-letter word. Rules
match the original NYT Wordle (5-letter words, 6 guesses, green/yellow/gray
with correct duplicate-letter handling). Built in Rust, compiled to
WebAssembly, served as static files from GitHub Pages — no server, no cost.

Reference look/feel: NYT Wordle (light theme, green/yellow/gray tiles, on-screen
QWERTY keyboard).

## Goals

- Endless play: win or lose, "New game" deals a different word.
- Correct Wordle scoring, including repeated letters.
- Only real words accepted as guesses; guesses must be 5 letters.
- Physical keyboard + on-screen keyboard both work.
- Static site deployed automatically to GitHub Pages on push to `main`.

## Non-goals (v1)

- Hard mode (explicitly deferred by user).
- Stats / streaks (explicitly deferred by user).
- Share grid, accounts, backend, daily schedule, dark mode.
- Persisting an in-progress game across refresh.

## Approaches

1. **Rust + `web-sys` (wasm-bindgen), no UI framework — chosen.**
   Game logic is plain Rust with unit tests; a small wasm-only layer builds
   and updates the DOM and listens for key events. Small bundle, fast build.
2. Leptos/Yew CSR. More idiomatic reactive Rust, but heavier toolchain and
   bundle for one screen. Rejected.
3. Pure JS Wordle. Simplest deploy, but the request is explicitly Rust.
   Rejected.

## Design

- Single crate `wordle-rust` (binary + lib):
  - `src/game.rs` — pure, host-testable logic: `evaluate(guess, answer)`
    returns 5 `Mark`s (`Correct`, `Present`, `Absent`) via two passes
    (greens first, then yellows against unconsumed letters);
    `Game` holds answer, guesses, current input, state
    (`Playing` / `Won` / `Lost`), exposes `type_letter`, `backspace`,
    `submit` and `new_game`.
  - `src/words.rs` — embedded word lists via `include_str!`:
    `answers.txt` (original Wordle answer list) and `guesses.txt`
    (allowed guesses; answers are automatically valid guesses too).
  - `src/lib.rs` — modules, accessible to host tests.
  - `src/main.rs` — `wasm-bindgen` entry (`#[wasm_bindgen(start)]`),
    builds the board and keyboard, handles `keydown` and click events,
    re-renders state.
- `index.html` + `styles.css` (copied into `dist/` by build): NYT-like
  layout — title bar, 6×5 tile grid, on-screen keyboard, message toast,
  "New game" button shown after win/lose.
- Visual feedback: tile colors reveal with a short CSS flip; invalid guess
  shakes the row and shows a toast; win shows "You got it!" style banner;
  lose reveals the answer.
- Word selection: random answer from `answers.txt`, guaranteed different from
  the previous round's answer.
- Build: `wasm-pack build --target web --release`, static files assembled in
  `dist/`.
- CI: GitHub Actions workflow on push to `main` (and manual dispatch):
  install wasm target + wasm-pack, build, upload Pages artifact, deploy via
  `actions/deploy-pages`.

## Constraints / notes

- Word list licensing: uses the widely circulated original Wordle answer and
  allowed-guess lists (English). Swappable later if needed.
- Pages base path: use relative asset paths so the site works under
  `https://<user>.github.io/wordle-rust/`.
