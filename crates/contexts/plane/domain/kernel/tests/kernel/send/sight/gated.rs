// SPDX-License-Identifier: Apache-2.0
//! Where sight and the caps meet in one send (§6.7, §8.1, §8.2, §8.3). A send about a task can do
//! two things at once: its sight brings a hold's end due, and a cap gates the task it opens. Its
//! entries then follow in that order, each at its own next place: what sight brought due, then the
//! send, then the plane's `gate`.

use munus_kernel::acts::Stated;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Revision, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::rules::Bound;
use munus_kernel::shape::seats::{Breaks, Lease};

use crate::saying::acts::{AGENTS, bare, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::talk::{lined, name, seat};

/// Each entry `came` appended: its act, what it said first, and its place.
fn placed(came: &Came) -> Vec<(Act, Said, Revision)> {
    match came {
        Ok(Ok(verdict)) => verdict
            .entries()
            .map(|entry| (entry.act, entry.declared.said[0].clone(), entry.revision))
            .collect(),
        Ok(Err(_)) | Err(_) => Vec::new(),
    }
}

/// A space in which ana binds `review/space` as `agent/ana` and sent `x` to it, opening `task-1`,
/// then `x` to `agent/cy`, under `lines`; `review` then takes a lease of 100 seconds of silence,
/// and the time is 150. Returns it, and the place of the last entry it recorded.
fn lapsing(lines: Vec<munus_kernel::shape::rules::Clause>) -> (World, u64) {
    let mut world = World::new(&AGENTS, &["ana"]);
    let ana = Some(seat("agent", "ana"));
    world.must(
        "ana",
        ana.clone(),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    world.must(
        "ana",
        ana,
        Stated::Send(send(&seat("agent", "cy"), Vec::new())),
    );
    world.lines = lines;
    if let Some(role) = world.state.roles.get_mut(&name("review")) {
        role.lease = Some(Lease {
            silence: Time(100),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(150);
    let last = world
        .state
        .entries
        .last()
        .map_or(0, |entry| entry.revision.0);
    (world, last)
}

/// ana's message, as `agent/ana`, to `agent/cy` about `task-1`.
fn cited(world: &mut World) -> Came {
    world.act(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(about(&seat("agent", "cy"), "task-1")),
    )
}

/// A send whose sight brings a hold's end due takes its place after that end: the end at the next
/// place, the send at the one after.
///
/// Scenario: as `lapsing`, under no line. At 150, as `agent/ana`, ana sends `agent/cy` a message
/// about `task-1`, which she sees as its sender, so it opens a task of its own (§8.1, step 4;
/// §8.2; §8.3).
///
/// Expected behavior:
/// - the send is admitted, and records the end of ana's hold, `lapsed`, at the place after the
///   last one recorded before, and its own entry at the place after that.
#[test]
fn a_send_whose_sight_ends_a_hold_takes_the_place_after_that_end() {
    let (mut world, last) = lapsing(Vec::new());

    let came = cited(&mut world);

    assert_eq!(
        placed(&came)
            .into_iter()
            .map(|(act, said, place)| (act, (act != Act::Send).then_some(said), place.0))
            .collect::<Vec<_>>(),
        vec![
            (Act::Reaction(Reaction::End), Some(bare("lapsed")), last + 1),
            (Act::Send, None, last + 2),
        ]
    );
}

/// A send whose sight brings a hold's end due, and whose new task the cap of unattended tasks
/// gates, records the hold's end, then the send, then the plane's `gate`. Each takes the next
/// place after the one before it, the send after what fell due.
///
/// Scenario: as `lapsing`, under the cap of unattended tasks at 1. At 150, as `agent/ana`, ana
/// sends `agent/cy` a message about `task-1`. She sees it as its sender, so the message opens a
/// task of its own at cy, cy's second (§6.7; §8.1, step 4; §8.2; §8.3).
///
/// Expected behavior:
/// - the send is admitted, and records three entries: the end of ana's hold, `lapsed`; the send;
///   and the plane's `gate`, stating `cap`;
/// - they take the three places after the last one recorded before, in that order.
#[test]
fn a_send_whose_sight_ends_a_hold_and_whose_task_a_cap_gates_records_the_end_the_send_and_the_gate()
{
    let (mut world, last) = lapsing(vec![lined("unattended", Bound::Count(1))]);

    let came = cited(&mut world);

    let entries = placed(&came);
    assert_eq!(
        entries
            .iter()
            .map(|(act, said, _)| (*act, said.clone()))
            .filter(|(act, _)| *act != Act::Send)
            .collect::<Vec<_>>(),
        vec![
            (Act::Reaction(Reaction::End), bare("lapsed")),
            (Act::Reaction(Reaction::Gate), bare("cap")),
        ]
    );
    assert_eq!(
        entries
            .iter()
            .map(|(act, _, place)| (*act, place.0))
            .collect::<Vec<_>>(),
        vec![
            (Act::Reaction(Reaction::End), last + 1),
            (Act::Send, last + 2),
            (Act::Reaction(Reaction::Gate), last + 3),
        ]
    );
}
