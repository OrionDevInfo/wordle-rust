# Infinite Wordle Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An endless English Wordle clone in Rust/WASM, matching NYT rules (5 letters, 6 guesses, green/yellow/gray with duplicate-letter correctness), deployed statically to GitHub Pages.

**Architecture:** One crate. Pure Rust game logic in `src/game.rs` + word data in `src/words.rs` (unit-tested on host). A wasm-only `src/ui.rs` layer (gated `cfg(target_arch = "wasm32")`) drives an `index.html` DOM with `web-sys`. `wasm-pack --target web` builds `dist/`, deployed by GitHub Actions.

**Tech Stack:** Rust 2021, `wasm-bindgen`, `web-sys`, `js-sys`, `wasm-pack`, GitHub Actions Pages deploy.

**Spec:** `docs/superpowers/specs/2026-12-29-wordle-rust-design.md`

## Global Constraints

- 5-letter words, 6 guesses per game, English lowercase a–z only.
- Marks: `Correct` (green), `Present` (yellow), `Absent` (gray). Two-pass duplicate handling: exact matches first, then remaining letters counted.
- Guesses validated against `data/allowed-guesses.txt`; answers from `data/answers.txt` (answers also valid guesses).
- After win/lose, "New game" starts a fresh round with a different answer.
- No hard mode, no stats, no persistence, no backend.
- Site must work under `https://oriondevinfo.github.io/wordle-rust/` → use relative asset URLs.
- Word data: original Wordle lists already fetched at `/tmp/wordle-lists/` (2315 answers, 10657 allowed guesses) — copy into `data/`.

## Review Focus

- Non-word / wrong-length / lowercase-non-ASCII or pasted input must not crash or be accepted.
- Typing/backspace/Enter while a game is Won or Lost, or after 6 guesses, must be ignored (no overflow row).
- Repeated letters: `llama`/`hello`/`abbey`-style cases score per the two-pass rule; e.g. answer `crate`, guess `eerie` → yellow count limited to one `e`.
- On-screen keyboard key state must combine marks correctly: Correct beats Present beats Absent; keys reset on new game.
- "New game" must never repeat the immediately previous answer.

---

### Task 1: Crate, word data, `evaluate`

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `data/answers.txt`, `data/allowed-guesses.txt`, `src/lib.rs`, `src/words.rs`, `src/game.rs`

**Interfaces:**
- Produces: `words::answers() -> &'static [&'static str]`, `words::is_valid_guess(&str) -> bool`;
  `game::Mark { Correct, Present, Absent }` (derives Debug, Clone, Copy, PartialEq, Eq);
  `game::evaluate(&str, &str) -> [Mark; 5]`.

- [ ] Copy lists to `data/answers.txt`, `data/allowed-guesses.txt`; create `Cargo.toml` (lib `crate-type = ["cdylib","rlib"]`; wasm deps only under `[target.'cfg(target_arch = "wasm32")'.dependencies]`: `wasm-bindgen`, `web-sys` features `["Document","Window","Element","HtmlElement","HtmlCollection","KeyboardEvent","Event","console"]`, `js-sys`); `.gitignore` (`/target`, `/dist`, `/pkg`).
- [ ] Test `evaluate`: exact (`crate`/`crate` → all Correct), no match (`zzzzz`/`crate` → all Absent — actually use `mummy`/`crate`), duplicates: `eerie` vs `crate` → `[Absent, Absent, Correct, Absent, Present]`? compute expected properly: answer `crate` letters c,r,a,t,e; guess e,e,r,i,e: pos2 r→Present, pos4 e→Correct, pos0 e→ no e left→Absent, pos1 e→Absent, pos3 i→Absent. Also `abbey` vs `kayak`: a(Present),b Absent,b Absent,e Absent,y Absent.
- [ ] Run `cargo test` (fails: missing items), implement `evaluate` (two-pass), `words` (`OnceLock<Vec<&'static str>>`), verify pass.
- [ ] Test `words`: answers non-empty, all length 5 lowercase ascii; `is_valid_guess` true for answer and an allowed guess, false for `zzzzz`/`abc`.
- [ ] Commit `feat: add word data and guess evaluation`.

### Task 2: `Game` state machine

**Files:** `src/game.rs`, `src/lib.rs`

