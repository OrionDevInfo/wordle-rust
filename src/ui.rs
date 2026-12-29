use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Event, HtmlElement, KeyboardEvent};

use crate::game::{possible_count, Game, Mark, Session, Status, SubmitError};
use crate::words;

const ROWS: usize = 6;
const MAX_COLS: usize = 7;

struct App {
    game: Game,
    word_len: usize,
    board: HtmlElement,
    tiles: Vec<HtmlElement>,
    rows: Vec<HtmlElement>,
    keys: HashMap<char, HtmlElement>,
    mode_buttons: Vec<(usize, HtmlElement)>,
    toast: HtmlElement,
    new_game_btn: HtmlElement,
    streak_el: HtmlElement,
    possible_btn: HtmlElement,
    session: Session,
    possible_visible: bool,
    last_row: Option<usize>,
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
    loop {
        let i = (js_sys::Math::random() * list.len() as f64) as usize;
        if Some(list[i]) != previous {
            return list[i];
        }
    }
}

impl App {
    fn press(&mut self, key: &str) {
        match key {
            "enter" => self.enter(),
            "backspace" => {
                self.game.backspace();
                self.render();
            }
            k if k.len() == 1 => {
                if let Some(c) = k.chars().next() {
                    self.game.type_letter(c);
                    self.render();
                }
            }
            _ => {}
        }
    }

    fn enter(&mut self) {
        if self.game.status() != Status::Playing {
            self.new_game();
            return;
        }
        match self.game.submit() {
            Ok(()) => {
                let won = self.game.status() == Status::Won;
                if self.game.status() != Status::Playing {
                    self.session.record(self.game.guesses().len() as u32, won);
                }
                self.last_row = Some(self.game.guesses().len() - 1);
                self.render();
                match self.game.status() {
                    Status::Won => self.toast("You got it!", true),
                    Status::Lost => {
                        self.toast(&format!("The word was {}", self.game.answer().to_uppercase()), true)
                    }
                    Status::Playing => {
                        self.toast.set_class_name("");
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
            Err(SubmitError::GameOver) => {}
        }
    }

    fn new_game(&mut self) {
        let answer = pick_answer(self.word_len, Some(self.game.answer()));
        self.game.new_game(answer);
        self.last_row = None;
        self.toast.set_class_name("");
        self.toast.set_text_content(Some(""));
        self.render();
    }

    fn switch_mode(&mut self, word_len: usize) {
        if word_len == self.word_len || !words::LENGTHS.contains(&word_len) {
            return;
        }
        self.word_len = word_len;
        let answer = pick_answer(word_len, None);
        self.game.new_game(answer);
        self.last_row = None;
        self.render();
        self.toast(&format!("{word_len}-letter words"), false);
    }

    fn toast(&self, msg: &str, sticky: bool) {
        self.toast.set_text_content(Some(msg));
        if sticky {
            self.toast.set_class_name("show sticky");
        } else {
            self.toast.set_class_name("");
            let _ = self.toast.offset_width();
            self.toast.set_class_name("show");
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

        for (len, btn) in &self.mode_buttons {
            let active = *len == word_len;
            btn.set_class_name(if active { "mode active" } else { "mode" });
            let _ = btn.set_attribute("aria-pressed", if active { "true" } else { "false" });
        }

        self.new_game_btn.set_class_name(if self.game.status() == Status::Playing {
            "new-game"
        } else {
            "new-game show"
        });

        let streak_label = if self.session.streak == 0 {
            String::from("Streak: 0")
        } else {
            format!(
                "Streak: {} · Avg: {:.1} · Best: {}",
                self.session.streak,
                self.session.average(),
                self.session.best
            )
        };
        self.streak_el.set_text_content(Some(&streak_label));
        self.streak_el.set_class_name(if self.session.streak > 0 { "pill hot" } else { "pill" });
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
        self.last_row = None;
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let document = web_sys::window().unwrap().document().unwrap();
    let board: HtmlElement = document.get_element_by_id("board").unwrap().dyn_into()?;
    let keyboard = document.get_element_by_id("keyboard").unwrap();
    let modes = document.get_element_by_id("modes").unwrap();
    let toast: HtmlElement = document.get_element_by_id("toast").unwrap().dyn_into()?;
    let new_game_btn: HtmlElement = document.get_element_by_id("new-game").unwrap().dyn_into()?;
    let streak_el: HtmlElement = document.get_element_by_id("streak").unwrap().dyn_into()?;
    let possible_btn: HtmlElement = document.get_element_by_id("possible").unwrap().dyn_into()?;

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

    let mode_nodes = document.get_elements_by_class_name("mode");
    let mut mode_buttons = Vec::new();
    for i in 0..mode_nodes.length() {
        if let Some(el) = mode_nodes.item(i) {
            if let Some(len) = el.get_attribute("data-len").and_then(|v| v.parse::<usize>().ok()) {
                let btn: HtmlElement = el.dyn_into()?;
                mode_buttons.push((len, btn));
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

    let word_len = 5;
    let app = Rc::new(RefCell::new(App {
        game: Game::new(pick_answer(word_len, None)),
        word_len,
        board,
        tiles,
        rows,
        keys,
        mode_buttons,
        toast,
        new_game_btn: new_game_btn.clone(),
        streak_el,
        possible_btn: possible_btn.clone(),
        session: Session::default(),
        possible_visible: false,
        last_row: None,
    }));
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
    let window = web_sys::window().unwrap();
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
        Closure::<dyn FnMut(Event)>::new(move |_: Event| {
            let mut app = app.borrow_mut();
            app.possible_visible = !app.possible_visible;
            app.render();
        })
    };
    let possible_el: &web_sys::EventTarget = possible_btn.as_ref();
    possible_el.add_event_listener_with_callback("click", on_possible.as_ref().unchecked_ref())?;
    on_possible.forget();

    let on_mode = {
        let app = app.clone();
        Closure::<dyn FnMut(Event)>::new(move |e: Event| {
            let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if let Some(len) = target.get_attribute("data-len").and_then(|v| v.parse::<usize>().ok()) {
                let mut app = app.borrow_mut();
                app.switch_mode(len);
                if let Some(btn) = target.dyn_into::<HtmlElement>().ok() {
                    let _ = btn.blur();
                }
            }
        })
    };
    modes.add_event_listener_with_callback("click", on_mode.as_ref().unchecked_ref())?;
    on_mode.forget();

    Ok(())
}
