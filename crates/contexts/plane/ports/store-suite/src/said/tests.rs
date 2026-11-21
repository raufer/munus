// SPDX-License-Identifier: Apache-2.0
//! The words a child says, as lines and back.

use super::Word;

/// Each word reads back from the line a child writes of it.
///
/// Scenario: a word of each kind, a stop whose reason runs over two lines among them, written as
/// lines and read back.
///
/// Expected behavior:
/// - each line is the word's name and its value;
/// - each reads back as the word, the stop's reason on one line.
#[test]
fn each_word_reads_back_from_the_line_a_child_writes_of_it() {
    let words = [
        Word::Opened(3),
        Word::Begun(4),
        Word::Acknowledged(4),
        Word::Stopped("`commit` answered\n`unavailable`".to_owned()),
        Word::Held(4),
    ];

    let lines: Vec<String> = words.iter().map(Word::line).collect();
    let read: Vec<Option<Word>> = lines.iter().map(|line| Word::parse(line)).collect();

    assert_eq!(
        lines,
        [
            "opened 3",
            "begun 4",
            "acknowledged 4",
            "stopped `commit` answered `unavailable`",
            "held 4"
        ]
    );
    assert_eq!(
        read,
        [
            Some(Word::Opened(3)),
            Some(Word::Begun(4)),
            Some(Word::Acknowledged(4)),
            Some(Word::Stopped("`commit` answered `unavailable`".to_owned())),
            Some(Word::Held(4)),
        ]
    );
}

/// A line that is no word of the harness reads as none.
///
/// Scenario: lines a test binary started again prints of its own, a word with no value, a word
/// whose value is no number, and a line cut by a kill.
///
/// Expected behavior:
/// - each reads as none.
#[test]
fn a_line_that_is_no_word_of_the_harness_reads_as_none() {
    let lines = [
        "running 1 test",
        "test kills::child ... ok",
        "begun",
        "acknowledged four",
        "acknowl",
        "held",
        "",
    ];

    let read: Vec<Option<Word>> = lines.iter().map(|line| Word::parse(line)).collect();

    assert_eq!(read, vec![None; 7]);
}
