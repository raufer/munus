// SPDX-License-Identifier: Apache-2.0
//! The requests the one write, the making and the opening make, in their order, over a bucket kept
//! in memory that keeps each request: what no test on a server can arrange, a race lost at a
//! chosen point, a server that ignores its conditions, a read with no `ETag`, is held here.

use std::collections::{BTreeMap, VecDeque};
use std::future::ready;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use object_store::path::Path;
use store::kept::anchor as format;
use store::records::{self, Format, Record, Shape};
use store::{Advance, Anchored, Era, Error};

use super::{Objects, ROUNDS, changed, held, made, opened};
use crate::bucket::{Bucket, Got, Put};
use crate::unopened::Unopened;

/// What a bucket in memory keeps: each request made, each object's bytes and `ETag`, and what it is
/// told to do at the coming requests.
#[derive(Default)]
struct Kept {
    /// Each request made, in its order, as a line.
    calls: Vec<String>,
    /// Each object's bytes and `ETag`, by its key.
    objects: BTreeMap<String, (Vec<u8>, String)>,
    /// How many `ETag`s it gave.
    tags: u64,
    /// Whether it ignores a create's condition, as a server that does not honour `If-None-Match`
    /// does.
    ignores_creates: bool,
    /// Whether it ignores an update's condition, as a server that does not honour `If-Match` does.
    ignores_updates: bool,
    /// Whether a read gives no `ETag`.
    tagless: bool,
    /// What another writer writes to the anchor just before each coming update lands, in order.
    rivals: VecDeque<Anchored>,
    /// What each coming update answers in place of what the bucket would, in order.
    answers: VecDeque<Put>,
}

/// A bucket in memory that keeps each request made of it.
#[derive(Clone, Default)]
struct Recording(Arc<Mutex<Kept>>);

impl Recording {
    /// Returns what it keeps, to read or to change.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the requests made so far, and forgets them.
    fn calls(&self) -> Vec<String> {
        std::mem::take(&mut self.kept().calls)
    }

    /// Returns what the object at `key` holds as an anchor.
    fn anchored(&self, key: &str) -> Anchored {
        let bytes = self.kept().objects.get(key).map(|(bytes, _)| bytes.clone());
        format::read(&bytes.unwrap()).unwrap()
    }
}

impl Kept {
    /// Writes an object at a key under a new `ETag`.
    fn put(&mut self, key: &Path, bytes: Vec<u8>) {
        self.tags += 1;
        let tag = format!("\"{}\"", self.tags);
        self.objects.insert(key.to_string(), (bytes, tag));
    }
}

impl Bucket for Recording {
    fn get(&self, key: &Path) -> impl Future<Output = Got> + Send {
        let mut kept = self.kept();
        kept.calls.push(format!("get {key}"));
        let tagless = kept.tagless;
        ready(match kept.objects.get(key.as_ref()) {
            Some((bytes, tag)) => Got::Held {
                bytes: bytes.clone(),
                tag: (!tagless).then(|| tag.clone()),
            },
            None => Got::Missing,
        })
    }

    fn create(&self, key: &Path, bytes: Vec<u8>) -> impl Future<Output = Put> + Send {
        let mut kept = self.kept();
        kept.calls.push(format!("create {key}"));
        if kept.objects.contains_key(key.as_ref()) && !kept.ignores_creates {
            return ready(Put::Lost);
        }
        kept.put(key, bytes);
        ready(Put::Landed)
    }

    fn update(&self, key: &Path, bytes: Vec<u8>, tag: String) -> impl Future<Output = Put> + Send {
        let mut kept = self.kept();
        kept.calls.push(format!("update {key} {tag}"));
        if let Some(rival) = kept.rivals.pop_front() {
            kept.put(key, format::written(&rival).unwrap());
        }
        if let Some(answer) = kept.answers.pop_front() {
            return ready(answer);
        }
        let stands = kept.objects.get(key.as_ref()).map(|(_, tag)| tag.clone());
        if stands.as_ref() != Some(&tag) && !kept.ignores_updates {
            return ready(Put::Lost);
        }
        kept.put(key, bytes);
        ready(Put::Landed)
    }
}

