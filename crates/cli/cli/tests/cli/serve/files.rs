// SPDX-License-Identifier: Apache-2.0
//! A start whose file system answers one call otherwise, on a real directory
//! whose other calls are the system's: what is another user's, which no test
//! can make without being root; a volume with no hard links, and a full one,
//! which no test can mount everywhere; and what a start flushes, and when.

use std::cell::RefCell;
use std::fs::{self, File, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use munus_cli::serve::{Files, SystemFiles, Token};
use munus_cli::{Error, Unkept};

use super::fresh;
use super::kept::{KEPT, file, mode, state};
use crate::planted::Failed;

/// What a start reads the owner of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Read {
    /// The data directory.
    Directory,
    /// The token's file.
    Token,
    /// The start's own draft.
    Draft,
}

/// A file system where what `others` names is another user's, and the rest the test's own.
struct Owned<'o> {
    others: &'o [Read],
}

impl Files for Owned<'_> {
    fn owner(&self, path: &Path, found: &Metadata) -> u32 {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let read = if name == "token" {
            Read::Token
        } else if name.starts_with("token.draft.") {
            Read::Draft
        } else {
            Read::Directory
        };
        found.uid() + u32::from(self.others.contains(&read))
    }
}

/// A start gives a kept token only where the directory and the token's file are its draft's
/// owner's.
///
/// Scenario: a directory of the test's own of `0700` that keeps a token of `0600`, given to a
/// start eight times: each time another user owns some of the directory, the token's file and
/// the start's draft, none of them first and all of them last. What varies is which.
///
/// Expected behavior:
/// - where all three are one user's, whoever it is, the start gives the kept token;
/// - where the directory is not the draft's owner's, it is refused `Unkept::Foreign`, the draft
///   being the odd one or the directory;
/// - where the token's file alone is not, it is refused `Unkept::Planted`;
/// - the directory is left as it was each time.
#[test]
fn a_start_gives_a_kept_token_only_where_the_directory_and_the_file_are_its_draft_s_owner_s()
-> Result<(), Failed> {
    use Read::{Directory, Draft, Token as Kept};
    let data = fresh("serve-owned")?;
    fs::create_dir_all(&data)?;
    mode(&data, 0o700)?;
    file(&data.join("token"), &format!("{KEPT}\n"), 0o600)?;
    let before = state(&data)?;
    let kept = Token::read(KEPT).ok_or("a token")?;
    for (others, gives) in [
        (&[] as &[Read], Ok(kept.clone())),
        (&[Directory], Err(Error::Kept(Unkept::Foreign))),
        (&[Kept], Err(Error::Kept(Unkept::Planted))),
        (&[Draft], Err(Error::Kept(Unkept::Foreign))),
        (&[Directory, Kept], Err(Error::Kept(Unkept::Foreign))),
        (&[Directory, Draft], Err(Error::Kept(Unkept::Planted))),
        (&[Kept, Draft], Err(Error::Kept(Unkept::Foreign))),
        (&[Directory, Kept, Draft], Ok(kept)),
    ] {
        assert_eq!(
            Token::kept_through(&Owned { others }, &data),
            gives,
            "{others:?}"
        );
        assert_eq!(state(&data)?, before, "{others:?}");
    }
    Ok(())
}

/// The program's file system gives the owner that the system keeps of each path.
///
/// Scenario: two paths that two users own where the tests are not run as root: the root of the
/// file system, which is root's, and a directory of the test's own.
///
/// Expected behavior:
/// - the root's owner is `0`;
/// - the directory's is the one its metadata says.
#[test]
fn the_program_s_file_system_gives_the_owner_of_each_path() -> Result<(), Failed> {
    let own = fresh("serve-owner")?;
    fs::create_dir_all(&own)?;
    let root = Path::new("/");

    assert_eq!(SystemFiles.owner(root, &fs::metadata(root)?), 0);
    let found = fs::metadata(&own)?;
    assert_eq!(SystemFiles.owner(&own, &found), found.uid());
    Ok(())
}

/// A start makes no token in a directory that is not its draft's owner's.
///
/// Scenario: an empty directory of the test's own of `0700`, given to a start twice: another
/// user owns the directory, then the start's draft.
///
/// Expected behavior:
/// - each start is refused `Unkept::Foreign`;
/// - the directory holds nothing after each.
#[test]
fn a_start_makes_no_token_in_a_directory_that_is_not_its_draft_s_owner_s() -> Result<(), Failed> {
    let data = fresh("serve-owned-empty")?;
    fs::create_dir_all(&data)?;
    mode(&data, 0o700)?;
    for other in [Read::Directory, Read::Draft] {
        assert_eq!(
            Token::kept_through(&Owned { others: &[other] }, &data),
            Err(Error::Kept(Unkept::Foreign)),
            "{other:?}"
        );
        assert_eq!(state(&data)?, Vec::<String>::new(), "{other:?}");
    }
    Ok(())
}

