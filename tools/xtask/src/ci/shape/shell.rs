// SPDX-License-Identifier: Apache-2.0
//! A step's script read as lines of shell, as far as the shape needs: each
//! line without its comment, so that a command written in a comment is no
//! command. A `#` starts a comment where it starts a word outside quotes,
//! as bash reads it.

/// The characters after which a `#` starts a word.
const BOUNDS: [char; 7] = [' ', '\t', ';', '&', '|', '(', ')'];

/// Returns each line of `script` with its comment taken off.
#[must_use]
pub fn code(script: &str) -> Vec<&str> {
    script.lines().map(uncommented).collect()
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
    use super::code;

    #[test]
    fn a_comment_is_taken_off_and_a_hash_in_a_word_or_in_quotes_is_kept() {
        assert_eq!(
            code("# bash x.sh\n  run # a note\necho \"#1\" '#2' a#b\n"),
            ["", "  run ", "echo \"#1\" '#2' a#b"]
        );
    }
}
