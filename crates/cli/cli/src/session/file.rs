// SPDX-License-Identifier: Apache-2.0
//! A session's file, outside every repository: `sessions/<key>.json` in the state directory, the
//! key spelt as one file's name, which
//! is `MUNUS_STATE_DIR` for tests, else `$XDG_STATE_HOME/munus`, else `~/.local/state/munus`
//!. The directories are made `0700` and each file `0600`; a write takes the lock of
//! `<key>.lock` beside it, writes a draft under a name drawn at random, flushes it, renames it
//! into place and flushes the directory, so that two leaves writing at once leave one whole file
//! and a reader never sees half of one. It holds no token: a leaf reads the token at each call
//! from the data directory the file names.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::command::{digits, drawn};
use crate::{Error, Random, World};

/// The variable that names the state directory, for tests alone.
pub const STATE_DIR: &str = "MUNUS_STATE_DIR";

/// The format the file is written in, which a reader of another refuses.
const FORMAT: u64 = 1;

/// The mode of the state directory and of its `sessions`: its owner alone enters them.
#[cfg(unix)]
const OWNER_ONLY_DIRECTORY: u32 = 0o700;

/// The mode of a session's file, its draft and its lock: its owner alone reads and writes them.
#[cfg(unix)]
const OWNER_ONLY: u32 = 0o600;

/// What a session's file holds (paper §3): where its server is and what it serves, the data
/// directory its token is read from, who it is and the seat and hold it took, the worktree it was
/// registered in and the start's `MUNUS_SESSION`, its turn's nonce and count, and the ids of its
/// unsure acts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    /// The key the session is kept at.
    pub key: String,
    /// The server's URL, `http://127.0.0.1:<port>`.
    pub server: String,
    /// The space the server serves.
    pub space: String,
    /// The server's data directory, whose `token` a leaf reads at each call.
    pub data: PathBuf,
    /// The principal it calls as: its key.
    pub principal: String,
    /// The seat it took, `<role>/<key>`.
    pub seat: String,
    /// The hold its take of the seat began.
    pub hold: String,
    /// The worktree it was registered in, where it was registered in one.
    pub worktree: Option<PathBuf>,
    /// The start's `MUNUS_SESSION`, where one was set.
    pub session: Option<String>,
    /// The nonce its turns are named by, 64 random bits as hexadecimal digits.
    pub nonce: String,
    /// How many turns it has named.
    pub count: u64,
    /// The ids of its acts whose answer was lost.
    pub unsure: Vec<String>,
}

impl Session {
    /// Returns the file's JSON value.
    #[must_use]
    pub fn value(&self) -> Value {
        json!({
            "format": FORMAT,
            "key": self.key,
            "server": self.server,
            "space": self.space,
            "data": self.data.to_string_lossy(),
            "principal": self.principal,
            "seat": self.seat,
            "hold": self.hold,
            "worktree": self.worktree.as_ref().map(|path| path.to_string_lossy()),
            "session": self.session,
            "turn": { "nonce": self.nonce, "count": self.count },
            "unsure": self.unsure,
        })
    }

