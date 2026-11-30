// SPDX-License-Identifier: Apache-2.0
//! A git command as git itself reads it: its own options before its
//! command, and of a push its options, its remote and its refspecs.
//!
//! git's own options take no abbreviation, and the value of one is the next
//! word or, for a long one, joined to it by `=`. `VALUED` holds those that
//! take the next word. It is taken from git's own page, `git help git`,
//! whose usage `git --help` prints: of the options that the page gives with
//! a value, each was tried with git 2.50, and all take the next word but
//! `--exec-path` and `--list-cmds`, whose value is joined or absent. It
//! holds one option more, `--shallow-file`, which git 2.50 reads with the
//! next word as its value and gives neither on its page nor in its usage.
//!
//! **A bound.** An own option that `VALUED` does not hold is read as one
//! that takes no value, and git itself may refuse it: `--shallow-file=x`,
//! `-C.`, an option git does not have, and `--end-of-options` before the
//! command each end git 2.50 with its usage. The guard refuses the push
//! behind them all the same: a wrong refusal of a line that does nothing,
//! and never a miss, while `VALUED` is whole.
//!
//! The options of `git push` are read as git's reader of options reads
//! them. `PUSH` is the table that `git push -h` prints with git 2.50, each
//! long option with what it takes. A long option may be cut short to any
//! opening that names one option alone; an opening that could be two names
//! none, and git then pushes nothing. `--no-` before a name undoes it, and
//! of an option given twice the last wins. Short options cluster, and the
//! value of `-o` is the rest of its word or the next word. Nothing after
//! `--` is an option, and `--end-of-options` is read as `--` is: the first
//! of the two ends the options, and the other, after it, is a plain word.
//! git reads `--end-of-options` among a command's words alone: before the
//! command it refuses it.
//!
//! A refspec's target is read as git resolves a name at the remote: `main`,
//! `heads/main` and `refs/heads/main` are one branch.

use super::words::Word;

/// git's own options, before its command, whose value is the next word:
/// those of its page, in the page's order, and the one that git reads and
/// does not give.
const VALUED: [&str; 8] = [
    "-C",
    "-c",
    "--config-env",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--attr-source",
    "--shallow-file",
];

/// The two words of `git push` after which no word is an option.
const ENDS: [&str; 2] = ["--", "--end-of-options"];

/// Names what an option of `git push` takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Takes {
    /// No value.
    Nothing,
    /// A value: joined by `=`, or the next word.
    Value,
    /// A value only where it is joined by `=`.
    Joined,
}

/// Names what a word does to the option it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turns {
    /// Turns it on.
    On,
    /// Turns it off: `--no-` before its name.
    Off,
}

/// The long options of `git push`: each with what it takes, and whether
/// `--no-` before its name undoes it.
const PUSH: [(&str, Takes, bool); 28] = [
    ("verbose", Takes::Nothing, true),
    ("quiet", Takes::Nothing, true),
    ("repo", Takes::Value, true),
    ("all", Takes::Nothing, true),
    ("branches", Takes::Nothing, true),
    ("mirror", Takes::Nothing, true),
    ("delete", Takes::Nothing, true),
    ("tags", Takes::Nothing, true),
    ("dry-run", Takes::Nothing, true),
    ("porcelain", Takes::Nothing, true),
    ("force", Takes::Nothing, true),
    ("force-with-lease", Takes::Joined, true),
    ("force-if-includes", Takes::Nothing, true),
    ("recurse-submodules", Takes::Value, true),
    ("thin", Takes::Nothing, true),
    ("receive-pack", Takes::Value, true),
    ("exec", Takes::Value, true),
    ("set-upstream", Takes::Nothing, true),
    ("progress", Takes::Nothing, true),
    ("prune", Takes::Nothing, true),
    ("no-verify", Takes::Nothing, false),
    ("verify", Takes::Nothing, false),
    ("follow-tags", Takes::Nothing, true),
    ("signed", Takes::Joined, true),
    ("atomic", Takes::Nothing, true),
    ("push-option", Takes::Value, true),
    ("ipv4", Takes::Nothing, false),
    ("ipv6", Takes::Nothing, false),
];

