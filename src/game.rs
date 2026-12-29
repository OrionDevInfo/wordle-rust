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
#[derive(Debug, Default, PartialEq)]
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

pub struct Game {
    answer: String,
    guesses: Vec<(String, Vec<Mark>)>,
    input: String,
    status: Status,
}

impl Game {
    pub fn new(answer: impl Into<String>) -> Self {
        Game {
            answer: answer.into(),
            guesses: Vec::new(),
            input: String::new(),
            status: Status::Playing,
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

    pub fn type_letter(&mut self, c: char) {
        let c = c.to_ascii_lowercase();
        if self.status == Status::Playing
            && self.input.len() < self.word_len()
            && c.is_ascii_lowercase()
        {
            self.input.push(c);
        }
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
}
