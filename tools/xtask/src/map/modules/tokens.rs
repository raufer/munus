// SPDX-License-Identifier: Apache-2.0
//! Reads Rust source into the few tokens that the module lint needs: names,
//! `::`, braces, the punctuation of a `use` and of an attribute, and the text
//! of a string, each with its line. Comments are dropped, doc comments among
//! them, and so is the text of a character.

/// Names one token of Rust source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    /// A name, a keyword among them; a raw name loses its `r#`.
    Word(String),
    /// `::`.
    Path,
    /// A string's text, as written between its quotes.
    Text(String),
    /// Any other character that is not white space.
    Mark(char),
}

/// Holds one token and the line it starts on, from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    /// The token.
    pub token: Token,
    /// Its line.
    pub line: u32,
}

/// Returns the tokens of `source`.
#[must_use]
pub fn tokens(source: &str) -> Vec<Located> {
    let chars: Vec<char> = source.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    let mut line: u32 = 1;
    while let Some(&here) = chars.get(at) {
        let next = chars.get(at + 1).copied();
        let start = line;
        let (token, end) = match (here, next) {
            ('\n', _) => (None, at + 1),
            ('/', Some('/')) => (None, until(&chars, at, |c| c == '\n')),
            ('/', Some('*')) => (None, block_comment(&chars, at)),
            ('"', _) => string(&chars, at + 1, 0),
            ('r' | 'b', _) if raw_string(&chars, at).is_some() => {
                let (hashes, open) = raw_string(&chars, at).unwrap_or((0, at));
                string(&chars, open, hashes)
            }
            ('b', Some('"')) => string(&chars, at + 2, 0),
            ('b', Some('\'')) => (None, character(&chars, at + 1)),
            ('\'', _) => (None, character(&chars, at)),
            (':', Some(':')) => (Some(Token::Path), at + 2),
            (c, _) if c.is_alphabetic() || c == '_' => word(&chars, at),
            (c, _) if c.is_whitespace() || c.is_ascii_digit() => (None, at + 1),
            (c, _) => (Some(Token::Mark(c)), at + 1),
        };
        let end = end.max(at + 1);
        line = line.saturating_add(newlines(chars.get(at..end).unwrap_or_default()));
        if let Some(token) = token {
            found.push(Located { token, line: start });
        }
        at = end;
    }
    found
}

fn newlines(chars: &[char]) -> u32 {
    u32::try_from(chars.iter().filter(|&&c| c == '\n').count()).unwrap_or(u32::MAX)
}

/// The index of the first character from `at` that `stop` holds of, or the
/// end.
fn until(chars: &[char], at: usize, stop: impl Fn(char) -> bool) -> usize {
    (at..chars.len())
        .find(|&index| chars.get(index).copied().is_some_and(&stop))
        .unwrap_or(chars.len())
}

/// The end of a block comment that opens at `at`, nested ones within it.
fn block_comment(chars: &[char], at: usize) -> usize {
    let mut depth = 0_usize;
    let mut index = at;
    while index < chars.len() {
        match (chars.get(index), chars.get(index + 1)) {
            (Some('/'), Some('*')) => {
                depth += 1;
                index += 2;
            }
            (Some('*'), Some('/')) => {
                depth = depth.saturating_sub(1);
                index += 2;
                if depth == 0 {
                    return index;
                }
            }
            _ => index += 1,
        }
    }
    chars.len()
}

/// Where a raw string that opens at `at` (`r"`, `r#"`, `br#"`) has its text
/// start, and how many `#` close it.
fn raw_string(chars: &[char], at: usize) -> Option<(usize, usize)> {
    let mut index = at;
    if chars.get(index) == Some(&'b') {
        index += 1;
    }
    if chars.get(index) != Some(&'r') {
        return None;
    }
    if index > 0
        && chars
            .get(at.wrapping_sub(1))
            .is_some_and(|c| c.is_alphanumeric() || *c == '_')
    {
        return None;
    }
    index += 1;
    let hashes = until(chars, index, |c| c != '#') - index;
    (chars.get(index + hashes) == Some(&'"')).then_some((hashes, index + hashes + 1))
}

