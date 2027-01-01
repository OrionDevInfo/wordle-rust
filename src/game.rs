use std::collections::HashMap;

use crate::words;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Correct,
    Present,
    Absent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing,
    Won,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitError {
    NotEnough,
    NotAWord,
    GameOver,
    HardMode,
}

pub fn evaluate(guess: &str, answer: &str) -> Vec<Mark> {
    let guess: Vec<char> = guess.chars().collect();
    let mut answer: Vec<Option<char>> = answer.chars().map(Some).collect();
    let n = guess.len().min(answer.len());
    let mut marks = vec![Mark::Absent; n];
    for i in 0..n {
        if guess[i] == answer[i].unwrap() {
            marks[i] = Mark::Correct;
            answer[i] = None;
        }
    }
    for i in 0..n {
        if marks[i] == Mark::Correct {
            continue;
        }
        if let Some(pos) = answer.iter().position(|&c| c == Some(guess[i])) {
            marks[i] = Mark::Present;
            answer[pos] = None;
        }
    }
    marks
}

/// Number of answers of `word_len` letters still consistent with every guess made so far.
pub fn possible_count(guesses: &[(String, Vec<Mark>)], word_len: usize) -> usize {
    words::answers(word_len)
        .iter()
        .filter(|&&answer| {
            guesses
                .iter()
                .all(|(guess, marks)| evaluate(guess, answer) == *marks)
        })
        .count()
}

/// Win streak and guess statistics for the current page session.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    pub streak: u32,
    pub guesses_in_streak: u32,
    /// Fewest guesses in a win during the current streak; 0 when there is none.
    pub best: u32,
}

impl Session {
    pub fn record(&mut self, guesses: u32, won: bool) {
        if !won {
            *self = Session::default();
            return;
        }
        self.streak += 1;
        self.guesses_in_streak += guesses;
        self.best = if self.best == 0 { guesses } else { self.best.min(guesses) };
    }

    pub fn average(&self) -> f64 {
        if self.streak == 0 {
            0.0
        } else {
            self.guesses_in_streak as f64 / self.streak as f64
        }
    }
}

/// Constraints derived from all guesses so far (hard mode).
struct Clues {
    fixed: Vec<Option<char>>,
    /// `not_at[pos][letter]` is true when a previous guess showed that letter is not at that position.
    not_at: Vec<[bool; 26]>,
    min_count: [u8; 26],
    max_count: [u8; 26],
}

fn clues_from(guesses: &[(String, Vec<Mark>)], len: usize) -> Clues {
    let mut clues = Clues {
        fixed: vec![None; len],
        not_at: vec![[false; 26]; len],
        min_count: [0; 26],
        max_count: [26; 26],
    };
    for (guess, marks) in guesses {
        let mut revealed = [0u8; 26];
        let mut gray = [false; 26];
        for (i, ch) in guess.chars().enumerate() {
            if i >= len || !ch.is_ascii_lowercase() {
                continue;
            }
            let idx = (ch as u8 - b'a') as usize;
            match marks.get(i) {
                Some(Mark::Correct) => {
                    clues.fixed[i] = Some(ch);
                    revealed[idx] += 1;
                }
                Some(Mark::Present) => {
                    revealed[idx] += 1;
                    clues.not_at[i][idx] = true;
                }
                Some(Mark::Absent) => {
                    gray[idx] = true;
                    clues.not_at[i][idx] = true;
                }
                None => {}
            }
        }
        for idx in 0..26 {
            if revealed[idx] > 0 {
                clues.min_count[idx] = clues.min_count[idx].max(revealed[idx]);
            }
            if gray[idx] {
                clues.max_count[idx] = clues.max_count[idx].min(revealed[idx]);
            }
        }
    }
    clues
}

