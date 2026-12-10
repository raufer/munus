// SPDX-License-Identifier: Apache-2.0
//! What a start reads of a path in its data directory, and the checks that
//! the directory and its token's file pass, each a decision over what was
//! read, so that a test holds each one without a file system.

use std::fs::Metadata;

use crate::{Error, Unkept};

/// The bits of a mode that let group or others write.
const OTHERS_WRITE: u32 = 0o022;

/// The bits of a mode that grant group or others anything.
const OTHERS_ANY: u32 = 0o077;

/// What a path holds, as the checks tell it apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A directory.
    Directory,
    /// A regular file.
    File,
    /// A link, read as itself and not followed.
    Link,
    /// A pipe, a socket or a device.
    Other,
}

/// What a start reads of a path: what it holds, the device and inode that are the file, its mode
/// and the user who owns it. Off Unix, what it holds alone, and the rest `0`, so that every check
/// of the rest passes there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Look {
    kind: Kind,
    device: u64,
    inode: u64,
    mode: u32,
    owner: u32,
}

impl Look {
    /// Returns what `metadata` says of its path.
    #[cfg(unix)]
    pub(super) fn of(metadata: &Metadata) -> Self {
        use std::os::unix::fs::MetadataExt as _;
        Self {
            kind: Kind::of(metadata),
            device: metadata.dev(),
            inode: metadata.ino(),
            mode: metadata.mode(),
            owner: metadata.uid(),
        }
    }

    /// Returns what `metadata` says of its path.
    #[cfg(not(unix))]
    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            kind: Kind::of(metadata),
            device: 0,
            inode: 0,
            mode: 0,
            owner: 0,
        }
    }

    /// Returns the user who owns the path.
    pub(super) const fn owner(&self) -> u32 {
        self.owner
    }
}

impl Kind {
    /// Returns what `metadata` says its path holds.
    fn of(metadata: &Metadata) -> Self {
        let kind = metadata.file_type();
        if kind.is_symlink() {
            Self::Link
        } else if kind.is_dir() {
            Self::Directory
        } else if kind.is_file() {
            Self::File
        } else {
            Self::Other
        }
    }
}

/// Holds that `found`, what `--data` names once its links are followed, is a directory that
/// neither group nor others may write, since whoever writes it can put a token there.
pub(super) fn closed(found: &Look) -> Result<(), Unkept> {
    if found.kind != Kind::Directory {
        return Err(Unkept::NotADirectory);
    }
    if found.mode & OTHERS_WRITE != 0 {
        return Err(Unkept::Shared);
    }
    Ok(())
}

/// Holds that `user` owns `found`, the data directory, since its owner writes it whatever its mode.
pub(super) fn owned(found: &Look, user: u32) -> Result<(), Unkept> {
    if found.owner == user {
        Ok(())
    } else {
        Err(Unkept::Foreign)
    }
}

/// Returns what `open` gives, the token's file opened, with what was then read of it: only
/// where `seen`, what the start read at its path, is a token's file of `user` that nobody else
/// may read or write, and the file opened is that one and still so. `open` is called after
/// `seen` is held, so that no link is followed and no pipe opened.
pub(super) fn opened<F>(
    seen: &Look,
    user: u32,
    open: impl FnOnce() -> Result<(F, Look), Error>,
) -> Result<F, Error> {
    sound(seen, user)?;
    let (file, held) = open()?;
    if (seen.device, seen.inode) != (held.device, held.inode) {
        return Err(Error::Kept(Unkept::Link));
    }
    sound(&held, user)?;
    Ok(file)
}