/// A string whose text starts at `open` and that `hashes` hashes close, or
/// none for an ordinary one, where `\` escapes.
fn string(chars: &[char], open: usize, hashes: usize) -> (Option<Token>, usize) {
    let mut index = open;
    while let Some(&c) = chars.get(index) {
        if c == '\\' && hashes == 0 {
            index += 2;
            continue;
        }
        if c == '"' && (index + 1..=index + hashes).all(|at| chars.get(at) == Some(&'#')) {
            let text: String = chars.get(open..index).unwrap_or_default().iter().collect();
            return (Some(Token::Text(text)), index + 1 + hashes);
        }
        index += 1;
    }
    (None, chars.len())
}

/// The end of a character that opens at `at`, or of a lifetime, which is a
/// quote and a name with no closing quote.
fn character(chars: &[char], at: usize) -> usize {
    match (chars.get(at + 1), chars.get(at + 2)) {
        (Some('\\'), _) => until(chars, at + 3, |c| c == '\'') + 1,
        (Some(_), Some('\'')) => at + 3,
        (Some(_) | None, _) => at + 1,
    }
}

/// A name that starts at `at`, a raw one without its `r#`.
fn word(chars: &[char], at: usize) -> (Option<Token>, usize) {
    let from = match (chars.get(at), chars.get(at + 1), chars.get(at + 2)) {
        (Some('r'), Some('#'), Some(c)) if c.is_alphabetic() || *c == '_' => at + 2,
        _ => at,
    };
    let end = until(chars, from, |c| !(c.is_alphanumeric() || c == '_'));
    let text: String = chars.get(from..end).unwrap_or_default().iter().collect();
    (Some(Token::Word(text)), end)
}

#[cfg(test)]
mod tests {
    use super::{Token, tokens};

    /// The names of `source`, each with its line.
    fn words(source: &str) -> Vec<(String, u32)> {
        tokens(source)
            .into_iter()
            .filter_map(|found| match found.token {
                Token::Word(word) => Some((word, found.line)),
                Token::Path | Token::Text(_) | Token::Mark(_) => None,
            })
            .collect()
    }

    /// Comments, strings and characters hold no name, a lifetime is a name, and lines are kept.
    ///
    /// Scenario: a source whose `crate::` paths sit in a line comment, a
    /// nested block comment, a string and a raw string with quotes inside,
    /// beside a function with lifetimes, a character, and a `use` of a raw
    /// name on its eighth line.
    ///
    /// Expected behavior:
    /// - the names are the function's, its lifetimes' and its types', each
    ///   `let` and `_`, and the last `use` with `crate` and `gen` without its
    ///   `r#`, each at the line it is on.
    #[test]
    fn comments_strings_characters_and_lifetimes_hide_no_name_and_keep_the_lines() {
        let source = "// use crate::a;\n/* use crate::b; /* nested */ */\nfn f<'a>(x: &'a str) -> char {\n    let _ = \"crate::c\";\n    let _ = r#\"crate::d \"quoted\" \"#;\n    'x'\n}\nuse crate::r#gen;\n";

        assert_eq!(
            words(source),
            [
                ("fn", 3),
                ("f", 3),
                ("a", 3),
                ("x", 3),
                ("a", 3),
                ("str", 3),
                ("char", 3),
                ("let", 4),
                ("_", 4),
                ("let", 5),
                ("_", 5),
                ("use", 8),
                ("crate", 8),
                ("gen", 8),
            ]
            .map(|(word, line)| (word.to_owned(), line))
        );
    }

    /// A string keeps its text.
    ///
    /// Scenario: a `#[path]` attribute that names a file, and on the next line
    /// the `mod` it is on.
    ///
    /// Expected behavior:
    /// - one token is the string's text, `other.rs`;
    /// - the last token is on the second line.
    #[test]
    fn a_string_keeps_its_text() {
        let found = tokens("#[path = \"other.rs\"]\nmod a;");

        assert!(
            found
                .iter()
                .any(|found| found.token == Token::Text("other.rs".to_owned()))
        );
        assert_eq!(found.last().map(|found| found.line), Some(2));
    }
}
