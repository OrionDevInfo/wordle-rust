use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Event, HtmlElement, KeyboardEvent, Storage};

use crate::game::{
    daily_session, parse_history, possible_count, upsert_history, Game, Mark, Session, Status,
    SubmitError,
};
use crate::words;

const ROWS: usize = 6;
const MAX_COLS: usize = 7;
const HINT_CYCLE: [u32; 5] = [30, 60, 120, 180, 300]; // seconds
const LIMIT_CYCLE: [u32; 4] = [1, 2, 3, 5];
const DAILY_GAME_KEY_PREFIX: &str = "wordle-daily-game-v2-";
const DAILY_HISTORY_KEY_PREFIX: &str = "wordle-daily-history-v2-";
const LEGACY_DAILY_GAME_KEY: &str = "wordle-daily-game-v1";
const LEGACY_DAILY_HISTORY_KEY: &str = "wordle-daily-history-v1";
const THEME_KEY: &str = "wordle-theme-v1";
const MEANING_URL: &str = "https://www.wordreference.com/enfr/";

#[derive(Clone, Copy, PartialEq, Eq)]
enum PlayMode {
    Endless,
    Daily,
    Timed,
}

impl PlayMode {
    fn key(self) -> &'static str {
        match self {
            PlayMode::Endless => "endless",
            PlayMode::Daily => "daily",
            PlayMode::Timed => "timed",
        }
    }

    fn from_key(s: &str) -> Option<Self> {
        match s {
            "endless" => Some(PlayMode::Endless),
            "daily" => Some(PlayMode::Daily),
            "timed" => Some(PlayMode::Timed),
            _ => None,
        }
    }
}

fn bucket_key(mode: PlayMode, word_len: usize) -> String {
    format!("{}-{word_len}", mode.key())
}

struct App {
    game: Game,
    word_len: usize,
    mode: PlayMode,
    board: HtmlElement,
    tiles: Vec<HtmlElement>,
    rows: Vec<HtmlElement>,
    keys: HashMap<char, HtmlElement>,
    play_buttons: Vec<(PlayMode, HtmlElement)>,
    len_buttons: Vec<(usize, HtmlElement)>,
    len_group: HtmlElement,
    toast: HtmlElement,
    end_actions: HtmlElement,
    new_game_btn: HtmlElement,
    daily_done: HtmlElement,
    meaning: HtmlElement,
    streak_el: HtmlElement,
    possible_btn: HtmlElement,
    hints_btn: HtmlElement,
    limit_btn: HtmlElement,
    clock_el: HtmlElement,
    hard_btn: HtmlElement,
    theme_btn: HtmlElement,
    buckets: HashMap<String, Session>,
    hint_secs: Option<u32>,
    timed_minutes: u32,
    hard_pref: bool,
    dark: bool,
    daily_date: String,
    daily_histories: HashMap<usize, String>,
    storage: Option<Storage>,
    possible_visible: bool,
    round_start_ms: f64,
    timed_started: bool,
    hints_given: u32,
    last_row: Option<usize>,
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn today_string() -> String {
    let d = js_sys::Date::new_0();
    format!("{:04}-{:02}-{:02}", d.get_full_year(), d.get_month() + 1, d.get_date())
}

fn div(document: &Document, class: &str) -> Result<HtmlElement, JsValue> {
    let el = document.create_element("div")?;
    el.set_class_name(class);
    Ok(el.dyn_into::<HtmlElement>().unwrap())
}

fn key_button(document: &Document, label: &str, data_key: &str, class: &str) -> Result<HtmlElement, JsValue> {
    let el = document.create_element("button")?;
    el.set_class_name(class);
    el.set_attribute("type", "button")?;
    el.set_attribute("data-key", data_key)?;
    el.set_text_content(Some(label));
    Ok(el.dyn_into::<HtmlElement>().unwrap())
}

fn mark_class(mark: Mark) -> &'static str {
    match mark {
        Mark::Correct => "correct",
        Mark::Present => "present",
        Mark::Absent => "absent",
    }
}

