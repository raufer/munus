// SPDX-License-Identifier: Apache-2.0
//! A generated file held against its copy at the base (`OUT-003`): the files
//! of a generator's `held` that the change rewrites or removes are written as
//! the base holds them under `<target>/xtask/gen/base/<commit>/`, and the
//! generator judges each against the tree's by its own rules, with `--base`.
//!
//! The folder is named by the commit the change is measured from, so a copy
//! that an earlier run left there is the same text, and a file that the
//! change does not touch is the same at both ends.

use std::path::PathBuf;

use crate::changed::Change;
use crate::context::Context;
use crate::finding::{Outcome, ToolFailure};
use crate::r#gen::report::{self, Against};
use crate::r#gen::{Generator, NO_COMMIT};
use crate::known::branch;
use crate::system::System;

/// Judges each file of `generator`'s `held` that the change rewrites or
/// removes against its copy at the base. Nothing, when the changed set is
/// unknown, the repository holds no commit, or no such file changed.
#[must_use]
pub fn judge(generator: &Generator, context: &Context, system: &dyn System) -> Outcome {
    let Change::Known { base, from, paths } = &context.change else {
        return Outcome::default();
    };
    if from == NO_COMMIT {
        return Outcome::default();
    }
    let held: Vec<&str> = paths
        .iter()
        .map(|changed| changed.path.as_str())
        .filter(|path| generator.holds(path))
        .collect();
    if held.is_empty() {
        return Outcome::default();
    }
    let folder = match copies(context, system, from, &held) {
        Ok(Some(folder)) => folder,
        Ok(None) => return Outcome::default(),
        Err(failed) => return Outcome::failed(failed),
    };
    let invocation = generator.invocation(context, &["--base", &folder.to_string_lossy()]);
    report::run(
        generator,
        context,
        system,
        &invocation,
        Against::Base { base, from },
    )
}

/// Writes each of `paths` that the commit `from` holds, as it holds it, under
/// the folder of that commit, and returns the folder; `None` when the commit
/// holds none of them, which are then all new.
///
/// # Errors
///
/// Returns git's failure when the commit cannot be read, naming the files
/// that were not held against it, or this tool's when a copy cannot be
/// written.
pub fn copies(
    context: &Context,
    system: &dyn System,
    from: &str,
    paths: &[&str],
) -> Result<Option<PathBuf>, ToolFailure> {
    let named = paths
        .iter()
        .map(|path| format!("`{path}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let texts = branch::at_base(system, &context.root, from, paths).map_err(|failed| {
        ToolFailure::new(
            &failed.tool,
            &format!(
                "{} So {named} was not held against the base.",
                failed.message
            ),
            &failed.fix,
        )
    })?;
    if texts.is_empty() {
        return Ok(None);
    }
    let folder = context.scratch("gen").join("base").join(from);
    for (path, text) in texts {
        let copy = folder.join(&path);
        system.write(&copy, &text).map_err(|why| {
            ToolFailure::new(
                "xtask",
                &format!(
                    "The base's copy of `{path}` could not be written to `{}`: {why}",
                    copy.display()
                ),
                "Make the target directory writable, and run `cargo xtask verify` again",
            )
        })?;
    }
    Ok(Some(folder))
}
