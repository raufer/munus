// SPDX-License-Identifier: Apache-2.0
//! A session's world in a test: a directory of its own holding a data directory with a token and a
//! state directory, `MUNUS_KEY` set, and a plane that answers a take of a seat with a receipt and no
//! server, never the machine's own. And what a session holds: a start and a second start at its key
//! (`register`); its file's modes, its draft and its lock under two writers at once (`file`); and
//! the guards of its leaves (`guards`).

mod file;
mod guards;
mod register;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use munus_cli::session::{STATE_DIR, Session, Sessions};
use munus_cli::{Call, Plane, SystemRandom, Tree, Unanswered, World, tree_in};
use serde_json::Value;
use wire::{Act, FactKind, Receipt, Text};

/// The token kept in a test world's data directory, which no line may ever carry.
pub const TOKEN: &str = "dev_c0ffeec0ffeec0ffeec0ffeec0ffee00";

/// The key a test world's `MUNUS_KEY` names.
pub const KEY: &str = "ana";

/// What a test or a helper of it gives back when a step fails.
pub type Failed = Box<dyn std::error::Error>;

/// A place's directory, removed once nothing holds it: neither its place nor a world made of it.
#[derive(Debug)]
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A plane with no server: it answers each take of a seat at `http://127.0.0.1:7117` with a
/// receipt of the next hold, `hold-1` first, and is unreached at any other address. It holds its
/// place's directory, so that a tree made in the place keeps it.
#[derive(Debug)]
pub struct Answering {
    /// How many takes it answered.
    answered: AtomicUsize,
    /// Each act it was given, as the wire writes it.
    given: Mutex<Vec<String>>,
    /// The place's directory.
    root: Root,
}

impl Answering {
    /// Returns each act it was given, as the wire writes it.
    pub fn given(&self) -> Vec<String> {
        self.given
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// A place's plane, as its world holds it.
struct Shared(Arc<Answering>);

impl Plane for Shared {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        if call.server.to_string() != "http://127.0.0.1:7117" {
            return Err(Unanswered::Unreached);
        }
        self.0
            .given
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(serde_json::to_string(act).unwrap_or_default());
        let number = self.0.answered.fetch_add(1, Ordering::SeqCst) + 1;
        let mut receipt = Receipt::new(act).map_err(|said| Unanswered::Fault(said.to_string()))?;
        let hold = Text::new(&format!("hold-{number}"))
            .map_err(|said| Unanswered::Fault(said.to_string()))?;
        receipt.opened.push(wire::Fact::new(FactKind::Hold, hold));
        Ok(receipt)
    }
}

/// A test world's directory and its plane, which holds the directory.
pub struct Place {
    /// The plane its leaves call.
    pub plane: Arc<Answering>,
}

impl Place {
    /// Returns a new place named `name` and a random suffix, apart from every other test's: its
    /// data directory holds [`TOKEN`] with the mode `0600`, and its state directory the sessions
    /// of `ana` and `bo`.
    pub fn new(name: &str) -> Result<Self, Failed> {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "munus-sessions-{name}-{}",
            munus_cli::act_id(&SystemRandom)?.as_str()
        ));
        std::fs::create_dir_all(root.join("data"))?;
        std::fs::write(root.join("data/token"), TOKEN)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(root.join("data"), std::fs::Permissions::from_mode(0o700))?;
            std::fs::set_permissions(
                root.join("data/token"),
                std::fs::Permissions::from_mode(0o600),
            )?;
        }
        let place = Self {
            plane: Arc::new(Answering {
                answered: AtomicUsize::new(0),
                given: Mutex::new(Vec::new()),
                root: Root(root),
            }),
        };
        let sessions = Sessions::at(&place.state())?;
        for key in [KEY, "bo"] {
            sessions.write(&place.session(key), &SystemRandom)?;
        }
        Ok(place)
    }

    /// Returns the directory: the working directory, holding `data` and `state`.
    pub fn root(&self) -> &Path {
        &self.plane.root.0
    }

    /// Returns the state directory.
    pub fn state(&self) -> PathBuf {
        self.root().join("state")
    }

    /// Returns the session a start at `key` in this place would keep.
    pub fn session(&self, key: &str) -> Session {
        Session {
            key: key.to_owned(),
            server: "http://127.0.0.1:7117".to_owned(),
            space: "dev".to_owned(),
            data: self.root().join("data"),
            principal: key.to_owned(),
            seat: format!("agent/{key}"),
            hold: "hold-0".to_owned(),
            worktree: Some(self.root().to_path_buf()),
            session: None,
            nonce: "0123456789abcdef".to_owned(),
            count: 0,
            unsure: Vec::new(),
        }
    }

    /// Returns the world of this place, with `variables` set beside `MUNUS_STATE_DIR` and
    /// `MUNUS_KEY`, which a variable of `variables` given `None` leaves unset.
    pub fn world(&self, variables: &[(&str, Option<&str>)]) -> World {
        let mut set: Vec<(String, Option<OsString>)> = vec![
            (STATE_DIR.to_owned(), Some(self.state().into_os_string())),
            ("MUNUS_KEY".to_owned(), Some(KEY.into())),
        ];
        for (name, value) in variables {
            set.retain(|(held, _)| held != name);
            set.push(((*name).to_owned(), value.map(OsString::from)));
        }
        World::new(
            move |name| {
                set.iter()
                    .find(|(held, _)| held == name)
                    .and_then(|(_, value)| value.clone())
            },
            Some(self.root().to_path_buf()),
            SystemRandom,
            Shared(Arc::clone(&self.plane)),
        )
    }

    /// Returns the program's tree in this place's world, with `variables` set.
    pub fn tree(&self, variables: &[(&str, Option<&str>)]) -> Result<Tree, Failed> {
        Ok(tree_in(self.world(variables))?)
    }

    /// Returns the session kept at `key`, as its file holds it.
    pub fn kept(&self, key: &str) -> Result<Option<Session>, Failed> {
        Ok(Sessions::of(&self.state()).read(key)?)
    }
}

/// Returns the program's tree in a place of its own, with no server: what the census runs. The
/// tree keeps the place's directory until it is dropped.
pub fn census_tree() -> Result<Tree, Failed> {
    Place::new("census")?.tree(&[])
}

/// Returns a tree of `commands` in a place of its own, with no server.
pub fn census_tree_of(commands: Vec<munus_cli::Command>) -> Result<Tree, Failed> {
    Ok(Tree::in_world(commands, Place::new("census")?.world(&[])))
}

/// Returns the output of `words` run by the program in `tree`, as JSON.
pub fn answered(tree: &Tree, words: &[&str]) -> Result<Value, Failed> {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let answered = munus_cli::answer(
        tree,
        &words,
        &munus_cli::Settings::default(),
        &munus_cli::SystemClock,
    )?;
    Ok(serde_json::from_str(&answered.output().line()?)?)
}

/// Returns the mode of what is at `path`, its permission bits alone.
#[cfg(unix)]
pub fn mode(path: &Path) -> Result<u32, Failed> {
    use std::os::unix::fs::PermissionsExt as _;
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o777)
}
