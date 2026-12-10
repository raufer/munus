// SPDX-License-Identifier: Apache-2.0
//! The one writer: the only code that writes to standard output or standard
//! error (OUT-001): a command's output, and a development server's events.
//!
//! In the form of JSON, the output is one line on standard output, and
//! nothing is written to standard error. In the readable form, a success is
//! rendered on standard output and a refusal on standard error, and nothing
//! else is written to either.
//!
//! A fault of the program is still answered with its line, by [`run`], the
//! outermost writer: the refusal `internal_error`, exit `1`, with the fault's
//! own text in one note on standard error and nowhere else. When a write
//! itself fails, as to a closed pipe, a note goes to standard error if it can,
//! and the exit is `1`, whatever the output's class.

use std::ffi::OsString;
use std::io::{IsTerminal as _, Write};
use std::process::ExitCode;

use wire::{ExitClass, Outcome, Output, Refusal, Text};

use crate::answer::retry;
use crate::render::{self, render};
use crate::serve::Event;
use crate::shell::PROGRAM;
use crate::{
    Answered, Clock, Colour, Error, Form, HUMAN, Settings, Stream, Tree, answer, read, tree,
};

/// The two streams an answer is written to, each with whether it carries colour.
///
/// # Examples
///
/// ```
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// let streams = munus_cli::Streams::new((&mut out, munus_cli::Colour::Off), (&mut err, munus_cli::Colour::Off));
/// drop(streams);
/// assert!(out.is_empty() && err.is_empty());
/// ```
pub struct Streams<'s> {
    stdout: (&'s mut dyn Write, Colour),
    stderr: (&'s mut dyn Write, Colour),
}

impl<'s> Streams<'s> {
    /// Returns the streams `stdout` and `stderr`, each with its colour.
    ///
    /// # Examples
    ///
    /// ```
    /// let (mut out, mut err) = (Vec::new(), Vec::new());
    /// let _ = munus_cli::Streams::new((&mut out, munus_cli::Colour::On), (&mut err, munus_cli::Colour::Off));
    /// ```
    pub fn new(stdout: (&'s mut dyn Write, Colour), stderr: (&'s mut dyn Write, Colour)) -> Self {
        Self { stdout, stderr }
    }
}

/// Writes `answered` to `streams`: the one line, or its rendering.
///
/// # Errors
///
/// [`Error::Write`] when a stream could not be written; [`Error::Json`] when
/// the output did not become JSON, a fault of the program.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let answered = munus_cli::answer(&tree, &["describe".to_owned()], &munus_cli::Settings::default(), &munus_cli::SystemClock)?;
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// munus_cli::print(&answered, &mut munus_cli::Streams::new((&mut out, munus_cli::Colour::Off), (&mut err, munus_cli::Colour::Off)))?;
/// assert_eq!(out.iter().filter(|byte| **byte == b'\n').count(), 1);
/// assert!(err.is_empty());
/// # Ok::<(), munus_cli::Error>(())
/// ```
pub fn print(answered: &Answered, streams: &mut Streams<'_>) -> Result<(), Error> {
    let output = answered.output();
    match answered.form() {
        Form::Json => {
            let line = output.line()?;
            writeln!(streams.stdout.0, "{line}")?;
            streams.stdout.0.flush()?;
        }
        Form::Human => {
            let (stream, colour) = match output.outcome() {
                Outcome::Result { .. } => (&mut streams.stdout.0, streams.stdout.1),
                Outcome::Refusal { .. } => (&mut streams.stderr.0, streams.stderr.1),
            };
            stream.write_all(render(output, colour)?.as_bytes())?;
            stream.flush()?;
        }
    }
    Ok(())
}

/// Writes `event`, an event of a development server's log, to standard
/// output in `form`: its one line, or its rendering, made from that line's
/// value alone. A server's log is a run of such lines, so a failed loop goes
/// to standard output too.
///
/// # Errors
///
/// [`Error::Write`] when the stream could not be written; [`Error::Json`]
/// when the event did not become its line, a fault of the program.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Why};
///
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// let mut streams = munus_cli::Streams::new((&mut out, munus_cli::Colour::Off), (&mut err, munus_cli::Colour::Off));
/// munus_cli::log(&Event::Stopped(Why::Terminated), munus_cli::Form::Human, &mut streams)?;
/// drop(streams);
/// assert_eq!(String::from_utf8(out)?, "server.stopped\n  why: terminated\n");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn log(event: &Event, form: Form, streams: &mut Streams<'_>) -> Result<(), Error> {
    let line = event.line()?;
    match form {
        Form::Json => writeln!(streams.stdout.0, "{line}")?,
        Form::Human => {
            let serde_json::Value::Object(value) = serde_json::from_str(&line)? else {
                return Err(Error::Json);
            };
            let rendered = render::event(&value, streams.stdout.1)?;
            streams.stdout.0.write_all(rendered.as_bytes())?;
        }
    }
    streams.stdout.0.flush()?;
    Ok(())
}

