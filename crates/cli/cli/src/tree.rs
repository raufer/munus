// SPDX-License-Identifier: Apache-2.0
//! The program's tree: every leaf, in the order `describe` lists them.
//!
//! It stands apart from [`Command`](crate::Command) and [`Tree`], which each
//! leaf uses, so that the leaves and what they are made of use each other one
//! way only.

use crate::{Error, Tree, describe, serve};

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
