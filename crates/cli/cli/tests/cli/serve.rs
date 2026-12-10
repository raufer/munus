// SPDX-License-Identifier: Apache-2.0
//! The leaf `serve`: its options as a line gives them, held by the reader and
//! the census; its token, kept on a real directory, and reused only from one
//! no other user can change (`kept`); and its events, whose rendering says
//! what their line says.

use std::fmt::Write as _;
use std::path::PathBuf;

use munus_cli::serve::{Event, Failure, Ready, Serve, Token, Why};
use munus_cli::{Colour, Form, Settings, Streams, SystemClock};
use serde_json::{Map, Value, json};

use crate::census::{census, runs};
use crate::planted::Failed;

mod kept;

/// Returns the output of `munus <line>` on the program's tree, as JSON.
fn answered(line: &[&str]) -> Result<Value, Failed> {
    let words: Vec<String> = line.iter().map(|word| (*word).to_owned()).collect();
    let tree = munus_cli::tree()?;
    let answered = munus_cli::answer(&tree, &words, &Settings::default(), &SystemClock)?;
    Ok(serde_json::to_value(answered.output())?)
}

/// Returns a fresh directory of this test's own, under the build's folder for tests.
fn fresh(name: &str) -> Result<PathBuf, Failed> {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if directory.exists() {
        std::fs::remove_dir_all(&directory)?;
    }
    Ok(directory)
}

/// The census runs every line of `serve` and finds nothing.
///
/// Scenario: the census of the program's tree, through the outermost writer, `cli::run`,
/// read for the leaf `serve`: its two examples within their limit and past it, the first
/// under a value of `MUNUS_OUTPUT` that is not understood, its help, the three lines it
/// states will refuse (`--host 0.0.0.0`, `--port 65536`, `--space` given twice) and the
/// reader's own refusals made from its declaration.
///
/// Expected behavior:
/// - the census ran at least twelve lines of `serve`;
/// - it finds nothing of `serve`.
#[test]
fn the_census_runs_every_line_of_serve_and_finds_nothing() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let ran = runs(&tree)
        .into_iter()
        .filter(|run| run.leaf == "serve")
        .count();
    let found: Vec<_> = census(&tree)
        .into_iter()
        .filter(|finding| finding.leaf == "serve")
        .collect();
    assert!(ran >= 12, "{ran}");
    assert_eq!(found, Vec::new());
    Ok(())
}

/// No option widens the address served: a line that names one is refused, and every start
/// is on `127.0.0.1`.
///
/// Scenario: the program's tree; the options that `serve`'s template names; four lines that
/// try to name another address (`--host 0.0.0.0`, `--bind 0.0.0.0`, `--address ::`,
/// `--listen 0.0.0.0:7117`); and two lines that start, with no option and with `--port 0`.
///
/// Expected behavior:
/// - the template's options are, asserted whole, `--data`, `--port`, `--clock`, `--space`
///   and `--owner`;
/// - each line that names an address is refused `unknown_option`, exit class 2;
/// - each start's API is `http://127.0.0.1:7117` and `http://127.0.0.1:0`.
#[test]
fn no_option_widens_the_address_and_every_start_is_on_the_loopback_address() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let serve = tree.command("serve").ok_or("the tree has `serve`")?;
    let options: Vec<&str> = serve
        .leaf()
        .template
        .as_str()
        .split_whitespace()
        .map(|word| word.trim_matches(['[', ']']))
        .filter(|word| word.starts_with("--"))
        .collect();
    assert_eq!(
        options,
        ["--data", "--port", "--clock", "--space", "--owner"]
    );
    for widened in [
        ["serve", "--host", "0.0.0.0"],
        ["serve", "--bind", "0.0.0.0"],
        ["serve", "--address", "::"],
        ["serve", "--listen", "0.0.0.0:7117"],
    ] {
        let line = answered(&widened)?;
        assert_eq!(
            (&line["error"]["reason"], &line["error"]["code"]),
            (&json!("unknown_option"), &json!("usage")),
            "{widened:?}"
        );
    }
    assert_eq!(
        answered(&["serve"])?["result"]["serve"]["api"],
        "http://127.0.0.1:7117"
    );
    assert_eq!(
        answered(&["serve", "--port", "0"])?["result"]["serve"]["api"],
        "http://127.0.0.1:0"
    );
    Ok(())
}

