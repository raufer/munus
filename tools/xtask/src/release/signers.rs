// SPDX-License-Identifier: Apache-2.0
//! A change to who may approve a release is held by a machine: a change to
//! `.github/allowed_signers` (an edit, an addition, a removal) is refused
//! unless `.github/allowed_signers.sig` beside it, by a key that the base's
//! file holds, verifies over the new file under the namespace
//! `munus-signers-change`. `packaging/approval.py signers` judges it, with the
//! base's file, the new one and the signature written under the target
//! directory. A base whose file holds no key cannot sign: the change is
//! then held by the rule for merging, and the stage's note says so.

use crate::change::changed::Change;
use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::known::branch;
use crate::release::{LINT, script, unwritten};
use crate::system::System;

/// Who may approve a release.
pub const SIGNERS: &str = ".github/allowed_signers";

/// The signature over a change to it.
pub const SIGNATURE: &str = ".github/allowed_signers.sig";

/// The script that judges the change.
const APPROVAL: &str = "packaging/approval.py";

/// The note of a change to the signers.
#[must_use]
pub fn note(context: &Context) -> Option<String> {
    matches!(context.change, Change::Known { .. })
        .then_some(())
        .filter(|()| context.change.touches(SIGNERS))
        .map(|()| {
            format!("`{SIGNERS}` changed: a key of the base's file must sign it; where that file holds no key, the first signer is enrolled on the owner's word, by the rule for merging.")
        })
}

/// The finding of a change to the signers that no key of the base's file
/// signed.
#[must_use]
pub fn held(context: &Context, system: &dyn System) -> Outcome {
    let Change::Known { from, .. } = &context.change else {
        return Outcome::default();
    };
    if !context.change.touches(SIGNERS) {
        return Outcome::default();
    }
    let base = match branch::at_base(system, &context.root, from, &[SIGNERS]) {
        Ok(texts) => texts.into_iter().next().map_or_default(|(_, text)| text),
        Err(failed) => return Outcome::failed(failed),
    };
    let read = |path: &str| system.read(&context.root.join(path)).unwrap_or_default();
    let folder = context.scratch(LINT).join("signers");
    let files = [
        ("base", base),
        ("new", read(SIGNERS)),
        ("signature", read(SIGNATURE)),
    ];
    for (name, text) in &files {
        if let Err(why) = system.write(&folder.join(name), text) {
            return unwritten(&why);
        }
    }
    let path = |name: &str| folder.join(name).display().to_string();
    let (base, new, signature) = (path("base"), path("new"), path("signature"));
    let args = [
        "signers",
        "--base",
        &base,
        "--new",
        &new,
        "--signature",
        &signature,
    ];
    match script(context, system, APPROVAL, &args) {
        Err(failed) => failed,
        Ok((_, output)) if output.succeeded() => Outcome::default(),
        Ok((_, output)) => Outcome::found(vec![Finding::new(
            LINT,
            SIGNERS,
            1,
            &format!(
                "The change to who may approve a release is not signed by a key that the base holds: {}",
                output.last_words()
            ),
            &format!(
                "Sign the new file with a key of the base's `{SIGNERS}`, under `munus-signers-change` (`packaging/approval.py` says how), into `{SIGNATURE}`; or undo the change."
            ),
        )]),
    }
}
