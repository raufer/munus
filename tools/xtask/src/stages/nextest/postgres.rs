// SPDX-License-Identifier: Apache-2.0
//! A throwaway Postgres for the tests of the store on Postgres, which no test starts itself.
//!
//! Where the tests the stage runs hold those of `munus-store-postgres` and the caller has not set
//! [`VARIABLE`], the stage starts a container of the image the tool pins, by its digest, published
//! on the loopback address alone with trust for every connection, waits until its server answers
//! over TCP, and gives the tests its address in [`VARIABLE`]; it removes the container once the
//! tests and their timing alone have run, whatever they found. With no Docker the stage fails, in
//! words that say what to install or what to set: no test of the store is passed over. A caller
//! that sets [`VARIABLE`] gives its own database, and nothing is started.

use crate::affected::Scope;
use crate::context::Context;
use crate::doctor::entry;
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::system::{Invocation, Output, System};

/// The variable that gives the store's tests the address of their database.
pub const VARIABLE: &str = "MUNUS_TEST_POSTGRES_URL";

/// The crate whose tests need a Postgres.
pub const CRATE: &str = "munus-store-postgres";

/// The table of the tool's manifest that pins the images of containers a stage starts.
pub const IMAGES: &str = "[package.metadata.images]";

/// The image's key in [`IMAGES`]: its value is a tag and its digest.
pub const PIN: &str = "postgres";

/// The port the image's server listens on, inside its container.
const PORT: &str = "5432/tcp";

/// How many times the stage asks the server whether it answers before it gives up: each asking
/// is a program run, which takes about a tenth of a second.
const ATTEMPTS: u32 = 600;

/// Names the database the tests take: none needed, the caller's, or a container started here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Server {
    /// The tests the stage runs hold none of the store on Postgres.
    Unneeded,
    /// The caller set [`VARIABLE`].
    Given,
    /// A container the stage started, by its name, its image and its address.
    Started {
        /// The container's name.
        name: String,
        /// The image it was started from.
        image: String,
        /// The address the tests take.
        url: String,
    },
}

impl Server {
    /// Returns `invocation`, given the address of a container the stage started.
    #[must_use]
    pub fn given(&self, invocation: Invocation) -> Invocation {
        match self {
            Self::Started { url, .. } => invocation.with_env(VARIABLE, url),
            Self::Unneeded | Self::Given => invocation,
        }
    }

    /// Returns what the stage's note says of the server: the container it started, or nothing.
    #[must_use]
    pub fn said(&self) -> Option<String> {
        match self {
            Self::Started { image, .. } => Some(format!(
                "The tests of `{CRATE}` ran on a throwaway Postgres of `{image}`, which the stage \
                 started and then removed."
            )),
            Self::Unneeded | Self::Given => None,
        }
    }
}

/// Returns the tool that starts the container, with what to do where it is missing.
fn docker() -> Tool {
    Tool::new(
        "docker",
        &format!(
            "Install Docker and start it, so that `verify` starts a throwaway Postgres for the \
             tests of `{CRATE}`, or set `{VARIABLE}` to the address of a database those tests \
             may make schemas in."
        ),
    )
}

/// Returns the container's name: the tool's word and the FNV-1a hash of the build folder, so that
/// the runs of two checkouts on one machine each start their own, and one checkout's runs one.
fn named(context: &Context) -> String {
    let folder = context.target.to_string_lossy();
    let hash = folder
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    format!("munus-verify-postgres-{hash:016x}")
}

/// Returns the image's tag and digest, as the tool's manifest pins it.
fn pinned(context: &Context, system: &dyn System) -> Option<String> {
    let text = system.read(&context.root.join(context.manifest())).ok()?;
    let (_, value) = entry(&text, IMAGES, PIN)?;
    let value = value.trim().trim_matches('"');
    (!value.is_empty()).then(|| value.to_owned())
}

/// Says whether the tests chosen hold those of the store on Postgres.
fn needed(context: &Context, scope: &Scope) -> bool {
    match scope {
        Scope::Nothing => false,
        Scope::Workspace => context.packages.iter().any(|package| package.name == CRATE),
        Scope::Crates(crates) => crates.iter().any(|affected| affected.package == CRATE),
    }
}