fn pick_answer(word_len: usize, previous: Option<&str>) -> &'static str {
    let list = words::answers(word_len);
    for _ in 0..100 {
        let i = (js_sys::Math::random() * list.len() as f64) as usize;
        if Some(list[i]) != previous {
            return list[i];
        }
    }
    list[0]
}

impl App {
    fn storage_get(&self, key: &str) -> Option<String> {
        self.storage.as_ref().and_then(|s| s.get_item(key).ok().flatten())
    }

    fn storage_set(&self, key: &str, value: &str) {
        if let Some(s) = &self.storage {
            let _ = s.set_item(key, value);
        }
    }

    fn daily_history(&self, word_len: usize) -> &str {
        self.daily_histories.get(&word_len).map(String::as_str).unwrap_or("")
    }

    fn current_session(&self) -> Session {
        match self.mode {
            PlayMode::Daily => daily_session(&parse_history(self.daily_history(self.word_len)), &self.daily_date),
            _ => self.buckets.get(&bucket_key(self.mode, self.word_len)).cloned().unwrap_or_default(),
        }
    }

    fn apply_theme(&self) {
        if let Some(document) = web_sys::window().and_then(|w| w.document()) {
            if let Some(root) = document.document_element() {
                let _ = root.set_class_name(if self.dark { "dark" } else { "" });
            }
        }
        self.theme_btn.set_text_content(Some(if self.dark { "Dark: on" } else { "Dark: off" }));
        self.theme_btn.set_class_name(if self.dark { "pill toggle on" } else { "pill toggle" });
        let _ = self.theme_btn.set_attribute("aria-pressed", if self.dark { "true" } else { "false" });
    }

    fn toggle_theme(&mut self) {
        self.dark = !self.dark;
        self.storage_set(THEME_KEY, if self.dark { "dark" } else { "light" });
        self.apply_theme();
    }

    /// Toggles hard mode for the current game, obeying the lock rules, and remembers the
    /// preference for subsequent games.
    fn toggle_hard(&mut self) {
        let target = !self.game.is_hard();
        if self.game.set_hard(target) {
            self.hard_pref = target;
            self.render();
            self.toast(if target { "Hard mode on" } else { "Hard mode off" }, false);
        } else if target {
            self.toast("Hard mode can't be enabled: earlier guesses broke the rules", false);
        } else {
            self.toast("Hard mode is locked until this game ends", false);
        }
    }

    fn press(&mut self, key: &str) {
        match key {
            "enter" => self.enter(),
            "backspace" => {
                self.game.backspace();
                self.render();
            }
            k if k.len() == 1 => {
                if let Some(c) = k.chars().next() {
                    let c = c.to_ascii_lowercase();
                    let had_room = self.game.input().len() < self.game.word_len();
                    if self.game.type_letter(c) {
                        self.render();
                    } else if self.game.is_hard()
                        && self.game.status() == Status::Playing
                        && had_room
                        && c.is_ascii_alphabetic()
                        && !self.game.is_disabled(c)
                    {
                        self.toast("Hard mode: follow the clues", false);
                    }
                }
            }
            _ => {}
        }
    }

    fn enter(&mut self) {
        if self.game.status() != Status::Playing {
            if self.mode != PlayMode::Daily {
                self.new_game();
            }
            return;
        }
        match self.game.submit() {
            Ok(()) => {
                if self.mode == PlayMode::Timed && !self.timed_started {
                    self.timed_started = true;
                    self.round_start_ms = now_ms();
                }
                if self.game.status() != Status::Playing {
                    self.record_outcome();
                }
                self.last_row = Some(self.game.guesses().len() - 1);
                self.render();
                match self.game.status() {
                    Status::Won => self.toast("You got it!", true),
                    Status::Lost => {
                        self.toast(&format!("The word was {}", self.game.answer().to_uppercase()), true)
                    }
                    Status::Playing => {
                        self.toast.set_class_name("toast");
                        self.toast.set_text_content(Some(""));
                    }
                }
            }
            Err(SubmitError::NotEnough) => {
                self.shake();
                self.toast("Not enough letters", false);
            }
            Err(SubmitError::NotAWord) => {
                self.shake();
                self.toast("Not in word list", false);
            }
            Err(SubmitError::HardMode) => {
                self.shake();
                self.toast("Hard mode: follow the clues", false);
            }
            Err(SubmitError::GameOver) => {}
        }
    }

