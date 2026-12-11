// SPDX-License-Identifier: Apache-2.0
//! A release made through the drivers, in process and through a running munus: a runtime gives a
//! task back to its address, and takes it again. The line of releases is met at the twelfth, where
//! the kernel stops as not built, since it does not yet serve the set-aside a release makes to the
//! scope's owner seat. So no journey reaches the line yet: this test holds where it is met.

use kit::{Address, Agent, Answer, Driver, Said};

use super::InProcess;
use super::http::Http;

/// How many releases meet the line of releases, by default.
const RELEASES: usize = 12;

/// What the kernel says where it stops at the release that meets the line.
const STOP: &str =
    "the release that meets the line of releases: its `aside` served to the scope's `owner` seat";

/// Has `ana` tell `bo` one thing, and `bo`'s runtime take it and release it eleven times, taking it
/// again each time, then a twelfth; returns what each release and take before the twelfth came
/// to, the words of the set-aside `ana` was served then, whether the task waited, and what the
/// twelfth came to.
fn released(driver: &mut dyn Driver) -> (Vec<Answer<()>>, Answer<usize>, Answer<bool>, Answer<()>) {
    let (ana, bo) = (Agent::named("ana"), Agent::named("bo"));
    kit::journey::opened(driver, &ana, &bo).unwrap();
    let said = Said {
        to: bo.clone(),
        text: "the flaky test is back".to_owned(),
        within: 3_600,
        id: "ana-1".to_owned(),
    };
    let Answer::Done(kit::Sent { task }) = driver.send(&ana, &said) else {
        panic!("the send was not done");
    };
    let mut before = vec![driver.take(&bo, &task)];
    for _ in 1..RELEASES {
        before.push(driver.release(&bo, &task));
        before.push(driver.take(&bo, &task));
    }
    let told = driver.asides(&Address::Agent(ana.clone()), &task);
    let waits = driver.waits(&ana, &task);
    let twelfth = driver.release(&bo, &task);
    (before, told, waits, twelfth)
}

/// The line of releases is met at the twelfth release, in process and through a running munus,
/// where the kernel stops as not built.
///
/// Scenario: in process, and through a running munus, `ana` tells `bo` one thing; `bo`'s runtime
/// takes it, and releases it and takes it again eleven times; `ana` reads what she was told and
/// whether the task waits; then the runtime releases it a twelfth time.
///
/// Expected behavior:
/// - in each tier, the take and every release and take before the twelfth are done;
/// - `ana` was told nothing of a set-aside, and the task waits;
/// - the twelfth release stops as not built, in the kernel's words in process, and as the
///   server's 501 carrying those words through a running munus.
#[test]
fn the_line_of_releases_is_met_at_the_twelfth_release_where_the_kernel_stops() {
    let inside = released(&mut InProcess::named("released"));
    let over = released(&mut Http::default());

    for (before, told, waits, _) in [&inside, &over] {
        assert_eq!(before.len(), 2 * RELEASES - 1);
        assert!(
            before.iter().all(|came| *came == Answer::Done(())),
            "{before:?}"
        );
        assert_eq!(*told, Answer::Done(0));
        assert_eq!(*waits, Answer::Done(true));
    }
    assert_eq!(inside.3, Answer::NotBuilt(STOP.to_owned()));
    let Answer::NotBuilt(said) = &over.3 else {
        panic!(
            "the twelfth release through a running munus came to {:?}",
            over.3
        );
    };
    assert!(said.contains(STOP), "{said}");
}
