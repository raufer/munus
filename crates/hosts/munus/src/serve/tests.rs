// SPDX-License-Identifier: Apache-2.0
//! What the start makes of a failure where it meets it: a bind the system refuses, and a store
//! whose space cannot be made, in memory and in a data directory.

use std::future::{Future, ready};
use std::io::ErrorKind;
use std::sync::Arc;

use cli::serve::{Event, Logs, Serve, Token};
use cli::{Error, Unstarted};
use kernel::shape::ledger::{Name, Space};
use serde_json::{Map, Value, json};
use store::{Advance, Anchor, Anchored, Checkpoint};

use super::clock::Hands;
use super::seam::Seam;
use super::{kept, listening, unlistened};

/// A log that keeps nothing it is told.
struct Unkept;

impl Logs for Unkept {
    fn event(&self, _: &Event) -> Result<(), Error> {
        Ok(())
    }
}

/// An anchor that never answers.
struct Unanswering;

impl Anchor for Unanswering {
    fn read(&self) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(store::Error::Unavailable))
    }

    fn advance(&self, _: Advance) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(store::Error::Unavailable))
    }

    fn record(&self, _: Checkpoint) -> impl Future<Output = Result<Anchored, store::Error>> + Send {
        ready(Err(store::Error::Unavailable))
    }
}

/// Returns why the start of `args`, in memory whatever it names, does not come to listen where
/// its anchor never answers, so that its space cannot be made.
fn unmade(args: Value) -> Option<Error> {
    let args: Map<String, Value> = serde_json::from_value(args).unwrap();
    let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
    let start = Serve::read(&args, |_| Ok(token)).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (place, _) = kept::memory(Hands::System).unwrap();
    let seam = Seam::new(&[Space(Name(start.space().to_owned()))], start.clock());
    let composing = (place, Unanswering, None, None, seam);
    listening(runtime, &start, composing, Arc::new(Unkept)).err()
}

/// A start whose space cannot be made is a fault of the program in memory, and what its data
/// directory holds where it keeps one, as the start itself says where it meets the failure.
///
/// Scenario: two starts on a store in memory whose anchor never answers, so that the space
/// served cannot be made: one of `munus serve` with no option, which keeps nothing; and one of
/// `munus serve --data kept`, whose storage is the directory `kept`.
///
/// Expected behavior:
/// - the start in memory does not come to listen, for `Unstarted::Unrun`, a fault of the program;
/// - the start on the directory does not, for `Unstarted::Unmade`, which is refused
///   `store_unopened`.
#[test]
fn a_space_not_made_is_a_fault_in_memory_and_the_directory_s_where_one_is_kept() {
    let in_memory = unmade(json!({}));
    let on_a_directory = unmade(json!({ "data": "kept" }));

    assert_eq!(in_memory, Some(Error::Unstarted(Unstarted::Unrun)));
    assert_eq!(on_a_directory, Some(Error::Unstarted(Unstarted::Unmade)));
}

/// A bind that fails because another program holds the port is told apart from one the system
/// refuses for another reason.
///
/// Scenario: the kinds of error a bind on `127.0.0.1` can fail with: the address in use, no
/// permission, an address not available, and one of another kind.
///
/// Expected behavior:
/// - the address in use is `Unstarted::Taken`;
/// - each other is `Unstarted::Unbound`, a fault of the program, as a sandbox that denies every
///   bind gives.
#[test]
fn a_bind_refused_otherwise_than_for_a_port_in_use_is_told_apart() {
    let kinds = [
        ErrorKind::AddrInUse,
        ErrorKind::PermissionDenied,
        ErrorKind::AddrNotAvailable,
        ErrorKind::Other,
    ];

    let told: Vec<Unstarted> = kinds.into_iter().map(unlistened).collect();

    assert_eq!(told.first(), Some(&Unstarted::Taken));
    assert_eq!(told.get(1..), Some(&[Unstarted::Unbound; 3][..]));
}
