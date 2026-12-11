// SPDX-License-Identifier: Apache-2.0
//! The one writer: the only code that writes to standard output or standard
//! error (OUT-001): a command's output, and a development server's events.
//!
//! The program, [`main`], answers a line as [`run`] does, but for a start of
//! `serve`, which it hands to the program's [`Server`] in place of printing
//! it: once the server listens, its log, [`Log`], is what it prints, from
//! `server.ready` to `server.stopped`; a start that does not come to listen
//! prints its one refusal, a fault of the start, as any fault is.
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
use std::sync::{Arc, Mutex, PoisonError};

use wire::{ExitClass, Outcome, Output, Refusal, Text};

use crate::answer::retried;
use crate::render::{self, render};
use crate::serve::{self, Event, Logs, Ready, Server};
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

/// A development server's log: each event one line on standard output in the
/// line's form, or its rendering, made from that line's value alone, written
/// whole and flushed under one lock, so that the server's loops, which tell it
/// from threads of their own, never cut one event into another. A failure
/// goes to standard output too: the log is one run of lines.
pub struct Log {
    /// The form every event is written in.
    form: Form,
    /// Whether a rendering carries colour.
    colour: Colour,
    /// The stream, standard output in the program, held by one lock.
    out: Mutex<Box<dyn Write + Send>>,
}

impl Log {
    /// Returns the log that writes each event to `out` in `form`, a rendering with its colour.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_cli::serve::{Event, Logs as _, Why};
    ///
    /// let log = munus_cli::Log::new(munus_cli::Form::Human, (Box::new(std::io::sink()), munus_cli::Colour::Off));
    /// log.event(&Event::Stopped(Why::Terminated))?;
    /// # Ok::<(), munus_cli::Error>(())
    /// ```
    #[must_use]
    pub fn new(form: Form, out: (Box<dyn Write + Send>, Colour)) -> Self {
        Self {
            form,
            colour: out.1,
            out: Mutex::new(out.0),
        }
    }
}

impl Logs for Log {
    /// Writes `event`: its one line, or its rendering, whole, and flushes it.
    fn event(&self, event: &Event) -> Result<(), Error> {
        let text = logged(event, self.form, self.colour)?;
        let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        out.write_all(text.as_bytes())?;
        out.flush()?;
        Ok(())
    }
}

/// Returns what the log writes of `event` in `form`: its line and its end, or its rendering.
///
/// # Errors
///
/// [`Error::Json`] when the event did not become its line, a fault of the program.
fn logged(event: &Event, form: Form, colour: Colour) -> Result<String, Error> {
    let line = event.line()?;
    match form {
        Form::Json => Ok(format!("{line}\n")),
        Form::Human => {
            let serde_json::Value::Object(value) = serde_json::from_str(&line)? else {
                return Err(Error::Json);
            };
            render::event(&value, colour)
        }
    }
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
    match answered(tree, words, settings, clock, streams) {
        Ok(answered) => printed(&answered, streams),
        Err(status) => status,
    }
}

/// Returns the answer to `words`, or the exit status of its fault's refusal, written.
fn answered(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
    clock: &dyn Clock,
    streams: &mut Streams<'_>,
) -> Result<Answered, u8> {
    tree.and_then(|tree| answer(tree, words, settings, clock))
        .map_err(|fault| faulted(tree, words, settings, streams, fault))
}

/// Writes `answered`, and returns its exit class, or `1` where the write failed.
fn printed(answered: &Answered, streams: &mut Streams<'_>) -> u8 {
    match print(answered, streams) {
        Ok(()) => answered.output().exit_class().number(),
        Err(fault) => {
            note(streams, fault);
            ExitClass::Generic.number()
        }
    }
}

/// Writes the note of `fault` and the refusal `internal_error` for `words`, and returns its exit
/// class, or `1` where that too failed.
fn faulted(
    tree: Result<&Tree, Error>,
    words: &[String],
    settings: &Settings,
    streams: &mut Streams<'_>,
    fault: Error,
) -> u8 {
    note(streams, fault);
    match internal_error(tree, words, settings) {
        Ok(answered) => printed(&answered, streams),
        Err(also) => {
            note(streams, also);
            ExitClass::Generic.number()
        }
    }
}

/// Answers `words` as [`run`] does, but serves a start of `serve` through `server`, its log
/// written to `out` with its colour: `server.ready` once the server listens, with the port its
/// listener holds, then what the server tells, then `server.stopped` after a signal. Returns
/// `0` once it stopped; a start that does not come to listen is answered with its fault's
/// refusal, as [`run`] answers a fault.
fn served(
    tree: Result<&Tree, Error>,
    (words, settings, clock): (&[String], &Settings, &dyn Clock),
    (server, out): (&dyn Server, (Box<dyn Write + Send>, Colour)),
    streams: &mut Streams<'_>,
) -> u8 {
    let answered = match answered(tree, words, settings, clock, streams) {
        Ok(answered) => answered,
        Err(status) => return status,
    };
    let start = match serve::started(&answered) {
        Ok(Some(start)) => start,
        Ok(None) => return printed(&answered, streams),
        Err(fault) => return faulted(tree, words, settings, streams, fault),
    };
    let log: Arc<dyn Logs> = Arc::new(Log::new(answered.form(), out));
    let serving = match server.start(&start, Arc::clone(&log)) {
        Ok(serving) => serving,
        Err(fault) => return faulted(tree, words, settings, streams, fault),
    };
    let ready = Event::Ready(Ready::new(&start, serving.port()));
    let stopped = log
        .event(&ready)
        .and_then(|()| serving.serve())
        .and_then(|why| log.event(&Event::Stopped(why)));
    match stopped {
        Ok(()) => ExitClass::Success.number(),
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
    let (outcome, next_actions) = retried(command, args, Refusal::internal_error(), words)?;
    let output = Output::new(Text::new(command)?, outcome, next_actions)?;
    Ok(Answered::new(output, form.unwrap_or(Form::Json)))
}

/// Runs the program: answers `words` on the program's tree, with the
/// variables that `variable` gives and each limit kept by `clock`, writes the
/// answer to standard output and standard error, and returns the exit status
/// that [`run`] gives; but serves a start of `serve` through `server`, the
/// program's composition, writing the server's [`Log`] to standard output in
/// its place, and returns `0` once a signal stopped it.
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
    server: &dyn Server,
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
    // Each write takes the stream's lock for itself, as the log's do from the server's threads,
    // so neither stream is held locked while a server runs.
    let (mut stdout, mut stderr) = (stdout, stderr);
    let [stdout_colour, stderr_colour] = colours;
    let mut streams = Streams::new((&mut stdout, stdout_colour), (&mut stderr, stderr_colour));
    let tree = tree();
    let out: Box<dyn Write + Send> = Box::new(std::io::stdout());
    let status = served(
        tree.as_ref().map_err(|fault| *fault),
        (&words, &settings, clock),
        (server, (out, stdout_colour)),
        &mut streams,
    );
    ExitCode::from(status)
}
