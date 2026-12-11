// SPDX-License-Identifier: Apache-2.0
//! A release made through the drivers, in process and through a running munus: a runtime gives a
//! task back to its address, and takes it again. The twelfth meets the line of releases and sets
//! the task aside in its own step, telling its sender and the scope's owner. In process the paired
//! driver makes each release through the wire and as the kernel's, and reads the owner's words too;
//! through a running munus they are not read, since the server does not serve a read made as the
//! owner.

use kit::{Address, Agent, Answer, Driver, Said};

use super::http::Http;
use super::paired::{Notes, Paired};

/// How many releases meet the line of releases, by default.
const RELEASES: usize = 12;

/// What a run of the releases came to: each release and take before the twelfth, the words of the
/// set-aside served to the sender then, the twelfth release, and the words served after it to the
/// sender and to the agent.
type Released = (
    Vec<Answer<()>>,
    Answer<usize>,
    Answer<()>,
    Answer<usize>,
    Answer<usize>,
);

/// Has `ana` tell `bo` one thing, and `bo`'s runtime take it and release it eleven times, taking it
/// again each time, then a twelfth; returns what each came to and what `ana` and `bo` were told,
/// and the task.
fn released(driver: &mut dyn Driver) -> (Released, kit::Task) {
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
    let (sender, agent) = (Address::Agent(ana), Address::Agent(bo.clone()));
    let mut before = vec![driver.take(&bo, &task)];
    for _ in 1..RELEASES {
        before.push(driver.release(&bo, &task));
        before.push(driver.take(&bo, &task));
    }
    let told_before = driver.asides(&sender, &task);
    let twelfth = driver.release(&bo, &task);
    let told = driver.asides(&sender, &task);
    let agent_told = driver.asides(&agent, &task);
    ((before, told_before, twelfth, told, agent_told), task)
}

/// The twelfth release sets the task aside, telling its sender and the scope's owner, in process
/// through the paired driver and through a running munus.
///
/// Scenario: in process through the paired driver, which makes each call through the wire and as
/// the kernel's and compares them, and through a running munus: `ana` tells `bo` one thing; `bo`'s
/// runtime takes it, and releases it and takes it again eleven times; `ana` reads what she was
/// told; the runtime releases it a twelfth time; `ana` and `bo` read what they were told, and in
/// process the scope's owner too.
///
/// Expected behavior:
/// - in each tier, the take and every release and take before the twelfth are done, and `ana` was
///   told nothing then;
/// - the twelfth release is done, `ana` is told once that the task was set aside, and `bo` never;
/// - in process the owner is told once too, and the paired driver finds no difference between the
///   wire and the kernel over its acts, the releases among them.
#[test]
fn the_twelfth_release_sets_the_task_aside_telling_its_sender_and_the_owner() {
    let notes = Notes::default();
    let mut paired = Paired::named("released", &notes);
    let (inside, task) = released(&mut paired);
    let owner = paired.asides(&Address::Owner, &task);
    let (over, _) = released(&mut Http::default());

    for (before, told_before, twelfth, told, agent_told) in [&inside, &over] {
        assert_eq!(before.len(), 2 * RELEASES - 1);
        assert!(
            before.iter().all(|came| *came == Answer::Done(())),
            "{before:?}"
        );
        assert_eq!(*told_before, Answer::Done(0));
        assert_eq!(*twelfth, Answer::Done(()));
        assert_eq!(*told, Answer::Done(1));
        assert_eq!(*agent_told, Answer::Done(0));
    }
    assert_eq!(owner, Answer::Done(1));
    let found = notes.borrow();
    assert_eq!(found.differences, Vec::<String>::new());
    let acts = found.calls.get("act").copied().unwrap_or_default();
    assert!(acts >= 2 * RELEASES, "{acts} acts compared");
}
