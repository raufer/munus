// SPDX-License-Identifier: Apache-2.0
//! What the lints read of a hub's Markdown: its prose lines outside fenced
//! code, its headings, its generated blocks, its links and its code spans.
//!
//! A generated block is a marker line `<!-- begin generated <kind> -->`, the
//! lines it holds, and `<!-- end generated <kind> -->`, each marker flush left
//! on a line of its own outside fenced code. A block never spans a heading.

/// The kind of the block that holds a hub's generated first line.
pub const LINE: &str = "line";

/// The kind of the block that holds a hub's generated map.
pub const MAP: &str = "map";

/// Returns the marker that opens a block of `kind`.
#[must_use]
pub fn begin(kind: &str) -> String {
    format!("<!-- begin generated {kind} -->")
}

/// Returns the marker that closes a block of `kind`.
#[must_use]
pub fn end(kind: &str) -> String {
    format!("<!-- end generated {kind} -->")
}

/// Holds one heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// How many `#` open it.
    pub level: usize,
    /// Its text.
    pub title: String,
    /// Its line, counted from 1.
    pub line: u32,
}

/// Holds one generated block, as the hub holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// The line of its opening marker, counted from 1.
    pub opens: u32,
    /// The index of its opening marker among the hub's lines.
    pub first: usize,
    /// The index of its closing marker; `None` when it never closes before
    /// the next heading or the end.
    pub last: Option<usize>,
}

/// Returns each line of `text` with whether it lies inside fenced code; a
/// fence's own lines count as inside.
#[must_use]
pub fn lines(text: &str) -> Vec<(&str, bool)> {
    let mut fenced = false;
    text.lines()
        .map(|line| {
            let opens =
                line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~");
            if opens {
                fenced = !fenced;
                return (line, true);
            }
            (line, fenced)
        })
        .collect()
}

/// Returns every heading outside fenced code, in order.
#[must_use]
pub fn headings(text: &str) -> Vec<Heading> {
    lines(text)
        .into_iter()
        .zip(1_u32..)
        .filter(|((_, fenced), _)| !fenced)
        .filter_map(|((line, _), number)| {
            let level = line.chars().take_while(|c| *c == '#').count();
            let title = line.get(level..)?.strip_prefix(' ')?;
            (level > 0).then(|| Heading {
                level,
                title: title.trim().to_owned(),
                line: number,
            })
        })
        .collect()
}

/// Returns the first block of `kind` in `text`, if it has one.
#[must_use]
pub fn block(text: &str, kind: &str) -> Option<Block> {
    let (begin, end) = (begin(kind), end(kind));
    let all = lines(text);
    let first = all
        .iter()
        .position(|(line, fenced)| !fenced && line.trim_end() == begin)?;
    let last = all
        .iter()
        .enumerate()
        .skip(first + 1)
        .take_while(|(_, (line, fenced))| *fenced || !line.starts_with('#'))
        .find(|(_, (line, fenced))| !fenced && line.trim_end() == end)
        .map(|(index, _)| index);
    Some(Block {
        opens: number(first),
        first,
        last,
    })
}

/// Returns the lines that a closed block holds.
#[must_use]
pub fn body<'t>(text: &'t str, block: &Block) -> Vec<&'t str> {
    let Some(last) = block.last else {
        return Vec::new();
    };
    text.lines()
        .skip(block.first + 1)
        .take(last - block.first - 1)
        .collect()
}

/// Returns `text` with the lines of each closed block of `kind` replaced by
/// `lines`, or `None` when it has no such block or it already holds them.
#[must_use]
pub fn rewritten(text: &str, kind: &str, wanted: &[String]) -> Option<String> {
    let found = block(text, kind)?;
    let last = found.last?;
    if body(text, &found) == wanted.iter().map(String::as_str).collect::<Vec<_>>() {
        return None;
    }
    let all: Vec<&str> = text.lines().collect();
    let mut out: Vec<&str> = all.iter().take(found.first + 1).copied().collect();
    out.extend(wanted.iter().map(String::as_str));
    out.extend(all.iter().skip(last).copied());
    let mut joined = out.join("\n");
    if text.ends_with('\n') {
        joined.push('\n');
    }
    Some(joined)
}

/// Returns each link target outside fenced code and code spans, with its
/// line: the text between `](` and the next `)`.
#[must_use]
pub fn links(text: &str) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    for ((line, fenced), number) in lines(text).into_iter().zip(1_u32..) {
        if fenced {
            continue;
        }
        for prose in line.split('`').step_by(2) {
            let mut rest = prose;
            while let Some(at) = rest.find("](") {
                let after = rest.get(at + 2..).unwrap_or_default();
                let target: String = after.chars().take_while(|c| *c != ')').collect();
                found.push((number, target.trim().to_owned()));
                rest = after;
            }
        }
    }
    found
}

/// Returns each code span outside fenced code, with its line.
#[must_use]
pub fn spans(text: &str) -> Vec<(u32, String)> {
    let mut found = Vec::new();
    for ((line, fenced), number) in lines(text).into_iter().zip(1_u32..) {
        if fenced {
            continue;
        }
        let parts: Vec<&str> = line.split('`').collect();
        // An odd count of backticks leaves its last part unclosed: no span.
        let closed = parts.len() - usize::from(parts.len().is_multiple_of(2));
        for span in parts.iter().take(closed).skip(1).step_by(2) {
            found.push((number, (*span).to_owned()));
        }
    }
    found
}