    /// Returns the session the JSON value `value` holds, or none where it holds none of this
    /// format.
    #[must_use]
    pub fn read(value: &Value) -> Option<Self> {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let path = |key: &str| value.get(key).and_then(Value::as_str).map(PathBuf::from);
        if value.get("format").and_then(Value::as_u64) != Some(FORMAT) {
            return None;
        }
        let turn = value.get("turn")?;
        Some(Self {
            key: text("key")?,
            server: text("server")?,
            space: text("space")?,
            data: path("data")?,
            principal: text("principal")?,
            seat: text("seat")?,
            hold: text("hold")?,
            worktree: path("worktree"),
            session: text("session"),
            nonce: turn.get("nonce").and_then(Value::as_str)?.to_owned(),
            count: turn.get("count").and_then(Value::as_u64)?,
            unsure: (value.get("unsure")?.as_array()?.iter())
                .map(|id| id.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
        })
    }
}

/// Returns the state directory of `world`: `MUNUS_STATE_DIR`, else `$XDG_STATE_HOME/munus` where
/// that is absolute, else `$HOME/.local/state/munus`; none where neither is set.
#[must_use]
pub fn state_directory(world: &World) -> Option<PathBuf> {
    let set = |name| {
        world
            .variable(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    set(STATE_DIR)
        .or_else(|| {
            set("XDG_STATE_HOME")
                .filter(|path| path.is_absolute())
                .map(|path| path.join("munus"))
        })
        .or_else(|| set("HOME").map(|home| home.join(".local/state/munus")))
}

/// The directory a world's sessions are kept in, made where it is missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sessions(PathBuf);

impl Sessions {
    /// Returns the sessions of the state directory `state`, `state/sessions`, each directory made
    /// `0700` where it is missing.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when it cannot be made.
    pub fn at(state: &Path) -> Result<Self, Error> {
        let directory = state.join("sessions");
        let mut builder = DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, OWNER_ONLY_DIRECTORY);
        builder.create(&directory).map_err(|_| Error::Session)?;
        Ok(Self(directory))
    }

    /// Returns the sessions of the state directory `state`, `state/sessions`, as they stand, made
    /// nowhere: what a leaf that only reads looks at.
    #[must_use]
    pub fn of(state: &Path) -> Self {
        Self(state.join("sessions"))
    }

    /// Returns the path of the session's file at `key`.
    #[must_use]
    pub fn file(&self, key: &str) -> PathBuf {
        self.0.join(format!("{}.json", named(key)))
    }

    /// Returns the user that owns the directory, which made it: the user a token's file must be
    /// owned by. Off Unix, `0`.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when it cannot be read.
    pub fn owner(&self) -> Result<u32, Error> {
        let seen = fs::metadata(&self.0).map_err(|_| Error::Session)?;
        #[cfg(unix)]
        return Ok(std::os::unix::fs::MetadataExt::uid(&seen));
        #[cfg(not(unix))]
        return Ok(0);
    }

    /// Returns the session kept at `key`, or none where no file is there.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when the file cannot be read, or holds no session.
    pub fn read(&self, key: &str) -> Result<Option<Session>, Error> {
        let text = match fs::read_to_string(self.file(key)) {
            Ok(text) => text,
            Err(failed) if failed.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(Error::Session),
        };
        let value: Value = serde_json::from_str(&text).map_err(|_| Error::Session)?;
        Session::read(&value).map(Some).ok_or(Error::Session)
    }

    /// Writes `session` at its key, whole: under the lock of `<key>.lock`, to a draft named at
    /// random from `random`, flushed, renamed into place, and the directory flushed.
    ///
    /// # Errors
    ///
    /// [`Error::Session`] when a step fails, and [`Error::Random`] when the draft's name cannot be
    /// drawn; the draft is removed.
    pub fn write(&self, session: &Session, random: &dyn Random) -> Result<(), Error> {
        let lock = owner_only(OpenOptions::new().write(true).create(true).truncate(false))
            .open(self.0.join(format!("{}.lock", named(&session.key))))
            .map_err(|_| Error::Session)?;
        lock.lock().map_err(|_| Error::Session)?;
        let draft = self.0.join(format!(
            "{}.json.{}.draft",
            named(&session.key),
            digits(&drawn::<8>(random)?)
        ));
        let written = written(&draft, &format!("{}\n", session.value()))
            .and_then(|()| fs::rename(&draft, self.file(&session.key)))
            .and_then(|()| File::open(&self.0)?.sync_all());
        if written.is_err() {
            let _ = fs::remove_file(&draft);
        }
        drop(lock);
        written.map_err(|_| Error::Session)
    }
}

/// Returns the name that `key` is kept under in `sessions`: each letter or digit of ASCII, `-`,
/// `_`, and a `.` after the first letter as it is, and each other byte as `%` and two upper-case
/// hexadecimal digits, so that no key names a file outside `sessions`, and no two keys one file.
fn named(key: &str) -> String {
    key.bytes()
        .enumerate()
        .map(|(at, byte)| {
            let kept = byte.is_ascii_alphanumeric()
                || byte == b'-'
                || byte == b'_'
                || (byte == b'.' && at > 0);
            if kept {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Writes `text` to a new file at `draft` with the mode `0600`, and flushes it.
fn written(draft: &Path, text: &str) -> io::Result<()> {
    let mut file = owner_only(OpenOptions::new().write(true).create_new(true)).open(draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

/// Returns `options` with the mode `0600` where a file is made.
fn owner_only(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(options, OWNER_ONLY);
    options
}

#[cfg(test)]
mod tests {
    use super::named;

    /// A key is kept under the name of one file in `sessions`, and no two keys under one.
    ///
    /// Scenario: the names of eight keys: plain ones, one that climbs out of `sessions`, one
    /// that names a file at the root, one that names the same file as `%`, and one of a letter
    /// beyond ASCII.
    ///
    /// Expected behavior:
    /// - `ana` and `a.b-c_d` are kept as they are;
    /// - `.`, `..` and `../up` lose their leading `.` and every `/`: `%2E`, `%2E.`, `%2E.%2Fup`;
    /// - `/etc` is `%2Fetc`, and `%2Fetc` is `%252Fetc`, so the two differ;
    /// - `é` is spelt by its two bytes, `%C3%A9`.
    #[test]
    fn a_key_is_kept_under_one_file_s_name() {
        let names: Vec<String> = ["ana", "a.b-c_d", ".", "..", "../up", "/etc", "%2Fetc", "é"]
            .into_iter()
            .map(named)
            .collect();

        assert_eq!(
            names,
            [
                "ana",
                "a.b-c_d",
                "%2E",
                "%2E.",
                "%2E.%2Fup",
                "%2Fetc",
                "%252Fetc",
                "%C3%A9"
            ]
        );
    }
}
