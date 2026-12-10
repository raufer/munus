// SPDX-License-Identifier: Apache-2.0
//! What a step carries that this store does not keep until it builds its reads: what a step
//! serves to a seat's head, the work under a hold, the holds begun at a region, what a fact
//! counts in, and the turns. Each read answers not built; a step that serves, carries work or a
//! turn or states what a fact counts in, and an import that holds any of them, are refused as not
//! built and write nothing. The content of each entry is kept, and its read answers not built.
//! So is a step that holds one act's several entries under its author and id.
//! A step whose fact covers a region is taken, and no hold of it is counted, so an export and a
//! backup say that this store keeps none of them, and a store that does refuses them.

use kernel::shape::ledger::{Generation, Grouped, Id, Measure, Name, Signal, Time};
use kernel::shape::parties::Party;
use kernel::shape::seats::{Region, Worked};
use kernel::shape::turn::{Item, Served};
use store::kept::export::{self, Kind, Record};
use store::records::Field;
use store::{
    Beside, By, Commit, Counts, Era, Error, Kept, Keys, Ledger, Operator, Sink, Supply, Turn,
    TurnBy, TurnOver, ValueOver,
};

use crate::factory::{opened, runtime};
use crate::fixture::{fact, head, home, seat, step};

/// Bytes kept in memory: a sink that keeps every chunk, and a supply that gives them back whole.
#[derive(Clone, Debug, Default)]
struct Bytes(Vec<u8>, bool);