    /// Records a win, loss or timeout in the right stats bucket (and persists the daily result).
    fn record_outcome(&mut self) {
        let status = self.game.status();
        if status == Status::Playing {
            return;
        }
        let guesses = self.game.guesses().len() as u32;
        let won = status == Status::Won;
        match self.mode {
            PlayMode::Daily => {
                let joined: Vec<&str> = self.game.guesses().iter().map(|(g, _)| g.as_str()).collect();
                let game_key = format!("{DAILY_GAME_KEY_PREFIX}{}", self.word_len);
                self.storage_set(&game_key, &format!("{}|{}", self.daily_date, joined.join(",")));
                let updated = upsert_history(
                    self.daily_history(self.word_len),
                    &self.daily_date,
                    if won { guesses } else { 0 },
                );
                let hist_key = format!("{DAILY_HISTORY_KEY_PREFIX}{}", self.word_len);
                self.storage_set(&hist_key, &updated);
                self.daily_histories.insert(self.word_len, updated);
            }
            _ => {
                let key = bucket_key(self.mode, self.word_len);
                self.buckets.entry(key).or_default().record(guesses.max(1), won);
            }
        }
    }

    fn start_game(&mut self, answer: &str) {
        self.game = Game::new(answer);
        if self.hard_pref {
            self.game.set_hard(true);
        }
        self.last_row = None;
        self.round_start_ms = now_ms();
        self.timed_started = false;
        self.hints_given = 0;
        self.toast.set_class_name("toast");
        self.toast.set_text_content(Some(""));
        self.render();
    }

    fn new_game(&mut self) {
        if self.mode == PlayMode::Daily {
            return;
        }
        let previous = self.game.answer().to_owned();
        let answer = pick_answer(self.word_len, Some(&previous));
        self.start_game(answer);
    }

    fn load_daily_guesses(&self, date: &str, word_len: usize) -> Vec<String> {
        let raw = self
            .storage_get(&format!("{DAILY_GAME_KEY_PREFIX}{word_len}"))
            .or_else(|| if word_len == 5 { self.storage_get(LEGACY_DAILY_GAME_KEY) } else { None });
        let Some(raw) = raw else {
            return Vec::new();
        };
        let Some((saved_date, guesses)) = raw.split_once('|') else {
            return Vec::new();
        };
        if saved_date != date {
            return Vec::new();
        }
        guesses.split(',').filter(|g| !g.is_empty()).map(str::to_string).collect()
    }

    /// Loads (or starts) today's daily puzzle for the current word length.
    fn enter_daily(&mut self) {
        self.daily_date = today_string();
        let answer = words::daily_answer(&self.daily_date, self.word_len);
        let guesses = self.load_daily_guesses(&self.daily_date, self.word_len);
        let refs: Vec<&str> = guesses.iter().map(String::as_str).collect();
        self.game = Game::replay(answer, &refs);
        if self.hard_pref {
            self.game.set_hard(true);
        }
        self.last_row = None;
        self.round_start_ms = now_ms();
        self.timed_started = false;
        self.hints_given = 0;
        self.toast.set_class_name("toast");
        self.toast.set_text_content(Some(""));
        self.render();
    }

    fn set_mode(&mut self, mode: PlayMode) {
        if mode == self.mode {
            return;
        }
        let old_mode = self.mode;
        match mode {
            PlayMode::Daily => {
                self.mode = mode;
                self.enter_daily();
            }
            _ => {
                let previous = if old_mode != PlayMode::Daily && self.game.word_len() == self.word_len {
                    Some(self.game.answer().to_owned())
                } else {
                    None
                };
                let answer = pick_answer(self.word_len, previous.as_deref());
                self.mode = mode;
                self.start_game(answer);
                if mode == PlayMode::Timed {
                    let msg = format!("{} min on the clock — starts with your first guess", self.timed_minutes);
                    self.toast(&msg, false);
                }
            }
        }
    }

