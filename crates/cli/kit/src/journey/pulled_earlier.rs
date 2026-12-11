// SPDX-License-Identifier: Apache-2.0
//! The journey `a-turn-that-pulled-earlier-finished-later`: the line of showings counts the
//! showings in the order of the pulls that made them, not in the order their turns ended. A sender
//! tells a recipient two things, and its runtime takes both. A turn opens on the second. Ten
//! minutes on, a second turn is shown the first. The sender then tells a third thing, which waits:
//! a pull is a signal, whose place in the order is the revision it saw, so this puts the next pull
//! after the last. The turn that opened first is then shown the first too, by that later pull,
//! with the second, in the order of the head. Its hour runs out, so it ended unfinished, and a pull
//! of it is refused `turn_ended`. A minute after that, the turn that pulled the first earlier,
//! still within its own hour, is ended by `attend`, with no cursor: it finished, after the other
//! ended, and nothing ends. The turn that pulled later and ended unfinished still counts, since
//! the showings run in the order of the pulls. Two sessions in a row are then shown the first and
//! die. That is three showings in a row, ended unfinished, since the one that finished, so the
//! next session's pull sets the first aside in place of showing it: its sender is told once, the
//! agent nothing, and it has not ended and still waits. A count in the order the turns ended would
//! put the finished turn after the unfinished one, count two, and show it again.

use core::slice;

use crate::driver::{Driver, Refusal, Said, Shown};
use crate::invariant::Invariant;
use crate::journey::{Came, Journey, Under, done, held, kept_aside, refused, sent, served, shown};

/// The journey.
pub const JOURNEY: Journey = Journey {
    word: "a-turn-that-pulled-earlier-finished-later",
    says: "A sender tells a recipient two things, and its runtime takes both; a turn opens on the second; ten minutes on, a second turn is shown the first; the sender tells a third thing, so the next pull sees a later revision; the turn that opened first is then shown the first too, by that later pull; that turn's hour runs out, so it ended unfinished; a minute later the turn that pulled the first earlier is attended, with no cursor, so it finished after the other ended, and nothing ends; two sessions in a row are shown the first and die; counted in the order of the pulls, three showings in a row ended unfinished since the one that finished, so the next session's pull sets the first aside in place of showing it: its sender is told once, the agent nothing, and it has not ended and still waits.",
    holds: &[Invariant::NothingLost, Invariant::EndingsReachTheSender],
    under: &[Under::Nothing],
    restarts: false,
    run,
};

/// How long each task may stay open, in seconds: four hours, which the journey's clock never
/// reaches.
const WITHIN: u64 = 14_400;

/// What the sender tells first, the task the line counts.
const FIRST: &str = "the disk is filling up";

/// What it tells next, which the turn that opened first opens on.
const SECOND: &str = "the backup ran late";

/// What it tells between the two pulls of the first, so that the later sees a later revision.
const THIRD: &str = "the certificate renews tonight";

/// The turn that opens first, on the second task, and pulls the first later.
const OPENED_FIRST: &str = "opened-first";

/// The turn that pulls the first task first, and is attended after the other ended.
const PULLED_FIRST: &str = "pulled-first";

/// The name each later session gives the turn it dies in.
const TURN: &str = "work";

/// How long after the turn that opened first the turn that pulled first opens, in seconds.
const LATER: u64 = 600;

/// How far the clock then moves: a minute past the hour of the turn that opened first, and within
/// the hour of the turn that pulled first.
const PAST: u64 = 3_060;

/// Runs the journey through `driver`.
fn run(driver: &mut dyn Driver, _: Under) -> Came {
    held(pulled_earlier(driver))
}

/// A turn that pulled earlier and finished later: each `?` ends the run where a step did not come
/// as expected.
fn pulled_earlier(driver: &mut dyn Driver) -> Result<(), Came> {
    let (ana, bo, task) = sent(driver, FIRST, WITHIN)?;
    done("take the first", driver.take(&bo, &task))?;
    let said = Said {
        to: bo.clone(),
        text: SECOND.to_owned(),
        within: WITHIN,
        id: "ana-2".to_owned(),
    };
    let other = done("send the second", driver.send(&ana, &said))?.task;
    done("take the second", driver.take(&bo, &other))?;
    let (first, second) = (Shown::saying(&task, FIRST), Shown::saying(&other, SECOND));
    let fetch = slice::from_ref(&task);
    shown(
        "the turn that opened first: its pull of the second",
        driver.pull(&bo, OPENED_FIRST, slice::from_ref(&other)),
        slice::from_ref(&second),
    )?;
    done("ten minutes on", driver.advance(LATER))?;
    shown(
        "the turn that pulled first: its pull of the first",
        driver.pull(&bo, PULLED_FIRST, fetch),
        slice::from_ref(&first),
    )?;
    let third = Said {
        to: bo.clone(),
        text: THIRD.to_owned(),
        within: WITHIN,
        id: "ana-3".to_owned(),
    };
    done("send the third", driver.send(&ana, &third))?;
    shown(
        "the turn that opened first: its later pull of the first",
        driver.pull(&bo, OPENED_FIRST, fetch),
        &[first.clone(), second],
    )?;
    done(
        "past the hour of the turn that opened first",
        driver.advance(PAST),
    )?;
    refused(
        "a pull of the turn that opened first, past its hour",
        driver.pull(&bo, OPENED_FIRST, fetch),
        |refusal: &Refusal| refusal.code == "turn_ended",
        "`turn_ended`",
    )?;
    done(
        "the attend of the turn that pulled first",
        driver.attend(&bo, PULLED_FIRST),
    )?;
    served("read after the attend", driver.endings(&ana, &task), &[])?;
    let due = [first];
    for _ in 0..2 {
        shown(
            "a pull after the turn that finished",
            driver.pull(&bo, TURN, fetch),
            &due,
        )?;
        done("a new session's start", driver.register(&bo))?;
    }
    shown(
        "the next session's pull",
        driver.pull(&bo, TURN, fetch),
        &[],
    )?;
    kept_aside(driver, &ana, &bo, &task)
}
