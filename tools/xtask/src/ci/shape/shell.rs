// SPDX-License-Identifier: Apache-2.0
//! A step's script read as lines of shell, as far as the shape needs: each
//! line without its comment, so that a command written in a comment is no
//! command, and the words of a line that say what it runs. A `#` starts a
//! comment where it starts a word outside quotes, as bash reads it.

/// The characters after which a `#` starts a word.
const BOUNDS: [char; 7] = [' ', '\t', ';', '&', '|', '(', ')'];

/// Returns each line of `script` with its comment taken off.
#[must_use]
pub fn code(script: &str) -> Vec<&str> {
    script.lines().map(uncommented).collect()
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
    use super::{code, words};

    /// A comment is taken off a script's line, and a `#` inside a word or in
    /// quotes is kept.
    ///
    /// Scenario: a script of three lines: a comment alone, a command with a
    /// comment after it, and a command whose `#` is in double quotes, in single
    /// quotes and inside a word.
    ///
    /// Expected behavior:
    /// - the lines are the empty line, the command up to its comment, and the
    ///   third line whole.
    #[test]
    fn a_comment_is_taken_off_and_a_hash_in_a_word_or_in_quotes_is_kept() {
        assert_eq!(
            code("# bash x.sh\n  run # a note\necho \"#1\" '#2' a#b\n"),
            ["", "  run ", "echo \"#1\" '#2' a#b"]
        );
    }

    /// A message in quotes names nothing, and a quoted path is a word.
    ///
    /// Scenario: a line that prints a message naming a command, and a line
    /// that runs a tool by a quoted path.
    ///
    /// Expected behavior:
    /// - the message's words are left out, and the words around it kept;
    /// - the quoted path is one word, its quotes taken off.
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
