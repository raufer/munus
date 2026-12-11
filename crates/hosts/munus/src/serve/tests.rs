// SPDX-License-Identifier: Apache-2.0
//! What the start makes of a failure where it meets it: a bind the system refuses, and a store
//! whose space cannot be made, in memory, in a data directory, and on a volume with no room.

use std::future::{Future, ready};
use std::io::{self, ErrorKind};
use std::sync::Arc;

use cli::serve::{Event, Logs, Serve, Token};
use cli::{Error, Unstarted};
use kernel::shape::ledger::{Name, Space};
use serde_json::{Map, Value, json};
use store::{Advance, Anchor, Anchored, Checkpoint, MemoryAnchor};

use super::clock::Hands;
use super::seam::Seam;
use super::{Address, Asks, Listener, kept, listening};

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

/// Binds nothing: the system refuses, saying that the address is in use.
fn in_use(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::AddrInUse.into())
}

/// Binds nothing: the system refuses, saying that the user may not.
fn denied(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::PermissionDenied.into())
}

/// Binds nothing: the system refuses, saying that the address is not there.
fn unavailable(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::AddrNotAvailable.into())
}

/// Binds nothing: the system refuses, saying something else.
fn other(_: Address) -> io::Result<Listener> {
    Err(ErrorKind::Other.into())
}

/// Returns why the start of `args` does not come to listen on a store in memory with `anchor`,
/// whatever storage its line names, where the start asks the system as `bind` and `full` answer.
fn unstarted<A: Anchor + Send + Sync + 'static>(
    args: Value,
    anchor: A,
    (bind, full): (fn(Address) -> io::Result<Listener>, bool),
) -> Option<Error> {
    let args: Map<String, Value> = serde_json::from_value(args).unwrap();
    let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
    let start = Serve::read(&args, |_| Ok(token)).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (place, _) = kept::memory(Hands::System).unwrap();
    let seam = Seam::new(&[Space(Name(start.space().to_owned()))], start.clock());
    let asks = Asks {
        bind,
        full: &|| full,
    };
    let composing = (place, anchor, None, None, seam);
    listening(runtime, &start, composing, Arc::new(Unkept), &asks).err()
}

/// A start whose space cannot be made is a fault of the program in memory, a full volume where
/// its data directory's volume has no room, and else what that directory holds, as the start
/// itself says where it meets the failure.
///
/// Scenario: starts on a store in memory whose anchor never answers, so that the space served
/// cannot be made: one of `munus serve` with no option, which keeps nothing, on a volume the
/// start would call full; and two of `munus serve --data kept`, whose storage is the directory
/// `kept`, on a volume with room and on one with none.
///
/// Expected behavior:
/// - in memory, the start does not come to listen, for `Unstarted::Unrun`, a fault of the
///   program, the volume never heeded;
/// - on the directory with room, for `Unstarted::Unmade`, refused `store_unopened`;
/// - on the directory with no room, for `Unstarted::Full`, refused `volume_full`.
#[test]
fn a_space_not_made_is_a_fault_in_memory_a_full_volume_or_the_directory_s() {
    let in_memory = unstarted(json!({}), Unanswering, (in_use, true));
    let with_room = unstarted(json!({ "data": "kept" }), Unanswering, (in_use, false));
    let with_none = unstarted(json!({ "data": "kept" }), Unanswering, (in_use, true));

    assert_eq!(in_memory, Some(Error::Unstarted(Unstarted::Unrun)));
    assert_eq!(with_room, Some(Error::Unstarted(Unstarted::Unmade)));
    assert_eq!(with_none, Some(Error::Unstarted(Unstarted::Full)));
}

/// A start whose bind the system refuses is a port in use only where the system says so, at the
/// one place the start binds.
///
/// Scenario: starts of `munus serve` in memory, whose space is made, each binding through a
/// system that refuses the bind, saying in turn: the address in use, no permission, an address
/// not available, and something else.
///
/// Expected behavior:
/// - the address in use is `Unstarted::Taken`, refused `port_taken`;
/// - each other is `Unstarted::Unbound`, a fault of the program, as a sandbox that denies every
///   bind gives.
#[test]
fn a_bind_refused_otherwise_than_for_a_port_in_use_is_told_apart_where_the_start_binds() {
    let binds = [in_use, denied, unavailable, other];

    let told: Vec<Option<Error>> = binds
        .into_iter()
        .map(|bind| unstarted(json!({}), MemoryAnchor::new(), (bind, false)))
        .collect();

    assert_eq!(
        told.first(),
        Some(&Some(Error::Unstarted(Unstarted::Taken)))
    );
    assert_eq!(
        told.get(1..),
        Some(&[Some(Error::Unstarted(Unstarted::Unbound)); 3][..])
    );
}
