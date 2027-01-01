use std::sync::OnceLock;

pub const LENGTHS: [usize; 3] = [5, 6, 7];

const DATA: [(&str, &str); 3] = [
    (
        include_str!("../data/answers-5.txt"),
        include_str!("../data/allowed-guesses-5.txt"),
    ),
    (
        include_str!("../data/answers-6.txt"),
        include_str!("../data/allowed-guesses-6.txt"),
    ),
    (
        include_str!("../data/answers-7.txt"),
        include_str!("../data/allowed-guesses-7.txt"),
    ),
];

struct WordList {
    answers: Vec<&'static str>,
    allowed: Vec<&'static str>,
}

fn parse(raw: &'static str) -> Vec<&'static str> {
    raw.split_whitespace().collect()
}

fn lists(word_len: usize) -> Option<&'static WordList> {
    static LISTS: [OnceLock<WordList>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let i = LENGTHS.iter().position(|&l| l == word_len)?;
    Some(LISTS[i].get_or_init(|| {
        let (answers, allowed) = DATA[i];
        WordList {
            answers: parse(answers),
            allowed: parse(allowed),
        }
    }))
}

pub fn answers(word_len: usize) -> &'static [&'static str] {
    lists(word_len).map_or(&[], |l| l.answers.as_slice())
}

pub fn is_valid_guess(word: &str, word_len: usize) -> bool {
    if word.len() != word_len {
        return false;
    }
    match lists(word_len) {
        Some(l) => {
            l.answers.binary_search(&word).is_ok() || l.allowed.binary_search(&word).is_ok()
        }
        None => false,
    }
}

/// The daily answer of `word_len` letters for a local `YYYY-MM-DD` date; identical for every player.
pub fn daily_answer(date: &str, word_len: usize) -> &'static str {
    let list = answers(word_len);
    if list.is_empty() {
        return "";
    }
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in format!("{date}:{word_len}").bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    list[(hash % list.len() as u64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_sorted_five_letter_lowercase() {
        for &len in &LENGTHS {
            let all = lists(len).unwrap();
            for w in all.answers.iter().chain(all.allowed.iter()) {
                assert_eq!(w.len(), len, "{w}");
                assert!(w.bytes().all(|b| b.is_ascii_lowercase()), "{w}");
            }
            assert!(all.answers.windows(2).all(|p| p[0] < p[1]));
            assert!(all.allowed.windows(2).all(|p| p[0] < p[1]));
            assert!(all.answers.len() > 2000);
        }
    }

    #[test]
    fn validates_answers_and_allowed_guesses_per_length() {
        assert!(is_valid_guess("crate", 5));
        assert!(is_valid_guess("aahed", 5));
        assert!(!is_valid_guess("zzzzz", 5));
        assert!(!is_valid_guess("abc", 5));
        assert!(!is_valid_guess("CRATE", 5));
        assert!(!is_valid_guess("crate", 6));

        for &len in &LENGTHS {
            let answer = answers(len)[0];
            assert!(is_valid_guess(answer, len));
        }
        assert!(!is_valid_guess(answers(6)[0], 5));
        assert!(!is_valid_guess(answers(7)[0], 6));
        assert!(is_valid_guess("planet", 6));
        assert!(is_valid_guess("crystal", 7));
        assert!(answers(4).is_empty());
        assert!(answers(8).is_empty());
    }

    #[test]
    fn daily_answer_is_deterministic_and_varies() {
        for &len in &LENGTHS {
            assert_eq!(daily_answer("2026-12-30", len), daily_answer("2026-12-30", len));
            let w = daily_answer("2026-12-30", len);
            assert_eq!(w.len(), len);
            assert!(answers(len).contains(&w));
            let mut distinct = std::collections::HashSet::new();
            for day in 1..=28 {
                distinct.insert(daily_answer(&format!("2026-02-{day:02}"), len));
            }
            assert!(distinct.len() > 20);
        }
        // lengths are independent
        assert_ne!(daily_answer("2026-12-30", 5), daily_answer("2026-12-30", 6));
        assert!(daily_answer("2026-12-30", 4).is_empty());
    }
}