/// Answers `words`, the line after the program's name, on `tree`, under
/// `settings`, with each limit kept by `clock`; writes the answer to
/// `streams`; and returns the exit status: the output's exit class, or `1`.
///
/// A fault of the program, `tree` among them, is answered with the refusal
/// `internal_error`, under the leaf's path when the line names one and
/// `munus` when it does not, with the literal retry; its own text is one note
/// on standard error. A write that fails gives `1`, with a note when one can
/// be written.
///
/// # Examples
///
/// ```
/// let tree = munus_cli::tree()?;
/// let (mut out, mut err) = (Vec::new(), Vec::new());
/// let mut streams = munus_cli::Streams::new((&mut out, munus_cli::Colour::Off), (&mut err, munus_cli::Colour::Off));
/// let words = ["describe".to_owned(), "refsued".to_owned()];
/// let status = munus_cli::run(Ok(&tree), &words, &munus_cli::Settings::default(), &munus_cli::SystemClock, &mut streams);
/// drop(streams);
/// assert_eq!(status, 3);
/// assert!(String::from_utf8(out)?.contains(r#""reason":"unknown_name""#));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn run(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
    clock: &dyn Clock,
    streams: &mut Streams<'_>,
) -> u8 {
    let answered = match tree.and_then(|tree| answer(tree, words, settings, clock)) {
        Ok(answered) => answered,
        Err(fault) => {
            note(streams, fault);
            match internal_error(tree, words, settings) {
                Ok(answered) => answered,
                Err(also) => {
                    note(streams, also);
                    return ExitClass::Generic.number();
                }
            }
        }
    };
    match print(&answered, streams) {
        Ok(()) => answered.output().exit_class().number(),
        Err(fault) => {
            note(streams, fault);
            ExitClass::Generic.number()
        }
    }
}

/// Writes the note of `fault` on standard error; a note that cannot be written has no reader left.
fn note(streams: &mut Streams<'_>, fault: Error) {
    let _ = writeln!(
        streams.stderr.0,
        "note: `munus` stopped on a fault of its own: {fault}."
    );
}

/// Returns the answer to a line that met a fault of the program: the refusal
/// `internal_error`, with the arguments when the line was read, and its retry.
fn internal_error(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
) -> Result<Answered, Error> {
    let read = tree.ok().and_then(|tree| read(tree, words).ok());
    let call = read.as_ref().and_then(|read| read.call());
    let command = call.map_or(PROGRAM, |(command, _)| command.leaf().path.as_str());
    let args = call.map(|(_, args)| args.clone());
    let human = words
        .iter()
        .take_while(|word| *word != "--")
        .any(|word| word == HUMAN);
    let form = if human {
        Some(Form::Human)
    } else {
        settings.form().ok().flatten()
    };
    let outcome = Outcome::Refusal {
        args,
        refusal: Refusal::internal_error(),
    };
    let output = Output::new(Text::new(command)?, outcome, retry(words)?)?;
    Ok(Answered::new(output, form.unwrap_or(Form::Json)))
}

/// Runs the program: answers `words` on the program's tree, with the
/// variables that `variable` gives and each limit kept by `clock`, writes the
/// answer to standard output and standard error, and returns the exit status
/// that [`run`] gives.
///
/// A word that is not UTF-8 is read with each byte it cannot spell replaced.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: this is the one writer of the one output, and of the one note of a fault"
)]
pub fn main(
    words: impl IntoIterator<Item = OsString>,
    variable: impl Fn(&str) -> Option<OsString>,
    clock: &dyn Clock,
) -> ExitCode {
    let words: Vec<String> = words
        .into_iter()
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let settings = Settings::read(variable);
    let (stdout, stderr) = (std::io::stdout(), std::io::stderr());
    let colours = [stdout.is_terminal(), stderr.is_terminal()].map(|terminal| {
        settings.colour(if terminal {
            Stream::Terminal
        } else {
            Stream::Other
        })
    });
    let (mut stdout, mut stderr) = (stdout.lock(), stderr.lock());
    let [stdout_colour, stderr_colour] = colours;
    let mut streams = Streams::new((&mut stdout, stdout_colour), (&mut stderr, stderr_colour));
    let tree = tree();
    let status = run(
        tree.as_ref().map_err(|fault| *fault),
        &words,
        &settings,
        clock,
        &mut streams,
    );
    ExitCode::from(status)
}
