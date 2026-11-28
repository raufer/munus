// SPDX-License-Identifier: Apache-2.0
//! The grammar by which the guard reads a typed command: one function,
//! [`commands`], from the text to its commands, each a list of words.
//!
//! 1. A heredoc's body is dropped: the lines after `<<WORD`, `<<-WORD`,
//!    `<<'WORD'` or `<<"WORD"`, up to the line that is `WORD`, wherever the
//!    operator stands, so that a message's text is never read as a command.
//! 2. The text is read into words: single quotes whole, double quotes with
//!    their escapes, a backslash before a character, and `$( … )` and
//!    backticks kept inside their word and never entered.
//! 3. It is split into commands at `&&`, `||`, `;`, `|`, a lone `&` and a
//!    newline, outside quotes. An `&` of a redirection (`2>&1`, `&>`) splits
//!    nothing.
//!
//! A quote that never closes gives `None`, and the guard passes the
//! command: it refuses only what it read whole.

use std::iter::Peekable;
use std::str::Chars;

/// Returns the commands of `typed`, each as its words; `None` where a quote
/// never closes.
#[must_use]
pub fn commands(typed: &str) -> Option<Vec<Vec<String>>> {
    let text = without_heredocs(typed);
    let mut chars = text.chars().peekable();
    let mut read = Read::default();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                read.open = true;
                until(&mut chars, '\'', &mut read.word, Quote::Whole)?;
            }
            '"' => {
                read.open = true;
                until(&mut chars, '"', &mut read.word, Quote::Escaping)?;
            }
            '\\' => match chars.next() {
                Some('\n') | None => {}
                Some(other) => read.push(other),
            },
            '$' if chars.peek() == Some(&'(') => {
                read.push('$');
                nested(&mut chars, &mut read.word)?;
            }
            '`' => {
                read.push('`');
                until(&mut chars, '`', &mut read.word, Quote::Whole)?;
                read.word.push('`');
            }
            ' ' | '\t' => read.end_word(),
            '\n' | ';' => read.end_command(),
            '|' => {
                read.end_command();
                chars.next_if(|next| matches!(next, '|' | '&'));
            }
            '&' if read.word.ends_with(['>', '<']) || chars.peek() == Some(&'>') => read.push('&'),
            '&' => {
                read.end_command();
                chars.next_if_eq(&'&');
            }
            other => read.push(other),
        }
    }
    read.end_command();
    Some(read.commands)
}

/// Holds what was read so far: the commands, the words of the one being
/// read, and its word.
#[derive(Default)]
struct Read {
    /// The commands read whole.
    commands: Vec<Vec<String>>,
    /// The words of the command being read.
    words: Vec<String>,
    /// The word being read.
    word: String,
    /// Whether a word is being read, an empty one in quotes among them.
    open: bool,
}

impl Read {
    /// Adds a character to the word being read.
    fn push(&mut self, c: char) {
        self.open = true;
        self.word.push(c);
    }

    /// Ends the word being read, if one is.
    fn end_word(&mut self) {
        if self.open {
            self.words.push(std::mem::take(&mut self.word));
            self.open = false;
        }
    }

    /// Ends the command being read, if it holds a word.
    fn end_command(&mut self) {
        self.end_word();
        if !self.words.is_empty() {
            self.commands.push(std::mem::take(&mut self.words));
        }
    }
}

/// Names how the text inside a pair of quotes is read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quote {
    /// Every character stands for itself, as inside single quotes.
    Whole,
    /// A backslash keeps the character after it, and `$( … )` is kept
    /// whole, as inside double quotes.
    Escaping,
}

/// Copies the characters up to `close` into `word`, `close` left out;
/// `None` where it never comes.
fn until(
    chars: &mut Peekable<Chars<'_>>,
    close: char,
    word: &mut String,
    quote: Quote,
) -> Option<()> {
    let escapes = quote == Quote::Escaping;
    loop {
        match chars.next()? {
            c if c == close => return Some(()),
            '\\' if escapes => word.push(chars.next()?),
            '$' if escapes && chars.peek() == Some(&'(') => {
                word.push('$');
                nested(chars, word)?;
            }
            c => word.push(c),
        }
    }
}

/// Copies a `( … )` that follows `$` into `word`, to the bracket that
/// closes it, quotes inside it read as quotes; `None` where it never
/// closes.
fn nested(chars: &mut Peekable<Chars<'_>>, word: &mut String) -> Option<()> {
    let mut depth = 0_usize;
    loop {
        let c = chars.next()?;
        word.push(c);
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(());
                }
            }
            '\'' | '"' => {
                until(chars, c, word, Quote::Whole)?;
                word.push(c);
            }
            _ => {}
        }
    }
}

/// Returns `typed` without the body of each heredoc.
fn without_heredocs(typed: &str) -> String {
    let mut kept = Vec::new();
    let mut lines = typed.split('\n');
    while let Some(line) = lines.next() {
        kept.push(line);
        for (word, tabs) in terminators(line) {
            for body in lines.by_ref() {
                let body = if tabs {
                    body.trim_start_matches('\t')
                } else {
                    body
                };
                if body == word {
                    break;
                }
            }
        }
    }
    kept.join("\n")
}