/// Returns what a call answered at its first poll, at which every call over the bucket in memory
/// answers.
fn answered<T>(call: impl Future<Output = T>) -> T {
    let mut call = std::pin::pin!(call);
    let Poll::Ready(answer) = call.as_mut().poll(&mut Context::from_waker(Waker::noop())) else {
        panic!("a call over the bucket in memory answers at its first poll");
    };
    answer
}

/// Returns a bucket in memory that holds a new anchor under the prefix `p`, its keys, and
/// forgets the requests its making made.
fn with_a_new_anchor() -> (Recording, Objects) {
    let bucket = Recording::default();
    let objects = Objects::under("p");
    answered(made(&bucket, &objects)).unwrap();
    bucket.calls();
    (bucket, objects)
}

/// Returns the advance of the era alone.
fn to_era(era: u64) -> Advance {
    Advance {
        era: Some(Era(era)),
        ..Advance::default()
    }
}

/// Returns what an anchor holds at the era given and nothing else.
fn at_era(era: u64) -> Anchored {
    Anchored {
        era: Era(era),
        ..Anchored::default()
    }
}

/// Returns requests written as lines.
fn lines(calls: &[&str]) -> Vec<String> {
    calls.iter().map(|call| (*call).to_owned()).collect()
}

/// The probe's requests at an opening, in order.
const PROBE: [&str; 3] = [
    "create p/anchor.probe",
    "create p/anchor.probe",
    "update p/anchor.probe \"munus-no-such-etag\"",
];

/// A new anchor is made only after the probe, by a create, and never where an object is.
///
/// Scenario: an empty bucket in memory that honours its conditions; an anchor is made under the
/// prefix `p`, then made again.
///
/// Expected behavior:
/// - the first making creates the probe, creates it again and updates it on an `ETag` no server
///   gives, and only then creates `p/anchor`, which holds era 0 and nothing else;
/// - the second making probes again and is refused as unavailable at its create of `p/anchor`,
///   which holds what it held under its first `ETag`.
#[test]
fn a_new_anchor_is_made_after_the_probe_by_a_create_and_never_where_an_object_is() {
    let bucket = Recording::default();
    let objects = Objects::under("p");

    let first = answered(made(&bucket, &objects));
    let first_calls = bucket.calls();
    let again = answered(made(&bucket, &objects));

    let mut making = lines(&PROBE);
    making.push("create p/anchor".to_owned());
    assert_eq!(first, Ok(()));
    assert_eq!(first_calls, making);
    assert_eq!(again, Err(Unopened::Anchor(Error::Unavailable)));
    assert_eq!(bucket.calls(), making);
    assert_eq!(bucket.anchored("p/anchor"), Anchored::default());
    assert_eq!(
        bucket
            .kept()
            .objects
            .get("p/anchor")
            .map(|(_, tag)| tag.clone()),
        Some("\"2\"".to_owned())
    );
}

/// An opening on a server that ignores its conditions is refused before any request names the
/// anchor.
///
/// Scenario: a bucket in memory that ignores every condition, as a server that does not honour
/// `If-None-Match` and `If-Match` does; an anchor is made under `p`, and one is opened there.
///
/// Expected behavior:
/// - both are refused as `Unconditional`;
/// - every request made names the probe, and none names `p/anchor`, which is not there.
#[test]
fn an_opening_on_a_server_that_ignores_its_conditions_is_refused_before_the_anchor_is_named() {
    let bucket = Recording::default();
    bucket.kept().ignores_creates = true;
    bucket.kept().ignores_updates = true;
    let objects = Objects::under("p");

    let new = answered(made(&bucket, &objects));
    let at = answered(opened(&bucket, &objects));

    assert_eq!(new, Err(Unopened::Unconditional));
    assert_eq!(at, Err(Unopened::Unconditional));
    let calls = bucket.calls();
    assert!(
        calls.iter().all(|call| call.contains("p/anchor.probe")),
        "{calls:?}"
    );
    assert!(!bucket.kept().objects.contains_key("p/anchor"));
}