/// Holds that `look` is a regular file that `user` owns and that grants nothing to group or others.
fn sound(look: &Look, user: u32) -> Result<(), Error> {
    match look.kind {
        Kind::Link => Err(Unkept::Link),
        Kind::Directory | Kind::Other => Err(Unkept::Unusual),
        Kind::File if look.owner != user => Err(Unkept::Planted),
        Kind::File if look.mode & OTHERS_ANY != 0 => Err(Unkept::Exposed),
        Kind::File => Ok(()),
    }
    .map_err(Error::Kept)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{Kind, Look, closed, opened, owned};
    use crate::{Error, Unkept};

    /// The user whose start the cases are.
    const USER: u32 = 501;

    /// Returns a token's file that a start of [`USER`] reuses, of the device 1 and the inode 2.
    const fn token() -> Look {
        Look {
            kind: Kind::File,
            device: 1,
            inode: 2,
            mode: 0o600,
            owner: USER,
        }
    }

    /// Returns a data directory that a start of [`USER`] keeps its token in.
    const fn directory() -> Look {
        Look {
            kind: Kind::Directory,
            mode: 0o755,
            ..token()
        }
    }

    /// Returns whether [`opened`] opened the file, and what it gave, for a token's file read as
    /// `seen` at its path and as `held` once opened.
    fn judged(seen: Look, held: Look) -> (bool, Result<(), Error>) {
        let called = Cell::new(false);
        let gave = opened(&seen, USER, || {
            called.set(true);
            Ok(((), held))
        });
        (called.get(), gave)
    }

    /// A token's file is reused only when the file opened is the file looked at.
    ///
    /// Scenario: a token's file of `0600` that the start's user owns, read at its path; then
    /// opened as three files alike but for what names the file: the same device and inode; the
    /// same device and another inode; and another device and the same inode.
    ///
    /// Expected behavior:
    /// - the same device and inode is reused;
    /// - another inode, and another device, is each refused `Unkept::Link`.
    #[test]
    fn a_token_file_is_reused_only_when_the_file_opened_is_the_file_looked_at() {
        let swapped = [
            Look {
                inode: 3,
                ..token()
            },
            Look {
                device: 2,
                ..token()
            },
        ];

        assert_eq!(judged(token(), token()), (true, Ok(())));
        for held in swapped {
            assert_eq!(
                judged(token(), held),
                (true, Err(Error::Kept(Unkept::Link))),
                "{held:?}"
            );
        }
    }

    /// A token's file that the start may not trust is refused with why, before it is opened.
    ///
    /// Scenario: a table of token's files read at their path, each otherwise as a start of
    /// [`USER`] reuses one: a link; a directory; a pipe; a file that another user owns, of
    /// `0600`; and files of `0640`, `0660`, `0610`, `0620`, `0604` and `0601`. What varies is
    /// the file.
    ///
    /// Expected behavior:
    /// - the link is refused `Unkept::Link`, the directory and the pipe `Unkept::Unusual`, the
    ///   other user's file `Unkept::Planted`, and each file that grants group or others
    ///   anything `Unkept::Exposed`;
    /// - none of them is opened.
    #[test]
    fn a_token_file_the_start_may_not_trust_is_refused_with_why_before_it_is_opened() {
        let kind = |kind| Look { kind, ..token() };
        let mode = |mode| Look { mode, ..token() };
        let foreign = Look {
            owner: USER + 1,
            ..token()
        };
        for (seen, why) in [
            (kind(Kind::Link), Unkept::Link),
            (kind(Kind::Directory), Unkept::Unusual),
            (kind(Kind::Other), Unkept::Unusual),
            (foreign, Unkept::Planted),
            (mode(0o640), Unkept::Exposed),
            (mode(0o660), Unkept::Exposed),
            (mode(0o610), Unkept::Exposed),
            (mode(0o620), Unkept::Exposed),
            (mode(0o604), Unkept::Exposed),
            (mode(0o601), Unkept::Exposed),
        ] {
            assert_eq!(
                judged(seen, token()),
                (false, Err(Error::Kept(why))),
                "{seen:?}"
            );
        }
    }

    /// A token's file that changes hands or mode between the look and the open is refused.
    ///
    /// Scenario: a token's file of `0600` that the start's user owns, read at its path; then
    /// the same device and inode opened as another user's file, and as one of `0644`.
    ///
    /// Expected behavior:
    /// - the other user's is refused `Unkept::Planted`, and the one of `0644` `Unkept::Exposed`;
    /// - each was opened.
    #[test]
    fn a_token_file_that_changes_hands_or_mode_before_it_is_opened_is_refused() {
        let foreign = Look {
            owner: USER + 1,
            ..token()
        };
        let lax = Look {
            mode: 0o644,
            ..token()
        };

        assert_eq!(
            judged(token(), foreign),
            (true, Err(Error::Kept(Unkept::Planted)))
        );
        assert_eq!(
            judged(token(), lax),
            (true, Err(Error::Kept(Unkept::Exposed)))
        );
    }

    /// A data directory is closed to others' writing, and the start's user owns it.
    ///
    /// Scenario: a table of what `--data` names once its links are followed: a directory of
    /// `0755` and of `0700` that the start's user owns; that of another user; a file; and
    /// directories of `0770`, `0720`, `0777` and `0702`. What varies is what it names.
    ///
    /// Expected behavior:
    /// - the first two are closed and owned;
    /// - the other user's is refused `Unkept::Foreign`, as the one whose owner may write it;
    /// - the file is refused `Unkept::NotADirectory`;
    /// - each directory that group or others may write is refused `Unkept::Shared`.
    #[test]
    fn a_data_directory_is_closed_to_others_writing_and_the_start_s_user_owns_it() {
        let mode = |mode| Look {
            mode,
            ..directory()
        };
        let foreign = Look {
            owner: USER + 1,
            ..directory()
        };

        for closed_one in [directory(), mode(0o700)] {
            assert_eq!(closed(&closed_one), Ok(()));
            assert_eq!(owned(&closed_one, USER), Ok(()));
        }
        assert_eq!(owned(&foreign, USER), Err(Unkept::Foreign));
        assert_eq!(closed(&token()), Err(Unkept::NotADirectory));
        for shared in [mode(0o770), mode(0o720), mode(0o777), mode(0o702)] {
            assert_eq!(closed(&shared), Err(Unkept::Shared), "{shared:?}");
        }
    }
}
