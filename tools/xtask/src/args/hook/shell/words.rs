// SPDX-License-Identifier: Apache-2.0
//! The typed text read once, by the shell's tokens, into simple commands:
//! one function, [`commands`].
//!
//! The reader goes over the text a character at a time, and each character
//! is part of a word, of a comment or of an operator.
//!
//! - **A word** is plain text and what quotes keep whole: `'…'`, `"…"`,
//!   `$'…'`, a backslash before a character. A substitution, `$( … )`,
//!   `$(( … ))`, `${ … }` or backticks, is read to its end and kept in its
//!   word as typed: it is never entered for commands to judge, and its word
//!   is marked as one that the shell expands ([`Word::fixed`] is false), as
//!   a word that holds `$NAME` or opens with `~` is. Inside `$( … )` the
//!   same reader runs, since only it knows where a quote, a comment or a
//!   heredoc there ends; inside `$(( … ))` only brackets count, and `<<`
//!   shifts.
//! - **A comment** opens with `#` where a word would start, and runs to the
//!   end of its line.
//! - **An operator** ends a word. `;`, `&`, `|`, their doubles and a newline
//!   end a simple command. `<`, `>` and their forms are a redirection: the
//!   operator, a file's number before it and the word after it are no words
//!   of the command. `<<` and `<<-` name a heredoc: its body, from the start
//!   of the next line to the line that is its word, is skipped; `<<<` gives
//!   a word as input, and names none.
//!
//! **Where the reading cannot go on, it stops,** and the commands read
//! whole before that place are returned: at a parenthesis, which opens or
//! closes a group, and at a quote or a substitution that never closes. The
//! guard judges what was read whole, and the rest passes. A shell that
//! reads a line at a time, as bash does, runs every line before the one it
//! cannot read.

mod kept;

/// How deep a substitution may stand inside others before the text counts as
/// one that cannot be read.
const DEEPEST: usize = 32;

/// Holds one word of a simple command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// Its text, the quotes taken off; a substitution stays as typed.
    pub text: String,
    /// Whether the shell passes the text as it stands: false where the word
    /// holds a substitution or a variable, or opens with `~`.
    pub fixed: bool,
    /// Whether it was typed with no quote and no backslash: only such a
    /// word is one that a shell reserves.
    pub plain: bool,
}

/// Returns the simple commands of `typed` that were read whole, each as its
/// words: all of them, or those before the place where the reading stopped,
/// which is the first parenthesis, or the quote or the substitution that
/// never closes.
#[must_use]
pub fn commands(typed: &str) -> Vec<Vec<Word>> {
    let mut reader = Reader {
        text: typed,
        at: 0,
        depth: 0,
        frame: Frame::default(),
    };
    // Read to its end or not, the commands read whole are the answer.
    let _ = reader.run();
    reader.frame.commands
}

/// Names what the word after a redirection's operator is.
#[derive(Clone, Copy)]
enum Target {
    /// A file, a number or a here-string: no word of the command.
    File,
    /// A heredoc's closing word; `tabs` where tabs may stand before it.
    Heredoc { tabs: bool },
}

/// Holds what is read at one level: the top, or one substitution.
#[derive(Default)]
struct Frame {
    /// The commands read whole.
    commands: Vec<Vec<Word>>,
    /// The words of the command being read.
    words: Vec<Word>,
    /// The word being read, if one is.
    word: Option<Word>,
    /// What the next word is, after a redirection's operator.
    target: Option<Target>,
    /// The heredocs whose bodies open at the next line: each closing word,
    /// and whether tabs may stand before it.
    heredocs: Vec<(String, bool)>,
}

impl Frame {
    /// Ends the word being read, if one is: a word of the command, or what
    /// the redirection before it takes.
    fn end_word(&mut self) {
        let Some(word) = self.word.take() else {
            return;
        };
        match self.target.take() {
            None => self.words.push(word),
            Some(Target::File) => {}
            Some(Target::Heredoc { tabs }) => self.heredocs.push((word.text, tabs)),
        }
    }

