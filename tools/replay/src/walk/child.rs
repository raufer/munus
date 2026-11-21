// SPDX-License-Identifier: Apache-2.0
//! The reference model as a child process: `models/reference/record/walk.py`, started through
//! `uv` in the model's own locked environment, spoken to over its standard input and output.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::Value;

use crate::driver::Fault;
use crate::walk::live::Model;

/// The model's folder, from the repository's root.
pub const MODEL: &str = "models/reference";

/// The model's walk, from its folder.
pub const WALK: &str = "record/walk.py";

/// The model, running beside the walk.
#[derive(Debug)]
pub struct Running {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Running {
    /// Starts the model of the repository whose root is `root`.
    ///
    /// # Errors
    ///
    /// A [`Fault`] where `uv` cannot be started.
    pub fn start(root: &Path) -> Result<Self, Fault> {
        let mut child = Command::new("uv")
            .args(["run", "--locked", "--quiet", "python", "-B", WALK])
            .current_dir(root.join(MODEL))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| Fault(format!("the model cannot be started with `uv`: {error}")))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(Fault("the model's streams cannot be reached".to_owned()));
        };
        Ok(Self {
            child,
            input,
            output: BufReader::new(output),
        })
    }

    /// Ends the model: its input closes, and the walk waits for it to end.
    ///
    /// # Errors
    ///
    /// A [`Fault`] where the model ended otherwise than cleanly.
    pub fn end(self) -> Result<(), Fault> {
        let Self {
            mut child,
            input,
            output,
        } = self;
        drop(input);
        drop(output);
        let status = child
            .wait()
            .map_err(|error| Fault(format!("the model cannot be waited for: {error}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(Fault(format!("the model ended with {status}")))
        }
    }
}

impl Model for Running {
    fn say(&mut self, line: &Value) -> Result<(), Fault> {
        writeln!(self.input, "{line}")
            .and_then(|()| self.input.flush())
            .map_err(|error| Fault(format!("the model cannot be written to: {error}")))
    }

    fn hear(&mut self) -> Result<Value, Fault> {
        let mut text = String::new();
        let read = self
            .output
            .read_line(&mut text)
            .map_err(|error| Fault(format!("the model cannot be read: {error}")))?;
        if read == 0 {
            return Err(Fault("the model ended before the walk did".to_owned()));
        }
        serde_json::from_str(&text)
            .map_err(|error| Fault(format!("the model gave a line that is not JSON: {error}")))
    }
}