/// Whether `prefix` (possibly partial) still satisfies the clues and can be completed to a full guess.
fn accepts(clues: &Clues, prefix: &str, len: usize) -> bool {
    let chars: Vec<char> = prefix.chars().collect();
    if chars.len() > len {
        return false;
    }
    let mut count = [0u8; 26];
    for (i, &ch) in chars.iter().enumerate() {
        if !ch.is_ascii_lowercase() {
            return false;
        }
        let idx = (ch as u8 - b'a') as usize;
        if let Some(fixed) = clues.fixed[i] {
            if fixed != ch {
                return false;
            }
        }
        if clues.not_at[i][idx] {
            return false;
        }
        count[idx] += 1;
        if count[idx] > clues.max_count[idx] {
            return false;
        }
    }
    // Untyped fixed slots will force their letters; the remaining free slots must be able
    // to host every still-missing required letter, respecting forbidden positions.
    let mut forced = [0u8; 26];
    let mut slots = Vec::new();
    for pos in chars.len()..len {
        match clues.fixed[pos] {
            Some(f) => forced[(f as u8 - b'a') as usize] += 1,
            None => slots.push(pos),
        }
    }
    let mut needs = Vec::new();
    for idx in 0..26 {
        let have = count[idx] + forced[idx];
        if have > clues.max_count[idx] {
            return false;
        }
        let needed = clues.min_count[idx].saturating_sub(have) as usize;
        if have + needed as u8 > clues.max_count[idx] {
            return false;
        }
        needs.extend(std::iter::repeat_n(idx, needed));
    }
    can_assign(&needs, &slots, &clues.not_at)
}

/// Bipartite matching: can each required letter go into a distinct free slot where it is allowed?
fn can_assign(needs: &[usize], slots: &[usize], not_at: &[[bool; 26]]) -> bool {
    fn place(
        k: usize,
        needs: &[usize],
        slots: &[usize],
        not_at: &[[bool; 26]],
        assigned: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        for (si, &pos) in slots.iter().enumerate() {
            if seen[si] || not_at[pos][needs[k]] {
                continue;
            }
            seen[si] = true;
            let free = assigned[si].is_none();
            if free || place(assigned[si].unwrap(), needs, slots, not_at, assigned, seen) {
                assigned[si] = Some(k);
                return true;
            }
        }
        false
    }
    let mut assigned = vec![None; slots.len()];
    for k in 0..needs.len() {
        let mut seen = vec![false; slots.len()];
        if !place(k, needs, slots, not_at, &mut assigned, &mut seen) {
            return false;
        }
    }
    true
}

pub struct Game {
    answer: String,
    guesses: Vec<(String, Vec<Mark>)>,
    input: String,
    status: Status,
    disabled: [bool; 26],
    hard: bool,
}

impl Game {
    pub fn new(answer: impl Into<String>) -> Self {
        Game {
            answer: answer.into(),
            guesses: Vec::new(),
            input: String::new(),
            status: Status::Playing,
            disabled: [false; 26],
            hard: false,
        }
    }

    pub fn answer(&self) -> &str {
        &self.answer
    }

    pub fn word_len(&self) -> usize {
        self.answer.len()
    }

    pub fn guesses(&self) -> &[(String, Vec<Mark>)] {
        &self.guesses
    }