/// Returns each lint id outside fenced code, with its line: a capital, then
/// capitals or digits, a `-` and three digits, standing alone.
#[must_use]
pub fn ids(text: &str) -> Vec<(u32, String)> {
    lines(text)
        .into_iter()
        .zip(1_u32..)
        .filter(|((_, fenced), _)| !fenced)
        .flat_map(|((line, _), number)| ids_in(line).into_iter().map(move |id| (number, id)))
        .collect()
}

/// Returns each lint id in one line of text.
#[must_use]
pub fn ids_in(line: &str) -> Vec<String> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        .filter(|token| is_id(token))
        .map(str::to_owned)
        .collect()
}

/// Returns whether `token` has the form of a lint id.
#[must_use]
pub fn is_id(token: &str) -> bool {
    let Some((name, digits)) = token.split_once('-') else {
        return false;
    };
    name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && digits.len() == 3
        && digits.chars().all(|c| c.is_ascii_digit())
}

/// The line number, counted from 1, of the line at `index`.
fn number(index: usize) -> u32 {
    u32::try_from(index + 1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{block, body, headings, ids_in, links, rewritten, spans};

    const HUB: &str = "One line.\n\n## Rules\n\n- **A rule,** held by `MAP-001`. See [the map](map.toml).\n\n```sh\n## not a heading\n[no](link)\n```\n\n## Map\n\n<!-- begin generated map -->\n- old\n<!-- end generated map -->\n";

    /// A hub's headings outside its fences are read, each with its line.
    ///
    /// Scenario: a hub with `## Rules` at line 3, a fence of shell that holds a
    /// line that looks like a heading, and `## Map` at line 12.
    ///
    /// Expected behavior:
    /// - the headings are `Rules` at line 3 and `Map` at line 12, each of level
    ///   2, and no other.
    #[test]
    fn headings_outside_fences_are_read_with_their_lines() {
        let found: Vec<(usize, String, u32)> = headings(HUB)
            .into_iter()
            .map(|heading| (heading.level, heading.title, heading.line))
            .collect();

        assert_eq!(
            found,
            [(2, "Rules".to_owned(), 3), (2, "Map".to_owned(), 12)]
        );
    }

    /// A generated block is found, read and rewritten, and nothing else in the
    /// hub moves.
    ///
    /// Scenario: the same hub, whose generated map opens at line 14 and holds
    /// one old line; a new map of two lines; the map's own line again; and a
    /// block of the first line, which the hub does not hold.
    ///
    /// Expected behavior:
    /// - the map's block opens at line 14;
    /// - its body is the old line alone;
    /// - with the two new lines, the hub is the same but for its body;
    /// - with its own line again, it is not rewritten;
    /// - the block of the first line, which it lacks, is not rewritten.
    #[test]
    fn a_block_is_found_read_and_rewritten_and_nothing_else_moves() {
        let found = block(HUB, "map");

        assert_eq!(found.as_ref().map(|found| found.opens), Some(14));
        assert_eq!(found.map(|found| body(HUB, &found)), Some(vec!["- old"]));
        let new = rewritten(HUB, "map", &["- a".to_owned(), "- b".to_owned()]);
        assert_eq!(
            new.as_deref(),
            Some(HUB.replace("- old\n", "- a\n- b\n").as_str())
        );
        assert_eq!(rewritten(HUB, "map", &["- old".to_owned()]), None);
        assert_eq!(rewritten(HUB, "line", &[]), None);
    }

    /// A generated block that meets a heading before its end never closes.
    ///
    /// Scenario: a block of the map whose line is followed by a heading, and
    /// only then by the block's end.
    ///
    /// Expected behavior:
    /// - the block has no last line;
    /// - it is not rewritten.
    #[test]
    fn a_block_that_meets_a_heading_before_its_end_never_closes() {
        let text = "<!-- begin generated map -->\n- a\n## Next\n<!-- end generated map -->\n";

        assert_eq!(block(text, "map").and_then(|found| found.last), None);
        assert_eq!(rewritten(text, "map", &[]), None);
    }

    /// Links, code spans and lint ids are read outside fences and code.
    ///
    /// Scenario: the same hub, whose rule at line 5 holds the span `MAP-001`
    /// and a link to `map.toml`, and whose fence holds a link; a text of ids
    /// among words that only look like ids; a span left unclosed; and a link
    /// inside a code span beside a link to a page's anchor.
    ///
    /// Expected behavior:
    /// - the hub's one link is `map.toml` at line 5;
    /// - its one span is `MAP-001` at line 5;
    /// - the ids read are `MAP-001`, `TEST-016` and `KNOWN-001`, and not
    ///   `LINT-ID`, `X-1234`, `a-001` or `MAP-0010`;
    /// - the unclosed span is no span;
    /// - the one link read is `one.md#part`, at line 1, and not the one in the
    ///   code span.
    #[test]
    fn links_spans_and_ids_are_read_outside_fences_and_code() {
        assert_eq!(links(HUB), [(5, "map.toml".to_owned())]);
        assert_eq!(spans(HUB), [(5, "MAP-001".to_owned())]);
        assert_eq!(
            ids_in("(MAP-001, TEST-016) and `[KNOWN-001]`, not LINT-ID, X-1234, a-001 or MAP-0010"),
            ["MAP-001", "TEST-016", "KNOWN-001"]
        );
        assert_eq!(spans("an `unclosed span"), []);
        assert_eq!(
            links("`[not](a link)` but [this](one.md#part)"),
            [(1, "one.md#part".to_owned())]
        );
    }
}