/// The short options of `git push`, each with the long one it stands for.
const SHORT: [(char, &str); 9] = [
    ('v', "verbose"),
    ('q', "quiet"),
    ('d', "delete"),
    ('n', "dry-run"),
    ('f', "force"),
    ('u', "set-upstream"),
    ('o', "push-option"),
    ('4', "ipv4"),
    ('6', "ipv6"),
];

/// The options of `git push` that name the refs to push, where no refspec
/// does.
const WIDE: [&str; 4] = ["all", "branches", "mirror", "tags"];

/// Holds a git command: where it is told to run, its command and that
/// command's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Git<'a> {
    /// Each folder that `-C` names, in order.
    pub folders: Vec<Word>,
    /// What `--git-dir` names, where it is given.
    pub git_dir: Option<Word>,
    /// What `--work-tree` names, where it is given.
    pub work_tree: Option<Word>,
    /// The command, such as `push`.
    pub command: &'a str,
    /// The words after the command.
    pub rest: &'a [Word],
}

/// Reads the words after `git`; `None` where they hold no command.
#[must_use]
pub fn read(args: &[Word]) -> Option<Git<'_>> {
    let (mut folders, mut git_dir, mut work_tree) = (Vec::new(), None, None);
    let mut at = 0;
    while let Some(word) = args.get(at) {
        if !word.text.starts_with('-') {
            return Some(Git {
                folders,
                git_dir,
                work_tree,
                command: &word.text,
                rest: args.get(at + 1..).unwrap_or_default(),
            });
        }
        let (name, joined) = word
            .text
            .split_once('=')
            .filter(|_| word.text.starts_with("--"))
            .map_or((word.text.as_str(), None), |(name, value)| {
                (name, Some(value))
            });
        let value = match joined {
            _ if !VALUED.contains(&name) => None,
            Some(value) => Some(Word {
                text: value.to_owned(),
                fixed: word.fixed,
                plain: word.plain,
            }),
            None => {
                at += 1;
                Some(args.get(at)?.clone())
            }
        };
        match (name, value) {
            ("-C", Some(folder)) => folders.push(folder),
            ("--git-dir", Some(place)) => git_dir = Some(place),
            ("--work-tree", Some(place)) => work_tree = Some(place),
            _ => {}
        }
        at += 1;
    }
    None
}

/// Holds what a push asks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Push<'a> {
    /// The options that are on once every word is read, by their long
    /// names.
    on: Vec<&'static str>,
    /// The remote: the first word that is no option, or else what `--repo`
    /// names.
    pub remote: Option<&'a str>,
    /// The refspecs.
    pub refspecs: Vec<&'a str>,
}

impl Push<'_> {
    /// Returns whether the option `name` is on.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.on.contains(&name)
    }

    /// Turns the option `name` on or off.
    fn set(&mut self, name: &'static str, turns: Turns) {
        self.on.retain(|held| *held != name);
        if turns == Turns::On {
            self.on.push(name);
        }
    }

    /// Returns whether it rewrites what the remote holds: by `--force`, by
    /// `--force-with-lease`, by `--mirror`, or by a refspec that opens with
    /// `+`. `--force-if-includes` alone forces nothing.
    #[must_use]
    pub fn forced(&self) -> bool {
        ["force", "force-with-lease", "mirror"]
            .iter()
            .any(|name| self.has(name))
            || self.refspecs.iter().any(|spec| spec.starts_with('+'))
    }

    /// Returns whether it sends anything: a dry run sends nothing.
    #[must_use]
    pub fn sends(&self) -> bool {
        !self.has("dry-run")
    }
}