/// A port past its range, or not a whole number, is refused with what the option takes.
///
/// Scenario: the program's tree and the lines `serve --port=65536`, `serve --port=-1` and
/// `serve --port=x`, each value given after `=` so that `-1` is read as a value; then
/// `serve --port 65535`.
///
/// Expected behavior:
/// - each of the three is refused `invalid_value`, its details asserted whole: the option
///   `--port`, the value given and the expected `a whole number from 0 to 65535`;
/// - `--port 65535` starts on `http://127.0.0.1:65535`.
#[test]
fn a_port_past_its_range_or_not_a_number_is_refused_with_what_the_option_takes()
-> Result<(), Failed> {
    for given in ["65536", "-1", "x"] {
        let line = answered(&["serve", &format!("--port={given}")])?;
        assert_eq!(line["error"]["reason"], "invalid_value", "{given}");
        assert_eq!(
            line["error"]["details"],
            json!({ "option": "--port", "value": given, "expected": "a whole number from 0 to 65535" })
        );
    }
    assert_eq!(
        answered(&["serve", "--port", "65535"])?["result"]["serve"]["api"],
        "http://127.0.0.1:65535"
    );
    Ok(())
}

/// The held clock is taken in development, the only mode, and a clock that is neither is
/// refused.
///
/// Scenario: the program's tree and the lines `serve --clock held`, `serve`, and
/// `serve --clock fast`.
///
/// Expected behavior:
/// - `--clock held` starts in the mode `development` with the clock `held`;
/// - with no `--clock`, the clock is `system`;
/// - `--clock fast` is refused `invalid_value`, expecting `` one of `system`, `held` ``.
#[test]
fn the_held_clock_is_taken_in_development_and_another_clock_is_refused() -> Result<(), Failed> {
    let held = answered(&["serve", "--clock", "held"])?;
    assert_eq!(
        (
            &held["result"]["serve"]["mode"],
            &held["result"]["serve"]["clock"]
        ),
        (&json!("development"), &json!("held"))
    );
    assert_eq!(answered(&["serve"])?["result"]["serve"]["clock"], "system");
    let fast = answered(&["serve", "--clock", "fast"])?;
    assert_eq!(
        (
            &fast["error"]["reason"],
            &fast["error"]["details"]["expected"]
        ),
        (&json!("invalid_value"), &json!("one of `system`, `held`"))
    );
    Ok(())
}

/// A serve serves one space: a second `--space` is refused, and one names the space served.
///
/// Scenario: the program's tree and the lines `serve --space dev --space eng` and
/// `serve --space eng --owner ana`.
///
/// Expected behavior:
/// - the first is refused `invalid_usage`, with `args` absent, as a line the reader refuses;
/// - the second starts the space `eng`, owned by `ana`.
#[test]
fn a_serve_serves_one_space_and_a_second_space_is_refused() -> Result<(), Failed> {
    let twice = answered(&["serve", "--space", "dev", "--space", "eng"])?;
    assert_eq!(
        (&twice["error"]["reason"], twice.get("args")),
        (&json!("invalid_usage"), None)
    );
    let one = answered(&["serve", "--space", "eng", "--owner", "ana"])?;
    assert_eq!(
        (
            &one["result"]["serve"]["space"],
            &one["result"]["serve"]["owner"]
        ),
        (&json!("eng"), &json!("ana"))
    );
    Ok(())
}

/// A start on a directory keeps its token there with the mode `0600`, and a second start
/// gives the same token.
///
/// Scenario: a directory of the test's own that does not exist, given twice as `--data` to
/// `serve` on the program's tree, under the system's clock; then the file `token` in it.
///
/// Expected behavior:
/// - each start's storage is `directory`, with that directory as its `data`;
/// - both starts give the same token, of the form `dev_` and 32 hexadecimal digits;
/// - the file `token` holds that token and a newline, asserted whole;
/// - its mode is `0600`, and the directory's `0700`.
#[test]
fn a_start_on_a_directory_keeps_its_token_with_mode_0600_and_gives_it_again() -> Result<(), Failed>
{
    use std::os::unix::fs::PermissionsExt as _;

    let directory = fresh("serve-kept")?;
    let data = directory
        .to_str()
        .ok_or("a path of the build's folder in UTF-8")?;
    let first = answered(&["serve", "--data", data])?;
    let again = answered(&["serve", "--data", data])?;
    let started = &first["result"]["serve"];
    assert_eq!(
        (&started["storage"], &started["data"]),
        (&json!("directory"), &json!(data))
    );
    let token = started["token"].as_str().ok_or("a token")?;
    assert!(Token::read(token).is_some(), "{token}");
    assert_eq!(again["result"]["serve"]["token"], token);
    let file = directory.join("token");
    assert_eq!(std::fs::read_to_string(&file)?, format!("{token}\n"));
    let mode = |path: &std::path::Path| -> Result<u32, Failed> {
        Ok(std::fs::metadata(path)?.permissions().mode() & 0o777)
    };
    assert_eq!((mode(&file)?, mode(&directory)?), (0o600, 0o700));
    Ok(())
}

