// SPDX-License-Identifier: Apache-2.0
//! A git command as git itself reads it: its own options before its
//! command, and of a push its options, its remote and its refspecs.
//!
//! An option's value is never read as an option: `-C x`, `-c k=v`, `-o v`.
//! Nothing after `--` is one. The tables are those of git's own pages for
//! `git` and `git push`.

/// git's own options, before its command, whose value is the next word.
const VALUED: [&str; 8] = [
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--config-env",
    "--attr-source",
    "--super-prefix",
];

/// The options of `git push` whose value is the next word.
const PUSH_VALUED: [&str; 4] = ["repo", "receive-pack", "exec", "push-option"];

/// The options of `git push` that push many refs and name no branch.
const WIDE: [&str; 4] = ["all", "branches", "tags", "mirror"];

/// Holds a git command: where it runs, its command and that command's
/// words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Git<'a> {
    /// Each folder that `-C` names, in order.
    pub folders: Vec<&'a str>,
    /// Whether `--git-dir` or `--work-tree` aims it at another repository.
    pub elsewhere: bool,
    /// The command, such as `push`.
    pub command: &'a str,
    /// The words after the command.
    pub rest: &'a [String],
}

/// Reads the words after `git`; `None` where they hold no command.
#[must_use]
pub fn read(args: &[String]) -> Option<Git<'_>> {
    let (mut folders, mut elsewhere, mut at) = (Vec::new(), false, 0);
    while let Some(word) = args.get(at) {
        if !word.starts_with('-') {
            return Some(Git {
                folders,
                elsewhere,
                command: word,
                rest: args.get(at + 1..).unwrap_or_default(),
            });
        }
        let (name, joined) = word
            .split_once('=')
            .map_or((word.as_str(), false), |(name, _)| (name, true));
        elsewhere |= matches!(name, "--git-dir" | "--work-tree");
        if VALUED.contains(&name) && !joined {
            if name == "-C" {
                folders.push(args.get(at + 1)?.as_str());
            }
            at += 2;
        } else {
            at += 1;
        }
    }
    None
}

/// Holds what a push asks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Push<'a> {
    /// The option or the refspec that forces it, if one does.
    pub forced: Option<&'a str>,
    /// Whether it deletes what its refspecs name.
    pub delete: bool,
    /// Whether an option pushes many refs and names no branch.
    pub wide: bool,
    /// The remote, where one is named.
    pub remote: Option<&'a str>,
    /// The refspecs.
    pub refspecs: Vec<&'a str>,
}

/// Reads the words after `git push`.
#[must_use]
pub fn push(rest: &[String]) -> Push<'_> {
    let mut push = Push::default();
    let mut plain = false;
    let mut words = rest.iter().map(String::as_str);
    while let Some(word) = words.next() {
        if plain || word == "-" || !word.starts_with('-') {
            if push.remote.is_none() {
                push.remote = Some(word);
            } else {
                if word.starts_with('+') {
                    push.forced.get_or_insert(word);
                }
                push.refspecs.push(word);
            }
        } else if word == "--" {
            plain = true;
        } else if let Some(long) = word.strip_prefix("--") {
            let (name, joined) = long
                .split_once('=')
                .map_or((long, false), |(name, _)| (name, true));
            if name.starts_with("force") || name == "mirror" {
                push.forced.get_or_insert(word);
            }
            push.delete |= name == "delete";
            push.wide |= WIDE.contains(&name);
            if PUSH_VALUED.contains(&name) && !joined {
                words.next();
            }
        } else {
            let mut letters = word.chars().skip(1);
            while let Some(letter) = letters.next() {
                match letter {
                    'f' => {
                        push.forced.get_or_insert(word);
                    }
                    'd' => push.delete = true,
                    'o' => {
                        // Its value is the rest of the word, or the next.
                        if letters.next().is_none() {
                            words.next();
                        }
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
    push
}

/// Names where a push's refspecs send it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// To `main`, by name.
    Main,
    /// To the branch that is checked out: no branch is named, or `HEAD`.
    Head,
    /// To some other ref.
    Other,
}

/// Returns where `push` sends: `main` where a refspec's target is `main`
/// or `refs/heads/main`, whatever its source.
#[must_use]
pub fn target(push: &Push<'_>) -> Target {
    if push.refspecs.is_empty() {
        return if push.wide {
            Target::Other
        } else {
            Target::Head
        };
    }
    let mut found = Target::Other;
    for spec in &push.refspecs {
        let spec = spec.trim_start_matches('+');
        let (source, to) = spec
            .rsplit_once(':')
            .map_or((spec, None), |(source, to)| (source, Some(to)));
        if matches!(to.unwrap_or(source), "main" | "refs/heads/main") {
            return Target::Main;
        }
        if to.is_none() && !push.delete && matches!(source, "HEAD" | "@") {
            found = Target::Head;
        }
    }
    found
}