**Interfaces:**
- Produces: `Status { Playing, Won, Lost }`; `SubmitError { NotEnough, NotAWord }`;
  `Game::new(answer: impl Into<String>) -> Self`, `.answer() -> &str`, `.guesses() -> &[(String, [Mark; 5])]`,
  `.input() -> &str`, `.status() -> Status`, `.type_letter(char)`, `.backspace()`, `.submit() -> Result<(), SubmitError>`, `.new_game(answer: impl Into<String>)`.
  `type_letter` ignores non-ASCII-alphabetic, lowercases, ignores when input len is 5 or not Playing. `backspace` pops one char. `submit`: validates length then dictionary; pushes `(guess, evaluate)`, clears input; sets `Won` on all-Correct, else `Lost` when 6 guesses used.

- [ ] Tests: rejects short guess (`NotEnough`) and non-word (`NotAWord`) without consuming a row; valid guess records row & marks; typing 6 letters caps at 5; non-letter ignored; win after correct guess; lose after 6 wrong valid guesses (e.g. answer `crate`, guess `slump` ×6 → Lost, further submit is Err/ignored and rows stay 6); `new_game` resets rows/input/status.
- [ ] Implement, `cargo test` passes.
- [ ] Commit `feat: add game state machine`.

### Task 3: Web UI (wasm) + local build

**Files:** Create `src/ui.rs` (wired from `src/lib.rs` under `cfg(target_arch = "wasm32")`), `index.html`, `styles.css`, `build.sh` (copies `index.html`, `styles.css`, `pkg/*` → `dist/`).

- [ ] `src/ui.rs`: `#[wasm_bindgen(start)] pub fn start()` builds from `index.html` skeleton: `#board` (6 rows × 5 tiles), `#keyboard` (rows `qwertyuiop`, `asdfghjkl`, `↵ zxcvbnm ⌫`), `#toast`, `#new-game` button (hidden while Playing).
  - `Rc<RefCell<Game>>`; event listeners: `window keydown` (letters, Backspace, Enter), click on keyboard buttons via data-key, click on New game.
  - Render after each action: row tiles text + classes `correct/present/absent` (CSS flip animation via class `reveal`); current row shows input letters; keyboard keys get best mark class; toast messages: "Not enough letters", "Not in word list"; end state: toast "You got it!" / "The word was CRATE" and show New game button.
  - Random answer with `js_sys::Math::random()`, new game re-rolls until ≠ previous answer.
  - Prevent default on Backspace/Enter where relevant to avoid page scroll/navigation.
- [ ] `index.html`: relative paths `./pkg/wordle_rust.js`, styles.css; title "Wordle"; NYT-like clean light layout (header border, centered grid, keyboard, dark text, green #6aaa64, yellow #c9b458, gray #787c7e, light gray empty tile border #d3d6da).
- [ ] Install tools: `rustup target add wasm32-unknown-unknown`; `cargo install wasm-pack` (or brew). Build via `wasm-pack build --target web --release --out-dir pkg` + `build.sh` → `dist/`.
- [ ] Serve `dist/` locally (`python3 -m http.server -d dist 8080`) and verify page loads, typing works, win/lose/new game works (curl for assets + browser check if available).
- [ ] Commit `feat: add web UI`.

### Task 4: CI deploy + README

**Files:** `.github/workflows/deploy.yml`, `README.md`

- [ ] Workflow: on push to `main` + `workflow_dispatch`; permissions `contents: read, pages: write, id-token: write`; concurrency group `pages`; steps: checkout, `dtolnay/rust-toolchain@stable` with `targets: wasm32-unknown-unknown`, `taiki-e/install-action@wasm-pack`, `wasm-pack build --target web --release --out-dir pkg`, copy static into `dist/` (upload-pages-artifact path `dist`), `actions/deploy-pages@v4`. Set base path irrelevant due to relative URLs.
- [ ] Enable Pages with GitHub Actions source: `gh api -X POST repos/OrionDevInfo/wordle-rust/pages -f build_type=workflow` (or PUT if exists).
- [ ] Push `main`; watch run with `gh run watch`; verify `https://oriondevinfo.github.io/wordle-rust/` returns 200 and WASM/JS assets load.
- [ ] README: what it is, rules, dev/build commands, live URL.
- [ ] Commit and push; verify deployed URL.