    pub fn input(&self) -> &str {
        &self.input
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// Appends a letter if the game is running, the row is not full, the letter is not a
    /// hint-disabled letter and hard-mode clues still allow it. Returns whether it was added.
    pub fn type_letter(&mut self, c: char) -> bool {
        let c = c.to_ascii_lowercase();
        if self.status != Status::Playing
            || self.input.len() >= self.word_len()
            || !c.is_ascii_lowercase()
            || self.is_disabled(c)
        {
            return false;
        }
        let mut candidate = self.input.clone();
        candidate.push(c);
        if !self.hard_accepts_prefix(&candidate) {
            return false;
        }
        self.input = candidate;
        true
    }

    pub fn backspace(&mut self) {
        if self.status == Status::Playing {
            self.input.pop();
        }
    }

    pub fn submit(&mut self) -> Result<(), SubmitError> {
        if self.status != Status::Playing {
            return Err(SubmitError::GameOver);
        }
        let len = self.word_len();
        if self.input.len() != len {
            return Err(SubmitError::NotEnough);
        }
        if self.hard && !accepts(&self.clues(), &self.input, len) {
            return Err(SubmitError::HardMode);
        }
        if !words::is_valid_guess(&self.input, len) {
            return Err(SubmitError::NotAWord);
        }
        let marks = evaluate(&self.input, &self.answer);
        let guess = std::mem::take(&mut self.input);
        self.guesses.push((guess, marks.clone()));
        if marks.iter().all(|&m| m == Mark::Correct) {
            self.status = Status::Won;
        } else if self.guesses.len() == 6 {
            self.status = Status::Lost;
        }
        Ok(())
    }

    pub fn new_game(&mut self, answer: impl Into<String>) {
        *self = Game::new(answer);
    }

    pub fn is_hard(&self) -> bool {
        self.hard
    }

    fn clues(&self) -> Clues {
        clues_from(&self.guesses, self.word_len())
    }

    /// Whether `prefix` (a partial guess) is compatible with hard-mode clues. Always true when off.
    pub fn hard_accepts_prefix(&self, prefix: &str) -> bool {
        !self.hard || accepts(&self.clues(), prefix, self.word_len())
    }

    /// Hard mode can be switched on if every guess so far already respected the clues.
    /// Switching it off is only allowed once the game is over (or before its first guess).
    pub fn can_set_hard(&self, on: bool) -> bool {
        if self.status != Status::Playing {
            return true;
        }
        if !on {
            return self.guesses.is_empty();
        }
        let len = self.word_len();
        (0..self.guesses.len()).all(|i| {
            accepts(&clues_from(&self.guesses[..i], len), &self.guesses[i].0, len)
        })
    }

    pub fn set_hard(&mut self, on: bool) -> bool {
        if !self.can_set_hard(on) {
            return false;
        }
        self.hard = on;
        true
    }

    /// Ends a still-running game as a loss (clock ran out).
    pub fn time_out(&mut self) -> bool {
        if self.status == Status::Playing {
            self.status = Status::Lost;
            true
        } else {
            false
        }
    }

    pub fn is_disabled(&self, c: char) -> bool {
        c.is_ascii_lowercase() && self.disabled[(c as u8 - b'a') as usize]
    }

    /// Letters that are neither in the answer nor used in any guess or the current input.
    pub fn hint_candidates(&self) -> Vec<char> {
        let mut used = [false; 26];
        let chars = self
            .answer
            .chars()
            .chain(self.input.chars())
            .chain(self.guesses.iter().flat_map(|(g, _)| g.chars()));
        for ch in chars {
            if ch.is_ascii_lowercase() {
                used[(ch as u8 - b'a') as usize] = true;
            }
        }
        ('a'..='z')
            .filter(|&c| !used[(c as u8 - b'a') as usize] && !self.disabled[(c as u8 - b'a') as usize])
            .collect()
    }

    /// Disables one eligible letter (chosen by `roll` in 0..1) and returns it.
    pub fn grant_hint(&mut self, roll: f64) -> Option<char> {
        if self.status != Status::Playing {
            return None;
        }
        let candidates = self.hint_candidates();
        if candidates.is_empty() {
            return None;
        }
        let idx = ((roll.clamp(0.0, 0.999_999) * candidates.len() as f64) as usize).min(candidates.len() - 1);
        let c = candidates[idx];
        self.disabled[(c as u8 - b'a') as usize] = true;
        Some(c)
    }

    /// Rebuilds a game from previously submitted guesses (used to restore the daily puzzle).
    pub fn replay(answer: &str, guesses: &[&str]) -> Game {
        let mut g = Game::new(answer);
        for guess in guesses {
            for c in guess.chars() {
                g.type_letter(c);
            }
            if g.submit().is_err() {
                g.input.clear();
            }
        }
        g
    }
}

/// Previous calendar day for a `YYYY-MM-DD` string.
pub fn prev_date(date: &str) -> String {
    let mut parts = date.split('-');
    let y: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1970);
    let m: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let d: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let (y, m, d) = civil_from_days(days_from_civil(y, m, d) - 1);
    format!("{y:04}-{m:02}-{d:02}")
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

/// Parses `date,guesses` lines; `guesses` is 0 for a lost daily game.
pub fn parse_history(raw: &str) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for line in raw.lines() {
        let Some((date, guesses)) = line.split_once(',') else { continue };
        let Ok(guesses) = guesses.trim().parse::<u32>() else { continue };
        if date.len() == 10 {
            out.retain(|(d, _)| d != date);
            out.push((date.to_string(), guesses));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub fn upsert_history(raw: &str, date: &str, guesses: u32) -> String {
    let mut entries = parse_history(raw);
    entries.retain(|(d, _)| d != date);
    entries.push((date.to_string(), guesses));
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    entries
        .iter()
        .map(|(d, g)| format!("{d},{g}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Daily streak/avg/best from history, anchored on today (or yesterday if today is not played yet).
pub fn daily_session(history: &[(String, u32)], today: &str) -> Session {
    let map: HashMap<&str, u32> = history.iter().map(|(d, g)| (d.as_str(), *g)).collect();
    let mut day = if map.contains_key(today) {
        today.to_string()
    } else {
        prev_date(today)
    };
    let mut session = Session::default();
    while let Some(&guesses) = map.get(day.as_str()) {
        if guesses == 0 {
            break;
        }
        session.record(guesses, true);
        day = prev_date(&day);
    }
    session
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_match_all_correct() {
        assert_eq!(evaluate("crate", "crate"), vec![Mark::Correct; 5]);
    }

    #[test]
    fn absent_letters() {
        assert_eq!(
            evaluate("mummy", "crate"),
            [Mark::Absent, Mark::Absent, Mark::Absent, Mark::Absent, Mark::Absent]
        );
    }

    #[test]
    fn duplicate_letters_use_two_pass_rule() {
        // answer crate: only one 'e' and one 'r'
        assert_eq!(
            evaluate("eerie", "crate"),
            [Mark::Absent, Mark::Absent, Mark::Present, Mark::Absent, Mark::Correct]
        );
        assert_eq!(
            evaluate("abbey", "kayak"),
            [Mark::Present, Mark::Absent, Mark::Absent, Mark::Absent, Mark::Present]
        );
        // greens consume letters before yellows
        assert_eq!(
            evaluate("geese", "these"),
            [Mark::Absent, Mark::Absent, Mark::Correct, Mark::Correct, Mark::Correct]
        );
    }

    #[test]
    fn evaluate_handles_six_and_seven_letters() {
        assert_eq!(evaluate("planet", "planet"), vec![Mark::Correct; 6]);
        assert_eq!(
            evaluate("planets", "planetx"),
            vec![
                Mark::Correct,
                Mark::Correct,
                Mark::Correct,
                Mark::Correct,
                Mark::Correct,
                Mark::Correct,
                Mark::Absent
            ]
        );
        assert_eq!(evaluate("planets", "planets"), vec![Mark::Correct; 7]);
        assert_eq!(
            evaluate("banana", "panada"),
            vec![
                Mark::Absent,  // b
                Mark::Correct, // a
                Mark::Correct, // n
                Mark::Correct, // a
                Mark::Absent,  // n
                Mark::Correct, // a
            ]
        );
    }

    #[test]
    fn game_rejects_bad_guesses_without_using_rows() {
        let mut g = Game::new("crate");
        assert_eq!(g.submit(), Err(SubmitError::NotEnough));
        g.type_letter('z');
        g.type_letter('z');
        g.type_letter('z');
        g.type_letter('z');
        g.type_letter('z');
        assert_eq!(g.submit(), Err(SubmitError::NotAWord));
        assert!(g.guesses().is_empty());
        assert_eq!(g.input(), "zzzzz");
    }

    #[test]
    fn typing_caps_at_word_length_and_ignores_non_letters() {
        let mut g = Game::new("crate");
        for c in "crate!1é".chars() {
            g.type_letter(c);
        }
        assert_eq!(g.input(), "crate");
        g.backspace();
        assert_eq!(g.input(), "crat");
        for _ in 0..10 {
            g.backspace();
        }
        assert_eq!(g.input(), "");

        let mut g = Game::new("planet");
        for c in "planets".chars() {
            g.type_letter(c);
        }
        assert_eq!(g.input(), "planet");
        assert_eq!(g.submit(), Ok(()));
        assert_eq!(g.status(), Status::Won);

        let mut g = Game::new("crystal");
        for c in "crystals".chars() {
            g.type_letter(c);
        }
        assert_eq!(g.input(), "crystal");
        assert_eq!(g.submit(), Ok(()));
        assert_eq!(g.status(), Status::Won);
    }

    #[test]
    fn win_stops_input_and_submit() {
        let mut g = Game::new("crate");
        for c in "crate".chars() {
            g.type_letter(c);
        }
        assert_eq!(g.submit(), Ok(()));
        assert_eq!(g.status(), Status::Won);
        assert_eq!(g.guesses().len(), 1);
        g.type_letter('a');
        assert_eq!(g.input(), "");
        assert_eq!(g.submit(), Err(SubmitError::GameOver));
        assert_eq!(g.guesses().len(), 1);
    }

    #[test]
    fn six_wrong_guesses_lose() {
        let mut g = Game::new("crate");
        for _ in 0..6 {
            for c in "slump".chars() {
                g.type_letter(c);
            }
            assert_eq!(g.submit(), Ok(()));
        }
        assert_eq!(g.status(), Status::Lost);
        assert_eq!(g.guesses().len(), 6);
        assert_eq!(g.submit(), Err(SubmitError::GameOver));
        assert_eq!(g.guesses().len(), 6);
    }

    #[test]
    fn possible_count_filters_answers() {
        assert_eq!(possible_count(&[], 5), words::answers(5).len());

        // The real answer always survives filtering, and clues narrow the list.
        let answer = "crate";
        let mut guesses: Vec<(String, Vec<Mark>)> = Vec::new();
        for guess in ["slump", "brick", "ghost"] {
            guesses.push((guess.to_string(), evaluate(guess, answer)));
        }
        let narrowed = possible_count(&guesses, 5);
        assert!(narrowed >= 1 && narrowed < words::answers(5).len());

        // All green for a word leaves exactly that word.
        guesses.push(("crate".to_string(), vec![Mark::Correct; 5]));
        assert_eq!(possible_count(&guesses, 5), 1);

        // Contradictory clues leave none.
        guesses.push(("crate".to_string(), vec![Mark::Absent; 5]));
        assert_eq!(possible_count(&guesses, 5), 0);

        // Six- and seven-letter dictionaries filter independently.
        assert_eq!(possible_count(&[], 6), words::answers(6).len());
        assert_eq!(possible_count(&[], 7), words::answers(7).len());
        let guesses6 = vec![("planet".to_string(), evaluate("planet", "planet"))];
        assert_eq!(possible_count(&guesses6, 6), 1);
    }

    #[test]
    fn session_tracks_streak_average_and_best() {
        let mut s = Session::default();
        assert_eq!(s.average(), 0.0);
        s.record(3, true);
        s.record(4, true);
        assert_eq!(s, Session { streak: 2, guesses_in_streak: 7, best: 3 });
        assert_eq!(s.average(), 3.5);
        s.record(2, true);
        assert_eq!(s, Session { streak: 3, guesses_in_streak: 9, best: 2 });
        assert_eq!(s.average(), 3.0);

        s.record(6, false);
        assert_eq!(s, Session::default());
        assert_eq!(s.average(), 0.0);
    }

    #[test]
    fn new_game_resets_everything() {
        let mut g = Game::new("crate");
        for c in "slump".chars() {
            g.type_letter(c);
        }
        g.submit();
        g.new_game("brick");
        assert_eq!(g.answer(), "brick");
        assert_eq!(g.guesses().len(), 0);
        assert_eq!(g.input(), "");
        assert_eq!(g.status(), Status::Playing);
    }

    #[test]
    fn hints_exclude_answer_guessed_and_disabled_letters() {
        let mut g = Game::new("crate");
        let candidates = g.hint_candidates();
        for ch in "crate".chars() {
            assert!(!candidates.contains(&ch));
        }
        assert_eq!(candidates[0], 'b');
        assert_eq!(g.grant_hint(0.0), Some('b'));
        assert!(g.is_disabled('b'));
        assert_eq!(g.grant_hint(0.0), Some('d'));

        // disabled letters cannot be typed
        for c in "bbbbb".chars() {
            g.type_letter(c);
        }
        assert_eq!(g.input(), "");

        // a submitted guess removes its letters from the candidates too
        g.type_letter('s');
        g.type_letter('l');
        g.type_letter('u');
        g.type_letter('m');
        g.type_letter('p');
        assert_eq!(g.submit(), Ok(()));
        let after = g.hint_candidates();
        for ch in "slump".chars() {
            assert!(!after.contains(&ch));
        }
        // roll 1.0 stays in range
        assert!(g.grant_hint(1.0).is_some());
        // no hints once the game is over
        g.time_out();
        assert_eq!(g.grant_hint(0.5), None);
        assert_eq!(g.status(), Status::Lost);
    }

    #[test]
    fn time_out_only_affects_running_games() {
        let mut g = Game::new("crate");
        assert!(g.time_out());
        assert_eq!(g.status(), Status::Lost);
        assert!(!g.time_out());
        assert_eq!(g.submit(), Err(SubmitError::GameOver));

        let mut g = Game::replay("crate", &["crate"]);
        assert_eq!(g.status(), Status::Won);
        assert!(!g.time_out());
        assert_eq!(g.status(), Status::Won);
    }

    #[test]
    fn replay_restores_guesses_and_ignores_invalid_ones() {
        let g = Game::replay("crate", &["slump", "zzzzz", "brick"]);
        assert_eq!(g.guesses().len(), 2);
        assert_eq!(g.guesses()[0].0, "slump");
        assert_eq!(g.guesses()[1].0, "brick");
        assert_eq!(g.input(), "");
        assert_eq!(g.status(), Status::Playing);

        let g = Game::replay("crate", &["slump", "crate", "brick"]);
        assert_eq!(g.status(), Status::Won);
        assert_eq!(g.guesses().len(), 2);
    }

    #[test]
    fn prev_date_handles_month_year_and_leap_boundaries() {
        assert_eq!(prev_date("2026-12-30"), "2026-12-29");
        assert_eq!(prev_date("2027-01-01"), "2026-12-31");
        assert_eq!(prev_date("2024-03-01"), "2024-02-29");
        assert_eq!(prev_date("2025-03-01"), "2025-02-28");
        assert_eq!(prev_date("2026-01-01"), "2025-12-31");
    }

    #[test]
    fn daily_history_upsert_and_streak() {
        let mut raw = String::new();
        raw = upsert_history(&raw, "2026-12-28", 4);
        raw = upsert_history(&raw, "2026-12-29", 3);
        raw = upsert_history(&raw, "2026-12-30", 2);
        // replaying the same day replaces its entry
        raw = upsert_history(&raw, "2026-12-30", 5);
        assert_eq!(parse_history(&raw).len(), 3);

        // today played: streak counts today and previous consecutive days
        let hist = parse_history(&raw);
        let s = daily_session(&hist, "2026-12-30");
        assert_eq!((s.streak, s.best), (3, 3));
        assert_eq!(s.average(), 4.0);

        // today not played yet: streak still alive from yesterday
        let s = daily_session(&hist, "2026-12-31");
        assert_eq!(s.streak, 3);

        // a loss breaks the streak
        let raw = upsert_history(&raw, "2026-12-30", 0);
        let s = daily_session(&parse_history(&raw), "2026-12-30");
        assert_eq!(s.streak, 0);

        // a missed day breaks the streak
        let s = daily_session(&hist, "2027-01-02");
        assert_eq!(s.streak, 0);

        // corrupted lines are ignored
        assert!(parse_history("garbage\n2026-12-30,x\n").is_empty());
    }

    #[test]
    fn hard_mode_blocks_gray_letters_and_locks_toggle() {
        let mut g = Game::new("crate");
        assert!(g.set_hard(true));
        // switching off is fine before the first guess
        assert!(g.set_hard(false));
        assert!(g.set_hard(true));
        for c in "slump".chars() {
            assert!(g.type_letter(c));
        }
        assert_eq!(g.submit(), Ok(()));
        // s, p, u are gray: typing any of them is refused immediately
        for c in ['s', 'p', 'u'] {
            assert!(!g.type_letter(c));
        }
        assert_eq!(g.input(), "");
        // backspace is unaffected and hard mode cannot be turned off mid-game
        assert!(!g.set_hard(false));
        assert!(g.is_hard());
        // remaining valid letters still type fine
        for c in "trace".chars() {
            assert!(g.type_letter(c));
        }
        assert_eq!(g.submit(), Ok(()));
        // "trace" vs "crate": t P, r C, a C, c P, e C
        assert_eq!(
            g.guesses()[1].1,
            vec![Mark::Present, Mark::Correct, Mark::Correct, Mark::Present, Mark::Correct]
        );
    }

    #[test]
    fn hard_mode_enforces_greens_yellows_and_feasibility() {
        let mut g = Game::new("crate");
        assert!(g.set_hard(true));
        for c in "trace".chars() {
            assert!(g.type_letter(c));
        }
        assert_eq!(g.submit(), Ok(()));
        // clues: _ r a _ e fixed; must include t and c in slots 0 and 3.
        // A gray-free but wrong letter at slot 0 ('s') is refused because the rest could not fit.
        assert!(!g.type_letter('s'));
        // wrong letter at a fixed green slot is refused
        assert!(g.type_letter('c'));
        assert!(!g.type_letter('x')); // slot 1 is fixed to r
        assert!(g.type_letter('r'));
        assert!(g.type_letter('a'));
        assert!(!g.type_letter('x')); // no room left for the required t
        assert!(g.type_letter('t'));
        assert!(g.type_letter('e'));
        assert_eq!(g.input(), "crate");
        assert_eq!(g.submit(), Ok(()));
        assert_eq!(g.status(), Status::Won);
        // game over: hard mode can be turned off for the next game
        assert!(g.set_hard(false));
        assert!(!g.is_hard());
    }

    #[test]
    fn hard_mode_enable_midgame_requires_prior_respect() {
        // respectful prior guesses: can enable mid-game
        let mut g = Game::new("crate");
        for c in "slump".chars() {
            g.type_letter(c);
        }
        g.submit().unwrap();
        for c in "trace".chars() {
            g.type_letter(c);
        }
        g.submit().unwrap();
        assert!(g.can_set_hard(true));
        assert!(g.set_hard(true));

        // disrespectful prior guesses: cannot enable hard mode mid-game
        let mut g = Game::new("crate");
        for c in "trace".chars() {
            g.type_letter(c);
        }
        g.submit().unwrap();
        for c in "slump".chars() {
            g.type_letter(c);
        }
        g.submit().unwrap();
        assert!(!g.can_set_hard(true));
        assert!(!g.set_hard(true));
        assert!(!g.is_hard());
    }

    #[test]
    fn hard_mode_works_for_six_and_seven_letters() {
        let mut g = Game::new("planet");
        assert!(g.set_hard(true));
        for c in "planer".chars() {
            assert!(g.type_letter(c));
        }
        assert_eq!(g.submit(), Ok(()));
        // planet vs planer: only the last letter is yellow ('t')
        // reusing 'r' (gray) is refused; 't' must be included, no longer at slot 5
        assert!(!g.type_letter('r'));
        for c in "plan".chars() {
            assert!(g.type_letter(c));
        }
        assert!(!g.type_letter('r')); // slot 4 is fixed to e (and r is gray)
        assert!(g.type_letter('e'));
        assert!(g.type_letter('t'));
        assert_eq!(g.input(), "planet");
        assert_eq!(g.submit(), Ok(()));
        assert_eq!(g.status(), Status::Won);
    }

    #[test]
    fn hard_mode_forbids_yellow_letter_in_its_wrong_position() {
        // AUDIO vs answer POINT: a/u/d gray, i yellow at slot 3, o yellow at slot 4.
        let mut g = Game::new("point");
        assert!(g.set_hard(true));
        for c in "audio".chars() {
            assert!(g.type_letter(c));
        }
        assert_eq!(g.submit(), Ok(()));
        assert_eq!(
            g.guesses()[0].1,
            vec![Mark::Absent, Mark::Absent, Mark::Absent, Mark::Present, Mark::Present]
        );
        // SPLIT puts the yellow i back at slot 3: refused before i is typed.
        for c in "spl".chars() {
            assert!(g.type_letter(c));
        }
        assert!(!g.type_letter('i'));
        assert_eq!(g.input(), "spl");
        // the same letter is accepted elsewhere (e.g. slot 0) as long as a completion stays possible
        let mut g2 = Game::new("point");
        assert!(g2.set_hard(true));
        for c in "audio".chars() {
            g2.type_letter(c);
        }
        g2.submit().unwrap();
        assert!(g2.type_letter('i'));
        assert!(g2.type_letter('p'));
        assert!(g2.type_letter('o'));
        assert!(!g2.type_letter('i')); // slot 3 again
        assert!(g2.type_letter('n'));
        assert!(g2.type_letter('t'));
        assert_eq!(g2.input(), "ipont");
        // gray letters stay blocked too
        let mut g3 = Game::new("point");
        assert!(g3.set_hard(true));
        for c in "audio".chars() {
            g3.type_letter(c);
        }
        g3.submit().unwrap();
        for c in "aud".chars() {
            assert!(!g3.type_letter(c));
        }
        assert_eq!(g3.input(), "");
    }
}
