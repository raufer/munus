// SPDX-License-Identifier: Apache-2.0
//! A change to who may approve a release, judged against the base's file.

use xtask::context::Context;
use xtask::release::Release;
use xtask::stage::Stage;

use crate::fake::{Fake, exits};
use crate::tree;

/// The stage's findings on `fake` with `.github/allowed_signers` changed
/// against the base, whose file is `base`.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fails the test that calls it"
)]
fn signers_changed(fake: Fake, base: &str) -> Vec<String> {
    let fake = fake
        .in_git("M\0.github/allowed_signers\0", "")
        .answering("git ls-tree", exits(0, ".github/allowed_signers\0"))
        .answering("git show", exits(0, base));
    let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
    context.change = xtask::changed::read(&fake, &context.root, &xtask::changed::Base::Default)
        .expect("the fake answers git");
    assert!(
        Release
            .detail(&context)
            .is_some_and(|note| note.contains("held by the rule for merging"))
    );
    let mut outcome = Release.run(&context, &fake);
    outcome.settle();
    outcome.findings.iter().map(ToString::to_string).collect()
}

/// The stage finds a change to the signers that the script judging it against
/// the base's file refuses, and nothing in one it passes.
///
/// Scenario: a change to `.github/allowed_signers` against a base whose file
/// holds one key; the script that judges it first refuses it, as a change with
/// no signature beside it, and then passes it, naming the signer.
///
/// Expected behavior:
/// - each time, the stage gives a note, and the note holds
///   `held by the rule for merging`;
/// - for the refused change, some finding opens with
///   `[release] .github/allowed_signers:1` and holds
///   `not signed by a key that the base holds` and `no signature beside it`;
/// - for the passed change, no finding holds `allowed_signers`.
#[test]
fn a_change_to_the_signers_is_judged_against_the_base_s_file() {
    let refused = signers_changed(
        tree().answering(
            "approval.py signers",
            exits(1, "approval.py: the change to the signers file is refused: the signers file changed with no signature beside it.\n"),
        ),
        "owner ssh-ed25519 AAAA\n",
    );
    let signed = signers_changed(
        tree().answering("approval.py signers", exits(0, "owner\n")),
        "owner ssh-ed25519 AAAA\n",
    );

    assert!(
        refused.iter().any(
            |line| line.starts_with("[release] .github/allowed_signers:1")
                && line.contains("not signed by a key that the base holds")
                && line.contains("no signature beside it")
        ),
        "{refused:?}"
    );
    assert!(
        !signed.iter().any(|line| line.contains("allowed_signers")),
        "{signed:?}"
    );
}
