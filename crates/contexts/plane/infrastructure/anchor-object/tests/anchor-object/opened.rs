// SPDX-License-Identifier: Apache-2.0
//! What making and opening an anchor's object answer on a real server: an object is made once,
//! where nothing is, and opened only where it was made and holds an anchor at this crate's format;
//! a missing object is never made; the probe at every opening passes, and an opening writes
//! nothing to the anchor; and an opening outside a runtime is refused before it asks anything.

use std::task::{Context, Poll, Waker};

use munus_anchor_object::{Keys, ObjectAnchor, Settings, Style, Unopened};
use store::kept::anchor as format;
use store::{Anchor, Anchored, Error};

use crate::factory::{object, overwrite, prefix, runtime, settings};

/// A new anchor's object is made where nothing is, and never in place of what is there.
///
/// Scenario: a prefix of the test's own on a real server; an anchor is made under `made`, then
/// made again there; and one is made under `notes`, where the tests' own client put an object of
/// other bytes at the anchor's key.
///
/// Expected behavior:
/// - the first holds era 0 and nothing else, in the 47 bytes a file anchor holds;
/// - the second making is refused as unavailable, and the object's bytes and `ETag` are as they
///   were;
/// - the making under `notes` is refused as unavailable, and its bytes are as they were.
#[test]
fn a_new_anchor_s_object_is_made_only_where_nothing_is() {
    let base = prefix("made");
    let (made, notes) = (format!("{base}/made"), format!("{base}/notes"));
    let notes_key = format!("{notes}/anchor");

    let (held, first, again, after, over_notes, notes_after) = runtime().block_on(async {
        let anchor = ObjectAnchor::new(&settings(&made)).await.unwrap();
        let held = anchor.read().await;
        let first = object(&format!("{made}/anchor")).await;
        let again = ObjectAnchor::new(&settings(&made)).await.map(drop);
        let after = object(&format!("{made}/anchor")).await;
        overwrite(&notes_key, b"not an anchor".to_vec()).await;
        let over_notes = ObjectAnchor::new(&settings(&notes)).await.map(drop);
        let notes_after = object(&notes_key).await;
        (held, first, again, after, over_notes, notes_after)
    });

    assert_eq!(held, Ok(Anchored::default()));
    assert_eq!(first.as_ref().map(|(bytes, _)| bytes.len()), Some(47));
    assert_eq!(again, Err(Unopened::Anchor(Error::Unavailable)));
    assert_eq!(after, first);
    assert_eq!(over_notes, Err(Unopened::Anchor(Error::Unavailable)));
    assert_eq!(
        notes_after.map(|(bytes, _)| bytes),
        Some(b"not an anchor".to_vec())
    );
}

/// An anchor is opened only where its object was made, and holds an anchor at this crate's
/// format.
///
/// Scenario: a prefix of the test's own on a real server; an anchor is opened under `missing`,
/// where nothing is; under `other`, where the tests' own client put an object of other bytes;
/// under `changed`, an anchor's object with one byte changed; and under `later`, an anchor's
/// object written at format 2 with its hash whole.
///
/// Expected behavior:
/// - under `missing` it is refused as unavailable, and no object is at its key after;
/// - under `other` and `changed` it is refused as unreadable;
/// - under `later` it is refused with the format it holds, 2, and the one it reads, 1.
#[test]
fn an_anchor_is_opened_only_where_its_object_was_made() {
    let base = prefix("opened");
    let key = |name: &str| format!("{base}/{name}/anchor");
    let mut torn = format::written(&Anchored::default()).unwrap();
    if let Some(byte) = torn.get_mut(30) {
        *byte ^= 1;
    }
    let later = format::written_at(2, &Anchored::default()).unwrap();

    let (opened, missing) = runtime().block_on(async {
        overwrite(&key("other"), b"not an anchor".to_vec()).await;
        overwrite(&key("changed"), torn).await;
        overwrite(&key("later"), later).await;
        let mut opened = Vec::new();
        for name in ["missing", "other", "changed", "later"] {
            let at = ObjectAnchor::at(&settings(&format!("{base}/{name}"))).await;
            opened.push(at.map(drop));
        }
        (opened, object(&key("missing")).await)
    });

    assert_eq!(
        opened,
        [
            Err(Unopened::Anchor(Error::Unavailable)),
            Err(Unopened::Anchor(Error::Unreadable)),
            Err(Unopened::Anchor(Error::Unreadable)),
            Err(Unopened::Version { holds: 2, reads: 1 }),
        ]
    );
    assert_eq!(missing, None);
}

/// The probe at an opening passes on a server that honours its conditions, and a second opening
/// writes nothing.
///
/// Scenario: a prefix of the test's own on a real server; an anchor is made there, and its
/// object's and its probe's bytes and `ETag`s read by the tests' own client; the anchor is then
/// opened twice.
///
/// Expected behavior:
/// - both openings pass;
/// - the anchor's object and the probe each hold the bytes and the `ETag` they held after the
///   making, and the probe's bytes are `munus anchor probe` and a line feed.
#[test]
fn the_probe_passes_and_a_second_opening_writes_nothing() {
    let place = prefix("probe");
    let (anchor_key, probe_key) = (format!("{place}/anchor"), format!("{place}/anchor.probe"));

    let (before, opened, after) = runtime().block_on(async {
        ObjectAnchor::new(&settings(&place)).await.unwrap();
        let before = (object(&anchor_key).await, object(&probe_key).await);
        let mut opened = Vec::new();
        for _ in 0..2 {
            opened.push(ObjectAnchor::at(&settings(&place)).await.map(drop));
        }
        (
            before,
            opened,
            (object(&anchor_key).await, object(&probe_key).await),
        )
    });

    assert_eq!(opened, [Ok(()), Ok(())]);
    assert_eq!(after, before);
    assert_eq!(
        before.1.map(|(bytes, _)| bytes),
        Some(b"munus anchor probe\n".to_vec())
    );
}

/// Returns what a future answered at its first poll, on no runtime, or none where it waits.
fn first_poll<T>(call: impl Future<Output = T>) -> Option<T> {
    let mut call = std::pin::pin!(call);
    match call.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Some(answer),
        Poll::Pending => None,
    }
}

/// An opening outside a Tokio runtime is refused, before it asks the server anything.
///
/// Scenario: settings the anchor takes, naming a server on the loopback address that nothing
/// listens on; `new` and `at` are each polled once, on no runtime.
///
/// Expected behavior:
/// - each answers at that first poll, refused as `Runtime`.
#[test]
fn an_opening_outside_a_tokio_runtime_is_refused_before_it_asks_anything() {
    let nowhere = Settings {
        bucket: "munus".to_owned(),
        prefix: String::new(),
        endpoint: Some("http://127.0.0.1:9".to_owned()),
        region: "us-east-1".to_owned(),
        style: Style::Path,
        keys: Keys {
            id: "id".to_owned(),
            secret: "secret".to_owned(),
            token: None,
        },
    };

    let new = first_poll(ObjectAnchor::new(&nowhere)).map(|answer| answer.map(drop));
    let at = first_poll(ObjectAnchor::at(&nowhere)).map(|answer| answer.map(drop));

    assert_eq!(new, Some(Err(Unopened::Runtime)));
    assert_eq!(at, Some(Err(Unopened::Runtime)));
}
