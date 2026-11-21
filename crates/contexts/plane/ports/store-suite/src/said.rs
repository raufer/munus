// SPDX-License-Identifier: Apache-2.0
//! What a child of the harness that ends a process says, one line a word, and when it says a
//! step was acknowledged: below both the harness and the judgments of what it said.

/// Names what a child says, one line each: the step the store held when it opened, each step
/// it begins, each step acknowledged, or that it stopped and why.
///
/// # Examples
///
/// ```
/// use munus_store_suite::kills::Word;
///
/// assert_eq!(Word::Begun(4).line(), "begun 4");
/// assert_eq!(Word::parse("acknowledged 4"), Some(Word::Acknowledged(4)));
/// assert_eq!(Word::parse("running 1 test"), None);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// The child opened the store, which held this many workload steps.
    Opened(u64),
    /// The child is about to commit this step.
    Begun(u64),
    /// The commit of this step was acknowledged.
    Acknowledged(u64),
    /// The child stopped, and says why.
    Stopped(String),
}

impl Word {
    /// Returns the word as the one line a child writes of it.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Opened(k) => format!("opened {k}"),
            Self::Begun(k) => format!("begun {k}"),
            Self::Acknowledged(k) => format!("acknowledged {k}"),
            Self::Stopped(why) => format!("stopped {}", why.replace('\n', " ")),
        }
    }

    /// Returns the word a line says, or none where it says none: a child's harness may print
    /// lines of its own beside these, and a kill may cut the last.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let (word, rest) = line.trim_end().split_once(' ')?;
        let number = || rest.parse().ok();
        match word {
            "opened" => number().map(Self::Opened),
            "begun" => number().map(Self::Begun),
            "acknowledged" => number().map(Self::Acknowledged),
            "stopped" => Some(Self::Stopped(rest.to_owned())),
            _ => None,
        }
    }
}

/// Says when a child says a step was acknowledged: after its commit answered, as a store must,
/// or before it commits, the case that must fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acknowledges {
    /// After the commit answered that the step landed.
    AfterTheCommit,
    /// Before the commit is made: a lie that a store's tests run as a case that must fail. The
    /// child acknowledges its first steps after their commits, then acknowledges one it never
    /// commits and waits to be ended, and the harness ends it only once it has said so.
    BeforeTheCommit,
}

#[cfg(test)]
mod tests;
