// SPDX-License-Identifier: Apache-2.0
//! What a step carries that this store does not keep until it builds its reads: what a step
//! serves to a seat's head, the work under a hold, and the holds begun at a region. Each read
//! answers not built, a step that serves or carries work, and an import that holds any of them,
//! are refused as not built and write nothing, so that nothing is cut down in silence.

use kernel::shape::ledger::{Id, Time};
use kernel::shape::seats::{Region, Worked};
use kernel::shape::turn::{Item, Served};
use store::kept::export::{self, Kind, Record};
use store::records::Field;
use store::{By, Commit, Era, Error, Ledger, Operator, Supply};

use crate::factory::{opened, runtime};
use crate::fixture::{head, home, seat, step};

/// Bytes kept in memory: a supply that gives them back whole.
#[derive(Clone, Debug)]
struct Bytes(Vec<u8>, bool);

impl Supply for Bytes {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        let given = (!self.1).then(|| self.0.clone());
        self.1 = true;
        std::future::ready(Ok(given))
    }
}

/// What a step carries is not kept here yet: each read answers not built, and a step that serves,
/// a step that carries work and an import that holds an item served are refused as not built.
///
/// Scenario: on a store with no entry, the reads of a seat's head, of the holds begun at a seat
/// and of the work under a hold are made; then a step that serves a task to `s1`, and a step
/// carrying work under `h`, are each committed on the empty head, and then a step that does
/// neither. An export of the store's time and an item served to `s1` is imported into a second
/// store.
///
/// Expected behavior:
/// - each of the three reads answers `not_built`;
/// - the step that serves and the step carrying work each answer `not_built`;
/// - the step that does neither lands at revision 1, so neither refused step wrote anything;
/// - the import answers `not_built`, and the second store's head stays empty.
#[test]
fn what_a_step_carries_is_not_kept_here_yet_and_nothing_is_cut_down_in_silence() {
    runtime().block_on(async {
        let (_place, store) = opened("carried").await;
        let (_other, into) = opened("carried into").await;
        let s1 = seat("agent", "s1");
        let reads = [
            store.served(&home(), &s1).await.err(),
            store.begun(&home(), &Region::Seat(s1.clone())).await.err(),
            store.worked(&home(), &Id("h".to_owned())).await.err(),
        ];
        let mut serving = step(0, &["serve"]);
        serving.heads = vec![Served {
            seat: s1.clone(),
            word: Item::Task,
            fact: Id("t".to_owned()),
        }];
        let mut working = step(0, &["work"]);
        working.worked = Some(Worked {
            hold: Id("h".to_owned()),
            at: Time(1),
            due: None,
        });
        let refused = [store.commit(serving).await, store.commit(working).await];
        let landed = store.commit(step(0, &["neither"])).await;
        let records = [
            Record {
                kind: Kind::Time,
                fields: vec![Field::Number(1)],
            },
            Record {
                kind: Kind::Served,
                fields: vec![
                    Field::Text("a".to_owned()),
                    Field::Text(store::kept::keys::seat(&s1)),
                    Field::Number(1),
                    Field::Text("task".to_owned()),
                    Field::Text("t".to_owned()),
                ],
            },
        ];
        let bytes = export::written(&records).unwrap();
        let imported = into.import(&mut Bytes(bytes, false), Era(1)).await;
        let into_head = into
            .read(&home(), By::Fact(Id("t".to_owned())))
            .await
            .map(|read| read.head);

        assert_eq!(reads, [Some(Error::NotBuilt); 3]);
        assert_eq!(refused, [Err(Error::NotBuilt), Err(Error::NotBuilt)]);
        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!((imported, into_head), (Err(Error::NotBuilt), Ok(head(0))));
    });
}
