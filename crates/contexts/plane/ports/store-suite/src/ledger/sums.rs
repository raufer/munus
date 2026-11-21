// SPDX-License-Identifier: Apache-2.0
//! The clause of the read of one group of a measure over a window: what each step appended reads
//! back in each window that holds its time, as the kernel's own function sums it (§1.4).

use kernel::ledger::measure::summed;
use kernel::shape::ledger::{Digest, Grouped, Measure, Name, Space, Time, Window};
use store::{Appended, Era, Ledger, Summed};

use super::Clause;
use crate::calls::{commit, opened};
use crate::factory::answered;
use crate::fixture::{EMPTY, at, author, entry, id, party, space, step};
use crate::{Broken, Factory, Ran, judge};

/// The lengths of the rolling windows read.
const LENGTHS: [u64; 9] = [0, 1, 2, 8, 9, 10, 18, 19, 100];

/// The times each window is read at, before, at and after each step's time.
const NOWS: [u64; 12] = [9, 11, 12, 13, 20, 21, 29, 30, 31, 40, 41, 45];

/// The times a fixed window starts or ends at, around each step's time.
const EDGES: [u64; 8] = [0, 11, 12, 13, 20, 21, 30, 31];

/// One group of a measure the clause reads: the measure's name, the group, and the amounts due in
/// it, each at the time of its step.
type Due<'a> = (&'a str, &'a [Grouped], Vec<(Time, i64)>);

/// Returns the measure of the given name.
fn measure(name: &str) -> Measure {
    Measure {
        name: Name(name.to_owned()),
    }
}

/// Returns an amount for one group of a measure.
fn adds(name: &str, group: &[Grouped], amount: i64) -> Appended {
    Appended {
        measure: measure(name),
        group: group.to_vec(),
        amount,
    }
}

/// Returns every window read: each rolling length, and each fixed window between two edges.
fn windows() -> Vec<Window> {
    let rolling = LENGTHS.map(|length| Window::Rolling(Time(length)));
    let fixed = EDGES.iter().flat_map(|from| {
        EDGES.map(|to| Window::Fixed {
            from: Time(*from),
            to: Time(to),
        })
    });
    rolling.into_iter().chain(fixed).collect()
}

/// Holds that an amount a step adds to one group of a measure reads back in the sum over every
/// window that holds the step's time and in none that does not, and not by another group or
/// another measure (§1.4).
///
/// Five steps add to groups of three measures: the first, of two entries at the times 10 and 12,
/// stands at 12, the time of its last entry; the groups are a party, a party with a content's
/// digest, and what a message is about, none; a step on a moved head adds to them too and is
/// refused. Over every rolling window of nine lengths and every fixed window between eight
/// edges, read at twelve times before, at and after each step's, each group's sum is what the
/// kernel's own function sums from the amounts that landed, each at its step's time, and the
/// read gives the era and the head. The same values in another order, a group never added to and
/// the group of the other measure each read as their own. Three amounts at the largest value, one
/// and minus one, in that order, sum as the kernel sums them in the order of their steps; and the
/// same three added to a third measure by one step, in that order, sum as the kernel sums them in
/// the order the step names them, the largest less one, where the reverse would read the largest.
/// A step in another space adds to the same group first; it is read there alone, and never here.
///
/// # Errors
///
/// [`Broken`] when the store does not hold it.
pub async fn an_amount_reads_back_in_every_window_that_holds_its_step<F: Factory>(
    factory: &F,
) -> Result<Ran, Broken>
where
    F::Opened: Ledger,
{
    let clause = Clause::AnAmountReadsBackInEveryWindowThatHoldsItsStep;
    clause.judged(
        async {
            let (_place, store, s, era) = opened(factory).await?;
            let seat = [Grouped::Party(party())];
            let paired = [
                Grouped::Party(party()),
                Grouped::Digest(Digest("d".to_owned())),
            ];
            let about = [Grouped::About(None)];
            let elsewhere = space("b");
            let mut beside = step(
                &elsewhere,
                era,
                EMPTY,
                vec![entry(at(1, 1), 12, &author("p"), "b", b"b")],
                Vec::new(),
            );
            beside.measures = vec![adds("m", &seat, 10_000)];
            judge::landed(&commit(&store, beside).await, at(1, 1))?;
            written(&store, &s, era, (&seat, &paired, &about)).await?;
            let head = at(1, 7);
            let rows: [Due<'_>; 7] = [
                ("m", &seat, landed(&[(12, 5), (20, 7), (30, -2)])),
                (
                    "within",
                    &seat,
                    landed(&[(30, i64::MAX), (30, 1), (30, -1)]),
                ),
                ("m", &paired, landed(&[(12, 100)])),
                ("m", &about, landed(&[(40, i64::MAX), (40, 1), (41, -1)])),
                ("other", &seat, landed(&[(12, 1000)])),
                ("m", &[paired[1].clone(), paired[0].clone()], Vec::new()),
                ("m", &[Grouped::About(Some(id("x")))], Vec::new()),
            ];
            for (name, group, rows) in &rows {
                for window in windows() {
                    for now in NOWS {
                        let what = format!(
                            "the sum of `{name}` for {group:?} over {window:?} read at {now}"
                        );
                        let found = store
                            .sum(&s, &measure(name), group, window, Time(now))
                            .await;
                        let due = Summed {
                            era,
                            head,
                            sum: summed(rows, window, Time(now)),
                        };
                        judge::equal(&what, &answered("sum", found)?, &due)?;
                    }
                }
            }
            let wide = Window::Rolling(Time(100));
            let found = store
                .sum(&elsewhere, &measure("m"), &seat, wide, Time(45))
                .await;
            let due = Summed {
                era,
                head: at(1, 1),
                sum: 10_000,
            };
            let what = format!("the sum of `m` for {seat:?} in `b` over {wide:?} read at 45");
            judge::equal(&what, &answered("sum", found)?, &due)?;
            Ok(Ran::Held)
        }
        .await,
    )
}

