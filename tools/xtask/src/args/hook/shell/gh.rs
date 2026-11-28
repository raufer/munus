// SPDX-License-Identifier: Apache-2.0
//! A `gh` command as `gh` itself reads it: its words, and its options with
//! their values, for the commands that the guard judges (`pr merge`,
//! `pr review`, `api`).
//!
//! An option's value is never read as a word or as an option: `--body x`,
//! `-b x`, `-X PUT`, `-XPUT`, `--field=k=v`. `gh` takes no abbreviation of
//! a long option.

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
            let mut letters = word.chars().skip(1);
            while let Some(letter) = letters.next() {
                let option = format!("-{letter}");
                if VALUED.contains(&option.as_str()) {
                    // The rest of the word is its value, or the next word.
                    let rest: String = letters.by_ref().collect();
                    let value = if rest.is_empty() {
                        words.next().cloned()
                    } else {
                        Some(rest)
                    };
                    gh.options.push((option, value));
                } else {
                    gh.options.push((option, None));
                }
            }
        }
    }
    gh
}

impl Gh {
    /// Returns whether it holds one of the options `names`.
    #[must_use]
    pub fn has(&self, names: &[&str]) -> bool {
        self.options
            .iter()
            .any(|(name, _)| names.contains(&name.as_str()))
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
    /// value of `--repo`, or the owner and the name in an endpoint of
    /// `gh api`, where they are no placeholder.
    #[must_use]
    pub fn repository(&self) -> Option<String> {
        if let Some(named) = self.values(&["-R", "--repo"]).next() {
            return Some(named.to_owned());
        }
        let mut parts = self.endpoint()?.split('/');
        let (repos, owner, name) = (parts.next()?, parts.next()?, parts.next()?);
        (repos == "repos" && !owner.starts_with(['{', ':']) && !name.starts_with(['{', ':']))
            .then(|| format!("{owner}/{name}"))
    }

    /// Returns whether it merges a pull request: `gh pr merge`, but to turn
    /// a merge that waits off; the API's merge of a pull request; or a
    /// query of the API that names the merge or the merge that waits.
    #[must_use]
    pub fn merges(&self) -> bool {
        if matches!(self.said().as_slice(), ["pr", "merge", ..]) {
            return !self.has(&["--disable-auto"]);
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
            return self.has(&["--approve", "-a"]);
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