    /// Ends the command being read, if it holds a word.
    fn end_command(&mut self) {
        self.end_word();
        self.target = None;
        if !self.words.is_empty() {
            self.commands.push(std::mem::take(&mut self.words));
        }
    }
}

/// Holds the text, where the reading stands in it, and what was read.
struct Reader<'a> {
    /// The typed text.
    text: &'a str,
    /// The byte the reading stands at.
    at: usize,
    /// How many substitutions the reading stands inside.
    depth: usize,
    /// What is read at this level.
    frame: Frame,
}

impl Reader<'_> {
    /// Reads from where it stands: at the top, to the end of the text or to
    /// a parenthesis; inside a substitution, to the bracket that closes it.
    /// `None` where a quote or a substitution never closes: the command
    /// being read is then left unended.
    fn run(&mut self) -> Option<()> {
        while let Some(c) = self.next() {
            match c {
                '\\' => match self.next() {
                    Some('\n') | None => {}
                    Some(kept) => {
                        self.put(kept);
                        self.open().plain = false;
                    }
                },
                '\'' => self.single()?,
                '"' => self.double()?,
                '$' if self.next_if('\'') => self.escaping()?,
                '$' => self.dollar()?,
                '`' => self.backticks()?,
                '#' if self.frame.word.is_none() => self.comment(),
                ' ' | '\t' => self.frame.end_word(),
                '\n' => {
                    self.frame.end_command();
                    self.bodies();
                }
                ';' => self.frame.end_command(),
                '&' if self.peek() == Some('>') => self.redirection('&'),
                '&' => {
                    self.frame.end_command();
                    self.next_if('&');
                }
                '|' => {
                    self.frame.end_command();
                    let _ = self.next_if('|') || self.next_if('&');
                }
                '<' | '>' => self.redirection(c),
                '(' | ')' if self.depth == 0 => {
                    // A group: the command being read is not one, and the
                    // rest is not read.
                    self.frame.words.clear();
                    self.frame.word = None;
                    return Some(());
                }
                '(' => self.group()?,
                ')' => return Some(()),
                '~' if self.frame.word.is_none() => {
                    self.put('~');
                    self.open().fixed = false;
                }
                other => self.put(other),
            }
        }
        self.frame.end_command();
        (self.depth == 0).then_some(())
    }

    /// Returns the character the reading stands at.
    fn peek(&self) -> Option<char> {
        self.text.get(self.at..)?.chars().next()
    }

    /// Returns the character the reading stands at, and steps past it.
    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    /// Steps past `wanted` where the reading stands at it, and says so.
    fn next_if(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.at += wanted.len_utf8();
        }
        found
    }

    /// Returns the word being read, opening one where none is.
    fn open(&mut self) -> &mut Word {
        self.frame.word.get_or_insert_with(|| Word {
            text: String::new(),
            fixed: true,
            plain: true,
        })
    }

    /// Adds a character to the word being read.
    fn put(&mut self, c: char) {
        self.open().text.push(c);
    }

    /// Adds the text from the byte `start` to where the reading stands, as
    /// typed, to the word being read, and marks the word as one that the
    /// shell expands.
    fn expands(&mut self, start: usize) {
        let typed = self.text.get(start..self.at).unwrap_or_default();
        let word = self.open();
        word.text.push_str(typed);
        word.fixed = false;
    }

    /// Reads a `( … )` whose first bracket was read, to the bracket that
    /// closes it, by the reader's own rules and aside from the words being
    /// read.
    fn group(&mut self) -> Option<()> {
        if self.depth == DEEPEST {
            return None;
        }
        let outer = std::mem::take(&mut self.frame);
        self.depth += 1;
        let read = self.run();
        self.depth -= 1;
        self.frame = outer;
        read
    }

    /// Steps to the end of the line, which a comment runs to.
    fn comment(&mut self) {
        let rest = self.text.get(self.at..).unwrap_or_default();
        self.at += rest.find('\n').unwrap_or(rest.len());
    }

    /// Reads a redirection's operator, whose first character, `first`, was
    /// read: a number just before it is its file's and no word, and the
    /// word after it is its target.
    fn redirection(&mut self, first: char) {
        let numbered = |word: &Word| {
            !word.text.is_empty() && word.text.bytes().all(|byte| byte.is_ascii_digit())
        };
        if self.frame.word.as_ref().is_some_and(numbered) {
            self.frame.word = None;
        }
        self.frame.end_word();
        let mut target = Target::File;
        match first {
            '&' => {
                self.next();
                self.next_if('>');
            }
            '>' => {
                let _ = self.next_if('>') || self.next_if('&') || self.next_if('|');
            }
            _ => {
                if self.next_if('<') {
                    // `<<<` gives a word as input; `<<` and `<<-` a heredoc.
                    if !self.next_if('<') {
                        target = Target::Heredoc {
                            tabs: self.next_if('-'),
                        };
                    }
                } else {
                    let _ = self.next_if('&') || self.next_if('>');
                }
            }
        }
        self.frame.target = Some(target);
    }

    /// Steps past the body of each heredoc that the line just ended named:
    /// the lines up to the one that is its closing word, or to the end of
    /// the text where none is.
    fn bodies(&mut self) {
        let text = self.text;
        for (word, tabs) in std::mem::take(&mut self.frame.heredocs) {
            while let Some(rest) = text.get(self.at..).filter(|rest| !rest.is_empty()) {
                let line = rest.split('\n').next().unwrap_or(rest);
                self.at += (line.len() + 1).min(rest.len());
                let line = if tabs {
                    line.trim_start_matches('\t')
                } else {
                    line
                };
                if line == word {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::commands;

    /// Returns the commands of `typed`, each as one line of words joined by
    /// `·`, so that a word's own spaces show; a word that the shell expands
    /// ends with `…`.
    fn read(typed: &str) -> Vec<String> {
        let shown = |word: &super::Word| {
            let mark = if word.fixed { "" } else { "…" };
            format!("{}{mark}", word.text)
        };
        commands(typed)
            .iter()
            .map(|words| words.iter().map(shown).collect::<Vec<_>>().join("·"))
            .collect::<Vec<_>>()
    }

    /// A typed text is split into simple commands at its operators, and a
    /// quoted operator splits nothing.
    ///
    /// Scenario: one text that chains six commands with `&&`, `||`, `;`,
    /// `|` and a newline; one with `&`, `|&` and no space about them; and a
    /// command whose message, in single quotes, holds `&&` and `;`.
    ///
    /// Expected behavior:
    /// - the chain is six commands, each with its own words;
    /// - each operator without a space ends its command;
    /// - the quoted message is one word of one command, its operators kept.
    #[test]
    fn a_typed_text_is_split_at_its_operators_and_a_quoted_operator_splits_nothing() {
        assert_eq!(
            read("git fetch && git merge x || echo no; git status | cat\ngit push"),
            vec![
                "git·fetch".to_owned(),
                "git·merge·x".to_owned(),
                "echo·no".to_owned(),
                "git·status".to_owned(),
                "cat".to_owned(),
                "git·push".to_owned(),
            ]
        );
        assert_eq!(
            read("sleep 5&git push|&cat;git status"),
            vec![
                "sleep·5".to_owned(),
                "git·push".to_owned(),
                "cat".to_owned(),
                "git·status".to_owned(),
            ]
        );
        assert_eq!(
            read("git commit -m 'a && b; c'"),
            vec!["git·commit·-m·a && b; c".to_owned()]
        );
    }

    /// A redirection, with its file's number and its target, is no word of
    /// its command, and a word given as input names no heredoc.
    ///
    /// Scenario: a push with redirections before, between and after its
    /// words, in each form: to a file, to a file's number, of both streams,
    /// appended, from a file, and a word given as input (`<<<`); a word
    /// that ends in digits before a redirection; and a command given the
    /// word `EOF` as input, with a push on the next line and `EOF` on the
    /// line after it.
    ///
    /// Expected behavior:
    /// - the push's words are `git`, `push`, `origin` and `main`, and the
    ///   command after it is read;
    /// - the word that ends in digits is a word;
    /// - the push on the line after `<<<` is a command, and so is the last
    ///   line: no body was skipped.
    #[test]
    fn a_redirection_with_its_number_and_its_target_is_no_word_of_its_command() {
        assert_eq!(
            read(
                "git push 2>&1 origin > /dev/null main 2>>log &>all </dev/null <<<text; cmd &> out"
            ),
            vec!["git·push·origin·main".to_owned(), "cmd".to_owned()]
        );
        assert_eq!(read("echo a2 >f"), vec!["echo·a2".to_owned()]);
        assert_eq!(
            read("cat <<<EOF\ngit push --force\nEOF"),
            vec![
                "cat".to_owned(),
                "git·push·--force".to_owned(),
                "EOF".to_owned()
            ]
        );
    }

    /// A heredoc is read where the shell reads one, its body is skipped, and
    /// what follows it is still read.
    ///
    /// Scenario: a commit whose message is a heredoc inside `$( … )` inside
    /// double quotes, whose body holds an apostrophe and a line
    /// `git push --force`, followed by a second command; a heredoc under
    /// `<<-` whose closing word stands after a tab; a heredoc with a command
    /// after it on the operator's own line; and `<<` inside double quotes
    /// and inside `$(( … ))`, each followed by a command on the next line.
    ///
    /// Expected behavior:
    /// - the first is two commands: the commit, whose message is one word
    ///   that the shell expands, and the second command;
    /// - the second is two commands, and no line of its body is one;
    /// - in the third, the command on the operator's line and the command
    ///   after the body are both read;
    /// - a `<<` inside quotes or inside `$(( … ))` opens no heredoc: the
    ///   command on the next line is read.
    #[test]
    fn a_heredoc_is_read_where_the_shell_reads_one_and_what_follows_it_is_still_read() {
        let commit = "git commit -m \"$(cat <<'EOF'\nfix: it's a thing\n\ngit push --force\nEOF\n)\" && git status";
        assert_eq!(
            read(commit),
            vec![
                "git·commit·-m·$(cat <<'EOF'\nfix: it's a thing\n\ngit push --force\nEOF\n)…"
                    .to_owned(),
                "git·status".to_owned()
            ]
        );
        assert_eq!(
            read("cat <<-END > f\n\tgh pr merge 1\n\tEND\ngit status"),
            vec!["cat".to_owned(), "git·status".to_owned()]
        );
        assert_eq!(
            read("cat <<E; git fetch\ngit push --force\nE\ngit status"),
            vec![
                "cat".to_owned(),
                "git·fetch".to_owned(),
                "git·status".to_owned()
            ]
        );
        assert_eq!(
            read("echo \"1 << 2\"\ngit push"),
            vec!["echo·1 << 2".to_owned(), "git·push".to_owned()]
        );
        assert_eq!(
            read("x=$((1<<2))\ngit push"),
            vec!["x=$((1<<2))…".to_owned(), "git·push".to_owned()]
        );
    }

    /// A comment runs to the end of its line, whatever it holds, and `#`
    /// inside a word opens none.
    ///
    /// Scenario: a push followed by a comment that holds an apostrophe; a
    /// command followed by a comment that holds `&&` and a push; a word
    /// that holds `#`; a comment after `;`, with a command on the next
    /// line; and a comment inside `$( … )` that holds a closing bracket.
    ///
    /// Expected behavior:
    /// - the first is the push alone, read whole;
    /// - the second is the one command, and the push in its comment is none;
    /// - the word keeps its `#`;
    /// - the command on the line after a comment is read;
    /// - the substitution ends at the bracket after its comment's line.
    #[test]
    fn a_comment_runs_to_the_end_of_its_line_and_a_hash_inside_a_word_opens_none() {
        assert_eq!(
            read("git push --force # it's fine"),
            vec!["git·push·--force".to_owned()]
        );
        assert_eq!(
            read("echo ok # && git push --force"),
            vec!["echo·ok".to_owned()]
        );
        assert_eq!(read("echo a#b"), vec!["echo·a#b".to_owned()]);
        assert_eq!(
            read("echo c;# gh pr merge 1\ngit status"),
            vec!["echo·c".to_owned(), "git·status".to_owned()]
        );
        assert_eq!(
            read("echo $(date # not the end )\n) ; git status"),
            vec![
                "echo·$(date # not the end )\n)…".to_owned(),
                "git·status".to_owned()
            ]
        );
    }

    /// A substitution stays inside its word, which is marked as one the
    /// shell expands, and a quote keeps its word whole.
    ///
    /// Scenario: commands with `$( … )`, backticks, `${ … }` and a variable
    /// as arguments, the same variable inside single quotes, a word that
    /// opens with `~`, a word glued from quoted parts, an empty quoted
    /// word, and `$'…'` with an escaped apostrophe.
    ///
    /// Expected behavior:
    /// - each substitution is one word, marked, and the command inside it is
    ///   no command of its own;
    /// - the variable and the `~` mark their words, and the quoted variable
    ///   does not;
    /// - the glued word is one word, the empty word is a word, and the
    ///   escaped apostrophe is kept.
    #[test]
    fn a_substitution_stays_inside_its_word_and_a_quote_keeps_its_word_whole() {
        assert_eq!(
            read("git log $(git rev-parse HEAD; echo x) -1 `git push --force` ${UNSET:-a b}"),
            vec![
                "git·log·$(git rev-parse HEAD; echo x)…·-1·`git push --force`…·${UNSET:-a b}…"
                    .to_owned()
            ]
        );
        assert_eq!(
            read("cd \"$CLONE\" '$CLONE' ~/clone a~b"),
            vec!["cd·$CLONE…·$CLONE·~/clone…·a~b".to_owned()]
        );
        assert_eq!(
            read("git commit -m a\"b c\"'d e'f '' $'it\\'s'"),
            vec!["git·commit·-m·ab cd ef··it's".to_owned()]
        );
    }

    /// At a quote or a substitution that never closes the reading stops,
    /// and the commands read whole before it are returned.
    ///
    /// Scenario: a status and a push on two lines, then a third line on
    /// which something never closes, in each kind: a single quote, a double
    /// quote, `$'`, `$(`, a backtick, `${` and `$((`; a push and, on its own
    /// line after `;`, a command with a quote that never closes; a heredoc
    /// inside a `$(` that never closes; and a text whose first command
    /// holds the quote.
    ///
    /// Expected behavior:
    /// - each of the first gives the two commands of the lines before;
    /// - the push before the `;` is given, and the command that holds the
    ///   quote is not;
    /// - the text whose first command never closes gives no command.
    #[test]
    fn at_a_quote_that_never_closes_the_reading_stops_and_what_was_read_whole_is_returned() {
        for open in ["'", "\"", "$'", "$(", "`", "${", "$(("] {
            let typed = format!("git status\ngit push --force\necho {open}never closes\ngit fetch");
            assert_eq!(
                read(&typed),
                vec!["git·status".to_owned(), "git·push·--force".to_owned()],
                "{open}"
            );
        }
        assert_eq!(
            read("git push --force; echo \"never closes"),
            vec!["git·push·--force".to_owned()]
        );
        assert_eq!(
            read("git push\necho $(cat <<E\nbody\nE\n"),
            vec!["git·push".to_owned()]
        );
        assert_eq!(
            read("gh pr edit 3 --title 'a commit's title' && git push --force"),
            Vec::<String>::new()
        );
    }

    /// At a parenthesis the reading stops, and the commands read whole
    /// before it are returned.
    ///
    /// Scenario: a command followed by a group that holds a push; a group
    /// first; a function's definition; and an array's.
    ///
    /// Expected behavior:
    /// - the first gives the one command before the group;
    /// - the others give no command: the words before the parenthesis are
    ///   no simple command, and nothing after it is read.
    #[test]
    fn at_a_parenthesis_the_reading_stops_and_what_was_read_whole_is_returned() {
        assert_eq!(
            read("git status; (cd /tmp && git push --force); git push --force"),
            vec!["git·status".to_owned()]
        );
        for typed in [
            "(git push --force)",
            "f() { git push --force; }; f",
            "a=(1 2); git push --force",
        ] {
            assert_eq!(read(typed), Vec::<String>::new(), "{typed}");
        }
    }
}
