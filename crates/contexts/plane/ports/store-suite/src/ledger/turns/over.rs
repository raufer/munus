// SPDX-License-Identifier: Apache-2.0
//! The clauses of what rests on what was read beside the ledger: a step's turn, written only over
//! the turn it read; and a signal's last value, kept over the value read and rested on by its bytes.

use kernel::shape::ledger::{Generation, Id, Name, Signal};
use store::{Beside, Keep, Kept, Ledger, Turns, ValueOver};

use super::kept::turning;
use super::{Clause, ended, key, pulled, read, turn, written_over};
use crate::calls::{commit, opened};
use crate::factory::answered;
use crate::fixture::{EMPTY, at};
use crate::{Broken, Factory, Ran, judge};

/// A keep over a value read: the bytes kept, the bytes read, and what is due of it.
type Keeping<'a> = (&'a [u8], Option<&'a [u8]>, Keep);

/// Holds that a step's turn lands only where the turn under its key is still the one the step
/// read, or none stands where none was read, and that a moved head is found before a moved turn
/// (§4.6, §10).
///
/// In the space `a`, a pull keeps `u` of `r1`, open. A step that ends `u` over none, and one over
/// bytes `u` never held, each find it moved, and write nothing; a second pull moves `u`; a step
/// that ends `u` over the first `u` finds it moved; one over the `u` the second pull kept lands
/// at revision 1; and a step on the empty head over the first `u` finds the head moved. Then `u`
/// reads ended, as the step that landed wrote it.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_step_s_turn_lands_only_over_the_turn_it_read<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::AStepSTurnLandsOnlyOverTheTurnItRead;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let first = turn(("r1", "u"), &[("t1", 0)], "u first");
            let second = turn(("r1", "u"), &[("t1", 0), ("t2", 0)], "u second");
            let never = turn(("r1", "u"), &[], "never held");
            let closing = ended(turn(("r1", "u"), &[("t1", 0), ("t2", 0)], "u ended"));
            let moved = vec![(Id("r1".to_owned()), Generation(1), Name("u".to_owned()))];
            judge::equal(
                "the first pull",
                &pulled(&store, &a, &first, None).await?,
                &Keep::Kept,
            )?;
            let stale = [None, Some(&never)];
            for (n, read) in stale.into_iter().enumerate() {
                let step = turning(
                    &a,
                    era,
                    EMPTY,
                    &format!("stale{n}"),
                    vec![written_over(closing.clone(), read)],
                );
                judge::moved_turns(&commit(&store, step).await, moved.clone())?;
            }
            let again = pulled(&store, &a, &second, Some(&first)).await?;
            judge::equal("the second pull", &again, &Keep::Kept)?;
            let behind = turning(
                &a,
                era,
                EMPTY,
                "behind",
                vec![written_over(closing.clone(), Some(&first))],
            );
            judge::moved_turns(&commit(&store, behind).await, moved)?;
            let ending = turning(
                &a,
                era,
                EMPTY,
                "end",
                vec![written_over(closing.clone(), Some(&second))],
            );
            judge::landed(&commit(&store, ending).await, at(1, 1))?;
            let late = turning(
                &a,
                era,
                EMPTY,
                "late",
                vec![written_over(closing.clone(), Some(&first))],
            );
            judge::moved_head(&commit(&store, late).await, at(1, 1))?;
            let due = Turns {
                era,
                head: at(1, 1),
                turns: vec![closing],
            };
            judge::equal(
                "`u` after the step",
                &read(&store, &a, key("r1", "u")).await?,
                &due,
            )?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Holds that a signal's last value is kept over the value read only while it still stands, or
/// none stands where none was read, and that a step resting on a value by its bytes lands only
/// while that value stands; neither takes a revision of its own (§1.3).
///
/// In the space `a`, the cursor `c`'s value `1` is kept over none; `2` over none, and over `0`,
/// each find it moved; `2` over `1` is kept. A step resting on `c`'s value `1`, and one resting on
/// none of it, each find the signal changed; one resting on `c`'s `2` and on none of `d` lands at
/// revision 1. Then `c` reads `2`.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn a_value_is_kept_and_rested_on_only_as_it_was_read<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger + Beside,
{
    let clause = Clause::AValueIsKeptAndRestedOnOnlyAsItWasRead;
    clause.judged(
        async {
            let (_place, store, a, era) = opened(factory).await?;
            let (c, d) = (Id("c".to_owned()), Id("d".to_owned()));
            let value = |bytes: &[u8]| Kept {
                at: kernel::shape::ledger::Time(1),
                value: bytes.to_vec(),
                due: None,
            };
            let keeps: [Keeping<'_>; 4] = [
                (b"1", None, Keep::Kept),
                (b"2", None, Keep::Moved),
                (b"2", Some(b"0"), Keep::Moved),
                (b"2", Some(b"1"), Keep::Kept),
            ];
            for (kept, over_read, due) in keeps {
                let answer = store
                    .keep_over(&a, (Signal::Cursor, &c), value(kept), EMPTY, over_read)
                    .await;
                let what = format!("the keep of {kept:?} over {over_read:?}");
                judge::equal(&what, &answered("keep_over", answer)?, &due)?;
            }
            let resting = |name: &str, rests: Vec<(&Id, Option<&[u8]>)>| {
                let mut step = turning(&a, era, EMPTY, name, Vec::new());
                step.values = (rests.into_iter())
                    .map(|(about, read)| ValueOver {
                        signal: Signal::Cursor,
                        about: about.clone(),
                        read: read.map(<[u8]>::to_vec),
                    })
                    .collect();
                step
            };
            let changed = vec![(Signal::Cursor, c.clone())];
            let stale = resting("stale", vec![(&c, Some(b"1"))]);
            judge::moved_signals(&commit(&store, stale).await, changed.clone())?;
            let unread = resting("unread", vec![(&c, None)]);
            judge::moved_signals(&commit(&store, unread).await, changed)?;
            let standing = resting("standing", vec![(&c, Some(b"2")), (&d, None)]);
            judge::landed(&commit(&store, standing).await, at(1, 1))?;
            let last = store.signal(&a, Signal::Cursor, &c).await;
            let last = answered("signal", last)?.map(|kept| kept.value);
            judge::equal("`c`'s last value", &last, &Some(b"2".to_vec()))?;
            Ok(Ran::Held)
        }
        .await,
    )
}
