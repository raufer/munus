// SPDX-License-Identifier: Apache-2.0
//! A step's script read as lines of shell, as far as the shape needs.
//!
//! Each line is read without its comment, so that a command written in a
//! comment is no command: a `#` starts a comment where it starts a word
//! outside quotes, as bash reads it. A line that ends in `\` goes on in the
//! next, and the two are one line. Each line knows where it stands: at the
//! top level of the script, or inside a branch, a loop, a group, a function,
//! a subshell or a command substitution that an earlier line opened, or in
//! the body of a here-document. A compound on one line, `if …; then …; fi`
//! or `( … )`, is one line at the level where it starts, and its text says
//! what it is.

/// The characters after which a `#` starts a word.
const BOUNDS: [char; 7] = [' ', '\t', ';', '&', '|', '(', ')'];

/// The words that open a level, and those that close one.
const OPENS: [&str; 6] = ["if", "for", "while", "until", "case", "{"];
const CLOSES: [&str; 4] = ["fi", "done", "esac", "}"];

/// One line of a script as bash reads it: its text, joined where a line
/// ends in `\`, without its comment and trimmed; how deep it stands; and
/// whether it is the body of a here-document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The line's text.
    pub text: String,
    /// How many levels the lines before it opened and did not close.
    pub depth: usize,
    /// Whether it is a line of a here-document's body, which is data.
    pub heredoc: bool,
}

impl Line {
    /// Whether the script runs the line at its top level: at no depth, and
    /// not as data.
    #[must_use]
    pub const fn top(&self) -> bool {
        self.depth == 0 && !self.heredoc
    }
}

/// Returns each line of `script` with its comment taken off.
#[must_use]
pub fn code(script: &str) -> Vec<&str> {
    script.lines().map(uncommented).collect()
}

/// Returns the lines of `script`, each where it stands.
#[must_use]
pub fn lines(script: &str) -> Vec<Line> {
    let mut read = Vec::new();
    let mut depth = 0_usize;
    let mut ending: Option<String> = None;
    let mut pending = String::new();
    for (raw, uncommented) in script.lines().zip(code(script)) {
        if let Some(end) = &ending {
            if raw.trim() == end {
                ending = None;
            } else {
                read.push(Line {
                    text: raw.trim().to_owned(),
                    depth,
                    heredoc: true,
                });
            }
            continue;
        }
        if let Some(head) = uncommented.trim_end().strip_suffix('\\') {
            pending.push_str(head.trim());
            pending.push(' ');
            continue;
        }
        pending.push_str(uncommented.trim());
        let text = std::mem::take(&mut pending).trim().to_owned();
        if text.is_empty() {
            continue;
        }
        let bare = unquoted(&text);
        let start = depth;
        for word in bare.split(|c: char| c.is_whitespace() || c == ';' || c == '&' || c == '|') {
            if OPENS.contains(&word) {
                depth += 1;
            } else if CLOSES.contains(&word) {
                depth = depth.saturating_sub(1);
            }
        }
        let open = bare.matches('(').count();
        let shut = bare.matches(')').count();
        depth = (depth + open).saturating_sub(shut);
        ending = bare.contains("<<").then(|| here_document(&text)).flatten();
        read.push(Line {
            text,
            depth: start,
            heredoc: false,
        });
    }
    read
}

/// The words of a line that say what it runs: a quoted string that holds a
/// space, such as a message, says nothing and is left out; the quotes of
/// any other are taken off, so that `"$RUNNER_TEMP/judge"` is a word.
#[must_use]
pub fn words(text: &str) -> Vec<String> {
    let mut kept = String::new();
    let mut quoted = String::new();
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(open) if c == open => {
                if !quoted.contains(char::is_whitespace) {
                    kept.push_str(&quoted);
                }
                quoted.clear();
                quote = None;
            }
            Some(_) => quoted.push(c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None => kept.push(c),
        }
    }
    kept.split(|c: char| c.is_whitespace() || ";|&()".contains(c))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A line with what its quotes hold taken out.
fn unquoted(text: &str) -> String {
    let mut kept = String::new();
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None => kept.push(c),
        }
    }
    kept
}

/// The word that ends the here-document that a line opens, if it opens one,
/// read from the line as written, its quotes taken off.
fn here_document(text: &str) -> Option<String> {
    let (_, after) = text.split_once("<<")?;
    if after.starts_with('<') {
        return None;
    }
    let word: String = after
        .trim_start_matches('-')
        .trim_start()
        .trim_start_matches(['\'', '"'])
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!word.is_empty()).then_some(word)
}

/// A line up to its comment, outside single and double quotes.
fn uncommented(line: &str) -> &str {
    let mut single = false;
    let mut double = false;
    let mut escaped = false;
    let mut before: Option<char> = None;
    for (at, c) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' && !single {
            escaped = true;
        } else if c == '\'' && !double {
            single = !single;
        } else if c == '"' && !single {
            double = !double;
        } else if c == '#' && !single && !double && before.is_none_or(|b| BOUNDS.contains(&b)) {
            return line.get(..at).unwrap_or(line);
        }
        before = Some(c);
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{code, lines, words};

    #[test]
    fn a_comment_is_taken_off_and_a_hash_in_a_word_or_in_quotes_is_kept() {
        assert_eq!(
            code("# bash x.sh\n  run # a note\necho \"#1\" '#2' a#b\n"),
            ["", "  run ", "echo \"#1\" '#2' a#b"]
        );
    }

    #[test]
    fn each_line_knows_its_level_and_a_continued_line_is_one() {
        let script = "a\nif ! b; then\n  exit 1\nfi\nf() {\n  c\n}\n(d\ne)\ncat <<'EOF'\nf\nEOF\ng \\\n  || h\nif x; then y; fi\n";
        let read: Vec<(String, usize, bool)> = lines(script)
            .into_iter()
            .map(|line| (line.text, line.depth, line.heredoc))
            .collect();

        let at = |text: &str, depth: usize, heredoc: bool| (text.to_owned(), depth, heredoc);
        assert_eq!(
            read,
            [
                at("a", 0, false),
                at("if ! b; then", 0, false),
                at("exit 1", 1, false),
                at("fi", 1, false),
                at("f() {", 0, false),
                at("c", 1, false),
                at("}", 1, false),
                at("(d", 0, false),
                at("e)", 1, false),
                at("cat <<'EOF'", 0, false),
                at("f", 0, true),
                at("g || h", 0, false),
                at("if x; then y; fi", 0, false),
            ]
        );
    }

    #[test]
    fn a_message_in_quotes_names_nothing_and_a_quoted_path_is_a_word() {
        assert_eq!(
            words("echo \"`cargo xtask doctor` found it\" | tee x"),
            ["echo", "tee", "x"]
        );
        assert_eq!(
            words("\"$RUNNER_TEMP/judge\" ci rules --rules \"$RUNNER_TEMP/rules.json\""),
            [
                "$RUNNER_TEMP/judge",
                "ci",
                "rules",
                "--rules",
                "$RUNNER_TEMP/rules.json"
            ]
        );
    }
}
