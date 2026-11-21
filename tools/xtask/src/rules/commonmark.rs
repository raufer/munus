// SPDX-License-Identifier: Apache-2.0
//! The blocks at the top of a text, as `CommonMark` reads them with no
//! extension: the one module of the tool that names its reader,
//! `pulldown-cmark`, which the rules `commonmark-name` and `commonmark-use`
//! hold. The rest of the tool sees a [`Block`] alone.
//!
//! No extension is on, so a table, a footnote, a definition list and a block
//! of metadata read as `CommonMark` reads their lines; the tests name each
//! extension that would read a block otherwise.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag};

/// Holds one block at the top of a text, as the tool reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A paragraph, with its text as written, its lines joined by `\n` and
    /// trimmed at both ends.
    Paragraph(String),
    /// A list, with the text of each of its items as written, from its
    /// marker on.
    List(Vec<String>),
    /// Any other block: a heading, a code block, fenced or indented, a block
    /// quote, an HTML block or a thematic break.
    Other,
}

/// Returns the blocks at the top of `text`, in their order; what stands
/// inside a block, a list's item but its own text, is no block of the top.
#[must_use]
pub fn blocks(text: &str) -> Vec<Block> {
    read(text, Options::empty())
}

/// Returns the blocks at the top of `text`, read with `options`.
fn read(text: &str, options: Options) -> Vec<Block> {
    let written = |range: Range<usize>| text.get(range).unwrap_or_default().trim().to_owned();
    let mut found = Vec::new();
    let mut depth = 0_usize;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        if let Event::Start(tag) = event {
            if depth == 0 {
                found.push(if let Tag::Paragraph = tag {
                    Block::Paragraph(written(range))
                } else if let Tag::List(_) = tag {
                    Block::List(Vec::new())
                } else {
                    Block::Other
                });
            } else if depth == 1
                && let (Tag::Item, Some(Block::List(items))) = (tag, found.last_mut())
            {
                items.push(written(range));
            }
            depth += 1;
        } else if let Event::End(_) = event {
            depth = depth.saturating_sub(1);
        } else if depth == 0 {
            // A thematic break is the one block that has no start of its own.
            found.push(Block::Other);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{Block, Options, blocks, read};

    /// Returns a paragraph of `text`.
    fn paragraph(text: &str) -> Block {
        Block::Paragraph(text.to_owned())
    }

    /// Returns a list of `items`.
    fn list(items: &[&str]) -> Block {
        Block::List(items.iter().map(|item| (*item).to_owned()).collect())
    }

    /// Each block at the top of a text is read as `CommonMark` reads it, and nothing inside one is.
    ///
    /// Scenario: a table of texts, each beside its blocks: a paragraph over two
    /// lines and one indented by two spaces; a list with an item that holds a
    /// list; an indented item under a paragraph; fences of backticks, tildes
    /// and four backticks, and one never closed; an indented code block, and
    /// an indented line that continues a paragraph; a block quote; a heading
    /// of each kind; an HTML block that runs to its closing tag, and one that
    /// ends at an empty line; a thematic break; a link's definition; no text;
    /// and a list beside a block quote that holds one. What varies is the
    /// text.
    ///
    /// Expected behavior:
    /// - each text reads as the blocks beside it.
    #[test]
    fn each_block_at_the_top_is_read_as_commonmark_reads_it_and_nothing_inside_one() {
        let cases = [
            (
                "A.\nover two.\n\n  B.",
                vec![paragraph("A.\nover two."), paragraph("B.")],
            ),
            ("- a\n  - b\n- c", vec![list(&["- a\n  - b", "- c"])]),
            ("A.\n  - y.", vec![paragraph("A."), list(&["- y."])]),
            ("```text\nScenario: x.\n```", vec![Block::Other]),
            ("~~~\nA.\n~~~", vec![Block::Other]),
            ("````\n```\nA.\n````", vec![Block::Other]),
            ("```\nA.\n\nB.", vec![Block::Other]),
            ("    Scenario: x.", vec![Block::Other]),
            (
                "A.\n    Scenario: x.",
                vec![paragraph("A.\n    Scenario: x.")],
            ),
            ("> Scenario: x.\n> - y.", vec![Block::Other]),
            (
                "# Scenario: x.\n\nScenario: y.\n---",
                vec![Block::Other, Block::Other],
            ),
            ("<pre>\n\nScenario: x.\n</pre>", vec![Block::Other]),
            (
                "<div>\n\nScenario: x.",
                vec![Block::Other, paragraph("Scenario: x.")],
            ),
            (
                "A.\n\n---\n\nB.",
                vec![paragraph("A."), Block::Other, paragraph("B.")],
            ),
            ("[a]: https://example.invalid\n\nA.", vec![paragraph("A.")]),
            ("", vec![]),
            ("- a\n\n> - b", vec![list(&["- a"]), Block::Other]),
        ];
        for (text, expected) in cases {
            assert_eq!(blocks(text), expected, "{text:?}");
        }
    }

    /// No extension is on, so no text reads as an extension would read it.
    ///
    /// Scenario: one text for each extension that would read a block
    /// otherwise: a table, a footnote's definition, under the footnotes of
    /// either kind, a block of metadata between `---` lines and one between
    /// `+++` lines, and a definition list; each beside its blocks with no
    /// extension. What varies is the extension and its text.
    ///
    /// Expected behavior:
    /// - each text reads as the blocks beside it;
    /// - each reads otherwise with its extension on, so that each row would
    ///   find it switched on.
    #[test]
    fn no_extension_is_on_so_no_text_reads_as_an_extension_would_read_it() {
        let cases = [
            (
                Options::ENABLE_TABLES,
                "| A. |\n|---|",
                vec![paragraph("| A. |\n|---|")],
            ),
            (Options::ENABLE_FOOTNOTES, "[^1]: A.", vec![]),
            (Options::ENABLE_OLD_FOOTNOTES, "[^1]: A.", vec![]),
            (
                Options::ENABLE_YAML_STYLE_METADATA_BLOCKS,
                "---\nScenario: x.\n\nB.\n---",
                vec![Block::Other, paragraph("Scenario: x."), Block::Other],
            ),
            (
                Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS,
                "+++\nA.\n+++",
                vec![paragraph("+++\nA.\n+++")],
            ),
            (
                Options::ENABLE_DEFINITION_LIST,
                "A.\n: B.",
                vec![paragraph("A.\n: B.")],
            ),
        ];
        for (option, text, expected) in cases {
            assert_eq!(blocks(text), expected, "{text:?}");
            assert_ne!(read(text, option), expected, "{text:?}");
        }
    }

    /// The extensions that change only what a block holds inline read no block otherwise.
    ///
    /// Scenario: the extensions of strikethrough, task lists, smart
    /// punctuation, a heading's attributes, mathematics, the block quotes
    /// that name a kind, superscript, subscript and wiki links, each over
    /// texts that would show them. What varies is the extension and the text.
    ///
    /// Expected behavior:
    /// - each text reads the same blocks with the extension on as with none.
    #[test]
    fn the_extensions_that_change_only_what_a_block_holds_inline_read_no_block_otherwise() {
        let options = [
            Options::ENABLE_STRIKETHROUGH,
            Options::ENABLE_TASKLISTS,
            Options::ENABLE_SMART_PUNCTUATION,
            Options::ENABLE_HEADING_ATTRIBUTES,
            Options::ENABLE_MATH,
            Options::ENABLE_GFM,
            Options::ENABLE_SUPERSCRIPT,
            Options::ENABLE_SUBSCRIPT,
            Options::ENABLE_WIKILINKS,
        ];
        let texts = [
            "~~Scenario:~~ x.",
            "Expected behavior:\n- [x] y.",
            "A \"b\" -- c.",
            "# Scenario: x {#a}\n\nScenario: y. {#b}",
            "$$\n\nScenario: x.\n\n$$",
            "> [!NOTE]\n\nScenario: x.",
            "A^b^ ~c~.",
            "[[Scenario: x]]",
        ];
        for option in options {
            for text in texts {
                assert_eq!(read(text, option), blocks(text), "{option:?} {text:?}");
            }
        }
    }

    /// The tool's manifest pins its reader of `CommonMark` exactly, under its own name, with no feature.
    ///
    /// Scenario: the tool's manifest as the tree holds it, read for every line
    /// that is no comment and names `pulldown-cmark`.
    ///
    /// Expected behavior:
    /// - one line names it, and it requires version `=0.13.6` with the
    ///   default features off and no other.
    #[test]
    fn the_tool_s_manifest_pins_its_reader_exactly_under_its_own_name_with_no_feature() {
        let named: Vec<&str> = include_str!("../../Cargo.toml")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && line.contains("pulldown-cmark"))
            .collect();

        assert_eq!(
            named,
            [r#"pulldown-cmark = { version = "=0.13.6", default-features = false }"#]
        );
    }
}