    fn set_word_len(&mut self, word_len: usize) {
        if word_len == self.word_len || !words::LENGTHS.contains(&word_len) {
            return;
        }
        if self.mode == PlayMode::Daily {
            self.word_len = word_len;
            self.enter_daily();
            return;
        }
        let previous = self.game.answer().to_owned();
        self.word_len = word_len;
        let answer = pick_answer(word_len, Some(&previous));
        self.start_game(answer);
    }

    fn cycle_hints(&mut self) {
        self.hint_secs = match self.hint_secs {
            None => Some(HINT_CYCLE[0]),
            Some(secs) => HINT_CYCLE
                .iter()
                .position(|&x| x == secs)
                .and_then(|i| HINT_CYCLE.get(i + 1).copied()),
        };
        // Changing the interval reschedules hints from now without touching the game.
        self.round_start_ms = now_ms();
        self.hints_given = 0;
        self.render();
    }

    fn cycle_limit(&mut self) {
        self.timed_minutes = LIMIT_CYCLE
            .iter()
            .position(|&x| x == self.timed_minutes)
            .and_then(|i| LIMIT_CYCLE.get(i + 1).copied())
            .unwrap_or(LIMIT_CYCLE[0]);
        self.start_game(pick_answer(self.word_len, None));
        let msg = format!("Limit: {} min — starts with your first guess", self.timed_minutes);
        self.toast(&msg, false);
    }

    fn tick(&mut self) {
        if self.mode != PlayMode::Timed {
            self.hint_tick();
        }
        if self.mode != PlayMode::Timed || self.game.status() != Status::Playing || !self.timed_started {
            return;
        }
        let elapsed = now_ms() - self.round_start_ms;
        let total = self.timed_minutes as f64 * 60_000.0;
        if elapsed >= total {
            self.game.time_out();
            self.record_outcome();
            self.render();
            self.toast(
                &format!("Time's up! The word was {}", self.game.answer().to_uppercase()),
                true,
            );
        } else {
            self.update_clock(elapsed);
        }
    }

    fn hint_tick(&mut self) {
        let Some(secs) = self.hint_secs else { return };
        if self.game.status() != Status::Playing {
            return;
        }
        let elapsed = now_ms() - self.round_start_ms;
        let due = (self.hints_given as f64 + 1.0) * secs as f64 * 1000.0;
        if elapsed >= due {
            self.hints_given += 1;
            let roll = js_sys::Math::random();
            if let Some(c) = self.game.grant_hint(roll) {
                self.render();
                let msg = format!("Hint: no {}", c.to_ascii_uppercase());
                self.toast(&msg, false);
            }
        }
    }

    fn update_clock(&self, elapsed: f64) {
        let total = self.timed_minutes as f64 * 60_000.0;
        let remaining = (total - elapsed).max(0.0);
        let secs = (remaining / 1000.0).ceil() as u32;
        self.clock_el.set_text_content(Some(&format!("{:02}:{:02}", secs / 60, secs % 60)));
        self.clock_el.set_class_name(if secs <= 10 { "pill clock urgent" } else { "pill clock" });
    }

    fn toast(&self, msg: &str, sticky: bool) {
        self.toast.set_text_content(Some(msg));
        if sticky {
            self.toast.set_class_name("toast show sticky");
        } else {
            self.toast.set_class_name("toast");
            let _ = self.toast.offset_width();
            self.toast.set_class_name("toast show");
        }
    }

    fn shake(&self) {
        let row = &self.rows[self.game.guesses().len().min(ROWS - 1)];
        let _ = row.set_class_name("row");
        let _ = row.offset_width();
        let _ = row.set_class_name("row shake");
    }