/// Reads the words after `git push`; `None` where git would read no push
/// in them: an option that it does not have, or an opening of two.
#[must_use]
pub fn push(rest: &[Word]) -> Option<Push<'_>> {
    let mut push = Push::default();
    let (mut repo, mut plain) = (None, false);
    let mut words = rest.iter().map(|word| word.text.as_str());
    while let Some(word) = words.next() {
        if plain || word == "-" || !word.starts_with('-') {
            if push.remote.is_none() {
                push.remote = Some(word);
            } else {
                push.refspecs.push(word);
                if word == "tag" {
                    // `tag <name>` is the one refspec of that tag.
                    words.next();
                }
            }
        } else if ENDS.contains(&word) {
            plain = true;
        } else if let Some(long) = word.strip_prefix("--") {
            let (typed, joined) = long
                .split_once('=')
                .map_or((long, None), |(typed, value)| (typed, Some(value)));
            let (name, takes, turns) = named(typed)?;
            let value = match (takes, joined) {
                (Takes::Value, None) if turns == Turns::On => Some(words.next()?),
                (Takes::Nothing, Some(_)) => return None,
                (Takes::Nothing | Takes::Value | Takes::Joined, joined) => joined,
            };
            push.set(name, turns);
            if name == "repo" {
                repo = value.filter(|_| turns == Turns::On);
            }
        } else {
            let mut letters = word.chars().skip(1);
            while let Some(letter) = letters.next() {
                let &(_, name) = SHORT.iter().find(|(short, _)| *short == letter)?;
                push.set(name, Turns::On);
                if name == "push-option" {
                    if letters.next().is_none() {
                        words.next()?;
                    }
                    break;
                }
            }
        }
    }
    push.remote = push.remote.or(repo);
    Some(push)
}

/// Returns the long option of `git push` that `typed` names, with what it
/// takes and what it does to the option: the option of that name, or of
/// that name after `no-`; else the one option that `typed` opens; `None`
/// where it opens none, or more than one.
fn named(typed: &str) -> Option<(&'static str, Takes, Turns)> {
    let mut opened = Vec::new();
    for (name, takes, undone) in PUSH {
        let off = undone.then(|| (format!("no-{name}"), Takes::Nothing, Turns::Off));
        let on = (name.to_owned(), takes, Turns::On);
        for (spelling, takes, turns) in std::iter::once(on).chain(off) {
            if spelling == typed {
                return Some((name, takes, turns));
            }
            if spelling.starts_with(typed) {
                opened.push((name, takes, turns));
            }
        }
    }
    match opened.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}

/// Names where a push's refspecs send it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// To the branch asked about, by name.
    Named,
    /// To the branch that is checked out: no refspec, or `HEAD`.
    Head,
    /// To some other ref, or to refs that no word names.
    Other,
}

/// Returns where `push` sends, of `branch`: to it by name where a refspec's
/// target names it, whatever its source.
#[must_use]
pub fn target(push: &Push<'_>, branch: &str) -> Target {
    if push.refspecs.is_empty() {
        return if WIDE.iter().any(|name| push.has(name)) {
            Target::Other
        } else {
            Target::Head
        };
    }
    let mut found = Target::Other;
    for spec in &push.refspecs {
        let spec = spec.strip_prefix('+').unwrap_or(spec);
        let (source, to) = spec
            .split_once(':')
            .map_or((spec, None), |(source, to)| (source, Some(to)));
        if names(to.unwrap_or(source), branch) {
            return Target::Named;
        }
        if to.is_none() && !push.has("delete") && matches!(source, "HEAD" | "@") {
            found = Target::Head;
        }
    }
    found
}

/// Returns whether `name` is `branch` as git resolves a name at the remote:
/// alone, after `heads/`, or after `refs/heads/`.
fn names(name: &str, branch: &str) -> bool {
    name.strip_prefix("refs/heads/")
        .or_else(|| name.strip_prefix("heads/"))
        .unwrap_or(name)
        == branch
}

#[cfg(test)]
mod tests {
    use super::{Push, Target, Word, push, read, target};

    /// Returns `line` as the words of a command, each as typed.
    fn words(line: &str) -> Vec<Word> {
        line.split(' ')
            .map(|text| Word {
                text: text.to_owned(),
                fixed: true,
                plain: true,
            })
            .collect()
    }