/// Starts a container of the pinned image where the tests chosen need one and the caller gave
/// none, and returns it once its server answers.
///
/// # Errors
///
/// The stage's outcome, a tool's failure, when Docker is missing or does not start the container,
/// the image is not pinned, or the server never answers; a container started is removed first.
pub fn started(context: &Context, system: &dyn System, scope: &Scope) -> Result<Server, Outcome> {
    if !needed(context, scope) {
        return Ok(Server::Unneeded);
    }
    if system.var(VARIABLE).is_some() {
        return Ok(Server::Given);
    }
    let tool = docker();
    let Some(image) = pinned(context, system) else {
        return Err(failed(
            &tool,
            &format!("`{IMAGES}` of `{}` holds no `{PIN}`.", context.manifest()),
        ));
    };
    let name = named(context);
    let image = format!("postgres:{image}");
    let run = Invocation::new(
        "docker",
        &[
            "run",
            "--detach",
            "--rm",
            "--name",
            &name,
            "--publish",
            "127.0.0.1::5432",
            "--env",
            "POSTGRES_HOST_AUTH_METHOD=trust",
            "--env",
            "POSTGRES_USER=munus",
            "--env",
            "POSTGRES_DB=munus",
            "--tmpfs",
            "/var/lib/postgresql/data",
            &image,
        ],
        &context.root,
    );
    said(&tool, &run, &tool.launch(system, &run)?)?;
    let server = Server::Started {
        url: String::new(),
        name: name.clone(),
        image: image.clone(),
    };
    match ready(context, system, &tool, &name) {
        Ok(url) => Ok(Server::Started { name, image, url }),
        Err(mut outcome) => {
            outcome.absorb(stopped(context, system, &server));
            Err(outcome)
        }
    }
}

/// Returns the address of the container's server once it answers over TCP.
fn ready(
    context: &Context,
    system: &dyn System,
    tool: &Tool,
    name: &str,
) -> Result<String, Outcome> {
    let port = Invocation::new("docker", &["port", name, PORT], &context.root);
    let published = said(tool, &port, &tool.launch(system, &port)?)?;
    let Some(address) = published
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("127.0.0.1:"))
    else {
        return Err(failed(
            tool,
            &format!(
                "`{}` gave no address on `127.0.0.1`: it printed `{}`.",
                port.shown(),
                published.trim()
            ),
        ));
    };
    let asked = Invocation::new(
        "docker",
        &[
            "exec",
            name,
            "pg_isready",
            "--host",
            "127.0.0.1",
            "--username",
            "munus",
            "--dbname",
            "munus",
            "--quiet",
        ],
        &context.root,
    );
    for _ in 0..ATTEMPTS {
        if tool.launch(system, &asked)?.succeeded() {
            return Ok(format!("postgresql://munus@{address}/munus"));
        }
    }
    Err(failed(
        tool,
        &format!(
            "The Postgres of `{name}` did not answer `{}` in {ATTEMPTS} askings.",
            asked.shown()
        ),
    ))
}

/// Removes a container the stage started; nothing for any other server.
#[must_use]
pub fn stopped(context: &Context, system: &dyn System, server: &Server) -> Outcome {
    let Server::Started { name, .. } = server else {
        return Outcome::default();
    };
    let tool = Tool::new(
        "docker",
        &format!("Remove the container with `docker rm --force {name}`."),
    );
    let removal = Invocation::new("docker", &["rm", "--force", name], &context.root);
    match tool.launch(system, &removal) {
        Ok(output) => {
            said(&tool, &removal, &output).map_or_else(|failed| failed, |_| Outcome::default())
        }
        Err(failed) => failed,
    }
}

/// Returns what a program of Docker printed where it succeeded, or the stage's failure.
fn said(tool: &Tool, invocation: &Invocation, output: &Output) -> Result<String, Outcome> {
    if output.succeeded() {
        return Ok(output.stdout.clone());
    }
    Err(failed(
        tool,
        &format!(
            "`{}` did not succeed. It printed: {}",
            invocation.shown(),
            output.last_words()
        ),
    ))
}

/// Returns the stage's failure for Docker, with what to do.
fn failed(tool: &Tool, message: &str) -> Outcome {
    Outcome::failed(ToolFailure::new(&tool.name, message, &tool.install))
}
