// SPDX-License-Identifier: Apache-2.0
//! What making and opening an anchor's file answer: a file is made once, where nothing is, and
//! opened only where it was made and holds an anchor at this crate's format; a missing file is
//! never made again; a link is followed, and a folder that cannot be written in writes nothing.

use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;

use munus_anchor_file::{FileAnchor, Unopened};
use store::records::{self, Field, Format, Kind, Record, Shape};
use store::{Advance, Anchor, Anchored, Cause, Code, Era, Error};

use crate::{Folder, answered, bytes, made};

/// The one kind of record of a file at a later format, for these tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Later;

impl Kind for Later {
    fn every() -> &'static [Self] {
        &[Self]
    }

    fn shape(self) -> &'static [Shape] {
        &[Shape::Number]
    }
}

/// Returns the advance of the era alone.
fn to_era(era: u64) -> Advance {
    Advance {
        era: Some(Era(era)),
        ..Advance::default()
    }
}

/// A new anchor's file is made where nothing is, and never in place of what is there.
///
/// Scenario: a folder of the test's own; an anchor's file is made at `anchor`, then made again at
/// the same path; and one is made at `notes`, where a file of other bytes is.
///
/// Expected behavior:
/// - the first holds era 0 and nothing else, in 47 bytes;
/// - the second making is refused as unavailable, and the file's bytes are as they were;
/// - the making at `notes` is refused as unavailable, and its bytes are as they were.
#[test]
fn a_new_anchor_s_file_is_made_only_where_nothing_is() {
    let folder = Folder::new("made");
    let (path, anchor) = made(&folder, "anchor");
    let first = bytes(&path);
    std::fs::write(folder.join("notes"), b"not an anchor").unwrap();

    let held = answered(anchor.read());
    let again = FileAnchor::new(&path).map(drop);
    let over_notes = FileAnchor::new(&folder.join("notes")).map(drop);

    assert_eq!(held, Ok(Anchored::default()));
    assert_eq!(first.len(), 47);
    assert_eq!(again, Err(Unopened::Anchor(Error::Unavailable)));
    assert_eq!(bytes(&path), first);
    assert_eq!(over_notes, Err(Unopened::Anchor(Error::Unavailable)));
    assert_eq!(bytes(&folder.join("notes")), b"not an anchor");
}

/// An anchor is opened only where its file was made, and holds an anchor at this crate's format.
///
/// Scenario: a folder of the test's own; an anchor is opened at a path where nothing is, at a file
/// of other bytes, at an anchor's file with one byte changed, and at a file whose hash is whole and
/// which opens as an anchor's at format 2.
///
/// Expected behavior:
/// - at the missing path it is refused as unavailable, and no file is made there;
/// - at the file of other bytes and the changed file it is refused as unreadable;
/// - at format 2 it is refused with the version it holds, 2, and the one it reads, 1.
#[test]
fn an_anchor_is_opened_only_where_its_file_was_made() {
    let folder = Folder::new("opened");
    let missing = folder.join("missing");
    std::fs::write(folder.join("other"), b"not an anchor").unwrap();
    let (changed, _) = made(&folder, "changed");
    let mut torn = bytes(&changed);
    if let Some(byte) = torn.get_mut(30) {
        *byte ^= 1;
    }
    std::fs::write(&changed, torn).unwrap();
    let later = Format {
        opening: b"munus anchor\n",
        number: 2,
    };
    let record = Record {
        kind: Later,
        fields: vec![Field::Number(0)],
    };
    std::fs::write(
        folder.join("later"),
        records::written(&later, &[record]).unwrap(),
    )
    .unwrap();

    let opened = [
        missing.as_path(),
        &folder.join("other"),
        &changed,
        &folder.join("later"),
    ]
    .map(|path| FileAnchor::at(path).map(drop));

    assert_eq!(
        opened,
        [
            Err(Unopened::Anchor(Error::Unavailable)),
            Err(Unopened::Anchor(Error::Unreadable)),
            Err(Unopened::Anchor(Error::Unreadable)),
            Err(Unopened::Version { holds: 2, reads: 1 }),
        ]
    );
    assert!(!missing.exists());
}

/// An anchor whose file is gone since it was opened answers unusable, and never makes it again.
///
/// Scenario: an anchor's file made and opened, then removed by another hand; the anchor is read,
/// and advanced to era 1.
///
/// Expected behavior:
/// - the read and the advance are each answered `Unusable`, unopenable, named by the system's
///   `NotFound`: no call made again finds the file;
/// - no file is at the path after them.
#[test]
fn an_anchor_whose_file_is_gone_never_makes_it_again() {
    let folder = Folder::new("gone");
    let (path, _) = made(&folder, "anchor");
    let anchor = FileAnchor::at(&path).unwrap();
    std::fs::remove_file(&path).unwrap();

    let read = answered(anchor.read());
    let advanced = answered(anchor.advance(to_era(1)));

    let gone = Err(Error::Unusable(Cause::Unopenable(Code::System(
        ErrorKind::NotFound,
    ))));
    assert_eq!(read, gone);
    assert_eq!(advanced, gone);
    assert!(!path.exists());
}

/// A folder that is missing, or that cannot be written in, writes nothing.
///
/// Scenario: an anchor's file is made in a folder that is not there; and an anchor made in a folder
/// that is then made read-only is advanced to era 1.
///
/// Expected behavior:
/// - the making in the missing folder is refused as unavailable;
/// - the advance in the read-only folder is answered `Unusable`, unopenable, named by the system's
///   `PermissionDenied`, and the file then holds era 0.
#[test]
fn a_folder_that_is_missing_or_read_only_writes_nothing() {
    let folder = Folder::new("folders");
    let (path, anchor) = made(&folder, "anchor");
    let read_only =
        |mode| std::fs::set_permissions(folder.join(""), std::fs::Permissions::from_mode(mode));

    let missing = FileAnchor::new(&folder.join("not here/anchor")).map(drop);
    read_only(0o555).unwrap();
    let advanced = answered(anchor.advance(to_era(1)));
    read_only(0o755).unwrap();

    assert_eq!(missing, Err(Unopened::Anchor(Error::Unavailable)));
    let denied = Cause::Unopenable(Code::System(ErrorKind::PermissionDenied));
    assert_eq!(advanced, Err(Error::Unusable(denied)));
    assert_eq!(
        answered(FileAnchor::at(&path).unwrap().read()),
        Ok(Anchored::default())
    );
}

/// An anchor opened by a link writes beside the file the link names, and the link stays a link.
///
/// Scenario: an anchor's file made in a folder `real`, and a link `link` beside that folder that
/// names it; the anchor is opened at the link and advanced to era 1.
///
/// Expected behavior:
/// - the advance answers era 1;
/// - the link is still a link, and the file in `real` holds era 1;
/// - the lock file is in `real`, beside the file, and no lock file or next file is beside the link.
#[test]
fn an_anchor_opened_by_a_link_writes_beside_the_file_it_names() {
    let folder = Folder::new("link");
    std::fs::create_dir(folder.join("real")).unwrap();
    let (real, _) = made(&folder, "real/anchor");
    let link = folder.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    let anchor = FileAnchor::at(&link).unwrap();
    let advanced = answered(anchor.advance(to_era(1)));

    let one = Anchored {
        era: Era(1),
        ..Anchored::default()
    };
    assert_eq!(advanced, Ok(one.clone()));
    assert!(
        std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(answered(FileAnchor::at(&real).unwrap().read()), Ok(one));
    assert!(folder.join("real/anchor.lock").exists());
    assert!(!folder.join("link.lock").exists() && !folder.join("link.next").exists());
}
