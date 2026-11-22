// SPDX-License-Identifier: Apache-2.0
//! What the store keeps of a step that the suite does not ask: a fact named twice in one step at
//! its last state, each seat's head advanced by the times a step names it, and every name the
//! kernel can make, kept and found in the order of its bytes.

use kernel::shape::ledger::Id;
use kernel::shape::parties::Party;
use kernel::shape::seats::Region;
use store::kept::keys;
use store::{By, Commit, Keys, Ledger, Read};

use crate::factory::{connected, named, opened, quoted, runtime};
use crate::fixture::{fact, head, home, seat, step};

/// Returns the ids a read found, in its order.
fn ids(read: &Read) -> Vec<&str> {
    read.rows.iter().map(|row| row.id.0.as_str()).collect()
}

/// A fact named twice in one step stands at its last state, found by its last keys alone.
///
/// Scenario: one step names the fact `f` twice: first as `first`, its envelope naming the seat
/// `p1` and covering the seat of `lock` at `x`; then as `last`, naming `p2` and covering the seat at
/// `y`.
///
/// Expected behavior:
/// - the step lands;
/// - `f` reads as `last`;
/// - a read by `p1` and a read by the seat at `x` find nothing, and a read by `p2` and a read by
///   the seat at `y` each find `f`.
#[test]
fn a_fact_named_twice_in_one_step_stands_at_its_last_state_found_by_its_last_keys_alone() {
    runtime().block_on(async {
        let (_place, store) = opened("twice").await;
        let keyed = |party: &str, point: &str| Keys {
            parties: vec![Party::Seat(seat("member", party))],
            regions: vec![Region::Seat(seat("lock", point))],
            due: None,
        };
        let mut moves = step(0, &["moves"]);
        moves.facts = vec![
            fact("f", "first", keyed("p1", "x")),
            fact("f", "last", keyed("p2", "y")),
        ];

        let landed = store.commit(moves).await;
        let space = home();
        let read = |by| store.read(&space, by);
        let found = read(By::Fact(Id("f".to_owned()))).await.unwrap();
        let by = [
            read(By::Party(Party::Seat(seat("member", "p1"))))
                .await
                .unwrap(),
            read(By::Region(Region::Seat(seat("lock", "x"))))
                .await
                .unwrap(),
            read(By::Party(Party::Seat(seat("member", "p2"))))
                .await
                .unwrap(),
            read(By::Region(Region::Seat(seat("lock", "y"))))
                .await
                .unwrap(),
        ];

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(
            found.rows.first().map(|row| row.written.as_slice()),
            Some(b"last".as_slice())
        );
        assert_eq!(
            by.iter().map(ids).collect::<Vec<_>>(),
            [Vec::<&str>::new(), Vec::new(), vec!["f"], vec!["f"]]
        );
    });
}

/// Each seat's head advances by the times a step names it.
///
/// Scenario: a step advances the heads of the seats `s1`, `s2` and `s1` again; a second step
/// advances `s1` once more (§4.6). No call reads a seat's head back, so the tests read the
/// store's table.
///
/// Expected behavior:
/// - both steps land;
/// - the head of `s1` has advanced by 3 and that of `s2` by 1, each kept under its seat's kept
///   form.
#[test]
fn each_seat_s_head_advances_by_the_times_a_step_names_it() {
    runtime().block_on(async {
        let admin = connected().await;
        let (_place, store) = opened("heads").await;
        let (s1, s2) = (seat("lock", "s1"), seat("lock", "s2"));
        let mut first = step(0, &["first"]);
        first.heads = vec![s1.clone(), s2.clone(), s1.clone()];
        let mut second = step(1, &["second"]);
        second.heads = vec![s1.clone()];

        let landed = [store.commit(first).await, store.commit(second).await];
        let rows = admin
            .query_typed(
                &format!(
                    "SELECT seat, advanced FROM {}.seat_head ORDER BY seat",
                    quoted(&named("heads", 0))
                ),
                &[],
            )
            .await
            .unwrap();
        let advanced: Vec<(Vec<u8>, i64)> =
            rows.iter().map(|row| (row.get(0), row.get(1))).collect();

        assert_eq!(
            landed,
            [Ok(Commit::Landed(head(1))), Ok(Commit::Landed(head(2)))]
        );
        assert_eq!(
            advanced,
            [
                (keys::seat(&s1).into_bytes(), 3),
                (keys::seat(&s2).into_bytes(), 1)
            ]
        );
    });
}

/// Every name the kernel can make is kept, and found in the order of its bytes.
///
/// Scenario: one step writes facts under the ids `b`, `a` followed by U+0000, `é`, `Z` and `a`,
/// each naming the seat `w`, and its entry under an id that holds U+0000.
///
/// Expected behavior:
/// - the step lands;
/// - a read by `w` finds the five in the order of their bytes: `Z`, `a`, `a` and U+0000, `b`,
///   `é`;
/// - a read by the entry's id finds it.
#[test]
fn every_name_the_kernel_can_make_is_kept_and_found_in_the_order_of_its_bytes() {
    runtime().block_on(async {
        let (_place, store) = opened("names").await;
        let named = Keys {
            parties: vec![Party::Seat(seat("member", "w"))],
            ..Keys::default()
        };
        let mut many = step(0, &["entry\u{0}id"]);
        many.facts = ["b", "a\u{0}", "é", "Z", "a"]
            .map(|id| fact(id, id, named.clone()))
            .to_vec();

        let landed = store.commit(many).await;
        let party = store
            .read(&home(), By::Party(Party::Seat(seat("member", "w"))))
            .await
            .unwrap();
        let entry = store
            .read(&home(), By::Entry(Id("entry\u{0}id".to_owned())))
            .await
            .unwrap();

        assert_eq!(landed, Ok(Commit::Landed(head(1))));
        assert_eq!(ids(&party), ["Z", "a", "a\u{0}", "b", "é"]);
        assert_eq!(ids(&entry), ["entry\u{0}id"]);
    });
}