/// A token's file that holds no token is a fault, and nothing overwrites it.
///
/// Scenario: a directory of the test's own, of the mode `0700`, whose file `token`, of the
/// mode `0600`, holds `secret`, given as `--data` to `serve` through the outermost writer.
///
/// Expected behavior:
/// - the start refuses `internal_error`, exit class 1;
/// - its note, asserted whole, says that the file holds no development token and that
///   removing it lets the start make one;
/// - the file still holds `secret`.
#[test]
fn a_token_file_that_holds_no_token_is_a_fault_and_is_left_as_it_is() -> Result<(), Failed> {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = fresh("serve-spoilt")?;
    std::fs::create_dir_all(&directory)?;
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))?;
    std::fs::write(directory.join("token"), "secret\n")?;
    std::fs::set_permissions(
        directory.join("token"),
        std::fs::Permissions::from_mode(0o600),
    )?;
    let data = directory
        .to_str()
        .ok_or("a path of the build's folder in UTF-8")?;
    let words = ["serve".to_owned(), "--data".to_owned(), data.to_owned()];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let tree = munus_cli::tree()?;
    let status = {
        let mut streams = Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off));
        munus_cli::run(
            Ok(&tree),
            &words,
            &Settings::default(),
            &SystemClock,
            &mut streams,
        )
    };
    let line: Value = serde_json::from_slice(&out)?;
    assert_eq!(
        (status, &line["error"]["reason"]),
        (1, &json!("internal_error"))
    );
    assert_eq!(
        String::from_utf8(err)?,
        "note: `munus` stopped on a fault of its own: the data directory's file `token` holds no development token: remove it, so that the start makes one.\n"
    );
    assert_eq!(
        std::fs::read_to_string(directory.join("token"))?,
        "secret\n"
    );
    Ok(())
}

/// Returns one event of each member of the sum, for the start of `munus serve --data kept`.
fn each_event() -> Result<Vec<Event>, Failed> {
    let token = Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
    let args: Map<String, Value> = serde_json::from_value(json!({ "data": "kept" }))?;
    let serve = Serve::read(&args, |_| Ok(token.clone()))?;
    Ok(vec![
        Event::Ready(Ready::new(&serve, 50_123)),
        Event::CourierFailed {
            space: "dev".to_owned(),
            kind: Failure::Unsure,
        },
        Event::FollowerFailed {
            space: "dev".to_owned(),
            kind: Failure::NotBuilt,
        },
        Event::Stopped(Why::Terminated),
    ])
}

/// Returns what `log` writes of `event` in `form`, to standard output and standard error.
fn logged(event: &Event, form: Form) -> Result<(String, String), Failed> {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    munus_cli::log(
        event,
        form,
        &mut Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off)),
    )?;
    Ok((String::from_utf8(out)?, String::from_utf8(err)?))
}

/// The rendering of each event says what its line says: its name, then each field of the
/// line, in its order, and nothing else.
///
/// Scenario: one event of each member of the sum, `server.ready` for a start on the directory
/// `kept` at the port 50123, a courier's failure, a follower's failure and a stop; each
/// written by `log` as its line and in the readable form, without colour.
///
/// Expected behavior:
/// - each line is one line of JSON, an object whose `event` is the event's name;
/// - each rendering is, asserted whole, the line's `event` on a line of its own, then each
///   other field of the line as `  key: value`, in the line's order;
/// - nothing is written to standard error.
#[test]
fn the_rendering_of_each_event_says_what_its_line_says() -> Result<(), Failed> {
    for event in each_event()? {
        let (line, quiet) = logged(&event, Form::Json)?;
        let (rendered, still) = logged(&event, Form::Human)?;
        let Value::Object(fields) = serde_json::from_str::<Value>(line.trim_end())? else {
            return Err("an event's line is an object".into());
        };
        assert_eq!(line.matches('\n').count(), 1, "{line}");
        assert_eq!(fields["event"], event.name());
        let mut said = format!("{}\n", event.name());
        for (key, value) in fields.iter().filter(|(key, _)| *key != "event") {
            writeln!(said, "  {key}: {}", value.as_str().ok_or("a text")?)?;
        }
        assert_eq!(rendered, said);
        assert_eq!((quiet.as_str(), still.as_str()), ("", ""));
    }
    Ok(())
}