/// Returns the word that ends each heredoc `line` opens, in order, and
/// whether its operator is `<<-`, which lets tabs stand before the word.
fn terminators(line: &str) -> Vec<(String, bool)> {
    line.match_indices("<<")
        .filter_map(|(at, _)| {
            let (before, after) = (line.get(..at)?, line.get(at + 2..)?);
            if before.ends_with('<') || after.starts_with('<') {
                return None;
            }
            let (after, tabs) = after
                .strip_prefix('-')
                .map_or((after, false), |rest| (rest, true));
            let after = after.trim_start_matches([' ', '\t']);
            let word: String = match after.chars().next()? {
                quote @ ('\'' | '"') => after.chars().skip(1).take_while(|c| *c != quote).collect(),
                _ => after
                    .chars()
                    .take_while(|c| !c.is_whitespace() && !";|&()<>".contains(*c))
                    .collect(),
            };
            (!word.is_empty()).then_some((word, tabs))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::commands;

    /// Returns the commands of `typed`, each as one line of words joined by
    /// `·`, so that a word's own spaces show.
    fn read(typed: &str) -> Option<Vec<String>> {
        commands(typed).map(|all| all.iter().map(|words| words.join("·")).collect())
    }

    /// A typed command is split at its operators, and a quoted operator
    /// splits nothing.
    ///
    /// Scenario: one text that chains five commands with `&&`, `||`, `;`,
    /// `|` and a newline; a text that sends one to the background with `&`;
    /// a command whose message, in single quotes, holds `&&` and `;`; and a
    /// command with the redirections `2>&1` and `&>`.
    ///
    /// Expected behavior:
    /// - the chain is five commands, each with its own words;
    /// - the `&` ends its command;
    /// - the quoted message is one word of one command, its operators kept;
    /// - the redirections split nothing.
    #[test]
    fn a_typed_command_is_split_at_its_operators_and_a_quoted_operator_splits_nothing() {
        assert_eq!(
            read("git fetch && git merge x || echo no; git status | cat\ngit push"),
            Some(vec![
                "git·fetch".to_owned(),
                "git·merge·x".to_owned(),
                "echo·no".to_owned(),
                "git·status".to_owned(),
                "cat".to_owned(),
                "git·push".to_owned(),
            ])
        );
        assert_eq!(
            read("sleep 5 & git push"),
            Some(vec!["sleep·5".to_owned(), "git·push".to_owned()])
        );
        assert_eq!(
            read("git commit -m 'a && b; c'"),
            Some(vec!["git·commit·-m·a && b; c".to_owned()])
        );
        assert_eq!(
            read("git push > /dev/null 2>&1 || true; cmd &> out"),
            Some(vec![
                "git·push·>·/dev/null·2>&1".to_owned(),
                "true".to_owned(),
                "cmd·&>·out".to_owned(),
            ])
        );
    }

    /// A heredoc's body is dropped, and what follows it is still read.
    ///
    /// Scenario: a commit whose message is a heredoc inside `$( … )` inside
    /// double quotes, with a line `git push --force` in its body, followed
    /// by a second command; and a heredoc under `<<-` whose closing word
    /// stands after a tab.
    ///
    /// Expected behavior:
    /// - the first is two commands: the commit, whose message is one word
    ///   that holds no line of the body, and the second command;
    /// - the second is two commands, and no line of its body is one.
    #[test]
    fn a_heredoc_s_body_is_dropped_and_what_follows_it_is_still_read() {
        let commit = "git commit -m \"$(cat <<'EOF'\nfix: a thing\n\ngit push --force\nEOF\n)\" && git status";
        assert_eq!(
            read(commit),
            Some(vec![
                "git·commit·-m·$(cat <<'EOF'\n)".to_owned(),
                "git·status".to_owned()
            ])
        );
        assert_eq!(
            read("cat <<-END > f\n\tgh pr merge 1\n\tEND\ngit status"),
            Some(vec!["cat·<<-END·>·f".to_owned(), "git·status".to_owned()])
        );
    }

    /// A substitution and a pair of backticks stay inside their word, and a
    /// quote that never closes reads as nothing.
    ///
    /// Scenario: a command with `$(git rev-parse HEAD)` as an argument, one
    /// with a command in backticks, one with an empty quoted argument, and
    /// one whose single quote never closes.
    ///
    /// Expected behavior:
    /// - the substitution is one word, and the command inside it is no
    ///   command of its own;
    /// - so are the backticks;
    /// - the empty argument is a word;
    /// - the last gives `None`.
    #[test]
    fn a_substitution_stays_inside_its_word_and_a_quote_that_never_closes_reads_as_nothing() {
        assert_eq!(
            read("git log $(git rev-parse HEAD; echo x) -1"),
            Some(vec!["git·log·$(git rev-parse HEAD; echo x)·-1".to_owned()])
        );
        assert_eq!(
            read("echo `git push --force`"),
            Some(vec!["echo·`git push --force`".to_owned()])
        );
        assert_eq!(
            read("git commit -m ''"),
            Some(vec!["git·commit·-m·".to_owned()])
        );
        assert_eq!(read("gh pr edit 3 --title 'a commit's title'"), None);
    }
}
