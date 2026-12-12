// SPDX-License-Identifier: Apache-2.0
//! The world a leaf runs in: the environment's variables, the working directory, the source of
//! random bytes, and the plane, which takes an act at a server. One value holds them, kept in the
//! [`Tree`](crate::Tree), so that a test gives a leaf a world of its own: a state directory of
//! its own, and a plane that answers as it says, never the machine's own server.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use client::{Class, Client, Server, Transport};
use wire::{Act, Receipt, Refusal, Text};

use super::random::{Random, SystemRandom};

/// Where an act is taken: the server, by its URL, the token it lets a call in by, the principal
/// that calls and the space.
pub struct Call<'a> {
    /// The server's URL.
    pub server: &'a Server,
    /// The token, read from the server's data directory for this call alone, and never printed.
    pub token: &'a str,
    /// The principal that makes the act.
    pub principal: &'a Text,
    /// The space the act is made in.
    pub space: &'a Text,
}

/// Why the plane gave an act no receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unanswered {
    /// The plane refused the act: its refusal, relayed as it came.
    Refused(Box<Refusal>),
    /// No connection was made to the server: no server answers at its address.
    Unreached,
    /// The act was sent and no whole answer came: it may or may not have landed.
    Unsure,
    /// The call could not be made, or its answer read: a fault, in its own words.
    Fault(String),
}

/// What takes an act at a server: the client of munus in the program, and a test's own plane
/// where it answers otherwise.
pub trait Plane: Send + Sync {
    /// Takes `act` where `call` says, and returns its receipt.
    ///
    /// # Errors
    ///
    /// [`Unanswered`], with why the act has no receipt.
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered>;
}

/// The client of munus, over HTTP, which makes each act's attempts as its defaults say.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemPlane;

impl Plane for SystemPlane {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        let client = Client::new(call.server.clone(), call.token, call.principal)
            .map_err(|unsendable| Unanswered::Fault(unsendable.to_string()))?;
        client
            .act(call.space, act)
            .map_err(|failure| match failure.class() {
                Class::Refused(problem) => Unanswered::Refused(Box::new(problem.refusal().clone())),
                Class::Unauthenticated => Unanswered::Refused(Box::new(Refusal::unauthenticated())),
                Class::Transport(Transport::Unreached) => Unanswered::Unreached,
                Class::Transport(Transport::Dropped | Transport::Late)
                    if failure.retry().is_some() =>
                {
                    Unanswered::Unsure
                }
                class @ (Class::Transport(_) | Class::NotTheShape { .. } | Class::Withheld(_)) => {
                    Unanswered::Fault(format!("{class:?}"))
                }
            })
    }
}

/// The variables of the environment, read by their name.
type Variables = dyn Fn(&str) -> Option<OsString> + Send + Sync;

/// What the world holds.
struct Held {
    /// The environment's variables.
    variables: Box<Variables>,
    /// The working directory, where the process has one.
    directory: Option<PathBuf>,
    /// The source of random bytes.
    random: Box<dyn Random>,
    /// The plane acts are taken at.
    plane: Box<dyn Plane>,
}

/// The world a leaf runs in: the environment's variables, the working directory, the source of
/// random bytes and the plane.
///
/// # Examples
///
/// ```
/// use munus_cli::{SystemPlane, SystemRandom, World};
///
/// let world = World::new(|_| None, None, SystemRandom, SystemPlane);
/// assert!(world.variable("MUNUS_KEY").is_none());
/// ```
#[derive(Clone)]
pub struct World(Arc<Held>);

impl fmt::Debug for World {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("World")
            .field("directory", &self.0.directory)
            .finish_non_exhaustive()
    }
}

impl World {
    /// Returns the world of `variables`, the working directory `directory`, the source `random`
    /// and the plane `plane`.
    pub fn new(
        variables: impl Fn(&str) -> Option<OsString> + Send + Sync + 'static,
        directory: Option<PathBuf>,
        random: impl Random + 'static,
        plane: impl Plane + 'static,
    ) -> Self {
        Self(Arc::new(Held {
            variables: Box::new(variables),
            directory,
            random: Box::new(random),
            plane: Box::new(plane),
        }))
    }

    /// Returns the process's own world: its environment, its working directory, the system's
    /// random bytes and the client of munus.
    #[must_use]
    pub fn system() -> Self {
        Self::new(
            |name| std::env::var_os(name),
            std::env::current_dir().ok(),
            SystemRandom,
            SystemPlane,
        )
    }

    /// Returns a world with no variable, no working directory and no server: what a tree is made
    /// in until the program gives it its own, so that no leaf reads the machine's state by
    /// default.
    #[must_use]
    pub fn none() -> Self {
        Self::new(|_| None, None, SystemRandom, NoServer)
    }

    /// Returns the value of the variable `name`, where it is set.
    #[must_use]
    pub fn variable(&self, name: &str) -> Option<OsString> {
        (self.0.variables)(name)
    }

    /// Returns the working directory, where the process has one.
    #[must_use]
    pub fn directory(&self) -> Option<&Path> {
        self.0.directory.as_deref()
    }

    /// Returns `path` as the working directory reads it: itself where it is absolute.
    #[must_use]
    pub fn resolved(&self, path: &Path) -> PathBuf {
        match self.directory() {
            Some(directory) if path.is_relative() => directory.join(path),
            Some(_) | None => path.to_owned(),
        }
    }

    /// Returns the source of random bytes.
    #[must_use]
    pub fn random(&self) -> &dyn Random {
        self.0.random.as_ref()
    }

    /// Returns the plane acts are taken at.
    #[must_use]
    pub fn plane(&self) -> &dyn Plane {
        self.0.plane.as_ref()
    }
}

/// A plane that no server answers at.
#[derive(Clone, Copy, Debug)]
struct NoServer;

impl Plane for NoServer {
    fn act(&self, _: &Call<'_>, _: &Act) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Unreached)
    }
}