/// Returns amounts as they landed, each at the time of its step.
fn landed(amounts: &[(u64, i64)]) -> Vec<(Time, i64)> {
    amounts
        .iter()
        .map(|(time, amount)| (Time(*time), *amount))
        .collect()
}

/// Commits the clause's steps, each landing where it is due and the one on a moved head refused,
/// the last at (1, 7).
async fn written<L: Ledger>(
    store: &L,
    s: &Space,
    era: Era,
    (seat, paired, about): (&[Grouped], &[Grouped], &[Grouped]),
) -> Result<(), String> {
    let p = author("p");
    let mut first = step(
        s,
        era,
        EMPTY,
        vec![
            entry(at(1, 1), 10, &p, "one", b"one"),
            entry(at(1, 2), 12, &p, "two", b"two"),
        ],
        Vec::new(),
    );
    first.measures = vec![
        adds("m", seat, 5),
        adds("m", paired, 100),
        adds("other", seat, 1000),
    ];
    judge::landed(&commit(store, first).await, at(1, 2))?;
    let mut moved = step(
        s,
        era,
        EMPTY,
        vec![entry(at(1, 3), 20, &p, "moved", b"moved")],
        Vec::new(),
    );
    moved.measures = vec![adds("m", seat, 50), adds("m", about, 50)];
    judge::moved_head(&commit(store, moved).await, at(1, 2))?;
    let later: [(u64, Vec<Appended>); 4] = [
        (20, vec![adds("m", seat, 7)]),
        (
            30,
            vec![
                adds("m", seat, -2),
                adds("within", seat, i64::MAX),
                adds("within", seat, 1),
                adds("within", seat, -1),
            ],
        ),
        (40, vec![adds("m", about, i64::MAX), adds("m", about, 1)]),
        (41, vec![adds("m", about, -1)]),
    ];
    let mut head = at(1, 2);
    for (time, measures) in later {
        let name = format!("at{time}");
        let made = entry(at(1, head.revision.0 + 1), time, &p, &name, name.as_bytes());
        let mut one = step(s, era, head, vec![made], Vec::new());
        one.measures = measures;
        head = at(1, head.revision.0 + 1);
        judge::landed(&commit(store, one).await, head)?;
    }
    let last = entry(at(1, 7), 41, &p, "last", b"last");
    judge::landed(
        &commit(store, step(s, era, head, vec![last], Vec::new())).await,
        at(1, 7),
    )
}
