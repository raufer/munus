// SPDX-License-Identifier: Apache-2.0
//! Where a step of a job sits in its workflow's text. The parsed document
//! keeps no lines, so a finding about a step finds the step's own line here:
//! the line of its item, `- …`, in its job's `steps`, counted in block style.
//! A step that this reading cannot place, in a flow sequence for one, is
//! found by its words instead.

/// Returns the line, from 1, of the step at `index` of the job `job`, or
/// `None` when the text does not hold the job's steps in block style.
#[must_use]
pub fn step(text: &str, job: &str, index: usize) -> Option<u32> {
    let lines: Vec<&str> = text.lines().collect();
    let jobs = lines.iter().position(|line| line.trim_end() == "jobs:")?;
    let child = lines
        .get(first_below(&lines, jobs)?)
        .map_or(0, |line| indent(line));
    if child == 0 {
        return None;
    }
    let header = (jobs + 1..lines.len())
        .take_while(|&at| {
            lines
                .get(at)
                .is_none_or(|line| !content(line) || indent(line) >= child)
        })
        .find(|&at| {
            lines
                .get(at)
                .is_some_and(|line| indent(line) == child && unquoted(line.trim()) == Some(job))
        })?;
    let steps = (header + 1..lines.len())
        .take_while(|&at| {
            lines
                .get(at)
                .is_none_or(|line| !content(line) || indent(line) > child)
        })
        .find(|&at| lines.get(at).is_some_and(|line| line.trim() == "steps:"))?;
    let key = lines.get(steps).map_or(0, |line| indent(line));
    let first = first_below(&lines, steps)?;
    let item = lines.get(first).map_or(0, |line| indent(line));
    if item < key
        || !lines
            .get(first)
            .is_some_and(|line| line.trim_start().starts_with('-'))
    {
        return None;
    }
    let mut seen = 0;
    for at in first..lines.len() {
        let line = lines.get(at).copied().unwrap_or_default();
        if !content(line) {
            continue;
        }
        let here = indent(line);
        let dashed = line.trim_start().starts_with('-');
        if here < item || (here == item && !dashed) {
            return None;
        }
        if here == item && dashed {
            if seen == index {
                return u32::try_from(at + 1).ok();
            }
            seen += 1;
        }
    }
    None
}

/// The index of the first line after `from` that holds more than a comment.
fn first_below(lines: &[&str], from: usize) -> Option<usize> {
    (from + 1..lines.len()).find(|&at| lines.get(at).is_some_and(|line| content(line)))
}

/// Whether a line holds more than blanks and a comment.
fn content(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty() && !trimmed.starts_with('#')
}

/// The count of spaces that a line starts with.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The key of a line that is a key alone, `name:`, with its quotes taken off.
fn unquoted(line: &str) -> Option<&str> {
    let key = line.strip_suffix(':')?;
    Some(
        key.strip_prefix('"')
            .and_then(|key| key.strip_suffix('"'))
            .or_else(|| {
                key.strip_prefix('\'')
                    .and_then(|key| key.strip_suffix('\''))
            })
            .unwrap_or(key),
    )
}

#[cfg(test)]
mod tests {
    use super::step;

    const WORKFLOW: &str = "\
on: push
jobs:
  first:
    steps:
      - run: one
      # a comment
      - name: two
        run: |
          - not a step
  \"second\":
    runs-on: x
    steps:
    - uses: a
    - uses: b
  third:
    steps: [{run: x}]
";

    /// A step is found at the line of its item, in its own job.
    ///
    /// Scenario: a workflow of three jobs: `first`, whose two steps are items
    /// at lines 5 and 7 with a comment between them and a script whose text
    /// holds a line that looks like an item; `"second"`, a quoted key whose
    /// steps are items at the indent of `steps:`, the second at line 14; and
    /// `third`, whose steps are written in flow style. No job `fourth`.
    ///
    /// Expected behavior:
    /// - the first step of `first` is at line 5, and its second at line 7;
    /// - `first` has no third step, so the line in its script is no step;
    /// - the second step of `second` is at line 14;
    /// - the step of `third` has no line;
    /// - `fourth` has no step.
    #[test]
    fn a_step_is_found_at_the_line_of_its_item_in_its_own_job() {
        assert_eq!(step(WORKFLOW, "first", 0), Some(5));
        assert_eq!(step(WORKFLOW, "first", 1), Some(7));
        assert_eq!(step(WORKFLOW, "first", 2), None);
        assert_eq!(step(WORKFLOW, "second", 1), Some(14));
        assert_eq!(step(WORKFLOW, "third", 0), None);
        assert_eq!(step(WORKFLOW, "fourth", 0), None);
    }
}