/// A step that a start takes to keep a token, in the order it takes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Making the directory.
    Directory,
    /// Making the draft.
    Draft,
    /// Writing the draft.
    Write,
    /// Linking the draft at the token's path.
    Link,
    /// Flushing the directory.
    Flush,
}

/// A file system that refuses one step with an error, and whose other steps are the system's.
struct Refusing {
    step: Step,
    error: fn() -> io::Error,
}

impl Refusing {
    /// Returns the error of `step` where it is the one refused.
    fn at(&self, step: Step) -> io::Result<()> {
        if step == self.step {
            Err((self.error)())
        } else {
            Ok(())
        }
    }
}

impl Files for Refusing {
    fn make_directory(&self, directory: &Path) -> io::Result<()> {
        self.at(Step::Directory)?;
        SystemFiles.make_directory(directory)
    }

    fn make_draft(&self, draft: &Path) -> io::Result<File> {
        self.at(Step::Draft)?;
        SystemFiles.make_draft(draft)
    }

    fn write(&self, draft: &mut File, line: &str) -> io::Result<()> {
        self.at(Step::Write)?;
        SystemFiles.write(draft, line)
    }

    fn link(&self, draft: &Path, token: &Path) -> io::Result<()> {
        self.at(Step::Link)?;
        SystemFiles.link(draft, token)
    }

    fn flush(&self, directory: &File) -> io::Result<()> {
        self.at(Step::Flush)?;
        SystemFiles.flush(directory)
    }
}

/// A volume that does not link the token into place is refused with that and its change,
/// whatever error it gives.
///
/// Scenario: an empty directory of the test's own of `0700`, on a volume whose link fails, with
/// each of the errors that systems give for one: the numbers 1 (`EPERM`, Linux's for FAT), 5,
/// 31, 38, 45 (`ENOTSUP`, macOS's for FAT and exFAT), 78, 95 and 102, and the kinds of what is
/// not supported, not found, not permitted and of another volume. What varies is the error.
///
/// Expected behavior:
/// - each start is refused `Unkept::Unlinked`, whose note, asserted whole, says that the volume
///   did not link the token and to name a directory on another;
/// - the directory holds nothing after each, the draft removed.
#[test]
fn a_volume_that_does_not_link_the_token_is_refused_with_its_change_whatever_the_error()
-> Result<(), Failed> {
    let data = fresh("serve-unlinked")?;
    fs::create_dir_all(&data)?;
    mode(&data, 0o700)?;
    let errors: [fn() -> io::Error; 12] = [
        || io::Error::from_raw_os_error(1),
        || io::Error::from_raw_os_error(5),
        || io::Error::from_raw_os_error(31),
        || io::Error::from_raw_os_error(38),
        || io::Error::from_raw_os_error(45),
        || io::Error::from_raw_os_error(78),
        || io::Error::from_raw_os_error(95),
        || io::Error::from_raw_os_error(102),
        || io::ErrorKind::Unsupported.into(),
        || io::ErrorKind::NotFound.into(),
        || io::ErrorKind::PermissionDenied.into(),
        || io::ErrorKind::CrossesDevices.into(),
    ];
    for error in errors {
        let step = Step::Link;
        assert_eq!(
            Token::kept_through(&Refusing { step, error }, &data),
            Err(Error::Kept(Unkept::Unlinked)),
            "{:?}",
            error()
        );
        assert_eq!(state(&data)?, Vec::<String>::new(), "{:?}", error());
    }
    assert_eq!(
        Error::Kept(Unkept::Unlinked).to_string(),
        "the data directory's volume did not link the token into place, as one with no hard links, such as FAT or exFAT, does not: name with `--data` a directory on another volume"
    );
    Ok(())
}