/// An opening probes, then reads the anchor, writes nothing to it, and never makes a missing one.
///
/// Scenario: a bucket in memory holding a new anchor under `p`; it is opened, then opened under
/// `q`, where no anchor is.
///
/// Expected behavior:
/// - the opening under `p` makes the probe's three requests and then one read of `p/anchor`;
/// - the opening under `q` is refused as unavailable, after its read of `q/anchor`, and no object
///   is at `q/anchor`.
#[test]
fn an_opening_probes_then_reads_and_never_makes_a_missing_anchor() {
    let (bucket, objects) = with_a_new_anchor();

    let open = answered(opened(&bucket, &objects));
    let open_calls = bucket.calls();
    let missing = answered(opened(&bucket, &Objects::under("q")));

    let mut opening = lines(&PROBE);
    opening.push("get p/anchor".to_owned());
    assert_eq!(open, Ok(()));
    assert_eq!(open_calls, opening);
    assert_eq!(missing, Err(Unopened::Anchor(Error::Unavailable)));
    assert_eq!(
        bucket.calls().last().map(String::as_str),
        Some("get q/anchor")
    );
    assert!(!bucket.kept().objects.contains_key("q/anchor"));
}

/// An opening refuses an object at another format, and one that holds no anchor.
///
/// Scenario: a bucket in memory holding, under `p`, an anchor written at format 2 with its hash
/// whole; and under `q` an object of other bytes.
///
/// Expected behavior:
/// - the opening under `p` is refused with the format it holds, 2, and the one it reads, 1;
/// - the opening under `q` is refused as unreadable.
#[test]
fn an_opening_refuses_another_format_and_bytes_that_hold_no_anchor() {
    let bucket = Recording::default();
    let at_two = format::written_at(2, &Anchored::default()).unwrap();
    bucket.kept().put(&Path::from("p/anchor"), at_two);
    bucket
        .kept()
        .put(&Path::from("q/anchor"), b"not an anchor".to_vec());

    let later = answered(opened(&bucket, &Objects::under("p")));
    let other = answered(opened(&bucket, &Objects::under("q")));

    assert_eq!(later, Err(Unopened::Version { holds: 2, reads: 1 }));
    assert_eq!(other, Err(Unopened::Anchor(Error::Unreadable)));
}

/// An advance reads the object and its `ETag` in one request, then writes it whole by an update on
/// that `ETag`.
///
/// Scenario: a bucket in memory holding a new anchor under `p`, under `ETag` `"2"`; the anchor is
/// advanced to era 1.
///
/// Expected behavior:
/// - its requests are one read of `p/anchor` and one update of it on `"2"`, in that order;
/// - it answers era 1, and the object then holds era 1.
#[test]
fn an_advance_reads_the_object_and_its_etag_then_updates_it_on_that_etag() {
    let (bucket, objects) = with_a_new_anchor();

    let answer = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(1))));

    assert_eq!(
        bucket.calls(),
        lines(&["get p/anchor", "update p/anchor \"2\""])
    );
    assert_eq!(answer, Ok(at_era(1)));
    assert_eq!(bucket.anchored("p/anchor"), at_era(1));
}

/// A refused advance reads the object and writes nothing.
///
/// Scenario: a bucket in memory holding a new anchor under `p`; the anchor is advanced to era 0,
/// at which it stands.
///
/// Expected behavior:
/// - the advance is refused with `AdvanceBehind`;
/// - its one request is the read of `p/anchor`, and the object holds what it held.
#[test]
fn a_refused_advance_reads_the_object_and_writes_nothing() {
    let (bucket, objects) = with_a_new_anchor();

    let answer = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(0))));

    assert_eq!(answer, Err(Error::AdvanceBehind));
    assert_eq!(bucket.calls(), lines(&["get p/anchor"]));
    assert_eq!(bucket.anchored("p/anchor"), Anchored::default());
}