    fn render(&mut self) {
        let word_len = self.game.word_len();
        let over = self.game.status() != Status::Playing;
        let input: Vec<char> = self.game.input().chars().collect();
        let guesses: Vec<(String, Vec<Mark>)> = self.game.guesses().to_vec();
        let _ = self.board.set_attribute("style", &format!("--cols:{word_len}"));

        for r in 0..ROWS {
            for c in 0..MAX_COLS {
                let tile = &self.tiles[r * MAX_COLS + c];
                if c >= word_len {
                    tile.set_class_name("tile off");
                    tile.set_text_content(Some(""));
                    let _ = tile.remove_attribute("style");
                    continue;
                }
                let mut class = String::from("tile");
                let ch = if let Some((guess, marks)) = guesses.get(r) {
                    class.push(' ');
                    class.push_str(mark_class(marks[c]));
                    if self.last_row == Some(r) {
                        class.push_str(" reveal");
                        let _ = tile.set_attribute("style", &format!("animation-delay:{}ms", c * 120));
                    } else {
                        let _ = tile.remove_attribute("style");
                    }
                    guess.chars().nth(c)
                } else if r == guesses.len() {
                    let ch = input.get(c).copied();
                    if ch.is_some() {
                        class.push_str(" filled");
                    }
                    ch
                } else {
                    None
                };
                match ch {
                    Some(ch) => tile.set_text_content(Some(&ch.to_uppercase().to_string())),
                    None => tile.set_text_content(Some("")),
                }
                tile.set_class_name(&class);
            }
        }

        for (ch, key) in &self.keys {
            if self.game.is_disabled(*ch) {
                key.set_class_name("key hint");
                continue;
            }
            let mut best: Option<Mark> = None;
            for (guess, marks) in &guesses {
                for (i, gc) in guess.chars().enumerate() {
                    if gc == *ch {
                        best = Some(match (best, marks[i]) {
                            (_, Mark::Correct) | (Some(Mark::Correct), _) => Mark::Correct,
                            (_, Mark::Present) | (Some(Mark::Present), _) => Mark::Present,
                            _ => Mark::Absent,
                        });
                    }
                }
            }
            let class = match best {
                Some(m) => format!("key {}", mark_class(m)),
                None => String::from("key"),
            };
            key.set_class_name(&class);
        }

        for (mode, btn) in &self.play_buttons {
            let active = *mode == self.mode;
            btn.set_class_name(if active { "mode active" } else { "mode" });
            let _ = btn.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
        for (len, btn) in &self.len_buttons {
            let active = *len == word_len;
            btn.set_class_name(if active { "mode active" } else { "mode" });
            let _ = btn.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }
        self.len_group.set_class_name("modes");

        self.end_actions.set_class_name(if over { "end-actions show" } else { "end-actions" });
        self.new_game_btn.set_hidden(self.mode == PlayMode::Daily);
        self.daily_done.set_hidden(self.mode != PlayMode::Daily);
        let _ = self.meaning.set_attribute("href", &format!("{MEANING_URL}{}", self.game.answer()));

        let session = self.current_session();
        let streak_label = if session.streak == 0 {
            String::from("Streak: 0")
        } else {
            format!(
                "Streak: {} · Avg: {:.1} · Best: {}",
                session.streak,
                session.average(),
                session.best
            )
        };
        self.streak_el.set_text_content(Some(&streak_label));
        self.streak_el.set_class_name(if session.streak > 0 { "pill hot" } else { "pill" });

        let possible_label = if self.possible_visible {
            format!("Words left: {}", possible_count(self.game.guesses(), word_len))
        } else {
            String::from("Words left: off")
        };
        self.possible_btn.set_text_content(Some(&possible_label));
        self.possible_btn.set_class_name(if self.possible_visible {
            "pill toggle on"
        } else {
            "pill toggle"
        });
        let _ = self.possible_btn.set_attribute(
            "aria-pressed",
            if self.possible_visible { "true" } else { "false" },
        );

        self.hints_btn.set_hidden(self.mode == PlayMode::Timed);
        let hints_label = match self.hint_secs {
            Some(secs) if secs % 60 == 0 => format!("Hint timer: {}m", secs / 60),
            Some(secs) => format!("Hint timer: {secs}s"),
            None => String::from("Hint timer: off"),
        };
        self.hints_btn.set_text_content(Some(&hints_label));
        self.hints_btn.set_class_name(if self.hint_secs.is_some() {
            "pill toggle on"
        } else {
            "pill toggle"
        });
        let _ = self.hints_btn.set_attribute(
            "aria-pressed",
            if self.hint_secs.is_some() { "true" } else { "false" },
        );

        self.hard_btn.set_text_content(Some(if self.game.is_hard() {
            "Hard mode: on"
        } else {
            "Hard mode: off"
        }));
        self.hard_btn.set_class_name(if self.game.is_hard() {
            "pill toggle on"
        } else {
            "pill toggle"
        });
        let _ = self.hard_btn.set_attribute("aria-pressed", if self.game.is_hard() { "true" } else { "false" });
        self.theme_btn.set_text_content(Some(if self.dark { "Dark: on" } else { "Dark: off" }));
        self.theme_btn.set_class_name(if self.dark { "pill toggle on" } else { "pill toggle" });
        let _ = self.theme_btn.set_attribute("aria-pressed", if self.dark { "true" } else { "false" });

        let timed = self.mode == PlayMode::Timed;
        self.limit_btn.set_hidden(!timed);
        self.clock_el.set_hidden(!timed);
        self.limit_btn.set_text_content(Some(&format!("Limit: {} min", self.timed_minutes)));
        if timed {
            let elapsed = if self.timed_started { (now_ms() - self.round_start_ms).max(0.0) } else { 0.0 };
            if self.game.status() == Status::Playing {
                self.update_clock(elapsed);
            } else {
                self.clock_el.set_class_name("pill clock");
            }
        }

        self.last_row = None;
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().unwrap();
    let document = window.document().unwrap();
    let board: HtmlElement = document.get_element_by_id("board").unwrap().dyn_into()?;
    let keyboard = document.get_element_by_id("keyboard").unwrap();
    let play_group = document.get_element_by_id("modes-play").unwrap();
    let len_group: HtmlElement = document.get_element_by_id("modes-len").unwrap().dyn_into()?;
    let toast: HtmlElement = document.get_element_by_id("toast").unwrap().dyn_into()?;
    let end_actions: HtmlElement = document.get_element_by_id("end-actions").unwrap().dyn_into()?;
    let new_game_btn: HtmlElement = document.get_element_by_id("new-game").unwrap().dyn_into()?;
    let daily_done: HtmlElement = document.get_element_by_id("daily-done").unwrap().dyn_into()?;
    let meaning: HtmlElement = document.get_element_by_id("meaning").unwrap().dyn_into()?;
    let streak_el: HtmlElement = document.get_element_by_id("streak").unwrap().dyn_into()?;
    let possible_btn: HtmlElement = document.get_element_by_id("possible").unwrap().dyn_into()?;
    let hints_btn: HtmlElement = document.get_element_by_id("hints").unwrap().dyn_into()?;
    let limit_btn: HtmlElement = document.get_element_by_id("limit").unwrap().dyn_into()?;
    let clock_el: HtmlElement = document.get_element_by_id("clock").unwrap().dyn_into()?;
    let hard_btn: HtmlElement = document.get_element_by_id("hard").unwrap().dyn_into()?;
    let theme_btn: HtmlElement = document.get_element_by_id("theme").unwrap().dyn_into()?;

    let mut tiles = Vec::with_capacity(ROWS * MAX_COLS);
    let mut rows = Vec::with_capacity(ROWS);
    for _ in 0..ROWS {
        let row = div(&document, "row")?;
        for _ in 0..MAX_COLS {
            let tile = div(&document, "tile off")?;
            row.append_child(&tile)?;
            tiles.push(tile);
        }
        board.append_child(&row)?;
        rows.push(row);
    }

    let mut play_buttons = Vec::new();
    let mut len_buttons = Vec::new();
    let mode_nodes = document.get_elements_by_class_name("mode");
    for i in 0..mode_nodes.length() {
        if let Some(el) = mode_nodes.item(i) {
            if let Some(mode) = el.get_attribute("data-play").and_then(|v| PlayMode::from_key(&v)) {
                play_buttons.push((mode, el.dyn_into::<HtmlElement>()?));
            } else if let Some(len) = el.get_attribute("data-len").and_then(|v| v.parse::<usize>().ok()) {
                len_buttons.push((len, el.dyn_into::<HtmlElement>()?));
            }
        }
    }

    let mut keys = HashMap::new();
    for (i, row_keys) in ["qwertyuiop", "asdfghjkl", "zxcvbnm"].iter().enumerate() {
        let row = div(&document, "key-row")?;
        if i == 1 {
            let enter = key_button(&document, "Enter", "enter", "key wide")?;
            row.append_child(&enter)?;
        }
        for ch in row_keys.chars() {
            let k = key_button(&document, &ch.to_ascii_uppercase().to_string(), &ch.to_string(), "key")?;
            keys.insert(ch, k.clone());
            row.append_child(&k)?;
        }
        if i == 1 {
            let back = key_button(&document, "⌫", "backspace", "key wide")?;
            row.append_child(&back)?;
        }
        keyboard.append_child(&row)?;
    }

    let storage = window.local_storage().ok().flatten();
    let stored_get = |key: &str| -> Option<String> {
        storage.as_ref().and_then(|s| s.get_item(key).ok().flatten())
    };
    let mut daily_histories = HashMap::new();
    for &len in &words::LENGTHS {
        let mut raw = stored_get(&format!("{DAILY_HISTORY_KEY_PREFIX}{len}"));
        if raw.is_none() && len == 5 {
            raw = stored_get(LEGACY_DAILY_HISTORY_KEY);
        }
        if let Some(raw) = raw {
            daily_histories.insert(len, raw);
        }
    }
    let dark = match stored_get(THEME_KEY).as_deref() {
        Some("dark") => true,
        Some("light") => false,
        _ => {
            let hour = js_sys::Date::new_0().get_hours();
            hour < 8 || hour >= 17
        }
    };

    let word_len = 5;
    let app = Rc::new(RefCell::new(App {
        game: Game::new(pick_answer(word_len, None)),
        word_len,
        mode: PlayMode::Endless,
        board,
        tiles,
        rows,
        keys,
        play_buttons,
        len_buttons,
        len_group: len_group.clone(),
        toast,
        end_actions,
        new_game_btn: new_game_btn.clone(),
        daily_done,
        meaning,
        streak_el,
        possible_btn: possible_btn.clone(),
        hints_btn: hints_btn.clone(),
        limit_btn: limit_btn.clone(),
        clock_el,
        hard_btn: hard_btn.clone(),
        theme_btn: theme_btn.clone(),
        buckets: HashMap::new(),
        hint_secs: None,
        timed_minutes: 2,
        hard_pref: false,
        dark,
        daily_date: today_string(),
        daily_histories,
        storage,
        possible_visible: false,
        round_start_ms: now_ms(),
        timed_started: false,
        hints_given: 0,
        last_row: None,
    }));
    app.borrow_mut().apply_theme();
    app.borrow_mut().render();

    let on_key = {
        let app = app.clone();
        Closure::<dyn FnMut(KeyboardEvent)>::new(move |e: KeyboardEvent| {
            if e.ctrl_key() || e.meta_key() || e.alt_key() {
                return;
            }
            let key = e.key();
            match key.as_str() {
                "Enter" => {
                    e.prevent_default();
                    app.borrow_mut().press("enter");
                }
                "Backspace" => {
                    e.prevent_default();
                    app.borrow_mut().press("backspace");
                }
                _ => {
                    let mut chars = key.chars();
                    if let (Some(c), None) = (chars.next(), chars.next()) {
                        if c.is_ascii_alphabetic() {
                            app.borrow_mut().press(&c.to_ascii_lowercase().to_string());
                        }
                    }
                }
            }
        })
    };
    window.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref())?;
    on_key.forget();

    let on_click = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if let Some(key) = target.get_attribute("data-key") {
                app.borrow_mut().press(&key);
            }
        })
    };
    keyboard.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref())?;
    on_click.forget();

    let on_new_game = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            if let Some(btn) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) {
                let _ = btn.blur();
            }
            app.borrow_mut().new_game();
        })
    };
    let new_game_el: &web_sys::EventTarget = new_game_btn.as_ref();
    new_game_el.add_event_listener_with_callback("click", on_new_game.as_ref().unchecked_ref())?;
    on_new_game.forget();

    let on_possible = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            if let Some(btn) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) {
                let _ = btn.blur();
            }
            let mut app = app.borrow_mut();
            app.possible_visible = !app.possible_visible;
            app.render();
        })
    };
    let possible_el: &web_sys::EventTarget = possible_btn.as_ref();
    possible_el.add_event_listener_with_callback("click", on_possible.as_ref().unchecked_ref())?;
    on_possible.forget();

    let on_hints = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            if let Some(btn) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) {
                let _ = btn.blur();
            }
            app.borrow_mut().cycle_hints();
        })
    };
    let hints_el: &web_sys::EventTarget = hints_btn.as_ref();
    hints_el.add_event_listener_with_callback("click", on_hints.as_ref().unchecked_ref())?;
    on_hints.forget();

    let on_limit = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            if let Some(btn) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) {
                let _ = btn.blur();
            }
            app.borrow_mut().cycle_limit();
        })
    };
    let limit_el: &web_sys::EventTarget = limit_btn.as_ref();
    limit_el.add_event_listener_with_callback("click", on_limit.as_ref().unchecked_ref())?;
    on_limit.forget();

    let on_play = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if let Some(mode) = target.get_attribute("data-play").and_then(|v| PlayMode::from_key(&v)) {
                let mut app = app.borrow_mut();
                app.set_mode(mode);
                if let Some(btn) = target.dyn_into::<HtmlElement>().ok() {
                    let _ = btn.blur();
                }
            }
        })
    };
    play_group.add_event_listener_with_callback("click", on_play.as_ref().unchecked_ref())?;
    on_play.forget();

    let on_len = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if let Some(len) = target.get_attribute("data-len").and_then(|v| v.parse::<usize>().ok()) {
                let mut app = app.borrow_mut();
                app.set_word_len(len);
                if let Some(btn) = target.dyn_into::<HtmlElement>().ok() {
                    let _ = btn.blur();
                }
            }
        })
    };
    len_group.add_event_listener_with_callback("click", on_len.as_ref().unchecked_ref())?;
    on_len.forget();

    let on_hard = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            if let Some(btn) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) {
                let _ = btn.blur();
            }
            app.borrow_mut().toggle_hard();
        })
    };
    let hard_el: &web_sys::EventTarget = hard_btn.as_ref();
    hard_el.add_event_listener_with_callback("click", on_hard.as_ref().unchecked_ref())?;
    on_hard.forget();

    let on_theme = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            if let Some(btn) = e.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) {
                let _ = btn.blur();
            }
            app.borrow_mut().toggle_theme();
        })
    };
    let theme_el: &web_sys::EventTarget = theme_btn.as_ref();
    theme_el.add_event_listener_with_callback("click", on_theme.as_ref().unchecked_ref())?;
    on_theme.forget();

    let on_tick = {
        let app = app.clone();
        Closure::<dyn FnMut()>::new(move || {
            app.borrow_mut().tick();
        })
    };
    window.set_interval_with_callback_and_timeout_and_arguments_0(on_tick.as_ref().unchecked_ref(), 250)?;
    on_tick.forget();

    Ok(())
}