/// A full volume is refused as full at whatever step of keeping a token it says so.
///
/// Scenario: a directory of the test's own that does not exist, on a volume that has no room
/// left (the error 28, `ENOSPC`), or on which the user's quota has none, and that says so at
/// one step: making the directory, making the draft, writing it, linking it or flushing the
/// directory. What varies is the step and the error.
///
/// Expected behavior:
/// - each start is refused `Unkept::Full`, whose note, asserted whole, says that the volume or
///   the quota is full, and to free space or name a directory on another volume;
/// - the directory is not there where it could not be made, and otherwise holds no draft; it
///   holds a token only where the last step, the directory's flush, was the one refused.
#[test]
fn a_full_volume_is_refused_as_full_at_whatever_step_it_says_so() -> Result<(), Failed> {
    let errors: [fn() -> io::Error; 2] = [
        || io::Error::from_raw_os_error(28),
        || io::ErrorKind::QuotaExceeded.into(),
    ];
    for error in errors {
        for (step, left) in [
            (Step::Directory, None),
            (Step::Draft, Some(0)),
            (Step::Write, Some(0)),
            (Step::Link, Some(0)),
            (Step::Flush, Some(1)),
        ] {
            let data = fresh("serve-full")?;
            assert_eq!(
                Token::kept_through(&Refusing { step, error }, &data),
                Err(Error::Kept(Unkept::Full)),
                "{step:?}"
            );
            let holds = state(&data).ok();
            assert_eq!(holds.as_ref().map(Vec::len), left, "{step:?}: {holds:?}");
            assert_eq!(data.join("token").exists(), left == Some(1), "{step:?}");
        }
    }
    assert_eq!(
        Error::Kept(Unkept::Full).to_string(),
        "the data directory's volume is full, or this user's quota on it is: free space there, or name with `--data` a directory on another volume"
    );
    Ok(())
}

/// A file system that notes each step of keeping a token, with the inode it is taken on.
#[derive(Default)]
struct Noted(RefCell<Vec<(Step, u64)>>);

impl Files for Noted {
    fn write(&self, draft: &mut File, line: &str) -> io::Result<()> {
        SystemFiles.write(draft, line)?;
        self.0
            .borrow_mut()
            .push((Step::Write, draft.metadata()?.ino()));
        Ok(())
    }

    fn link(&self, draft: &Path, token: &Path) -> io::Result<()> {
        SystemFiles.link(draft, token)?;
        self.0
            .borrow_mut()
            .push((Step::Link, fs::metadata(token)?.ino()));
        Ok(())
    }

    fn flush(&self, directory: &File) -> io::Result<()> {
        SystemFiles.flush(directory)?;
        self.0
            .borrow_mut()
            .push((Step::Flush, directory.metadata()?.ino()));
        Ok(())
    }
}

/// A start flushes its token before it links it, and the directory after.
///
/// Scenario: a directory of the test's own that does not exist, given to a start on a file
/// system that notes each step with the inode it is taken on.
///
/// Expected behavior:
/// - the steps are, asserted whole: the write and flush of the token's file, the link of that
///   file at `token`, and the flush of the directory that holds it.
#[test]
fn a_start_flushes_its_token_before_it_links_it_and_the_directory_after() -> Result<(), Failed> {
    let data = fresh("serve-flushed")?;
    let files = Noted::default();

    Token::kept_through(&files, &data)?;

    let token = fs::metadata(data.join("token"))?.ino();
    let directory = fs::metadata(&data)?.ino();
    assert_eq!(
        files.0.into_inner(),
        [
            (Step::Write, token),
            (Step::Link, token),
            (Step::Flush, directory)
        ]
    );
    Ok(())
}

/// A directory that is not flushed is refused with what that risks, and its token is left whole.
///
/// Scenario: a directory of the test's own that does not exist, on a volume that links the token
/// and then fails to flush the directory, with the error 5 (`EIO`); then a start on the same
/// directory through the system.
///
/// Expected behavior:
/// - the first start is refused `Unkept::Unflushed`, whose note, asserted whole, says that a
///   crash could lose the token and to name a directory on another volume;
/// - the directory then holds the token's file alone, and the second start gives its token.
#[test]
fn a_directory_that_is_not_flushed_is_refused_and_its_token_is_left_whole() -> Result<(), Failed> {
    let data = fresh("serve-unflushed")?;
    let files = Refusing {
        step: Step::Flush,
        error: || io::Error::from_raw_os_error(5),
    };

    let refused = Token::kept_through(&files, &data);

    assert_eq!(refused, Err(Error::Kept(Unkept::Unflushed)));
    assert_eq!(
        Error::Kept(Unkept::Unflushed).to_string(),
        "the data directory's volume did not flush the directory once the token was in it, so a crash could lose the token: name with `--data` a directory on another volume"
    );
    let left = state(&data)?;
    let token = Token::kept(&data)?;
    assert_eq!(
        left,
        [format!(
            "token file 600 {:?}",
            format!("{}\n", token.as_str())
        )]
    );
    Ok(())
}
