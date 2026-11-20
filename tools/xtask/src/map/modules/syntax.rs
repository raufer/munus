// SPDX-License-Identifier: Apache-2.0
//! The few forms of Rust's syntax that the module lint reads from tokens:
//! an attribute that names a module's file or makes it a test's, a `use`
//! tree, a path in the code, and the words that open an item.

use crate::map::modules::tokens::{Located, Token};

/// Holds one path of a `use` tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leaf {
    /// The path, with a closing `self` dropped.
    pub path: Vec<String>,
    /// The name that `as` gives it.
    pub rename: Option<String>,
    /// Whether it ends in `*`, which brings every name of the path's module.
    pub glob: bool,
    /// The line of its last part, so that a path added on a line of its own
    /// in a group is a use of its own line.
    pub line: u32,
}

/// Names what an attribute says that the reader follows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attribute {
    /// `#[path = "…"]`: the file of the module it is on.
    Path(String),
    /// `#[cfg(test)]`: the module it is on is a test's.
    Test,
    /// Anything else.
    Other,
}

/// Whether the `use` at `at` is public: `pub use` or `pub(…) use`.
#[must_use]
pub fn found_public(found: &[Located], at: usize) -> bool {
    let before = |back: usize| {
        at.checked_sub(back)
            .and_then(|index| found.get(index))
            .map(|found| &found.token)
    };
    before(1) == Some(&Token::Word("pub".to_owned()))
        || (before(1) == Some(&Token::Mark(')'))
            && (2..=5).any(|back| before(back) == Some(&Token::Word("pub".to_owned()))))
}

/// Whether the name at `at` opens a path in the code: a name, then `::`,
/// and no `::` before it.
#[must_use]
pub fn starts_path(found: &[Located], at: usize) -> bool {
    found.get(at + 1).map(|found| &found.token) == Some(&Token::Path) && !after_path(found, at)
}

/// The words before an item's name that the reader records, so that a name
/// that a glob brings is found in the module that declares it.
pub const ITEMS: [&str; 8] = [
    "fn", "struct", "enum", "trait", "type", "const", "static", "union",
];

/// Whether the name at `at` follows a `::`, and so is no path's start.
fn after_path(found: &[Located], at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|index| found.get(index))
        .is_some_and(|found| found.token == Token::Path)
}

/// The end of an attribute that opens at `at`, and the path it gives when it
/// is `#[path = "…"]`.
#[must_use]
pub fn attribute(found: &[Located], at: usize) -> (usize, Attribute) {
    let mut index = at + 1;
    if found.get(index).map(|found| &found.token) == Some(&Token::Mark('!')) {
        index += 1;
    }
    if found.get(index).map(|found| &found.token) != Some(&Token::Mark('[')) {
        return (at + 1, Attribute::Other);
    }
    let start = index;
    let mut depth = 0_usize;
    while let Some(here) = found.get(index) {
        match here.token {
            Token::Mark('[') => depth += 1,
            Token::Mark(']') => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    break;
                }
            }
            Token::Word(_) | Token::Path | Token::Text(_) | Token::Mark(_) => {}
        }
        index += 1;
    }
    let inside: Vec<&Token> = found
        .get(start..index)
        .unwrap_or_default()
        .iter()
        .map(|found| &found.token)
        .collect();
    let word = |token: &Token, wanted: &str| matches!(token, Token::Word(word) if word == wanted);
    let said = match inside.as_slice() {
        [_, name, Token::Mark('='), Token::Text(path)] if word(name, "path") => {
            Attribute::Path(path.clone())
        }
        [_, cfg, Token::Mark('('), test, Token::Mark(')')]
            if word(cfg, "cfg") && word(test, "test") =>
        {
            Attribute::Test
        }
        _ => Attribute::Other,
    };
    (index + 1, said)
}

/// A path in the code that starts at `at`: names joined by `::`, where it
/// ends, and the line of its last name.
#[must_use]
pub fn path_from(found: &[Located], at: usize) -> (Vec<String>, usize, u32) {
    let mut path = Vec::new();
    let mut index = at;
    let mut line = found.get(at).map_or(0, |found| found.line);
    while let Some(Located {
        token: Token::Word(word),
        line: here,
    }) = found.get(index)
    {
        path.push(word.clone());
        line = *here;
        if found.get(index + 1).map(|found| &found.token) != Some(&Token::Path) {
            return (path, index + 1, line);
        }
        index += 2;
    }
    (path, index, line)
}

/// The paths of a `use` tree that starts at `at` under `prefix`, each with
/// the name it is given by `as` and the line of its last part, and where the
/// tree ends.
#[must_use]
pub fn use_tree(found: &[Located], at: usize, mut prefix: Vec<String>) -> (Vec<Leaf>, usize) {
    let mut index = at;
    let mut paths = Vec::new();
    let mut line = found.get(at).map_or(0, |found| found.line);
    loop {
        match found.get(index) {
            Some(Located {
                token: Token::Path, ..
            }) => index += 1,
            Some(Located {
                token: Token::Word(word),
                line: here,
            }) if word != "as" => {
                prefix.push(word.clone());
                line = *here;
                index += 1;
                if found.get(index).map(|found| &found.token) != Some(&Token::Path) {
                    break;
                }
            }
            Some(Located {
                token: Token::Mark('{'),
                ..
            }) => {
                index += 1;
                while let Some(here) = found.get(index) {
                    match here.token {
                        Token::Mark('}') => {
                            index += 1;
                            break;
                        }
                        Token::Mark(',') => index += 1,
                        Token::Word(_) | Token::Path | Token::Text(_) | Token::Mark(_) => {
                            let (inner, end) = use_tree(found, index, prefix.clone());
                            paths.extend(inner);
                            index = end.max(index + 1);
                        }
                    }
                }
                return (paths, skip_to_end(found, index));
            }
            Some(Located {
                token: Token::Mark('*'),
                line: here,
            }) => {
                paths.push(Leaf {
                    path: prefix,
                    rename: None,
                    glob: true,
                    line: *here,
                });
                return (paths, skip_to_end(found, index + 1));
            }
            Some(_) | None => break,
        }
    }
    if prefix.last().is_some_and(|last| last == "self") && prefix.len() > 1 {
        prefix.pop();
    }
    let rename = renamed(found, index);
    if rename.is_some() {
        index += 2;
    }
    paths.push(Leaf {
        path: prefix,
        rename,
        glob: false,
        line,
    });
    (paths, skip_to_end(found, index))
}

/// The name that `as` at `at` gives.
fn renamed(found: &[Located], at: usize) -> Option<String> {
    match (
        found.get(at).map(|found| &found.token),
        found.get(at + 1).map(|found| &found.token),
    ) {
        (Some(Token::Word(word)), Some(Token::Word(name))) if word == "as" => Some(name.clone()),
        _ => None,
    }
}

/// Where a `use` tree's part ends: at a `,` or `}` of the group it is in, or
/// past its `;`.
fn skip_to_end(found: &[Located], at: usize) -> usize {
    match found.get(at).map(|found| &found.token) {
        Some(Token::Mark(';')) => at + 1,
        Some(_) | None => at,
    }
}
