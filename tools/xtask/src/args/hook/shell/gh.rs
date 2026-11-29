// SPDX-License-Identifier: Apache-2.0
//! A `gh` command as `gh` itself reads it: its words, and its options with
//! their values, for the commands that the guard judges (`pr merge`,
//! `pr review`, `api`).
//!
//! An option's value is never read as a word or as an option: `--body x`,
//! `-b x`, `-X PUT`, `-XPUT`, `-X=PUT`, `--field=k=v`. `gh` takes no
//! abbreviation of a long option.
//!
//! A flag, which is an option that takes no value, may be given one all the
//! same, joined by `=`, and is then on or off as the value says
//! (`--disable-auto=false` turns nothing off); the last one given decides,
//! and a value that is neither makes `gh` refuse the whole line. That
//! reading is taken from `gh` 2.92 itself, on commands that change nothing:
//! `gh version --help=false` prints the version, `gh pr list -d=false`
//! lists what is no draft, and `gh completion -s=bash` prints the script.
//! It was not tried on a merge or on a review, since to try it there is to
//! merge or to approve.
//!
//! **A bound.** With `--help` or `-h` on, `gh` 2.92 prints a command's help
//! and does nothing, and the guard refuses the line all the same. `gh`
//! takes the word after an option that takes a value as that value,
//! `--help` among them, so a pass there would rest on `VALUED` being whole:
//! a wrong refusal of a line that does nothing, and never a miss.
//!
//! The repository a command names is the last `-R` or `--repo` it gives,
//! and an empty one is none, as `gh` reads them.

use super::words::Word;

/// The options whose value is the next word, of the commands judged.
const VALUED: [&str; 26] = [
    "-R",
    "--repo",
    "-b",
    "--body",
    "-F",
    "--body-file",
    "--field",
    "-t",
    "--subject",
    "--template",
    "-A",
    "--author-email",
    "--match-head-commit",
    "-X",
    "--method",
    "-f",
    "--raw-field",
    "-H",
    "--header",
    "--input",
    "-q",
    "--jq",
    "--hostname",
    "--cache",
    "-p",
    "--preview",
];

/// The options of `gh api` that give one field of the request.
const FIELDS: [&str; 4] = ["-f", "--raw-field", "-F", "--field"];

/// The values by which `gh` reads a flag as on, and those by which it reads
/// it as off: each was tried.
const SAYS: [(&[&str], bool); 2] = [
    (&["1", "t", "T", "TRUE", "true", "True"], true),
    (&["0", "f", "F", "FALSE", "false", "False"], false),
];

/// Holds a `gh` command: its words, and its options, each with its value
/// where it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gh {
    /// The words that are no option and no option's value, in order.
    pub words: Vec<String>,
    /// The options, a short one as `-x`, each with its value.
    pub options: Vec<(String, Option<String>)>,
}

/// Reads the words after `gh`.
#[must_use]
pub fn read(args: &[Word]) -> Gh {
    let mut gh = Gh::default();
    let mut words = args.iter().map(|word| &word.text);
    while let Some(word) = words.next() {
        if let Some((name, value)) = word.split_once('=').filter(|_| word.starts_with("--")) {
            gh.options.push((name.to_owned(), Some(value.to_owned())));
        } else if VALUED.contains(&word.as_str()) {
            gh.options.push((word.clone(), words.next().cloned()));
        } else if word.starts_with("--") || !word.starts_with('-') || word == "-" {
            if word.starts_with("--") {
                gh.options.push((word.clone(), None));
            } else {
                gh.words.push(word.clone());
            }
        } else {
            let mut letters = word.get(1..).unwrap_or_default();
            while let Some(letter) = letters.chars().next() {
                letters = letters.get(letter.len_utf8()..).unwrap_or_default();
                let option = format!("-{letter}");
                // The value of a short option: what `=` joins to it; or, of
                // one that takes a value, the rest of its word or else the
                // next word.
                let joined = letters.strip_prefix('=').filter(|value| !value.is_empty());
                let value = if let Some(joined) = joined {
                    Some(joined.to_owned())
                } else if !VALUED.contains(&option.as_str()) {
                    gh.options.push((option, None));
                    continue;
                } else if letters.is_empty() {
                    words.next().cloned()
                } else {
                    Some(letters.to_owned())
                };
                gh.options.push((option, value));
                break;
            }
        }
    }
    gh
}