    /// Returns whether git reads `line`, the words after `git push`, as a
    /// push that rewrites; `None` where it reads no push.
    fn forced(line: &str) -> Option<bool> {
        push(&words(line)).as_ref().map(Push::forced)
    }

    /// An option of a push cut short is the one option it opens, and one
    /// that could be two is no push.
    ///
    /// Scenario: pushes whose option is `--mirror`, `--delete`,
    /// `--force-with-lease` and `--dry-run` cut short to an opening that
    /// names it alone; and `--forc`, `--for`, `--d` and `--no-forc`, each of
    /// which git answers as ambiguous.
    ///
    /// Expected behavior:
    /// - `--mirr`, `--mi` and `--m` are `--mirror`, and force;
    /// - `--force-w` is `--force-with-lease`, and forces;
    /// - `--del` and `--de` are `--delete`, and `--dr` is `--dry-run`;
    /// - each ambiguous opening reads as no push.
    #[test]
    fn an_option_cut_short_is_the_one_it_opens_and_one_that_could_be_two_is_no_push() {
        for line in ["--mirr origin", "--mi origin", "--m", "--force-w origin x"] {
            assert_eq!(forced(line), Some(true), "{line}");
        }
        for (line, name) in [
            ("--del origin x", "delete"),
            ("--de origin x", "delete"),
            ("--dr origin x", "dry-run"),
        ] {
            let typed = words(line);
            let read = push(&typed);
            assert_eq!(read.map(|push| push.has(name)), Some(true), "{line}");
        }
        for line in ["--forc origin x", "--for", "--d origin x", "--no-forc"] {
            assert_eq!(forced(line), None, "{line}");
        }
    }

    /// Of an option given and undone the last wins, and an option is read
    /// wherever it stands before `--`.
    ///
    /// Scenario: pushes with `--force` and `--no-force` in both orders,
    /// `--force-if-includes` alone and beside `--force-with-lease`, an
    /// option after the refspec, `-f` in a cluster, `f` as the value of
    /// `-o`, a `+` refspec, `--force` after `--`, `--force` before and
    /// after `--end-of-options`, a `+` refspec after it, that word cut
    /// short and given a value, a short option that git does not have, and
    /// a value joined to an option that takes none.
    ///
    /// Expected behavior:
    /// - `--force --no-force` forces nothing, and `--no-force --force`
    ///   forces;
    /// - `--force-if-includes` alone forces nothing, and beside
    ///   `--force-with-lease` the push is forced;
    /// - the option after the refspec, the cluster and the `+` refspec
    ///   force;
    /// - `-of` forces nothing, and neither does `--force` after `--`, which
    ///   is then a refspec;
    /// - `--end-of-options` is read as `--` is: `--force` before it forces,
    ///   after it it is a refspec, and a `+` refspec after it forces;
    /// - `--end-of-options` cut short or given a value, the option git does
    ///   not have, and the value it does not take, read as no push.
    #[test]
    fn of_an_option_given_and_undone_the_last_wins_and_it_is_read_wherever_it_stands() {
        let cases = [
            ("--force --no-force origin x", Some(false)),
            ("--no-force --force origin x", Some(true)),
            ("--force-if-includes origin x", Some(false)),
            (
                "--force-with-lease --force-if-includes origin x",
                Some(true),
            ),
            ("origin x --force", Some(true)),
            ("-nf origin x", Some(true)),
            ("origin +x", Some(true)),
            ("-of origin x", Some(false)),
            ("-- origin x --force", Some(false)),
            ("--force --end-of-options origin x", Some(true)),
            ("origin --force --end-of-options x", Some(true)),
            ("--end-of-options origin x --force", Some(false)),
            ("--end-of-options origin +x", Some(true)),
            ("--end-of-option origin x", None),
            ("--end-of-options=1 origin x", None),
            ("-x origin x", None),
            ("--force=yes origin x", None),
        ];
        for (line, wanted) in cases {
            assert_eq!(forced(line), wanted, "{line}");
        }
    }

