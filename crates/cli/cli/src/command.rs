// SPDX-License-Identifier: Apache-2.0
//! The command tree: each leaf as its description declares it, with how its words become arguments and how it runs.

use serde_json::{Map, Value};
use wire::{Leaf, NextAction, Outcome, Reason, Refusal, Text};

use crate::{Error, describe, serve};

/// The reasons that every leaf lists and that no line of a leaf's own
/// provokes: a fault of the program, the time limit, and a setting the
/// program does not take. The census provokes each once, for every leaf.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::SHARED_REASONS.contains(&wire::Reason::TimedOut));
/// ```
pub const SHARED_REASONS: [Reason; 3] = [
    Reason::InternalError,
    Reason::TimedOut,
    Reason::InvalidSetting,
];

/// What a leaf's run gives: whether it did what was asked, with the arguments
/// it ran with, and the commands that may follow; or the fault that stopped it.
pub type Ran = Result<(Outcome, Vec<NextAction>), Error>;

/// How a leaf reads the words that follow its path, its options aside, into
/// its arguments by name, or refuses them with a reason of usage made from its
/// declaration. The line's reader reads the options that the leaf's template
/// and `parameters` declare, and checks every argument against them.
pub type Resolve = fn(&Leaf, &[&str]) -> Result<Map<String, Value>, Box<Refusal>>;

/// How a leaf runs: on the tree it belongs to, with the arguments its words resolved to.
///
/// A run must be safe to cut at any point: a leaf that passes its time limit
/// is left unfinished while the program prints its refusal and exits.
pub type Run = fn(&Tree, Map<String, Value>) -> Ran;

/// A leaf of the tree: what it declares, the two functions that read its
/// words and run it, and a line that provokes each refusal it lists.
///
/// Its examples, in its declaration, are lines that succeed; its refusing
/// lines are lines that refuse, each with its reason, for every reason it
/// lists but [`SHARED_REASONS`]. The census runs both.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
/// assert_eq!(describe.leaf().path.as_str(), "describe");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug)]
pub struct Command {
    leaf: Leaf,
    resolve: Resolve,
    run: Run,
    refusing: Vec<(Reason, Text)>,
}

impl Command {
    /// Returns the leaf that `leaf` declares, whose words `resolve` reads and
    /// which `run` runs, with no refusing line yet.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let again = munus_cli::Command::new(describe.leaf().clone(), describe.resolver(), describe.runner());
    /// assert_eq!(again.leaf(), describe.leaf());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn new(leaf: Leaf, resolve: Resolve, run: Run) -> Self {
        Self {
            leaf,
            resolve,
            run,
            refusing: Vec::new(),
        }
    }

    /// Returns the leaf with `line`, a literal command, as the line that provokes `reason`.
    ///
    /// # Examples
    ///
    /// ```
    /// use wire::{Reason, Text};
    ///
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let again = munus_cli::Command::new(describe.leaf().clone(), describe.resolver(), describe.runner())
    ///     .refusing(Reason::UnknownName, Text::new("munus describe refsued")?);
    /// assert_eq!(again.refusing_lines().len(), 1);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn refusing(mut self, reason: Reason, line: Text) -> Self {
        self.refusing.push((reason, line));
        self
    }

    /// Returns each line that the leaf states will refuse, with its reason.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// assert!(describe.refusing_lines().iter().any(|(reason, _)| *reason == wire::Reason::UnknownName));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn refusing_lines(&self) -> &[(Reason, Text)] {
        &self.refusing
    }

    /// Returns what the leaf declares: what `describe <path>` and `<path> --help` print.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// assert!(describe.leaf().timeout_seconds.get() > 0);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn leaf(&self) -> &Leaf {
        &self.leaf
    }

    /// Returns how the leaf reads its words into its arguments.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let args = (describe.resolver())(describe.leaf(), &["grant"]).map_err(|_| "refused")?;
    /// assert_eq!(args["name"], "grant");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn resolver(&self) -> Resolve {
        self.resolve
    }

    /// Returns how the leaf runs.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let describe = tree.command("describe").ok_or("the tree has `describe`")?;
    /// let (outcome, _) = (describe.runner())(&tree, serde_json::Map::new())?;
    /// assert!(matches!(outcome, wire::Outcome::Result { .. }));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn runner(&self) -> Run {
        self.run
    }
}

/// The command tree: every leaf that a line can name, by its path.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let paths: Vec<&str> = tree.commands().iter().map(|command| command.leaf().path.as_str()).collect();
/// assert_eq!(paths, ["describe", "serve"]);
/// # Ok::<(), munus_cli::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Tree {
    commands: Vec<Command>,
}

impl Tree {
    /// Returns the tree of `commands`, in the order `describe` lists them.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// let again = munus_cli::Tree::new(tree.commands().to_vec());
    /// assert_eq!(again.commands().len(), 2);
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub const fn new(commands: Vec<Command>) -> Self {
        Self { commands }
    }

    /// Returns every leaf, in order.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(!munus_cli::tree()?.commands().is_empty());
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Returns how many words the tree's longest path holds: as far as a search for a path reads a line.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_cli::tree()?.longest(), 1);
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn longest(&self) -> usize {
        self.commands
            .iter()
            .map(|command| command.leaf.path.as_str().split(' ').count())
            .max()
            .unwrap_or(1)
    }

    /// Returns the leaf at `path`, if the tree has one.
    ///
    /// # Examples
    ///
    /// ```
    /// let tree = munus_cli::tree()?;
    /// assert!(tree.command("describe").is_some());
    /// assert!(tree.command("clam").is_none());
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn command(&self, path: &str) -> Option<&Command> {
        self.commands
            .iter()
            .find(|command| command.leaf.path.as_str() == path)
    }
}

/// Returns the program's tree: every leaf that exists today.
///
/// # Errors
///
/// [`Error`] when a leaf's declaration is one that the wire refuses, which is a fault of the program.
///
/// # Examples
///
/// ```
/// assert!(munus_cli::tree()?.command("describe").is_some());
/// # Ok::<(), munus_cli::Error>(())
/// ```
pub fn tree() -> Result<Tree, Error> {
    Ok(Tree::new(vec![describe::command()?, serve::command()?]))
}
