// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller gives and on what a refusal gives back, so
//! that no line is answered slowly or at a length the caller chose.

/// The most words that a line holds after the program's name; a longer line
/// is refused at once, before any search, so that the reader's work is
/// bounded by `WORDS` times [`ARGUMENT`].
pub const WORDS: usize = 64;

/// The most characters that a word of the line holds; a longer word is
/// refused before any search. A leaf's declared text may bound its own
/// parameters lower, as `describe`'s `name` does.
pub const ARGUMENT: usize = 128;

/// The most characters of the caller's own text that a refusal carries in
/// one place; a longer text is cut there, and [`MARK`] says that it was.
pub const ECHO: usize = 128;

/// What ends a text that was cut.
pub const MARK: char = '…';

/// The most bytes that the line of any output but a success holds, its
/// newline aside; the census holds every line it runs to it.
pub const REFUSAL: usize = 4_096;

/// Returns `text`, or its first [`ECHO`] characters and [`MARK`] when it is longer.
pub(crate) fn cut(text: &str) -> String {
    match text.char_indices().nth(ECHO) {
        Some((end, _)) => format!("{}{MARK}", text.get(..end).unwrap_or_default()),
        None => text.to_owned(),
    }
}

/// Returns whether `words` are more than a line may hold, or one of them longer than a word may be.
pub(crate) fn past(words: &[&str]) -> bool {
    words.len() > WORDS || words.iter().any(|word| too_long(word))
}

/// Returns whether `word` is longer than a word of the line may be.
pub(crate) fn too_long(word: &str) -> bool {
    word.chars().nth(ARGUMENT).is_some()
}

#[cfg(test)]
mod tests {
    use super::{ARGUMENT, ECHO, WORDS, cut, past, too_long};

    #[test]
    fn a_text_past_the_echo_is_cut_and_marked_and_a_shorter_one_is_kept() {
        let long = "é".repeat(ECHO + 5);
        let cut_long = cut(&long);
        assert_eq!(cut_long.chars().count(), ECHO + 1);
        assert!(cut_long.ends_with('…'));
        assert_eq!(cut(&"é".repeat(ECHO)), "é".repeat(ECHO));
    }

    #[test]
    fn a_word_past_the_argument_s_bound_is_too_long() {
        assert!(!too_long(&"a".repeat(ARGUMENT)));
        assert!(too_long(&"a".repeat(ARGUMENT + 1)));
    }

    #[test]
    fn a_line_past_the_bound_on_words_or_on_a_word_is_past() {
        let word = "a".repeat(ARGUMENT);
        assert!(!past(&vec![word.as_str(); WORDS]));
        assert!(past(&vec!["a"; WORDS + 1]));
        assert!(past(&["a", &"a".repeat(ARGUMENT + 1)]));
    }
}
