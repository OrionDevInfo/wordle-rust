use std::sync::OnceLock;

const ANSWERS_RAW: &str = include_str!("../data/answers.txt");
const ALLOWED_RAW: &str = include_str!("../data/allowed-guesses.txt");

fn list(lock: &'static OnceLock<Vec<&'static str>>, raw: &'static str) -> &'static [&'static str] {
    lock.get_or_init(|| raw.split_whitespace().collect())
}

pub fn answers() -> &'static [&'static str] {
    static ANSWERS: OnceLock<Vec<&'static str>> = OnceLock::new();
    list(&ANSWERS, ANSWERS_RAW)
}

fn allowed() -> &'static [&'static str] {
    static ALLOWED: OnceLock<Vec<&'static str>> = OnceLock::new();
    list(&ALLOWED, ALLOWED_RAW)
}

pub fn is_valid_guess(word: &str) -> bool {
    word.len() == 5 && (answers().binary_search(&word).is_ok() || allowed().binary_search(&word).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_sorted_five_letter_lowercase() {
        for w in answers().iter().chain(allowed()) {
            assert_eq!(w.len(), 5, "{w}");
            assert!(w.bytes().all(|b| b.is_ascii_lowercase()), "{w}");
        }
        assert!(answers().windows(2).all(|p| p[0] < p[1]));
        assert!(allowed().windows(2).all(|p| p[0] < p[1]));
        assert!(answers().len() > 2000);
    }

    #[test]
    fn validates_answers_and_allowed_guesses() {
        assert!(is_valid_guess("crate"));
        assert!(is_valid_guess("aahed"));
        assert!(!is_valid_guess("zzzzz"));
        assert!(!is_valid_guess("abc"));
        assert!(!is_valid_guess("CRATE"));
    }
}
