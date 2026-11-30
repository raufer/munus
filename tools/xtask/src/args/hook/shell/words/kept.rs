// SPDX-License-Identifier: Apache-2.0
//! What a word keeps whole: a quote, read to the character that closes it,
//! and a substitution, read to its end and kept in its word as typed. A
//! word that holds a quote is marked as not typed plain.
//!
//! Single quotes keep every character. Double quotes keep all but a
//! backslash before `$`, a backtick, `"` or a backslash, and a substitution
//! inside them is one still. `$'…'` keeps all but a backslash before a
//! quote. Of a substitution, `$( … )` is read by the reader's own rules
//! (`Reader::group`), `$(( … ))` and `${ … }` by their brackets alone, and
//! backticks to the next backtick that no backslash keeps.

use super::Reader;

impl Reader<'_> {
    /// Reads to the `'` that closes a quote, every character for itself.
    pub(super) fn single(&mut self) -> Option<()> {
        let rest = self.text.get(self.at..)?;
        let quoted = rest.get(..rest.find('\'')?)?;
        self.at += quoted.len() + 1;
        let word = self.open();
        word.text.push_str(quoted);
        word.plain = false;
        Some(())
    }

    /// Reads to the `"` that closes a quote: a backslash keeps the
    /// character after it where the shell lets it, and a substitution is
    /// kept whole.
    pub(super) fn double(&mut self) -> Option<()> {
        self.open().plain = false;
        loop {
            match self.next()? {
                '"' => return Some(()),
                '\\' => match self.next()? {
                    '\n' => {}
                    kept @ ('$' | '`' | '"' | '\\') => self.put(kept),
                    other => {
                        self.put('\\');
                        self.put(other);
                    }
                },
                '$' => self.dollar()?,
                '`' => self.backticks()?,
                other => self.put(other),
            }
        }
    }

    /// Reads what follows a `$`: a substitution, to its end; a variable's
    /// name, which is left to be read as text; or nothing, and the `$` is
    /// itself.
    pub(super) fn dollar(&mut self) -> Option<()> {
        let start = self.at.saturating_sub(1);
        match self.peek() {
            Some('(') => {
                self.next();
                if self.next_if('(') {
                    self.closed('(', ')', 2)?;
                } else {
                    self.group()?;
                }
            }
            Some('{') => {
                self.next();
                self.closed('{', '}', 1)?;
            }
            Some(c) if c.is_ascii_alphanumeric() || "_@*#?$!-".contains(c) => {}
            Some(_) | None => {
                self.put('$');
                return Some(());
            }
        }
        self.expands(start);
        Some(())
    }

    /// Reads to the `'` that closes `$'…'`, where a backslash keeps a quote.
    pub(super) fn escaping(&mut self) -> Option<()> {
        self.open().plain = false;
        loop {
            match self.next()? {
                '\'' => return Some(()),
                '\\' => match self.next()? {
                    kept @ ('\'' | '\\') => self.put(kept),
                    other => {
                        self.put('\\');
                        self.put(other);
                    }
                },
                other => self.put(other),
            }
        }
    }

    /// Reads to the backtick that closes a pair, and keeps the pair in its
    /// word as typed.
    pub(super) fn backticks(&mut self) -> Option<()> {
        let start = self.at.saturating_sub(1);
        loop {
            match self.next()? {
                '`' => break,
                '\\' => {
                    self.next()?;
                }
                _ => {}
            }
        }
        self.expands(start);
        Some(())
    }

    /// Reads to the bracket that closes `open` brackets already read, by
    /// counting the two brackets alone, a backslash and a quote apart: what
    /// stands inside `$(( … ))` and `${ … }`.
    fn closed(&mut self, opens: char, closes: char, mut open: usize) -> Option<()> {
        while open > 0 {
            match self.next()? {
                c if c == opens => open += 1,
                c if c == closes => open -= 1,
                '\\' => {
                    self.next()?;
                }
                '\'' => {
                    let rest = self.text.get(self.at..)?;
                    self.at += rest.find('\'')? + 1;
                }
                _ => {}
            }
        }
        Some(())
    }
}
