// SPDX-License-Identifier: Apache-2.0
//! The model as a child process, started from a command given to it: a model that ends before
//! the walk does, and one that ends with a failure, are each a fault.

use std::process::Command;

use replay::driver::Fault;
use replay::replay::Replayed;
use replay::walk::child::Running;
use replay::walk::live::walk;

/// A program run by the shell, standing for the model.
fn shell(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    command
}

/// A model that ends before the walk does is a fault of the walk, and one that ends with a
/// failure is a fault when it is ended.
///
/// Scenario: in place of the model, a program that reads the walk's first line and ends with
/// nothing said; and a program that ends at once with the status 3.
///
/// Expected behavior:
/// - the walk with the first faults: the model ended before the walk did; and ending that model
///   is clean;
/// - ending the second is a fault that says how it ended.
#[test]
fn a_model_that_ends_before_the_walk_or_with_a_failure_is_a_fault() {
    let mut silent = Running::start(shell("read line")).unwrap();
    let walked = walk(&mut silent, &mut |_| Replayed::Passed { steps: 0 }, 1, 6);
    let ended = silent.end();
    let failing = Running::start(shell("exit 3")).unwrap().end();

    assert_eq!(
        walked,
        Err(Fault("the model ended before the walk did".to_owned()))
    );
    assert_eq!(ended, Ok(()));
    assert_eq!(
        failing,
        Err(Fault("the model ended with exit status: 3".to_owned()))
    );
}
