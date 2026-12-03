// SPDX-License-Identifier: Apache-2.0
//! The harness's run: each kill aimed, the child ended, and the place checked after it.

use kernel::shape::ledger::Time;
use kernel::shape::seats::Region;
use store::{Begun, By, Capability, Counted, Era, Followers, Ledger, SeatHead, Store, Work};

use super::{Acknowledges, Child, EARLY, Ends, Harness, Tally, Word, Workload};
use crate::Ran;
use crate::calls::{entries_read_back, fed_whole, read, unwritten};
use crate::factory::{answered, fresh};
use crate::fixture::{
    carried as carried_in, carrier, entries_of, fed_of, head_after, ids, measure, party, served_by,
    space, worked_under,
};
use crate::judge::{self, last_said};

/// How many kills, of every eight, spin from the child's start without waiting for a word, so
/// that they may fall while the store opens and recovers.
const AT_START: u64 = 1;

/// The most steps a kill waits for the child to begin before it spins.
const FIRST: u64 = 40;

/// Draws numbers from a seed: splitmix64.
struct Draws(u64);

impl Draws {
    /// Returns a number below `bound`, 0 where it is 0.
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % bound.max(1)
    }
}

/// Holds what stands between kills on one place: the last step acknowledged and the last that
/// landed.
#[derive(Clone, Copy, Debug, Default)]
struct Standing {
    /// The last step a child said was acknowledged.
    acked: u64,
    /// The last step the store held after a kill.
    landed: u64,
}

/// Runs the harness: gated on durability, then each kill, then how many fell inside a step;
/// counts in `tally` how the kills fell, as far as the run went.
pub(super) async fn ended<F: Ends>(
    factory: &F,
    harness: &Harness,
    acknowledges: Acknowledges,
    tally: &mut Tally,
) -> Result<Ran, String>
where
    F::Opened: Ledger + Followers,
{
    let (mut place, first) = fresh(factory).await?;
    if first.lacks().contains(&Capability::Durability) {
        return Ok(Ran::Lacked(Capability::Durability));
    }
    drop(first);
    if harness.inside == 0 || harness.kills == 0 || harness.per_place == 0 {
        return Err(format!(
            "the harness asks {} kills, {} on each place, {} inside a step: none may be 0, or \
             nothing is held",
            harness.kills, harness.per_place, harness.inside
        ));
    }
    let mut draws = Draws(harness.seed);
    let mut standing = Standing::default();
    for kill in 0..harness.kills {
        if kill > 0 && kill % harness.per_place == 0 {
            place = answered("place", factory.place().await)?;
            standing = Standing::default();
        }
        let drawn_step = if draws.below(8) < AT_START {
            0
        } else {
            1 + draws.below(FIRST)
        };
        let spins = draws.below(harness.spins.saturating_add(1));
        // A child that acknowledges before the commit waits to be ended once it has acknowledged
        // the step it never commits, so every kill is aimed there, past every draw.
        let aim = match acknowledges {
            Acknowledges::AfterTheCommit => drawn_step,
            Acknowledges::BeforeTheCommit => EARLY,
        };
        let said = ended_once(factory, &place, acknowledges, (aim, spins)).await;
        let named = |found: String, said: &[Word]| {
            format!(
                "kill {kill} of {}, seed {}, aimed at step {aim} with {spins} spins, after the \
                 child said {}: {found}",
                harness.kills,
                harness.seed,
                last_said(said)
            )
        };
        let said = said.map_err(|(found, said)| named(found, &said))?;
        let (stands, read) = checked(factory, &place, &said, (standing, harness.workload))
            .await
            .map_err(|found| named(found, &said))?;
        standing = stands;
        tally.kills += 1;
        tally.at_start += u64::from(aim == 0);
        tally.inside += u64::from(judge::inside(&said, acknowledges));
        tally.landed_unacknowledged += u64::from(standing.landed > standing.acked);
        tally.carried += u64::from(read.is_some());
    }
    judge::enough(tally.inside, harness.kills, harness.inside)?;
    Ok(Ran::Held)
}

/// Starts a child, waits for it to begin the step it is aimed at, spins and ends it; returns
/// every word it said, or what was wrong with what was said so far. A child that says it holds
/// is ended there; one that acknowledges before the commit must say so right after the step it
/// is aimed at.
async fn ended_once<F: Ends>(
    factory: &F,
    place: &F::Place,
    acknowledges: Acknowledges,
    (aim, spins): (u64, u64),
) -> Result<Vec<Word>, (String, Vec<Word>)> {
    let mut child = factory
        .start(place, acknowledges)
        .await
        .map_err(|error| (format!("`start` answered `{}`", error.code()), Vec::new()))?;
    let mut said = Vec::new();
    let mut heard = 0;
    while heard < aim {
        match child.said().await {
            Ok(Some(word)) => {
                heard += u64::from(match acknowledges {
                    Acknowledges::AfterTheCommit => matches!(word, Word::Begun(_)),
                    Acknowledges::BeforeTheCommit => matches!(word, Word::Acknowledged(_)),
                });
                let ends = matches!(word, Word::Stopped(_) | Word::Held(_));
                said.push(word);
                if ends {
                    break;
                }
            }
            Ok(None) => break,
            Err(error) => return Err((format!("`said` answered `{}`", error.code()), said)),
        }
    }
    let held = match acknowledges {
        Acknowledges::BeforeTheCommit if heard == aim => holds(&mut child, &mut said).await,
        Acknowledges::AfterTheCommit | Acknowledges::BeforeTheCommit => Ok(()),
    };
    let ended = match child.end(spins).await {
        Ok(ended) => ended,
        Err(error) => return Err((format!("`end` answered `{}`", error.code()), said)),
    };
    said.extend(ended.said);
    if let Err(found) = judge::not_stopped(&said).and(held) {
        return Err((found, said));
    }
    if !ended.killed {
        return Err((
            "the child ended by itself before it was ended".to_owned(),
            said,
        ));
    }
    judge::in_order(&said).map_err(|found| (found, said.clone()))?;
    Ok(said)
}

