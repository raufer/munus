// SPDX-License-Identifier: Apache-2.0
//! A refusal of `serve` stays within `bound::REFUSAL` at the widest line its
//! bounds admit: its texts of characters the line writes longest, and its
//! `--data` up to `bound::DIRECTORY`.

use munus_cli::bound::{ARGUMENT, DIRECTORY, ECHO, REFUSAL};
use munus_cli::{Clock, Colour, Settings, Streams, SystemClock};
use serde_json::{Value, json};

use crate::census::Passed;
use crate::planted::Failed;

/// A path that no start can make, root's neither: `/dev/null` is a device, and no directory.
const UNMADE: &str = "/dev/null/";

/// Returns the words of a start that gives every option, its `--data` of `data` characters
/// under [`UNMADE`], and its `--space` and `--owner` of `ARGUMENT`, each made of `letter`.
fn every_option(letter: char, data: usize) -> Vec<String> {
    let wide = |length: usize| letter.to_string().repeat(length);
    [
        "serve",
        "--data",
        &format!("{UNMADE}{}", wide(data - UNMADE.len())),
        "--port",
        "65535",
        "--clock",
        "system",
        "--space",
        &wide(ARGUMENT),
        "--owner",
        &wide(ARGUMENT),
    ]
    .map(str::to_owned)
    .to_vec()
}

/// Returns the line that the outermost writer prints for `words` under `settings`, with each
/// limit kept by `clock`.
fn printed(words: &[String], settings: &Settings, clock: &dyn Clock) -> Result<String, Failed> {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let tree = munus_cli::tree()?;
    {
        let mut streams = Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off));
        munus_cli::run(Ok(&tree), words, settings, clock, &mut streams);
    }
    Ok(String::from_utf8(out)?.trim_end_matches('\n').to_owned())
}

/// Each refusal of the widest line of `serve` holds at most `bound::REFUSAL` bytes.
///
/// Scenario: two lines of `serve` that give every option, `--space` and `--owner` of 128
/// control characters, each of which the line writes in six bytes, and `--data` a path under
/// `/dev/null`, which no start can make, of 4,096 characters in one and of 128 in the other;
/// each run as it is, which the start refuses as a data directory it cannot serve, past its
/// time limit, and under a value of `MUNUS_OUTPUT` that is not understood.
///
/// Expected behavior:
/// - the lines are refused, in that order, `data_unusable`, `timed_out` and `invalid_setting`;
/// - each line holds at most `bound::REFUSAL` bytes;
/// - its `args` echo, asserted whole, the space and the owner whole, the path whole at 128
///   characters and its first 128 and `…` at 4,096, and the port and the clock;
/// - `data_unusable` offers one next action, `munus serve --help`; the other two none, since
///   the literal retry would pass the bound and a setting's refusal offers none.
#[test]
fn each_refusal_of_the_widest_line_of_serve_holds_at_most_its_bound() -> Result<(), Failed> {
    let unread = Settings::read(|name| (name == "MUNUS_OUTPUT").then(|| "loud".into()));
    let quiet = Settings::default();
    for data in [DIRECTORY, ARGUMENT] {
        let words = every_option('\u{1}', data);
        let path = words.get(2).ok_or("the line's path")?;
        let echo: String = path.chars().take(ECHO).collect();
        let echoed = if data > ECHO {
            format!("{echo}…")
        } else {
            echo
        };
        let space = words.get(8).ok_or("the line's space")?;
        let help = json!([{ "command": "munus serve --help", "description": "Show the form and the options that `serve` takes" }]);
        for (reason, settings, clock, offered) in [
            ("data_unusable", &quiet, &SystemClock as &dyn Clock, &help),
            ("timed_out", &quiet, &Passed, &json!([])),
            ("invalid_setting", &unread, &SystemClock, &json!([])),
        ] {
            let line = printed(&words, settings, clock)?;
            let output: Value = serde_json::from_str(&line)?;
            assert_eq!(output["error"]["reason"], reason, "{data}");
            assert!(
                line.len() <= REFUSAL,
                "`{reason}` of {data} characters holds {} bytes",
                line.len()
            );
            assert_eq!(
                output["args"],
                json!({ "data": echoed, "port": 65535, "clock": "system", "space": space, "owner": space }),
                "{reason} of {data}"
            );
            assert_eq!(&output["next_actions"], offered, "{reason} of {data}");
        }
    }
    Ok(())
}

/// A refusal whose literal retry fits keeps it, with the caller's words whole.
///
/// Scenario: a line of `serve` that gives every option, its `--data` under `/dev/null` and its
/// `--space` and `--owner` of 128 letters each, run past its time limit.
///
/// Expected behavior:
/// - it is refused `timed_out`;
/// - it offers one next action, the line as it was given, bare of quotes, asserted whole.
#[test]
fn a_refusal_whose_literal_retry_fits_keeps_it() -> Result<(), Failed> {
    let words = every_option('d', ARGUMENT);

    let output: Value = serde_json::from_str(&printed(&words, &Settings::default(), &Passed)?)?;

    assert_eq!(output["error"]["reason"], "timed_out");
    assert_eq!(
        output["next_actions"],
        json!([{ "command": format!("munus {}", words.join(" ")), "description": "Run the same command again" }])
    );
    Ok(())
}
