// SPDX-License-Identifier: Apache-2.0
//! The shell's own words: those that the shell itself acts on at a
//! command's start, other than `cd`, at which the guard stops reading
//! ([`WORDS`]).
//!
//! The table is taken from the two shells' own lists, with bash 3.2 and
//! zsh 5.9: their reserved words (bash's `compgen -k`, zsh's `reswords`)
//! and their builtins (`compgen -b`, zsh's `builtins`).
//!
//! It holds every reserved word of either shell, since a shell reads each
//! as its grammar and not as a command's name. Then it holds each builtin
//! of either of which its shell's own text, bash's `help` or zsh's page of
//! its builtins, says that it changes, in any of its forms, the shell which
//! reads the commands after it: its folder; its variables and options,
//! `printf` among them, since its `-v` sets a variable; its names for
//! commands. And it holds those that run their own words as a command, or
//! end the reading.
//!
//! A builtin that changes nothing of that, such as `echo`, is no word of
//! the table: it is read as a program is. Neither are the builtins of the
//! line editor, of completion and of the history, such as `bind`,
//! `complete` and `fc`: what they run or set, they run or set at a key, for
//! a completion or from the history.

/// The table, a clause of the module's text after another.
pub const WORDS: [&str; 82] = [
    // The reserved words of either shell.
    "!",
    "[[",
    "]]",
    "{",
    "}",
    "case",
    "coproc",
    "declare",
    "do",
    "done",
    "elif",
    "else",
    "end",
    "esac",
    "export",
    "fi",
    "float",
    "for",
    "foreach",
    "function",
    "if",
    "in",
    "integer",
    "local",
    "nocorrect",
    "readonly",
    "repeat",
    "select",
    "then",
    "time",
    "typeset",
    "until",
    "while",
    // The builtins that change the shell's folder.
    "chdir",
    "popd",
    "pushd",
    // Those that change its variables and options.
    "emulate",
    "getln",
    "getopts",
    "let",
    "print",
    "printf",
    "private",
    "read",
    "set",
    "setopt",
    "shift",
    "shopt",
    "unset",
    "unsetopt",
    "zformat",
    "zparseopts",
    "zregexparse",
    "zstyle",
    // Those that change its names for commands.
    "alias",
    "autoload",
    "disable",
    "enable",
    "functions",
    "hash",
    "rehash",
    "unalias",
    "unfunction",
    "unhash",
    "zmodload",
    // Those that run their own words as a command.
    "-",
    ".",
    "builtin",
    "command",
    "eval",
    "exec",
    "jobs",
    "noglob",
    "sched",
    "source",
    "trap",
    // Those that end the reading.
    "break",
    "bye",
    "continue",
    "exit",
    "logout",
    "return",
];