    /// A refspec's target is the branch where git resolves it to that
    /// branch, and the remote is the first plain word or what `--repo`
    /// names.
    ///
    /// Scenario: pushes whose refspec is `main`, `heads/main`,
    /// `refs/heads/main`, `HEAD:heads/main`, `:main` and `--delete` of
    /// `heads/main`; beside them `HEAD:heads/new`, `tag main`, `main:x`, a
    /// bare `HEAD`, no refspec, and no refspec under `--all`; and a push
    /// with `--repo=fork` and no remote.
    ///
    /// Expected behavior:
    /// - each of the first six sends to `main` by name;
    /// - `HEAD:heads/new`, the tag and `main:x` send to another ref;
    /// - `HEAD` and no refspec send to the branch checked out, and `--all`
    ///   to refs that no word names;
    /// - the remote of the last is `fork`.
    #[test]
    fn a_refspec_s_target_is_the_branch_where_git_resolves_it_to_that_branch() {
        let sends = |line: &str| push(&words(line)).map(|push| target(&push, "main"));
        for line in [
            "origin main",
            "origin heads/main",
            "origin refs/heads/main",
            "origin HEAD:heads/main",
            "origin :main",
            "--delete origin heads/main",
        ] {
            assert_eq!(sends(line), Some(Target::Named), "{line}");
        }
        for line in ["origin HEAD:heads/new", "origin tag main", "origin main:x"] {
            assert_eq!(sends(line), Some(Target::Other), "{line}");
        }
        assert_eq!(sends("origin HEAD"), Some(Target::Head));
        assert_eq!(sends("-u origin"), Some(Target::Head));
        assert_eq!(sends("--all origin"), Some(Target::Other));
        let typed = words("--repo=fork -u");
        let read = push(&typed);
        assert_eq!(read.and_then(|push| push.remote), Some("fork"));
    }

    /// git's own options before its command are read with their values, and
    /// take no abbreviation.
    ///
    /// Scenario: a git command with `-C` twice, `-c` with its value,
    /// `--git-dir` joined and `--work-tree` as two words before `push`; one
    /// whose `--git-di=x` is no option of git's; each option of git's page
    /// that takes the next word, and `--shallow-file`, which git reads so
    /// and does not give, followed by a word and then by `push`; and
    /// `--exec-path`, whose value is joined or absent, followed by a word.
    ///
    /// Expected behavior:
    /// - the first reads as `push`, with the two folders in order, the git
    ///   folder and the work tree as named, and the words after `push`;
    /// - in the second no git folder is read;
    /// - after each option that takes the next word, the command is `push`;
    /// - after `--exec-path` the next word is the command, as git has it.
    #[test]
    fn git_s_own_options_are_read_with_their_values_and_take_no_abbreviation() {
        let line = words("-C a -C b -c push.default=current --git-dir=.git --work-tree . push -f");
        let read = read(&line);

        let texts = |held: &[Word]| {
            held.iter()
                .map(|word| word.text.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(read.as_ref().map(|git| git.command), Some("push"));
        assert_eq!(
            read.as_ref().map(|git| texts(&git.folders)),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        assert_eq!(
            read.as_ref()
                .and_then(|git| git.git_dir.clone())
                .map(|word| word.text),
            Some(".git".to_owned())
        );
        assert_eq!(
            read.as_ref()
                .and_then(|git| git.work_tree.clone())
                .map(|word| word.text),
            Some(".".to_owned())
        );
        assert_eq!(
            read.as_ref().map(|git| texts(git.rest)),
            Some(vec!["-f".to_owned()])
        );
        let short = words("--git-di=x push");
        assert_eq!(super::read(&short).map(|git| git.git_dir), Some(None));
        for option in [
            "-C",
            "-c",
            "--config-env",
            "--git-dir",
            "--work-tree",
            "--namespace",
            "--attr-source",
            "--shallow-file",
        ] {
            let line = words(&format!("{option} HEAD push -f"));
            let command = super::read(&line).map(|git| git.command);
            assert_eq!(command, Some("push"), "{option}");
        }
        let path = words("--exec-path HEAD push -f");
        assert_eq!(super::read(&path).map(|git| git.command), Some("HEAD"));
    }
}
