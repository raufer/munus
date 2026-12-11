// SPDX-License-Identifier: Apache-2.0
//! A failure the courier meets on every round, through the built program: said once, then by
//! how many times it came again, and what is still counted at a stop said before the stop.

use serde_json::Value;

use super::held::moved;
use super::running::{RULE, Running, act, dev, registration};

/// The courier's words for a task gated at a cap, which its pass has not built.
const GATED: &str = "the start of a task gated at a cap";

/// Returns each line of `out` that is the courier's failure at a task gated at a cap.
fn gated(out: &str) -> Vec<Value> {
    out.lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| {
            line["event"] == "courier.failed"
                && line["note"]
                    .as_str()
                    .is_some_and(|note| note.starts_with(GATED))
        })
        .collect()
}

/// Returns the count a line says, `0` where it says none.
fn repeated(line: &Value) -> u64 {
    line["repeated"]
        .as_str()
        .and_then(|count| count.parse().ok())
        .unwrap_or_default()
}

/// A failure the courier meets on every round is said once, then by how many times it came
/// again as its first window ends, and what is still counted at a stop is said before the stop.
///
/// Scenario: the built program in memory with `--clock held`, where the owner declared `agent`
/// and ana, cy, di and bo registered. Ana and cy each send bo ten messages, and di one, the
/// twenty-first unattended at bo's seat, which is gated at the seat's cap: the courier's pass of
/// the space then stops on it, as not built, at every round. The clock is moved on a second five
/// times, each move answered after a round. Once the log says the failure's count, the clock is
/// moved once more, and the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - every move is answered 200;
/// - the failure is said once with no count, then with a count, within three seconds;
/// - the counts said add up to five at least, a count for each move;
/// - the log ends with more lines of the failure than it held when its count was first read,
///   the count of the last move among them, just before `server.stopped`.
#[test]
fn a_failure_met_on_every_round_is_said_once_then_by_its_count() {
    let mut running = Running::start(&["--port", "0", "--clock", "held"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    for who in ["ana", "cy", "di", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    for (who, sends) in [("ana", 10), ("cy", 10), ("di", 1)] {
        let client = running.client(who);
        for number in 0..sends {
            let send = format!(
                r#"{{"id":"{who}-{number}","act":"send","as":{{"seat":"agent/{who}"}},"declared":["agent/bo"],"content":"{who} {number}"}}"#
            );
            client.act(&dev(), &act(&send)).unwrap();
        }
    }
    let now = moved(&running, 0).1.unwrap();
    let moves: Vec<u16> = (1..=5).map(|on| moved(&running, now + on).0).collect();
    let counted = running.out_once(|out| gated(out).iter().any(|line| repeated(line) > 0));
    let last_move = moved(&running, now + 6).0;
    let status = running.signalled("TERM");
    let out = running.out_once(|_| false);

    assert_eq!(moves, [200; 5]);
    assert_eq!(last_move, 200);
    let said = gated(&counted);
    assert_eq!(said.first().map(repeated), Some(0), "{counted}");
    assert!(said.iter().any(|line| repeated(line) > 0), "{counted}");
    assert_eq!(
        said.iter().filter(|line| repeated(line) == 0).count(),
        1,
        "{counted}"
    );
    let all = gated(&out);
    assert!(all.iter().map(repeated).sum::<u64>() >= 5, "{out}");
    assert!(all.len() > said.len(), "{out}");
    let lines: Vec<&str> = out.lines().collect();
    let before_stop = lines.iter().rev().nth(1).copied().unwrap_or_default();
    assert!(
        gated(before_stop)
            .first()
            .is_some_and(|line| repeated(line) > 0),
        "{out}"
    );
    assert_eq!(status.and_then(|status| status.code()), Some(0));
}
