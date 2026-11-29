// SPDX-License-Identifier: Apache-2.0
//! The grammar words of the shell: each word that bash or zsh reserves and
//! that is no builtin of either ([`WORDS`]). At one of them, as a
//! command's first word, typed plain, the guard stops reading.
//!
//! A shell reads such a word as its grammar and never as a command's name:
//! it opens, closes or joins a compound command, negates one or times one.
//! So the words after it are no simple command of the typed text.
//!
//! The table is taken by the rule from the two shells' own lists, with
//! bash 3.2 and zsh 5.9: their reserved words (bash's `compgen -k`, zsh's
//! `reswords`) less their builtins (`compgen -b`, zsh's `builtins`). Seven
//! words that zsh reserves are builtins too, `declare`, `export`, `float`,
//! `integer`, `local`, `readonly` and `typeset`, and are no words of the
//! table: like every builtin, each is a command like any other.

/// The table.
pub const WORDS: [&str; 26] = [
    "!",
    "[[",
    "]]",
    "case",
    "coproc",
    "do",
    "done",
    "elif",
    "else",
    "end",
    "esac",
    "fi",
    "for",
    "foreach",
    "function",
    "if",
    "in",
    "nocorrect",
    "repeat",
    "select",
    "then",
    "time",
    "until",
    "while",
    "{",
    "}",
];