impl Sink for Bytes {
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        self.0.extend_from_slice(chunk);
        std::future::ready(Ok(()))
    }
}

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
fn a_step_that_serves_or_works_and_an_import_of_an_item_are_refused_as_not_built() {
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

/// A step that holds one act's several entries under its author and id is refused as not built,
/// and writes nothing: this store keeps an author and id once.
///
/// Scenario: on a real Postgres, a step holds two entries of one author under the id `x`, as a
/// take an act lands on its way and the act's own entry; then a step holds one entry under `x`
/// (§9, clause 3).
///
/// Expected behavior:
/// - the first is refused `not_built`;
/// - the second lands at revision 1: the first wrote nothing.
#[test]
fn a_step_of_one_act_s_several_entries_under_one_id_is_refused_as_not_built() {
    runtime().block_on(async {
        let (_place, store) = opened("one act").await;

        let twice = store.commit(step(0, &["x", "x"])).await;
        let once = store.commit(step(0, &["x"])).await;

        assert_eq!(twice, Err(Error::NotBuilt));
        assert_eq!(once, Ok(Commit::Landed(head(1))));
    });
}

/// The read of an entry's content is not built here, though this store keeps the content with
/// each entry.
///
/// Scenario: on a real Postgres, a step of one entry with content lands, and the content kept at
/// its place is read (§1.2).
///
/// Expected behavior:
/// - the step lands at revision 1;
/// - the read answers `not_built`.
#[test]
fn the_read_of_an_entry_s_content_is_not_built_here() {
    runtime().block_on(async {
        let (_place, store) = opened("content").await;

        let landed = store.commit(step(0, &["said"])).await;
        let read = store.content(&home(), head(1)).await;

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(read, Err(Error::NotBuilt));
    });
}

/// An import of an export that holds what this store does not keep is refused as not built, by
/// each kind, and writes nothing.
///
/// Scenario: an export of the store's time and a hold's last work, and one of the store's time and
/// a fact begun at a region, as a store that keeps them gives them, each imported into a new store.
/// What varies is the kind; an item served is another test's.
///
/// Expected behavior:
/// - each is refused as not built;
/// - the store's head stays empty.
#[test]
fn an_import_that_holds_work_or_a_hold_begun_is_refused_as_not_built_and_writes_nothing() {
    runtime().block_on(async {
        let text = |value: &str| Field::Text(value.to_owned());
        let cases = [
            (
                "import work",
                Kind::Worked,
                vec![text("a"), text("h"), Field::Number(1)],
            ),
            (
                "import begun",
                Kind::Begun,
                vec![text("a"), text("all(1:a5:agent)"), text("h")],
            ),
        ];
        let mut answers = Vec::new();
        for (word, kind, fields) in cases {
            let (_place, into) = opened(word).await;
            let time = Record {
                kind: Kind::Time,
                fields: vec![Field::Number(1)],
            };
            let bytes = export::written(&[time, Record { kind, fields }]).unwrap();
            let imported = into.import(&mut Bytes(bytes, false), Era(1)).await;
            let found = into.read(&home(), By::Fact(Id("h".to_owned()))).await;
            answers.push((imported, found.map(|read| read.head)));
        }

        assert_eq!(
            answers,
            [
                (Err(Error::NotBuilt), Ok(head(0))),
                (Err(Error::NotBuilt), Ok(head(0)))
            ]
        );
    });
}

/// An export and a backup of this store say what it does not keep, and this store takes them back.
///
/// Scenario: a store whose one step writes a fact that covers a seat, which this store counts no
/// hold of; its export and its backup are read, the export is imported into a second store, and the
/// backup restored into a third (§3.3, rule 3; §9, clause 4).
///
/// Expected behavior:
/// - the export ends with what this store lacks, the items served, the work, the holds begun,
///   what facts count in, the turns and what they fetched,
///   and says so to a store that keeps each, which refuses it as incomplete;
/// - the export holds no fact begun;
/// - the second store takes the export and the third the backup, each at the head of the step.
#[test]
fn an_export_and_a_backup_say_what_is_not_kept_and_this_store_takes_them_back() {
    runtime().block_on(async {
        let (_place, store) = opened("lacks").await;
        let (_second, into) = opened("lacks import").await;
        let (_third, back) = opened("lacks restore").await;
        let mut one = step(0, &["one"]);
        let keys = Keys {
            regions: vec![Region::Seat(seat("agent", "s1"))],
            ..Keys::default()
        };
        one.facts = vec![fact("h", "h", keys)];
        store.commit(one).await.unwrap();
        let (mut exported, mut backed) = (Bytes::default(), Bytes::default());
        store.export(&mut exported).await.unwrap();
        store.backup(&mut backed).await.unwrap();

        let records = export::read(&exported.0).unwrap();
        let refused = export::complete(&records, |_| true);
        let taken = into.import(&mut exported, Era(1)).await;
        let restored = back.restore(&mut backed, Era(1)).await;

        let lacked = [
            Kind::Served,
            Kind::Worked,
            Kind::Begun,
            Kind::Counted,
            Kind::Turn,
            Kind::Fetched,
        ];
        let lacked = export::lacking(&lacked);
        assert!(records.ends_with(&lacked), "{records:?}");
        assert!(records.iter().all(|record| record.kind != Kind::Begun));
        assert_eq!(refused, Err(Error::Incomplete(Kind::Served)));
        assert_eq!(taken, Ok(vec![(home(), head(1))]));
        assert_eq!(restored, Ok(vec![(home(), head(1))]));
    });
}

/// What a fact counts in is not kept here yet: its read answers not built, and a step that states
/// it and an import that holds it are refused as not built, writing nothing.
///
/// Scenario: on a store with no entry, one group of a measure over live facts is read; a step whose
/// fact counts in a group is committed on the empty head, and then the same step with nothing
/// counted; an export of the store's time and a fact's count is imported into a second store (§1.4).
///
/// Expected behavior:
/// - the read answers `not_built`;
/// - the step that counts answers `not_built`, and the step that does not lands at revision 1;
/// - the import answers `not_built`, and the second store's head stays empty.
#[test]
fn what_a_fact_counts_in_is_not_kept_here_yet_and_is_refused_as_not_built() {
    runtime().block_on(async {
        let (_place, store) = opened("counts").await;
        let (_other, into) = opened("counts into").await;
        let measure = Measure {
            name: Name("unattended".to_owned()),
        };
        let group = [Grouped::Party(Party::Seat(seat("agent", "s1")))];
        let read = store
            .counted(&home(), (&measure, &group), None, Time(1), None)
            .await
            .err();
        let counts = Counts {
            measure: measure.clone(),
            group: group.to_vec(),
            once: Id("t".to_owned()),
            since: Time(1),
        };
        let keys = Keys {
            counts: vec![counts],
            ..Keys::default()
        };
        let mut counting = step(0, &["counts"]);
        counting.facts = vec![fact("t", "t", keys)];
        let refused = store.commit(counting).await;
        let mut plain = step(0, &["counts"]);
        plain.facts = vec![fact("t", "t", Keys::default())];
        let landed = store.commit(plain).await;
        let text = |value: &str| Field::Text(value.to_owned());
        let records = [
            Record {
                kind: Kind::Time,
                fields: vec![Field::Number(1)],
            },
            Record {
                kind: Kind::Counted,
                fields: vec![
                    text("a"),
                    text("t"),
                    text("unattended"),
                    text("1*party(seat(1:a5:agent2:s1))"),
                    text("t"),
                    Field::Number(1),
                ],
            },
        ];
        let bytes = export::written(&records).unwrap();
        let imported = into.import(&mut Bytes(bytes, false), Era(1)).await;
        let into_head = into
            .read(&home(), By::Fact(Id("t".to_owned())))
            .await
            .map(|read| read.head);

        assert_eq!(read, Some(Error::NotBuilt));
        assert_eq!(
            (refused, landed),
            (Err(Error::NotBuilt), Ok(Commit::Landed(head(1))))
        );
        assert_eq!((imported, into_head), (Err(Error::NotBuilt), Ok(head(0))));
    });
}

/// The turns are not kept here yet: each read, a pull's keep and a keep over a value read answer
/// not built, and a step that carries a turn, one that rests on a value by its bytes and an import
/// that holds a turn are refused as not built, writing nothing.
///
/// Scenario: on a store with no entry, the turns are read by a key, by a task and by a
/// registration, a pull keeps a turn, and a cursor's value is kept over none; a step that carries
/// the turn, and one that rests on the cursor's value, are committed on the empty head, and then
/// the same step with neither; an export of the store's time and a turn is imported into a second
/// store (§4.6).
///
/// Expected behavior:
/// - each read, the pull and the keep over a value answer `not_built`;
/// - the step that carries the turn and the one that rests on a value answer `not_built`, and the
///   step that does neither lands at revision 1;
/// - the import answers `not_built`, and the second store's head stays empty.
#[test]
fn the_turns_are_not_kept_here_yet_and_are_refused_as_not_built() {
    runtime().block_on(async {
        let (_place, store) = opened("turns").await;
        let (_other, into) = opened("turns into").await;
        let (registration, name) = (Id("r1".to_owned()), Name("u".to_owned()));
        let turn = Turn {
            registration: registration.clone(),
            incarnation: Generation(1),
            name: name.clone(),
            open: true,
            fetched: Vec::new(),
            written: b"u".to_vec(),
        };
        let by = [
            TurnBy::Key(registration.clone(), Generation(1), name),
            TurnBy::Fetched(Id("t".to_owned())),
            TurnBy::Open(registration),
        ];
        let mut asked = Vec::new();
        for each in by {
            asked.push(store.turns(&home(), each).await.err());
        }
        asked.push(store.pull(&home(), turn.clone(), None).await.err());
        let kept = Kept {
            at: Time(1),
            value: b"3".to_vec(),
            due: None,
        };
        let cursor = (Signal::Cursor, &Id("c".to_owned()));
        let over = store.keep_over(&home(), cursor, kept, head(0), None).await;
        asked.push(over.err());
        let mut turning = step(0, &["turns"]);
        turning.turns = vec![TurnOver { turn, read: None }];
        let mut resting = step(0, &["turns"]);
        resting.values = vec![ValueOver {
            signal: Signal::Cursor,
            about: Id("c".to_owned()),
            read: None,
        }];
        let refused = [store.commit(turning).await, store.commit(resting).await];
        let landed = store.commit(step(0, &["turns"])).await;
        let text = |value: &str| Field::Text(value.to_owned());
        let records = [
            Record {
                kind: Kind::Time,
                fields: vec![Field::Number(1)],
            },
            Record {
                kind: Kind::Turn,
                fields: vec![
                    text("a"),
                    text("r1"),
                    Field::Number(1),
                    text("u"),
                    Field::Number(1),
                    Field::Bytes(b"u".to_vec()),
                ],
            },
        ];
        let bytes = export::written(&records).unwrap();
        let imported = into.import(&mut Bytes(bytes, false), Era(1)).await;
        let into_head = into
            .read(&home(), By::Fact(Id("t".to_owned())))
            .await
            .map(|read| read.head);

        assert_eq!(asked, [Some(Error::NotBuilt); 5]);
        assert_eq!(refused, [Err(Error::NotBuilt), Err(Error::NotBuilt)]);
        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!((imported, into_head), (Err(Error::NotBuilt), Ok(head(0))));
    });
}