impl Gh {
    /// Returns whether the flag that `names` spell is on once every word is
    /// read: given alone, or with a value that says so, the last one given
    /// deciding. `None` where it is given a value that `gh` reads as
    /// neither, since `gh` then refuses the line.
    #[must_use]
    pub fn flag(&self, names: &[&str]) -> Option<bool> {
        let mut on = false;
        for (_, value) in self
            .options
            .iter()
            .filter(|(name, _)| names.contains(&name.as_str()))
        {
            on = match value.as_deref() {
                None => true,
                Some(value) => {
                    let (_, says) = SAYS.iter().find(|(values, _)| values.contains(&value))?;
                    *says
                }
            };
        }
        Some(on)
    }

    /// Returns the value of each of the options `names` it holds.
    pub fn values<'a>(&'a self, names: &'a [&str]) -> impl Iterator<Item = &'a str> {
        self.options
            .iter()
            .filter(|(name, _)| names.contains(&name.as_str()))
            .filter_map(|(_, value)| value.as_deref())
    }

    /// Returns each value that `gh api` is given for the field `key`.
    pub fn field<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> {
        self.values(&FIELDS)
            .filter_map(|field| field.split_once('='))
            .filter(move |(name, _)| *name == key)
            .map(|(_, value)| value)
    }

    /// Returns its words as a slice of text, to match on.
    fn said(&self) -> Vec<&str> {
        self.words.iter().map(String::as_str).collect()
    }

    /// Returns the path of the endpoint that `gh api` is given, without its
    /// query and its outer slashes.
    fn endpoint(&self) -> Option<&str> {
        match self.said().as_slice() {
            ["api", endpoint, ..] => self
                .words
                .get(1)
                .map(|word| word.split('?').next().unwrap_or(endpoint).trim_matches('/')),
            _ => None,
        }
    }

    /// Returns the repository that the command names, if it names one: the
    /// value of the last `--repo` or `-R`, unless that is empty; or the
    /// owner and the name in an endpoint of `gh api`, where they are no
    /// placeholder.
    #[must_use]
    pub fn repository(&self) -> Option<String> {
        let last = self.values(&["-R", "--repo"]).last();
        if let Some(named) = last.filter(|named| !named.is_empty()) {
            return Some(named.to_owned());
        }
        let mut parts = self.endpoint()?.split('/');
        let (repos, owner, name) = (parts.next()?, parts.next()?, parts.next()?);
        (repos == "repos" && !owner.starts_with(['{', ':']) && !name.starts_with(['{', ':']))
            .then(|| format!("{owner}/{name}"))
    }

    /// Returns whether it merges a pull request: `gh pr merge`, but to turn
    /// a merge that waits off, or with a flag that `gh` cannot read; the
    /// API's merge of a pull request; or a query of the API that names the
    /// merge or the merge that waits.
    #[must_use]
    pub fn merges(&self) -> bool {
        if matches!(self.said().as_slice(), ["pr", "merge", ..]) {
            return self.flag(&["--disable-auto"]) == Some(false);
        }
        let Some(path) = self.endpoint() else {
            return false;
        };
        let put = self
            .values(&["-X", "--method"])
            .any(|method| method.eq_ignore_ascii_case("PUT"));
        (path.contains("/pulls/") && path.ends_with("/merge") && put)
            || (path == "graphql"
                && self.field("query").any(|query| {
                    query.contains("mergePullRequest")
                        || query.contains("enablePullRequestAutoMerge")
                }))
    }

    /// Returns whether it approves a review: `gh pr review --approve`, or a
    /// call of the API on a pull request that gives the event `APPROVE`, in
    /// a field or in a query that names a review. The field's value is
    /// compared without regard to case: how GitHub itself reads another
    /// case was not tried, since to try it is to approve.
    #[must_use]
    pub fn approves(&self) -> bool {
        if matches!(self.said().as_slice(), ["pr", "review", ..]) {
            return self.flag(&["--approve", "-a"]) == Some(true);
        }
        let Some(path) = self.endpoint() else {
            return false;
        };
        (path.contains("/pulls/") || path == "graphql")
            && (self
                .field("event")
                .any(|event| event.eq_ignore_ascii_case("APPROVE"))
                || self
                    .field("query")
                    .any(|query| query.contains("PullRequestReview") && query.contains("APPROVE")))
    }
}