/// A race lost is read again and ruled again on what the other writer left.
///
/// Scenario: a bucket in memory holding a new anchor under `p`; just before the update of each of
/// two advances, another writer writes era 1; the first advance moves the era to 1, the second
/// moves it to 2, each from era 0 as it read.
///
/// Expected behavior:
/// - the first reads again after its lost update, and is refused with `AdvanceBehind` by the rule
///   on what the other left, having written nothing more;
/// - the second reads again, applies the rule to era 1 and lands era 2 by an update on the `ETag`
///   of its second read.
#[test]
fn a_race_lost_is_read_again_and_ruled_again_on_what_the_other_left() {
    let (bucket, objects) = with_a_new_anchor();
    bucket.kept().rivals.push_back(at_era(1));

    let behind = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(1))));
    let behind_calls = bucket.calls();
    bucket.kept().rivals.push_back(at_era(1));
    let past = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(2))));

    assert_eq!(behind, Err(Error::AdvanceBehind));
    assert_eq!(
        behind_calls,
        lines(&["get p/anchor", "update p/anchor \"2\"", "get p/anchor"])
    );
    assert_eq!(past, Ok(at_era(2)));
    assert_eq!(
        bucket.calls(),
        lines(&[
            "get p/anchor",
            "update p/anchor \"3\"",
            "get p/anchor",
            "update p/anchor \"4\"",
        ])
    );
    assert_eq!(bucket.anchored("p/anchor"), at_era(2));
}

/// A change that loses every race answers unavailable after 64 rounds, and one that wins its 64th
/// lands.
///
/// Scenario: a bucket in memory holding a new anchor under `p`, whose next 64 updates are refused
/// as lost races; the anchor is advanced to era 1; then 63 are refused and the 64th is not, and it
/// is advanced to era 1 again.
///
/// Expected behavior:
/// - the first advance answers `Unavailable` after 64 reads and 64 updates, and the object holds
///   era 0;
/// - the second lands era 1 at its 64th update.
#[test]
fn a_change_that_loses_every_race_answers_unavailable_after_64_rounds() {
    let (bucket, objects) = with_a_new_anchor();
    bucket.kept().answers.extend([Put::Lost; ROUNDS as usize]);

    let lost = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(1))));
    let lost_calls = bucket.calls();
    bucket
        .kept()
        .answers
        .extend([Put::Lost; ROUNDS as usize - 1]);
    let won = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(1))));

    let counted =
        |calls: &[String], word: &str| calls.iter().filter(|c| c.starts_with(word)).count();
    assert_eq!(lost, Err(Error::Unavailable));
    assert_eq!(
        (counted(&lost_calls, "get"), counted(&lost_calls, "update")),
        (64, 64)
    );
    let won_calls = bucket.calls();
    assert_eq!(won, Ok(at_era(1)));
    assert_eq!(
        (counted(&won_calls, "get"), counted(&won_calls, "update")),
        (64, 64)
    );
}

/// A failed update is unavailable at once, and a read with no `ETag` is never followed by a write.
///
/// Scenario: a bucket in memory holding a new anchor under `p`, whose next update fails with its
/// outcome unknown; the anchor is advanced to era 1; then its reads give no `ETag`, and it is
/// advanced to era 1 again.
///
/// Expected behavior:
/// - the first advance answers `Unavailable` after one read and one update, reading nothing again;
/// - the second answers `Unavailable` after one read, with no update;
/// - the object holds era 0.
#[test]
fn a_failed_update_is_unavailable_at_once_and_a_read_with_no_etag_writes_nothing() {
    let (bucket, objects) = with_a_new_anchor();
    bucket.kept().answers.push_back(Put::Failed);

    let failed = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(1))));
    let failed_calls = bucket.calls();
    bucket.kept().tagless = true;
    let tagless = answered(changed(&bucket, &objects, |held| held.advanced(&to_era(1))));

    assert_eq!(failed, Err(Error::Unavailable));
    assert_eq!(
        failed_calls,
        lines(&["get p/anchor", "update p/anchor \"2\""])
    );
    assert_eq!(tagless, Err(Error::Unavailable));
    assert_eq!(bucket.calls(), lines(&["get p/anchor"]));
    assert_eq!(bucket.anchored("p/anchor"), Anchored::default());
}