/// Reads the word a child that acknowledges before the commit says right after it acknowledged
/// the step it never commits, into `said`: that it holds, or what it said in its place.
async fn holds<C: Child>(child: &mut C, said: &mut Vec<Word>) -> Result<(), String> {
    let acknowledged = said.last().map_or_else(String::new, Word::line);
    match child.said().await {
        Ok(Some(Word::Held(k))) => {
            said.push(Word::Held(k));
            Ok(())
        }
        Ok(Some(word)) => {
            let found = format!(
                "the child said `{}` after `{acknowledged}`, where it holds",
                word.line()
            );
            said.push(word);
            Err(found)
        }
        Ok(None) => Err(format!(
            "the child's output ended after `{acknowledged}`, where it holds"
        )),
        Err(error) => Err(format!("`said` answered `{}`", error.code())),
    }
}

/// Checks the place after a kill: the store's own check, then on a new handle a whole workload
/// step within what the child said, its whole feed, its last entries by id, nothing of the step
/// after and what its workload carried; returns what stands for the next kill, and what was read of
/// what the steps carried, none for a plain workload.
async fn checked<F: Ends>(
    factory: &F,
    place: &F::Place,
    said: &[Word],
    (before, workload): (Standing, Workload),
) -> Result<(Standing, Option<Carried>), String>
where
    F::Opened: Ledger + Followers,
{
    answered("sound", factory.sound(place).await)?;
    let store = answered("open", factory.open(place).await)?;
    let s = space("a");
    let found = read(&store, &s, By::Party(party())).await?;
    let (k, era) = (judge::step_whole(&found)?, found.era);
    let acked = judge::kept(said, (before.acked, before.landed), k)?;
    let fed = fed_whole(&store, &s, 1000).await?;
    judge::fed(
        "the feed after the kill",
        &fed,
        &fed_of(&entries_of(&s, era, 1, k)),
    )?;
    if k > 0 {
        entries_read_back(&store, &s, era, k.saturating_sub(1).max(1), k).await?;
    }
    unwritten(&store, &s, &ids(k + 1)).await?;
    let read = match workload {
        Workload::Plain => None,
        Workload::Carrying => Some(carried(&store, era, k).await?),
    };
    Ok((Standing { acked, landed: k }, read))
}

/// What a store gave back of what the carrying steps carried.
type Carried = (SeatHead, Work, Begun, Counted);

////// Holds that the store gives back exactly what the carrying steps up to `k` carried: the item
/// each served, in order, the work of step `k`, and a hold begun at the carrier's seat and a fact that counts
/// for each,
/// every read at the head after step `k`; returns what it read.
async fn carried<L: Ledger>(store: &L, era: Era, k: u64) -> Result<Carried, String> {
    let (s, head) = (space("a"), head_after(k));
    let served = answered("served", store.served(&s, &carrier()).await)?;
    let given = SeatHead {
        era,
        head,
        served: (1..=k).map(served_by).collect(),
    };
    if served != given {
        return Err(format!(
            "after the kill the steps served {} items, the last {:?}, at {:?}, where {k} were due, \
             the last {:?}, each in its order, at {head:?}",
            served.served.len(),
            served.served.last(),
            served.head,
            given.served.last()
        ));
    }
    let worked = answered("worked", store.worked(&s, &worked_under()).await)?;
    let at = (k > 0).then_some(Time(k));
    judge::equal(
        "the last work, after the kill",
        &worked,
        &Work { era, head, at },
    )?;
    let begun = answered("begun", store.begun(&s, &Region::Seat(carrier())).await)?;
    judge::equal(
        "the holds begun, after the kill",
        &begun,
        &Begun {
            era,
            head,
            count: k,
        },
    )?;
    let (named, group) = (measure(), carried_in());
    let counted = store.counted(&s, (&named, &group), None, Time(k), None);
    let counted = answered("counted", counted.await)?;
    judge::equal(
        "what counts, after the kill",
        &counted,
        &Counted {
            era,
            head,
            count: k,
        },
    )?;
    Ok((served, worked, begun, counted))
}

#[cfg(test)]
mod tests;
