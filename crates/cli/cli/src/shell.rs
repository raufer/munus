// SPDX-License-Identifier: Apache-2.0
//! A literal command: `munus` and its words, each quoted only where a shell
//! would read it otherwise.
//!
//! Every next action is made of the tree's, the registry's and the words'
//! own names, which need no quotes. The one that carries a caller's words is
//! the literal retry of a refusal that asks for the same command again; each
//! of its words that holds anything but letters, digits and `_-./:,+@%` is
//! put in single quotes, which `sh`, `bash` and `zsh` all read as they are.

/// The program's name, the first word of every literal command.
pub(crate) const PROGRAM: &str = "munus";

/// Returns `word` as one word of a shell's line: bare when it holds only
/// letters, digits and `_-./:,+@%`, else in single quotes, each quote in it
/// written `'\''`.
pub(crate) fn quoted(word: &str) -> String {
    let bare = !word.is_empty()
        && word
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "_-./:,+@%".contains(letter));
    if bare {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// Returns the literal command that runs `munus` with `words`.
pub(crate) fn line<'w>(words: impl IntoIterator<Item = &'w str>) -> String {
    let mut line = PROGRAM.to_owned();
    for word in words {
        line.push(' ');
        line.push_str(&quoted(word));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{line, quoted};

    /// A word of plain characters stays bare, and any other word is put in single quotes.
    ///
    /// Scenario: six words: `unknown_name` and `--human`, of plain characters alone; and
    /// `legal hold` with a space, `it's` with a quote, the empty word, and `§12`.
    ///
    /// Expected behavior:
    /// - `unknown_name` and `--human` are written as they are;
    /// - `legal hold` is written `'legal hold'`;
    /// - `it's` is written `'it'\''s'`, its quote closed, escaped and opened again;
    /// - the empty word is written `''`;
    /// - `§12` is written `'§12'`.
    #[test]
    fn a_plain_word_stays_bare_and_any_other_is_quoted() {
        assert_eq!(quoted("unknown_name"), "unknown_name");
        assert_eq!(quoted("--human"), "--human");
        assert_eq!(quoted("legal hold"), "'legal hold'");
        assert_eq!(quoted("it's"), r"'it'\''s'");
        assert_eq!(quoted(""), "''");
        assert_eq!(quoted("§12"), "'§12'");
    }

    /// A word that `zsh` would expand is quoted.
    ///
    /// Scenario: a table of words that `zsh` reads otherwise than as they stand: `=grant`,
    /// `a=b`, `^x`, `~`, `#x`, `x*`, `!x`, `$x` and `a;b`. What varies is the word.
    ///
    /// Expected behavior:
    /// - each is written beginning with a single quote.
    #[test]
    fn a_word_that_zsh_would_expand_is_quoted() {
        for word in ["=grant", "a=b", "^x", "~", "#x", "x*", "!x", "$x", "a;b"] {
            assert!(quoted(word).starts_with('\''), "{word}");
        }
    }

    /// A literal command is the program's name and its words.
    ///
    /// Scenario: the words `describe` and `legal hold`, and no words at all.
    ///
    /// Expected behavior:
    /// - the two words give `munus describe 'legal hold'`;
    /// - no words give `munus`.
    #[test]
    fn a_line_is_the_program_and_its_words() {
        assert_eq!(
            line(["describe", "legal hold"]),
            "munus describe 'legal hold'"
        );
        assert_eq!(line([]), "munus");
    }
}