/// A read or an advance of a missing object is unavailable and makes nothing, and an empty prefix
/// keeps the objects at the bucket's top.
///
/// Scenario: a bucket in memory that holds nothing; the anchor under `p` is read and advanced to
/// era 1; then an anchor is made under the empty prefix and read.
///
/// Expected behavior:
/// - the read and the advance under `p` each answer `Unavailable`, and no object is at `p/anchor`;
/// - the empty prefix's objects are `anchor` and `anchor.probe`, and its read gives era 0.
#[test]
fn a_missing_object_reads_and_advances_unavailable_and_an_empty_prefix_keeps_the_top() {
    let bucket = Recording::default();
    let top = Objects::under("");

    let missing = answered(held(&bucket, &Objects::under("p")));
    let advanced = answered(changed(&bucket, &Objects::under("p"), |held| {
        held.advanced(&to_era(1))
    }));
    answered(made(&bucket, &top)).unwrap();
    let read = answered(held(&bucket, &top)).map(|(stands, _)| stands);

    assert_eq!(missing.map(|(stands, _)| stands), Err(Error::Unavailable));
    assert_eq!(advanced, Err(Error::Unavailable));
    assert!(!bucket.kept().objects.contains_key("p/anchor"));
    assert_eq!(
        (top.anchor.to_string(), top.probe.to_string()),
        ("anchor".to_owned(), "anchor.probe".to_owned())
    );
    assert_eq!(read, Ok(Anchored::default()));
}

/// An opening on a server that ignores one condition alone is refused before any request names
/// the anchor.
///
/// Scenario: two buckets in memory, one that ignores a create's condition and honours an
/// update's, as a server that does not honour `If-None-Match` does, and one that honours a
/// create's and ignores an update's, as a server that does not honour `If-Match` does; on each an
/// anchor is made under `p`, and one is opened there.
///
/// Expected behavior:
/// - on each, both are refused as `Unconditional`;
/// - on each, every request made names the probe, and no object is at `p/anchor`.
#[test]
fn an_opening_on_a_server_that_ignores_one_condition_alone_is_refused_before_the_anchor_is_named() {
    let ignoring = |creates: bool| {
        let bucket = Recording::default();
        bucket.kept().ignores_creates = creates;
        bucket.kept().ignores_updates = !creates;
        bucket
    };
    let objects = Objects::under("p");

    let found = [true, false].map(|creates| {
        let bucket = ignoring(creates);
        let new = answered(made(&bucket, &objects));
        let at = answered(opened(&bucket, &objects));
        let probe_alone = bucket
            .calls()
            .iter()
            .all(|call| call.contains("p/anchor.probe"));
        let made_anchor = bucket.kept().objects.contains_key("p/anchor");
        (new, at, probe_alone, made_anchor)
    });

    let refused = (
        Err(Unopened::Unconditional),
        Err(Unopened::Unconditional),
        true,
        false,
    );
    assert_eq!(found, [refused.clone(), refused]);
}

/// The one kind of record of bytes that hold no anchor, for this test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Other;

impl records::Kind for Other {
    fn every() -> &'static [Self] {
        &[Self]
    }

    fn shape(self) -> &'static [Shape] {
        &[Shape::Number]
    }
}

/// An opening refuses bytes whose opening, format and hash are whole and whose records hold no
/// anchor.
///
/// Scenario: a bucket in memory holding, under `p`, bytes written in the port's form of records
/// under the anchor's opening `munus anchor` at format 1, their hash whole, holding no record and
/// so no era.
///
/// Expected behavior:
/// - the opening under `p` is refused as unreadable.
#[test]
fn an_opening_refuses_whole_records_that_hold_no_anchor() {
    let bucket = Recording::default();
    let anchor = Format {
        opening: b"munus anchor\n",
        number: format::NUMBER,
    };
    let none: [Record<Other>; 0] = [];
    let bytes = records::written(&anchor, &none).unwrap();
    bucket.kept().put(&Path::from("p/anchor"), bytes);

    let opening = answered(opened(&bucket, &Objects::under("p")));

    assert_eq!(opening, Err(Unopened::Anchor(Error::Unreadable)));
}
