// SPDX-License-Identifier: Apache-2.0
//! The rule of a job that scans for secrets: the scan's self-check,
//! `.github/secrets-canary.sh`, runs in the same job and before the scan,
//! since a scan whose scanner has not just found what it must is no proof.
//! A scan is a line of a script that runs `betterleaks` to read anything;
//! asking it its version or its help is not one. A script is read as code
//! ([`shell`](super::shell)): the self-check named in a comment is not run.
//! That the self-check's failure fails its step is the rule of
//! [`swallowed`](super::swallowed).

use serde_json::Value;

use super::{Found, shell};

/// The self-check of the scan, as a script calls it.
pub const CANARY: &str = ".github/secrets-canary.sh";

/// The scanner.
const SCANNER: &str = "betterleaks";

/// What the scanner is asked that reads nothing.
const IDLE: [&str; 4] = ["version", "--version", "help", "--help"];

/// The rule of a job that scans: the self-check runs first, in the same job.
pub(super) fn scanned(found: &mut Found<'_>, id: &str, steps: &[Value]) {
    let lines = steps.iter().enumerate().flat_map(|(at, step)| {
        shell::code(step.get("run").and_then(Value::as_str).unwrap_or_default())
            .into_iter()
            .map(move |line| (at, line))
    });
    let mut checked = false;
    for (at, line) in lines {
        if line.contains(CANARY) {
            checked = true;
        } else if scans(line) {
            if !checked {
                found.at_step(
                    id,
                    at,
                    line.trim(),
                    &format!("The job `{id}` scans for secrets before `{CANARY}` shows, in the same job, that the scanner finds what it must"),
                    &format!("Run `bash {CANARY} <folder> <the scan's arguments>` in the job, before its first scan, as `{}` does.", super::super::WORKFLOW),
                );
            }
            return;
        }
    }
}

/// Whether a line of a script runs the scanner to read something.
fn scans(line: &str) -> bool {
    line.split_whitespace()
        .skip_while(|word| *word != SCANNER)
        .nth(1)
        .is_some_and(|asked| !IDLE.contains(&asked))
}

#[cfg(test)]
mod tests {
    use super::scans;

    #[test]
    fn a_scan_is_the_scanner_asked_to_read_and_not_its_version() {
        assert!(scans("if ! betterleaks git . \"${strict[@]}\" \\"));
        assert!(scans(
            "  || ! betterleaks dir \"$messages\" \"${strict[@]}\"; then"
        ));
        assert!(!scans("betterleaks version"));
        assert!(!scans("betterleaks"));
        assert!(!scans("echo the scanner found nothing"));
    }
}
